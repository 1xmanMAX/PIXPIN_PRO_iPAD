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

/// **Las marcas de señalar** que trae lo que dice el agente: una letra que no se
/// ve ni se lee (`SenalDelAgente`), justo delante de la frase que habla de eso.
enum MarcasDelAgente {
    private static func es(_ u: Unicode.Scalar) -> Bool { (0xE000 ..< 0xF000).contains(u.value) }

    static func sin(_ t: String) -> String {
        guard t.unicodeScalars.contains(where: es) else { return t }
        return String(String.UnicodeScalarView(t.unicodeScalars.filter { !es($0) }))
    }

    /// El texto y, de cada marca, por donde va (de 0 a 1).
    static func sacar(_ t: String) -> (texto: String, marcas: [(marca: UInt32, a: Double)]) {
        var fuera = String.UnicodeScalarView(), v: [(UInt32, Int)] = []
        for u in t.unicodeScalars { if es(u) { v.append((u.value, fuera.count)) } else { fuera.append(u) } }
        let n = Double(max(fuera.count, 1))
        return (String(fuera), v.map { ($0.0, Double($0.1) / n) })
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

    @Published private(set) var enMarcha = false { didSet { contarDondeEsta() } }
    @Published private(set) var estado = Estado.abriendo
    /// Lo ultimo que dijo quien habla y lo ultimo que contesto.
    @Published private(set) var dicho = ""
    @Published private(set) var contestado = "" {
        didSet { if contestado.isEmpty { deAntes = false } }
    }
    /// Lo que se ve es de la pregunta anterior: aun no llego la nueva.
    @Published private(set) var deAntes = false
    /// **Lo que contesta, a la vista** (tambien plegada); se esconde con su
    /// boton y se recuerda.
    @Published var verMensaje = UserDefaults.standard.object(forKey: "pindesk.charla.mensaje") as? Bool ?? true {
        didSet { UserDefaults.standard.set(verMensaje, forKey: "pindesk.charla.mensaje") }
    }
    @Published var sitioDelMensaje = CGSize.zero
    @Published private(set) var microfono = true
    @Published private(set) var aviso: String?
    /// Plegada en una pestaña del borde (`BarraDeCharla.swift`).
    @Published var plegada = false { didSet { contarDondeEsta() } }
    /// Contesta hablando, o solo por escrito.
    @Published var conVoz = UserDefaults.standard.object(forKey: "pindesk.charla.voz") as? Bool ?? true {
        didSet {
            UserDefaults.standard.set(conVoz, forKey: "pindesk.charla.voz")
            guard !conVoz else { return }
            voz.stopSpeaking(at: .immediate)
            porDecir = 0
            callada()
            if pensando { estado = .pensando }
        }
    }
    /// **Pulsar para hablar**: solo oye con el boton del microfono pulsado.
    @Published var pulsar = UserDefaults.standard.bool(forKey: "pindesk.charla.pulsar") {
        didSet {
            UserDefaults.standard.set(pulsar, forKey: "pindesk.charla.pulsar")
            (adelantado, aMedias, hablaElUsuario) = (nil, nil, false)
            oreja?.soloPulsando(pulsar)
            pulsado = false
            guard enMarcha else { return }
            // Cambiar de modo la deja lista, estuviera como estuviera.
            dejarElTurno()
            aviso = nil
            if pulsar, oreja?.vivo != true { encenderMicrofono() }
        }
    }
    /// El boton esta pulsado.
    @Published private(set) var pulsado = false
    /// Se toco sin mantener: sigue oyendo hasta que se vuelva a tocar.
    @Published private(set) var sinManos = false
    private var desdePulsado = Date()
    /// Pulsando para hablar, prefiere escribir ahora.
    @Published private(set) var prefiereEscribir = false
    /// **Cuando sale la caja de escribir**: con el microfono cerrado (el
    /// usuario, 2-ene-2027: hablando no hace falta y estorba).
    var conCaja: Bool { !microfono || prefiereEscribir }
    /// Plegada es una pestaña en un borde: en cual y a que altura (0 a 1).
    @Published var pestanaALaDerecha = UserDefaults.standard.bool(forKey: "pindesk.charla.derecha") {
        didSet { UserDefaults.standard.set(pestanaALaDerecha, forKey: "pindesk.charla.derecha") }
    }
    @Published var alturaDePestana = UserDefaults.standard.object(forKey: "pindesk.charla.altura") as? Double ?? 0.44 {
        didSet { UserDefaults.standard.set(alturaDePestana, forKey: "pindesk.charla.altura") }
    }
    /// Lo que señala en lo que aun no ha dicho, y en cada frase que dice.
    private var senales: [UInt32: SenalDelAgente] = [:]
    private var enLaFrase: [ObjectIdentifier: [(senal: SenalDelAgente, a: Double)]] = [:]
    private var sinFrase: [SenalDelAgente] = []
    /// Esta haciendo un dibujo: tarda mas.
    @Published private(set) var dibujando = false

    private func contarDondeEsta() { CharlaALaVista.compartida.poner(enMarcha && !plegada) }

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
    private var vigia: Task<Void, Never>?
    /// La ultima vez que se movio el turno de ahora.
    private var senal = Date()

    override init() {
        super.init()
        voz.delegate = self
    }

    var rotulo: String {
        if let aviso { return aviso }
        if pulsado { return sinManos ? "Toca para enviar" : "Suelta para enviar" }
        if !microfono, estado == .escuchando { return "Micrófono cerrado" }
        if pulsar, estado == .escuchando { return "Toca o mantén el micrófono" }
        switch estado {
        case .abriendo: return "Un momento…"
        case .escuchando: return dicho.isEmpty ? "Te escucho" : "Te escucho…"
        case .pensando: return dibujando ? "Dibujando…" : "Pensando…"
        case .hablando: return "Hablando…"
        }
    }

    // MARK: Empezar y acabar

    func empezar(chat: String?) {
        plegada = false
        guard !enMarcha, let almacen = HacerPedidos.compartidos.almacenDeLaApp else { return }
        self.chat = chat
        enMarcha = true
        // Hablando no se toca la pantalla: que no se apague.
        UIApplication.shared.isIdleTimerDisabled = true
        (estado, dicho, contestado, aviso, microfono, prefiereEscribir) = (.abriendo, "", "", nil, true, false)
        AgenteGlobal.compartido.ponerNombre()
        ajustes = try? almacen.nucleo.ajustes()
        Task {
            guard await GrabadoraVoz.permisoMicrofono() else { return noSePudo("Falta el permiso del micrófono (Ajustes → PinDesk).") }
            guard await TranscriptorVoz.listo() else { return noSePudo(OidosEnVivo.porQueNo) }
            guard enMarcha else { return }
            if MotorDeVoz.deAhora(IdiomasDeVoz.ahora) == .tinyasr { TinyAsr.compartido.precargar(IdiomasDeVoz.ahora) }
            HablaDePokka.compartida.precargar(caliente: true)
            encenderMicrofono()
            vigilar()
            await saludar()
        }
    }

    /// **Empieza ella**: por su nombre y por donde iban, si no le hablan antes.
    private func saludar() async {
        let este = turno
        let t = await AgenteGlobal.compartido.saludar()
        guard enMarcha else { return }
        guard !t.isEmpty else { return AgenteGlobal.compartido.calentar() }
        guard este == turno, estado == .escuchando, !hablaElUsuario, !pulsado, dicho.isEmpty else { return }
        contestado = t
        decir(t)
    }

    /// Sin microfono (las capturas).
    func ensenar(plegada: Bool) {
        self.plegada = plegada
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

    /// **Que no se quede colgada**: si el sistema apago el microfono (otra app,
    /// otros cascos, la propia voz al arrancar), se vuelve a encender; y un
    /// turno que no da senales se deja.
    private func vigilar() {
        vigia?.cancel()
        vigia = Task { [weak self] in
            while !Task.isCancelled {
                try? await Task.sleep(for: .seconds(2))
                guard let self, self.enMarcha, !Task.isCancelled else { return }
                if self.microfono, !self.pulsado, UIApplication.shared.applicationState == .active, self.oreja?.vivo != true {
                    self.volverAOir()
                }
                if self.pensando, self.porDecir == 0, Date().timeIntervalSince(self.senal) > (self.dibujando ? 240 : 75) {
                    self.dejarElTurno()
                    self.decir(IdiomasDeVoz.primero == "en" ? "That took too long. Ask me again." : "Tardó demasiado. Pregúntamelo otra vez.")
                }
            }
        }
    }

    /// El microfono otra vez, sin tocar lo que este diciendo o pensando.
    private func volverAOir() {
        oreja?.apagar()
        let o = MicrofonoDeCharla(sensibilidad: ajustes?.llamadaSensibilidad ?? 1) { [weak self] e in self?.oido(e) }
        guard o.encender() else { oreja = nil; return }
        o.soloPulsando(pulsar)
        o.cortable(ajustes?.llamadaInterrumpir ?? true)
        o.suena(estado == .hablando)
        oreja = o
        (adelantado, hablaElUsuario) = (nil, false)
    }

    private func encenderMicrofono() {
        oreja?.apagar()
        oreja = nil
        let o = MicrofonoDeCharla(sensibilidad: ajustes?.llamadaSensibilidad ?? 1) { [weak self] e in self?.oido(e) }
        guard o.encender() else { return noSePudo("No se pudo abrir el micrófono.") }
        o.soloPulsando(pulsar)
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

    /// De la voz a escribir, y al reves.
    func escribirEnVezDeHablar() { prefiereEscribir = true }

    func volverALaVoz() {
        prefiereEscribir = false
        if !microfono { encenderMicrofono() }
    }

    /// **El dedo, en el microfono** (pulsar para hablar): la calla y oye. Se
    /// puede mantener, y al soltar se envia; o tocar una vez para hablar y otra
    /// para enviar.
    func pulsarMicrofono() {
        guard pulsar else { return }
        // El segundo toque: se envia al levantarlo.
        guard !pulsado else { return }
        if oreja?.vivo != true { encenderMicrofono() }
        guard let o = oreja else { return }
        UIImpactFeedbackGenerator(style: .medium).impactOccurred()
        dejarElTurno()
        aviso = nil
        dicho = ""
        (pulsado, sinManos) = (true, false)
        desdePulsado = Date()
        o.pulsado(true)
    }

    /// **Se levanta**: tras un toque corto sigue oyendo; si no, a la IA.
    func soltarMicrofono() {
        guard pulsado else { return }
        if !sinManos, Date().timeIntervalSince(desdePulsado) < 0.35 {
            sinManos = true
            return
        }
        (pulsado, sinManos) = (false, false)
        UIImpactFeedbackGenerator(style: .light).impactOccurred()
        let este = turno
        estado = .pensando
        Task {
            // La ultima silaba aun esta llegando.
            try? await Task.sleep(for: .milliseconds(180))
            guard este == turno else { return }
            guard let wav = oreja?.pulsado(false) else { estado = .escuchando; return }
            callo = Date()
            let t = await TranscriptorVoz.frase(wav: wav)
            guard enMarcha, este == turno else { return }
            if t.isEmpty {
                estado = .escuchando
                aviso = "No te entendí. Prueba otra vez."
            } else {
                atender(t)
            }
        }
    }

    func terminar() {
        guard enMarcha else { return }
        vigia?.cancel()
        parar()
        oreja?.apagar()
        oreja = nil
        (pulsado, sinManos) = (false, false)
        enMarcha = false
        PunteroDelAgente.compartido.quitar()
        AgenteGlobal.compartido.despedirse()
        UIApplication.shared.isIdleTimerDisabled = false
        NivelDeVoz.compartido.callar()
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }

    /// Lo que se le escribe, como si se dijera.
    func escribir(_ t: String) {
        let t = t.trimmingCharacters(in: .whitespacesAndNewlines)
        guard enMarcha, !t.isEmpty else { return }
        (adelantado, aMedias, hablaElUsuario) = (nil, nil, false)
        callo = Date()
        atender(t)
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
        dibujando = false
        pendiente = nil
        (senales, enLaFrase, sinFrase) = ([:], [:], [])
        PunteroDelAgente.compartido.quitar()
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
                if !texto.isEmpty, oreja?.esEco(texto) != true, !pensando, estado == .escuchando {
                    dicho = aMedias.map { $0 + " " + texto } ?? texto
                    // Lo que contesto antes sigue a la vista hasta lo nuevo.
                    deAntes = !contestado.isEmpty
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
                // Su propia voz, que entro por el microfono, no es una pregunta.
                if t.isEmpty || oreja?.esEco(t) == true { retomar() } else { atender(t) }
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
        senal = Date()
        deAntes = !contestado.isEmpty
        estado = .pensando
        frases = FrasesParaDecir()
        (senales, sinFrase) = ([:], [])
        dibujando = agentePideDibujo(pedido: t)
        // Un dibujo se escribe entero antes de verse: que no parezca callada.
        if dibujando { decir(IdiomasDeVoz.primero == "en" ? "Sure, let me draw it." : "Claro, ahora lo dibujo.") }
        oreja?.cortable(ajustes?.llamadaInterrumpir ?? true)
        Task {
            let f = await AgenteGlobal.compartido.pedirHablando(t, corte: c, alPaso: { [weak self] trozo in
                guard let self, este == self.turno else { return }
                self.senal = Date()
                let visto = MarcasDelAgente.sin(trozo)
                if !visto.isEmpty {
                    self.contestado = self.deAntes ? visto : self.contestado + visto
                    self.deAntes = false
                }
                self.frases.dar(trozo).forEach(self.decir)
            }, alMirar: { [weak self] in
                // Va a buscar algo: que no parezca que no oyo.
                guard let self, este == self.turno else { return }
                self.senal = Date()
                guard !self.frases.hubo, self.porDecir == 0, !self.dibujando else { return }
                self.decir(IdiomasDeVoz.primero == "en" ? "Let me check." : "A ver, lo miro.")
            }, alSenalar: { [weak self] n, s in
                guard let self, este == self.turno else { return }
                self.senales[n] = s
            })
            guard este == turno, enMarcha else { return }
            // «Te llamas Lola»: su puntero, tambien.
            AgenteGlobal.compartido.ponerNombre()
            pensando = false
            dibujando = false
            let ultima = frases.acabar()
            if let f {
                // Lo que se dijo mientras escribia ya va dicho; si no escribio
                // nada (lo hizo al instante), la respuesta.
                if frases.hubo || !MarcasDelAgente.sacar(ultima).marcas.isEmpty { decir(ultima) } else { decir(f.texto) }
                if !f.texto.isEmpty { contestado = f.texto; deAntes = false }
                if f.ok, !f.alInstante { guardar(t, f.texto) }
            } else {
                (contestado, deAntes) = ("No pude contestar. Prueba otra vez.", false)
                decir(contestado)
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
        let (texto, marcas) = MarcasDelAgente.sacar(t)
        let limpia = FrasesParaDecir.limpia(texto)
        var suyas = sinFrase.map { (senal: $0, a: 0.0) }
        sinFrase = []
        suyas += marcas.compactMap { m in senales.removeValue(forKey: m.marca).map { (senal: $0, a: m.a) } }
        guard enMarcha else { return }
        // Una marca suelta va con lo siguiente que diga.
        if limpia.isEmpty { sinFrase = suyas.map(\.senal); return }
        guard conVoz else {
            let n = Double(max(suyas.count, 1))
            suyas.forEach { PunteroDelAgente.compartido.encolar($0.senal, segundos: max(1.8, Double(limpia.count) * 0.055 / n)) }
            return
        }
        estado = .hablando
        oreja?.suena(true)
        oreja?.dijo(limpia)
        porDecir += 1
        let u = AVSpeechUtterance(string: limpia)
        u.voice = vozPara(limpia)
        if !suyas.isEmpty { enLaFrase[ObjectIdentifier(u)] = suyas }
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
        let (id, letras) = (ObjectIdentifier(u), Double(u.speechString.count))
        Task { @MainActor in
            // Señala a la vez que lo dice.
            for (s, a) in self.enLaFrase.removeValue(forKey: id) ?? [] {
                let este = self.turno
                Task {
                    if a > 0.02 { try? await Task.sleep(for: .seconds(a * letras * 0.062)) }
                    if este == self.turno, self.enMarcha { PunteroDelAgente.compartido.mostrar(s) }
                }
            }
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
        // Lo ultimo que señalo se queda un momento, para mirarlo.
        PunteroDelAgente.compartido.quitar(tras: 5)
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
    private let pulsando = LoPulsado()
    private let latido = Latido()

    /// Si sigue oyendo de verdad: a veces el motor dice que si y no llega nada.
    var vivo: Bool { motor.isRunning && latido.hace < 3 }

    init(sensibilidad: UInt8, alOir: @escaping @MainActor (EventoDeOreja) -> Void) {
        oreja = OrejaDeLlamada.nueva(sensibilidad: sensibilidad, altavoz: true)
        self.alOir = alOir
    }

    func suena(_ si: Bool) { sonando.parado = si }
    /// Lo que se entendio en una pausa: segun acabe, cierra la frase o espera.
    func entendido(_ id: UInt32, _ texto: String) { oreja.entendido(id: id, texto: texto) }
    func dijo(_ t: String) { oreja.dijo(texto: t) }
    func esEco(_ t: String) -> Bool { oreja.esEco(oido: t) }
    func soloPulsando(_ si: Bool) { pulsando.poner(si) }
    /// Empieza o acaba de oir con el boton; al acabar, lo oido en WAV.
    @discardableResult
    func pulsado(_ si: Bool) -> Data? { si ? pulsando.empezar() : pulsando.acabar() }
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
        let (oreja, suena, cortable, pulsando, alOir, empezo) = (self.oreja, sonando, interrumpible, self.pulsando, self.alOir, Date())
        let latido = self.latido
        latido.late()
        entrada.installTap(onBus: 0, bufferSize: 1600, format: formato) { @Sendable buffer, _ in
            latido.late()
            guard let pcm = ConversacionIa.a16k(buffer, con: c, destino: destino) else { return }
            // Pulsando para hablar, lo de fuera del boton ni se mira.
            if pulsando.oir(pcm) { return }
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

/// Cuando llego el ultimo sonido del microfono, de un hilo a otro.
final class Latido: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var ultimo = Date()
    func late() { cerrojo.withLock { ultimo = Date() } }
    var hace: TimeInterval { cerrojo.withLock { Date().timeIntervalSince(ultimo) } }
}

/// **Lo que se oye con el boton pulsado**, de un hilo a otro.
final class LoPulsado: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var puesto = false, oyendo = false
    private var pcm: [Int16] = []

    func poner(_ si: Bool) { cerrojo.withLock { (puesto, oyendo, pcm) = (si, false, []) } }

    func empezar() -> Data? {
        cerrojo.withLock { (oyendo, pcm) = (true, []) }
        return nil
    }

    /// Un trozo del microfono; `true`, se queda aqui.
    func oir(_ trozo: [Int16]) -> Bool {
        let (suyo, oye) = cerrojo.withLock { () -> (Bool, Bool) in
            // Dos minutos como mucho.
            if puesto, oyendo, pcm.count < 16_000 * 120 { pcm += trozo }
            return (puesto, oyendo)
        }
        if suyo { if oye { NivelDeVoz.compartido.oir(trozo) } else { NivelDeVoz.compartido.callar() } }
        return suyo
    }

    func acabar() -> Data? {
        let p = cerrojo.withLock { () -> [Int16] in
            defer { (oyendo, pcm) = (false, []) }
            return pcm
        }
        NivelDeVoz.compartido.callar()
        return Self.wav(p)
    }

    /// WAV de 16 bits, un canal, 16 kHz.
    static func wav(_ p: [Int16]) -> Data {
        var d = Data()
        func n(_ v: UInt32) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
        func c(_ v: UInt16) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
        d.append(contentsOf: Array("RIFF".utf8)); n(UInt32(36 + p.count * 2))
        d.append(contentsOf: Array("WAVEfmt ".utf8)); n(16); c(1); c(1); n(16_000); n(32_000); c(2); c(16)
        d.append(contentsOf: Array("data".utf8)); n(UInt32(p.count * 2))
        p.withUnsafeBytes { d.append(contentsOf: $0) }
        return d
    }
}

/// Si la barra de conversar esta abajo (aparte: la charla avisa de cada palabra
/// y los chats no tienen que repintarse por eso).
@MainActor
final class CharlaALaVista: ObservableObject {
    static let compartida = CharlaALaVista()
    @Published private(set) var si = false
    /// Lo que ocupa, mas o menos.
    static let alto: CGFloat = 150
    func poner(_ v: Bool) { if si != v { si = v } }
}
