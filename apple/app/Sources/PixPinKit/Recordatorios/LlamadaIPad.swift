// **La llamada** (Windows `llamada.rs`, Mac `VozVentanas/LlamadaSecreta.swift`):
// una nota de voz con hora y cada clase del horario suenan como si
// llamaran.
//
// - **Sonando**: la pantalla de llamada (`PantallaDeLlamada.swift`), encima de todo
//   lo de la app (tambien de los visores y los pines: una `UIWindow` propia
//   a nivel de alerta), con quien llama, Contestar y Colgar, y un tono de
//   llamada en bucle. Si nadie contesta en 45 s se corta y queda dicho como
//   «Llamada perdida · <quien>» en la ventanita de avisos, con «+10 min».
// - **Contestada**: la nota suena con el reloj de la llamada y cuelga sola
//   al acabar; en una clase, despues la voz de la app lee lo apuntado.
//   **Lo que cambia en el iPad**: no tiene auricular de llamadas (el
//   `eCommunications` de Windows, el del movil); la nota sale **bajita**
//   (o por los cascos, si estan puestos) y «Altavoz» la sube.
// - **Volver a llamar en** 5 min, 15, 30, 1 h o 2 h (sonando o ya
//   contestada): la misma alarma a otra hora y cuelga.
//
// **Por que no CallKit**: iOS no deja simular una llamada entrante sin un
// servicio de VoIP de verdad (PushKit con su servidor), y lo revisan en la
// tienda. La alternativa: con la app abierta, esta pantalla de llamada; con
// la app cerrada, una **alarma del sistema** (iOS 26, `AlarmaDeLlamada.swift`)
// a pantalla completa, que suena aun en silencio, y si no se puede, la
// notificacion con sonido de llamada (`TonoLlamada`, un timbre hecho aqui y
// dejado en `Library/Sounds`). Las dos la abren ya contestada.
//
// Teclado: Intro contesta, Esc cuelga.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit

// MARK: - Lo puro

enum Llamada {
    /// Cuanto suena antes de darla por perdida (`SEGUNDOS_SONANDO`).
    static let segundosSonando: TimeInterval = 45
    /// Acabado el recado **no cuelga**: se puede repetir, leerlo o marcarlo
    /// (el usuario, 26-dic-2026). Solo si se queda olvidada.
    static let colgarTras: TimeInterval = 300
    /// Los minutos de «Volver a llamar en» (`VOLVER_EN` del movil).
    static let volverEn = [5, 15, 30, 60, 120]
    /// El volumen «al oido» y el del altavoz.
    static let volumenAlOido: Float = 0.3
    static let volumenAltavoz: Float = 1
    /// Lo que viaja en los datos del aviso: quien llama (para «+10 min» de
    /// una clase, que se pospone con su nombre).
    static let claveNombre = "nombre"

    enum Fase: Equatable { case sonando, contestada }

    /// «5 min» o «1 h», como el movil.
    static func rotulo(deVolver minutos: Int) -> String {
        minutos < 60 ? "\(minutos) min" : "\(minutos / 60) h"
    }

    /// La hora a la que vuelve a llamar si se pide en `minutos`.
    static func horaDeVolver(_ ahora: Date, minutos: Int) -> Date {
        ahora.addingTimeInterval(TimeInterval(minutos) * 60)
    }

    /// Si toca colgar sola: sonando demasiado, o la nota ya acabo hace un
    /// rato.
    static func tocaColgar(_ fase: Fase, desde: Date, ahora: Date, acaboEn: Date?) -> Bool {
        // En milisegundos enteros: restar fechas deja decimales sueltos.
        func ms(_ a: Date, _ b: Date) -> Int { Int((a.timeIntervalSince(b) * 1000).rounded()) }
        switch fase {
        case .sonando: return ms(ahora, desde) >= Int(segundosSonando * 1000)
        case .contestada: return acaboEn.map { ms(ahora, $0) >= Int(colgarTras * 1000) } ?? false
        }
    }

    /// Lo que se lee de quien llama (vacio: «Llamada»).
    static func titulo(_ nombre: String) -> String {
        let n = nombre.trimmingCharacters(in: .whitespacesAndNewlines)
        return n.isEmpty ? "Llamada" : n
    }

    /// Si un recordatorio que vencio a las `cuando` aun suena como llamada
    /// al verlo `ahora`: lo que vencio con la app cerrada hace rato ya es
    /// una llamada perdida.
    static func aunSuena(_ cuando: Date, ahora: Date) -> Bool {
        ahora.timeIntervalSince(cuando) < 10 * 60
    }

    /// Si el id de un aviso es de una clase del horario (y no de un chat).
    static func esDelHorario(_ id: String) -> Bool { id.hasPrefix("horario:") }
}

// MARK: - El tono

/// **El timbre de la llamada**, hecho aqui: iOS no deja usar sus tonos de
/// llamada desde una app. Dos tonos juntos (400 + 450 Hz, el «ring-ring»
/// del telefono de siempre: 0,4 s, 0,2 s de silencio, 0,4 s y 2 s de
/// silencio), en WAV de 16 bits. Lo usan la pantalla de la llamada (en
/// bucle) y la notificacion del sistema (`Library/Sounds`, de menos de 30 s
/// como pide iOS).
enum TonoLlamada {
    /// El nombre del fichero en `Library/Sounds` (el que se da a
    /// `UNNotificationSound(named:)`).
    static let nombre = "pixpin-llamada.wav"
    static let muestrasPorSegundo = 22_050
    /// Lo que dura el fichero (menos de los 30 s del sistema).
    static let segundos: Double = 27

    /// Si en el instante `t` (segundos desde el principio) suena, y su
    /// volumen (con 8 ms de subida y bajada para que no chasque).
    static func envolvente(_ t: Double) -> Double {
        let ciclo = 3.0
        let x = t.truncatingRemainder(dividingBy: ciclo)
        let tramos: [(Double, Double)] = [(0, 0.4), (0.6, 1.0)]
        for (a, b) in tramos where x >= a && x < b {
            let rampa = 0.008
            return min(1, (x - a) / rampa, (b - x) / rampa)
        }
        return 0
    }

    /// El WAV entero (PCM de 16 bits, mono).
    static func wav(segundos: Double = TonoLlamada.segundos, muestrasPorSegundo: Int = TonoLlamada.muestrasPorSegundo) -> Data {
        let n = Int(segundos * Double(muestrasPorSegundo))
        var pcm = Data(capacity: n * 2)
        for i in 0 ..< n {
            let t = Double(i) / Double(muestrasPorSegundo)
            let e = envolvente(t)
            let v = e == 0 ? 0 : e * 0.45 * (sin(2 * .pi * 400 * t) + sin(2 * .pi * 450 * t)) / 2
            var s = Int16(max(-1, min(1, v)) * Double(Int16.max)).littleEndian
            withUnsafeBytes(of: &s) { pcm.append(contentsOf: $0) }
        }
        return Sintetizador.cabecera(bytes: pcm.count, porSegundo: muestrasPorSegundo) + pcm
    }

    /// Donde lo busca el sistema para las notificaciones.
    static var url: URL? {
        FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask).first?
            .appendingPathComponent("Sounds", isDirectory: true)
            .appendingPathComponent(nombre)
    }

    /// Cual esta escrito (el fichero se llama siempre igual: asi una alarma
    /// ya puesta suena con el timbre nuevo).
    private static let claveEscrito = "PixPinTimbreEscrito"

    /// Lo deja en `Library/Sounds` si no esta el elegido (fuera del hilo principal:
    /// son 1,2 MB). Devuelve donde esta.
    @discardableResult
    static func preparar() -> URL? {
        guard let url else { return nil }
        let t = TimbreDeLlamada.elegido, marca = "\(t.rawValue)-1"
        if UserDefaults.standard.string(forKey: claveEscrito) == marca,
           FileManager.default.fileExists(atPath: url.path) { return url }
        guard Sintetizador.escribir(t.wav(), en: url) else { return nil }
        UserDefaults.standard.set(marca, forKey: claveEscrito)
        return url
    }
}

// MARK: - El modelo

@MainActor
final class ModeloLlamada: ObservableObject {
    let llamada: LlamadaSecreta
    let nucleo: Nucleo
    @Published private(set) var fase = Llamada.Fase.sonando
    @Published private(set) var desde = Date()
    @Published private(set) var altavoz = false
    @Published private(set) var dicho: String?
    /// **La IA tras el recado** (Windows 6d42463c, Mac 242219d): contestar
    /// es querer algo; acabada la nota habla la IA y se le puede hablar.
    @Published private(set) var ia: ConversacionIa?
    /// La tarea de una llamada de nivel 2 o 3 (Windows ad70080e): «Volver a
    /// llamar en…» le vuelve a poner la hora.
    var tarea: TareaRecordada?
    private var timbre: AVAudioPlayer?
    private var voz: AVAudioPlayer?
    /// Un mensaje de video corto: se ve en su forma.
    @Published private(set) var video: AVPlayer?
    /// El recado ya se oyo entero: toca repetirlo o colgar.
    @Published private(set) var acabado = false
    /// Lo que se dice, escrito, y si se esta viendo.
    @Published private(set) var transcripcion = ""
    @Published private(set) var transcribiendo = false
    @Published var conTexto = false
    private var acaboEn: Date?
    private var reloj: Timer?
    private var colgada = false
    var cerrar: (() -> Void)?
    /// La hora y el aula de una clase (el horario).
    let detalle: String
    /// Lo que lee la voz al contestar, tras la nota (el horario).
    let textoALeer: String?
    private let habla = AVSpeechSynthesizer()
    private var leido = false

    init(_ llamada: LlamadaSecreta, nucleo: Nucleo, detalle: String = "", texto: String? = nil) {
        self.llamada = llamada
        self.nucleo = nucleo
        self.detalle = detalle
        let t = texto?.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        textoALeer = t.isEmpty ? nil : t
        let video = llamada.audio.lowercased().hasSuffix(".mp4")
        esVideo = video
        let dicho = FormatoVoz.trozos(llamada.texto).map(\.texto).joined(separator: "\n")
        transcripcion = dicho.isEmpty ? t : dicho
        altavoz = video
    }

    let esVideo: Bool
    var forma: FormaDeVideo { .de((llamada.audio as NSString).lastPathComponent) }

    /// Suena el recado (la nota, el video o la voz que lee).
    private var suenaElRecado: Bool {
        voz?.isPlaying == true || (video.map { $0.timeControlStatus != .paused } ?? false) || habla.isSpeaking
    }

    /// Lo que se dice, por escrito; si aun no se paso a texto, ahora.
    func verTexto() {
        conTexto.toggle()
        guard conTexto, transcripcion.isEmpty, !transcribiendo, !llamada.audio.isEmpty else { return }
        transcribiendo = true
        let url = URL(fileURLWithPath: llamada.audio), video = esVideo
        Task {
            let t = video ? await VideoCorto.loDicho(en: url)
                : ((try? await TranscriptorVoz.transcribir(url).map(\.texto).joined(separator: " ")) ?? "")
            transcribiendo = false
            transcripcion = t.isEmpty ? "No se entiende lo que dice." : t
        }
    }

    /// Hablar con la IA de lo que se acaba de oir (antes empezaba sola y no
    /// dejaba repetir).
    func hablarConLaIa() {
        guard fase == .contestada, ia == nil, dicho == nil else { return }
        callarVoces()
        let c = ConversacionIa(nucleo: nucleo, nombre: llamada.nombre)
        ia = c
        c.empezar(recado: transcripcion.isEmpty ? llamada.nombre : transcripcion, laPidio: false)
    }

    /// Si es un aviso del horario (y no la nota de un chat).
    var esDelHorario: Bool { Llamada.esDelHorario(llamada.mensaje) }

    var nombre: String { Llamada.titulo(llamada.nombre) }

    /// En el iPhone se oye por el auricular, como una llamada (con
    /// «Altavoz», por el altavoz); el iPad no lo tiene: bajito o fuerte.
    private let auricular = UIDevice.current.userInterfaceIdiom == .phone
    private var volumen: Float { auricular || altavoz ? Llamada.volumenAltavoz : Llamada.volumenAlOido }

    /// La sesion de audio de reproducir (suena aunque el iPad este en
    /// silencio: es una llamada).
    private func sesion(activa: Bool) {
        let s = AVAudioSession.sharedInstance()
        if activa {
            try? s.setCategory(.playback, mode: .spokenAudio)
            try? s.setActive(true)
        } else {
            UIDevice.current.isProximityMonitoringEnabled = false
            try? s.setActive(false, options: .notifyOthersOnDeactivation)
        }
    }

    /// Ya contestada: al auricular, y la pantalla se apaga al acercarlo.
    private func alOido() {
        guard auricular else { return }
        let s = AVAudioSession.sharedInstance()
        try? s.setCategory(.playAndRecord, mode: .default, options: [.allowBluetoothA2DP])
        try? s.setActive(true)
        try? s.overrideOutputAudioPort(altavoz ? .speaker : .none)
        UIDevice.current.isProximityMonitoringEnabled = !altavoz
    }

    /// Empieza a sonar: el tono por el altavoz, en bucle (una llamada se
    /// oye en el cuarto; lo secreto es lo que se dice despues).
    func sonar() {
        sesion(activa: true)
        if let t = TonoLlamada.preparar(), let p = try? AVAudioPlayer(contentsOf: t) {
            p.numberOfLoops = -1
            p.play()
            timbre = p
        }
        if TonoDeAviso.vibra {
            Vibrador.compartido.repetir(TimbreDeLlamada.elegido.golpes, cada: TimbreDeLlamada.vuelta)
        }
        desde = Date()
        let r = Timer(timeInterval: 0.25, repeats: true) { [weak self] _ in
            MainActor.assumeIsolated { self?.latir() }
        }
        RunLoop.main.add(r, forMode: .common)
        reloj = r
    }

    func contestar() {
        guard fase == .sonando, dicho == nil else { return }
        callarTimbre()
        let url = URL(fileURLWithPath: llamada.audio)
        let p = llamada.audio.isEmpty || esVideo ? nil : try? AVAudioPlayer(contentsOf: url)
        guard p != nil || esVideo || textoALeer != nil else {
            colgar()
            return
        }
        alOido()
        if let p {
            p.volume = volumen
            p.play()
            voz = p
        } else if esVideo {
            let v = AVPlayer(url: url)
            v.play()
            video = v
        } else {
            leer()
        }
        fase = .contestada
        desde = Date()
    }

    /// La voz de la app lee lo apuntado (una vez, tras la nota).
    private func leer() {
        guard !leido, let t = textoALeer else { return }
        leido = true
        let u = AVSpeechUtterance(string: t)
        u.voice = VozAlta.voz(para: VozAlta.idiomaDeLaApp, preferida: VozAlta.preferida(lengua: "es"))
        u.volume = volumen
        habla.speak(u)
    }

    func cambiarAltavoz() {
        guard fase == .contestada else { return }
        altavoz.toggle()
        voz?.volume = volumen
        guard auricular else { return }
        try? AVAudioSession.sharedInstance().overrideOutputAudioPort(altavoz ? .speaker : .none)
        UIDevice.current.isProximityMonitoringEnabled = !altavoz
    }

    private func callarTimbre() {
        timbre?.stop()
        timbre = nil
        Vibrador.compartido.callar()
    }

    /// **Otra vez**: la nota desde el principio, o la voz que la lee.
    func repetir() {
        guard fase == .contestada, dicho == nil, ia == nil else { return }
        habla.stopSpeaking(at: .immediate)
        leido = false
        acaboEn = nil
        acabado = false
        if let voz {
            voz.currentTime = 0
            voz.play()
        } else if let video {
            video.seek(to: .zero)
            video.play()
        } else {
            leer()
        }
    }

    /// **Hecha**: tacha la tarea por la que llama, y cuelga.
    func hecha() {
        guard let tarea, dicho == nil else { return }
        callarVoces()
        dicho = "Hecha"
        let (nucleo, chat) = (self.nucleo, llamada.chat)
        Task {
            let ok = await Task.detached(priority: .userInitiated) {
                (try? nucleo.tacharTareaRecordada(chat: chat, lista: tarea.lista, indice: tarea.indice)) == true
            }.value
            if ok { Recordatorios.avisarCambio(chat: chat, tarea: true) } else { dicho = "La tarea ya no está" }
            try? await Task.sleep(for: .seconds(1))
            colgar()
        }
    }

    /// **Ver**: cuelga y va a la tarea (o al mensaje) en su chat.
    func ver() {
        colgar()
        Recordatorios.abrir(chat: llamada.chat, mensaje: tarea?.lista ?? llamada.mensaje, nucleo: nucleo)
    }

    private func callarVoces() {
        callarTimbre()
        voz?.stop()
        video?.pause()
        habla.stopSpeaking(at: .immediate)
    }

    func colgar() {
        guard !colgada else { return }
        colgada = true
        reloj?.invalidate()
        reloj = nil
        callarVoces()
        ia?.colgar()
        voz = nil
        video = nil
        sesion(activa: false)
        cerrar?()
    }

    /// «Volver a llamar en»: la misma alarma mas tarde, y cuelga.
    func volver(en minutos: Int) {
        guard dicho == nil else { return }
        let cuando = Llamada.horaDeVolver(Date(), minutos: minutos)
        let (nucleo, chat, mensaje) = (self.nucleo, llamada.chat, llamada.mensaje)
        callarVoces()
        if esDelHorario {
            Recordatorios.compartido.posponerHorario(id: mensaje, nombre: llamada.nombre, a: cuando)
            dicho = "Te vuelve a llamar a las \(AtajosDeHora.legible(cuando, ahora: Date()))"
            Task {
                try? await Task.sleep(for: .seconds(1.6))
                colgar()
            }
            return
        }
        let tarea = self.tarea
        Task {
            let hecho = await Task.detached(priority: .userInitiated) { () -> Bool in
                if let tarea {
                    return (try? nucleo.ponerHoraTarea(chat: chat, lista: tarea.lista, indice: tarea.indice,
                                                       crudo: nil, cuandoLocalMs: milisegundosLocales(cuando))) == true
                }
                return (try? nucleo.volverARecordar(chat: chat, mensaje: mensaje, cuandoUtcMs: milisegundos(cuando))) == true
            }.value
            if hecho {
                Recordatorios.avisarCambio(chat: chat, tarea: tarea != nil)
                Recordatorios.compartido.releer()
                dicho = "Te vuelve a llamar a las \(AtajosDeHora.legible(cuando, ahora: Date()))"
            } else {
                dicho = "La nota ya no está"
            }
            try? await Task.sleep(for: .seconds(1.6))
            colgar()
        }
    }

    private func latir() {
        // Con lo ultimo ya dicho («Hecha», «Te vuelve a llamar…») cuelga quien lo dijo.
        guard dicho == nil else { return }
        let ahora = Date()
        if fase == .contestada, ia == nil, acaboEn == nil, !suenaElRecado {
            // Tras la nota, la voz lee lo apuntado; acaba cuando calla.
            if textoALeer != nil, !leido { leer() }
            if !habla.isSpeaking {
                acaboEn = ahora
                acabado = true
            }
        }
        // Con la IA, se cuelga cuando ella acaba (o si no la hay).
        if let ia {
            if ia.tocaColgar || ia.sinIa { colgar() }
            return
        }
        if dicho == nil, Llamada.tocaColgar(fase, desde: desde, ahora: ahora, acaboEn: acaboEn) {
            if fase == .sonando { perdida() }
            colgar()
        }
    }

    /// Nadie contesto: queda dicho en la ventanita de avisos, con
    /// «+10 min» (vuelve a llamar).
    private func perdida() {
        let datos = [AvisosRecordatorio.claveChat: llamada.chat, AvisosRecordatorio.claveId: llamada.mensaje,
                     Llamada.claveNombre: llamada.nombre]
        CentroAvisos.compartido.mostrarEnLaApp(
            Aviso(id: AvisosRecordatorio.identificador(chat: llamada.chat, id: llamada.mensaje) + ":perdida",
                  categoria: .llamada, titulo: "Llamada perdida", texto: "Llamada perdida · \(nombre)",
                  datos: datos),
            sonar: false)
    }
}

// MARK: - Sonar

extension Llamada {
    /// Las que estan sonando ahora, por mensaje (dos a la vez se apilan).
    @MainActor private static var sonando: [String: UIWindow] = [:]
    @MainActor private static var modelos: [String: ModeloLlamada] = [:]
    /// La ventana que tenia el teclado antes de la llamada.
    @MainActor private static weak var anterior: UIWindow?

    /// Si ya suena la de ese mensaje.
    @MainActor static func suena(chat: String, mensaje: String) -> Bool {
        sonando[chat + "\u{0}" + mensaje] != nil
    }

    /// **Hace sonar la llamada**: la tarjeta en el centro, encima de todo
    /// lo de la app. `contestada`: ya contestada (se abrio tocando la
    /// notificacion: el usuario ya dijo que si).
    @MainActor
    static func sonar(_ l: LlamadaSecreta, nucleo: Nucleo, detalle: String = "", texto: String? = nil,
                      tarea: TareaRecordada? = nil, contestada: Bool = false, intentos: Int = 0) {
        let clave = l.chat + "\u{0}" + l.mensaje
        guard sonando[clave] == nil else {
            // Ya sonaba aqui y se contesto en la alarma: contestada.
            if contestada { modelos[clave]?.contestar() }
            return
        }
        guard let escena = ArribaUIKit.escena() else {
            // Al arrancar aun no hay escena: se espera un poco (lo que vencio
            // con la app cerrada suena al abrirla).
            guard intentos < 30 else { return }
            Task {
                try? await Task.sleep(for: .milliseconds(300))
                Llamada.sonar(l, nucleo: nucleo, detalle: detalle, texto: texto, tarea: tarea, contestada: contestada,
                              intentos: intentos + 1)
            }
            return
        }
        let m = ModeloLlamada(l, nucleo: nucleo, detalle: detalle, texto: texto)
        m.tarea = tarea
        let v = UIWindow(windowScene: escena)
        v.windowLevel = UIWindow.Level(rawValue: UIWindow.Level.alert.rawValue + 2)
        v.backgroundColor = .clear
        let raiz = UIHostingController(rootView: VistaLlamada(m: m))
        raiz.view.backgroundColor = .clear
        v.rootViewController = raiz
        if sonando.isEmpty { anterior = escena.windows.first { $0.isKeyWindow } }
        m.cerrar = { [weak v] in
            v?.isHidden = true
            sonando[clave] = nil
            modelos[clave] = nil
            if sonando.isEmpty { anterior?.makeKey() }
        }
        sonando[clave] = v
        modelos[clave] = m
        // La tecla (Intro, Esc) va a la llamada.
        v.makeKeyAndVisible()
        m.sonar()
        if contestada { m.contestar() }
    }
}


/// Lo que hace la IA en la llamada («Te escucho…») y lo ultimo que dijo.
struct EstadoDeLaIa: View {
    @ObservedObject var c: ConversacionIa
    let texto: Color

    var body: some View {
        VStack(spacing: 6) {
            Text(c.sinIa ? "" : c.rotulo).font(.system(size: 14)).foregroundStyle(texto.opacity(0.7))
            if !c.dicho.isEmpty {
                Text(c.dicho).font(.system(size: 16)).foregroundStyle(texto)
                    .lineLimit(4).multilineTextAlignment(.center)
            }
        }
    }
}
