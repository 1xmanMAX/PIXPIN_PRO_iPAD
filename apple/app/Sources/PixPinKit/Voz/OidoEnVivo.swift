// **La voz a texto mientras se habla**, con el motor elegido (`MotorDeVoz`) y
// los dos idiomas: el dictado de las cajas, el microfono de Tareas y lo que se
// va diciendo en una reunion. Da cada vez todo lo entendido desde que empezo.

import AVFoundation
import Foundation
import PixPinCore
import Speech

/// Lo que oye. `dar` llega del hilo del sonido.
protocol OidoEnVivo: AnyObject, Sendable {
    func dar(_ b: AVAudioPCMBuffer)
    /// Se acabo de hablar: termina lo que quede y lo da por `alAcabar`.
    func acabar()
    func cancelar()
}

/// A donde va lo entendido (en el hilo principal).
struct AQuienOye: Sendable {
    let texto: @MainActor @Sendable (String) -> Void
    let final: @MainActor @Sendable (String) -> Void
}

enum OidosEnVivo {
    /// Uno listo para oir, o `nil` si no se puede (sin permiso, sin modelo).
    @MainActor
    static func abrir(idioma: Locale? = nil, _ a: AQuienOye) async -> (any OidoEnVivo)? {
        let codigos = idioma.map { [IdiomasDeVoz.codigo($0)] } ?? IdiomasDeVoz.ahora
        if MotorDeVoz.puesto == .tinyasr {
            do {
                // Sin bajar todavia: empieza, y se dice en vez de esperar.
                if TinyAsr.faltan(codigos)?.isEmpty == false {
                    Task { try? await TinyAsr.compartido.asegurar(codigos) }
                    return nil
                }
                guard TinyAsr.faltan(codigos) != nil else { throw TinyAsr.Fallo.idioma }
                return try OidoDeTinyAsr(codigos, a)
            } catch TinyAsr.Fallo.idioma {
                // No lo sabe: el de Apple.
            } catch {
                NSLog("PinDesk: TinyASR no esta: %@", "\(error)")
                return nil
            }
        }
        let locales = codigos.map { IdiomasDeVoz.locale($0) }
        #if compiler(>=6.2)
        if #available(iOS 26.0, *), let o = try? await OidoDeApple26.abrir(locales, a) { return o }
        #endif
        guard await TranscriptorVoz.autorizar() else { return nil }
        return OidoDeSiempre(locales, a)
    }

    /// Por que no se pudo.
    @MainActor static var porQueNo: String {
        MotorDeVoz.puesto == .tinyasr
            ? TinyAsr.compartido.fallo ?? "Bajando TinyASR (la primera vez). Prueba en un momento."
            : "Este \(esteAparato) no puede pasar la voz a texto sin internet (o falta el permiso)."
    }
}

// MARK: - TinyASR

/// Frase a frase: se ve un adelanto mientras se dice y, tras la pausa, queda.
final class OidoDeTinyAsr: OidoEnVivo, @unchecked Sendable {
    private let idiomas: [String]
    private let a: AQuienOye
    private let cortador: CortadorDeVoz
    private let pasar = AAudioDe16k()
    private let cola = DispatchQueue(label: "pindesk.tinyasr.vivo")
    // En `cola`:
    private var hecho = ""
    private var vistazo = DispatchTime.now()
    private var mirando = false
    private var cancelado = false
    private var frases = 0

    init(_ idiomas: [String], _ a: AQuienOye) throws {
        self.idiomas = idiomas
        self.a = a
        cortador = try CortadorDeVoz.nuevo(carpeta: TinyAsr.carpeta, pausaMs: 700)
        TinyAsr.compartido.precargar(idiomas)
    }

    func dar(_ b: AVAudioPCMBuffer) {
        guard let pcm = pasar.pasar(b), !pcm.isEmpty else { return }
        cola.async { [self] in
            guard !cancelado else { return }
            cortador.dar(pcm: pcm).forEach(oir)
            asomarse()
        }
    }

    private func oir(_ f: FraseCortada) {
        frases += 1
        TinyAsr.compartido.frase(f, idiomas) { [weak self] r in
            guard let self else { return }
            self.cola.async {
                if let d = try? r.get(), !d.texto.isEmpty { self.hecho += (self.hecho.isEmpty ? "" : " ") + d.texto }
                self.decir(self.hecho)
            }
        }
    }

    /// Lo que se lleva dicho de la frase de ahora: solo si no hay nada en
    /// marcha y descansando el doble de lo que tarda.
    private func asomarse() {
        guard !mirando, .now() > vistazo, TinyAsr.compartido.libre, let f = cortador.aMedias(), f.pcm.count > 16_000 * 4 / 2 else { return }
        mirando = true
        let (empezo, cual) = (DispatchTime.now(), frases)
        TinyAsr.compartido.frase(f, idiomas, vistazo: true) { [weak self] r in
            guard let self else { return }
            self.cola.async {
                self.mirando = false
                let tardo = Int(DispatchTime.now().uptimeNanoseconds - empezo.uptimeNanoseconds)
                self.vistazo = .now() + .nanoseconds(max(300_000_000, tardo * 2))
                guard cual == self.frases, let d = try? r.get(), !d.texto.isEmpty else { return }
                self.decir(self.hecho + (self.hecho.isEmpty ? "" : " ") + d.texto)
            }
        }
    }

    private func decir(_ t: String) {
        guard !cancelado else { return }
        let a = self.a
        Task { @MainActor in a.texto(t) }
    }

    func acabar() {
        cola.async { [self] in
            cortador.acabar().forEach(oir)
            // Tras lo que quede en su cola, lo final.
            TinyAsr.compartido.cola.async { [self] in
                cola.async { [self] in
                    guard !cancelado else { return }
                    cancelado = true
                    let (a, t) = (self.a, hecho)
                    Task { @MainActor in a.final(t) }
                }
            }
        }
    }

    func cancelar() { cola.async { self.cancelado = true } }
}

// MARK: - Apple

/// Lo que va entendiendo cada idioma, juntado.
final class DosVersiones: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var fijas: [[PalabraOida]]
    private var alAire: [[PalabraOida]]
    /// Lo ya decidido, para que una reunion larga no se vuelva a mirar entera.
    private var decidido = ""

    init(_ cuantos: Int) {
        fijas = Array(repeating: [], count: cuantos)
        alAire = fijas
    }

    func poner(_ k: Int, _ p: [PalabraOida], fijo: Bool) {
        cerrojo.withLock {
            if fijo { fijas[k] += p; alAire[k] = [] } else { alAire[k] = p }
            // Lo que los dos dan por bueno desde hace rato, decidido.
            let corte = fijas.map { $0.last?.hastaMs ?? 0 }.min() ?? 0
            let empieza = fijas.compactMap { $0.first?.desdeMs }.min() ?? 0
            guard corte - empieza > 60_000 else { return }
            decidido = Self.unir(decidido, Self.mezclar(fijas.map { $0.filter { $0.hastaMs <= corte } }))
            fijas = fijas.map { $0.filter { $0.hastaMs > corte } }
        }
    }

    var texto: String {
        cerrojo.withLock { Self.unir(decidido, Self.mezclar(zip(fijas, alAire).map { $0 + $1 })) }
    }

    private static func mezclar(_ v: [[PalabraOida]]) -> String {
        textoDePalabras(palabras: v.count > 1 ? vozDosIdiomas(a: v[0], b: v[1]) : v.first ?? [])
    }

    private static func unir(_ a: String, _ b: String) -> String { a.isEmpty ? b : b.isEmpty ? a : a + " " + b }
}

#if compiler(>=6.2)
/// El de iOS 26 (`SpeechAnalyzer`), un transcriptor por idioma.
@available(iOS 26.0, *)
final class OidoDeApple26: OidoEnVivo, @unchecked Sendable {
    private let analizador: SpeechAnalyzer
    private let entrada: AsyncStream<AnalyzerInput>.Continuation
    private let formato: AVAudioFormat
    private var conversor: AVAudioConverter?
    private let versiones: DosVersiones
    private let a: AQuienOye
    private var oyentes: [Task<Void, Never>] = []

    /// Con los que iOS tenga; `nil`, si no tiene el primero.
    static func abrir(_ locales: [Locale], _ a: AQuienOye) async throws -> OidoDeApple26? {
        var modulos: [SpeechTranscriber] = []
        for l in locales {
            guard let suyo = await AnalizadorDeVoz.suIdioma(l) else {
                if modulos.isEmpty { return nil }
                continue
            }
            modulos.append(SpeechTranscriber(locale: suyo, transcriptionOptions: [], reportingOptions: [.volatileResults],
                                             attributeOptions: [.audioTimeRange, .transcriptionConfidence]))
        }
        if let bajar = try await AssetInventory.assetInstallationRequest(supporting: modulos) { try await bajar.downloadAndInstall() }
        guard let f = await SpeechAnalyzer.bestAvailableAudioFormat(compatibleWith: modulos) else { return nil }
        let (chorro, entrada) = AsyncStream<AnalyzerInput>.makeStream()
        let o = OidoDeApple26(SpeechAnalyzer(modules: modulos), entrada, f, modulos.count, a)
        o.escuchar(modulos)
        try await o.analizador.start(inputSequence: chorro)
        return o
    }

    private init(_ analizador: SpeechAnalyzer, _ entrada: AsyncStream<AnalyzerInput>.Continuation, _ formato: AVAudioFormat, _ cuantos: Int, _ a: AQuienOye) {
        self.analizador = analizador
        self.entrada = entrada
        self.formato = formato
        self.a = a
        versiones = DosVersiones(cuantos)
    }

    private func escuchar(_ modulos: [SpeechTranscriber]) {
        oyentes = modulos.enumerated().map { k, t in
            Task { [versiones, a] in
                do {
                    for try await r in t.results {
                        versiones.poner(k, AnalizadorDeVoz.palabras(r.text), fijo: r.isFinal)
                        let texto = versiones.texto
                        await a.texto(texto)
                    }
                } catch {}
            }
        }
    }

    func dar(_ b: AVAudioPCMBuffer) {
        guard let x = AAudioDe16k.pasar(b, a: formato, con: &conversor), x.frameLength > 0 else { return }
        entrada.yield(AnalyzerInput(buffer: x))
    }

    func acabar() {
        entrada.finish()
        Task { [analizador, oyentes, versiones, a] in
            try? await analizador.finalizeAndFinishThroughEndOfInput()
            for o in oyentes { await o.value }
            let texto = versiones.texto
            await a.final(texto)
        }
    }

    func cancelar() {
        entrada.finish()
        oyentes.forEach { $0.cancel() }
        Task { [analizador] in await analizador.cancelAndFinishNow() }
    }
}
#endif

/// El reconocedor de antes de iOS 26: un pedido por idioma. Mientras se habla
/// enseña el primero (hasta el final no dice lo seguro que esta) y al acabar
/// los junta. Apple corta cada pedido al minuto: se renueva en una pausa.
final class OidoDeSiempre: OidoEnVivo, @unchecked Sendable {
    private let reconocedores: [SFSpeechRecognizer]
    private let a: AQuienOye
    private let cola = DispatchQueue(label: "pindesk.voz.siempre")
    private let cerrojo = NSLock()
    private var pedidos: [SFSpeechAudioBufferRecognitionRequest] = []
    // En `cola`:
    private var tanda = 0
    private var tareas: [SFSpeechRecognitionTask] = []
    private var hecho = ""
    private var alAire = ""
    private var cambio = Date(), empezo = Date()
    private var finales: [Int: [PalabraOida]] = [:]
    private var acabando = false, fin = false
    private var reloj: DispatchSourceTimer?

    init?(_ locales: [Locale], _ a: AQuienOye) {
        reconocedores = locales.compactMap { TranscriptorVoz.reconocedorLocal(idioma: $0) }
        self.a = a
        guard !reconocedores.isEmpty else { return nil }
        cola.sync { nueva() }
        let t = DispatchSource.makeTimerSource(queue: cola)
        t.schedule(deadline: .now() + 1, repeating: 0.5)
        t.setEventHandler { [weak self] in
            guard let self, !self.acabando, Date().timeIntervalSince(self.empezo) > 50, Date().timeIntervalSince(self.cambio) > 1 else { return }
            self.renovar()
        }
        t.resume()
        reloj = t
    }

    func dar(_ b: AVAudioPCMBuffer) { cerrojo.withLock { pedidos }.forEach { $0.append(b) } }

    private func nueva() {
        tanda += 1
        finales = [:]
        (empezo, cambio) = (Date(), Date())
        let suya = tanda
        let p = reconocedores.map { _ in
            let p = SFSpeechAudioBufferRecognitionRequest()
            p.requiresOnDeviceRecognition = true
            p.shouldReportPartialResults = true
            p.addsPunctuation = true
            p.taskHint = .dictation
            return p
        }
        cerrojo.withLock { pedidos = p }
        tareas = zip(reconocedores, p).enumerated().map { k, rp in
            rp.0.recognitionTask(with: rp.1) { [weak self] r, error in
                guard let self else { return }
                self.cola.async { self.llego(k, suya, r, error) }
            }
        }
    }

    private func llego(_ k: Int, _ suya: Int, _ r: SFSpeechRecognitionResult?, _ error: Error?) {
        guard suya == tanda, !fin else { return }
        if let r, k == 0 {
            let t = r.bestTranscription.formattedString
            if t != alAire { alAire = t; cambio = Date() }
            let (a, todo) = (self.a, unir(hecho, alAire))
            Task { @MainActor in a.texto(todo) }
        }
        guard r?.isFinal == true || error != nil else { return }
        finales[k] = r.map { TranscriptorVoz.palabras($0.bestTranscription) } ?? []
        if acabando {
            if finales.count == reconocedores.count { terminar() }
        } else if k == 0 {
            // Se canso (un silencio largo): sigue con otro.
            renovar()
        }
    }

    private func renovar() {
        let viejos = (cerrojo.withLock { pedidos }, tareas)
        hecho = unir(hecho, alAire)
        alAire = ""
        nueva()
        viejos.0.forEach { $0.endAudio() }
        viejos.1.forEach { $0.cancel() }
    }

    func acabar() {
        cola.async { [self] in
            guard !acabando else { return }
            acabando = true
            reloj?.cancel()
            cerrojo.withLock { pedidos }.forEach { $0.endAudio() }
            if finales.count == reconocedores.count { return terminar() }
            // Si no contesta, lo entendido hasta aqui.
            cola.asyncAfter(deadline: .now() + 2) { [self] in terminar() }
        }
    }

    private func terminar() {
        guard !fin else { return }
        fin = true
        if finales.count > 1, let x = finales[0], let y = finales[1], !(x.isEmpty && y.isEmpty) {
            alAire = textoDePalabras(palabras: vozDosIdiomas(a: x, b: y))
        }
        let (a, t) = (self.a, unir(hecho, alAire))
        Task { @MainActor in a.final(t) }
    }

    func cancelar() {
        cola.async { [self] in
            fin = true
            reloj?.cancel()
            tareas.forEach { $0.cancel() }
        }
    }

    private func unir(_ a: String, _ b: String) -> String { a.isEmpty ? b : b.isEmpty ? a : a + " " + b }
}
