// **Lo que entra por arriba no mueve lo que se lee.** Al llegar los mensajes
// de antes, el `ScrollView` de SwiftUI se queda a la misma distancia de
// ARRIBA: quien ya habia subido un poco saltaba miles de filas. Aqui se
// guarda la distancia al FINAL justo antes de que entren y se devuelve en
// cuanto la lista crece (el truco de siempre de las tablas de Telegram).

import SwiftUI
import UIKit

extension Notification.Name {
    /// Van a entrar mensajes por arriba en ese chat (`object`, su id). Se
    /// manda justo antes, en el hilo principal.
    static let pindeskEntranAntes = Notification.Name("pindesk.chat.entranAntes")
}

@MainActor
final class AnclaDelChat: NSObject {
    private(set) weak var lista: UIScrollView?
    /// La lista de UIKit, en cuanto se encuentra.
    var alTenerLista: ((UIScrollView) -> Void)? {
        didSet { if let lista { alTenerLista?(lista) } }
    }
    private var vigias: [NSKeyValueObservation] = []
    /// Mira en cada fotograma mientras se sujeta: es lo que nunca falla (el
    /// aviso de que cambia el alto no llega siempre).
    private var reloj: CADisplayLink?
    /// Lo que hay desde lo que se ve hasta el final, mientras se sujeta.
    private var alFinal: CGFloat?
    /// El alto de antes de que entren; al crecer, `hasta` pone el final.
    private var altoDeAntes: CGFloat = 0
    private var hasta: Date?
    private var guardado = Date.distantPast
    private var poniendo = false

    /// Lo que se sostiene tras crecer: la pila perezosa crece a veces en dos
    /// pasos, y SwiftUI vuelve a poner despues la posicion que tenia.
    private static let calma: TimeInterval = 0.5

    func seguir(_ s: UIScrollView?) {
        guard s !== lista else { return }
        soltar()
        lista = s
        vigias = []
        guard let s else { return }
        alTenerLista?(s)
        vigias = [
            s.observe(\.contentSize, options: [.new]) { [weak self] _, _ in MainActor.assumeIsolated { self?.mirar() } },
            s.observe(\.contentOffset, options: [.new]) { [weak self] _, _ in MainActor.assumeIsolated { self?.mirar() } },
        ]
    }

    /// Justo antes de que entren filas por arriba.
    func guardar() {
        guard let s = lista else { return }
        alFinal = s.contentSize.height - s.contentOffset.y
        altoDeAntes = s.contentSize.height
        hasta = nil
        guardado = Date()
        guard reloj == nil else { return }
        let r = CADisplayLink(target: self, selector: #selector(fotograma))
        r.add(to: .main, forMode: .common)
        reloj = r
    }

    /// Va a moverse a proposito (al ultimo, a un mensaje): ya no se sujeta.
    func soltar() {
        alFinal = nil
        reloj?.invalidate()
        reloj = nil
    }

    @objc private func fotograma() { mirar() }

    /// Si ha crecido, devuelve lo que se leia a su sitio.
    func mirar() {
        guard !poniendo, let s = lista, let antes = alFinal else { return }
        let alto = s.contentSize.height
        guard let fin = hasta else {
            if alto > altoDeAntes + 1 {
                self.hasta = Date().addingTimeInterval(Self.calma)
                poner(antes, en: s)
            } else if Date().timeIntervalSince(guardado) > 5 {
                soltar()
            } else {
                // Aun no ha entrado nada: manda el dedo.
                alFinal = alto - s.contentOffset.y
            }
            return
        }
        guard Date() < fin else { return soltar() }
        let ahora = alto - s.contentOffset.y
        if s.isTracking || s.isDecelerating, abs(ahora - antes) < max(s.bounds.height, 400) {
            // El dedo (o su impulso) va poco a poco; un salto es de SwiftUI.
            alFinal = ahora
        } else {
            poner(antes, en: s)
        }
    }

    private func poner(_ alFinal: CGFloat, en s: UIScrollView) {
        let y = s.contentSize.height - alFinal
        guard abs(s.contentOffset.y - y) > 0.5, y >= -s.adjustedContentInset.top else { return }
        // Sin animar y sin frenar el impulso que lleve.
        poniendo = true
        s.contentOffset = CGPoint(x: s.contentOffset.x, y: y)
        poniendo = false
    }
}

/// Encuentra la lista en la que va (de fondo de su contenido).
struct SujetarElChat: UIViewRepresentable {
    let ancla: AnclaDelChat

    func makeUIView(context: Context) -> Sonda {
        let v = Sonda()
        v.isUserInteractionEnabled = false
        v.ancla = ancla
        return v
    }

    func updateUIView(_ v: Sonda, context: Context) {}

    final class Sonda: UIView {
        var ancla: AnclaDelChat?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            guard window != nil else { return }
            var v = superview
            while let w = v, !(w is UIScrollView) { v = w.superview }
            ancla?.seguir(v as? UIScrollView)
        }

        /// Va de fondo de la lista: cambia de alto con ella, y antes de que
        /// se pinte.
        override func layoutSubviews() {
            super.layoutSubviews()
            ancla?.mirar()
        }
    }
}
