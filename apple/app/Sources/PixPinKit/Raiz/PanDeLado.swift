// **Arrastrar de lado sin quitarle el dedo a la lista.** Un `DragGesture` de
// SwiftUI dentro de un `ScrollView` compite con el desplazamiento desde que
// el dedo se posa (desde iOS 18, tambien con `simultaneousGesture`): la
// lista obedecia unas veces si y otras no. Este es el gesto de UIKit, que
// decide al empezar a moverse: si no va claramente de lado, falla en el
// acto y la lista se desplaza como siempre.

import SwiftUI
import UIKit

struct PanDeLado: UIGestureRecognizerRepresentable {
    enum Sentidos { case izquierda, losDos }

    let sentidos: Sentidos
    /// Lo corrido de lado (negativo, a la izquierda).
    let alMover: (CGFloat) -> Void
    /// Al levantar el dedo: lo corrido, o 0 si se corto.
    let alSoltar: (CGFloat) -> Void

    init(sentidos: Sentidos, alMover: @escaping (CGFloat) -> Void, alSoltar: @escaping (CGFloat) -> Void) {
        self.sentidos = sentidos
        self.alMover = alMover
        self.alSoltar = alSoltar
    }

    /// Si esa velocidad (puntos por segundo) es de ir de lado.
    static func vaDeLado(_ v: CGPoint, _ sentidos: Sentidos) -> Bool {
        guard abs(v.x) > abs(v.y) * 1.5 else { return false }
        return sentidos == .losDos || v.x < 0
    }

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Delegado { Delegado(sentidos) }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let g = UIPanGestureRecognizer()
        g.maximumNumberOfTouches = 1
        g.delegate = context.coordinator
        return g
    }

    func handleUIGestureRecognizerAction(_ g: UIPanGestureRecognizer, context: Context) {
        let dx = g.translation(in: g.view).x
        switch g.state {
        case .began, .changed: alMover(dx)
        case .ended: alSoltar(dx)
        case .cancelled, .failed: alMover(0); alSoltar(0)
        default: break
        }
    }

    final class Delegado: NSObject, UIGestureRecognizerDelegate {
        private let sentidos: Sentidos

        init(_ sentidos: Sentidos) { self.sentidos = sentidos }

        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
            guard let pan = g as? UIPanGestureRecognizer else { return true }
            return PanDeLado.vaDeLado(pan.velocity(in: pan.view), sentidos)
        }

        /// Lo que ya se desplaza de lado por dentro (una tabla ancha, unos
        /// botones) va primero.
        func gestureRecognizer(_ g: UIGestureRecognizer, shouldRequireFailureOf otro: UIGestureRecognizer) -> Bool {
            guard let s = otro.view as? UIScrollView, otro === s.panGestureRecognizer else { return false }
            return s.contentSize.width > s.bounds.width + 1
        }
    }
}
