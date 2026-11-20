// **Jev en la reunion, mientras se graba** (Windows
// `ventana_chat/grabar_clase/reunion.rs` y `escucha.rs`): lo que se oye se
// pasa a texto en vivo con el reconocimiento del Mac (en el aparato) y, a
// cada pausa, la frase va a Jev (`ReunionJev.frase`, del nucleo). Lo que
// sale (tareas y eventos propuestos, decisiones, preguntas sin contestar y
// avisos de los temas) se ensena debajo de la barra; una propuesta se acepta
// (al Inbox de Tareas) o se descarta. Al guardar, el acta va a la nota con
// el formato comun (`acta_viva`), el que leen Windows y el movil.
//
// En el iPad (Mac bf64a4a): lo oido llega del microfono de la grabacion
// (`MicrofonoSuelto.copia`) y las fichas van dentro de la ventanita, debajo
// de la barra, en vez de en un panel suelto.
//
// Sin la clave de TypeSafe o con las siete ideas apagadas, no hay nada de
// esto: se graba como siempre.

import AVFoundation
import PixPinCore
import Speech
import SwiftUI

@MainActor
final class JevEnLaReunion: ObservableObject {
    /// Lo ultimo que dijo Jev (lo mas nuevo arriba; como mucho 3 a la vista).
    @Published private(set) var fichas: [FichaJev] = []
    @Published private(set) var aviso: String?

    let reunion: ReunionJev
    private let nucleo: Nucleo
    private let reconocedor: SFSpeechRecognizer
    private var pedido: SFSpeechAudioBufferRecognitionRequest?
    private var tarea: SFSpeechRecognitionTask?
    private let formato = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: MezclaVoz.muestreo,
                                        channels: 1, interleaved: false)!
    private let empezo = Date()
    /// Lo oido en el pedido de ahora y hasta donde ya fue a Jev.
    private var oido = ""
    private var mandadoHasta = 0
    private var ultimoCambio = Date()
    private var inicioPedido = Date()
    private var inicioFrase: Int64 = 0
    private var reloj: Timer?
    /// Las frases van a Jev de una en una (cada una es una peticion).
    private let cola = DispatchQueue(label: "pindesk.jev.reunion")
    private var enVuelo = 0

    private init(reunion: ReunionJev, nucleo: Nucleo, reconocedor: SFSpeechRecognizer) {
        self.reunion = reunion
        self.nucleo = nucleo
        self.reconocedor = reconocedor
    }

    /// **Si Jev escucha esta reunion**: con su clave, alguna idea encendida y
    /// el reconocimiento del Mac. `nil`: se graba como siempre.
    static func empezar(nucleo: Nucleo, titulo: String, agenda: AgendaDeReunion?,
                        duracionMin: UInt32?) async -> JevEnLaReunion? {
        let textos = Lengua.catalogo
        let r = await Task.detached(priority: .utility) {
            nucleo.reunionJev(titulo: titulo, agenda: agenda, duracionMin: duracionMin, textos: textos)
        }.value
        guard let r, await TranscriptorVoz.autorizar(),
              let rec = TranscriptorVoz.reconocedorLocal(idioma: Lengua.locale) else { return nil }
        let j = JevEnLaReunion(reunion: r, nucleo: nucleo, reconocedor: rec)
        j.nuevoPedido()
        let t = Timer(timeInterval: 0.5, repeats: true) { [weak j] _ in
            MainActor.assumeIsolated { j?.mirar() }
        }
        RunLoop.main.add(t, forMode: .common)
        j.reloj = t
        return j
    }

    private var ahoraMs: Int64 { Int64(Date().timeIntervalSince(empezo) * 1000) }

    /// Un pedido de reconocimiento nuevo (Apple corta cada uno al minuto).
    private func nuevoPedido() {
        tarea?.finish()
        let p = SFSpeechAudioBufferRecognitionRequest()
        p.shouldReportPartialResults = true
        if reconocedor.supportsOnDeviceRecognition { p.requiresOnDeviceRecognition = true }
        pedido = p
        oido = ""
        mandadoHasta = 0
        inicioPedido = Date()
        inicioFrase = ahoraMs
        tarea = reconocedor.recognitionTask(with: p) { [weak self] r, _ in
            guard let r else { return }
            let texto = r.bestTranscription.formattedString
            Task { @MainActor in self?.oir(texto) }
        }
    }

    private func oir(_ texto: String) {
        guard texto != oido else { return }
        if mandadoHasta >= texto.count { inicioFrase = ahoraMs }
        oido = texto
        ultimoCambio = Date()
    }

    /// Cada medio segundo: tras una pausa (1,2 s sin cambios), lo nuevo es una
    /// frase; a los 50 s, otro pedido.
    private func mirar() {
        let pausa = Date().timeIntervalSince(ultimoCambio) > 1.2
        if pausa, oido.count > mandadoHasta {
            let nuevo = String(oido.dropFirst(mandadoHasta)).trimmingCharacters(in: .whitespacesAndNewlines)
            mandadoHasta = oido.count
            if nuevo.split(separator: " ").count >= 3 { mandar(nuevo, desde: inicioFrase, hasta: ahoraMs) }
            inicioFrase = ahoraMs
        }
        if Date().timeIntervalSince(inicioPedido) > 50, pausa { nuevoPedido() }
    }

    /// **Lo que se graba**, tambien al reconocedor (del hilo del sonido).
    nonisolated func dar(_ muestras: [Float]) {
        Task { @MainActor in
            guard let pedido = self.pedido, !muestras.isEmpty,
                  let b = AVAudioPCMBuffer(pcmFormat: self.formato, frameCapacity: AVAudioFrameCount(muestras.count)) else { return }
            b.frameLength = AVAudioFrameCount(muestras.count)
            muestras.withUnsafeBufferPointer { p in
                if let d = b.floatChannelData?[0], let base = p.baseAddress { d.update(from: base, count: muestras.count) }
            }
            pedido.append(b)
        }
    }

    private func mandar(_ frase: String, desde: Int64, hasta: Int64) {
        // Una atascada no amontona: como mucho dos esperando.
        guard enVuelo < 3 else { return }
        enVuelo += 1
        let r = reunion
        cola.async { [weak self] in
            let nuevas = r.frase(ms: desde, finMs: hasta, texto: frase)
            Task { @MainActor in
                guard let self else { return }
                self.enVuelo -= 1
                self.llegaron(nuevas)
            }
        }
    }

    private func llegaron(_ nuevas: [FichaJev]) {
        for f in nuevas {
            if f.tipo == "contestada" {
                fichas.removeAll { $0.tipo == "pregunta" && $0.texto == f.texto }
                continue
            }
            if f.tipo == "decision" {
                aviso = Lengua.t("clase-vivo-decision", ["minuto": f.detalle])
            }
            fichas.insert(f, at: 0)
        }
        if fichas.count > 12 { fichas.removeLast(fichas.count - 12) }
    }

    // MARK: Aceptar y descartar

    func aceptar(_ f: FichaJev) {
        let (r, n, id) = (reunion, nucleo, f.id)
        let desfase = Int64(TimeZone.current.secondsFromGMT()) * 1000
        Task {
            let bien = await Task.detached { (try? r.aceptar(nucleo: n, id: id, desfaseMs: desfase)) ?? false }.value
            fichas.removeAll { $0.id == id && !id.isEmpty }
            aviso = Lengua.t(bien ? (f.tipo == "evento" ? "clase-vivo-evento-apuntado" : "clase-vivo-tarea-apuntada")
                                  : "clase-vivo-no-se-apunto")
        }
    }

    func descartar(_ f: FichaJev) {
        reunion.descartar(id: f.id)
        fichas.removeAll { $0.id == f.id && !f.id.isEmpty }
    }

    func quitar(_ f: FichaJev) {
        fichas.removeAll { $0 == f }
    }

    // MARK: Al terminar

    /// Para de escuchar (lo que quede por oir se pierde: la nota lo tiene).
    func parar() {
        reloj?.invalidate()
        reloj = nil
        pedido?.endAudio()
        tarea?.cancel()
        tarea = nil
        pedido = nil
    }

    /// **El acta a la nota** recien guardada.
    func alaNota(chat: String, voz: String) {
        let (r, n) = (reunion, nucleo)
        // Lo que aun esta en vuelo, primero (en la misma cola).
        cola.async {
            _ = try? r.aLaNota(nucleo: n, chat: chat, voz: voz)
        }
    }
}

/// Las fichas de Jev bajo la barra: lo mas nuevo arriba, con ✓ y ✕ en las
/// propuestas.
struct VistaJevEnLaReunion: View {
    @ObservedObject var j: JevEnLaReunion

    var body: some View {
        VStack(alignment: .leading, spacing: 4) {
            if let a = j.aviso {
                Text(a).font(.system(size: 11)).foregroundStyle(.secondary).lineLimit(1)
            }
            ForEach(Array(j.fichas.prefix(3).enumerated()), id: \.offset) { _, f in
                HStack(spacing: 8) {
                    Text(simbolo(f.tipo)).font(.system(size: 14))
                    VStack(alignment: .leading, spacing: 1) {
                        Text(f.texto).font(.system(size: 12)).lineLimit(1)
                        if !f.detalle.isEmpty {
                            Text(f.detalle).font(.system(size: 10)).foregroundStyle(.secondary).lineLimit(1)
                        }
                    }
                    Spacer()
                    if !f.id.isEmpty {
                        Button { j.aceptar(f) } label: { Image(systemName: "checkmark.circle.fill") }
                            .buttonStyle(.plain).foregroundStyle(.green)
                        Button { j.descartar(f) } label: { Image(systemName: "xmark.circle.fill") }
                            .buttonStyle(.plain).foregroundStyle(.secondary)
                    } else {
                        Button { j.quitar(f) } label: { Image(systemName: "xmark") }
                            .buttonStyle(.plain).foregroundStyle(.secondary)
                    }
                }
                .frame(height: 36)
            }
        }
        .padding(.horizontal, 12).padding(.vertical, 6)
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .background(RoundedRectangle(cornerRadius: 14).fill(Color(white: 0.13)))
        .overlay(RoundedRectangle(cornerRadius: 14).stroke(Color.white.opacity(0.12)))
        .environment(\.colorScheme, .dark)
    }

    private func simbolo(_ tipo: String) -> String {
        switch tipo {
        case "tarea": "＋"
        case "evento": "📅"
        case "decision": "✔︎"
        case "pregunta": "❓"
        case "aviso": "⏳"
        default: "•"
        }
    }
}

/// Lo que va del hilo del sonido a Jev (la escucha, si la hay).
final class OyenteJev: @unchecked Sendable {
    var jev: JevEnLaReunion?
}
