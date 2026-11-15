//! Puntos, direcciones, sistemas de ejes y curvas (en polilineas).

use std::f64::consts::TAU;

use super::Lector;
use super::mat::{self, M4, V3};
use crate::step::Valor;

/// Puntos de mas en una curva: se corta ahi (un archivo hostil podria pedir
/// millones de segmentos).
const MAXIMO_PUNTOS: usize = 500_000;

impl Lector<'_, '_> {
    /// `IfcCartesianPoint` (2D o 3D; la z que falta es 0).
    pub(crate) fn punto(&self, id: u32) -> Option<V3> {
        let e = self.m.entidad(id)?;
        if e.tipo != "IFCCARTESIANPOINT" {
            return None;
        }
        if let Some(p) = e.punto(0) {
            return p;
        }
        coords(&e.atributo(0)?)
    }

    pub(crate) fn direccion(&self, id: u32) -> Option<V3> {
        let e = self.m.entidad(id)?;
        if e.tipo != "IFCDIRECTION" {
            return None;
        }
        coords(&e.atributo(0)?)
    }

    fn dir_de(&self, v: Option<&Valor<'_>>) -> Option<V3> {
        self.direccion(v?.como_ref()?)
    }

    /// `IfcAxis2Placement3D` / `IfcAxis2Placement2D` / `IfcAxis1Placement`
    /// como matriz (de sus ejes a los del padre).
    pub(crate) fn ejes(&self, id: u32) -> Option<M4> {
        let (tipo, a) = self.m.atributos(id)?;
        let o = a
            .first()
            .and_then(Valor::como_ref)
            .and_then(|p| self.punto(p))
            .unwrap_or([0.0; 3]);
        let (x, y, z) = match tipo {
            "IFCAXIS2PLACEMENT3D" => mat::base(self.dir_de(a.get(1)), self.dir_de(a.get(2))),
            "IFCAXIS2PLACEMENT2D" => {
                let x = self.dir_de(a.get(1)).map(|d| [d[0], d[1], 0.0]);
                mat::base(Some([0.0, 0.0, 1.0]), x)
            }
            "IFCAXIS1PLACEMENT" => mat::base(self.dir_de(a.get(1)), None),
            _ => return None,
        };
        let m = M4::de_ejes(x, y, z, o);
        m.finita().then_some(m)
    }

    /// Los ejes de un atributo opcional (identidad si falta).
    pub(crate) fn ejes_de(&self, v: Option<&Valor<'_>>) -> M4 {
        v.and_then(Valor::como_ref)
            .and_then(|r| self.ejes(r))
            .unwrap_or(M4::IDENTIDAD)
    }

    /// `IfcCartesianPointList2D/3D`.
    pub(crate) fn lista_de_puntos(&self, id: u32) -> Option<Vec<V3>> {
        let e = self.m.entidad(id)?;
        if !e.tipo.starts_with("IFCCARTESIANPOINTLIST") {
            return None;
        }
        if let Some(v) = e.puntos(0) {
            return Some(v);
        }
        let l = e.atributo(0)?;
        Some(
            l.como_lista()
                .iter()
                .map(|c| coords(c).unwrap_or([0.0; 3]))
                .collect(),
        )
    }

    /// Segmentos para un arco de `angulo` radianes.
    pub(crate) fn segmentos(&self, angulo: f64) -> usize {
        let s = self.op.segmentos_circulo.clamp(3, 256) as f64;
        ((s * angulo.abs() / TAU).ceil() as usize).clamp(1, 256)
    }

    /// Una curva como polilinea. Una curva cerrada no repite el primer punto.
    pub(crate) fn curva(&mut self, id: u32, prof: u32) -> Option<Vec<V3>> {
        if prof > 16 {
            self.notas.aviso("curva anidada demasiado honda");
            return None;
        }
        let (tipo, a) = self.m.atributos(id)?;
        let r = |k: usize| a.get(k).and_then(Valor::como_ref);
        let pts = match tipo {
            "IFCPOLYLINE" => a
                .first()?
                .como_lista()
                .iter()
                .filter_map(|v| self.punto(v.como_ref()?))
                .collect(),
            "IFCINDEXEDPOLYCURVE" => self.indexada(r(0)?, a.get(1))?,
            "IFCCOMPOSITECURVE" | "IFCCOMPOSITECURVEONSURFACE" => {
                let mut out: Vec<V3> = Vec::new();
                for s in a.first()?.como_lista().iter().filter_map(Valor::como_ref) {
                    let Some((ts, sa)) = self.m.atributos(s) else {
                        continue;
                    };
                    if ts != "IFCCOMPOSITECURVESEGMENT"
                        && ts != "IFCREPARAMETRISEDCOMPOSITECURVESEGMENT"
                    {
                        self.notas.sin_soporte(ts);
                        continue;
                    }
                    let mismo = sa.get(1).and_then(Valor::como_logico).unwrap_or(true);
                    let Some(mut p) = sa
                        .get(2)
                        .and_then(Valor::como_ref)
                        .and_then(|c| self.curva(c, prof + 1))
                    else {
                        continue;
                    };
                    if !mismo {
                        p.reverse();
                    }
                    unir(&mut out, p);
                    if out.len() > MAXIMO_PUNTOS {
                        break;
                    }
                }
                out
            }
            "IFCTRIMMEDCURVE" => self.recortada(&a, prof)?,
            "IFCCIRCLE" | "IFCELLIPSE" => {
                let m = self.ejes_de(a.first());
                let ra = a.get(1)?.como_finito()?;
                let rb = if tipo == "IFCELLIPSE" {
                    a.get(2)?.como_finito()?
                } else {
                    ra
                };
                let n = self.segmentos(TAU);
                (0..n)
                    .map(|k| {
                        let t = k as f64 / n as f64 * TAU;
                        m.punto([ra * t.cos(), rb * t.sin(), 0.0])
                    })
                    .collect()
            }
            "IFCLINE" => {
                // Sin recortar: un tramo de la longitud del vector.
                let p = self.punto(r(0)?)?;
                let d = self.vector(r(1)?)?;
                vec![p, mat::suma(p, d)]
            }
            "IFCBSPLINECURVEWITHKNOTS" | "IFCRATIONALBSPLINECURVEWITHKNOTS" => self.bspline(&a)?,
            "IFCBSPLINECURVE" | "IFCBEZIERCURVE" | "IFCRATIONALBEZIERCURVE" => {
                // Sin nudos: los puntos de control (aproximacion).
                a.get(1)?
                    .como_lista()
                    .iter()
                    .filter_map(|v| self.punto(v.como_ref()?))
                    .collect()
            }
            _ => {
                self.notas.sin_soporte(tipo);
                return None;
            }
        };
        let mut pts: Vec<V3> = pts;
        pts.retain(|p| mat::finito(*p));
        pts.truncate(MAXIMO_PUNTOS);
        Some(pts)
    }

    /// Un arco de circulo o elipse entre dos parametros (angulos).
    pub(crate) fn arco_de(&self, id: u32, t0: f64, t1: f64) -> Option<Vec<V3>> {
        let (tipo, a) = self.m.atributos(id)?;
        if tipo != "IFCCIRCLE" && tipo != "IFCELLIPSE" {
            return None;
        }
        let m = self.ejes_de(a.first());
        let ra = a.get(1)?.como_finito()?;
        let rb = if tipo == "IFCELLIPSE" {
            a.get(2)?.como_finito()?
        } else {
            ra
        };
        let k = self.m.unidades().angulo;
        let (t0, t1) = (t0 * k, t1 * k);
        let barrido = t1 - t0;
        if !barrido.is_finite() || barrido.abs() < 1e-12 || barrido.abs() > 2.0 * TAU {
            return None;
        }
        let n = self.segmentos(barrido);
        Some(
            (0..=n)
                .map(|i| {
                    let t = t0 + barrido * i as f64 / n as f64;
                    m.punto([ra * t.cos(), rb * t.sin(), 0.0])
                })
                .collect(),
        )
    }

    fn vector(&self, id: u32) -> Option<V3> {
        let (tipo, a) = self.m.atributos(id)?;
        if tipo != "IFCVECTOR" {
            return None;
        }
        let d = self.dir_de(a.first())?;
        let l = a.get(1)?.como_finito()?;
        Some(mat::por(mat::unitario(d)?, l))
    }

    /// `IfcIndexedPolyCurve`: tramos rectos (`IfcLineIndex`) y arcos por tres
    /// puntos (`IfcArcIndex`); sin tramos, los puntos en orden.
    fn indexada(&mut self, lista: u32, tramos: Option<&Valor<'_>>) -> Option<Vec<V3>> {
        let p = self.lista_de_puntos(lista)?;
        let tramos = tramos.map(|t| t.como_lista()).unwrap_or(&[]);
        if tramos.is_empty() {
            return Some(p);
        }
        let mut out: Vec<V3> = Vec::new();
        let ix = |v: &Valor<'_>| -> Option<V3> {
            let k = v.como_entero()?;
            p.get(usize::try_from(k).ok()?.checked_sub(1)?).copied()
        };
        for t in tramos {
            let Valor::Tipado(nombre, dentro) = t else {
                continue;
            };
            let idx: Vec<V3> = dentro.como_lista().iter().filter_map(ix).collect();
            if nombre.eq_ignore_ascii_case(b"IFCARCINDEX") && idx.len() == 3 {
                let arco = self.arco_tres_puntos(idx[0], idx[1], idx[2]);
                unir(&mut out, arco);
            } else {
                unir(&mut out, idx);
            }
            if out.len() > MAXIMO_PUNTOS {
                break;
            }
        }
        Some(out)
    }

    /// Un arco de `a` a `c` pasando por `b`.
    pub(crate) fn arco_tres_puntos(&self, a: V3, b: V3, c: V3) -> Vec<V3> {
        let u = mat::resta(a, c);
        let v = mat::resta(b, c);
        let w = mat::cruz(u, v);
        let w2 = mat::punto(w, w);
        let escala = mat::punto(u, u).max(mat::punto(v, v));
        if w2 <= 1e-18 * escala * escala || !w2.is_finite() {
            return vec![a, c]; // colineales
        }
        let num = mat::cruz(
            mat::resta(mat::por(v, mat::punto(u, u)), mat::por(u, mat::punto(v, v))),
            w,
        );
        let centro = mat::suma(c, mat::por(num, 1.0 / (2.0 * w2)));
        let n =
            mat::unitario(mat::cruz(mat::resta(b, a), mat::resta(c, b))).unwrap_or([0.0, 0.0, 1.0]);
        let ra = mat::resta(a, centro);
        let radio = mat::largo(ra);
        let Some(e1) = mat::unitario(ra) else {
            return vec![a, c];
        };
        let e2 = mat::cruz(n, e1);
        let ang = |p: V3| {
            let d = mat::resta(p, centro);
            let t = mat::punto(d, e2).atan2(mat::punto(d, e1));
            if t < 0.0 { t + TAU } else { t }
        };
        let fin = ang(c);
        let k = self.segmentos(fin);
        (0..=k)
            .map(|i| {
                if i == k {
                    return c;
                }
                let t = fin * i as f64 / k as f64;
                mat::suma(
                    centro,
                    mat::suma(mat::por(e1, radio * t.cos()), mat::por(e2, radio * t.sin())),
                )
            })
            .collect()
    }

    /// `IfcTrimmedCurve` sobre un circulo, una elipse, una recta o una polilinea.
    fn recortada(&mut self, a: &[Valor<'_>], prof: u32) -> Option<Vec<V3>> {
        let base = a.first()?.como_ref()?;
        let (tb, ba) = self.m.atributos(base)?;
        let sentido = a.get(3).and_then(Valor::como_logico).unwrap_or(true);
        let prefiere_param = a.get(4).and_then(Valor::como_enum) == Some("PARAMETER");
        let (t1, p1) = recorte(self, a.get(1));
        let (t2, p2) = recorte(self, a.get(2));
        match tb {
            "IFCCIRCLE" | "IFCELLIPSE" => {
                let m = self.ejes_de(ba.first());
                let ra = ba.get(1)?.como_finito()?;
                let rb = if tb == "IFCELLIPSE" {
                    ba.get(2)?.como_finito()?
                } else {
                    ra
                };
                if !(ra > 0.0 && rb > 0.0) {
                    return None;
                }
                let inv = m.inversa()?;
                let angulo = |t: Option<f64>, p: Option<V3>| -> Option<f64> {
                    let por_param = t.map(|t| t * self.m.unidades().angulo);
                    let por_punto = p.map(|p| {
                        let q = inv.punto(p);
                        (q[1] / rb).atan2(q[0] / ra)
                    });
                    if prefiere_param {
                        por_param.or(por_punto)
                    } else {
                        por_punto.or(por_param)
                    }
                };
                let a1 = angulo(t1, p1)?;
                let a2 = angulo(t2, p2)?;
                if !(a1.is_finite() && a2.is_finite()) {
                    return None;
                }
                // El barrido de a1 a a2 en el sentido pedido, sin bucles (un
                // parametro de 1e300 colgaria un `while`).
                let barrido = barrido_de(a1, a2, sentido, 0.0);
                if !barrido.is_finite() || barrido.abs() > 2.0 * TAU {
                    return None;
                }
                let n = self.segmentos(barrido);
                Some(
                    (0..=n)
                        .map(|k| {
                            let t = a1 + barrido * k as f64 / n as f64;
                            m.punto([ra * t.cos(), rb * t.sin(), 0.0])
                        })
                        .collect(),
                )
            }
            "IFCLINE" => {
                let p0 = self.punto(ba.first()?.como_ref()?)?;
                let d = self.vector(ba.get(1)?.como_ref()?)?;
                let en = |t: Option<f64>, p: Option<V3>| -> Option<V3> {
                    let por_param = t.map(|t| mat::suma(p0, mat::por(d, t)));
                    if prefiere_param {
                        por_param.or(p)
                    } else {
                        p.or(por_param)
                    }
                };
                let (q1, q2) = (en(t1, p1)?, en(t2, p2)?);
                Some(if sentido { vec![q1, q2] } else { vec![q2, q1] })
            }
            _ => {
                // Otra curva base: entera (sin recortar), en su sentido.
                let mut p = self.curva(base, prof + 1)?;
                if let (Some(q1), Some(q2)) = (p1, p2) {
                    p.insert(0, q1);
                    p.push(q2);
                }
                if !sentido {
                    p.reverse();
                }
                Some(p)
            }
        }
    }

    /// `IfcBSplineCurveWithKnots` (y la racional): se evalua con de Boor.
    fn bspline(&self, a: &[Valor<'_>]) -> Option<Vec<V3>> {
        let grado = usize::try_from(a.first()?.como_entero()?).ok()?;
        let control: Vec<V3> = a
            .get(1)?
            .como_lista()
            .iter()
            .filter_map(|v| self.punto(v.como_ref()?))
            .collect();
        let mult: Vec<usize> = a
            .get(5)?
            .como_lista()
            .iter()
            .filter_map(|v| usize::try_from(v.como_entero()?).ok())
            .collect();
        let nudos_u: Vec<f64> = a
            .get(6)?
            .como_lista()
            .iter()
            .filter_map(|v| v.como_finito())
            .collect();
        let pesos: Vec<f64> = a
            .get(8)
            .map(|w| {
                w.como_lista()
                    .iter()
                    .filter_map(|v| v.como_finito())
                    .collect()
            })
            .unwrap_or_default();
        if grado == 0 || grado > 25 || control.len() <= grado || mult.len() != nudos_u.len() {
            return None;
        }
        let mut nudos = Vec::new();
        for (u, m) in nudos_u.iter().zip(&mult) {
            if nudos.len() + m > 100_000 {
                return None;
            }
            nudos.extend(std::iter::repeat_n(*u, *m));
        }
        if nudos.len() != control.len() + grado + 1 {
            return None;
        }
        let racional = pesos.len() == control.len();
        let (ini, fin) = (nudos[grado], nudos[control.len()]);
        if !(fin > ini) {
            return None;
        }
        let tramos = (control.len() - grado).max(1);
        let n = (tramos * self.segmentos(TAU / 4.0).max(4)).min(4096);
        let mut out = Vec::with_capacity(n + 1);
        for k in 0..=n {
            let t = ini + (fin - ini) * k as f64 / n as f64;
            // El tramo de nudos de t.
            let mut s = grado;
            while s + 1 < control.len() && nudos[s + 1] <= t {
                s += 1;
            }
            let mut d: Vec<[f64; 4]> = (0..=grado)
                .map(|j| {
                    let i = s - grado + j;
                    let w = if racional { pesos[i] } else { 1.0 };
                    let p = control[i];
                    [p[0] * w, p[1] * w, p[2] * w, w]
                })
                .collect();
            for r in 1..=grado {
                for j in (r..=grado).rev() {
                    let i = s - grado + j;
                    let den = nudos[i + grado + 1 - r] - nudos[i];
                    let alfa = if den.abs() < 1e-300 {
                        0.0
                    } else {
                        (t - nudos[i]) / den
                    };
                    for c in 0..4 {
                        d[j][c] = (1.0 - alfa) * d[j - 1][c] + alfa * d[j][c];
                    }
                }
            }
            let q = d[grado];
            if q[3].abs() > 1e-300 {
                out.push([q[0] / q[3], q[1] / q[3], q[2] / q[3]]);
            }
        }
        Some(out)
    }
}

/// El angulo que se recorre de `a1` a `a2`: en (0, 2pi] si `positivo`, en
/// [-2pi, 0) si no (angulos iguales: la vuelta entera). `eps` evita las
/// vueltas por error de redondeo.
pub(crate) fn barrido_de(a1: f64, a2: f64, positivo: bool, eps: f64) -> f64 {
    let d = (a2 - a1).rem_euclid(TAU);
    if positivo {
        if d <= eps { TAU } else { d }
    } else {
        let d = d - TAU;
        if d >= -eps { -TAU } else { d }
    }
}

/// Un recorte: `(parametro, punto)` (cualquiera puede faltar).
fn recorte(l: &Lector<'_, '_>, v: Option<&Valor<'_>>) -> (Option<f64>, Option<V3>) {
    let mut t = None;
    let mut p = None;
    for x in v.map(|v| v.como_lista()).unwrap_or(&[]) {
        match x {
            Valor::Ref(r) => p = p.or_else(|| l.punto(*r)),
            Valor::Tipado(_, d) => t = t.or_else(|| d.como_finito()),
            Valor::Real(r) => t = t.or(Some(*r)),
            _ => {}
        }
    }
    (t, p)
}

/// `(x, y[, z])` → punto.
pub(crate) fn coords(v: &Valor<'_>) -> Option<V3> {
    let l = v.como_lista();
    let x = l.first()?.como_finito()?;
    let y = l.get(1).and_then(|v| v.como_finito()).unwrap_or(0.0);
    let z = l.get(2).and_then(|v| v.como_finito()).unwrap_or(0.0);
    Some([x, y, z])
}

/// Junta `p` al final de `out` sin repetir el punto de union.
pub(crate) fn unir(out: &mut Vec<V3>, p: Vec<V3>) {
    let salta = match (out.last(), p.first()) {
        (Some(u), Some(f)) => mat::largo(mat::resta(*u, *f)) <= 1e-9 * (1.0 + mat::largo(*u)),
        _ => false,
    };
    out.extend(p.into_iter().skip(usize::from(salta)));
}

/// Los nudos con su multiplicidad (`None` si no cuadran con los puntos).
pub(crate) fn nudos_expandidos(
    mult: &[usize],
    valores: &[f64],
    n_ctrl: usize,
    grado: usize,
) -> Option<Vec<f64>> {
    if mult.len() != valores.len() {
        return None;
    }
    let mut nudos = Vec::new();
    for (u, m) in valores.iter().zip(mult) {
        if nudos.len() + m > 100_000 {
            return None;
        }
        nudos.extend(std::iter::repeat_n(*u, *m));
    }
    (nudos.len() == n_ctrl + grado + 1).then_some(nudos)
}

/// De Boor en coordenadas homogeneas (x·w, y·w, z·w, w).
pub(crate) fn de_boor(grado: usize, nudos: &[f64], ctrl: &[[f64; 4]], t: f64) -> [f64; 4] {
    let n = ctrl.len();
    if n == 0 || grado == 0 || n <= grado || nudos.len() < n + grado + 1 {
        return ctrl.first().copied().unwrap_or([0.0, 0.0, 0.0, 1.0]);
    }
    let mut s = grado;
    while s + 1 < n && nudos[s + 1] <= t {
        s += 1;
    }
    let mut d: Vec<[f64; 4]> = (0..=grado).map(|j| ctrl[s - grado + j]).collect();
    for r in 1..=grado {
        for j in (r..=grado).rev() {
            let i = s - grado + j;
            let den = nudos[i + grado + 1 - r] - nudos[i];
            let alfa = if den.abs() < 1e-300 {
                0.0
            } else {
                (t - nudos[i]) / den
            };
            for c in 0..4 {
                d[j][c] = (1.0 - alfa) * d[j - 1][c] + alfa * d[j][c];
            }
        }
    }
    d[grado]
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::step::valor::{
        leer_atributo, leer_enteros, leer_indices3, leer_punto, leer_tuplas3,
    };

    /// Los puntos leidos sin armar valores dan lo mismo que el camino
    /// general (o se apartan y lo dejan a el).
    #[test]
    fn puntos_directos_como_coords() {
        let tuplas = [
            "(1.,2.,3.)",
            "(1,2,3)",
            "( -1.5E2 , +2.e-3,0.)",
            "(1.,2.)",
            "(1.)",
            "()",
            "(1.,2.,3.,4.)",
            "(1.,$,3.)",
            "(1.,2.,IFCLENGTHMEASURE(3.))",
            "(1E999,2.,3.)",
            "(1.,1E999,-1E999)",
            "(1.,/* nota */2.,3.)",
            "(.5,2.,3.)",
            "(1.,(2.),3.)",
            "(1.,'a',3.)",
            "$",
            "(1.,2.,3.",
        ];
        for t in tuplas {
            let s = format!("({t},.T.)");
            let b = s.as_bytes();
            let general = leer_atributo(b, 0, 0).ok().flatten();
            if let Some(p) = leer_punto(b, 0, 0) {
                assert_eq!(p, general.as_ref().and_then(coords), "{t}");
            }
            for lista in [
                format!("(({t}))"),
                format!("(({t},{t}))"),
                format!("(({t}, (4.,5.,6.) ,{t}),$)"),
                "(())".to_string(),
            ] {
                let b = lista.as_bytes();
                let general: Option<Vec<V3>> = leer_atributo(b, 0, 0).ok().flatten().map(|l| {
                    l.como_lista()
                        .iter()
                        .map(|c| coords(c).unwrap_or([0.0; 3]))
                        .collect()
                });
                if let Some(v) = leer_tuplas3(b, 0, 0) {
                    assert_eq!(Some(v), general, "{lista}");
                }
            }
        }
    }

    /// Los indices leidos directo dan lo mismo que con valores.
    #[test]
    fn indices_directos_como_valores() {
        for l in [
            "((1,2,3),(2,3,4))",
            "((1,2,3,4),(2,3),())",
            "((1.,2.,3.),(1.5,2,3),(-1,2,3))",
            "((1,2,3),$)",
            "((1,(2),3))",
            "()",
            "$",
            "((1,2,3)",
        ] {
            let s = format!("(#1,{l},.T.)");
            let b = s.as_bytes();
            let general: Option<Vec<[i64; 3]>> = leer_atributo(b, 0, 1).ok().flatten().map(|v| {
                v.como_lista()
                    .iter()
                    .map(|t| {
                        let l = t.como_lista();
                        [0, 1, 2].map(|j| l.get(j).and_then(Valor::como_entero).unwrap_or(i64::MIN))
                    })
                    .collect()
            });
            if let Some(v) = leer_indices3(b, 0, 1) {
                assert_eq!(Some(v), general, "{l}");
            }
        }
        for l in [
            "(1,2,3)",
            "(1.,-2,3)",
            "(1.5,2)",
            "()",
            "$",
            "(1,$)",
            "(1,2",
        ] {
            let s = format!("(#1,{l})");
            let b = s.as_bytes();
            let general: Option<Vec<usize>> = leer_atributo(b, 0, 1).ok().flatten().map(|v| {
                v.como_lista()
                    .iter()
                    .filter_map(|v| usize::try_from(v.como_entero()?).ok())
                    .collect()
            });
            if let Some(v) = leer_enteros(b, 0, 1) {
                let v: Vec<usize> = v
                    .into_iter()
                    .filter_map(|x| usize::try_from(x).ok())
                    .collect();
                assert_eq!(Some(v), general, "{l}");
            }
        }
    }
}
