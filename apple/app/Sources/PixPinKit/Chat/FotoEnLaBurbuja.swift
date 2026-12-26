// **La foto, entera y llenando su burbuja** (el usuario, 25-dic-2026: «que
// este entera en la burbuja»): va de borde a borde, sin recortar nada, y la
// burbuja se ajusta a ella; el pie, debajo. Lo mismo un lienzo, una pagina y
// la tarjeta de una clase.
//
// Y **se amplia con dos dedos encima**, como en Telegram: la foto sale de la
// burbuja y sigue a los dedos sobre el chat oscurecido; al soltar, vuelve.

import SwiftUI
import UIKit

/// Las cuentas del hueco de una foto, puras.
enum EncajeDeFoto {
    /// Lo mas que ocupa: el ancho de la burbuja (en el iPad, 340 por la
    /// escala) y de alto un tercio mas que de ancho.
    static func hueco(escala: CGFloat, tope: CGFloat) -> CGSize {
        let ancho = min(340 * escala, max(tope, 160))
        return CGSize(width: ancho, height: (ancho * 1.35).rounded())
    }

    /// `natural` dentro de `hueco`, entera. Solo se agranda con `agrandar`, o
    /// hasta `minimo` de ancho si es muy pequena.
    static func tamano(_ natural: CGSize, en hueco: CGSize, agrandar: Bool = false, minimo: CGFloat = 0) -> CGSize {
        guard natural.width > 0, natural.height > 0 else { return hueco }
        let k = min(hueco.width / natural.width, hueco.height / natural.height, agrandar ? .infinity : max(1, minimo / natural.width))
        return CGSize(width: natural.width * k, height: natural.height * k)
    }
}

/// Marca cual de las vistas de `AlAnchoDeLaFoto` es la foto.
struct EsLaFoto: LayoutValueKey {
    static let defaultValue = false
}

/// **La burbuja, del ancho de su foto**: lo demas (la cita, el pie, la hora)
/// se coloca en ese ancho, en vez de estirarla.
struct AlAnchoDeLaFoto: Layout {
    /// Para que quepan el codigo y la hora de una foto pequena.
    let minimo: CGFloat

    private func ancho(_ v: Subviews) -> CGFloat {
        max(v.first { $0[EsLaFoto.self] }?.sizeThatFits(.unspecified).width ?? 0, minimo)
    }

    private func alto(_ v: LayoutSubview, _ ancho: CGFloat) -> CGFloat {
        v.sizeThatFits(v[EsLaFoto.self] ? .unspecified : ProposedViewSize(width: ancho, height: nil)).height
    }

    func sizeThatFits(proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) -> CGSize {
        let w = ancho(subviews)
        return CGSize(width: w, height: subviews.reduce(0) { $0 + alto($1, w) })
    }

    func placeSubviews(in b: CGRect, proposal: ProposedViewSize, subviews: Subviews, cache: inout ()) {
        var y = b.minY
        for v in subviews {
            let h = alto(v, b.width)
            if v[EsLaFoto.self] {
                v.place(at: CGPoint(x: b.midX, y: y), anchor: .top, proposal: .unspecified)
            } else {
                v.place(at: CGPoint(x: b.minX, y: y), anchor: .topLeading, proposal: ProposedViewSize(width: b.width, height: h))
            }
            y += h
        }
    }
}

// MARK: - Ampliar con dos dedos

/// Quien tiene ahora los dos dedos: ampliar una foto o elegir mensajes.
@MainActor
enum DosDedos {
    static var ocupados = false
}

/// Una vista de UIKit de fondo, para saber donde esta algo en la pantalla.
struct SondaDeVista: UIViewRepresentable {
    let alTener: (UIView) -> Void

    func makeUIView(context: Context) -> UIView {
        let v = UIView()
        v.isUserInteractionEnabled = false
        alTener(v)
        return v
    }

    func updateUIView(_ v: UIView, context: Context) { alTener(v) }
}

struct AmpliarConDosDedos: ViewModifier {
    /// La imagen que ya se tiene (al momento) y la buena, para verla grande.
    let rapida: @MainActor () -> UIImage?
    let grande: @MainActor () async -> UIImage?
    @State private var zoom = ZoomSobreElChat()
    @State private var fuera = false

    func body(content: Content) -> some View {
        content
            .opacity(fuera ? 0 : 1)
            .background { SondaDeVista { zoom.vista = $0 } }
            .gesture(Pellizco { g in
                zoom.seguir(g, rapida: rapida, grande: grande) { fuera = $0 }
            })
    }
}

private struct Pellizco: UIGestureRecognizerRepresentable {
    let alMover: @MainActor (UIPinchGestureRecognizer) -> Void

    func makeCoordinator(converter: CoordinateSpaceConverter) -> Delegado { Delegado() }

    func makeUIGestureRecognizer(context: Context) -> UIPinchGestureRecognizer {
        let g = UIPinchGestureRecognizer()
        g.delegate = context.coordinator
        return g
    }

    func handleUIGestureRecognizerAction(_ g: UIPinchGestureRecognizer, context: Context) { alMover(g) }

    final class Delegado: NSObject, UIGestureRecognizerDelegate {
        func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool { !DosDedos.ocupados }
    }
}

/// La foto fuera de su burbuja, encima de todo, mientras duran los dedos.
@MainActor
final class ZoomSobreElChat {
    weak var vista: UIView?
    private var fondo: UIView?
    private var foto: UIView?
    private var caja = CGRect.zero
    private var desde = CGPoint.zero
    private var ultimo = CGPoint.zero
    private weak var lista: UIScrollView?
    private var trayendo: Task<Void, Never>?

    /// Menos que su tamano cede un poco; mas de seis veces, no.
    static func escala(_ s: CGFloat) -> CGFloat { s < 1 ? 1 - (1 - s) * 0.35 : min(s, 6) }

    /// El centro de la foto para que lo que se cogio siga bajo los dedos.
    static func centro(_ caja: CGRect, desde: CGPoint, ahora: CGPoint, escala: CGFloat) -> CGPoint {
        CGPoint(x: ahora.x + (caja.midX - desde.x) * escala, y: ahora.y + (caja.midY - desde.y) * escala)
    }

    func seguir(_ g: UIPinchGestureRecognizer, rapida: @MainActor () -> UIImage?,
                grande: @escaping @MainActor () async -> UIImage?, fuera: @escaping (Bool) -> Void) {
        switch g.state {
        case .began: empezar(g, rapida: rapida, grande: grande, fuera: fuera)
        case .changed: mover(g)
        case .ended, .cancelled, .failed: soltar(fuera)
        default: break
        }
    }

    private func empezar(_ g: UIPinchGestureRecognizer, rapida: @MainActor () -> UIImage?,
                         grande: @escaping @MainActor () async -> UIImage?, fuera: @escaping (Bool) -> Void) {
        guard foto == nil, let vista, let ventana = vista.window else { return }
        caja = vista.convert(vista.bounds, to: ventana)
        guard caja.width > 1, caja.height > 1 else { return }
        let encima: UIView
        if let i = rapida() {
            let v = UIImageView(image: i)
            v.contentMode = .scaleAspectFill
            v.clipsToBounds = true
            encima = v
        } else if let v = ventana.resizableSnapshotView(from: caja, afterScreenUpdates: false, withCapInsets: .zero) {
            encima = v
        } else {
            return
        }
        let f = UIView(frame: ventana.bounds)
        f.backgroundColor = .black
        f.alpha = 0
        f.isUserInteractionEnabled = false
        encima.isUserInteractionEnabled = false
        encima.frame = caja
        ventana.addSubview(f)
        ventana.addSubview(encima)
        (fondo, foto) = (f, encima)
        desde = g.location(in: ventana)
        ultimo = desde
        DosDedos.ocupados = true
        // El chat, quieto mientras tanto.
        var v = vista.superview
        while let w = v, !(w is UIScrollView) { v = w.superview }
        lista = v as? UIScrollView
        lista?.panGestureRecognizer.isEnabled = false
        fuera(true)
        mover(g)
        trayendo = Task { [weak self] in
            guard let buena = await grande(), !Task.isCancelled, let iv = self?.foto as? UIImageView else { return }
            iv.image = buena
        }
    }

    private func mover(_ g: UIPinchGestureRecognizer) {
        guard let foto, let ventana = foto.window else { return }
        // Con un dedo solo, el sitio da un salto: vale el ultimo.
        if g.numberOfTouches >= 2 { ultimo = g.location(in: ventana) }
        let s = Self.escala(g.scale)
        foto.transform = CGAffineTransform(scaleX: s, y: s)
        foto.center = Self.centro(caja, desde: desde, ahora: ultimo, escala: s)
        fondo?.alpha = min(0.7, max(0, (s - 1) * 0.9))
    }

    private func soltar(_ fuera: @escaping (Bool) -> Void) {
        guard let foto else { return }
        trayendo?.cancel()
        lista?.panGestureRecognizer.isEnabled = true
        // Que se pueda empezar otro mientras este vuelve.
        let (fondo, caja) = (self.fondo, self.caja)
        self.fondo = nil
        self.foto = nil
        UIView.animate(withDuration: 0.32, delay: 0, usingSpringWithDamping: 0.86, initialSpringVelocity: 0) {
            foto.transform = .identity
            foto.frame = caja
            fondo?.alpha = 0
        } completion: { _ in
            fuera(false)
            DosDedos.ocupados = false
            // Un fotograma mas: que la de la burbuja ya este.
            DispatchQueue.main.async {
                foto.removeFromSuperview()
                fondo?.removeFromSuperview()
            }
        }
    }
}
