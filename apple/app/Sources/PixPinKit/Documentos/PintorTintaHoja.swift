// Pinta la tinta de una hoja (un `LienzoLeido` del `EditorLienzo` que da
// `Nucleo.anotarHoja`) en un `CGContext` con la Y hacia abajo, el de una
// `UIView`. **Es el pintor del lienzo** (`PintorLienzo`): las herramientas son
// las mismas y se tienen que ver igual. Antes habia aqui otro que no sabia de
// grafito (dejaba un cuadro gris) y ponia otras letras.

import CoreGraphics
import PixPinCore

struct PintorTintaHoja {
    var lienzo: LienzoLeido

    /// Pinta todo. `limites`: lo visible, en unidades de la hoja (para el
    /// velo, que oscurece «todo lo demas»).
    func pintar(en ctx: CGContext, limites: CGRect) {
        PintorLienzo(lienzo: lienzo).pintar(en: ctx, limites: limites)
    }
}
