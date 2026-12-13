//! **Donde cae la barra inferior** de la lista de chats (Android 0.284,
//! `BarraInferior`: el reparto del ancho). Lo que va en ella y como se
//! guarda es de `pindesk_store::barra_inferior`; lo pinta
//! `ventana_chat/barra_inferior.rs`.
//!
//! La barra va **abajo de la columna de la lista**, en una franja que la
//! lista le deja (`chat::Disposicion::poner_barra_inferior`): asi la ultima
//! fila nunca queda debajo, y el «+» de chat nuevo, que cuelga del final de
//! las filas, queda justo encima de ella a la derecha, como en Android.
//!
//! El reparto es el de Android en unidades logicas (los dp de alli son los
//! px a 100 % de aqui): las celdas se reparten el ancho, paran en
//! [`CELDA_MAXIMA`] (lista ancha: la barra se centra) y por debajo de
//! [`CELDA_MIN_CON_ETIQUETA`] se quedan solo con el icono (lista estrecha).

use pindesk_geom::{Punto, Rect};

/// El aire a cada lado de la barra (con el borde de la columna).
pub const MARGEN: u32 = 12;
/// Lo mas ancha que se pone: centrada, no de lado a lado.
pub const ANCHO_MAXIMO: u32 = 520;
/// El relleno de dentro de la pastilla.
pub const RELLENO: u32 = 4;
/// Por debajo de esto una celda no lleva etiqueta (solo icono).
pub const CELDA_MIN_CON_ETIQUETA: u32 = 50;
/// Una celda no se estira mas que esto.
pub const CELDA_MAXIMA: u32 = 88;
/// Lo alto de la barra con etiquetas y sin ellas.
pub const ALTO: u32 = 60;
pub const ALTO_SIN_ETIQUETAS: u32 = 52;
/// El letrero, de su tamano a lo menos que se encoge antes de cortarse.
pub const LETRA: f32 = 11.0;
pub const LETRA_MINIMA: f32 = 8.0;
/// El icono de cada celda.
pub const ICONO: u32 = 22;
/// El aire debajo de la barra y encima (entre ella y la ultima fila).
pub const AIRE_ABAJO: u32 = 8;
pub const AIRE_ARRIBA: u32 = 6;
/// Lo que la lista le deja abajo a la barra.
pub const RESERVA: u32 = ALTO + AIRE_ABAJO + AIRE_ARRIBA;

/// La franja de la barra en px fisicos.
pub fn reserva(escala_por_cien: u32) -> u32 {
    RESERVA * escala_por_cien / 100
}

/// **El reparto en unidades logicas**: lo ancho de la barra y de cada celda,
/// y si llevan etiqueta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reparto {
    pub ancho_barra: u32,
    pub celda: u32,
    pub con_etiquetas: bool,
}

impl Reparto {
    pub fn alto(&self) -> u32 {
        if self.con_etiquetas {
            ALTO
        } else {
            ALTO_SIN_ETIQUETAS
        }
    }
}

/// **Reparte `ancho` entre `celdas` celdas.** Igual que Android: en 360
/// caben cinco celdas de 65 con su etiqueta; mas estrecho, solo los
/// iconos; mas ancho, las celdas paran en [`CELDA_MAXIMA`].
///
/// Sin celda de perfil (Android 0.286, 12-dic-2026, el usuario: «el
/// usuario tiene que estar dentro de Ajustes»): la cuenta es la cabecera de
/// arriba de los ajustes (`ajustes_en_el_chat`) y su hueco se reparte entre
/// las demas.
pub fn reparto(ancho: u32, celdas: u32) -> Reparto {
    let barra = ancho.saturating_sub(2 * MARGEN).min(ANCHO_MAXIMO);
    let util = barra.saturating_sub(2 * RELLENO);
    let celda = util.checked_div(celdas).unwrap_or(0).min(CELDA_MAXIMA);
    Reparto {
        ancho_barra: 2 * RELLENO + celda * celdas,
        celda,
        con_etiquetas: celda >= CELDA_MIN_CON_ETIQUETA,
    }
}

/// **La barra colocada** en px fisicos.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Barra {
    /// La pastilla entera.
    pub pastilla: Rect,
    /// Cada celda, de izquierda a derecha.
    pub celdas: Vec<Rect>,
    pub con_etiquetas: bool,
}

/// Lo que hay bajo un punto de la barra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sitio {
    Celda(usize),
    /// Dentro de la pastilla, entre celdas: no hace nada.
    Pastilla,
}

impl Barra {
    pub fn en(&self, p: Punto) -> Option<Sitio> {
        if !self.pastilla.contiene(p) {
            return None;
        }
        if let Some(i) = self.celdas.iter().position(|c| c.contiene(p)) {
            return Some(Sitio::Celda(i));
        }
        Some(Sitio::Pastilla)
    }
}

/// **Coloca la barra** en su `franja` (la que deja la lista abajo; ver
/// [`reserva`]): `celdas` celdas, centrada y pegada abajo con su aire. Sin
/// sitio, `None`.
pub fn disponer(franja: Rect, escala_por_cien: u32, celdas: usize) -> Option<Barra> {
    let escala = escala_por_cien.max(1);
    let e = |v: u32| v * escala / 100;
    if franja.ancho == 0 || franja.alto == 0 || celdas == 0 {
        return None;
    }
    let r = reparto(franja.ancho * 100 / escala, celdas as u32);
    if r.ancho_barra == 0 {
        return None;
    }
    let relleno = e(RELLENO);
    let celda = e(r.celda);
    let ancho = (2 * relleno + celda * celdas as u32).min(franja.ancho);
    let alto = e(r.alto()).min(franja.alto);
    let pastilla = Rect {
        x: franja.x + (franja.ancho as i32 - ancho as i32) / 2,
        y: franja.abajo() - alto as i32 - e(AIRE_ABAJO).min(franja.alto - alto) as i32,
        ancho,
        alto,
    };
    let dentro_y = pastilla.y + relleno as i32;
    let dentro_alto = alto.saturating_sub(2 * relleno);
    let celdas: Vec<Rect> = (0..celdas as i32)
        .map(|i| Rect {
            x: pastilla.x + relleno as i32 + i * celda as i32,
            y: dentro_y,
            ancho: celda,
            alto: dentro_alto,
        })
        .collect();
    Some(Barra {
        pastilla,
        celdas,
        con_etiquetas: r.con_etiquetas,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_360_caben_las_cinco_celdas_con_etiqueta() {
        // Las de `BarraInferiorTest` de Android 0.286: sin perfil, cinco
        // celdas de 65.
        let r = reparto(360, 5);
        assert!(r.con_etiquetas, "{r:?}");
        assert!(r.ancho_barra <= 360 - 2 * MARGEN, "{r:?}");
        assert_eq!(r.celda, 65, "{r:?}");
        assert_eq!(r.ancho_barra, 2 * RELLENO + 5 * r.celda);
    }

    #[test]
    fn en_840_la_barra_se_centra_con_su_ancho_maximo() {
        let r = reparto(840, 5);
        assert!(r.con_etiquetas);
        assert!(r.ancho_barra <= ANCHO_MAXIMO, "{r:?}");
        assert_eq!(r.celda, CELDA_MAXIMA);
    }

    #[test]
    fn estrecha_se_queda_con_los_iconos_y_nunca_se_sale() {
        assert!(!reparto(260, 5).con_etiquetas);
        for ancho in (200..1400).step_by(20) {
            for n in 2..=5 {
                let x = reparto(ancho, n);
                assert!(x.ancho_barra <= ancho - 2 * MARGEN, "{ancho} {n} {x:?}");
            }
        }
    }

    fn franja(ancho: u32, escala: u32) -> Rect {
        Rect {
            x: 0,
            y: 500,
            ancho,
            alto: reserva(escala),
        }
    }

    #[test]
    fn la_barra_va_centrada_abajo_de_su_franja_y_las_celdas_seguidas() {
        for escala in [100, 125, 150, 200] {
            for ancho in [260, 340, 365, 540] {
                let f = franja(ancho * escala / 100, escala);
                let b = disponer(f, escala, 5).unwrap();
                assert!(
                    b.pastilla.x >= f.x && b.pastilla.derecha() <= f.derecha(),
                    "{b:?}"
                );
                assert!(
                    b.pastilla.y >= f.y && b.pastilla.abajo() <= f.abajo(),
                    "{b:?}"
                );
                let izq = b.pastilla.x - f.x;
                let der = f.derecha() - b.pastilla.derecha();
                assert!((izq - der).abs() <= 1, "centrada: {izq} {der}");
                for w in b.celdas.windows(2) {
                    assert_eq!(w[0].derecha(), w[1].x, "sin huecos ni solapes");
                }
                assert!(b.celdas.last().unwrap().derecha() <= b.pastilla.derecha());
            }
        }
    }

    #[test]
    fn la_lista_minima_lleva_iconos_y_la_de_fabrica_etiquetas() {
        // La lista mas estrecha (`chat::LISTA_MINIMA`) y la de fabrica en
        // una ventana de 1024 (cinco catorceavos).
        let estrecha = disponer(franja(260, 100), 100, 5).unwrap();
        assert!(!estrecha.con_etiquetas);
        let normal = disponer(franja(1024 * 5 / 14, 100), 100, 5).unwrap();
        assert!(normal.con_etiquetas);
    }

    #[test]
    fn el_clic_cae_en_su_celda() {
        let b = disponer(franja(400, 100), 100, 4).unwrap();
        let centro = |r: Rect| Punto {
            x: r.x + r.ancho as i32 / 2,
            y: r.y + r.alto as i32 / 2,
        };
        for (i, c) in b.celdas.iter().enumerate() {
            assert_eq!(b.en(centro(*c)), Some(Sitio::Celda(i)));
        }
        assert_eq!(b.en(Punto { x: 1, y: 501 }), None, "fuera de la pastilla");
    }

    #[test]
    fn sin_sitio_no_hay_barra() {
        assert_eq!(disponer(franja(0, 100), 100, 5), None);
        assert_eq!(disponer(franja(400, 100), 100, 0), None);
    }
}
