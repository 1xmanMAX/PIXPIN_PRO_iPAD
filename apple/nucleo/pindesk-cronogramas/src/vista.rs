//! **Las cuentas de la rueda del cronograma** (22-nov-2026; 13-dic-2026).
//!
//! El plan del cronograma se acerca y se aleja dentro de la pagina
//! (`pagina::ACERCAR`, como Android desde el 12-dic-2026): el `zoom` de CSS
//! del plan, sin tocar el del navegador, para que lo pegado (los nombres, la
//! escala de fechas) siga pegado por el propio navegador. Aqui, cuanto
//! acerca cada evento de la rueda con Ctrl; el guion de la pagina hace las
//! mismas cuentas con las mismas constantes (una prueba lo vigila).
//!
//! La rueda va como en el visor de planos (`pindesk_cad::acercar`): una
//! muesca acerca [`POR_MUESCA`]; el pellizco del panel tactil (en Chromium,
//! una rueda con Ctrl) acerca la mitad ([`GANANCIA_DEL_PELLIZCO`]), nunca
//! mas de [`MAXIMO_POR_PASO`] de golpe.

/// Cuanto acerca una muesca de la rueda del raton (la de los planos).
pub const POR_MUESCA: f64 = 1.25;

/// El pellizco acerca esta parte de lo que acercarian los dedos.
pub const GANANCIA_DEL_PELLIZCO: f64 = 0.5;

/// Lo mas que un solo paso del pellizco acerca o aleja.
pub const MAXIMO_POR_PASO: f64 = 1.15;

/// Lo que mide una muesca de la rueda en el `deltaY` del navegador.
pub const PX_POR_MUESCA: f64 = 100.0;

/// **Cuanto acerca la rueda** con Ctrl (`dy`, el `deltaY` en pixeles; +
/// aleja, como el navegador): el factor de la escala (> 1 acerca) y si es
/// el pellizco del panel tactil (`muesca` falso) y no una muesca del raton.
pub fn factor_de_rueda(dy: f64, muesca: bool) -> (f64, bool) {
    if !dy.is_finite() || dy == 0.0 {
        return (1.0, false);
    }
    if muesca {
        return (POR_MUESCA.powf(-dy / PX_POR_MUESCA), false);
    }
    // El pellizco de Chromium llega como `deltaY = -100 * ln(escala)`.
    (factor_del_pellizco((-dy / PX_POR_MUESCA).exp()), true)
}

/// **El pellizco**, con su ganancia y acotado por paso: `dedos` es lo que
/// acercarian los dedos (> 1 acerca).
pub fn factor_del_pellizco(dedos: f64) -> f64 {
    if !(dedos.is_finite() && dedos > 0.0) {
        return 1.0;
    }
    dedos
        .powf(GANANCIA_DEL_PELLIZCO)
        .clamp(1.0 / MAXIMO_POR_PASO, MAXIMO_POR_PASO)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn casi(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn la_rueda_y_el_pellizco_como_en_los_planos() {
        // Una muesca hacia arriba acerca 1,25; dos hacia abajo
        // alejan 1,25².
        let (f, ya) = factor_de_rueda(-100.0, true);
        assert!(casi(f, 1.25) && !ya);
        assert!(casi(factor_de_rueda(200.0, true).0, 1.0 / 1.5625));
        // El pellizco: la mitad de lo de los dedos.
        let (f, ya) = factor_de_rueda(-100.0 * 1.1f64.ln(), false);
        assert!(casi(f, 1.1f64.sqrt()) && ya);
        // Acotado por paso, en los dos sentidos.
        assert!(casi(factor_de_rueda(-1000.0, false).0, MAXIMO_POR_PASO));
        assert!(casi(
            factor_de_rueda(1000.0, false).0,
            1.0 / MAXIMO_POR_PASO
        ));
        // Caso negativo: nada, o basura, no mueve.
        assert_eq!(factor_de_rueda(0.0, true), (1.0, false));
        assert_eq!(factor_de_rueda(f64::NAN, false), (1.0, false));
        assert_eq!(factor_del_pellizco(-2.0), 1.0);
    }
}
