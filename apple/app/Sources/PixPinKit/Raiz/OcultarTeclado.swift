// **Ocultar el teclado en el iPhone** (en Android basta el «atras»; el
// teclado del iPhone no trae tecla para esconderse, el del iPad si). En toda
// la app, sin que cada pantalla haga nada:
//
// - encima del teclado, a la derecha, un boton que lo baja;
// - un toque fuera de lo que se escribe tambien lo baja (salvo pegado al
//   teclado, que es donde van enviar y los botones de escribir).
//
// Los campos se apuntan solos al empezar a escribir (los de SwiftUI son
// `UITextField` y `UITextView` por debajo). El lienzo y la tinta llevan el
// mismo boton y, ademas, terminan el texto: si no, el teclado volvia.

import SwiftUI
import UIKit

/// La barra del boton: transparente, para que no tape.
final class BarraDelTeclado: UIView {
    private let accion: (() -> Void)?

    /// `accion`: lo que hace el boton; sin ella, suelta lo que escribe.
    init(accion: (() -> Void)? = nil) {
        self.accion = accion
        super.init(frame: CGRect(x: 0, y: 0, width: 320, height: 44))
        autoresizingMask = .flexibleWidth
        backgroundColor = .clear
        var c = UIButton.Configuration.gray()
        c.image = UIImage(systemName: "keyboard.chevron.compact.down",
                          withConfiguration: UIImage.SymbolConfiguration(pointSize: 17, weight: .medium))
        c.cornerStyle = .capsule
        c.baseForegroundColor = .label
        c.background.visualEffect = UIBlurEffect(style: .systemThinMaterial)
        c.background.backgroundColor = .clear
        let b = UIButton(configuration: c)
        b.accessibilityLabel = "Ocultar el teclado"
        b.addAction(UIAction { [weak self] _ in self?.ocultar() }, for: .touchUpInside)
        b.translatesAutoresizingMaskIntoConstraints = false
        addSubview(b)
        NSLayoutConstraint.activate([
            b.trailingAnchor.constraint(equalTo: safeAreaLayoutGuide.trailingAnchor, constant: -10),
            b.centerYAnchor.constraint(equalTo: centerYAnchor),
            b.widthAnchor.constraint(equalToConstant: 54),
            b.heightAnchor.constraint(equalToConstant: 36),
        ])
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    private func ocultar() {
        if let accion { accion() } else { OcultarTeclado.ocultar() }
    }

    /// Solo el boton: lo de los lados es de lo que haya debajo.
    override func point(inside p: CGPoint, with evento: UIEvent?) -> Bool {
        subviews.contains { $0.frame.insetBy(dx: -8, dy: -6).contains(p) }
    }

    /// La del lienzo y la tinta; `nil` en el iPad, que ya tiene su tecla.
    static func siHaceFalta(_ accion: @escaping () -> Void) -> BarraDelTeclado? {
        DedoSinLapiz.esTelefono ? BarraDelTeclado(accion: accion) : nil
    }
}

@MainActor
public final class OcultarTeclado: NSObject, UIGestureRecognizerDelegate {
    private static let compartido = OcultarTeclado()
    private var activo = false
    private let toque = UITapGestureRecognizer()
    /// Donde empieza el teclado (en la pantalla).
    private var arriba: CGFloat = .infinity
    private weak var campo: UIView?

    /// Al arrancar la app.
    public static func activar() { compartido.activar() }

    static func ocultar() {
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
    }

    private func activar() {
        guard !activo, DedoSinLapiz.esTelefono else { return }
        activo = true
        toque.cancelsTouchesInView = false
        toque.delaysTouchesEnded = false
        toque.delegate = self
        toque.addTarget(self, action: #selector(alTocarFuera))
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
        // El que ya trae su barra se queda con ella.
        if let t = v as? UITextField, t.inputAccessoryView == nil {
            t.inputAccessoryView = BarraDelTeclado()
            t.reloadInputViews()
        } else if let t = v as? UITextView, t.isEditable, t.inputAccessoryView == nil {
            t.inputAccessoryView = BarraDelTeclado()
            t.reloadInputViews()
        }
        ponerToque()
    }

    private func ponerToque() {
        guard let w = campo?.window, toque.view !== w else { return }
        toque.view?.removeGestureRecognizer(toque)
        w.addGestureRecognizer(toque)
    }

    @objc private func sale(_ n: Notification) {
        if let r = n.userInfo?[UIResponder.keyboardFrameEndUserInfoKey] as? CGRect { arriba = r.minY }
        ponerToque()
    }

    @objc private func seVa() {
        arriba = .infinity
        toque.view?.removeGestureRecognizer(toque)
    }

    @objc private func alTocarFuera() { Self.ocultar() }

    /// Si un toque a la altura `y` lo baja: con el teclado puesto y lejos de
    /// el (encima van enviar, el micro y los botones de escribir).
    nonisolated static func baja(y: CGFloat, teclado: CGFloat) -> Bool {
        teclado.isFinite && y < teclado - 130
    }

    public func gestureRecognizer(_ g: UIGestureRecognizer, shouldReceive touch: UITouch) -> Bool {
        guard campo?.isFirstResponder == true, let w = touch.window,
              Self.baja(y: w.convert(touch.location(in: w), to: nil).y, teclado: arriba) else { return false }
        // Lo que se escribe, los botones y los interruptores, no.
        var v = touch.view
        while let x = v {
            if x is UITextField || x is UITextView || x is UIControl { return false }
            v = x.superview
        }
        return true
    }

    public func gestureRecognizer(_ g: UIGestureRecognizer,
                                  shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool { true }
}
