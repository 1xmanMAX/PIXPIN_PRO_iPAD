// **La llamada con la app cerrada** (el usuario, 23-dic: «es una funcion
// clave»): desde iOS 26, una alarma de verdad del sistema (AlarmKit). Sale a
// pantalla completa con quien llama y suena **en silencio, con un modo de
// concentracion y con el iPhone bloqueado**, que una notificacion no puede.
// No pide cuenta de pago ni permiso especial en la firma: solo que el usuario
// lo deje (`NSAlarmKitUsageDescription`).
//
// - **Contestar** abre la app con la llamada ya contestada; **Colgar** la
//   apaga y no vuelve a sonar al abrir la app.
// - Con la app delante suena la pantalla de llamada de siempre: la alarma se
//   retira un par de segundos antes (`Recordatorios.armar`).
// - Sin permiso, o antes de iOS 26, queda la notificacion con el timbre.
//
// Las alarmas de la app son todas de aqui: lo puesto en el sistema se compara
// con lo que hay que poner por su id, que sale del recordatorio y su hora
// (`idDe`): el mismo, la misma. Una que ya suena no se toca.

import ActivityKit
import AppIntents
import CryptoKit
import Foundation
import SwiftUI
import UIKit
#if canImport(AlarmKit)
import AlarmKit

/// AlarmKit pide un tipo con los datos de la alarma; aqui no hacen falta.
@available(iOS 26.0, *)
struct DatosDeLaAlarma: AlarmMetadata {}
#endif

@MainActor
enum AlarmaDeLlamada {
    enum Permiso { case noHay, sinPreguntar, si, no }

    /// Cuantas se dejan puestas: las mas proximas (el sistema tiene un tope
    /// que no dice). Las demas llevan su notificacion.
    nonisolated static let tope = 20
    /// Cuanto antes se retira si la app esta delante.
    nonisolated static let margen: TimeInterval = 2
    /// El id de la llamada de prueba (Ajustes).
    nonisolated static let idPrueba = "prueba-de-llamada"

    /// El id de la alarma de `clave` a esa hora: siempre el mismo.
    nonisolated static func idDe(clave: String, cuando: Date) -> UUID {
        let h = Array(SHA256.hash(data: Data("\(clave)@\(milisegundos(cuando))".utf8)))
        return UUID(uuid: (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7],
                           h[8], h[9], h[10], h[11], h[12], h[13], h[14], h[15]))
    }

    /// Preguntarselo al sistema puede tardar (la primera vez, mucho): fuera del
    /// hilo principal salvo en Ajustes.
    nonisolated static var permiso: Permiso {
        #if canImport(AlarmKit)
        if #available(iOS 26.0, *) {
            switch AlarmManager.shared.authorizationState {
            case .authorized: return .si
            case .denied: return .no
            default: return .sinPreguntar
            }
        }
        #endif
        return .noHay
    }

    /// Pregunta si aun no se ha preguntado. Devuelve si se puede.
    @discardableResult
    static func pedirPermiso() async -> Bool {
        #if canImport(AlarmKit)
        if #available(iOS 26.0, *), await Task.detached(priority: .userInitiated, operation: { Self.permiso }).value == .sinPreguntar {
            // Las capturas de la CI, sin dialogo que las tape.
            let d = UserDefaults.standard
            guard d.string(forKey: "PixPinSeccion") == nil, d.string(forKey: "PixPinAbrir") == nil else { return false }
            _ = try? await AlarmManager.shared.requestAuthorization()
        }
        #endif
        return await Task.detached(priority: .userInitiated) { Self.permiso }.value == .si
    }

    /// Las que se estan poniendo, una detras de otra.
    private static var enCurso: Task<Void, Never>?

    /// **Deja puestas las de `avisos`** (llamadas con hora) y quita las que ya
    /// no estan. Las que el sistema acepta no llevan notificacion; las que no,
    /// la suya de siempre (`CentroAvisos.poner`).
    static func dejar(_ avisos: [Aviso]) async {
        let antes = enCurso
        let t = Task {
            await antes?.value
            await dejarYa(avisos)
        }
        enCurso = t
        await t.value
    }

    private static func dejarYa(_ todos: [Aviso]) async {
        // La que esta a punto de sonar con la app delante ya se retiro.
        let delante = UIApplication.shared.applicationState == .active
        let avisos = todos.filter { !delante || ($0.cuando ?? .distantPast).timeIntervalSinceNow > margen + 1 }
        #if canImport(AlarmKit)
        if #available(iOS 26.0, *) {
            // Mientras contesta el sistema, su notificacion de siempre.
            for a in avisos { CentroAvisos.compartido.poner(a) }
            // Sin llamadas y sin permiso no hay nada que mirar.
            var permiso = await Task.detached(priority: .userInitiated) { Self.permiso }.value
            if !avisos.isEmpty, permiso == .sinPreguntar, UIApplication.shared.applicationState == .active {
                permiso = await pedirPermiso() ? .si : .no
            }
            guard permiso == .si else { return }
            let puestas = await Task.detached(priority: .userInitiated) { (try? AlarmManager.shared.alarms) ?? [] }.value
            let quiero = Dictionary(avisos.prefix(tope).compactMap { a in
                a.cuando.map { (idDe(clave: a.id, cuando: $0), a) }
            }, uniquingKeysWith: { a, _ in a })
            let prueba = pruebaPuesta
            let sobran = puestas.filter { $0.state == .scheduled && quiero[$0.id] == nil && $0.id != prueba }.map(\.id)
            if !sobran.isEmpty {
                await Task.detached(priority: .userInitiated) { for id in sobran { try? AlarmManager.shared.cancel(id: id) } }.value
            }
            let ya = Set(puestas.map(\.id))
            for (id, a) in quiero {
                var puesta = ya.contains(id)
                if !puesta { puesta = await poner(a, id: id) }
                if puesta { CentroAvisos.compartido.quitar([a.id]) }
            }
            return
        }
        #endif
        for a in avisos { CentroAvisos.compartido.poner(a) }
    }

    #if canImport(AlarmKit)
    @available(iOS 26.0, *)
    private static func poner(_ a: Aviso, id: UUID) async -> Bool {
        guard let cuando = a.cuando, cuando > Date() else { return false }
        await Task.detached(priority: .utility) { _ = TonoLlamada.preparar() }.value
        let nombre = a.texto
        let alerta = AlarmPresentation.Alert(
            title: "\(nombre)",
            stopButton: AlarmButton(text: "Colgar", textColor: .white, systemImageName: "phone.down.fill"),
            secondaryButton: AlarmButton(text: "Contestar", textColor: .white, systemImageName: "phone.fill"),
            secondaryButtonBehavior: .custom)
        let atributos = AlarmAttributes<DatosDeLaAlarma>(
            presentation: AlarmPresentation(alert: alerta, countdown: nil, paused: nil),
            metadata: DatosDeLaAlarma(), tintColor: .green)
        let datos = Self.escrito(a.datos)
        let conf = AlarmManager.AlarmConfiguration<DatosDeLaAlarma>.alarm(
            schedule: .fixed(cuando), attributes: atributos,
            stopIntent: ColgarLaLlamada(alarma: id.uuidString, datos: datos),
            secondaryIntent: ContestarLaLlamada(alarma: id.uuidString, datos: datos),
            sound: .named(TonoLlamada.nombre))
        do {
            _ = try await AlarmManager.shared.schedule(id: id, configuration: conf)
            return true
        } catch {
            NSLog("PinDesk: no se pudo poner la alarma de la llamada: %@", "\(error)")
            return false
        }
    }
    #endif

    /// La retira antes de que suene: la app esta delante y llama ella.
    static func retirar(clave: String, cuando: Date) {
        #if canImport(AlarmKit)
        if #available(iOS 26.0, *) { try? AlarmManager.shared.cancel(id: idDe(clave: clave, cuando: cuando)) }
        #endif
    }

    /// La calla (contestada o colgada).
    static func parar(_ id: String) {
        #if canImport(AlarmKit)
        if #available(iOS 26.0, *), let u = UUID(uuidString: id) { try? AlarmManager.shared.stop(id: u) }
        #endif
    }

    // MARK: Los datos del aviso, en los botones

    nonisolated static func escrito(_ datos: [String: String]) -> String {
        (try? JSONEncoder().encode(datos)).flatMap { String(data: $0, encoding: .utf8) } ?? "{}"
    }

    nonisolated static func leido(_ s: String) -> [String: String] {
        (try? JSONDecoder().decode([String: String].self, from: Data(s.utf8))) ?? [:]
    }

    // MARK: La prueba (Ajustes)

    private static var pruebaPuesta: UUID?

    /// **Una llamada de prueba** dentro de `segundos`: para bloquear el iPhone
    /// y ver que suena. Devuelve si la va a dar una alarma (y no una
    /// notificacion).
    static func probar(dentroDe segundos: TimeInterval = 10) async -> Bool {
        await pedirPermiso()
        let cuando = Date().addingTimeInterval(segundos)
        var a = Aviso(id: idPrueba, categoria: .llamada, titulo: "Llamada entrante", texto: "Llamada de prueba",
                      cuando: cuando,
                      datos: [AvisosRecordatorio.claveChat: Recordatorios.chatHorario, AvisosRecordatorio.claveId: idPrueba,
                              Llamada.claveNombre: "Llamada de prueba"])
        a.sonido = TonoLlamada.nombre
        #if canImport(AlarmKit)
        if #available(iOS 26.0, *), permiso == .si {
            let id = idDe(clave: a.id, cuando: cuando)
            pruebaPuesta = id
            if await poner(a, id: id) { return true }
        }
        #endif
        CentroAvisos.compartido.poner(a)
        return false
    }

    // MARK: Las que se colgaron desde fuera

    private static let claveColgadas = "pindesk.llamadasColgadas"

    /// Colgada en la pantalla de bloqueo: al abrir la app no vuelve a sonar.
    static func apuntarColgada(_ marca: String) {
        var v = UserDefaults.standard.stringArray(forKey: claveColgadas) ?? []
        v.append(marca)
        UserDefaults.standard.set(Array(v.suffix(50)), forKey: claveColgadas)
    }

    static var colgadas: Set<String> { Set(UserDefaults.standard.stringArray(forKey: claveColgadas) ?? []) }
}

/// **Contestar** en la alarma: abre la app con la llamada contestada.
public struct ContestarLaLlamada: LiveActivityIntent {
    public static let title: LocalizedStringResource = "Contestar la llamada"
    public static let isDiscoverable = false
    public static let openAppWhenRun = true

    @Parameter(title: "Alarma")
    public var alarma: String
    @Parameter(title: "Datos")
    public var datos: String

    public init() {}

    init(alarma: String, datos: String) {
        self.alarma = alarma
        self.datos = datos
    }

    @MainActor
    public func perform() async throws -> some IntentResult {
        AlarmaDeLlamada.parar(alarma)
        // Si la app aun esta arrancando, se guarda hasta que haya quien atienda.
        CentroAvisos.compartido.responder(.llamada, .abrir, AlarmaDeLlamada.leido(datos))
        return .result()
    }
}

/// **Colgar** en la alarma: atendida, sin abrir la app.
public struct ColgarLaLlamada: LiveActivityIntent {
    public static let title: LocalizedStringResource = "Colgar la llamada"
    public static let isDiscoverable = false

    @Parameter(title: "Alarma")
    public var alarma: String
    @Parameter(title: "Datos")
    public var datos: String

    public init() {}

    init(alarma: String, datos: String) {
        self.alarma = alarma
        self.datos = datos
    }

    @MainActor
    public func perform() async throws -> some IntentResult {
        AlarmaDeLlamada.parar(alarma)
        Recordatorios.compartido.colgadaFuera(AlarmaDeLlamada.leido(datos))
        return .result()
    }
}
