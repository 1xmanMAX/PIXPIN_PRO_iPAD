// El motor **sin la nube** del Mac y del iPad: **Foundation Models** (el
// modelo de Apple en el aparato, gratis y sin red), solo en macOS 26 /
// iPadOS 26 con Apple Intelligence. Contesta cuando no hay clave de Claude
// ni de DeepSeek (`ModeloAsistente.comprobarMotor`); con la clave, la nube,
// como Windows.
//
// La CI compila con Xcode 16.4 (SDK de iOS 18), donde el framework no
// existe: todo lo suyo va dentro de `#if compiler(>=6.2) &&
// canImport(FoundationModels)` y `@available(iOS 26, macOS 26, *)`, y fuera
// solo quedan dos funciones que dicen «no esta» (`motorAppleDisponible`,
// `preguntarAApple`).
//
// Las herramientas son las de siempre, sin copiar nada a Swift: el JSON
// Schema de `iaCatalogoPara` (el nucleo de Rust, `pixpin_ia::puente`) se
// traduce a `DynamicGenerationSchema`, y cuando el modelo llama una, el
// nombre y los argumentos (`GeneratedContent.jsonString`) van a `iaLlamar`,
// que valida con las mismas reglas que Windows y devuelve los elementos del
// lienzo. Una llamada al puente por herramienta (§4bis.1).

import Foundation
import PixPinCore

#if compiler(>=6.2) && canImport(FoundationModels)
import FoundationModels

@available(iOS 26, macOS 26, *)
enum MotorApple {
    static var disponible: Bool {
        if case .available = SystemLanguageModel.default.availability { return true }
        return false
    }

    static func preguntar(_ pedido: String, historial: [MensajeIa]) async throws -> RespuestaIa {
        let recolector = Recolector()
        let herramientas = herramientasPara(pedido, recolector: recolector)
        let sesion = LanguageModelSession(tools: herramientas, instructions: iaInstrucciones())
        let respuesta = try await sesion.respond(to: textoConHistorial(pedido, historial: historial))
        return RespuestaIa(texto: respuesta.content,
                           herramientas: recolector.usadas(),
                           lienzo: recolector.lienzo(),
                           pensamiento: "", segundosPensando: nil,
                           motor: "Apple Intelligence", hoja: "", citas: [])
    }

    /// Las herramientas que vienen a cuento, ya como `Tool` de Apple. Una
    /// que no se pueda traducir se salta (el modelo no la vera).
    static func herramientasPara(_ pedido: String, recolector: Recolector) -> [any Tool] {
        guard let datos = iaCatalogoPara(pedido: pedido, conImagen: false).data(using: .utf8),
              let lista = (try? JSONSerialization.jsonObject(with: datos)) as? [[String: Any]]
        else { return [] }
        var salida: [any Tool] = []
        for t in lista {
            guard let f = t["function"] as? [String: Any], let nombre = f["name"] as? String else { continue }
            let descripcion = f["description"] as? String ?? nombre
            let parametros = f["parameters"] as? [String: Any] ?? ["type": "object"]
            let raiz = esquema(parametros, nombre: nombre)
            guard let schema = try? GenerationSchema(root: raiz, dependencies: []) else { continue }
            salida.append(HerramientaPixPin(name: nombre, description: descripcion,
                                            parameters: schema, recolector: recolector))
        }
        return salida
    }

    /// Un JSON Schema (el subconjunto que usa el catalogo) como
    /// `DynamicGenerationSchema`.
    static func esquema(_ j: [String: Any], nombre: String) -> DynamicGenerationSchema {
        let descripcion = j["description"] as? String
        if let opciones = j["enum"] as? [String], !opciones.isEmpty {
            return DynamicGenerationSchema(name: nombre, description: descripcion, anyOf: opciones)
        }
        var tipo = j["type"] as? String
        if tipo == nil, let varios = j["type"] as? [String] {
            tipo = varios.first { $0 != "null" }
        }
        switch tipo {
        case "string":
            return DynamicGenerationSchema(type: String.self)
        case "integer":
            return DynamicGenerationSchema(type: Int.self)
        case "number":
            return DynamicGenerationSchema(type: Double.self)
        case "boolean":
            return DynamicGenerationSchema(type: Bool.self)
        case "array":
            let items = j["items"] as? [String: Any] ?? ["type": "string"]
            return DynamicGenerationSchema(arrayOf: esquema(items, nombre: nombre + "_elemento"))
        default:
            let props = j["properties"] as? [String: Any] ?? [:]
            let requeridos = Set(j["required"] as? [String] ?? [])
            let propiedades = props.keys.sorted().map { clave -> DynamicGenerationSchema.Property in
                let sub = props[clave] as? [String: Any] ?? [:]
                return DynamicGenerationSchema.Property(
                    name: clave,
                    description: sub["description"] as? String,
                    schema: esquema(sub, nombre: nombre + "_" + clave),
                    isOptional: !requeridos.contains(clave)
                )
            }
            return DynamicGenerationSchema(name: nombre, description: descripcion, properties: propiedades)
        }
    }
}

/// Una herramienta de PixPin para Foundation Models: los argumentos llegan
/// como `GeneratedContent` y se pasan tal cual (su JSON) al puente.
@available(iOS 26, macOS 26, *)
struct HerramientaPixPin: Tool {
    typealias Arguments = GeneratedContent
    typealias Output = String

    let name: String
    let description: String
    let parameters: GenerationSchema
    let recolector: Recolector

    func call(arguments: GeneratedContent) async throws -> String {
        let r = iaLlamar(nombre: name, argumentos: arguments.jsonString,
                         origenX: 0, origenY: recolector.siguienteY(), semilla: recolector.semilla())
        return recolector.apuntar(nombre: name, respuesta: r)
    }
}
#endif

/// Junta lo que hacen las herramientas en un turno (de varios hilos: el
/// modelo puede llamar dos a la vez).
final class Recolector: @unchecked Sendable {
    private let candado = NSLock()
    private var elementos: [Any] = []
    private var hechas: [HerramientaUsada] = []
    private var abajo: Double = 0
    private var cuenta: UInt64 = 0

    func semilla() -> UInt64 {
        candado.lock(); defer { candado.unlock() }
        cuenta += 1
        return cuenta &* 7919
    }

    /// Cada dibujo, debajo del anterior, para que no se pisen.
    func siguienteY() -> Double {
        candado.lock(); defer { candado.unlock() }
        return elementos.isEmpty ? 0 : abajo + 40
    }

    /// Apunta la respuesta de `iaLlamar` y devuelve lo que se le dice al
    /// modelo.
    func apuntar(nombre: String, respuesta: String) -> String {
        let obj = respuesta.data(using: .utf8)
            .flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any] ?? [:]
        candado.lock(); defer { candado.unlock() }
        guard obj["ok"] as? Bool == true else {
            let motivo = obj["para_el_modelo"] as? String ?? "ERROR: la herramienta no contesto"
            hechas.append(HerramientaUsada(nombre: nombre, ok: false, resumen: motivo))
            return motivo
        }
        let nuevos = obj["elementos"] as? [[String: Any]] ?? []
        for e in nuevos {
            let y = (e["y"] as? Double ?? 0) + (e["height"] as? Double ?? 0)
            abajo = max(abajo, y)
        }
        elementos.append(contentsOf: nuevos as [Any])
        let resumen = nuevos.isEmpty
            ? "\(nombre): esta herramienta aún no se puede hacer con Apple Intelligence"
            : "dibujadas \(nuevos.count) figuras"
        hechas.append(HerramientaUsada(nombre: nombre, ok: !nuevos.isEmpty, resumen: resumen))
        return resumen
    }

    func usadas() -> [HerramientaUsada] {
        candado.lock(); defer { candado.unlock() }
        return hechas
    }

    /// Lo dibujado como un `.excalidraw` entero, o `nil`.
    func lienzo() -> String? {
        candado.lock(); defer { candado.unlock() }
        guard !elementos.isEmpty,
              let datos = try? JSONSerialization.data(withJSONObject: elementos),
              let texto = String(data: datos, encoding: .utf8)
        else { return nil }
        return iaLienzoDe(elementos: texto)
    }
}

/// Lo dicho antes, en pocas lineas, delante del pedido (cada turno de
/// Foundation Models es una sesion nueva con las herramientas que vienen a
/// cuento, y su ventana es pequena).
func textoConHistorial(_ pedido: String, historial: [MensajeIa]) -> String {
    let previos = historial.suffix(6).map { m -> String in
        let t = m.texto.count > 600 ? String(m.texto.prefix(600)) + "…" : m.texto
        return (m.delUsuario ? "Usuario: " : "Asistente: ") + t
    }
    guard !previos.isEmpty else { return pedido }
    return "Conversación hasta ahora:\n" + previos.joined(separator: "\n") + "\n\nPedido nuevo: " + pedido
}

/// Si Foundation Models esta disponible en este Mac ahora mismo.
func motorAppleDisponible() -> Bool {
    #if compiler(>=6.2) && canImport(FoundationModels)
    if #available(iOS 26, macOS 26, *) { return MotorApple.disponible }
    #endif
    return false
}

/// Un turno con Foundation Models; `nil` si no existe en este sistema.
func preguntarAApple(_ pedido: String, historial: [MensajeIa]) async throws -> RespuestaIa? {
    #if compiler(>=6.2) && canImport(FoundationModels)
    if #available(iOS 26, macOS 26, *) { return try await MotorApple.preguntar(pedido, historial: historial) }
    #endif
    return nil
}

// MARK: Hablar con un documento

/// **Quien de Apple contesta**: el modelo del aparato (sin red ni limite,
/// lee poco de una vez) o el grande de sus servidores (Private Cloud
/// Compute: gratis, no guarda nada, con un tope al dia por persona).
enum AppleQueContesta: String, Sendable {
    case servidor, aparato

    var nombre: String {
        switch self {
        case .servidor: "Apple (nube privada)"
        case .aparato: "Apple (en este \(esteAparato))"
        }
    }

    /// Las letras del documento que caben con la pregunta y la respuesta:
    /// 32.000 y 4.096 fichas, a unas tres letras cada una en español.
    var letras: Int {
        switch self {
        case .servidor: 66_000
        case .aparato: 6_000
        }
    }

    /// Si esta version lleva el permiso de Apple para su nube privada
    /// (`com.apple.developer.private-cloud-compute`: solo la de la tienda,
    /// cuando lo den).
    static var conNube: Bool {
        (Bundle.main.object(forInfoDictionaryKey: "PinDeskNubeDeApple") as? String)?.uppercased() == "YES"
    }

    /// Si contesta ahora mismo.
    var disponible: Bool {
        switch self {
        case .aparato: return motorAppleDisponible()
        case .servidor:
            guard Self.conNube else { return false }
            #if compiler(>=6.4) && canImport(FoundationModels)
            if #available(iOS 27, macOS 27, *) { return ServidorDeApple.disponible }
            #endif
            return false
        }
    }
}

#if compiler(>=6.4) && canImport(FoundationModels)
@available(iOS 27, macOS 27, *)
enum ServidorDeApple {
    static var disponible: Bool {
        let m = PrivateCloudComputeLanguageModel()
        // Gastado el tope del dia, contesta el del aparato.
        return m.isAvailable && !m.quotaUsage.isLimitReached
    }

    /// Si por hoy se acabo lo gratis.
    static var gastado: Bool {
        let m = PrivateCloudComputeLanguageModel()
        return m.isAvailable && m.quotaUsage.isLimitReached
    }

    /// Cuando vuelve lo gratis: «hoy a las 18:00», «mañana a las 9:00».
    static var vuelve: String? {
        PrivateCloudComputeLanguageModel().quotaUsage.resetDate.map {
            $0.formatted(.relative(presentation: .named)) + " (" + $0.formatted(date: .omitted, time: .shortened) + ")"
        }
    }

    /// Lo que ofrece Apple para tener mas (iCloud+), si ofrece algo.
    static func ampliar() -> (() -> Void)? {
        PrivateCloudComputeLanguageModel().quotaUsage.limitIncreaseSuggestion.map { s in { s.show() } }
    }

    static func hablar(_ instrucciones: String, _ pedido: String,
                       alTexto: @escaping @Sendable (String) -> Void) async throws -> String {
        let sesion = LanguageModelSession(model: PrivateCloudComputeLanguageModel(), instructions: instrucciones)
        var ultimo = ""
        for try await parte in sesion.streamResponse(to: pedido) {
            ultimo = parte.content
            alTexto(ultimo)
        }
        return ultimo
    }
}
#endif

/// Como esta la IA de Apple, para Ajustes.
struct EstadoDeLaIaDeApple {
    var texto: String
    var ampliar: (() -> Void)?

    /// Si este aparato tiene alguna.
    static var hay: Bool { AppleQueContesta.servidor.disponible || AppleQueContesta.aparato.disponible }

    static func ahora() -> EstadoDeLaIaDeApple {
        #if compiler(>=6.4) && canImport(FoundationModels)
        if #available(iOS 27, macOS 27, *), AppleQueContesta.conNube, ServidorDeApple.gastado {
            return EstadoDeLaIaDeApple(texto: "Por hoy se acabó la nube gratis" + (ServidorDeApple.vuelve.map { "; vuelve \($0)" } ?? "")
                + ". Mientras, contesta la de este \(esteAparato).", ampliar: ServidorDeApple.ampliar())
        }
        #endif
        if AppleQueContesta.servidor.disponible {
            return EstadoDeLaIaDeApple(texto: "Gratis y sin clave. La nube privada de Apple, que no guarda nada; con un tope al día.")
        }
        return EstadoDeLaIaDeApple(texto: "Gratis y sin clave. En este \(esteAparato), también sin internet; para cosas sencillas.")
    }
}

/// Un turno sin herramientas: `alTexto` recibe la respuesta entera hasta ahi
/// cada vez que crece. Se corta cancelando la tarea.
func hablarConApple(_ quien: AppleQueContesta, instrucciones: String, pedido: String,
                    alTexto: @escaping @Sendable (String) -> Void) async throws -> String {
    #if compiler(>=6.4) && canImport(FoundationModels)
    if quien == .servidor, #available(iOS 27, macOS 27, *) {
        return try await ServidorDeApple.hablar(instrucciones, pedido, alTexto: alTexto)
    }
    #endif
    #if compiler(>=6.2) && canImport(FoundationModels)
    if #available(iOS 26, macOS 26, *) {
        let sesion = LanguageModelSession(instructions: instrucciones)
        var ultimo = ""
        for try await parte in sesion.streamResponse(to: pedido) {
            ultimo = parte.content
            alTexto(ultimo)
        }
        return ultimo
    }
    #endif
    throw ErrorNucleo.Asistente(detalle: "Aquí no está la IA de Apple.")
}
