// **Grabar con la grabadora de Apple** (`AVAudioRecorder`): escribe el
// `.m4a` el propio sistema, sin nada en medio (el usuario, 24-dic: «se graba
// entrecortado»). Antes pasaba por la mezcla de Windows, que saca lo que
// marca el reloj de la pared: el iPhone entrega bloques mas largos que en un
// PC y en los huecos se escribia silencio.
//
// Lo usan la nota de voz del chat (`GrabadoraVoz`), las ventanitas y «Grabar
// clase» (`MicrofonoSuelto`). El nivel y los picos de la onda, de su medidor.

import AVFoundation
import Foundation

/// La sesion de sonido para grabar: por el microfono del iPhone o el de los
/// cascos, a la mejor calidad que den.
enum SesionDeGrabar {
    static func abrir() throws {
        let s = AVAudioSession.sharedInstance()
        let base: AVAudioSession.CategoryOptions = [.defaultToSpeaker, .allowBluetooth]
        var opciones = base
        #if compiler(>=6.2)
        // Los AirPods, grabando con calidad de estudio.
        if #available(iOS 26.0, *) { opciones.insert(.bluetoothHighQualityRecording) }
        #endif
        do {
            try s.setCategory(.playAndRecord, mode: .default, options: opciones)
        } catch {
            try s.setCategory(.playAndRecord, mode: .default, options: base)
        }
        try? s.setPreferredSampleRate(48_000)
        try s.setActive(true)
    }
}

final class MicrofonoNativo: @unchecked Sendable {
    /// AAC mono a 48 kHz y 64 kbps: la voz limpia y medio mega por minuto.
    static let ajustes: [String: Any] = [
        AVFormatIDKey: kAudioFormatMPEG4AAC,
        AVSampleRateKey: 48_000,
        AVNumberOfChannelsKey: 1,
        AVEncoderBitRateKey: 64_000,
        AVEncoderAudioQualityKey: AVAudioQuality.high.rawValue,
    ]

    private let url: URL
    private let grabadora: AVAudioRecorder
    private let cola = DispatchQueue(label: "PinDesk microfono", qos: .userInitiated)
    private var tic: DispatchSourceTimer?
    // En `cola`.
    private var picos = RepartoPicos(muestreo: 48_000)
    private var _nivel: Float = 0
    /// Otro que tambien oye (Jev en la reunion): los bloques del microfono
    /// segun llegan, con un motor aparte. Si no se puede, se graba igual.
    var copia: ((AVAudioPCMBuffer) -> Void)? {
        didSet { oyente(copia != nil && grabadora.isRecording) }
    }
    private var motor: AVAudioEngine?

    /// Prepara la grabacion en `url` (la sesion ya abierta).
    init(url: URL) throws {
        self.url = url
        try? FileManager.default.removeItem(at: url)
        do {
            grabadora = try AVAudioRecorder(url: url, settings: Self.ajustes)
        } catch {
            throw ErrorVoz.formato(error.localizedDescription)
        }
        grabadora.isMeteringEnabled = true
        guard grabadora.prepareToRecord() else { throw ErrorVoz.sinMicrofono }
    }

    /// Lo llevado, sin las pausas.
    var llevadoMs: Int64 { Int64(max(0, grabadora.currentTime) * 1000) }

    /// El pico de lo ultimo que entro, de 0 a 1.
    var nivel: Float { cola.sync { _nivel } }

    func empezar() throws {
        guard grabadora.record() else { throw ErrorVoz.sinMicrofono }
        let t = DispatchSource.makeTimerSource(queue: cola)
        let cada = FormatoVoz.msEntrePicos
        t.schedule(deadline: .now() + .milliseconds(cada), repeating: .milliseconds(cada))
        t.setEventHandler { [weak self] in self?.medir() }
        t.resume()
        tic = t
        if copia != nil { oyente(true) }
    }

    private func medir() {
        guard grabadora.isRecording else {
            _nivel = 0
            return
        }
        grabadora.updateMeters()
        _nivel = Self.amplitud(dB: grabadora.peakPower(forChannel: 0))
        picos.pico(FormatoVoz.pico(_nivel))
    }

    /// De decibelios (0, lo mas alto) a amplitud, de 0 a 1.
    static func amplitud(dB: Float) -> Float {
        dB.isFinite && dB > -80 ? min(1, pow(10, dB / 20)) : 0
    }

    /// Pausa o sigue: en pausa no se graba nada y el reloj no corre.
    func pausar(_ si: Bool) {
        if si { grabadora.pause() } else { _ = grabadora.record() }
        oyente(!si && copia != nil)
    }

    /// Sigue tras una llamada o Siri. `false` si el microfono no volvio.
    func volverAArrancar() -> Bool {
        if !grabadora.isRecording, !grabadora.record() { return false }
        oyente(copia != nil)
        return true
    }

    private func oyente(_ si: Bool) {
        guard si, let copia else {
            motor?.inputNode.removeTap(onBus: 0)
            motor?.stop()
            motor = nil
            return
        }
        guard motor == nil else { return }
        let m = AVAudioEngine()
        let f = m.inputNode.outputFormat(forBus: 0)
        guard f.sampleRate > 0, f.channelCount > 0 else { return }
        m.inputNode.installTap(onBus: 0, bufferSize: 4096, format: f) { b, _ in copia(b) }
        m.prepare()
        do { try m.start() } catch {
            m.inputNode.removeTap(onBus: 0)
            return
        }
        motor = m
    }

    /// **Para y cierra el `.m4a`.** Mejor fuera del hilo principal: mide lo
    /// que quedo en el fichero.
    func terminar() -> NotaGrabada {
        oyente(false)
        let llevado = llevadoMs
        grabadora.stop()
        let v = cola.sync { () -> [Int32] in
            tic?.cancel()
            tic = nil
            return picos.terminar()
        }
        // Lo que dura de verdad lo dice el fichero.
        var ms = llevado
        if let f = try? AVAudioFile(forReading: url), f.length > 0 {
            ms = FormatoVoz.duracionMs(muestras: f.length, muestreo: f.processingFormat.sampleRate)
        }
        return NotaGrabada(url: url, duracionMs: ms, picos: v)
    }
}
