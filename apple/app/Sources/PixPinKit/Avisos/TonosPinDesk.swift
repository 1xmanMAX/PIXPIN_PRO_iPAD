// **Los tonos y las vibraciones de PinDesk** (el usuario, 24-dic: «que la
// aplicación se distinga de las otras»). Cada tono es una **frase de
// golpes** (cuando, que nota, con que fuerza) y de la misma frase salen el
// sonido y la vibracion: lo que se oye y lo que se nota llevan el mismo
// ritmo. Se hacen aqui, sin ficheros de nadie.
//
// Lo que deja iOS: el sonido propio suena siempre, tambien con la app
// cerrada (`Library/Sounds`); la vibracion con ritmo, solo con la app
// abierta. Cerrada, la vibracion la pone el sistema y no se puede cambiar.

import AudioToolbox
import AVFoundation
import CoreHaptics
import UserNotifications

/// Un golpe de la frase.
struct Golpe: Equatable {
    /// Segundos desde el principio.
    let en: Double
    /// Hz.
    let nota: Double
    /// 0 a 1: el volumen y lo fuerte de la vibracion.
    let fuerza: Double
    /// Lo que se alarga la vibracion (0: un toque seco).
    var largo: Double = 0
}

/// Con que «suena» cada golpe.
enum Timbre { case marimba, campana, gota, tambor }

enum TonoDeAviso: String, CaseIterable, Identifiable {
    case pindesk, campana, gota, latido, sistema

    static let clave = "PixPinTonoDeAviso"
    static let claveVibrar = "PixPinVibrarConRitmo"

    var id: String { rawValue }

    static var elegido: TonoDeAviso {
        UserDefaults.standard.string(forKey: clave).flatMap(TonoDeAviso.init) ?? .pindesk
    }

    static var vibra: Bool { UserDefaults.standard.object(forKey: claveVibrar) as? Bool ?? true }

    var nombre: String {
        switch self {
        case .pindesk: "PinDesk"
        case .campana: "Campana"
        case .gota: "Gota"
        case .latido: "Latido"
        case .sistema: "El del \(esteAparato)"
        }
    }

    var explica: String {
        switch self {
        case .pindesk: "Dos toques y uno fuerte, dos veces."
        case .campana: "Una campana clara."
        case .gota: "Corto y discreto."
        case .latido: "Grave, como un corazón."
        case .sistema: "El sonido y la vibración de siempre."
        }
    }

    var timbre: Timbre {
        switch self {
        case .pindesk, .sistema: .marimba
        case .campana: .campana
        case .gota: .gota
        case .latido: .tambor
        }
    }

    /// La frase.
    var golpes: [Golpe] {
        switch self {
        case .sistema: []
        case .pindesk:
            [Golpe(en: 0, nota: 783.99, fuerza: 0.65), Golpe(en: 0.12, nota: 987.77, fuerza: 0.75),
             Golpe(en: 0.26, nota: 1567.98, fuerza: 1, largo: 0.2),
             Golpe(en: 0.66, nota: 783.99, fuerza: 0.65), Golpe(en: 0.78, nota: 987.77, fuerza: 0.75),
             Golpe(en: 0.92, nota: 1567.98, fuerza: 1, largo: 0.3)]
        case .campana:
            [Golpe(en: 0, nota: 1046.5, fuerza: 1, largo: 0.35), Golpe(en: 0.5, nota: 1318.51, fuerza: 0.8, largo: 0.45)]
        case .gota:
            [Golpe(en: 0, nota: 900, fuerza: 0.8), Golpe(en: 0.14, nota: 1250, fuerza: 0.6)]
        case .latido:
            [Golpe(en: 0, nota: 130, fuerza: 1, largo: 0.1), Golpe(en: 0.2, nota: 98, fuerza: 0.8, largo: 0.12),
             Golpe(en: 0.8, nota: 130, fuerza: 1, largo: 0.1), Golpe(en: 1, nota: 98, fuerza: 0.8, largo: 0.12)]
        }
    }

    // MARK: El fichero

    /// El nombre en `Library/Sounds` (el numero, si cambia como suena).
    var fichero: String { "pindesk-\(rawValue)-1.wav" }

    /// Lo deja escrito si no esta. `nil`: el del sistema.
    @discardableResult
    func preparar() -> URL? {
        guard self != .sistema, let carpeta = Sintetizador.carpeta else { return nil }
        let url = carpeta.appendingPathComponent(fichero)
        if FileManager.default.fileExists(atPath: url.path) { return url }
        let m = Sintetizador.muestras(golpes, timbre: timbre, segundos: (golpes.last?.en ?? 0) + 1.1)
        return Sintetizador.escribir(Sintetizador.wav(m), en: url) ? url : nil
    }

    /// El de una notificacion del sistema.
    static var deNotificacion: UNNotificationSound {
        let t = elegido
        return t.preparar() == nil ? .default : UNNotificationSound(named: UNNotificationSoundName(t.fichero))
    }

    // MARK: Con la app abierta

    @MainActor private static var cargados: [String: SystemSoundID] = [:]

    /// **Suena y vibra ya**, con el mismo ritmo.
    @MainActor
    func sonar(vibrando: Bool = TonoDeAviso.vibra) {
        guard let url = preparar() else {
            // El «tri-tono» de los avisos del sistema, con su vibracion.
            AudioServicesPlayAlertSound(1007)
            return
        }
        var s = Self.cargados[fichero] ?? 0
        if s == 0 {
            AudioServicesCreateSystemSoundID(url as CFURL, &s)
            Self.cargados[fichero] = s
        }
        AudioServicesPlaySystemSound(s)
        if vibrando { Vibrador.compartido.vibrar(golpes) }
    }
}

// MARK: - El timbre de las llamadas

/// La melodia de las llamadas: la de PinDesk o el «ring-ring» de siempre.
enum TimbreDeLlamada: String, CaseIterable, Identifiable {
    case pindesk, clasico

    static let clave = "PixPinTimbreDeLlamada"
    static let vuelta: Double = 3

    var id: String { rawValue }
    var nombre: String { self == .pindesk ? "PinDesk" : "Teléfono clásico" }

    static var elegido: TimbreDeLlamada {
        UserDefaults.standard.string(forKey: clave).flatMap(TimbreDeLlamada.init) ?? .pindesk
    }

    /// Una vuelta (3 s): la frase de PinDesk, contestada, y un respiro.
    var golpes: [Golpe] {
        switch self {
        case .clasico:
            return [Golpe(en: 0, nota: 425, fuerza: 1, largo: 0.4), Golpe(en: 0.6, nota: 425, fuerza: 1, largo: 0.4)]
        case .pindesk:
            let notas: [(Double, Double, Double)] = [
                (0, 783.99, 0.7), (0.15, 987.77, 0.75), (0.3, 1174.66, 0.85), (0.6, 1567.98, 1),
                (0.9, 1174.66, 0.75), (1.05, 1318.51, 0.8), (1.2, 1174.66, 0.8), (1.5, 987.77, 1),
            ]
            return notas.map { Golpe(en: $0.0, nota: $0.1, fuerza: $0.2, largo: $0.2 == 1 ? 0.26 : 0) }
        }
    }

    /// El WAV entero (las vueltas que caben en lo que deja el sistema).
    func wav() -> Data {
        guard self == .pindesk else { return TonoLlamada.wav() }
        let una = Sintetizador.muestras(golpes, timbre: .marimba, segundos: Self.vuelta)
        let vueltas = Int(TonoLlamada.segundos / Self.vuelta)
        return Sintetizador.wav([[Float]](repeating: una, count: vueltas).flatMap { $0 })
    }
}

// MARK: - Hacer el sonido

enum Sintetizador {
    static let porSegundo = 44_100

    static var carpeta: URL? {
        FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask).first?
            .appendingPathComponent("Sounds", isDirectory: true)
    }

    static func escribir(_ d: Data, en url: URL) -> Bool {
        try? FileManager.default.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
        return (try? d.write(to: url, options: .atomic)) != nil
    }

    /// Los armonicos de cada timbre: (cuantas veces la nota, volumen, en
    /// cuanto se apaga).
    private static func armonicos(_ t: Timbre) -> [(Double, Double, Double)] {
        switch t {
        case .marimba: [(1, 1, 0.24), (3.93, 0.34, 0.07), (9.2, 0.12, 0.025)]
        case .campana: [(1, 1, 0.5), (2.01, 0.45, 0.36), (2.76, 0.4, 0.25), (5.4, 0.22, 0.12)]
        case .gota: [(1, 1, 0.07)]
        case .tambor: [(1, 1, 0.13), (2, 0.6, 0.09), (4.1, 0.28, 0.035)]
        }
    }

    /// La frase, entre −1 y 1, con el pico siempre igual de alto.
    static func muestras(_ golpes: [Golpe], timbre: Timbre, segundos: Double, porSegundo: Int = porSegundo) -> [Float] {
        let n = Int(segundos * Double(porSegundo)), r = Double(porSegundo)
        var v = [Double](repeating: 0, count: n)
        for g in golpes {
            let desde = Int(g.en * r)
            for (veces, volumen, cola) in armonicos(timbre) {
                let hz = g.nota * veces
                guard hz < r / 2.2 else { continue }
                let hasta = min(n, desde + Int(cola * 7 * r))
                var fase = 0.0
                for i in stride(from: desde, to: hasta, by: 1) {
                    let t = Double(i - desde) / r
                    // La gota sube de tono al caer; el tambor baja.
                    let sube = timbre == .gota ? 1 + 0.7 * min(1, t / 0.05) : timbre == .tambor ? 1 + 0.6 * exp(-t / 0.02) : 1
                    fase += 2 * Double.pi * hz * sube / r
                    let entrada = min(1, t / 0.002)
                    v[i] += sin(fase) * volumen * g.fuerza * entrada * exp(-t / cola)
                }
            }
        }
        // Lo ultimo se apaga: que no chasque al cortar.
        let salida = min(n, Int(0.02 * r))
        for i in 0 ..< salida { v[n - 1 - i] *= Double(i) / Double(max(1, salida)) }
        let pico = v.reduce(0) { max($0, abs($1)) }
        guard pico > 0 else { return [Float](repeating: 0, count: n) }
        return v.map { Float($0 / pico * 0.89) }
    }

    /// WAV de 16 bits, mono.
    static func wav(_ m: [Float], porSegundo: Int = porSegundo) -> Data {
        var pcm = Data(capacity: m.count * 2)
        for x in m {
            var s = Int16(max(-1, min(1, x)) * Float(Int16.max)).littleEndian
            withUnsafeBytes(of: &s) { pcm.append(contentsOf: $0) }
        }
        return cabecera(bytes: pcm.count, porSegundo: porSegundo) + pcm
    }

    static func cabecera(bytes: Int, porSegundo: Int) -> Data {
        var d = Data()
        func u32(_ v: Int) { var x = UInt32(v).littleEndian; withUnsafeBytes(of: &x) { d.append(contentsOf: $0) } }
        func u16(_ v: UInt16) { var x = v.littleEndian; withUnsafeBytes(of: &x) { d.append(contentsOf: $0) } }
        d.append(contentsOf: Array("RIFF".utf8))
        u32(36 + bytes)
        d.append(contentsOf: Array("WAVEfmt ".utf8))
        u32(16)
        u16(1) // PCM
        u16(1) // mono
        u32(porSegundo)
        u32(porSegundo * 2)
        u16(2)
        u16(16)
        d.append(contentsOf: Array("data".utf8))
        u32(bytes)
        return d
    }
}

// MARK: - Vibrar

/// La vibracion con el ritmo de la frase (Core Haptics, en el iPhone).
@MainActor
final class Vibrador {
    static let compartido = Vibrador()
    private var motor: CHHapticEngine?
    private var bucle: CHHapticAdvancedPatternPlayer?

    static func eventos(_ golpes: [Golpe]) -> [CHHapticEvent] {
        golpes.flatMap { g -> [CHHapticEvent] in
            let fuerza = CHHapticEventParameter(parameterID: .hapticIntensity, value: Float(g.fuerza))
            // Lo agudo, seco; lo grave, redondo.
            let seco = CHHapticEventParameter(parameterID: .hapticSharpness, value: g.nota > 600 ? 0.65 : 0.25)
            var v = [CHHapticEvent(eventType: .hapticTransient, parameters: [fuerza, seco], relativeTime: g.en)]
            if g.largo > 0 {
                v.append(CHHapticEvent(eventType: .hapticContinuous, parameters: [fuerza, seco], relativeTime: g.en,
                                       duration: g.largo))
            }
            return v
        }
    }

    private func listo() -> CHHapticEngine? {
        guard CHHapticEngine.capabilitiesForHardware().supportsHaptics else { return nil }
        if motor == nil {
            motor = try? CHHapticEngine()
            motor?.playsHapticsOnly = true
            motor?.isAutoShutdownEnabled = true
        }
        try? motor?.start()
        return motor
    }

    func vibrar(_ golpes: [Golpe]) {
        guard let m = listo(), let p = try? CHHapticPattern(events: Self.eventos(golpes), parameters: []) else { return }
        try? m.makePlayer(with: p).start(atTime: CHHapticTimeImmediate)
    }

    /// Una y otra vez, hasta `callar()` (una llamada).
    func repetir(_ golpes: [Golpe], cada: Double) {
        callar()
        guard let m = listo(), let p = try? CHHapticPattern(events: Self.eventos(golpes), parameters: []),
              let j = try? m.makeAdvancedPlayer(with: p) else { return }
        j.loopEnabled = true
        j.loopEnd = cada
        try? j.start(atTime: CHHapticTimeImmediate)
        bucle = j
    }

    func callar() {
        try? bucle?.stop(atTime: CHHapticTimeImmediate)
        bucle = nil
    }
}

/// Una vuelta del timbre, para oirlo en Ajustes; soltarlo lo calla.
@MainActor
final class ReproductorDePrueba {
    private let sonando: AVAudioPlayer?

    init(_ t: TimbreDeLlamada) {
        TonoLlamada.preparar()
        sonando = TonoLlamada.url.flatMap { try? AVAudioPlayer(contentsOf: $0) }
        sonando?.play()
        if TonoDeAviso.vibra { Vibrador.compartido.vibrar(t.golpes) }
        let s = sonando
        Task { @MainActor in
            try? await Task.sleep(for: .seconds(TimbreDeLlamada.vuelta))
            s?.stop()
        }
    }

    deinit { sonando?.stop() }
}
