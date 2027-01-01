// Pasar una nota de voz a texto EN EL APARATO: con la transcripcion nueva de
// Apple donde la hay (`AnalizadorDeVoz.swift`, iOS 26) y, si no, con `SFSpeechRecognizer`
// (`requiresOnDeviceRecognition`): sin internet, sin bajar modelos (lo que en
// Windows hace Whisper). Si el Mac no tiene reconocedor local para el idioma
// no se manda a ningun servidor: se dice y ya.
//
// El idioma es espanol de Espana (el de PixPin) y si el Mac no lo tiene, el
// del sistema. El reconocedor trabaja en su propia cola con prioridad baja
// (§4bis.3 del plan): el hilo principal no espera.
//
// Lo reconocido sale en `SegmentoVoz` (desde que milisegundo y que dice); el
// formato con minutos (`[1:23] ...`) lo pone el nucleo de Rust al guardarlo,
// igual que Windows.

import Foundation
import PixPinCore
import Speech

public enum TranscriptorVoz {
    /// Lo reconocido de una nota y lo seguro que estaba el reconocedor.
    struct Reconocido: Sendable {
        var palabras: [PalabraOida]
        var segmentos: [SegmentoVoz] {
            palabras.map { SegmentoVoz(desdeMs: $0.desdeMs, texto: $0.texto, hastaMs: $0.hastaMs) }
        }
    }

    /// Las palabras del reconocedor de siempre.
    static func palabras(_ t: SFTranscription) -> [PalabraOida] {
        t.segments.compactMap { s in
            let texto = s.substring.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !texto.isEmpty else { return nil }
            return PalabraOida(desdeMs: Int64((max(s.timestamp, 0) * 1000).rounded()),
                               hastaMs: Int64((max(s.timestamp + s.duration, 0) * 1000).rounded()),
                               texto: texto, pegada: false, confianza: Double(s.confidence))
        }
    }

    /// El idioma preferido de las notas.
    public static let idiomaPreferido = Locale(identifier: "es-ES")

    /// El espanol de quien habla (el del aparato, si es alguno); si no, el
    /// preferido.
    static var idiomaDeAqui: Locale {
        Locale.current.language.languageCode?.identifier == "es" ? Locale.current : idiomaPreferido
    }

    /// Si se puede pasar a texto ese idioma sin mandarlo a ningun sitio.
    static func entiende(_ idioma: Locale) async -> Bool {
        if await AnalizadorDeVoz.entiende(idioma) { return true }
        return reconocedorLocal(idioma: idioma) != nil
    }

    /// Un reconocedor que funciona sin internet: el de `es-ES` y si no, el
    /// del sistema. `nil` si ninguno lo hace en el aparato.
    /// Con `idioma` (el que se practica en Pronunciar) solo vale ese: pasar
    /// ingles con el reconocedor de espanol daria otra cosa.
    public static func reconocedorLocal(idioma: Locale? = nil) -> SFSpeechRecognizer? {
        if let idioma {
            // Con su acento o, si no lo hay sin conexion, el de siempre de ese
            // idioma.
            let codigo = IdiomasDeVoz.codigo(idioma)
            let otro = IdiomasDeVoz.ofrecidos.first { $0.codigo == codigo }.map { Locale(identifier: $0.etiqueta) }
            return [idioma, otro].compactMap { $0 }.lazy.compactMap { SFSpeechRecognizer(locale: $0) }.first { $0.supportsOnDeviceRecognition }
        }
        if let r = SFSpeechRecognizer(locale: idiomaPreferido), r.supportsOnDeviceRecognition { return r }
        if let r = SFSpeechRecognizer(), r.supportsOnDeviceRecognition { return r }
        return nil
    }

    /// Pide el permiso de reconocer voz si aun no se pidio.
    public static func autorizar() async -> Bool {
        switch SFSpeechRecognizer.authorizationStatus() {
        case .authorized: return true
        case .denied, .restricted: return false
        default: break
        }
        // Las capturas de la CI, sin dialogo que las tape.
        guard UserDefaults.standard.string(forKey: "PixPinSeccion") == nil, UserDefaults.standard.string(forKey: "PixPinAbrir") == nil
        else { return false }
        return await withCheckedContinuation { (c: CheckedContinuation<Bool, Never>) in
            SFSpeechRecognizer.requestAuthorization { estado in
                c.resume(returning: estado == .authorized)
            }
        }
    }

    /// Los segmentos de una transcripcion, en milisegundos desde el
    /// principio del audio. Puro: lo prueban las pruebas.
    public static func segmentos(_ trozos: [(desde: TimeInterval, texto: String)]) -> [SegmentoVoz] {
        segmentos(trozos.map { (desde: $0.desde, dura: 0, texto: $0.texto) })
    }

    /// Con lo que dura cada trozo: Rust lo usa para partir las lineas de
    /// 15 s tras un punto o un silencio, como Windows (7df5532). Sin
    /// duracion (0), el trozo cuenta como un instante.
    public static func segmentos(_ trozos: [(desde: TimeInterval, dura: TimeInterval, texto: String)]) -> [SegmentoVoz] {
        trozos.compactMap { t in
            let texto = t.texto.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !texto.isEmpty else { return nil }
            let desde = Int64((max(t.desde, 0) * 1000).rounded())
            let hasta = t.dura > 0 ? Int64((max(t.desde + t.dura, 0) * 1000).rounded()) : 0
            return SegmentoVoz(desdeMs: desde, texto: texto, hastaMs: hasta)
        }
    }

    /// Si se puede oir con el motor elegido: TinyASR, bajado; el de Apple, con
    /// su permiso.
    @MainActor
    static func listo() async -> Bool {
        if MotorDeVoz.puesto == .tinyasr {
            do { try await TinyAsr.compartido.asegurar(IdiomasDeVoz.ahora); return true } catch TinyAsr.Fallo.idioma {} catch { return false }
        }
        return await autorizar()
    }

    /// **Una frase suelta** (WAV de 16 bits, un canal, 16 kHz): la de una
    /// llamada o una conversacion.
    static func frase(wav: Data) async -> String {
        let idiomas = IdiomasDeVoz.ahora
        if MotorDeVoz.puesto == .tinyasr, TinyAsr.faltan(idiomas)?.isEmpty == true, wav.count > 44 {
            let muestras = wav.dropFirst(44).withUnsafeBytes { Array($0.bindMemory(to: Int16.self)) }.map { Float(Int16(littleEndian: $0)) / 32_768 }
            let pcm = muestras.withUnsafeBytes { Data($0) }
            if let d = try? await TinyAsr.compartido.frase(FraseCortada(desdeMs: 0, pcm: pcm), idiomas) { return d.texto }
        }
        let url = FileManager.default.temporaryDirectory.appendingPathComponent("pindesk-frase-\(UUID().uuidString).wav")
        guard (try? wav.write(to: url)) != nil else { return "" }
        defer { try? FileManager.default.removeItem(at: url) }
        return ((try? await transcribir(url)) ?? []).map(\.texto).joined(separator: " ").trimmingCharacters(in: .whitespacesAndNewlines)
    }

    /// Con `motor` en vez del elegido (para compararlos).
    static func transcribir(_ url: URL, con motor: MotorDeVoz, idiomas: [String]) async throws -> [PalabraOida] {
        if motor == .tinyasr { return try await TinyAsr.compartido.archivo(url, idiomas) }
        let locales = idiomas.map { IdiomasDeVoz.locale($0) }
        guard locales.count > 1, await entiende(locales[1]) else {
            return try await transcribirConConfianza(url, idioma: locales.first).palabras
        }
        // Lo mismo en los dos idiomas, y de cada trozo el mas seguro. Si uno
        // falla, el otro.
        async let uno = transcribirConConfianza(url, idioma: locales[0])
        async let otro = transcribirConConfianza(url, idioma: locales[1])
        let b = try? await otro.palabras
        do { return vozDosIdiomas(a: try await uno.palabras, b: b ?? []) } catch {
            guard let b, !b.isEmpty else { throw error }
            return b
        }
    }

    /// Transcribe el audio de `url` en el aparato. Lanza si falta permiso o
    /// reconocedor; si no se oye a nadie, devuelve una lista vacia (y la
    /// nota queda con estado `mal`, como en Windows).
    public static func transcribir(_ url: URL, idioma: Locale? = nil) async throws -> [SegmentoVoz] {
        let idiomas = idioma.map { [IdiomasDeVoz.codigo($0)] } ?? IdiomasDeVoz.ahora
        if MotorDeVoz.puesto == .tinyasr {
            do {
                return Reconocido(palabras: try await transcribir(url, con: .tinyasr, idiomas: idiomas)).segmentos
            } catch TinyAsr.Fallo.idioma {
                // No lo sabe: el de Apple.
            }
        }
        // El que se practica en Pronunciar, con su acento.
        if let idioma { return try await transcribirConConfianza(url, idioma: idioma).segmentos }
        return Reconocido(palabras: try await transcribir(url, con: .apple, idiomas: idiomas)).segmentos
    }

    /// Lo mismo, con lo seguro que esta el reconocedor (0 a 1, la media de
    /// sus palabras): con dos idiomas se queda el que mejor entendio.
    static func transcribirConConfianza(_ url: URL, idioma: Locale? = nil) async throws -> Reconocido {
        // Primero la nativa de iOS 26. Si falla (sin internet la primera vez,
        // que baja el modelo), la de siempre.
        var falloNativo: Error?
        do {
            for l in idioma.map({ [$0] }) ?? [idiomaDeAqui, idiomaPreferido] {
                if let r = try await AnalizadorDeVoz.transcribir(url, idioma: l) { return r }
            }
        } catch is CancellationError {
            throw CancellationError()
        } catch {
            NSLog("PinDesk: la transcripcion nativa no salio: %@", "\(error)")
            falloNativo = error
        }
        guard await autorizar() else { throw ErrorVoz.sinPermisoTranscribir }
        if let falloNativo, reconocedorLocal(idioma: idioma) == nil { throw falloNativo }
        guard let reconocedor = reconocedorLocal(idioma: idioma) else { throw ErrorVoz.sinReconocedor }
        let cola = OperationQueue()
        cola.name = "PixPin transcribir"
        cola.qualityOfService = .utility
        cola.maxConcurrentOperationCount = 1
        reconocedor.queue = cola

        let pedido = SFSpeechURLRecognitionRequest(url: url)
        pedido.requiresOnDeviceRecognition = true
        pedido.shouldReportPartialResults = false
        pedido.addsPunctuation = true
        pedido.taskHint = .dictation

        let unaVez = UnaVezTranscripcion()
        return try await withTaskCancellationHandler {
            try await withCheckedThrowingContinuation { (c: CheckedContinuation<Reconocido, Error>) in
                unaVez.poner(c)
                let tarea = reconocedor.recognitionTask(with: pedido) { resultado, error in
                    // El reconocedor tiene que vivir hasta el final.
                    _ = reconocedor
                    if let resultado, resultado.isFinal {
                        unaVez.resolver(.success(Reconocido(palabras: palabras(resultado.bestTranscription))))
                    } else if let error {
                        if TranscriptorVoz.esSilencio(error) {
                            unaVez.resolver(.success(Reconocido(palabras: [])))
                        } else {
                            unaVez.resolver(.failure(error))
                        }
                    }
                }
                unaVez.tarea = tarea
            }
        } onCancel: {
            unaVez.cancelar()
        }
    }

    /// «No se detecto voz» (`kAFAssistantErrorDomain` 1110): no es un fallo,
    /// es una nota sin nada que transcribir.
    static func esSilencio(_ error: Error) -> Bool {
        let e = error as NSError
        return e.domain == "kAFAssistantErrorDomain" && e.code == 1110
    }
}

/// La continuacion se resuelve una sola vez aunque el reconocedor llame
/// varias (resultado final y luego error, o cancelar a la vez).
private final class UnaVezTranscripcion: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var continuacion: CheckedContinuation<TranscriptorVoz.Reconocido, Error>?
    private var _tarea: SFSpeechRecognitionTask?
    private var cancelada = false

    var tarea: SFSpeechRecognitionTask? {
        get { cerrojo.lock(); defer { cerrojo.unlock() }; return _tarea }
        set {
            cerrojo.lock()
            _tarea = newValue
            let yaCancelada = cancelada
            cerrojo.unlock()
            if yaCancelada { newValue?.cancel() }
        }
    }

    func poner(_ c: CheckedContinuation<TranscriptorVoz.Reconocido, Error>) {
        cerrojo.lock()
        let yaCancelada = cancelada
        if !yaCancelada { continuacion = c }
        cerrojo.unlock()
        if yaCancelada { c.resume(throwing: CancellationError()) }
    }

    func resolver(_ r: Result<TranscriptorVoz.Reconocido, Error>) {
        cerrojo.lock()
        let c = continuacion
        continuacion = nil
        _tarea = nil
        cerrojo.unlock()
        c?.resume(with: r)
    }

    func cancelar() {
        cerrojo.lock()
        cancelada = true
        let t = _tarea
        cerrojo.unlock()
        t?.cancel()
        resolver(.failure(CancellationError()))
    }
}
