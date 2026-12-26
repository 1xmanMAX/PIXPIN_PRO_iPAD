// **Lo que espera en la caja de escribir** (el usuario, 26-dic-2026): lo que se
// graba, se arrastra o se pega no se envia solo; se queda de adjunto. Se oye o
// se ve, se quita, se envia, o se mantiene enviar para que avise o llame. No se
// pierde si la app se cierra.

import AVFoundation
import Foundation
import PixPinCore
import SwiftUI

struct PendienteDelChat: Codable, Equatable, Identifiable {
    enum Clase: String, Codable { case voz, video, archivo, sticker }

    /// Su carpeta, dentro de la de los pendientes: el fichero va con su nombre.
    var id: String
    var nombre: String
    var clase: Clase
    var duracionMs: Int64 = 0
    var picos: [Int32] = []

    @MainActor var url: URL { PendientesDelChat.carpeta.appendingPathComponent(id, isDirectory: true).appendingPathComponent(nombre) }

    /// Como se llama en el arco y en la hoja de la hora.
    var rotulo: String {
        switch clase {
        case .voz: "Nota de voz"
        case .video: "Mensaje de vídeo"
        case .sticker: "Sticker"
        case .archivo: nombre
        }
    }
}

@MainActor
final class PendientesDelChat: ObservableObject {
    static let compartido = PendientesDelChat()
    static let carpeta: URL = {
        let u = URL.applicationSupportDirectory.appendingPathComponent("PorEnviar", isDirectory: true)
        try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
        return u
    }()
    private static let clave = "PinDeskPorEnviar"
    static let tope = 30

    @Published private(set) var porChat: [String: [PendienteDelChat]] = [:] {
        didSet { UserDefaults.standard.set(try? JSONEncoder().encode(porChat), forKey: Self.clave) }
    }

    init() {
        guard let d = UserDefaults.standard.data(forKey: Self.clave),
              let v = try? JSONDecoder().decode([String: [PendienteDelChat]].self, from: d) else { return }
        porChat = v.mapValues { $0.filter { FileManager.default.fileExists(atPath: $0.url.path) } }.filter { !$0.value.isEmpty }
    }

    /// Deja `origen` esperando en `chat` (lo mueve aqui).
    @discardableResult
    func poner(_ origen: URL, como nombre: String? = nil, _ clase: PendienteDelChat.Clase, duracionMs: Int64 = 0, picos: [Int32] = [],
               en chat: String) -> Bool {
        guard porChat[chat, default: []].count < Self.tope else { return false }
        let p = PendienteDelChat(id: UUID().uuidString, nombre: nombre ?? origen.lastPathComponent, clase: clase, duracionMs: duracionMs,
                                 picos: picos)
        do {
            try FileManager.default.createDirectory(at: p.url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try FileManager.default.moveItem(at: origen, to: p.url)
        } catch {
            return false
        }
        porChat[chat, default: []].append(p)
        return true
    }

    /// Lo mismo con unos datos (lo pegado).
    @discardableResult
    func poner(datos: Data, como nombre: String, _ clase: PendienteDelChat.Clase, en chat: String) -> Bool {
        let u = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        guard (try? datos.write(to: u)) != nil else { return false }
        return poner(u, como: nombre, clase, en: chat)
    }

    func quitar(_ p: PendienteDelChat, de chat: String) {
        porChat[chat]?.removeAll { $0.id == p.id }
        if porChat[chat]?.isEmpty == true { porChat[chat] = nil }
        borrar(p)
    }

    /// Una foto recortada, de sticker o de foto.
    func alternarSticker(_ p: PendienteDelChat, en chat: String) {
        guard let i = porChat[chat]?.firstIndex(where: { $0.id == p.id }) else { return }
        porChat[chat]?[i].clase = p.clase == .sticker ? .archivo : .sticker
    }

    func borrar(_ p: PendienteDelChat) { try? FileManager.default.removeItem(at: p.url.deletingLastPathComponent()) }

    /// Los saca de la caja para enviarlos. Quien los manda los borra; el que no
    /// salio, `devolver`.
    func tomar(_ chat: String) -> [PendienteDelChat] { porChat.removeValue(forKey: chat) ?? [] }

    func devolver(_ p: PendienteDelChat, a chat: String) { porChat[chat, default: []].append(p) }
}

extension Almacen {
    /// Manda al chat uno de los que esperaban y, si habla, lo pasa a texto por
    /// detras.
    func enviar(_ p: PendienteDelChat, en chat: String) async -> MensajeChat? {
        let url = p.url
        let m: MensajeChat?
        switch p.clase {
        case .voz: m = await adjuntarVoz(NotaGrabada(url: url, duracionMs: p.duracionMs, picos: p.picos), en: chat)
        case .sticker: m = await enviarSticker(de: url, en: chat)
        case .video, .archivo: m = await adjuntar(urls: [url], en: chat).first
        }
        guard let m else {
            PendientesDelChat.compartido.devolver(p, a: chat)
            return nil
        }
        Task {
            if p.clase == .video {
                // Lo dicho va en su descripcion: la llamada lo ensena y se busca.
                let dicho = await VideoCorto.loDicho(en: url)
                if !dicho.isEmpty { _ = await cambiar(mensaje: m.id, en: chat, .descripcion(texto: dicho)) }
            } else if p.clase == .voz {
                await transcribir(m, en: chat)
            }
            PendientesDelChat.compartido.borrar(p)
        }
        return m
    }
}

// MARK: - En la caja

/// Los adjuntos que esperan, dentro de la caja de escribir: lo grabado en su
/// fila; las fotos y los archivos, en una tira.
struct AdjuntosPorEnviar: View {
    let chat: String
    let f: CGFloat
    @ObservedObject private var pendientes = PendientesDelChat.compartido

    var body: some View {
        let todos = pendientes.porChat[chat] ?? []
        let tira = todos.filter { $0.clase == .archivo || $0.clase == .sticker }
        if !todos.isEmpty {
            VStack(spacing: 4 * f) {
                ForEach(todos.filter { $0.clase == .voz || $0.clase == .video }) { p in
                    FilaGrabada(p: p, f: f) { pendientes.quitar(p, de: chat) }
                }
                if !tira.isEmpty {
                    ScrollView(.horizontal, showsIndicators: false) {
                        HStack(spacing: 8 * f) { ForEach(tira) { ficha($0) } }
                            .padding(.horizontal, 10 * f).padding(.top, 7 * f)
                    }
                }
            }
            .padding(.top, 4 * f)
        }
    }

    private func ficha(_ p: PendienteDelChat) -> some View {
        let lado = 64 * f
        let foto = ["png", "jpg", "jpeg", "heic", "heif", "gif", "webp", "bmp", "tif", "tiff"].contains(p.url.pathExtension.lowercased())
        return Group {
            if p.clase == .sticker {
                MiniaturaVista(url: p.url, lado: lado, redondeo: 0).frame(width: lado, height: lado)
            } else if foto {
                Color.gray.opacity(0.2).overlay { MiniaturaVista(url: p.url, lado: lado * 1.6, redondeo: 0) }
            } else {
                VStack(spacing: 3 * f) {
                    IconoDeFormato(archivo: p.nombre, lado: 30 * f)
                    Text(p.nombre).font(.system(size: 9.5 * f)).lineLimit(1).truncationMode(.middle)
                }
                .padding(4)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(Color.primary.opacity(0.07))
            }
        }
        .frame(width: lado, height: lado)
        .clipShape(RoundedRectangle(cornerRadius: 12 * f, style: .continuous))
        .overlay(alignment: .topTrailing) {
            Button { pendientes.quitar(p, de: chat) } label: {
                Image(systemName: "xmark.circle.fill").font(.system(size: 20 * f))
                    .symbolRenderingMode(.palette).foregroundStyle(.white, .black.opacity(0.6))
                    .frame(width: 34 * f, height: 34 * f).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .offset(x: 11 * f, y: -11 * f)
            .accessibilityLabel("Quitar \(p.rotulo)")
        }
        .contextMenu {
            if foto {
                Button { pendientes.alternarSticker(p, en: chat) } label: {
                    Label(p.clase == .sticker ? "Enviar como foto" : "Enviar como sticker", systemImage: p.clase == .sticker ? "photo" : "face.smiling")
                }
            }
            Button(role: .destructive) { pendientes.quitar(p, de: chat) } label: { Label("Quitar", systemImage: "trash") }
        }
        .accessibilityLabel(p.rotulo)
    }
}

/// Una nota de voz o un video corto que espera.
private struct FilaGrabada: View {
    let p: PendienteDelChat
    let f: CGFloat
    let quitar: () -> Void
    @StateObject private var escucha = EscuchaPrevia()
    @State private var viendo = false

    var body: some View {
        HStack(spacing: 10 * f) {
            if p.clase == .video {
                Button { viendo = true } label: {
                    PrimerFotograma(url: p.url)
                        .frame(width: 46 * f, height: 46 * f)
                        .clipShape(FormaDeVideo.de(p.nombre).forma)
                        .overlay { Image(systemName: "play.fill").font(.system(size: 14 * f)).foregroundStyle(.white).shadow(radius: 3) }
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Ver el vídeo")
                Text(p.rotulo).font(.system(size: 15 * f, weight: .medium)).lineLimit(1)
                Spacer(minLength: 4)
            } else {
                Button { escucha.alternar(p.url) } label: {
                    Image(systemName: escucha.suena == nil ? "play.circle.fill" : "stop.circle.fill")
                        .font(.system(size: 32 * f)).foregroundStyle(Paleta.v2.acento)
                }
                .buttonStyle(.plain)
                .accessibilityLabel(escucha.suena == nil ? "Escuchar la nota de voz" : "Parar")
                OndaDePicos(picos: p.picos).frame(height: 24 * f).frame(maxWidth: .infinity)
            }
            Text(FormatoVoz.marca(ms: p.duracionMs)).font(.system(size: 13 * f).monospacedDigit()).foregroundStyle(.secondary)
            Button {
                escucha.parar()
                quitar()
            } label: {
                Image(systemName: "xmark.circle.fill").font(.system(size: 21 * f)).foregroundStyle(.secondary)
                    .frame(width: 38 * f, height: 40 * f).contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Quitar \(p.rotulo)")
        }
        .padding(.leading, 9 * f)
        .padding(.trailing, 4 * f)
        .onDisappear { escucha.parar() }
        .fullScreenCover(isPresented: $viendo) {
            ZStack {
                Color.black.ignoresSafeArea()
                VideoRedondo(url: p.url, forma: FormaDeVideo.de(p.nombre), lado: 320, empieza: true)
            }
            .overlay(alignment: .topTrailing) { BotonDeCristal("xmark", ayuda: "Cerrar", tamano: 44) { viendo = false }.padding() }
            .environment(\.colorScheme, .dark)
        }
    }
}

/// La onda de una grabacion, quieta.
struct OndaDePicos: View {
    let picos: [Int32]

    var body: some View {
        Canvas { ctx, tam in
            let n = max(min(picos.count, Int(tam.width / 4)), 1)
            let maximo = max(Double(picos.max() ?? 0), 1), paso = tam.width / CGFloat(n)
            for i in 0 ..< n {
                var v = 0.15
                if !picos.isEmpty {
                    let a = i * picos.count / n, b = max((i + 1) * picos.count / n, a + 1)
                    v = Double(picos[a ..< min(b, picos.count)].max() ?? 0) / maximo
                }
                let alto = max(CGFloat(v) * tam.height, 2)
                let r = CGRect(x: CGFloat(i) * paso, y: (tam.height - alto) / 2, width: max(paso - 1.5, 1), height: alto)
                ctx.fill(Path(roundedRect: r, cornerRadius: 1), with: .color(.secondary))
            }
        }
        .accessibilityHidden(true)
    }
}
