// **Los tiradores de lo elegido** en la lectura seguida (Markdown, Word,
// EPUB...), como los del sistema: una raya con su bola en cada extremo. El
// texto lo pinta el visor (no es un texto de UIKit), asi que los del sistema
// no salen solos (el usuario, 24-dic: «no se notan sus extremos»).

import UIKit

final class TiradorDeTexto: UIView {
    /// El del final (la bola, abajo) o el del principio (arriba).
    let fin: Bool
    var alArrastrar: ((UIPanGestureRecognizer) -> Void)?
    let arrastre = UIPanGestureRecognizer()

    static let ancho: CGFloat = 60
    /// Lo que sobresale por arriba y por abajo del renglon.
    static let aire: CGFloat = 18
    private static let bola: CGFloat = 6.5

    init(fin: Bool) {
        self.fin = fin
        super.init(frame: .zero)
        isOpaque = false
        backgroundColor = .clear
        contentMode = .redraw
        isHidden = true
        arrastre.addTarget(self, action: #selector(arrastrado))
        arrastre.maximumNumberOfTouches = 1
        addGestureRecognizer(arrastre)
        isAccessibilityElement = true
        accessibilityLabel = fin ? "Final de la selección" : "Principio de la selección"
    }

    @available(*, unavailable)
    required init?(coder: NSCoder) { fatalError("init(coder:) no se usa") }

    /// Lo pone en el borde de `caja` (el primer renglon elegido o el ultimo).
    func poner(en caja: CGRect) {
        let x = fin ? caja.maxX : caja.minX
        let marco = CGRect(x: x - Self.ancho / 2, y: caja.minY - Self.aire, width: Self.ancho, height: caja.height + 2 * Self.aire)
        if frame != marco { frame = marco }
        isHidden = false
    }

    /// La mitad de fuera, entera; la de dentro, poca: en una palabra corta
    /// los dos no se pisan.
    override func point(inside p: CGPoint, with event: UIEvent?) -> Bool {
        guard bounds.contains(p) else { return false }
        return fin ? p.x > Self.ancho * 0.36 : p.x < Self.ancho * 0.64
    }

    override func draw(_ rect: CGRect) {
        guard let ctx = UIGraphicsGetCurrentContext() else { return }
        let x = bounds.midX, arriba = Self.aire, abajo = bounds.height - Self.aire
        ctx.setFillColor(UIColor.systemBlue.cgColor)
        ctx.fill(CGRect(x: x - 1.25, y: arriba - 1, width: 2.5, height: abajo - arriba + 2))
        let r = Self.bola
        let y = fin ? abajo + r - 1 : arriba - r + 1
        ctx.fillEllipse(in: CGRect(x: x - r, y: y - r, width: 2 * r, height: 2 * r))
    }

    @objc private func arrastrado() { alArrastrar?(arrastre) }
}

/// Un tirador en la mano: el extremo que se queda, la lupa y lo que se
/// desplaza sola la hoja al llegar al borde.
@MainActor
final class TiradorEnLaMano {
    let fija: LetraReflujo
    /// Del dedo al medio del renglon: el dedo coge la bola, no la letra.
    let desvio: CGPoint
    var lupa: UITextLoupeSession?
    var reloj: Timer?

    init(fija: LetraReflujo, desvio: CGPoint) {
        self.fija = fija
        self.desvio = desvio
    }

    func soltar() {
        lupa?.invalidate()
        reloj?.invalidate()
    }

    /// Lo que se mueve la hoja en un fotograma con el dedo a `y` de `alto`.
    nonisolated static func empuje(_ y: CGFloat, alto: CGFloat) -> CGFloat {
        let franja: CGFloat = 90
        if y < franja { return -min(14, (franja - y) / 6) }
        if y > alto - franja { return min(14, (y - alto + franja) / 6) }
        return 0
    }
}
