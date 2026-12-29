// **La IA de Apple para el nucleo** (`ia_apple.rs`): con esto el asistente,
// la llamada con IA y las tablas la usan como a Claude, con las mismas
// herramientas, y sin clave: es gratis para quien usa la app.
//
// - El de sus servidores (Private Cloud Compute, iOS 27) si la version tiene
//   el permiso y queda del tope del dia; si no, el del aparato (iOS 26).
// - El nucleo pregunta por vueltas (pide → herramienta → sigue) y Foundation
//   Models hace la suya entera: cuando el modelo pide una herramienta, su
//   sesion se queda esperando (`SesionDeApple`) y la vuelta siguiente, que
//   trae el resultado, la sigue por donde iba.
// - Llama el nucleo desde un hilo suyo, que aqui puede esperar.

import Foundation
import PixPinCore

#if compiler(>=6.2) && canImport(FoundationModels)
import FoundationModels
#endif

final class IaDeAppleIPad: IaDeApple, @unchecked Sendable {
    static let compartida = IaDeAppleIPad()

    private let candado = NSLock()
    /// Las sesiones que esperan el resultado de una herramienta, por turno.
    private var vivas: [UInt64: AnyObject] = [:]

    static func instalar() { instalarIaDeApple(ia: compartida) }

    func puede() -> ApplePuede? {
        if AppleQueContesta.servidor.disponible {
            return ApplePuede(ventana: 32_000, nombre: AppleQueContesta.servidor.nombre)
        }
        if AppleQueContesta.aparato.disponible {
            return ApplePuede(ventana: UInt32(ventanaDelAparato()), nombre: AppleQueContesta.aparato.nombre)
        }
        return nil
    }

    func completar(peticion: PeticionDeApple, trozos: TrozosDeApple) throws -> RespuestaDeApple {
        #if compiler(>=6.2) && canImport(FoundationModels)
        if #available(iOS 26, macOS 26, *) {
            let resultados = peticion.mensajes.reversed().prefix(while: { $0.rol == "tool" })
            candado.lock()
            let antes = vivas[peticion.turno] as? SesionDeApple
            candado.unlock()
            let sesion: SesionDeApple
            if let antes, antes.seguir(con: Array(resultados), herramientas: peticion.herramientas) {
                sesion = antes
            } else {
                antes?.soltar()
                sesion = SesionDeApple(peticion)
                candado.lock()
                vivas[peticion.turno] = sesion
                candado.unlock()
            }
            do {
                return try sesion.escuchar(trozos)
            } catch {
                acabar(turno: peticion.turno)
                throw ErrorNucleo.Asistente(detalle: Self.enPalabras(error))
            }
        }
        #endif
        throw ErrorNucleo.Asistente(detalle: "Aquí no está la IA de Apple.")
    }

    func acabar(turno: UInt64) {
        #if compiler(>=6.2) && canImport(FoundationModels)
        guard #available(iOS 26, macOS 26, *) else { return }
        candado.lock()
        let s = vivas.removeValue(forKey: turno) as? SesionDeApple
        candado.unlock()
        s?.soltar()
        #endif
    }

    /// Lo que paso, para quien lo lee.
    static func enPalabras(_ error: Error) -> String {
        #if compiler(>=6.4) && canImport(FoundationModels)
        if #available(iOS 27, macOS 27, *) {
            if let e = error as? PrivateCloudComputeLanguageModel.Error {
                switch e {
                case .quotaLimitReached:
                    return "Por hoy se acabó lo gratis de la IA de Apple" + (ServidorDeApple.vuelve.map { ". Vuelve \($0)." } ?? ".")
                case .networkFailure: return "No hay conexión con la IA de Apple."
                default: return "La IA de Apple no contesta ahora. Inténtalo en un rato."
                }
            }
            if let e = error as? LanguageModelError {
                switch e {
                case .contextSizeExceeded: return "Es demasiado para la IA de Apple de una vez. Empieza un chat nuevo o pídelo por partes."
                case .guardrailViolation, .refusal: return "La IA de Apple prefiere no contestar a eso."
                case .unsupportedLanguageOrLocale: return "La IA de Apple aún no habla este idioma."
                case .rateLimited: return "La IA de Apple pide un respiro. Inténtalo en un momento."
                default: break
                }
            }
        }
        #endif
        #if compiler(>=6.2) && canImport(FoundationModels)
        if #available(iOS 26, macOS 26, *), let e = error as? LanguageModelSession.GenerationError {
            switch e {
            case .exceededContextWindowSize: return "Es demasiado para la IA de este \(esteAparato) de una vez. Empieza un chat nuevo o pídelo por partes."
            case .guardrailViolation, .refusal: return "La IA de Apple prefiere no contestar a eso."
            case .unsupportedLanguageOrLocale: return "La IA de Apple aún no habla este idioma."
            default: break
            }
        }
        #endif
        return ModeloAsistente.texto(de: error)
    }
}

/// Las fichas que le caben al del aparato.
func ventanaDelAparato() -> Int {
    #if compiler(>=6.3) && canImport(FoundationModels)
    if #available(iOS 26.4, macOS 26.4, *) { return SystemLanguageModel.default.contextSize }
    #endif
    return 4_096
}

/// **Lo hablado, en un solo pedido**: la sesion empieza de cero y lo de antes
/// va delante. Si no cabe en `letras`, se quita lo mas viejo; lo ultimo que se
/// pidio va siempre entero.
func pedidoParaApple(_ mensajes: [MensajeDeApple], letras: Int) -> String {
    var nombres: [String: String] = [:]
    var lineas: [String] = []
    var pedido = ""
    let hablados = mensajes.filter { $0.rol != "system" }
    for (i, m) in hablados.enumerated() {
        switch m.rol {
        case "user":
            if i == hablados.count - 1 { pedido = m.texto } else { lineas.append("Usuario: " + m.texto) }
        case "tool":
            let que = m.idLlamada.flatMap { nombres[$0] } ?? "herramienta"
            lineas.append("Resultado de \(que): " + m.texto)
        default:
            if !m.texto.isEmpty { lineas.append("Tú: " + m.texto) }
            for l in m.llamadas { nombres[l.id] = l.nombre }
        }
    }
    if pedido.isEmpty { pedido = lineas.isEmpty ? "Empieza tú." : "Sigue con lo último que se pidió, con esos resultados." }
    var caben = letras - pedido.count
    var van: [String] = []
    for l in lineas.reversed() {
        caben -= l.count + 1
        guard caben > 0 else { break }
        van.insert(l, at: 0)
    }
    return van.isEmpty ? pedido : "Conversación hasta ahora:\n" + van.joined(separator: "\n") + "\n\nAhora: " + pedido
}

#if compiler(>=6.2) && canImport(FoundationModels)
/// Una conversacion con el modelo, que se queda esperando en cada herramienta.
@available(iOS 26, macOS 26, *)
final class SesionDeApple: @unchecked Sendable {
    private enum Suceso {
        /// La respuesta entera hasta ahi.
        case texto(String)
        case llamada(LlamadaDeApple)
        case fin
        case fallo(Error)
    }

    private let cola = NSCondition()
    private var sucesos: [Suceso] = []
    private var esperando: [String: CheckedContinuation<String, Error>] = [:]
    private var suelta = false
    /// Si ya dijo o hizo algo: entonces no se puede empezar otra vez.
    private var empezo = false
    private var visto = ""
    private let nombres: Set<String>
    private var tarea: Task<Void, Never>?

    init(_ p: PeticionDeApple) {
        nombres = Set(p.herramientas.map(\.nombre))
        tarea = Task.detached(priority: .userInitiated) { [weak self] in
            guard let self else { return }
            do {
                try await self.hablar(p)
                self.meter(.fin)
            } catch {
                self.meter(.fallo(error))
            }
        }
    }

    // MARK: El modelo

    private func hablar(_ p: PeticionDeApple) async throws {
        let instrucciones = p.mensajes.filter { $0.rol == "system" }.map(\.texto).joined(separator: "\n\n")
        let foto = p.mensajes.last { $0.rol == "user" }?.foto.flatMap(Self.enDisco)
        defer { foto.map { try? FileManager.default.removeItem(at: $0) } }
        var delServidor: Error?
        #if compiler(>=6.4)
        if #available(iOS 27, macOS 27, *), AppleQueContesta.servidor.disponible {
            do {
                try await conMenos(p, instrucciones, ventana: 32_000) { pedido, tools in
                    let s = LanguageModelSession(model: PrivateCloudComputeLanguageModel(), tools: tools, instructions: instrucciones)
                    let prompt = Prompt {
                        pedido
                        if let foto { Attachment(imageURL: foto) }
                    }
                    for try await parte in s.streamResponse(to: prompt) { self.meter(.texto(parte.content)) }
                }
                return
            } catch {
                // Sin tope o sin red, el del aparato, si aun no se dijo nada.
                guard !yaEmpezo, !Task.isCancelled, AppleQueContesta.aparato.disponible else { throw error }
                delServidor = error
            }
        }
        #endif
        do {
            try await conMenos(p, instrucciones, ventana: ventanaDelAparato()) { pedido, tools in
                let s = LanguageModelSession(tools: tools, instructions: instrucciones)
                for try await parte in s.streamResponse(to: pedido) { self.meter(.texto(parte.content)) }
            }
        } catch {
            throw yaEmpezo ? error : delServidor ?? error
        }
    }

    /// Pregunta con lo que cabe; si aun no cupo (cada idioma gasta distinto),
    /// otra vez con menos de lo de antes.
    private func conMenos(_ p: PeticionDeApple, _ instrucciones: String, ventana: Int,
                          _ pregunta: (String, [any Tool]) async throws -> Void) async throws {
        let tools = herramientas(p.herramientas)
        let gastan = instrucciones.count + p.herramientas.reduce(0) { $0 + $1.descripcion.count + $1.parametros.count }
        // Unas tres letras por ficha en español, y sitio para la respuesta.
        var letras = max(600, (ventana - min(1_000, ventana / 4)) * 3 - gastan)
        for vez in 0 ..< 3 {
            do {
                return try await pregunta(pedidoParaApple(p.mensajes, letras: letras), tools)
            } catch {
                guard vez < 2, !yaEmpezo, Self.noCupo(error) else { throw error }
                letras /= 3
            }
        }
    }

    private static func noCupo(_ error: Error) -> Bool {
        #if compiler(>=6.4)
        if #available(iOS 27, macOS 27, *), let e = error as? LanguageModelError, case .contextSizeExceeded = e { return true }
        #endif
        if let e = error as? LanguageModelSession.GenerationError, case .exceededContextWindowSize = e { return true }
        return false
    }

    private static func enDisco(_ f: FotoIa) -> URL? {
        let u = FileManager.default.temporaryDirectory
            .appendingPathComponent("ia-\(UUID().uuidString).\(f.mime == "image/png" ? "png" : "jpg")")
        return (try? f.bytes.write(to: u)) == nil ? nil : u
    }

    private func herramientas(_ v: [HerramientaDeApple]) -> [any Tool] {
        v.compactMap { h in
            guard let d = h.parametros.data(using: .utf8),
                  let j = (try? JSONSerialization.jsonObject(with: d)) as? [String: Any],
                  let schema = try? GenerationSchema(root: MotorApple.esquema(j, nombre: h.nombre), dependencies: [])
            else { return nil }
            return HerramientaDelNucleo(name: h.nombre, description: h.descripcion, parameters: schema, sesion: self)
        }
    }

    // MARK: Las herramientas

    /// El modelo pide una: se lo cuenta al nucleo y espera su resultado.
    fileprivate func pedir(_ nombre: String, _ argumentos: String) async throws -> String {
        let id = "apple-" + UUID().uuidString.prefix(8).lowercased()
        return try await withCheckedThrowingContinuation { c in
            cola.lock()
            guard !suelta else {
                cola.unlock()
                return c.resume(throwing: CancellationError())
            }
            esperando[id] = c
            cola.unlock()
            meter(.llamada(LlamadaDeApple(id: id, nombre: nombre, argumentos: argumentos)))
        }
    }

    /// Los resultados que pidio esta sesion. `false`: no son suyos (o las
    /// herramientas ya son otras) y hay que empezar una nueva.
    func seguir(con resultados: [MensajeDeApple], herramientas: [HerramientaDeApple]) -> Bool {
        cola.lock()
        guard !suelta, !resultados.isEmpty, Set(herramientas.map(\.nombre)) == nombres,
              resultados.allSatisfy({ $0.idLlamada.map { esperando[$0] != nil } ?? false })
        else {
            cola.unlock()
            return false
        }
        let listos = resultados.compactMap { m in m.idLlamada.flatMap { esperando.removeValue(forKey: $0) }.map { ($0, m.texto) } }
        cola.unlock()
        for (c, texto) in listos { c.resume(returning: texto) }
        return true
    }

    /// Ya nadie la quiere.
    func soltar() {
        cola.lock()
        suelta = true
        let quedan = Array(esperando.values)
        esperando = [:]
        cola.unlock()
        tarea?.cancel()
        for c in quedan { c.resume(throwing: CancellationError()) }
    }

    // MARK: El hilo del nucleo

    private var yaEmpezo: Bool {
        cola.lock()
        defer { cola.unlock() }
        return empezo
    }

    private func meter(_ s: Suceso) {
        cola.lock()
        switch s {
        case let .texto(t): if !t.isEmpty { empezo = true }
        case .llamada: empezo = true
        default: break
        }
        sucesos.append(s)
        cola.signal()
        cola.unlock()
    }

    private func sacar() -> Suceso? {
        cola.lock()
        defer { cola.unlock() }
        if sucesos.isEmpty { _ = cola.wait(until: Date().addingTimeInterval(0.2)) }
        return sucesos.isEmpty ? nil : sucesos.removeFirst()
    }

    /// Lo que va diciendo, hasta que acaba o pide una herramienta. Espera.
    func escuchar(_ trozos: TrozosDeApple) throws -> RespuestaDeApple {
        var dicho = ""
        var limite = Date().addingTimeInterval(90)
        while true {
            guard trozos.sigue() else {
                soltar()
                return RespuestaDeApple(texto: dicho, llamadas: [])
            }
            guard let s = sacar() else {
                if Date() > limite { throw ErrorNucleo.Asistente(detalle: "La IA de Apple tarda demasiado. Inténtalo otra vez.") }
                continue
            }
            limite = Date().addingTimeInterval(90)
            switch s {
            case let .texto(entero):
                // Tras una herramienta empieza otra respuesta.
                let nuevo = entero.hasPrefix(visto) ? String(entero.dropFirst(visto.count)) : entero
                visto = entero
                guard !nuevo.isEmpty else { continue }
                dicho += nuevo
                _ = trozos.texto(nuevo: nuevo)
            case let .llamada(l):
                return RespuestaDeApple(texto: dicho, llamadas: [l])
            case .fin:
                return RespuestaDeApple(texto: dicho, llamadas: [])
            case let .fallo(e):
                throw e
            }
        }
    }
}

/// Una herramienta del nucleo para Foundation Models.
@available(iOS 26, macOS 26, *)
private struct HerramientaDelNucleo: Tool {
    typealias Arguments = GeneratedContent
    typealias Output = String

    let name: String
    let description: String
    let parameters: GenerationSchema
    let sesion: SesionDeApple

    func call(arguments: GeneratedContent) async throws -> String {
        try await sesion.pedir(name, arguments.jsonString)
    }
}
#endif
