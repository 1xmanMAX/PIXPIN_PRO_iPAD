// **Seguir sincronizando un rato tras salir de PinDesk** (el usuario,
// 27-dic-2026: «luego de cerrar la aplicación unos minutos más se mantenga
// abierta en el background y siga pudiendo sincronizarse»).
//
// iOS da a una app que sale unos 30 s y la duerme: la red se cierra y ni se
// llama ni se contesta a nadie. Lo unico que la deja despierta minutos es
// tener sonido en marcha, que PinDesk ya tiene permitido por la musica y las
// grabaciones: aqui suena un silencio, mezclado (no para la musica de otra
// app ni sale en la pantalla de bloqueo), los minutos que se elijan. Mientras,
// la sincronizacion sigue entera: escucha, se anuncia y hace sus vueltas.
//
// Se acaba al cumplirse el rato, con la bateria por debajo del 15 % sin
// cargar, en bajo consumo o al volver a abrir la app. Si el usuario la quita
// deslizandola en el selector de apps, iOS la cierra y no hay nada que hacer.
//
// Solo en la version general: la App Store no admite el silencio (norma
// 2.5.4). La de la tienda se queda con los segundos de iOS.

import AVFoundation
import PixPinCore
import UIKit

@MainActor
public enum SeguirAlSalir {
    static let clave = "PixPinSeguirAlSalir"
    static let opciones = [0, 5, 10, 30]
    static let deEntrada = 10
    static var sePuede: Bool { !VersionDeLaApp.tienda }

    /// Los minutos elegidos (0: no).
    static var minutos: Int {
        guard sePuede else { return 0 }
        return UserDefaults.standard.object(forKey: clave) as? Int ?? deEntrada
    }

    private static var silencio: AVAudioPlayer?
    private static var espera: Task<Void, Never>?
    private static var interrupcion: NSObjectProtocol?
    private static var alAcabar: (() -> Void)?

    static var enMarcha: Bool { espera != nil }
    /// Hablando con el asistente (`ConversacionIa`) o grabando una clase
    /// (`MicrofonoSuelto`): el microfono es suyo.
    static var conversando = false

    /// Se queda despierta los minutos elegidos y llama a `alAcabar`.
    /// Devuelve `false` si no toca (y no llama a nadie).
    static func empezar(alAcabar: @escaping () -> Void) -> Bool {
        guard minutos > 0, espera == nil, conEnergia else { return false }
        self.alAcabar = alAcabar
        // Con sonido propio (una cancion, una grabacion) ya esta despierta, y
        // tocar la sesion le quitaria los mandos de la pantalla de bloqueo.
        if !haySonidoPropio, !sonar() { self.alAcabar = nil; return false }
        interrupcion = NotificationCenter.default.addObserver(
            forName: AVAudioSession.interruptionNotification, object: nil, queue: .main
        ) { aviso in
            let tipo = (aviso.userInfo?[AVAudioSessionInterruptionTypeKey] as? UInt)
                .flatMap(AVAudioSession.InterruptionType.init(rawValue:))
            // Tras una llamada, se sigue.
            if tipo == .ended { MainActor.assumeIsolated { _ = sonar() } }
        }
        let hasta = Date().addingTimeInterval(Double(minutos) * 60)
        espera = Task {
            while !Task.isCancelled, Date() < hasta, conEnergia {
                try? await Task.sleep(for: .seconds(15))
                // La cancion que la tenia despierta se acabo: ahora le toca al silencio.
                if !Task.isCancelled, !haySonidoPropio, silencio?.isPlaying != true { _ = sonar() }
            }
            guard !Task.isCancelled else { return }
            let fin = self.alAcabar
            parar()
            fin?()
        }
        return true
    }

    /// Al volver a la app (o al acabar el rato). No avisa a nadie.
    static func parar() {
        espera?.cancel()
        espera = nil
        alAcabar = nil
        if let interrupcion { NotificationCenter.default.removeObserver(interrupcion) }
        interrupcion = nil
        guard let s = silencio else { return }
        s.stop()
        silencio = nil
        if !haySonidoPropio { try? AVAudioSession.sharedInstance().setActive(false) }
    }

    private static var haySonidoPropio: Bool {
        ReproductorVoz.compartido.sonando || GrabadoraVoz.compartida.estado != .quieta || conversando
    }

    private static var conEnergia: Bool {
        guard !ProcessInfo.processInfo.isLowPowerModeEnabled else { return false }
        let d = UIDevice.current
        d.isBatteryMonitoringEnabled = true
        return d.batteryState != .unplugged || d.batteryLevel < 0 || d.batteryLevel > 0.15
    }

    private static func sonar() -> Bool {
        do {
            let s = AVAudioSession.sharedInstance()
            try s.setCategory(.playback, mode: .default, options: .mixWithOthers)
            try s.setActive(true)
            let p = try silencio ?? AVAudioPlayer(data: unSegundoDeSilencio)
            p.numberOfLoops = -1
            silencio = p
            return p.play()
        } catch {
            NSLog("PixPin: no se pudo seguir despierta: %@", "\(error)")
            return false
        }
    }

    /// Un WAV de un segundo a cero: 8 kHz, mono, 16 bits.
    static let unSegundoDeSilencio: Data = {
        var d = Data()
        func n32(_ v: UInt32) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
        func n16(_ v: UInt16) { withUnsafeBytes(of: v.littleEndian) { d.append(contentsOf: $0) } }
        d.append(contentsOf: Array("RIFF".utf8)); n32(36 + 16_000)
        d.append(contentsOf: Array("WAVEfmt ".utf8)); n32(16); n16(1); n16(1); n32(8_000); n32(16_000); n16(2); n16(16)
        d.append(contentsOf: Array("data".utf8)); n32(16_000)
        d.append(Data(count: 16_000))
        return d
    }()
}

/// Lo que llega a mitad de una vuelta (`AvisoDeLlegada` del nucleo): las
/// tareas y los mensajes se ven ya, sin esperar a los archivos.
final class EnsenarLoQueLlega: AvisoDeLlegada, @unchecked Sendable {
    private let ensenar: @MainActor () -> Void
    init(_ ensenar: @escaping @MainActor () -> Void) { self.ensenar = ensenar }

    func llego() {
        let f = ensenar
        Task { @MainActor in f() }
    }
}
