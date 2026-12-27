// **La llamada con IA en el iPad y el iPhone** (como el Mac 242219d) (Windows 6d42463c, 6ba29c7c, 0d73d3e2,
// 4aadc094, `llamada_con_ia.rs`; Android 0.206 y 0.209–0.216): contestar una
// llamada de PinDesk es querer algo. Tras el recado habla la IA (el modelo
// rapido sin pensar), mira las tareas si hace falta, recuerda toda la
// llamada y se le puede hablar encima para cortarla. Al colgar, si se pidio
// algo, el pedido va al chat «Asistente», que lo hace con sus herramientas.
//
// Lo puro va en el nucleo (`Nucleo.llamadaIa`, `OrejaDeLlamada`): las
// instrucciones, los turnos, la interrupcion, lo de al colgar y la oreja que
// corta el microfono en frases. Aqui lo del aparato (lo mismo que el Mac,
// con la sesion de audio de iOS en modo voz: altavoz y cancelacion de eco):
//
// - **Oir**: AVAudioEngine con el procesado de voz de Apple (cancelacion de
//   eco: su propia voz no se oye a si misma), pasado a 16 kHz mono para la
//   oreja; cada frase acabada pasa a texto con el reconocedor de Apple en el
//   aparato (`TranscriptorVoz`).
// - **Hablar**: frase a frase con la voz del sistema (AVSpeechSynthesizer).
// - **Hablarle encima**: la oreja sigue oyendo mientras habla; si dice que le
//   hablan encima, se calla al momento y la IA no dice el resto.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit

@MainActor
final class ConversacionIa: NSObject, ObservableObject, AVSpeechSynthesizerDelegate {
    enum Estado { case conectando, pensando, hablando, escuchando }

    @Published private(set) var estado = Estado.conectando
    /// Lo ultimo que dijo la IA (bajo el nombre).
    @Published private(set) var dicho = ""
    /// No hay IA (sin clave, sin permiso o se cayo): la llamada cuelga.
    @Published private(set) var sinIa = false
    /// Toca colgar (se despidio, no se la oye...).
    @Published private(set) var tocaColgar = false

    private let nucleo: Nucleo
    private let nombre: String
    private var llamada: LlamadaIa?
    private let oreja: OrejaDeLlamada
    /// Ajustes › Voz (seccion `[llamada]`, como Windows).
    private let deAjustes: AjustesMac?
    private let motor = AVAudioEngine()
    private let voz = AVSpeechSynthesizer()
    private var convertidor: AVAudioConverter?
    private let colaDelOido = DispatchQueue(label: "pindesk.llamada-ia.oido")
    private var empezo = Date()
    private var respondiendo = false
    /// Frases por decir de la respuesta en curso.
    private var porDecir = 0
    private var colgada = false
    /// Para la oreja (en su cola): si suena la IA y si se la puede cortar.
    private let iaSuena = Bandera()
    private let interrumpible = Bandera()

    init(nucleo: Nucleo, nombre: String) {
        self.nucleo = nucleo
        self.nombre = nombre
        deAjustes = try? nucleo.ajustes()
        oreja = OrejaDeLlamada.nueva(sensibilidad: deAjustes?.llamadaSensibilidad ?? 1, altavoz: true)
        super.init()
        voz.delegate = self
    }

    /// El rotulo del estado («Te escucho…»).
    var rotulo: String {
        switch estado {
        case .conectando: Lengua.t("llamada-ia-conectando")
        case .pensando: Lengua.t("llamada-ia-pensando")
        case .hablando: Lengua.t("llamada-ia-hablando")
        case .escuchando: Lengua.t("llamada-ia-escucho")
        }
    }

    // MARK: Empezar

    /// **Empieza a hablar la IA** tras el recado (o al pedirla). Si no hay con
    /// que preguntar, `sinIa` y la llamada cuelga como antes.
    func empezar(recado: String?, laPidio: Bool) {
        empezo = Date()
        let a = try? nucleo.ajustes()
        let ajustes = AjustesIa(motor: a?.asistenteMotor ?? "", pensar: a?.asistentePensar,
                                documentosALaNube: a?.asistenteDocumentosALaNube ?? "")
        let (nucleo, nombre) = (self.nucleo, self.nombre)
        let idioma = Lengua.catalogo.nombreDelIdioma()
        let (adios, repite) = (Lengua.t("llamada-ia-adios"), Lengua.t("llamada-ia-repite"))
        let desfase = desfaseLocalMs()
        Task {
            guard await TranscriptorVoz.autorizar() else { return sinIa = true }
            let r = await Task.detached(priority: .userInitiated) {
                Result {
                    try nucleo.llamadaIa(nombre: nombre, recado: recado, laPidio: laPidio, ajustes: ajustes,
                                         idioma: idioma, adios: adios, repite: repite, desfaseMs: desfase)
                }
            }.value
            guard case .success(let l) = r else { return sinIa = true }
            llamada = l
            empezarAOir()
            contestar()
        }
    }

    // MARK: Hablar

    /// La respuesta de la IA a lo oido, frase a frase.
    private func contestar() {
        guard let llamada, !colgada else { return }
        respondiendo = true
        // Interrumpirla hablandole encima (Ajustes › Voz).
        interrumpible.poner(deAjustes?.llamadaInterrumpir ?? true)
        estado = .pensando
        let muletillas = deAjustes?.llamadaMuletillas ?? true
        let receptor = Receptor { [weak self] f in
            Task { @MainActor in self?.decir(f) }
        } mirando: { [weak self] in
            guard muletillas else { return }
            Task { @MainActor in self?.decir(Lengua.t("llamada-ia-muletilla-mirar")) }
        }
        Task.detached(priority: .userInitiated) { [weak self] in
            let bien = (try? llamada.contestar(frases: receptor)) != nil
            await MainActor.run {
                guard let self else { return }
                self.respondiendo = false
                if !bien {
                    self.decir(Lengua.t("llamada-ia-corte"))
                    self.tocaColgar = true
                } else if self.porDecir == 0 {
                    self.alCallar()
                }
            }
        }
    }

    private func decir(_ frase: String) {
        guard !colgada else { return }
        let t = frase.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !t.isEmpty else { return }
        dicho = t
        estado = .hablando
        iaSuena.poner(true)
        porDecir += 1
        let u = AVSpeechUtterance(string: t)
        let elegida = deAjustes?.llamadaVoz ?? ""
        u.voice = VozAlta.voz(para: Lengua.locale.identifier, preferida: elegida.isEmpty ? nil : elegida)
        voz.speak(u)
    }

    nonisolated func speechSynthesizer(_ s: AVSpeechSynthesizer, didFinish u: AVSpeechUtterance) {
        Task { @MainActor in self.unaMenos() }
    }

    nonisolated func speechSynthesizer(_ s: AVSpeechSynthesizer, didCancel u: AVSpeechUtterance) {
        Task { @MainActor in self.unaMenos() }
    }

    private func unaMenos() {
        porDecir = max(0, porDecir - 1)
        if porDecir == 0, !respondiendo { alCallar() }
    }

    /// Acabo de decir la respuesta: a escuchar, o a colgar si se despidio.
    private func alCallar() {
        iaSuena.poner(false)
        interrumpible.poner(false)
        if llamada?.terminada() == true {
            tocaColgar = true
            return
        }
        estado = .escuchando
    }

    /// **Le hablan encima**: callarla ya; lo que falte no se dice.
    private func interrumpida() {
        guard estado == .hablando || respondiendo else { return }
        llamada?.interrumpir(oido: dicho.isEmpty ? nil : dicho)
        voz.stopSpeaking(at: .immediate)
        porDecir = 0
        iaSuena.poner(false)
        estado = .escuchando
    }

    // MARK: Oir

    private func empezarAOir() {
        // iOS: oir y hablar a la vez por el altavoz, con el procesado de voz.
        let sesion = AVAudioSession.sharedInstance()
        SeguirAlSalir.conversando = true
        try? sesion.setCategory(.playAndRecord, mode: .voiceChat, options: [.defaultToSpeaker, .allowBluetooth])
        try? sesion.setActive(true)
        let entrada = motor.inputNode
        try? entrada.setVoiceProcessingEnabled(true)
        let formato = entrada.outputFormat(forBus: 0)
        guard let destino = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16_000, channels: 1, interleaved: true),
              let c = AVAudioConverter(from: formato, to: destino) else { return sinIa = true }
        convertidor = c
        let oreja = self.oreja
        let (suena, cortable) = (iaSuena, interrumpible)
        let empezo = self.empezo
        entrada.installTap(onBus: 0, bufferSize: 1600, format: formato) { @Sendable [weak self] buffer, _ in
            guard let pcm = ConversacionIa.a16k(buffer, con: c, destino: destino) else { return }
            let ms = Int64(Date().timeIntervalSince(empezo) * 1000)
            let eventos = oreja.trozo(pcm: pcm, ahoraMs: ms, iaHablando: suena.valor, interrumpible: cortable.valor)
            guard !eventos.isEmpty else { return }
            Task { @MainActor in self?.oido(eventos) }
        }
        do {
            try motor.start()
        } catch {
            sinIa = true
        }
    }

    nonisolated private static func a16k(_ b: AVAudioPCMBuffer, con c: AVAudioConverter, destino: AVAudioFormat) -> [Int16]? {
        let capacidad = AVAudioFrameCount(Double(b.frameLength) * destino.sampleRate / b.format.sampleRate) + 32
        guard let salida = AVAudioPCMBuffer(pcmFormat: destino, frameCapacity: capacidad) else { return nil }
        var dado = false
        var error: NSError?
        c.convert(to: salida, error: &error) { _, estado in
            if dado {
                estado.pointee = .noDataNow
                return nil
            }
            dado = true
            estado.pointee = .haveData
            return b
        }
        guard error == nil, let p = salida.int16ChannelData else { return nil }
        return Array(UnsafeBufferPointer(start: p[0], count: Int(salida.frameLength)))
    }

    private func oido(_ eventos: [EventoDeOreja]) {
        for e in eventos {
            switch e {
            case .interrumpe:
                interrumpida()
            case .frase(let wav, _):
                pasarATexto(wav)
            case .mudo:
                dicho = Lengua.t("llamada-ia-sin-oido")
            default:
                break
            }
        }
    }

    /// Una frase del usuario a texto (el reconocedor de Apple en el aparato),
    /// y la respuesta.
    private func pasarATexto(_ wav: Data) {
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-llamada-\(UUID().uuidString).wav")
        guard (try? wav.write(to: url)) != nil else { return }
        Task {
            defer { try? FileManager.default.removeItem(at: url) }
            let trozos = (try? await TranscriptorVoz.transcribir(url, idioma: Lengua.locale)) ?? []
            let texto = trozos.map(\.texto).joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
            guard !texto.isEmpty, let llamada, !colgada else { return }
            if respondiendo || estado == .hablando { interrumpida() }
            llamada.oir(frase: texto)
            contestar()
        }
    }

    // MARK: Colgar

    /// **Cuelga**: calla, deja de oir y, si se pidio algo, lo manda al chat
    /// «Asistente» para que lo haga (en su hilo: el analisis tarda).
    func colgar() {
        guard !colgada else { return }
        colgada = true
        SeguirAlSalir.conversando = false
        voz.stopSpeaking(at: .immediate)
        motor.inputNode.removeTap(onBus: 0)
        motor.stop()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        guard let llamada, llamada.hablo() else { return }
        let segundos = UInt64(max(0, Date().timeIntervalSince(empezo)))
        Task {
            let pedido = await Task.detached(priority: .utility) { llamada.alColgar(segundos: segundos) }.value
            guard let pedido, let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return }
            let nucleo = almacen.nucleo
            guard let chat = try? await Task.detached(operation: { try nucleo.chatAsistente() }).value else { return }
            await almacen.cargarChats()
            if let m = await almacen.escribir(nota: pedido, en: chat.id) {
                _ = AsistenteEnElChat.compartido.alEnviar([m], chat: chat.id, almacen: almacen)
            }
        }
    }
}

/// Lo que dice la IA, de su hilo al de la ventana.
private final class Receptor: FrasesDeLlamada, @unchecked Sendable {
    let alFrase: (String) -> Void
    let alMirar: () -> Void
    init(_ alFrase: @escaping (String) -> Void, mirando: @escaping () -> Void) {
        self.alFrase = alFrase
        self.alMirar = mirando
    }
    func frase(texto: String) { alFrase(texto) }
    func mirando() { alMirar() }
}

/// Un si o no que lee la cola del microfono.
private final class Bandera: @unchecked Sendable {
    private let l = NSLock()
    private var v = false
    var valor: Bool { l.lock(); defer { l.unlock() }; return v }
    func poner(_ x: Bool) { l.lock(); v = x; l.unlock() }
}

// MARK: - «Llamar a la IA…»

/// **«Llamar a la IA…»** de la barra (`bandeja-llamada-ia`): la llamada la
/// pide el usuario; la ventanita con el nombre, lo que hace y colgar.
@MainActor
enum LlamadaConIa {
    static let nombreDeVentanita = "llamada-ia"

    /// **«Llamar a la IA»** (en el iPad, entre las herramientas de voz del
    /// «+»): la ventanita con el nombre, lo que hace y colgar.
    static func llamar(nucleo: Nucleo) {
        let c = ConversacionIa(nucleo: nucleo, nombre: Lengua.t("llamada-ia-nombre"))
        let abierta = Ventanita.abrir(nombreDeVentanita, alCerrar: { c.colgar() }) { cerrar in
            VistaLlamadaIa(c: c, colgar: cerrar)
                .frame(maxWidth: .infinity, maxHeight: .infinity)
                .background(ColoresVoz.fondo.ignoresSafeArea())
        }
        if abierta { c.empezar(recado: nil, laPidio: true) }
    }
}

struct VistaLlamadaIa: View {
    @ObservedObject var c: ConversacionIa
    let colgar: () -> Void

    var body: some View {
        VStack(spacing: 10) {
            Image(systemName: "waveform.circle.fill").font(.system(size: 64)).foregroundStyle(.tint)
            Text(Lengua.t("llamada-ia-nombre")).font(.headline)
            Text(c.sinIa ? Lengua.t("llamada-ia-corte") : c.rotulo).font(.subheadline).foregroundStyle(.secondary)
            if !c.dicho.isEmpty {
                Text(c.dicho).font(.callout).lineLimit(3).multilineTextAlignment(.center)
            }
            Button(role: .destructive, action: colgar) {
                Image(systemName: "phone.down.fill").font(.title).padding(16)
            }
            .buttonStyle(.borderedProminent).tint(.red).clipShape(Circle())
            .keyboardShortcut(.escape, modifiers: [])
        }
        .padding(16)
        .onChange(of: c.tocaColgar) { _, si in if si { Task { try? await Task.sleep(for: .seconds(1.2)); colgar() } } }
        .onChange(of: c.sinIa) { _, si in if si { Task { try? await Task.sleep(for: .seconds(2.5)); colgar() } } }
    }
}
