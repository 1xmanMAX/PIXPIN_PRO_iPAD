// **Mover y acercar con los dedos, sujeto a ellos**, como en una foto: lo
// que hay entre los dos dedos se queda entre ellos, se abran, se cierren o
// se lleven a otro sitio. Los gestos de SwiftUI no sirven: el de pellizcar
// no dice donde van los dedos (solo donde empezaron) y el de arrastrar solo
// sigue a uno. Estos son los de UIKit, los mismos del plano y del 3D.

import SwiftUI
import UIKit

extension View {
    /// `mover`: lo corrido desde la vez anterior y con cuantos dedos.
    /// `acercar`: por cuanto y en que punto de esta vista. `conDos`: mover
    /// pide dos dedos (el de uno es de lo de dentro).
    func moverYAcercar(conDos: Bool = false, mover: @escaping (CGSize, Int) -> Void,
                       acercar: @escaping (CGFloat, CGPoint) -> Void) -> some View {
        gesture(PanConDedos(minimo: conDos ? 2 : 1, mover: mover)).gesture(PellizcoEnSuSitio(acercar: acercar))
    }
}

/// Los dos a la vez (y con nadie mas).
final class LosDosALaVez: NSObject, UIGestureRecognizerDelegate {
    func gestureRecognizer(_ g: UIGestureRecognizer,
                           shouldRecognizeSimultaneouslyWith otro: UIGestureRecognizer) -> Bool {
        otro.delegate is LosDosALaVez || otro is UIPinchGestureRecognizer
    }
}

private struct PanConDedos: UIGestureRecognizerRepresentable {
    let minimo: Int
    let mover: (CGSize, Int) -> Void

    func makeCoordinator(converter: CoordinateSpaceConverter) -> LosDosALaVez { LosDosALaVez() }

    func makeUIGestureRecognizer(context: Context) -> UIPanGestureRecognizer {
        let g = UIPanGestureRecognizer()
        g.minimumNumberOfTouches = minimo
        g.maximumNumberOfTouches = 2
        g.allowedScrollTypesMask = .continuous
        g.delegate = context.coordinator
        return g
    }

    func updateUIGestureRecognizer(_ g: UIPanGestureRecognizer, context: Context) {
        if g.minimumNumberOfTouches != minimo { g.minimumNumberOfTouches = minimo }
    }

    func handleUIGestureRecognizerAction(_ g: UIPanGestureRecognizer, context: Context) {
        guard g.state == .began || g.state == .changed else { return }
        let d = g.translation(in: g.view)
        g.setTranslation(.zero, in: g.view)
        guard d != .zero else { return }
        mover(CGSize(width: d.x, height: d.y), g.numberOfTouches)
    }
}

private struct PellizcoEnSuSitio: UIGestureRecognizerRepresentable {
    let acercar: (CGFloat, CGPoint) -> Void

    func makeCoordinator(converter: CoordinateSpaceConverter) -> LosDosALaVez { LosDosALaVez() }

    func makeUIGestureRecognizer(context: Context) -> UIPinchGestureRecognizer {
        let g = UIPinchGestureRecognizer()
        g.delegate = context.coordinator
        return g
    }

    func handleUIGestureRecognizerAction(_ g: UIPinchGestureRecognizer, context: Context) {
        guard g.state == .began || g.state == .changed else { return }
        let factor = g.scale
        g.scale = 1
        // Al levantar un dedo, el centro salta al que queda: eso no es zoom.
        guard g.numberOfTouches >= 2, factor.isFinite, factor > 0, factor != 1 else { return }
        acercar(factor, context.converter.localLocation)
    }
}
