//! **Mirar con el raton como en un juego** (12-dic-2026, el usuario: «el
//! raton es donde estoy mirando, sin clic ni arrastrar»): paseando, el
//! cursor se captura y cada movimiento del raton gira la vista. Aqui, las
//! cuentas puras: lo movido (cuentas del raton, de la entrada cruda) que se
//! junta entre fotograma y fotograma, los grados que da con la sensibilidad
//! de los ajustes, y que hace Esc y el clic segun este o no capturado.
//! Lo de Windows (capturar, esconder y soltar el cursor) es de la ventana.

/// Radianes que gira la vista por cada cuenta del raton con la sensibilidad
/// 1: una vuelta entera son unas 3.100 cuentas (10 cm con un raton de
/// 800 ppp), como la sensibilidad de siempre de un juego de tiros.
pub const RADIANES_POR_CUENTA: f64 = 0.002;

/// Lo mas que se cuenta de una vez (un salto de un raton absoluto, de un
/// escritorio remoto, no da diez vueltas).
pub const CUENTAS_MAX: i64 = 2_000;

/// **Lo movido y aun no mirado**: se suma con cada mensaje de la entrada
/// cruda y se toma una vez por fotograma.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Movido {
    dx: i64,
    dy: i64,
}

impl Movido {
    /// Sumar lo que trae un mensaje (cuentas; `dy` positivo, hacia abajo).
    pub fn sumar(&mut self, dx: i32, dy: i32) {
        self.dx = (self.dx + i64::from(dx)).clamp(-CUENTAS_MAX, CUENTAS_MAX);
        self.dy = (self.dy + i64::from(dy)).clamp(-CUENTAS_MAX, CUENTAS_MAX);
    }

    pub fn vacio(&self) -> bool {
        self.dx == 0 && self.dy == 0
    }

    /// Tomar lo movido (y dejarlo a cero).
    pub fn tomar(&mut self) -> (i64, i64) {
        let r = (self.dx, self.dy);
        *self = Movido::default();
        r
    }
}

/// **El giro de lo movido**: `(d_rumbo, d_cabeceo)` en radianes para
/// [`super::mirar`] (que deja el cabeceo entre sus topes). A la derecha se
/// mira a la derecha (el rumbo va contra el reloj: baja) y hacia uno (abajo
/// en la mesa), abajo. La sensibilidad, la de los ajustes del paseo
/// ([`super::juego::sensibilidad`]).
pub fn giro(dx: i64, dy: i64, sensibilidad: f64) -> (f64, f64) {
    let k = RADIANES_POR_CUENTA * super::juego::sensibilidad(sensibilidad);
    (-(dx as f64) * k, -(dy as f64) * k)
}

/// **Un raton absoluto** (escritorio remoto, una tableta) da donde esta, de
/// 0 a 65.535 en todo el escritorio, no lo movido: lo movido desde el
/// anterior, en pixeles de una pantalla de `pantalla` pixeles. Sin anterior,
/// nada.
pub fn de_absoluto(
    antes: Option<(i32, i32)>,
    ahora: (i32, i32),
    pantalla: (i32, i32),
) -> (i32, i32) {
    let Some((x0, y0)) = antes else {
        return (0, 0);
    };
    let escala = |d: i32, lado: i32| (i64::from(d) * i64::from(lado.max(1)) / 65_535) as i32;
    (
        escala(ahora.0 - x0, pantalla.0),
        escala(ahora.1 - y0, pantalla.1),
    )
}

/// Lo que hace una tecla o un clic del paseo segun el raton.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accion {
    /// Soltar el raton (sigue el paseo).
    Soltar,
    /// Capturar el raton para mirar con el.
    Capturar,
    /// Salir del paseo.
    Salir,
    /// Elegir lo que hay en la mira.
    Elegir,
}

/// **Esc**: con el raton capturado lo suelta; suelto, sale del paseo (un
/// segundo Esc).
pub fn al_esc(capturado: bool) -> Accion {
    if capturado {
        Accion::Soltar
    } else {
        Accion::Salir
    }
}

/// **El clic izquierdo en la vista**: con el raton capturado elige lo que
/// hay en la mira; suelto, lo vuelve a capturar (y no elige nada).
pub fn al_clic(capturado: bool) -> Accion {
    if capturado {
        Accion::Elegir
    } else {
        Accion::Capturar
    }
}

/// Cuanto se ve el aviso «Esc para soltar el raton» al capturar (ms).
pub const AVISO_MS: u64 = 4_000;

/// Si aun se ve el aviso puesto en `desde` (ms), a `ahora`.
pub fn aviso_a_la_vista(desde: Option<u64>, ahora: u64) -> bool {
    desde.is_some_and(|d| ahora >= d && ahora - d < AVISO_MS)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::paseo::{CABECEO_MAX, Cuerpo, mirar};

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn lo_movido_se_junta_y_se_toma_una_vez() {
        let mut m = Movido::default();
        assert!(m.vacio());
        m.sumar(3, -2);
        m.sumar(4, 5);
        assert_eq!(m.tomar(), (7, 3));
        assert!(m.vacio());
        assert_eq!(m.tomar(), (0, 0));
    }

    #[test]
    fn un_salto_enorme_no_da_diez_vueltas() {
        let mut m = Movido::default();
        for _ in 0..100 {
            m.sumar(i32::MAX / 2, i32::MIN / 2);
        }
        assert_eq!(m.tomar(), (CUENTAS_MAX, -CUENTAS_MAX));
    }

    #[test]
    fn a_la_derecha_se_mira_a_la_derecha_y_abajo_abajo() {
        let (dr, dc) = giro(100, 50, 1.0);
        assert!(cerca(dr, -0.2) && cerca(dc, -0.1));
        let (dr, dc) = giro(-100, -50, 1.0);
        assert!(dr > 0.0 && dc > 0.0);
    }

    #[test]
    fn la_sensibilidad_multiplica_y_tiene_topes() {
        let (a, _) = giro(100, 0, 1.0);
        let (b, _) = giro(100, 0, 2.0);
        assert!(cerca(b, 2.0 * a));
        // Fuera de los topes de los ajustes (0,4 a 2), al tope.
        assert!(cerca(giro(100, 0, 50.0).0, b));
        assert!(cerca(giro(100, 0, 0.0).0, 0.4 * a));
        assert!(cerca(giro(100, 0, f64::NAN).0, a));
    }

    #[test]
    fn una_vuelta_son_unas_3100_cuentas() {
        let (dr, _) = giro(3_142, 0, 1.0);
        assert!((dr.abs() - std::f64::consts::TAU).abs() < 0.01);
    }

    #[test]
    fn mirando_con_el_raton_el_cabeceo_no_pasa_de_89_grados() {
        let mut c = Cuerpo::default();
        for _ in 0..50 {
            let (dr, dc) = giro(0, -400, 2.0);
            c = mirar(&c, dr, dc);
        }
        assert!(cerca(c.cabeceo, CABECEO_MAX));
        assert!(cerca(CABECEO_MAX.to_degrees(), 89.0));
        for _ in 0..50 {
            let (dr, dc) = giro(0, 400, 2.0);
            c = mirar(&c, dr, dc);
        }
        assert!(cerca(c.cabeceo, -CABECEO_MAX));
    }

    #[test]
    fn el_raton_absoluto_da_lo_movido_en_pixeles() {
        assert_eq!(de_absoluto(None, (30_000, 30_000), (1920, 1080)), (0, 0));
        assert_eq!(
            de_absoluto(Some((0, 0)), (65_535, 65_535 / 2), (1920, 1080)),
            (1920, 539)
        );
        assert_eq!(
            de_absoluto(Some((65_535, 0)), (0, 0), (1920, 1080)),
            (-1920, 0)
        );
    }

    #[test]
    fn esc_suelta_y_un_segundo_esc_sale() {
        assert_eq!(al_esc(true), Accion::Soltar);
        assert_eq!(al_esc(false), Accion::Salir);
    }

    #[test]
    fn el_clic_captura_y_capturado_elige() {
        assert_eq!(al_clic(false), Accion::Capturar);
        assert_eq!(al_clic(true), Accion::Elegir);
    }

    #[test]
    fn el_aviso_se_ve_unos_segundos() {
        assert!(!aviso_a_la_vista(None, 10));
        assert!(aviso_a_la_vista(Some(1_000), 1_000));
        assert!(aviso_a_la_vista(Some(1_000), 1_000 + AVISO_MS - 1));
        assert!(!aviso_a_la_vista(Some(1_000), 1_000 + AVISO_MS));
        assert!(!aviso_a_la_vista(Some(1_000), 999));
    }
}
