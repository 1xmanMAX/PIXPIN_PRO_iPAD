//! `IfcAdvancedBrep`: caras con su superficie (`IfcAdvancedFace`) limitadas
//! por lazos de aristas con su curva (`IfcEdgeLoop` de `IfcOrientedEdge` →
//! `IfcEdgeCurve`).
//!
//! - Superficie plana (`IfcPlane`): la cara exacta.
//! - Cilindrica (`IfcCylindricalSurface`): se desenrolla (angulo · radio,
//!   altura), se triangula en ese plano, se subdividen los triangulos anchos
//!   y se vuelve a enrollar. Una cara que da la vuelta entera es una banda.
//! - B-spline (`IfcBSplineSurfaceWithKnots` y la racional): la superficie
//!   entera en una rejilla, sin recortar (lo normal es que la cara sea el
//!   parche completo).
//! - Otras (de revolucion, de extrusion…): el contorno como una cara plana,
//!   aproximada, y un aviso.

use std::f64::consts::TAU;

use super::Lector;
use super::curvas::{de_boor, nudos_expandidos};
use super::malla::Constructor;
use super::mat::{self, M4, V2, V3};
use super::triangular;
use crate::step::Valor;

impl Lector<'_, '_> {
    /// Las caras de un caparazon de caras avanzadas.
    pub(crate) fn brep_avanzado(&mut self, caparazon: u32, c: &mut Constructor) -> Option<()> {
        let caras = self.m.entidad(caparazon)?.atributo(0)?;
        let tope = self.op.max_triangulos_elemento;
        for cara in caras.como_lista().iter().filter_map(Valor::como_ref) {
            if c.triangulos() > tope {
                self.notas.aviso("b-rep cortado por el tope de triangulos");
                break;
            }
            self.cara_avanzada(cara, c);
        }
        Some(())
    }

    fn vertice(&self, v: u32) -> Option<V3> {
        let (t, a) = self.m.atributos(v)?;
        if t != "IFCVERTEXPOINT" {
            return None;
        }
        self.punto(a.first()?.como_ref()?)
    }

    /// Los puntos de una arista orientada, en el sentido del lazo.
    fn arista(&mut self, id: u32, prof: u32) -> Option<Vec<V3>> {
        if prof > 4 {
            return None;
        }
        let (tipo, a) = self.m.atributos(id)?;
        match tipo {
            "IFCORIENTEDEDGE" => {
                let mut p = self.arista(a.get(2)?.como_ref()?, prof + 1)?;
                if a.get(3).and_then(Valor::como_logico) == Some(false) {
                    p.reverse();
                }
                Some(p)
            }
            "IFCEDGECURVE" => {
                let p0 = self.vertice(a.first()?.como_ref()?)?;
                let p1 = self.vertice(a.get(1)?.como_ref()?)?;
                let geo = a.get(2).and_then(Valor::como_ref);
                let mismo = a.get(3).and_then(Valor::como_logico).unwrap_or(true);
                Some(
                    self.tramo(geo, p0, p1, mismo)
                        .unwrap_or_else(|| vec![p0, p1]),
                )
            }
            "IFCEDGE" => {
                let p0 = self.vertice(a.first()?.como_ref()?)?;
                let p1 = self.vertice(a.get(1)?.como_ref()?)?;
                Some(vec![p0, p1])
            }
            _ => None,
        }
    }

    /// El tramo de la curva `geo` de `p0` a `p1`.
    fn tramo(&mut self, geo: Option<u32>, p0: V3, p1: V3, mismo: bool) -> Option<Vec<V3>> {
        let geo = geo?;
        let (tipo, a) = self.m.atributos(geo)?;
        match tipo {
            "IFCLINE" => None,
            "IFCCIRCLE" | "IFCELLIPSE" => {
                let m = self.ejes_de(a.first());
                let ra = a.get(1)?.como_finito()?;
                let rb = if tipo == "IFCELLIPSE" {
                    a.get(2)?.como_finito()?
                } else {
                    ra
                };
                let inv = m.inversa()?;
                let ang = |p: V3| {
                    let q = inv.punto(p);
                    (q[1] / rb).atan2(q[0] / ra)
                };
                let a0 = ang(p0);
                let barrido = super::curvas::barrido_de(a0, ang(p1), mismo, 1e-12);
                let n = self.segmentos(barrido);
                let mut v: Vec<V3> = (0..=n)
                    .map(|k| {
                        let t = a0 + barrido * k as f64 / n as f64;
                        m.punto([ra * t.cos(), rb * t.sin(), 0.0])
                    })
                    .collect();
                if let Some(f) = v.first_mut() {
                    *f = p0;
                }
                if let Some(l) = v.last_mut() {
                    *l = p1;
                }
                Some(v)
            }
            _ => {
                let mut v = self.curva(geo, 0)?;
                if !mismo {
                    v.reverse();
                }
                let d = |a: V3, b: V3| mat::largo(mat::resta(a, b));
                if let (Some(&f), Some(&l)) = (v.first(), v.last())
                    && d(l, p0) + d(f, p1) < d(f, p0) + d(l, p1)
                {
                    v.reverse();
                }
                if v.len() < 2 {
                    return None;
                }
                v[0] = p0;
                let n = v.len();
                v[n - 1] = p1;
                Some(v)
            }
        }
    }

    fn lazo(&mut self, id: u32) -> Option<Vec<V3>> {
        let (tipo, a) = self.m.atributos(id)?;
        match tipo {
            "IFCEDGELOOP" => {
                let mut out: Vec<V3> = Vec::new();
                for e in a.first()?.como_lista().iter().filter_map(Valor::como_ref) {
                    if let Some(p) = self.arista(e, 0) {
                        super::curvas::unir(&mut out, p);
                    }
                }
                // Sin repetir el cierre.
                if out.len() > 1
                    && mat::largo(mat::resta(out[0], out[out.len() - 1]))
                        < 1e-9 * (1.0 + mat::largo(out[0]))
                {
                    out.pop();
                }
                Some(out)
            }
            "IFCPOLYLOOP" => Some(
                a.first()?
                    .como_lista()
                    .iter()
                    .filter_map(|v| self.punto(v.como_ref()?))
                    .collect(),
            ),
            _ => None,
        }
    }

    fn cara_avanzada(&mut self, id: u32, c: &mut Constructor) -> Option<()> {
        let (_, a) = self.m.atributos(id)?;
        let mut exterior: Option<Vec<V3>> = None;
        let mut huecos = Vec::new();
        for b in a.first()?.como_lista().iter().filter_map(Valor::como_ref) {
            let Some((tb, ba)) = self.m.atributos(b) else {
                continue;
            };
            let Some(mut p) = ba
                .first()
                .and_then(Valor::como_ref)
                .and_then(|l| self.lazo(l))
            else {
                continue;
            };
            if ba.get(1).and_then(Valor::como_logico) == Some(false) {
                p.reverse();
            }
            if tb == "IFCFACEOUTERBOUND" && exterior.is_none() {
                exterior = Some(p);
            } else {
                huecos.push(p);
            }
        }
        let exterior = match exterior {
            Some(e) => e,
            None if !huecos.is_empty() => huecos.remove(0),
            None => return None,
        };
        let mismo = a.get(2).and_then(Valor::como_logico).unwrap_or(true);
        let sup = a.get(1).and_then(Valor::como_ref)?;
        let (ts, sa) = self.m.atributos(sup)?;
        let mut cara = Constructor::default();
        match ts {
            "IFCPLANE" => cara.cara(&exterior, &huecos),
            "IFCCYLINDRICALSURFACE" => {
                let m = self.ejes_de(sa.first());
                let r = sa.get(1)?.como_finito()?;
                self.cilindro(&m, r, &exterior, &huecos, &mut cara)?;
                if !mismo {
                    cara.invertir();
                }
            }
            "IFCBSPLINESURFACEWITHKNOTS" | "IFCRATIONALBSPLINESURFACEWITHKNOTS" => {
                self.parche(&sa, &mut cara)?;
                if !mismo {
                    cara.invertir();
                }
            }
            _ => {
                self.notas.aviso("cara curva aproximada por su contorno");
                cara.cara(&exterior, &huecos);
            }
        }
        c.agregar(&cara);
        Some(())
    }

    /// Una cara sobre un cilindro, desenrollada.
    fn cilindro(
        &self,
        m: &M4,
        r: f64,
        ext: &[V3],
        huecos: &[Vec<V3>],
        c: &mut Constructor,
    ) -> Option<()> {
        if !(r > 0.0) {
            return None;
        }
        let inv = m.inversa()?;
        let desenrollar = |l: &[V3]| -> (Vec<V2>, f64) {
            let mut out = Vec::with_capacity(l.len());
            let mut previo: Option<f64> = None;
            let mut total = 0.0;
            for p in l {
                let q = inv.punto(*p);
                let mut t = q[1].atan2(q[0]);
                if let Some(a) = previo {
                    t += TAU * ((a - t) / TAU).round();
                    total += t - a;
                }
                previo = Some(t);
                out.push([t, q[2]]);
            }
            if let (Some(f), Some(l)) = (out.first(), out.last()) {
                let d = f[0] - l[0];
                total += d - TAU * (d / TAU).round();
            }
            (out, total)
        };
        let (e2, vuelta) = desenrollar(ext);
        let paso = TAU / self.op.segmentos_circulo.clamp(3, 256) as f64;
        let en3d = |p: V2| m.punto([r * p[0].cos(), r * p[0].sin(), p[1]]);
        if vuelta.abs() > std::f64::consts::PI
            || huecos
                .iter()
                .any(|h| desenrollar(h).1.abs() > std::f64::consts::PI)
        {
            // Da la vuelta entera: una banda entre la altura menor y la mayor.
            let todas = std::iter::once(ext).chain(huecos.iter().map(|h| h.as_slice()));
            let (mut z0, mut z1) = (f64::MAX, f64::MIN);
            for l in todas {
                for p in l {
                    let z = inv.punto(*p)[2];
                    z0 = z0.min(z);
                    z1 = z1.max(z);
                }
            }
            if !(z1 > z0) {
                return None;
            }
            let n = self.op.segmentos_circulo.clamp(3, 256) as usize;
            for k in 0..n {
                let (t0, t1) = (TAU * k as f64 / n as f64, TAU * (k + 1) as f64 / n as f64);
                let (a, b, d, e) = (
                    en3d([t0, z0]),
                    en3d([t1, z0]),
                    en3d([t1, z1]),
                    en3d([t0, z1]),
                );
                c.triangulo(a, b, d);
                c.triangulo(a, d, e);
            }
            return Some(());
        }
        // Coordenadas de triangulacion: (angulo · radio, altura).
        let h2: Vec<Vec<V2>> = huecos.iter().map(|h| desenrollar(h).0).collect();
        let escala = |p: &V2| [p[0] * r, p[1]];
        let ext_s: Vec<V2> = e2.iter().map(escala).collect();
        let huecos_s: Vec<Vec<V2>> = h2.iter().map(|h| h.iter().map(escala).collect()).collect();
        let (pts, tri) = triangular::triangular(&ext_s, &huecos_s);
        let atras = |p: V2| [p[0] / r, p[1]];
        let mut pila: Vec<([V2; 3], u32)> = tri
            .iter()
            .map(|t| {
                (
                    [
                        atras(pts[t[0] as usize]),
                        atras(pts[t[1] as usize]),
                        atras(pts[t[2] as usize]),
                    ],
                    0,
                )
            })
            .collect();
        while let Some((t, prof)) = pila.pop() {
            // El lado mas largo en angulo, si pasa del paso, se parte.
            let lados = [(0, 1), (1, 2), (2, 0)];
            let (i, j) = lados
                .iter()
                .copied()
                .max_by(|a, b| {
                    (t[a.0][0] - t[a.1][0])
                        .abs()
                        .total_cmp(&(t[b.0][0] - t[b.1][0]).abs())
                })
                .unwrap_or((0, 1));
            if (t[i][0] - t[j][0]).abs() > paso && prof < 8 {
                let mid = [(t[i][0] + t[j][0]) / 2.0, (t[i][1] + t[j][1]) / 2.0];
                let mut a = t;
                a[j] = mid;
                let mut b = t;
                b[i] = mid;
                pila.push((a, prof + 1));
                pila.push((b, prof + 1));
                continue;
            }
            c.triangulo(en3d(t[0]), en3d(t[1]), en3d(t[2]));
        }
        Some(())
    }

    /// Un parche B-spline entero, en rejilla.
    fn parche(&self, a: &[Valor<'_>], c: &mut Constructor) -> Option<()> {
        let gu = usize::try_from(a.first()?.como_entero()?).ok()?;
        let gv = usize::try_from(a.get(1)?.como_entero()?).ok()?;
        let filas: Vec<Vec<V3>> = a
            .get(2)?
            .como_lista()
            .iter()
            .map(|f| {
                f.como_lista()
                    .iter()
                    .filter_map(|v| self.punto(v.como_ref()?))
                    .collect()
            })
            .collect();
        let nu = filas.len();
        let nv = filas.first()?.len();
        if nu <= gu
            || nv <= gv
            || gu == 0
            || gv == 0
            || gu > 25
            || gv > 25
            || filas.iter().any(|f| f.len() != nv)
        {
            return None;
        }
        let enteros = |k: usize| -> Vec<usize> {
            a.get(k)
                .map(|l| {
                    l.como_lista()
                        .iter()
                        .filter_map(|v| usize::try_from(v.como_entero()?).ok())
                        .collect()
                })
                .unwrap_or_default()
        };
        let reales = |k: usize| -> Vec<f64> {
            a.get(k)
                .map(|l| {
                    l.como_lista()
                        .iter()
                        .filter_map(|v| v.como_finito())
                        .collect()
                })
                .unwrap_or_default()
        };
        let ku = nudos_expandidos(&enteros(7), &reales(9), nu, gu)?;
        let kv = nudos_expandidos(&enteros(8), &reales(10), nv, gv)?;
        let pesos: Vec<Vec<f64>> = a
            .get(12)
            .map(|l| {
                l.como_lista()
                    .iter()
                    .map(|f| {
                        f.como_lista()
                            .iter()
                            .filter_map(|v| v.como_finito())
                            .collect()
                    })
                    .collect()
            })
            .unwrap_or_default();
        let racional = pesos.len() == nu && pesos.iter().all(|f: &Vec<f64>| f.len() == nv);
        let ctrl: Vec<Vec<[f64; 4]>> = filas
            .iter()
            .enumerate()
            .map(|(i, f)| {
                f.iter()
                    .enumerate()
                    .map(|(j, p)| {
                        let w = if racional { pesos[i][j] } else { 1.0 };
                        [p[0] * w, p[1] * w, p[2] * w, w]
                    })
                    .collect()
            })
            .collect();
        let (u0, u1, v0, v1) = (ku[gu], ku[nu], kv[gv], kv[nv]);
        if !(u1 > u0 && v1 > v0) {
            return None;
        }
        let pasos = |n: usize, g: usize| ((n - g) * 4).clamp(4, 48);
        let (su, sv) = (pasos(nu, gu), pasos(nv, gv));
        let mut rejilla = vec![[0.0; 3]; (su + 1) * (sv + 1)];
        for i in 0..=su {
            let u = u0 + (u1 - u0) * i as f64 / su as f64;
            // Primero en u por cada columna de control, luego en v.
            let col: Vec<[f64; 4]> = (0..nv)
                .map(|j| {
                    let c: Vec<[f64; 4]> = (0..nu).map(|k| ctrl[k][j]).collect();
                    de_boor(gu, &ku, &c, u)
                })
                .collect();
            for j in 0..=sv {
                let v = v0 + (v1 - v0) * j as f64 / sv as f64;
                let q = de_boor(gv, &kv, &col, v);
                let w = if q[3].abs() > 1e-300 { q[3] } else { 1.0 };
                rejilla[i * (sv + 1) + j] = [q[0] / w, q[1] / w, q[2] / w];
            }
        }
        for i in 0..su {
            for j in 0..sv {
                let p = |a: usize, b: usize| rejilla[a * (sv + 1) + b];
                let (a1, b1, d1, e1) = (p(i, j), p(i + 1, j), p(i + 1, j + 1), p(i, j + 1));
                c.triangulo(a1, b1, d1);
                c.triangulo(a1, d1, e1);
            }
        }
        Some(())
    }
}
