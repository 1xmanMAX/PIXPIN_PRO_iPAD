// **Volver con la barra de navegacion escondida.** Las pantallas empujadas
// que traen su propia cabecera (Tareas, Galeria, Timeline, Lecciones, el
// chat) esconden la barra del sistema: el «‹» va dentro de su cabecera, a
// la izquierda del titulo, y el contenido gana la fila de arriba.
//
// SwiftUI, al esconder la barra, apaga el gesto de deslizar desde el borde
// izquierdo para volver. Aqui se enciende otra vez: un controlador
// invisible busca el `UINavigationController` de la pila y le da al
// `interactivePopGestureRecognizer` un delegado que lo deja empezar en
// cuanto hay mas de una pantalla en la pila.

import SwiftUI
import UIKit

extension View {
    /// **Una pantalla empujada con su propia `Cabecera`**: sin la barra de
    /// navegacion del sistema (ni su titulo repetido), con el «‹» de volver
    /// en la cabecera (`volverDeLaPila`) y el gesto del borde para volver.
    func conCabeceraEnLaPila(volver: @escaping () -> Void) -> some View {
        toolbar(.hidden, for: .navigationBar)
            .environment(\.volverDeLaPila, volver)
            .gestoDeVolverConBarraEscondida()
    }

    /// Enciende el gesto de deslizar desde el borde izquierdo para volver en
    /// la pila de esta vista, aunque la barra de navegacion este escondida.
    func gestoDeVolverConBarraEscondida() -> some View {
        background {
            ActivadorGestoDeVolver()
                .frame(width: 0, height: 0)
                .allowsHitTesting(false)
                .accessibilityHidden(true)
        }
    }
}

/// El controlador invisible que, al aparecer, enciende el gesto en su pila.
private struct ActivadorGestoDeVolver: UIViewControllerRepresentable {
    func makeUIViewController(context: Context) -> ControladorGestoDeVolver {
        ControladorGestoDeVolver()
    }

    func updateUIViewController(_ controlador: ControladorGestoDeVolver, context: Context) {
        controlador.encender()
    }
}

final class ControladorGestoDeVolver: UIViewController {
    override func viewDidLoad() {
        super.viewDidLoad()
        view.backgroundColor = .clear
        view.isUserInteractionEnabled = false
    }

    override func viewWillAppear(_ animated: Bool) {
        super.viewWillAppear(animated)
        encender()
    }

    override func viewDidAppear(_ animated: Bool) {
        super.viewDidAppear(animated)
        encender()
    }

    /// Pone el delegado al gesto de volver de la pila (si la hay).
    func encender() {
        guard let pila = pila(), let gesto = pila.interactivePopGestureRecognizer else { return }
        if gesto.delegate !== DelegadoGestoDeVolver.compartido {
            gesto.delegate = DelegadoGestoDeVolver.compartido
        }
        gesto.isEnabled = true
    }

    /// El `UINavigationController` de la pila: el de un padre o, si SwiftUI
    /// no lo ha colgado como hijo, el de la cadena de respuesta de la vista.
    private func pila() -> UINavigationController? {
        if let n = navigationController { return n }
        var r: UIResponder? = viewIfLoaded
        while let actual = r {
            if let n = actual as? UINavigationController { return n }
            if let vc = actual as? UIViewController, let n = vc.navigationController { return n }
            r = actual.next
        }
        return nil
    }
}

/// El delegado del gesto de volver: lo deja empezar con mas de una pantalla
/// en la pila y sin otra transicion en marcha; los desplazamientos de las
/// listas esperan a que falle (como con la barra a la vista).
@MainActor
final class DelegadoGestoDeVolver: NSObject, UIGestureRecognizerDelegate {
    static let compartido = DelegadoGestoDeVolver()

    func gestureRecognizerShouldBegin(_ gestureRecognizer: UIGestureRecognizer) -> Bool {
        guard let pila = Self.pila(de: gestureRecognizer) else { return false }
        return pila.viewControllers.count > 1 && pila.transitionCoordinator == nil
    }

    func gestureRecognizer(_ gestureRecognizer: UIGestureRecognizer,
                           shouldBeRequiredToFailBy otherGestureRecognizer: UIGestureRecognizer) -> Bool {
        otherGestureRecognizer is UIPanGestureRecognizer
    }

    private static func pila(de gesto: UIGestureRecognizer) -> UINavigationController? {
        var r: UIResponder? = gesto.view
        while let actual = r {
            if let n = actual as? UINavigationController { return n }
            r = actual.next
        }
        return nil
    }
}
