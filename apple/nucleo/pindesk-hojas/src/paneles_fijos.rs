//! **Los paneles inmovilizados que se usan de verdad** (13-nov-2026, puerto
//! de `excel/PanelesFijos.kt` de Android 0.212, 9024ecef). El usuario, en el
//! movil: un «CRONOGRAMA DE OBRA» con las filas 1–6 y las columnas A–B
//! inmovilizadas; al acercar, lo fijo llenaba la pantalla y no habia forma
//! de ver el calendario de al lado. En el PC pasaba lo mismo con Ctrl+rueda.
//!
//! El archivo dice cuantas filas y columnas van fijas; aqui se decide
//! **cuantas se quedan fijas en esta ventana y con este zoom**:
//!
//! - con «Inmovilizar paneles» apagado, ninguna: la hoja es una rejilla
//!   plana que se desplaza entera;
//! - encendido, lo fijo nunca pasa de [`TOPE`] (40 %) del ancho o del alto
//!   de la zona de las celdas: se quedan fijas las primeras columnas (o
//!   filas) que caben y las demas se desplazan con el resto. Al acercar se
//!   van soltando de la ultima hacia la primera; al alejar vuelven.
//!
//! Sin ventanas: lo prueban las pruebas de abajo.

/// Lo mas que puede tapar lo fijo de la zona de las celdas, en cada eje.
pub const TOPE: f64 = 0.40;

/// Lo que queda fijo: las primeras `columnas` y `filas`, y si se solto
/// alguna de las del archivo para que quepa.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fijas {
    pub columnas: u32,
    pub filas: u32,
    pub recortadas: bool,
}

impl Fijas {
    pub const NINGUNA: Fijas = Fijas {
        columnas: 0,
        filas: 0,
        recortadas: false,
    };
}

/// **Cuantas de las `pedidas` primeras columnas (o filas) caben**: la mayor
/// `k <= pedidas` con `borde(k) * escala <= tope * zona`. `borde(k)` es
/// donde empieza la k-esima (px de hoja al 100 %, nunca decrece); `escala`,
/// px de pantalla por px de hoja; `zona`, px de pantalla de la zona. Sin
/// zona aun (la ventana sin medir) se quedan todas: no hay nada que tapar.
pub fn cuantas(pedidas: u32, borde: &dyn Fn(u32) -> f64, escala: f64, zona: f64, tope: f64) -> u32 {
    if pedidas == 0 {
        return 0;
    }
    if zona <= 0.0 || escala <= 0.0 {
        return pedidas;
    }
    let limite = tope * zona;
    if borde(pedidas) * escala <= limite {
        return pedidas;
    }
    // Busqueda binaria: la mayor k con borde(k) * escala <= limite
    // (borde(0) = 0 siempre cabe).
    let (mut lo, mut hi) = (0u32, pedidas - 1);
    while lo < hi {
        let m = (lo + hi).div_ceil(2);
        if borde(m) * escala <= limite {
            lo = m;
        } else {
            hi = m - 1;
        }
    }
    lo
}

/// **Las fijas de una hoja** con `columnas` y `filas` inmovilizadas en el
/// archivo, en una zona de `ancho` x `alto` px de pantalla con `escala` px
/// por px de hoja. `activo`: el interruptor. `x(k)`/`y(k)`: donde empieza
/// la columna o fila k.
#[allow(clippy::too_many_arguments)]
pub fn calcular(
    activo: bool,
    columnas: u32,
    filas: u32,
    x: &dyn Fn(u32) -> f64,
    y: &dyn Fn(u32) -> f64,
    escala: f64,
    ancho: f64,
    alto: f64,
) -> Fijas {
    if !activo || (columnas == 0 && filas == 0) {
        return Fijas::NINGUNA;
    }
    let c = cuantas(columnas, x, escala, ancho, TOPE);
    let f = cuantas(filas, y, escala, alto, TOPE);
    Fijas {
        columnas: c,
        filas: f,
        recortadas: c < columnas || f < filas,
    }
}

/// **El zoom alrededor del raton**, en un eje, con lo fijo que puede cambiar
/// al cambiar el zoom: `pos` es donde empieza lo que se desplaza (px de
/// hoja), `raton` el raton (px de pantalla desde la zona de las celdas),
/// `fijo0`/`fijo1` el final de lo fijo (px de hoja) antes y despues, y
/// `e0`/`e1` la escala antes y despues. Lo que estaba bajo el raton sigue
/// bajo el raton; con el raton sobre lo fijo (que no se mueve) se queda
/// como estaba.
pub fn foco(pos: f64, raton: f64, fijo0: f64, fijo1: f64, e0: f64, e1: f64) -> f64 {
    if e0 <= 0.0 || e1 <= 0.0 {
        return pos;
    }
    let en_lo_fijo0 = raton < fijo0 * e0;
    if en_lo_fijo0 && fijo1 == fijo0 {
        return pos;
    }
    // El punto de la hoja bajo el raton: en lo fijo se ve desde 0; en lo que
    // se desplaza, desde `pos`.
    let punto = if en_lo_fijo0 {
        raton / e0
    } else {
        pos + (raton - fijo0 * e0) / e0
    };
    if raton < fijo1 * e1 {
        return pos;
    }
    punto - (raton - fijo1 * e1) / e1
}

/// **Al cambiar lo fijo**, donde sigue lo que se desplaza en un eje: si se
/// miraba desde el principio de lo que se desplaza, se sigue mirando desde
/// su principio (al soltar la columna B se ve la B, no la C).
pub fn seguir_desde(pos: f64, borde_antes: f64, borde_ahora: f64) -> f64 {
    if pos <= borde_antes + 0.5 {
        borde_ahora
    } else {
        pos
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Columnas de 100 px al 100 %.
    fn x(k: u32) -> f64 {
        k as f64 * 100.0
    }
    /// Filas de 20 px.
    fn y(k: u32) -> f64 {
        k as f64 * 20.0
    }

    #[test]
    fn lo_fijo_que_cabe_se_queda_entero() {
        let f = calcular(true, 2, 6, &x, &y, 1.0, 1000.0, 600.0);
        assert_eq!(
            f,
            Fijas {
                columnas: 2,
                filas: 6,
                recortadas: false
            }
        );
    }

    #[test]
    fn al_acercar_se_sueltan_las_ultimas_y_nunca_pasa_del_40() {
        // Al 300 %: dos columnas son 600 px de 1000 (60 %): solo cabe una.
        let f = calcular(true, 2, 6, &x, &y, 3.0, 1000.0, 600.0);
        assert_eq!(f.columnas, 1);
        // Seis filas son 360 px de 600 (60 %): caben cuatro (240 px).
        assert_eq!(f.filas, 4);
        assert!(f.recortadas);
        assert!(x(f.columnas) * 3.0 <= TOPE * 1000.0);
        // Al 500 %: ninguna columna cabe (una son 500 px de 1000).
        assert_eq!(calcular(true, 2, 0, &x, &y, 5.0, 1000.0, 600.0).columnas, 0);
        // Al alejar, vuelven.
        assert_eq!(calcular(true, 2, 6, &x, &y, 0.5, 1000.0, 600.0).columnas, 2);
    }

    #[test]
    fn caso_negativo_apagado_o_sin_fijas_no_hay_nada_fijo() {
        assert_eq!(
            calcular(false, 2, 6, &x, &y, 1.0, 1000.0, 600.0),
            Fijas::NINGUNA
        );
        assert_eq!(
            calcular(true, 0, 0, &x, &y, 1.0, 1000.0, 600.0),
            Fijas::NINGUNA
        );
        // Sin medir la ventana, se quedan todas.
        assert_eq!(cuantas(3, &x, 1.0, 0.0, TOPE), 3);
    }

    #[test]
    fn la_busqueda_da_la_mayor_que_cabe_con_anchos_distintos() {
        // Anchos 50, 300, 20, 20...
        let bordes = [0.0, 50.0, 350.0, 370.0, 390.0];
        let b = |k: u32| bordes[k as usize];
        assert_eq!(cuantas(4, &b, 1.0, 1000.0, TOPE), 4);
        assert_eq!(cuantas(4, &b, 1.0, 500.0, TOPE), 1);
        assert_eq!(cuantas(4, &b, 1.0, 100.0, TOPE), 0);
    }

    #[test]
    fn el_zoom_deja_bajo_el_raton_lo_que_estaba_tambien_si_cambia_lo_fijo() {
        // Sin cambio de lo fijo, como `con_foco` de siempre.
        let pos = 500.0;
        let n = foco(pos, 400.0, 200.0, 200.0, 1.0, 2.0);
        let antes = pos + (400.0 - 200.0) / 1.0;
        let despues = n + (400.0 - 200.0 * 2.0) / 2.0;
        assert!((antes - despues).abs() < 1e-9);
        // Encima de lo fijo que no cambia, quieto.
        assert_eq!(foco(pos, 100.0, 200.0, 200.0, 1.0, 2.0), pos);
        // Lo fijo se suelta (de 200 a 100): el punto bajo el raton sigue.
        let n = foco(pos, 400.0, 200.0, 100.0, 1.0, 2.0);
        let despues = n + (400.0 - 100.0 * 2.0) / 2.0;
        assert!((antes - despues).abs() < 1e-9);
    }

    #[test]
    fn al_soltar_una_columna_se_sigue_viendo_desde_ella() {
        assert_eq!(seguir_desde(200.0, 200.0, 100.0), 100.0);
        // Caso negativo: desplazado mas alla, no se toca.
        assert_eq!(seguir_desde(900.0, 200.0, 100.0), 900.0);
    }
}
