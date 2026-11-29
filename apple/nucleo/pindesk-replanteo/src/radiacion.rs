//! **La radiacion desde la estacion** (Android 0.257, `Radiacion.kt`; el
//! usuario, topografo en Chile: «añadele la opcion para ingresar puntos de
//! la estacion total»): de lo que lee el aparato (angulo horizontal, angulo
//! cenital, distancia inclinada y altura de prisma) a las coordenadas, con
//! la estacion (E, N, Z y altura de instrumento) orientada a una referencia
//! (un azimut o un punto conocido, con la lectura que se le dio al visarla).
//!
//! Los angulos se escriben como en la libreta: **sexagesimales `g.mmss`**
//! (`45.3015` = 45° 30' 15", `45.30155` = 45° 30' 15,5"; en el PC tambien
//! `45 30 15` o `45°30'15"`) o **centesimales (gon)** (`50.0000` = 45°).
//! Todo se cuenta en grados decimales por dentro.
//!
//! Es la cuenta de siempre del levantamiento: [`crate::levantamiento::polar`]
//! (la estacion y el punto atras elegidos) la hace con [`radiar`] y
//! [`radiar_horizontal`], y los lectores de la estacion total
//! ([`crate::estacion_total`]) reducen con ellas las observaciones.

use crate::cuentas;
use crate::levantamiento;
use crate::puntos;
use crate::texto::con_decimales;

/// Como se escriben los angulos.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Unidad {
    /// `g.mmss` (o `g m s`, `g°m's"`).
    #[default]
    Sexagesimal,
    /// gon (400 la vuelta).
    Centesimal,
}

/// `Math.round` de Java: la mitad hacia arriba.
fn redondear(v: f64) -> i64 {
    (v + 0.5).floor() as i64
}

/// **`g.mmss` a grados**: `45.3015` → 45,504166…; `None` si los minutos o
/// los segundos pasan de 59.
pub fn de_gmmss(v: f64) -> Option<f64> {
    if !v.is_finite() {
        return None;
    }
    let s = if v < 0.0 { -1.0 } else { 1.0 };
    let a = v.abs();
    let mut g = a.floor();
    // Con 8 decimales: los de la cifra escrita sin el ruido de la coma flotante.
    let mut resto = redondear((a - g) * 1e8);
    if resto >= 100_000_000 {
        g += 1.0;
        resto -= 100_000_000;
    }
    let m = resto / 1_000_000;
    let seg = (resto % 1_000_000) as f64 / 10_000.0;
    if m >= 60 || seg >= 60.0 {
        return None;
    }
    Some(s * (g + m as f64 / 60.0 + seg / 3600.0))
}

/// **Grados a `g.mmss`** con `decimales_de_segundo` (0: `45.3015`; 1:
/// `45.30155`).
pub fn a_gmmss(grados: f64, decimales_de_segundo: u32) -> String {
    let s = if grados < 0.0 { "-" } else { "" };
    let factor = 10i64.pow(decimales_de_segundo);
    let mut total = redondear(grados.abs() * 3600.0 * factor as f64);
    let g = total / (3600 * factor);
    total -= g * 3600 * factor;
    let m = total / (60 * factor);
    total -= m * 60 * factor;
    let ancho = 2 + decimales_de_segundo as usize;
    format!("{s}{g}.{m:02}{total:0>ancho$}")
}

pub fn de_gon(gon: f64) -> f64 {
    gon * 0.9
}

pub fn a_gon(grados: f64) -> f64 {
    grados / 0.9
}

/// Si `t` lleva separadores de grados, minutos y segundos (`45 30 15`,
/// `45°30'15"`): entonces no es un `g.mmss`.
fn con_separadores(t: &str) -> bool {
    let t = t.trim();
    let cuerpo = t.strip_prefix(['-', '+']).unwrap_or(t);
    cuerpo
        .chars()
        .any(|c| "°º'\"′″:-".contains(c) || c.is_whitespace())
}

/// **Un angulo escrito en `u`** (con coma o punto decimal), en grados;
/// `None` si no se entiende.
pub fn angulo(t: &str, u: Unidad) -> Option<f64> {
    match u {
        Unidad::Sexagesimal if con_separadores(t) => levantamiento::angulo(t),
        Unidad::Sexagesimal => de_gmmss(puntos::numero(t, true)?.0),
        Unidad::Centesimal => Some(de_gon(puntos::numero(t, true)?.0)),
    }
}

/// Un angulo en grados escrito en `u`, para enseñarlo.
pub fn escribir(grados: f64, u: Unidad) -> String {
    match u {
        Unidad::Sexagesimal => a_gmmss(grados, 0),
        Unidad::Centesimal => con_decimales(a_gon(grados), 4),
    }
}

/// El azimut (desde el norte, en el sentido de las agujas) de (e0, n0) a
/// (e1, n1), en grados.
pub fn azimut(e0: f64, n0: f64, e1: f64, n1: f64) -> f64 {
    cuentas::azimut(n1 - n0, e1 - e0)
}

/// La distancia horizontal entre dos puntos.
pub fn distancia(e0: f64, n0: f64, e1: f64, n1: f64) -> f64 {
    (e1 - e0).hypot(n1 - n0)
}

/// La estacion: donde esta y la altura del instrumento. Sin cota, lo
/// radiado sale sin cota.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Estacion {
    pub este: f64,
    pub norte: f64,
    pub cota: Option<f64>,
    pub altura_instrumento: f64,
}

/// Lo radiado: el punto y lo que se uso por el camino.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Radiado {
    pub norte: f64,
    pub este: f64,
    pub cota: Option<f64>,
    pub azimut: f64,
    pub horizontal: f64,
    pub desnivel: f64,
}

/// **Radiar un punto.** `azimut_referencia`: el de la estacion a la
/// referencia (dado o de un punto conocido, ver [`azimut`]);
/// `lectura_referencia`: el angulo horizontal que marcaba el aparato al
/// visarla (0 si se puso a cero).
///
/// - azimut = azimut de la referencia + (`horizontal` − `lectura_referencia`);
/// - distancia horizontal = DI·sen(cenital); desnivel = DI·cos(cenital);
/// - E = Eₑ + DH·sen(az), N = Nₑ + DH·cos(az), Z = Zₑ + hi + desnivel − hp.
///
/// Todo en grados ([`angulo`] pasa de la libreta). Con la estacion en
/// 1000/1000/100, azimut 45°, cenital 90° y 100 m: E 1070,711, N 1070,711,
/// Z 100 (+ hi − hp).
pub fn radiar(
    estacion: &Estacion,
    azimut_referencia: f64,
    lectura_referencia: f64,
    horizontal: f64,
    cenital: f64,
    inclinada: f64,
    altura_prisma: f64,
) -> Radiado {
    let z = cenital.to_radians();
    let dv = inclinada * z.cos();
    let mut r = radiar_horizontal(
        estacion,
        azimut_referencia + horizontal - lectura_referencia,
        inclinada * z.sin(),
        Some(dv),
        altura_prisma,
    );
    r.desnivel = dv;
    r
}

/// Lo mismo con la distancia horizontal ya reducida (y el desnivel, si se
/// tiene: sin el, sin cota).
pub fn radiar_horizontal(
    estacion: &Estacion,
    azimut: f64,
    horizontal: f64,
    desnivel: Option<f64>,
    altura_prisma: f64,
) -> Radiado {
    let az = cuentas::normal(azimut);
    let a = az.to_radians();
    Radiado {
        norte: estacion.norte + horizontal * a.cos(),
        este: estacion.este + horizontal * a.sin(),
        cota: desnivel.and_then(|d| {
            estacion
                .cota
                .map(|z| z + estacion.altura_instrumento + d - altura_prisma)
        }),
        azimut: az,
        horizontal,
        desnivel: desnivel.unwrap_or(0.0),
    }
}

/// Una cifra con `decimales` y punto decimal (sin «-0.000»).
pub fn texto(v: f64, decimales: usize) -> String {
    let t = con_decimales(v, decimales);
    match t.strip_prefix('-') {
        Some(s) if s.chars().all(|c| c == '0' || c == '.') => s.to_string(),
        _ => t,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(esperado: f64, real: Option<f64>, tol: f64) {
        assert!(
            real.is_some_and(|r| (esperado - r).abs() <= tol),
            "esperaba {esperado} y salio {real:?}"
        );
    }

    #[test]
    fn g_mmss_a_grados_y_de_vuelta() {
        cerca(45.504_166_7, de_gmmss(45.3015), 1e-6);
        cerca(45.504_305_6, de_gmmss(45.30155), 1e-6);
        cerca(359.999_722_2, de_gmmss(359.5959), 1e-6);
        cerca(-10.5, de_gmmss(-10.30), 1e-9);
        assert_eq!(de_gmmss(10.61), None, "61 minutos");
        assert_eq!(a_gmmss(45.504_166_7, 0), "45.3015");
        assert_eq!(a_gmmss(90.0, 0), "90.0000");
        assert_eq!(a_gmmss(de_gmmss(123.0459).unwrap(), 0), "123.0459");
        assert_eq!(a_gmmss(45.504_305_6, 1), "45.30155");
    }

    #[test]
    fn gon_a_grados_y_lo_escrito_en_el_pc() {
        cerca(45.0, Some(de_gon(50.0)), 1e-12);
        cerca(90.0, angulo("100,0000", Unidad::Centesimal), 1e-12);
        cerca(360.0, Some(de_gon(400.0)), 1e-12);
        cerca(100.0, Some(a_gon(90.0)), 1e-12);
        cerca(45.504_166_7, angulo("45,3015", Unidad::Sexagesimal), 1e-6);
        assert_eq!(angulo("abc", Unidad::Sexagesimal), None);
        // Con separadores, grados, minutos y segundos.
        cerca(45.504_166_7, angulo("45 30 15", Unidad::Sexagesimal), 1e-6);
        cerca(
            45.504_166_7,
            angulo("45°30'15\"", Unidad::Sexagesimal),
            1e-6,
        );
        cerca(-10.5, angulo("-10.30", Unidad::Sexagesimal), 1e-9);
        assert_eq!(escribir(45.0, Unidad::Centesimal), "50.0000");
        assert_eq!(escribir(45.504_166_7, Unidad::Sexagesimal), "45.3015");
    }

    #[test]
    fn radiar_desde_1000_1000_100_con_azimut_45_cenital_90_y_100_m() {
        let est = Estacion {
            este: 1000.0,
            norte: 1000.0,
            cota: Some(100.0),
            altura_instrumento: 1.5,
        };
        let r = radiar(&est, 45.0, 0.0, 0.0, 90.0, 100.0, 1.5);
        assert_eq!(texto(r.este, 3), "1070.711");
        assert_eq!(texto(r.norte, 3), "1070.711");
        cerca(100.0, r.cota, 0.0005);
        // Con la referencia a 0 y el horizontal de 45°, y en gon (50 y 100).
        let h = angulo("45.0000", Unidad::Sexagesimal).unwrap();
        let r2 = radiar(&est, 0.0, 0.0, h, 90.0, 100.0, 1.5);
        cerca(1070.711, Some(r2.este), 0.0005);
        cerca(1070.711, Some(r2.norte), 0.0005);
        let r3 = radiar(&est, 0.0, 0.0, de_gon(50.0), de_gon(100.0), 100.0, 1.5);
        cerca(1070.711, Some(r3.este), 0.0005);
        cerca(1070.711, Some(r3.norte), 0.0005);
        // Con la lectura a la referencia: azimut 90 leido como 30°; el
        // punto leido a 75° va a azimut 135.
        let cero = Estacion {
            este: 0.0,
            norte: 0.0,
            cota: None,
            altura_instrumento: 0.0,
        };
        let r4 = radiar(&cero, 90.0, 30.0, 75.0, 90.0, 10.0, 0.0);
        cerca(7.0711, Some(r4.este), 0.0005);
        cerca(-7.0711, Some(r4.norte), 0.0005);
        assert_eq!(r4.cota, None);
        // Cenital de 80°: DH = 100·sen 80 = 98.481, desnivel = 17.365.
        let alta = Estacion {
            cota: Some(50.0),
            altura_instrumento: 1.6,
            ..cero
        };
        let r5 = radiar(&alta, 0.0, 0.0, 0.0, 80.0, 100.0, 2.0);
        cerca(98.4808, Some(r5.norte), 0.0005);
        cerca(0.0, Some(r5.este), 0.0005);
        cerca(50.0 + 1.6 + 17.3648 - 2.0, r5.cota, 0.0005);
        // Sin desnivel no hay cota.
        assert_eq!(radiar_horizontal(&alta, 0.0, 10.0, None, 0.0).cota, None);
    }

    #[test]
    fn el_azimut_a_un_punto_conocido_y_sin_menos_cero() {
        cerca(0.0, Some(azimut(0.0, 0.0, 0.0, 10.0)), 1e-9);
        cerca(90.0, Some(azimut(0.0, 0.0, 10.0, 0.0)), 1e-9);
        cerca(225.0, Some(azimut(0.0, 0.0, -5.0, -5.0)), 1e-9);
        assert_eq!(texto(-0.0001, 3), "0.000");
        assert_eq!(texto(-1.5, 3), "-1.500");
    }
}
