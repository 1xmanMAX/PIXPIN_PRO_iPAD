//! Teselado de un modelo ACIS: cada cara a triangulos, recortada por sus
//! lazos.
//!
//! - Las aristas se trocean una sola vez (con la tolerancia) y todas las
//!   caras que las usan comparten esos puntos: al soldar por posicion el
//!   solido queda cerrado.
//! - Caras planas: los lazos proyectados en el plano y triangulados (con
//!   agujeros).
//! - Conos, cilindros, esferas, toros y B-splines: los lazos pasan a (u, v),
//!   se «desenvuelven» en las direcciones periodicas, se cierra el dominio
//!   con la costura o el polo si hace falta, se agregan puntos interiores
//!   en rejilla y se triangula en (u, v) con la escala de la superficie.
//! - Lo que no se sabe evaluar se triangula sobre el plano que mejor ajusta
//!   sus lazos (y se cuenta como aproximado).

// Aritmetica de vectores y matrices de tamano fijo ([f64; 3], [u32; 3]...):
// los indices son constantes o modulo su largo y no pueden salirse.
#![allow(clippy::indexing_slicing)]

use std::collections::HashMap;

use super::superficie::{cruz, dist, por, punto, resta, suma, Sup};
use super::triangular::{dist2_segmento, triangular, Rap, Q};
use super::Malla;
use crate::acis::{unitario, Arista, Cara, Curva, Modelo, Superficie};
use crate::modelo::P3;
use std::f64::consts::TAU;

/// Como teselar.
#[derive(Debug, Clone, Copy)]
pub struct Calidad {
    /// Desvio maximo de la cuerda (en unidades del dibujo).
    pub tolerancia: f64,
    /// Angulo maximo entre normales vecinas (radianes).
    pub angulo: f64,
    /// Tope de triangulos del modelo.
    pub max_triangulos: usize,
}

/// Lo que paso al teselar (para la cobertura).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Informe {
    pub caras: usize,
    /// Caras triangulas con su superficie exacta.
    pub exactas: usize,
    /// Caras sin superficie evaluable, puestas en el plano de sus lazos.
    pub aproximadas: usize,
    /// Caras que no salieron (lazos imposibles...).
    pub fallidas: usize,
}

/// Tesela un modelo entero (todos sus cuerpos, con su transformacion).
pub fn teselar(m: &Modelo, c: &Calidad, malla: &mut Malla) -> Informe {
    let mut inf = Informe::default();
    let tam = tamano(m).max(1e-9);
    let tol = if c.tolerancia > 0.0 {
        c.tolerancia
    } else {
        tam * 1e-3
    }
    .max(tam * 1e-7);
    let mut muestras: HashMap<usize, Vec<P3>> = HashMap::new();
    for cuerpo in &m.cuerpos {
        let ini = malla.posiciones.len();
        // Antes de teselar: las caras planas muy estrechas pueden tener
        // cuerdas de aristas curvas que se cruzan. Sus aristas se trocean mas
        // finas, y asi las usan tambien sus vecinas.
        for cara in &cuerpo.caras {
            let Superficie::Plano { normal, .. } = &cara.superficie else {
                continue;
            };
            let hacer = |muestras: &mut HashMap<usize, Vec<P3>>, t: f64| -> Vec<Vec<P3>> {
                cara.lazos
                    .iter()
                    .map(|l| lazo(m, l, t, c.angulo, muestras))
                    .filter(|l| l.len() >= 2)
                    .collect()
            };
            let mut t = tol;
            let mut lazos = hacer(&mut muestras, t);
            while t > tol / 256.0 && se_cruzan(&lazos, *normal) {
                t /= 4.0;
                for co in cara.lazos.iter().flatten() {
                    if let Some(a) = m.aristas.get(co.arista) {
                        if !matches!(a.curva, Curva::Recta { .. }) {
                            muestras.insert(co.arista, muestrear(a, t, c.angulo));
                        }
                    }
                }
                lazos = hacer(&mut muestras, t);
            }
        }
        for cara in &cuerpo.caras {
            if malla.indices.len() / 3 >= c.max_triangulos {
                break;
            }
            inf.caras += 1;
            let lazos: Vec<Vec<P3>> = cara
                .lazos
                .iter()
                .map(|l| lazo(m, l, tol, c.angulo, &mut muestras))
                .filter(|l| l.len() >= 2)
                .collect();
            // De aristas rectas: si un lazo se cruza es que viene asi (con
            // aristas curvas pueden cruzarse solo sus cuerdas).
            let rectas = cara.lazos.iter().flatten().all(|co| {
                matches!(
                    m.aristas.get(co.arista).map(|a| &a.curva),
                    Some(Curva::Recta { .. })
                )
            });
            let r = match Sup::de(&cara.superficie) {
                _ if matches!(cara.superficie, Superficie::Plano { .. }) => {
                    plana(cara, &lazos, rectas, malla)
                }
                Some(s) => curva(cara, &s, &lazos, tol, c.angulo, malla),
                None => {
                    let r =
                        membrana(cara, &lazos, tol, malla) || plana(cara, &lazos, rectas, malla);
                    if r {
                        inf.aproximadas += 1;
                    }
                    if r {
                        continue;
                    }
                    false
                }
            };
            if r {
                inf.exactas += 1;
            } else {
                inf.fallidas += 1;
            }
        }
        reparar_t(malla, ini, tol * 1e-3);
        if let Some(t) = &cuerpo.transformacion {
            for p in malla.posiciones.get_mut(ini..).unwrap_or(&mut []) {
                *p = t.punto(*p);
            }
            for n in malla.normales.get_mut(ini..).unwrap_or(&mut []) {
                *n = unitario(t.vector(*n)).unwrap_or(*n);
            }
            // Una transformacion con reflexion da la vuelta a los triangulos.
            let det = {
                let a = &t.0;
                a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
                    - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
                    + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
            };
            if det < 0.0 {
                let desde = malla
                    .indices
                    .iter()
                    .position(|&i| i as usize >= ini)
                    .unwrap_or(malla.indices.len());
                for t in malla
                    .indices
                    .get_mut(desde..)
                    .unwrap_or(&mut [])
                    .chunks_exact_mut(3)
                {
                    t.swap(1, 2);
                }
            }
        }
    }
    inf
}

/// Las aristas de todos los cuerpos troceadas, cada una una vez, con la
/// transformacion de su cuerpo (para dibujar el modelo en alambre).
pub fn aristas(m: &Modelo, tolerancia: f64, angulo: f64) -> Vec<Vec<P3>> {
    let tam = tamano(m).max(1e-9);
    let tol = if tolerancia > 0.0 {
        tolerancia
    } else {
        tam * 1e-3
    }
    .max(tam * 1e-7);
    let mut hechas = vec![false; m.aristas.len()];
    let mut r = Vec::new();
    for cuerpo in &m.cuerpos {
        for co in cuerpo.caras.iter().flat_map(|c| c.lazos.iter().flatten()) {
            let Some(h) = hechas.get_mut(co.arista) else {
                continue;
            };
            if std::mem::replace(h, true) {
                continue;
            }
            let Some(a) = m.aristas.get(co.arista) else {
                continue;
            };
            let mut pts = muestrear(a, tol, angulo);
            if pts.len() < 2 {
                continue;
            }
            if let Some(t) = &cuerpo.transformacion {
                for p in &mut pts {
                    *p = t.punto(*p);
                }
            }
            r.push(pts);
        }
    }
    r
}

/// Quita las uniones en T de un cuerpo: un vertice de una cara que cae en
/// medio de un lado de otra (los cortes de las costuras, sobre todo). Ese
/// lado se parte en el vertice para que las dos caras compartan puntos.
fn reparar_t(malla: &mut Malla, ini: usize, eps: f64) {
    let eps = eps.max(1e-12);
    let q = |p: P3| -> [i64; 3] {
        [
            (p[0] / eps).round() as i64,
            (p[1] / eps).round() as i64,
            (p[2] / eps).round() as i64,
        ]
    };
    for _ in 0..3 {
        let Some(desde) = malla.indices.iter().position(|&i| i as usize >= ini) else {
            return;
        };
        let desde = desde - desde % 3;
        // Soldar por posicion.
        let mut id: HashMap<[i64; 3], u32, Rap> = HashMap::default();
        let canon: Vec<u32> = malla
            .posiciones
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i < ini {
                    return u32::MAX;
                }
                let n = id.len() as u32;
                *id.entry(q(*p)).or_insert(n)
            })
            .collect();
        let pos_de: HashMap<u32, P3, Rap> = malla
            .posiciones
            .iter()
            .enumerate()
            .skip(ini)
            .filter_map(|(i, p)| canon.get(i).map(|&c| (c, *p)))
            .collect();
        let c = |i: u32| canon.get(i as usize).copied().unwrap_or(u32::MAX);
        let mut aristas: HashMap<(u32, u32), Vec<usize>, Rap> = HashMap::default();
        let tris: Vec<usize> = (desde..malla.indices.len()).step_by(3).collect();
        for &t in &tris {
            for k in 0..3 {
                let (Some(&a), Some(&b)) =
                    (malla.indices.get(t + k), malla.indices.get(t + (k + 1) % 3))
                else {
                    continue;
                };
                aristas.entry((c(a), c(b))).or_default().push(t);
            }
        }
        let abiertas: Vec<((u32, u32), usize)> = aristas
            .iter()
            .filter(|(&(a, b), v)| v.len() == 1 && !aristas.contains_key(&(b, a)))
            .filter_map(|(&e, v)| v.first().map(|&t| (e, t)))
            .collect();
        if abiertas.is_empty() || abiertas.len() > 50_000 {
            return;
        }
        let mut vert: Vec<u32> = abiertas.iter().flat_map(|((a, b), _)| [*a, *b]).collect();
        vert.sort_unstable();
        vert.dedup();
        let mut cambios = 0usize;
        let mut partidos: std::collections::HashSet<usize> = std::collections::HashSet::new();
        for ((a, b), t) in abiertas {
            if partidos.contains(&t) {
                continue;
            }
            let (Some(&pa), Some(&pb)) = (pos_de.get(&a), pos_de.get(&b)) else {
                continue;
            };
            let d = resta(pb, pa);
            let l2 = punto(d, d);
            if !(l2 > 0.0) {
                continue;
            }
            let mut en: Vec<(f64, P3)> = Vec::new();
            for &v in &vert {
                if v == a || v == b {
                    continue;
                }
                let Some(&pv) = pos_de.get(&v) else { continue };
                let s = punto(resta(pv, pa), d) / l2;
                if !(s > 1e-9 && s < 1.0 - 1e-9) {
                    continue;
                }
                let pie = suma(pa, por(d, s));
                if dist(pie, pv) <= eps * 4.0 {
                    en.push((s, pv));
                }
            }
            if en.is_empty() {
                continue;
            }
            en.sort_by(|x, y| x.0.total_cmp(&y.0));
            // El triangulo (a, b, x) con sus indices reales.
            let Some(tri) = malla.indices.get(t..t + 3).map(|s| [s[0], s[1], s[2]]) else {
                continue;
            };
            let Some(k) = (0..3).find(|&k| c(tri[k]) == a && c(tri[(k + 1) % 3]) == b) else {
                continue;
            };
            let (ia, ib, ix) = (tri[k], tri[(k + 1) % 3], tri[(k + 2) % 3]);
            let na = malla.normales.get(ia as usize).copied().unwrap_or([0.0; 3]);
            let nb = malla.normales.get(ib as usize).copied().unwrap_or([0.0; 3]);
            let mut cadena = vec![ia];
            for (s, pv) in en {
                cadena.push(malla.posiciones.len() as u32);
                malla.posiciones.push(pv);
                malla
                    .normales
                    .push(unitario(suma(por(na, 1.0 - s), por(nb, s))).unwrap_or(na));
            }
            cadena.push(ib);
            if let Some(x) = malla.indices.get_mut(t..t + 3) {
                x.copy_from_slice(&[cadena[0], cadena[1], ix]);
            }
            for w in cadena.windows(2).skip(1) {
                malla.indices.extend_from_slice(&[w[0], w[1], ix]);
            }
            partidos.insert(t);
            cambios += 1;
        }
        if cambios == 0 {
            return;
        }
    }
}

/// Si los lazos de una cara plana (proyectados en su plano) se cortan entre
/// si o a si mismos. Solo se mira hasta unos miles de lados.
fn se_cruzan(lazos: &[Vec<P3>], normal: P3) -> bool {
    let x = crate::acis::perpendicular(normal);
    let y = cruz(normal, x);
    let mut lados: Vec<([f64; 2], [f64; 2])> = Vec::new();
    for l in lazos {
        let n = l.len();
        for i in 0..n {
            let (Some(a), Some(b)) = (l.get(i), l.get((i + 1) % n)) else {
                continue;
            };
            lados.push(([punto(*a, x), punto(*a, y)], [punto(*b, x), punto(*b, y)]));
        }
    }
    if lados.len() > 3000 {
        return false;
    }
    let o = |a: [f64; 2], b: [f64; 2], c: [f64; 2]| {
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    };
    for (i, &(a, b)) in lados.iter().enumerate() {
        for &(c, d) in lados.iter().skip(i + 1) {
            // Los que comparten un extremo no cuentan.
            if a == c || a == d || b == c || b == d {
                continue;
            }
            let (o1, o2, o3, o4) = (o(a, b, c), o(a, b, d), o(c, d, a), o(c, d, b));
            if o1 * o2 < 0.0 && o3 * o4 < 0.0 {
                return true;
            }
        }
    }
    false
}

/// La caja de un modelo sin teselarlo: sus vertices, las curvas de sus
/// aristas y las esferas y toros enteros, con la transformacion de cada
/// cuerpo (holgada: las esquinas de la caja local de todo el modelo).
pub fn caja(m: &Modelo) -> Option<(P3, P3)> {
    let (a, b) = caja_local(m)?;
    let mut lo = [f64::INFINITY; 3];
    let mut hi = [f64::NEG_INFINITY; 3];
    let ident = crate::geom::Matriz::IDENTIDAD;
    let mut con = |t: &crate::geom::Matriz| {
        for k in 0..8 {
            let q = t.punto([
                if k & 1 == 0 { a[0] } else { b[0] },
                if k & 2 == 0 { a[1] } else { b[1] },
                if k & 4 == 0 { a[2] } else { b[2] },
            ]);
            for j in 0..3 {
                lo[j] = lo[j].min(q[j]);
                hi[j] = hi[j].max(q[j]);
            }
        }
    };
    if m.cuerpos.is_empty() {
        con(&ident);
    }
    for c in &m.cuerpos {
        con(c.transformacion.as_ref().unwrap_or(&ident));
    }
    (lo[0] <= hi[0] && lo.iter().chain(&hi).all(|x| x.is_finite())).then_some((lo, hi))
}

/// La caja en las coordenadas locales de los cuerpos.
fn caja_local(m: &Modelo) -> Option<(P3, P3)> {
    let mut a = [f64::INFINITY; 3];
    let mut b = [f64::NEG_INFINITY; 3];
    let mut sumar = |p: P3| {
        if p.iter().all(|x| x.is_finite()) {
            for k in 0..3 {
                a[k] = a[k].min(p[k]);
                b[k] = b[k].max(p[k]);
            }
        }
    };
    for e in &m.aristas {
        sumar(e.inicio);
        sumar(e.fin);
        match &e.curva {
            Curva::Elipse { centro, mayor, .. } => {
                let r = super::superficie::largo(*mayor);
                sumar(suma(*centro, [r, r, r]));
                sumar(resta(*centro, [r, r, r]));
            }
            Curva::Spline(c) => {
                for p in c.polos.iter().take(4096) {
                    sumar(*p);
                }
            }
            _ => {}
        }
    }
    for c in m.cuerpos.iter().flat_map(|c| &c.caras) {
        if !c.lazos.is_empty() {
            continue;
        }
        let (centro, r) = match &c.superficie {
            Superficie::Esfera { centro, radio, .. } => (*centro, radio.abs()),
            Superficie::Toro {
                centro,
                mayor,
                menor,
                ..
            } => (*centro, mayor.abs() + menor.abs()),
            _ => continue,
        };
        sumar(suma(centro, [r, r, r]));
        sumar(resta(centro, [r, r, r]));
    }
    (a[0] <= b[0]).then_some((a, b))
}

/// El tamano del modelo (la diagonal de sus vertices).
pub(crate) fn tamano(m: &Modelo) -> f64 {
    let mut a = [f64::INFINITY; 3];
    let mut b = [f64::NEG_INFINITY; 3];
    let mut sumar = |p: P3| {
        if p.iter().all(|x| x.is_finite()) {
            for k in 0..3 {
                a[k] = a[k].min(p[k]);
                b[k] = b[k].max(p[k]);
            }
        }
    };
    for e in &m.aristas {
        sumar(e.inicio);
        sumar(e.fin);
        // Las aristas cerradas (circulos enteros) no dan tamano por sus
        // vertices: su curva si.
        match &e.curva {
            Curva::Elipse { centro, mayor, .. } => {
                let r = super::superficie::largo(*mayor);
                sumar(suma(*centro, [r, r, r]));
                sumar(resta(*centro, [r, r, r]));
            }
            Curva::Spline(c) => {
                for p in c.polos.iter().take(4096) {
                    sumar(*p);
                }
            }
            _ => {}
        }
    }
    let d = if a[0] <= b[0] { dist(a, b) } else { 0.0 };
    if d > 0.0 && d.is_finite() {
        return d;
    }
    // Sin aristas (esferas, toros enteros): el de sus superficies.
    for c in m.cuerpos.iter().flat_map(|c| &c.caras) {
        let r = match &c.superficie {
            Superficie::Esfera { radio, .. } => radio.abs() * 2.0,
            Superficie::Toro { mayor, menor, .. } => (mayor.abs() + menor.abs()) * 2.0,
            _ => 0.0,
        };
        if r > 0.0 && r.is_finite() {
            return r;
        }
    }
    1.0
}

/// Trocea una arista (de su inicio a su fin) siguiendo su curva.
fn muestrear(a: &Arista, tol: f64, ang: f64) -> Vec<P3> {
    let cerrada = dist(a.inicio, a.fin) < tol * 1e-3;
    let mut r = match &a.curva {
        Curva::Elipse {
            centro,
            eje,
            mayor,
            razon,
        } => (|| {
            let am = super::superficie::largo(*mayor);
            let x = unitario(*mayor)?;
            let y = unitario(cruz(*eje, x))?;
            let b = am * razon;
            let ev = |t: f64| suma(*centro, suma(por(x, am * t.cos()), por(y, b * t.sin())));
            let ang_de = |p: P3| {
                let q = resta(p, *centro);
                (punto(q, y) / b).atan2(punto(q, x) / am)
            };
            let t0 = ang_de(a.inicio);
            let mut t1 = ang_de(a.fin);
            let adelante = !a.invertida;
            if adelante {
                while t1 <= t0 + 1e-12 {
                    t1 += TAU;
                }
                if cerrada {
                    t1 = t0 + TAU;
                }
            } else {
                while t1 >= t0 - 1e-12 {
                    t1 -= TAU;
                }
                if cerrada {
                    t1 = t0 - TAU;
                }
            }
            let n = crate::geom::tramos_arco(am.max(b.abs()), t1 - t0, tol, 4096)
                .max(((t1 - t0).abs() / ang.max(1e-3)).ceil() as usize);
            let n = n.clamp(if cerrada { 3 } else { 1 }, 4096);
            Some(
                (0..=n)
                    .map(|i| ev(t0 + (t1 - t0) * i as f64 / n as f64))
                    .collect::<Vec<P3>>(),
            )
        })(),
        Curva::Spline(c) => {
            let (d0, d1) = c.b.dominio();
            let n0 = (c.polos.len() * 2).clamp(4, 256);
            por_parametro(
                &|t| c.punto(t),
                d0,
                d1,
                a,
                a.invertida == c.invertida,
                tol,
                cerrada,
                n0,
            )
        }
        Curva::SobreSuperficie {
            superficie,
            pcurva,
            invertida,
        } => (|| {
            let s = Sup::de(superficie)?;
            let (d0, d1) = pcurva.b.dominio();
            let ev = |t: f64| -> Option<P3> {
                let q = pcurva.punto(t)?;
                s.eval(q[0], q[1])
            };
            let n0 = (pcurva.polos.len() * 4).clamp(8, 256);
            por_parametro(&ev, d0, d1, a, a.invertida == *invertida, tol, cerrada, n0)
        })(),
        _ => None,
    }
    // Sin curva evaluable: la cuerda entre sus vertices.
    .unwrap_or_else(|| vec![a.inicio, a.fin]);
    // Los extremos exactos (para soldar con las caras vecinas).
    if let Some(p) = r.first_mut() {
        *p = a.inicio;
    }
    if let Some(p) = r.last_mut() {
        *p = a.fin;
    }
    r
}

/// Trocea una curva dada por su parametro entre los dos vertices de la
/// arista (buscando el parametro de cada uno), en el sentido `adelante`.
#[allow(clippy::too_many_arguments)]
fn por_parametro(
    c: &dyn Fn(f64) -> Option<P3>,
    d0: f64,
    d1: f64,
    a: &Arista,
    adelante: bool,
    tol: f64,
    cerrada: bool,
    n0: usize,
) -> Option<Vec<P3>> {
    if !(d1 > d0) {
        return None;
    }
    let cerrada_c = matches!((c(d0), c(d1)), (Some(p), Some(q)) if dist(p, q) < tol * 1e-3);
    let t_de = |p: P3| -> Option<f64> {
        let n = (n0 * 8).clamp(32, 2048);
        let mut mejor = (d0, f64::INFINITY);
        for i in 0..=n {
            let t = d0 + (d1 - d0) * i as f64 / n as f64;
            let d = dist(c(t)?, p);
            if d < mejor.1 {
                mejor = (t, d);
            }
        }
        // Refinar por seccion aurea alrededor.
        let h = (d1 - d0) / n as f64;
        let (mut lo, mut hi) = ((mejor.0 - h).max(d0), (mejor.0 + h).min(d1));
        for _ in 0..40 {
            let m1 = lo + (hi - lo) * 0.382;
            let m2 = lo + (hi - lo) * 0.618;
            if dist(c(m1)?, p) < dist(c(m2)?, p) {
                hi = m2;
            } else {
                lo = m1;
            }
        }
        Some((lo + hi) / 2.0)
    };
    let (t0, mut t1) = (t_de(a.inicio)?, t_de(a.fin)?);
    let per = d1 - d0;
    if cerrada && cerrada_c {
        // Una vuelta entera desde el vertice (que no tiene por que estar en
        // el principio del dominio).
        t1 = if adelante { t0 + per } else { t0 - per };
    } else if cerrada_c {
        if adelante && t1 <= t0 {
            t1 += per;
        } else if !adelante && t1 >= t0 {
            t1 -= per;
        }
    }
    let ev = |t: f64| -> Option<P3> {
        let t = if cerrada_c {
            d0 + (t - d0).rem_euclid(per)
        } else {
            t
        };
        c(t)
    };
    let mut r = Vec::new();
    for i in 0..n0 {
        let a0 = t0 + (t1 - t0) * i as f64 / n0 as f64;
        let a1 = t0 + (t1 - t0) * (i + 1) as f64 / n0 as f64;
        if i == 0 {
            r.push(ev(a0)?);
        }
        partir(&ev, a0, a1, ev(a0)?, ev(a1)?, tol, 0, &mut r);
    }
    Some(r)
}

#[allow(clippy::too_many_arguments)]
fn partir(
    ev: &dyn Fn(f64) -> Option<P3>,
    a: f64,
    b: f64,
    pa: P3,
    pb: P3,
    tol: f64,
    prof: u8,
    r: &mut Vec<P3>,
) {
    let m = (a + b) / 2.0;
    if prof < 10 && r.len() < 20_000 {
        if let Some(pm) = ev(m) {
            let medio = por(suma(pa, pb), 0.5);
            if dist(pm, medio) > tol {
                partir(ev, a, m, pa, pm, tol, prof + 1, r);
                partir(ev, m, b, pm, pb, tol, prof + 1, r);
                return;
            }
        }
    }
    r.push(pb);
}

/// Los puntos de un lazo en orden (sin repetir el primero al final).
fn lazo(
    m: &Modelo,
    l: &[crate::acis::Coarista],
    tol: f64,
    ang: f64,
    muestras: &mut HashMap<usize, Vec<P3>>,
) -> Vec<P3> {
    let mut r: Vec<P3> = Vec::new();
    for c in l {
        let Some(a) = m.aristas.get(c.arista) else {
            continue;
        };
        let pts = muestras
            .entry(c.arista)
            .or_insert_with(|| muestrear(a, tol, ang));
        let mut trozo: Vec<P3> = pts.clone();
        if c.invertida {
            trozo.reverse();
        }
        for p in trozo {
            if r.last() != Some(&p) {
                r.push(p);
            }
        }
    }
    if r.len() > 1 && r.first() == r.last() {
        r.pop();
    }
    r
}

/// La normal de Newell de un lazo (su area con signo).
fn newell(p: &[P3]) -> P3 {
    let mut n = [0.0; 3];
    for i in 0..p.len() {
        let (Some(a), Some(b)) = (p.get(i), p.get((i + 1) % p.len())) else {
            continue;
        };
        n[0] += (a[1] - b[1]) * (a[2] + b[2]);
        n[1] += (a[2] - b[2]) * (a[0] + b[0]);
        n[2] += (a[0] - b[0]) * (a[1] + b[1]);
    }
    n
}

/// Una cara plana (o sin superficie: sobre el plano de sus lazos).
/// Con `rectas` (todas sus aristas lo son) un lazo que se corta a si mismo
/// se parte en sus lazos simples.
fn plana(cara: &Cara, lazos: &[Vec<P3>], rectas: bool, malla: &mut Malla) -> bool {
    let (origen, mut normal) = match &cara.superficie {
        Superficie::Plano { origen, normal, .. } => (*origen, *normal),
        _ => {
            let Some(n) = lazos
                .iter()
                .max_by(|a, b| {
                    super::superficie::largo(newell(a))
                        .total_cmp(&super::superficie::largo(newell(b)))
                })
                .and_then(|l| unitario(newell(l)))
            else {
                return false;
            };
            let o = lazos
                .first()
                .and_then(|l| l.first())
                .copied()
                .unwrap_or([0.0; 3]);
            (o, n)
        }
    };
    if lazos.is_empty() {
        return false;
    }
    if cara.invertida {
        normal = por(normal, -1.0);
    }
    let x = crate::acis::perpendicular(normal);
    let y = cruz(normal, x);
    let mut pts2: Vec<Q> = Vec::new();
    let mut pts3: Vec<P3> = Vec::new();
    let mut contornos = Vec::new();
    for l in lazos {
        let mut c = Vec::with_capacity(l.len());
        for p in l {
            let d = resta(*p, origen);
            c.push(pts2.len() as u32);
            pts2.push([punto(d, x), punto(d, y)]);
            pts3.push(*p);
        }
        contornos.push(c);
    }
    // Un lazo que se corta a si mismo (en ocho) no tiene interior: se parte
    // en sus lazos simples, con los puntos de cruce en el plano, y se
    // rellena cada uno.
    // Solo si el cruce es de verdad (los dos lados con area): las cuerdas
    // de dos arcos casi pegados tambien se cruzan, por una astilla, y
    // partirlas pondria puntos que la cara vecina no tiene.
    let mut partidos: Vec<Vec<u32>> = Vec::new();
    let mut alguno = false;
    for c in contornos.iter().filter(|_| rectas) {
        let n_antes = pts2.len();
        let area = |pts: &[Q], l: &[u32]| -> f64 {
            let mut a = 0.0;
            for k in 0..l.len() {
                let g = |i: usize| {
                    l.get(i % l.len())
                        .and_then(|&j| pts.get(j as usize))
                        .copied()
                        .unwrap_or([0.0, 0.0])
                };
                let (p, q) = (g(k), g(k + 1));
                a += p[0] * q[1] - q[0] * p[1];
            }
            a.abs()
        };
        match super::triangular::partir_cruces(&mut pts2, c) {
            Some(l)
                if {
                    let total: f64 = l.iter().map(|x| area(&pts2, x)).sum();
                    let menor = l
                        .iter()
                        .map(|x| area(&pts2, x))
                        .fold(f64::INFINITY, f64::min);
                    l.len() >= 2 && menor > total * 1e-3
                } =>
            {
                alguno = true;
                partidos.extend(l);
            }
            _ => {
                pts2.truncate(n_antes);
                partidos.push(c.clone());
            }
        }
    }
    for q in pts2.iter().skip(pts3.len()) {
        pts3.push(suma(origen, suma(por(x, q[0]), por(y, q[1]))));
    }
    if !rectas {
        partidos.clone_from(&contornos);
    }
    let tris = if alguno {
        // Cada lazo simple por separado (ya no hay exterior y agujeros).
        partidos
            .iter()
            .flat_map(|l| triangular(&pts2, std::slice::from_ref(l), &[], false))
            .collect()
    } else {
        triangular(&pts2, &contornos, &[], false)
    };
    if tris.is_empty() {
        return false;
    }
    let base = malla.posiciones.len() as u32;
    malla.posiciones.extend_from_slice(&pts3);
    malla
        .normales
        .extend(std::iter::repeat(normal).take(pts3.len()));
    for t in tris {
        // En (x, y) antihorario es la normal: ya va bien.
        malla
            .indices
            .extend_from_slice(&[base + t[0], base + t[1], base + t[2]]);
    }
    malla.dos_caras |= cara.doble;
    true
}

/// Una cara de una superficie que no se sabe evaluar (un redondeo de
/// vertice, una procedural sin aproximacion guardada): una **membrana**
/// tendida entre sus lazos. Se triangula en el plano que mejor los ajusta,
/// con puntos dentro, y esos puntos se relajan (cada uno, a la media de sus
/// vecinos) hasta quedar como una pompa sujeta al borde: pasa por las
/// aristas exactas y no es plana, aunque no es la superficie verdadera.
/// `false` si el borde ya es plano (basta [`plana`]) o no sale.
fn membrana(cara: &Cara, lazos: &[Vec<P3>], tol: f64, malla: &mut Malla) -> bool {
    let Some(mut normal) = lazos
        .iter()
        .max_by(|a, b| {
            super::superficie::largo(newell(a)).total_cmp(&super::superficie::largo(newell(b)))
        })
        .and_then(|l| unitario(newell(l)))
    else {
        return false;
    };
    let n_pts: usize = lazos.iter().map(Vec::len).sum();
    if !(3..=20_000).contains(&n_pts) {
        return false;
    }
    let origen = por(
        lazos.iter().flatten().fold([0.0; 3], |s, p| suma(s, *p)),
        1.0 / n_pts as f64,
    );
    // Cuanto se sale el borde de su plano: si casi nada, es plana.
    let alabeo = lazos
        .iter()
        .flatten()
        .fold(0.0f64, |m, p| m.max(punto(resta(*p, origen), normal).abs()));
    if !(alabeo > tol * 2.0) {
        return false;
    }
    if cara.invertida {
        normal = por(normal, -1.0);
    }
    let x = crate::acis::perpendicular(normal);
    let y = cruz(normal, x);
    let contornos: Vec<Vec<Pt>> = lazos
        .iter()
        .map(|l| {
            l.iter()
                .map(|p| {
                    let d = resta(*p, origen);
                    Pt {
                        uv: [punto(d, x), punto(d, y)],
                        p: *p,
                    }
                })
                .collect()
        })
        .collect();
    let mut pts: Vec<Pt> = Vec::new();
    let mut idx: Vec<Vec<u32>> = Vec::new();
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for c in &contornos {
        let mut v = Vec::with_capacity(c.len());
        for q in c {
            v.push(pts.len() as u32);
            pts.push(*q);
            for k in 0..2 {
                lo[k] = lo[k].min(q.uv[k]);
                hi[k] = hi[k].max(q.uv[k]);
            }
        }
        idx.push(v);
    }
    let n_borde = pts.len();
    let mut q: Vec<Q> = pts.iter().map(|p| p.uv).collect();
    let paso = ((hi[0] - lo[0]).max(hi[1] - lo[1]) / 14.0).max(tol);
    let en_plano = |uv: [f64; 2]| Some(suma(origen, suma(por(x, uv[0]), por(y, uv[1]))));
    let interiores = rejilla(
        &contornos,
        [paso, paso],
        [1.0, 1.0],
        &mut pts,
        &mut q,
        &en_plano,
        20_000,
    );
    if interiores.is_empty() {
        return false;
    }
    let tris = triangular(&q, &idx, &interiores, true);
    if tris.is_empty() {
        return false;
    }
    // Los vecinos de cada punto de dentro.
    let mut vecinos: Vec<Vec<u32>> = vec![Vec::new(); pts.len()];
    for t in &tris {
        for k in 0..3 {
            let (a, b) = (t[k], t[(k + 1) % 3]);
            for (u, w) in [(a, b), (b, a)] {
                if let Some(l) = vecinos.get_mut(u as usize) {
                    if u as usize >= n_borde && !l.contains(&w) {
                        l.push(w);
                    }
                }
            }
        }
    }
    for _ in 0..80 {
        for i in n_borde..pts.len() {
            let Some(l) = vecinos.get(i) else { continue };
            if l.is_empty() {
                continue;
            }
            let s = l.iter().fold([0.0; 3], |s, &j| {
                suma(s, pts.get(j as usize).map_or([0.0; 3], |p| p.p))
            });
            let m = por(s, 1.0 / l.len() as f64);
            if let Some(p) = pts.get_mut(i) {
                p.p = m;
            }
        }
    }
    // Normales: la suma de las de los triangulos de cada punto.
    let mut normales = vec![[0.0f64; 3]; pts.len()];
    for t in &tris {
        let g = |k: usize| pts.get(t[k] as usize).map_or([0.0; 3], |p| p.p);
        let nt = cruz(resta(g(1), g(0)), resta(g(2), g(0)));
        for &i in t {
            if let Some(nn) = normales.get_mut(i as usize) {
                *nn = suma(*nn, nt);
            }
        }
    }
    let base = malla.posiciones.len() as u32;
    for (p, nn) in pts.iter().zip(&normales) {
        malla.posiciones.push(p.p);
        malla.normales.push(unitario(*nn).unwrap_or(normal));
    }
    for t in tris {
        malla
            .indices
            .extend_from_slice(&[base + t[0], base + t[1], base + t[2]]);
    }
    malla.dos_caras |= cara.doble;
    true
}

/// Un punto del dominio: (u, v) y su punto 3D (los del borde, los de la
/// arista; los de dentro, los de la superficie).
#[derive(Clone, Copy)]
struct Pt {
    uv: [f64; 2],
    p: P3,
}

/// Una cara curva: en (u, v).
fn curva(cara: &Cara, s: &Sup, lazos: &[Vec<P3>], tol: f64, ang: f64, malla: &mut Malla) -> bool {
    let per = s.periodo();
    let dom = s.dominio();
    let eps = tol * 1e-2;
    // 1. Cada lazo a (u, v), desenvuelto.
    let mut anillos: Vec<(Vec<Pt>, [i64; 2])> = Vec::new();
    for l in lazos {
        let mut v: Vec<Pt> = Vec::with_capacity(l.len() + 4);
        let mut guia: Option<[f64; 2]> = None;
        let n = l.len();
        // Los puntos en un polo toman la u de sus vecinos.
        let polo: Vec<Option<f64>> = l.iter().map(|p| s.en_polo(*p, eps.max(1e-9))).collect();
        let mut crudo: Vec<Option<[f64; 2]>> = Vec::with_capacity(n);
        for (k, p) in l.iter().enumerate() {
            if polo.get(k).copied().flatten().is_some() {
                crudo.push(None);
                continue;
            }
            let x = s.inversa(*p, guia);
            if x.is_some() {
                guia = x;
            }
            crudo.push(x);
        }
        if crudo.iter().all(Option::is_none) {
            continue;
        }
        // Desenvolver lo regular.
        let mut prev: Option<[f64; 2]> = None;
        let mut desenv: Vec<Option<[f64; 2]>> = Vec::with_capacity(n);
        for x in &crudo {
            let Some(mut x) = *x else {
                desenv.push(None);
                continue;
            };
            if let Some(q) = prev {
                for d in 0..2 {
                    if let Some(pp) = per[d] {
                        x[d] += ((q[d] - x[d]) / pp).round() * pp;
                    }
                }
            }
            prev = Some(x);
            desenv.push(Some(x));
        }
        // Cuanto da la vuelta.
        let primero = desenv.iter().flatten().next().copied();
        let ultimo = desenv.iter().flatten().last().copied();
        let mut vueltas = [0i64; 2];
        if let (Some(a), Some(b)) = (primero, ultimo) {
            for d in 0..2 {
                if let Some(pp) = per[d] {
                    let mut c = a[d];
                    c += ((b[d] - c) / pp).round() * pp;
                    vueltas[d] = ((c - a[d]) / pp).round() as i64;
                }
            }
        }
        for k in 0..n {
            let Some(p) = l.get(k).copied() else { continue };
            match desenv.get(k).copied().flatten() {
                Some(uv) => v.push(Pt { uv, p }),
                None => {
                    // Polo: dos puntos, con la u del anterior y del siguiente.
                    let vp = polo.get(k).copied().flatten().unwrap_or(0.0);
                    let ant = (1..n).find_map(|j| desenv.get((k + n - j) % n).copied().flatten());
                    let sig = (1..n).find_map(|j| desenv.get((k + j) % n).copied().flatten());
                    let (Some(a), Some(b)) = (ant, sig) else {
                        continue;
                    };
                    let mut ub = b[0];
                    if let Some(pp) = per[0] {
                        ub += ((a[0] - ub) / pp).round() * pp;
                        // Si el polo esta entre dos vueltas (b viene tras el
                        // cierre), se respeta la direccion del lazo.
                    }
                    v.push(Pt { uv: [a[0], vp], p });
                    if (ub - a[0]).abs() > 1e-12 {
                        v.push(Pt { uv: [ub, vp], p });
                    }
                }
            }
        }
        if v.len() >= 2 {
            anillos.push((v, vueltas));
        }
    }
    // 2. El dominio: anillos cerrados en (u, v) y los que dan la vuelta.
    type Anillos = Vec<(Vec<Pt>, [i64; 2])>;
    let (mut cerrados, mut vuelta): (Anillos, Anillos) =
        anillos.into_iter().partition(|(_, k)| *k == [0, 0]);
    let mut contornos: Vec<Vec<Pt>> = Vec::new();
    let mut paso = s.pasos(tol, ang, 0.0);
    // Direccion de las vueltas: si alguno da la vuelta en v (y no en u),
    // se trabaja con u y v cambiados.
    let cambiar = vuelta.iter().any(|(_, k)| k[0] == 0 && k[1] != 0);
    if cambiar {
        for (a, k) in vuelta.iter_mut().chain(cerrados.iter_mut()) {
            for p in a.iter_mut() {
                p.uv.swap(0, 1);
            }
            k.swap(0, 1);
        }
    }
    let (pu, dv0, dv1) = if cambiar {
        (per[1], dom[0], dom[1])
    } else {
        (per[0], dom[2], dom[3])
    };
    let paso_u = if cambiar { paso[1] } else { paso[0] };
    let paso_v = if cambiar { paso[0] } else { paso[1] };
    let a_uv = |uv: [f64; 2]| if cambiar { [uv[1], uv[0]] } else { uv };
    let ev = |uv: [f64; 2]| s.eval(a_uv(uv)[0], a_uv(uv)[1]);
    let seg = |a: [f64; 2], b: [f64; 2], c: &mut Vec<Pt>| {
        // Puntos de la superficie entre a y b (sin a; con b).
        let l = ((b[0] - a[0]) / paso_u)
            .abs()
            .max(((b[1] - a[1]) / paso_v).abs());
        let n = (l.ceil() as usize).clamp(1, 512);
        for i in 1..=n {
            let f = i as f64 / n as f64;
            let uv = [a[0] + (b[0] - a[0]) * f, a[1] + (b[1] - a[1]) * f];
            if let Some(p) = ev(uv) {
                c.push(Pt { uv, p });
            }
        }
    };
    if vuelta.iter().any(|(_, k)| k[0] != 0 && k[1] != 0) {
        return false;
    }
    let mut ventana: Option<f64> = None;
    if let Some(p) = pu {
        if !vuelta.is_empty() {
            // El sentido de (u, v) frente a la normal de la cara: los lazos
            // van antihorarios vistos desde fuera, asi que con `o > 0` el
            // que avanza en u deja la cara por encima (es un borde de abajo).
            let o = {
                let x = vuelta.first().and_then(|a| a.0.first()).map(|x| x.uv);
                let x = x.unwrap_or([0.0, 0.0]);
                let h = 1e-5;
                let n_par = match (
                    ev([x[0] + h, x[1]]),
                    ev([x[0] - h, x[1]]),
                    ev([x[0], x[1] + h]),
                    ev([x[0], x[1] - h]),
                ) {
                    (Some(a), Some(b), Some(c), Some(d)) => cruz(resta(a, b), resta(c, d)),
                    _ => [0.0; 3],
                };
                let uvo = a_uv(x);
                let ns = s.normal(uvo[0], uvo[1]).unwrap_or([0.0; 3]);
                let sig = if punto(n_par, ns) < 0.0 { -1.0 } else { 1.0 };
                sig * if cara.invertida { -1.0 } else { 1.0 }
            };
            let u0 = vuelta
                .first()
                .and_then(|a| a.0.first())
                .map(|x| x.uv[0])
                .unwrap_or(0.0);
            ventana = Some(u0);
            let vmed = |a: &Vec<Pt>| a.iter().map(|x| x.uv[1]).sum::<f64>() / a.len().max(1) as f64;
            let mut abajo: Vec<Vec<Pt>> = Vec::new();
            let mut arriba: Vec<Vec<Pt>> = Vec::new();
            let mut cortados: Vec<(Vec<Pt>, bool)> = vuelta
                .iter()
                .map(|(a, k)| (cortar_en(a, u0, p, k[0] > 0), k[0] > 0))
                .collect();
            cortados.sort_by(|a, b| vmed(&a.0).total_cmp(&vmed(&b.0)));
            // Con lazos en los dos sentidos, el de mas abajo dice cual es el
            // sentido de los bordes de abajo; si no, el de la normal.
            let hay_dos = cortados.iter().any(|x| x.1) && cortados.iter().any(|x| !x.1);
            // Si v tambien es periodica (toro), el orden en v no dice nada:
            // manda la normal.
            let pv = if cambiar { per[0] } else { per[1] };
            let sube_abajo = match cortados.first() {
                Some(x) if hay_dos && pv.is_none() => x.1,
                _ => o > 0.0,
            };
            for (c, sube) in cortados {
                if sube == sube_abajo {
                    abajo.push(c);
                } else {
                    arriba.push(c);
                }
            }
            abajo.sort_by(|a, b| vmed(a).total_cmp(&vmed(b)));
            arriba.sort_by(|a, b| vmed(a).total_cmp(&vmed(b)));
            let polo = |arr: bool| -> f64 {
                match s {
                    Sup::Cono { a, t, .. } if t.abs() > 1e-12 => -a / t,
                    _ => {
                        if arr {
                            dv1
                        } else {
                            dv0
                        }
                    }
                }
            };
            let mut usados = vec![false; arriba.len()];
            for b in &abajo {
                let vb = vmed(b);
                // Con v periodica, cada borde de arriba se pone justo encima.
                if let Some(pv) = pv {
                    for t in arriba.iter_mut() {
                        let k = ((vb - vmed(t)) / pv).floor() + 1.0;
                        for x in t.iter_mut() {
                            x.uv[1] += k * pv;
                        }
                    }
                }
                let pareja = arriba
                    .iter()
                    .enumerate()
                    .filter(|(i, t)| !usados.get(*i).copied().unwrap_or(true) && vmed(t) > vb)
                    .min_by(|x, y| vmed(x.1).total_cmp(&vmed(y.1)))
                    .map(|x| x.0);
                let (Some(ini_b), Some(fin_b)) = (b.first().map(|x| x.uv), b.last().map(|x| x.uv))
                else {
                    continue;
                };
                let mut c: Vec<Pt> = b.clone();
                match pareja.and_then(|i| arriba.get(i).map(|t| (i, t))) {
                    Some((i, t)) => {
                        if let Some(u) = usados.get_mut(i) {
                            *u = true;
                        }
                        let (Some(ini_t), Some(fin_t)) =
                            (t.first().map(|x| x.uv), t.last().map(|x| x.uv))
                        else {
                            continue;
                        };
                        seg(fin_b, ini_t, &mut c);
                        c.pop();
                        c.extend_from_slice(t);
                        seg(fin_t, ini_b, &mut c);
                        c.pop();
                    }
                    None => {
                        let vp = polo(true);
                        seg(fin_b, [fin_b[0], vp], &mut c);
                        seg([fin_b[0], vp], [ini_b[0], vp], &mut c);
                        seg([ini_b[0], vp], ini_b, &mut c);
                        c.pop();
                    }
                }
                contornos.push(c);
            }
            for (i, t) in arriba.iter().enumerate() {
                if usados.get(i).copied().unwrap_or(true) {
                    continue;
                }
                let (Some(ini), Some(fin)) = (t.first().map(|x| x.uv), t.last().map(|x| x.uv))
                else {
                    continue;
                };
                let vp = polo(false);
                let mut c = t.clone();
                seg(fin, [fin[0], vp], &mut c);
                seg([fin[0], vp], [ini[0], vp], &mut c);
                seg([ini[0], vp], ini, &mut c);
                c.pop();
                contornos.push(c);
            }
        }
    }
    if contornos.is_empty() && cerrados.is_empty() {
        // Cara sin lazos: el dominio entero (esferas y toros completos).
        let ok = matches!(s, Sup::Esfera { .. } | Sup::Toro { .. }) && lazos.is_empty();
        if !ok {
            return false;
        }
        let d = dom;
        let mut c = Vec::new();
        let esquinas = [[d[0], d[2]], [d[1], d[2]], [d[1], d[3]], [d[0], d[3]]];
        if let Some(p) = ev(esquinas[0]) {
            c.push(Pt { uv: esquinas[0], p });
        }
        for k in 0..4 {
            if let (Some(a), Some(b)) = (esquinas.get(k), esquinas.get((k + 1) % 4)) {
                seg(*a, *b, &mut c);
            }
        }
        c.pop();
        contornos.push(c);
        ventana = Some(d[0]);
    }
    // Los cerrados: a la ventana del dominio (o al lado del mayor).
    let ref_u = ventana.map(|u0| u0 + pu.unwrap_or(0.0) / 2.0).or_else(|| {
        cerrados
            .iter()
            .max_by(|a, b| area_uv(&a.0).abs().total_cmp(&area_uv(&b.0).abs()))
            .map(|a| media_u(&a.0))
    });
    for (a, _) in &mut cerrados {
        if let (Some(p), Some(r)) = (pu, ref_u) {
            let k = ((r - media_u(a)) / p).round() * p;
            for x in a.iter_mut() {
                x.uv[0] += k;
            }
        }
    }
    contornos.extend(cerrados.into_iter().map(|(a, _)| a));
    // 3. Escala de (u, v) y puntos interiores.
    let vmed = match s {
        // En un cono, la escala de u es la del radio mayor del dominio (no
        // la media: los puntos del apice la llevarian a cero).
        Sup::Cono { a, t, .. } if !cambiar => contornos
            .iter()
            .flatten()
            .map(|x| x.uv[1])
            .max_by(|p, q| (1.0 + p * t / a).abs().total_cmp(&(1.0 + q * t / a).abs()))
            .unwrap_or(0.0),
        _ => {
            let (s_, n) = contornos
                .iter()
                .flatten()
                .fold((0.0, 0.0), |(s, n), x| (s + x.uv[1], n + 1.0));
            if n > 0.0 {
                s_ / n
            } else {
                0.0
            }
        }
    };
    let met = s.metrica(if cambiar { 0.0 } else { vmed });
    let met = if cambiar { [met[1], met[0]] } else { met };
    paso = s.pasos(tol, ang, if cambiar { 0.0 } else { vmed });
    let mut paso = if cambiar { [paso[1], paso[0]] } else { paso };
    // En conos y cilindros (rectos a lo largo de v) bastan unas filas.
    if matches!(s, Sup::Cono { .. }) && !cambiar {
        let (v0, v1) = contornos
            .iter()
            .flatten()
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), x| {
                (a.min(x.uv[1]), b.max(x.uv[1]))
            });
        if v1 > v0 {
            paso[1] = paso[1].max((v1 - v0) / 12.0);
        }
    }
    let mut pts: Vec<Pt> = Vec::new();
    let mut idx: Vec<Vec<u32>> = Vec::new();
    for c in &contornos {
        let mut v = Vec::with_capacity(c.len());
        for x in c {
            v.push(pts.len() as u32);
            pts.push(*x);
        }
        idx.push(v);
    }
    let escala = |uv: [f64; 2]| -> Q { [uv[0] * met[0], uv[1] * met[1]] };
    let mut q: Vec<Q> = pts.iter().map(|x| escala(x.uv)).collect();
    let n_borde = pts.len();
    let interiores = rejilla(&contornos, paso, met, &mut pts, &mut q, &ev, 200_000);
    let tris = triangular(&q, &idx, &interiores, true);
    if tris.is_empty() {
        return false;
    }
    let _ = n_borde;
    // 4. A la malla: normales de la superficie con el sentido de la cara.
    let signo = if cara.invertida { -1.0 } else { 1.0 };
    let base = malla.posiciones.len() as u32;
    for x in &pts {
        let uv = a_uv(x.uv);
        let n = s.normal(uv[0], uv[1]).unwrap_or([0.0, 0.0, 1.0]);
        malla.posiciones.push(x.p);
        malla.normales.push(por(n, signo));
    }
    // Todos los triangulos van antihorarios en (u, v): su sentido en 3D es
    // el mismo para toda la cara (salvo pliegues), asi que se decide por
    // mayoria y se aplica a todos (si no, un pliegue abre la malla).
    // Los triangulos degenerados (dos vertices en un polo, que en (u, v)
    // eran distintos) no se dibujan ni votan.
    let normales_t: Vec<(Option<[u32; 3]>, P3)> = tris
        .iter()
        .map(|t| {
            match (
                pts.get(t[0] as usize),
                pts.get(t[1] as usize),
                pts.get(t[2] as usize),
            ) {
                (Some(a), Some(b), Some(c)) => (Some(*t), cruz(resta(b.p, a.p), resta(c.p, a.p))),
                _ => (None, [0.0; 3]),
            }
        })
        .collect();
    let max_area = normales_t
        .iter()
        .map(|x| super::superficie::largo(x.1))
        .fold(0.0f64, f64::max);
    let mut votos = 0.0;
    let mut buenos: Vec<[u32; 3]> = Vec::with_capacity(tris.len());
    for (t, nt) in normales_t {
        let Some(t) = t else { continue };
        if !(super::superficie::largo(nt) > max_area * 1e-10) {
            continue;
        }
        let nm = malla
            .normales
            .get((base + t[0]) as usize)
            .copied()
            .unwrap_or([0.0; 3]);
        votos += punto(nt, nm).signum();
        buenos.push(t);
    }
    for t in buenos {
        let tri = if votos >= 0.0 {
            [t[0], t[1], t[2]]
        } else {
            [t[0], t[2], t[1]]
        };
        malla
            .indices
            .extend_from_slice(&[base + tri[0], base + tri[1], base + tri[2]]);
    }
    malla.dos_caras |= cara.doble;
    true
}

fn media_u(a: &[Pt]) -> f64 {
    a.iter().map(|x| x.uv[0]).sum::<f64>() / a.len().max(1) as f64
}

fn area_uv(a: &[Pt]) -> f64 {
    let mut s = 0.0;
    for i in 0..a.len() {
        let (Some(p), Some(q)) = (a.get(i), a.get((i + 1) % a.len())) else {
            continue;
        };
        s += p.uv[0] * q.uv[1] - q.uv[0] * p.uv[1];
    }
    s / 2.0
}

/// Un anillo que da una vuelta en u, cortado para que empiece en `u0`
/// (mas un multiplo del periodo) y acabe una vuelta despues. El punto del
/// corte se interpola en 3D sobre el anillo (para no abrir grietas).
fn cortar_en(a: &[Pt], u0: f64, p: f64, sube: bool) -> Vec<Pt> {
    let n = a.len();
    // El anillo extendido una vuelta y media para encontrar el cruce.
    let mut ext: Vec<Pt> = Vec::with_capacity(2 * n + 1);
    let paso = if sube { p } else { -p };
    for k in 0..2 {
        for x in a {
            let mut y = *x;
            y.uv[0] += paso * k as f64;
            ext.push(y);
        }
    }
    if let Some(x) = a.first() {
        let mut y = *x;
        y.uv[0] += 2.0 * paso;
        ext.push(y);
    }
    let base = a.first().map(|x| x.uv[0]).unwrap_or(u0);
    // El objetivo: u0 + k·p dentro de la primera vuelta.
    let mut t = u0 + ((base - u0) / p).ceil() * p;
    if !sube {
        t = u0 + ((base - u0) / p).floor() * p;
    }
    let cruza = |x: f64, y: f64| {
        if sube {
            x <= t && t < y
        } else {
            x >= t && t > y
        }
    };
    let mut ini = None;
    for i in 0..ext.len().saturating_sub(1) {
        let (Some(x), Some(y)) = (ext.get(i), ext.get(i + 1)) else {
            continue;
        };
        if cruza(x.uv[0], y.uv[0]) {
            ini = Some(i);
            break;
        }
    }
    let Some(i) = ini else { return a.to_vec() };
    let interp = |x: &Pt, y: &Pt, u: f64| -> Pt {
        let d = y.uv[0] - x.uv[0];
        let f = if d.abs() > 1e-300 {
            ((u - x.uv[0]) / d).clamp(0.0, 1.0)
        } else {
            0.0
        };
        Pt {
            uv: [u, x.uv[1] + (y.uv[1] - x.uv[1]) * f],
            p: suma(x.p, por(resta(y.p, x.p), f)),
        }
    };
    let (Some(x), Some(y)) = (ext.get(i), ext.get(i + 1)) else {
        return a.to_vec();
    };
    let mut r = vec![interp(x, y, t)];
    let fin = t + paso;
    let mut j = i + 1;
    while let Some(z) = ext.get(j) {
        let pasado = if sube { z.uv[0] >= fin } else { z.uv[0] <= fin };
        if pasado {
            if let Some(w) = ext.get(j - 1) {
                r.push(interp(w, z, fin));
            }
            break;
        }
        if r.last().map(|l| l.uv) != Some(z.uv) {
            r.push(*z);
        }
        j += 1;
        if r.len() > 4 * n + 8 {
            break;
        }
    }
    // Normalizar al intervalo [u0, u0 + p].
    let k = ((u0
        - r.first()
            .map(|x| x.uv[0])
            .unwrap_or(u0)
            .min(r.last().map(|x| x.uv[0]).unwrap_or(u0)))
        / p)
        .round()
        * p;
    for x in &mut r {
        x.uv[0] += k;
    }
    r
}

/// Puntos de una rejilla dentro del dominio (y no pegados al borde).
fn rejilla(
    contornos: &[Vec<Pt>],
    paso: [f64; 2],
    met: [f64; 2],
    pts: &mut Vec<Pt>,
    q: &mut Vec<Q>,
    ev: &dyn Fn([f64; 2]) -> Option<P3>,
    tope: usize,
) -> Vec<u32> {
    let mut r = Vec::new();
    let mut a = [f64::INFINITY; 2];
    let mut b = [f64::NEG_INFINITY; 2];
    for x in contornos.iter().flatten() {
        for k in 0..2 {
            a[k] = a[k].min(x.uv[k]);
            b[k] = b[k].max(x.uv[k]);
        }
    }
    if !(a[0] < b[0] && a[1] < b[1]) || !(paso[0] > 0.0 && paso[1] > 0.0) {
        return r;
    }
    let nu = ((b[0] - a[0]) / paso[0]).ceil() as usize;
    let nv = ((b[1] - a[1]) / paso[1]).ceil() as usize;
    if nu < 2 && nv < 2 {
        return r;
    }
    let (nu, nv) = (nu.clamp(1, 2048), nv.clamp(1, 2048));
    let du = (b[0] - a[0]) / nu as f64;
    let dv = (b[1] - a[1]) / nv as f64;
    // Los lados de los contornos, escalados.
    let mut lados: Vec<(Q, Q)> = Vec::new();
    for c in contornos {
        for i in 0..c.len() {
            if let (Some(x), Some(y)) = (c.get(i), c.get((i + 1) % c.len())) {
                lados.push((
                    [x.uv[0] * met[0], x.uv[1] * met[1]],
                    [y.uv[0] * met[0], y.uv[1] * met[1]],
                ));
            }
        }
    }
    // Lados por fila de la rejilla (para no mirarlos todos).
    let mut por_fila: Vec<Vec<usize>> = vec![Vec::new(); nv + 1];
    for (k, (x, y)) in lados.iter().enumerate() {
        let v0 = (x[1].min(y[1]) / met[1] - a[1]) / dv;
        let v1 = (x[1].max(y[1]) / met[1] - a[1]) / dv;
        let f0 = (v0.floor().max(0.0) as usize).saturating_sub(1);
        let f1 = (v1.ceil().max(0.0) as usize + 1).min(nv);
        for f in f0..=f1 {
            if let Some(l) = por_fila.get_mut(f) {
                l.push(k);
            }
        }
    }
    let margen = 0.35 * (du * met[0]).min(dv * met[1]);
    let margen2 = margen * margen;
    for j in 1..nv {
        let v = a[1] + dv * j as f64;
        let vs = v * met[1];
        // Cruces de la fila con los lados (par-impar).
        let mut xs: Vec<f64> = Vec::new();
        for &k in por_fila.get(j).map_or(&[][..], |l| l) {
            let Some((p, q2)) = lados.get(k) else {
                continue;
            };
            if (p[1] > vs) != (q2[1] > vs) {
                xs.push(p[0] + (q2[0] - p[0]) * (vs - p[1]) / (q2[1] - p[1]));
            }
        }
        xs.sort_by(f64::total_cmp);
        for i in 1..nu {
            let u = a[0] + du * i as f64;
            let us = u * met[0];
            let n_izq = xs.iter().filter(|&&x| x < us).count();
            if n_izq % 2 == 0 {
                continue;
            }
            let cerca = [j.saturating_sub(1), j, (j + 1).min(nv)].iter().any(|&f| {
                por_fila.get(f).is_some_and(|l| {
                    l.iter().any(|&k| {
                        lados
                            .get(k)
                            .is_some_and(|(x, y)| dist2_segmento([us, vs], *x, *y) < margen2)
                    })
                })
            });
            if cerca {
                continue;
            }
            let Some(p) = ev([u, v]) else { continue };
            r.push(pts.len() as u32);
            pts.push(Pt { uv: [u, v], p });
            q.push([us, vs]);
            if r.len() >= tope {
                return r;
            }
        }
    }
    r
}
