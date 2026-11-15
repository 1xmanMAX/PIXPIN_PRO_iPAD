//! **El modelo 3D partido en trozos, para pintar solo lo que cae en la
//! pantalla** (como `TrozosDelModelo` de Android, 788f4b94, 11-nov-2026).
//!
//! Los triangulos opacos y las aristas llegan en el orden del archivo y se
//! mandaban **enteros** a la tarjeta en cada fotograma, se vieran o no:
//! dentro de un edificio (el paseo) o de cerca casi todo queda detras o fuera
//! de la pantalla. Aqui cada lista se **reordena una vez** al subirla (por el
//! tamano de su elemento y por sitio: una rejilla de 256 por eje en orden de
//! Morton, asi lo vecino queda seguido) y se corta en trozos de unas
//! [`POR_TROZO`] primitivas con su caja. En cada fotograma
//! ([`Trozos::visibles`]):
//!
//! - **fuera del cono de la camara no se pinta** (la caja del trozo contra los
//!   seis planos de la matriz);
//! - **lo que de lejos no llega a un pixel tampoco** (`minimo_px`): cada trozo
//!   lleva elementos de un mismo tamano (potencias de dos de su diagonal), y
//!   si a la distancia del trozo ese tamano mide menos de un pixel, no se
//!   veria. Un elemento es una pieza entera (un muro, un tornillo): solo se
//!   quita lo que de verdad no se veria.
//!
//! Lo que sale son tramos seguidos de la lista reordenada, juntando los
//! vecinos y, si salen demasiados, saltando los huecos mas cortos (se pinta
//! algo de mas, nunca de menos): unas decenas de `DrawIndexed` como mucho. No
//! cambia lo que se ve: el color, lo oculto y lo elegido van en los vertices.
//!
//! Sin tarjeta: las pruebas de aqui.

use crate::modelo3d::V3;

/// Primitivas por trozo: menos, y son muchas cajas que mirar; mas, y se pinta
/// de mas alrededor de lo que se ve.
pub const POR_TROZO: usize = 2048;
/// Menos primitivas que esto no merecen trozos (se pinta de una vez, como
/// siempre); mas que [`MAXIMO`], no merece la pena la memoria de ordenarlo.
pub const MINIMO: usize = 20_000;
pub const MAXIMO: usize = 8_000_000;
/// Los tramos que se pintan como mucho en un fotograma (si salen mas, se
/// juntan): los `DrawIndexed` de una lista.
pub const TRAMOS_MAX: usize = 48;
/// Lo que tiene que medir en pantalla el elemento mas grande de un trozo
/// lejano para pintarlo.
pub const MINIMO_PX: f32 = 1.0;
const LADO: u32 = 256;

/// Los trozos de una lista de indices ya reordenada (la que se sube).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Trozos {
    /// Donde empieza cada trozo en la lista reordenada (en indices) y
    /// cuantos indices tiene.
    desde: Vec<u32>,
    cuantos: Vec<u32>,
    /// `[x0, y0, z0, x1, y1, z1]` de cada trozo.
    caja: Vec<[f32; 6]>,
    /// El tamano mayor de los elementos de cada trozo (0: no se sabe).
    tamano: Vec<f32>,
    /// Si el trozo es de elementos detallados (los que en marcha pueden ir
    /// con su caja barata, [`Barato`]); lo detallado y lo sencillo no se
    /// mezclan en un trozo.
    detallado: Vec<bool>,
    n_indices: u32,
}

/// **Lo barato en marcha** (Android e8960833 y e69f83a4): lo detallado que
/// en pantalla mide menos de unos pixeles va con su caja.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum Barato {
    /// Todo con su forma (quieto, o los niveles sin cajas).
    #[default]
    Nada,
    /// Los trozos detallados que miden menos de esto no se pintan (van sus
    /// cajas).
    QuitarBajo(f32),
    /// Solo los trozos que miden menos de esto (la lista de las cajas).
    SoloBajo(f32),
}

/// Los triangulos que hacen detallado a un elemento (una vigueta de celosia
/// son 500; un muro, 12).
pub const DETALLADO: usize = 96;

/// **Que elementos son detallados**: [`DETALLADO`] triangulos opacos o mas y
/// sin vidrio (una ventana con caja taparia lo que se ve a traves).
pub fn detallados(m: &crate::modelo3d::Modelo3d) -> Vec<bool> {
    let ne = m.elementos.len();
    let mut tris = vec![0usize; ne];
    let mut vidrio = vec![false; ne];
    let de = |i: u32| {
        m.vertices
            .get(i as usize)
            .map(|v| v.elemento as usize)
            .filter(|e| *e < ne)
    };
    for t in m.opacos.chunks_exact(3) {
        if let Some(e) = de(t[0]) {
            tris[e] += 1;
        }
    }
    for t in m.transparentes.chunks_exact(3) {
        if let Some(e) = de(t[0]) {
            vidrio[e] = true;
        }
    }
    (0..ne)
        .map(|e| tris[e] >= DETALLADO && !vidrio[e])
        .collect()
}

/// Cuanto se encoge cada caja barata hacia su centro: un pelo, para que no
/// pelee con lo de al lado (ni con la forma de verdad si se pintan los dos).
pub const ENCOGER: f32 = 0.02;

/// **Las cajas baratas de lo detallado**: de cada elemento detallado, su
/// caja (un poco encogida) en 24 vertices con la normal de su cara, su color
/// (el de su primer vertice) y su elemento; los indices empiezan en `base`
/// (van detras de los vertices del modelo).
pub fn cajas(m: &crate::modelo3d::Modelo3d, detallado: &[bool], base: u32) -> (Vec<V3>, Vec<u32>) {
    let ne = m.elementos.len().min(detallado.len());
    let mut lo = vec![[f32::MAX; 3]; ne];
    let mut hi = vec![[f32::MIN; 3]; ne];
    let mut color = vec![None::<u32>; ne];
    for t in m.opacos.chunks_exact(3) {
        for &i in t {
            let Some(v) = m.vertices.get(i as usize) else {
                continue;
            };
            let e = v.elemento as usize;
            if e >= ne || !detallado[e] {
                continue;
            }
            color[e].get_or_insert(v.color);
            for a in 0..3 {
                if v.pos[a].is_finite() {
                    lo[e][a] = lo[e][a].min(v.pos[a]);
                    hi[e][a] = hi[e][a].max(v.pos[a]);
                }
            }
        }
    }
    let (mut vs, mut idx) = (Vec::new(), Vec::new());
    // Las seis caras: el eje, el lado y las dos direcciones de la cara.
    const CARAS: [(usize, bool); 6] = [
        (0, false),
        (0, true),
        (1, false),
        (1, true),
        (2, false),
        (2, true),
    ];
    for e in 0..ne {
        let Some(c) = color[e] else { continue };
        if !(0..3).all(|a| hi[e][a] >= lo[e][a]) {
            continue;
        }
        let centro: [f32; 3] = std::array::from_fn(|a| (lo[e][a] + hi[e][a]) / 2.0);
        let medio: [f32; 3] =
            std::array::from_fn(|a| (hi[e][a] - lo[e][a]) / 2.0 * (1.0 - ENCOGER));
        for (eje, mas) in CARAS {
            let (u, w) = ((eje + 1) % 3, (eje + 2) % 3);
            let mut n = [0f32; 3];
            n[eje] = if mas { 1.0 } else { -1.0 };
            let normal = crate::modelo3d::normal_a_u32(n);
            let primero = base + vs.len() as u32;
            for (su, sw) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                let mut p = centro;
                p[eje] += n[eje] * medio[eje];
                p[u] += su * medio[u];
                p[w] += sw * medio[w];
                vs.push(V3 {
                    pos: p,
                    normal,
                    color: c,
                    elemento: e as u32,
                });
            }
            // Hacia fuera: (u, w, eje) es una base directa.
            let q = [primero, primero + 1, primero + 2, primero + 3];
            if mas {
                idx.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
            } else {
                idx.extend([q[0], q[2], q[1], q[0], q[3], q[2]]);
            }
        }
    }
    (vs, idx)
}

/// **Los vertices de cada trozo, seguidos** (Android e8960833): el orden
/// nuevo de los vertices, el de su primer uso recorriendo `listas` (lo opaco
/// ya reordenado primero), y detras los que no usa nadie. `nuevo[viejo]`.
pub fn contiguos(n_vertices: usize, listas: &[&[u32]]) -> Vec<u32> {
    let mut nuevo = vec![u32::MAX; n_vertices];
    let mut k = 0u32;
    for l in listas {
        for &i in l.iter() {
            if let Some(n) = nuevo.get_mut(i as usize)
                && *n == u32::MAX
            {
                *n = k;
                k += 1;
            }
        }
    }
    for n in nuevo.iter_mut() {
        if *n == u32::MAX {
            *n = k;
            k += 1;
        }
    }
    nuevo
}

/// Lo que se pinto de una lista en un fotograma, para el diagnostico.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Visto {
    pub trozos: u32,
    pub trozos_vistos: u32,
    pub tramos: u32,
    pub indices: u64,
}

/// **El diagnostico del visor 3D**: lo del ultimo fotograma (los
/// `DrawIndexed` y los indices que se mandaron de verdad frente a los del
/// modelo, y los trozos vistos de los que hay). Lo da
/// [`crate::gpu3d::ModeloGpu::diagnostico`] y el visor lo apunta en el
/// registro.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Diag3d {
    pub dibujos: u32,
    pub indices: u64,
    pub indices_total: u64,
    pub trozos: u32,
    pub trozos_vistos: u32,
}

impl Diag3d {
    /// Los trozos que no se pintaron (fuera de la pantalla o diminutos).
    pub fn trozos_quitados(&self) -> u32 {
        self.trozos - self.trozos_vistos.min(self.trozos)
    }
}

/// Si el visor 3D parte el modelo en trozos (por defecto si);
/// `PINDESK_3D_SIN_TROZOS=1` vuelve a pintar las listas enteras, como antes.
pub fn con_trozos() -> bool {
    static SI: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *SI.get_or_init(|| std::env::var_os("PINDESK_3D_SIN_TROZOS").is_none_or(|v| v != "1"))
}

/// Los ocho bits de `v`, cada uno con dos huecos detras (para entrelazar
/// tres ejes).
fn separar(v: u32) -> u32 {
    let mut x = v & 0xff;
    x = (x | (x << 8)) & 0x0000_F00F;
    x = (x | (x << 4)) & 0x000C_30C3;
    x = (x | (x << 2)) & 0x0024_9249;
    x
}

impl Trozos {
    /// **Reordena `indices`** (de a `por_primitiva`: 3 triangulos, 2 aristas)
    /// de un modelo con `vertices` y `n_elementos` y los parte en trozos.
    /// Devuelve la lista reordenada (la misma cantidad de indices, las mismas
    /// primitivas) y sus trozos; `None` si no merece la pena ([`MINIMO`],
    /// [`MAXIMO`]) o la lista esta rota (un indice fuera).
    pub fn de(
        vertices: &[V3],
        indices: &[u32],
        por_primitiva: usize,
        n_elementos: usize,
    ) -> Option<(Vec<u32>, Trozos)> {
        Self::de_con(
            vertices,
            indices,
            por_primitiva,
            n_elementos,
            POR_TROZO,
            MINIMO,
        )
    }

    /// [`Trozos::de`] sin mezclar en un trozo lo `detallado` (por elemento)
    /// con lo sencillo.
    pub fn de_con_detalle(
        vertices: &[V3],
        indices: &[u32],
        por_primitiva: usize,
        n_elementos: usize,
        detallado: Option<&[bool]>,
    ) -> Option<(Vec<u32>, Trozos)> {
        Self::de_todo(
            vertices,
            indices,
            por_primitiva,
            n_elementos,
            POR_TROZO,
            MINIMO,
            detallado,
        )
    }

    /// [`Trozos::de`] con el tamano de los trozos y el minimo (las pruebas).
    pub fn de_con(
        vertices: &[V3],
        indices: &[u32],
        por_primitiva: usize,
        n_elementos: usize,
        por_trozo: usize,
        minimo: usize,
    ) -> Option<(Vec<u32>, Trozos)> {
        Self::de_todo(
            vertices,
            indices,
            por_primitiva,
            n_elementos,
            por_trozo,
            minimo,
            None,
        )
    }

    fn de_todo(
        vertices: &[V3],
        indices: &[u32],
        por_primitiva: usize,
        n_elementos: usize,
        por_trozo: usize,
        minimo: usize,
        detallado: Option<&[bool]>,
    ) -> Option<(Vec<u32>, Trozos)> {
        let pp = por_primitiva.max(1);
        let np = indices.len() / pp;
        if np < minimo || np > MAXIMO || vertices.is_empty() || np >= 1 << 31 {
            return None;
        }
        let nv = vertices.len();
        if indices[..np * pp].iter().any(|&i| i as usize >= nv) {
            return None;
        }
        // La caja de cada elemento, para su tamano; y la de todo, para la
        // rejilla.
        let ne = n_elementos.max(1);
        let mut emin = vec![[f32::MAX; 3]; ne];
        let mut emax = vec![[f32::MIN; 3]; ne];
        let (mut tmin, mut tmax) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in vertices {
            let e = (v.elemento as usize).min(ne - 1);
            for a in 0..3 {
                let f = v.pos[a];
                if !f.is_finite() {
                    continue;
                }
                emin[e][a] = emin[e][a].min(f);
                emax[e][a] = emax[e][a].max(f);
                tmin[a] = tmin[a].min(f);
                tmax[a] = tmax[a].max(f);
            }
        }
        // De 2^-31 a 2^31 en 63 clases (0: sin vertices o sin tamano).
        let clase: Vec<u8> = (0..ne)
            .map(|e| {
                let d = (0..3)
                    .map(|a| (emax[e][a] - emin[e][a]).powi(2))
                    .sum::<f32>()
                    .sqrt();
                if !(d > 0.0) || !d.is_finite() {
                    0
                } else {
                    ((d as f64).log2().floor() as i32).clamp(-31, 31) as u8 + 32
                }
            })
            .collect();
        let escala: [f32; 3] = std::array::from_fn(|a| {
            let l = tmax[a] - tmin[a];
            if l > 0.0 && l.is_finite() {
                (LADO - 1) as f32 / l
            } else {
                0.0
            }
        });
        // La clave de cada primitiva: clase (6 bits, lo grande primero),
        // celda en orden de Morton (24) y su numero (31).
        let mut claves: Vec<u64> = Vec::with_capacity(np);
        for p in 0..np {
            let prim = &indices[p * pp..p * pp + pp];
            let mut morton = 0u32;
            for a in 0..3 {
                let s: f32 = prim.iter().map(|&i| vertices[i as usize].pos[a]).sum();
                let c = (s / pp as f32 - tmin[a]) * escala[a];
                let c = if c.is_finite() {
                    (c as i64).clamp(0, LADO as i64 - 1) as u32
                } else {
                    0
                };
                morton |= separar(c) << a;
            }
            let e = (vertices[prim[0] as usize].elemento as usize).min(ne - 1);
            let det = detallado.is_some_and(|d| d.get(e).copied().unwrap_or(false));
            claves.push(
                (u64::from(det) << 61)
                    | ((63 - clase[e] as u64) << 55)
                    | ((morton as u64) << 31)
                    | p as u64,
            );
        }
        claves.sort_unstable();
        let mut salida: Vec<u32> = Vec::with_capacity(np * pp);
        let mut t = Trozos {
            n_indices: (np * pp) as u32,
            ..Default::default()
        };
        let mut clase_del_trozo: i32 = -1;
        let mut det_del_trozo = false;
        let mut en_trozo = 0usize;
        let mut c = [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN];
        let cerrar =
            |t: &mut Trozos, hasta: usize, en_trozo: usize, c: [f32; 6], cl: i32, det: bool| {
                if en_trozo == 0 {
                    return;
                }
                t.detallado.push(det);
                t.desde.push(((hasta - en_trozo) * pp) as u32);
                t.cuantos.push((en_trozo * pp) as u32);
                t.caja.push(c);
                // El tope de su clase: 2^(k+1), con k = clase - 32.
                t.tamano
                    .push(if cl <= 0 { 0.0 } else { 2f32.powi(cl - 32 + 1) });
            };
        for (k, clave) in claves.iter().enumerate() {
            let p = (clave & 0x7fff_ffff) as usize;
            let cl = 63 - ((clave >> 55) & 0x3f) as i32;
            let det = (clave >> 61) & 1 == 1;
            if cl != clase_del_trozo || det != det_del_trozo || en_trozo >= por_trozo {
                cerrar(&mut t, k, en_trozo, c, clase_del_trozo, det_del_trozo);
                en_trozo = 0;
                clase_del_trozo = cl;
                det_del_trozo = det;
                c = [f32::MAX, f32::MAX, f32::MAX, f32::MIN, f32::MIN, f32::MIN];
            }
            for &i in &indices[p * pp..p * pp + pp] {
                salida.push(i);
                let q = vertices[i as usize].pos;
                for a in 0..3 {
                    if q[a].is_finite() {
                        c[a] = c[a].min(q[a]);
                        c[a + 3] = c[a + 3].max(q[a]);
                    }
                }
            }
            en_trozo += 1;
        }
        cerrar(&mut t, np, en_trozo, c, clase_del_trozo, det_del_trozo);
        Some((salida, t))
    }

    /// Cuantos trozos.
    pub fn n(&self) -> usize {
        self.desde.len()
    }

    /// Cuantos indices tiene la lista reordenada.
    pub fn n_indices(&self) -> u32 {
        self.n_indices
    }

    /// **Los tramos `(desde, cuantos)` que hay que pintar** con la matriz
    /// `mvp` (la de [`crate::gpu3d::Vista3d`]: por filas, un punto es
    /// `[x, y, z, 1] · mvp`, y en recorte vale `0 <= z <= w`) desde `ojo`;
    /// `px_por_unidad`: los pixeles que mide una unidad del modelo a
    /// distancia 1 ([`crate::gpu3d::pixeles_a_distancia_uno`]); `minimo_px`
    /// 0 no quita nada por tamano. Como mucho `tope` tramos: si salen mas,
    /// se juntan saltandose los huecos mas cortos. `salida` se vacia antes.
    pub fn visibles(
        &self,
        mvp: &[[f32; 4]; 4],
        ojo: [f32; 3],
        px_por_unidad: f32,
        minimo_px: f32,
        tope: usize,
        salida: &mut Vec<(u32, u32)>,
    ) -> Visto {
        self.visibles_con(
            mvp,
            ojo,
            px_por_unidad,
            minimo_px,
            Barato::Nada,
            tope,
            salida,
        )
    }

    /// [`Trozos::visibles`], con lo barato de la marcha ([`Barato`]).
    #[allow(clippy::too_many_arguments)]
    pub fn visibles_con(
        &self,
        mvp: &[[f32; 4]; 4],
        ojo: [f32; 3],
        px_por_unidad: f32,
        minimo_px: f32,
        barato: Barato,
        tope: usize,
        salida: &mut Vec<(u32, u32)>,
    ) -> Visto {
        salida.clear();
        let mut visto = Visto {
            trozos: self.n() as u32,
            ..Default::default()
        };
        // Los seis planos: la columna 3 (w) mas o menos la 0 (x) y la 1 (y),
        // la 2 (z >= 0) y w - z.
        let col = |j: usize| [mvp[0][j], mvp[1][j], mvp[2][j], mvp[3][j]];
        let (cx, cy, cz, cw) = (col(0), col(1), col(2), col(3));
        let mas = |a: [f32; 4], b: [f32; 4], s: f32| {
            [
                a[0] + s * b[0],
                a[1] + s * b[1],
                a[2] + s * b[2],
                a[3] + s * b[3],
            ]
        };
        let planos = [
            mas(cw, cx, 1.0),
            mas(cw, cx, -1.0),
            mas(cw, cy, 1.0),
            mas(cw, cy, -1.0),
            cz,
            mas(cw, cz, -1.0),
        ];
        for i in 0..self.n() {
            if !self.se_ve(i, &planos) {
                continue;
            }
            let necesita = minimo_px > 0.0 || barato != Barato::Nada;
            let mide = if necesita {
                self.mide(i, ojo, px_por_unidad)
            } else {
                f32::MAX
            };
            let fuera = match barato {
                Barato::Nada => false,
                Barato::QuitarBajo(u) => {
                    self.detallado.get(i).copied().unwrap_or(false) && mide < u
                }
                Barato::SoloBajo(u) => mide >= u,
            };
            if fuera || (minimo_px > 0.0 && mide < minimo_px) {
                continue;
            }
            visto.trozos_vistos += 1;
            let (d, n) = (self.desde[i], self.cuantos[i]);
            match salida.last_mut() {
                Some(u) if u.0 + u.1 == d => u.1 += n,
                _ => salida.push((d, n)),
            }
        }
        // Si no caben, se juntan saltando huecos cada vez mas largos.
        let mut hueco = (POR_TROZO * 3) as u32;
        while salida.len() > tope.max(1) {
            let mut k = 0;
            for j in 0..salida.len() {
                let t = salida[j];
                if k > 0 && t.0 - (salida[k - 1].0 + salida[k - 1].1) <= hueco {
                    salida[k - 1].1 = t.0 + t.1 - salida[k - 1].0;
                } else {
                    salida[k] = t;
                    k += 1;
                }
            }
            salida.truncate(k);
            hueco = hueco.saturating_mul(4);
        }
        visto.tramos = salida.len() as u32;
        visto.indices = salida.iter().map(|t| t.1 as u64).sum();
        visto
    }

    /// Si la caja del trozo `i` toca el cono: fuera si la esquina mas
    /// metida en algun plano queda detras de el.
    fn se_ve(&self, i: usize, planos: &[[f32; 4]; 6]) -> bool {
        let c = &self.caja[i];
        planos.iter().all(|p| {
            let x = if p[0] > 0.0 { c[3] } else { c[0] };
            let y = if p[1] > 0.0 { c[4] } else { c[1] };
            let z = if p[2] > 0.0 { c[5] } else { c[2] };
            p[0] * x + p[1] * y + p[2] * z + p[3] >= 0.0
        })
    }

    /// Los pixeles que mide el elemento mas grande del trozo `i` visto desde
    /// el ojo (infinito si el ojo esta dentro de su caja).
    fn mide(&self, i: usize, e: [f32; 3], px_por_unidad: f32) -> f32 {
        let c = &self.caja[i];
        let d: f32 = (0..3)
            .map(|a| (c[a] - e[a]).max(0.0).max(e[a] - c[a + 3]).powi(2))
            .sum::<f32>()
            .sqrt();
        if d <= 1e-6 || self.tamano[i] <= 0.0 {
            f32::MAX
        } else {
            self.tamano[i] / d * px_por_unidad
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una rejilla de `n` x `n` cubos de 1 m separados 3 m, cada uno su
    /// elemento: 12 triangulos por cubo.
    fn rejilla(n: u32) -> (Vec<V3>, Vec<u32>) {
        let mut v = Vec::new();
        let mut idx = Vec::new();
        let caras = [
            [0, 1, 3, 2],
            [4, 6, 7, 5],
            [0, 4, 5, 1],
            [2, 3, 7, 6],
            [0, 2, 6, 4],
            [1, 5, 7, 3],
        ];
        for k in 0..n * n {
            let (x, y) = ((k % n) as f32 * 3.0, (k / n) as f32 * 3.0);
            let base = v.len() as u32;
            for i in 0..8u32 {
                v.push(V3 {
                    pos: [
                        x + (i & 1) as f32,
                        y + ((i >> 1) & 1) as f32,
                        ((i >> 2) & 1) as f32,
                    ],
                    normal: 0,
                    color: 0,
                    elemento: k,
                });
            }
            for f in caras {
                idx.extend([f[0], f[1], f[2], f[0], f[2], f[3]].map(|i| base + i));
            }
        }
        (v, idx)
    }

    /// Una camara que mira hacia +y desde `ojo` (como la de `ventana3d`:
    /// por filas, `0 <= z <= w`).
    fn mirando(ojo: [f32; 3]) -> [[f32; 4]; 4] {
        let (cerca, lejos) = (0.1f32, 1.0e7f32);
        let q = lejos / (lejos - cerca);
        // r = +x, u = +z, f = +y.
        let v = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [-ojo[0], -ojo[2], -ojo[1], 1.0],
        ];
        let p = [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, q, 1.0],
            [0.0, 0.0, -cerca * q, 0.0],
        ];
        let mut m = [[0f32; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                m[i][j] = (0..4).map(|k| v[i][k] * p[k][j]).sum();
            }
        }
        m
    }

    #[test]
    fn se_reordena_sin_perder_ni_repetir_triangulos() {
        let (v, idx) = rejilla(40);
        let (orden, t) = Trozos::de_con(&v, &idx, 3, 1600, 256, 1).unwrap();
        assert_eq!(orden.len(), idx.len());
        let mut a: Vec<[u32; 3]> = idx.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        let mut b: Vec<[u32; 3]> = orden.chunks_exact(3).map(|t| [t[0], t[1], t[2]]).collect();
        a.sort_unstable();
        b.sort_unstable();
        assert_eq!(a, b);
        // Los trozos cubren la lista entera, seguidos.
        let mut fin = 0;
        for i in 0..t.n() {
            assert_eq!(t.desde[i], fin);
            fin += t.cuantos[i];
        }
        assert_eq!(fin, t.n_indices());
        assert_eq!(t.n(), 19_200_usize.div_ceil(256));
    }

    #[test]
    fn lo_de_detras_y_lo_de_los_lados_no_se_pinta() {
        let (v, idx) = rejilla(40);
        let (_, t) = Trozos::de_con(&v, &idx, 3, 1600, 64, 1).unwrap();
        let mut s = Vec::new();
        // Desde fuera, mirando el modelo entero: todo.
        let todo = t.visibles(
            &mirando([60.0, -200.0, 0.5]),
            [60.0, -200.0, 0.5],
            500.0,
            0.0,
            10_000,
            &mut s,
        );
        assert_eq!(todo.trozos_vistos, todo.trozos);
        assert_eq!(todo.indices, idx.len() as u64);
        assert_eq!(s, vec![(0, idx.len() as u32)]);
        // Desde el medio, mirando hacia +y: lo de detras (la mitad) no.
        let medio = t.visibles(
            &mirando([60.0, 60.0, 0.5]),
            [60.0, 60.0, 0.5],
            500.0,
            0.0,
            10_000,
            &mut s,
        );
        assert!(medio.indices < idx.len() as u64 * 7 / 10, "{medio:?}");
        assert!(medio.trozos_vistos > 0);
        // Caso negativo: mirando al vacio (el modelo detras), nada.
        let nada = t.visibles(
            &mirando([60.0, 500.0, 0.5]),
            [60.0, 500.0, 0.5],
            500.0,
            0.0,
            10_000,
            &mut s,
        );
        assert_eq!(nada.indices, 0);
        assert!(s.is_empty());
    }

    #[test]
    fn de_muy_lejos_lo_diminuto_no_se_pinta_y_los_tramos_tienen_tope() {
        let (v, idx) = rejilla(40);
        let (_, t) = Trozos::de_con(&v, &idx, 3, 1600, 64, 1).unwrap();
        let mut s = Vec::new();
        let lejos = [60.0, -100_000.0, 0.5];
        // Cubos de 1,7 m a 100 km con 500 px por unidad: menos de un pixel.
        let v0 = t.visibles(&mirando(lejos), lejos, 500.0, 1.0, 10_000, &mut s);
        assert_eq!(v0.indices, 0, "{v0:?}");
        // Sin minimo, si.
        let v1 = t.visibles(&mirando(lejos), lejos, 500.0, 0.0, 10_000, &mut s);
        assert_eq!(v1.indices, idx.len() as u64);
        // Con tope: nunca mas tramos que el tope y nunca menos de lo visto.
        let ojo = [60.0, 60.0, 0.5];
        let mut todos = Vec::new();
        let libre = t.visibles(&mirando(ojo), ojo, 500.0, 0.0, 10_000, &mut todos);
        let con_tope = t.visibles(&mirando(ojo), ojo, 500.0, 0.0, 3, &mut s);
        assert!(
            con_tope.tramos <= 3 && libre.tramos > 3,
            "{libre:?} {con_tope:?}"
        );
        assert!(con_tope.indices >= libre.indices);
        for (d, n) in &todos {
            assert!(s.iter().any(|(a, m)| a <= d && d + n <= a + m));
        }
    }

    #[test]
    fn lo_detallado_va_en_sus_trozos_y_en_marcha_con_su_caja() {
        let (v, idx) = rejilla(40);
        // Los cubos de las columnas pares son «detallados».
        let det: Vec<bool> = (0..1600).map(|k| k % 2 == 0).collect();
        let (orden, t) = Trozos::de_todo(&v, &idx, 3, 1600, 64, 1, Some(&det)).unwrap();
        for i in 0..t.n() {
            let desde = t.desde[i] as usize;
            let tri = &orden[desde..desde + t.cuantos[i] as usize];
            assert!(
                tri.iter()
                    .all(|&k| det[v[k as usize].elemento as usize] == t.detallado[i])
            );
        }
        let mut s = Vec::new();
        let lejos = [60.0, -2_000.0, 0.5];
        let todo = t.visibles(&mirando(lejos), lejos, 500.0, 0.0, 10_000, &mut s);
        // De lejos los cubos miden poco: sin lo detallado (va con cajas).
        let sin = t.visibles_con(
            &mirando(lejos),
            lejos,
            500.0,
            0.0,
            Barato::QuitarBajo(1000.0),
            10_000,
            &mut s,
        );
        assert!(
            sin.indices * 10 < todo.indices * 6 && sin.indices > 0,
            "{sin:?} {todo:?}"
        );
        // Caso negativo: con un umbral diminuto, todo con su forma.
        let con = t.visibles_con(
            &mirando(lejos),
            lejos,
            500.0,
            0.0,
            Barato::QuitarBajo(0.01),
            10_000,
            &mut s,
        );
        assert_eq!(con.indices, todo.indices);
        // Y la lista de las cajas: solo lo que mide menos.
        let solo = t.visibles_con(
            &mirando(lejos),
            lejos,
            500.0,
            0.0,
            Barato::SoloBajo(0.01),
            10_000,
            &mut s,
        );
        assert_eq!(solo.indices, 0);
    }

    #[test]
    fn las_cajas_y_los_vertices_seguidos() {
        let (v, idx) = rejilla(2);
        let m = crate::modelo3d::Modelo3d {
            vertices: v,
            opacos: idx,
            elementos: vec![Default::default(); 4],
            ..Default::default()
        };
        // 12 triangulos por cubo: ninguno llega a detallado.
        assert!(detallados(&m).iter().all(|d| !d));
        let det = vec![true, false, true, false];
        let (vs, ix) = cajas(&m, &det, 100);
        assert_eq!((vs.len(), ix.len()), (48, 72));
        assert!(ix.iter().all(|i| (100..148).contains(i)));
        // Encogidas: dentro del cubo de 1 m.
        assert!(vs.iter().all(|q| q.pos[2] > 0.0 && q.pos[2] < 1.0));
        assert_eq!(vs[0].elemento, 0);
        let nuevo = contiguos(6, &[&[4, 2, 4], &[0]]);
        assert_eq!(nuevo, vec![2, 3, 1, 4, 0, 5]);
    }

    #[test]
    fn lo_chico_y_lo_roto_no_se_parte() {
        let (v, idx) = rejilla(4);
        assert!(Trozos::de(&v, &idx, 3, 16).is_none());
        let mut roto = idx.clone();
        roto[5] = 99_999;
        assert!(Trozos::de_con(&v, &roto, 3, 16, 8, 1).is_none());
    }
}
