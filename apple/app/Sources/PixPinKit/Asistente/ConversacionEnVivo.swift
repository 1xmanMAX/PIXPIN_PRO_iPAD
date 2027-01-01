// **Conversar con PinDesk** (el usuario, 1-ene-2027: «quiero poder así
// conversar… te digo entra a tal PDF, ayúdame, qué significa esa palabra… no sé
// qué significa esta gráfica, tal vez es un escaneado»). Como en Android: el
// microfono queda abierto, se habla y contesta hablando, una cosa tras otra,
// por encima de cualquier pantalla de la app.
//
// Lo hace el agente de la barra (`AgenteMac`) con el motor de Ajustes (Claude o
// DeepSeek): abre documentos, va a su pagina, crea tareas y notas… Si se le
// pregunta por lo que hay delante, mira la pantalla (`FotoDeLaApp`).
//
// **Que conteste enseguida** (el usuario, 1-ene-2027: «priorices la velocidad
// de respuesta como el agente de voz de Claude»):
// - Lo dicho se pasa a texto en cuanto hace una pausa, no al acabar; y segun lo
//   que dijo, se le da la palabra ya o se le espera («abre el…»).
// - Contesta el modelo rapido, con la conexion abierta y las instrucciones ya
//   leidas desde que empieza la charla (`AgenteGlobal.calentar`).
// - La voz arranca con las primeras palabras.
// - Si sigue hablando antes de que conteste, las dos mitades son una pregunta.
//
// **Hablarle encima** la calla y deja lo que estuviera haciendo. ■ la para; el
// microfono se apaga sin acabar la charla; ✕ la acaba.

import AVFoundation
import NaturalLanguage
import PixPinCore
import SwiftUI
import UIKit

/// **De lo que va escribiendo el modelo a frases que decir**, sin esperar al
/// final.
struct FrasesParaDecir {
    private var resto = ""
    /// Si ya salio alguna.
    private(set) var hubo = false

    /// Lo nuevo; lo que ya se puede decir. La primera vez, en cuanto hay media
    /// frase: que empiece a hablar con las primeras palabras.
    mutating func dar(_ t: String) -> [String] {
        resto += t
        var v: [String] = []
        while case let n = Int(hastaDondeDecir(texto: resto, primera: !hubo)), n > 0 {
            let f = String(decoding: Array(resto.utf16.prefix(n)), as: UTF16.self).trimmingCharacters(in: .whitespacesAndNewlines)
            resto = String(decoding: Array(resto.utf16.dropFirst(n)), as: UTF16.self)
            if !f.isEmpty { v.append(f); hubo = true }
        }
        return v
    }

    /// Lo que quedo sin punto.
    mutating func acabar() -> String {
        defer { resto = "" }
        return resto.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Lo que se lee en voz alta: sin asteriscos ni almohadillas.
    static func limpia(_ t: String) -> String {
        VozAlta.paraDecir(t.replacingOccurrences(of: "[*_#`>|]", with: "", options: .regularExpression))
            .trimmingCharacters(in: .whitespacesAndNewlines)
    }
}

/// Lo que se le dice a la charla misma, no al agente.
enum OrdenDeLaCharla: Equatable {
    case callar, terminar

    static func de(_ dicho: String) -> OrdenDeLaCharla? {
        let t = dicho.folding(options: [.diacriticInsensitive, .caseInsensitive], locale: Locale(identifier: "es"))
            .components(separatedBy: CharacterSet.alphanumerics.union(.whitespaces).inverted).joined()
            .split(separator: " ").joined(separator: " ")
        if ["para", "callate", "silencio", "stop", "cancela", "espera", "be quiet"].contains(t) { return .callar }
        if ["adios", "hasta luego", "termina la conversacion", "cierra la conversacion", "cuelga", "eso es todo", "bye", "goodbye",
            "gracias eso es todo", "that is all", "thats all"].contains(t) { return .terminar }
        return nil
    }
}

@MainActor
final class ConversacionEnVivo: NSObject, ObservableObject, AVSpeechSynthesizerDelegate {
    enum Estado { case abriendo, escuchando, pensando, hablando }

    static let compartida = ConversacionEnVivo()

    @Published private(set) var enMarcha = false
    @Published private(set) var estado = Estado.abriendo
    /// Lo ultimo que dijo quien habla y lo ultimo que contesto.
    @Published private(set) var dicho = ""
    @Published private(set) var contestado = ""
    @Published private(set) var microfono = true
    @Published private(set) var aviso: String?
    /// A pantalla completa (`PantallaDeCharla`) o en la pildora.
    @Published var grande = false
    /// El chat donde se escribe lo hablado; `nil`, el del Asistente.
    private var chat: String?

    private let voz = VozQueHabla()
    private var oreja: MicrofonoDeCharla?
    private var ajustes: AjustesMac?
    private var turno = 0
    private var pendiente: String?
    private var pensando = false
    private var porDecir = 0
    private var frases = FrasesParaDecir()
    private var corte: CorteDeCharla?
    /// Lo dicho hasta la ultima pausa, pasandose ya a texto.
    private var adelantado: (id: UInt32, texto: Task<String, Never>)?
    /// Siguio hablando antes de que le contestara: lo de antes, para juntarlo.
    private var aMedias: String?
    private var hablaElUsuario = false
    /// Cuando acabo de hablar, para saber lo que tarda en contestar.
    private var callo: Date?

    override init() {
        super.init()
        voz.delegate = self
    }

    var rotulo: String {
        if let aviso { return aviso }
        if !microfono, estado == .escuchando { return "Micrófono apagado" }
        switch estado {
        case .abriendo: return "Un momento…"
        case .escuchando: return dicho.isEmpty ? "Te escucho. Pregúntame por lo que ves." : "Te escucho…"
        case .pensando: return "Pensando…"
        case .hablando: return "Hablando…"
        }
    }

    // MARK: Empezar y acabar

    func empezar(grande: Bool, chat: String?) {
        guard !enMarcha, let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return }
        (self.grande, self.chat) = (grande, chat)
        enMarcha = true
        // Hablando no se toca la pantalla: que no se apague.
        UIApplication.shared.isIdleTimerDisabled = true
        (estado, dicho, contestado, aviso, microfono) = (.abriendo, "", "", nil, true)
        ajustes = try? almacen.nucleo.ajustes()
        Task {
            guard await GrabadoraVoz.permisoMicrofono() else { return noSePudo("Falta el permiso del micrófono (Ajustes → PinDesk).") }
            guard await TranscriptorVoz.listo() else { return noSePudo(OidosEnVivo.porQueNo) }
            guard enMarcha else { return }
            if MotorDeVoz.deAhora(IdiomasDeVoz.ahora) == .tinyasr { TinyAsr.compartido.precargar(IdiomasDeVoz.ahora) }
            HablaDePokka.compartida.precargar(caliente: true)
            AgenteGlobal.compartido.calentar()
            encenderMicrofono()
        }
    }

    /// Sin microfono (las capturas).
    func ensenar(grande: Bool) {
        self.grande = grande
        enMarcha = true
        estado = .hablando
        dicho = "¿Qué significa esta gráfica?"
        contestado = "Es el diagrama de momentos de la viga: el pico del centro es donde más se dobla."
    }

    private func noSePudo(_ m: String) {
        aviso = m
        estado = .escuchando
        microfono = false
    }

    private func encenderMicrofono() {
        let o = MicrofonoDeCharla(sensibilidad: ajustes?.llamadaSensibilidad ?? 1) { [weak self] e in self?.oido(e) }
        guard o.encender() else { return noSePudo("No se pudo abrir el micrófono.") }
        oreja = o
        (adelantado, aMedias, hablaElUsuario) = (nil, nil, false)
        microfono = true
        aviso = nil
        estado = .escuchando
    }

    func alternarMicrofono() {
        if microfono, let o = oreja {
            o.apagar()
            oreja = nil
            microfono = false
            NivelDeVoz.compartido.callar()
        } else {
            encenderMicrofono()
        }
    }

    func terminar() {
        guard enMarcha else { return }
        parar()
        oreja?.apagar()
        oreja = nil
        enMarcha = false
        UIApplication.shared.isIdleTimerDisabled = false
        NivelDeVoz.compartido.callar()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    /// ■: calla y deja lo que estuviera haciendo.
    func parar() {
        aMedias = nil
        dejarElTurno()
    }

    private func dejarElTurno() {
        turno += 1
        corte?.parado = true
        corte = nil
        pensando = false
        pendiente = nil
        voz.stopSpeaking(at: .immediate)
        porDecir = 0
        oreja?.suena(false)
        estado = .escuchando
    }

    // MARK: Oir

    private func oido(_ e: EventoDeOreja) {
        switch e {
        case .interrumpe:
            hablaElUsuario = true
            if estado == .hablando || pensando { dejarElTurno() }
        case .empieza:
            hablaElUsuario = true
            guard pensando else { break }
            // Aun no habia contestado: no habia acabado de preguntar.
            let antes = frases.hubo ? nil : dicho
            dejarElTurno()
            aMedias = antes
        case .pausa(let id, let wav):
            let t = Task { await TranscriptorVoz.frase(wav: wav) }
            adelantado = (id, t)
            Task {
                let texto = await t.value
                guard adelantado?.id == id else { return }
                // Lo que se va entendiendo, a la vista.
                if !texto.isEmpty, !pensando, estado == .escuchando {
                    dicho = aMedias.map { $0 + " " + texto } ?? texto
                    contestado = ""
                }
                oreja?.entendido(id, texto)
            }
        case .sigue:
            adelantado = nil
        case .frase(let wav, _):
            hablaElUsuario = false
            callo = Date()
            let ya = adelantado?.texto
            adelantado = nil
            Task {
                var t = await ya?.value ?? ""
                if t.isEmpty { t = await TranscriptorVoz.frase(wav: wav) }
                guard enMarcha else { return }
                if t.isEmpty { retomar() } else { atender(t) }
            }
        case .ruido:
            hablaElUsuario = false
            adelantado = nil
            retomar()
        case .mudo:
            aviso = Lengua.t("llamada-ia-sin-oido")
        default:
            break
        }
    }

    /// No dijo nada mas: se contesta a lo que habia dicho.
    private func retomar() {
        guard let t = aMedias, !pensando, !hablaElUsuario else { return }
        aMedias = nil
        preguntar(t)
    }

    private func atender(_ nuevo: String) {
        contestado = ""
        aviso = nil
        switch OrdenDeLaCharla.de(nuevo) {
        case .callar: dicho = nuevo; return parar()
        case .terminar: dicho = nuevo; return terminar()
        case nil: break
        }
        let t = aMedias.map { $0 + " " + nuevo } ?? nuevo
        dicho = t
        // Lo nuevo manda sobre lo que estuviera diciendo o haciendo.
        if pensando || estado == .hablando { dejarElTurno() }
        // Mientras se pasaba a texto siguio hablando: se espera a que acabe.
        aMedias = hablaElUsuario ? t : nil
        if !hablaElUsuario { preguntar(t) }
    }

    private func preguntar(_ t: String) {
        turno += 1
        let este = turno
        let c = CorteDeCharla()
        corte = c
        pensando = true
        estado = .pensando
        frases = FrasesParaDecir()
        oreja?.cortable(ajustes?.llamadaInterrumpir ?? true)
        Task {
            let f = await AgenteGlobal.compartido.pedirHablando(t, corte: c, alPaso: { [weak self] trozo in
                guard let self, este == self.turno else { return }
                self.contestado += trozo
                self.frases.dar(trozo).forEach(self.decir)
            }, alMirar: { [weak self] in
                // Va a buscar algo: que no parezca que no oyo.
                guard let self, este == self.turno, !self.frases.hubo, self.porDecir == 0 else { return }
                self.decir(IdiomasDeVoz.primero == "en" ? "Let me check." : "A ver, lo miro.")
            })
            guard este == turno, enMarcha else { return }
            pensando = false
            let ultima = frases.acabar()
            if let f {
                // Lo que se dijo mientras escribia ya va dicho; si no escribio
                // nada (lo hizo al instante), la respuesta.
                if frases.hubo { decir(ultima) } else { decir(f.texto) }
                if !f.texto.isEmpty { contestado = f.texto }
                if f.ok, !f.alInstante { guardar(t, f.texto) }
            } else {
                decir("No pude contestar.")
            }
            if porDecir == 0 { callada() }
        }
    }

    /// **Lo hablado, escrito en su chat**, como si se hubiera tecleado: se lee
    /// despues y la IA del chat lo recuerda.
    private func guardar(_ dicho: String, _ contestado: String) {
        guard let almacen = HacerPedidos.compartidos.almacenDeLaApp, !contestado.isEmpty else { return }
        let (nucleo, destino) = (almacen.nucleo, chat)
        Task {
            let en = await Task.detached(priority: .utility) { () -> String? in
                guard let c = try? destino ?? nucleo.chatAsistente().id else { return nil }
                return (try? nucleo.iaGuardarHablado(chat: c, dicho: dicho, contestado: contestado)) == nil ? nil : c
            }.value
            if let en, almacen.mensajes[en] != nil { await almacen.abrir(chat: en) }
        }
    }

    // MARK: Hablar

    private func decir(_ t: String) {
        let limpia = FrasesParaDecir.limpia(t)
        guard enMarcha, !limpia.isEmpty else { return }
        estado = .hablando
        oreja?.suena(true)
        porDecir += 1
        let u = AVSpeechUtterance(string: limpia)
        u.voice = vozPara(limpia)
        voz.speak(u)
    }

    /// La del idioma en que contesta, entre los dos que se hablan.
    private func vozPara(_ t: String) -> AVSpeechSynthesisVoice? {
        let idiomas = IdiomasDeVoz.ahora
        var idioma = idiomas[0]
        if idiomas.count > 1, t.count > 12 {
            let r = NLLanguageRecognizer()
            r.languageConstraints = idiomas.map { NLLanguage($0) }
            r.processString(t)
            if let l = r.dominantLanguage?.rawValue { idioma = l }
        }
        let elegida = ajustes?.llamadaVoz ?? ""
        let deSuIdioma = !elegida.isEmpty && AVSpeechSynthesisVoice(identifier: elegida)?.language.hasPrefix(idioma) == true
        return VozAlta.voz(para: IdiomasDeVoz.locale(idioma).identifier, preferida: deSuIdioma ? elegida : VozAlta.preferida(lengua: idioma))
    }

    nonisolated func speechSynthesizer(_ s: AVSpeechSynthesizer, didStart u: AVSpeechUtterance) {
        Task { @MainActor in
            guard let c = self.callo else { return }
            self.callo = nil
            NSLog("PinDeskLatencia: empezo a contestar %.0f ms despues de cerrar la frase", Date().timeIntervalSince(c) * 1000)
        }
    }

    nonisolated func speechSynthesizer(_ s: AVSpeechSynthesizer, didFinish u: AVSpeechUtterance) {
        Task { @MainActor in
            guard self.porDecir > 0 else { return }
            self.porDecir -= 1
            guard self.porDecir == 0 else { return }
            self.callada()
            if self.pensando { self.estado = .pensando }
        }
    }

    private func callada() {
        oreja?.suena(false)
        estado = .escuchando
    }
}

/// Si se pidio parar este turno (lo mira el agente desde su hilo).
final class CorteDeCharla: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var v = false
    var parado: Bool {
        get { cerrojo.withLock { v } }
        set { cerrojo.withLock { v = newValue } }
    }
}

// MARK: - El microfono de la charla

/// El microfono con cancelacion de eco y la oreja del nucleo, que corta en
/// frases y avisa si le hablan encima.
@MainActor
final class MicrofonoDeCharla {
    private let motor = AVAudioEngine()
    private let oreja: OrejaDeLlamada
    private let alOir: @MainActor (EventoDeOreja) -> Void
    private let sonando = CorteDeCharla(), interrumpible = CorteDeCharla()

    init(sensibilidad: UInt8, alOir: @escaping @MainActor (EventoDeOreja) -> Void) {
        oreja = OrejaDeLlamada.nueva(sensibilidad: sensibilidad, altavoz: true)
        self.alOir = alOir
    }

    func suena(_ si: Bool) { sonando.parado = si }
    /// Lo que se entendio en una pausa: segun acabe, cierra la frase o espera.
    func entendido(_ id: UInt32, _ texto: String) { oreja.entendido(id: id, texto: texto) }
    func cortable(_ si: Bool) { interrumpible.parado = si }

    func encender() -> Bool {
        let sesion = AVAudioSession.sharedInstance()
        SeguirAlSalir.conversando = true
        try? sesion.setCategory(.playAndRecord, mode: .voiceChat, options: [.defaultToSpeaker, .allowBluetooth])
        try? sesion.setActive(true)
        let entrada = motor.inputNode
        try? entrada.setVoiceProcessingEnabled(true)
        let formato = entrada.outputFormat(forBus: 0)
        guard formato.sampleRate > 0,
              let destino = AVAudioFormat(commonFormat: .pcmFormatInt16, sampleRate: 16_000, channels: 1, interleaved: true),
              let c = AVAudioConverter(from: formato, to: destino) else { return false }
        let (oreja, suena, cortable, alOir, empezo) = (self.oreja, sonando, interrumpible, self.alOir, Date())
        entrada.installTap(onBus: 0, bufferSize: 1600, format: formato) { @Sendable buffer, _ in
            guard let pcm = ConversacionIa.a16k(buffer, con: c, destino: destino) else { return }
            NivelDeVoz.compartido.oir(pcm)
            let ms = Int64(Date().timeIntervalSince(empezo) * 1000)
            let eventos = oreja.trozo(pcm: pcm, ahoraMs: ms, iaHablando: suena.parado, interrumpible: cortable.parado)
            guard !eventos.isEmpty else { return }
            Task { @MainActor in eventos.forEach(alOir) }
        }
        do { try motor.start() } catch {
            entrada.removeTap(onBus: 0)
            return false
        }
        return true
    }

    func apagar() {
        SeguirAlSalir.conversando = false
        motor.inputNode.removeTap(onBus: 0)
        motor.stop()
    }
}

// MARK: - La pildora

/// Pequena y encima de todo, para no tapar lo que se mira. Se arrastra.
struct PildoraDeCharla: View {
    @ObservedObject var c: ConversacionEnVivo
    let cerrar: () -> Void
    @State private var corrida = CGSize.zero
    @GestureState private var arrastre = CGSize.zero
    @Environment(\.accessibilityReduceMotion) private var quieto

    private var lectura: String {
        if c.estado == .hablando || (c.estado == .escuchando && !c.contestado.isEmpty) { return c.contestado }
        return c.dicho
    }

    var body: some View {
        HStack(spacing: 12) {
            Image(systemName: c.estado == .pensando ? "sparkles" : "waveform")
                .font(.system(size: 20, weight: .semibold))
                .foregroundStyle(c.estado == .escuchando && c.microfono ? Color.green : Color.accentColor)
                .symbolEffect(.variableColor.iterative, isActive: !quieto && (c.estado != .escuchando || c.microfono))
                .frame(width: 28)
            VStack(alignment: .leading, spacing: 2) {
                Text(c.rotulo).font(.subheadline.weight(.semibold)).lineLimit(2)
                if !lectura.isEmpty {
                    Text(FrasesParaDecir.limpia(lectura)).font(.caption).foregroundStyle(.secondary).lineLimit(3)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .contentShape(Rectangle())
            .onTapGesture { c.grande = true }
            .accessibilityAddTraits(.isButton)
            .accessibilityHint("A pantalla completa")
            if c.estado == .hablando || c.estado == .pensando {
                boton("stop.fill", "Parar", accion: c.parar)
            } else {
                boton(c.microfono ? "mic.fill" : "mic.slash.fill", c.microfono ? "Apagar el micrófono" : "Encender el micrófono",
                      accion: c.alternarMicrofono)
            }
            boton("xmark", "Terminar la conversación", accion: cerrar)
        }
        .padding(.leading, 16).padding(.trailing, 8).padding(.vertical, 8)
        .cristal(RoundedRectangle(cornerRadius: 28))
        .offset(x: corrida.width + arrastre.width, y: corrida.height + arrastre.height)
        .gesture(DragGesture(minimumDistance: 8).updating($arrastre) { v, s, _ in s = v.translation }
            .onEnded { v in
                corrida.height = min(0, max(-600, corrida.height + v.translation.height))
            })
        .accessibilityElement(children: .contain)
    }

    private func boton(_ icono: String, _ nombre: String, accion: @escaping () -> Void) -> some View {
        Button(action: accion) {
            Image(systemName: icono).font(.system(size: 16, weight: .semibold))
                .frame(width: 42, height: 42)
                .background(Color.primary.opacity(0.08), in: Circle())
                .contentShape(Circle())
        }
        .buttonStyle(.plain)
        .accessibilityLabel(nombre)
    }
}
