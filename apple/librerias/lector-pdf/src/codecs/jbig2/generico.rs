//! Regiones genéricas (6.2: plantillas 0–3 con píxeles AT, TPGD, SKIP, o MMR con el G4 propio) y de refinamiento
//! (6.3: plantillas 0 y 1, TPGR).
//!
//! El contexto se arma con ventanas que se desplazan por cada fila; cuando los píxeles AT están en su sitio nominal
//! caben en las ventanas y no hay que leerlos uno a uno. El orden de los bits es el mismo en los dos caminos (la norma
//! deja libre el orden, pero ha de ser fijo), y con él los contextos de SLTP salen de las figuras 8 a 11.

use super::mapa::Mapa;
use crate::codecs::mq::Mq;

#[derive(Clone, Debug)]
pub struct Generica {
    pub w: u32,
    pub h: u32,
    pub plantilla: u8,
    pub tpgd: bool,
    pub at: [(i8, i8); 4],
}

/// Los AT nominales (tabla 5).
pub const AT_NOMINAL: [[(i8, i8); 4]; 4] = [[(3, -1), (-3, -1), (2, -2), (-2, -2)], [(3, -1), (0, 0), (0, 0), (0, 0)], [(2, -1), (0, 0), (0, 0), (0, 0)], [(2, -1), (0, 0), (0, 0), (0, 0)]];

/// Contexto de SLTP de cada plantilla (figuras 8–11 en el orden de bits de abajo).
const SLTP: [usize; 4] = [0x9B25, 0x0795, 0x00E5, 0x0195];

pub fn contextos_genericos(plantilla: u8) -> usize {
    match plantilla {
        0 => 1 << 16,
        1 => 1 << 13,
        _ => 1 << 10,
    }
}

/// Decodifica una región genérica con codificación aritmética.
/// `cx`: los contextos (se pueden reutilizar entre llamadas, como en los diccionarios de símbolos).
pub fn generica(mq: &mut Mq, g: &Generica, cx: &mut [u8], saltar: Option<&Mapa>) -> Option<Mapa> {
    let mut m = Mapa::nuevo(g.w, g.h, false)?;
    if g.w == 0 || g.h == 0 {
        return Some(m);
    }
    let t = g.plantilla.min(3) as usize;
    if cx.len() < contextos_genericos(t as u8) {
        return None;
    }
    let nominal = g.at[..if t == 0 { 4 } else { 1 }] == AT_NOMINAL[t][..if t == 0 { 4 } else { 1 }];
    let mut ltp = 0u32;
    let w = g.w as i64;
    let mut f1 = vec![0u8; m.fila + 4];
    let mut f2 = vec![0u8; m.fila + 4];
    for y in 0..g.h as i64 {
        if g.tpgd {
            ltp ^= mq.bit(&mut cx[SLTP[t]]);
            if ltp == 1 {
                m.repetir_fila(y as u32);
                continue;
            }
        }
        // Ventanas: r2 = fila y-2, r1 = fila y-1, r0 = fila y (lo ya decodificado).
        // Cada ventana guarda los bits desde la izquierda hasta x + adelanto; se recarga byte a byte.
        let (ad2, ad1): (i64, i64) = match (t, nominal) {
            (0, true) => (2, 3),
            (0, false) => (1, 2),
            (1, true) => (2, 3),
            (1, false) => (2, 2),
            (2, true) => (1, 2),
            (2, false) => (1, 1),
            (3, true) => (0, 2),
            _ => (0, 1),
        };
        // Las dos filas de arriba, con bytes de ceros de margen (los bits de más allá del ancho ya son 0).
        let fb = m.fila;
        f2.fill(0);
        f1.fill(0);
        if y >= 2 {
            f2[..fb].copy_from_slice(&m.d[(y as usize - 2) * fb..(y as usize - 1) * fb]);
        }
        if y >= 1 {
            f1[..fb].copy_from_slice(&m.d[(y as usize - 1) * fb..y as usize * fb]);
        }
        if saltar.is_none() && nominal {
            let base = y as usize * fb;
            let fila = &mut m.d[base..base + fb];
            match t {
                0 => fila_rapida::<0>(mq, cx, &f1, &f2, fila, w as usize),
                1 => fila_rapida::<1>(mq, cx, &f1, &f2, fila, w as usize),
                2 => fila_rapida::<2>(mq, cx, &f1, &f2, fila, w as usize),
                _ => fila_rapida::<3>(mq, cx, &f1, &f2, fila, w as usize),
            }
            continue;
        }
        let bit_de = |f: &[u8], n: i64| -> u32 { if n < 0 { 0 } else { ((f[(n >> 3) as usize] >> (7 - (n & 7))) & 1) as u32 } };
        let mut r2: u32 = 0;
        let mut r1: u32 = 0;
        let mut r0: u32 = 0;
        for k in (ad2 - 31).max(-8)..ad2 {
            r2 = (r2 << 1) | bit_de(&f2, k);
        }
        for k in (ad1 - 31).max(-8)..ad1 {
            r1 = (r1 << 1) | bit_de(&f1, k);
        }
        let base = y as usize * m.fila;
        for x in 0..w {
            // Desplaza las ventanas: entra la columna x + adelanto.
            r2 = (r2 << 1) | bit_de(&f2, x + ad2);
            r1 = (r1 << 1) | bit_de(&f1, x + ad1);
            let saltado = saltar.map(|s| s.px(x, y) == 1).unwrap_or(false);
            let ctx: usize = if saltado { 0 } else { match t {
                0 => {
                    if nominal {
                        // r2: columnas x-2..x+2 (5 bits), r1: x-3..x+3 (7), r0: x-4..x-1 (4).
                        (((r2 & 0x1F) << 11) | ((r1 & 0x7F) << 4) | (r0 & 0xF)) as usize
                    } else {
                        // r2: x-1..x+1 (3), r1: x-2..x+2 (5), y los AT en sus huecos.
                        let a = |i: usize| m.px(x + g.at[i].0 as i64, y + g.at[i].1 as i64);
                        ((a(3) << 15) | ((r2 & 7) << 12) | (a(2) << 11) | (a(1) << 10) | ((r1 & 0x1F) << 5) | (a(0) << 4) | (r0 & 0xF)) as usize
                    }
                }
                1 => {
                    // r2: x-1..x+2 (4), r1: x-2..x+2 (5) + A1 (3,-1), r0: x-3..x-1 (3).
                    if nominal {
                        (((r2 & 0xF) << 9) | ((r1 & 0x3F) << 3) | (r0 & 7)) as usize
                    } else {
                        let a = m.px(x + g.at[0].0 as i64, y + g.at[0].1 as i64);
                        (((r2 & 0xF) << 9) | ((r1 & 0x1F) << 4) | (a << 3) | (r0 & 7)) as usize
                    }
                }
                2 => {
                    // r2: x-1..x+1 (3), r1: x-2..x+1 (4) + A1 (2,-1), r0: x-2..x-1 (2).
                    if nominal {
                        (((r2 & 7) << 7) | ((r1 & 0x1F) << 2) | (r0 & 3)) as usize
                    } else {
                        let a = m.px(x + g.at[0].0 as i64, y + g.at[0].1 as i64);
                        (((r2 & 7) << 7) | ((r1 & 0xF) << 3) | (a << 2) | (r0 & 3)) as usize
                    }
                }
                _ => {
                    // r1: x-3..x+1 (5) + A1 (2,-1), r0: x-4..x-1 (4).
                    if nominal {
                        (((r1 & 0x3F) << 4) | (r0 & 0xF)) as usize
                    } else {
                        let a = m.px(x + g.at[0].0 as i64, y + g.at[0].1 as i64);
                        (((r1 & 0x1F) << 5) | (a << 4) | (r0 & 0xF)) as usize
                    }
                }
            } };
            let v = if saltado { 0 } else { mq.bit(&mut cx[ctx]) };
            r0 = (r0 << 1) | v;
            // Al momento (no al acabar el byte): un AT puede mirar el píxel de al lado en esta misma fila.
            m.d[base + (x >> 3) as usize] |= (v as u8) << (7 - (x & 7));
        }
    }
    Some(m)
}

/// Una fila con los AT en su sitio nominal y sin SKIP: las ventanas se cargan de 8 en 8 columnas.
#[inline(always)]
fn fila_rapida<const T: usize>(mq: &mut Mq, cx: &mut [u8], f1: &[u8], f2: &[u8], fila: &mut [u8], w: usize) {
    let (ad2, ad1): (u32, u32) = match T {
        0 => (2, 3),
        1 => (2, 3),
        2 => (1, 2),
        _ => (0, 2),
    };
    let mut r2: u32 = if ad2 > 0 { (f2[0] as u32) >> (8 - ad2) } else { 0 };
    let mut r1: u32 = (f1[0] as u32) >> (8 - ad1);
    let mut r0: u32 = 0;
    let nb = w.div_ceil(8);
    for bx in 0..nb {
        let n2 = super::mapa::ocho_bits(f2, (bx * 8) as i64 + ad2 as i64) as u32;
        let n1 = super::mapa::ocho_bits(f1, (bx * 8) as i64 + ad1 as i64) as u32;
        let mut out = 0u8;
        let fin = (w - bx * 8).min(8);
        // Blanco alrededor (contexto 0) y el blanco es lo más probable: las decisiones que no renormalizan, de golpe.
        let mut k0 = 0;
        let (m2, m1, m0): (u32, u32, u32) = match T {
            0 => (0x1F, 0x7F, 0xF),
            1 => (0xF, 0x3F, 7),
            2 => (7, 0x1F, 3),
            _ => (0, 0x3F, 0xF),
        };
        if n1 == 0 && n2 == 0 && r2 & m2 == 0 && r1 & m1 == 0 && r0 & m0 == 0 && cx[0] & 1 == 0 {
            k0 = mq.mps_seguidos(&cx[0], fin as u32) as usize;
            if k0 > 0 {
                r2 <<= k0;
                r1 <<= k0;
                r0 <<= k0;
            }
        }
        for k in k0..fin {
            r2 = (r2 << 1) | ((n2 >> (7 - k)) & 1);
            r1 = (r1 << 1) | ((n1 >> (7 - k)) & 1);
            let ctx = match T {
                0 => ((r2 & 0x1F) << 11) | ((r1 & 0x7F) << 4) | (r0 & 0xF),
                1 => ((r2 & 0xF) << 9) | ((r1 & 0x3F) << 3) | (r0 & 7),
                2 => ((r2 & 7) << 7) | ((r1 & 0x1F) << 2) | (r0 & 3),
                _ => ((r1 & 0x3F) << 4) | (r0 & 0xF),
            } as usize;
            let v = mq.bit(&mut cx[ctx]);
            r0 = (r0 << 1) | v;
            out |= (v as u8) << (7 - k);
        }
        fila[bx] = out;
    }
}

/// Región genérica en MMR (6.2.6): el G4 propio con negro = 1. Devuelve el mapa y los bytes usados.
pub fn mmr(datos: &[u8], w: u32, h: u32) -> Option<(Mapa, usize)> {
    use crate::codecs::ccitt;
    let mut m = Mapa::nuevo(w, h, false)?;
    if w == 0 || h == 0 {
        return Some((m, 0));
    }
    let p = ccitt::Parametros { k: -1, columnas: w, filas: h, alineado: false, fin_de_linea: false, fin_de_bloque: true, negro_es_1: true, max_filas: h };
    let s = ccitt::decodificar(datos, &p);
    let n = m.d.len().min(s.datos.len());
    m.d[..n].copy_from_slice(&s.datos[..n]);
    Some((m, s.bytes_usados))
}

#[derive(Clone, Debug)]
pub struct Refinamiento {
    pub w: u32,
    pub h: u32,
    pub plantilla: u8,
    pub dx: i64,
    pub dy: i64,
    pub tpgr: bool,
    pub at: [(i8, i8); 2],
}

pub fn contextos_refinamiento(plantilla: u8) -> usize {
    if plantilla == 0 {
        1 << 13
    } else {
        1 << 10
    }
}

/// Decodifica una región de refinamiento (6.3.5) sobre `refe`.
pub fn refinamiento(mq: &mut Mq, r: &Refinamiento, refe: &Mapa, cx: &mut [u8]) -> Option<Mapa> {
    let mut m = Mapa::nuevo(r.w, r.h, false)?;
    if r.w == 0 || r.h == 0 {
        return Some(m);
    }
    if cx.len() < contextos_refinamiento(r.plantilla) {
        return None;
    }
    // Orden de los bits (de mayor a menor). Plantilla 0: actual (-1,-1)=RA1 (0,-1) (1,-1) (-1,0), referencia
    // (-1,-1)=RA2 (0,-1) (1,-1) (-1,0) (0,0) (1,0) (-1,1) (0,1) (1,1). Plantilla 1: actual (-1,-1) (0,-1) (1,-1)
    // (-1,0), referencia (0,-1) (-1,0) (0,0) (1,0) (0,1) (1,1). El SLTP: solo la referencia (0,0) a 1 (figuras 14, 15).
    let sltp = if r.plantilla == 0 { 1 << 4 } else { 1 << 3 };
    let mut ltp = 0u32;
    let w = r.w as i64;
    for y in 0..r.h as i64 {
        if r.tpgr {
            ltp ^= mq.bit(&mut cx[sltp]);
        }
        let ry = y - r.dy;
        for x in 0..w {
            let rx = x - r.dx;
            let p = |xx: i64, yy: i64| refe.px(xx, yy);
            if ltp == 1 {
                // TPGR: si los 3×3 de la referencia son iguales, el píxel es ese valor.
                let c = p(rx, ry);
                let mut iguales = true;
                'f: for j in -1..=1 {
                    for i in -1..=1 {
                        if p(rx + i, ry + j) != c {
                            iguales = false;
                            break 'f;
                        }
                    }
                }
                if iguales {
                    if c == 1 {
                        m.poner(x as u32, y as u32, 1);
                    }
                    continue;
                }
            }
            let ctx = if r.plantilla == 0 {
                let a1 = m.px(x + r.at[0].0 as i64, y + r.at[0].1 as i64);
                let a2 = p(rx + r.at[1].0 as i64, ry + r.at[1].1 as i64);
                (a1 << 12)
                    | (m.px(x, y - 1) << 11)
                    | (m.px(x + 1, y - 1) << 10)
                    | (m.px(x - 1, y) << 9)
                    | (a2 << 8)
                    | (p(rx, ry - 1) << 7)
                    | (p(rx + 1, ry - 1) << 6)
                    | (p(rx - 1, ry) << 5)
                    | (p(rx, ry) << 4)
                    | (p(rx + 1, ry) << 3)
                    | (p(rx - 1, ry + 1) << 2)
                    | (p(rx, ry + 1) << 1)
                    | p(rx + 1, ry + 1)
            } else {
                (m.px(x - 1, y - 1) << 9)
                    | (m.px(x, y - 1) << 8)
                    | (m.px(x + 1, y - 1) << 7)
                    | (m.px(x - 1, y) << 6)
                    | (p(rx, ry - 1) << 5)
                    | (p(rx - 1, ry) << 4)
                    | (p(rx, ry) << 3)
                    | (p(rx + 1, ry) << 2)
                    | (p(rx, ry + 1) << 1)
                    | p(rx + 1, ry + 1)
            } as usize;
            if mq.bit(&mut cx[ctx]) == 1 {
                m.poner(x as u32, y as u32, 1);
            }
        }
    }
    Some(m)
}
