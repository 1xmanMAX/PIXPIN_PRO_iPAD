//! Triangulacion 2D de poligonos con agujeros: recorte de orejas con
//! puentes a los agujeros, puntos interiores (para las superficies curvas)
//! y cambios de diagonal de Delaunay que respetan los bordes del poligono.
//! Todo con topes: un poligono roto da menos triangulos, nunca un bucle sin
//! fin.

// Aritmetica de vectores y matrices de tamano fijo ([f64; 3], [u32; 3]...):
// los indices son constantes o modulo su largo y no pueden salirse.
#![allow(clippy::indexing_slicing)]

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasherDefault, Hasher};

/// Un hash rapido para claves pequenas (pares de indices): aqui no hace
/// falta resistir ataques, y el de la libreria estandar era la mitad del
/// tiempo de triangular.
#[derive(Default)]
pub struct Rapido(u64);

impl Hasher for Rapido {
    fn finish(&self) -> u64 {
        self.0
    }
    fn write(&mut self, b: &[u8]) {
        for &x in b {
            self.write_u64(u64::from(x));
        }
    }
    fn write_u32(&mut self, x: u32) {
        self.write_u64(u64::from(x));
    }
    fn write_u64(&mut self, x: u64) {
        self.0 = (self.0.rotate_left(5) ^ x).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
    fn write_usize(&mut self, x: usize) {
        self.write_u64(x as u64);
    }
}

pub(crate) type Rap = BuildHasherDefault<Rapido>;

pub type Q = [f64; 2];

fn area2(p: &[Q]) -> f64 {
    let mut a = 0.0;
    for i in 0..p.len() {
        let (Some(x), Some(y)) = (p.get(i), p.get((i + 1) % p.len())) else {
            continue;
        };
        a += x[0] * y[1] - y[0] * x[1];
    }
    a
}

#[inline]
fn orient(a: Q, b: Q, c: Q) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

/// Si `p` esta dentro del poligono (par-impar).
pub fn dentro(p: Q, poli: &[Q]) -> bool {
    let mut d = false;
    let n = poli.len();
    for i in 0..n {
        let (Some(a), Some(b)) = (poli.get(i), poli.get((i + n - 1) % n)) else {
            continue;
        };
        if (a[1] > p[1]) != (b[1] > p[1]) {
            let x = (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0];
            if p[0] < x {
                d = !d;
            }
        }
    }
    d
}

/// Distancia al cuadrado de `p` al segmento `ab`.
pub fn dist2_segmento(p: Q, a: Q, b: Q) -> f64 {
    let d = [b[0] - a[0], b[1] - a[1]];
    let l = d[0] * d[0] + d[1] * d[1];
    let t = if l > 0.0 {
        (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1]) / l).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let x = a[0] + t * d[0] - p[0];
    let y = a[1] + t * d[1] - p[1];
    x * x + y * y
}

/// Triangula `contornos` (cada uno una lista de indices en `pts`, cerrado
/// implicitamente; los exteriores y los agujeros se distinguen por anidado)
/// y agrega `interiores` (indices de puntos que ya se sabe que estan
/// dentro). Con `delaunay` se cambian diagonales para que no queden
/// triangulos alargados (en las caras planas da igual: no hace falta).
/// Devuelve triangulos en sentido antihorario.
pub fn triangular(
    pts: &[Q],
    contornos: &[Vec<u32>],
    interiores: &[u32],
    delaunay: bool,
) -> Vec<[u32; 3]> {
    let poli = |c: &Vec<u32>| -> Vec<Q> {
        c.iter()
            .filter_map(|&i| pts.get(i as usize).copied())
            .collect()
    };
    // Limpieza: sin repetidos seguidos ni contornos de menos de 3.
    let mut cs: Vec<Vec<u32>> = Vec::new();
    for c in contornos {
        let mut v: Vec<u32> = Vec::with_capacity(c.len());
        for &i in c {
            let Some(p) = pts.get(i as usize) else {
                continue;
            };
            if let Some(&u) = v.last() {
                if pts.get(u as usize) == Some(p) {
                    continue;
                }
            }
            v.push(i);
        }
        while v.len() > 1
            && v.first().map(|&i| pts.get(i as usize)) == v.last().map(|&i| pts.get(i as usize))
        {
            v.pop();
        }
        if v.len() >= 3 && area2(&poli(&v)).abs() > 0.0 {
            cs.push(v);
        }
    }
    // Profundidad de cada contorno: dentro de cuantos otros esta.
    let polis: Vec<Vec<Q>> = cs.iter().map(poli).collect();
    let prof: Vec<usize> = (0..cs.len())
        .map(|i| {
            let Some(p) = polis.get(i).and_then(|p| p.first()).copied() else {
                return 0;
            };
            (0..cs.len())
                .filter(|&j| j != i && polis.get(j).is_some_and(|q| dentro(p, q)))
                .count()
        })
        .collect();
    let mut tris: Vec<[u32; 3]> = Vec::new();
    let mut restricciones: Vec<(u32, u32)> = Vec::new();
    for (i, c) in cs.iter().enumerate() {
        if prof.get(i).copied().unwrap_or(0) % 2 != 0 {
            continue;
        }
        // Un exterior y sus agujeros directos.
        let mut ext = c.clone();
        if area2(polis.get(i).map_or(&[][..], |p| p)) < 0.0 {
            ext.reverse();
        }
        let mut agujeros: Vec<Vec<u32>> = Vec::new();
        for (j, h) in cs.iter().enumerate() {
            let pj = prof.get(j).copied().unwrap_or(0);
            let pi = prof.get(i).copied().unwrap_or(0);
            if pj != pi + 1 {
                continue;
            }
            let Some(p) = polis.get(j).and_then(|p| p.first()).copied() else {
                continue;
            };
            if !polis.get(i).is_some_and(|q| dentro(p, q)) {
                continue;
            }
            let mut h = h.clone();
            if area2(polis.get(j).map_or(&[][..], |p| p)) > 0.0 {
                h.reverse();
            }
            agujeros.push(h);
        }
        for anillo in std::iter::once(&ext).chain(agujeros.iter()) {
            for k in 0..anillo.len() {
                if let (Some(&a), Some(&b)) = (anillo.get(k), anillo.get((k + 1) % anillo.len())) {
                    restricciones.push((a, b));
                }
            }
        }
        let unido = puentes(pts, ext, agujeros);
        orejas(pts, &unido, &mut tris);
    }
    // Con muchisimos puntos de borde el cambio de diagonales desde un
    // recorte de orejas puede costar n²: se deja el recorte tal cual.
    let n_borde: usize = cs.iter().map(Vec::len).sum();
    if (!delaunay && interiores.is_empty()) || n_borde > 20_000 {
        return tris;
    }
    let mut m = Malla2::nueva(tris, &restricciones);
    m.delaunay(pts);
    for &p in interiores {
        m.insertar(pts, p);
    }
    m.tris
}

/// Parte un contorno que se corta a si mismo (un lazo en ocho) en
/// contornos simples: agrega a `pts` los puntos de cruce y devuelve los
/// lazos que quedan a cada lado de cada cruce. `None` si no se corta (o es
/// demasiado grande para mirarlo: mas de 2000 lados).
pub fn partir_cruces(pts: &mut Vec<Q>, lazo: &[u32]) -> Option<Vec<Vec<u32>>> {
    let n = lazo.len();
    if !(4..=2000).contains(&n) {
        return None;
    }
    let p = |pts: &[Q], k: usize| -> Option<Q> {
        lazo.get(k % n).and_then(|&i| pts.get(i as usize)).copied()
    };
    // Los cruces de cada lado: (parametro, punto nuevo).
    let mut cruces: Vec<Vec<(f64, u32)>> = vec![Vec::new(); n];
    let mut hay = false;
    for i in 0..n {
        let (Some(a), Some(b)) = (p(pts, i), p(pts, i + 1)) else {
            continue;
        };
        for j in i + 2..n {
            // Los lados vecinos comparten un vertice: no cuentan.
            if (j + 1) % n == i {
                continue;
            }
            let (Some(c), Some(d)) = (p(pts, j), p(pts, j + 1)) else {
                continue;
            };
            let (o1, o2) = (orient(a, b, c), orient(a, b, d));
            let (o3, o4) = (orient(c, d, a), orient(c, d, b));
            if !(o1 * o2 < 0.0 && o3 * o4 < 0.0) {
                continue;
            }
            let t = o3 / (o3 - o4);
            let u = o1 / (o1 - o2);
            let x = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            if !(x[0].is_finite() && x[1].is_finite()) || pts.len() >= u32::MAX as usize {
                continue;
            }
            let k = pts.len() as u32;
            pts.push(x);
            if let Some(l) = cruces.get_mut(i) {
                l.push((t, k));
            }
            if let Some(l) = cruces.get_mut(j) {
                l.push((u, k));
            }
            hay = true;
        }
    }
    if !hay {
        return None;
    }
    // El recorrido con los cruces en su sitio: cada cruce sale dos veces.
    let mut camino: Vec<u32> = Vec::with_capacity(n * 2);
    for (i, l) in cruces.iter_mut().enumerate() {
        if let Some(&v) = lazo.get(i) {
            camino.push(v);
        }
        l.sort_by(|x, y| x.0.total_cmp(&y.0));
        camino.extend(l.iter().map(|x| x.1));
    }
    // Al volver a un punto que ya esta en la pila se cierra un lazo.
    let mut r: Vec<Vec<u32>> = Vec::new();
    let mut pila: Vec<u32> = Vec::new();
    for v in camino {
        if let Some(k) = pila.iter().position(|&x| x == v) {
            let cerrado: Vec<u32> = pila.drain(k..).collect();
            if cerrado.len() >= 3 {
                r.push(cerrado);
            }
        }
        pila.push(v);
    }
    if pila.len() >= 3 {
        r.push(pila);
    }
    Some(r)
}

/// Une los agujeros al exterior con puentes (el vertice mas a la derecha de
/// cada agujero con un vertice visible del exterior).
fn puentes(pts: &[Q], mut ext: Vec<u32>, mut agujeros: Vec<Vec<u32>>) -> Vec<u32> {
    let p = |i: u32| pts.get(i as usize).copied().unwrap_or([0.0, 0.0]);
    let max_x = |h: &Vec<u32>| h.iter().map(|&i| p(i)[0]).fold(f64::NEG_INFINITY, f64::max);
    agujeros.sort_by(|a, b| max_x(b).total_cmp(&max_x(a)));
    for h in agujeros {
        let Some((k, &m)) = h
            .iter()
            .enumerate()
            .max_by(|a, b| p(*a.1)[0].total_cmp(&p(*b.1)[0]))
        else {
            continue;
        };
        let pm = p(m);
        // El vertice del exterior mas cercano que se ve sin cortar nada.
        let mut mejor: Option<(f64, usize)> = None;
        for (j, &e) in ext.iter().enumerate() {
            let pe = p(e);
            let d = (pe[0] - pm[0]).powi(2) + (pe[1] - pm[1]).powi(2);
            if mejor.is_some_and(|(dm, _)| d >= dm) {
                continue;
            }
            if pe[0] < pm[0] - 1e-12 && mejor.is_some() {
                continue;
            }
            if corta(pts, &ext, pm, pe, m, e) || corta(pts, &h, pm, pe, m, e) {
                continue;
            }
            mejor = Some((d, j));
        }
        let j = match mejor {
            Some((_, j)) => j,
            None => {
                // Sin vertice visible (poligono roto): el mas cercano.
                let Some((j, _)) = ext.iter().enumerate().min_by(|a, b| {
                    let da = (p(*a.1)[0] - pm[0]).powi(2) + (p(*a.1)[1] - pm[1]).powi(2);
                    let db = (p(*b.1)[0] - pm[0]).powi(2) + (p(*b.1)[1] - pm[1]).powi(2);
                    da.total_cmp(&db)
                }) else {
                    continue;
                };
                j
            }
        };
        let Some(&e) = ext.get(j) else { continue };
        let mut nuevo = Vec::with_capacity(ext.len() + h.len() + 2);
        nuevo.extend_from_slice(ext.get(..=j).unwrap_or(&[]));
        for t in 0..=h.len() {
            if let Some(&x) = h.get((k + t) % h.len()) {
                nuevo.push(x);
            }
        }
        nuevo.push(e);
        nuevo.extend_from_slice(ext.get(j + 1..).unwrap_or(&[]));
        ext = nuevo;
    }
    ext
}

/// Si el segmento `ab` corta propiamente algun lado del anillo (los que
/// tocan `ia`/`ib` no cuentan).
fn corta(pts: &[Q], anillo: &[u32], a: Q, b: Q, ia: u32, ib: u32) -> bool {
    let n = anillo.len();
    for k in 0..n {
        let (Some(&i), Some(&j)) = (anillo.get(k), anillo.get((k + 1) % n)) else {
            continue;
        };
        if i == ia || j == ia || i == ib || j == ib {
            continue;
        }
        let (Some(&c), Some(&d)) = (pts.get(i as usize), pts.get(j as usize)) else {
            continue;
        };
        let o1 = orient(a, b, c);
        let o2 = orient(a, b, d);
        let o3 = orient(c, d, a);
        let o4 = orient(c, d, b);
        if (o1 > 0.0) != (o2 > 0.0) && (o3 > 0.0) != (o4 > 0.0) && o1 != 0.0 && o2 != 0.0 {
            return true;
        }
    }
    false
}

/// Recorte de orejas de un poligono simple antihorario.
fn orejas(pts: &[Q], poli: &[u32], tris: &mut Vec<[u32; 3]>) {
    let n = poli.len();
    if n < 3 {
        return;
    }
    let p = |k: usize| {
        poli.get(k)
            .and_then(|&i| pts.get(i as usize))
            .copied()
            .unwrap_or([0.0, 0.0])
    };
    let id = |k: usize| poli.get(k).copied().unwrap_or(0);
    // Lista doblemente enlazada de los vertices vivos y los reflejos (que
    // solo pueden dejar de serlo: basta mirar esos al buscar orejas).
    let mut sig: Vec<usize> = (0..n).map(|k| (k + 1) % n).collect();
    let mut ant: Vec<usize> = (0..n).map(|k| (k + n - 1) % n).collect();
    let mut reflejo: Vec<bool> = (0..n)
        .map(|k| orient(p(ant[k]), p(k), p(sig[k])) <= 0.0)
        .collect();
    let mut reflejos: Vec<usize> = (0..n).filter(|&k| reflejo[k]).collect();
    let mut vivo = vec![true; n];
    let mut vivos = n;
    let mut k = 0usize;
    let mut intentos = 0usize;
    while vivos > 3 {
        let (a, c) = (ant[k], sig[k]);
        let (pa, pb, pc) = (p(a), p(k), p(c));
        let mut oreja = !reflejo[k];
        if oreja {
            reflejos.retain(|&x| vivo[x] && reflejo[x]);
            for &x in &reflejos {
                if x == a || x == k || x == c {
                    continue;
                }
                let px = p(x);
                if px == pa || px == pb || px == pc {
                    continue;
                }
                if orient(pa, pb, px) >= 0.0
                    && orient(pb, pc, px) >= 0.0
                    && orient(pc, pa, px) >= 0.0
                {
                    oreja = false;
                    break;
                }
            }
        }
        // Tras una vuelta entera sin orejas (poligono roto o degenerado)
        // se corta este vertice para terminar.
        if oreja || intentos > 2 * vivos {
            if orient(pa, pb, pc) > 0.0 {
                tris.push([id(a), id(k), id(c)]);
            }
            sig[a] = c;
            ant[c] = a;
            vivo[k] = false;
            vivos -= 1;
            for x in [a, c] {
                reflejo[x] = orient(p(ant[x]), p(x), p(sig[x])) <= 0.0;
            }
            k = a;
            intentos = 0;
        } else {
            k = c;
            intentos += 1;
        }
    }
    let (a, c) = (ant[k], sig[k]);
    if orient(p(a), p(k), p(c)) > 0.0 {
        tris.push([id(a), id(k), id(c)]);
    }
}

/// Triangulos con su indice de aristas, para cambiar diagonales.
struct Malla2 {
    tris: Vec<[u32; 3]>,
    /// arista dirigida (a, b) -> triangulo que la tiene.
    aristas: HashMap<(u32, u32), usize, Rap>,
    fijas: HashSet<(u32, u32), Rap>,
    ultimo: usize,
}

impl Malla2 {
    fn nueva(tris: Vec<[u32; 3]>, fijas: &[(u32, u32)]) -> Malla2 {
        let mut m = Malla2 {
            aristas: HashMap::with_capacity_and_hasher(tris.len() * 3, Rap::default()),
            tris,
            fijas: fijas.iter().flat_map(|&(a, b)| [(a, b), (b, a)]).collect(),
            ultimo: 0,
        };
        for (k, t) in m.tris.iter().enumerate() {
            for e in 0..3 {
                m.aristas.insert((t[e], t[(e + 1) % 3]), k);
            }
        }
        m
    }

    fn poner(&mut self, k: usize, t: [u32; 3]) {
        if let Some(x) = self.tris.get(k).copied() {
            for e in 0..3 {
                let a = (x[e], x[(e + 1) % 3]);
                if self.aristas.get(&a) == Some(&k) {
                    self.aristas.remove(&a);
                }
            }
        }
        if let Some(x) = self.tris.get_mut(k) {
            *x = t;
        } else {
            self.tris.push(t);
        }
        for e in 0..3 {
            self.aristas.insert((t[e], t[(e + 1) % 3]), k);
        }
    }

    /// Si `d` esta dentro del circulo de `a b c` (antihorario).
    fn en_circulo(a: Q, b: Q, c: Q, d: Q) -> bool {
        let (ax, ay) = (a[0] - d[0], a[1] - d[1]);
        let (bx, by) = (b[0] - d[0], b[1] - d[1]);
        let (cx, cy) = (c[0] - d[0], c[1] - d[1]);
        let det = (ax * ax + ay * ay) * (bx * cy - cx * by)
            - (bx * bx + by * by) * (ax * cy - cx * ay)
            + (cx * cx + cy * cy) * (ax * by - bx * ay);
        det > 1e-12 * (ax.abs() + bx.abs() + cx.abs() + ay.abs() + by.abs() + cy.abs()).powi(4)
    }

    /// Cambia la diagonal `ab` del triangulo `k` si no es de Delaunay;
    /// sigue con las aristas que quedan expuestas.
    fn legalizar(&mut self, pts: &[Q], pila: &mut Vec<(u32, u32)>) {
        let p = |i: u32| pts.get(i as usize).copied().unwrap_or([0.0, 0.0]);
        let mut pasos = 0usize;
        // Lawson siempre termina; el tope solo guarda de un bucle por datos rotos
        // (una triangulacion en abanico puede pedir n² cambios).
        let n = self.tris.len();
        let tope = n.saturating_mul(n).min(100_000_000) + 4096;
        while let Some((a, b)) = pila.pop() {
            pasos += 1;
            if pasos > tope {
                return;
            }
            // Primero lo que casi siempre decide (los dos triangulos y el
            // circulo): si la arista es fija solo se mira al ir a cambiarla.
            let (Some(&k1), Some(&k2)) = (self.aristas.get(&(a, b)), self.aristas.get(&(b, a)))
            else {
                continue;
            };
            let (Some(t1), Some(t2)) = (self.tris.get(k1).copied(), self.tris.get(k2).copied())
            else {
                continue;
            };
            let c = t1.iter().copied().find(|&x| x != a && x != b);
            let d = t2.iter().copied().find(|&x| x != a && x != b);
            let (Some(c), Some(d)) = (c, d) else { continue };
            // t1 = (a, b, c) antihorario; t2 = (b, a, d).
            if !Self::en_circulo(p(a), p(b), p(c), p(d)) {
                continue;
            }
            // El cuadrilatero tiene que ser convexo para cambiar.
            if orient(p(c), p(d), p(b)) <= 0.0 || orient(p(d), p(c), p(a)) <= 0.0 {
                continue;
            }
            if self.fijas.contains(&(a, b)) {
                continue;
            }
            // El cambio de diagonal, tocando solo las aristas que cambian:
            // (c, a) sigue en k1 y (d, b) en k2.
            self.aristas.remove(&(a, b));
            self.aristas.remove(&(b, a));
            if let Some(x) = self.tris.get_mut(k1) {
                *x = [c, a, d];
            }
            if let Some(x) = self.tris.get_mut(k2) {
                *x = [d, b, c];
            }
            self.aristas.insert((a, d), k1);
            self.aristas.insert((d, c), k1);
            self.aristas.insert((b, c), k2);
            self.aristas.insert((c, d), k2);
            pila.extend_from_slice(&[(a, d), (d, b), (b, c), (c, a)]);
        }
    }

    /// Un punto sobre una arista interior: los dos triangulos pasan a cuatro.
    fn en_arista(&mut self, pts: &[Q], i: u32) {
        let p = |i: u32| pts.get(i as usize).copied().unwrap_or([0.0, 0.0]);
        let x = p(i);
        let mut hallado = None;
        for (k, t) in self.tris.iter().enumerate() {
            for e in 0..3 {
                let (a, b, c) = (t[e], t[(e + 1) % 3], t[(e + 2) % 3]);
                let (pa, pb) = (p(a), p(b));
                let l2 = (pb[0] - pa[0]).powi(2) + (pb[1] - pa[1]).powi(2);
                if l2 <= 0.0 {
                    continue;
                }
                let d = orient(pa, pb, x);
                if d.abs() > 1e-9 * l2 || orient(pb, p(c), x) <= 0.0 || orient(p(c), pa, x) <= 0.0 {
                    continue;
                }
                hallado = Some((k, a, b, c));
                break;
            }
            if hallado.is_some() {
                break;
            }
        }
        let Some((k1, a, b, c)) = hallado else { return };
        if self.fijas.contains(&(a, b)) {
            return;
        }
        let Some(&k2) = self.aristas.get(&(b, a)) else {
            return;
        };
        let Some(t2) = self.tris.get(k2).copied() else {
            return;
        };
        let Some(d) = t2.iter().copied().find(|&y| y != a && y != b) else {
            return;
        };
        self.poner(k1, [a, i, c]);
        let n1 = self.tris.len();
        self.poner(n1, [i, b, c]);
        self.poner(k2, [b, i, d]);
        let n2 = self.tris.len();
        self.poner(n2, [i, a, d]);
        let mut pila = vec![(b, c), (c, a), (a, d), (d, b)];
        self.legalizar(pts, &mut pila);
    }

    fn delaunay(&mut self, pts: &[Q]) {
        let mut pila: Vec<(u32, u32)> = self.aristas.keys().copied().collect();
        pila.sort_unstable();
        self.legalizar(pts, &mut pila);
    }

    /// Agrega un punto interior: parte su triangulo en tres y legaliza.
    fn insertar(&mut self, pts: &[Q], i: u32) {
        let p = |i: u32| pts.get(i as usize).copied().unwrap_or([0.0, 0.0]);
        let x = p(i);
        let contiene = |t: &[u32; 3]| {
            orient(p(t[0]), p(t[1]), x) > 0.0
                && orient(p(t[1]), p(t[2]), x) > 0.0
                && orient(p(t[2]), p(t[0]), x) > 0.0
        };
        // Caminar desde el ultimo; si se sale, buscar en todos.
        let mut k = self.ultimo.min(self.tris.len().saturating_sub(1));
        let mut encontrado = None;
        for _ in 0..(self.tris.len().min(4096) + 8) {
            let Some(t) = self.tris.get(k).copied() else {
                break;
            };
            if contiene(&t) {
                encontrado = Some(k);
                break;
            }
            let mut sig = None;
            for e in 0..3 {
                if orient(p(t[e]), p(t[(e + 1) % 3]), x) < 0.0 {
                    sig = self.aristas.get(&(t[(e + 1) % 3], t[e])).copied();
                    if sig.is_some() {
                        break;
                    }
                }
            }
            match sig {
                Some(s) => k = s,
                None => break,
            }
        }
        if encontrado.is_none() {
            encontrado = self.tris.iter().position(contiene);
        }
        if encontrado.is_none() {
            // Sobre una arista (puntos alineados): se parte en cuatro.
            self.en_arista(pts, i);
            return;
        }
        let Some(k) = encontrado else { return };
        let Some([a, b, c]) = self.tris.get(k).copied() else {
            return;
        };
        // (a, b) sigue en k; las demas, a su triangulo nuevo.
        if let Some(x) = self.tris.get_mut(k) {
            *x = [a, b, i];
        }
        let k2 = self.tris.len();
        self.tris.push([b, c, i]);
        let k3 = self.tris.len();
        self.tris.push([c, a, i]);
        for (e, t) in [
            ((b, i), k),
            ((i, a), k),
            ((b, c), k2),
            ((c, i), k2),
            ((i, b), k2),
            ((c, a), k3),
            ((a, i), k3),
            ((i, c), k3),
        ] {
            self.aristas.insert(e, t);
        }
        self.ultimo = k;
        let mut pila = vec![(a, b), (b, c), (c, a)];
        self.legalizar(pts, &mut pila);
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod pruebas {
    use super::*;

    fn area_tris(pts: &[Q], t: &[[u32; 3]]) -> f64 {
        t.iter()
            .map(|t| orient(pts[t[0] as usize], pts[t[1] as usize], pts[t[2] as usize]) / 2.0)
            .sum()
    }

    #[test]
    fn cuadrado_con_agujero() {
        let pts = vec![
            [0.0, 0.0],
            [10.0, 0.0],
            [10.0, 10.0],
            [0.0, 10.0],
            [4.0, 4.0],
            [4.0, 6.0],
            [6.0, 6.0],
            [6.0, 4.0],
        ];
        let t = triangular(&pts, &[vec![0, 1, 2, 3], vec![4, 5, 6, 7]], &[], true);
        assert_eq!(t.len(), 8);
        assert!((area_tris(&pts, &t) - 96.0).abs() < 1e-9);
    }

    #[test]
    fn puntos_interiores() {
        let mut pts = vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]];
        let mut int = Vec::new();
        for i in 1..10 {
            for j in 1..10 {
                int.push(pts.len() as u32);
                pts.push([i as f64, j as f64]);
            }
        }
        let t = triangular(&pts, &[vec![3, 2, 1, 0]], &int, true);
        assert_eq!(t.len(), 164);
        assert!((area_tris(&pts, &t) - 100.0).abs() < 1e-9);
    }

    #[test]
    fn franja_larga() {
        // Una franja de cilindro: 47 puntos abajo (de derecha a izquierda)
        // y 47 arriba, como la sale de una cara lateral.
        let mut pts = Vec::new();
        for i in 0..=46 {
            pts.push([
                0.862 * (3.0 * std::f64::consts::PI - i as f64 * 0.13659),
                -0.0448,
            ]);
        }
        for i in 0..=46 {
            pts.push([0.862 * (std::f64::consts::PI + i as f64 * 0.13659), 0.0998]);
        }
        let c: Vec<u32> = (0..pts.len() as u32).collect();
        let t = triangular(&pts, &[c], &[], true);
        let a: f64 = area_tris(&pts, &t);
        let w = 0.862 * 46.0 * 0.13659;
        assert!((a - w * 0.1446).abs() < 1e-6, "{a} {}", w * 0.1446);
        for t in &t {
            for k in 0..3 {
                let (p, q) = (pts[t[k] as usize], pts[t[(k + 1) % 3] as usize]);
                assert!((p[0] - q[0]).abs() < 0.5, "{t:?} {p:?} {q:?}");
            }
        }
    }

    #[test]
    fn poligono_roto_no_se_cuelga() {
        let pts = vec![
            [0.0, 0.0],
            [10.0, 10.0],
            [10.0, 0.0],
            [0.0, 10.0],
            [5.0, 5.0],
        ];
        let _ = triangular(&pts, &[vec![0, 1, 2, 3, 4]], &[], true);
    }

    #[test]
    fn lazo_en_ocho_se_parte_en_dos() {
        // Una pajarita: (0,0) (2,2) (2,0) (0,2), que se cruza en (1,1).
        let mut pts: Vec<Q> = vec![[0.0, 0.0], [2.0, 2.0], [2.0, 0.0], [0.0, 2.0]];
        let lazos = partir_cruces(&mut pts, &[0, 1, 2, 3]).unwrap_or_default();
        assert_eq!(lazos.len(), 2);
        assert_eq!(pts.len(), 5);
        assert_eq!(pts[4], [1.0, 1.0]);
        let mut area = 0.0;
        for l in &lazos {
            let t = triangular(&pts, std::slice::from_ref(l), &[], false);
            area += area_tris(&pts, &t);
        }
        assert!((area - 2.0).abs() < 1e-12, "{area}");
        // Uno que no se corta, tal cual.
        assert!(partir_cruces(&mut pts, &[0, 2, 1, 3]).is_none());
    }
}
