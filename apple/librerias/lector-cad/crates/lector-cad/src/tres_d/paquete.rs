//! El bufer binario «LC3D» del modelo 3D, para el visor 3D de PinDesk, la
//! API en C, JNI y Wasm. Sigue la idea del «LRVM» de lector-rvt (mallas
//! compartidas y ejemplares con su matriz 3x4) con normales como «LIFC» y
//! un origen en f64 para no perder precision en f32 con coordenadas
//! grandes. Little-endian, sin relleno:
//!
//! ```text
//! "LC3D"              4 bytes
//! version     u32     1
//! unidad      f64     metros por unidad del plano
//! origen      f64 x3  se resta a las posiciones del espacio modelo y a las
//!                     traslaciones de sus ejemplares (el centro de la caja)
//! tiene_caja  u32     0/1
//! caja        f64 x6  min x, y, z, max x, y, z (en el mundo, sin restar)
//! n_capas     u32
//!   capas     n veces: nombre (u32 largo + UTF-8), rgba u8 x4, flags u32
//!             (bit 0: visible)
//! n_mallas    u32
//!   mallas    n veces: n_vert u32, n_ind u32, flags u32 (bit 0: dos caras),
//!             pos f32 x3n, nor f32 x3n, ind u32 x n_ind (triangulos)
//! n_bloques   u32     los bloques; el ultimo es el espacio modelo
//!   bloques   n veces:
//!     nombre        u32 largo + UTF-8
//!     n_partes      u32
//!       partes      handle u64, malla u32, capa i32 (-1: la del INSERT),
//!                   rgba u8 x4, flags u32 (bit 0: color del INSERT)
//!     n_ejemplares  u32
//!       ejemplares  handle u64, bloque u32, capa i32, rgba u8 x4, flags u32,
//!                   matriz f32 x12 (3x3 por filas y la traslacion:
//!                   p' = M·p + t; del bloque al que lo contiene)
//! ```
//!
//! Las mallas de las partes del espacio modelo van con el origen restado;
//! las de los bloques, en el sistema del bloque.

use super::entidades::{Bloque3d, Modelo3d};
use crate::geom::Matriz;

pub const MAGIA: &[u8; 4] = b"LC3D";
pub const VERSION: u32 = 1;

fn u32le(v: &mut Vec<u8>, x: u32) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn f64le(v: &mut Vec<u8>, x: f64) {
    v.extend_from_slice(&x.to_le_bytes());
}
fn texto(v: &mut Vec<u8>, s: &str) {
    u32le(v, s.len() as u32);
    v.extend_from_slice(s.as_bytes());
}

/// Serializa el modelo 3D.
pub fn empaquetar(m: &Modelo3d) -> Vec<u8> {
    let origen = m
        .caja
        .map(|(a, b)| {
            [
                (a[0] + b[0]) / 2.0,
                (a[1] + b[1]) / 2.0,
                (a[2] + b[2]) / 2.0,
            ]
        })
        .unwrap_or([0.0; 3]);
    let del_modelo: std::collections::HashSet<u32> =
        m.modelo.partes.iter().map(|p| p.malla).collect();
    let mut v = Vec::new();
    v.extend_from_slice(MAGIA);
    u32le(&mut v, VERSION);
    f64le(&mut v, m.metros_por_unidad);
    for c in origen {
        f64le(&mut v, c);
    }
    u32le(&mut v, u32::from(m.caja.is_some()));
    let (a, b) = m.caja.unwrap_or(([0.0; 3], [0.0; 3]));
    for c in a.iter().chain(b.iter()) {
        f64le(&mut v, *c);
    }
    u32le(&mut v, m.capas.len() as u32);
    for c in &m.capas {
        texto(&mut v, &c.nombre);
        v.extend_from_slice(&c.color);
        u32le(&mut v, u32::from(c.visible));
    }
    u32le(&mut v, m.mallas.len() as u32);
    for (k, x) in m.mallas.iter().enumerate() {
        let restar = if del_modelo.contains(&(k as u32)) {
            origen
        } else {
            [0.0; 3]
        };
        u32le(&mut v, x.posiciones.len() as u32);
        u32le(&mut v, x.indices.len() as u32);
        u32le(&mut v, u32::from(x.dos_caras));
        for p in &x.posiciones {
            for (c, o) in p.iter().zip(restar) {
                v.extend_from_slice(&((c - o) as f32).to_le_bytes());
            }
        }
        for n in &x.normales {
            for c in n {
                v.extend_from_slice(&(*c as f32).to_le_bytes());
            }
        }
        for i in &x.indices {
            u32le(&mut v, *i);
        }
    }
    u32le(&mut v, m.bloques.len() as u32 + 1);
    for b in &m.bloques {
        bloque(&mut v, b, [0.0; 3]);
    }
    bloque(&mut v, &m.modelo, origen);
    v
}

fn bloque(v: &mut Vec<u8>, b: &Bloque3d, origen: [f64; 3]) {
    texto(v, &b.nombre);
    u32le(v, b.partes.len() as u32);
    for p in &b.partes {
        v.extend_from_slice(&p.handle.to_le_bytes());
        u32le(v, p.malla);
        v.extend_from_slice(&p.capa.map_or(-1, |c| c as i32).to_le_bytes());
        v.extend_from_slice(&p.color.unwrap_or([255; 4]));
        u32le(v, u32::from(p.color.is_none()));
    }
    u32le(v, b.ejemplares.len() as u32);
    for e in &b.ejemplares {
        v.extend_from_slice(&e.handle.to_le_bytes());
        u32le(v, e.bloque);
        v.extend_from_slice(&e.capa.map_or(-1, |c| c as i32).to_le_bytes());
        v.extend_from_slice(&e.color.unwrap_or([255; 4]));
        u32le(v, u32::from(e.color.is_none()));
        matriz(v, &e.matriz, origen);
    }
}

fn matriz(v: &mut Vec<u8>, m: &Matriz, origen: [f64; 3]) {
    for fila in &m.0 {
        for c in fila.iter().take(3) {
            v.extend_from_slice(&(*c as f32).to_le_bytes());
        }
    }
    for (i, fila) in m.0.iter().enumerate() {
        let o = origen.get(i).copied().unwrap_or(0.0);
        v.extend_from_slice(&((fila[3] - o) as f32).to_le_bytes());
    }
}

/// Lee un bufer «LC3D» (para las pruebas y para comprobar enlaces): las
/// cuentas de capas, mallas, bloques y triangulos.
pub fn resumen(b: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let mut p = 0usize;
    let mut toma = |n: usize| -> Option<&[u8]> {
        let s = b.get(p..p.checked_add(n)?)?;
        p += n;
        Some(s)
    };
    if toma(4)? != MAGIA {
        return None;
    }
    let u = |s: &[u8]| -> Option<u32> { Some(u32::from_le_bytes(s.try_into().ok()?)) };
    if u(toma(4)?)? != VERSION {
        return None;
    }
    toma(8 + 24 + 4 + 48)?;
    let nc = u(toma(4)?)? as usize;
    for _ in 0..nc {
        let n = u(toma(4)?)? as usize;
        toma(n + 8)?;
    }
    let nm = u(toma(4)?)? as usize;
    let mut tris = 0usize;
    for _ in 0..nm {
        let nv = u(toma(4)?)? as usize;
        let ni = u(toma(4)?)? as usize;
        toma(4)?;
        toma(nv.checked_mul(24)?.checked_add(ni.checked_mul(4)?)?)?;
        tris += ni / 3;
    }
    let nb = u(toma(4)?)? as usize;
    for _ in 0..nb {
        let n = u(toma(4)?)? as usize;
        toma(n)?;
        let np = u(toma(4)?)? as usize;
        toma(np.checked_mul(24)?)?;
        let ne = u(toma(4)?)? as usize;
        toma(ne.checked_mul(24 + 48)?)?;
    }
    (p == b.len()).then_some((nc, nm, nb, tris))
}
