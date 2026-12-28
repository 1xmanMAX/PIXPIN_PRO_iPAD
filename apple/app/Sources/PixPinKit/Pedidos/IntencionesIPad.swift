// App Intents del iPad: lo que PixPin ofrece a Siri, Atajos y Spotlight
// (las del Mac, `apple/xcode/App/Intenciones.swift`; «Capturar» abre la hoja
// de capturar del iPad, que iOS no deja capturar otras apps). Viven en
// PixPinKit (no en la app) para usar el mismo almacen y el mismo
// sincronizador que la app:
//
// - «Nueva nota en proyecto», «Buscar en PixPin» y «Sincronizar ahora» van
//   por `AccionesApp` (funcionan sin abrir la app: si aun no hay almacen,
//   `AccionesApp` abre su propio nucleo sobre la carpeta de datos);
// - los pedidos de Windows (tarea, lienzo, grabar, capturar, abrir proyecto,
//   timeline, al lienzo, al movil, preguntar al asistente) arman el mismo
//   pedido que `pixpinmax://` y lo hace `HacerPedidos`, sin preguntar (quien
//   usa Atajos ya esta delante).
//
// **Lo que pone la app** (`Sources/PixPin/PixPinApp.swift`), porque el
// extractor de metadatos de App Intents mira el destino de la app:
//
// - el paquete, para que el sistema vea las intenciones de aqui:
//   `struct PaqueteDeLaApp: AppIntentsPackage { static var includedPackages:
//   [any AppIntentsPackage.Type] { [IntencionesPixPin.self] } }`;
// - las frases de Siri y Spotlight (`AppShortcutsProvider`, una sola por app
//   y en la app): `AtajosDeLaApp`.

import AppIntents
import Foundation
import PixPinCore
import UniformTypeIdentifiers

/// El paquete de intenciones de PixPinKit (lo incluye la app).
public struct IntencionesPixPin: AppIntentsPackage {}

// MARK: - Proyectos

/// Un proyecto (un chat), para elegirlo en Atajos.
public struct ProyectoEntidad: AppEntity, Sendable {
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Proyecto"
    public static let defaultQuery = ConsultaProyectos()

    public var id: String
    public var nombre: String

    public init(id: String, nombre: String) {
        self.id = id
        self.nombre = nombre
    }

    public var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(nombre)")
    }
}

public struct ConsultaProyectos: EntityStringQuery, Sendable {
    public init() {}

    public func entities(for identifiers: [String]) async throws -> [ProyectoEntidad] {
        try await todos().filter { identifiers.contains($0.id) }
    }

    public func entities(matching string: String) async throws -> [ProyectoEntidad] {
        let buscado = string.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !buscado.isEmpty else { return try await todos() }
        return try await todos().filter {
            $0.nombre.range(of: buscado, options: [.caseInsensitive, .diacriticInsensitive]) != nil
        }
    }

    public func suggestedEntities() async throws -> [ProyectoEntidad] {
        try await todos()
    }

    private func todos() async throws -> [ProyectoEntidad] {
        let lista = try await AccionesApp.compartidas.proyectos()
        return lista.map { ProyectoEntidad(id: $0.id, nombre: $0.nombre) }
    }
}

// MARK: - Las de siempre

public struct NuevaNotaEnProyecto: AppIntent {
    public static let title: LocalizedStringResource = "Nueva nota en proyecto"
    public static let description = IntentDescription("Escribe una nota al final de un proyecto de PinDesk.")

    @Parameter(title: "Proyecto")
    public var proyecto: ProyectoEntidad

    @Parameter(title: "Nota", requestValueDialog: "¿Qué escribo?")
    public var texto: String

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Escribir \(\.$texto) en \(\.$proyecto)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ProvidesDialog {
        try await AccionesApp.compartidas.escribirNota(texto, en: proyecto.id)
        let frase = "Nota guardada en «\(proyecto.nombre)»."
        return .result(dialog: "\(frase)")
    }
}

public struct BuscarEnPixPin: AppIntent {
    public static let title: LocalizedStringResource = "Buscar en PinDesk"
    public static let description = IntentDescription("Busca en todos los proyectos, notas, tareas y momentos.")

    @Parameter(title: "Buscar")
    public var consulta: String

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Buscar \(\.$consulta) en PinDesk")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        let encontrados = try await AccionesApp.compartidas.buscar(consulta)
        let lineas = encontrados.map { $0.detalle.isEmpty ? $0.titulo : "\($0.titulo) — \($0.detalle)" }
        let texto = lineas.joined(separator: "\n")
        let frase = lineas.isEmpty
            ? "No encontré nada con «\(consulta)»."
            : "Encontré \(lineas.count) resultados con «\(consulta)»:\n\(texto)"
        return .result(value: texto, dialog: "\(frase)")
    }
}

public struct SincronizarAhora: AppIntent {
    public static let title: LocalizedStringResource = "Sincronizar ahora"
    public static let description = IntentDescription("Sincroniza con los aparatos de tu grupo que estén en la Wi-Fi.")
    /// Sin abrir la app: es la que se pone en la automatizacion «Wi-Fi» de
    /// Atajos, para que se haga sola al llegar a casa.
    public static let openAppWhenRun: Bool = false

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult & ProvidesDialog {
        let con = await SincroDeFondo.alDespertar(tope: 12, pedida: true)
        return .result(dialog: "\(con.map { "Al día con \($0)." } ?? "No encontré ninguno de tus aparatos en esta red.")")
    }
}

// MARK: - Los pedidos de Windows

/// Hace un pedido con la app abierta.
@MainActor
private func hacerPedido(_ accion: String, _ campos: [String: ValorPedido]) {
    HacerPedidos.compartidos.hacer(Pedido(accion, campos))
}

public struct NuevaTarea: AppIntent {
    public static let title: LocalizedStringResource = "Nueva tarea"
    public static let description = IntentDescription(
        "Apunta una tarea sin abrir PinDesk: sin proyecto, en el Inbox; con proyecto, en su última lista. Entiende «mañana a las 5», «urgente» y las #etiquetas.")

    @Parameter(title: "Tarea", requestValueDialog: "¿Qué hay que hacer?")
    public var texto: String

    @Parameter(title: "Avisar el")
    public var cuando: Date?

    @Parameter(title: "Proyecto")
    public var proyecto: ProyectoEntidad?

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Apuntar \(\.$texto) en \(\.$proyecto)") {
            \.$cuando
        }
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ProvidesDialog {
        let donde = try await AccionesApp.compartidas.apuntarTarea(
            texto, cuando: cuando, en: proyecto.map { AccionesApp.Proyecto(id: $0.id, nombre: $0.nombre) })
        let frase = "Apuntado en «\(donde)»."
        return .result(dialog: "\(frase)")
    }
}

/// Una tarea sin hacer, para elegirla en Atajos o decirsela a Siri.
public struct TareaEntidad: AppEntity, Sendable {
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Tarea"
    public static let defaultQuery = ConsultaTareas()

    public var id: String
    public var texto: String
    public var lista: String

    public var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(texto)", subtitle: "\(lista)")
    }
}

public struct ConsultaTareas: EntityStringQuery, Sendable {
    public init() {}

    public func entities(for identifiers: [String]) async throws -> [TareaEntidad] {
        try await todas().filter { identifiers.contains($0.id) }
    }

    public func entities(matching string: String) async throws -> [TareaEntidad] {
        let buscado = string.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !buscado.isEmpty else { return try await todas() }
        return try await todas().filter {
            $0.texto.range(of: buscado, options: [.caseInsensitive, .diacriticInsensitive]) != nil
        }
    }

    public func suggestedEntities() async throws -> [TareaEntidad] {
        Array(try await todas().prefix(40))
    }

    private func todas() async throws -> [TareaEntidad] {
        let lista = try await AccionesApp.compartidas.tareasPendientes()
        return lista.map { TareaEntidad(id: $0.id, texto: $0.texto, lista: $0.lista) }
    }
}

public struct CompletarTarea: AppIntent {
    public static let title: LocalizedStringResource = "Completar tarea"
    public static let description = IntentDescription("Da por hecha una tarea de PinDesk, sin abrirlo.")

    @Parameter(title: "Tarea", requestValueDialog: "¿Cuál has hecho?")
    public var tarea: TareaEntidad

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Dar por hecha \(\.$tarea)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ProvidesDialog {
        let id = tarea.id
        guard let t = try await AccionesApp.compartidas.tareasPendientes().first(where: { $0.id == id }) else {
            throw AccionesApp.Fallo.cambio
        }
        try await AccionesApp.compartidas.completar(t)
        let frase = "Hecho: «\(t.texto)»."
        return .result(dialog: "\(frase)")
    }
}

public struct MisTareas: AppIntent {
    public static let title: LocalizedStringResource = "Mis tareas"
    public static let description = IntentDescription("Dice las tareas pendientes, o solo las que tocan hoy.")

    @Parameter(title: "Solo las de hoy", default: false)
    public var soloHoy: Bool

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult & ReturnsValue<[String]> & ProvidesDialog {
        let tareas = try await AccionesApp.compartidas.tareasPendientes(hoy: soloHoy)
        let frase = Self.frase(tareas, soloHoy: soloHoy)
        return .result(value: tareas.map(\.texto), dialog: "\(frase)")
    }

    /// Lo que se dice en voz alta: cuantas y las cinco primeras.
    static func frase(_ tareas: [AccionesApp.TareaSuelta], soloHoy: Bool) -> String {
        let hoy = soloHoy ? " para hoy" : ""
        guard !tareas.isEmpty else { return "No tienes tareas pendientes\(hoy)." }
        let cuantas = tareas.count == 1 ? "Tienes una tarea\(hoy)" : "Tienes \(tareas.count) tareas\(hoy)"
        let lineas = tareas.prefix(5).map { t in
            t.cuando.map { "\(t.texto), \($0.formatted(date: .abbreviated, time: .shortened))" } ?? t.texto
        }
        let mas = tareas.count > 5 ? "\ny \(tareas.count - 5) más" : ""
        return "\(cuantas):\n\(lineas.joined(separator: "\n"))\(mas)"
    }
}

public struct NuevoProyecto: AppIntent {
    public static let title: LocalizedStringResource = "Nuevo proyecto"
    public static let description = IntentDescription("Crea un proyecto en PinDesk, sin abrirlo.")

    @Parameter(title: "Nombre", requestValueDialog: "¿Cómo se llama el proyecto?")
    public var nombre: String

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Crear el proyecto \(\.$nombre)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ReturnsValue<ProyectoEntidad> & ProvidesDialog {
        let p = try await AccionesApp.compartidas.crearProyecto(nombre)
        let frase = "Proyecto «\(p.nombre)» creado."
        return .result(value: ProyectoEntidad(id: p.id, nombre: p.nombre), dialog: "\(frase)")
    }
}

public struct NuevoLienzo: AppIntent {
    public static let title: LocalizedStringResource = "Nuevo lienzo"
    public static let description = IntentDescription("Crea un lienzo en un proyecto y lo abre.")
    public static let openAppWhenRun: Bool = true

    @Parameter(title: "Nombre")
    public var nombre: String?

    @Parameter(title: "Proyecto")
    public var proyecto: ProyectoEntidad?

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        hacerPedido("lienzo_nuevo", ["nombre": .t(nombre), "proyecto": .t(proyecto?.id)])
        return .result()
    }
}

public struct AbrirProyecto: AppIntent {
    public static let title: LocalizedStringResource = "Abrir proyecto"
    public static let description = IntentDescription("Abre el chat de un proyecto en PinDesk.")
    public static let openAppWhenRun: Bool = true

    @Parameter(title: "Proyecto")
    public var proyecto: ProyectoEntidad

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        hacerPedido("abrir", ["que": .objeto(["tipo": .texto("proyecto"), "proyecto": .texto(proyecto.id)])])
        return .result()
    }
}

/// **Hablar con el asistente por Siri**: contesta con la voz de Siri, sin
/// abrir la app, y sigue la charla hasta que se despidan (`CharlaConSiri`).
public struct PreguntarAlAsistente: AppIntent {
    public static let title: LocalizedStringResource = "Preguntar al asistente"
    public static let description = IntentDescription(
        "Le pide algo al asistente de PinDesk, dice lo que contesta y sigue la conversación.")
    public static let openAppWhenRun: Bool = false

    @Parameter(title: "Pregunta", requestValueDialog: "¿Qué necesitas?")
    public var texto: String

    @Parameter(title: "Seguir conversando", default: true)
    public var seguir: Bool

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Preguntar \(\.$texto) al asistente") {
            \.$seguir
        }
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ReturnsValue<String> & ProvidesDialog {
        var dicho = ""
        do {
            let charla = try await CharlaConSiri.empezar(nucleo: AccionesApp.compartidas.nucleo())
            var frase = texto
            dicho = try await charla.contestar(frase)
            for _ in 1 ..< CharlaConSiri.vueltas where seguir {
                if charla.acabada(tras: frase) { break }
                // Lo dice y se queda escuchando. Callarse o cancelar la acaba.
                guard let otra = try? await $texto.requestValue("\(dicho)") else {
                    await charla.colgar()
                    return .result(value: dicho, dialog: "Hasta luego.")
                }
                frase = otra
                dicho = try await charla.contestar(frase)
            }
            await charla.colgar()
        } catch {
            dicho = ModeloAsistente.texto(de: error)
        }
        return .result(value: dicho, dialog: "\(dicho)")
    }
}

public struct GrabarNotaDeVoz: AppIntent {
    public static let title: LocalizedStringResource = "Grabar nota de voz"
    public static let description = IntentDescription(
        "Abre el chat y graba una nota de voz con el micrófono flotante («Guardar» la deja en el chat).")
    public static let openAppWhenRun: Bool = true

    @Parameter(title: "Proyecto")
    public var proyecto: ProyectoEntidad?

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        hacerPedido("grabar", ["nombre": .texto("Nota de voz"), "proyecto": .t(proyecto?.id)])
        return .result()
    }
}

public struct CapturarConPixPin: AppIntent {
    public static let title: LocalizedStringResource = "Capturar"
    public static let description = IntentDescription(
        "Abre la hoja de capturar de PinDesk: cámara, escáner de documentos, Fotos, pegar o la propia app.")
    public static let openAppWhenRun: Bool = true

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        hacerPedido("capturar", [:])
        return .result()
    }
}

/// Los ficheros de Atajos, copiados a una carpeta temporal de PixPin: lo
/// que llega de otra app puede no tener ruta, o tenerla solo un rato.
@MainActor
private func rutasDe(_ ficheros: [IntentFile], carpeta: String) throws -> [String] {
    let tmp = FileManager.default.temporaryDirectory.appendingPathComponent(carpeta, isDirectory: true)
    try FileManager.default.createDirectory(at: tmp, withIntermediateDirectories: true)
    var rutas: [String] = []
    for (i, f) in ficheros.enumerated() {
        let nombre = f.filename.isEmpty ? "fichero-\(i + 1)" : f.filename
        let url = tmp.appendingPathComponent(String(UUID().uuidString.prefix(8)) + "-" + nombre)
        try f.data.write(to: url)
        rutas.append(url.path)
    }
    return rutas
}

public struct MandarAlLienzo: AppIntent {
    public static let title: LocalizedStringResource = "Mandar al lienzo"
    public static let description = IntentDescription(
        "Apila fotos y texto en una columna libre del lienzo de ese nombre (si no existe, lo crea).")
    public static let openAppWhenRun: Bool = true

    @Parameter(title: "Lienzo")
    public var lienzo: String

    @Parameter(title: "Texto")
    public var texto: String?

    @Parameter(title: "Fotos", supportedContentTypes: [.image])
    public var fotos: [IntentFile]?

    @Parameter(title: "Proyecto")
    public var proyecto: ProyectoEntidad?

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Mandar al lienzo \(\.$lienzo)") {
            \.$texto
            \.$fotos
            \.$proyecto
        }
    }

    @MainActor
    public func perform() async throws -> some IntentResult {
        let rutas = try rutasDe(fotos ?? [], carpeta: "pixpin-al-lienzo")
        var campos: [String: ValorPedido] = ["lienzo": .texto(lienzo), "texto": .texto(texto ?? ""),
                                             "imagenes": .textos(rutas)]
        if let proyecto { campos["proyecto"] = .texto(proyecto.id) }
        hacerPedido("al_lienzo", campos)
        return .result()
    }
}

public struct MandarAlMovil: AppIntent {
    public static let title: LocalizedStringResource = "Mandar al móvil"
    public static let description = IntentDescription(
        "Manda ficheros a tus aparatos del grupo: las imágenes a su lienzo, lo demás a su chat.")
    public static let openAppWhenRun: Bool = true

    @Parameter(title: "Ficheros", supportedContentTypes: [.item])
    public var ficheros: [IntentFile]

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        let rutas = try rutasDe(ficheros, carpeta: "pixpin-al-movil")
        hacerPedido("enviar_al_movil", ["aparato": .texto("todos"),
                                        "imagenes": .textos(rutas.filter(Verbos.esImagen)),
                                        "archivos": .textos(rutas.filter { !Verbos.esImagen($0) })])
        return .result()
    }
}

public struct PinearUltimaCaptura: AppIntent {
    public static let title: LocalizedStringResource = "Pinear la última captura"
    public static let description = IntentDescription("Deja flotando como pin la captura más reciente de la galería.")
    public static let openAppWhenRun: Bool = true

    public init() {}

    @MainActor
    public func perform() async throws -> some IntentResult {
        hacerPedido("pinear_ultima", [:])
        return .result()
    }
}

// MARK: - Frases para Siri y Spotlight

// Las frases (`AppShortcutsProvider`) van en la app, no aqui: solo puede
// haber una por app y el extractor de metadatos la busca en el destino de
// la app. Ver `AtajosDeLaApp` en `Sources/PixPin/PixPinApp.swift`.
