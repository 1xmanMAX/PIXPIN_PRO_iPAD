//! Un bufer binario compacto de mallas con ejemplares, para dibujar rapido
//! (la API en C lo da tal cual; ver `include/lector_rvt.h`).
//!
//! Little-endian, sin relleno:
//!
//! ```text
//! "LRVM"            4 bytes
//! version   u32     1
//! unidad    f32     metros por unidad de las posiciones (0.3048: pies)
//! n_mallas  u32
//! n_elem    u32
//! mallas    n_mallas veces:
//!   n_vert  u32, n_ind u32
//!   pos     n_vert × 3 f32
//!   ind     n_ind u32 (triangulos)
//! elementos n_elem veces:
//!   id      u32     el ElementId
//!   malla   u32     su malla propia (indice) o 0xFFFFFFFF
//!   bandera u32     bit 0: es la geometria de un tipo (no dibujar suelto)
//!   n_ej    u32
//!   ejemplares n_ej veces: malla_elem u32 (indice en elementos), trf 12 f32
//! ```
//!
//! Un ejemplar apunta al elemento del tipo (que puede tener sus propios
//! ejemplares anidados); su `trf` es la matriz 3x3 por filas y el origen:
//! `p' = M·p + o`.

use super::GeometriaModelo;
use std::collections::{BTreeMap, BTreeSet};

pub const MAGIA: &[u8; 4] = b"LRVM";
pub const VERSION: u32 = 1;
pub const SIN_MALLA: u32 = u32::MAX;

fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn f32le(v: &mut Vec<u8>, x: f32) {
    v.extend_from_slice(&x.to_le_bytes());
}

/// Serializa la geometria. `incluir` elige los elementos (los tipos que sus
/// ejemplares necesitan entran siempre).
pub fn serializar(g: &GeometriaModelo, incluir: &dyn Fn(u32) -> bool) -> Vec<u8> {
    // Los elementos pedidos y, por cierre, los tipos que dibujan.
    let mut ids: BTreeSet<u32> = g
        .elementos
        .keys()
        .copied()
        .filter(|i| incluir(*i))
        .collect();
    let mut tipos: BTreeSet<u32> = BTreeSet::new();
    let mut pila: Vec<u32> = ids.iter().copied().collect();
    while let Some(i) = pila.pop() {
        if let Some(x) = g.elementos.get(&i) {
            for e in &x.ejemplares {
                if g.elementos.contains_key(&e.simbolo) && tipos.insert(e.simbolo) {
                    pila.push(e.simbolo);
                }
            }
        }
    }
    ids.extend(tipos.iter().copied());
    let orden: Vec<u32> = ids.into_iter().collect();
    let pos: BTreeMap<u32, u32> = orden
        .iter()
        .enumerate()
        .map(|(k, i)| (*i, k as u32))
        .collect();
    let mut v = Vec::new();
    v.extend_from_slice(MAGIA);
    u32le(&mut v, VERSION);
    f32le(&mut v, 0.3048);
    let mut mallas: Vec<u32> = Vec::new();
    for i in &orden {
        if g.elementos.get(i).is_some_and(|x| !x.malla.vacia()) {
            mallas.push(*i);
        }
    }
    let malla_de: BTreeMap<u32, u32> = mallas
        .iter()
        .enumerate()
        .map(|(k, i)| (*i, k as u32))
        .collect();
    u32le(&mut v, mallas.len() as u32);
    u32le(&mut v, orden.len() as u32);
    for i in &mallas {
        let m = &g.elementos[i].malla;
        u32le(&mut v, m.posiciones.len() as u32);
        u32le(&mut v, m.indices.len() as u32);
        for p in &m.posiciones {
            for c in p {
                f32le(&mut v, *c);
            }
        }
        for x in &m.indices {
            u32le(&mut v, *x);
        }
    }
    for i in &orden {
        let x = &g.elementos[i];
        u32le(&mut v, *i);
        u32le(&mut v, malla_de.get(i).copied().unwrap_or(SIN_MALLA));
        u32le(&mut v, u32::from(tipos.contains(i)));
        let ej: Vec<_> = x
            .ejemplares
            .iter()
            .filter(|e| pos.contains_key(&e.simbolo))
            .collect();
        u32le(&mut v, ej.len() as u32);
        for e in ej {
            u32le(&mut v, pos[&e.simbolo]);
            for c in e.transformacion {
                f32le(&mut v, c as f32);
            }
        }
    }
    v
}
