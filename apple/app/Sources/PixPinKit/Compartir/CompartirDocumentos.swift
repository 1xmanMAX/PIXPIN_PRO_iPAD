// **Compartir desde los visores**: un PDF, un Word, un libro, un Excel, un
// plano o un modelo, con la misma hoja que el chat (el usuario, 23-dic:
// «uno de los formatos mas importantes es el HTML»; en Android y Windows todos
// los visores usan ya la hoja comun).
//
// La **pagina web** de cada cosa es la buena, la del nucleo
// (`documento_web.rs`, de Windows): el PDF en lineas nitidas con su texto, el
// Word y los libros como texto de verdad, el Excel como tabla que calcula, y
// el plano que se mueve y se acerca. Lo anotado va o no va, con el
// interruptor «Con anotaciones».

import PDFKit
import PixPinCore
import SwiftUI
import UIKit

/// Pinta las hojas de un PDF que no se pueden mandar como lineas (los
/// escaneos). Lo llama el nucleo, fuera del hilo principal.
final class FotosDePdf: FotoDeHoja, @unchecked Sendable {
    private let doc: PDFDocument?

    init(_ url: URL) { doc = PDFDocument(url: url) }

    func foto(pagina: UInt32, ancho: UInt32) -> Data? {
        guard let p = doc?.page(at: Int(pagina)) else { return nil }
        let caja = p.bounds(for: .cropBox)
        let tumbada = p.rotation % 180 != 0
        let (w, h) = tumbada ? (caja.height, caja.width) : (caja.width, caja.height)
        guard w > 0, h > 0 else { return nil }
        let k = CGFloat(ancho) / w
        let f = UIGraphicsImageRendererFormat()
        f.scale = 1
        f.opaque = true
        return UIGraphicsImageRenderer(size: CGSize(width: CGFloat(ancho), height: (h * k).rounded()), format: f)
            .jpegData(withCompressionQuality: 0.72) { c in
                UIColor.white.setFill()
                c.fill(CGRect(x: 0, y: 0, width: CGFloat(ancho), height: h * k))
                c.cgContext.translateBy(x: 0, y: h * k)
                c.cgContext.scaleBy(x: k, y: -k)
                p.draw(with: .cropBox, to: c.cgContext)
            }
    }
}

extension PrepararCompartir {
    /// La pagina web de las hojas marcadas de un PDF (`claves`: «…|p3»).
    static func webDePdf(_ p: PreparadoCompartir, _ url: URL, anotado: Bool, nucleo: Nucleo) {
        let titulo = p.titulo, base = p.base
        p.webDePaginas = { claves, carpeta in
            let hojas = claves.compactMap { c in c.split(separator: "|").last.flatMap { UInt32($0.dropFirst()) }.map { $0 - 1 } }
            let (ruta, salida) = (url.path, carpeta.appendingPathComponent(base).appendingPathExtension("html"))
            try await Task.detached(priority: .userInitiated) {
                let html = try nucleo.webDePdf(documento: ruta, titulo: titulo, paginas: hojas, anotado: anotado,
                                               fotos: FotosDePdf(url))
                try Data(html.utf8).write(to: salida, options: .atomic)
            }.value
            return [salida]
        }
    }

    /// La pagina web de un Word, un libro o un texto.
    static func webDeTexto(_ p: PreparadoCompartir, _ url: URL, anotado: Bool, maqueta: MaquetaReflujo?, nucleo: Nucleo) {
        let (titulo, ruta) = (p.titulo, url.path)
        p.extras.append(ExtraCompartir(
            formato: FormatoCompartir(id: IdFormato.web, nombre: "HTML", cuantas: .ninguna, simbolo: "globe"),
            que: .escrito(nombre: "\(p.base).html") {
                try await Task.detached(priority: .userInitiated) {
                    Data(try nucleo.webDeTexto(documento: ruta, titulo: titulo, anotado: anotado, maqueta: maqueta).utf8)
                }.value
            }))
    }

    /// La pagina web de un libro de Excel, con lo editado.
    static func webDeLibro(_ p: PreparadoCompartir, _ hoja: HojaDeCalculo) {
        let titulo = p.titulo
        p.extras.append(ExtraCompartir(
            formato: FormatoCompartir(id: IdFormato.web, nombre: "HTML", cuantas: .ninguna, simbolo: "globe"),
            que: .escrito(nombre: "\(p.base).html") {
                try await Task.detached(priority: .userInitiated) { Data(try hoja.comoWeb(titulo: titulo).utf8) }.value
            }))
    }

    /// **Un archivo solo, desde el chat**: su pagina web de verdad y, de un
    /// documento, sus paginas. Lo que ya trae la hoja (un PDF, una foto) no
    /// cambia.
    static func anadirArchivo(_ p: PreparadoCompartir, _ url: URL, nucleo: Nucleo) async {
        let ruta = url.path
        switch TiposDeDocumento.clase(de: url) {
        case .pdf:
            webDePdf(p, url, anotado: true, nucleo: nucleo)
        case .officePaginado where !["pptx", "pptm", "potx", "potm", "ppsx", "ppsm"].contains(url.pathExtension.lowercased()):
            webDeTexto(p, url, anotado: true, maqueta: nil, nucleo: nucleo)
        default:
            let ext = url.pathExtension.lowercased()
            if ["epub", "md", "markdown", "txt"].contains(ext) {
                webDeTexto(p, url, anotado: true, maqueta: nil, nucleo: nucleo)
            } else if VisorDeDocumento.libros.contains(ext) {
                let hoja = await Task.detached(priority: .userInitiated) { try? nucleo.abrirLibro(ruta: ruta) }.value
                if let hoja { webDeLibro(p, hoja) }
            } else if ["dwg", "dxf"].contains(ext) {
                p.extras.append(ExtraCompartir(
                    formato: FormatoCompartir(id: IdFormato.web, nombre: "HTML", cuantas: .ninguna, simbolo: "globe"),
                    que: .escrito(nombre: "\(p.base).html") {
                        try await Task.detached(priority: .userInitiated) {
                            let plano = try nucleo.abrirPlano(ruta: ruta)
                            return Data(try plano.paginaWeb(anotado: AnotadoPlano(cotas: [], marcos: []), claro: true).utf8)
                        }.value
                    }))
            }
        }
    }

    /// El proyecto del chat donde vive lo compartido, entero.
    static func anadirProyecto(_ p: PreparadoCompartir, chat: String?) {
        guard let chat, let almacen = HacerPedidos.compartidos.almacenDeLaApp,
              let ficha = almacen.chats.first(where: { $0.id == chat }) else { return }
        p.extras.append(paquete(almacen, [ficha], id: IdFormato.pixpin, nombre: ".pindesk"))
    }

    /// Un texto entero, como `.txt`.
    static func anadirTextoEntero(_ p: PreparadoCompartir, _ texto: @escaping @MainActor () -> String?) {
        p.extras.append(ExtraCompartir(
            formato: FormatoCompartir(id: IdFormato.texto, nombre: "Texto", cuantas: .ninguna, simbolo: "text.alignleft"),
            que: .escrito(nombre: "\(p.base).txt") {
                guard let t = texto()?.trimmingCharacters(in: .whitespacesAndNewlines), !t.isEmpty else { throw ErrorCompartir.nada }
                return Data(t.utf8)
            }))
    }
}

// MARK: - El lector de PDF

extension ControladorLectorIPad {
    /// Lo que se comparte del documento, con lo anotado o limpio.
    func paraCompartir(anotado: Bool, chat: String?) -> PreparadoCompartir {
        let titulo = (modelo.nombre as NSString).deletingPathExtension
        let p = PreparadoCompartir(titulo: titulo.isEmpty ? url.deletingPathExtension().lastPathComponent : titulo)
        let esPdf = TiposDeDocumento.clase(de: url) == .pdf
        // Lo anotado va pintado en las hojas; el fichero vive lo que la hoja.
        let pintado = anotado && hayTinta ? pdfConTinta() : nil
        if let pintado {
            PrepararCompartir.anadirPdf(p, pintado, clave: "v")
        } else if esPdf {
            PrepararCompartir.anadirPdf(p, url, clave: "v")
        } else if let d = vistaPDF.document?.dataRepresentation(), let u = GuardarHojas.temporal(p.titulo),
                  (try? d.write(to: u)) != nil {
            PrepararCompartir.anadirPdf(p, u, clave: "v")
            PrepararCompartir.webDePdf(p, u, anotado: false, nucleo: nucleo)
        }
        if esPdf {
            PrepararCompartir.webDePdf(p, url, anotado: anotado, nucleo: nucleo)
        } else if let pintado {
            PrepararCompartir.webDePdf(p, pintado, anotado: false, nucleo: nucleo)
        }
        // Un escaneo no tiene texto que dar: se mira en las primeras hojas.
        if let doc = vistaPDF.document, (0 ..< min(3, doc.pageCount)).contains(where: {
            !(doc.page(at: $0)?.string ?? "").trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
        }) {
            PrepararCompartir.anadirTextoEntero(p) { doc.string }
        }
        PrepararCompartir.anadirOriginales(p, [url])
        PrepararCompartir.anadirProyecto(p, chat: chat)
        p.formatoInicial = IdFormato.web
        if hayTinta || !modelo.marcas.isEmpty {
            p.conAnotaciones = anotado
            p.otraVersion = { [weak self] si in self?.paraCompartir(anotado: si, chat: chat) }
        }
        return p
    }

    /// ⇧⌘S: la hoja de compartir de toda la app.
    func compartir(chat: String?) {
        // Lo descifrado de un archivo con contrasena no sale (`ConClaveIPad`).
        if ConClave.noDeja(url) { return }
        // La pagina web lee la tinta del disco: lo ultimo, antes.
        guardarTodoYa { [weak self] in
            guard let self else { return }
            HojaCompartir.abrir(self.paraCompartir(anotado: true, chat: chat))
        }
    }
}

// MARK: - Word, libros y textos

extension ControladorReflujoIPad {
    func paraCompartir(anotado: Bool, chat: String?) -> PreparadoCompartir {
        let titulo = (modelo.nombre as NSString).deletingPathExtension
        let p = PreparadoCompartir(titulo: titulo.isEmpty ? "Documento" : titulo)
        if let u = pdf(conTinta: anotado) { PrepararCompartir.anadirPdf(p, u, clave: "v") }
        PrepararCompartir.webDeTexto(p, url, anotado: anotado, maqueta: maqueta, nucleo: nucleo)
        if let m = maqueta {
            PrepararCompartir.anadirTextoEntero(p) { m.colocados.map(\.texto).filter { !$0.isEmpty }.joined(separator: "\n\n") }
        }
        PrepararCompartir.anadirOriginales(p, [url])
        PrepararCompartir.anadirProyecto(p, chat: chat)
        p.formatoInicial = IdFormato.web
        if hayAnotado {
            p.conAnotaciones = anotado
            p.otraVersion = { [weak self] si in self?.paraCompartir(anotado: si, chat: chat) }
        }
        return p
    }

    func compartir(chat: String?) {
        if ConClave.noDeja(url) { return }
        guardarTodoYa { [weak self] in
            guard let self else { return }
            HojaCompartir.abrir(self.paraCompartir(anotado: true, chat: chat))
        }
    }
}

// MARK: - Excel

extension ControladorTintaHoja {
    /// **La hoja que se ve, en paginas**: lo escrito, a lo ancho del papel.
    func paginasDePapel() -> [CGRect] {
        guard let h = hoja else { return [] }
        let t = h.hoja.tamano()
        guard t.count == 2, t[0] > 0, t[1] > 0 else { return [] }
        let columnas = min(Int(t[0]), h.columnas), filas = min(Int(t[1]), h.filas)
        let ancho = max(h.izquierda(columnas - 1) + h.ancho(columnas - 1) - h.izquierda(0), 240)
        // Tumbado si es ancho: A4, con las filas enteras.
        let forma: CGFloat = ancho > 900 ? 210.0 / 297.0 : 297.0 / 210.0
        let porHoja = max(Int(ancho * forma / ModeloHojaIPad.altoFila), 8)
        return stride(from: 0, to: filas, by: porHoja).map { f in
            CGRect(x: h.izquierda(0), y: 26 + CGFloat(f) * ModeloHojaIPad.altoFila, width: ancho,
                   height: CGFloat(min(porHoja, filas - f)) * ModeloHojaIPad.altoFila)
        }
    }

    /// Una pagina de la hoja: sus celdas, sus graficos y lo anotado.
    func pieza(_ caja: CGRect, _ n: Int) -> PiezaCompartir? {
        guard let h = hoja else { return nil }
        let l = tintaParaElPapel
        var p = PiezaCompartir(
            pagina: PaginaCompartir(clave: "h|p\(n)", nombre: "Página \(n)", detalle: ""),
            tamano: caja.size,
            pintar: { [weak self] ctx, destino in
                guard let self else { return }
                ctx.saveGState()
                ctx.translateBy(x: destino.minX, y: destino.minY)
                ctx.scaleBy(x: destino.width / caja.width, y: destino.height / caja.height)
                ctx.saveGState()
                // `ImageRenderer` pinta con la Y hacia arriba.
                ctx.translateBy(x: 0, y: caja.height)
                ctx.scaleBy(x: 1, y: -1)
                let pinta = ImageRenderer(content: TrozoDeHoja(modelo: h, tinta: self, caja: caja))
                pinta.proposedSize = ProposedViewSize(caja.size)
                pinta.render { _, dibujar in dibujar(ctx) }
                ctx.restoreGState()
                if let l {
                    ctx.translateBy(x: -caja.minX, y: -caja.minY)
                    ctx.clip(to: caja)
                    PintorTintaHoja(lienzo: l).pintar(en: ctx, limites: caja)
                }
                ctx.restoreGState()
            },
            svg: { nil })
        let copia = p
        p.svg = {
            guard let img = PreparadoCompartir.imagen(copia, opaca: true),
                  let jpg = PreparadoCompartir.codificar(img, .jpeg) else { return nil }
            return PiezasCompartir.svgDeImagen(jpg, mime: "image/jpeg", tamano: caja.size)
        }
        return p
    }
}

// MARK: - Los planos

extension VisorPlano {
    /// **Exportar el plano**: la hoja comun, con sus formatos propios (el HTML
    /// se mueve y se acerca).
    func compartir() {
        guard datos != nil else { return }
        conLoAnotado { [weak self] in
            guard let self else { return }
            let p = PreparadoCompartir(titulo: ExportarPlanoIPad.base(self.titulo))
            let ids: [ExportarPlanoIPad.Formato: (String, String)] = [
                .html: (IdFormato.web, "HTML"), .pdf: (IdFormato.pdf, "PDF"), .png: (IdFormato.png, "PNG"),
                .jpg: (IdFormato.jpg, "JPG"), .dxf: ("dxf", "DXF"), .original: (IdFormato.original, "Original"),
            ]
            for f in self.formatosDeExportar {
                guard let (id, nombre) = ids[f] else { continue }
                p.extras.append(ExtraCompartir(
                    formato: FormatoCompartir(id: id, nombre: nombre, cuantas: .ninguna, simbolo: f.simbolo),
                    que: .lote { [weak self] carpeta in await self?.hacer(f, en: carpeta) ?? [] }))
            }
            p.formatoInicial = IdFormato.web
            HojaCompartir.abrir(p)
        }
    }
}
