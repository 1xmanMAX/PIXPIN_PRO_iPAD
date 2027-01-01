// **Hablar con el documento** (27-dic-2026, el usuario: «que pueda conversar
// con el PDF»): desde «⋯» de cualquier lector, una hoja con la charla de ese
// documento. Se escribe o se habla: con la charla de voz encendida, se dice
// la pregunta, contesta en voz alta y vuelve a escuchar.
//
// Contesta la IA de Apple, sin clave: la grande de sus servidores si esta
// (iOS 27 y con su permiso) y si no la del aparato. Con clave de Claude o
// DeepSeek se puede elegir tambien esa.

import AVFoundation
import PixPinCore
import SwiftUI

/// De que se habla: el fichero abierto.
struct DocumentoParaHablar: Identifiable {
    let url: URL
    let nombre: String
    var id: String { url.path }

    /// El del visor abierto, si es de los que se leen.
    @MainActor
    static func de(_ visor: Visor?) -> DocumentoParaHablar? {
        switch visor {
        case let .documento(url, titulo, _, _) where TextoDelDocumento.seLee(url):
            return DocumentoParaHablar(url: url, nombre: titulo.isEmpty ? url.lastPathComponent : titulo)
        case let .vistaRapida(url) where TextoDelDocumento.seLee(url):
            return DocumentoParaHablar(url: url, nombre: url.lastPathComponent)
        case let .nota(_, m) where !m.texto.isEmpty:
            // La nota vive en su mensaje: su texto, en un fichero de paso.
            let u = FileManager.default.temporaryDirectory.appendingPathComponent("nota-\(m.id).md")
            guard (try? Data(m.texto.utf8).write(to: u)) != nil else { return nil }
            return DocumentoParaHablar(url: u, nombre: m.nombre.isEmpty ? "Nota" : m.nombre)
        default:
            return nil
        }
    }
}

/// Quien contesta en la charla.
enum QuienDelDocumento: Hashable {
    case apple(AppleQueContesta)
    case nube

    /// Los que pueden ahora, el mejor primero.
    static func disponibles(conClave: Bool) -> [QuienDelDocumento] {
        var v: [QuienDelDocumento] = []
        if AppleQueContesta.servidor.disponible { v.append(.apple(.servidor)) }
        if conClave { v.append(.nube) }
        if AppleQueContesta.aparato.disponible { v.append(.apple(.aparato)) }
        return v
    }
}

/// La voz de la charla: dice la respuesta y avisa al callar.
@MainActor
final class VozDeLaCharla: NSObject, ObservableObject, AVSpeechSynthesizerDelegate {
    @Published private(set) var hablando = false
    private let voz = VozQueHabla()
    private var alCallar: (() -> Void)?

    override init() {
        super.init()
        voz.delegate = self
    }

    func decir(_ texto: String, alCallar: @escaping () -> Void) {
        callar()
        acabar(texto, alCallar: alCallar)
    }

    /// Lo que se va escribiendo (entero cada vez): dice lo nuevo en cuanto hay
    /// algo que decir.
    func seguir(_ entero: String) {
        guard entero.utf16.count > dado else { return }
        let nuevo = String(decoding: Array(entero.utf16.dropFirst(dado)), as: UTF16.self)
        dado = entero.utf16.count
        frases.dar(nuevo).forEach(anadir)
    }

    /// Ya esta todo escrito: lo que falte, y avisa al callar.
    func acabar(_ entero: String, alCallar: @escaping () -> Void) {
        seguir(entero)
        anadir(frases.acabar())
        guard porDecir > 0 else { return alCallar() }
        self.alCallar = alCallar
    }

    private var frases = FrasesParaDecir()
    private var dado = 0
    private var porDecir = 0

    private func anadir(_ t: String) {
        // Sin asteriscos ni almohadillas, que se leen en voz alta.
        let limpio = FrasesParaDecir.limpia(t)
        guard !limpio.isEmpty else { return }
        if porDecir == 0 {
            try? AVAudioSession.sharedInstance().setCategory(.playback, mode: .spokenAudio, options: .duckOthers)
            try? AVAudioSession.sharedInstance().setActive(true)
        }
        let f = AVSpeechUtterance(string: limpio)
        f.voice = VozAlta.voz(para: VozAlta.idiomaDeLaApp, preferida: VozAlta.preferida(lengua: "es"))
        porDecir += 1
        hablando = true
        voz.speak(f)
    }

    /// Se calla sin avisar.
    func callar() {
        alCallar = nil
        hablando = false
        (frases, dado, porDecir) = (FrasesParaDecir(), 0, 0)
        if voz.isSpeaking { voz.stopSpeaking(at: .immediate) }
    }

    nonisolated func speechSynthesizer(_ s: AVSpeechSynthesizer, didFinish u: AVSpeechUtterance) {
        Task { @MainActor in
            guard self.porDecir > 0 else { return }
            self.porDecir -= 1
            guard self.porDecir == 0 else { return }
            self.hablando = false
            let f = self.alCallar
            self.alCallar = nil
            f?()
        }
    }
}

struct HojaHablarConElDocumento: View {
    let doc: DocumentoParaHablar
    let almacen: Almacen?
    @StateObject private var modelo: ModeloAsistente
    @StateObject private var dictado = DictadoAsistente()
    @StateObject private var voz = VozDeLaCharla()
    @State private var texto = ""
    @State private var leido: TextoDelDocumento?
    @State private var leyendo = true
    @State private var quien: QuienDelDocumento?
    /// Se eligio en el menu: entonces contesta siempre ese.
    @State private var aMano = false
    @State private var pueden: [QuienDelDocumento] = []
    @State private var poniendoClave = false
    /// La charla de voz: al acabar de contestar, vuelve a escuchar.
    @State private var deVoz = false
    @State private var turno: Task<Void, Never>?
    @State private var silencio: Task<Void, Never>?
    @FocusState private var escribiendo: Bool
    @Environment(\.dismiss) private var cerrar

    init(doc: DocumentoParaHablar, almacen: Almacen?) {
        self.doc = doc
        self.almacen = almacen
        _modelo = StateObject(wrappedValue: ModeloAsistente(almacen: almacen))
    }

    var body: some View {
        NavigationStack {
            VStack(spacing: 0) {
                charla
                Divider()
                caja
            }
            .navigationTitle(doc.nombre)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button(Lengua.t("pin-cerrar")) { cerrar() }
                }
                if pueden.count > 1 || !pueden.contains(.nube) {
                    ToolbarItem(placement: .primaryAction) { menuDeQuien }
                }
            }
        }
        .presentationDetents([.medium, .large])
        .task { await preparar() }
        .sheet(isPresented: $poniendoClave, onDismiss: { Task { await mirarQuien() } }) {
            if let almacen { HojaClaves(almacen: almacen) }
        }
        .onDisappear {
            deVoz = false
            turno?.cancel()
            silencio?.cancel()
            modelo.parar()
            dictado.parar()
            voz.callar()
        }
    }

    // MARK: Quien contesta

    private var menuDeQuien: some View {
        Menu {
            ForEach(pueden, id: \.self) { q in
                Button { quien = q; aMano = true } label: {
                    if q == quien { Label(nombre(q), systemImage: "checkmark") } else { Text(nombre(q)) }
                }
            }
            if !pueden.contains(.nube), almacen != nil {
                Button { poniendoClave = true } label: { Label("Usar Claude o DeepSeek…", systemImage: "key") }
            }
        } label: {
            Image(systemName: quien == .nube ? "cloud" : "apple.logo")
        }
        .accessibilityLabel("Quién contesta")
    }

    private func nombre(_ q: QuienDelDocumento) -> String {
        switch q {
        case let .apple(a): a.nombre
        case .nube: modelo.motor?.nombre ?? "Claude o DeepSeek"
        }
    }

    private func mirarQuien() async {
        let m = await modelo.comprobarMotor()
        pueden = QuienDelDocumento.disponibles(conClave: m.esNube && !m.faltaClave)
        if quien.map({ !pueden.contains($0) }) ?? true { quien = pueden.first }
    }

    private func preparar() async {
        await mirarQuien()
        let url = doc.url
        let r = await Task.detached(priority: .userInitiated) { Result { try TextoDelDocumento.leer(url) } }.value
        leyendo = false
        switch r {
        case let .success(t): leido = t
        case let .failure(e): modelo.avisar(ModeloAsistente.texto(de: e))
        }
    }

    // MARK: La charla

    private var charla: some View {
        ScrollViewReader { lector in
            ScrollView {
                LazyVStack(alignment: .leading, spacing: 12) {
                    if modelo.burbujas.isEmpty { principio }
                    ForEach(modelo.burbujas) { b in
                        BurbujaAsistente(burbuja: b, guardada: false,
                                         pregunta: b.id == modelo.burbujas.last?.id ? modelo.pregunta : nil,
                                         alGuardar: { _ in },
                                         alLeer: { voz.hablando ? voz.callar() : voz.decir(b.texto) {} },
                                         alResponder: { modelo.responder($0) },
                                         alCitar: { modelo.abrir($0) },
                                         alPonerClave: { poniendoClave = true })
                            .id(b.id)
                    }
                }
                .padding(16)
                .frame(maxWidth: 760)
                .frame(maxWidth: .infinity)
            }
            .scrollDismissesKeyboard(.interactively)
            .onChange(of: modelo.burbujas.last?.texto.count) { _, _ in
                if let u = modelo.burbujas.last?.id { lector.scrollTo(u, anchor: .bottom) }
                // Preguntando de viva voz, la contesta segun la escribe.
                if deVoz, modelo.ocupado, let r = modelo.burbujas.last, !r.delUsuario, !r.esAviso { voz.seguir(r.texto) }
            }
        }
    }

    @ViewBuilder private var principio: some View {
        if leyendo {
            HStack(spacing: 10) { ProgressView(); Text("Leyendo el documento…").foregroundStyle(.secondary) }
        } else if pueden.isEmpty {
            VStack(alignment: .leading, spacing: 12) {
                Text(ModeloAsistente.textoSinMotor).foregroundStyle(.secondary)
                Button { poniendoClave = true } label: { Label("Poner la clave", systemImage: "key") }
                    .buttonStyle(.borderedProminent)
            }
        } else if leido != nil {
            VStack(alignment: .leading, spacing: 10) {
                ForEach(["Resúmelo en pocas líneas", "¿Cuáles son los puntos más importantes?", "Saca las tareas y las fechas"], id: \.self) { p in
                    Button { preguntar(p) } label: {
                        Text(p).frame(maxWidth: .infinity, alignment: .leading)
                            .padding(.horizontal, 14).padding(.vertical, 11)
                            .background(Color.accentColor.opacity(0.12), in: RoundedRectangle(cornerRadius: 14))
                    }
                    .buttonStyle(.plain)
                }
                Text(aDondeVa).font(.caption).foregroundStyle(.secondary)
            }
        }
    }

    /// A donde va lo que se pregunta, siempre dicho.
    private var aDondeVa: String {
        switch quien {
        case .apple(.aparato): "Contesta el modelo de este \(esteAparato). El documento no sale de él."
        case .apple(.servidor): "Contesta Apple en su nube privada: se le manda el texto del documento para contestar y no lo guarda." + (aMano || !AppleQueContesta.aparato.disponible ? ""
                : " Los resúmenes los hace este \(esteAparato), sin mandar nada.")
        case .nube: "Contesta \(modelo.motor?.nombre ?? "la nube") con tu clave: se le manda el texto del documento."
        case nil: ""
        }
    }

    // MARK: La caja

    private var caja: some View {
        VStack(alignment: .leading, spacing: 6) {
            if let a = dictado.aviso { Text(a).font(.caption).foregroundStyle(.orange) }
            HStack(alignment: .bottom, spacing: 12) {
                TextField(rotulo, text: $texto, axis: .vertical)
                    .textFieldStyle(.plain)
                    .lineLimit(1 ... 5)
                    .focused($escribiendo)
                    .onSubmit { preguntar(texto) }
                    .padding(.horizontal, 14).padding(.vertical, 9)
                    .background(Color.secondary.opacity(0.10), in: RoundedRectangle(cornerRadius: 20))
                if modelo.ocupado || voz.hablando {
                    Button(action: parar) { Image(systemName: "stop.circle.fill").font(.title) }
                        .accessibilityLabel("Parar")
                } else if texto.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || dictado.escuchando {
                    // Un solo boton: hablar o, con algo escrito, enviar.
                    Button(action: alternarVoz) {
                        Image(systemName: deVoz ? "waveform.circle.fill" : "mic.circle.fill").font(.title)
                            .foregroundStyle(deVoz ? Color.red : Color.accentColor)
                            .symbolEffect(.variableColor, isActive: dictado.escuchando)
                    }
                    .accessibilityLabel(deVoz ? "Dejar de hablar" : "Hablar con el documento")
                } else {
                    Button { preguntar(texto) } label: { Image(systemName: "arrow.up.circle.fill").font(.title) }
                        .accessibilityLabel(Lengua.t("chat-enviar"))
                }
            }
            .buttonStyle(.borderless)
        }
        .padding(12)
        .disabled(leido == nil || pueden.isEmpty)
    }

    private var rotulo: String {
        if dictado.escuchando { return "Te escucho…" }
        if voz.hablando { return "Contestando…" }
        return "Pregunta sobre el documento"
    }

    // MARK: Preguntar

    private func preguntar(_ t: String) {
        let p = t.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !p.isEmpty, !modelo.ocupado, let leido, let quien else { return }
        texto = ""
        escribiendo = false
        voz.callar()
        turno = Task {
            switch quien {
            case let .apple(a):
                let suyo = aMano ? a : ModeloAsistente.quienDeApple(p, letras: leido.letras) { $0.disponible } ?? a
                await modelo.preguntarAlDocumento(p, leido, nombre: doc.nombre, con: suyo, siNo: [.servidor, .aparato].first { $0 != suyo && $0.disponible })
            case .nube:
                modelo.adjuntarParaHablar(doc.url, nombre: doc.nombre)
                await modelo.enviar(p)
            }
            guard deVoz, !Task.isCancelled, let r = modelo.burbujas.last, !r.delUsuario else { return }
            if r.esAviso { deVoz = false; voz.callar(); return }
            voz.acabar(r.texto) { if deVoz { escuchar() } }
        }
    }

    private func parar() {
        turno?.cancel()
        modelo.parar()
        voz.callar()
        if deVoz { escuchar() }
    }

    private func alternarVoz() {
        if deVoz {
            deVoz = false
            silencio?.cancel()
            dictado.parar()
            return
        }
        deVoz = true
        escuchar()
    }

    /// Escucha una pregunta: callar un momento la da por dicha.
    private func escuchar() {
        guard !dictado.escuchando, !modelo.ocupado else { return }
        texto = ""
        Task {
            await dictado.empezar(caja: "", alTexto: { t in
                texto = t
                silencio?.cancel()
                silencio = Task {
                    try? await Task.sleep(nanoseconds: 1_600_000_000)
                    if !Task.isCancelled { dictado.parar() }
                }
            }, alAcabar: { dicho in
                silencio?.cancel()
                guard deVoz else { return texto = dicho }
                // Sin nada dicho, se deja de escuchar: el microfono no se
                // queda abierto solo.
                if dicho.isEmpty { deVoz = false } else { preguntar(dicho) }
            })
            if !dictado.escuchando, dictado.aviso != nil { deVoz = false }
        }
    }
}
