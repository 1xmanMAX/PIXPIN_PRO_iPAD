//! Los perfiles (`IfcProfileDef`): de su definicion a poligonos 2D con
//! huecos, en las coordenadas del solido que los barre. Los parametricos
//! (rectangulo, circulo, I, L, U, C, T, Z, trapecio…) se dibujan segun la
//! documentacion de IFC: centrados en su caja (o en el alma), con los
//! redondeos como arcos.

use std::f64::consts::{PI, TAU};

use super::Lector;
use super::mat::{self, M4, V2};
use crate::step::Valor;

/// Una region del perfil: un contorno y sus huecos.
#[derive(Debug, Clone, Default)]
pub(crate) struct Region {
    pub exterior: Vec<V2>,
    pub huecos: Vec<Vec<V2>>,
}

impl Region {
    fn transformar(&mut self, m: &M4) {
        let f = |p: &mut V2| {
            let q = m.punto([p[0], p[1], 0.0]);
            *p = [q[0], q[1]];
        };
        self.exterior.iter_mut().for_each(f);
        self.huecos.iter_mut().flatten().for_each(f);
    }
}

fn v2(a: V2, b: V2) -> V2 {
    [a[0] - b[0], a[1] - b[1]]
}

/// Un poligono con algunas esquinas redondeadas: `(vertice, radio)`.
fn redondear(l: &Lector<'_, '_>, p: &[(V2, f64)]) -> Vec<V2> {
    let n = p.len();
    let mut out = Vec::with_capacity(n * 2);
    for k in 0..n {
        let (q, r) = p[k];
        if r <= 0.0 || !r.is_finite() {
            out.push(q);
            continue;
        }
        let a = p[(k + n - 1) % n].0;
        let b = p[(k + 1) % n].0;
        let (ua, ub) = (v2(a, q), v2(b, q));
        let (la, lb) = (
            (ua[0] * ua[0] + ua[1] * ua[1]).sqrt(),
            (ub[0] * ub[0] + ub[1] * ub[1]).sqrt(),
        );
        if la < 1e-12 || lb < 1e-12 {
            out.push(q);
            continue;
        }
        let (u, v) = ([ua[0] / la, ua[1] / la], [ub[0] / lb, ub[1] / lb]);
        let cos = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0);
        let th = cos.acos();
        if th < 1e-6 || (PI - th) < 1e-6 {
            out.push(q);
            continue;
        }
        let mut d = r / (th / 2.0).tan();
        let mut r = r;
        let tope = la.min(lb) * 0.5;
        if d > tope {
            r *= tope / d;
            d = tope;
        }
        let t1 = [q[0] + u[0] * d, q[1] + u[1] * d];
        let t2 = [q[0] + v[0] * d, q[1] + v[1] * d];
        let bis = [u[0] + v[0], u[1] + v[1]];
        let lbis = (bis[0] * bis[0] + bis[1] * bis[1]).sqrt();
        let h = r / (th / 2.0).sin();
        let c = [q[0] + bis[0] / lbis * h, q[1] + bis[1] / lbis * h];
        let a1 = (t1[1] - c[1]).atan2(t1[0] - c[0]);
        let mut a2 = (t2[1] - c[1]).atan2(t2[0] - c[0]);
        while a2 - a1 > PI {
            a2 -= TAU;
        }
        while a1 - a2 > PI {
            a2 += TAU;
        }
        let s = l.segmentos(a2 - a1).max(2);
        for i in 0..=s {
            let t = a1 + (a2 - a1) * i as f64 / s as f64;
            out.push([c[0] + r * t.cos(), c[1] + r * t.sin()]);
        }
    }
    out
}

fn circulo(l: &Lector<'_, '_>, a: f64, b: f64) -> Vec<V2> {
    let n = l.segmentos(TAU).max(6);
    (0..n)
        .map(|k| {
            let t = k as f64 / n as f64 * TAU;
            [a * t.cos(), b * t.sin()]
        })
        .collect()
}

fn rect(x: f64, y: f64, r: f64) -> Vec<(V2, f64)> {
    let (x, y) = (x / 2.0, y / 2.0);
    vec![([-x, -y], r), ([x, -y], r), ([x, y], r), ([-x, y], r)]
}

impl Lector<'_, '_> {
    /// Las regiones de un perfil.
    pub(crate) fn perfil(&mut self, id: u32, prof: u32) -> Option<Vec<Region>> {
        if prof > 8 {
            return None;
        }
        let (tipo, a) = self.m.atributos(id)?;
        let num = |k: usize| a.get(k).and_then(|v| v.como_finito());
        let pos = |l: &Self| l.ejes_de(a.get(2));
        let mut regiones = match tipo {
            "IFCRECTANGLEPROFILEDEF" => {
                let (x, y) = (num(3)?, num(4)?);
                vec![Region {
                    exterior: rect(x, y, 0.0).into_iter().map(|p| p.0).collect(),
                    huecos: vec![],
                }]
            }
            "IFCROUNDEDRECTANGLEPROFILEDEF" => {
                let (x, y) = (num(3)?, num(4)?);
                vec![Region {
                    exterior: redondear(self, &rect(x, y, num(5).unwrap_or(0.0))),
                    huecos: vec![],
                }]
            }
            "IFCRECTANGLEHOLLOWPROFILEDEF" => {
                let (x, y, t) = (num(3)?, num(4)?, num(5)?);
                let ext = redondear(self, &rect(x, y, num(7).unwrap_or(0.0)));
                let (xi, yi) = (x - 2.0 * t, y - 2.0 * t);
                let huecos = if xi > 0.0 && yi > 0.0 {
                    vec![redondear(self, &rect(xi, yi, num(6).unwrap_or(0.0)))]
                } else {
                    vec![]
                };
                vec![Region {
                    exterior: ext,
                    huecos,
                }]
            }
            "IFCCIRCLEPROFILEDEF" => {
                let r = num(3)?;
                vec![Region {
                    exterior: circulo(self, r, r),
                    huecos: vec![],
                }]
            }
            "IFCCIRCLEHOLLOWPROFILEDEF" => {
                let (r, t) = (num(3)?, num(4)?);
                let huecos = if r - t > 0.0 {
                    vec![circulo(self, r - t, r - t)]
                } else {
                    vec![]
                };
                vec![Region {
                    exterior: circulo(self, r, r),
                    huecos,
                }]
            }
            "IFCELLIPSEPROFILEDEF" => {
                vec![Region {
                    exterior: circulo(self, num(3)?, num(4)?),
                    huecos: vec![],
                }]
            }
            "IFCISHAPEPROFILEDEF" | "IFCASYMMETRICISHAPEPROFILEDEF" => {
                let (b1, h, tw, tf1) = (num(3)?, num(4)?, num(5)?, num(6)?);
                let r1 = num(7).unwrap_or(0.0);
                let asim = tipo == "IFCASYMMETRICISHAPEPROFILEDEF";
                let b2 = if asim { num(8).unwrap_or(b1) } else { b1 };
                let tf2 = if asim { num(9).unwrap_or(tf1) } else { tf1 };
                let r2 = if asim { num(10).unwrap_or(r1) } else { r1 };
                let (y0, y1) = (-h / 2.0, h / 2.0);
                let (w, b1, b2) = (tw / 2.0, b1 / 2.0, b2 / 2.0);
                let p = vec![
                    ([-b1, y0], 0.0),
                    ([b1, y0], 0.0),
                    ([b1, y0 + tf1], 0.0),
                    ([w, y0 + tf1], r1),
                    ([w, y1 - tf2], r2),
                    ([b2, y1 - tf2], 0.0),
                    ([b2, y1], 0.0),
                    ([-b2, y1], 0.0),
                    ([-b2, y1 - tf2], 0.0),
                    ([-w, y1 - tf2], r2),
                    ([-w, y0 + tf1], r1),
                    ([-b1, y0 + tf1], 0.0),
                ];
                vec![Region {
                    exterior: redondear(self, &p),
                    huecos: vec![],
                }]
            }
            "IFCLSHAPEPROFILEDEF" => {
                let d = num(3)?;
                let w = num(4).unwrap_or(d);
                let t = num(5)?;
                let r = num(6).unwrap_or(0.0);
                let (x0, y0, x1, y1) = (-w / 2.0, -d / 2.0, w / 2.0, d / 2.0);
                let p = vec![
                    ([x0, y0], 0.0),
                    ([x1, y0], 0.0),
                    ([x1, y0 + t], 0.0),
                    ([x0 + t, y0 + t], r),
                    ([x0 + t, y1], 0.0),
                    ([x0, y1], 0.0),
                ];
                vec![Region {
                    exterior: redondear(self, &p),
                    huecos: vec![],
                }]
            }
            "IFCUSHAPEPROFILEDEF" => {
                let (d, b, tw, tf) = (num(3)?, num(4)?, num(5)?, num(6)?);
                let r = num(7).unwrap_or(0.0);
                let (x0, y0, x1, y1) = (-b / 2.0, -d / 2.0, b / 2.0, d / 2.0);
                let p = vec![
                    ([x0, y0], 0.0),
                    ([x1, y0], 0.0),
                    ([x1, y0 + tf], 0.0),
                    ([x0 + tw, y0 + tf], r),
                    ([x0 + tw, y1 - tf], r),
                    ([x1, y1 - tf], 0.0),
                    ([x1, y1], 0.0),
                    ([x0, y1], 0.0),
                ];
                vec![Region {
                    exterior: redondear(self, &p),
                    huecos: vec![],
                }]
            }
            "IFCCSHAPEPROFILEDEF" => {
                let (d, b, t) = (num(3)?, num(4)?, num(5)?);
                let g = num(6).unwrap_or(0.0).min(d / 2.0);
                let r = num(7).unwrap_or(0.0);
                let (x0, y0, x1, y1) = (-b / 2.0, -d / 2.0, b / 2.0, d / 2.0);
                let mut p = vec![([x0, y0], 0.0), ([x1, y0], 0.0)];
                if g > t {
                    p.extend([([x1, y0 + g], 0.0), ([x1 - t, y0 + g], 0.0)]);
                    p.push(([x1 - t, y0 + t], r));
                } else {
                    p.push(([x1, y0 + t], 0.0));
                }
                p.extend([([x0 + t, y0 + t], r), ([x0 + t, y1 - t], r)]);
                if g > t {
                    p.push(([x1 - t, y1 - t], r));
                    p.extend([([x1 - t, y1 - g], 0.0), ([x1, y1 - g], 0.0)]);
                } else {
                    p.push(([x1, y1 - t], 0.0));
                }
                p.extend([([x1, y1], 0.0), ([x0, y1], 0.0)]);
                vec![Region {
                    exterior: redondear(self, &p),
                    huecos: vec![],
                }]
            }
            "IFCTSHAPEPROFILEDEF" => {
                let (d, b, tw, tf) = (num(3)?, num(4)?, num(5)?, num(6)?);
                let r = num(7).unwrap_or(0.0);
                let (y0, y1, w, b) = (-d / 2.0, d / 2.0, tw / 2.0, b / 2.0);
                let p = vec![
                    ([-w, y0], 0.0),
                    ([w, y0], 0.0),
                    ([w, y1 - tf], r),
                    ([b, y1 - tf], 0.0),
                    ([b, y1], 0.0),
                    ([-b, y1], 0.0),
                    ([-b, y1 - tf], 0.0),
                    ([-w, y1 - tf], r),
                ];
                vec![Region {
                    exterior: redondear(self, &p),
                    huecos: vec![],
                }]
            }
            "IFCZSHAPEPROFILEDEF" => {
                let (d, b, tw, tf) = (num(3)?, num(4)?, num(5)?, num(6)?);
                let r = num(7).unwrap_or(0.0);
                let (y0, y1, w) = (-d / 2.0, d / 2.0, tw / 2.0);
                let p = vec![
                    ([-b + w, y0], 0.0),
                    ([w, y0], 0.0),
                    ([w, y1 - tf], r),
                    ([b - w, y1 - tf], 0.0),
                    ([b - w, y1], 0.0),
                    ([-w, y1], 0.0),
                    ([-w, y0 + tf], r),
                    ([-b + w, y0 + tf], 0.0),
                ];
                vec![Region {
                    exterior: redondear(self, &p),
                    huecos: vec![],
                }]
            }
            "IFCTRAPEZIUMPROFILEDEF" => {
                let (bx, tx, y, off) = (num(3)?, num(4)?, num(5)?, num(6).unwrap_or(0.0));
                let (x0, y0, y1) = (-bx / 2.0, -y / 2.0, y / 2.0);
                vec![Region {
                    exterior: vec![
                        [x0, y0],
                        [bx / 2.0, y0],
                        [x0 + off + tx, y1],
                        [x0 + off, y1],
                    ],
                    huecos: vec![],
                }]
            }
            "IFCARBITRARYCLOSEDPROFILEDEF" | "IFCARBITRARYPROFILEDEFWITHVOIDS" => {
                let ext = self.curva(a.get(2)?.como_ref()?, 0)?;
                let huecos = if tipo == "IFCARBITRARYPROFILEDEFWITHVOIDS" {
                    a.get(3)
                        .map(|l| l.como_lista())
                        .unwrap_or(&[])
                        .iter()
                        .filter_map(Valor::como_ref)
                        .filter_map(|c| self.curva(c, 0))
                        .map(|c| c.iter().map(|p| [p[0], p[1]]).collect())
                        .collect()
                } else {
                    vec![]
                };
                vec![Region {
                    exterior: ext.iter().map(|p| [p[0], p[1]]).collect(),
                    huecos,
                }]
            }
            "IFCDERIVEDPROFILEDEF" | "IFCMIRROREDPROFILEDEF" => {
                let mut r = self.perfil(a.get(2)?.como_ref()?, prof + 1)?;
                let m = if tipo == "IFCMIRROREDPROFILEDEF" {
                    // Espejo sobre el eje Y de su posicion (el operador es derivado).
                    M4::de_ejes([-1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3])
                } else {
                    a.get(3)
                        .and_then(Valor::como_ref)
                        .and_then(|o| self.operador(o))
                        .unwrap_or(M4::IDENTIDAD)
                };
                for x in &mut r {
                    x.transformar(&m);
                }
                return Some(r);
            }
            "IFCCOMPOSITEPROFILEDEF" => {
                let mut out = Vec::new();
                for p in a.get(2)?.como_lista().iter().filter_map(Valor::como_ref) {
                    if let Some(r) = self.perfil(p, prof + 1) {
                        out.extend(r);
                    }
                }
                return Some(out);
            }
            "IFCCENTERLINEPROFILEDEF" => {
                let c = self.curva(a.get(2)?.como_ref()?, 0)?;
                let t = num(3)?;
                let c: Vec<V2> = c.iter().map(|p| [p[0], p[1]]).collect();
                return Some(engrosar(&c, t).into_iter().collect());
            }
            _ => {
                self.notas.sin_soporte(tipo);
                return None;
            }
        };
        // La posicion de los perfiles parametricos (atributo 2).
        if !tipo.starts_with("IFCARBITRARY") {
            let m = pos(self);
            for r in &mut regiones {
                r.transformar(&m);
            }
        }
        Some(regiones)
    }

    /// `IfcCartesianTransformationOperator2D` (y el no uniforme) como matriz.
    pub(crate) fn operador(&self, id: u32) -> Option<M4> {
        let (tipo, a) = self.m.atributos(id)?;
        let d = |k: usize| {
            a.get(k)
                .and_then(Valor::como_ref)
                .and_then(|r| self.direccion(r))
        };
        let o = a
            .get(2)
            .and_then(Valor::como_ref)
            .and_then(|r| self.punto(r))
            .unwrap_or([0.0; 3]);
        let s = a.get(3).and_then(|v| v.como_finito()).unwrap_or(1.0);
        match tipo {
            "IFCCARTESIANTRANSFORMATIONOPERATOR2D"
            | "IFCCARTESIANTRANSFORMATIONOPERATOR2DNONUNIFORM" => {
                let s2 = if tipo.ends_with("NONUNIFORM") {
                    a.get(4).and_then(|v| v.como_finito()).unwrap_or(s)
                } else {
                    s
                };
                let x = d(0).and_then(mat::unitario).unwrap_or([1.0, 0.0, 0.0]);
                let x = mat::unitario([x[0], x[1], 0.0]).unwrap_or([1.0, 0.0, 0.0]);
                let perp = [-x[1], x[0], 0.0];
                let y = match d(1).and_then(mat::unitario) {
                    Some(y) if mat::punto(y, perp) < 0.0 => mat::por(perp, -1.0),
                    _ => perp,
                };
                Some(M4::de_ejes(
                    mat::por(x, s),
                    mat::por(y, s2),
                    [0.0, 0.0, 1.0],
                    o,
                ))
            }
            "IFCCARTESIANTRANSFORMATIONOPERATOR3D"
            | "IFCCARTESIANTRANSFORMATIONOPERATOR3DNONUNIFORM" => {
                let (s2, s3) = if tipo.ends_with("NONUNIFORM") {
                    (
                        a.get(5).and_then(|v| v.como_finito()).unwrap_or(s),
                        a.get(6).and_then(|v| v.como_finito()).unwrap_or(s),
                    )
                } else {
                    (s, s)
                };
                // IfcBaseAxis: Z = Axis3; X de Axis1 proyectada; Y = Z x X
                // (si Axis2 apunta al reves, se respeta: espejo).
                let z = d(4).and_then(mat::unitario).unwrap_or([0.0, 0.0, 1.0]);
                let (x, yb, z) = mat::base(Some(z), d(0));
                let y = match d(1).and_then(mat::unitario) {
                    Some(y) if mat::punto(y, yb) < 0.0 => mat::por(yb, -1.0),
                    _ => yb,
                };
                Some(M4::de_ejes(
                    mat::por(x, s),
                    mat::por(y, s2),
                    mat::por(z, s3),
                    o,
                ))
            }
            _ => None,
        }
    }
}

/// Una polilinea con grosor: el contorno a `t/2` de cada lado.
fn engrosar(c: &[V2], t: f64) -> Option<Region> {
    if c.len() < 2 || !(t > 0.0) {
        return None;
    }
    let h = t / 2.0;
    let normal = |a: V2, b: V2| -> V2 {
        let d = v2(b, a);
        let l = (d[0] * d[0] + d[1] * d[1]).sqrt().max(1e-12);
        [-d[1] / l, d[0] / l]
    };
    let mut izq = Vec::new();
    let mut der = Vec::new();
    for k in 0..c.len() {
        let n = match (k.checked_sub(1).map(|j| c[j]), c.get(k + 1)) {
            (Some(p), Some(&q)) => {
                let (n1, n2) = (normal(p, c[k]), normal(c[k], q));
                let s = [n1[0] + n2[0], n1[1] + n2[1]];
                let l = (s[0] * s[0] + s[1] * s[1]).sqrt();
                if l < 1e-9 {
                    n1
                } else {
                    let s = [s[0] / l, s[1] / l];
                    let cos = (s[0] * n1[0] + s[1] * n1[1]).max(0.2);
                    [s[0] / cos, s[1] / cos]
                }
            }
            (None, Some(&q)) => normal(c[k], q),
            (Some(p), None) => normal(p, c[k]),
            (None, None) => return None,
        };
        izq.push([c[k][0] + n[0] * h, c[k][1] + n[1] * h]);
        der.push([c[k][0] - n[0] * h, c[k][1] - n[1] * h]);
    }
    der.reverse();
    izq.extend(der);
    Some(Region {
        exterior: izq,
        huecos: vec![],
    })
}
