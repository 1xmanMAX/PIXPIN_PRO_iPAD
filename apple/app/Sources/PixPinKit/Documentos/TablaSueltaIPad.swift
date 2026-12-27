// **Un CSV o un TSV suelto** (fuera de un chat): la tabla para ver, con la
// cara de la hoja de calculo (letras de columna, numeros de fila, la
// rejilla), buscar y compartir. Sin chat no hay donde guardar sus tablas,
// asi que no se edita (como el pin de hoja de Windows al abrir un fichero
// que no es del chat). La rejilla es perezosa: solo existen las filas que
// se ven.

import SwiftUI
import UIKit

/// Leer un CSV o un TSV (RFC 4180: comillas, comillas dobladas, saltos de
/// renglon dentro de las comillas). Pura: se prueba sola.
enum TablaCsv {
    /// El separador: el TSV, tabulador; el CSV, el que mas sale en el primer
    /// renglon de `,` y `;` (el de Excel en espanol).
    static func separador(de texto: Substring, ext: String) -> Character {
        if ext == "tsv" { return "\t" }
        let primero = texto.prefix { $0 != "\n" && $0 != "\r" && $0 != "\r\n" }
        let comas = primero.filter { $0 == "," }.count
        let puntos = primero.filter { $0 == ";" }.count
        let tabs = primero.filter { $0 == "\t" }.count
        if tabs > max(comas, puntos) { return "\t" }
        return puntos > comas ? ";" : ","
    }

    /// Las filas con sus celdas. `tope`: cuantas filas como mucho.
    static func leer(_ texto: String, separador sep: Character, tope: Int = 200_000) -> [[String]] {
        var filas: [[String]] = []
        var fila: [String] = []
        var celda = ""
        var entreComillas = false
        var i = texto.startIndex
        while i < texto.endIndex {
            let c = texto[i]
            if entreComillas {
                if c == "\"" {
                    let j = texto.index(after: i)
                    if j < texto.endIndex, texto[j] == "\"" {
                        celda.append("\"")
                        i = j
                    } else {
                        entreComillas = false
                    }
                } else {
                    celda.append(c)
                }
            } else if c == "\"" && celda.isEmpty {
                entreComillas = true
            } else if c == sep {
                fila.append(celda)
                celda = ""
            } else if c == "\n" || c == "\r\n" || c == "\r" {
                fila.append(celda)
                celda = ""
                filas.append(fila)
                fila = []
                if filas.count >= tope { return filas }
            } else {
                celda.append(c)
            }
            i = texto.index(after: i)
        }
        if !celda.isEmpty || !fila.isEmpty {
            fila.append(celda)
            filas.append(fila)
        }
        return filas
    }
}

struct TablaSueltaIPad: View {
    let url: URL
    let titulo: String
    @State private var filas: [[String]]?
    @State private var fallo = false
    @State private var buscando = ""
    @StateObject private var buscador = BuscarEnElVisor()
    @StateObject private var quietud = QuietudDelVisor()
    @StateObject private var acercar = AcercarRejilla()
    @ObservedObject private var noche = ModoNoche.compartido

    private static let altoFila: CGFloat = 30
    private static let anchoNumeros: CGFloat = 52

    var body: some View {
        Group {
            if let filas {
                rejilla(filas)
            } else if fallo {
                Label("No se puede leer este archivo.", systemImage: "exclamationmark.triangle")
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                ProgressView().frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .modifier(BarrasDeFilas(quietud: quietud) {
            // Exportar el original, que abre tambien con otra app.
            BarraVisorIPad(tipo: "Hoja de cálculo", icono: "tablecells", titulo: titulo,
                           archivo: url.lastPathComponent) {
                Button { buscador.abrir() } label: { IconoDeBarra("magnifyingglass") }
                    .keyboardShortcut("f", modifiers: .command)
                    .accessibilityLabel("Buscar")
                BotonCompartirArchivo(url: url)
            }
            .conBuscador(buscador)
        })
        .onAppear {
            buscador.invitacion = "Buscar en la tabla"
            buscador.alAbrir = { quietud.buscando = true }
            // Se ensenan solo las filas que lo tienen, y cuantas son.
            buscador.alBuscar = { q in
                buscando = q
                if !q.isEmpty, let filas { buscador.decir(visibles(filas).count, 0) }
            }
            buscador.alCerrar = {
                buscando = ""
                quietud.buscando = false
            }
        }
        .task {
            let url = self.url
            let leidas = await Task.detached(priority: .userInitiated) { () -> [[String]]? in
                guard let d = try? Data(contentsOf: url) else { return nil }
                guard let t = String(data: d, encoding: .utf8) ?? String(data: d, encoding: .isoLatin1) else { return nil }
                let limpio = t.hasPrefix("\u{FEFF}") ? String(t.dropFirst()) : t
                let sep = TablaCsv.separador(de: Substring(limpio), ext: url.pathExtension.lowercased())
                return TablaCsv.leer(limpio, separador: sep)
            }.value
            if let leidas { filas = leidas } else { fallo = true }
        }
    }

    /// Las filas que se ensenan (con su numero de verdad): todas, o las que
    /// tienen lo buscado.
    private func visibles(_ filas: [[String]]) -> [(Int, [String])] {
        let q = buscando.trimmingCharacters(in: .whitespaces)
        let todas = filas.enumerated().map { ($0.offset, $0.element) }
        guard !q.isEmpty else { return todas }
        return todas.filter { _, f in f.contains { $0.range(of: q, options: [.caseInsensitive, .diacriticInsensitive]) != nil } }
    }

    private func anchos(_ filas: [[String]]) -> [CGFloat] {
        let columnas = filas.prefix(500).map(\.count).max() ?? 0
        var v = [CGFloat](repeating: 70, count: columnas)
        for f in filas.prefix(300) {
            for (i, c) in f.enumerated() where i < columnas {
                v[i] = min(max(v[i], CGFloat(c.count) * 8 + 16), 320)
            }
        }
        return v
    }

    private func rejilla(_ filas: [[String]]) -> some View {
        let w = anchos(filas)
        let lineas = Color.primary.opacity(0.12), z = acercar.zoom
        let numeros = TablaSueltaIPad.anchoNumeros * z, alto = TablaSueltaIPad.altoFila * z
        return ScrollView([.horizontal, .vertical]) {
            LazyVStack(alignment: .leading, spacing: 0, pinnedViews: [.sectionHeaders]) {
                Section {
                    ForEach(visibles(filas), id: \.0) { n, f in
                        HStack(spacing: 0) {
                            Text("\(n + 1)").font(.system(size: 12 * z).monospacedDigit()).lineLimit(1).foregroundStyle(.secondary)
                                .frame(width: numeros, height: alto)
                                .background(Color(uiColor: .secondarySystemBackground))
                            ForEach(0 ..< w.count, id: \.self) { i in
                                let texto = i < f.count ? f[i] : ""
                                Text(texto)
                                    .font(.system(size: 14 * z))
                                    .lineLimit(1)
                                    .frame(width: w[i] * z, height: alto,
                                           alignment: Double(texto.replacingOccurrences(of: ",", with: ".")) != nil
                                               ? .trailing : .leading)
                                    .padding(.horizontal, 4 * z)
                                    .overlay(Rectangle().stroke(lineas, lineWidth: 0.5))
                                    .textSelection(.enabled)
                            }
                        }
                    }
                } header: {
                    HStack(spacing: 0) {
                        Color(uiColor: .secondarySystemBackground)
                            .frame(width: numeros, height: alto)
                        ForEach(0 ..< w.count, id: \.self) { i in
                            Text(letrasDeColumna(i)).font(.system(size: 12 * z, weight: .semibold)).foregroundStyle(.secondary)
                                .frame(width: (w[i] + 8) * z, height: alto)
                                .background(Color(uiColor: .secondarySystemBackground))
                                .overlay(Rectangle().stroke(lineas, lineWidth: 0.5))
                        }
                    }
                }
            }
            .background(alignment: .topLeading) { VigilaElDesplazador(quietud: quietud) }
            .background(alignment: .topLeading) {
                DaElDesplazador { s in
                    acercar.alPellizcar = { [weak q = quietud] g in q?.mueve(g) }
                    acercar.enganchar(s)
                }
            }
        }
        .overlay { LetreroDeAumento(acercar: acercar) }
        .background(Color(uiColor: TonoDelVisor.papel).ignoresSafeArea())
        .modifier(NocheDelVisor(activo: noche.activo))
    }
}
