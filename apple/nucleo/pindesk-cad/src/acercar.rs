//! **Acercar el plano sin vaivén** (21-nov-2026, el dueño: «al pellizcar para
//! acercar, va y viene y es demasiado sensible»). Las cuentas, puras, del
//! visor de planos ([`crate::ventana`]):
//!
//! - [`factor_de_rueda`]: cuanto acerca un giro de rueda. Una muesca del
//!   raton (120 justos) acerca lo de siempre y la camara va suave; el
//!   pellizco del panel tactil (Ctrl con pasos que no son de 120) acerca la
//!   mitad por paso, nunca mas de [`MAXIMO_POR_PASO`] de golpe, y se aplica
//!   **en el acto**: animar un gesto que ya es continuo lo retrasaba y cada
//!   paso nuevo corregia al anterior.
//! - [`hacia`]: un paso de la camara hacia su destino. Antes el centro iba
//!   en linea recta y el tamano del pixel aparte, y el punto bajo el cursor
//!   se iba y volvia a mitad del camino; ahora la camara gira alrededor del
//!   punto fijo entre las dos (el que esta en el mismo pixel en ambas): lo
//!   que esta bajo el cursor se queda bajo el cursor todo el camino.
//!
//! Cada camara es `(centro, px)`: el punto del plano en el centro de la
//! ventana y las unidades del plano por pixel.

/// Cuanto acerca una muesca de la rueda del raton (120).
pub const POR_MUESCA: f64 = 1.25;

/// El pellizco acerca esta parte de lo que acercaria la rueda con el mismo
/// paso.
pub const GANANCIA_DEL_PELLIZCO: f64 = 0.5;

/// Lo mas que un solo paso del pellizco acerca o aleja.
pub const MAXIMO_POR_PASO: f64 = 1.15;

/// **Cuanto acerca un giro de rueda** de `delta` (+ acerca): el factor del
/// tamano del pixel (< 1 acerca) y si va en el acto (el pellizco del panel
/// tactil, que no viene en muescas de 120) en vez de suave.
pub fn factor_de_rueda(delta: i32) -> (f64, bool) {
    let muescas = -(delta as f64) / 120.0;
    if delta % 120 == 0 {
        return (POR_MUESCA.powf(muescas), false);
    }
    let f = POR_MUESCA
        .powf(muescas * GANANCIA_DEL_PELLIZCO)
        .clamp(1.0 / MAXIMO_POR_PASO, MAXIMO_POR_PASO);
    (f, true)
}

/// **Un paso de la camara `de` hacia `a`** (una parte `k` del camino, de 0 a
/// 1): el tamano del pixel avanza en escala logaritmica y el centro de forma
/// que el punto fijo entre las dos camaras se quede en su pixel. Si apenas
/// cambia el tamano (solo se mueve), el centro va en linea recta.
pub fn hacia(de: ([f64; 2], f64), a: ([f64; 2], f64), k: f64) -> ([f64; 2], f64) {
    let ((c1, p1), (c2, p2)) = (de, a);
    let px = (p1.ln() + (p2.ln() - p1.ln()) * k).exp();
    let recto = [c1[0] + (c2[0] - c1[0]) * k, c1[1] + (c2[1] - c1[1]) * k];
    if !(px.is_finite() && px > 0.0) || (p2 / p1).ln().abs() < 1e-6 {
        return (recto, if px.is_finite() && px > 0.0 { px } else { p2 });
    }
    // El punto fijo P: (P - c1) / p1 = (P - c2) / p2, en cada eje.
    let fijo = |a: f64, b: f64| (a * p2 - b * p1) / (p2 - p1);
    let p = [fijo(c1[0], c2[0]), fijo(c1[1], c2[1])];
    let s = px / p1;
    let centro = [p[0] - (p[0] - c1[0]) * s, p[1] - (p[1] - c1[1]) * s];
    if centro.iter().all(|x| x.is_finite()) {
        (centro, px)
    } else {
        (recto, px)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El pixel (respecto al centro de la ventana) de un punto del plano.
    fn pixel(c: ([f64; 2], f64), q: [f64; 2]) -> [f64; 2] {
        [(q[0] - c.0[0]) / c.1, (q[1] - c.0[1]) / c.1]
    }

    /// La camara acercada `f` dejando quieto el pixel `x` (como
    /// `Camara::zoom`).
    fn zoom(c: ([f64; 2], f64), f: f64, x: [f64; 2]) -> ([f64; 2], f64) {
        let q = [c.0[0] + x[0] * c.1, c.0[1] + x[1] * c.1];
        let px = c.1 * f;
        ([q[0] - x[0] * px, q[1] - x[1] * px], px)
    }

    #[test]
    fn lo_de_bajo_el_cursor_no_se_mueve_en_todo_el_camino() {
        let de = ([10.0, -4.0], 0.02);
        let cursor = [300.0, -120.0];
        let a = zoom(de, 1.0 / 1.25f64.powi(3), cursor);
        let bajo = [de.0[0] + cursor[0] * de.1, de.0[1] + cursor[1] * de.1];
        let mut c = de;
        for _ in 0..40 {
            c = hacia(c, a, 0.38);
            let p = pixel(c, bajo);
            assert!(
                (p[0] - cursor[0]).abs() < 1e-6 && (p[1] - cursor[1]).abs() < 1e-6,
                "el punto se fue a {p:?}"
            );
        }
        assert!((c.1 - a.1).abs() < a.1 * 1e-6);
        assert!((c.0[0] - a.0[0]).abs() < 1e-6 && (c.0[1] - a.0[1]).abs() < 1e-6);
        // Caso negativo: con el centro en linea recta (lo de antes), el
        // punto se iba de su pixel a mitad del camino.
        let k = 0.38;
        let px = (de.1.ln() + (a.1.ln() - de.1.ln()) * k).exp();
        let recto = (
            [
                de.0[0] + (a.0[0] - de.0[0]) * k,
                de.0[1] + (a.0[1] - de.0[1]) * k,
            ],
            px,
        );
        let p = pixel(recto, bajo);
        assert!((p[0] - cursor[0]).abs() > 1.0, "{p:?}");
    }

    #[test]
    fn mover_sin_acercar_va_en_linea_recta() {
        let (c, px) = hacia(([0.0, 0.0], 1.0), ([10.0, 20.0], 1.0), 0.5);
        assert_eq!((c, px), ([5.0, 10.0], 1.0));
        // Caso negativo: con k = 1 se llega justo al destino, y alejar
        // tambien deja el punto fijo en su sitio.
        let a = ([3.0, 4.0], 2.0);
        let (c, px) = hacia(([0.0, 0.0], 1.0), a, 1.0);
        assert!((c[0] - 3.0).abs() < 1e-9 && (c[1] - 4.0).abs() < 1e-9 && (px - 2.0).abs() < 1e-9);
    }

    #[test]
    fn el_pellizco_va_en_el_acto_y_mas_suave_que_la_rueda() {
        // La muesca del raton: lo de siempre, suave.
        let (f, ya) = factor_de_rueda(120);
        assert!((f - 1.0 / 1.25).abs() < 1e-12 && !ya);
        assert!((factor_de_rueda(-240).0 - 1.5625).abs() < 1e-12);
        // El pellizco: en el acto y la mitad por el mismo paso.
        let (f, ya) = factor_de_rueda(60);
        assert!(ya);
        assert!((f - 1.25f64.powf(-0.25)).abs() < 1e-12, "{f}");
        assert!(f > 1.25f64.powf(-0.5));
        // Un paso enorme del panel no salta: como mucho 1,15.
        assert!((factor_de_rueda(1_000).0 - 1.0 / MAXIMO_POR_PASO).abs() < 1e-12);
        assert!((factor_de_rueda(-1_001).0 - MAXIMO_POR_PASO).abs() < 1e-12);
        // Caso negativo: sin giro, nada.
        assert_eq!(factor_de_rueda(0), (1.0, false));
    }
}
