// **El gesto con que se anota encima de un documento** (PDF, Word, libros,
// Markdown, hojas de calculo y paginas), uno solo para todos.
//
// El lapiz pinta siempre. El dedo, si toca (en el iPhone, siempre: no hay
// Pencil): **uno pinta y dos mueven y acercan**, como en el lienzo y en los
// planos. Antes el primer dedo se quedaba con todo: al posar el segundo ya
// habia empezado un trazo, y el sistema no dejaba ni desplazar ni pellizcar
// (dos gestos no van a la vez). Ahora el trazo del dedo no excluye a esos
// dos, y en cuanto llega otro dedo se deshace.

import PixPinCore
import UIKit

/// Lo que hace un toque que llega.
enum QueHaceElToque: Equatable {
    /// Empieza un trazo.
    case empieza
    /// Era para mover o acercar: el trazo del dedo se deja.
    case cancela
    /// El lapiz manda: se deja lo del dedo (la palma) y empieza el suyo.
    case releva
    /// No es para la tinta.
    case nada

    /// `trazando`: hay un trazo en marcha, y si es de un dedo
    /// (`trazaElDedo`). `esDedo`: el que llega. `dedos`: los que hay
    /// apoyados, con el.
    static func al(trazando: Bool, trazaElDedo: Bool, esDedo: Bool, dedos: Int) -> QueHaceElToque {
        if trazando {
            guard trazaElDedo else { return .nada }
            return esDedo ? .cancela : .releva
        }
        return esDedo && dedos > 1 ? .nada : .empieza
    }
}

/// Recoge el Apple Pencil (y el dedo o el raton si toca) para la tinta.
/// Empieza en cuanto se apoya: el desplazamiento no se lo lleva.
final class GestoDeTinta: UIGestureRecognizer {
    /// Si ese toque es para la tinta (lo dice el visor).
    var aceptar: ((UITouch) -> Bool)?
    var trazo: ((FasePuntero, [UITouch]) -> Void)?
    private var activo: UITouch?
    /// El trazo en marcha es de un dedo.
    var trazaElDedo = false

    /// El dedo no quita el sitio a mover y acercar con dos dedos.
    override func canPrevent(_ otro: UIGestureRecognizer) -> Bool {
        if trazaElDedo {
            if otro is UIPinchGestureRecognizer { return false }
            if let pan = otro as? UIPanGestureRecognizer, pan.minimumNumberOfTouches > 1 { return false }
        }
        return super.canPrevent(otro)
    }

    override func touchesBegan(_ touches: Set<UITouch>, with event: UIEvent) {
        let dedos = event.allTouches?.filter { $0.type == .direct && $0.phase != .ended && $0.phase != .cancelled }.count ?? 0
        for t in touches {
            switch QueHaceElToque.al(trazando: activo != nil, trazaElDedo: trazaElDedo,
                                     esDedo: t.type == .direct, dedos: dedos) {
            case .empieza where aceptar?(t) == true:
                activo = t
                trazaElDedo = t.type == .direct
                state = .began
                trazo?(.pulsar, [t])
            case .releva where aceptar?(t) == true:
                if let a = activo { trazo?(.cancelar, [a]) }
                activo = t
                trazaElDedo = false
                state = .changed
                trazo?(.pulsar, [t])
            case .cancela:
                if let a = activo { trazo?(.cancelar, [a]) }
                activo = nil
                state = .cancelled
                return
            default:
                ignore(t, for: event)
            }
        }
    }

    override func touchesMoved(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let a = activo, touches.contains(a) else { return }
        trazo?(.mover, event.coalescedTouches(for: a) ?? [a])
        state = .changed
    }

    override func touchesEnded(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let a = activo, touches.contains(a) else { return }
        trazo?(.soltar, [a])
        activo = nil
        state = .ended
    }

    override func touchesCancelled(_ touches: Set<UITouch>, with event: UIEvent) {
        guard let a = activo, touches.contains(a) else { return }
        trazo?(.cancelar, [a])
        activo = nil
        state = .cancelled
    }

    override func reset() {
        super.reset()
        activo = nil
        trazaElDedo = false
    }
}
