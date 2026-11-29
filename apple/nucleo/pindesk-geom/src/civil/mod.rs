//! **Las coordenadas de un plano de Civil 3D** (Android 0.236,
//! `planos/civil/`): la UTM hecha a mano ([`utm`]), el sistema de
//! coordenadas del plano ([`sistema`]), donde cae una imagen
//! ([`georreferencia`]) y las cuentas del visor (el punto COGO cercano, el
//! texto que se copia, el enlace al mapa). Cuentas puras: se prueban sin
//! Windows.

pub mod georreferencia;
pub mod sistema;
pub mod teselas;
pub mod utm;

pub use georreferencia::{EtiquetasGeo, Georreferencia};
pub use sistema::{Datum, Sistema};

/// Un punto COGO: su numero y donde esta (unidades del dibujo).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PuntoCogo {
    pub numero: i64,
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

/// El punto COGO mas cercano a `(x, y)` a menos de `radio`.
pub fn punto_cercano(puntos: &[PuntoCogo], x: f64, y: f64, radio: f64) -> Option<PuntoCogo> {
    puntos
        .iter()
        .min_by(|a, b| {
            let da = (a.x - x).powi(2) + (a.y - y).powi(2);
            let db = (b.x - x).powi(2) + (b.y - y).powi(2);
            da.total_cmp(&db)
        })
        .filter(|p| (p.x - x).hypot(p.y - y) <= radio)
        .copied()
}

/// «512 300,250»: con espacio fino de miles y la coma o el punto del idioma
/// (`coma`: la coma decimal).
pub fn numero(v: f64, decimales: usize, coma: bool) -> String {
    if !v.is_finite() {
        return "—".into();
    }
    let t = format!("{:.*}", decimales, v.abs());
    let (entera, frac) = t.split_once('.').unwrap_or((&t, ""));
    let mut grupos = String::new();
    for (i, c) in entera.chars().enumerate() {
        if i > 0 && (entera.len() - i) % 3 == 0 {
            grupos.push('\u{202f}');
        }
        grupos.push(c);
    }
    let signo = if v < 0.0 && t.chars().any(|c| c.is_ascii_digit() && c != '0') {
        "-"
    } else {
        ""
    };
    if frac.is_empty() {
        format!("{signo}{grupos}")
    } else {
        format!("{signo}{grupos}{}{frac}", if coma { ',' } else { '.' })
    }
}

/// Grados con siete decimales (unos centimetros), siempre con punto.
pub fn grados(v: f64) -> String {
    format!("{v:.7}")
}

/// El texto que se copia: «E 512300.000  N 6250400.000  Z 120.500
/// (WGS84.UTM-19S)» y, debajo, «-33.8765432, -68.8765432». Como Android.
pub fn texto_para_copiar(
    x: f64,
    y: f64,
    z: Option<f64>,
    geo: Option<[f64; 2]>,
    sistema: Option<&Sistema>,
) -> String {
    let mut s = format!("E {x:.3}  N {y:.3}");
    if let Some(z) = z {
        s.push_str(&format!("  Z {z:.3}"));
    }
    if let Some(si) = sistema {
        s.push_str(&format!("  ({})", si.id()));
    }
    if let Some(g) = geo {
        s.push_str(&format!("\n{}, {}", grados(g[0]), grados(g[1])));
    }
    s
}

/// Los puntos COGO en CSV (numero, este, norte, cota), para pegarlos en una
/// hoja de calculo.
pub fn puntos_en_csv(puntos: &[PuntoCogo]) -> String {
    let mut s = String::from("N,E,N,Z\r\n");
    for p in puntos {
        s.push_str(&format!(
            "{},{:.3},{:.3},{:.3}\r\n",
            p.numero, p.x, p.y, p.z
        ));
    }
    s
}

/// «Abrir en el mapa»: OpenStreetMap con su marca en el punto (lo que hace
/// Android si el telefono no tiene app de mapas). Se abre solo al pedirlo.
pub fn url_del_mapa(lat: f64, lon: f64) -> String {
    format!(
        "https://www.openstreetmap.org/?mlat={}&mlon={}#map=18/{}/{}",
        grados(lat),
        grados(lon),
        grados(lat),
        grados(lon)
    )
}

/// El nombre corto de las unidades del dibujo («m», «mm»...), o vacio.
pub fn unidad_corta(insunits: i32) -> &'static str {
    match insunits {
        1 => "in",
        2 => "ft",
        4 => "mm",
        5 => "cm",
        6 => "m",
        7 => "km",
        10 => "yd",
        14 => "dm",
        _ => "",
    }
}

/// `[latitud, longitud]` de un punto del dibujo con el sistema `s` y las
/// unidades del plano, si sale algo con sentido.
pub fn geograficas(s: &Sistema, x: f64, y: f64, insunits: i32) -> Option<[f64; 2]> {
    let m = sistema::metros_por_unidad(insunits);
    let g = s.a_geograficas(x * m, y * m);
    (g.iter().all(|v| v.is_finite()) && g[0].abs() <= 90.0).then_some(g)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_punto_cogo_cercano_y_el_lejano() {
        let p = [
            PuntoCogo {
                numero: 1,
                x: 0.0,
                y: 0.0,
                z: 1.0,
            },
            PuntoCogo {
                numero: 2,
                x: 10.0,
                y: 0.0,
                z: 2.0,
            },
        ];
        assert_eq!(punto_cercano(&p, 9.0, 0.5, 2.0).map(|q| q.numero), Some(2));
        assert_eq!(punto_cercano(&p, 5.0, 0.0, 2.0), None);
        assert_eq!(punto_cercano(&[], 5.0, 0.0, 2.0), None);
    }

    #[test]
    fn los_numeros_con_sus_miles_y_su_coma() {
        assert_eq!(numero(512_300.25, 3, true), "512\u{202f}300,250");
        assert_eq!(numero(-1234.5, 1, false), "-1\u{202f}234.5");
        assert_eq!(numero(12.0, 0, false), "12");
        assert_eq!(numero(-0.0001, 2, true), "0,00");
    }

    #[test]
    fn el_texto_que_se_copia_como_android() {
        let s = Sistema::de_id("UTM84-19S", None).unwrap();
        let t = texto_para_copiar(1.0, 2.0, Some(3.0), Some([-33.5, -70.25]), Some(&s));
        assert_eq!(
            t,
            "E 1.000  N 2.000  Z 3.000  (WGS84.UTM-19S)\n-33.5000000, -70.2500000"
        );
        assert_eq!(
            texto_para_copiar(1.0, 2.0, None, None, None),
            "E 1.000  N 2.000"
        );
    }

    #[test]
    fn un_punto_de_santiago_va_al_mapa() {
        let s = Sistema::de_id("UTM84-19S", None).unwrap();
        let en = s.de_geograficas(-33.45, -70.65);
        let g = geograficas(&s, en[0] * 1000.0, en[1] * 1000.0, 4).unwrap();
        assert!((g[0] + 33.45).abs() < 1e-7 && (g[1] + 70.65).abs() < 1e-7);
        assert!(url_del_mapa(g[0], g[1]).starts_with("https://www.openstreetmap.org/?mlat=-33.45"));
        assert!(puntos_en_csv(&[PuntoCogo::default()]).ends_with("0,0.000,0.000,0.000\r\n"));
    }
}
