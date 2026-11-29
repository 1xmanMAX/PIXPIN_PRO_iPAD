//! **El terreno como una red de triangulos (TIN)** (Android 0.256,
//! `TinDelTerreno.kt`; las reglas de vereda: «TN, EJ, BC y VE son
//! terreno»): la triangulacion de Delaunay de los puntos de terreno con
//! cota, hecha aqui (Bowyer–Watson): un triangulo enorme que lo contiene
//! todo y cada punto metido quitando los triangulos cuyo circulo
//! circunscrito lo contiene y cerrando el hueco con el punto nuevo.
//!
//! Sirve para la cota del terreno en cualquier sitio de dentro
//! ([`Tin::cota_en`]), para el corte y relleno y para la superficie del 3D.
//! Las coordenadas van relativas al centro (unas UTM no pierden decimales).
//! Dos puntos en el mismo sitio (al milimetro) cuentan una vez.

use std::collections::{HashMap, HashSet};

use crate::puntos::Punto;

/// La red: sus puntos (con cota) y sus triangulos (tres indices, en
/// sentido contrario a las agujas).
#[derive(Debug, Clone, PartialEq)]
pub struct Tin {
    pub puntos: Vec<Punto>,
    pub triangulos: Vec<[usize; 3]>,
    e0: f64,
    n0: f64,
}

impl Tin {
    /// La red de `puntos` (solo los que tienen cota); `None` con menos de
    /// tres que no esten en linea.
    pub fn de(puntos: &[Punto]) -> Option<Tin> {
        let mut vistos = HashSet::new();
        let ps: Vec<Punto> = puntos
            .iter()
            .filter(|p| p.cota.is_some())
            .filter(|p| {
                vistos.insert((
                    (p.este * 1000.0).round() as i64,
                    (p.norte * 1000.0).round() as i64,
                ))
            })
            .cloned()
            .collect();
        let n = ps.len();
        if n < 3 {
            return None;
        }
        let e0 = ps.iter().map(|p| p.este).sum::<f64>() / n as f64;
        let n0 = ps.iter().map(|p| p.norte).sum::<f64>() / n as f64;
        let mut x: Vec<f64> = ps.iter().map(|p| p.este - e0).collect();
        let mut y: Vec<f64> = ps.iter().map(|p| p.norte - n0).collect();
        let lado = x
            .iter()
            .chain(y.iter())
            .map(|v| v.abs())
            .fold(1.0f64, f64::max)
            * 20.0;
        x.extend([-lado, lado, 0.0]);
        y.extend([-lado, -lado, lado]);
        struct T {
            v: [usize; 3],
            cx: f64,
            cy: f64,
            r2: f64,
        }
        let nuevo = |a: usize, b: usize, c: usize| {
            let d = 2.0 * (x[a] * (y[b] - y[c]) + x[b] * (y[c] - y[a]) + x[c] * (y[a] - y[b]));
            if d.abs() < 1e-18 {
                return T {
                    v: [a, b, c],
                    cx: 0.0,
                    cy: 0.0,
                    r2: f64::INFINITY,
                };
            }
            let (a2, b2, c2) = (
                x[a] * x[a] + y[a] * y[a],
                x[b] * x[b] + y[b] * y[b],
                x[c] * x[c] + y[c] * y[c],
            );
            let cx = (a2 * (y[b] - y[c]) + b2 * (y[c] - y[a]) + c2 * (y[a] - y[b])) / d;
            let cy = (a2 * (x[c] - x[b]) + b2 * (x[a] - x[c]) + c2 * (x[b] - x[a])) / d;
            T {
                v: [a, b, c],
                cx,
                cy,
                r2: (x[a] - cx).powi(2) + (y[a] - cy).powi(2),
            }
        };
        let mut tris = vec![nuevo(n, n + 1, n + 2)];
        for i in 0..n {
            let dentro =
                |t: &T| (x[i] - t.cx).powi(2) + (y[i] - t.cy).powi(2) < t.r2 * (1.0 - 1e-12);
            let (malos, mut quedan): (Vec<T>, Vec<T>) = tris.into_iter().partition(|t| dentro(t));
            // El borde del hueco: las aristas de los malos que no comparte otro.
            let mut cuenta: HashMap<(usize, usize), usize> = HashMap::new();
            let aristas = |t: &T| [(t.v[0], t.v[1]), (t.v[1], t.v[2]), (t.v[2], t.v[0])];
            for t in &malos {
                for (u, v) in aristas(t) {
                    *cuenta.entry((u.min(v), u.max(v))).or_default() += 1;
                }
            }
            for t in &malos {
                for (u, v) in aristas(t) {
                    if cuenta[&(u.min(v), u.max(v))] == 1 {
                        quedan.push(nuevo(u, v, i));
                    }
                }
            }
            tris = quedan;
        }
        let area = |t: [usize; 3]| {
            (x[t[1]] - x[t[0]]) * (y[t[2]] - y[t[0]]) - (x[t[2]] - x[t[0]]) * (y[t[1]] - y[t[0]])
        };
        let triangulos: Vec<[usize; 3]> = tris
            .iter()
            .filter(|t| t.v.iter().all(|&v| v < n))
            .map(|t| {
                if area(t.v) >= 0.0 {
                    t.v
                } else {
                    [t.v[0], t.v[2], t.v[1]]
                }
            })
            .filter(|&t| area(t) > 1e-12)
            .collect();
        if triangulos.is_empty() {
            return None;
        }
        Some(Tin {
            puntos: ps,
            triangulos,
            e0,
            n0,
        })
    }

    /// La cota del terreno en (`este`, `norte`), interpolada en su
    /// triangulo; `None` fuera de la red.
    pub fn cota_en(&self, este: f64, norte: f64) -> Option<f64> {
        let (x, y) = (este - self.e0, norte - self.n0);
        let xy = |i: usize| {
            (
                self.puntos[i].este - self.e0,
                self.puntos[i].norte - self.n0,
            )
        };
        for t in &self.triangulos {
            let ((xa, ya), (xb, yb), (xc, yc)) = (xy(t[0]), xy(t[1]), xy(t[2]));
            let d = (yb - yc) * (xa - xc) + (xc - xb) * (ya - yc);
            if d.abs() < 1e-15 {
                continue;
            }
            let l1 = ((yb - yc) * (x - xc) + (xc - xb) * (y - yc)) / d;
            let l2 = ((yc - ya) * (x - xc) + (xa - xc) * (y - yc)) / d;
            let l3 = 1.0 - l1 - l2;
            let tol = -1e-9;
            if l1 >= tol && l2 >= tol && l3 >= tol {
                let z = |i: usize| self.puntos[i].cota.unwrap_or(0.0);
                return Some(l1 * z(t[0]) + l2 * z(t[1]) + l3 * z(t[2]));
            }
        }
        None
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::reglas::pruebas::p;

    #[test]
    fn el_tin_de_un_cuadrado_con_su_centro_interpola_un_plano() {
        let z = |x: f64, y: f64| 100.0 + x + 2.0 * y;
        let ps: Vec<Punto> = [
            (0.0, 0.0),
            (10.0, 0.0),
            (10.0, 10.0),
            (0.0, 10.0),
            (5.0, 5.0),
        ]
        .iter()
        .enumerate()
        .map(|(i, &(x, y))| {
            p(
                &format!("T{i}"),
                500000.0 + x,
                8000000.0 + y,
                Some(z(x, y)),
                "TN",
            )
        })
        .collect();
        let tin = Tin::de(&ps).unwrap();
        assert_eq!(tin.triangulos.len(), 4);
        assert!((tin.cota_en(500002.0, 8000003.0).unwrap() - z(2.0, 3.0)).abs() < 1e-6);
        assert!((tin.cota_en(500009.5, 8000000.2).unwrap() - z(9.5, 0.2)).abs() < 1e-6);
        assert!(
            tin.cota_en(500011.0, 8000005.0).is_none(),
            "fuera de la red"
        );
        let en_linea = [
            ps[0].clone(),
            ps[1].clone(),
            p("X", 500020.0, 8000000.0, Some(1.0), "TN"),
        ];
        assert!(Tin::de(&en_linea).is_none(), "en linea no hay red");
    }
}
