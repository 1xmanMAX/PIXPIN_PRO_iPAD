// **Elegir mensajes deslizando dos dedos** (el usuario, 25-dic-2026; como en
// Correo y en Telegram): se apoyan los dos y se baja o se sube; lo de entre
// medias queda elegido, y volviendo atras se suelta. Si el primero ya estaba
// elegido, el gesto los quita. Cerca del borde, el chat se desplaza solo.

import SwiftUI
import UIKit

/// Donde esta cada mensaje que hay en pantalla.
@MainActor
final class FilasALaVista {
    private let vistas = NSMapTable<NSString, UIView>.strongToWeakObjects()

    func apuntar(_ id: String, _ v: UIView) { vistas.setObject(v, forKey: id as NSString) }

    /// El mensaje a la altura `y` de `s` (o el mas cercano).
    func cual(y: CGFloat, en s: UIScrollView) -> String? {
        var mejor: (d: CGFloat, id: String)?
        var sinVista: [NSString] = []
        for case let k as NSString in vistas.keyEnumerator() {
            guard let v = vistas.object(forKey: k), v.window != nil else {
                sinVista.append(k)
                continue
            }
            let c = v.convert(v.bounds, to: s)
            let d = y < c.minY ? c.minY - y : (y > c.maxY ? y - c.maxY : 0)
            if d < mejor?.d ?? .infinity { mejor = (d, k as String) }
        }
        for k in sinVista { vistas.removeObject(forKey: k) }
        return mejor?.id
    }
}

@MainActor
final class ElegirConDosDedos: NSObject, UIGestureRecognizerDelegate {
    let filas = FilasALaVista()
    /// Los mensajes que se ven, en orden; los elegidos; y ponerlos.
    var orden: () -> [String] = { [] }
    var elegidos: () -> Set<String> = { [] }
    var poner: (Set<String>, String) -> Void = { _, _ in }

    private weak var lista: UIScrollView?
    private let pan = UIPanGestureRecognizer()
    private var base: Set<String> = []
    private var primero: String?
    private var ultimo: String?
    private var quitando = false
    private var reloj: CADisplayLink?

    /// Lo elegido al ir de `a` a `b`, partiendo de lo que habia.
    nonisolated static func resultado(base: Set<String>, orden: [String], de a: String, a b: String,
                                      quitando: Bool) -> Set<String> {
        guard let i = orden.firstIndex(of: a), let j = orden.firstIndex(of: b) else { return base }
        let tramo = orden[min(i, j)...max(i, j)]
        return quitando ? base.subtracting(tramo) : base.union(tramo)
    }

    func ir(a s: UIScrollView) {
        guard s !== lista else { return }
        pan.view?.removeGestureRecognizer(pan)
        lista = s
        // Desplazar, con uno: los dos dedos son para elegir y ampliar.
        s.panGestureRecognizer.maximumNumberOfTouches = 1
        pan.minimumNumberOfTouches = 2
        pan.maximumNumberOfTouches = 2
        pan.delegate = self
        pan.removeTarget(self, action: nil)
        pan.addTarget(self, action: #selector(mover(_:)))
        s.addGestureRecognizer(pan)
    }

    /// De arriba abajo (o al reves): de lado y separando los dedos, no.
    func gestureRecognizerShouldBegin(_ g: UIGestureRecognizer) -> Bool {
        guard g === pan, !DosDedos.ocupados else { return false }
        let v = pan.velocity(in: lista)
        return abs(v.y) > abs(v.x)
    }

    @objc private func mover(_ g: UIPanGestureRecognizer) {
        guard let s = lista else { return }
        switch g.state {
        case .began:
            // Donde se apoyaron, no donde el gesto se reconocio.
            let y = g.location(in: s).y - g.translation(in: s).y
            guard let id = filas.cual(y: y, en: s) else { return }
            DosDedos.ocupados = true
            base = elegidos()
            primero = id
            ultimo = nil
            quitando = base.contains(id)
            alDia()
            let r = CADisplayLink(target: self, selector: #selector(fotograma))
            r.add(to: .main, forMode: .common)
            reloj = r
        case .changed:
            alDia()
        default:
            reloj?.invalidate()
            reloj = nil
            if primero != nil { DosDedos.ocupados = false }
            primero = nil
        }
    }

    private func alDia() {
        guard let s = lista, let primero, let id = filas.cual(y: pan.location(in: s).y, en: s), id != ultimo else { return }
        ultimo = id
        UISelectionFeedbackGenerator().selectionChanged()
        poner(Self.resultado(base: base, orden: orden(), de: primero, a: id, quitando: quitando), id)
    }

    /// Cerca de los bordes, el chat sube o baja (mas deprisa cuanto mas).
    @objc private func fotograma() {
        guard let s = lista, primero != nil else { return }
        let y = pan.location(in: s).y - s.contentOffset.y
        let arriba = s.adjustedContentInset.top + 60, abajo = s.bounds.height - s.adjustedContentInset.bottom - 60
        let d = y < arriba ? (y - arriba) / 6 : (y > abajo ? (y - abajo) / 6 : 0)
        guard d != 0 else { return }
        let minimo = -s.adjustedContentInset.top
        let maximo = max(minimo, s.contentSize.height + s.adjustedContentInset.bottom - s.bounds.height)
        s.contentOffset.y = min(max(s.contentOffset.y + max(-14, min(14, d)), minimo), maximo)
        alDia()
    }
}
