//! **3D**: mallas de triangulos de lo que el plano tiene en 3D.
//!
//! - Solidos y superficies ACIS (3DSOLID, REGION, BODY, PLANESURFACE...):
//!   [`brep`] tesela cada cara recortada por sus lazos.
//! - MESH (subdivision, con sus niveles de suavizado), POLYLINE de caras y
//!   de M x N, 3DFACE, SOLID/TRACE y las entidades planas con espesor
//!   (LINE, CIRCLE, ARC, LWPOLYLINE, POLYLINE 2D, POINT...).
//! - INSERT y MINSERT con su transformacion 3D completa (OCS de la normal,
//!   escala, giro), como ejemplares de la malla de su bloque.
//!
//! [`modelo`] da el modelo 3D del espacio modelo y [`empaquetar`] su bufer
//! binario «LC3D» (para el visor 3D de PinDesk, la API en C, JNI y Wasm).

// Aritmetica de vectores y matrices de tamano fijo ([f64; 3], [u32; 3]...):
// los indices son constantes o modulo su largo y no pueden salirse.
#![allow(clippy::indexing_slicing)]

mod brep;
mod entidades;
mod paquete;
mod subd;
mod superficie;
mod triangular;

pub use brep::{Calidad, Informe};
pub use entidades::*;
pub use paquete::{empaquetar, resumen as resumen_paquete, MAGIA, VERSION};

/// La malla de un MESH con `nivel` subdivisiones (o las suyas).
pub fn malla_subd(m: &crate::modelo::MallaSubd, nivel: Option<u32>) -> Malla {
    subd::malla(m, nivel, 4_000_000)
}

use crate::modelo::P3;

/// Una malla de triangulos con normales por vertice.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Malla {
    pub posiciones: Vec<P3>,
    /// Unitarias, una por posicion.
    pub normales: Vec<P3>,
    /// Triangulos (de tres en tres), antihorarios vistos desde fuera.
    pub indices: Vec<u32>,
    /// Hay caras que se ven por los dos lados (laminas, REGION).
    pub dos_caras: bool,
}

impl Malla {
    pub fn triangulos(&self) -> usize {
        self.indices.len() / 3
    }

    pub fn vacia(&self) -> bool {
        self.indices.is_empty()
    }

    /// Agrega otra malla.
    pub fn unir(&mut self, o: &Malla) {
        let base = self.posiciones.len() as u32;
        self.posiciones.extend_from_slice(&o.posiciones);
        self.normales.extend_from_slice(&o.normales);
        self.indices.extend(o.indices.iter().map(|i| i + base));
        self.dos_caras |= o.dos_caras;
    }

    /// La caja (min, max), si tiene algo.
    pub fn caja(&self) -> Option<(P3, P3)> {
        let mut a = [f64::INFINITY; 3];
        let mut b = [f64::NEG_INFINITY; 3];
        for p in &self.posiciones {
            for k in 0..3 {
                a[k] = a[k].min(p[k]);
                b[k] = b[k].max(p[k]);
            }
        }
        (a[0] <= b[0]).then_some((a, b))
    }

    /// Los triangulos con los vertices soldados por posicion (a `eps`).
    pub fn soldada(&self, eps: f64) -> (Vec<P3>, Vec<[u32; 3]>) {
        let mut mapa: std::collections::HashMap<[i64; 3], u32> = std::collections::HashMap::new();
        let mut pts = Vec::new();
        let mut nuevo = Vec::with_capacity(self.posiciones.len());
        let q = |x: f64| (x / eps).round() as i64;
        for p in &self.posiciones {
            let k = [q(p[0]), q(p[1]), q(p[2])];
            let i = *mapa.entry(k).or_insert_with(|| {
                pts.push(*p);
                (pts.len() - 1) as u32
            });
            nuevo.push(i);
        }
        let mut tris = Vec::with_capacity(self.indices.len() / 3);
        for t in self.indices.chunks_exact(3) {
            let g = |k: usize| {
                t.get(k)
                    .and_then(|&i| nuevo.get(i as usize))
                    .copied()
                    .unwrap_or(0)
            };
            let (a, b, c) = (g(0), g(1), g(2));
            if a != b && b != c && a != c {
                tris.push([a, b, c]);
            }
        }
        (pts, tris)
    }

    /// Volumen con signo (positivo si es cerrada y las normales van hacia
    /// fuera) y area.
    pub fn volumen_y_area(&self) -> (f64, f64) {
        let mut v = 0.0;
        let mut a = 0.0;
        for t in self.indices.chunks_exact(3) {
            let p = |k: usize| {
                t.get(k)
                    .and_then(|&i| self.posiciones.get(i as usize))
                    .copied()
                    .unwrap_or([0.0; 3])
            };
            let (x, y, z) = (p(0), p(1), p(2));
            v += superficie::punto(x, superficie::cruz(y, z)) / 6.0;
            a += superficie::largo(superficie::cruz(
                superficie::resta(y, x),
                superficie::resta(z, x),
            )) / 2.0;
        }
        (v, a)
    }

    /// Aristas sin compensar tras soldar a `eps`: las que tienen distinto
    /// numero de triangulos en un sentido que en el otro (un agujero, o dos
    /// caras con la normal al reves). 0 = cerrada y orientada. Dos caras
    /// que comparten una cuerda interior (cuatro triangulos en una arista,
    /// dos en cada sentido) cuentan como cerradas.
    pub fn aristas_abiertas(&self, eps: f64) -> usize {
        let (_, tris) = self.soldada(eps);
        let mut m: std::collections::HashMap<(u32, u32), i32> = std::collections::HashMap::new();
        for t in &tris {
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                *m.entry((a, b)).or_insert(0) += 1;
            }
        }
        m.iter()
            .filter(|(&(a, b), &n)| n != m.get(&(b, a)).copied().unwrap_or(0))
            .count()
    }
}

/// Tesela unos datos ACIS (SAT o SAB).
pub fn teselar_acis(
    d: &crate::modelo::DatosAcis,
    c: &Calidad,
) -> crate::error::Resultado<(Malla, Informe)> {
    let m = crate::acis::leer(d, &crate::acis::LimitesAcis::default())?;
    let mut malla = Malla::default();
    let inf = brep::teselar(&m, c, &mut malla);
    Ok((malla, inf))
}
