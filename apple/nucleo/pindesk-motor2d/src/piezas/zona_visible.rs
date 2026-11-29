//! **Donde se ve el documento con el panel de piezas abierto**
//! (`ZonaVisible` del movil, Android 0.250, 23-nov-2026; el usuario: «la
//! pieza tiene que quedar en la zona VISIBLE del documento, nunca detras de
//! la tarjeta o del panel»).
//!
//! Todo va en las mismas unidades (la pantalla, o la capa si ya se
//! convirtio): el lienzo entero y lo que lo tapa —el panel de piezas, la
//! barra de herramientas, la franja de arriba—. Es geometria sin pantalla,
//! para probarla sola.

/// Una caja alineada con los ejes: de `(x1, y1)` a `(x2, y2)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Caja {
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

impl Caja {
    pub const fn nueva(x1: f64, y1: f64, x2: f64, y2: f64) -> Caja {
        Caja { x1, y1, x2, y2 }
    }

    /// La de una tupla `(x0, y0, x1, y1)` como las de `Elemento::caja`.
    pub fn de_tupla(c: (f32, f32, f32, f32)) -> Caja {
        Caja::nueva(c.0 as f64, c.1 as f64, c.2 as f64, c.3 as f64)
    }

    pub fn ancho(&self) -> f64 {
        self.x2 - self.x1
    }

    pub fn alto(&self) -> f64 {
        self.y2 - self.y1
    }

    pub fn centro(&self) -> (f64, f64) {
        ((self.x1 + self.x2) / 2.0, (self.y1 + self.y2) / 2.0)
    }

    /// Si tiene algo dentro (ancho y alto positivos).
    pub fn con_area(&self) -> bool {
        self.ancho() > 0.0 && self.alto() > 0.0
    }

    fn area(&self) -> f64 {
        self.ancho() * self.alto()
    }
}

/// **Lo que queda de `lienzo` sin `tapas`.** Cada tapa se quita por el lado
/// que mas deja libre (una hoja de abajo se come la parte de abajo; un panel
/// lateral, su lado), empezando por la mas grande. Si una tapa lo cubriera
/// todo, se queda lo que hubiera antes de ella: mejor un sitio tapado a
/// medias que ninguno.
pub fn de(lienzo: Caja, tapas: &[Caja]) -> Caja {
    let mut tapas: Vec<Caja> = tapas.iter().copied().filter(Caja::con_area).collect();
    tapas.sort_by(|a, b| b.area().total_cmp(&a.area()));
    let mut r = lienzo;
    for t in tapas {
        if t.x2 <= r.x1 || t.x1 >= r.x2 || t.y2 <= r.y1 || t.y1 >= r.y2 {
            continue;
        }
        let opciones = [
            // Arriba de la tapa, debajo, a su izquierda y a su derecha.
            Caja::nueva(r.x1, r.y1, r.x2, r.y2.min(t.y1)),
            Caja::nueva(r.x1, r.y1.max(t.y2), r.x2, r.y2),
            Caja::nueva(r.x1, r.y1, r.x2.min(t.x1), r.y2),
            Caja::nueva(r.x1.max(t.x2), r.y1, r.x2, r.y2),
        ];
        // La primera de las mas grandes, como `maxByOrNull` del movil.
        let mut mejor: Option<Caja> = None;
        for o in opciones.into_iter().filter(Caja::con_area) {
            if mejor.is_none_or(|m| o.area() > m.area()) {
                mejor = Some(o);
            }
        }
        if let Some(m) = mejor {
            r = m;
        }
    }
    r
}

/// **Cuanto correr `caja` para que quede dentro de `zona`**: con `centrar`,
/// al centro de la zona; si no, lo justo para que no se salga. Si es mas
/// grande que la zona, se pega a su esquina de arriba a la izquierda (lo
/// que se lee primero: el titulo de una nota, la cabecera del kit).
pub fn encajar(caja: Caja, zona: Caja, centrar: bool) -> (f64, f64) {
    fn eje(a1: f64, a2: f64, z1: f64, z2: f64, centrar: bool) -> f64 {
        let mut d = if centrar {
            (z1 + z2) / 2.0 - (a1 + a2) / 2.0
        } else {
            0.0
        };
        let (n1, n2) = (a1 + d, a2 + d);
        if n2 - n1 >= z2 - z1 {
            return z1 - a1;
        }
        if n1 < z1 {
            d += z1 - n1;
        } else if n2 > z2 {
            d -= n2 - z2;
        }
        d
    }
    (
        eje(caja.x1, caja.x2, zona.x1, zona.x2, centrar),
        eje(caja.y1, caja.y2, zona.y1, zona.y2, centrar),
    )
}

/// Si alguna de `tapas` pisa `caja`.
pub fn solapa(caja: Caja, tapas: &[Caja]) -> bool {
    tapas
        .iter()
        .any(|t| caja.x1 < t.x2 && caja.x2 > t.x1 && caja.y1 < t.y2 && caja.y2 > t.y1)
}
