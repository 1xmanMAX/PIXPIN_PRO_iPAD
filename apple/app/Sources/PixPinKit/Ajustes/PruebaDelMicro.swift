// **Probar el microfono** (Ajustes › Voz, Windows 488649b4): la barra y los
// dB en vivo, 20 s como mucho; nada se guarda. Si da silencio digital, se
// avisa (el permiso del aparato o el microfono silenciado). Y las voces del aparato
// del idioma de la app, para elegir con cual habla la llamada con IA.

import AVFoundation
import SwiftUI

@MainActor
final class MedidorDelMicro: ObservableObject {
    @Published private(set) var probando = false
    /// De 0 a 1, y los dB de ahora.
    @Published private(set) var nivel: Float = 0
    @Published private(set) var db: Float = -160
    @Published private(set) var mudo = false
    private var motor: AVAudioEngine?
    private var hasta: Timer?
    private var maximo: Float = -160

    func alternar() { probando ? parar() : empezar() }

    func empezar() {
        guard !probando else { return }
        AVCaptureDevice.requestAccess(for: .audio) { si in
            Task { @MainActor in
                if si { self.arrancar() } else { self.mudo = true }
            }
        }
    }

    private func arrancar() {
        // iOS: el microfono pide su sesion de audio (grabar y medir).
        let sesion = AVAudioSession.sharedInstance()
        try? sesion.setCategory(.playAndRecord, mode: .measurement, options: [.defaultToSpeaker, .allowBluetooth])
        try? sesion.setActive(true)
        let m = AVAudioEngine()
        let entrada = m.inputNode
        let formato = entrada.outputFormat(forBus: 0)
        guard formato.sampleRate > 0 else { mudo = true; return }
        entrada.installTap(onBus: 0, bufferSize: 2048, format: formato) { [weak self] b, _ in
            guard let c = b.floatChannelData?[0] else { return }
            let n = Int(b.frameLength)
            var suma: Float = 0
            for i in 0 ..< n { suma += c[i] * c[i] }
            let rms = n > 0 ? (suma / Float(n)).squareRoot() : 0
            let db = rms > 0 ? 20 * log10(rms) : -160
            Task { @MainActor in self?.poner(db) }
        }
        do {
            try m.start()
        } catch {
            entrada.removeTap(onBus: 0)
            mudo = true
            return
        }
        motor = m
        probando = true
        mudo = false
        maximo = -160
        hasta = Timer.scheduledTimer(withTimeInterval: 20, repeats: false) { [weak self] _ in
            Task { @MainActor in self?.parar() }
        }
        // A los 3 s sin nada de nada: silencio digital.
        Timer.scheduledTimer(withTimeInterval: 3, repeats: false) { [weak self] _ in
            Task { @MainActor in
                guard let self, self.probando else { return }
                self.mudo = self.maximo <= -150
            }
        }
    }

    private func poner(_ d: Float) {
        guard probando else { return }
        db = d
        maximo = max(maximo, d)
        // De -60 dB a 0, la barra.
        nivel = min(max((d + 60) / 60, 0), 1)
        if d > -150 { mudo = false }
    }

    func parar() {
        hasta?.invalidate()
        hasta = nil
        motor?.inputNode.removeTap(onBus: 0)
        motor?.stop()
        motor = nil
        probando = false
        nivel = 0
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
    }
}

struct PruebaDelMicro: View {
    @StateObject private var m = MedidorDelMicro()

    var body: some View {
        VStack(alignment: .trailing, spacing: 4) {
            HStack(spacing: 8) {
                GeometryReader { g in
                    ZStack(alignment: .leading) {
                        Capsule().fill(Color.secondary.opacity(0.2))
                        Capsule().fill(m.nivel > 0.85 ? Color.red : Color.green)
                            .frame(width: g.size.width * CGFloat(m.nivel))
                    }
                }
                .frame(width: 140, height: 8)
                if m.probando {
                    Text(String(format: "%.0f dB", max(m.db, -99))).font(.caption.monospacedDigit())
                        .foregroundStyle(.secondary).frame(width: 48, alignment: .trailing)
                }
                Button(Lengua.t(m.probando ? "ajustes2-llamada-micro-parar" : "ajustes2-llamada-micro-probar")) { m.alternar() }
            }
            if m.mudo {
                Text(Lengua.t("ajustes2-llamada-micro-mudo").replacingOccurrences(of: "Windows", with: "Ajustes"))
                    .font(.caption).foregroundStyle(.orange)
            }
        }
        .onDisappear { m.parar() }
    }
}

/// Las voces del aparato del idioma de la app (las mejores primero; el
/// nombre es el del Mac, de donde viene).
enum VocesDelMac {
    struct Voz { let id: String; let nombre: String }

    static func delIdioma() -> [Voz] {
        let lengua = String(Lengua.locale.identifier.prefix(2)).lowercased()
        return AVSpeechSynthesisVoice.speechVoices()
            .filter { $0.language.lowercased().hasPrefix(lengua) }
            .sorted { ($0.quality.rawValue, $0.name) > ($1.quality.rawValue, $1.name) }
            .map { v in
                let calidad: String = switch v.quality {
                case .premium: " ★★"
                case .enhanced: " ★"
                default: ""
                }
                return Voz(id: v.identifier, nombre: "\(v.name) (\(v.language))\(calidad)")
            }
    }
}
