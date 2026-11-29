//! **La lupa de la previsualizacion** (`LupaDeLaMuestra` del movil, Android
//! 0.251, 23-nov-2026): cuanto se amplia la pieza de muestra del panel y que
//! punto de ella queda en el centro de la caja.
//!
//! No guarda pixeles: `zoom` es **sobre el encaje** (1 = la pieza entera
//! cabe) y `(cx, cy)` es el punto de la pieza que va al centro, en unidades
//! de diseno **desde el centro de la pieza**. Asi se mantiene aunque la
//! pieza cambie de tamano al tocar sus ajustes, y la vista se vuelve a
//! pintar con el pintor del lienzo a la escala nueva, nitida, sin estirar un
//! mapa de bits.
//!
//! En el movil se pellizca, se arrastra y se toca dos veces; aqui la rueda
//! (con Ctrl o sin el), el pellizco del panel tactil, arrastrar, el doble
//! clic y los botones «−», «+» y «Encajar» llaman a lo mismo.

use super::zona_visible::Caja;

/// Lo que hace falta saber para las cuentas: la caja (`ancho_caja` x
/// `alto_caja` px, ya sin su margen), la pieza (`ancho_pieza` x
/// `alto_pieza` unidades, con el suyo) y el tope de pixeles por unidad del
/// encaje (`escala_maxima`, la del visor: una pieza pequena no se agranda
/// al encajar).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Marco {
    pub ancho_caja: f64,
    pub alto_caja: f64,
    pub ancho_pieza: f64,
    pub alto_pieza: f64,
    pub escala_maxima: f64,
}

impl Marco {
    /// El marco de una pieza de caja `caja` (unidades) con el margen de la
    /// muestra, [`MARGEN`] por lado.
    pub fn de(caja: Caja, ancho_caja: f64, alto_caja: f64, escala_maxima: f64) -> Marco {
        Marco {
            ancho_caja,
            alto_caja,
            ancho_pieza: caja.ancho() + 2.0 * MARGEN,
            alto_pieza: caja.alto() + 2.0 * MARGEN,
            escala_maxima,
        }
    }

    /// Pixeles por unidad con la pieza encajada.
    pub fn base(&self) -> f64 {
        if !(self.ancho_caja > 0.0
            && self.alto_caja > 0.0
            && self.ancho_pieza > 0.0
            && self.alto_pieza > 0.0)
        {
            return 1.0;
        }
        self.escala_maxima
            .min(self.ancho_caja / self.ancho_pieza)
            .min(self.alto_caja / self.alto_pieza)
            .max(0.02)
    }
}

pub const MINIMO: f64 = 0.5;
pub const MAXIMO: f64 = 6.0;
/// Lo que acerca o aleja un «+» o un «−».
pub const PASO: f64 = 1.5;
/// El margen de la muestra alrededor de la pieza, en unidades (el de la
/// exportacion).
pub const MARGEN: f64 = 10.0;
/// El tope de pixeles por unidad del encaje si no se dice otro.
pub const ESCALA_MAXIMA: f64 = 8.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lupa {
    pub zoom: f64,
    pub cx: f64,
    pub cy: f64,
}

impl Default for Lupa {
    fn default() -> Self {
        Lupa {
            zoom: 1.0,
            cx: 0.0,
            cy: 0.0,
        }
    }
}

fn finito(v: f64, si_no: f64) -> f64 {
    if v.is_finite() { v } else { si_no }
}

impl Lupa {
    pub fn nueva(zoom: f64, cx: f64, cy: f64) -> Lupa {
        Lupa { zoom, cx, cy }
    }

    /// Si esta como de fabrica: la pieza entera y centrada.
    pub fn encajada(&self) -> bool {
        (self.zoom - 1.0).abs() < 1e-3 && self.cx.abs() < 1e-6 && self.cy.abs() < 1e-6
    }

    /// El zoom en tanto por ciento, redondeado: lo que se lee junto a los
    /// botones.
    pub fn porciento(&self) -> i32 {
        (self.zoom * 100.0).round() as i32
    }

    /// Pixeles por unidad con este zoom en `m`.
    pub fn escala(&self, m: &Marco) -> f64 {
        m.base() * self.zoom
    }

    /// **Dentro de lo que se puede**: el zoom entre [`MINIMO`] y [`MAXIMO`]
    /// y el centro sin dejar hueco de mas: mientras la pieza no llena la
    /// caja en un eje, centrada en ese eje; si la desborda, que su canto
    /// llegue como mucho al de la caja.
    pub fn ajustada(&self, m: &Marco) -> Lupa {
        let z = finito(self.zoom, 1.0).clamp(MINIMO, MAXIMO);
        let s = m.base() * z;
        let holgura_x = (m.ancho_pieza / 2.0 - m.ancho_caja / (2.0 * s)).max(0.0);
        let holgura_y = (m.alto_pieza / 2.0 - m.alto_caja / (2.0 * s)).max(0.0);
        Lupa {
            zoom: z,
            cx: finito(self.cx, 0.0).clamp(-holgura_x, holgura_x),
            cy: finito(self.cy, 0.0).clamp(-holgura_y, holgura_y),
        }
    }

    /// **Pellizcar** (o la rueda): multiplica el zoom por `factor` dejando
    /// quieto el punto de la pieza que esta bajo `(fx, fy)` (px desde el
    /// centro de la caja) y mueve lo que se haya movido el par de dedos
    /// (`dx`, `dy` px).
    pub fn pellizcar(&self, m: &Marco, factor: f64, foco: (f64, f64), mueve: (f64, f64)) -> Lupa {
        let f = if factor.is_finite() && factor > 0.0 {
            factor
        } else {
            1.0
        };
        let antes = self.escala(m);
        let z = (self.zoom * f).clamp(MINIMO, MAXIMO);
        let despues = m.base() * z;
        // El punto bajo los dedos: c + f/s. Que siga ahi con la escala
        // nueva, y luego lo arrastrado.
        let (fx, fy) = foco;
        let nx = self.cx + fx / antes - fx / despues - mueve.0 / despues;
        let ny = self.cy + fy / antes - fy / despues - mueve.1 / despues;
        Lupa::nueva(z, nx, ny).ajustada(m)
    }

    /// **Arrastrar** `dx`, `dy` px: la pieza va con el raton (solo se nota
    /// si esta ampliada).
    pub fn mover(&self, m: &Marco, dx: f64, dy: f64) -> Lupa {
        self.pellizcar(m, 1.0, (0.0, 0.0), (dx, dy))
    }

    /// **Doble clic** en `(fx, fy)` (px desde el centro): encajada, amplia x2
    /// ahi; si no, vuelve a encajar.
    pub fn doble_toque(&self, m: &Marco, fx: f64, fy: f64) -> Lupa {
        if self.encajada() {
            Lupa::default().pellizcar(m, 2.0, (fx, fy), (0.0, 0.0))
        } else {
            Lupa::default()
        }
    }

    /// «+»: un paso mas cerca, sobre el centro.
    pub fn mas(&self, m: &Marco) -> Lupa {
        self.pellizcar(m, PASO, (0.0, 0.0), (0.0, 0.0))
    }

    /// «−»: un paso mas lejos, sobre el centro.
    pub fn menos(&self, m: &Marco) -> Lupa {
        self.pellizcar(m, 1.0 / PASO, (0.0, 0.0), (0.0, 0.0))
    }

    /// **Una muesca de la rueda** (`delta` como `WM_MOUSEWHEEL`, 120 por
    /// muesca, positivo hacia arriba = acercar) sobre `foco`: cada muesca,
    /// un 15 %. Las ruedas finas y los paneles tactiles viejos mandan
    /// trozos de muesca, y van en proporcion.
    pub fn rueda(&self, m: &Marco, delta: i32, foco: (f64, f64)) -> Lupa {
        let factor = 1.15f64.powf(delta as f64 / 120.0);
        self.pellizcar(m, factor, foco, (0.0, 0.0))
    }

    /// Lo que hay que pintar: el punto de la pieza (en unidades de su capa,
    /// con `caja` su caja) que va en el centro de la caja de la muestra.
    pub fn punto_central(&self, caja: Caja) -> (f64, f64) {
        let (x, y) = caja.centro();
        (x + self.cx, y + self.cy)
    }
}
