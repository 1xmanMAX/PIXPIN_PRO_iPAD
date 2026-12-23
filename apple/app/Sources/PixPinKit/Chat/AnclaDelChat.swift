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
final class AnclaDelChat {
    private(set) weak var lista: UIScrollView?
    private var vigias: [NSKeyValueObservation] = []
    /// Lo que hay desde lo que se ve hasta el final, mientras se sujeta.
    private var alFinal: CGFloat?
    /// El alto de antes de que entren; al crecer, `hasta` pone el final.
    private var altoDeAntes: CGFloat = 0
    private var hasta: Date?
    private var poniendo = false

    /// Lo que se sostiene tras crecer: la pila perezosa crece a veces en dos
    /// pasos, y SwiftUI vuelve a poner despues la posicion que tenia.
    private static let calma: TimeInterval = 0.5

    func seguir(_ s: UIScrollView?) {
        guard s !== lista else { return }
        lista = s
        alFinal = nil
        vigias = []
        guard let s else { return }
        vigias = [
            s.observe(\.contentSize) { [weak self] _, _ in MainActor.assumeIsolated { self?.cambiaElAlto() } },
            s.observe(\.contentOffset) { [weak self] _, _ in MainActor.assumeIsolated { self?.seMueve() } },
        ]
    }

    /// Justo antes de que entren filas por arriba.
    func guardar() {
        guard let s = lista else { return }
        alFinal = s.contentSize.height - s.contentOffset.y
        altoDeAntes = s.contentSize.height
        hasta = nil
    }

    /// Va a moverse a proposito (al ultimo, a un mensaje): ya no se sujeta.
    func soltar() { alFinal = nil }

    private func cambiaElAlto() {
        guard let s = lista, alFinal != nil else { return }
        if hasta == nil, s.contentSize.height > altoDeAntes + 1 { hasta = Date().addingTimeInterval(Self.calma) }
        poner()
    }

    private func seMueve() {
        guard !poniendo, let s = lista, let antes = alFinal else { return }
        let ahora = s.contentSize.height - s.contentOffset.y
        guard let hasta else {
            // Aun no ha entrado nada: manda el dedo.
            alFinal = ahora
            return
        }
        if Date() >= hasta {
            alFinal = nil
        } else if s.isTracking || s.isDecelerating, abs(ahora - antes) < max(s.bounds.height, 400) {
            // El dedo (o su impulso) va poco a poco; un salto es de SwiftUI.
            alFinal = ahora
        } else {
            poner()
        }
    }

    private func poner() {
        guard let s = lista, let alFinal, let hasta, Date() < hasta else { return }
        let y = s.contentSize.height - alFinal
        guard abs(s.contentOffset.y - y) > 0.5, y >= -s.adjustedContentInset.top else { return }
        // Sin animar y sin frenar el impulso que lleve.
        poniendo = true
        s.contentOffset.y = y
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
    }
}
