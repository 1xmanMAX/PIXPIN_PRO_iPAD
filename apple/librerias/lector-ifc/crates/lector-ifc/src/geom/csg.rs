//! **Booleanas** (resta, union, interseccion) de mallas cerradas con arboles
//! BSP: cada malla se parte con los planos de la otra y se quedan los trozos
//! de fuera o de dentro segun la operacion. Todo es iterativo (con pilas
//! propias): un archivo hostil no puede agotar la pila del hilo. Si los trozos
//! se disparan, se abandona y quien llama se queda con el primer operando.

use super::malla::Constructor;
use super::mat::{self, V3};

#[derive(Debug, Clone, Copy)]
struct Plano {
    n: V3,
    w: f64,
}

impl Plano {
    fn de(a: V3, b: V3, c: V3) -> Option<Plano> {
        let n = mat::unitario(mat::cruz(mat::resta(b, a), mat::resta(c, a)))?;
        Some(Plano {
            n,
            w: mat::punto(n, a),
        })
    }
    fn invertir(&mut self) {
        self.n = mat::por(self.n, -1.0);
        self.w = -self.w;
    }
}

#[derive(Debug, Clone)]
struct Poligono {
    v: Vec<V3>,
    plano: Plano,
}

impl Poligono {
    fn invertir(&mut self) {
        self.v.reverse();
        self.plano.invertir();
    }
}

const COPLANAR: u8 = 0;
const DELANTE: u8 = 1;
const DETRAS: u8 = 2;
const CRUZA: u8 = 3;

/// Parte `p` con `pl`. Los coplanares van delante o detras segun su normal.
fn partir(
    pl: &Plano,
    p: Poligono,
    eps: f64,
    copl_delante: &mut Vec<Poligono>,
    copl_detras: &mut Vec<Poligono>,
    delante: &mut Vec<Poligono>,
    detras: &mut Vec<Poligono>,
) {
    let mut tipo = 0u8;
    // Sin pedir memoria: casi todos tienen de 3 a 8 vertices.
    let mut buf = [0u8; 16];
    let mut grande: Vec<u8> = Vec::new();
    let tipos: &mut [u8] = if p.v.len() <= 16 {
        &mut buf[..p.v.len()]
    } else {
        grande.resize(p.v.len(), 0);
        &mut grande
    };
    for (k, v) in tipos.iter_mut().zip(&p.v) {
        let t = mat::punto(pl.n, *v) - pl.w;
        *k = if t < -eps {
            DETRAS
        } else if t > eps {
            DELANTE
        } else {
            COPLANAR
        };
        tipo |= *k;
    }
    match tipo {
        COPLANAR => {
            if mat::punto(pl.n, p.plano.n) > 0.0 {
                copl_delante.push(p);
            } else {
                copl_detras.push(p);
            }
        }
        DELANTE => delante.push(p),
        DETRAS => detras.push(p),
        _ => {
            let n = p.v.len();
            // Lo de detras va en la memoria de `p` (una peticion menos por
            // corte): los vertices originales se leen de una copia.
            let mut copia = [[0.0; 3]; 16];
            let mut copia_grande: Vec<V3> = Vec::new();
            let orig: &[V3] = if n <= 16 {
                copia[..n].copy_from_slice(&p.v);
                &copia[..n]
            } else {
                copia_grande.extend_from_slice(&p.v);
                &copia_grande
            };
            let mut f = Vec::with_capacity(n + 1);
            let mut b = p.v;
            b.clear();
            b.reserve(n + 1);
            for i in 0..n {
                let j = (i + 1) % n;
                let (ti, tj) = (tipos[i], tipos[j]);
                let (vi, vj) = (orig[i], orig[j]);
                if ti != DETRAS {
                    f.push(vi);
                }
                if ti != DELANTE {
                    b.push(vi);
                }
                if (ti | tj) == CRUZA {
                    let d = mat::resta(vj, vi);
                    let den = mat::punto(pl.n, d);
                    if den.abs() > 1e-300 {
                        let t = (pl.w - mat::punto(pl.n, vi)) / den;
                        let v = mat::suma(vi, mat::por(d, t.clamp(0.0, 1.0)));
                        f.push(v);
                        b.push(v);
                    }
                }
            }
            if f.len() >= 3 {
                delante.push(Poligono {
                    v: f,
                    plano: p.plano,
                });
            }
            if b.len() >= 3 {
                detras.push(Poligono {
                    v: b,
                    plano: p.plano,
                });
            }
        }
    }
}

#[derive(Debug, Default)]
struct Nodo {
    plano: Option<Plano>,
    delante: Option<usize>,
    detras: Option<usize>,
    polis: Vec<Poligono>,
}

/// Un arbol BSP en un arreglo (los hijos son indices).
#[derive(Debug, Default)]
struct Arbol {
    nodos: Vec<Nodo>,
    eps: f64,
}

/// Se abandona la operacion: demasiados trozos.
struct Excedido;

impl Arbol {
    fn nuevo(polis: Vec<Poligono>, eps: f64, tope: usize) -> Result<Arbol, Excedido> {
        let mut a = Arbol {
            nodos: vec![Nodo::default()],
            eps,
        };
        a.construir(0, polis, tope)?;
        Ok(a)
    }

    fn construir(
        &mut self,
        raiz: usize,
        polis: Vec<Poligono>,
        tope: usize,
    ) -> Result<(), Excedido> {
        let mut pila = vec![(raiz, polis)];
        let mut cuenta = 0usize;
        while let Some((k, polis)) = pila.pop() {
            if polis.is_empty() {
                continue;
            }
            cuenta += polis.len();
            if cuenta > tope || self.nodos.len() > tope {
                return Err(Excedido);
            }
            let plano = match self.nodos[k].plano {
                Some(p) => p,
                None => {
                    let p = polis[0].plano;
                    self.nodos[k].plano = Some(p);
                    p
                }
            };
            let (mut f, mut b) = (Vec::new(), Vec::new());
            let mut copl_f = Vec::new();
            let mut copl_b = Vec::new();
            for p in polis {
                partir(
                    &plano,
                    p,
                    self.eps,
                    &mut copl_f,
                    &mut copl_b,
                    &mut f,
                    &mut b,
                );
            }
            self.nodos[k].polis.extend(copl_f);
            self.nodos[k].polis.extend(copl_b);
            if !f.is_empty() {
                let h = match self.nodos[k].delante {
                    Some(h) => h,
                    None => {
                        self.nodos.push(Nodo::default());
                        let h = self.nodos.len() - 1;
                        self.nodos[k].delante = Some(h);
                        h
                    }
                };
                pila.push((h, f));
            }
            if !b.is_empty() {
                let h = match self.nodos[k].detras {
                    Some(h) => h,
                    None => {
                        self.nodos.push(Nodo::default());
                        let h = self.nodos.len() - 1;
                        self.nodos[k].detras = Some(h);
                        h
                    }
                };
                pila.push((h, b));
            }
        }
        Ok(())
    }

    fn invertir(&mut self) {
        for n in &mut self.nodos {
            for p in &mut n.polis {
                p.invertir();
            }
            if let Some(p) = &mut n.plano {
                p.invertir();
            }
            std::mem::swap(&mut n.delante, &mut n.detras);
        }
    }

    /// Quita de `polis` lo que queda dentro de este solido.
    fn recortar(&self, polis: Vec<Poligono>, tope: usize) -> Result<Vec<Poligono>, Excedido> {
        let mut out = Vec::new();
        let mut pila = vec![(0usize, polis)];
        let mut cuenta = 0usize;
        while let Some((k, polis)) = pila.pop() {
            let Some(nodo) = self.nodos.get(k) else {
                out.extend(polis);
                continue;
            };
            let Some(plano) = nodo.plano else {
                out.extend(polis);
                continue;
            };
            cuenta += polis.len();
            if cuenta > tope * 8 {
                return Err(Excedido);
            }
            let (mut f, mut b) = (Vec::new(), Vec::new());
            let (mut cf, mut cb) = (Vec::new(), Vec::new());
            for p in polis {
                partir(&plano, p, self.eps, &mut cf, &mut cb, &mut f, &mut b);
            }
            f.extend(cf);
            b.extend(cb);
            match nodo.delante {
                Some(h) => pila.push((h, f)),
                None => out.extend(f),
            }
            if let Some(h) = nodo.detras {
                pila.push((h, b));
            }
            // Sin hijo detras: lo de detras esta dentro y se descarta.
        }
        if out.len() > tope {
            return Err(Excedido);
        }
        Ok(out)
    }

    /// Recorta los poligonos de este arbol con el otro.
    fn recortar_con(&mut self, otro: &Arbol, tope: usize) -> Result<(), Excedido> {
        for k in 0..self.nodos.len() {
            let polis = std::mem::take(&mut self.nodos[k].polis);
            self.nodos[k].polis = otro.recortar(polis, tope)?;
        }
        Ok(())
    }

    fn todos(&self) -> Vec<Poligono> {
        self.nodos
            .iter()
            .flat_map(|n| n.polis.iter().cloned())
            .collect()
    }
}

fn poligonos(c: &Constructor) -> Vec<Poligono> {
    c.t.iter()
        .filter_map(|t| {
            let (a, b, d) = (
                *c.p.get(t[0] as usize)?,
                *c.p.get(t[1] as usize)?,
                *c.p.get(t[2] as usize)?,
            );
            let plano = Plano::de(a, b, d)?;
            // Con sitio para un cuarto: al partir un triangulo, el lado de
            // detras reusa esta memoria.
            let mut v = Vec::with_capacity(4);
            v.extend_from_slice(&[a, b, d]);
            Some(Poligono { v, plano })
        })
        .collect()
}

fn a_constructor(polis: &[Poligono]) -> Constructor {
    let mut c = Constructor::default();
    for p in polis {
        let k = c.p.len() as u32;
        c.p.extend_from_slice(&p.v);
        c.n.extend(std::iter::repeat_n(p.plano.n, p.v.len()));
        for i in 1..p.v.len().saturating_sub(1) {
            c.t.push([k, k + i as u32, k + i as u32 + 1]);
        }
    }
    c
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Operacion {
    Resta,
    Union,
    Interseccion,
}

fn eps_de(a: &Constructor, b: &Constructor) -> f64 {
    let caja = a.caja().into_iter().chain(b.caja()).fold(
        [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN],
        |c, d| {
            [
                c[0].min(d[0]),
                c[1].min(d[1]),
                c[2].min(d[2]),
                c[3].max(d[3]),
                c[4].max(d[4]),
                c[5].max(d[5]),
            ]
        },
    );
    let diag = mat::largo([caja[3] - caja[0], caja[4] - caja[1], caja[5] - caja[2]]);
    (diag * 1e-9).max(1e-12)
}

/// `a op b`. `None` si no se pudo (demasiados trozos): quien llama decide.
pub(crate) fn operar(
    a: &Constructor,
    b: &Constructor,
    op: Operacion,
    tope: usize,
) -> Option<Constructor> {
    operar_con(a, b, op, tope, MAX_BORDES)
}

/// Como [`operar`], con el tope de bordes sueltos que se arreglan despues
/// (las juntas en T que deja el arbol). Restar de una vez todos los huecos
/// de un muro deja muchas mas que una booleana suelta.
pub(crate) fn operar_con(
    a: &Constructor,
    b: &Constructor,
    op: Operacion,
    tope: usize,
    max_bordes: usize,
) -> Option<Constructor> {
    if a.vacio() {
        return Some(match op {
            Operacion::Union => b.clone(),
            _ => Constructor::default(),
        });
    }
    if b.vacio() {
        return Some(match op {
            Operacion::Interseccion => Constructor::default(),
            _ => a.clone(),
        });
    }
    // Sin solape de cajas, el resultado es inmediato.
    if let (Some(ca), Some(cb)) = (a.caja(), b.caja()) {
        let separadas = (0..3).any(|k| ca[k + 3] < cb[k] || cb[k + 3] < ca[k]);
        if separadas {
            return Some(match op {
                Operacion::Resta => a.clone(),
                Operacion::Interseccion => Constructor::default(),
                Operacion::Union => {
                    let mut u = a.clone();
                    u.agregar(b);
                    u
                }
            });
        }
    }
    let eps = eps_de(a, b);
    let r = (|| -> Result<Vec<Poligono>, Excedido> {
        let mut x = Arbol::nuevo(poligonos(a), eps, tope)?;
        let mut y = Arbol::nuevo(poligonos(b), eps, tope)?;
        match op {
            Operacion::Resta => {
                x.invertir();
                x.recortar_con(&y, tope)?;
                y.recortar_con(&x, tope)?;
                y.invertir();
                y.recortar_con(&x, tope)?;
                y.invertir();
                x.construir(0, y.todos(), tope * 4)?;
                x.invertir();
            }
            Operacion::Union => {
                x.recortar_con(&y, tope)?;
                y.recortar_con(&x, tope)?;
                y.invertir();
                y.recortar_con(&x, tope)?;
                y.invertir();
                x.construir(0, y.todos(), tope * 4)?;
            }
            Operacion::Interseccion => {
                x.invertir();
                y.recortar_con(&x, tope)?;
                y.invertir();
                x.recortar_con(&y, tope)?;
                y.recortar_con(&x, tope)?;
                x.construir(0, y.todos(), tope * 4)?;
                x.invertir();
            }
        }
        Ok(x.todos())
    })();
    r.ok()
        .map(|p| a_constructor(&sin_juntas_en_t(p, eps, max_bordes)))
}

/// Tope de bordes abiertos que se arreglan (cuadratico en ellos).
pub(crate) const MAX_BORDES: usize = 4096;
/// El mismo tope al restar de una vez los huecos de un elemento.
pub(crate) const MAX_BORDES_HUECOS: usize = 100_000;
/// Tope de comparaciones lado-vertice al arreglarlas.
const MAX_PRUEBAS: usize = 60_000_000;

/// **Las juntas en T** que deja el BSP: un poligono se parte por un plano y
/// su vecino no, asi que el lado largo del vecino tiene en medio un vertice
/// que el no tiene. La malla se ve igual, pero no es cerrada: un visor que
/// marca los bordes sueltos pinta una raya en medio de un muro con una
/// puerta. Aqui se buscan los lados que usa un solo poligono, los vertices
/// de otros bordes sueltos que caen en ellos y se meten en el poligono; el
/// que cambia se triangula en abanico desde su centro (es convexo, y con
/// vertices alineados en un lado un abanico desde una esquina daria
/// triangulos sin area).
fn sin_juntas_en_t(mut polis: Vec<Poligono>, eps: f64, max_bordes: usize) -> Vec<Poligono> {
    use super::dispersion::{self, Mapa};
    // Soldar por posicion: los puntos de corte de un mismo plano, calculados
    // desde los dos lados, difieren en el ultimo decimal.
    let celda = (eps * 1e3).max(1e-12);
    let clave = |p: &V3| -> [i64; 3] {
        [
            mat::redondear(p[0] / celda),
            mat::redondear(p[1] / celda),
            mat::redondear(p[2] / celda),
        ]
    };
    let n_lados: usize = polis.iter().map(|p| p.v.len()).sum();
    let mut lados: Mapa<([i64; 3], [i64; 3]), u32> = dispersion::mapa(n_lados);
    for p in &polis {
        for k in 0..p.v.len() {
            let (a, b) = (clave(&p.v[k]), clave(&p.v[(k + 1) % p.v.len()]));
            if a != b {
                *lados.entry((a.min(b), a.max(b))).or_default() += 1;
            }
        }
    }
    // Los vertices de los bordes sueltos (con su posicion).
    let mut sueltos: Mapa<[i64; 3], V3> = dispersion::mapa(64);
    let mut n_bordes = 0usize;
    for p in &polis {
        for k in 0..p.v.len() {
            let (a, b) = (p.v[k], p.v[(k + 1) % p.v.len()]);
            let (ka, kb) = (clave(&a), clave(&b));
            if ka != kb && lados.get(&(ka.min(kb), ka.max(kb))) == Some(&1) {
                n_bordes += 1;
                sueltos.insert(ka, a);
                sueltos.insert(kb, b);
            }
        }
    }
    if n_bordes == 0 || n_bordes > max_bordes {
        return polis;
    }
    // Ordenados por el eje mas largo: para cada lado se miran solo los
    // vertices que caen en su tramo de ese eje (antes, todos con todos).
    let mut sueltos: Vec<([i64; 3], V3)> = sueltos.into_iter().collect();
    let mut caja = [f64::MAX, f64::MAX, f64::MAX, f64::MIN, f64::MIN, f64::MIN];
    for (_, v) in &sueltos {
        for k in 0..3 {
            caja[k] = caja[k].min(v[k]);
            caja[k + 3] = caja[k + 3].max(v[k]);
        }
    }
    let eje = (0..3)
        .max_by(|a, b| (caja[a + 3] - caja[*a]).total_cmp(&(caja[b + 3] - caja[*b])))
        .unwrap_or(0);
    sueltos.sort_by(|a, b| a.1[eje].total_cmp(&b.1[eje]));
    let coord: Vec<f64> = sueltos.iter().map(|x| x.1[eje]).collect();
    let tol = celda * 2.0;
    let mut pruebas = 0usize;
    let mut salida = Vec::with_capacity(polis.len());
    for p in polis.drain(..) {
        let mut nuevo: Vec<V3> = Vec::with_capacity(p.v.len());
        let mut cambio = false;
        for k in 0..p.v.len() {
            let (a, b) = (p.v[k], p.v[(k + 1) % p.v.len()]);
            nuevo.push(a);
            let (ka, kb) = (clave(&a), clave(&b));
            if ka == kb || lados.get(&(ka.min(kb), ka.max(kb))) != Some(&1) || pruebas > MAX_PRUEBAS
            {
                continue;
            }
            let ab = mat::resta(b, a);
            let l2 = mat::punto(ab, ab);
            if l2 <= 0.0 {
                continue;
            }
            // Los vertices sueltos sobre el lado, de `a` a `b`.
            let (lo, hi) = (a[eje].min(b[eje]) - tol, a[eje].max(b[eje]) + tol);
            let ini = coord.partition_point(|x| *x < lo);
            let mut en_medio: Vec<(f64, V3)> = Vec::new();
            for q in ini..sueltos.len() {
                if coord[q] > hi {
                    break;
                }
                pruebas += 1;
                let (kv, v) = &sueltos[q];
                if *kv == ka || *kv == kb {
                    continue;
                }
                let av = mat::resta(*v, a);
                let t = mat::punto(av, ab) / l2;
                if t <= 0.0 || t >= 1.0 {
                    continue;
                }
                let fuera = mat::largo(mat::resta(av, mat::por(ab, t)));
                if fuera <= tol {
                    en_medio.push((t, *v));
                }
            }
            if en_medio.is_empty() {
                continue;
            }
            en_medio.sort_by(|x, y| x.0.total_cmp(&y.0));
            nuevo.extend(en_medio.into_iter().map(|(_, v)| v));
            cambio = true;
        }
        if !cambio {
            salida.push(p);
            continue;
        }
        // Abanico desde el centro.
        let n = nuevo.len() as f64;
        let c = nuevo
            .iter()
            .fold([0.0; 3], |s, v| mat::suma(s, *v))
            .map(|x| x / n);
        for k in 0..nuevo.len() {
            let (a, b) = (nuevo[k], nuevo[(k + 1) % nuevo.len()]);
            if Plano::de(c, a, b).is_some() {
                salida.push(Poligono {
                    v: vec![c, a, b],
                    plano: p.plano,
                });
            }
        }
    }
    salida
}

/// Una caja cerrada (para los semiespacios): centro, ejes y medias medidas.
pub(crate) fn caja_orientada(o: V3, ejes: [V3; 3], medias: [f64; 3]) -> Constructor {
    let mut c = Constructor::default();
    let esq = |s: [f64; 3]| -> V3 {
        let mut p = o;
        for k in 0..3 {
            p = mat::suma(p, mat::por(ejes[k], s[k] * medias[k]));
        }
        p
    };
    let v: Vec<V3> = (0..8)
        .map(|i| {
            esq([
                if i & 1 != 0 { 1.0 } else { -1.0 },
                if i & 2 != 0 { 1.0 } else { -1.0 },
                if i & 4 != 0 { 1.0 } else { -1.0 },
            ])
        })
        .collect();
    let caras = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    for f in caras {
        c.triangulo(v[f[0]], v[f[1]], v[f[2]]);
        c.triangulo(v[f[0]], v[f[2]], v[f[3]]);
    }
    super::solidos::hacia_afuera(&mut c);
    c
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::geom::solidos::volumen;

    fn cubo(o: V3, l: f64) -> Constructor {
        let h = l / 2.0;
        caja_orientada(
            [o[0] + h, o[1] + h, o[2] + h],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [h, h, h],
        )
    }

    #[test]
    fn resta_union_interseccion_de_cubos() {
        let a = cubo([0.0; 3], 2.0);
        let b = cubo([1.0, 1.0, 1.0], 2.0);
        let r = operar(&a, &b, Operacion::Resta, 100_000).unwrap();
        assert!((volumen(&r) - 7.0).abs() < 1e-6, "{}", volumen(&r));
        let u = operar(&a, &b, Operacion::Union, 100_000).unwrap();
        assert!((volumen(&u) - 15.0).abs() < 1e-6);
        let i = operar(&a, &b, Operacion::Interseccion, 100_000).unwrap();
        assert!((volumen(&i) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn hueco_pasante() {
        let muro = caja_orientada(
            [0.0; 3],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [2.0, 0.1, 1.5],
        );
        let hueco = caja_orientada(
            [0.0; 3],
            [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            [0.5, 0.5, 0.5],
        );
        let r = operar(&muro, &hueco, Operacion::Resta, 100_000).unwrap();
        let esperado = 4.0 * 0.2 * 3.0 - 1.0 * 0.2 * 1.0;
        assert!((volumen(&r) - esperado).abs() < 1e-6);
    }

    /// Cuantos lados (soldados por posicion) usa un solo triangulo: en una
    /// malla cerrada, ninguno.
    fn bordes_sueltos(c: &Constructor) -> usize {
        let k = |p: V3| p.map(|x| (x * 1e6).round() as i64);
        let mut lados: std::collections::HashMap<([i64; 3], [i64; 3]), u32> = Default::default();
        for t in &c.t {
            for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                let (a, b) = (k(c.p[a as usize]), k(c.p[b as usize]));
                if a != b {
                    *lados.entry((a.min(b), a.max(b))).or_default() += 1;
                }
            }
        }
        lados.values().filter(|n| **n == 1).count()
    }

    #[test]
    fn un_muro_con_puerta_queda_cerrado_sin_juntas_en_t() {
        // La puerta toca el suelo: el BSP parte el muro por los planos de la
        // puerta y deja vertices en medio de los lados vecinos.
        let muro = caja([0.0, 0.0, 0.0], [8.0, 0.2, 2.8]);
        let puerta = caja([1.55, -0.2, -0.1], [2.45, 0.4, 2.1]);
        let r = operar(&muro, &puerta, Operacion::Resta, 100_000).unwrap();
        let esperado = 8.0 * 0.2 * 2.8 - 0.9 * 0.2 * 2.1;
        assert!((volumen(&r) - esperado).abs() < 1e-6, "{}", volumen(&r));
        assert_eq!(bordes_sueltos(&r), 0);
        // Y el hueco pasante, que no toca ningun borde.
        let muro = caja([0.0, 0.0, 0.0], [4.0, 0.2, 3.0]);
        let ventana = caja([1.0, -0.1, 1.0], [2.0, 0.3, 2.0]);
        let r = operar(&muro, &ventana, Operacion::Resta, 100_000).unwrap();
        assert_eq!(bordes_sueltos(&r), 0);
        // Caso negativo: una cara suelta sigue con sus bordes (no se inventa
        // nada que no estaba).
        let mut cara = Constructor::default();
        cara.triangulo([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]);
        assert_eq!(bordes_sueltos(&cara), 3);
    }

    #[test]
    fn el_tope_corta_sin_colgarse() {
        let a = cubo([0.0; 3], 2.0);
        let b = cubo([1.0, 1.0, 1.0], 2.0);
        assert!(operar(&a, &b, Operacion::Resta, 3).is_none());
    }

    fn caja(min: V3, max: V3) -> Constructor {
        let c = [
            (min[0] + max[0]) / 2.0,
            (min[1] + max[1]) / 2.0,
            (min[2] + max[2]) / 2.0,
        ];
        let h = [
            (max[0] - min[0]) / 2.0,
            (max[1] - min[1]) / 2.0,
            (max[2] - min[2]) / 2.0,
        ];
        caja_orientada(c, [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], h)
    }

    #[test]
    fn hueco_que_comparte_una_cara() {
        // Un muro y un hueco que se come la franja de arriba, con la cara de
        // -y en el mismo plano (lejos del origen, como en los archivos).
        let muro = caja([182.99, -29.134, 161.64], [186.41, -28.684, 165.489]);
        let hueco = caja([179.75, -29.134, 164.788], [199.57, -3.03, 165.523]);
        let r = operar(&muro, &hueco, Operacion::Resta, 100_000).unwrap();
        let esperado = (186.41 - 182.99) * 0.45 * (164.788 - 161.64);
        assert!(
            (volumen(&r) - esperado).abs() < 1e-6,
            "{} != {esperado}",
            volumen(&r)
        );
        let zmax = r.p.iter().map(|p| p[2]).fold(f64::MIN, f64::max);
        assert!((zmax - 164.788).abs() < 1e-6, "zmax {zmax}");
    }
}
