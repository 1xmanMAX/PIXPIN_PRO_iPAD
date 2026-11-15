//! Las superficies de ACIS como funciones de (u, v): evaluar, la normal,
//! la inversa (de un punto a sus parametros), la periodicidad, los polos y
//! el paso de la rejilla para una tolerancia. La parametrizacion es la de
//! esta libreria (angulos en radianes y distancias), no tiene por que ser
//! la de ACIS: solo se usa para triangular.

// Aritmetica de vectores y matrices de tamano fijo ([f64; 3], [u32; 3]...):
// los indices son constantes o modulo su largo y no pueden salirse.
#![allow(clippy::indexing_slicing)]

use crate::acis::{unitario, Superficie, SuperficieBs};
use crate::modelo::P3;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

pub fn suma(a: P3, b: P3) -> P3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn resta(a: P3, b: P3) -> P3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn por(a: P3, k: f64) -> P3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn punto(a: P3, b: P3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cruz(a: P3, b: P3) -> P3 {
    crate::geom::cruz(a, b)
}
pub fn largo(a: P3) -> f64 {
    punto(a, a).sqrt()
}
pub fn dist(a: P3, b: P3) -> f64 {
    largo(resta(a, b))
}

/// Una superficie lista para evaluar (con sus ejes ya calculados).
#[derive(Debug, Clone)]
pub enum Sup {
    Cono {
        c: P3,
        n: P3,
        x: P3,
        y: P3,
        /// Semiejes de la elipse de base.
        a: f64,
        b: f64,
        /// Tangente del semiangulo (0 = cilindro).
        t: f64,
        /// +1 normales hacia fuera del eje, -1 hacia dentro.
        signo: f64,
    },
    Esfera {
        c: P3,
        r: f64,
        x: P3,
        y: P3,
        z: P3,
    },
    Toro {
        c: P3,
        mayor: f64,
        menor: f64,
        x: P3,
        y: P3,
        z: P3,
    },
    Spline {
        s: Box<SuperficieBs>,
        dom: [f64; 4],
        periodo: [Option<f64>; 2],
    },
    /// Solo como base de un desfase (las caras planas van aparte).
    Plano {
        o: P3,
        x: P3,
        y: P3,
        n: P3,
    },
    /// Desfase de otra superficie por su normal.
    Desfase {
        base: Box<Sup>,
        d: f64,
        inv: bool,
    },
}

impl Sup {
    /// `None` para los planos (se triangulan aparte) y lo que no se evalua.
    pub fn de(s: &Superficie) -> Option<Sup> {
        Some(match s {
            Superficie::Cono {
                centro,
                eje,
                mayor,
                razon,
                seno,
                coseno,
            } => {
                let a = largo(*mayor);
                if !(a > 0.0) || coseno.abs() < 1e-12 || !(razon.abs() > 0.0) {
                    return None;
                }
                let x = unitario(*mayor)?;
                let y = unitario(cruz(*eje, x))?;
                Sup::Cono {
                    c: *centro,
                    n: *eje,
                    x,
                    y,
                    a,
                    b: a * razon.abs(),
                    t: seno / coseno,
                    signo: if *coseno < 0.0 { -1.0 } else { 1.0 },
                }
            }
            Superficie::Esfera {
                centro,
                radio,
                eje_u,
                polo,
            } => {
                if !(radio.abs() > 0.0) {
                    return None;
                }
                let z = *polo;
                let y = unitario(cruz(z, *eje_u))?;
                let x = cruz(y, z);
                Sup::Esfera {
                    c: *centro,
                    r: *radio,
                    x,
                    y,
                    z,
                }
            }
            Superficie::Toro {
                centro,
                eje,
                mayor,
                menor,
                eje_u,
            } => {
                if !(menor.abs() > 0.0) {
                    return None;
                }
                let z = *eje;
                let y = unitario(cruz(z, *eje_u))?;
                let x = cruz(y, z);
                Sup::Toro {
                    c: *centro,
                    mayor: *mayor,
                    menor: *menor,
                    x,
                    y,
                    z,
                }
            }
            Superficie::Spline(b) => {
                let (u0, u1) = b.u.dominio();
                let (v0, v1) = b.v.dominio();
                if !(u1 > u0 && v1 > v0) {
                    return None;
                }
                let mut s = Sup::Spline {
                    s: b.clone(),
                    dom: [u0, u1, v0, v1],
                    periodo: [None, None],
                };
                // Cerrada en u o en v: se trata como periodica.
                let tam = b
                    .polos
                    .iter()
                    .fold(0.0f64, |m, p| {
                        m.max(p[0].abs()).max(p[1].abs()).max(p[2].abs())
                    })
                    .max(1e-9);
                let cerrada = |enu: bool| {
                    (0..=4).all(|k| {
                        let f = k as f64 / 4.0;
                        let (p, q) = if enu {
                            let v = v0 + f * (v1 - v0);
                            (b.punto(u0, v), b.punto(u1, v))
                        } else {
                            let u = u0 + f * (u1 - u0);
                            (b.punto(u, v0), b.punto(u, v1))
                        };
                        matches!((p, q), (Some(p), Some(q)) if dist(p, q) < tam * 1e-7)
                    })
                };
                let per = [
                    (b.cerrada[0] || cerrada(true)).then_some(u1 - u0),
                    (b.cerrada[1] || cerrada(false)).then_some(v1 - v0),
                ];
                if let Sup::Spline { periodo, .. } = &mut s {
                    *periodo = per;
                }
                s
            }
            Superficie::Plano {
                origen,
                normal,
                eje_u,
            } => Sup::Plano {
                o: *origen,
                x: *eje_u,
                y: cruz(*normal, *eje_u),
                n: *normal,
            },
            Superficie::Desfase {
                base,
                distancia,
                invertida,
            } => Sup::Desfase {
                base: Box::new(Sup::de(base)?),
                d: *distancia,
                inv: *invertida,
            },
            _ => return None,
        })
    }

    pub fn eval(&self, u: f64, v: f64) -> Option<P3> {
        Some(match self {
            Sup::Cono {
                c,
                n,
                x,
                y,
                a,
                b,
                t,
                ..
            } => {
                let f = 1.0 + v * t / a;
                let r = suma(por(*x, a * u.cos() * f), por(*y, b * u.sin() * f));
                suma(suma(*c, por(*n, v)), r)
            }
            Sup::Esfera { c, r, x, y, z } => {
                let (cv, sv) = (v.cos(), v.sin());
                let d = suma(
                    suma(por(*x, cv * u.cos()), por(*y, cv * u.sin())),
                    por(*z, sv),
                );
                // Radio negativo: la misma esfera con las normales hacia dentro.
                suma(*c, por(d, r.abs()))
            }
            Sup::Toro {
                c,
                mayor,
                menor,
                x,
                y,
                z,
            } => {
                let radial = suma(por(*x, u.cos()), por(*y, u.sin()));
                suma(
                    suma(*c, por(radial, mayor + menor * v.cos())),
                    por(*z, menor * v.sin()),
                )
            }
            Sup::Spline { s, dom, periodo } => {
                let u = envolver(u, dom[0], periodo[0]);
                let v = envolver(v, dom[2], periodo[1]);
                s.punto(u, v)?
            }
            Sup::Plano { o, x, y, .. } => suma(*o, suma(por(*x, u), por(*y, v))),
            Sup::Desfase { base, d, .. } => suma(base.eval(u, v)?, por(base.normal(u, v)?, *d)),
        })
    }

    /// La normal de la superficie (unitaria, en su sentido propio).
    pub fn normal(&self, u: f64, v: f64) -> Option<P3> {
        match self {
            Sup::Cono {
                n,
                x,
                y,
                a,
                b,
                t,
                signo,
                ..
            } => {
                let f = 1.0 + v * t / a;
                // La direccion de la normal no depende de |f| (es la misma a
                // lo largo de cada generatriz): asi tambien vale en el apice.
                // En el apice (f = ±0) se toma la hoja de f > 0.
                let fs = if f < -1e-9 { -1.0 } else { 1.0 };
                let pu = suma(por(*x, -a * u.sin() * fs), por(*y, b * u.cos() * fs));
                let radial = suma(por(*x, a * u.cos()), por(*y, b * u.sin()));
                let pv = suma(*n, por(radial, t / a));
                let mut nn = unitario(cruz(pu, pv)).or_else(|| unitario(radial))?;
                if punto(nn, radial) * signo * fs < 0.0 {
                    nn = por(nn, -1.0);
                }
                Some(nn)
            }
            Sup::Esfera { c, r, .. } => {
                let p = self.eval(u, v)?;
                unitario(por(resta(p, *c), r.signum()))
            }
            Sup::Toro {
                c, mayor, menor, z, ..
            } => {
                let p = self.eval(u, v)?;
                // Del centro del tubo al punto, dividido por el radio menor
                // (con su signo: negativo, normales hacia dentro).
                let radial = unitario(resta(resta(p, *c), por(*z, punto(resta(p, *c), *z))))?;
                let tubo = suma(*c, por(radial, *mayor));
                unitario(por(resta(p, tubo), 1.0 / menor))
            }
            Sup::Spline { s, dom, periodo } => {
                // Con las derivadas exactas; donde se anulan (un polo de la
                // superficie), por diferencias un poco mas alla.
                let (_, du, dv) = s.punto_y_derivadas(
                    envolver(u, dom[0], periodo[0]),
                    envolver(v, dom[2], periodo[1]),
                )?;
                let n = match unitario(cruz(du, dv)) {
                    Some(n) if largo(cruz(du, dv)) > 1e-9 * largo(du) * largo(dv) => n,
                    _ => {
                        let h = 1e-5 * ((dom[1] - dom[0]) + (dom[3] - dom[2]));
                        let (du, dv) = self.derivadas(u, v, h)?;
                        unitario(cruz(du, dv))?
                    }
                };
                Some(if s.invertida { por(n, -1.0) } else { n })
            }
            Sup::Plano { n, .. } => Some(*n),
            Sup::Desfase { base, inv, .. } => {
                let n = base.normal(u, v)?;
                Some(if *inv { por(n, -1.0) } else { n })
            }
        }
    }

    fn derivadas(&self, u: f64, v: f64, h: f64) -> Option<(P3, P3)> {
        let (u0, u1, v0, v1) = match self {
            Sup::Spline { dom, periodo, .. } => (
                if periodo[0].is_some() {
                    u - h
                } else {
                    (u - h).max(dom[0])
                },
                if periodo[0].is_some() {
                    u + h
                } else {
                    (u + h).min(dom[1])
                },
                if periodo[1].is_some() {
                    v - h
                } else {
                    (v - h).max(dom[2])
                },
                if periodo[1].is_some() {
                    v + h
                } else {
                    (v + h).min(dom[3])
                },
            ),
            _ => (u - h, u + h, v - h, v + h),
        };
        let du = por(
            resta(self.eval(u1, v)?, self.eval(u0, v)?),
            1.0 / (u1 - u0).max(1e-300),
        );
        let dv = por(
            resta(self.eval(u, v1)?, self.eval(u, v0)?),
            1.0 / (v1 - v0).max(1e-300),
        );
        Some((du, dv))
    }

    /// Periodo en u y en v.
    pub fn periodo(&self) -> [Option<f64>; 2] {
        match self {
            Sup::Cono { .. } | Sup::Esfera { .. } => [Some(TAU), None],
            Sup::Toro { .. } => [Some(TAU), Some(TAU)],
            Sup::Spline { periodo, .. } => *periodo,
            Sup::Plano { .. } => [None, None],
            Sup::Desfase { base, .. } => base.periodo(),
        }
    }

    /// El dominio en v (para cerrar caras con un polo y las caras enteras).
    pub fn dominio(&self) -> [f64; 4] {
        match self {
            Sup::Cono { a, t, .. } => {
                let apice = if t.abs() > 1e-12 { -a / t } else { 0.0 };
                [0.0, TAU, apice.min(0.0), apice.max(0.0)]
            }
            Sup::Esfera { .. } => [0.0, TAU, -FRAC_PI_2, FRAC_PI_2],
            Sup::Toro { .. } => [0.0, TAU, -PI, PI],
            Sup::Spline { dom, .. } => *dom,
            Sup::Plano { .. } => [-1e9, 1e9, -1e9, 1e9],
            Sup::Desfase { base, .. } => base.dominio(),
        }
    }

    /// Si un punto esta en un polo (donde u no esta definido).
    pub fn en_polo(&self, p: P3, eps: f64) -> Option<f64> {
        match self {
            Sup::Esfera { c, r, z, .. } => {
                for s in [1.0, -1.0] {
                    if dist(p, suma(*c, por(*z, r.abs() * s))) < eps {
                        return Some(FRAC_PI_2 * s);
                    }
                }
                None
            }
            Sup::Cono { c, n, a, t, .. } if t.abs() > 1e-12 => {
                let h = -a / t;
                (dist(p, suma(*c, por(*n, h))) < eps).then_some(h)
            }
            Sup::Desfase { base, d, .. } => {
                let polo = base.en_polo(p, eps + d.abs());
                let v = polo?;
                let q = base.eval(0.0, v)?;
                let n = base.normal(0.0, v)?;
                (dist(p, suma(q, por(n, *d))) < eps).then_some(v)
            }
            _ => None,
        }
    }

    /// De un punto a (u, v), cerca de `guia` si se da.
    pub fn inversa(&self, p: P3, guia: Option<[f64; 2]>) -> Option<[f64; 2]> {
        match self {
            Sup::Cono {
                c,
                n,
                x,
                y,
                a,
                b,
                t,
                ..
            } => {
                let d = resta(p, *c);
                let h = punto(d, *n);
                let f = 1.0 + h * t / a;
                let q = resta(d, por(*n, h));
                let s = if f < 0.0 { -1.0 } else { 1.0 };
                Some([(s * punto(q, *y) / b).atan2(s * punto(q, *x) / a), h])
            }
            Sup::Esfera { c, r, x, y, z } => {
                let d = por(resta(p, *c), 1.0 / r.abs());
                let fi = punto(d, *z).clamp(-1.0, 1.0).asin();
                Some([punto(d, *y).atan2(punto(d, *x)), fi])
            }
            Sup::Toro {
                c,
                mayor,
                menor,
                x,
                y,
                z,
            } => {
                let d = resta(p, *c);
                let h = punto(d, *z);
                let q = resta(d, por(*z, h));
                let rho = largo(q);
                let u = punto(q, *y).atan2(punto(q, *x));
                let v = (h / menor).atan2((rho - mayor) / menor);
                Some([u, v])
            }
            Sup::Spline { s, dom, periodo } => inversa_spline(s, dom, periodo, p, guia),
            Sup::Plano { o, x, y, .. } => {
                let q = resta(p, *o);
                Some([punto(q, *x), punto(q, *y)])
            }
            // El pie del punto en la base tiene los mismos parametros.
            Sup::Desfase { base, .. } => base.inversa(p, guia),
        }
    }

    /// Cuanto mide en 3D una unidad de u y de v (aproximado), para que la
    /// triangulacion en (u, v) no se deforme.
    pub fn metrica(&self, vmed: f64) -> [f64; 2] {
        match self {
            Sup::Cono { a, b, t, .. } => {
                let f = (1.0 + vmed * t / a).abs().max(1e-3);
                [a.max(*b) * f, (1.0 + t * t).sqrt()]
            }
            Sup::Esfera { r, .. } => [r.abs() * vmed.cos().abs().max(0.2), r.abs()],
            Sup::Toro { mayor, menor, .. } => [
                (mayor + menor * vmed.cos()).abs().max(menor.abs() * 0.2),
                menor.abs(),
            ],
            Sup::Plano { .. } => [1.0, 1.0],
            Sup::Desfase { base, .. } => base.metrica(vmed),
            Sup::Spline { dom, .. } => {
                let mut su = 0.0;
                let mut sv = 0.0;
                let mut n = 0.0;
                for i in 0..=4 {
                    for j in 0..=4 {
                        let u = dom[0] + (dom[1] - dom[0]) * i as f64 / 4.0;
                        let v = dom[2] + (dom[3] - dom[2]) * j as f64 / 4.0;
                        if let Some((du, dv)) =
                            self.derivadas(u, v, 1e-4 * (dom[1] - dom[0] + dom[3] - dom[2]))
                        {
                            su += largo(du);
                            sv += largo(dv);
                            n += 1.0;
                        }
                    }
                }
                if n == 0.0 {
                    return [1.0, 1.0];
                }
                [(su / n).max(1e-12), (sv / n).max(1e-12)]
            }
        }
    }

    /// El paso de la rejilla (en unidades de u y v) para una tolerancia de
    /// cuerda `tol` y un angulo maximo `ang` entre normales vecinas.
    pub fn pasos(&self, tol: f64, ang: f64, vmed: f64) -> [f64; 2] {
        let paso_ang = |r: f64| -> f64 {
            let r = r.abs();
            if !(r > 0.0) {
                return ang;
            }
            let d = if tol >= r {
                FRAC_PI_2
            } else {
                2.0 * (1.0 - tol / r).acos()
            };
            d.min(ang).max(1e-3)
        };
        match self {
            Sup::Cono { a, b, t, .. } => {
                let f = (1.0 + vmed * t / a).abs().max(1e-3);
                let du = paso_ang(a.max(*b) * f);
                // Las generatrices son rectas: en v basta que los
                // triangulos no sean demasiado alargados (y se acota el
                // numero de filas al teselar).
                [du, a.max(*b) * f * du * 4.0]
            }
            Sup::Esfera { r, .. } => {
                let d = paso_ang(*r);
                [d, d]
            }
            Sup::Toro { mayor, menor, .. } => {
                [paso_ang(mayor.abs() + menor.abs()), paso_ang(*menor)]
            }
            Sup::Plano { .. } => [f64::INFINITY, f64::INFINITY],
            Sup::Desfase { base, .. } => base.pasos(tol, ang, vmed),
            Sup::Spline { dom, .. } => {
                // Curvatura maxima estimada con segundas diferencias.
                let n = 16;
                let mut k: f64 = 0.0;
                let mut m = [1.0f64, 1.0];
                let (hu, hv) = ((dom[1] - dom[0]) / n as f64, (dom[3] - dom[2]) / n as f64);
                let met = self.metrica(vmed);
                m[0] = met[0];
                m[1] = met[1];
                for i in 1..n {
                    for j in 1..n {
                        let u = dom[0] + hu * i as f64;
                        let v = dom[2] + hv * j as f64;
                        let (Some(p), Some(a1), Some(a2), Some(b1), Some(b2)) = (
                            self.eval(u, v),
                            self.eval(u - hu, v),
                            self.eval(u + hu, v),
                            self.eval(u, v - hv),
                            self.eval(u, v + hv),
                        ) else {
                            continue;
                        };
                        let du2 = largo(suma(resta(a1, p), resta(a2, p)))
                            / (hu * m[0]).powi(2).max(1e-300);
                        let dv2 = largo(suma(resta(b1, p), resta(b2, p)))
                            / (hv * m[1]).powi(2).max(1e-300);
                        k = k.max(du2).max(dv2);
                    }
                }
                // Desvio de una cuerda de largo L: k L^2 / 8.
                let l = if k > 0.0 {
                    (8.0 * tol / k).sqrt()
                } else {
                    f64::INFINITY
                };
                let l_ang = if k > 0.0 { ang / k } else { f64::INFINITY };
                let l = l.min(l_ang);
                let du = (l / m[0])
                    .min((dom[1] - dom[0]) / 2.0)
                    .max((dom[1] - dom[0]) / 512.0);
                let dv = (l / m[1])
                    .min((dom[3] - dom[2]) / 2.0)
                    .max((dom[3] - dom[2]) / 512.0);
                [du, dv]
            }
        }
    }
}

fn envolver(x: f64, ini: f64, periodo: Option<f64>) -> f64 {
    match periodo {
        Some(p) if p > 0.0 && x.is_finite() => ini + (x - ini).rem_euclid(p),
        _ => x,
    }
}

/// Newton sobre la distancia, desde la guia o desde el mejor punto de una
/// rejilla.
fn inversa_spline(
    s: &SuperficieBs,
    dom: &[f64; 4],
    periodo: &[Option<f64>; 2],
    p: P3,
    guia: Option<[f64; 2]>,
) -> Option<[f64; 2]> {
    let ev = |u: f64, v: f64| -> Option<P3> {
        s.punto(
            envolver(u, dom[0], periodo[0]).clamp(dom[0], dom[1]),
            envolver(v, dom[2], periodo[1]).clamp(dom[2], dom[3]),
        )
    };
    let tam = s
        .polos
        .iter()
        .take(64)
        .fold(0.0f64, |m, q| m.max(dist(*q, p)))
        .max(1e-9);
    // Newton (Gauss-Newton sobre la distancia) desde (u, v), con las
    // derivadas exactas de la B-spline (una evaluacion por paso).
    let newton = |mut u: f64, mut v: f64| -> Option<([f64; 2], f64)> {
        for _ in 0..30 {
            let (q, du, dv) = s.punto_y_derivadas(
                envolver(u, dom[0], periodo[0]).clamp(dom[0], dom[1]),
                envolver(v, dom[2], periodo[1]).clamp(dom[2], dom[3]),
            )?;
            let r = resta(q, p);
            // Ya esta encima: no hace falta otro paso.
            let d = largo(r);
            if d < tam * 1e-12 {
                return Some(([u, v], d));
            }
            // (J^T J) d = -J^T r
            let a = punto(du, du);
            let b = punto(du, dv);
            let c = punto(dv, dv);
            let e = -punto(du, r);
            let f = -punto(dv, r);
            let det = a * c - b * b;
            if det.abs() < 1e-300 {
                break;
            }
            let x = (e * c - b * f) / det;
            let y = (a * f - b * e) / det;
            u += x;
            v += y;
            if periodo[0].is_none() {
                u = u.clamp(dom[0], dom[1]);
            }
            if periodo[1].is_none() {
                v = v.clamp(dom[2], dom[3]);
            }
            if x.abs() < 1e-12 * (dom[1] - dom[0]) && y.abs() < 1e-12 * (dom[3] - dom[2]) {
                break;
            }
        }
        Some(([u, v], dist(ev(u, v)?, p)))
    };
    // Lo normal es que el punto anterior del lazo este cerca: Newton desde
    // ahi y, si no llega a la superficie, la rejilla.
    if let Some(g) = guia {
        if let Some((uv, d)) = newton(g[0], g[1]) {
            if d < tam * 1e-7 {
                return Some(uv);
            }
        }
    }
    let mut mejor: Option<([f64; 2], f64)> = None;
    let n = 16;
    for i in 0..=n {
        for j in 0..=n {
            let u = dom[0] + (dom[1] - dom[0]) * i as f64 / n as f64;
            let v = dom[2] + (dom[3] - dom[2]) * j as f64 / n as f64;
            if let Some(q) = ev(u, v) {
                let d = dist(p, q);
                if mejor.map_or(true, |m| d < m.1) {
                    mejor = Some(([u, v], d));
                }
            }
        }
    }
    let ([u, v], _) = mejor?;
    let (uv, d) = newton(u, v)?;
    // Si la rejilla no lo encontro mejor que la guia, la guia.
    if let Some(g) = guia {
        if let Some((ug, dg)) = newton(g[0], g[1]) {
            if dg < d {
                return Some(ug);
            }
        }
    }
    Some(uv)
}
