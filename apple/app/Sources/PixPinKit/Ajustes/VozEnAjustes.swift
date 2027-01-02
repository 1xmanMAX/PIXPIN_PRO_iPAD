// **Con que voz habla PinDesk** (Ajustes › Voz y dictado): la suya, con las que
// trae y las que se copien de una grabacion, o la del aparato.

import AVFoundation
import PixPinCore
import SwiftUI
import UniformTypeIdentifiers

struct VozEnAjustes: View {
    @AppStorage(VozDeLaApp.clave) private var quien = VozDeLaApp.pokka.rawValue
    @AppStorage(HablaDePokka.claveVoz) private var voz = "mujer"
    @ObservedObject private var pokka = HablaDePokka.compartida
    @State private var altavoz = VozQueHabla()
    @State private var borrar = false
    @State private var copiando = false

    private var conPokka: Bool { quien != VozDeLaApp.apple.rawValue }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            fila(conPokka, "La de PinDesk", "Natural, sin internet y sin mandar nada a nadie.") { quien = VozDeLaApp.pokka.rawValue }
            fila(!conPokka, "La del \(esteAparato)", "La voz de Apple que elijas abajo.") { quien = VozDeLaApp.apple.rawValue }
            if conPokka {
                estado
                if HablaDePokka.faltan.isEmpty { lasVoces }
                // Siempre a la vista; si falta la voz de PinDesk, se baja al copiar.
                Button { copiando = true } label: {
                    Label("Agregar mi voz…", systemImage: "waveform.badge.plus").frame(maxWidth: .infinity, minHeight: 40, alignment: .leading)
                }
            }
            Text("Con ella habla la IA, lee tus documentos, tus mensajes y las llamadas.")
                .font(.caption).foregroundStyle(.secondary).fixedSize(horizontal: false, vertical: true)
        }
        .padding(.vertical, 4)
        // Es una sola fila del formulario: sin esto, tocar uno de sus botones
        // los pulsaba todos («Copiar» abria a la vez «Borrar», y ninguna salia).
        .buttonStyle(.borderless)
        .onChange(of: quien) { _, _ in
            altavoz.stopSpeaking(at: .immediate)
            if conPokka { Task { try? await pokka.asegurar() } }
        }
        .onDisappear { altavoz.stopSpeaking(at: .immediate) }
        .sheet(isPresented: $copiando) { CopiarVoz() }
    }

    private func fila(_ puesta: Bool, _ nombre: String, _ detalle: String, _ poner: @escaping () -> Void) -> some View {
        Button(action: poner) {
            HStack(spacing: 12) {
                Image(systemName: puesta ? "checkmark.circle.fill" : "circle").font(.title3)
                    .foregroundStyle(puesta ? Color.accentColor : .secondary)
                VStack(alignment: .leading, spacing: 2) {
                    Text(nombre)
                    Text(detalle).font(.caption).foregroundStyle(.secondary).multilineTextAlignment(.leading)
                }
                Spacer(minLength: 0)
            }
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .accessibilityAddTraits(puesta ? [.isButton, .isSelected] : .isButton)
    }

    @ViewBuilder private var estado: some View {
        let _ = pokka.vuelta
        let faltan = HablaDePokka.faltan
        if let p = pokka.bajando {
            HStack(spacing: 12) {
                ProgressView(value: p) { Text("Bajando la voz… \(Int(p * 100)) %").font(.caption) }
                Button("Cancelar") { pokka.cancelar() }.font(.caption)
            }
        } else if faltan.isEmpty {
            HStack {
                Label(rapidez, systemImage: "checkmark").font(.caption).foregroundStyle(.secondary)
                Spacer()
                Button("Borrar", role: .destructive) { borrar = true }.font(.caption)
            }
            .confirmationDialog("¿Borrar la voz de PinDesk? Las copiadas se quedan.", isPresented: $borrar, titleVisibility: .visible) {
                Button("Borrar y usar la del \(esteAparato)", role: .destructive) {
                    quien = VozDeLaApp.apple.rawValue
                    pokka.borrar()
                }
            }
        } else {
            VStack(alignment: .leading, spacing: 6) {
                if let f = pokka.fallo { Text(f).font(.caption).foregroundStyle(.red) }
                Button("Bajar la voz (\(ByteCountFormatter.string(fromByteCount: Int64(faltan.reduce(0) { $0 + $1.bytes }), countStyle: .file)))") {
                    Task { try? await pokka.asegurar() }
                }
                Text("Mientras no esté, habla la del \(esteAparato).").font(.caption).foregroundStyle(.secondary)
            }
        }
    }

    /// Lo medido aqui: cuanto corre y con cuantos nucleos.
    private var rapidez: String {
        let mb = ByteCountFormatter.string(fromByteCount: BajarModelos.ocupa(HablaDePokka.raiz), countStyle: .file)
        guard HablaDePokka.nucleos > 0 else { return "Bajada: \(mb)" }
        return String(format: "%@ · %.1f veces más rápida que al hablar, con %d %@", mb, HablaDePokka.veces, HablaDePokka.nucleos,
                      HablaDePokka.nucleos == 1 ? "núcleo" : "núcleos")
    }

    private var lasVoces: some View {
        VStack(alignment: .leading, spacing: 4) {
            Divider()
            unaVoz("mujer", "Mujer")
            unaVoz("hombre", "Hombre")
            ForEach(pokka.copiadas) { v in
                unaVoz(v.id, v.nombre)
                    .contextMenu { Button("Quitar", systemImage: "trash", role: .destructive) { quitar(v) } }
            }
        }
    }

    private func quitar(_ v: VozCopiada) {
        altavoz.stopSpeaking(at: .immediate)
        pokka.quitar(v)
        voz = HablaDePokka.voz
    }

    private func unaVoz(_ id: String, _ nombre: String) -> some View {
        HStack(spacing: 12) {
            Button { voz = id } label: {
                HStack(spacing: 12) {
                    Image(systemName: "checkmark").opacity(voz == id ? 1 : 0).frame(width: 20).foregroundStyle(Color.accentColor)
                    Text(nombre).lineLimit(1)
                    Spacer(minLength: 0)
                }
                .frame(minHeight: 40)
                .contentShape(Rectangle())
            }
            .buttonStyle(.plain)
            .accessibilityAddTraits(voz == id ? [.isButton, .isSelected] : .isButton)
            if let v = pokka.copiadas.first(where: { $0.id == id }) {
                Button { quitar(v) } label: { Image(systemName: "trash").frame(width: 36, height: 36) }
                    .buttonStyle(.borderless).foregroundStyle(.secondary).accessibilityLabel("Quitar \(nombre)")
            }
            Button { oir(id) } label: { Image(systemName: "play.circle").font(.title3).frame(width: 36, height: 36) }
                .buttonStyle(.borderless)
                .accessibilityLabel("Escuchar \(nombre)")
        }
    }

    private func oir(_ id: String) {
        altavoz.stopSpeaking(at: .immediate)
        voz = id
        let ingles = IdiomasDeVoz.primero == "en"
        let u = AVSpeechUtterance(string: ingles ? "Hi, this is how I sound. The beam is 4.25 m long." : "Hola, así sueno. La viga mide 4.25 m y mañana a las 9:30 te llamo.")
        u.voice = AVSpeechSynthesisVoice(language: ingles ? "en-US" : "es-ES")
        altavoz.speak(u)
    }
}

/// **Copiar una voz**: se graba leyendo una frase (o se elige un audio) y desde
/// entonces PinDesk habla asi.
private struct CopiarVoz: View {
    @State private var nombre = ""
    @State private var permiso = false
    @State private var grabadora: AVAudioRecorder?
    @State private var desde: Date?
    @State private var audio: URL?
    @State private var eligiendo = false
    @State private var trabajando = false
    @State private var aviso: String?
    /// Para al llegar a lo que hace falta.
    @State private var tope: Task<Void, Never>?
    @ObservedObject private var pokka = HablaDePokka.compartida
    @Environment(\.dismiss) private var cerrar

    private static let grabado = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-mi-voz.m4a")

    var body: some View {
        NavigationStack {
            Form {
                Section {
                    Text("«Hola, esta es mi voz. Mañana revisamos la obra temprano y después te cuento, con calma, todo lo que falta por terminar esta semana.»")
                        .font(.title3)
                    Button(action: alternar) {
                        HStack {
                            Label(grabadora == nil ? "Grabar" : "Ya está", systemImage: grabadora == nil ? "mic.circle.fill" : "stop.circle.fill")
                                .font(.title3.weight(.semibold))
                                .foregroundStyle(grabadora == nil ? Color.accentColor : .red)
                            Spacer()
                            if let desde { Text(desde, style: .timer).monospacedDigit().foregroundStyle(.secondary) }
                        }
                    }
                    Button("Elegir un audio…") { eligiendo = true }.disabled(grabadora != nil)
                    if audio != nil, grabadora == nil { Label("Audio listo", systemImage: "checkmark").foregroundStyle(.green) }
                    if let p = pokka.bajando {
                        ProgressView(value: p) { Text("Bajando la voz de PinDesk, solo esta vez… \(Int(p * 100)) %").font(.caption) }
                    }
                    if let aviso { Text(aviso).foregroundStyle(.orange) }
                } footer: {
                    Text("De 5 a 10 segundos, una sola persona y sin ruido. Habla como quieres que suene: también copia el ritmo y el tono.")
                }
                Section {
                    TextField("Nombre de la voz", text: $nombre)
                    Toggle("Es mi voz, o tengo permiso de su dueño", isOn: $permiso)
                } footer: {
                    Text("Se hace en el \(esteAparato) y de aquí no sale.")
                }
            }
            .navigationTitle("Agregar mi voz")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) { Button("Cancelar") { cerrar() } }
                ToolbarItem(placement: .confirmationAction) {
                    if trabajando { ProgressView() } else {
                        Button("Agregar", action: copiar).disabled(audio == nil || grabadora != nil)
                    }
                }
            }
        }
        .interactiveDismissDisabled(trabajando)
        .onDisappear {
            tope?.cancel()
            grabadora?.stop()
            try? FileManager.default.removeItem(at: Self.grabado)
        }
        .fileImporter(isPresented: $eligiendo, allowedContentTypes: [.audio]) { r in
            guard case let .success(u) = r else { return }
            let abierto = u.startAccessingSecurityScopedResource()
            defer { if abierto { u.stopAccessingSecurityScopedResource() } }
            let copia = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-voz-\(UUID().uuidString).\(u.pathExtension)")
            guard (try? FileManager.default.copyItem(at: u, to: copia)) != nil else { aviso = "No se pudo abrir ese audio."; return }
            audio = copia
            aviso = nil
            if nombre.isEmpty { nombre = u.deletingPathExtension().lastPathComponent }
        }
    }

    private func alternar() {
        if let g = grabadora {
            let duro = desde.map { Date().timeIntervalSince($0) } ?? g.currentTime
            tope?.cancel()
            g.stop()
            (grabadora, desde) = (nil, nil)
            aviso = duro < 5 ? "Muy corta: graba al menos 5 segundos." : nil
            audio = duro < 5 ? nil : Self.grabado
            return
        }
        aviso = nil
        audio = nil
        Task {
            guard await GrabadoraVoz.permisoMicrofono() else { aviso = "Falta el permiso del micrófono."; return }
            let s = AVAudioSession.sharedInstance()
            try? s.setCategory(.playAndRecord, mode: .default, options: [.defaultToSpeaker, .allowBluetooth])
            try? s.setActive(true)
            let g = try? AVAudioRecorder(url: Self.grabado, settings: [AVFormatIDKey: kAudioFormatMPEG4AAC, AVSampleRateKey: 48_000,
                                                                       AVNumberOfChannelsKey: 1, AVEncoderBitRateKey: 128_000])
            guard let g, g.record() else { aviso = "No se pudo abrir el micrófono."; return }
            (grabadora, desde) = (g, Date())
            // Con doce segundos sobra.
            tope = Task {
                try? await Task.sleep(for: .seconds(12))
                if !Task.isCancelled, grabadora != nil { alternar() }
            }
        }
    }

    private func copiar() {
        guard let audio else { return }
        guard permiso else { aviso = "Marca abajo que es tu voz o que tienes permiso."; return }
        trabajando = true
        aviso = nil
        let n = nombre.trimmingCharacters(in: .whitespacesAndNewlines)
        Task {
            do {
                try await HablaDePokka.compartida.asegurar()
            } catch {
                aviso = HablaDePokka.compartida.fallo ?? "No se bajó la voz de PinDesk: hace falta para copiar la tuya."
                trabajando = false
                return
            }
            do {
                try await HablaDePokka.compartida.copiar(audio, nombre: n.isEmpty ? "Mi voz" : n)
                cerrar()
            } catch {
                NSLog("PinDesk: no se pudo copiar la voz: %@", "\(error)")
                aviso = "No se te oye bien en ese audio: hacen falta al menos 5 segundos hablando claro y cerca."
            }
            trabajando = false
        }
    }
}
