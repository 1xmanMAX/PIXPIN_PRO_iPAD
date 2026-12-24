// **«Mías»: las figuras propias y la foto** (Windows cb9ffa39 y 72a42b25,
// Android 9d8453b7 y 4813c2ee, Mac 426659a y 5596836): en el panel de
// piezas del lienzo, las figuras de `figuras-propias/` (viajan con la
// sincro), añadir una de un archivo, del portapapeles o soltada encima, y
// «Foto» para poner una foto derecha y reducida. Lo que llega con
// transparencia se guarda tal cual; lo opaco abre el taller (recortar,
// rodear, quitar el fondo, solo las líneas, el pincel). Tocar una la pone
// como imagen; mantenerla pulsada la borra. Lo decide el núcleo
// (`figuras_propias.rs`).

import PhotosUI
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers

struct SeccionMias: View {
    @ObservedObject var modelo: ModeloEditorLienzo
    @State private var figuras: [FiguraPropia] = []
    @State private var taller: ImagenDelTaller?
    @State private var aviso: String?
    @State private var soltando = false
    @State private var eligiendoArchivo = false
    @State private var foto: PhotosPickerItem?
    @State private var hayImagenCopiada = UIPasteboard.general.hasImages

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack {
                Button(Lengua.t("figp-anadir")) { eligiendoArchivo = true }
                PhotosPicker(selection: $foto, matching: .images) { Text(Lengua.t("figp-foto")) }
            }
            .buttonStyle(.bordered)
            botonPegar
            if let aviso { Text(aviso).font(.caption).foregroundStyle(.secondary) }
            if figuras.isEmpty {
                Text(Lengua.t("figp-vacia")).font(.caption2).foregroundStyle(.secondary)
            }
            rejilla
            Text("Toca una para ponerla. Mantenla pulsada para compartirla o borrarla.").font(.caption2).foregroundStyle(.secondary)
        }
        .padding(4)
        .background(soltando ? Color.accentColor.opacity(0.12) : .clear, in: RoundedRectangle(cornerRadius: 8))
        .onDrop(of: [.fileURL, .image], isTargeted: $soltando, perform: soltar)
        .onAppear { leer() }
        .onReceive(NotificationCenter.default.publisher(for: UIPasteboard.changedNotification)) { _ in
            hayImagenCopiada = UIPasteboard.general.hasImages
        }
        .fileImporter(isPresented: $eligiendoArchivo, allowedContentTypes: [.image]) { r in
            guard case let .success(url) = r else { return }
            let dentro = url.startAccessingSecurityScopedResource()
            defer { if dentro { url.stopAccessingSecurityScopedResource() } }
            if let d = try? Data(contentsOf: url) { llego(d) }
        }
        .onChange(of: foto) { _, item in
            guard let item else { return }
            foto = nil
            Task { await ponerFoto(item) }
        }
        .sheet(item: Binding(get: { taller.map(EnElTaller.init) }, set: { if $0 == nil { taller = nil } })) { t in
            TallerDeFigura(original: t.imagen) { hecha in
                taller = nil
                guard let hecha else { return }
                guardar(png: nil, imagen: hecha)
            }
        }
    }

    @ViewBuilder private var botonPegar: some View {
        if hayImagenCopiada {
            Button { pegar() } label: {
                VStack(alignment: .leading, spacing: 1) {
                    Text(Lengua.t("figp-pegar-recorte")).font(.callout)
                    Text(Lengua.t("figp-pegar-recorte-detalle")).font(.caption2).foregroundStyle(.secondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(6)
                .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 8))
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
        }
    }

    private var rejilla: some View {
        LazyVGrid(columns: [GridItem(.adaptive(minimum: 84), spacing: 8)], spacing: 8) {
            ForEach(figuras, id: \.id) { f in
                Button { poner(f) } label: {
                    Group {
                        if let i = miniatura(f) {
                            Image(uiImage: i).resizable().scaledToFit().padding(4)
                        } else {
                            Image(systemName: "questionmark")
                        }
                    }
                    .frame(width: 84, height: 64)
                    .background(DameroTaller().opacity(0.5).clipShape(RoundedRectangle(cornerRadius: 8)))
                    .clipShape(RoundedRectangle(cornerRadius: 8))
                    .contentShape(Rectangle())
                }
                .buttonStyle(.plain)
                .contextMenu {
                    Button(Lengua.t("figp-borrar"), role: .destructive) {
                        _ = modelo.nucleo?.borrarFiguraPropia(id: f.id)
                        leer()
                    }
                }
            }
        }
    }

    private func soltar(_ proveedores: [NSItemProvider]) -> Bool {
        guard let p = proveedores.first else { return false }
        if p.canLoadObject(ofClass: URL.self) {
            _ = p.loadObject(ofClass: URL.self) { url, _ in
                guard let url, let d = try? Data(contentsOf: url) else { return }
                Task { @MainActor in llego(d) }
            }
        } else {
            _ = p.loadDataRepresentation(for: .image) { d, _ in
                guard let d else { return }
                Task { @MainActor in llego(d) }
            }
        }
        return true
    }

    private func leer() {
        figuras = modelo.nucleo?.figurasPropias() ?? []
    }

    /// Lo que llega (archivo, portapapeles, soltado): con transparencia se
    /// guarda tal cual; opaco, al taller.
    private func llego(_ datos: Data) {
        guard let i = try? imagenParaElTaller(bytes: datos) else {
            aviso = Lengua.t("figp-no-se-lee")
            return
        }
        if i.conTransparencia {
            let esPng = datos.starts(with: [0x89, 0x50, 0x4E, 0x47])
            guardar(png: esPng && max(i.ancho, i.alto) >= 1 ? datos : nil, imagen: i)
        } else {
            taller = i
        }
    }

    private func guardar(png: Data?, imagen: ImagenDelTaller?) {
        guard let n = modelo.nucleo else { return }
        if (try? n.guardarFiguraPropia(png: png, imagen: imagen)) != nil {
            aviso = Lengua.t("figp-guardada")
            leer()
        } else {
            aviso = Lengua.t("figp-no-se-lee")
        }
    }

    private func pegar() {
        let tablero = UIPasteboard.general
        if let d = tablero.data(forPasteboardType: UTType.png.identifier) { return llego(d) }
        if let i = tablero.image, let png = i.pngData() { return llego(png) }
        aviso = Lengua.t("figp-sin-imagen-portapapeles")
    }

    /// «Foto»: derecha por su EXIF y a 2048 px, como una imagen mas. El
    /// nucleo la lee de un fichero: la de Fotos pasa por uno temporal.
    private func ponerFoto(_ item: PhotosPickerItem) async {
        guard let d = try? await item.loadTransferable(type: Data.self) else {
            aviso = Lengua.t("figp-no-se-lee")
            return
        }
        let tmp = FileManager.default.temporaryDirectory.appendingPathComponent("foto-\(UUID().uuidString)")
        defer { try? FileManager.default.removeItem(at: tmp) }
        guard (try? d.write(to: tmp)) != nil, let png = try? fotoParaPoner(ruta: tmp.path) else {
            aviso = Lengua.t("figp-no-se-lee")
            return
        }
        modelo.vista?.meterImagen(Data(png))
        modelo.panelDePiezas = false
    }

    private func poner(_ f: FiguraPropia) {
        // La figura vectorial (un SVG tomado de un PDF, Windows
        // `figura_vectorial.rs`): pintada por el nucleo a 2048 px, nitida.
        if MiasVectoriales.es(f), let png = pngDeFiguraVectorial(ruta: f.ruta, lado: 2048) {
            modelo.vista?.meterImagen(png)
        } else {
            modelo.vista?.meterImagen(desde: URL(fileURLWithPath: f.ruta))
        }
        modelo.panelDePiezas = false
    }

    /// Lo que se ve en la rejilla: la foto, o la figura vectorial pintada
    /// a la medida de la celda.
    private func miniatura(_ f: FiguraPropia) -> UIImage? {
        guard MiasVectoriales.es(f) else { return UIImage(contentsOfFile: f.ruta) }
        if let i = MiasVectoriales.cache.object(forKey: f.ruta as NSString) { return i }
        guard let png = pngDeFiguraVectorial(ruta: f.ruta, lado: 168), let i = UIImage(data: png) else { return nil }
        MiasVectoriales.cache.setObject(i, forKey: f.ruta as NSString)
        return i
    }
}

private struct EnElTaller: Identifiable {
    let imagen: ImagenDelTaller
    var id: Int { imagen.rgba.count ^ Int(imagen.ancho) }
}

/// El damero de lo transparente.
struct DameroTaller: View {
    var body: some View {
        Canvas { ctx, tam in
            let l: CGFloat = 8
            for fila in 0 ..< Int(tam.height / l) + 1 {
                for col in 0 ..< Int(tam.width / l) + 1 where (fila + col) % 2 == 0 {
                    ctx.fill(Path(CGRect(x: CGFloat(col) * l, y: CGFloat(fila) * l, width: l, height: l)),
                             with: .color(.gray.opacity(0.35)))
                }
            }
        }
    }
}

extension ImagenDelTaller {
    /// La imagen para pintarla.
    var cgImage: CGImage? {
        let datos = Data(rgba) as CFData
        guard let proveedor = CGDataProvider(data: datos) else { return nil }
        return CGImage(width: Int(ancho), height: Int(alto), bitsPerComponent: 8, bitsPerPixel: 32,
                       bytesPerRow: Int(ancho) * 4, space: CGColorSpaceCreateDeviceRGB(),
                       bitmapInfo: CGBitmapInfo(rawValue: CGImageAlphaInfo.last.rawValue),
                       provider: proveedor, decode: nil, shouldInterpolate: true, intent: .defaultIntent)
    }
}

/// **El taller de una figura** (`HerramientaDeFigura` de Android): rodear
/// con el dedo o el Pencil, recortar con un recuadro, quitar el fondo o solo las
/// líneas, y el pincel para borrar o devolver; todo combinable y con
/// «Deshacer». Lo que sale lo calcula el núcleo (`procesar_en_el_taller`).
struct TallerDeFigura: View {
    let original: ImagenDelTaller
    let alTerminar: (ImagenDelTaller?) -> Void

    private enum Modo: Hashable { case rodear, recortar, borrar, devolver }

    @State private var modo: Modo = .rodear
    @State private var lazo: [PuntoDelTaller] = []
    @State private var recorte: [Double] = [0, 0, 1, 1]
    @State private var efecto: EfectoDelTaller = .ninguno
    @State private var tolerancia: Double = 30
    @State private var fuerza: Double = 50
    @State private var radio: Double = 0.03
    @State private var trazos: [TrazoDelTaller] = []
    @State private var enCurso: [PuntoDelTaller] = []
    @State private var hechos: [String] = []
    @State private var vista: ImagenDelTaller?

    private var ajustes: AjustesDelTaller {
        AjustesDelTaller(lazo: lazo.count >= 3 ? lazo : nil, recorte: recorte, efecto: efecto,
                         tolerancia: UInt32(tolerancia), fuerza: UInt32(fuerza), trazos: trazos)
    }

    var body: some View {
        ScrollView { contenido }
    }

    private var contenido: some View {
        VStack(alignment: .leading, spacing: 10) {
            Text(Lengua.t("figp-editor-titulo")).font(.headline)
            Picker("", selection: $modo) {
                Text(Lengua.t("figp-rodear")).tag(Modo.rodear)
                Text(Lengua.t("figp-recortar")).tag(Modo.recortar)
                Text(Lengua.t("figp-pincel-borrar")).tag(Modo.borrar)
                Text(Lengua.t("figp-pincel-restaurar")).tag(Modo.devolver)
            }
            .pickerStyle(.segmented)
            Text(Lengua.t(modo == .rodear ? "figp-ayuda-rodear" : modo == .recortar ? "figp-ayuda-recortar" : "figp-ayuda-retocar"))
                .font(.caption).foregroundStyle(.secondary)
            // En el iPad, al lado; en el movil, debajo.
            ViewThatFits(in: .horizontal) {
                HStack(alignment: .top, spacing: 12) { lamina.frame(width: 460); previa }
                VStack(alignment: .leading, spacing: 12) { lamina; previa }
            }
            Picker("", selection: $efecto) {
                Text(Lengua.t("figp-tal-cual")).tag(EfectoDelTaller.ninguno)
                Text(Lengua.t("figp-quitar-fondo")).tag(EfectoDelTaller.quitarFondo)
                Text(Lengua.t("figp-solo-lineas")).tag(EfectoDelTaller.soloLineas)
            }
            .pickerStyle(.segmented)
            if efecto == .quitarFondo {
                HStack { Text(Lengua.t("figp-tolerancia")); Slider(value: $tolerancia, in: 0 ... 100) }
            } else if efecto == .soloLineas {
                HStack { Text(Lengua.t("figp-fuerza")); Slider(value: $fuerza, in: 0 ... 100) }
            }
            if modo == .borrar || modo == .devolver {
                HStack { Text(Lengua.t("figp-tamano-pincel")); Slider(value: $radio, in: 0.005 ... 0.12) }
            }
            HStack {
                Button(Lengua.t("figp-deshacer")) { deshacer() }.disabled(hechos.isEmpty)
                if !lazo.isEmpty {
                    Button(Lengua.t("figp-quitar-lazo")) { lazo = []; hechos.removeAll { $0 == "lazo" } }
                }
                Spacer()
                Button(Lengua.t("figp-descartar"), role: .cancel) { alTerminar(nil) }.keyboardShortcut(.cancelAction)
                Button(Lengua.t("figp-guardar")) { alTerminar(vista ?? original) }.keyboardShortcut(.defaultAction)
            }
        }
        .padding(16)
        .task(id: tareaDeVista) { await rehacer() }
    }

    @ViewBuilder private var previa: some View {
        if let v = vista, let cg = v.cgImage {
            Image(decorative: cg, scale: 1).resizable().scaledToFit()
                .frame(width: 180, height: 180)
                .background(DameroTaller().clipShape(RoundedRectangle(cornerRadius: 8)))
                .clipShape(RoundedRectangle(cornerRadius: 8))
        }
    }

    /// Lo que, al cambiar, rehace la vista previa.
    private var tareaDeVista: String {
        "\(lazo.count)|\(recorte)|\(efecto)|\(Int(tolerancia))|\(Int(fuerza))|\(trazos.count)"
    }

    private func rehacer() async {
        try? await Task.sleep(nanoseconds: 120_000_000)
        let o = original, a = ajustes
        vista = await Task.detached(priority: .userInitiated) { try? procesarEnElTaller(original: o, ajustes: a) }.value
    }

    private func deshacer() {
        guard let u = hechos.popLast() else { return }
        switch u {
        case "lazo": lazo = []
        case "recorte": recorte = [0, 0, 1, 1]
        default: if !trazos.isEmpty { trazos.removeLast() }
        }
    }

    /// La imagen de partida con el lazo, el recuadro y el trazo en curso.
    private var lamina: some View {
        GeometryReader { g in
            let caja = encaje(en: g.size)
            ZStack(alignment: .topLeading) {
                DameroTaller()
                if let cg = original.cgImage {
                    Image(decorative: cg, scale: 1).resizable()
                        .frame(width: caja.width, height: caja.height)
                        .offset(x: caja.minX, y: caja.minY)
                }
                Path { p in
                    let r = CGRect(x: caja.minX + recorte[0] * caja.width, y: caja.minY + recorte[1] * caja.height,
                                   width: (recorte[2] - recorte[0]) * caja.width, height: (recorte[3] - recorte[1]) * caja.height)
                    p.addRect(r)
                }
                .stroke(Color.accentColor, style: StrokeStyle(lineWidth: 1.5, dash: [5, 3]))
                Path { p in
                    let todos = lazo.isEmpty ? (modo == .rodear ? enCurso : []) : lazo
                    p.addLines(todos.map { CGPoint(x: caja.minX + $0.x * caja.width, y: caja.minY + $0.y * caja.height) })
                    if !lazo.isEmpty { p.closeSubpath() }
                }
                .stroke(Color.orange, lineWidth: 2)
            }
            .contentShape(Rectangle())
            .gesture(DragGesture(minimumDistance: 0).onChanged { v in
                let p = fraccion(v.location, caja)
                switch modo {
                case .rodear:
                    if enCurso.isEmpty { lazo = [] }
                    enCurso.append(p)
                case .recortar:
                    let a = fraccion(v.startLocation, caja)
                    recorte = [min(a.x, p.x), min(a.y, p.y), max(a.x, p.x), max(a.y, p.y)]
                case .borrar, .devolver:
                    enCurso.append(p)
                }
            }.onEnded { _ in
                switch modo {
                case .rodear:
                    if enCurso.count >= 3 { lazo = enCurso; hechos.append("lazo") }
                case .recortar:
                    if recorte[2] - recorte[0] < 0.04 || recorte[3] - recorte[1] < 0.04 { recorte = [0, 0, 1, 1] } else { hechos.append("recorte") }
                case .borrar, .devolver:
                    if !enCurso.isEmpty {
                        trazos.append(TrazoDelTaller(puntos: enCurso, radio: radio, restaurar: modo == .devolver))
                        hechos.append("trazo")
                    }
                }
                enCurso = []
            })
        }
        .frame(height: 340)
        .clipShape(RoundedRectangle(cornerRadius: 8))
    }

    private func encaje(en tam: CGSize) -> CGRect {
        let w = CGFloat(max(original.ancho, 1)), h = CGFloat(max(original.alto, 1))
        let k = min(tam.width / w, tam.height / h)
        return CGRect(x: (tam.width - w * k) / 2, y: (tam.height - h * k) / 2, width: w * k, height: h * k)
    }

    private func fraccion(_ p: CGPoint, _ caja: CGRect) -> PuntoDelTaller {
        PuntoDelTaller(x: Double(min(max((p.x - caja.minX) / caja.width, 0), 1)),
                       y: Double(min(max((p.y - caja.minY) / caja.height, 0), 1)))
    }
}

/// Las figuras vectoriales de «Mías» (el SVG propio de la libreria).
enum MiasVectoriales {
    nonisolated(unsafe) static let cache = NSCache<NSString, UIImage>()

    static func es(_ f: FiguraPropia) -> Bool { f.ruta.lowercased().hasSuffix(".svg") }
}
