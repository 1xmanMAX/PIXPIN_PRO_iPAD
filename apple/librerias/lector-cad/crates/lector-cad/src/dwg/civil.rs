//! **Lo de Civil 3D y la georreferencia que no son entidades** (nov-2026).
//!
//! - `GEODATA` (objeto de AutoCAD, en la especificacion de la ODA): la
//!   ubicacion geografica del dibujo. Lo que importa es la definicion del
//!   sistema de coordenadas, un XML de CS-MAP (el primer TV del objeto) con su
//!   codigo (`UTM84-19S`, `SIRGAS2000.UTM-19S`...), su nombre y su datum.
//! - `AECC_POINT_NODE`: donde Civil 3D guarda los puntos COGO. Las entidades
//!   `AECC_COGO_POINT` del espacio modelo solo apuntan a el (unos 30 bytes
//!   cada una, sin dibujo de reserva cuando se guarda con `PROXYGRAPHICS` 0).
//!   No esta documentado: lo que se lee aqui se saco mirando ficheros reales
//!   (Civil 3D 2025, AC1032). Cada punto es un registro fijo en el flujo de
//!   datos: unos bits de control, tres BD (este, norte, cota), un BL (el
//!   numero del punto) y otros bits de control; el ancho de esos bits de
//!   control es el mismo en todo el objeto. Se busca el primer registro y se
//!   siguen mientras sean razonables; si algo no cuadra, se para (mejor menos
//!   puntos que puntos inventados). Las descripciones van en el flujo de
//!   cadenas en un orden que no se ha descifrado: no se leen.

use super::bits::Bits;
use crate::modelo::{GeoDatos, PuntoCogo};

/// El sistema de coordenadas de la definicion XML de un GEODATA.
pub fn geodatos_de_xml(xml: &str) -> Option<GeoDatos> {
    let sistema = [
        "ProjectedCoordinateSystem id=\"",
        "GeographicCoordinateSystem id=\"",
    ]
    .iter()
    .find_map(|k| entre(xml, k, "\""))
    .or_else(|| entre(xml, "<Name>", "</Name>"))?
    .trim()
    .to_string();
    if sistema.is_empty() {
        return None;
    }
    Some(GeoDatos {
        sistema,
        descripcion: entre(xml, "<Description>", "</Description>")
            .unwrap_or_default()
            .trim()
            .to_string(),
        datum: entre(xml, "<DatumId>", "</DatumId>")
            .unwrap_or_default()
            .trim()
            .to_string(),
    })
}

fn entre(t: &str, ini: &str, fin: &str) -> Option<String> {
    let a = t.find(ini)? + ini.len();
    let b = t.get(a..)?.find(fin)? + a;
    t.get(a..b).map(str::to_string)
}

/// Un valor de coordenada que puede ser de verdad (ni basura de bits ni
/// infinito).
fn razonable(v: f64) -> bool {
    v.is_finite() && v.abs() < 1e8 && (v == 0.0 || v.abs() > 1e-6)
}

/// Lee un registro desde `pos`: (este, norte, cota, numero, donde acaba).
fn registro(b: &Bits, pos: usize) -> Option<(f64, f64, f64, i64, usize)> {
    let mut r = b.clone();
    r.pos = pos;
    let e = r.bd().ok()?;
    let n = r.bd().ok()?;
    let z = r.bd().ok()?;
    let num = r.bl().ok()? as i64;
    if !(razonable(e) && razonable(n) && razonable(z)) || e == 0.0 || n == 0.0 || num < 0 {
        return None;
    }
    Some((e, n, z, num, r.pos))
}

/// Un BD «de verdad» (codigo 00 y ocho bytes razonables) en `pos`.
fn bd_completo(b: &Bits, pos: usize) -> bool {
    let mut r = b.clone();
    r.pos = pos;
    matches!(r.bb(), Ok(0)) && r.rd().is_ok_and(|v| razonable(v) && v != 0.0)
}

/// Los puntos COGO de un `AECC_POINT_NODE`: `b` es su flujo de datos ya
/// pasado lo comun del objeto. `max`: tope de puntos.
pub fn puntos_del_nodo(b: &Bits, max: usize) -> Vec<PuntoCogo> {
    // El primer registro: este y norte con sus ocho bytes, en los primeros
    // miles de bits (antes va una cabecera corta con la cuenta).
    let tope = (b.pos + 8192).min(b.fin.saturating_sub(200));
    let mut inicio = None;
    let mut p = b.pos;
    while p < tope {
        if bd_completo(b, p) && bd_completo(b, p + 66) {
            if let Some(r) = registro(b, p) {
                inicio = Some((p, r));
                break;
            }
        }
        p += 1;
    }
    let Some((p0, r0)) = inicio else {
        return Vec::new();
    };
    // El hueco hasta el segundo: lo que hay entre el numero de uno y el
    // este del siguiente, igual en todos.
    let mut hueco = None;
    for g in 0..=96usize {
        let q = r0.4 + g;
        if bd_completo(b, q) && bd_completo(b, q + 66) && registro(b, q).is_some() {
            hueco = Some(g);
            break;
        }
    }
    let _ = p0;
    let mut puntos = vec![PuntoCogo {
        numero: r0.3,
        x: r0.0,
        y: r0.1,
        z: r0.2,
    }];
    let Some(g) = hueco else { return puntos };
    let mut fin = r0.4;
    while puntos.len() < max {
        let Some(r) = registro(b, fin + g) else { break };
        // El este y el norte siempre van enteros (codigo 00): si no, ya no es un punto.
        if !bd_completo(b, fin + g) || !bd_completo(b, fin + g + 66) {
            break;
        }
        puntos.push(PuntoCogo {
            numero: r.3,
            x: r.0,
            y: r.1,
            z: r.2,
        });
        fin = r.4;
    }
    // Un numero repetido es que algo no cuadra: se queda el primero.
    let mut vistos = std::collections::HashSet::new();
    puntos.retain(|p| vistos.insert(p.numero));
    puntos.sort_by_key(|p| p.numero);
    puntos
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::indexing_slicing)]
mod pruebas {
    use super::*;
    use crate::modelo::Version;

    /// Escribe bits del mas alto al mas bajo, como los lee [`Bits`].
    #[derive(Default)]
    pub(super) struct Escritor {
        bits: Vec<bool>,
    }

    impl Escritor {
        pub fn n(&mut self, v: u64, n: u32) {
            for i in (0..n).rev() {
                self.bits.push((v >> i) & 1 == 1);
            }
        }
        pub fn bytes_le(&mut self, b: &[u8]) {
            for &x in b {
                self.n(x as u64, 8);
            }
        }
        pub fn bd(&mut self, v: f64) {
            if v == 0.0 {
                self.n(2, 2);
            } else {
                self.n(0, 2);
                self.bytes_le(&v.to_le_bytes());
            }
        }
        pub fn bl(&mut self, v: i32) {
            if (0..256).contains(&v) {
                self.n(1, 2);
                self.n(v as u64, 8);
            } else {
                self.n(0, 2);
                self.bytes_le(&v.to_le_bytes());
            }
        }
        pub fn bytes(&self) -> Vec<u8> {
            let mut r = vec![0u8; self.bits.len().div_ceil(8) + 16];
            for (i, &b) in self.bits.iter().enumerate() {
                if b {
                    r[i / 8] |= 0x80 >> (i % 8);
                }
            }
            r
        }
    }

    fn nodo(puntos: &[(i32, f64, f64, f64)]) -> Vec<u8> {
        let mut w = Escritor::default();
        // Una cabecera cualquiera, la cuenta y los registros.
        w.n(0b1_0110_0101_1001, 13);
        w.bl(puntos.len() as i32);
        for &(num, e, n, z) in puntos {
            w.n(0b0001_0000_0001, 12);
            w.bd(e);
            w.bd(n);
            w.bd(z);
            w.bl(num);
            w.n(0b0000_1000_0000_0001, 16);
        }
        // Y lo que sigue (otra tabla), que no debe colarse como puntos.
        w.bl(puntos.len() as i32);
        for i in 0..puntos.len() {
            w.bl(i as i32);
            w.n(0, 30);
        }
        w.bytes()
    }

    #[test]
    fn lee_los_puntos_de_un_nodo_sintetico() {
        let datos = nodo(&[
            (1025, 500_100.25, 1_200_300.5, 101.75),
            (1, 500_120.0, 1_200_310.0, 0.0),
            (2, 500_140.5, 1_200_290.125, 99.5),
            (300, 500_160.0, 1_200_280.0, 98.0),
        ]);
        let b = Bits::nuevo(&datos, Version::R2018);
        let p = puntos_del_nodo(&b, 1000);
        assert_eq!(p.len(), 4);
        assert_eq!(
            p[0],
            PuntoCogo {
                numero: 1,
                x: 500_120.0,
                y: 1_200_310.0,
                z: 0.0
            }
        );
        assert_eq!(p[1].numero, 2);
        assert_eq!(p[2].numero, 300);
        assert_eq!(
            p[3],
            PuntoCogo {
                numero: 1025,
                x: 500_100.25,
                y: 1_200_300.5,
                z: 101.75
            }
        );
    }

    #[test]
    fn un_nodo_sin_puntos_o_roto_no_inventa() {
        let b0 = vec![0u8; 64];
        assert!(puntos_del_nodo(&Bits::nuevo(&b0, Version::R2018), 10).is_empty());
        let basura: Vec<u8> = (0..400u32)
            .map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8)
            .collect();
        let p = puntos_del_nodo(&Bits::nuevo(&basura, Version::R2018), 10);
        assert!(p.len() <= 1);
    }

    #[test]
    fn el_tope_corta() {
        let pts: Vec<_> = (0..50)
            .map(|i| (i + 1, 1000.0 + i as f64, 2000.0, 1.0))
            .collect();
        let datos = nodo(&pts);
        assert_eq!(
            puntos_del_nodo(&Bits::nuevo(&datos, Version::R2018), 10).len(),
            10
        );
    }

    #[test]
    fn el_sistema_del_geodata() {
        let xml = r#"<?xml version="1.0"?><Dictionary><ProjectedCoordinateSystem id="UTM84-19S"><Name>UTM84-19S</Name>
            <Description>UTM-WGS 1984 datum, Zone 19 South, Meter</Description><DatumId>WGS84</DatumId></ProjectedCoordinateSystem></Dictionary>"#;
        let g = geodatos_de_xml(xml).unwrap();
        assert_eq!(g.sistema, "UTM84-19S");
        assert_eq!(g.datum, "WGS84");
        assert!(g.descripcion.contains("Zone 19 South"));
        assert!(geodatos_de_xml("<x/>").is_none());
    }
}
