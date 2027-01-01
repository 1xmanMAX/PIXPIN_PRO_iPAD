// **La voz de PinDesk** (el usuario, 1-ene-2027: «Pokka Mini ha funcionado muy
// bien… que sea predeterminado para la voz del asistente… que utilice los
// núcleos de la mejor forma… y que copie la voz»). Pokka Mini, en Rust y en el
// aparato: la app habla y lee con ella en todas partes, tambien lo que la IA va
// escribiendo.
//
// - `VozDeLaApp`: quien habla, Pokka (la de por defecto) o Apple.
// - `HablaDePokka`: bajarla, abrirla, sus voces (las que trae y las copiadas) y
//   con cuantos nucleos va mejor en este aparato.
// - `VozQueHabla`: un `AVSpeechSynthesizer` que habla con ella. Quien ya usaba
//   el de Apple no cambia nada mas; y si aun no esta bajada, habla el de Apple.

import AVFoundation
import PixPinCore
import SwiftUI
import UIKit

enum VozDeLaApp: String, CaseIterable {
    case pokka, apple

    static let clave = "pindesk.voz.habla"

    static var puesta: VozDeLaApp {
        get { VozDeLaApp(rawValue: UserDefaults.standard.string(forKey: clave) ?? "") ?? .pokka }
        set { UserDefaults.standard.set(newValue.rawValue, forKey: clave) }
    }
}

/// Una voz copiada de una grabacion.
struct VozCopiada: Codable, Identifiable, Equatable {
    let id: String
    var nombre: String
}

// MARK: - Bajar ficheros de modelos

/// Cuanto va bajado (con `async`, `URLSession` solo lo cuenta en el `progress`
/// de la tarea).
final class AvanceDeDescarga: NSObject, URLSessionTaskDelegate, @unchecked Sendable {
    private let avisar: @Sendable (Double) -> Void
    private var mira: NSKeyValueObservation?
    init(_ avisar: @escaping @Sendable (Double) -> Void) { self.avisar = avisar }
    func urlSession(_ session: URLSession, didCreateTask task: URLSessionTask) {
        mira = task.progress.observe(\.fractionCompleted) { [avisar] p, _ in avisar(p.fractionCompleted) }
    }
}

enum BajarModelos {
    /// Los baja de uno en uno, cada uno del primer sitio que responda;
    /// `guardar` comprueba lo bajado y lo pone en su sitio.
    static func bajar(_ faltan: [FicheroDeVoz], en raiz: URL, avance: @escaping @Sendable (Double) -> Void,
                      guardar: @escaping @Sendable (String, String) throws -> Void) async throws {
        let total = Double(faltan.reduce(0) { $0 + $1.bytes })
        var hecho = 0.0
        for f in faltan {
            var ultimo: Error = URLError(.badServerResponse)
            var bien = false
            for sitio in f.sitios {
                guard let url = URL(string: sitio) else { continue }
                do {
                    let antes = hecho
                    let d = AvanceDeDescarga { parte in avance(min(0.99, (antes + parte * Double(f.bytes)) / total)) }
                    let (bajado, r) = try await URLSession.shared.download(from: url, delegate: d)
                    defer { try? FileManager.default.removeItem(at: bajado) }
                    guard (r as? HTTPURLResponse)?.statusCode == 200 else { throw URLError(.badServerResponse) }
                    let (ruta, nombre) = (bajado.path, f.nombre)
                    try await Task.detached(priority: .userInitiated) { try guardar(ruta, nombre) }.value
                    bien = true
                    break
                } catch {
                    if Task.isCancelled { throw CancellationError() }
                    ultimo = error
                }
            }
            guard bien else { throw ultimo }
            hecho += Double(f.bytes)
        }
        // Se vuelven a bajar cuando haga falta: fuera de las copias de iCloud.
        var raiz = raiz
        var v = URLResourceValues()
        v.isExcludedFromBackup = true
        try? raiz.setResourceValues(v)
    }

    static func ocupa(_ raiz: URL) -> Int64 {
        let f = FileManager.default.enumerator(at: raiz, includingPropertiesForKeys: [.fileSizeKey])
        return (f?.compactMap { ($0 as? URL).flatMap { try? $0.resourceValues(forKeys: [.fileSizeKey]).fileSize } } ?? [])
            .reduce(0) { $0 + Int64($1) }
    }

    static func explicar(_ e: Error) -> String {
        (e as? URLError)?.code == .notConnectedToInternet ? "sin conexión." : e.localizedDescription
    }

    // MARK: Ofrecerlos

    private static let claveRespuesta = "pindesk.voces.bajar"
    @MainActor private static var preguntando = false

    /// **La primera vez que hacen falta** los dos motores de voz, se pregunta
    /// (con lo que pesan) y se bajan juntos; mientras, los de Apple.
    @MainActor
    static func ofrecer() {
        let d = UserDefaults.standard
        let deCaptura = d.string(forKey: "PixPinSeccion") != nil || d.string(forKey: "PixPinAbrir") != nil || d.string(forKey: "PixPinCharla") != nil
        guard !preguntando, !Lengua.enPruebas, !deCaptura else { return }
        let oir = MotorDeVoz.puesto == .tinyasr ? TinyAsr.faltan(IdiomasDeVoz.ahora) ?? [] : []
        let hablar = VozDeLaApp.puesta == .pokka ? HablaDePokka.faltan : []
        guard !(oir + hablar).isEmpty else { return }
        switch d.object(forKey: claveRespuesta) as? Bool {
        case false?: return
        case true?: return bajarLasDos()
        case nil: break
        }
        guard UIApplication.shared.applicationState == .active else { return }
        preguntando = true
        let mb = ByteCountFormatter.string(fromByteCount: Int64((oir + hablar).reduce(0) { $0 + $1.bytes }), countStyle: .file)
        CuadrosIPad.confirmar("Para entenderte y hablarte mejor, sin internet y sin mandar tu voz a nadie, PinDesk baja una sola vez sus voces: \(mb). Mejor con wifi. Mientras tanto se usan las del \(esteAparato).",
                              titulo: "Las voces de PinDesk", si: "Bajar") { si in
            preguntando = false
            d.set(si, forKey: claveRespuesta)
            if si { bajarLasDos() }
        }
    }

    @MainActor
    private static func bajarLasDos() {
        Task {
            if MotorDeVoz.puesto == .tinyasr { try? await TinyAsr.compartido.asegurar(IdiomasDeVoz.ahora) }
            if VozDeLaApp.puesta == .pokka { try? await HablaDePokka.compartida.asegurar() }
        }
    }
}

// MARK: - El modelo

/// **Pokka Mini**: bajarlo, abrirlo y soltarlo. Habla de una en una, en su cola.
final class HablaDePokka: ObservableObject, @unchecked Sendable {
    static let compartida = HablaDePokka()

    /// De 0 a 1 mientras baja; `nil`, sin bajar nada.
    @MainActor @Published private(set) var bajando: Double?
    @MainActor @Published private(set) var fallo: String?
    /// Cambia al bajar, borrar o copiar una voz.
    @MainActor @Published private(set) var vuelta = 0
    @MainActor @Published private(set) var copiadas: [VozCopiada] = HablaDePokka.leerCopiadas()
    @MainActor private var descarga: Task<Void, Error>?

    private let cola = DispatchQueue(label: "pindesk.pokka", qos: .userInitiated)
    private var abierta: HablaPokka?
    private var ocio: DispatchWorkItem?

    static let idiomas: Set<String> = Set(pokkaVoces().map(\.idioma))

    static var raiz: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("pokka", isDirectory: true)
    }

    static var carpeta: String { raiz.appendingPathComponent(pokkaRevision(), isDirectory: true).path }
    static var faltan: [FicheroDeVoz] { pokkaFaltan(carpeta: carpeta) }
    static var lista: Bool { VozDeLaApp.puesta == .pokka && faltan.isEmpty }

    private init() {
        NotificationCenter.default.addObserver(forName: UIApplication.didReceiveMemoryWarningNotification, object: nil, queue: nil) { [weak self] _ in
            guard let self else { return }
            self.cola.async { self.abierta = nil }
        }
    }

    @MainActor
    func asegurar() async throws {
        if let d = descarga { return try await d.value }
        let faltan = Self.faltan
        guard !faltan.isEmpty else { return }
        fallo = nil
        bajando = 0
        let carpeta = Self.carpeta
        let d = Task {
            try await BajarModelos.bajar(faltan, en: Self.raiz, avance: { p in Task { @MainActor in HablaDePokka.compartida.avanza(p) } }) {
                try pokkaGuardar(ruta: $0, carpeta: carpeta, nombre: $1)
            }
        }
        descarga = d
        defer { descarga = nil; bajando = nil; vuelta += 1 }
        do { try await d.value } catch {
            if !(error is CancellationError) { fallo = "No se pudo bajar: \(BajarModelos.explicar(error))" }
            throw error
        }
        afinar()
    }

    @MainActor private func avanza(_ p: Double) { if bajando != nil { bajando = p } }
    @MainActor func cancelar() { descarga?.cancel() }

    @MainActor
    func borrar() {
        cancelar()
        cola.async {
            self.abierta = nil
            try? FileManager.default.removeItem(at: Self.raiz)
            Task { @MainActor in self.vuelta += 1 }
        }
    }

    // MARK: Los nucleos

    private static let claveNucleos = "pindesk.pokka.nucleos", claveVeces = "pindesk.pokka.veces"
    /// Con cuantos nucleos va mejor en este aparato (0: sin probar).
    static var nucleos: Int { UserDefaults.standard.integer(forKey: claveNucleos) }
    /// Cuantas veces mas deprisa que el habla.
    static var veces: Double { UserDefaults.standard.double(forKey: claveVeces) }

    /// **Prueba con 1, 2, 3… nucleos** y se queda con lo mas rapido: un iPhone
    /// tiene dos grandes y cuatro pequenos.
    func afinar() {
        cola.async {
            guard let h = try? self.abrir(), let a = try? h.afinar(idioma: IdiomasDeVoz.primero) else { return }
            UserDefaults.standard.set(Int(a.nucleos), forKey: Self.claveNucleos)
            UserDefaults.standard.set(a.veces, forKey: Self.claveVeces)
            Task { @MainActor in self.vuelta += 1 }
        }
    }

    // MARK: Las voces

    static let claveVoz = "pindesk.pokka.voz"
    /// «mujer», «hombre» o el `id` de una copiada.
    static var voz: String {
        get { UserDefaults.standard.string(forKey: claveVoz) ?? "mujer" }
        set { UserDefaults.standard.set(newValue, forKey: claveVoz) }
    }

    private static var deCopias: URL {
        FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("voces-copiadas", isDirectory: true)
    }

    private static func huella(_ id: String) -> URL { deCopias.appendingPathComponent(id + ".voz") }

    private static func leerCopiadas() -> [VozCopiada] {
        (try? JSONDecoder().decode([VozCopiada].self, from: Data(contentsOf: deCopias.appendingPathComponent("voces.json")))) ?? []
    }

    @MainActor
    private func guardar(_ v: [VozCopiada]) {
        try? FileManager.default.createDirectory(at: Self.deCopias, withIntermediateDirectories: true)
        try? JSONEncoder().encode(v).write(to: Self.deCopias.appendingPathComponent("voces.json"), options: .atomic)
        copiadas = v
        vuelta += 1
    }

    /// **Copia la voz** de una grabacion y la deja puesta.
    @MainActor
    func copiar(_ audio: URL, nombre: String) async throws {
        let id = UUID().uuidString
        let datos: Data = try await withCheckedThrowingContinuation { c in
            cola.async { c.resume(with: Result { try self.abrir().copiar(pcm: Self.a24k(audio)) }) }
        }
        try FileManager.default.createDirectory(at: Self.deCopias, withIntermediateDirectories: true)
        try datos.write(to: Self.huella(id), options: .atomic)
        guardar(copiadas + [VozCopiada(id: id, nombre: nombre)])
        Self.voz = id
    }

    @MainActor
    func quitar(_ v: VozCopiada) {
        try? FileManager.default.removeItem(at: Self.huella(v.id))
        if Self.voz == v.id { Self.voz = "mujer" }
        guardar(copiadas.filter { $0.id != v.id })
    }

    /// Un audio a 24 kHz, un canal, coma flotante (hasta un minuto).
    private static func a24k(_ url: URL) throws -> Data {
        let f = try AVAudioFile(forReading: url)
        let n = AVAudioFrameCount(min(Double(f.length), f.processingFormat.sampleRate * 60))
        guard n > 0, let b = AVAudioPCMBuffer(pcmFormat: f.processingFormat, frameCapacity: n) else { return Data() }
        try f.read(into: b, frameCount: n)
        var c: AVAudioConverter?
        guard let r = AAudioDe16k.pasar(b, a: formato, con: &c), let p = r.floatChannelData else { return Data() }
        return Data(bytes: p[0], count: Int(r.frameLength) * MemoryLayout<Float>.size)
    }

    static let formato = AVAudioFormat(commonFormat: .pcmFormatFloat32, sampleRate: 24_000, channels: 1, interleaved: false)!

    /// La que toca para un idioma: su nombre y, si es copiada, su huella.
    private static func laVoz(_ idioma: String) -> (String, Data?) {
        let v = voz
        if v != "mujer", v != "hombre", let d = try? Data(contentsOf: huella(v)) { return ("", d) }
        let suyas = pokkaVoces().filter { $0.idioma == idioma }
        return ((suyas.first { $0.mujer == (v != "hombre") } ?? suyas.first)?.id ?? "es", nil)
    }

    /// Como se llama la de ahora.
    static func nombre() -> String {
        let v = voz
        return v == "hombre" ? "Hombre" : leerCopiadas().first { $0.id == v }?.nombre ?? "Mujer"
    }

    // MARK: Hablar (en su cola)

    /// El modelo abierto; se suelta a los dos minutos sin uso.
    private func abrir() throws -> HablaPokka {
        ocio?.cancel()
        let w = DispatchWorkItem { [weak self] in self?.abierta = nil }
        ocio = w
        cola.asyncAfter(deadline: .now() + 120, execute: w)
        if let a = abierta { return a }
        let a = try HablaPokka.abrir(carpeta: Self.carpeta, nucleos: UInt32(Self.nucleos))
        abierta = a
        return a
    }

    /// Lo abre ya, para que la primera palabra no espere. `caliente`: y dice
    /// algo sin que suene (la primera vez siempre tarda mas).
    func precargar(caliente: Bool = false) {
        guard Self.lista else { return }
        cola.async {
            let nueva = self.abierta == nil
            guard let h = try? self.abrir(), caliente, nueva else { return }
            let idioma = Self.idiomas.contains(IdiomasDeVoz.primero) ? IdiomasDeVoz.primero : "es"
            let (voz, copiada) = Self.laVoz(idioma)
            try? h.decir(texto: "Sí.", idioma: idioma, voz: voz, copiada: copiada, oyente: Oyente { _, _ in true })
        }
    }

    /// Dice `texto`: el audio y sus palabras, segun salen, por `dar` (en la cola;
    /// `false` lo corta). `alAcabar`, si fue bien.
    func decir(_ texto: String, idioma: String, dar: @escaping @Sendable (Data, [PalabraHablada]) -> Bool,
               alAcabar: @escaping @Sendable (Bool) -> Void) {
        cola.async {
            do {
                let (voz, copiada) = Self.laVoz(idioma)
                try self.abrir().decir(texto: texto, idioma: idioma, voz: voz, copiada: copiada, oyente: Oyente(dar))
                alAcabar(true)
            } catch {
                NSLog("PinDesk: Pokka no pudo hablar: %@", "\(error)")
                alAcabar(false)
            }
        }
    }

    private final class Oyente: OyenteDeHabla, @unchecked Sendable {
        let dar: @Sendable (Data, [PalabraHablada]) -> Bool
        init(_ dar: @escaping @Sendable (Data, [PalabraHablada]) -> Bool) { self.dar = dar }
        func trozo(pcm: Data, palabras: [PalabraHablada]) -> Bool { dar(pcm, palabras) }
    }
}

// MARK: - El altavoz

/// **El audio que va saliendo, sonando ya**: cada trozo detras del anterior, con
/// su velocidad y la palabra que suena. En el hilo principal.
final class SalidaDeVoz: @unchecked Sendable {
    private let motor = AVAudioEngine()
    private let nodo = AVAudioPlayerNode()
    private let ritmo = AVAudioUnitTimePitch()
    private var montado = false
    private var vuelta = 0
    /// Las muestras ya tocadas y desde cuando suena el trozo de ahora.
    private var tocadas = 0
    private var desde: Date?
    /// Lo que falta por sonar: cuantas muestras y que trozo es.
    private var cola: [(n: Int, id: Int)] = []
    private var siguiente = 0
    private(set) var pausada = false
    /// Sin nada que sonar tras haber sonado.
    var alVaciarse: (() -> Void)?

    var vacia: Bool { cola.isEmpty }

    /// La muestra que suena ahora.
    var posicion: Int {
        guard let ahora = cola.first?.n, let d = desde, !pausada else { return tocadas }
        return tocadas + min(ahora, Int(Date().timeIntervalSince(d) * 24_000 * Double(ritmo.rate)))
    }

    private func montar() {
        guard !montado else { return }
        montado = true
        motor.attach(nodo)
        motor.attach(ritmo)
        motor.connect(nodo, to: ritmo, format: HablaDePokka.formato)
        motor.connect(ritmo, to: motor.mainMixerNode, format: HablaDePokka.formato)
    }

    func poner(velocidad: Float, volumen: Float) {
        ritmo.rate = velocidad
        nodo.volume = volumen
    }

    func meter(_ pcm: Data) {
        let n = pcm.count / MemoryLayout<Float>.size
        guard n > 0, let b = AVAudioPCMBuffer(pcmFormat: HablaDePokka.formato, frameCapacity: AVAudioFrameCount(n)) else { return }
        b.frameLength = AVAudioFrameCount(n)
        pcm.withUnsafeBytes { b.floatChannelData![0].update(from: $0.bindMemory(to: Float.self).baseAddress!, count: n) }
        montar()
        if !motor.isRunning {
            // Leer no es avisar: suena aunque el aparato este en silencio. Con
            // una conversacion en marcha la sesion ya es la suya.
            let s = AVAudioSession.sharedInstance()
            if s.category != .playback, s.category != .playAndRecord { try? s.setCategory(.playback, mode: .spokenAudio, options: .duckOthers) }
            try? s.setActive(true)
            do { try motor.start() } catch { NSLog("PinDesk: la voz no suena: %@", "\(error)") }
        }
        let mia = vuelta
        if cola.isEmpty { desde = Date() }
        let id = siguiente
        siguiente += 1
        cola.append((n, id))
        guard motor.isRunning else {
            // Sin salida de audio no se espera para siempre.
            DispatchQueue.main.asyncAfter(deadline: .now() + Double(n) / 24_000) { self.tocado(mia, id) }
            return
        }
        nodo.scheduleBuffer(b, completionCallbackType: .dataPlayedBack) { [weak self] _ in
            DispatchQueue.main.async { self?.tocado(mia, id) }
        }
        if !pausada, !nodo.isPlaying { nodo.play() }
    }

    /// Si el sistema corto el audio (otra app, otros cascos), que la voz no se
    /// quede esperando: se vuelve a encender y se sigue por lo que viene.
    func vigilar() {
        guard let (n, id) = cola.first, let d = desde, !pausada,
              Date().timeIntervalSince(d) > Double(n) / 24_000 / Double(max(0.25, ritmo.rate)) + 1.2 else { return }
        if !motor.isRunning { try? motor.start() }
        if motor.isRunning, !nodo.isPlaying { nodo.play() }
        tocado(vuelta, id)
    }

    /// El trozo `id` ya sono (y los de antes). Uno que `vigilar` ya dio por
    /// sonado no cuenta otra vez si su aviso llega tarde.
    private func tocado(_ v: Int, _ id: Int) {
        guard v == vuelta, let k = cola.firstIndex(where: { $0.id == id }) else { return }
        tocadas += cola[...k].reduce(0) { $0 + $1.n }
        cola.removeSubrange(...k)
        desde = cola.isEmpty ? nil : Date()
        if cola.isEmpty { alVaciarse?() }
    }

    func pausar() {
        let p = posicion
        pausada = true
        // Lo que va del trozo de ahora, contado.
        if let n = cola.first?.n { cola[0].n = max(0, n - (p - tocadas)) }
        tocadas = p
        nodo.pause()
    }

    func seguir() {
        pausada = false
        desde = Date()
        if motor.isRunning { nodo.play() } else if !cola.isEmpty { try? motor.start(); nodo.play() }
    }

    func callar() {
        vuelta += 1
        cola = []
        desde = nil
        tocadas = 0
        pausada = false
        if montado {
            nodo.stop()
            motor.stop()
        }
    }
}

/// **Un `AVSpeechSynthesizer` con la voz de PinDesk.** Mismos avisos a su
/// delegado (empieza, cada palabra, acaba, se calla). Lo que se le da mientras
/// habla va detras, sin hueco: se prepara mientras suena lo anterior.
final class VozQueHabla: AVSpeechSynthesizer, @unchecked Sendable {
    private struct Dicho {
        let frase: AVSpeechUtterance
        /// Donde empieza y acaba en lo que suena.
        var desde = -1
        var hasta = -1
        var palabras: [PalabraHablada] = []
        var empezado = false
        var preparado = false
    }

    private let salida = SalidaDeVoz()
    private var dichos: [Dicho] = []
    private var metidas = 0
    private var turno = 0
    /// El turno, para el hilo que prepara el audio.
    private let vivo = TurnoVivo()
    private var reloj: Timer?

    override init() {
        super.init()
        salida.alVaciarse = { [weak self] in self?.mirar() }
    }

    /// El idioma que sabe Pokka para esa frase; `nil`, que hable Apple.
    static func idioma(de u: AVSpeechUtterance) -> String? {
        let l = VozAlta.partes(u.voice?.language ?? IdiomasDeVoz.primero).lengua
        return HablaDePokka.idiomas.contains(l) ? l : nil
    }

    override var isSpeaking: Bool { !dichos.isEmpty || super.isSpeaking }
    override var isPaused: Bool { dichos.isEmpty ? super.isPaused : salida.pausada }

    override func speak(_ u: AVSpeechUtterance) {
        guard VozDeLaApp.puesta == .pokka else { return super.speak(u) }
        guard HablaDePokka.faltan.isEmpty else {
            Task { @MainActor in BajarModelos.ofrecer() }
            return super.speak(u)
        }
        guard let idioma = Self.idioma(de: u) ?? (dichos.isEmpty ? nil : "es") else { return super.speak(u) }
        if dichos.isEmpty { salida.poner(velocidad: VozAlta.velocidad(deTasa: u.rate), volumen: u.volume) }
        dichos.append(Dicho(frase: u))
        let (mio, vivo) = (turno, self.vivo)
        HablaDePokka.compartida.decir(u.speechString, idioma: idioma) { [weak self] pcm, palabras in
            guard vivo.es(mio) else { return false }
            DispatchQueue.main.async { self?.llega(u, pcm, palabras, mio) }
            return true
        } alAcabar: { [weak self] bien in
            DispatchQueue.main.async { self?.preparada(u, bien, mio) }
        }
    }

    private func sitio(_ u: AVSpeechUtterance) -> Int? { dichos.firstIndex { $0.frase === u } }

    private func llega(_ u: AVSpeechUtterance, _ pcm: Data, _ palabras: [PalabraHablada], _ t: Int) {
        guard t == turno, let i = sitio(u) else { return }
        if dichos[i].desde < 0 { dichos[i].desde = metidas }
        dichos[i].palabras += palabras
        metidas += pcm.count / MemoryLayout<Float>.size
        salida.meter(pcm)
        if reloj == nil {
            reloj = Timer.scheduledTimer(withTimeInterval: 0.05, repeats: true) { [weak self] _ in self?.mirar() }
        }
        mirar()
    }

    private func preparada(_ u: AVSpeechUtterance, _ bien: Bool, _ t: Int) {
        guard t == turno, let i = sitio(u) else { return }
        if !bien, dichos[i].desde < 0 {
            // No pudo: esta, con Apple.
            dichos.remove(at: i)
            return super.speak(u)
        }
        if dichos[i].desde < 0 { dichos[i].desde = metidas }
        dichos[i].hasta = metidas
        dichos[i].preparado = true
        mirar()
    }

    /// Por donde va: avisa de lo que empieza, de cada palabra y de lo que acaba.
    private func mirar() {
        salida.vigilar()
        let p = salida.posicion
        while let d = dichos.first, d.desde >= 0, p >= d.desde {
            if !d.empezado {
                dichos[0].empezado = true
                delegate?.speechSynthesizer?(self, didStart: d.frase)
                guard dichos.first?.frase === d.frase else { return }
            }
            while let w = dichos[0].palabras.first, d.desde + Int(w.muestra) <= p {
                dichos[0].palabras.removeFirst()
                delegate?.speechSynthesizer?(self, willSpeakRangeOfSpeechString: NSRange(location: Int(w.desde), length: Int(w.largo)), utterance: d.frase)
                guard dichos.first?.frase === d.frase else { return }
            }
            guard d.preparado, p >= d.hasta else { return }
            dichos.removeFirst()
            if dichos.isEmpty { descansar() }
            delegate?.speechSynthesizer?(self, didFinish: d.frase)
        }
    }

    private func descansar() {
        reloj?.invalidate()
        reloj = nil
        metidas = 0
        salida.callar()
    }

    @discardableResult
    override func stopSpeaking(at b: AVSpeechBoundary) -> Bool {
        guard !dichos.isEmpty else { return super.stopSpeaking(at: b) }
        turno += 1
        vivo.poner(turno)
        let quitados = dichos
        dichos = []
        descansar()
        for d in quitados { delegate?.speechSynthesizer?(self, didCancel: d.frase) }
        return true
    }

    @discardableResult
    override func pauseSpeaking(at b: AVSpeechBoundary) -> Bool {
        guard !dichos.isEmpty else { return super.pauseSpeaking(at: b) }
        salida.pausar()
        return true
    }

    @discardableResult
    override func continueSpeaking() -> Bool {
        guard !dichos.isEmpty else { return super.continueSpeaking() }
        salida.seguir()
        return true
    }
}

private final class TurnoVivo: @unchecked Sendable {
    private let cerrojo = NSLock()
    private var t = 0
    func poner(_ n: Int) { cerrojo.withLock { t = n } }
    func es(_ n: Int) -> Bool { cerrojo.withLock { t == n } }
}
