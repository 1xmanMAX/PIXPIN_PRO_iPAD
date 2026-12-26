// **Los mensajes de video cortos** (el usuario, 26-dic-2026, como los de
// Telegram): hasta un minuto, cuadrados y recortados en una forma. Se guardan
// como un MP4 corriente (H.264, 480 x 480, 850 kbit/s: unos 7 MB el minuto
// entero), asi que en Windows y Android se ven como un video; que es de estos y
// su forma lo dice el nombre: `videomensaje-<forma>-<fecha>.mp4`.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit

enum FormaDeVideo: String, CaseIterable, Identifiable {
    case circulo, cuadrado, corazon, hexagono

    var id: String { rawValue }

    var forma: AnyShape {
        switch self {
        case .circulo: AnyShape(Circle())
        case .cuadrado: AnyShape(RoundedRectangle(cornerRadius: 44, style: .continuous))
        case .corazon: AnyShape(FormaDeCorazon())
        case .hexagono: AnyShape(FormaDeHexagono())
        }
    }

    var simbolo: String {
        switch self {
        case .circulo: "circle.fill"
        case .cuadrado: "square.fill"
        case .corazon: "heart.fill"
        case .hexagono: "hexagon.fill"
        }
    }

    var nombre: String {
        switch self {
        case .circulo: "Círculo"
        case .cuadrado: "Cuadrado"
        case .corazon: "Corazón"
        case .hexagono: "Hexágono"
        }
    }

    /// La que dice el nombre de un fichero (el circulo si no se conoce).
    static func de(_ fichero: String) -> FormaDeVideo {
        fichero.split(separator: "-").dropFirst().first.flatMap { FormaDeVideo(rawValue: String($0)) } ?? .circulo
    }
}

struct FormaDeCorazon: Shape {
    func path(in r: CGRect) -> Path {
        func p(_ x: CGFloat, _ y: CGFloat) -> CGPoint { CGPoint(x: r.minX + x * r.width, y: r.minY + y * r.height) }
        var c = Path()
        c.move(to: p(0.5, 0.98))
        c.addCurve(to: p(0, 0.33), control1: p(0.32, 0.86), control2: p(0, 0.62))
        c.addCurve(to: p(0.5, 0.2), control1: p(0, 0), control2: p(0.38, -0.06))
        c.addCurve(to: p(1, 0.33), control1: p(0.62, -0.06), control2: p(1, 0))
        c.addCurve(to: p(0.5, 0.98), control1: p(1, 0.62), control2: p(0.68, 0.86))
        c.closeSubpath()
        return c
    }
}

struct FormaDeHexagono: Shape {
    func path(in r: CGRect) -> Path {
        var c = Path()
        for i in 0 ..< 6 {
            let a = CGFloat(i) * .pi / 3 - .pi / 2
            let q = CGPoint(x: r.midX + cos(a) * r.width / 2, y: r.midY + sin(a) * r.height / 2)
            if i == 0 { c.move(to: q) } else { c.addLine(to: q) }
        }
        c.closeSubpath()
        return c
    }
}

enum VideoCorto {
    static let prefijo = "videomensaje-"
    static let maximo: TimeInterval = 60
    static let lado = 480

    static func nombre(_ forma: FormaDeVideo, _ cuando: Date = Date()) -> String {
        let f = DateFormatter()
        f.locale = Locale(identifier: "en_US_POSIX")
        f.dateFormat = "yyyyMMdd_HHmmss"
        return "\(prefijo)\(forma.rawValue)-\(f.string(from: cuando)).mp4"
    }

    static func es(_ m: MensajeChat) -> Bool {
        m.ruta != nil && m.nombre.hasPrefix(prefijo) && m.nombre.lowercased().hasSuffix(".mp4")
    }

    /// Como se coloca un fotograma de `natural` (con su giro) para llenar el
    /// cuadrado, centrado.
    static func encuadre(_ natural: CGSize, _ giro: CGAffineTransform, lado: CGFloat) -> CGAffineTransform {
        let r = CGRect(origin: .zero, size: natural).applying(giro)
        let k = lado / max(min(abs(r.width), abs(r.height)), 1)
        return giro.concatenating(CGAffineTransform(translationX: -r.minX, y: -r.minY))
            .concatenating(CGAffineTransform(scaleX: k, y: k))
            .concatenating(CGAffineTransform(translationX: (lado - r.width * k) / 2, y: (lado - r.height * k) / 2))
    }

    /// Lo grabado, recortado al cuadrado y comprimido. Devuelve lo que dura.
    static func comprimir(_ entrada: URL, a salida: URL) async throws -> Int64 {
        let a = AVURLAsset(url: entrada)
        guard let v = try await a.loadTracks(withMediaType: .video).first else { throw ErrorVoz.formato("sin imagen") }
        let sonido = try await a.loadTracks(withMediaType: .audio).first
        let dura = try await a.load(.duration)
        let (natural, giro) = try await v.load(.naturalSize, .preferredTransform)
        let capa = AVMutableVideoCompositionLayerInstruction(assetTrack: v)
        capa.setTransform(encuadre(natural, giro, lado: CGFloat(lado)), at: .zero)
        let tramo = AVMutableVideoCompositionInstruction()
        tramo.timeRange = CMTimeRange(start: .zero, duration: dura)
        tramo.layerInstructions = [capa]
        let montaje = AVMutableVideoComposition()
        montaje.renderSize = CGSize(width: lado, height: lado)
        montaje.frameDuration = CMTime(value: 1, timescale: 30)
        montaje.instructions = [tramo]

        let lector = try AVAssetReader(asset: a)
        let deVideo = AVAssetReaderVideoCompositionOutput(videoTracks: [v], videoSettings: [
            kCVPixelBufferPixelFormatTypeKey as String: kCVPixelFormatType_420YpCbCr8BiPlanarVideoRange,
        ])
        deVideo.videoComposition = montaje
        lector.add(deVideo)
        try? FileManager.default.removeItem(at: salida)
        let escritor = try AVAssetWriter(outputURL: salida, fileType: .mp4)
        escritor.shouldOptimizeForNetworkUse = true
        let aVideo = AVAssetWriterInput(mediaType: .video, outputSettings: [
            AVVideoCodecKey: AVVideoCodecType.h264, AVVideoWidthKey: lado, AVVideoHeightKey: lado,
            AVVideoCompressionPropertiesKey: [AVVideoAverageBitRateKey: 850_000, AVVideoMaxKeyFrameIntervalKey: 60,
                                              AVVideoProfileLevelKey: AVVideoProfileLevelH264HighAutoLevel],
        ])
        escritor.add(aVideo)
        var pistas: [(AVAssetReaderOutput, AVAssetWriterInput)] = [(deVideo, aVideo)]
        if let sonido {
            let deAudio = AVAssetReaderTrackOutput(track: sonido, outputSettings: [AVFormatIDKey: kAudioFormatLinearPCM])
            let aAudio = AVAssetWriterInput(mediaType: .audio, outputSettings: [
                AVFormatIDKey: kAudioFormatMPEG4AAC, AVNumberOfChannelsKey: 1, AVSampleRateKey: 44_100, AVEncoderBitRateKey: 64_000,
            ])
            if lector.canAdd(deAudio), escritor.canAdd(aAudio) {
                lector.add(deAudio)
                escritor.add(aAudio)
                pistas.append((deAudio, aAudio))
            }
        }
        guard lector.startReading(), escritor.startWriting() else {
            throw lector.error ?? escritor.error ?? ErrorVoz.formato("no se pudo leer")
        }
        escritor.startSession(atSourceTime: .zero)
        // Las dos pistas a la vez: el escritor las intercala y, de una en una,
        // se quedaria esperando a la otra.
        let grupo = DispatchGroup()
        for (i, (de, a)) in pistas.enumerated() {
            grupo.enter()
            a.requestMediaDataWhenReady(on: DispatchQueue(label: "pindesk.videocorto.\(i)")) {
                while a.isReadyForMoreMediaData {
                    guard let b = de.copyNextSampleBuffer(), a.append(b) else {
                        a.markAsFinished()
                        grupo.leave()
                        return
                    }
                }
            }
        }
        await withCheckedContinuation { (c: CheckedContinuation<Void, Never>) in
            grupo.notify(queue: .global()) { c.resume() }
        }
        await escritor.finishWriting()
        guard escritor.status == .completed, lector.status != .failed else {
            throw escritor.error ?? lector.error ?? ErrorVoz.formato("no se pudo guardar")
        }
        return Int64((dura.seconds * 1000).rounded())
    }

    /// Lo que se dice en un video, pasado a texto (vacio si nada o si no se
    /// pudo).
    static func loDicho(en url: URL) async -> String {
        let a = AVURLAsset(url: url)
        guard let pistas = try? await a.loadTracks(withMediaType: .audio), !pistas.isEmpty,
              let sale = AVAssetExportSession(asset: a, presetName: AVAssetExportPresetAppleM4A) else { return "" }
        let audio = FileManager.default.temporaryDirectory.appendingPathComponent("video-\(UUID().uuidString).m4a")
        defer { try? FileManager.default.removeItem(at: audio) }
        do {
            try await sale.export(to: audio, as: .m4a)
            return try await TranscriptorVoz.transcribir(audio).map(\.texto).joined(separator: " ")
                .trimmingCharacters(in: .whitespacesAndNewlines)
        } catch {
            return ""
        }
    }
}

// MARK: - Verlo

/// La capa de un `AVPlayer`, llenando el cuadrado.
struct CapaDeVideo: UIViewRepresentable {
    let reproductor: AVPlayer?

    final class Vista: UIView {
        override class var layerClass: AnyClass { AVPlayerLayer.self }
        var capa: AVPlayerLayer { layer as! AVPlayerLayer }
    }

    func makeUIView(context: Context) -> Vista {
        let v = Vista()
        v.capa.videoGravity = .resizeAspectFill
        v.isUserInteractionEnabled = false
        return v
    }

    func updateUIView(_ v: Vista, context: Context) { if v.capa.player !== reproductor { v.capa.player = reproductor } }
}

/// El primer fotograma de un video.
struct PrimerFotograma: View {
    let url: URL
    @State private var foto: CGImage?
    private static let hechos: NSCache<NSString, CGImage> = {
        let c = NSCache<NSString, CGImage>()
        c.countLimit = 40
        return c
    }()

    var body: some View {
        Color.gray.opacity(0.35)
            .overlay { if let foto { Image(decorative: foto, scale: 2).resizable().scaledToFill() } }
            .clipped()
            .task(id: url) {
                let clave = url.path as NSString
                if let ya = Self.hechos.object(forKey: clave) { return foto = ya }
                let g = AVAssetImageGenerator(asset: AVURLAsset(url: url))
                g.appliesPreferredTrackTransform = true
                g.maximumSize = CGSize(width: 480, height: 480)
                guard let i = try? await g.image(at: CMTime(value: 1, timescale: 10)).image else { return }
                Self.hechos.setObject(i, forKey: clave)
                foto = i
            }
    }
}

/// **El video en su forma**: un toque lo reproduce con sonido y otro lo para; el
/// aro dice por donde va.
struct VideoRedondo: View {
    let url: URL
    let forma: FormaDeVideo
    let lado: CGFloat
    var empieza = false
    @State private var reproductor: AVPlayer?
    @State private var suena = false
    @State private var dura: Double = 0

    var body: some View {
        ZStack {
            PrimerFotograma(url: url)
            if reproductor != nil { CapaDeVideo(reproductor: reproductor) }
            if !suena {
                Image(systemName: "play.fill")
                    .font(.system(size: lado * 0.13))
                    .foregroundStyle(.white)
                    .frame(width: lado * 0.28, height: lado * 0.28)
                    .background(.black.opacity(0.35), in: Circle())
            }
        }
        .frame(width: lado, height: lado)
        .clipShape(forma.forma)
        .overlay {
            TimelineView(.animation(minimumInterval: 1 / 20, paused: !suena)) { _ in
                forma.forma.trim(from: 0, to: fraccion)
                    .stroke(Color.white, style: StrokeStyle(lineWidth: 4, lineCap: .round))
                    .rotationEffect(forma == .circulo ? .degrees(-90) : .zero)
            }
            .padding(4)
        }
        .overlay(alignment: .bottom) {
            Text(FormatoVoz.marca(ms: Int64(dura * 1000)))
                .font(.system(size: 12, weight: .semibold).monospacedDigit()).foregroundStyle(.white)
                .padding(.horizontal, 8).padding(.vertical, 3)
                .background(.black.opacity(0.45), in: Capsule())
                .padding(.bottom, forma == .corazon ? lado * 0.22 : 10)
                .opacity(suena || dura == 0 ? 0 : 1)
        }
        .contentShape(forma.forma)
        .onTapGesture(perform: alternar)
        .accessibilityElement()
        .accessibilityLabel("Mensaje de vídeo")
        .accessibilityAddTraits(.isButton)
        .accessibilityAction(.default, alternar)
        .task(id: url) {
            dura = (try? await AVURLAsset(url: url).load(.duration).seconds) ?? 0
            if empieza { alternar() }
        }
        .onReceive(NotificationCenter.default.publisher(for: AVPlayerItem.didPlayToEndTimeNotification)) { n in
            guard let i = n.object as? AVPlayerItem, i === reproductor?.currentItem else { return }
            suena = false
            reproductor?.seek(to: .zero)
        }
        .onDisappear {
            reproductor?.pause()
            suena = false
        }
    }

    private var fraccion: CGFloat {
        guard let t = reproductor?.currentTime().seconds, t.isFinite, dura > 0 else { return 0 }
        return min(max(t / dura, 0), 1)
    }

    private func alternar() {
        if suena {
            reproductor?.pause()
            suena = false
            return
        }
        ReproductorVoz.compartido.parar()
        try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .moviePlayback)
        try? AVAudioSession.sharedInstance().setActive(true)
        if reproductor == nil { reproductor = AVPlayer(url: url) }
        reproductor?.play()
        suena = true
    }
}

/// La burbuja del chat: el video en su forma, sin fondo; debajo, su aviso, lo
/// que se dice (si se pide) y la hora.
struct BurbujaVideoCorto<Pie: View>: View {
    let mensaje: MensajeChat
    let aviso: HoraDelMensaje?
    let chat: String
    let almacen: Almacen
    @ViewBuilder let pie: () -> Pie
    @State private var url: URL?
    @State private var conTexto = false
    @Environment(\.escalaChat) private var escala
    @Environment(\.topeBurbujaChat) private var tope

    var body: some View {
        let lado = min(236 * escala, max(tope, 160))
        let forma = FormaDeVideo.de(mensaje.nombre)
        VStack(alignment: .leading, spacing: 6 * escala) {
            if let url {
                VideoRedondo(url: url, forma: forma, lado: lado)
            } else {
                forma.forma.fill(.quaternary).frame(width: lado, height: lado)
                    .overlay { Image(systemName: "video.slash").foregroundStyle(.secondary) }
            }
            if let aviso { TiraDeAviso(mensaje: mensaje, aviso: aviso, chat: chat, almacen: almacen) }
            if conTexto {
                Text(mensaje.texto).font(.system(size: 15 * escala)).fixedSize(horizontal: false, vertical: true)
                    .padding(.horizontal, 12 * escala).padding(.vertical, 8 * escala)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .background(Paleta.chat.burbujaMia, in: RoundedRectangle(cornerRadius: 16 * escala, style: .continuous))
            }
            HStack(spacing: 6 * escala) {
                if !mensaje.texto.isEmpty {
                    Button { withAnimation(.easeOut(duration: 0.18)) { conTexto.toggle() } } label: {
                        Image(systemName: conTexto ? "captions.bubble.fill" : "captions.bubble").font(.system(size: 15 * escala))
                            .frame(width: 30 * escala, height: 24 * escala).contentShape(Rectangle())
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel(conTexto ? "Ocultar lo que dice" : "Leer lo que dice")
                }
                pie().fixedSize()
            }
            .padding(.horizontal, 10 * escala).padding(.vertical, 4 * escala)
            .background(Paleta.chat.burbujaMia, in: Capsule())
            .frame(maxWidth: .infinity, alignment: .trailing)
        }
        .frame(width: lado)
        .foregroundStyle(Paleta.chat.textoMio)
        .task(id: mensaje.id) {
            guard let u = await resolverFichero(mensaje, chat, almacen), FileManager.default.fileExists(atPath: u.path) else { return }
            url = u
        }
    }
}
