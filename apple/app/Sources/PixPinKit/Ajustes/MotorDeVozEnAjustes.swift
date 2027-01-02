// **Elegir quien pasa la voz a texto** y los idiomas que se hablan (Ajustes ›
// Voz y dictado), y compararlos con la propia voz: se dice algo una vez y se
// ve lo que entendio cada uno y lo que tardo.

import AVFoundation
import PixPinCore
import SwiftUI

struct MotorDeVozEnAjustes: View {
    @AppStorage(MotorDeVoz.clave) private var motor = MotorDeVoz.tinyasr.rawValue
    @State private var primero = IdiomasDeVoz.primero
    @State private var segundo = IdiomasDeVoz.segundo
    @ObservedObject private var tiny = TinyAsr.compartido
    @State private var borrar = false
    @State private var comparando = false

    private var idiomas: [String] { IdiomasDeVoz.limpios(primero, segundo) }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            opcion(.tinyasr, "TinyASR", "El de PinDesk: abierto y muy ligero, el mismo que en Android.")
            opcion(.apple, "Apple", "El del \(esteAparato).")
            if motor == MotorDeVoz.tinyasr.rawValue { estadoDeTiny }
            Divider()
            menu("Idioma principal", $primero, ninguno: false)
            menu("Segundo idioma", $segundo, ninguno: true)
            Text(idiomas.count > 1
                ? "Puedes mezclar los dos, también en la misma frase: cada parte se escribe como la dices."
                : "Con un segundo idioma se escriben los dos, cada parte como la dices.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
            Divider()
            Button { comparando = true } label: { Label("Comparar los dos con tu voz", systemImage: "waveform.badge.magnifyingglass") }
            Text("Vale para toda la app: notas de voz, dictado, clases, llamadas y la conversación con la IA. Los dos trabajan en el \(esteAparato), sin mandar tu voz a nadie.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.vertical, 4)
        // Una sola fila: que cada boton se pulse solo (ver `VozEnAjustes`).
        .buttonStyle(.borderless)
        .onChange(of: primero) { _, v in
            IdiomasDeVoz.primero = v
            if segundo == v { segundo = "" }
            bajarSiHaceFalta()
        }
        .onChange(of: segundo) { _, v in
            IdiomasDeVoz.segundo = v == primero ? "" : v
            bajarSiHaceFalta()
        }
        .onChange(of: motor) { _, _ in bajarSiHaceFalta() }
        .sheet(isPresented: $comparando) { CompararMotores(idiomas: idiomas) }
    }

    private func bajarSiHaceFalta() {
        guard motor == MotorDeVoz.tinyasr.rawValue else { return }
        let i = idiomas
        Task { try? await tiny.asegurar(i) }
    }

    private func opcion(_ m: MotorDeVoz, _ nombre: String, _ detalle: String) -> some View {
        Button { motor = m.rawValue } label: {
            HStack(spacing: 12) {
                Image(systemName: motor == m.rawValue ? "checkmark.circle.fill" : "circle")
                    .font(.title3)
                    .foregroundStyle(motor == m.rawValue ? Color.accentColor : .secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text(nombre)
                    Text(detalle).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.leading)
                }
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(motor == m.rawValue ? [.isButton, .isSelected] : .isButton)
    }

    private func menu(_ titulo: String, _ valor: Binding<String>, ninguno: Bool) -> some View {
        Picker(titulo, selection: valor) {
            if ninguno { Text("Ninguno").tag("") }
            ForEach(IdiomasDeVoz.ofrecidos.filter { !ninguno || $0.codigo != primero }, id: \.codigo) { i in Text(i.nombre).tag(i.codigo) }
        }
        .pickerStyle(.menu)
    }

    @ViewBuilder private var estadoDeTiny: some View {
        let _ = tiny.vuelta
        if let p = tiny.bajando {
            HStack(spacing: 12) {
                ProgressView(value: p) { Text("Bajando TinyASR… \(Int(p * 100)) %").font(.caption) }
                Button("Cancelar") { tiny.cancelar() }.font(.caption)
            }
        } else if let faltan = TinyAsr.faltan(idiomas) {
            if faltan.isEmpty {
                HStack {
                    Label("Bajado: \(ByteCountFormatter.string(fromByteCount: TinyAsr.ocupa, countStyle: .file))", systemImage: "checkmark")
                        .font(.caption).foregroundStyle(.secondary)
                    Spacer()
                    Button("Borrar", role: .destructive) { borrar = true }.font(.caption)
                }
                .confirmationDialog("¿Borrar los modelos de TinyASR?", isPresented: $borrar, titleVisibility: .visible) {
                    Button("Borrar y usar Apple", role: .destructive) {
                        motor = MotorDeVoz.apple.rawValue
                        tiny.borrar()
                    }
                }
            } else {
                VStack(alignment: .leading, spacing: 6) {
                    if let f = tiny.fallo { Text(f).font(.caption).foregroundStyle(.red) }
                    Button("Bajar TinyASR (\(ByteCountFormatter.string(fromByteCount: Int64(faltan.reduce(0) { $0 + $1.bytes }), countStyle: .file)))") {
                        bajarSiHaceFalta()
                    }
                }
            }
        } else {
            Text("TinyASR no sabe ese idioma: lo oirá Apple.").font(.caption).foregroundStyle(.orange)
        }
    }
}

// MARK: - Compararlos

private struct CompararMotores: View {
    let idiomas: [String]
    @State private var grabadora: AVAudioRecorder?
    @State private var resultados: [Resultado] = []
    @State private var trabajando: String?
    @State private var aviso: String?
    @State private var dura = 0.0
    @Environment(\.dismiss) private var cerrar

    struct Resultado: Identifiable {
        let id: String
        let texto: String
        let tardo: Double
    }

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Button(action: alternar) {
                        Label(grabadora == nil ? "Hablar" : "Ya está", systemImage: grabadora == nil ? "mic.circle.fill" : "stop.circle.fill")
                            .font(.title3.weight(.semibold))
                            .foregroundStyle(grabadora == nil ? Color.accentColor : .red)
                    }
                    .disabled(trabajando != nil)
                    if let a = aviso { Text(a).foregroundStyle(.orange) }
                    if let t = trabajando { HStack(spacing: 10) { ProgressView(); Text(t).foregroundStyle(.secondary) } }
                } footer: {
                    Text(idiomas.count > 1 ? "Di algo como lo dirías siempre, mezclando los dos idiomas si quieres." : "Di algo como lo dirías siempre.")
                }
                ForEach(resultados) { r in
                    Section(r.id) {
                        Text(r.texto.isEmpty ? "No entendió nada" : r.texto).textSelection(.enabled)
                        LabeledContent("Tardó", value: String(format: "%.1f s para %.0f s de voz", r.tardo, dura))
                    }
                }
            }
            .navigationTitle("Comparar")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { ToolbarItem(placement: .cancellationAction) { Button("Cerrar") { cerrar() } } }
        }
        .onDisappear { grabadora?.stop() }
    }

    private static let url = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-comparar.m4a")

    private func alternar() {
        if let g = grabadora {
            dura = g.currentTime
            g.stop()
            grabadora = nil
            Task { await comparar() }
            return
        }
        aviso = nil
        resultados = []
        Task {
            guard await GrabadoraVoz.permisoMicrofono() else {
                aviso = "Falta el permiso del micrófono."
                return
            }
            let s = AVAudioSession.sharedInstance()
            try? s.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetooth])
            try? s.setActive(true)
            let g = try? AVAudioRecorder(url: Self.url, settings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 44_100, AVNumberOfChannelsKey: 1])
            guard let g, g.record() else {
                aviso = "No se pudo abrir el micrófono."
                return
            }
            grabadora = g
        }
    }

    private func comparar() async {
        try? AVAudioSession.sharedInstance().setActive(false, options: .notifyOthersOnDeactivation)
        for m in MotorDeVoz.allCases {
            trabajando = "Escuchando con \(m.nombre)…"
            do {
                // Lo que se baja la primera vez no cuenta.
                if m == .tinyasr { try await TinyAsr.compartido.asegurar(idiomas) }
                let t = Date()
                let p = try await TranscriptorVoz.transcribir(Self.url, con: m, idiomas: idiomas)
                resultados.append(Resultado(id: m.nombre, texto: textoDePalabras(palabras: p), tardo: Date().timeIntervalSince(t)))
            } catch {
                resultados.append(Resultado(id: m.nombre, texto: TranscriptorVoz.explicar(error), tardo: 0))
            }
        }
        trabajando = nil
        try? FileManager.default.removeItem(at: Self.url)
    }
}
