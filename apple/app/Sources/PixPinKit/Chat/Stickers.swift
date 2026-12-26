// **Stickers** (el usuario, 26-dic-2026): los recortes del iPhone (mantener el
// dedo sobre alguien en una foto), los del teclado de emojis y los hechos aqui
// van al chat sin fondo ni burbuja, y se quedan en la coleccion.
//
// Un sticker es una foto PNG transparente que se llama `sticker-<huella>.png`.
// La coleccion son los que hay en los chats (`stickers.rs`): asi llega a los
// demas aparatos por la sincronizacion de siempre. Uno que se guarda sin
// enviarlo va a «Mensajes guardados».

import CoreImage
import CryptoKit
import ImageIO
import PhotosUI
import PixPinCore
import SwiftUI
import UIKit
import UniformTypeIdentifiers
import Vision

enum Stickers {
    static let prefijo = "sticker-"
    /// El lado mayor: de sobra para verlo y ligero para enviarlo.
    static let lado = 512

    static func es(_ m: MensajeChat) -> Bool { m.clase == "IMAGEN" && m.ruta != nil && m.nombre.hasPrefix(prefijo) }

    /// Lo que ocupa lo pintado de `i` (sin los bordes transparentes) y si es un
    /// recorte de verdad: que le falte un trozo, no un pixel suelto.
    static func recorte(de i: CGImage) -> (caja: CGRect, transparente: Bool)? {
        switch i.alphaInfo {
        case .none, .noneSkipFirst, .noneSkipLast: return nil
        default: break
        }
        // Mirado en pequeno: basta y es rapido.
        let k = min(1, 200 / CGFloat(max(i.width, i.height, 1)))
        let w = max(Int(CGFloat(i.width) * k), 1), h = max(Int(CGFloat(i.height) * k), 1)
        var alfa = [UInt8](repeating: 0, count: w * h)
        let bien = alfa.withUnsafeMutableBytes { b -> Bool in
            guard let c = CGContext(data: b.baseAddress, width: w, height: h, bitsPerComponent: 8, bytesPerRow: w,
                                    space: CGColorSpaceCreateDeviceGray(), bitmapInfo: CGImageAlphaInfo.alphaOnly.rawValue) else { return false }
            c.draw(i, in: CGRect(x: 0, y: 0, width: w, height: h))
            return true
        }
        guard bien else { return nil }
        var (x0, y0, x1, y1, vacios) = (w, h, -1, -1, 0)
        for y in 0 ..< h {
            for x in 0 ..< w {
                if alfa[y * w + x] < 16 {
                    vacios += 1
                } else {
                    x0 = min(x0, x); x1 = max(x1, x); y0 = min(y0, y); y1 = max(y1, y)
                }
            }
        }
        guard x1 >= x0, y1 >= y0 else { return nil }
        let caja = CGRect(x: CGFloat(x0) / k, y: CGFloat(y0) / k, width: CGFloat(x1 - x0 + 1) / k, height: CGFloat(y1 - y0 + 1) / k)
            .intersection(CGRect(x: 0, y: 0, width: i.width, height: i.height))
        return (caja, Double(vacios) > Double(w * h) * 0.03)
    }

    static func imagen(_ datos: Data) -> CGImage? {
        guard let f = CGImageSourceCreateWithData(datos as CFData, nil) else { return nil }
        // Un sticker del sistema trae varios tamanos: el mayor.
        let n = CGImageSourceGetCount(f)
        return (0 ..< max(n, 1)).compactMap { CGImageSourceCreateImageAtIndex(f, $0, nil) }.max { $0.width < $1.width }
    }

    static func esRecorte(_ datos: Data) -> Bool { imagen(datos).flatMap(recorte)?.transparente == true }

    static func esRecorte(_ url: URL) -> Bool {
        guard ["png", "heic", "webp"].contains(url.pathExtension.lowercased()), let d = try? Data(contentsOf: url) else { return false }
        return esRecorte(d)
    }

    /// Un PNG recortado a lo pintado y de `lado` como mucho.
    static func png(de i: CGImage) -> Data? {
        let c = recorte(de: i)?.caja ?? CGRect(x: 0, y: 0, width: i.width, height: i.height)
        guard let justa = i.cropping(to: c.integral) else { return nil }
        let k = min(1, CGFloat(lado) / CGFloat(max(justa.width, justa.height)))
        let t = CGSize(width: max((CGFloat(justa.width) * k).rounded(), 1), height: max((CGFloat(justa.height) * k).rounded(), 1))
        let forma = UIGraphicsImageRendererFormat()
        forma.scale = 1
        forma.opaque = false
        return UIGraphicsImageRenderer(size: t, format: forma).pngData { _ in
            UIImage(cgImage: justa).draw(in: CGRect(origin: .zero, size: t))
        }
    }

    /// El mismo dibujo, el mismo nombre: no se repite en la coleccion.
    static func nombre(_ png: Data) -> String {
        prefijo + SHA256.hash(data: png).prefix(8).map { String(format: "%02x", $0) }.joined() + ".png"
    }

    /// Lo principal de una foto, recortado (como al mantener el dedo en Fotos).
    static func sacar(de i: CGImage) -> CGImage? {
        let pedido = VNGenerateForegroundInstanceMaskRequest()
        let quien = VNImageRequestHandler(cgImage: i)
        guard (try? quien.perform([pedido])) != nil, let r = pedido.results?.first, !r.allInstances.isEmpty,
              let b = try? r.generateMaskedImage(ofInstances: r.allInstances, from: quien, croppedToInstancesExtent: true) else { return nil }
        let ci = CIImage(cvPixelBuffer: b)
        return CIContext().createCGImage(ci, from: ci.extent)
    }

    // MARK: Los quitados de la coleccion (solo aqui)

    private static let claveQuitados = "PinDeskStickersQuitados"
    static var quitados: Set<String> {
        get { Set(UserDefaults.standard.stringArray(forKey: claveQuitados) ?? []) }
        set { UserDefaults.standard.set(Array(newValue), forKey: claveQuitados) }
    }
}

extension Almacen {
    /// El sticker de la imagen `url`, al chat.
    func enviarSticker(de url: URL, en chat: String) async -> MensajeChat? {
        let hecho = await Task.detached(priority: .userInitiated) { () -> URL? in
            // El que ya es un sticker, tal cual.
            if url.lastPathComponent.hasPrefix(Stickers.prefijo) { return url }
            guard let d = try? Data(contentsOf: url), let i = Stickers.imagen(d), let png = Stickers.png(de: i) else { return nil }
            let u = FileManager.default.temporaryDirectory.appendingPathComponent(Stickers.nombre(png))
            return (try? png.write(to: u)) != nil ? u : nil
        }.value
        guard let hecho else { return nil }
        return await adjuntar(urls: [hecho], en: chat).first
    }

    /// Uno de la coleccion, con su nombre (el fichero puede llamarse de otro
    /// modo en su chat).
    func enviarSticker(_ s: StickerGuardado, en chat: String) async -> MensajeChat? {
        let carpeta = FileManager.default.temporaryDirectory.appendingPathComponent("sticker-\(UUID().uuidString)", isDirectory: true)
        defer { try? FileManager.default.removeItem(at: carpeta) }
        let u = carpeta.appendingPathComponent(s.nombre)
        try? FileManager.default.createDirectory(at: carpeta, withIntermediateDirectories: true)
        guard (try? FileManager.default.copyItem(at: URL(fileURLWithPath: s.ruta), to: u)) != nil else { return nil }
        return await adjuntar(urls: [u], en: chat).first
    }

    /// De una foto, su sticker: a la caja de `chat` para enviarlo.
    func hacerSticker(de datos: Data, para chat: String) async {
        let png = await Task.detached(priority: .userInitiated) { () -> Data? in
            guard let i = Stickers.imagen(datos) else { return nil }
            // Ya recortada, tal cual.
            if Stickers.recorte(de: i)?.transparente == true { return Stickers.png(de: i) }
            return Stickers.sacar(de: i).flatMap(Stickers.png)
        }.value
        guard let png else {
            CuadrosIPad.avisar("No se distingue a nadie ni nada que recortar en esa foto.")
            return
        }
        PendientesDelChat.compartido.poner(datos: png, como: Stickers.nombre(png), .sticker, en: chat)
    }
}

/// Grabar un video corto y elegir un sticker, sobre el chat (aparte: el cuerpo
/// del chat ya es mucho para el compilador).
struct VideoYStickersDelChat: ViewModifier {
    let chat: String
    let almacen: Almacen
    @Binding var grabando: Bool
    @Binding var eligiendo: Bool

    func body(content: Content) -> some View {
        content
            .fullScreenCover(isPresented: $grabando) {
                GrabarVideoCorto(alListo: { url, ms, forma in
                    PendientesDelChat.compartido.poner(url, como: VideoCorto.nombre(forma), .video, duracionMs: ms, en: chat)
                }, cerrar: { grabando = false })
            }
            .sheet(isPresented: $eligiendo) {
                PanelDeStickers(chat: chat, almacen: almacen) { s in
                    guard Compra.deja(.cosa) else { return }
                    Task { _ = await almacen.enviarSticker(s, en: chat) }
                }
            }
    }
}

/// Un sticker en el chat: sin fondo ni burbuja.
struct BurbujaSticker<Pie: View>: View {
    let mensaje: MensajeChat
    let aviso: HoraDelMensaje?
    let chat: String
    let almacen: Almacen
    @ViewBuilder let pie: () -> Pie
    @State private var url: URL?
    @Environment(\.escalaChat) private var escala

    var body: some View {
        let lado = 176 * escala
        VStack(alignment: .leading, spacing: 4 * escala) {
            if let u = url ?? mensaje.ruta.flatMap({ almacen.urlResuelta(deRuta: $0, en: chat) }) {
                MiniaturaVista(url: u, lado: lado, redondeo: 0, minimo: lado * 0.6)
            } else {
                Color.clear.frame(width: lado, height: lado)
            }
            if let aviso { TiraDeAviso(mensaje: mensaje, aviso: aviso, chat: chat, almacen: almacen) }
            pie()
                .fixedSize()
                .padding(.horizontal, 9 * escala).padding(.vertical, 3 * escala)
                .background(Paleta.chat.burbujaMia, in: Capsule())
                .frame(maxWidth: .infinity, alignment: .trailing)
                .foregroundStyle(Paleta.chat.textoMio)
        }
        .frame(maxWidth: max(lado, aviso == nil ? 0 : 230 * escala), alignment: .leading)
        .fixedSize(horizontal: true, vertical: false)
        .accessibilityLabel("Sticker")
        .task(id: mensaje.id) { url = await resolverFichero(mensaje, chat, almacen) }
    }
}

/// **La coleccion**: tocar uno lo envia; «+», uno nuevo de una foto; mantener,
/// quitarlo de aqui.
struct PanelDeStickers: View {
    let chat: String
    let almacen: Almacen
    /// El sticker elegido, para enviarlo.
    let enviar: (StickerGuardado) -> Void
    @State private var todos: [StickerGuardado]?
    @State private var quitados = Stickers.quitados
    @State private var foto: PhotosPickerItem?
    @State private var haciendo = false
    @Environment(\.dismiss) private var cerrar

    var body: some View {
        let vistos = (todos ?? []).filter { !quitados.contains($0.nombre) }
        NavigationStack {
            ScrollView {
                LazyVGrid(columns: [GridItem(.adaptive(minimum: 78), spacing: 10)], spacing: 10) {
                    PhotosPicker(selection: $foto, matching: .images) {
                        VStack(spacing: 5) {
                            if haciendo { ProgressView() } else { Image(systemName: "plus").font(.system(size: 22, weight: .medium)) }
                            Text("De una foto").font(.system(size: 11))
                        }
                        .foregroundStyle(Paleta.v2.acento)
                        .frame(maxWidth: .infinity).frame(height: 78)
                        .background(Paleta.v2.acento.opacity(0.12), in: RoundedRectangle(cornerRadius: 16, style: .continuous))
                    }
                    .disabled(haciendo)
                    ForEach(vistos, id: \.nombre) { s in
                        Button {
                            enviar(s)
                            cerrar()
                        } label: {
                            MiniaturaVista(url: URL(fileURLWithPath: s.ruta), lado: 72, redondeo: 0).frame(maxWidth: .infinity).frame(height: 78)
                                .contentShape(Rectangle())
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("Sticker")
                        .contextMenu {
                            Button(role: .destructive) {
                                quitados.insert(s.nombre)
                                Stickers.quitados = quitados
                            } label: { Label("Quitar de la colección", systemImage: "trash") }
                        }
                    }
                }
                .padding(14)
                if todos != nil, vistos.isEmpty {
                    Text("Aquí se guardan los stickers que envías. Mantén el dedo sobre alguien en una foto, cópialo y pégalo en el chat, o toca «De una foto».")
                        .font(.footnote).foregroundStyle(.secondary).multilineTextAlignment(.center).padding(.horizontal, 28)
                }
            }
            .navigationTitle("Stickers")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button(Lengua.t("pin-cerrar")) { cerrar() } } }
        }
        .presentationDetents([.medium, .large])
        .presentationDragIndicator(.visible)
        .task {
            let nucleo = almacen.nucleo
            todos = await Task.detached(priority: .userInitiated) { (try? nucleo.stickers()) ?? [] }.value
        }
        .onChange(of: foto) { _, item in
            guard let item else { return }
            foto = nil
            haciendo = true
            Task {
                if let d = try? await item.loadTransferable(type: Data.self) { await almacen.hacerSticker(de: d, para: chat) }
                haciendo = false
                cerrar()
            }
        }
    }
}
