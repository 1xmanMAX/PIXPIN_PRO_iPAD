// Musica con letra en el chat (Windows fc1101e y 058ae2b,
// `ventana_chat/musica.rs`; traido del Mac 4430c86): una cancion es una
// nota `VOZ` con `estadoDelTexto = letra` y la letra en `transcripcion`
// (`[m:ss] linea`). La burbuja es una tarjeta con la portada que trae el
// fichero (o un degradado con la nota), el titulo y el artista de sus
// etiquetas y la pastilla que abre el karaoke; tocarla la toca. El karaoke
// va a pantalla completa: la portada con el titulo y el artista, A-, A+ y la
// ✕; la linea que suena grande y en color a un tercio de la altura, las
// cantadas apagadas, y tocar una linea lleva la cancion ahi.
//
// En el iPad: `UIImage` en vez de `NSImage`, y el karaoke es una hoja a
// pantalla completa en vez de una ventana.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit

/// Lo que se ensena de una cancion: sus etiquetas (ID3, MP4, FLAC por
/// AVFoundation) y su portada. Sin etiquetas, nada: nunca el nombre del
/// fichero en el karaoke.
struct TarjetaMusica: Equatable {
    var titulo: String?
    var artista: String?
    var album: String?
    var portada: UIImage?

    static func == (a: TarjetaMusica, b: TarjetaMusica) -> Bool {
        a.titulo == b.titulo && a.artista == b.artista && a.album == b.album && a.portada === b.portada
    }
}

@MainActor
enum MusicaChat {
    private static var tarjetas: [URL: TarjetaMusica] = [:]
    private static var idsPorChat: [String: (cuando: Date, ids: Set<String>)] = [:]

    /// Si la nota es una cancion: su id en las lineas `letra` del cuaderno
    /// del chat (el puente no trae `estadoDelTexto`). Se relee si el
    /// cuaderno cambio.
    static func esMusica(_ m: MensajeChat, chat: String, nucleo: Nucleo) -> Bool {
        // El puente ya trae lo que es (`opciones_del_mensaje`): sin leer el
        // cuaderno entero.
        if let tipo = m.tipo { return tipo == .musica }
        guard m.clase == "VOZ",
              let ruta = try? nucleo.rutaAbsoluta(chat: chat, rutaRelativa: "guardados.jsonl") else { return false }
        let url = URL(fileURLWithPath: ruta)
        let cambio = (try? url.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast
        if let ya = idsPorChat[chat], ya.cuando == cambio { return ya.ids.contains(m.id) }
        let ids = BibliotecaAudio.idsDeMusica(cuaderno: url)
        idsPorChat[chat] = (cambio, ids)
        return ids.contains(m.id)
    }

    /// Las etiquetas de un audio, leidas una vez.
    static func tarjeta(_ url: URL) async -> TarjetaMusica {
        if let ya = tarjetas[url] { return ya }
        let t = await Task.detached(priority: .utility) { await leer(url) }.value
        tarjetas[url] = t
        return t
    }

    nonisolated private static func leer(_ url: URL) async -> TarjetaMusica {
        let asset = AVURLAsset(url: url)
        var t = TarjetaMusica()
        var todos: [AVMetadataItem] = (try? await asset.load(.commonMetadata)) ?? []
        for formato in (try? await asset.load(.availableMetadataFormats)) ?? [] {
            todos += (try? await asset.loadMetadata(for: formato)) ?? []
        }
        func texto(_ clave: AVMetadataKey) async -> String? {
            for item in AVMetadataItem.metadataItems(from: todos, withKey: clave, keySpace: .common) {
                if let s = try? await item.load(.stringValue), !s.trimmingCharacters(in: .whitespaces).isEmpty {
                    return s.trimmingCharacters(in: .whitespaces)
                }
            }
            return nil
        }
        t.titulo = await texto(.commonKeyTitle)
        t.artista = await texto(.commonKeyArtist)
        t.album = await texto(.commonKeyAlbumName)
        for item in AVMetadataItem.metadataItems(from: todos, withKey: AVMetadataKey.commonKeyArtwork, keySpace: .common) {
            if let d = try? await item.load(.dataValue), let img = UIImage(data: d) {
                t.portada = img
                break
            }
        }
        return t
    }

    /// Los dos colores del degradado de una cancion sin portada: siempre los
    /// mismos para la misma cancion (`degradado_de`, los mismos pares).
    nonisolated static func degradado(_ semilla: String) -> (Color, Color) {
        let pares: [(UInt32, UInt32)] = [
            (0x8e44b8, 0x0a6cd6), (0xc93c35, 0xc77700), (0x1e7a4a, 0x0a6cd6),
            (0x4b49c8, 0x9a3fc4), (0xc77700, 0x8e44b8),
        ]
        let n = semilla.utf8.reduce(UInt32(0)) { $0 &* 31 &+ UInt32($1) }
        let (a, b) = pares[Int(n % UInt32(pares.count))]
        return (hex(a), hex(b))
    }

    nonisolated private static func hex(_ v: UInt32) -> Color {
        Color(red: Double((v >> 16) & 0xff) / 255, green: Double((v >> 8) & 0xff) / 255, blue: Double(v & 0xff) / 255)
    }

    /// El renglon de debajo: el artista y lo que dura (`detalle`).
    nonisolated static func detalle(artista: String?, tiempo: String) -> String {
        switch (artista, tiempo.isEmpty) {
        case let (a?, true): return a
        case let (a?, false): return "\(a) · \(tiempo)"
        case (nil, _): return tiempo
        }
    }

    /// La linea que suena: la ultima con minuto que ya empezo
    /// (`por_donde_va`).
    nonisolated static func porDondeVa(_ trozos: [(ms: Int64?, texto: String)], ms: Int64) -> Int? {
        var donde: Int?
        for (n, t) in trozos.enumerated() {
            guard let m = t.ms else { continue }
            if m <= ms { donde = n } else { break }
        }
        return donde
    }
}

/// La portada en su caja con las esquinas redondeadas: la imagen recortada
/// al centro o un degradado con la nota encima.
struct PortadaMusica: View {
    let tarjeta: TarjetaMusica
    let semilla: String
    let lado: CGFloat
    let radio: CGFloat

    var body: some View {
        Group {
            if let img = tarjeta.portada {
                Image(uiImage: img).resizable().scaledToFill()
            } else {
                let (a, b) = MusicaChat.degradado(semilla)
                LinearGradient(colors: [a, b], startPoint: .topLeading, endPoint: .bottomTrailing)
                    .overlay(Image(systemName: "music.note").font(.system(size: lado * 0.45, weight: .semibold))
                        .foregroundStyle(.white))
            }
        }
        .frame(width: lado, height: lado)
        .clipShape(RoundedRectangle(cornerRadius: radio, style: .continuous))
    }
}

/// **La tarjeta** de la burbuja de una cancion: la portada de 44, el titulo
/// y el artista con lo que dura, y la pastilla de la letra. Tocarla la toca.
struct TarjetaCancion: View {
    let mensaje: MensajeChat
    let chat: String
    let almacen: Almacen
    let url: URL?
    @ObservedObject private var reproductor = ReproductorVoz.compartido
    @State private var tarjeta = TarjetaMusica()
    @State private var karaoke = false

    private var suena: Bool { reproductor.actual == mensaje.id && reproductor.sonando }

    var body: some View {
        HStack(spacing: 12) {
            portada
            textos.frame(maxWidth: .infinity, alignment: .leading)
            Button { karaoke = true } label: {
                Image(systemName: "music.note.list").font(.system(size: 17))
                    .frame(width: 36, height: 36)
                    .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .foregroundStyle(.secondary)
            .accessibilityLabel("Letra")
        }
        .frame(maxWidth: 300, alignment: .leading)
        .contentShape(Rectangle())
        .onTapGesture { alternar() }
        .task(id: url) {
            guard let url else { return }
            LetraEnVivo.compartida.apuntar(url, chat: chat, mensaje: mensaje.id)
            tarjeta = await MusicaChat.tarjeta(url)
        }
        .fullScreenCover(isPresented: $karaoke) {
            VistaKaraoke(id: mensaje.id, letraEscrita: mensaje.transcripcion ?? "", tituloDeReserva: BibliotecaAudio.titulo(de: mensaje),
                         url: url, tarjeta: tarjeta) { karaoke = false }
        }
    }

    private var portada: some View {
        ZStack {
            PortadaMusica(tarjeta: tarjeta, semilla: mensaje.id, lado: 44, radio: 10)
            if suena {
                RoundedRectangle(cornerRadius: 10).fill(.black.opacity(0.35)).frame(width: 44, height: 44)
                Image(systemName: "pause.fill").foregroundStyle(.white)
            }
        }
    }

    private var textos: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(tarjeta.titulo ?? BibliotecaAudio.titulo(de: mensaje))
                .font(.body.weight(.medium)).lineLimit(1)
            let abajo = MusicaChat.detalle(artista: tarjeta.artista, tiempo: tiempo)
            if !abajo.isEmpty {
                Text(abajo).font(.caption.monospacedDigit()).foregroundStyle(.secondary).lineLimit(1)
            }
            if reproductor.actual == mensaje.id {
                TimelineView(.animation(minimumInterval: 0.25, paused: !suena)) { _ in
                    ProgressView(value: reproductor.fraccion).progressViewStyle(.linear)
                }
            }
        }
    }

    private var tiempo: String { mensaje.duracionMs > 0 ? FormatoVoz.marca(ms: mensaje.duracionMs) : "" }

    private func alternar() {
        guard let url else {
            UINotificationFeedbackGenerator().notificationOccurred(.error)
            return
        }
        reproductor.alternar(mensaje.id, url: url, titulo: tarjeta.titulo ?? BibliotecaAudio.titulo(de: mensaje))
    }
}

// MARK: - El karaoke

struct VistaKaraoke: View {
    let id: String
    let letraEscrita: String
    /// Sin etiquetas en el fichero.
    let tituloDeReserva: String
    let url: URL?
    let tarjeta: TarjetaMusica
    let cerrar: () -> Void
    @ObservedObject private var reproductor = ReproductorVoz.compartido
    @AppStorage("musica.tamLetra") private var tam: Double = 22
    /// Hasta cuando manda la mano: mover la letra para 6 s el seguirla.
    @State private var aMano: Date = .distantPast

    private var trozos: [(ms: Int64?, texto: String)] { FormatoVoz.trozos(letraEscrita) }
    private var esLaActual: Bool { reproductor.actual == id }

    var body: some View {
        VStack(spacing: 0) {
            cabecera
            Divider().opacity(0.4)
            letra
        }
        .background(Color(.systemBackground).ignoresSafeArea())
        .onAppear { LetraEnVivo.compartida.abierta = true }
        .onDisappear { LetraEnVivo.compartida.abierta = false }
    }

    private var cabecera: some View {
        HStack(spacing: 14) {
            PortadaMusica(tarjeta: tarjeta, semilla: id, lado: 64, radio: 12)
            VStack(alignment: .leading, spacing: 2) {
                if let t = tarjeta.titulo { Text(t).font(.system(size: 17, weight: .semibold)).lineLimit(1) }
                let abajo = [tarjeta.artista, tarjeta.album].compactMap { $0 }.joined(separator: " · ")
                if !abajo.isEmpty { Text(abajo).font(.system(size: 13)).foregroundStyle(.secondary).lineLimit(1) }
            }
            Spacer(minLength: 0)
            botones
        }
        .buttonStyle(.plain)
        .font(.system(size: 17))
        .padding(.horizontal, 16)
        .padding(.vertical, 12)
    }

    private var botones: some View {
        HStack(spacing: 16) {
            Button { tam = max(14, tam - 2) } label: { Text(verbatim: "A").font(.system(size: 13)) }
                .accessibilityLabel("Letra menor")
            Button { tam = min(44, tam + 2) } label: { Text(verbatim: "A").font(.system(size: 20)) }
                .accessibilityLabel("Letra mayor")
            Button(action: alternar) {
                Image(systemName: esLaActual && reproductor.sonando ? "pause.fill" : "play.fill")
            }
            .disabled(url == nil)
            .accessibilityLabel("Escuchar")
            Button(action: cerrar) { Image(systemName: "xmark") }
                .keyboardShortcut(.cancelAction)
                .accessibilityLabel("Volver")
        }
    }

    @ViewBuilder private var letra: some View {
        let trozos = self.trozos
        if trozos.isEmpty {
            VStack(spacing: 8) {
                Text("Esta canción aún no tiene letra")
                Text("Se pone desde PinDesk en tu ordenador y llega al sincronizar").foregroundStyle(.secondary)
            }
            .font(.system(size: 15))
            .multilineTextAlignment(.center)
            .padding()
            .frame(maxWidth: .infinity, maxHeight: .infinity)
        } else {
            TimelineView(.animation(minimumInterval: 0.2, paused: !(esLaActual && reproductor.sonando))) { _ in
                lineas(trozos)
            }
        }
    }

    private func lineas(_ trozos: [(ms: Int64?, texto: String)]) -> some View {
        let conTiempos = trozos.contains { $0.ms != nil }
        let actual = esLaActual ? MusicaChat.porDondeVa(trozos, ms: reproductor.posicionMs) : nil
        return GeometryReader { geo in
            ScrollViewReader { lector in
                ScrollView {
                    VStack(spacing: 14) {
                        Color.clear.frame(height: geo.size.height / 3)
                        ForEach(trozos.indices, id: \.self) { n in
                            linea(trozos[n], n: n, actual: actual, conTiempos: conTiempos)
                        }
                        Color.clear.frame(height: geo.size.height * 2 / 3)
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.horizontal, 20)
                }
                // Sin un `DragGesture`, que le quitaria el dedo a la letra.
                .onScrollPhaseChange { _, fase in
                    if fase == .interacting || fase == .decelerating { aMano = Date().addingTimeInterval(6) }
                }
                .onChange(of: actual) { _, nueva in
                    guard conTiempos, Date() >= aMano else { return }
                    withAnimation(.easeInOut(duration: 0.35)) {
                        lector.scrollTo(nueva ?? 0, anchor: UnitPoint(x: 0.5, y: 1.0 / 3))
                    }
                }
            }
        }
    }

    private func linea(_ t: (ms: Int64?, texto: String), n: Int, actual: Int?, conTiempos: Bool) -> some View {
        let activa = actual == n
        return Text(t.texto.isEmpty && t.ms != nil ? "♪" : t.texto)
            .font(.system(size: activa ? tam * 1.15 : tam, weight: activa ? .semibold : .regular))
            .foregroundStyle(color(n, actual: actual, conTiempos: conTiempos))
            .multilineTextAlignment(.center)
            .frame(maxWidth: 560)
            .id(n)
            .contentShape(Rectangle())
            .onTapGesture { ir(a: t.ms) }
    }

    private func color(_ n: Int, actual: Int?, conTiempos: Bool) -> Color {
        guard conTiempos, let donde = actual else { return .primary }
        if n == donde { return .accentColor }
        return n < donde ? Color.primary.opacity(0.40) : Color.primary.opacity(0.75)
    }

    private func alternar() {
        guard let url else { return }
        reproductor.alternar(id, url: url, titulo: tarjeta.titulo ?? tituloDeReserva)
    }

    /// Tocar una linea lleva la cancion ahi (y la arranca).
    private func ir(a ms: Int64?) {
        guard let ms, let url else { return }
        aMano = .distantPast
        if !esLaActual {
            reproductor.alternar(id, url: url, titulo: tarjeta.titulo ?? tituloDeReserva)
        } else if !reproductor.sonando {
            reproductor.seguir()
        }
        reproductor.saltar(ms: ms - reproductor.posicionMs)
    }
}
