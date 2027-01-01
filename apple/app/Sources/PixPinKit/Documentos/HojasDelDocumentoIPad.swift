// **Miniaturas**: todas las hojas de un documento a la vez, para ir a una o
// para reorganizarlas (el usuario, 23-dic: «agarrar una o varias hojas y
// moverlas a otra parte, quitar, marcarlas para no imprimir»).
//
// - Un toque va a la hoja. «Elegir» (como en Fotos) deja elegir varias.
// - Mantener pulsada una y arrastrarla la mueve; si esta entre las elegidas,
//   van todas juntas. Con muchas hojas, «Mover a…» dice el numero.
// - «No imprimir» se guarda al momento, y solo en este aparato.
// - Mover y quitar se guardan como **un PDF nuevo**, con lo anotado de cada
//   hoja: el de partida no se toca (nada que perder, y lo que viaja a otros
//   aparatos no se cruza de hoja).

import PDFKit
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

// MARK: - Las hojas que no se imprimen

/// Las marcadas «no imprimir», por documento, en este aparato.
enum HojasSinImprimir {
    private static let clave = "pindesk-hojas-sin-imprimir"

    /// El documento sin la carpeta de la app, que cambia al actualizarla.
    static func nombre(_ url: URL) -> String { url.pathComponents.suffix(3).joined(separator: "/") }

    /// `de`: cuantas hojas tiene ahora. Con otras (un texto con otra letra se
    /// parte distinto) lo marcado ya no vale.
    static func leer(_ url: URL, de hojas: Int, _ d: UserDefaults = .standard) -> Set<Int> {
        guard let v = (d.dictionary(forKey: clave) as? [String: [Int]])?[nombre(url)], v.first == hojas else { return [] }
        return Set(v.dropFirst())
    }

    static func guardar(_ url: URL, _ marcadas: Set<Int>, de hojas: Int, _ d: UserDefaults = .standard) {
        var t = d.dictionary(forKey: clave) as? [String: [Int]] ?? [:]
        t[nombre(url)] = marcadas.isEmpty ? nil : [hojas] + marcadas.sorted()
        d.set(t, forKey: clave)
    }

    /// `doc` sin las marcadas; `nil` si no queda ninguna.
    static func sinEllas(_ doc: PDFDocument, _ marcadas: Set<Int>) -> PDFDocument? {
        for i in marcadas.sorted(by: >) where i < doc.pageCount { doc.removePage(at: i) }
        return doc.pageCount > 0 ? doc : nil
    }
}

/// Un Word, un libro o un texto pasado a hojas de papel.
struct DocumentoEnHojas: Identifiable {
    let id = UUID()
    let pdf: URL
    let doc: PDFDocument
    let actual: Int
}

// MARK: - Lo que se va cambiando

@MainActor
final class ModeloDeHojas: ObservableObject {
    struct Estado: Equatable {
        /// Las hojas que quedan, por su numero de antes, en su orden.
        var orden: [Int]
        var sinImprimir: Set<Int>
    }

    @Published private(set) var estado: Estado
    @Published var elegidas: Set<Int> = []
    @Published var eligiendo = false {
        didSet { if !eligiendo { elegidas = [] } }
    }
    @Published var guardando = false
    @Published var fallo = false
    /// Las que se arrastran ahora.
    @Published var arrastradas: Set<Int> = []
    @Published private var pila: [Estado] = []
    private var alCogerlas: Estado?
    let hojas: Int
    private let documento: URL

    init(documento: URL, hojas: Int) {
        self.documento = documento
        self.hojas = hojas
        estado = Estado(orden: Array(0 ..< hojas), sinImprimir: HojasSinImprimir.leer(documento, de: hojas))
    }

    /// Si hay algo que guardar en un PDF nuevo.
    var hayCambios: Bool { estado.orden != Array(0 ..< hojas) }
    var sePuedeDeshacer: Bool { !pila.isEmpty }

    private func cambiar(_ nuevo: Estado, desde: Estado? = nil) {
        let antes = desde ?? estado
        guard nuevo != antes else { return }
        pila.append(antes)
        poner(nuevo)
    }

    private func poner(_ e: Estado) {
        if e.sinImprimir != estado.sinImprimir { HojasSinImprimir.guardar(documento, e.sinImprimir, de: hojas) }
        estado = e
        elegidas.formIntersection(e.orden)
    }

    func deshacer() {
        guard let e = pila.popLast() else { return }
        withAnimation { poner(e) }
    }

    func tocar(_ i: Int) {
        if elegidas.remove(i) == nil { elegidas.insert(i) }
    }

    func elegirTodas() { elegidas = elegidas.count == estado.orden.count ? [] : Set(estado.orden) }

    /// Quita las elegidas; siempre queda alguna.
    func quitar() {
        let quedan = estado.orden.filter { !elegidas.contains($0) }
        guard !quedan.isEmpty else { return }
        withAnimation { cambiar(Estado(orden: quedan, sinImprimir: estado.sinImprimir)) }
    }

    /// Si todas las elegidas ya estan marcadas, las desmarca.
    var yaSinImprimir: Bool { !elegidas.isEmpty && elegidas.isSubset(of: estado.sinImprimir) }

    func alternarImprimir() {
        var s = estado.sinImprimir
        if yaSinImprimir { s.subtract(elegidas) } else { s.formUnion(elegidas) }
        cambiar(Estado(orden: estado.orden, sinImprimir: s))
    }

    /// Las elegidas, juntas y en su orden, a partir del sitio `n` (desde 1).
    func mover(alSitio n: Int) {
        let o = Self.movidas(estado.orden, elegidas, alSitio: n - 1)
        withAnimation { cambiar(Estado(orden: o, sinImprimir: estado.sinImprimir)) }
    }

    nonisolated static func movidas(_ orden: [Int], _ cuales: Set<Int>, alSitio n: Int) -> [Int] {
        let van = orden.filter(cuales.contains)
        var o = orden.filter { !cuales.contains($0) }
        o.insert(contentsOf: van, at: min(max(n, 0), o.count))
        return o
    }

    // MARK: Arrastrar

    func coger(_ i: Int) {
        alCogerlas = estado
        arrastradas = elegidas.contains(i) ? elegidas : [i]
    }

    /// Lo arrastrado pasa por encima de `i`: se hace sitio ahi.
    func pasar(sobre i: Int) {
        guard !arrastradas.isEmpty, !arrastradas.contains(i),
              let a = estado.orden.firstIndex(of: i),
              let primera = estado.orden.firstIndex(where: arrastradas.contains) else { return }
        // Hacia delante quedan detras de `i`; hacia atras, delante.
        let antes = estado.orden[..<a].filter { !arrastradas.contains($0) }.count
        let o = Self.movidas(estado.orden, arrastradas, alSitio: primera < a ? antes + 1 : antes)
        withAnimation(.snappy(duration: 0.22)) { estado.orden = o }
    }

    func soltar() {
        arrastradas = []
        guard let antes = alCogerlas else { return }
        alCogerlas = nil
        cambiar(estado, desde: antes)
    }
}

// MARK: - Las miniaturas

/// Pinta cada hoja una vez, fuera del hilo principal.
@MainActor
final class PintorDeMiniaturas: ObservableObject {
    @Published private(set) var hechas: [Int: UIImage] = [:]
    private var pedidas: Set<Int> = []
    private let doc: PDFDocument
    private let tinta: (Int) -> LienzoLeido?
    private static let cola = DispatchQueue(label: "pindesk.miniaturas", qos: .userInitiated)

    init(_ doc: PDFDocument, tinta: @escaping (Int) -> LienzoLeido?) {
        self.doc = doc
        self.tinta = tinta
    }

    func pedir(_ i: Int) {
        guard pedidas.insert(i).inserted, let p = doc.page(at: i) else { return }
        let l = tinta(i)
        Self.cola.async {
            let foto = p.thumbnail(of: CGSize(width: 360, height: 480), for: .cropBox)
            DispatchQueue.main.async {
                MainActor.assumeIsolated { self.hechas[i] = l.map { Self.con($0, en: foto) } ?? foto }
            }
        }
    }

    /// La hoja con lo anotado encima.
    private static func con(_ l: LienzoLeido, en foto: UIImage) -> UIImage {
        guard !l.figuras.isEmpty, foto.size.width > 0 else { return foto }
        let f = UIGraphicsImageRendererFormat()
        f.scale = foto.scale
        return UIGraphicsImageRenderer(size: foto.size, format: f).image { c in
            foto.draw(at: .zero)
            let k = foto.size.width / GeometriaHoja.ancho
            c.cgContext.scaleBy(x: k, y: k)
            PintorTintaHoja(lienzo: l).pintar(en: c.cgContext, limites: CGRect(x: 0, y: 0, width: GeometriaHoja.ancho,
                                                                              height: foto.size.height / k))
        }
    }
}

// MARK: - La pantalla

struct HojasDelDocumento: View {
    @StateObject private var m: ModeloDeHojas
    @StateObject private var pintor: PintorDeMiniaturas
    let actual: Int
    /// Los marcadores de cada hoja, al lado de su numero.
    let marcas: [Int: [(emoji: String, nombre: String)]]
    let ir: (Int) -> Void
    /// Hace el PDF nuevo con ese orden y lo abre; `false` si no se pudo.
    let guardar: ([Int]) async -> Bool
    @Environment(\.dismiss) private var cerrar
    @State private var descartando = false
    @State private var moviendo = false
    @State private var sitio = ""

    /// `tinta`: lo anotado de una hoja (`nil` si ya va en el PDF).
    init(documento: URL, doc: PDFDocument, actual: Int, tinta: @escaping (Int) -> LienzoLeido? = { _ in nil },
         marcas: [MarcaDocumento] = [],
         ir: @escaping (Int) -> Void, guardar: @escaping ([Int]) async -> Bool) {
        _m = StateObject(wrappedValue: ModeloDeHojas(documento: documento, hojas: doc.pageCount))
        _pintor = StateObject(wrappedValue: PintorDeMiniaturas(doc, tinta: tinta))
        self.actual = actual
        self.marcas = Dictionary(grouping: marcas.filter { $0.y.isFinite && $0.y >= 0 }) { Int($0.y.rounded(.down)) }
            .mapValues { $0.map { NombreDeMarca.partes($0.emoji) } }
        self.ir = ir
        self.guardar = guardar
    }

    var body: some View {
        NavigationStack {
            ScrollViewReader { lector in
                ScrollView {
                    LazyVGrid(columns: [GridItem(.adaptive(minimum: 100, maximum: 170), spacing: 14)], spacing: 18) {
                        ForEach(Array(m.estado.orden.enumerated()), id: \.element) { n, i in hoja(i, n + 1) }
                    }
                    .padding(16)
                    // Soltar entre dos hojas tambien vale.
                    .onDrop(of: [.text], delegate: SueltaDeHojas(sobre: nil, m: m))
                }
                .background(Color(uiColor: .systemGroupedBackground))
                .onAppear { lector.scrollTo(actual, anchor: .center) }
            }
            .safeAreaInset(edge: .bottom, spacing: 0) { abajo }
            .navigationTitle(m.eligiendo ? (m.elegidas.isEmpty ? "Elige hojas" : "\(m.elegidas.count) elegidas") : "Hojas")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { barra }
        }
        .disabled(m.guardando)
        .overlay { if m.guardando { ProgressView("Guardando…").padding(24).cristal(RoundedRectangle(cornerRadius: 18)) } }
        .interactiveDismissDisabled(m.hayCambios || m.guardando)
        .alert("No se pudo guardar", isPresented: $m.fallo) {
            Button("Vale", role: .cancel) {}
        } message: {
            Text("El documento original sigue como estaba.")
        }
        .alert("Mover a…", isPresented: $moviendo) {
            TextField("Sitio (1–\(m.estado.orden.count))", text: $sitio).keyboardType(.numberPad)
            Button("Mover") { if let n = Int(sitio) { m.mover(alSitio: n) } }
            Button("Cancelar", role: .cancel) {}
        } message: {
            Text("El número de hoja que tendrá \(m.elegidas.count == 1 ? "la elegida" : "la primera de las elegidas").")
        }
    }

    // MARK: Arriba

    @ToolbarContentBuilder private var barra: some ToolbarContent {
        ToolbarItem(placement: .cancellationAction) {
            Button(m.hayCambios ? "Cancelar" : "Cerrar") {
                if m.hayCambios { descartando = true } else { cerrar() }
            }
            .confirmationDialog("¿Descartar los cambios?", isPresented: $descartando, titleVisibility: .visible) {
                Button("Descartar", role: .destructive) { cerrar() }
                Button("Seguir", role: .cancel) {}
            }
        }
        if m.sePuedeDeshacer {
            ToolbarItem(placement: .primaryAction) {
                Button { m.deshacer() } label: { Label("Deshacer", systemImage: "arrow.uturn.backward") }
            }
        }
        ToolbarItem(placement: .primaryAction) {
            Button(m.eligiendo ? "Listo" : "Elegir") { withAnimation { m.eligiendo.toggle() } }
        }
    }

    // MARK: Una hoja

    private func hoja(_ i: Int, _ n: Int) -> some View {
        let elegida = m.elegidas.contains(i), fuera = m.estado.sinImprimir.contains(i)
        return VStack(spacing: 6) {
            Group {
                if let f = pintor.hechas[i] {
                    Image(uiImage: f).resizable().scaledToFit()
                } else {
                    Color(uiColor: .secondarySystemGroupedBackground).aspectRatio(0.72, contentMode: .fit)
                        .overlay { ProgressView() }
                }
            }
            .opacity(fuera ? 0.45 : 1)
            .clipShape(RoundedRectangle(cornerRadius: 6))
            .overlay {
                RoundedRectangle(cornerRadius: 6)
                    .strokeBorder(elegida ? Paleta.v2.acento : Color.primary.opacity(0.12), lineWidth: elegida ? 3 : 0.5)
            }
            .overlay(alignment: .topTrailing) {
                if m.eligiendo {
                    Image(systemName: elegida ? "checkmark.circle.fill" : "circle")
                        .font(.title3).symbolRenderingMode(.palette)
                        .foregroundStyle(elegida ? Color.white : Color.gray, elegida ? Paleta.v2.acento : Color.clear)
                        .background(elegida ? Color.clear : Color.white.opacity(0.7), in: Circle())
                        .padding(6)
                }
            }
            .overlay {
                if fuera {
                    Label("No se imprime", systemImage: "printer.slash")
                        .labelStyle(.iconOnly).font(.title2).foregroundStyle(.white)
                        .padding(10).background(.black.opacity(0.6), in: Circle())
                }
            }
            .shadow(color: .black.opacity(0.12), radius: 3, y: 1)
            Text("\(n)")
                .font(.footnote.weight(i == actual ? .bold : .regular)).monospacedDigit()
                .foregroundStyle(i == actual ? Color.white : Color.secondary)
                .padding(.horizontal, 8).padding(.vertical, 2)
                .background(i == actual ? Paleta.v2.acento : Color.clear, in: Capsule())
            ForEach(Array((marcas[i] ?? []).prefix(3).enumerated()), id: \.offset) { _, x in
                Text(x.nombre.isEmpty ? x.emoji : "\(x.emoji) \(x.nombre)")
                    .font(.caption2).foregroundStyle(.secondary).lineLimit(1)
            }
        }
        .frame(maxWidth: .infinity)
        .opacity(m.arrastradas.contains(i) ? 0.35 : 1)
        .contentShape(Rectangle())
        .id(i)
        .onAppear { pintor.pedir(i) }
        .onTapGesture {
            if m.eligiendo {
                m.tocar(i)
            } else if m.hayCambios {
                // Con algo sin guardar no se sale por un toque: se elige.
                m.eligiendo = true
                m.tocar(i)
            } else {
                ir(i)
                cerrar()
            }
        }
        .onDrag {
            m.coger(i)
            return NSItemProvider(object: "\(i)" as NSString)
        }
        .onDrop(of: [.text], delegate: SueltaDeHojas(sobre: i, m: m))
        .accessibilityElement(children: .ignore)
        .accessibilityLabel("Hoja \(n)" + (fuera ? ", no se imprime" : ""))
        .accessibilityAddTraits(elegida ? [.isButton, .isSelected] : .isButton)
    }

    // MARK: Abajo

    @ViewBuilder private var abajo: some View {
        VStack(spacing: 10) {
            if m.eligiendo {
                HStack(spacing: 0) {
                    accion(m.elegidas.count == m.estado.orden.count ? "Ninguna" : "Todas", "checklist", vale: true) { m.elegirTodas() }
                    accion("Mover a…", "arrow.left.arrow.right") {
                        sitio = ""
                        moviendo = true
                    }
                    accion(m.yaSinImprimir ? "Sí imprimir" : "No imprimir", m.yaSinImprimir ? "printer" : "printer.dotmatrix") {
                        m.alternarImprimir()
                    }
                    accion("Quitar", "trash", color: .red, vale: !m.elegidas.isEmpty && m.elegidas.count < m.estado.orden.count) {
                        m.quitar()
                    }
                }
            } else if !m.hayCambios {
                Text("Toca una hoja para ir a ella. Mantén pulsada una y arrástrala para moverla.")
                    .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center)
            }
            if m.hayCambios {
                Button {
                    m.guardando = true
                    Task {
                        let bien = await guardar(m.estado.orden)
                        m.guardando = false
                        if bien { cerrar() } else { m.fallo = true }
                    }
                } label: {
                    Text("Guardar como PDF nuevo").fontWeight(.semibold).frame(maxWidth: .infinity)
                }
                .buttonStyle(.borderedProminent)
                .controlSize(.large)
                Text("El original no se toca.").font(.caption).foregroundStyle(.secondary)
            }
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
        .frame(maxWidth: .infinity)
        .background(.bar)
    }

    private func accion(_ nombre: String, _ icono: String, color: Color = Paleta.v2.acento, vale: Bool? = nil,
                        _ hacer: @escaping () -> Void) -> some View {
        let si = vale ?? !m.elegidas.isEmpty
        return Button(action: hacer) {
            VStack(spacing: 4) {
                Image(systemName: icono).font(.title3).frame(height: 24)
                Text(nombre).font(.caption).lineLimit(1).minimumScaleFactor(0.8)
            }
            .foregroundStyle(si ? color : Color.secondary.opacity(0.5))
            .frame(maxWidth: .infinity, minHeight: 44)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!si)
    }
}

/// Soltar (o pasar por encima) con hojas en la mano.
private struct SueltaDeHojas: DropDelegate {
    let sobre: Int?
    let m: ModeloDeHojas

    func validateDrop(info: DropInfo) -> Bool { MainActor.assumeIsolated { !m.arrastradas.isEmpty } }

    func dropEntered(info: DropInfo) {
        MainActor.assumeIsolated { if let sobre { m.pasar(sobre: sobre) } }
    }

    func dropUpdated(info: DropInfo) -> DropProposal? { DropProposal(operation: .move) }

    func performDrop(info: DropInfo) -> Bool {
        MainActor.assumeIsolated { m.soltar() }
        return true
    }
}

// MARK: - Guardar

/// **El PDF nuevo**: en el chat del documento, si es de uno, o junto a el.
@MainActor
enum GuardarHojas {
    /// `nombre (reorganizado).pdf`, en una carpeta temporal.
    static func temporal(_ nombre: String) -> URL? {
        let dir = FileManager.default.temporaryDirectory.appendingPathComponent("anotado-\(UUID().uuidString)")
        guard (try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)) != nil else { return nil }
        let limpio = nombre.replacingOccurrences(of: " (reorganizado)", with: "")
        return dir.appendingPathComponent("\(limpio) (reorganizado).pdf")
    }

    /// Las hojas `orden` de `doc` en `salida`: con el nucleo si es un PDF del
    /// disco (como estan); si no, con PDFKit.
    static func escribir(_ doc: PDFDocument, pdf: URL?, orden: [Int], en salida: URL) async -> Bool {
        if let pdf {
            let (a, b, o) = (pdf.path, salida.path, orden.map(UInt32.init))
            if await Task.detached(priority: .userInitiated, operation: { reorganizarPdf(origen: a, destino: b, orden: o) }).value,
               PDFDocument(url: salida)?.pageCount == orden.count { return true }
        }
        let nuevo = PDFDocument()
        for i in orden {
            guard let p = doc.page(at: i)?.copy() as? PDFPage else { return false }
            nuevo.insert(p, at: nuevo.pageCount)
        }
        return nuevo.write(to: salida)
    }

    /// Mete `salida` en su sitio. Devuelve donde quedo y su mensaje.
    static func colocar(_ salida: URL, junto documento: URL, chat: String?) async -> (URL, MensajeChat?)? {
        defer { SalidaDocumentoIPad.olvidar(salida) }
        if let chat, let almacen = HacerPedidos.compartidos.almacenDeLaApp {
            guard let m = await almacen.adjuntar(urls: [salida], en: chat).first, let r = m.ruta,
                  let u = await almacen.url(deRuta: r, en: chat) else { return nil }
            return (u, m)
        }
        let dir = documento.deletingLastPathComponent()
        let usados = Set((try? FileManager.default.contentsOfDirectory(atPath: dir.path)) ?? [])
        let u = dir.appendingPathComponent(BuzonCompartido.nombreLibre(salida.lastPathComponent, usados: usados))
        return (try? FileManager.default.copyItem(at: salida, to: u)) != nil ? (u, nil) : nil
    }

    /// Lo abre en lugar del de antes, cuando la pantalla ya se cerro.
    static func abrir(_ u: URL, chat: String?, mensaje: MensajeChat?) {
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
            Navegacion.compartida.visor = nil
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.6) {
                Navegacion.compartida.abrirFichero(u, titulo: mensaje?.nombre ?? u.lastPathComponent, chat: chat, mensaje: mensaje)
            }
        }
    }

    /// Los marcos de imprimir, cada uno en su hoja nueva.
    nonisolated static func marcos(_ m: [MarcoDoc], de viejas: HojasDelLector, a nuevas: HojasDelLector, orden: [Int]) -> [MarcoDoc] {
        m.compactMap { m in
            guard m.caja.count == 4 else { return nil }
            let i = viejas.hoja(de: CGFloat(min(m.caja[1], m.caja[3])))
            guard let n = orden.firstIndex(of: i), nuevas.arriba.indices.contains(n), viejas.arriba.indices.contains(i) else { return nil }
            var otro = m
            let d = Double(nuevas.arriba[n] - viejas.arriba[i])
            otro.caja[1] += d
            otro.caja[3] += d
            return otro
        }
    }
}
