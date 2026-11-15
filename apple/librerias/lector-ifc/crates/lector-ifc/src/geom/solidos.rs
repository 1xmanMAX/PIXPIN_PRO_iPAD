//! Los solidos: extrusiones, revoluciones, tubos (`IfcSweptDiskSolid`),
//! primitivas CSG, b-reps de caras planas y conjuntos de caras teselados.

use std::collections::HashMap;
use std::f64::consts::TAU;

use super::Lector;
use super::malla::Constructor;
use super::mat::{self, V2, V3};
use super::perfiles::Region;
use super::triangular;
use crate::step::Valor;

/// Area con signo de un anillo 2D.
fn area(p: &[V2]) -> f64 {
    let mut s = 0.0;
    for k in 0..p.len() {
        let (a, b) = (p[k], p[(k + 1) % p.len()]);
        s += a[0] * b[1] - b[0] * a[1];
    }
    s * 0.5
}

/// Volumen con signo de una malla cerrada (positivo si las caras miran afuera).
pub(crate) fn volumen(c: &Constructor) -> f64 {
    let o = c.p.first().copied().unwrap_or([0.0; 3]);
    c.t.iter()
        .map(|t| {
            let a = mat::resta(c.p[t[0] as usize], o);
            let b = mat::resta(c.p[t[1] as usize], o);
            let d = mat::resta(c.p[t[2] as usize], o);
            mat::punto(a, mat::cruz(b, d))
        })
        .sum::<f64>()
        / 6.0
}

/// Si el solido cerrado quedo del reves, se da vuelta.
pub(crate) fn hacia_afuera(c: &mut Constructor) {
    if volumen(c) < 0.0 {
        c.invertir();
    }
}

/// Orienta las caras de un b-rep de forma coherente: dos triangulos que
/// comparten una arista deben recorrerla en sentidos opuestos. Algunos
/// exportadores dejan caras al reves, y una booleana con un solido asi
/// recorta mal. Despues, cada pieza conexa se pone mirando afuera.
/// Devuelve si el solido parece cerrado (cada arista con dos caras).
pub(crate) fn orientar(c: &mut Constructor) -> bool {
    let n = c.t.len();
    if n == 0 {
        return false;
    }
    // Vertices soldados por posicion (exacta: las caras comparten puntos).
    let mut id: super::dispersion::Mapa<[u64; 3], u32> = super::dispersion::mapa(c.p.len() / 2);
    let clave = |p: V3| p.map(|x| (x + 0.0).to_bits());
    let v: Vec<[u32; 3]> =
        c.t.iter()
            .map(|t| {
                t.map(|i| {
                    let k = clave(c.p[i as usize]);
                    let s = id.len() as u32;
                    *id.entry(k).or_insert(s)
                })
            })
            .collect();
    // Por lado: cuantos triangulos lo tienen y los dos primeros.
    let mut aristas: super::dispersion::Mapa<(u32, u32), (u32, [u32; 2])> =
        super::dispersion::mapa(c.t.len() * 3 / 2);
    for (k, t) in v.iter().enumerate() {
        for j in 0..3 {
            let (a, b) = (t[j], t[(j + 1) % 3]);
            let e = aristas.entry((a.min(b), a.max(b))).or_insert((0, [0; 2]));
            if e.0 < 2 {
                e.1[e.0 as usize] = k as u32;
            }
            e.0 = e.0.saturating_add(1);
        }
    }
    let cerrado = aristas.values().all(|l| l.0 == 2);
    let va = |t: &[u32; 3], a: u32, b: u32| (0..3).any(|j| t[j] == a && t[(j + 1) % 3] == b);
    let mut girar = vec![false; n];
    let mut visto = vec![false; n];
    let mut piezas: Vec<Vec<usize>> = Vec::new();
    for ini in 0..n {
        if visto[ini] {
            continue;
        }
        visto[ini] = true;
        let mut pila = vec![ini];
        let mut pieza = Vec::new();
        while let Some(k) = pila.pop() {
            pieza.push(k);
            let t = v[k];
            for j in 0..3 {
                let (mut a, mut b) = (t[j], t[(j + 1) % 3]);
                if girar[k] {
                    std::mem::swap(&mut a, &mut b);
                }
                let Some(l) = aristas.get(&(a.min(b), a.max(b))) else {
                    continue;
                };
                if l.0 != 2 {
                    continue; // no variedad: no se propaga por aqui
                }
                for o in l.1.map(|o| o as usize) {
                    if o == k || visto[o] {
                        continue;
                    }
                    visto[o] = true;
                    // El vecino debe ir de b a a.
                    girar[o] = va(&v[o], a, b);
                    pila.push(o);
                }
            }
        }
        piezas.push(pieza);
    }
    // Cada pieza cerrada, mirando afuera (por su volumen). Una abierta (una
    // superficie suelta) no tiene afuera: se queda como venia la mayoria
    // de sus caras, por area.
    let o = c.p.first().copied().unwrap_or([0.0; 3]);
    for pieza in piezas {
        let cerrada = pieza.iter().all(|&k| {
            let t = v[k];
            (0..3).all(|j| {
                let (a, b) = (t[j], t[(j + 1) % 3]);
                a == b || aristas.get(&(a.min(b), a.max(b))).is_some_and(|l| l.0 == 2)
            })
        });
        let invertir = if cerrada {
            let vol: f64 = pieza
                .iter()
                .map(|&k| {
                    let t = c.t[k];
                    let a = mat::resta(c.p[t[0] as usize], o);
                    let b = mat::resta(c.p[t[1] as usize], o);
                    let d = mat::resta(c.p[t[2] as usize], o);
                    let s = mat::punto(a, mat::cruz(b, d));
                    if girar[k] { -s } else { s }
                })
                .sum();
            vol < 0.0
        } else {
            let (mut giradas, mut quietas) = (0.0, 0.0);
            for &k in &pieza {
                let t = c.t[k];
                let (a, b, d) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
                let s = mat::largo(mat::cruz(mat::resta(b, a), mat::resta(d, a)));
                if girar[k] {
                    giradas += s;
                } else {
                    quietas += s;
                }
            }
            giradas > quietas
        };
        if invertir {
            for &k in &pieza {
                girar[k] = !girar[k];
            }
        }
    }
    for (k, g) in girar.iter().enumerate() {
        if *g {
            c.t[k].swap(1, 2);
        }
    }
    // Las normales, de nuevo de los triangulos (los de una cara comparten
    // vertices y estan en el mismo plano).
    for t in &c.t {
        let (a, b, d) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
        if let Some(nn) = mat::unitario(mat::cruz(mat::resta(b, a), mat::resta(d, a))) {
            for &i in t {
                c.n[i as usize] = nn;
            }
        }
    }
    cerrado
}

/// Las regiones con su contorno antihorario y sus huecos horarios.
fn normalizar(r: &Region) -> Option<(Vec<V2>, Vec<Vec<V2>>)> {
    let mut ext: Vec<V2> = r
        .exterior
        .iter()
        .copied()
        .filter(|p| p[0].is_finite() && p[1].is_finite())
        .collect();
    quitar_cierre(&mut ext);
    if ext.len() < 3 || area(&ext).abs() < 1e-20 {
        return None;
    }
    if area(&ext) < 0.0 {
        ext.reverse();
    }
    let huecos = r
        .huecos
        .iter()
        .filter_map(|h| {
            let mut h = h.clone();
            quitar_cierre(&mut h);
            if h.len() < 3 {
                return None;
            }
            if area(&h) > 0.0 {
                h.reverse();
            }
            Some(h)
        })
        .collect();
    Some((ext, huecos))
}

fn quitar_cierre(p: &mut Vec<V2>) {
    p.dedup_by(|a, b| (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12);
    while p.len() > 1 {
        let (a, b) = (p[0], p[p.len() - 1]);
        if (a[0] - b[0]).abs() < 1e-12 && (a[1] - b[1]).abs() < 1e-12 {
            p.pop();
        } else {
            break;
        }
    }
}

/// Extruye regiones 2D (en z=0) a lo largo de `v`.
pub(crate) fn extruir(regiones: &[Region], v: V3) -> Constructor {
    let mut c = Constructor::default();
    if !mat::finito(v) || v[2].abs() < 1e-12 {
        return c;
    }
    for r in regiones {
        let Some((ext, huecos)) = normalizar(r) else {
            continue;
        };
        let (pts, tri) = triangular::triangular(&ext, &huecos);
        let abajo = |p: V2| [p[0], p[1], 0.0];
        let arriba = |p: V2| [p[0] + v[0], p[1] + v[1], v[2]];
        // Tapas: la de abajo mira a -z, la de arriba a +z.
        let n_abajo = [0.0, 0.0, -1.0];
        let n_arriba = [0.0, 0.0, 1.0];
        let k = c.p.len() as u32;
        c.p.extend(pts.iter().map(|&p| abajo(p)));
        c.n.extend(std::iter::repeat_n(n_abajo, pts.len()));
        c.t.extend(tri.iter().map(|t| [k + t[0], k + t[2], k + t[1]]));
        let k = c.p.len() as u32;
        c.p.extend(pts.iter().map(|&p| arriba(p)));
        c.n.extend(std::iter::repeat_n(n_arriba, pts.len()));
        c.t.extend(tri.iter().map(|t| [k + t[0], k + t[1], k + t[2]]));
        // Lados. Recta (lo normal), las aristas casi seguidas de una curva
        // (circulos, arcos) comparten la normal del vertice: se ven lisas.
        let recta = v[0].abs() < 1e-9 * v[2].abs() && v[1].abs() < 1e-9 * v[2].abs();
        for anillo in std::iter::once(&ext).chain(huecos.iter()) {
            let n = anillo.len();
            if !recta {
                for i in 0..n {
                    let (a, b) = (anillo[i], anillo[(i + 1) % n]);
                    lado(&mut c, abajo(a), abajo(b), arriba(b), arriba(a));
                }
                continue;
            }
            let normal = |i: usize| -> Option<V3> {
                let (a, b) = (anillo[i % n], anillo[(i + 1) % n]);
                mat::unitario([b[1] - a[1], a[0] - b[0], 0.0])
            };
            let ns: Vec<Option<V3>> = (0..n).map(normal).collect();
            // La normal en el vertice i para la arista j (i o i+1 de j).
            let en = |i: usize, j: usize| -> Option<V3> {
                let nj = ns[j]?;
                let otra = if i == j {
                    ns[(j + n - 1) % n]
                } else {
                    ns[(j + 1) % n]
                };
                match otra {
                    Some(o) if mat::punto(o, nj) > 0.85 => mat::unitario(mat::suma(o, nj)),
                    _ => Some(nj),
                }
            };
            for j in 0..n {
                let Some(nj) = ns[j] else { continue };
                let (i0, i1) = (j, (j + 1) % n);
                let (n0, n1) = (en(i0, j).unwrap_or(nj), en(i1, j).unwrap_or(nj));
                let (a, b) = (anillo[i0], anillo[i1]);
                let k = c.p.len() as u32;
                c.p.extend_from_slice(&[abajo(a), abajo(b), arriba(b), arriba(a)]);
                c.n.extend_from_slice(&[n0, n1, n1, n0]);
                c.t.push([k, k + 1, k + 2]);
                c.t.push([k, k + 2, k + 3]);
            }
        }
    }
    if v[2] < 0.0 {
        c.invertir();
    }
    c
}

/// Un cuadrilatero plano (a, b, c, d en orden).
fn lado(c: &mut Constructor, a: V3, b: V3, d: V3, e: V3) {
    let Some(n) = mat::unitario(mat::cruz(mat::resta(b, a), mat::resta(e, a)))
        .or_else(|| mat::unitario(mat::cruz(mat::resta(d, b), mat::resta(e, b))))
    else {
        return;
    };
    let k = c.p.len() as u32;
    c.p.extend_from_slice(&[a, b, d, e]);
    c.n.extend_from_slice(&[n, n, n, n]);
    c.t.push([k, k + 1, k + 2]);
    c.t.push([k, k + 2, k + 3]);
}

/// Gira `p` alrededor de la recta (o, d) un angulo `t` (Rodrigues).
fn girar(p: V3, o: V3, d: V3, t: f64) -> V3 {
    let v = mat::resta(p, o);
    let (s, c) = t.sin_cos();
    let r = mat::suma(
        mat::suma(mat::por(v, c), mat::por(mat::cruz(d, v), s)),
        mat::por(d, mat::punto(d, v) * (1.0 - c)),
    );
    mat::suma(o, r)
}

/// Cuantos puntos tienen los contornos de unas regiones.
fn puntos_de(r: &[Region]) -> usize {
    r.iter()
        .map(|r| r.exterior.len() + r.huecos.iter().map(Vec::len).sum::<usize>())
        .sum()
}

impl Lector<'_, '_> {
    /// Si un solido pasaria del tope de triangulos por elemento (y lo anota).
    fn demasiados(&mut self, triangulos: usize) -> bool {
        let si = triangulos > self.op.max_triangulos_elemento;
        if si {
            self.notas
                .aviso("solido sin dibujar: pasaria del tope de triangulos");
        }
        si
    }

    /// `IfcExtrudedAreaSolid` (y la ahusada, como recta).
    pub(crate) fn extrusion(&mut self, a: &[Valor<'_>]) -> Option<Constructor> {
        let regiones = self.perfil(a.first()?.como_ref()?, 0)?;
        let pos = self.ejes_de(a.get(1));
        let d = self.direccion(a.get(2)?.como_ref()?)?;
        let d = mat::unitario(d)?;
        let prof = a.get(3)?.como_finito()?;
        if prof.abs() > 1e9 {
            return None;
        }
        if self.demasiados(puntos_de(&regiones) * 4) {
            return None;
        }
        let mut c = extruir(&regiones, mat::por(d, prof));
        c.transformar(&pos);
        Some(c)
    }

    /// `IfcRevolvedAreaSolid`.
    pub(crate) fn revolucion(&mut self, a: &[Valor<'_>]) -> Option<Constructor> {
        let regiones = self.perfil(a.first()?.como_ref()?, 0)?;
        let pos = self.ejes_de(a.get(1));
        let (_, ea) = self.m.atributos(a.get(2)?.como_ref()?)?;
        let o = ea
            .first()
            .and_then(Valor::como_ref)
            .and_then(|p| self.punto(p))
            .unwrap_or([0.0; 3]);
        let d = ea
            .get(1)
            .and_then(Valor::como_ref)
            .and_then(|r| self.direccion(r))
            .and_then(mat::unitario)
            .unwrap_or([0.0, 0.0, 1.0]);
        let ang = a.get(3)?.como_finito()? * self.m.unidades().angulo;
        if !ang.is_finite() || ang.abs() < 1e-9 {
            return None;
        }
        let ang = ang.clamp(-TAU, TAU);
        let completo = (ang.abs() - TAU).abs() < 1e-6;
        let pasos = self.segmentos(ang).max(3);
        if self.demasiados(puntos_de(&regiones) * pasos * 2) {
            return None;
        }
        let mut c = Constructor::default();
        for r in &regiones {
            let Some((ext, huecos)) = normalizar(r) else {
                continue;
            };
            for anillo in std::iter::once(&ext).chain(huecos.iter()) {
                let n = anillo.len();
                for s in 0..pasos {
                    let (t0, t1) = (
                        ang * s as f64 / pasos as f64,
                        ang * (s + 1) as f64 / pasos as f64,
                    );
                    for i in 0..n {
                        let (p, q) = (anillo[i], anillo[(i + 1) % n]);
                        let (p, q) = ([p[0], p[1], 0.0], [q[0], q[1], 0.0]);
                        lado(
                            &mut c,
                            girar(p, o, d, t0),
                            girar(q, o, d, t0),
                            girar(q, o, d, t1),
                            girar(p, o, d, t1),
                        );
                    }
                }
            }
            if !completo {
                let (pts, tri) = triangular::triangular(&ext, &huecos);
                for (t, invertir) in [(0.0, true), (ang, false)] {
                    let k = c.p.len() as u32;
                    let q: Vec<V3> = pts
                        .iter()
                        .map(|p| girar([p[0], p[1], 0.0], o, d, t))
                        .collect();
                    let n = mat::unitario(mat::cruz(d, [0.0; 3])).unwrap_or([0.0, 0.0, 1.0]);
                    c.p.extend_from_slice(&q);
                    c.n.extend(std::iter::repeat_n(n, q.len()));
                    for tr in &tri {
                        c.t.push(if invertir {
                            [k + tr[0], k + tr[2], k + tr[1]]
                        } else {
                            [k + tr[0], k + tr[1], k + tr[2]]
                        });
                    }
                    // Normales de la tapa segun sus triangulos.
                    if let Some(tr) = c.t.last().copied() {
                        let (x, y, z) = (
                            c.p[tr[0] as usize],
                            c.p[tr[1] as usize],
                            c.p[tr[2] as usize],
                        );
                        if let Some(nn) =
                            mat::unitario(mat::cruz(mat::resta(y, x), mat::resta(z, x)))
                        {
                            for v in &mut c.n[k as usize..] {
                                *v = nn;
                            }
                        }
                    }
                }
            }
        }
        hacia_afuera(&mut c);
        c.transformar(&pos);
        Some(c)
    }

    /// `IfcSweptDiskSolid`: un tubo de radio constante a lo largo de una curva.
    pub(crate) fn tubo(&mut self, a: &[Valor<'_>]) -> Option<Constructor> {
        let directriz = a.first()?.como_ref()?;
        let (t0, t1) = (
            a.get(3).and_then(|v| v.como_finito()),
            a.get(4).and_then(|v| v.como_finito()),
        );
        // Sobre un circulo o una elipse, StartParam/EndParam son angulos: el
        // tubo es un arco. En las demas curvas se usa la curva entera.
        let mut eje = match (t0, t1) {
            (Some(t0), Some(t1)) => self
                .arco_de(directriz, t0, t1)
                .or_else(|| self.curva(directriz, 0))?,
            _ => self.curva(directriz, 0)?,
        };
        eje.dedup_by(|x, y| mat::largo(mat::resta(*x, *y)) < 1e-9);
        let r = a.get(1)?.como_finito()?;
        let ri = a
            .get(2)
            .and_then(|v| v.como_finito())
            .filter(|x| *x > 0.0 && *x < r);
        if eje.len() < 2 || !(r > 0.0) {
            return None;
        }
        let lados = self.op.segmentos_tubo.clamp(3, 64) as usize;
        if self.demasiados(eje.len() * lados * 2 * if ri.is_some() { 2 } else { 1 }) {
            return None;
        }
        let mut c = Constructor::default();
        let anillos = marcos(&eje);
        let ring = |radio: f64| -> Vec<Vec<V3>> {
            anillos
                .iter()
                .map(|(p, n, b)| {
                    (0..lados)
                        .map(|k| {
                            let t = k as f64 / lados as f64 * TAU;
                            mat::suma(
                                *p,
                                mat::suma(
                                    mat::por(*n, radio * t.cos()),
                                    mat::por(*b, radio * t.sin()),
                                ),
                            )
                        })
                        .collect()
                })
                .collect()
        };
        let fuera = ring(r);
        piel(&mut c, &fuera, false);
        let dentro = ri.map(ring);
        if let Some(d) = &dentro {
            piel(&mut c, d, true);
        }
        // Tapas.
        for (k, invertir) in [(0usize, true), (fuera.len() - 1, false)] {
            let mut cara = fuera[k].clone();
            if invertir {
                cara.reverse();
            }
            match &dentro {
                None => c.cara(&cara, &[]),
                Some(d) => {
                    let mut h = d[k].clone();
                    if !invertir {
                        h.reverse();
                    }
                    c.cara(&cara, &[h]);
                }
            }
        }
        hacia_afuera(&mut c);
        Some(c)
    }

    /// Un perfil barrido a lo largo de una curva: `IfcSurfaceCurveSweptAreaSolid`,
    /// `IfcFixedReferenceSweptAreaSolid` e `IfcDirectrixCurveSweptAreaSolid`
    /// (SweptArea, Position, Directrix, StartParam, EndParam, referencia). El
    /// eje X del perfil sigue la normal de la superficie de referencia o la
    /// direccion fija; si no hay, se transporta sin girar.
    pub(crate) fn barrido(&mut self, tipo: &str, a: &[Valor<'_>]) -> Option<Constructor> {
        let regiones = self.perfil(a.first()?.como_ref()?, 0)?;
        let pos = self.ejes_de(a.get(1));
        let directriz = a.get(2)?.como_ref()?;
        let (t0, t1) = (
            a.get(3).and_then(|v| v.como_finito()),
            a.get(4).and_then(|v| v.como_finito()),
        );
        let mut eje = match (t0, t1) {
            (Some(t0), Some(t1)) => self
                .arco_de(directriz, t0, t1)
                .or_else(|| self.curva(directriz, 0))?,
            _ => self.curva(directriz, 0)?,
        };
        eje.dedup_by(|x, y| mat::largo(mat::resta(*x, *y)) < 1e-9);
        if eje.len() < 2 {
            return None;
        }
        let r5 = a.get(5).and_then(Valor::como_ref);
        let (referencia, fija) = match tipo {
            "IFCFIXEDREFERENCESWEPTAREASOLID" => (r5.and_then(|d| self.direccion(d)), true),
            "IFCSURFACECURVESWEPTAREASOLID" => {
                // La normal de un IfcPlane (otras superficies: sin referencia).
                let n = r5
                    .and_then(|s| self.m.atributos(s))
                    .filter(|(t, _)| *t == "IFCPLANE")
                    .map(|(_, sa)| self.ejes_de(sa.first()).vector([0.0, 0.0, 1.0]));
                (n, false)
            }
            _ => (None, false),
        };
        if self.demasiados(puntos_de(&regiones) * eje.len() * 2) {
            return None;
        }
        let fr = marcos_con(&eje, referencia, fija);
        let colocar = |k: usize, p: V2| -> V3 {
            let (o, x, y) = fr[k];
            mat::suma(o, mat::suma(mat::por(x, p[0]), mat::por(y, p[1])))
        };
        let mut c = Constructor::default();
        for r in &regiones {
            let Some((ext, huecos)) = normalizar(r) else {
                continue;
            };
            for anillo in std::iter::once(&ext).chain(huecos.iter()) {
                let n = anillo.len();
                for k in 0..fr.len() - 1 {
                    for i in 0..n {
                        let (p, q) = (anillo[i], anillo[(i + 1) % n]);
                        lado(
                            &mut c,
                            colocar(k, p),
                            colocar(k, q),
                            colocar(k + 1, q),
                            colocar(k + 1, p),
                        );
                    }
                }
            }
            let (pts, tri) = triangular::triangular(&ext, &huecos);
            for (k, invertir) in [(0, true), (fr.len() - 1, false)] {
                for t in &tri {
                    let (x, y, z) = (
                        colocar(k, pts[t[0] as usize]),
                        colocar(k, pts[t[1] as usize]),
                        colocar(k, pts[t[2] as usize]),
                    );
                    if invertir {
                        c.triangulo(x, z, y);
                    } else {
                        c.triangulo(x, y, z);
                    }
                }
            }
        }
        hacia_afuera(&mut c);
        c.transformar(&pos);
        Some(c)
    }

    /// Las primitivas de `IfcCsgSolid`.
    pub(crate) fn primitiva(&mut self, tipo: &str, a: &[Valor<'_>]) -> Option<Constructor> {
        let pos = self.ejes_de(a.first());
        let num = |k: usize| a.get(k).and_then(|v| v.como_finito());
        let mut c = Constructor::default();
        match tipo {
            "IFCBLOCK" => {
                let (x, y, z) = (num(1)?, num(2)?, num(3)?);
                let r = Region {
                    exterior: vec![[0.0, 0.0], [x, 0.0], [x, y], [0.0, y]],
                    huecos: vec![],
                };
                c = extruir(&[r], [0.0, 0.0, z]);
            }
            "IFCRECTANGULARPYRAMID" => {
                let (x, y, h) = (num(1)?, num(2)?, num(3)?);
                let base = [[0.0, 0.0, 0.0], [x, 0.0, 0.0], [x, y, 0.0], [0.0, y, 0.0]];
                let cima = [x / 2.0, y / 2.0, h];
                c.cara(&[base[0], base[3], base[2], base[1]], &[]);
                for k in 0..4 {
                    c.triangulo(base[k], base[(k + 1) % 4], cima);
                }
            }
            "IFCRIGHTCIRCULARCYLINDER" => {
                let (h, r) = (num(1)?, num(2)?);
                let n = self.segmentos(TAU).max(6);
                let reg = Region {
                    exterior: (0..n)
                        .map(|k| {
                            let t = k as f64 / n as f64 * TAU;
                            [r * t.cos(), r * t.sin()]
                        })
                        .collect(),
                    huecos: vec![],
                };
                c = extruir(&[reg], [0.0, 0.0, h]);
            }
            "IFCRIGHTCIRCULARCONE" => {
                let (h, r) = (num(1)?, num(2)?);
                let n = self.segmentos(TAU).max(6);
                let base: Vec<V3> = (0..n)
                    .map(|k| {
                        let t = k as f64 / n as f64 * TAU;
                        [r * t.cos(), r * t.sin(), 0.0]
                    })
                    .collect();
                let mut b = base.clone();
                b.reverse();
                c.cara(&b, &[]);
                for k in 0..n {
                    c.triangulo(base[k], base[(k + 1) % n], [0.0, 0.0, h]);
                }
            }
            "IFCSPHERE" => {
                let r = num(1)?;
                let n = self.segmentos(TAU).max(8);
                let m = (n / 2).max(4);
                let pt = |i: usize, j: usize| {
                    let (th, ph) = (
                        j as f64 / n as f64 * TAU,
                        i as f64 / m as f64 * std::f64::consts::PI,
                    );
                    [
                        r * ph.sin() * th.cos(),
                        r * ph.sin() * th.sin(),
                        r * ph.cos(),
                    ]
                };
                for i in 0..m {
                    for j in 0..n {
                        let (a1, b1, c1, d1) =
                            (pt(i, j), pt(i + 1, j), pt(i + 1, j + 1), pt(i, j + 1));
                        if i > 0 {
                            c.triangulo(a1, b1, d1);
                        }
                        if i + 1 < m {
                            c.triangulo(b1, c1, d1);
                        }
                    }
                }
            }
            _ => return None,
        }
        hacia_afuera(&mut c);
        c.transformar(&pos);
        Some(c)
    }

    /// Las caras de un `IfcClosedShell` / `IfcOpenShell` / `IfcConnectedFaceSet`.
    pub(crate) fn caparazon(
        &mut self,
        id: u32,
        c: &mut Constructor,
        puntos: &mut HashMap<u32, V3>,
    ) -> Option<()> {
        let caras = self.m.entidad(id)?.atributo(0)?;
        let tope = self.op.max_triangulos_elemento;
        for cara in caras.como_lista().iter().filter_map(Valor::como_ref) {
            if c.triangulos() > tope {
                self.notas.aviso("b-rep cortado por el tope de triangulos");
                break;
            }
            let Some(limites) = self.m.entidad(cara).and_then(|e| e.atributo(0)) else {
                continue;
            };
            let mut exterior: Option<Vec<V3>> = None;
            let mut huecos: Vec<Vec<V3>> = Vec::new();
            for b in limites.como_lista().iter().filter_map(Valor::como_ref) {
                let Some((tb, ba)) = self.m.atributos(b) else {
                    continue;
                };
                let Some(lazo) = ba.first().and_then(Valor::como_ref) else {
                    continue;
                };
                let Some((tl, la)) = self.m.atributos(lazo) else {
                    continue;
                };
                if tl != "IFCPOLYLOOP" {
                    self.notas.sin_soporte(tl);
                    continue;
                }
                let mut p: Vec<V3> = Vec::new();
                for v in la.first().map(|l| l.como_lista()).unwrap_or(&[]) {
                    let Some(r) = v.como_ref() else { continue };
                    let q = match puntos.get(&r) {
                        Some(q) => Some(*q),
                        None => {
                            let q = self.punto(r);
                            if let Some(q) = q {
                                puntos.insert(r, q);
                            }
                            q
                        }
                    };
                    if let Some(q) = q {
                        p.push(q);
                    }
                }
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
                None => continue,
            };
            c.cara(&exterior, &huecos);
        }
        Some(())
    }

    /// `IfcTriangulatedFaceSet` / `IfcPolygonalFaceSet`, separados por color si
    /// traen un `IfcIndexedColourMap`.
    ///
    /// Los atributos se leen de a uno y las listas grandes (`CoordIndex`,
    /// `PnIndex`) directo del texto, sin un `Valor` por numero: un terreno
    /// teselado son millones de indices y armarlos todos era la mayor parte
    /// de la memoria. Con otra forma, el camino general, que da lo mismo.
    pub(crate) fn caras_indexadas(
        &mut self,
        id: u32,
        tipo: &str,
    ) -> Option<Vec<(Constructor, Option<[f32; 4]>)>> {
        let e = self.m.entidad(id)?;
        let p = self.lista_de_puntos(e.atributo(0)?.como_ref()?)?;
        let triang = tipo != "IFCPOLYGONALFACESET";
        let k_pn = if triang { 4 } else { 3 };
        let pn: Vec<usize> = match e.enteros(k_pn) {
            Some(v) => v
                .into_iter()
                .filter_map(|x| usize::try_from(x).ok())
                .collect(),
            None => e
                .atributo(k_pn)
                .map(|l| {
                    l.como_lista()
                        .iter()
                        .filter_map(|v| usize::try_from(v.como_entero()?).ok())
                        .collect()
                })
                .unwrap_or_default(),
        };
        let ix = |k: i64| -> Option<V3> {
            let k = usize::try_from(k).ok()?.checked_sub(1)?;
            let k = if pn.is_empty() {
                k
            } else {
                pn.get(k)?.checked_sub(1)?
            };
            p.get(k).copied()
        };
        // Colores por cara.
        let colores = self.colores_por_cara(id);
        let mut grupos: HashMap<usize, Constructor> = HashMap::new();
        let tope = self.op.max_triangulos_elemento;
        let mut total = 0usize;
        if triang {
            let tris: Vec<[i64; 3]> = match e.indices3(3) {
                Some(v) => v,
                None => e
                    .atributo(3)?
                    .como_lista()
                    .iter()
                    .map(|t| {
                        let l = t.como_lista();
                        [0, 1, 2].map(|j| l.get(j).and_then(Valor::como_entero).unwrap_or(i64::MIN))
                    })
                    .collect(),
            };
            // Sin colores, un solo grupo: con su tamano de una vez (al
            // crecer de a doble, la malla de un terreno pedia hasta el doble
            // de memoria).
            if colores.is_none() {
                let n = tris.len().min(tope + 1);
                let c = grupos.entry(usize::MAX).or_default();
                c.p.reserve_exact(3 * n);
                c.n.reserve_exact(3 * n);
                c.t.reserve_exact(n);
            }
            for (k, t) in tris.iter().enumerate() {
                let (Some(x), Some(y), Some(z)) = (ix(t[0]), ix(t[1]), ix(t[2])) else {
                    continue;
                };
                let g = colores
                    .as_ref()
                    .and_then(|c| c.1.get(k).copied())
                    .unwrap_or(usize::MAX);
                grupos.entry(g).or_default().triangulo(x, y, z);
                total += 1;
                if total > tope {
                    self.notas.aviso("malla cortada por el tope de triangulos");
                    break;
                }
            }
        } else {
            for (k, cara) in e
                .atributo(2)?
                .como_lista()
                .iter()
                .filter_map(Valor::como_ref)
                .enumerate()
            {
                let Some((_, ca)) = self.m.atributos(cara) else {
                    continue;
                };
                let lazo = |v: &Valor<'_>| -> Vec<V3> {
                    v.como_lista()
                        .iter()
                        .filter_map(|i| ix(i.como_entero()?))
                        .collect()
                };
                let ext = ca.first().map(lazo).unwrap_or_default();
                let huecos: Vec<Vec<V3>> = ca
                    .get(1)
                    .map(|l| l.como_lista().iter().map(lazo).collect())
                    .unwrap_or_default();
                let g = colores
                    .as_ref()
                    .and_then(|c| c.1.get(k).copied())
                    .unwrap_or(usize::MAX);
                let c = grupos.entry(g).or_default();
                c.cara(&ext, &huecos);
                total += ext.len();
                if total > tope {
                    self.notas.aviso("malla cortada por el tope de triangulos");
                    break;
                }
            }
        }
        let paleta = colores.map(|c| c.0).unwrap_or_default();
        // La mayor primero y, a igual tamano, por color: el orden del mapa
        // cambia de una corrida a otra.
        let mut grupos: Vec<(usize, Constructor)> = grupos.into_iter().collect();
        grupos.sort_by_key(|(g, c)| (std::cmp::Reverse(c.triangulos()), *g));
        Some(
            grupos
                .into_iter()
                .map(|(g, c)| (c, paleta.get(g).copied()))
                .collect(),
        )
    }

    /// `(paleta, indice de color por cara)` del `IfcIndexedColourMap`.
    fn colores_por_cara(&self, caras: u32) -> Option<(Vec<[f32; 4]>, Vec<usize>)> {
        let mapa = *self.m.relaciones().mapa_de_color.get(&caras)?;
        let (_, a) = self.m.atributos(mapa)?;
        let opacidad = a
            .get(1)
            .and_then(|v| v.como_finito())
            .unwrap_or(1.0)
            .clamp(0.0, 1.0) as f32;
        let (_, lista) = self.m.atributos(a.get(2)?.como_ref()?)?;
        let paleta: Vec<[f32; 4]> = lista
            .first()?
            .como_lista()
            .iter()
            .map(|c| {
                let l = c.como_lista();
                let k = |i: usize| {
                    l.get(i)
                        .and_then(|v| v.como_finito())
                        .unwrap_or(0.8)
                        .clamp(0.0, 1.0) as f32
                };
                [k(0), k(1), k(2), opacidad]
            })
            .collect();
        let indice: Vec<usize> = a
            .get(3)?
            .como_lista()
            .iter()
            .map(|v| {
                v.como_entero()
                    .and_then(|k| usize::try_from(k).ok())
                    .and_then(|k| k.checked_sub(1))
                    .unwrap_or(usize::MAX)
            })
            .collect();
        Some((paleta, indice))
    }
}

/// Marcos (punto, normal, binormal) a lo largo de una polilinea, por
/// transporte paralelo (sin giros bruscos en las curvas).
fn marcos(eje: &[V3]) -> Vec<(V3, V3, V3)> {
    marcos_con(eje, None, false)
}

/// Como [`marcos`], con la primera normal sacada de `referencia` (proyectada
/// sobre el plano normal a la tangente) y, si `fija`, en todos los puntos.
fn marcos_con(eje: &[V3], referencia: Option<V3>, fija: bool) -> Vec<(V3, V3, V3)> {
    let n = eje.len();
    let tang = |i: usize| -> V3 {
        let d = if i == 0 {
            mat::resta(eje[1], eje[0])
        } else if i == n - 1 {
            mat::resta(eje[n - 1], eje[n - 2])
        } else {
            let a = mat::unitario(mat::resta(eje[i], eje[i - 1])).unwrap_or([0.0; 3]);
            let b = mat::unitario(mat::resta(eje[i + 1], eje[i])).unwrap_or([0.0; 3]);
            mat::suma(a, b)
        };
        mat::unitario(d).unwrap_or([0.0, 0.0, 1.0])
    };
    let t0 = tang(0);
    let proyectar = |r: V3, t: V3| mat::unitario(mat::resta(r, mat::por(t, mat::punto(r, t))));
    let (mut nn, _, _) = mat::base(Some(t0), None);
    if let Some(r) = referencia.and_then(|r| proyectar(r, t0)) {
        nn = r;
    }
    let mut out = Vec::with_capacity(n);
    let mut t_prev = t0;
    for i in 0..n {
        let t = tang(i);
        // Gira la normal lo mismo que gira la tangente.
        let eje_giro = mat::cruz(t_prev, t);
        let s = mat::largo(eje_giro);
        if s > 1e-12 {
            let ang = s.atan2(mat::punto(t_prev, t));
            nn = girar(nn, [0.0; 3], mat::por(eje_giro, 1.0 / s), ang);
        }
        if fija && let Some(r) = referencia.and_then(|r| proyectar(r, t)) {
            nn = r;
        }
        nn = mat::unitario(mat::resta(nn, mat::por(t, mat::punto(nn, t)))).unwrap_or(nn);
        let b = mat::cruz(t, nn);
        out.push((eje[i], nn, b));
        t_prev = t;
    }
    out
}

/// La piel entre anillos consecutivos.
fn piel(c: &mut Constructor, anillos: &[Vec<V3>], invertir: bool) {
    for w in anillos.windows(2) {
        let (a, b) = (&w[0], &w[1]);
        let n = a.len().min(b.len());
        for k in 0..n {
            let (p, q, r, s) = (a[k], a[(k + 1) % n], b[(k + 1) % n], b[k]);
            if invertir {
                lado(c, p, s, r, q);
            } else {
                lado(c, p, q, r, s);
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn caja_extruida_cerrada_y_hacia_afuera() {
        let r = Region {
            exterior: vec![[0.0, 0.0], [0.0, 2.0], [3.0, 2.0], [3.0, 0.0]],
            huecos: vec![],
        };
        let c = extruir(std::slice::from_ref(&r), [0.0, 0.0, 4.0]);
        assert_eq!(c.t.len(), 12);
        assert!((volumen(&c) - 24.0).abs() < 1e-9);
        let c = extruir(&[r], [0.0, 0.0, -4.0]);
        assert!(
            (volumen(&c) - 24.0).abs() < 1e-9,
            "hacia abajo tambien mira afuera"
        );
    }

    #[test]
    fn orientar_un_cubo_con_caras_al_reves_y_una_lamina_suelta() {
        // Un cubo (cerrado) con dos caras al reves: queda mirando afuera.
        let mut c = Constructor::default();
        let v = |x: f64, y: f64, z: f64| [x, y, z];
        c.cara(
            &[v(0., 0., 0.), v(0., 1., 0.), v(1., 1., 0.), v(1., 0., 0.)],
            &[],
        );
        c.cara(
            &[v(0., 0., 1.), v(0., 1., 1.), v(1., 1., 1.), v(1., 0., 1.)],
            &[],
        ); // al reves
        c.cara(
            &[v(0., 0., 0.), v(1., 0., 0.), v(1., 0., 1.), v(0., 0., 1.)],
            &[],
        );
        c.cara(
            &[v(1., 0., 0.), v(1., 1., 0.), v(1., 1., 1.), v(1., 0., 1.)],
            &[],
        );
        c.cara(
            &[v(1., 1., 0.), v(1., 1., 1.), v(0., 1., 1.), v(0., 1., 0.)],
            &[],
        ); // al reves
        c.cara(
            &[v(0., 1., 0.), v(0., 0., 0.), v(0., 0., 1.), v(0., 1., 1.)],
            &[],
        );
        // Y, aparte, una lamina abierta de dos caras, una de ellas (la chica)
        // al reves: se queda como la grande.
        c.cara(
            &[v(5., 0., 0.), v(9., 0., 0.), v(9., 4., 0.), v(5., 4., 0.)],
            &[],
        );
        c.cara(
            &[v(9., 0., 0.), v(9., 4., 0.), v(10., 4., 0.), v(10., 0., 0.)],
            &[],
        );
        assert!(!orientar(&mut c));
        let cubo = Constructor {
            p: c.p.clone(),
            n: c.n.clone(),
            t: c.t[..12].to_vec(),
        };
        assert!((volumen(&cubo) - 1.0).abs() < 1e-9);
        for t in &c.t[12..] {
            let (a, b, d) = (c.p[t[0] as usize], c.p[t[1] as usize], c.p[t[2] as usize]);
            let n = mat::cruz(mat::resta(b, a), mat::resta(d, a));
            assert!(n[2] > 0.0, "la lamina mira arriba, como su cara grande");
        }
    }

    #[test]
    fn extrusion_oblicua_con_hueco() {
        let r = Region {
            exterior: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]],
            huecos: vec![vec![[1.0, 1.0], [3.0, 1.0], [3.0, 3.0], [1.0, 3.0]]],
        };
        let c = extruir(&[r], [1.0, 0.0, 2.0]);
        assert!((volumen(&c) - 24.0).abs() < 1e-9);
    }
}
