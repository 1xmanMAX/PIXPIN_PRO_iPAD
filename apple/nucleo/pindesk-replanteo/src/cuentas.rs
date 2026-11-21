//! **Las cuentas del replanteo** (Android 0.238, `CuentasDeReplanteo.kt`):
//! lo que se mete en la estacion total. Todo en el plano de cuadricula (sin
//! factor de escala ni curvatura: lo de un archivo de puntos de Civil 3D) y
//! en grados sexagesimales.
//!
//! - **Azimut**: desde el norte, en el sentido de las agujas, de 0° a 360°.
//! - **Angulo horizontal**: con la estacion en `estacion` y el punto atras
//!   a 0°00'00", el que hay que girar hasta el punto.
//! - **Distancia horizontal**, **desnivel** (cota del punto menos la de la
//!   estacion) e inclinada.
//! - **Rumbo**: `N 45°00'00" E`.

use crate::puntos::Punto;
use crate::texto::con_decimales;

/// El azimut de (dN, dE), en grados de 0 (incluido) a 360 (excluido); 0 si
/// no hay distancia.
pub fn azimut(d_norte: f64, d_este: f64) -> f64 {
    if d_norte == 0.0 && d_este == 0.0 {
        return 0.0;
    }
    normal(d_este.atan2(d_norte).to_degrees())
}

pub fn azimut_entre(desde: &Punto, hasta: &Punto) -> f64 {
    azimut(hasta.norte - desde.norte, hasta.este - desde.este)
}

pub fn distancia(desde: &Punto, hasta: &Punto) -> f64 {
    (hasta.norte - desde.norte).hypot(hasta.este - desde.este)
}

/// El desnivel de `desde` a `hasta` (`None` si a alguno le falta la cota).
pub fn desnivel(desde: &Punto, hasta: &Punto) -> Option<f64> {
    Some(hasta.cota? - desde.cota?)
}

/// Un angulo llevado a [0, 360).
pub fn normal(g: f64) -> f64 {
    let mut r = g % 360.0;
    if r < 0.0 {
        r += 360.0;
    }
    if r >= 360.0 - 1e-12 {
        r = 0.0;
    }
    r
}

/// El angulo horizontal en `estacion` desde `atras` (a 0°) hasta `punto`.
pub fn angulo_horizontal(estacion: &Punto, atras: &Punto, punto: &Punto) -> f64 {
    normal(azimut_entre(estacion, punto) - azimut_entre(estacion, atras))
}

/// Lo que se mete en la estacion para un punto.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DesdeLaEstacion {
    pub azimut: f64,
    pub angulo: Option<f64>,
    pub distancia: f64,
    pub desnivel: Option<f64>,
    pub inclinada: Option<f64>,
}

pub fn desde_la_estacion(
    estacion: &Punto,
    atras: Option<&Punto>,
    punto: &Punto,
) -> DesdeLaEstacion {
    let dz = desnivel(estacion, punto);
    let dh = distancia(estacion, punto);
    DesdeLaEstacion {
        azimut: azimut_entre(estacion, punto),
        angulo: atras
            .filter(|a| distancia(estacion, a) > 0.0)
            .map(|a| angulo_horizontal(estacion, a, punto)),
        distancia: dh,
        desnivel: dz,
        inclinada: dz.map(|z| dh.hypot(z)),
    }
}

/// `123°45'06"` (los segundos redondeados a `decimales_seg`; 59,99… sube al
/// minuto).
pub fn dms(grados: f64, decimales_seg: u32) -> String {
    let signo = if grados < 0.0 { "-" } else { "" };
    let potencia = 10f64.powi(decimales_seg as i32);
    let total = java_round(grados.abs() * 3600.0 * potencia);
    let unidad = (3600.0 * potencia) as i64;
    let g = total / unidad;
    let resto = total - g * unidad;
    let por_minuto = (60.0 * potencia) as i64;
    let m = resto / por_minuto;
    let s = (resto - m * por_minuto) as f64 / potencia;
    let seg = if decimales_seg == 0 {
        format!("{:02}", s as i64)
    } else {
        let d = decimales_seg as usize;
        let t = con_decimales(s, d);
        format!("{t:0>w$}", w = 3 + d)
    };
    format!("{signo}{g}°{m:02}'{seg}\"")
}

/// `Math.round`: la mitad hacia arriba.
fn java_round(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// El rumbo de un azimut: `N 45°00'00" E`, `S 30°00'00" W`.
pub fn rumbo(azimut: f64) -> String {
    let a = normal(azimut);
    if a <= 90.0 {
        format!("N {} E", dms(a, 0))
    } else if a <= 180.0 {
        format!("S {} E", dms(180.0 - a, 0))
    } else if a <= 270.0 {
        format!("S {} W", dms(a - 180.0, 0))
    } else {
        format!("N {} W", dms(360.0 - a, 0))
    }
}

/// Una distancia o una cota con sus decimales y punto decimal.
pub fn metros(v: f64, decimales: usize) -> String {
    con_decimales(v, decimales)
}

/// Con signo siempre: `+1.250`, `-0.300`.
pub fn con_signo(v: f64, decimales: usize) -> String {
    format!(
        "{}{}",
        if v >= 0.0 { "+" } else { "" },
        metros(v, decimales)
    )
}

/// **El paso de la malla** para que haya una linea cada `objetivo` metros
/// mas o menos: 1, 2 o 5 por una potencia de diez, por arriba.
pub fn paso_de_malla(objetivo: f64) -> f64 {
    if objetivo.is_nan() || objetivo <= 0.0 || !objetivo.is_finite() {
        return 1.0;
    }
    let base = 10f64.powf(objetivo.log10().floor());
    let f = objetivo / base;
    let m = if f <= 1.0 {
        1.0
    } else if f <= 2.0 {
        2.0
    } else if f <= 5.0 {
        5.0
    } else {
        10.0
    };
    m * base
}

/// Los pasos que se pueden elegir a mano (metros).
pub const PASOS: [f64; 10] = [1.0, 2.0, 5.0, 10.0, 20.0, 50.0, 100.0, 200.0, 500.0, 1000.0];

/// El texto de un paso: «1 m», «0.5 m», «1 km».
pub fn texto_de_paso(m: f64) -> String {
    if m >= 1000.0 && m % 1000.0 == 0.0 {
        format!("{} km", (m / 1000.0) as i64)
    } else if m == m.floor() {
        format!("{} m", m as i64)
    } else {
        let t = con_decimales(m, 3);
        format!("{} m", t.trim_end_matches('0').trim_end_matches('.'))
    }
}

/// **El siguiente que falta**: el pendiente mas cercano al `ultimo` hecho;
/// sin ultimo, el primero que falta. `cuenta`: si se replantea (la estacion
/// y el punto atras no).
pub fn siguiente_que_falta<'a>(
    puntos: &'a [Punto],
    hecho: impl Fn(&Punto) -> bool,
    ultimo: Option<&Punto>,
    cuenta: impl Fn(&Punto) -> bool,
) -> Option<&'a Punto> {
    let mut faltan = puntos.iter().filter(|p| cuenta(p) && !hecho(p));
    let Some(u) = ultimo else {
        return faltan.next();
    };
    let mut mejor: Option<(&Punto, f64)> = None;
    for p in faltan {
        let d = distancia(u, p);
        if mejor.is_none_or(|(_, m)| d < m) {
            mejor = Some((p, d));
        }
    }
    mejor.map(|(p, _)| p)
}

/// Lo largo de una union (cada par seguido).
pub fn largo(orden: &[Punto]) -> f64 {
    orden.windows(2).map(|w| distancia(&w[0], &w[1])).sum()
}

#[cfg(test)]
mod pruebas {
    //! `CuentasDeReplanteoTest.kt`, tal cual.
    use super::*;

    fn p(n: &str, norte: f64, este: f64, cota: Option<f64>) -> Punto {
        Punto {
            nombre: n.into(),
            norte,
            este,
            cota,
            descripcion: String::new(),
            texto_norte: norte.to_string(),
            texto_este: este.to_string(),
            texto_cota: cota.map(|c| c.to_string()),
            linea: 0,
            tomado: false,
        }
    }

    fn est() -> Punto {
        p("ST1", 5000.0, 3000.0, Some(250.0))
    }

    fn cerca(a: f64, b: f64, tol: f64) {
        assert!((a - b).abs() <= tol, "{a} != {b}");
    }

    #[test]
    fn azimut_en_los_cuatro_cuadrantes_y_en_los_ejes() {
        let e = est();
        for (n, ee, az) in [
            (5010.0, 3010.0, 45.0),
            (4990.0, 3010.0, 135.0),
            (4990.0, 2990.0, 225.0),
            (5010.0, 2990.0, 315.0),
            (5010.0, 3000.0, 0.0),
            (5000.0, 3010.0, 90.0),
            (4990.0, 3000.0, 180.0),
            (5000.0, 2990.0, 270.0),
        ] {
            cerca(azimut_entre(&e, &p("a", n, ee, None)), az, 1e-9);
        }
        assert_eq!(azimut_entre(&e, &e), 0.0);
    }

    #[test]
    fn angulo_horizontal_con_el_punto_atras_a_cero_siempre_de_0_a_360() {
        let e = est();
        let atras = p("REF", 5000.0, 3020.0, None);
        cerca(
            angulo_horizontal(&e, &atras, &p("a", 5010.0, 3010.0, None)),
            315.0,
            1e-9,
        );
        cerca(
            angulo_horizontal(&e, &atras, &p("b", 4990.0, 3010.0, None)),
            45.0,
            1e-9,
        );
        cerca(angulo_horizontal(&e, &atras, &atras), 0.0, 1e-9);
    }

    #[test]
    fn desde_la_estacion_distancia_desnivel_e_inclinada() {
        let e = est();
        let a = p("a", 5003.0, 3004.0, Some(251.25));
        let r = desde_la_estacion(&e, None, &a);
        cerca(r.distancia, 5.0, 1e-9);
        cerca(r.desnivel.unwrap(), 1.25, 1e-9);
        cerca(r.inclinada.unwrap(), 5f64.hypot(1.25), 1e-9);
        assert!(r.angulo.is_none(), "sin punto atras no hay angulo");
        let sin_cota = desde_la_estacion(
            &e,
            Some(&p("REF", 5010.0, 3000.0, None)),
            &p("x", 4996.0, 2997.0, None),
        );
        assert!(sin_cota.desnivel.is_none());
        cerca(sin_cota.angulo.unwrap(), 216.8698976, 1e-6);
        cerca(
            desnivel(&p("q", 0.0, 0.0, Some(10.0)), &p("r", 0.0, 0.0, Some(8.5))).unwrap(),
            -1.5,
            1e-12,
        );
    }

    #[test]
    fn grados_minutos_y_segundos_rumbo() {
        assert_eq!(dms(45.0, 0), "45°00'00\"");
        assert_eq!(dms(123.0 + 45.0 / 60.0 + 6.0 / 3600.0, 0), "123°45'06\"");
        assert_eq!(dms(59.9996 / 3600.0, 0), "0°01'00\"");
        assert_eq!(dms(29.99999999, 0), "30°00'00\"");
        assert_eq!(dms(12.5 + 15.5 / 3600.0, 1), "12°30'15.5\"");
        assert_eq!(rumbo(45.0), "N 45°00'00\" E");
        assert_eq!(rumbo(135.0), "S 45°00'00\" E");
        assert_eq!(rumbo(225.0), "S 45°00'00\" W");
        assert_eq!(rumbo(315.0), "N 45°00'00\" W");
        assert_eq!(normal(360.0), 0.0);
        cerca(normal(-10.0), 350.0, 1e-12);
    }

    #[test]
    fn paso_de_malla_y_escala() {
        assert_eq!(paso_de_malla(0.8), 1.0);
        assert_eq!(paso_de_malla(1.3), 2.0);
        assert_eq!(paso_de_malla(4.2), 5.0);
        assert_eq!(paso_de_malla(7.0), 10.0);
        cerca(paso_de_malla(0.31), 0.5, 1e-12);
        assert_eq!(paso_de_malla(100.0), 100.0);
        assert_eq!(texto_de_paso(1000.0), "1 km");
        assert_eq!(texto_de_paso(50.0), "50 m");
        assert_eq!(texto_de_paso(0.5), "0.5 m");
    }

    #[test]
    fn el_siguiente_que_falta_es_el_mas_cercano_al_ultimo_hecho() {
        let a = p("a", 0.0, 0.0, None);
        let b = p("b", 0.0, 100.0, None);
        let c = p("c", 0.0, 10.0, None);
        let d = p("d", 0.0, 50.0, None);
        let todos = [a.clone(), b.clone(), c.clone(), d.clone()];
        let si = |_: &Punto| true;
        assert_eq!(siguiente_que_falta(&todos, |_| false, None, si), Some(&a));
        assert_eq!(
            siguiente_que_falta(&todos, |x| *x == a, Some(&a), si),
            Some(&c)
        );
        assert_eq!(
            siguiente_que_falta(&todos, |x| *x != b, Some(&d), si),
            Some(&b)
        );
        assert_eq!(siguiente_que_falta(&todos, |_| true, Some(&a), si), None);
        assert_eq!(
            siguiente_que_falta(&todos, |_| false, None, |x| *x == c),
            Some(&c),
            "la estacion no cuenta"
        );
        cerca(largo(&[a, c, b]), 100.0, 1e-9);
    }
}
