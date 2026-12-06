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

/// **La rejilla de los circulos** de la triangulacion (ver [`Tin::de`]):
/// cada celda, los triangulos cuyo circulo circunscrito toca su caja; los
/// que tocarian demasiadas, en `grandes`.
struct Rejilla {
    x0: f64,
    y0: f64,
    lado: f64,
    columnas: i64,
    filas: i64,
    celdas: Vec<Vec<usize>>,
    grandes: Vec<usize>,
}

impl Rejilla {
    /// Una celda por cada dos puntos, mas o menos, sobre la caja de `x`, `y`.
    fn de(x: &[f64], y: &[f64]) -> Rejilla {
        let (mut x0, mut x1, mut y0, mut y1) = (f64::MAX, f64::MIN, f64::MAX, f64::MIN);
        for (&a, &b) in x.iter().zip(y) {
            x0 = x0.min(a);
            x1 = x1.max(a);
            y0 = y0.min(b);
            y1 = y1.max(b);
        }
        let area = ((x1 - x0) * (y1 - y0)).max(1e-9);
        let lado = (2.0 * area / x.len().max(1) as f64).sqrt().max(1e-6);
        let columnas = (((x1 - x0) / lado).floor() as i64 + 1).clamp(1, 4096);
        let filas = (((y1 - y0) / lado).floor() as i64 + 1).clamp(1, 4096);
        Rejilla {
            x0,
            y0,
            lado,
            columnas,
            filas,
            celdas: vec![Vec::new(); (columnas * filas) as usize],
            grandes: Vec::new(),
        }
    }

    fn celda(&self, v: f64, origen: f64, cuantas: i64) -> i64 {
        (((v - origen) / self.lado).floor() as i64).clamp(0, cuantas - 1)
    }

    /// Apunta el triangulo `k`, de circulo de centro (`cx`, `cy`) y radio²
    /// `r2`.
    fn apuntar(&mut self, k: usize, cx: f64, cy: f64, r2: f64) {
        let r = r2.sqrt();
        if !r.is_finite() || r / self.lado > 8.0 {
            self.grandes.push(k);
            return;
        }
        let (c0, c1) = (
            self.celda(cx - r, self.x0, self.columnas),
            self.celda(cx + r, self.x0, self.columnas),
        );
        let (f0, f1) = (
            self.celda(cy - r, self.y0, self.filas),
            self.celda(cy + r, self.y0, self.filas),
        );
        for f in f0..=f1 {
            for c in c0..=c1 {
                self.celdas[(f * self.columnas + c) as usize].push(k);
            }
        }
    }

    /// Los triangulos vivos cuyo circulo puede contener (`x`, `y`): los de
    /// su celda y los grandes. De paso se olvidan los ya quitados de esas
    /// listas, para que no crezcan.
    fn candidatos(&mut self, x: f64, y: f64, vivo: impl Fn(usize) -> bool, v: &mut Vec<usize>) {
        let c = self.celda(x, self.x0, self.columnas);
        let f = self.celda(y, self.y0, self.filas);
        let celda = &mut self.celdas[(f * self.columnas + c) as usize];
        celda.retain(|&k| vivo(k));
        v.extend_from_slice(celda);
        self.grandes.retain(|&k| vivo(k));
        v.extend_from_slice(&self.grandes);
    }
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
        // Los triangulos vivos (`None`, quitado) en el orden de siempre: los
        // que quedan, en el suyo, y los nuevos al final. Para no mirar todos
        // por cada punto (era O(n²): dos segundos con 10 000 puntos al abrir
        // y al tomar cada punto), cada uno se apunta en las celdas de una
        // rejilla que toca la caja de su circulo; los de circulo enorme (los
        // del triangulo de fuera), en una lista aparte que se mira siempre.
        // Los que se quitan son exactamente los mismos que antes, asi que la
        // red sale igual, triangulo a triangulo y en el mismo orden.
        let mut rejilla = Rejilla::de(&x[..n], &y[..n]);
        let mut tris: Vec<Option<T>> = Vec::with_capacity(2 * n + 1);
        let meter = |t: T, tris: &mut Vec<Option<T>>, rejilla: &mut Rejilla| {
            rejilla.apuntar(tris.len(), t.cx, t.cy, t.r2);
            tris.push(Some(t));
        };
        meter(nuevo(n, n + 1, n + 2), &mut tris, &mut rejilla);
        let mut candidatos = Vec::new();
        for i in 0..n {
            let dentro =
                |t: &T| (x[i] - t.cx).powi(2) + (y[i] - t.cy).powi(2) < t.r2 * (1.0 - 1e-12);
            candidatos.clear();
            rejilla.candidatos(x[i], y[i], |k| tris[k].is_some(), &mut candidatos);
            candidatos.sort_unstable();
            candidatos.dedup();
            candidatos.retain(|&k| tris[k].as_ref().is_some_and(&dentro));
            let malos: Vec<T> = candidatos.iter().filter_map(|&k| tris[k].take()).collect();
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
                        meter(nuevo(u, v, i), &mut tris, &mut rejilla);
                    }
                }
            }
        }
        let tris: Vec<T> = tris.into_iter().flatten().collect();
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

    /// La de antes de la rejilla (todos los triangulos por cada punto), para
    /// ver que la de ahora sale igual.
    fn de_a_lo_bruto(puntos: &[Punto]) -> Option<Tin> {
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

    #[test]
    fn la_rejilla_da_la_misma_red_que_mirarlos_todos() {
        let mut juegos: Vec<Vec<Punto>> = Vec::new();
        // Una malla (muchos en el mismo circulo), al azar, en linea y con
        // repetidos, en coordenadas UTM.
        let malla: Vec<Punto> = (0..400)
            .map(|i| {
                let (c, f) = ((i % 20) as f64, (i / 20) as f64);
                p(
                    "m",
                    300_000.0 + c * 2.5,
                    8_000_000.0 + f * 2.5,
                    Some(100.0 + c * 0.1),
                    "TN",
                )
            })
            .collect();
        juegos.push(malla);
        let mut semilla = 12345u64;
        let mut azar = || {
            semilla = semilla
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (semilla >> 11) as f64 / (1u64 << 53) as f64
        };
        let sueltos: Vec<Punto> = (0..700)
            .map(|_| {
                p(
                    "a",
                    5000.0 + azar() * 300.0,
                    3000.0 + azar() * 80.0,
                    Some(azar() * 5.0),
                    "TN",
                )
            })
            .collect();
        juegos.push(sueltos.clone());
        let mut con_repetidos = sueltos[..200].to_vec();
        con_repetidos.extend(sueltos[..50].iter().cloned());
        juegos.push(con_repetidos);
        juegos.push(
            (0..30)
                .map(|i| p("l", f64::from(i), f64::from(i) * 2.0, Some(1.0), "TN"))
                .collect(),
        );
        let mut casi = (0..30)
            .map(|i| p("l", f64::from(i), 0.0, Some(1.0), "TN"))
            .collect::<Vec<_>>();
        casi.push(p("x", 15.0, 0.001, Some(1.0), "TN"));
        juegos.push(casi);
        for ps in &juegos {
            assert_eq!(Tin::de(ps), de_a_lo_bruto(ps));
        }
    }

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
