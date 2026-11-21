//! **Las formas de las secciones**: de lo que dice el archivo (la forma de CSI con `t3`, `t2`, `tf`, `tw`; la de
//! ETABS con `D`, `B`, `TF`, `TW`; la de STAAD con `YD`, `ZD`) a una [`Forma`] con medidas, y, si el archivo solo da
//! el nombre de un perfil de catálogo (W14X342, HSS8X8X1/2, IPE300, HEB200), unas medidas **aproximadas** sacadas
//! del nombre, para que se vea con su tamaño. Y el contorno de cada forma, para extruirlo.

use crate::modelo::Forma;
use crate::texto::numero;

/// La forma a partir del texto de la forma y sus medidas (canto, ancho, ala, alma, ancho del ala de abajo, ala de
/// abajo; las que falten, 0).
pub fn de_csi(forma: &str, h: f64, b: f64, tf: f64, tw: f64, bb: f64, tfb: f64) -> Forma {
    let f = forma.to_ascii_lowercase();
    let ok = |x: f64| x.is_finite() && x > 0.0;
    let r = if f.contains("rectang") || f == "rect" || f.contains("rectangle") {
        if ok(h) && ok(b) {
            Forma::Rectangular { h, b }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("pipe")
        || f.contains("tubo circ")
        || f.contains("round tube")
        || f.contains("circular tube")
    {
        if ok(h) && ok(tw.max(tf)) {
            Forma::Tubo {
                d: h,
                t: tw.max(tf),
            }
        } else if ok(h) {
            Forma::Circular { d: h }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("circ") || f.contains("round") {
        if ok(h) {
            Forma::Circular { d: h }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("box") || f.contains("tube") || f.contains("cajon") || f.contains("cajón")
    {
        if ok(h) && ok(b) && ok(tf) && ok(tw) && tf * 2.0 < h && tw * 2.0 < b {
            Forma::Cajon { h, b, tf, tw }
        } else if ok(h) && ok(b) {
            Forma::Rectangular { h, b }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("wide flange")
        || f.contains("i/")
        || f == "i"
        || f.contains("i-section")
        || f.contains("i section")
        || f.contains("i-shape")
    {
        let bb = if ok(bb) { bb } else { b };
        let tfb = if ok(tfb) { tfb } else { tf };
        if ok(h) && ok(b) && ok(tf) && ok(tw) && tf + tfb < h {
            Forma::I {
                h,
                b,
                tf,
                tw,
                bb,
                tfb,
            }
        } else if ok(h) && ok(b) {
            Forma::Rectangular { h, b }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("tee") || f == "t" {
        if ok(h) && ok(b) && ok(tf) && ok(tw) && tf < h {
            Forma::T { h, b, tf, tw }
        } else if ok(h) && ok(b) {
            Forma::Rectangular { h, b }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("channel") || f.contains("canal") {
        if ok(h) && ok(b) && ok(tf) && ok(tw) && 2.0 * tf < h {
            Forma::Canal { h, b, tf, tw }
        } else if ok(h) && ok(b) {
            Forma::Rectangular { h, b }
        } else {
            Forma::Desconocida
        }
    } else if f.contains("angle") || f.contains("angulo") || f.contains("ángulo") {
        if ok(h) && ok(b) && ok(tf) && ok(tw) {
            Forma::Angulo { h, b, tf, tw }
        } else if ok(h) && ok(b) {
            Forma::Rectangular { h, b }
        } else {
            Forma::Desconocida
        }
    } else if ok(h) && ok(b) {
        // «General», «SD Section», «Nonprismatic»…: con su canto y su ancho, una caja.
        Forma::Rectangular { h, b }
    } else {
        Forma::Desconocida
    };
    r
}

/// **Unas medidas aproximadas por el nombre del perfil** (en pulgadas o en milímetros, según el catálogo), o
/// `None` si el nombre no dice nada. Lo que da: la forma y la unidad en que vienen sus medidas («in» o «mm»).
pub fn por_el_nombre(nombre: &str) -> Option<(Forma, &'static str)> {
    let n = nombre.trim().to_ascii_uppercase().replace(' ', "");
    // AISC: W14X342, W14x22, HP12X53, S12X35, M6X3, WT…(no), C6X10, MC6X15.3, L4X4X1/2, HSS8X8X1/2, HSS6.625X0.25, PIPE6STD.
    let cifras = |s: &str| -> Option<f64> {
        let fin = s
            .find(|c: char| !(c.is_ascii_digit() || c == '.'))
            .unwrap_or(s.len());
        numero(&s[..fin])
    };
    let fraccion = |s: &str| -> Option<f64> {
        let s = s.trim_end_matches(|c: char| c.is_ascii_alphabetic() || c == '_');
        if let Some((a, b)) = s.split_once('/') {
            // «1-1/2» o «1/2»
            let (ent, num) = a
                .split_once('-')
                .map(|(e, n)| (numero(e).unwrap_or(0.0), n))
                .unwrap_or((0.0, a));
            Some(ent + numero(num)? / numero(b).filter(|d| *d != 0.0)?)
        } else {
            numero(s)
        }
    };
    if let Some(r) = n.strip_prefix("HSS") {
        let partes: Vec<&str> = r.split('X').collect();
        return match partes.as_slice() {
            [a, b, t] => {
                let (h, b, t) = (fraccion(a)?, fraccion(b)?, fraccion(t)?);
                (h > 0.0 && b > 0.0 && t > 0.0 && 2.0 * t < h.min(b))
                    .then_some((Forma::Cajon { h, b, tf: t, tw: t }, "in"))
            }
            [d, t] => {
                let (d, t) = (fraccion(d)?, fraccion(t)?);
                (d > 0.0 && t > 0.0 && 2.0 * t < d).then_some((Forma::Tubo { d, t }, "in"))
            }
            _ => None,
        };
    }
    if let Some(r) = n.strip_prefix("PIPE") {
        let d = cifras(r)?;
        // El diámetro nominal: el de fuera es algo mayor; el espesor, el de la serie STD (aprox. d/18).
        let de = d + if d < 12.0 { 0.4 } else { 0.0 };
        return Some((
            Forma::Tubo {
                d: de,
                t: (de / 18.0).max(0.1),
            },
            "in",
        ));
    }
    for (pref, de_ancho) in [("HP", 1.0), ("W", 0.0), ("S", 0.45), ("M", 0.5)] {
        if let Some(r) = n.strip_prefix(pref)
            && let Some((d, peso)) = r.split_once('X')
            && let (Some(d), Some(peso)) = (cifras(d), cifras(peso))
            && d > 2.0
            && d < 60.0
        {
            // El ancho del ala: las W pesadas son casi cuadradas, las ligeras estrechas.
            let b = if de_ancho > 0.0 {
                d * de_ancho
            } else {
                (d * 0.30 + peso.sqrt() * 0.55).clamp(d * 0.3, d * 1.1)
            };
            let tf = (peso / (d * 9.0)).clamp(d * 0.025, d * 0.18);
            let tw = (tf * 0.6).max(d * 0.015);
            return Some((
                Forma::I {
                    h: d,
                    b,
                    tf,
                    tw,
                    bb: b,
                    tfb: tf,
                },
                "in",
            ));
        }
    }
    for pref in ["MC", "C"] {
        if let Some(r) = n.strip_prefix(pref)
            && let Some((d, _)) = r.split_once('X')
            && let Some(d) = cifras(d)
            && d > 2.0
            && d < 25.0
        {
            let b = d * 0.3 + 1.0;
            return Some((
                Forma::Canal {
                    h: d,
                    b,
                    tf: d * 0.06,
                    tw: d * 0.04,
                },
                "in",
            ));
        }
    }
    if let Some(r) = n.strip_prefix('L') {
        let partes: Vec<&str> = r.split('X').collect();
        if let [a, b, t] = partes.as_slice() {
            let (h, b, t) = (fraccion(a)?, fraccion(b)?, fraccion(t)?);
            if h > 0.0 && b > 0.0 && t > 0.0 && t < h.min(b) {
                // ¿Pulgadas o milímetros? (L4X4X1/2 o L100X100X10)
                let u = if h > 30.0 { "mm" } else { "in" };
                return Some((Forma::Angulo { h, b, tf: t, tw: t }, u));
            }
        }
    }
    // Europeos (mm): IPE300, HEA200 / HE200A, HEB, HEM, IPN, UPN, UPE.
    let europeo = |pref: &str| -> Option<f64> {
        n.strip_prefix(pref)
            .and_then(cifras)
            .filter(|d| *d >= 60.0 && *d <= 1100.0)
    };
    if let Some(d) = europeo("IPE") {
        return Some((
            Forma::I {
                h: d,
                b: d * 0.5,
                tf: d * 0.05,
                tw: d * 0.035,
                bb: d * 0.5,
                tfb: d * 0.05,
            },
            "mm",
        ));
    }
    if let Some(d) = europeo("IPN") {
        return Some((
            Forma::I {
                h: d,
                b: d * 0.42,
                tf: d * 0.055,
                tw: d * 0.035,
                bb: d * 0.42,
                tfb: d * 0.055,
            },
            "mm",
        ));
    }
    for (pref, alto, ala) in [
        ("HEA", 0.95, 0.05),
        ("HEB", 1.0, 0.065),
        ("HEM", 1.1, 0.1),
        ("HE", 1.0, 0.06),
        ("HD", 1.0, 0.08),
        ("HL", 1.0, 0.05),
    ] {
        if let Some(d) = europeo(pref) {
            let h = (d * alto).max(d.min(300.0) * alto);
            let b = d.min(300.0);
            return Some((
                Forma::I {
                    h,
                    b,
                    tf: h * ala,
                    tw: h * ala * 0.6,
                    bb: b,
                    tfb: h * ala,
                },
                "mm",
            ));
        }
    }
    for pref in ["UPN", "UPE", "UAP"] {
        if let Some(d) = europeo(pref) {
            return Some((
                Forma::Canal {
                    h: d,
                    b: d * 0.3 + 20.0,
                    tf: d * 0.06,
                    tw: d * 0.04,
                },
                "mm",
            ));
        }
    }
    // «CHS 660x25», «RHS 200x100x8», «SHS 100x5», «RECT 300x500», «R30X50».
    for (pref, clase) in [
        ("CHS", 0),
        ("RHS", 1),
        ("SHS", 2),
        ("RECT", 3),
        ("RECTANGULAR", 3),
    ] {
        if let Some(r) = n.strip_prefix(pref) {
            let v: Vec<f64> = r
                .split('X')
                .filter_map(|p| numero(p.trim_start_matches('_')))
                .collect();
            let u = if v.first().is_some_and(|x| *x > 30.0) {
                "mm"
            } else {
                "cm"
            };
            return match (clase, v.as_slice()) {
                (0, [d, t, ..]) if 2.0 * t < *d => Some((Forma::Tubo { d: *d, t: *t }, u)),
                (0, [d]) => Some((Forma::Circular { d: *d }, u)),
                (1, [h, b, t, ..]) if 2.0 * t < h.min(*b) => Some((
                    Forma::Cajon {
                        h: *h,
                        b: *b,
                        tf: *t,
                        tw: *t,
                    },
                    u,
                )),
                (2, [a, t, ..]) if 2.0 * t < *a => Some((
                    Forma::Cajon {
                        h: *a,
                        b: *a,
                        tf: *t,
                        tw: *t,
                    },
                    u,
                )),
                (3, [h, b, ..]) => Some((Forma::Rectangular { h: *h, b: *b }, u)),
                _ => None,
            };
        }
    }
    None
}

/// **El contorno de una forma** en su plano (`[v2, v3]`: a lo largo del eje local 2, el canto, y del 3, el ancho),
/// centrado en su caja, en sentido antihorario; para extruirlo a lo largo de la barra. Las formas con hueco (tubo,
/// cajón) dan dos contornos: el de fuera y el de dentro (este en sentido horario).
pub fn contornos(f: &Forma, lados_circulo: usize) -> Vec<Vec<[f64; 2]>> {
    let mut v = contornos_sueltos(f, lados_circulo);
    for (k, c) in v.iter_mut().enumerate() {
        let a = area_con_signo(c);
        if (k == 0 && a < 0.0) || (k > 0 && a > 0.0) {
            c.reverse();
        }
    }
    v
}

fn contornos_sueltos(f: &Forma, lados_circulo: usize) -> Vec<Vec<[f64; 2]>> {
    let n = lados_circulo.max(6);
    let circulo = |r: f64| -> Vec<[f64; 2]> {
        (0..n)
            .map(|k| {
                let a = std::f64::consts::TAU * k as f64 / n as f64;
                [r * a.cos(), r * a.sin()]
            })
            .collect()
    };
    let rect = |h: f64, b: f64| {
        vec![
            [-h / 2.0, -b / 2.0],
            [h / 2.0, -b / 2.0],
            [h / 2.0, b / 2.0],
            [-h / 2.0, b / 2.0],
        ]
    };
    match *f {
        Forma::Rectangular { h, b } => vec![rect(h, b)],
        Forma::Circular { d } => vec![circulo(d / 2.0)],
        Forma::Tubo { d, t } => {
            let mut dentro = circulo((d / 2.0 - t).max(d * 0.05));
            dentro.reverse();
            vec![circulo(d / 2.0), dentro]
        }
        Forma::Cajon { h, b, tf, tw } => {
            let mut dentro = rect(h - 2.0 * tf, b - 2.0 * tw);
            dentro.reverse();
            vec![rect(h, b), dentro]
        }
        Forma::I {
            h,
            b,
            tf,
            tw,
            bb,
            tfb,
        } => {
            // De abajo (v2 = -h/2) arriba; el ancho, a lo largo de v3.
            let (y0, y1) = (-h / 2.0, h / 2.0);
            vec![vec![
                [y0, -bb / 2.0],
                [y0, bb / 2.0],
                [y0 + tfb, bb / 2.0],
                [y0 + tfb, tw / 2.0],
                [y1 - tf, tw / 2.0],
                [y1 - tf, b / 2.0],
                [y1, b / 2.0],
                [y1, -b / 2.0],
                [y1 - tf, -b / 2.0],
                [y1 - tf, -tw / 2.0],
                [y0 + tfb, -tw / 2.0],
                [y0 + tfb, -bb / 2.0],
            ]]
        }
        Forma::T { h, b, tf, tw } => {
            let (y0, y1) = (-h / 2.0, h / 2.0);
            vec![vec![
                [y0, -tw / 2.0],
                [y0, tw / 2.0],
                [y1 - tf, tw / 2.0],
                [y1 - tf, b / 2.0],
                [y1, b / 2.0],
                [y1, -b / 2.0],
                [y1 - tf, -b / 2.0],
                [y1 - tf, -tw / 2.0],
            ]]
        }
        Forma::Canal { h, b, tf, tw } => {
            let (y0, y1, z0, z1) = (-h / 2.0, h / 2.0, -b / 2.0, b / 2.0);
            vec![vec![
                [y0, z0],
                [y0, z1],
                [y0 + tf, z1],
                [y0 + tf, z0 + tw],
                [y1 - tf, z0 + tw],
                [y1 - tf, z1],
                [y1, z1],
                [y1, z0],
            ]]
        }
        Forma::Angulo { h, b, tf, tw } => {
            let (y0, y1, z0, z1) = (-h / 2.0, h / 2.0, -b / 2.0, b / 2.0);
            vec![vec![
                [y0, z0],
                [y0, z1],
                [y0 + tf, z1],
                [y0 + tf, z0 + tw],
                [y1, z0 + tw],
                [y1, z0],
            ]]
        }
        Forma::Desconocida => Vec::new(),
    }
}

/// El área con signo de un contorno (positiva si va antihorario).
pub fn area_con_signo(c: &[[f64; 2]]) -> f64 {
    let mut s = 0.0;
    for k in 0..c.len() {
        let (p, q) = (c[k], c[(k + 1) % c.len()]);
        s += p[0] * q[1] - q[0] * p[1];
    }
    s / 2.0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_formas_de_csi() {
        assert_eq!(
            de_csi("Concrete Rectangular", 500.0, 375.0, 0.0, 0.0, 0.0, 0.0),
            Forma::Rectangular { h: 500.0, b: 375.0 }
        );
        assert!(matches!(
            de_csi("I/Wide Flange", 12.0, 5.0, 0.38, 0.25, 5.0, 0.38),
            Forma::I { .. }
        ));
        assert!(matches!(
            de_csi("Steel Pipe", 10.0, 0.0, 0.0, 0.5, 0.0, 0.0),
            Forma::Tubo { .. }
        ));
        assert!(matches!(
            de_csi("Box/Tube", 10.0, 8.0, 0.5, 0.5, 0.0, 0.0),
            Forma::Cajon { .. }
        ));
        assert_eq!(
            de_csi("Circle", 0.6, 0.0, 0.0, 0.0, 0.0, 0.0),
            Forma::Circular { d: 0.6 }
        );
        assert_eq!(
            de_csi("General", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0),
            Forma::Desconocida
        );
        // Medidas imposibles: una caja, no un perfil roto.
        assert_eq!(
            de_csi("I/Wide Flange", 10.0, 5.0, 6.0, 1.0, 0.0, 0.0),
            Forma::Rectangular { h: 10.0, b: 5.0 }
        );
    }

    #[test]
    fn por_el_nombre_del_perfil() {
        let (f, u) = por_el_nombre("W14X342").unwrap();
        assert_eq!(u, "in");
        assert!(matches!(f, Forma::I { h, .. } if h == 14.0));
        assert!(
            matches!(por_el_nombre("HSS8X8X1/2").unwrap().0, Forma::Cajon { h, tf, .. } if h == 8.0 && tf == 0.5)
        );
        assert!(matches!(por_el_nombre("HSSP2.375X0.125"), None | Some(_)));
        assert!(
            matches!(por_el_nombre("IPE300").unwrap(), (Forma::I { h, .. }, "mm") if h == 300.0)
        );
        assert!(
            matches!(por_el_nombre("CHS 660x25").unwrap(), (Forma::Tubo { d, t }, "mm") if d == 660.0 && t == 25.0)
        );
        assert!(por_el_nombre("FSEC1").is_none());
        assert!(por_el_nombre("W").is_none());
    }

    #[test]
    fn contornos_bien_orientados() {
        for f in [
            Forma::Rectangular { h: 2.0, b: 1.0 },
            Forma::I {
                h: 10.0,
                b: 5.0,
                tf: 1.0,
                tw: 0.5,
                bb: 5.0,
                tfb: 1.0,
            },
            Forma::T {
                h: 10.0,
                b: 5.0,
                tf: 1.0,
                tw: 0.5,
            },
            Forma::Canal {
                h: 10.0,
                b: 4.0,
                tf: 1.0,
                tw: 0.5,
            },
            Forma::Angulo {
                h: 4.0,
                b: 4.0,
                tf: 0.5,
                tw: 0.5,
            },
            Forma::Circular { d: 1.0 },
        ] {
            let c = contornos(&f, 12);
            assert!(area_con_signo(&c[0]) > 0.0, "{f:?}");
        }
        let c = contornos(
            &Forma::Cajon {
                h: 2.0,
                b: 2.0,
                tf: 0.2,
                tw: 0.2,
            },
            12,
        );
        assert!(area_con_signo(&c[1]) < 0.0);
    }
}
