//! Las superficies de las caras del B-rep, evaluadas en (u, v).
//!
//! Los puntos de las aristas vienen en el espacio (u, v) de cada cara; la
//! superficie los lleva a 3D. Medido sobre las muestras (las cajas de los
//! elementos y de los `GElement` contienen lo que sale; ver
//! `docs/formato-rvt.md`, «Geometria»):
//!
//! - `Plane`: `m_origin + u·m_xVec + v·m_yVec`.
//! - `CylSurf`: `m_center + r·(cos u·m_xVec + sin u·m_yVec) + v·m_zVec`.
//! - `ConeSurf`: `m_center + v·(sen(a)·(cos u·m_xVec + sin u·m_yVec) +
//!   cos(a)·m_zVec)` con `a = m_halfAngle`: `m_center` es el vertice y `v` la
//!   distancia a el por la generatriz (medido con la banera de la muestra de
//!   Autodesk: el borde del cono cae justo sobre el arco de su cara vecina).
//! - `RuledSurf`: `(1-v)·C1(u) + v·C2(u)`, con sus dos perfiles (`GLine`,
//!   `GArc`, `GEllipse`, `GHermiteSpline`) o los puntos `m_Point1`/`m_Point2` si el perfil es nulo. `u` va
//!   de 0 a 1 sobre el tramo de cada perfil (`m_endParams` de `GCurve`).
//! - `OffsetSurf`: la base y `m_distance` por la normal.
//! - `SurfRev`: `m_center + R(u)·C(v)`, con el perfil `C` (`m_pProfileCurve`,
//!   una recta o un arco) dado en el marco (`m_xVec`, `m_yVec`, `m_zVec`) de
//!   la superficie y `R(u)` el giro alrededor de su eje z.
//! - `HermiteSurf` y lo demas: no se evaluan (la cara usa solo sus aristas
//!   si la otra cara de cada una se puede evaluar).

use crate::grafo::Acceso;
use crate::grafo::objeto::Valor;

pub type V3 = [f64; 3];

pub fn sumar(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn restar(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn escalar(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
pub fn cruz(a: V3, b: V3) -> V3 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
pub fn punto(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn normalizar(a: V3) -> V3 {
    let n = punto(a, a).sqrt();
    if n > 1e-300 { escalar(a, 1.0 / n) } else { a }
}

/// Una curva de perfil, con su tramo (`m_endParams` de `GCurve`): una recta
/// va de `origen + t0·dir` a `origen + t1·dir`; un arco, del angulo `t0` al
/// `t1`.
#[derive(Debug, Clone, PartialEq)]
pub enum Curva {
    Linea {
        origen: V3,
        dir: V3,
        t0: f64,
        t1: f64,
    },
    Arco {
        centro: V3,
        x: V3,
        y: V3,
        radio: f64,
        t0: f64,
        t1: f64,
    },
    /// Un arco de elipse (`GEllipse`): `centro + rx·cos t·x + ry·sen t·y`.
    /// Es el borde de una losa en pendiente de planta curva (la rampa de un
    /// garaje): donde el plano inclinado corta al cilindro.
    Elipse {
        centro: V3,
        x: V3,
        y: V3,
        rx: f64,
        ry: f64,
        t0: f64,
        t1: f64,
    },
    /// Una spline de Hermite (`GHermiteSpline`): por sus nudos, cada uno con
    /// su parametro, su punto y su tangente (la derivada respecto del
    /// parametro); entre dos nudos, la cubica de Hermite. Es el borde de una
    /// rampa de planta curva que sube (una helice, guardada asi).
    Hermite {
        nudos: std::sync::Arc<[Nudo]>,
        t0: f64,
        t1: f64,
    },
}

/// Un nudo de una spline de Hermite (`SplineNode`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Nudo {
    pub t: f64,
    pub p: V3,
    pub tangente: V3,
}

/// Cuantos nudos se admiten en una spline.
const MAX_NUDOS: usize = 100_000;

impl Curva {
    /// El punto en el parametro `t` de la curva (una distancia o un angulo).
    pub fn eval(&self, t: f64) -> V3 {
        if let Curva::Hermite { nudos, .. } = self {
            return hermite(nudos, t);
        }
        match *self {
            Curva::Linea { origen, dir, .. } => sumar(origen, escalar(dir, t)),
            Curva::Arco {
                centro,
                x,
                y,
                radio,
                ..
            } => sumar(
                centro,
                sumar(escalar(x, radio * t.cos()), escalar(y, radio * t.sin())),
            ),
            Curva::Elipse {
                centro,
                x,
                y,
                rx,
                ry,
                ..
            } => sumar(
                centro,
                sumar(escalar(x, rx * t.cos()), escalar(y, ry * t.sin())),
            ),
            Curva::Hermite { .. } => [0.0; 3],
        }
    }

    /// El punto en la fraccion `s` (0 a 1) de su tramo: asi recorre sus
    /// perfiles una superficie reglada.
    pub fn en_tramo(&self, s: f64) -> V3 {
        let (t0, t1) = match *self {
            Curva::Linea { t0, t1, .. }
            | Curva::Arco { t0, t1, .. }
            | Curva::Elipse { t0, t1, .. }
            | Curva::Hermite { t0, t1, .. } => (t0, t1),
        };
        self.eval(t0 + (t1 - t0) * s)
    }

    /// El angulo que barre, si es un arco (de circulo o de elipse).
    fn barrido(&self) -> f64 {
        match *self {
            Curva::Arco { t0, t1, .. } | Curva::Elipse { t0, t1, .. } => (t1 - t0).abs(),
            Curva::Linea { .. } => 0.0,
            Curva::Hermite { ref nudos, t0, t1 } => giro_de_la_spline(nudos, t0, t1),
        }
    }
}

/// El punto de una spline de Hermite en el parametro `t` (fuera de sus
/// nudos, el del extremo).
fn hermite(nudos: &[Nudo], t: f64) -> V3 {
    let (Some(pri), Some(ult)) = (nudos.first(), nudos.last()) else {
        return [0.0; 3];
    };
    if t.partial_cmp(&pri.t) != Some(std::cmp::Ordering::Greater) {
        return pri.p;
    }
    if t >= ult.t {
        return ult.p;
    }
    // El tramo: el ultimo nudo con parametro <= t.
    let k = nudos
        .partition_point(|n| n.t <= t)
        .clamp(1, nudos.len() - 1);
    let (a, b) = (nudos[k - 1], nudos[k]);
    let h = b.t - a.t;
    if h.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return a.p;
    }
    let s = (t - a.t) / h;
    let (s2, s3) = (s * s, s * s * s);
    let (h00, h10, h01, h11) = (
        2.0 * s3 - 3.0 * s2 + 1.0,
        s3 - 2.0 * s2 + s,
        -2.0 * s3 + 3.0 * s2,
        s3 - s2,
    );
    sumar(
        sumar(escalar(a.p, h00), escalar(a.tangente, h10 * h)),
        sumar(escalar(b.p, h01), escalar(b.tangente, h11 * h)),
    )
}

/// Cuanto gira una spline entre `t0` y `t1`: la suma de los angulos entre
/// las tangentes de sus nudos (para partirla como a un arco).
fn giro_de_la_spline(nudos: &[Nudo], t0: f64, t1: f64) -> f64 {
    let (a, b) = (t0.min(t1), t0.max(t1));
    let mut giro = 0.0;
    for w in nudos.windows(2) {
        if w[1].t < a || w[0].t > b {
            continue;
        }
        let (u, v) = (normalizar(w[0].tangente), normalizar(w[1].tangente));
        giro += punto(u, v).clamp(-1.0, 1.0).acos();
    }
    if giro.is_finite() { giro } else { 0.0 }
}

/// Una superficie evaluable.
#[derive(Debug, Clone, PartialEq)]
pub enum Superficie {
    Plano {
        o: V3,
        x: V3,
        y: V3,
    },
    Cilindro {
        c: V3,
        x: V3,
        y: V3,
        z: V3,
        r: f64,
    },
    Cono {
        c: V3,
        x: V3,
        y: V3,
        z: V3,
        /// Seno y coseno del medio angulo.
        sen: f64,
        cos: f64,
    },
    Reglada {
        c1: Option<Curva>,
        c2: Option<Curva>,
        p1: V3,
        p2: V3,
    },
    Desplazada {
        base: Box<Superficie>,
        d: f64,
    },
    /// De revolucion (`SurfRev`): el perfil, dado en el marco (x, y, z) de
    /// la superficie, girado `u` alrededor de su eje z; `v` es el parametro
    /// del perfil. Medido: sus costuras con planos y cilindros casan.
    Revolucion {
        c: V3,
        x: V3,
        y: V3,
        z: V3,
        perfil: Curva,
    },
}

impl Superficie {
    pub fn eval(&self, u: f64, v: f64) -> V3 {
        match self {
            Superficie::Plano { o, x, y } => sumar(*o, sumar(escalar(*x, u), escalar(*y, v))),
            Superficie::Cilindro { c, x, y, z, r } => sumar(
                *c,
                sumar(
                    sumar(escalar(*x, r * u.cos()), escalar(*y, r * u.sin())),
                    escalar(*z, v),
                ),
            ),
            Superficie::Cono {
                c,
                x,
                y,
                z,
                sen,
                cos,
            } => {
                let radial = sumar(escalar(*x, u.cos()), escalar(*y, u.sin()));
                sumar(
                    *c,
                    escalar(sumar(escalar(radial, *sen), escalar(*z, *cos)), v),
                )
            }
            Superficie::Reglada { c1, c2, p1, p2 } => {
                let a = c1.as_ref().map_or(*p1, |c| c.en_tramo(u));
                let b = c2.as_ref().map_or(*p2, |c| c.en_tramo(u));
                sumar(escalar(a, 1.0 - v), escalar(b, v))
            }
            Superficie::Desplazada { base, d } => {
                let p = base.eval(u, v);
                let n = base.normal(u, v);
                sumar(p, escalar(n, *d))
            }
            Superficie::Revolucion { c, x, y, z, perfil } => {
                // El perfil va en el marco de la superficie: (radio, 0,
                // altura) y `u` lo gira alrededor de z.
                let q = perfil.eval(v);
                let (s, k) = u.sin_cos();
                sumar(
                    *c,
                    sumar(
                        sumar(
                            escalar(*x, q[0] * k - q[1] * s),
                            escalar(*y, q[0] * s + q[1] * k),
                        ),
                        escalar(*z, q[2]),
                    ),
                )
            }
        }
    }

    /// La normal (por diferencias si hace falta), sin orientar.
    pub fn normal(&self, u: f64, v: f64) -> V3 {
        match self {
            Superficie::Plano { x, y, .. } => normalizar(cruz(*x, *y)),
            _ => {
                let h = 1e-5;
                let du = restar(self.eval(u + h, v), self.eval(u - h, v));
                let dv = restar(self.eval(u, v + h), self.eval(u, v - h));
                normalizar(cruz(du, dv))
            }
        }
    }

    /// El periodo en `u`, si la superficie da la vuelta (un angulo).
    pub fn periodo_u(&self) -> Option<f64> {
        match self {
            Superficie::Plano { .. } => None,
            Superficie::Cilindro { .. } | Superficie::Cono { .. } => Some(std::f64::consts::TAU),
            // El `u` de una reglada va de 0 a 1 sobre el tramo de sus perfiles.
            Superficie::Reglada { .. } => None,
            Superficie::Desplazada { base, .. } => base.periodo_u(),
            Superficie::Revolucion { .. } => Some(std::f64::consts::TAU),
        }
    }

    /// Cuantos radianes de giro hay por unidad de `u` (para partir los
    /// tramos curvos): 1 en un cilindro o un cono; en una reglada, el angulo
    /// que barren sus arcos (su `u` va de 0 a 1); 0 si no es curva en `u`.
    pub fn giro_por_u(&self) -> f64 {
        match self {
            Superficie::Plano { .. } => 0.0,
            Superficie::Cilindro { .. } | Superficie::Cono { .. } => 1.0,
            Superficie::Reglada { c1, c2, .. } => c1
                .as_ref()
                .map_or(0.0, |c| c.barrido())
                .max(c2.as_ref().map_or(0.0, |c| c.barrido())),
            Superficie::Desplazada { base, .. } => base.giro_por_u(),
            Superficie::Revolucion { .. } => 1.0,
        }
    }

    /// Para las de doble curvatura (una de revolucion con un arco por
    /// perfil, cuyo `v` es el angulo del arco): el radio de ese arco. `None`
    /// en las demas, que son rectas en `v`.
    pub fn radio_en_v(&self) -> Option<f64> {
        match self {
            Superficie::Revolucion {
                perfil: Curva::Arco { radio, .. },
                ..
            } => Some(radio.abs()),
            Superficie::Revolucion {
                perfil: Curva::Elipse { rx, ry, .. },
                ..
            } => Some(rx.abs().max(ry.abs())),
            Superficie::Desplazada { base, .. } => base.radio_en_v(),
            _ => None,
        }
    }

    /// Si es curva en `u` (hay que densificar las aristas en u).
    pub fn curva_en_u(&self) -> bool {
        match self {
            Superficie::Plano { .. } => false,
            Superficie::Reglada { c1, c2, .. } => {
                let curva = |c: &Option<Curva>| {
                    matches!(
                        c,
                        Some(Curva::Arco { .. } | Curva::Elipse { .. } | Curva::Hermite { .. })
                    )
                };
                curva(c1) || curva(c2)
            }
            Superficie::Desplazada { base, .. } => base.curva_en_u(),
            _ => true,
        }
    }
}

fn v3(a: &Acceso<'_>, o: u32, n: &str) -> Option<V3> {
    let v = a.reales(o, n);
    (v.len() == 3 && v.iter().all(|x| x.is_finite())).then(|| [v[0], v[1], v[2]])
}

/// Una curva `GLine` o `GArc`.
pub fn curva(a: &Acceso<'_>, o: u32) -> Option<Curva> {
    let tramo = a.reales(o, "m_endParams");
    let (t0, t1) = match tramo.as_slice() {
        [t0, t1] if t0.is_finite() && t1.is_finite() => (*t0, *t1),
        _ => (0.0, 1.0),
    };
    match a.clase(o)? {
        "GLine" => Some(Curva::Linea {
            origen: v3(a, o, "m_origin")?,
            dir: v3(a, o, "m_dirVec")?,
            t0,
            t1,
        }),
        "GArc" => Some(Curva::Arco {
            centro: v3(a, o, "m_center")?,
            x: v3(a, o, "m_xVec")?,
            y: v3(a, o, "m_yVec")?,
            radio: a.real(o, "m_radius")?,
            t0,
            t1,
        }),
        "GEllipse" => Some(Curva::Elipse {
            centro: v3(a, o, "m_center")?,
            x: v3(a, o, "m_xVec")?,
            y: v3(a, o, "m_yVec")?,
            rx: a.real(o, "m_xLen").filter(|r| r.is_finite())?,
            ry: a.real(o, "m_yLen").filter(|r| r.is_finite())?,
            t0,
            t1,
        }),
        "GHermiteSpline" => {
            let lista = a.lista(o, "m_NodeArray");
            if lista.len() < 2 || lista.len() > MAX_NUDOS {
                return None;
            }
            let mut nudos = Vec::with_capacity(lista.len());
            for n in lista {
                let Valor::Objeto(n) = n else { return None };
                let t = a.real(*n, "m_iParametr").filter(|t| t.is_finite())?;
                // Los parametros, crecientes (si no, no se sabe leer).
                if nudos.last().is_some_and(|u: &Nudo| t <= u.t) {
                    return None;
                }
                nudos.push(Nudo {
                    t,
                    p: v3(a, *n, "m_iPoint")?,
                    tangente: v3(a, *n, "m_iTangent")?,
                });
            }
            Some(Curva::Hermite {
                nudos: nudos.into(),
                t0,
                t1,
            })
        }
        _ => None,
    }
}

/// La superficie del objeto `o` (un `Plane`, `CylSurf`…), si se sabe evaluar.
pub fn de_objeto(a: &Acceso<'_>, o: u32, prof: usize) -> Option<Superficie> {
    if prof > 8 {
        return None;
    }
    Some(match a.clase(o)? {
        "Plane" => Superficie::Plano {
            o: v3(a, o, "m_origin")?,
            x: v3(a, o, "m_xVec")?,
            y: v3(a, o, "m_yVec")?,
        },
        "CylSurf" => Superficie::Cilindro {
            c: v3(a, o, "m_center")?,
            x: v3(a, o, "m_xVec")?,
            y: v3(a, o, "m_yVec")?,
            z: v3(a, o, "m_zVec")?,
            r: a.real(o, "m_radius").filter(|r| r.is_finite())?,
        },
        "ConeSurf" => {
            let medio = a.real(o, "m_halfAngle").filter(|t| t.is_finite())?;
            Superficie::Cono {
                c: v3(a, o, "m_center")?,
                x: v3(a, o, "m_xVec")?,
                y: v3(a, o, "m_yVec")?,
                z: v3(a, o, "m_zVec")?,
                sen: medio.sin(),
                cos: medio.cos(),
            }
        }
        "RuledSurf" => {
            // Un perfil que esta pero no se sabe evaluar (una spline, una
            // elipse): la superficie no se conoce. Sin perfil, es su punto.
            let perfil = |n: &str| -> Option<Option<Curva>> {
                match a.sub(o, n) {
                    Some(x) => curva(a, x).map(Some),
                    None => Some(None),
                }
            };
            let (c1, c2) = (perfil("m_pProfileCurve1")?, perfil("m_pProfileCurve2")?);
            if c1.is_none() && c2.is_none() {
                return None;
            }
            Superficie::Reglada {
                c1,
                c2,
                p1: v3(a, o, "m_Point1").unwrap_or([0.0; 3]),
                p2: v3(a, o, "m_Point2").unwrap_or([0.0; 3]),
            }
        }
        "SurfRev" => Superficie::Revolucion {
            c: v3(a, o, "m_center")?,
            x: v3(a, o, "m_xVec")?,
            y: v3(a, o, "m_yVec")?,
            z: v3(a, o, "m_zVec")?,
            perfil: curva(a, a.sub(o, "m_pProfileCurve")?)?,
        },
        "OffsetSurf" => Superficie::Desplazada {
            base: Box::new(de_objeto(a, a.sub(o, "m_pBasisSurface")?, prof + 1)?),
            d: a.real(o, "m_distance").filter(|d| d.is_finite())?,
        },
        _ => return None,
    })
}

/// Si la superficie va con la normal al reves (`m_orientFlag` falso).
pub fn invertida(a: &Acceso<'_>, o: u32) -> bool {
    matches!(a.campo(o, "m_orientFlag"), Some(Valor::Bool(false)))
}
