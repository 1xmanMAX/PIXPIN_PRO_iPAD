// **La ventana de lo que flota** sobre la app (los avisos, la barra del
// agente, los widgets, las tareas fijadas): se queda los toques que caen en
// sus tarjetas y deja pasar los demas a la app de debajo.
//
// Mirar que vista devuelve `hitTest` no basta: desde iOS 26 SwiftUI contesta
// con la vista raiz tambien cuando se toca un boton suyo, y la ✕ de las
// tarjetas no hacia nada. Por eso cada tarjeta dice donde esta
// (`seQuedaLosToques`).

import SwiftUI
import UIKit

final class VentanaQueDejaPasar: UIWindow {
    let zonas = ZonasTocables()

    /// Pone lo que se ve, con el fondo transparente.
    func poner(_ vista: some View) {
        backgroundColor = .clear
        let raiz = UIHostingController(rootView: vista.environment(\.zonasTocables, zonas))
        raiz.view.backgroundColor = .clear
        rootViewController = raiz
        // Nace con el tema de la app, no con el del aparato: con la app de
        // noche en un iPhone de dia, salia blanca.
        overrideUserInterfaceStyle = Tema.guardado().estilo
    }

    override func hitTest(_ point: CGPoint, with event: UIEvent?) -> UIView? {
        let tocado = super.hitTest(point, with: event)
        guard tocado === rootViewController?.view else { return tocado }
        return zonas.contienen(point) ? tocado : nil
    }
}

/// Donde estan ahora las tarjetas de una ventana.
@MainActor
final class ZonasTocables {
    private var marcos: [UUID: CGRect] = [:]

    func poner(_ id: UUID, _ marco: CGRect) { marcos[id] = marco }
    func quitar(_ id: UUID) { marcos[id] = nil }
    func contienen(_ punto: CGPoint) -> Bool { marcos.values.contains { $0.contains(punto) } }
}

private struct ClaveDeZonas: EnvironmentKey {
    static let defaultValue: ZonasTocables? = nil
}

extension EnvironmentValues {
    var zonasTocables: ZonasTocables? {
        get { self[ClaveDeZonas.self] }
        set { self[ClaveDeZonas.self] = newValue }
    }
}

extension View {
    /// Los toques de esta tarjeta son suyos y no de la app de debajo.
    func seQuedaLosToques() -> some View { modifier(SeQuedaLosToques()) }
}

private struct SeQuedaLosToques: ViewModifier {
    @Environment(\.zonasTocables) private var zonas
    @State private var id = UUID()
    @State private var marco: CGRect?

    func body(content: Content) -> some View {
        content
            .onGeometryChange(for: CGRect.self) { $0.frame(in: .global) } action: { nuevo in
                marco = nuevo
                zonas?.poner(id, nuevo)
            }
            // La ventana se esconde y vuelve sin que la tarjeta se mueva.
            .onAppear { if let marco { zonas?.poner(id, marco) } }
            .onDisappear { zonas?.quitar(id) }
    }
}
