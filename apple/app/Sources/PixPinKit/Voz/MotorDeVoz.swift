// **Quien pasa la voz a texto en toda la app** (el usuario, 1-ene-2027: «que
// sea una elección que valga para todo el sistema»): TinyASR, el mismo motor
// abierto que usa PinDesk en Android (el de por defecto), o el de Apple. Se elige en Ajustes › Voz y
// dictado, con los dos idiomas que se hablan, y vale para las notas de voz, el
// dictado, las clases, las llamadas y la conversacion con la IA.
//
// Los dos oyen en el aparato. De dos idiomas a la vez:
// - **TinyASR** mira que idioma se habla y oye cada frase en el suyo.
// - **Apple** entiende uno cada vez: oye lo mismo en los dos y se queda, trozo
//   a trozo, lo que entendio mas seguro (`vozDosIdiomas`, del nucleo).

import AVFoundation
import Foundation
import PixPinCore

public enum MotorDeVoz: String, CaseIterable, Sendable {
    case apple, tinyasr

    /// (Otra que la primera: desde el 1-ene-2027 el de por defecto es TinyASR.)
    static let clave = "pindesk.voz.oido"

    static var puesto: MotorDeVoz {
        get { MotorDeVoz(rawValue: UserDefaults.standard.string(forKey: clave) ?? "") ?? .tinyasr }
        set { UserDefaults.standard.set(newValue.rawValue, forKey: clave) }
    }

    /// **El que oye ahora** esos idiomas: el elegido o, si TinyASR no los sabe o
    /// aun no esta bajado (se ofrece), el de Apple.
    static func deAhora(_ idiomas: [String]) -> MotorDeVoz {
        guard puesto == .tinyasr, let faltan = TinyAsr.faltan(idiomas) else { return .apple }
        if faltan.isEmpty { return .tinyasr }
        Task { @MainActor in BajarModelos.ofrecer() }
        return .apple
    }

    var nombre: String { self == .apple ? "Apple" : "TinyASR" }
}

/// **Los dos idiomas que se hablan** (Ajustes › Voz y dictado).
enum IdiomasDeVoz {
    static let clavePrimero = "pindesk.voz.primero", claveSegundo = "pindesk.voz.segundo"

    /// Los que saben los dos motores: su codigo, su nombre y la etiqueta para
    /// el de Apple.
    static let ofrecidos: [(codigo: String, nombre: String, etiqueta: String)] = [
        ("es", "Español", "es-ES"), ("en", "Inglés", "en-US"), ("pt", "Portugués", "pt-BR"), ("fr", "Francés", "fr-FR"),
        ("de", "Alemán", "de-DE"), ("it", "Italiano", "it-IT"), ("ru", "Ruso", "ru-RU"), ("zh", "Chino", "zh-CN"),
        ("ja", "Japonés", "ja-JP"), ("ko", "Coreano", "ko-KR"), ("ar", "Árabe", "ar-SA"), ("hi", "Hindi", "hi-IN"),
        ("tr", "Turco", "tr-TR"),
    ]

    static var primero: String {
        get { UserDefaults.standard.string(forKey: clavePrimero) ?? deAqui() }
        set { UserDefaults.standard.set(newValue, forKey: clavePrimero) }
    }

    /// Sin elegir, el del aparato si se ofrece.
    static func deAqui(_ l: Locale = .current) -> String {
        let c = codigo(l)
        return ofrecidos.contains { $0.codigo == c } ? c : "es"
    }

    /// Vacio: solo uno. Sin elegir, español e inglés a la vez (como Android).
    static var segundo: String {
        get { UserDefaults.standard.string(forKey: claveSegundo) ?? (primero == "en" ? "es" : "en") }
        set { UserDefaults.standard.set(newValue, forKey: claveSegundo) }
    }

    /// Los de ahora, sin repetir.
    static var ahora: [String] { limpios(primero, segundo) }

    static func limpios(_ a: String, _ b: String) -> [String] { b.isEmpty || a == b ? [a] : [a, b] }

    /// Para el de Apple: con el acento de donde se vive, si es de ese idioma.
    static func locale(_ codigo: String, aqui: Locale = .current) -> Locale {
        if aqui.language.languageCode?.identifier == codigo, aqui.region != nil { return aqui }
        return Locale(identifier: ofrecidos.first { $0.codigo == codigo }?.etiqueta ?? codigo)
    }

    static func codigo(_ l: Locale) -> String { l.language.languageCode?.identifier ?? "es" }
}

// MARK: - TinyASR

/// **Los modelos de TinyASR**: bajarlos, abrirlos y soltarlos. Todo lo que oye
/// va en su cola, de uno en uno.
final class TinyAsr: ObservableObject, @unchecked Sendable {
    static let compartido = TinyAsr()

    /// De 0 a 1 mientras baja; `nil`, sin bajar nada.
    @MainActor @Published private(set) var bajando: Double?
    @MainActor @Published private(set) var fallo: String?
    /// Cambia al acabar de bajar o borrar.
    @MainActor @Published private(set) var vuelta = 0

    let cola = DispatchQueue(label: "pindesk.tinyasr", qos: .userInitiated)
    private var abierto: (clave: String, oido: OidoTiny)?
    private var ocio: DispatchWorkItem?
    /// Hay algo oyendose o esperando: entonces no se echan vistazos.
    private let cerrojo = NSLock()
    private var enCola = 0
    @MainActor private var descarga: Task<Void, Error>?

    static var raiz: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("tinyasr", isDirectory: true)
    }

    static var carpeta: String { raiz.appendingPathComponent(tinyasrRevision(), isDirectory: true).path }

    /// Lo que falta por bajar; `nil`, no sabe esos idiomas.
    static func faltan(_ idiomas: [String]) -> [FicheroDeVoz]? {
        tinyasrFaltan(carpeta: carpeta, primero: idiomas.first ?? "es", segundo: idiomas.count > 1 ? idiomas[1] : nil)
    }

    static var ocupa: Int64 { BajarModelos.ocupa(raiz) }

    enum Fallo: LocalizedError {
        case idioma, descarga(String)
        var errorDescription: String? {
            switch self {
            case .idioma: "TinyASR no sabe ese idioma."
            case let .descarga(m): "No se pudo bajar TinyASR: \(m)"
            }
        }
    }

    /// **Lo que haga falta, bajado.** Si ya se esta bajando, espera a esa.
    @MainActor
    func asegurar(_ idiomas: [String]) async throws {
        if let d = descarga { try? await d.value }
        guard let faltan = Self.faltan(idiomas) else { throw Fallo.idioma }
        guard !faltan.isEmpty else { return }
        fallo = nil
        bajando = 0
        let carpeta = Self.carpeta
        let d = Task {
            try await BajarModelos.bajar(faltan, en: Self.raiz, avance: { p in Task { @MainActor in TinyAsr.compartido.avanza(p) } }) {
                try tinyasrGuardar(gz: $0, carpeta: carpeta, nombre: $1)
            }
        }
        descarga = d
        defer { descarga = nil; bajando = nil; vuelta += 1 }
        do { try await d.value } catch is CancellationError { throw CancellationError() } catch {
            let m = BajarModelos.explicar(error)
            fallo = "No se pudo bajar: \(m)"
            throw Fallo.descarga(m)
        }
    }

    @MainActor private func avanza(_ p: Double) { if bajando != nil { bajando = p } }

    @MainActor
    func cancelar() { descarga?.cancel() }

    @MainActor
    func borrar() {
        cancelar()
        cola.async {
            self.abierto = nil
            try? FileManager.default.removeItem(at: Self.raiz)
            Task { @MainActor in self.vuelta += 1 }
        }
    }

    // Lo de abajo, en `cola`.

    /// Los modelos abiertos para esos idiomas; se sueltan a los 45 s sin uso.
    private func oido(_ idiomas: [String]) throws -> OidoTiny {
        ocio?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.abierto = nil }
        ocio = w
        cola.asyncAfter(deadline: .now() + 45, execute: w)
        let clave = idiomas.joined(separator: "+")
        if let a = abierto, a.clave == clave { return a.oido }
        abierto = nil
        // Los nucleos rapidos: dos en un iPhone.
        let hilos = UInt32(max(2, min(4, ProcessInfo.processInfo.activeProcessorCount - 4)))
        let o = try OidoTiny.abrir(carpeta: Self.carpeta, primero: idiomas.first ?? "es", segundo: idiomas.count > 1 ? idiomas[1] : nil, hilos: hilos)
        abierto = (clave, o)
        return o
    }

    private func contar(_ n: Int) { cerrojo.withLock { enCola += n } }
    var libre: Bool { cerrojo.withLock { enCola == 0 } }

    /// Abre los modelos ya, para que la primera frase no espere.
    func precargar(_ idiomas: [String]) { cola.async { _ = try? self.oido(idiomas) } }

    /// Una frase a texto, en su cola.
    func frase(_ f: FraseCortada, _ idiomas: [String], vistazo: Bool = false, _ alAcabar: @escaping @Sendable (Result<DichoOido, Error>) -> Void) {
        contar(1)
        cola.async {
            defer { self.contar(-1) }
            alAcabar(Result { try self.oido(idiomas).frase(pcm: f.pcm, desdeMs: f.desdeMs, vistazo: vistazo) })
        }
    }

    func frase(_ f: FraseCortada, _ idiomas: [String]) async throws -> DichoOido {
        try await withCheckedThrowingContinuation { c in frase(f, idiomas) { c.resume(with: $0) } }
    }

    /// **Un archivo entero**, frase a frase (memoria fija, dure lo que dure).
    func archivo(_ url: URL, _ idiomas: [String]) async throws -> [PalabraOida] {
        try await asegurar(idiomas)
        let lector = try LectorA16k(url)
        let cortador = try CortadorDeVoz.nuevo(carpeta: Self.carpeta, pausaMs: 600)
        var v: [PalabraOida] = []
        while let trozo = try lector.siguiente() {
            try Task.checkCancellation()
            for f in cortador.dar(pcm: trozo) { v += try await frase(f, idiomas).palabras }
        }
        for f in cortador.acabar() { v += try await frase(f, idiomas).palabras }
        return v
    }
}

// MARK: - El audio, como lo pide TinyASR

/// Un canal, 16 kHz, coma flotante.
final class AAudioDe16k: @unchecked Sendable {
    static let formato = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 16_000, channels: 1, interleaved: false)!
    private var conversor: AVAudioConverter?

    func pasar(_ b: AVAudioPCMBuffer) -> Data? {
        guard let r = Self.pasar(b, a: Self.formato, con: &conversor), let p = r.floatChannelData else { return nil }
        return Data(bytes: p[0], count: Int(r.frameLength) * MemoryLayout<Float>.size)
    }

    /// Un trozo a otro formato, siguiendo donde quedo el anterior.
    static func pasar(_ b: AVAudioPCMBuffer, a destino: AVAudioFormat, con conversor: inout AVAudioConverter?) -> AVAudioPCMBuffer? {
        if b.format == destino { return b }
        if conversor?.inputFormat != b.format {
            conversor = AVAudioConverter(from: b.format, to: destino)
            conversor?.primeMethod = .none
        }
        let cabe = AVAudioFrameCount(Double(b.frameLength) * destino.sampleRate / b.format.sampleRate) + 64
        guard let c = conversor, let s = AVAudioPCMBuffer(pcmFormat: destino, frameCapacity: cabe) else { return nil }
        var dado = false
        var fallo: NSError?
        c.convert(to: s, error: &fallo) { _, estado in
            if dado { estado.pointee = .noDataNow; return nil }
            dado = true
            estado.pointee = .haveData
            return b
        }
        return fallo == nil ? s : nil
    }
}

/// Un archivo de audio, a trozos de un segundo.
private final class LectorA16k: @unchecked Sendable {
    private let fichero: AVAudioFile
    private let pasar = AAudioDe16k()

    init(_ url: URL) throws { fichero = try AVAudioFile(forReading: url) }

    func siguiente() throws -> Data? {
        while fichero.framePosition < fichero.length {
            let n = AVAudioFrameCount(fichero.processingFormat.sampleRate)
            guard let b = AVAudioPCMBuffer(pcmFormat: fichero.processingFormat, frameCapacity: n) else { return nil }
            try fichero.read(into: b, frameCount: n)
            if b.frameLength == 0 { return nil }
            if let d = pasar.pasar(b), !d.isEmpty { return d }
        }
        return nil
    }
}
