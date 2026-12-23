// **Los botones de fuera de la app**: los de la isla y la pantalla de
// bloqueo (pausar y terminar lo que se graba) y el circulo de una tarea en
// los widgets. Los compilan la app y la extension de los widgets; al ser
// `LiveActivityIntent`, el sistema los hace en el proceso de la APP (la
// despierta en segundo plano si hace falta), que es quien tiene el nucleo:
// por eso valen tambien sin App Group. La extension solo los nombra
// (`PINDESK_APP` esta puesto solo en la app).

import AppIntents
import Foundation
#if PINDESK_APP
import PixPinKit
#endif

struct PausarLaGrabacion: LiveActivityIntent {
    static let title: LocalizedStringResource = "Pausar o seguir la grabación"
    static let isDiscoverable = false

    init() {}

    @MainActor
    func perform() async throws -> some IntentResult {
        #if PINDESK_APP
        ActividadesEnVivo.pausar()
        #endif
        return .result()
    }
}

struct TerminarLaGrabacion: LiveActivityIntent {
    static let title: LocalizedStringResource = "Terminar la grabación"
    static let isDiscoverable = false

    init() {}

    @MainActor
    func perform() async throws -> some IntentResult {
        #if PINDESK_APP
        await ActividadesEnVivo.terminar()
        #endif
        return .result()
    }
}

struct CompletarDesdeElWidget: LiveActivityIntent {
    static let title: LocalizedStringResource = "Completar la tarea"
    static let isDiscoverable = false

    @Parameter(title: "Tarea")
    var tarea: String

    init() {}

    init(_ tarea: String) { self.tarea = tarea }

    @MainActor
    func perform() async throws -> some IntentResult {
        #if PINDESK_APP
        try await AccionesApp.compartidas.completarTarea(id: tarea)
        #endif
        return .result()
    }
}
