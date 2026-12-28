// **El texto de un documento para hablar de el**: se saca una vez (PDF con
// su capa o con Vision, Word, Excel, PowerPoint, notas, HTML...), se parte
// en trozos con su pagina y, en cada pregunta, se mandan los que vienen a
// cuento y caben: el modelo del aparato lee unas dos paginas de una vez; el
// de los servidores de Apple, unas treinta.

import Foundation
import PixPinCore

struct TextoDelDocumento: Equatable, Sendable {
    struct Trozo: Equatable, Sendable {
        /// «página 3», o vacio si el formato no las tiene.
        var sitio: String
        var texto: String
    }

    var trozos: [Trozo] = []

    var letras: Int { trozos.reduce(0) { $0 + $1.texto.count } }

    /// Lo que mide un trozo como mucho.
    static let tope = 1_400

    /// Parte el texto leido: por las marcas `[página 3]` y, lo largo, por
    /// parrafos.
    static func partir(_ texto: String) -> TextoDelDocumento {
        var salida: [Trozo] = []
        var sitio = ""
        var junto = ""
        func soltar() {
            let t = junto.trimmingCharacters(in: .whitespacesAndNewlines)
            if !t.isEmpty { salida.append(Trozo(sitio: sitio, texto: t)) }
            junto = ""
        }
        for linea in texto.components(separatedBy: "\n") {
            if let s = marca(linea) {
                soltar()
                sitio = s
                continue
            }
            // Un renglon enorme (un Excel de una fila) tambien se parte.
            var resto = Substring(linea)
            repeat {
                if junto.count + min(resto.count, tope) > tope { soltar() }
                junto += resto.prefix(tope) + "\n"
                resto = resto.dropFirst(tope)
            } while !resto.isEmpty
        }
        soltar()
        return TextoDelDocumento(trozos: salida)
    }

    /// `[página 3]` o `[diapositiva 3]`: donde empieza otra.
    private static func marca(_ linea: String) -> String? {
        let l = linea.trimmingCharacters(in: .whitespaces)
        guard l.hasPrefix("["), l.hasSuffix("]"), l.count < 40 else { return nil }
        let dentro = String(l.dropFirst().dropLast())
        let palabra = dentro.split(separator: " ").first.map { plegar(String($0)) } ?? ""
        return ["pagina", "diapositiva", "hoja"].contains(palabra) ? dentro : nil
    }

    static func plegar(_ s: String) -> String {
        s.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "es"))
    }

    static func palabras(_ s: String) -> [String] {
        plegar(s).components(separatedBy: CharacterSet.alphanumerics.inverted).filter { $0.count > 2 }
    }

    /// Las que no dicen de que va la pregunta.
    private static let vacias: Set<String> = [
        "que", "los", "las", "del", "una", "uno", "por", "para", "con", "este", "esta", "esto", "dice", "sobre",
        "como", "cual", "cuales", "donde", "cuando", "hay", "son", "documento", "pdf", "archivo", "the", "and",
        "resume", "resumen", "resumir", "resumelo", "explica", "explicame", "dime", "todo", "puedes", "quiero", "hazme",
    ]

    /// Si lo que se pide es un resumen del documento entero.
    static func esResumen(_ pregunta: String) -> Bool {
        let p = plegar(pregunta)
        return p.count < 80 && ["resum", "puntos mas importantes", "de que va", "de que trata", "ideas principales"].contains { p.contains($0) }
    }

    /// El documento en partes de `letras` como mucho, en su orden.
    func enPartes(de letras: Int) -> [[Trozo]] {
        var salida: [[Trozo]] = []
        var van = 0
        for t in trozos {
            if salida.isEmpty || van + t.texto.count > letras {
                salida.append([])
                van = 0
            }
            salida[salida.count - 1].append(t)
            van += t.texto.count
        }
        return salida
    }

    /// **Lo que se manda con la pregunta**, en el orden del documento y sin
    /// pasar de `caben` letras: entero si cabe; si no, los trozos con las
    /// palabras de la pregunta (las raras pesan mas) y, si la pregunta es
    /// del documento entero («resúmelo»), una muestra repartida.
    func para(_ pregunta: String, caben: Int) -> (trozos: [Trozo], entero: Bool) {
        guard letras > caben, !trozos.isEmpty else { return (trozos, true) }
        let busca = Set(TextoDelDocumento.palabras(pregunta)).subtracting(TextoDelDocumento.vacias)
        let suyas = trozos.map { TextoDelDocumento.palabras($0.texto + " " + $0.sitio) }
        // «¿Que dice la pagina 12?»
        let pedidas = Set(pregunta.components(separatedBy: CharacterSet.decimalDigits.inverted).compactMap(Int.init))
        let porPagina = TextoDelDocumento.plegar(pregunta).contains("pagin")
        var puntos = [Double](repeating: 0, count: trozos.count)
        for b in busca {
            let raiz = String(b.prefix(max(4, b.count - 2)))
            let cuantas = suyas.map { $0.filter { $0.hasPrefix(raiz) }.count }
            let en = cuantas.filter { $0 > 0 }.count
            guard en > 0 else { continue }
            let rareza = log(1 + Double(trozos.count) / Double(en))
            for i in trozos.indices { puntos[i] += rareza * min(Double(cuantas[i]), 3) }
        }
        if porPagina {
            for (i, t) in trozos.enumerated() {
                let n = Int(t.sitio.components(separatedBy: CharacterSet.decimalDigits.inverted).joined())
                if let n, pedidas.contains(n) { puntos[i] += 1_000 }
            }
        }
        let orden: [Int]
        if puntos.contains(where: { $0 > 0 }) {
            orden = trozos.indices.filter { puntos[$0] > 0 }.sorted { puntos[$0] == puntos[$1] ? $0 < $1 : puntos[$0] > puntos[$1] }
        } else {
            // El principio y el final dicen de que va; el resto, a saltos.
            let n = max(2, caben / TextoDelDocumento.tope)
            let paso = max(1, Double(trozos.count - 1) / Double(max(1, n - 1)))
            orden = (0 ..< n).map { min(trozos.count - 1, Int((Double($0) * paso).rounded())) }
        }
        var van = Set<Int>()
        var quedan = caben
        for i in orden where !van.contains(i) && trozos[i].texto.count <= quedan {
            van.insert(i)
            quedan -= trozos[i].texto.count
        }
        return (van.sorted().map { trozos[$0] }, false)
    }

    /// Lo elegido, como lo lee el modelo.
    static func escrito(_ v: [Trozo]) -> String {
        var ultimo: String?
        return v.map { t in
            defer { ultimo = t.sitio }
            return (t.sitio.isEmpty || t.sitio == ultimo ? "" : "[\(t.sitio)]\n") + t.texto
        }.joined(separator: "\n\n")
    }

    // MARK: Leerlo

    /// Lee el documento (tarda: fuera del hilo principal).
    static func leer(_ url: URL) throws -> TextoDelDocumento {
        let ext = url.pathExtension.lowercased()
        var texto = ""
        if ext == "pdf" {
            texto = try ManosDelAsistente.textoDePdf(url, paginas: [], tope: 400)
        } else if ["txt", "md", "markdown", "csv", "tsv", "log", "json", "xml", "bc3"].contains(ext) {
            let datos = try Data(contentsOf: url, options: .mappedIfSafe).prefix(2_000_000)
            texto = String(data: datos, encoding: .utf8) ?? String(data: datos, encoding: .isoLatin1) ?? ""
        } else if ["png", "jpg", "jpeg", "heic", "webp", "tif", "tiff", "gif", "bmp"].contains(ext) {
            texto = ManosDelAsistente.imagen(url).map { ManosDelAsistente.ocr($0) } ?? ""
        } else {
            texto = try iaTextoDeArchivo(ruta: url.path)
        }
        let t = partir(texto)
        guard !t.trozos.isEmpty else {
            throw ErrorNucleo.Argumento(detalle: "Este documento no tiene texto que se pueda leer.")
        }
        return t
    }

    /// Si de este fichero se puede hablar (los modelos 3D y los videos, no).
    static func seLee(_ url: URL) -> Bool {
        ["pdf", "txt", "md", "markdown", "csv", "tsv", "log", "json", "xml", "bc3", "png", "jpg", "jpeg", "heic", "webp",
         "tif", "tiff", "gif", "bmp", "doc", "docx", "docm", "odt", "rtf", "epub", "html", "htm", "ppt", "pptx", "pptm", "ppsx",
         "odp", "xls", "xlsx", "xlsm", "ods"].contains(url.pathExtension.lowercased())
    }
}
