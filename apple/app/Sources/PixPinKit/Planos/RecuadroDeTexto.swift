// **El recuadro de un texto hallado en un plano** (el usuario, 27-dic-2026): en
// la misma direccion que el texto, este como este girado.

import CoreGraphics

enum RecuadroDeTexto {
    /// Las cuatro esquinas (abajo a la izquierda, abajo a la derecha, arriba a la
    /// derecha y arriba a la izquierda, segun se lee), con `aire` alrededor y sin
    /// quedar tan pequeno que no se vea.
    static func conAire(_ e: [CGPoint], aire: CGFloat = 4, minimo: CGFloat = 12) -> [CGPoint] {
        guard e.count == 4 else { return e }
        let (dx, dy) = (e[1].x - e[0].x, e[1].y - e[0].y)
        let largo = hypot(dx, dy)
        let u = largo > 0 ? CGVector(dx: dx / largo, dy: dy / largo) : CGVector(dx: 1, dy: 0)
        let v = CGVector(dx: -u.dy, dy: u.dx)
        let c = CGPoint(x: (e[0].x + e[2].x) / 2, y: (e[0].y + e[2].y) / 2)
        let ancho = max(largo, minimo) / 2 + aire
        let alto = max(hypot(e[3].x - e[0].x, e[3].y - e[0].y), minimo / 2) / 2 + aire
        return [(-1, 1), (1, 1), (1, -1), (-1, -1)].map { (a: CGFloat, b: CGFloat) in
            CGPoint(x: c.x + u.dx * ancho * a + v.dx * alto * b, y: c.y + u.dy * ancho * a + v.dy * alto * b)
        }
    }
}
