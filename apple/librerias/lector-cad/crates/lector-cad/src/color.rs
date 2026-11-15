//! Colores: el indice de AutoCAD (ACI, 1-255) y el color verdadero (RGB).

#[cfg(feature = "serde")]
use serde::Serialize;

/// El color de una capa o una entidad.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(Serialize))]
pub enum Color {
    /// El de la capa (256).
    #[default]
    PorCapa,
    /// El del INSERT que lo contiene (0).
    PorBloque,
    /// Indice ACI 1-255. El 7 es blanco o negro segun el fondo.
    Indice(u8),
    /// Color verdadero `0xRRGGBB`.
    Rgb(u32),
}

impl Color {
    /// Del numero de color DXF (62): 0 por bloque, 256 por capa, el resto
    /// un indice. Los negativos (capa apagada) cuentan por su valor absoluto.
    pub fn de_aci(i: i32) -> Color {
        match i.unsigned_abs() {
            0 => Color::PorBloque,
            n @ 1..=255 => Color::Indice(n as u8),
            _ => Color::PorCapa,
        }
    }

    /// El RGB (`0xRRGGBB`) si es un color concreto.
    pub fn rgb(self) -> Option<u32> {
        match self {
            Color::Indice(i) => Some(aci_a_rgb(i)),
            Color::Rgb(c) => Some(c & 0x00ff_ffff),
            _ => None,
        }
    }

    /// El numero ACI equivalente (256 por capa, 0 por bloque; para RGB el
    /// indice mas cercano de la paleta).
    pub fn aci(self) -> i32 {
        match self {
            Color::PorCapa => 256,
            Color::PorBloque => 0,
            Color::Indice(i) => i as i32,
            Color::Rgb(c) => aci_mas_cercano(c) as i32,
        }
    }
}

/// Los brillos de cada fila de la paleta (columnas pares) y los de las
/// columnas impares (media saturacion).
const BRILLO: [f64; 5] = [255.0, 165.0, 127.0, 76.0, 38.0];

/// El RGB de un indice ACI segun la paleta estandar de AutoCAD: 1-9 fijos,
/// 10-249 en 24 tonos de 15 grados con 5 brillos y dos saturaciones, y
/// 250-255 grises.
pub fn aci_a_rgb(i: u8) -> u32 {
    let (r, g, b) = match i {
        0 => (0, 0, 0),
        1 => (255, 0, 0),
        2 => (255, 255, 0),
        3 => (0, 255, 0),
        4 => (0, 255, 255),
        5 => (0, 0, 255),
        6 => (255, 0, 255),
        7 => (255, 255, 255),
        8 => (128, 128, 128),
        9 => (192, 192, 192),
        250 => (51, 51, 51),
        251 => (91, 91, 91),
        252 => (132, 132, 132),
        253 => (173, 173, 173),
        254 => (214, 214, 214),
        255 => (255, 255, 255),
        _ => {
            let n = (i - 10) as usize;
            let tono = (n / 10) as f64 * 15.0;
            let fila = (n % 10) / 2;
            let medio = n % 2 == 1;
            let v = BRILLO.get(fila).copied().unwrap_or(255.0);
            let s = if medio { 0.5 } else { 1.0 };
            hsv(tono, s, v)
        }
    };
    (r << 16) | (g << 8) | b
}

/// HSV a RGB truncando como la paleta de AutoCAD.
fn hsv(tono: f64, s: f64, v: f64) -> (u32, u32, u32) {
    let h = tono / 60.0;
    let sector = h.floor();
    let f = h - sector;
    let max = v;
    let min = v * (1.0 - s);
    let sube = v * (1.0 - s * (1.0 - f));
    let baja = v * (1.0 - s * f);
    let (r, g, b) = match sector as u32 {
        0 => (max, sube, min),
        1 => (baja, max, min),
        2 => (min, max, sube),
        3 => (min, baja, max),
        4 => (sube, min, max),
        _ => (max, min, baja),
    };
    let t = |x: f64| (x + 1e-9).floor().clamp(0.0, 255.0) as u32;
    (t(r), t(g), t(b))
}

/// El indice ACI (1-255) mas parecido a un RGB.
pub fn aci_mas_cercano(c: u32) -> u8 {
    let (r, g, b) = ((c >> 16) & 255, (c >> 8) & 255, c & 255);
    let mut mejor = (u32::MAX, 7u8);
    for i in 1..=255u8 {
        let p = aci_a_rgb(i);
        let (pr, pg, pb) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
        let d = pr.abs_diff(r).pow(2) + pg.abs_diff(g).pow(2) + pb.abs_diff(b).pow(2);
        if d < mejor.0 {
            mejor = (d, i);
        }
    }
    mejor.1
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod pruebas {
    use super::*;

    #[test]
    fn paleta_conocida() {
        assert_eq!(aci_a_rgb(10), 0xff0000);
        assert_eq!(aci_a_rgb(11), 0xff7f7f);
        assert_eq!(aci_a_rgb(12), 0xa50000);
        assert_eq!(aci_a_rgb(13), 0xa55252);
        assert_eq!(aci_a_rgb(21), 0xff9f7f);
        assert_eq!(aci_a_rgb(22), 0xa52900);
        assert_eq!(aci_a_rgb(23), 0xa56752);
        assert_eq!(aci_a_rgb(40), 0xffbf00);
        assert_eq!(aci_a_rgb(140), 0x00bfff);
        assert_eq!(aci_a_rgb(250), 0x333333);
        assert_eq!(Color::de_aci(-3), Color::Indice(3));
        assert_eq!(aci_mas_cercano(0xff0000), 1);
    }
}
