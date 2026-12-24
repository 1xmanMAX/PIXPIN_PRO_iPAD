// **El microfono del asistente**: lo que se dice va a la caja de escribir
// mientras se habla (`SFSpeechRecognizer` en el aparato, sin red: lo mismo
// que las notas de voz, `TranscriptorVoz`). Al soltarlo, con «Ver lo dicho
// antes de enviarlo» (`[asistente] revisar_lo_dicho`) se queda en la caja
// para corregirlo; sin el, se envia solo (Windows).

import AVFoundation
import Foundation
import Speech

@MainActor
final class DictadoAsistente: ObservableObject {
    @Published private(set) var escuchando = false
    @Published private(set) var aviso: String?

    private var motor: AVAudioEngine?
    private var pedido: SFSpeechAudioBufferRecognitionRequest?
    private var tarea: SFSpeechRecognitionTask?
    /// Lo que habia en la caja al empezar (lo dicho va detras).
    private var antes = ""
    /// Lo ultimo entendido, y si ya se pidio parar.
    private var ultimo = ""
    private var parando = false
    /// Desde cuando escucha.
    private(set) var desde: Date?
    private var alAcabar: ((String) -> Void)?
    /// Donde se va guardando lo dicho (el microfono de Tareas, Windows
    /// e766ffbd): al acabar queda en [`grabacion`].
    private var archivo: AVAudioFile?
    private var destino: URL?
    /// **La grabacion del ultimo dictado**, si se pidio guardarla.
    private(set) var grabacion: URL?

    /// Empieza a escuchar; `alTexto` recibe la caja entera cada vez que se
    /// entiende algo mas, `alAcabar` el texto final.
    /// Con `grabarEn`, lo dicho tambien se guarda en ese `.m4a`.
    func empezar(caja: String, grabarEn: URL? = nil, alTexto: @escaping @MainActor (String) -> Void,
                 alAcabar: @escaping @MainActor (String) -> Void) async {
        guard !escuchando else { return }
        aviso = nil
        guard await GrabadoraVoz.permisoMicrofono() else {
            aviso = "Falta el permiso del micrófono (Ajustes → Privacidad y seguridad → Micrófono)."
            return
        }
        let reconocedor = await TranscriptorVoz.autorizar() ? TranscriptorVoz.reconocedorLocal() : nil
        // Con grabacion, sin pasar a texto tambien vale: queda la voz.
        guard reconocedor != nil || grabarEn != nil else {
            aviso = "Este aparato no puede pasar la voz a texto sin internet (o falta el permiso)."
            return
        }
        antes = caja.isEmpty ? "" : caja + " "
        ultimo = antes
        parando = false
        self.alAcabar = alAcabar
        let pedido = SFSpeechAudioBufferRecognitionRequest()
        pedido.requiresOnDeviceRecognition = true
        pedido.shouldReportPartialResults = true
        pedido.addsPunctuation = true
        pedido.taskHint = .dictation
        #if os(iOS)
        // En el iPad el microfono pide su sesion de audio antes del motor.
        do {
            let sesion = AVAudioSession.sharedInstance()
            try sesion.setCategory(.playAndRecord, mode: grabarEn == nil ? .measurement : .default, options: [.duckOthers, .defaultToSpeaker, .allowBluetooth])
            try sesion.setActive(true, options: .notifyOthersOnDeactivation)
        } catch {
            aviso = "No se pudo abrir el micrófono."
            return
        }
        #endif
        let motor = AVAudioEngine()
        let nodo = motor.inputNode
        grabacion = nil
        destino = grabarEn
        archivo = nil
        if let grabarEn {
            let f = nodo.outputFormat(forBus: 0)
            archivo = try? AVAudioFile(forWriting: grabarEn,
                                       settings: [AVFormatIDKey: kAudioFormatMPEG4AAC,
                                                  AVSampleRateKey: f.sampleRate,
                                                  AVNumberOfChannelsKey: f.channelCount],
                                       commonFormat: f.commonFormat, interleaved: f.isInterleaved)
        }
        DictadoAsistente.instalarGrifo(en: nodo, pedido: pedido, archivo: archivo)
        do {
            motor.prepare()
            try motor.start()
        } catch {
            nodo.removeTap(onBus: 0)
            aviso = "No se pudo abrir el micrófono."
            return
        }
        self.motor = motor
        self.pedido = pedido
        desde = Date()
        escuchando = true
        let antes = self.antes
        tarea = reconocedor?.recognitionTask(with: pedido) { [weak self] r, error in
            let texto = r?.bestTranscription.formattedString
            let final = (r?.isFinal ?? false) || error != nil
            DispatchQueue.main.async {
                MainActor.assumeIsolated {
                    guard let self else { return }
                    if let texto {
                        self.ultimo = antes + texto
                        alTexto(self.ultimo)
                    }
                    guard final else { return }
                    // El reconocedor se cansa (un silencio): si se graba, se
                    // sigue grabando hasta que lo pare quien habla.
                    if self.archivo != nil, !self.parando { self.tarea = nil } else { self.acabar(self.ultimo) }
                }
            }
        }
    }

    /// Suelta el microfono: lo entendido hasta aqui es lo final.
    func parar() {
        guard escuchando, !parando else { return }
        parando = true
        motor?.inputNode.removeTap(onBus: 0)
        motor?.stop()
        guard tarea != nil else { return acabar(ultimo) }
        pedido?.endAudio()
        // Si el reconocedor no contesta, lo entendido hasta aqui.
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) { [weak self] in
            MainActor.assumeIsolated {
                guard let self, self.parando else { return }
                self.acabar(self.ultimo)
            }
        }
    }

    private func acabar(_ texto: String) {
        guard escuchando else { return }
        escuchando = false
        parando = false
        desde = nil
        motor?.inputNode.removeTap(onBus: 0)
        motor?.stop()
        motor = nil
        pedido = nil
        tarea = nil
        // Cerrar el fichero lo termina de escribir.
        if archivo != nil, let d = destino {
            archivo?.close()
            archivo = nil
            let tam = (try? FileManager.default.attributesOfItem(atPath: d.path)[.size] as? Int) ?? 0
            grabacion = tam > 0 ? d : nil
        }
        destino = nil
        #if os(iOS)
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        #endif
        let f = alAcabar
        alAcabar = nil
        f?(texto.trimmingCharacters(in: .whitespacesAndNewlines))
    }

    private nonisolated static func instalarGrifo(en nodo: AVAudioInputNode,
                                                   pedido: SFSpeechAudioBufferRecognitionRequest,
                                                   archivo: AVAudioFile? = nil) {
        nodo.installTap(onBus: 0, bufferSize: 2048, format: nodo.outputFormat(forBus: 0)) { bloque, _ in
            pedido.append(bloque)
            try? archivo?.write(from: bloque)
        }
    }
}
