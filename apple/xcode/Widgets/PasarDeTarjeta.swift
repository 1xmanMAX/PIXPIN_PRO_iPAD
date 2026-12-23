// **Pasar de tarjeta sin abrir la app**: lo hace el propio widget y se
// acuerda un rato; luego vuelve solo a lo que toca.

import AppIntents
import Foundation

struct PasarDeTarjeta: AppIntent {
    static let title: LocalizedStringResource = "Pasar de tarjeta"
    static let isDiscoverable = false

    @Parameter(title: "Widget")
    var widget: String
    @Parameter(title: "Tarjeta")
    var a: Int

    init() {}

    init(widget: String, a: Int) {
        self.widget = widget
        self.a = a
    }

    func perform() async throws -> some IntentResult {
        PaginaDeWidget.poner(widget, a)
        return .result()
    }
}

enum PaginaDeWidget {
    /// Lo que dura la elegida.
    static let dura: TimeInterval = 600

    static func poner(_ widget: String, _ a: Int, ahora: Date = Date()) {
        UserDefaults.standard.set([Double(a), ahora.timeIntervalSince1970], forKey: "pagina-\(widget)")
    }

    /// La elegida y hasta cuando vale.
    static func leer(_ widget: String, ahora: Date = Date()) -> (pagina: Int, hasta: Date)? {
        guard let v = UserDefaults.standard.array(forKey: "pagina-\(widget)") as? [Double], v.count == 2 else { return nil }
        let hasta = Date(timeIntervalSince1970: v[1] + dura)
        return hasta > ahora ? (Int(v[0]), hasta) : nil
    }
}
