// **Los simbolos de los puntos de un levantamiento** (Android,
// `ReplanteoActivity.simbolo`): cada codigo, el suyo y pequeno. La estacion un
// triangulo, el terreno un puntito, el arbol su copa, el poste un anillo, el
// buzon un circulo con aspa, las cajas un cuadradito con su letra, lo tomado
// en campo un aspa y lo que no se conoce, un aspa roja. Que simbolo toca lo
// dice el nucleo (`pindesk_replanteo::reglas`).

import PixPinCore
import SwiftUI

enum PintorDePuntos {
    /// El color de un codigo; de noche, aclarado para que se lea.
    static func color(_ hex: UInt32, oscuro: Bool) -> Color {
        let c = Color(hex: hex)
        return oscuro ? c.mix(with: .white, by: 0.35) : c
    }

    /// El punto entero: lo tomado con su aspa, lo hecho con su marca verde y
    /// lo demas con el simbolo de su codigo.
    static func pintar(_ c: GraphicsContext, _ p: PuntoDeReplanteo, en q: CGPoint, escala: CGFloat = 1,
                       color: Color, halo: Color) {
        if p.tomado {
            aspa(c, en: q, r: 4.5 * escala, grueso: 2 * escala, color: color, halo: halo)
        } else if p.hecho {
            let r = 4.5 * escala
            circulo(c, q, r + 1.5 * escala, halo)
            circulo(c, q, r, color)
            var v = Path()
            v.move(to: CGPoint(x: q.x - r * 0.5, y: q.y))
            v.addLine(to: CGPoint(x: q.x - r * 0.1, y: q.y + r * 0.45))
            v.addLine(to: CGPoint(x: q.x + r * 0.55, y: q.y - r * 0.45))
            c.stroke(v, with: .color(.white), lineWidth: 1.4 * escala)
        } else {
            pintar(c, p.simbolo, letra: p.letra, en: q, escala: escala, color: color, halo: halo)
        }
    }

    static func pintar(_ c: GraphicsContext, _ s: SimboloDePunto, letra: String? = nil, en q: CGPoint,
                       escala d: CGFloat = 1, color: Color, halo: Color) {
        switch s {
        case .triangulo:
            let t = triangulo(q, arriba: 7 * d, abajo: 4.9 * d, medio: 6.65 * d)
            c.stroke(t, with: .color(halo), lineWidth: 3 * d)
            c.fill(t, with: .color(color))
        case .rombo:
            let r = 6 * d
            var p = Path()
            p.move(to: CGPoint(x: q.x, y: q.y - r))
            p.addLine(to: CGPoint(x: q.x + r, y: q.y))
            p.addLine(to: CGPoint(x: q.x, y: q.y + r))
            p.addLine(to: CGPoint(x: q.x - r, y: q.y))
            p.closeSubpath()
            c.stroke(p, with: .color(halo), lineWidth: 3 * d)
            c.fill(p, with: .color(color))
        case .circuloCruz:
            let r = 5 * d
            circulo(c, q, r + 1.5 * d, halo)
            anillo(c, q, r, 1.6 * d, color)
            c.stroke(cruzada(q, r * 0.7), with: .color(color), lineWidth: 1.2 * d)
        case .cuadrado:
            let r = 3.5 * d
            cuadro(c, q, r + 1.2 * d, halo)
            cuadro(c, q, r, color)
        case .circulo:
            circulo(c, q, 5.2 * d, halo)
            circulo(c, q, 4 * d, color)
        case .punto:
            circulo(c, q, 2.6 * d, halo)
            circulo(c, q, 1.8 * d, color)
        case .vertice:
            circulo(c, q, 3.2 * d, halo)
            circulo(c, q, 2.3 * d, color)
        case .arbol:
            let r = 6.5 * d
            circulo(c, q, r + 1.2 * d, halo)
            circulo(c, q, r, color.opacity(0.35))
            anillo(c, q, r, 1.4 * d, color)
            circulo(c, q, 1.6 * d, color)
        case .poste:
            let r = 4.5 * d
            circulo(c, q, r + 1.4 * d, halo)
            anillo(c, q, r, 1.4 * d, color)
            circulo(c, q, 1.7 * d, color)
        case .caja:
            let r = 4.5 * d
            cuadro(c, q, r + 1.2 * d, halo)
            cuadro(c, q, r, color)
            if let letra {
                c.draw(Text(letra).font(.system(size: 7 * d, weight: .bold)).foregroundColor(.white), at: q)
            }
        case .grifo:
            let r = 4 * d
            c.fill(Path(CGRect(x: q.x - r * 1.8, y: q.y - 2.2 * d, width: r * 3.6, height: 4.4 * d)), with: .color(halo))
            c.fill(Path(CGRect(x: q.x - r * 1.6, y: q.y - 1.3 * d, width: r * 3.2, height: 2.6 * d)), with: .color(color))
            circulo(c, q, r + 1.2 * d, halo)
            circulo(c, q, r, color)
        case .senal:
            let r = 5.5 * d
            var t = linea(CGPoint(x: q.x - r, y: q.y - r), CGPoint(x: q.x + r, y: q.y - r))
            t.addPath(linea(CGPoint(x: q.x, y: q.y - r), CGPoint(x: q.x, y: q.y + r)))
            c.stroke(t, with: .color(halo), lineWidth: 4.5 * d)
            c.stroke(t, with: .color(color), lineWidth: 2.2 * d)
        case .bm:
            let r = 6.5 * d, t = r * 0.62
            circulo(c, q, r + 1.4 * d, halo)
            anillo(c, q, r, 1.4 * d, color)
            c.fill(triangulo(q, arriba: t, abajo: t * 0.65, medio: t * 0.95), with: .color(color))
        case .puerta:
            let r = 5.5 * d, y = q.y + r * 0.5
            let vano = linea(CGPoint(x: q.x - r, y: y), CGPoint(x: q.x + r, y: y))
            c.stroke(vano, with: .color(halo), lineWidth: 4 * d)
            c.stroke(vano, with: .color(color), lineWidth: 1.8 * d)
            var arco = Path()
            arco.addArc(center: CGPoint(x: q.x, y: y), radius: r, startAngle: .degrees(180), endAngle: .degrees(270),
                        clockwise: false)
            c.stroke(arco, with: .color(color), lineWidth: 1.4 * d)
        case .cochera:
            let r = 5.5 * d
            let tramo = linea(CGPoint(x: q.x - r, y: q.y), CGPoint(x: q.x + r, y: q.y))
            c.stroke(tramo, with: .color(halo), lineWidth: 4.5 * d)
            c.stroke(tramo, with: .color(color), lineWidth: 2 * d)
            var rampa = Path()
            for k in [-1.0, 0, 1] {
                let x = q.x + CGFloat(k) * r * 0.6
                rampa.addPath(linea(CGPoint(x: x, y: q.y + 1.5 * d), CGPoint(x: x - 2 * d, y: q.y + 4.5 * d)))
            }
            c.stroke(rampa, with: .color(color), lineWidth: 1.2 * d)
        case .desconocido:
            aspa(c, en: q, r: 3.8 * d, grueso: 2 * d, color: color, halo: halo)
        }
    }

    static func aspa(_ c: GraphicsContext, en q: CGPoint, r: CGFloat, grueso: CGFloat, color: Color, halo: Color) {
        let x = cruzada(q, r)
        c.stroke(x, with: .color(halo), lineWidth: grueso + 2.4)
        c.stroke(x, with: .color(color), lineWidth: grueso)
    }

    private static func cruzada(_ q: CGPoint, _ r: CGFloat) -> Path {
        var p = linea(CGPoint(x: q.x - r, y: q.y - r), CGPoint(x: q.x + r, y: q.y + r))
        p.addPath(linea(CGPoint(x: q.x - r, y: q.y + r), CGPoint(x: q.x + r, y: q.y - r)))
        return p
    }

    private static func linea(_ a: CGPoint, _ b: CGPoint) -> Path {
        var p = Path()
        p.move(to: a)
        p.addLine(to: b)
        return p
    }

    private static func triangulo(_ q: CGPoint, arriba: CGFloat, abajo: CGFloat, medio: CGFloat) -> Path {
        var p = Path()
        p.move(to: CGPoint(x: q.x, y: q.y - arriba))
        p.addLine(to: CGPoint(x: q.x + medio, y: q.y + abajo))
        p.addLine(to: CGPoint(x: q.x - medio, y: q.y + abajo))
        p.closeSubpath()
        return p
    }

    private static func redonda(_ q: CGPoint, _ r: CGFloat) -> Path {
        Path(ellipseIn: CGRect(x: q.x - r, y: q.y - r, width: 2 * r, height: 2 * r))
    }

    private static func circulo(_ c: GraphicsContext, _ q: CGPoint, _ r: CGFloat, _ color: Color) {
        c.fill(redonda(q, r), with: .color(color))
    }

    private static func anillo(_ c: GraphicsContext, _ q: CGPoint, _ r: CGFloat, _ grueso: CGFloat, _ color: Color) {
        c.stroke(redonda(q, r), with: .color(color), lineWidth: grueso)
    }

    private static func cuadro(_ c: GraphicsContext, _ q: CGPoint, _ r: CGFloat, _ color: Color) {
        c.fill(Path(CGRect(x: q.x - r, y: q.y - r, width: 2 * r, height: 2 * r)), with: .color(color))
    }
}

/// El simbolo suelto, para la leyenda.
struct SimboloDeLeyenda: View {
    let entrada: EntradaDeLeyenda
    @Environment(\.colorScheme) private var esquema

    var body: some View {
        Canvas { c, t in
            PintorDePuntos.pintar(c, entrada.simbolo, letra: entrada.letra, en: CGPoint(x: t.width / 2, y: t.height / 2),
                                  escala: 0.85, color: PintorDePuntos.color(entrada.color, oscuro: esquema == .dark),
                                  halo: .clear)
        }
        .frame(width: 14, height: 14)
        .accessibilityHidden(true)
    }
}
