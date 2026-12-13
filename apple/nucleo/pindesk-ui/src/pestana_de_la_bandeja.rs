//! **La pestana de la bandeja en el borde de la pantalla** (13-dic-2026, el
//! dueno: «quiero que aparezca en todo Windows [...] de forma que este
//! siempre en el lateral de la pantalla en modo semitransparente»), como
//! logica pura: cuanto mide en cada momento, donde va y cuando crece.
//!
//! Es la pastilla de la barra plegada de los visores
//! ([`crate::panel_de_marcos::ANCHO_PLEGADO`] x
//! [`crate::panel_de_marcos::ALTO_PLEGADO`]) pegada al borde derecho del
//! monitor principal, a la altura que el usuario la deje (una fraccion del
//! area de trabajo, que se recuerda). Crece en dos casos:
//!
//! - **destello**: tras una captura ensena su miniatura un momento (lo que
//!   hacia el recuadro de la esquina de la pila de capturas);
//! - **soltar**: con algo arrastrandose encima o cerca, se hace una franja
//!   alta de «suelta aqui», y vuelve a encogerse al alejarse, soltar o
//!   cancelar. Crece y encoge con una animacion corta ([`acercar`]).

use crate::lista_de_marcos::Caja;
use crate::panel_de_marcos::{ALTO_PLEGADO, ANCHO_PLEGADO};

/// Lo que se deja alrededor de la pastilla dentro de su ventana (para la
/// sombra), salvo a la derecha, que va casi pegada al borde.
pub const MARGEN: f32 = 4.0;
pub const MARGEN_DERECHO: f32 = 2.0;
/// Lo que se acerca el arrastre al borde (logicos) para que crezca antes de
/// tocarla.
pub const HOLGURA_X: f32 = 56.0;
pub const HOLGURA_Y: f32 = 90.0;

/// Como esta la pestana.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modo {
    /// La pastilla de siempre.
    #[default]
    Reposo,
    /// Ensenando la ultima captura.
    Destello,
    /// Algo arrastrandose encima o cerca: la zona de soltar.
    Soltar,
}

/// **Lo que mide la ventana** en cada modo, en pixeles logicos.
pub fn medida(modo: Modo) -> (f32, f32) {
    let (w, h) = match modo {
        Modo::Reposo => (ANCHO_PLEGADO, ALTO_PLEGADO),
        Modo::Destello => (112.0, 88.0),
        Modo::Soltar => (136.0, 230.0),
    };
    (w + MARGEN + MARGEN_DERECHO, h + 2.0 * MARGEN)
}

/// **Donde va la ventana** de `tam` pixeles en el area de trabajo `area`:
/// pegada a su borde derecho, con su centro a la `fraccion` de su alto, sin
/// salirse por arriba ni por abajo.
pub fn colocar(area: Caja, fraccion: f32, tam: (f32, f32)) -> Caja {
    let (w, h) = (tam.0.min(area.ancho), tam.1.min(area.alto));
    let f = if fraccion.is_finite() {
        fraccion.clamp(0.0, 1.0)
    } else {
        0.5
    };
    let cy = area.y + area.alto * f;
    let y = (cy - h / 2.0).clamp(area.y, area.y + area.alto - h);
    Caja {
        x: area.x + area.ancho - w,
        y,
        ancho: w,
        alto: h,
    }
}

/// La pastilla dentro de una ventana de `ancho` x `alto` (sus margenes).
pub fn pastilla(ancho: f32, alto: f32, e: f32) -> Caja {
    Caja {
        x: MARGEN * e,
        y: MARGEN * e,
        ancho: (ancho - (MARGEN + MARGEN_DERECHO) * e).max(1.0),
        alto: (alto - 2.0 * MARGEN * e).max(1.0),
    }
}

/// **La fraccion** (0 arriba, 1 abajo) de la altura `centro_y` en `area`:
/// lo que se recuerda al soltarla tras arrastrarla por el borde.
pub fn fraccion(area: Caja, centro_y: f32) -> f32 {
    if area.alto <= 0.0 {
        return 0.5;
    }
    ((centro_y - area.y) / area.alto).clamp(0.0, 1.0)
}

/// Lee la fraccion guardada; mal escrita o fuera de rango, `None`.
pub fn leer_fraccion(texto: &str) -> Option<f32> {
    texto
        .trim()
        .parse::<f32>()
        .ok()
        .filter(|f| f.is_finite() && (0.0..=1.0).contains(f))
}

/// **Un paso de la animacion**: de `actual` hacia `objetivo` un `paso`
/// (0..1) de lo que falta, y del todo cuando falta menos de un pixel.
pub fn acercar(actual: (f32, f32), objetivo: (f32, f32), paso: f32) -> (f32, f32) {
    let uno = |a: f32, b: f32| {
        let d = b - a;
        if d.abs() < 1.0 { b } else { a + d * paso }
    };
    (uno(actual.0, objetivo.0), uno(actual.1, objetivo.1))
}

/// Si `q` cae cerca de la caja `c` (dentro de ella con `holgura` de mas
/// alrededor): un arrastre que viene hacia la pestana.
pub fn cerca(q: (f32, f32), c: Caja, holgura: (f32, f32)) -> bool {
    q.0 >= c.x - holgura.0
        && q.0 <= c.x + c.ancho + holgura.0
        && q.1 >= c.y - holgura.1
        && q.1 <= c.y + c.alto + holgura.1
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const AREA: Caja = Caja {
        x: 0.0,
        y: 0.0,
        ancho: 1920.0,
        alto: 1040.0,
    };

    #[test]
    fn va_pegada_al_borde_derecho_a_su_altura_sin_salirse() {
        let t = medida(Modo::Reposo);
        let c = colocar(AREA, 0.5, t);
        assert_eq!(c.x + c.ancho, 1920.0);
        assert!((c.y + c.alto / 2.0 - 520.0).abs() < 0.01);
        // Arriba del todo y abajo del todo: dentro del area.
        assert_eq!(colocar(AREA, 0.0, t).y, 0.0);
        let abajo = colocar(AREA, 1.0, t);
        assert_eq!(abajo.y + abajo.alto, 1040.0);
        // Caso negativo: una fraccion rota cae en medio.
        assert_eq!(colocar(AREA, f32::NAN, t), c);
    }

    #[test]
    fn crece_para_soltar_y_ensenar_la_captura() {
        let r = medida(Modo::Reposo);
        let d = medida(Modo::Destello);
        let s = medida(Modo::Soltar);
        assert!(s.0 > d.0 && d.0 > r.0);
        assert!(s.1 > d.1 && d.1 > r.1);
        let p = pastilla(r.0, r.1, 1.0);
        assert_eq!((p.ancho, p.alto), (ANCHO_PLEGADO, ALTO_PLEGADO));
    }

    #[test]
    fn la_fraccion_va_y_vuelve_y_se_lee_con_cuidado() {
        assert_eq!(fraccion(AREA, 260.0), 0.25);
        assert_eq!(fraccion(AREA, -50.0), 0.0);
        assert_eq!(leer_fraccion(" 0.25\n"), Some(0.25));
        // Caso negativo: lo que no es una fraccion no se lee.
        assert_eq!(leer_fraccion("1.5"), None);
        assert_eq!(leer_fraccion("abajo"), None);
    }

    #[test]
    fn la_animacion_llega_y_cerca_es_cerca() {
        let mut t = (30.0, 64.0);
        for _ in 0..40 {
            t = acercar(t, (136.0, 230.0), 0.35);
        }
        assert_eq!(t, (136.0, 230.0));
        let c = Caja {
            x: 1880.0,
            y: 500.0,
            ancho: 40.0,
            alto: 70.0,
        };
        assert!(cerca((1830.0, 480.0), c, (HOLGURA_X, HOLGURA_Y)));
        // Caso negativo: lejos del borde no crece.
        assert!(!cerca((1500.0, 520.0), c, (HOLGURA_X, HOLGURA_Y)));
    }
}
