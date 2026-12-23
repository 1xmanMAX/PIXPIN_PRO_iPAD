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
    private weak var lista: UIScrollView?
    private var vigias: [NSKeyValueObservation] = []
    /// Lo que habia hasta el final, y hasta cuando se sostiene (la pila
    /// perezosa crece a veces en dos pasos).
    private var alFinal: CGFloat?
    private var hasta = Date.distantPast

    fileprivate func seguir(_ s: UIScrollView?) {
        guard s !== lista else { return }
        lista = s
        vigias = []
        guard let s else { return }
        vigias = [
            s.observe(\.contentSize) { [weak self] _, _ in MainActor.assumeIsolated { self?.sostener() } },
            s.observe(\.contentOffset) { [weak self] _, _ in MainActor.assumeIsolated { self?.laMueven() } },
        ]
    }

    /// Justo antes de que entren filas por arriba.
    func guardar() {
        guard let s = lista else { return }
        alFinal = s.contentSize.height - s.contentOffset.y
        hasta = Date().addingTimeInterval(0.5)
    }

    private func sostener() {
        guard let s = lista, let alFinal, Date() < hasta else { return }
        let y = s.contentSize.height - alFinal
        if abs(s.contentOffset.y - y) > 0.5, y >= -s.adjustedContentInset.top {
            // Sin animar y sin frenar el impulso que lleve.
            s.contentOffset.y = y
        }
    }

    /// Si mientras tanto la mueve el dedo, manda el dedo.
    private func laMueven() {
        guard let s = lista, alFinal != nil, Date() < hasta, s.isTracking || s.isDecelerating else { return }
        alFinal = s.contentSize.height - s.contentOffset.y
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
