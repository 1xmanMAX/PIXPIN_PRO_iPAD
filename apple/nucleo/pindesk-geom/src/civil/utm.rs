//! **La proyeccion UTM, hecha aqui** (Android 0.236, `planos/civil/Utm.kt`):
//! la transversa de Mercator con las series de Kruger en `n` hasta el tercer
//! orden (la de Karney, «Transverse Mercator with an accuracy of a few
//! nanometers»), que dentro de una zona se queda por debajo del milimetro.
//! Sin librerias: nada de PROJ (GPL/LGPL en sus envoltorios), solo
//! trigonometria.
//!
//! Los cambios de datum (PSAD56, SAD69, ED50...) son los de tres parametros
//! de siempre (una traslacion del centro de la Tierra): unos metros de error,
//! de sobra para «abrir en el mapa».

use std::f64::consts::PI;

/// Un elipsoide: semieje mayor y aplanamiento.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elipsoide {
    pub a: f64,
    pub f: f64,
}

impl Elipsoide {
    pub fn e2(&self) -> f64 {
        self.f * (2.0 - self.f)
    }
}

pub const WGS84: Elipsoide = Elipsoide {
    a: 6_378_137.0,
    f: 1.0 / 298.257_223_563,
};
pub const GRS80: Elipsoide = Elipsoide {
    a: 6_378_137.0,
    f: 1.0 / 298.257_222_101,
};
pub const INTERNACIONAL_1924: Elipsoide = Elipsoide {
    a: 6_378_388.0,
    f: 1.0 / 297.0,
};
pub const GRS67: Elipsoide = Elipsoide {
    a: 6_378_160.0,
    f: 1.0 / 298.25,
};
pub const CLARKE_1866: Elipsoide = Elipsoide {
    a: 6_378_206.4,
    f: 1.0 / 294.978_698_214,
};

pub const K0: f64 = 0.9996;
pub const FALSO_ESTE: f64 = 500_000.0;
pub const FALSO_NORTE_SUR: f64 = 10_000_000.0;

/// El meridiano central de una zona (1-60), en grados.
pub fn meridiano_central(zona: u8) -> f64 {
    zona as f64 * 6.0 - 183.0
}

/// La zona UTM de una longitud (sin las excepciones de Noruega y Svalbard).
pub fn zona_de(lon: f64) -> u8 {
    let l = ((lon + 180.0) % 360.0 + 360.0) % 360.0;
    ((l / 6.0).floor() as i64 + 1).clamp(1, 60) as u8
}

struct Series {
    a: f64,
    alfa: [f64; 3],
    beta: [f64; 3],
    delta: [f64; 3],
    dos_raiz_n: f64,
}

fn series(el: &Elipsoide) -> Series {
    let n = el.f / (2.0 - el.f);
    let (n2, n3) = (n * n, n * n * n);
    Series {
        a: el.a / (1.0 + n) * (1.0 + n2 / 4.0 + n2 * n2 / 64.0),
        alfa: [
            n / 2.0 - 2.0 * n2 / 3.0 + 5.0 * n3 / 16.0,
            13.0 * n2 / 48.0 - 3.0 * n3 / 5.0,
            61.0 * n3 / 240.0,
        ],
        beta: [
            n / 2.0 - 2.0 * n2 / 3.0 + 37.0 * n3 / 96.0,
            n2 / 48.0 + n3 / 15.0,
            17.0 * n3 / 480.0,
        ],
        delta: [
            2.0 * n - 2.0 * n2 / 3.0 - 2.0 * n3,
            7.0 * n2 / 3.0 - 8.0 * n3 / 5.0,
            56.0 * n3 / 15.0,
        ],
        dos_raiz_n: 2.0 * n.sqrt() / (1.0 + n),
    }
}

/// Geograficas (grados) → `[este, norte]` en la zona dada.
pub fn a_utm(lat: f64, lon: f64, zona: u8, sur: bool, el: &Elipsoide) -> [f64; 2] {
    let s = series(el);
    let fi = lat.to_radians();
    let mut dl = (lon - meridiano_central(zona)).to_radians();
    // A la vuelta del antimeridiano.
    while dl > PI {
        dl -= 2.0 * PI;
    }
    while dl < -PI {
        dl += 2.0 * PI;
    }
    let sf = fi.sin();
    let t = (sf.atanh() - s.dos_raiz_n * (s.dos_raiz_n * sf).atanh()).sinh();
    let xi1 = t.atan2(dl.cos());
    let eta1 = (dl.sin() / (1.0 + t * t).sqrt()).atanh();
    let (mut e, mut n) = (eta1, xi1);
    for (j, a) in s.alfa.iter().enumerate() {
        let k = 2.0 * (j + 1) as f64;
        e += a * (k * xi1).cos() * (k * eta1).sinh();
        n += a * (k * xi1).sin() * (k * eta1).cosh();
    }
    [
        FALSO_ESTE + K0 * s.a * e,
        if sur { FALSO_NORTE_SUR } else { 0.0 } + K0 * s.a * n,
    ]
}

/// `[este, norte]` de la zona dada → `[latitud, longitud]` en grados.
pub fn a_geograficas(este: f64, norte: f64, zona: u8, sur: bool, el: &Elipsoide) -> [f64; 2] {
    let s = series(el);
    let xi = (norte - if sur { FALSO_NORTE_SUR } else { 0.0 }) / (K0 * s.a);
    let eta = (este - FALSO_ESTE) / (K0 * s.a);
    let (mut xi1, mut eta1) = (xi, eta);
    for (j, b) in s.beta.iter().enumerate() {
        let k = 2.0 * (j + 1) as f64;
        xi1 -= b * (k * xi).sin() * (k * eta).cosh();
        eta1 -= b * (k * xi).cos() * (k * eta).sinh();
    }
    let chi = (xi1.sin() / eta1.cosh()).clamp(-1.0, 1.0).asin();
    let mut fi = chi;
    for (j, d) in s.delta.iter().enumerate() {
        fi += d * (2.0 * (j + 1) as f64 * chi).sin();
    }
    let lon = meridiano_central(zona) + eta1.sinh().atan2(xi1.cos()).to_degrees();
    [fi.to_degrees(), normalizar_lon(lon)]
}

pub fn normalizar_lon(l: f64) -> f64 {
    ((l + 180.0) % 360.0 + 360.0) % 360.0 - 180.0
}

/// Geograficas → geocentricas `[X, Y, Z]` en metros.
pub fn a_geocentricas(lat: f64, lon: f64, h: f64, el: &Elipsoide) -> [f64; 3] {
    let (fi, la) = (lat.to_radians(), lon.to_radians());
    let nn = el.a / (1.0 - el.e2() * fi.sin() * fi.sin()).sqrt();
    [
        (nn + h) * fi.cos() * la.cos(),
        (nn + h) * fi.cos() * la.sin(),
        (nn * (1.0 - el.e2()) + h) * fi.sin(),
    ]
}

/// Geocentricas → `[latitud, longitud, altura]`, por iteracion.
pub fn de_geocentricas(x: f64, y: f64, z: f64, el: &Elipsoide) -> [f64; 3] {
    let p = x.hypot(y);
    let lon = y.atan2(x);
    let e2 = el.e2();
    let mut fi = z.atan2(p * (1.0 - e2));
    let mut h = 0.0;
    for _ in 0..8 {
        let nn = el.a / (1.0 - e2 * fi.sin() * fi.sin()).sqrt();
        h = if fi.cos().abs() > 1e-12 {
            p / fi.cos() - nn
        } else {
            z.abs() - el.a * (1.0 - e2).sqrt()
        };
        fi = z.atan2(p * (1.0 - e2 * nn / (nn + h)));
    }
    [fi.to_degrees(), lon.to_degrees(), h]
}

/// Geograficas de un datum → WGS84, con su traslacion `d` (la de ir a WGS84).
pub fn a_wgs84(lat: f64, lon: f64, el: &Elipsoide, d: [f64; 3]) -> [f64; 2] {
    if d == [0.0; 3] && *el == WGS84 {
        return [lat, lon];
    }
    let g = a_geocentricas(lat, lon, 0.0, el);
    let r = de_geocentricas(g[0] + d[0], g[1] + d[1], g[2] + d[2], &WGS84);
    [r[0], r[1]]
}

/// Lo contrario de [`a_wgs84`].
pub fn de_wgs84(lat: f64, lon: f64, el: &Elipsoide, d: [f64; 3]) -> [f64; 2] {
    if d == [0.0; 3] && *el == WGS84 {
        return [lat, lon];
    }
    let g = a_geocentricas(lat, lon, 0.0, &WGS84);
    let r = de_geocentricas(g[0] - d[0], g[1] - d[1], g[2] - d[2], el);
    [r[0], r[1]]
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn en_el_ecuador_y_el_meridiano_central_es_el_falso_este() {
        let n = a_utm(0.0, -69.0, 19, false, &WGS84);
        assert!((n[0] - 500_000.0).abs() < 1e-6 && n[1].abs() < 1e-6);
        let s = a_utm(0.0, -69.0, 19, true, &WGS84);
        assert!((s[1] - 10_000_000.0).abs() < 1e-6);
        assert_eq!(meridiano_central(19), -69.0);
    }

    #[test]
    fn el_cuarto_de_meridiano_de_wgs84() {
        let polo = a_utm(90.0, 3.0, 31, false, &WGS84);
        assert!((polo[1] - 0.9996 * 10_001_965.729).abs() < 0.01, "{polo:?}");
        assert!((polo[0] - 500_000.0).abs() < 1e-6);
    }

    #[test]
    fn la_torre_cn_de_la_wikipedia() {
        let lat = 43.0 + 38.0 / 60.0 + 33.24 / 3600.0;
        let lon = -(79.0 + 23.0 / 60.0 + 13.7 / 3600.0);
        assert_eq!(zona_de(lon), 17);
        let u = a_utm(lat, lon, 17, false, &WGS84);
        assert!((u[0] - 630_084.0).abs() < 1.0 && (u[1] - 4_833_438.0).abs() < 1.0);
        let g = a_geograficas(u[0], u[1], 17, false, &WGS84);
        assert!((g[0] - lat).abs() < 1e-8 && (g[1] - lon).abs() < 1e-8);
    }

    #[test]
    fn ida_y_vuelta_por_debajo_del_milimetro_en_la_zona() {
        // Un generador sencillo y fijo (sin dependencias).
        let mut s: u64 = 7;
        let mut azar = || {
            s ^= s << 13;
            s ^= s >> 7;
            s ^= s << 17;
            (s >> 11) as f64 / (1u64 << 53) as f64
        };
        for _ in 0..2000 {
            let zona = 1 + (azar() * 60.0) as u8 % 60;
            let lat = -80.0 + azar() * 164.0;
            let lon = meridiano_central(zona) - 3.0 + azar() * 6.0;
            let sur = lat < 0.0;
            let u = a_utm(lat, lon, zona, sur, &WGS84);
            let g = a_geograficas(u[0], u[1], zona, sur, &WGS84);
            let v = a_utm(g[0], g[1], zona, sur, &WGS84);
            assert!((u[0] - v[0]).abs() < 1e-3 && (u[1] - v[1]).abs() < 1e-3);
        }
    }

    #[test]
    fn el_cambio_de_datum_va_y_vuelve_y_mueve_lo_que_debe() {
        let el = INTERNACIONAL_1924;
        let d = [-288.0, 175.0, -376.0];
        let w = a_wgs84(-12.05, -77.04, &el, d);
        let v = de_wgs84(w[0], w[1], &el, d);
        assert!((v[0] + 12.05).abs() < 1e-7 && (v[1] + 77.04).abs() < 1e-7);
        let metros = ((w[0] + 12.05) * 111_000.0).hypot((w[1] + 77.04) * 108_000.0);
        assert!((100.0..1000.0).contains(&metros), "{metros}");
    }
}
