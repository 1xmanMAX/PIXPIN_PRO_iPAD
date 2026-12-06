//! Diccionarios de patrones (6.7, 7.4.4) y regiones de medios tonos (6.6, 7.4.5) con la imagen de grises del anexo C.

use super::generico::{self, contextos_genericos, Generica};
use super::mapa::{Mapa, Op};
use super::simbolos::log2_techo;
use crate::codecs::mq::Mq;

/// Decodifica un diccionario de patrones: `datos` es lo que sigue a la cabecera de 7 bytes.
pub fn patrones(mmr: bool, plantilla: u8, pw: u32, ph: u32, graymax: u32, datos: &[u8]) -> Option<Vec<Mapa>> {
    let n = graymax.checked_add(1)?;
    if pw == 0 || ph == 0 || n as u64 * pw as u64 * ph as u64 > super::mapa::MAX_BITS || n > 1 << 16 {
        return None;
    }
    let w = n * pw;
    let colectivo = if mmr {
        generico::mmr(datos, w, ph)?.0
    } else {
        let at = [((-(pw as i32)).max(-128) as i8, 0), (-3, -1), (2, -2), (-2, -2)];
        let g = Generica { w, h: ph, plantilla, tpgd: false, at };
        let mut cx = vec![0u8; contextos_genericos(plantilla)];
        let mut mq = Mq::nuevo(datos);
        // AT1 = (−HDPW, 0) puede salir del campo de la figura 7: se usa tal cual con el camino general.
        if pw > 128 {
            return generica_at_lejano(&mut mq, w, ph, plantilla, pw, &mut cx).map(|c| (0..n).map(|i| c.recorte(i * pw, pw)).collect());
        }
        generico::generica(&mut mq, &g, &mut cx, None)?
    };
    Some((0..n).map(|i| colectivo.recorte(i * pw, pw)).collect())
}

/// Patrones de más de 128 píxeles de ancho: el AT1 (−HDPW, 0) no cabe en un `i8`.
fn generica_at_lejano(mq: &mut Mq, w: u32, h: u32, plantilla: u8, pw: u32, cx: &mut [u8]) -> Option<Mapa> {
    // Se decodifica píxel a píxel con el mismo orden de bits que `generica` (sin TPGD ni SKIP).
    let mut m = Mapa::nuevo(w, h, false)?;
    let px = |m: &Mapa, x: i64, y: i64| m.px(x, y);
    for y in 0..h as i64 {
        for x in 0..w as i64 {
            let a1 = px(&m, x - pw as i64, y);
            let ctx = match plantilla {
                0 => {
                    (px(&m, x - 2, y - 2) << 15)
                        | (px(&m, x - 1, y - 2) << 14)
                        | (px(&m, x, y - 2) << 13)
                        | (px(&m, x + 1, y - 2) << 12)
                        | (px(&m, x + 2, y - 2) << 11)
                        | (px(&m, x - 3, y - 1) << 10)
                        | (px(&m, x - 2, y - 1) << 9)
                        | (px(&m, x - 1, y - 1) << 8)
                        | (px(&m, x, y - 1) << 7)
                        | (px(&m, x + 1, y - 1) << 6)
                        | (px(&m, x + 2, y - 1) << 5)
                        | (a1 << 4)
                        | (px(&m, x - 4, y) << 3)
                        | (px(&m, x - 3, y) << 2)
                        | (px(&m, x - 2, y) << 1)
                        | px(&m, x - 1, y)
                }
                1 => {
                    let mut c = 0;
                    for i in -1..=2 {
                        c = (c << 1) | px(&m, x + i, y - 2);
                    }
                    for i in -2..=2 {
                        c = (c << 1) | px(&m, x + i, y - 1);
                    }
                    c = (c << 1) | a1;
                    for i in -3..=-1 {
                        c = (c << 1) | px(&m, x + i, y);
                    }
                    c
                }
                2 => {
                    let mut c = 0;
                    for i in -1..=1 {
                        c = (c << 1) | px(&m, x + i, y - 2);
                    }
                    for i in -2..=1 {
                        c = (c << 1) | px(&m, x + i, y - 1);
                    }
                    c = (c << 1) | a1;
                    for i in -2..=-1 {
                        c = (c << 1) | px(&m, x + i, y);
                    }
                    c
                }
                _ => {
                    let mut c = 0;
                    for i in -3..=1 {
                        c = (c << 1) | px(&m, x + i, y - 1);
                    }
                    c = (c << 1) | a1;
                    for i in -4..=-1 {
                        c = (c << 1) | px(&m, x + i, y);
                    }
                    c
                }
            } as usize;
            if mq.bit(&mut cx[ctx]) == 1 {
                m.poner(x as u32, y as u32, 1);
            }
        }
    }
    Some(m)
}

#[derive(Clone, Debug)]
pub struct MediosTonos {
    pub w: u32,
    pub h: u32,
    pub mmr: bool,
    pub plantilla: u8,
    pub saltar: bool,
    pub op: Op,
    pub defecto: bool,
    pub gw: u32,
    pub gh: u32,
    pub gx: i64,
    pub gy: i64,
    pub rx: i64,
    pub ry: i64,
}

/// Decodifica una región de medios tonos (6.6.5) con los patrones dados.
pub fn medios_tonos(p: &MediosTonos, pats: &[Mapa], datos: &[u8]) -> Option<Mapa> {
    let mut reg = Mapa::nuevo(p.w, p.h, p.defecto)?;
    if pats.is_empty() {
        return Some(reg);
    }
    let (pw, ph) = (pats[0].w as i64, pats[0].h as i64);
    if p.gw as u64 * p.gh as u64 * (pw * ph).max(1) as u64 > 4 * super::mapa::MAX_BITS {
        return None;
    }
    // Trabajo acotado a la región: más celdas que píxeles no pintan nada útil, y las decisiones de los planos de
    // grises, como mucho el doble de sus píxeles (un archivo roto podría pedir cientos de millones).
    let bpp = log2_techo(pats.len() as u64).max(1);
    let celdas = p.gw as u64 * p.gh as u64;
    let area = (p.w as u64 * p.h as u64).max(1 << 16);
    if celdas > area || celdas * bpp as u64 > area * 2 {
        return None;
    }
    if celdas == 0 {
        return Some(reg);
    }
    let pos = |mg: i64, ng: i64| ((p.gx + mg * p.ry + ng * p.rx) >> 8, (p.gy + mg * p.rx - ng * p.ry) >> 8);
    let skip = if p.saltar && !p.mmr {
        let mut s = Mapa::nuevo(p.gw, p.gh, false)?;
        for mg in 0..p.gh as i64 {
            for ng in 0..p.gw as i64 {
                let (x, y) = pos(mg, ng);
                if x + pw <= 0 || x >= p.w as i64 || y + ph <= 0 || y >= p.h as i64 {
                    s.poner(ng as u32, mg as u32, 1);
                }
            }
        }
        Some(s)
    } else {
        None
    };
    let grises = grises(p.mmr, p.plantilla, bpp, p.gw, p.gh, skip.as_ref(), datos)?;
    for mg in 0..p.gh as i64 {
        for ng in 0..p.gw as i64 {
            let (x, y) = pos(mg, ng);
            let g = grises[(mg as usize) * p.gw as usize + ng as usize] as usize;
            let pat = &pats[g.min(pats.len() - 1)];
            reg.combinar(pat, x, y, p.op);
        }
    }
    Some(reg)
}

/// Anexo C: la imagen de grises por planos de bits en código Gray.
fn grises(mmr: bool, plantilla: u8, bpp: u32, w: u32, h: u32, skip: Option<&Mapa>, datos: &[u8]) -> Option<Vec<u32>> {
    let n = w as usize * h as usize;
    let mut v = vec![0u32; n];
    let at = [(if plantilla <= 1 { 3 } else { 2 }, -1), (-3, -1), (2, -2), (-2, -2)];
    let g = Generica { w, h, plantilla, tpgd: false, at };
    let mut cx = vec![0u8; contextos_genericos(plantilla)];
    let mut mq = if mmr { None } else { Some(Mq::nuevo(datos)) };
    let mut off = 0usize;
    let mut anterior: Option<Mapa> = None;
    for j in (0..bpp).rev() {
        let mut plano = match &mut mq {
            Some(mq) => generico::generica(mq, &g, &mut cx, skip)?,
            None => {
                let (m, usados) = generico::mmr(datos.get(off..)?, w, h)?;
                off += usados.max(1);
                m
            }
        };
        if let Some(a) = &anterior {
            for (d, s) in plano.d.iter_mut().zip(a.d.iter()) {
                *d ^= *s;
            }
        }
        for y in 0..h {
            let f = plano.fila(y);
            for x in 0..w as usize {
                if (f[x >> 3] >> (7 - (x & 7))) & 1 == 1 {
                    v[y as usize * w as usize + x] |= 1 << j;
                }
            }
        }
        anterior = Some(plano);
    }
    Some(v)
}
