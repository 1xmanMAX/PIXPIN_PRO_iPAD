//! **Un suplente para lo que Revit no guarda con forma** (13-nov-2026): la vegetación (`OST_Planting`) y el entorno
//! —personas, coches— (`OST_Entourage`) de un Revit son casi siempre RPC: una foto que Revit pone al renderizar, sin
//! sólidos en el archivo. En el modelo no salían (117 plantas y 10 personas en el de arquitectura de muestra) y un
//! jardín o una plaza quedaban pelados.
//!
//! De cada uno se sabe dónde está y cuánto ocupa (la caja de su cabecera, en pies): con eso se pone **una forma
//! sencilla de su tamaño** —un árbol, tronco y copa; una mata, solo copa; una persona, cuerpo y cabeza— que se ve
//! como lo que es: un suplente. Si el archivo trae su forma de verdad (un árbol modelado), esa manda y aquí no se
//! pone nada.

use pindesk_cad::modelo3d::Constructor3d;

const PIE: f64 = 0.3048;
const LADOS: usize = 8;
const VERDE: [f32; 4] = [0.36, 0.56, 0.30, 1.0];
const TRONCO: [f32; 4] = [0.42, 0.32, 0.22, 1.0];
const PERSONA: [f32; 4] = [0.62, 0.62, 0.66, 1.0];

/// Un sólido de revolución de `LADOS` lados: anillos (radio, altura) de abajo arriba; un radio 0 es un vértice.
fn revolucion(centro: [f64; 2], anillos: &[(f64, f64)]) -> (Vec<[f64; 3]>, Vec<u32>) {
    let mut p: Vec<[f64; 3]> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut primeros: Vec<(u32, bool)> = Vec::new();
    for (r, z) in anillos {
        let base = p.len() as u32;
        if *r <= 1e-9 {
            p.push([centro[0], centro[1], *z]);
            primeros.push((base, true));
        } else {
            for k in 0..LADOS {
                let a = std::f64::consts::TAU * k as f64 / LADOS as f64;
                p.push([centro[0] + r * a.cos(), centro[1] + r * a.sin(), *z]);
            }
            primeros.push((base, false));
        }
    }
    let n = LADOS as u32;
    for w in primeros.windows(2) {
        let ((a, pa), (b, pb)) = (w[0], w[1]);
        for k in 0..n {
            let k2 = (k + 1) % n;
            match (pa, pb) {
                (true, true) => {}
                (true, false) => idx.extend([a, b + k2, b + k]),
                (false, true) => idx.extend([a + k, a + k2, b]),
                (false, false) => {
                    idx.extend([a + k, a + k2, b + k2]);
                    idx.extend([a + k, b + k2, b + k]);
                }
            }
        }
    }
    // Las tapas de los extremos que no acaban en punta.
    if let Some((a, false)) = primeros.first().copied() {
        for k in 1..n - 1 {
            idx.extend([a, a + k + 1, a + k]);
        }
    }
    if let Some((b, false)) = primeros.last().copied() {
        for k in 1..n - 1 {
            idx.extend([b, b + k, b + k + 1]);
        }
    }
    (p, idx)
}

/// Qué suplente toca a una categoría; `None` si no lleva.
pub fn clase_de(categoria: Option<&str>) -> Option<&'static str> {
    match categoria? {
        "OST_Planting" => Some("IfcGeographicElement"),
        "OST_Entourage" => Some("IfcFurnishingElement"),
        _ => None,
    }
}

/// Pone en `c` el suplente del elemento `e` (su caja en pies: x, y, z mínimos y máximos), en metros. Falso si la
/// caja no vale (sin tamaño, o desmedida).
pub fn poner(c: &mut Constructor3d, e: u32, categoria: &str, caja: [f64; 6]) -> bool {
    let m: Vec<f64> = caja.iter().map(|v| v * PIE).collect();
    let (ancho, fondo, alto) = (m[3] - m[0], m[4] - m[1], m[5] - m[2]);
    if !m.iter().all(|v| v.is_finite())
        || !(0.15..=80.0).contains(&alto)
        || !(0.1..=80.0).contains(&ancho.max(fondo))
    {
        return false;
    }
    let centro = [(m[0] + m[3]) / 2.0, (m[1] + m[4]) / 2.0];
    let radio = ancho.min(fondo).max(ancho.max(fondo) * 0.5) / 2.0;
    let z0 = m[2];
    let pieza = |c: &mut Constructor3d, anillos: &[(f64, f64)], color: [f32; 4]| {
        let (p, i) = revolucion(centro, anillos);
        c.malla_lisa(e, &p, &i, color, 30.0);
    };
    if categoria == "OST_Entourage" {
        if alto > 2.6 || radio * 2.0 > alto {
            // No es una persona (un coche, un grupo): su caja, redondeada.
            pieza(
                c,
                &[
                    (radio * 0.9, z0),
                    (radio, z0 + alto * 0.5),
                    (radio * 0.75, z0 + alto),
                ],
                PERSONA,
            );
        } else {
            let r = (alto * 0.13).min(radio);
            pieza(
                c,
                &[
                    (r * 0.7, z0),
                    (r, z0 + alto * 0.55),
                    (r * 0.9, z0 + alto * 0.8),
                    (r * 0.35, z0 + alto * 0.86),
                ],
                PERSONA,
            );
            pieza(
                c,
                &[
                    (0.0, z0 + alto * 0.85),
                    (r * 0.5, z0 + alto * 0.9),
                    (r * 0.5, z0 + alto * 0.96),
                    (0.0, z0 + alto),
                ],
                PERSONA,
            );
        }
    } else if alto > 2.5 && alto > radio * 0.8 {
        // Un árbol: el tronco hasta un tercio y la copa encima.
        let tronco = (alto * 0.035).clamp(0.06, 0.45);
        pieza(c, &[(tronco * 1.3, z0), (tronco, z0 + alto * 0.4)], TRONCO);
        let (b, h) = (z0 + alto * 0.3, alto * 0.7);
        pieza(
            c,
            &[
                (0.0, b),
                (radio * 0.75, b + h * 0.2),
                (radio, b + h * 0.5),
                (radio * 0.7, b + h * 0.82),
                (0.0, b + h),
            ],
            VERDE,
        );
    } else {
        // Una mata o un seto: solo la copa, desde el suelo.
        pieza(
            c,
            &[
                (radio * 0.6, z0),
                (radio, z0 + alto * 0.45),
                (radio * 0.7, z0 + alto * 0.85),
                (0.0, z0 + alto),
            ],
            VERDE,
        );
    }
    true
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_arbol_es_tronco_y_copa_dentro_de_su_caja() {
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcGeographicElement", "Arbol");
        // 5 × 5 × 6 m, en pies.
        let caja = [0.0, 0.0, 0.0, 5.0 / PIE, 5.0 / PIE, 6.0 / PIE];
        assert!(poner(&mut c, e, "OST_Planting", caja));
        let m = c.terminar();
        assert!(m.opacos.len() / 3 > 40);
        for v in &m.vertices {
            let p = [
                f64::from(v.pos[0]) + m.origen[0],
                f64::from(v.pos[1]) + m.origen[1],
                f64::from(v.pos[2]) + m.origen[2],
            ];
            assert!(
                p[0] > -0.01
                    && p[0] < 5.01
                    && p[1] > -0.01
                    && p[1] < 5.01
                    && p[2] > -0.01
                    && p[2] < 6.01,
                "{p:?}"
            );
        }
        // Una persona de 1,75 m: cuerpo y cabeza.
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("IfcFurnishingElement", "Persona");
        assert!(poner(
            &mut c,
            e,
            "OST_Entourage",
            [0.0, 0.0, 0.0, 2.2, 2.2, 5.75]
        ));
        assert!(!c.terminar().opacos.is_empty());
        // Caso negativo: sin caja que valga no se pone nada; y solo llevan suplente esas dos categorías.
        let mut c = Constructor3d::nuevo();
        let e = c.elemento("x", "x");
        assert!(!poner(
            &mut c,
            e,
            "OST_Planting",
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0]
        ));
        assert!(!poner(
            &mut c,
            e,
            "OST_Planting",
            [0.0, 0.0, 0.0, f64::NAN, 1.0, 1.0]
        ));
        assert_eq!(clase_de(Some("OST_Planting")), Some("IfcGeographicElement"));
        assert_eq!(clase_de(Some("OST_Walls")), None);
        assert_eq!(clase_de(None), None);
    }
}
