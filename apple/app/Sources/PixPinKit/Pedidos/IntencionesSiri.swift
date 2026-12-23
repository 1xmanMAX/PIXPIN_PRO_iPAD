// **Lo que se le pide y se le pregunta a Siri** (con las de siempre de
// `IntencionesIPad.swift`), sin abrir la app salvo para ver un archivo:
//
// - «Recordarme»: una tarea con hora que avisa como siempre o **como una
//   llamada**;
// - «Apuntar en el timeline»: lo que esta pasando;
// - «Qué hice»: los momentos de un dia; «Qué tengo»: su agenda;
// - «Abrir archivo»: uno de los chats, por su nombre o lo que pone dentro.
//
// Las frases las pone la app (`AtajosDeLaApp`).

import AppIntents
import Foundation
import PixPinCore

/// Un dia dicho de palabra.
public enum DiaDicho: String, AppEnum {
    case hoy, ayer, anteayer, manana

    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Día"
    public static let caseDisplayRepresentations: [DiaDicho: DisplayRepresentation] = [
        .hoy: "hoy", .ayer: "ayer", .anteayer: "anteayer", .manana: "mañana",
    ]

    var dicho: String { self == .manana ? "mañana" : rawValue }

    func fecha(_ ahora: Date = Date()) -> Date {
        let dias = switch self {
        case .hoy: 0
        case .ayer: -1
        case .anteayer: -2
        case .manana: 1
        }
        return Calendar.current.date(byAdding: .day, value: dias, to: ahora) ?? ahora
    }
}

/// Como avisa un recordatorio.
public enum FormaDeAviso: String, AppEnum {
    case aviso, llamada

    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Forma de avisar"
    public static let caseDisplayRepresentations: [FormaDeAviso: DisplayRepresentation] = [
        .aviso: "aviso", .llamada: "llamada",
    ]
}

public struct Recordarme: AppIntent {
    public static let title: LocalizedStringResource = "Recordarme"
    public static let description = IntentDescription(
        "Apunta un recordatorio sin abrir PinDesk. A su hora avisa como siempre o suena como una llamada.")

    @Parameter(title: "Qué", requestValueDialog: "¿Qué te recuerdo?")
    public var texto: String

    @Parameter(title: "Cuándo")
    public var cuando: Date?

    @Parameter(title: "Cómo", default: .aviso)
    public var forma: FormaDeAviso

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Recordarme \(\.$texto) el \(\.$cuando) con \(\.$forma)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ProvidesDialog {
        // «llamar a Ana mañana a las 5» ya trae la hora.
        let desfase = desfaseLocalMs()
        let dicha = marcasDeTarea(texto: tareaEntendida(texto: texto, desfaseMs: desfase), desfaseMs: desfase).horaMs
        guard let hora = cuando ?? dicha.map(fechaDeLocales) else {
            throw $cuando.needsValueError("¿Cuándo te aviso?")
        }
        guard hora > Date() else { throw $cuando.needsValueError("Esa hora ya pasó. ¿Cuándo te aviso?") }
        _ = try await AccionesApp.compartidas.apuntar(texto, cuando: cuando, comoLlamada: forma == .llamada)
        let dia = hora.formatted(date: .abbreviated, time: .shortened)
        let frase = forma == .llamada ? "Te llamaré el \(dia)." : "Te avisaré el \(dia)."
        return .result(dialog: "\(frase)")
    }
}

public struct ApuntarEnElTimeline: AppIntent {
    public static let title: LocalizedStringResource = "Apuntar en el timeline"
    public static let description = IntentDescription(
        "Apunta un momento en el timeline de PinDesk, sin abrirlo (su primera frase es el título).")

    @Parameter(title: "Qué pasó", requestValueDialog: "¿Qué está pasando?")
    public var texto: String

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Apuntar \(\.$texto) en el timeline")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ProvidesDialog {
        try await AccionesApp.compartidas.apuntarMomento(texto)
        return .result(dialog: "Apuntado en el timeline.")
    }
}

public struct QueHice: AppIntent {
    public static let title: LocalizedStringResource = "Qué hice"
    public static let description = IntentDescription("Dice lo apuntado en el timeline un día.")

    @Parameter(title: "Día", default: .ayer)
    public var dia: DiaDicho

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Qué hice \(\.$dia)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ReturnsValue<[String]> & ProvidesDialog {
        let momentos = try await AccionesApp.compartidas.momentos(del: dia.fecha())
        let frase = FrasesDeSiri.hice(momentos, dia: dia.dicho)
        return .result(value: momentos.map { "\($0.hora) \($0.titulo)" }, dialog: "\(frase)")
    }
}

public struct QueTengo: AppIntent {
    public static let title: LocalizedStringResource = "Qué tengo"
    public static let description = IntentDescription("Dice las tareas, los recordatorios, las llamadas y las clases de un día.")

    @Parameter(title: "Día", default: .hoy)
    public var dia: DiaDicho

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Qué tengo \(\.$dia)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult & ReturnsValue<[String]> & ProvidesDialog {
        let acciones = AccionesApp.compartidas
        let cosas = try await acciones.agenda(del: dia.fecha())
        // Hoy, tambien lo pendiente que no tiene hora.
        var sinHora: [String] = []
        if dia == .hoy {
            sinHora = try await acciones.tareasPendientes().filter { $0.cuando == nil }.map(\.texto)
        }
        let frase = FrasesDeSiri.agenda(cosas, sinHora: sinHora, dia: dia.dicho)
        return .result(value: cosas.map(\.titulo) + sinHora, dialog: "\(frase)")
    }
}

/// Un archivo de un chat, para decirselo a Siri o elegirlo en Atajos.
public struct ArchivoEntidad: AppEntity, Sendable {
    public static let typeDisplayRepresentation: TypeDisplayRepresentation = "Archivo"
    public static let defaultQuery = ConsultaArchivos()

    public var id: String
    public var nombre: String
    public var chat: String
    var ruta: String?

    init(_ a: AccionesApp.ArchivoSuelto) {
        id = a.id
        nombre = a.nombre
        chat = a.chat
        ruta = a.ruta
    }

    public var displayRepresentation: DisplayRepresentation {
        DisplayRepresentation(title: "\(nombre)", subtitle: "\(chat)")
    }
}

public struct ConsultaArchivos: EntityStringQuery, Sendable {
    public init() {}

    public func entities(for identifiers: [String]) async throws -> [ArchivoEntidad] {
        var hay: [ArchivoEntidad] = []
        for id in identifiers {
            if let a = try await AccionesApp.compartidas.archivo(id) { hay.append(ArchivoEntidad(a)) }
        }
        return hay
    }

    public func entities(matching string: String) async throws -> [ArchivoEntidad] {
        try await AccionesApp.compartidas.archivos(string).map(ArchivoEntidad.init)
    }

    public func suggestedEntities() async throws -> [ArchivoEntidad] {
        try await AccionesApp.compartidas.archivos("").map(ArchivoEntidad.init)
    }
}

public struct AbrirArchivo: AppIntent {
    public static let title: LocalizedStringResource = "Abrir archivo"
    public static let description = IntentDescription(
        "Busca un archivo de tus chats por su nombre o por lo que pone dentro y lo abre en PinDesk.")
    public static let openAppWhenRun: Bool = true

    @Parameter(title: "Archivo", requestValueDialog: "¿Qué archivo busco?")
    public var archivo: ArchivoEntidad

    public init() {}

    public static var parameterSummary: some ParameterSummary {
        Summary("Abrir \(\.$archivo)")
    }

    @MainActor
    public func perform() async throws -> some IntentResult {
        guard let ruta = archivo.ruta else { throw AccionesApp.Fallo.sinArchivo }
        HacerPedidos.compartidos.hacer(Pedido("abrir", ["que": .objeto(["tipo": .texto("fichero"), "ruta": .texto(ruta)])]))
        return .result()
    }
}
