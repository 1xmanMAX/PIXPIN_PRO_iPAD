// **Acercar y alejar una hoja de calculo con dos dedos** (el usuario,
// 27-dic-2026). La rejilla es una lista de SwiftUI, que no se acerca sola:
// mientras se pellizca se estira lo que ya esta pintado, y al soltar se coloca
// otra vez a su tamano, con las letras nitidas y el mismo sitio bajo los dedos.

import SwiftUI
import UIKit

@MainActor
final class AcercarRejilla: NSObject, ObservableObject, UIGestureRecognizerDelegate {
    /// Cuanto se agranda todo: celdas, letras, numeros y lo anotado.
    @Published private(set) var zoom: CGFloat = 1
    /// Lo que se ensena mientras se pellizca («80 %»).
    @Published private(set) var letrero: String?

    nonisolated static let limites: ClosedRange<CGFloat> = 0.4 ... 3

    private weak var hoja: UIScrollView?
    /// Lo pintado encima (la tinta), que se estira a la vez.
    weak var encima: UIView?
    var alPellizcar: ((UIGestureRecognizer) -> Void)?
    var alCambiar: (() -> Void)?

    private let gesto = UIPinchGestureRecognizer()
    private var ojo: NSKeyValueObservation?
    /// Donde tiene que quedar la hoja cuando se coloque a su tamano nuevo.
    private var pendiente: CGPoint?
    private var colocada = Date.distantPast

    override init() {
        super.init()
        gesto.addTarget(self, action: #selector(pellizco(_:)))
        gesto.cancelsTouchesInView = true
        gesto.delegate = self
    }

    func enganchar(_ s: UIScrollView) {
        guard s !== hoja else { return }
        hoja?.removeGestureRecognizer(gesto)
        hoja = s
        s.addGestureRecognizer(gesto)
        ojo = s.observe(\.contentSize, options: [.new]) { [weak self] _, _ in
            MainActor.assumeIsolated { self?.colocar() }
        }
    }

    nonisolated func gestureRecognizer(_ g: UIGestureRecognizer,
                                       shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool { true }

    /// El aumento tras pellizcar `k`: dentro de los limites, y al 100 % si se
    /// queda muy cerca.
    nonisolated static func aumento(_ ahora: CGFloat, por k: CGFloat, alSoltar: Bool) -> CGFloat {
        let z = min(max(ahora * k, limites.lowerBound), limites.upperBound)
        return alSoltar && abs(z - 1) < 0.05 ? 1 : z
    }

    /// Donde queda la hoja para que lo que habia bajo `dedos` siga ahi.
    nonisolated static func sitio(_ o: CGPoint, dedos p: CGPoint, por k: CGFloat) -> CGPoint {
        CGPoint(x: (o.x + p.x) * k - p.x, y: (o.y + p.y) * k - p.y)
    }

    @objc private func pellizco(_ g: UIPinchGestureRecognizer) {
        guard let s = hoja else { return }
        alPellizcar?(g)
        // En lo que se ve, no en la hoja entera.
        let l = g.location(in: s), p = CGPoint(x: l.x - s.bounds.minX, y: l.y - s.bounds.minY)
        switch g.state {
        case .began, .changed:
            guard pendiente == nil, g.numberOfTouches >= 2 else { return }
            let k = Self.aumento(zoom, por: g.scale, alSoltar: false) / zoom
            letrero = "\(Int((zoom * k * 100).rounded())) %"
            // Alejando mucho faltan filas por pintar: se coloca sobre la marcha.
            if k < 0.7, Date().timeIntervalSince(colocada) > 0.35 {
                g.scale = 1
                asentar(zoom * k, dedos: p)
            } else {
                estirar(k, dedos: g.location(in: nil), en: s)
            }
        case .ended, .cancelled, .failed:
            letrero = nil
            guard pendiente == nil else { return }
            asentar(Self.aumento(zoom, por: g.scale, alSoltar: true), dedos: p)
        default: break
        }
    }

    /// Estira lo que hay, alrededor de los dedos (`dedos`, en la ventana).
    private func estirar(_ k: CGFloat, dedos: CGPoint, en s: UIScrollView) {
        s.layer.sublayerTransform = CATransform3DMakeAffineTransform(Self.estiron(k, dedos, s))
        if let e = encima { e.layer.setAffineTransform(Self.estiron(k, dedos, e)) }
    }

    private static func estiron(_ k: CGFloat, _ dedos: CGPoint, _ v: UIView) -> CGAffineTransform {
        guard let padre = v.superview else { return .identity }
        let p = padre.convert(dedos, from: nil)
        let d = CGPoint(x: p.x - v.center.x, y: p.y - v.center.y)
        return CGAffineTransform(translationX: d.x * (1 - k), y: d.y * (1 - k)).scaledBy(x: k, y: k)
    }

    /// A su tamano de verdad: la rejilla se recoloca y `colocar` la deja en su sitio.
    private func asentar(_ z: CGFloat, dedos p: CGPoint) {
        guard let s = hoja else { return }
        let k = z / zoom
        guard abs(k - 1) > 0.001 else { return sinEstirar() }
        pendiente = Self.sitio(s.contentOffset, dedos: p, por: k)
        zoom = z
        // Por si el tamano no cambia (una hoja que cabe entera).
        DispatchQueue.main.asyncAfter(deadline: .now() + 0.12) { [weak self] in self?.colocar() }
    }

    private func colocar() {
        guard let s = hoja, let o = pendiente else { return }
        pendiente = nil
        colocada = Date()
        sinEstirar()
        poner(o, en: s)
        alCambiar?()
        // Otra vez, ya con todas las filas colocadas.
        DispatchQueue.main.async { [weak self, weak s] in
            guard let self, let s, self.pendiente == nil, !s.isDragging else { return }
            self.poner(o, en: s)
            self.alCambiar?()
        }
    }

    private func poner(_ o: CGPoint, en s: UIScrollView) {
        let m = s.adjustedContentInset
        let maxX = max(s.contentSize.width + m.right - s.bounds.width, -m.left)
        let maxY = max(s.contentSize.height + m.bottom - s.bounds.height, -m.top)
        s.contentOffset = CGPoint(x: min(max(o.x, -m.left), maxX), y: min(max(o.y, -m.top), maxY))
    }

    private func sinEstirar() {
        hoja?.layer.sublayerTransform = CATransform3DIdentity
        encima?.layer.setAffineTransform(.identity)
    }
}

/// «80 %», mientras se pellizca.
struct LetreroDeAumento: View {
    @ObservedObject var acercar: AcercarRejilla

    var body: some View {
        if let t = acercar.letrero {
            Text(t)
                .font(.system(size: 17, weight: .semibold).monospacedDigit())
                .padding(.horizontal, 16).frame(height: 40)
                .cristal()
                .allowsHitTesting(false)
                .transition(.opacity)
        }
    }
}

/// Da el desplazador que hay debajo de una vista de SwiftUI. Va de fondo del contenido.
struct DaElDesplazador: UIViewRepresentable {
    let a: @MainActor (UIScrollView) -> Void

    final class Marca: UIView {
        var a: (@MainActor (UIScrollView) -> Void)?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            guard window != nil else { return }
            var v: UIView? = superview
            while let x = v, !(x is UIScrollView) { v = x.superview }
            if let s = v as? UIScrollView { a?(s) }
        }
    }

    func makeUIView(context: Context) -> Marca {
        let m = Marca()
        m.isUserInteractionEnabled = false
        m.a = a
        return m
    }

    func updateUIView(_ v: Marca, context: Context) {}
}
