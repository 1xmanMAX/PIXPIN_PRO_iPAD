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

struct AlternarLaMusica: LiveActivityIntent {
    static let title: LocalizedStringResource = "Pausar o seguir la música"
    static let isDiscoverable = false

    init() {}

    @MainActor
    func perform() async throws -> some IntentResult {
        #if PINDESK_APP
        ActividadesEnVivo.alternarLaMusica()
        #endif
        return .result()
    }
}

/// Pasar la lista de avisos en la isla o en la pantalla de bloqueo.
struct PasarLosAvisos: LiveActivityIntent {
    static let title: LocalizedStringResource = "Ver más avisos"
    static let isDiscoverable = false

    @Parameter(title: "Páginas")
    var cuantas: Int

    init() {}

    init(_ cuantas: Int) { self.cuantas = cuantas }

    @MainActor
    func perform() async throws -> some IntentResult {
        #if PINDESK_APP
        await ActividadesEnVivo.pasarAvisos(cuantas)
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

/// **Hecho o no hecho**: una tarea o un recordatorio, desde un widget o
/// desde la pantalla de bloqueo.
struct MarcarDesdeFuera: LiveActivityIntent {
    static let title: LocalizedStringResource = "Marcar como hecho"
    static let isDiscoverable = false

    @Parameter(title: "Recordatorio")
    var cual: String
    @Parameter(title: "Hecho")
    var hecho: Bool

    init() {}

    init(_ cual: String, hecho: Bool) {
        self.cual = cual
        self.hecho = hecho
    }

    @MainActor
    func perform() async throws -> some IntentResult {
        #if PINDESK_APP
        try await AccionesApp.compartidas.marcarDesdeFuera(id: cual, hecho: hecho)
        #endif
        return .result()
    }
}
