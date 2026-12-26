// **El teclado se esconde solo al mover algo** (el usuario, 26-dic-2026; antes
// habia un boton encima). En toda la app, sin que cada pantalla haga nada:
//
// - desplazar, arrastrar o acercar cualquier cosa lo baja en el acto;
// - en el iPhone, un toque fuera de lo que se escribe tambien.
//
// Moverse por lo que se escribe (el cursor, elegir texto) no lo baja, ni lo que
// va pegado al teclado (enviar, el micro), salvo que sea la lista de detras. En
// un editor a toda la pantalla lo baja su propio desplazamiento, que no es el
// arrastre de elegir texto. Donde el teclado es de la vista y no de un campo
// (el lienzo, la tinta, los planos), ademas se termina el texto: si no, volvia.

import SwiftUI
import UIKit

/// Quien escribe sin campo de texto: como dejar de hacerlo.
@MainActor
protocol EscribeSinCampo: UIView {
    func dejarDeEscribirAqui()
}

private extension UIResponder {
    static weak var hallado: UIResponder?
    @objc func pindeskSoyElPrimero() { UIResponder.hallado = self }
}

@MainActor
public final class OcultarTeclado: NSObject, UIGestureRecognizerDelegate {
    private static let compartido = OcultarTeclado()
    private var activo = false
    private let toque = UITapGestureRecognizer()
    private let arrastre = UIPanGestureRecognizer()
    /// Donde empieza el teclado (en la pantalla).
    private var arriba: CGFloat = .infinity
    private weak var campo: UIView?

    /// Al arrancar la app.
    public static func activar() { compartido.activar() }

    static func ocultar() {
        if let v = primero() as? EscribeSinCampo { return v.dejarDeEscribirAqui() }
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }

    /// Lo que tiene el teclado ahora.
    private static func primero() -> UIView? {
        UIResponder.hallado = nil
        UIApplication.shared.sendAction(#selector(UIResponder.pindeskSoyElPrimero), to: nil, from: nil, for: nil)
        return UIResponder.hallado as? UIView
    }

    private func activar() {
        guard !activo else { return }
        activo = true
        for g in [toque, arrastre] {
            g.cancelsTouchesInView = false
            g.delaysTouchesEnded = false
            g.delegate = self
        }
        toque.addTarget(self, action: #selector(alTocarFuera))
        arrastre.addTarget(self, action: #selector(alMover(_:)))
        let c = NotificationCenter.default
        for n in [UITextField.textDidBeginEditingNotification, UITextView.textDidBeginEditingNotification] {
            c.addObserver(self, selector: #selector(empieza(_:)), name: n, object: nil)
        }
        c.addObserver(self, selector: #selector(sale(_:)), name: UIResponder.keyboardWillShowNotification, object: nil)
        c.addObserver(self, selector: #selector(seVa), name: UIResponder.keyboardWillHideNotification, object: nil)
    }

    @objc private func empieza(_ n: Notification) {
        guard let v = n.object as? UIView else { return }
        campo = v
        // Un editor grande: desplazarlo lo baja, elegir texto no.
        if let t = v as? UITextView, t.isScrollEnabled, t.bounds.height > 200 { t.keyboardDismissMode = .onDrag }
        ponerGestos(en: v.window)
    }

    private func ponerGestos(en ventana: UIWindow?) {
        guard let ventana else { return }
        // El iPad ya tiene su tecla, y un toque alli suele ser para seguir.
        for g in DedoSinLapiz.esTelefono ? [toque, arrastre] : [arrastre] where g.view !== ventana {
            g.view?.removeGestureRecognizer(g)
            ventana.addGestureRecognizer(g)
        }
    }

    @objc private func sale(_ n: Notification) {
        guard let r = n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect else { return }
        // Con un teclado de verdad conectado solo sale una tira: nada que bajar.
        arriba = r.height > 200 ? r.minY : .infinity
        ponerGestos(en: Self.primero()?.window ?? campo?.window)
    }

    @objc private func seVa() {
        arriba = .infinity
        for g in [toque, arrastre] { g.view?.removeGestureRecognizer(g) }
    }

    @objc private func alTocarFuera() { Self.ocultar() }

    @objc private func alMover(_ g: UIPanGestureRecognizer) {
        if g.state == .began { Self.ocultar() }
    }

    /// Si un toque a la altura `y` lo baja: con el teclado puesto y lejos de
    /// el (encima van enviar, el micro y los botones de escribir). Moviendo una
    /// lista (`enLista`), tambien pegado a el.
    nonisolated static func baja(y: CGFloat, teclado: CGFloat, enLista: Bool = false) -> Bool {
        teclado.isFinite && (enLista || y < teclado - 130)
    }

    public func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        guard let w = touch.window else { return false }
        let y = w.convert(touch.location(in: w), to: nil).y
        if g === toque {
            guard campo?.isFirstResponder == true, Self.baja(y: y, teclado: arriba) else { return false }
            // Lo que se escribe, los botones y los interruptores, no.
            return !Self.padres(touch.view).contains { $0 is UITextField || $0 is UITextView || $0 is UIControl }
        }
        guard let quien = Self.primero() else { return false }
        let padres = Self.padres(touch.view)
        let enLista = padres.contains { v in
            guard let s = v as? UIScrollView, s !== quien else { return false }
            return s.isScrollEnabled && s.contentSize.height > s.bounds.height + 1
        }
        if quien is EscribeSinCampo {
            // Sobre el lienzo o la hoja; no sobre los mandos de la letra, que
            // se arrastran mientras se escribe.
            return arriba.isFinite && (enLista || padres.contains { $0 === quien })
        }
        guard !padres.contains(where: { $0 === quien }) else { return false }
        return Self.baja(y: y, teclado: arriba, enLista: enLista)
    }

    private static func padres(_ v: UIView?) -> [UIView] {
        Array(sequence(first: v) { $0?.superview }.prefix { $0 != nil }.compactMap { $0 })
    }

    public func gestureRecognizer(_ g: UIGestureRecognizer,
                                  shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool { true }
}
