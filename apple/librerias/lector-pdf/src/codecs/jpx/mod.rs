//! **JPEG 2000 parte 1** (`JPXDecode`, ISO 32000-1 7.4.9), propio, escrito desde ITU-T T.800 (08/2002) |
//! ISO/IEC 15444-1: el formato JP2 (cajas `jp2h`, `ihdr`, `colr`, `pclr`, `cmap`, `cdef`, `jp2c`) y el flujo de
//! código crudo (J2K); teselas, componentes submuestreados, 5-3 y 9-7, MCT reversible e irreversible, las cinco
//! progresiones con POC, capas, recintos, PPM/PPT, SOP/EPH, ROI (Maxshift) y todos los estilos de bloque.
//!
//! Sabe **decodificar a menos resolución** (descartando niveles de ondículas): para pintar una imagen enorme en una
//! pantalla pequeña no hace falta reconstruirla entera. Lo que no es de la parte 1 (HTJ2K, parte 2) da error.

pub mod flujo;
pub mod ondas;
pub mod t1;
pub mod teselas;

use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, PartialEq)]
pub enum Fallo {
    Corto,
    Formato(&'static str),
    NoSoportado(&'static str),
    Cancelado,
    Limite,
}

/// El espacio de color que dice el propio archivo (caja `colr`).
#[derive(Debug, Clone, PartialEq)]
pub enum Espacio {
    Gris,
    Rgb,
    Cmyk,
    /// sYCC (enumerado 18): se convierte a RGB al montar.
    Desconocido,
}

#[derive(Debug, Clone)]
pub struct Imagen {
    pub w: u32,
    pub h: u32,
    /// Canales de color (tras la paleta), entrelazados, 8 bits.
    pub n: usize,
    pub datos: Vec<u8>,
    pub alfa: Option<Vec<u8>>,
    pub espacio: Espacio,
    /// El perfil ICC de la caja `colr` (métodos 2 y 3), si hay.
    pub icc: Option<Vec<u8>>,
    /// Cuántos niveles se descartaron (la imagen sale 2^reduccion veces más pequeña).
    pub reduccion: u32,
    /// Bits de las muestras originales (del primer componente).
    pub bits: u32,
    /// Si hubo paleta (`pclr`): entonces `datos` ya son colores.
    pub con_paleta: bool,
}

#[derive(Clone, Debug)]
pub struct Opciones<'a> {
    /// Niveles de resolución que descartar como mínimo.
    pub reducir: u32,
    /// Si la imagen pasa de esto (píxeles), se descartan más niveles hasta caber.
    pub max_pixeles: u64,
    pub cancelar: Option<&'a AtomicBool>,
}

impl Default for Opciones<'_> {
    fn default() -> Self {
        Opciones { reducir: 0, max_pixeles: 64_000_000, cancelar: None }
    }
}

struct CajasJp2<'a> {
    codigo: &'a [u8],
    enumerado: Option<u32>,
    icc: Option<Vec<u8>>,
    /// (bits por columna con signo, entradas[fila][columna]).
    paleta: Option<(Vec<(u32, bool)>, Vec<Vec<u32>>)>,
    /// (componente, tipo 0 directo / 1 paleta, columna).
    cmap: Vec<(u16, u8, u8)>,
    /// (canal, tipo, asociación).
    cdef: Vec<(u16, u16, u16)>,
}

fn cajas(d: &[u8]) -> Result<CajasJp2<'_>, Fallo> {
    let mut c = CajasJp2 { codigo: &[], enumerado: None, icc: None, paleta: None, cmap: Vec::new(), cdef: Vec::new() };
    fn recorrer<'a>(d: &'a [u8], c: &mut CajasJp2<'a>, nivel: u32) -> Result<(), Fallo> {
        let mut i = 0usize;
        while i + 8 <= d.len() {
            let lbox = u32::from_be_bytes(d[i..i + 4].try_into().unwrap()) as u64;
            let tipo = &d[i + 4..i + 8];
            let (cab, largo) = if lbox == 1 {
                let x = u64::from_be_bytes(d.get(i + 8..i + 16).ok_or(Fallo::Corto)?.try_into().unwrap());
                (16usize, x)
            } else if lbox == 0 {
                (8, (d.len() - i) as u64)
            } else {
                (8, lbox)
            };
            if largo < cab as u64 {
                return Err(Fallo::Formato("caja"));
            }
            let fin = (i as u64 + largo).min(d.len() as u64) as usize;
            let cuerpo = &d[(i + cab).min(fin)..fin];
            match tipo {
                b"jp2c" => {
                    if c.codigo.is_empty() {
                        c.codigo = cuerpo;
                    }
                }
                b"jp2h" | b"res " if nivel < 4 => recorrer(cuerpo, c, nivel + 1)?,
                b"colr" => {
                    let m = *cuerpo.first().unwrap_or(&0);
                    if m == 1 && cuerpo.len() >= 7 && c.enumerado.is_none() && c.icc.is_none() {
                        c.enumerado = Some(u32::from_be_bytes(cuerpo[3..7].try_into().unwrap()));
                    } else if (m == 2 || m == 3) && cuerpo.len() > 3 && c.icc.is_none() && c.enumerado.is_none() {
                        c.icc = Some(cuerpo[3..].to_vec());
                    }
                }
                b"pclr" => {
                    if cuerpo.len() >= 3 {
                        let ne = u16::from_be_bytes([cuerpo[0], cuerpo[1]]) as usize;
                        let npc = cuerpo[2] as usize;
                        let bs: Vec<(u32, bool)> = cuerpo.get(3..3 + npc).ok_or(Fallo::Corto)?.iter().map(|&b| ((b & 0x7F) as u32 + 1, b & 0x80 != 0)).collect();
                        let mut k = 3 + npc;
                        let mut entradas = Vec::with_capacity(ne.min(1024));
                        for _ in 0..ne.min(1024) {
                            let mut fila = Vec::with_capacity(npc);
                            for &(b, _) in &bs {
                                let nb = (b as usize).div_ceil(8);
                                let v = cuerpo.get(k..k + nb).ok_or(Fallo::Corto)?.iter().fold(0u32, |a, &x| (a << 8) | x as u32);
                                k += nb;
                                fila.push(v);
                            }
                            entradas.push(fila);
                        }
                        c.paleta = Some((bs, entradas));
                    }
                }
                b"cmap" => {
                    for ch in cuerpo.chunks_exact(4) {
                        c.cmap.push((u16::from_be_bytes([ch[0], ch[1]]), ch[2], ch[3]));
                    }
                }
                b"cdef" => {
                    if cuerpo.len() >= 2 {
                        for ch in cuerpo[2..].chunks_exact(6) {
                            c.cdef.push((u16::from_be_bytes([ch[0], ch[1]]), u16::from_be_bytes([ch[2], ch[3]]), u16::from_be_bytes([ch[4], ch[5]])));
                        }
                    }
                }
                _ => {}
            }
            if fin <= i {
                break;
            }
            i = fin;
        }
        Ok(())
    }
    if d.len() >= 2 && d[0] == 0xFF && d[1] == 0x4F {
        c.codigo = d;
        return Ok(c);
    }
    recorrer(d, &mut c, 0)?;
    if c.codigo.is_empty() {
        return Err(Fallo::Formato("sin jp2c"));
    }
    Ok(c)
}

/// Sólo lo que dice la cabecera: (ancho, alto, componentes, bits), sin decodificar.
pub fn medidas(d: &[u8]) -> Option<(u32, u32, usize, u32)> {
    let c = cajas(d).ok()?;
    let f = flujo::leer(c.codigo).ok()?;
    let s = &f.siz;
    Some((s.x1 - s.x0, s.y1 - s.y0, s.comps.len(), s.comps[0].bits))
}

/// Decodifica un JPEG 2000 (JP2 o J2K).
pub fn decodificar(d: &[u8], op: &Opciones) -> Result<Imagen, Fallo> {
    let cj = cajas(d)?;
    let f = flujo::leer(cj.codigo)?;
    let s = &f.siz;
    let ncomp = s.comps.len();
    let nl_min = f
        .teselas
        .iter()
        .flat_map(|t| (0..ncomp).filter_map(move |c| t.param.estilo_c[c].as_ref().or(t.param.estilo.as_ref())))
        .chain((0..ncomp).filter_map(|c| f.principal.estilo_c[c].as_ref().or(f.principal.estilo.as_ref())))
        .map(|e| e.niveles)
        .min()
        .unwrap_or(0);
    let mut red = op.reducir.min(nl_min);
    loop {
        let w = (s.x1 - s.x0) as u64 >> red;
        let h = (s.y1 - s.y0) as u64 >> red;
        if w * h <= op.max_pixeles || red >= nl_min {
            break;
        }
        red += 1;
    }
    let esc = 1u64 << red;
    let ox0 = (s.x0 as u64).div_ceil(esc) as u32;
    let oy0 = (s.y0 as u64).div_ceil(esc) as u32;
    let ox1 = (s.x1 as u64).div_ceil(esc) as u32;
    let oy1 = (s.y1 as u64).div_ceil(esc) as u32;
    let (ow, oh) = (ox1 - ox0, oy1 - oy0);
    if ow as u64 * oh as u64 > op.max_pixeles.max(1 << 20) * 4 {
        return Err(Fallo::Limite);
    }
    // Planos de cada componente en su rejilla reducida (con un tope: un SIZ malicioso no reserva gigas).
    let tope = op.max_pixeles.clamp(1 << 16, 1 << 28);
    let mut total_muestras = 0u64;
    let mut planos: Vec<(u32, u32, u32, u32, Vec<u16>)> = Vec::with_capacity(ncomp);
    for k in &s.comps {
        let cx0 = (s.x0 as u64).div_ceil(k.dx as u64).div_ceil(esc) as u32;
        let cy0 = (s.y0 as u64).div_ceil(k.dy as u64).div_ceil(esc) as u32;
        let cx1 = (s.x1 as u64).div_ceil(k.dx as u64).div_ceil(esc) as u32;
        let cy1 = (s.y1 as u64).div_ceil(k.dy as u64).div_ceil(esc) as u32;
        let n = (cx1 - cx0) as usize * (cy1 - cy0) as usize;
        total_muestras += n as u64;
        if total_muestras > tope * 4 {
            return Err(Fallo::Limite);
        }
        planos.push((cx0, cy0, cx1 - cx0, cy1 - cy0, vec![0u16; n]));
    }
    let cancelar = || op.cancelar.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false);
    for t in 0..f.teselas.len() {
        if cancelar() {
            return Err(Fallo::Cancelado);
        }
        let sal = match teselas::decodificar(&f, t, red, tope, &cancelar) {
            Ok(x) => x,
            Err(Fallo::Cancelado) => return Err(Fallo::Cancelado),
            Err(_) => continue,
        };
        for (c, (x0, y0, w, h, v)) in sal.comps.into_iter().enumerate() {
            let k = &s.comps[c];
            let (px0, py0, pw, ph, ref mut pl) = planos[c];
            let maxv = if k.con_signo { ((1i64 << (k.bits - 1).min(30)) - 1) as f32 } else { ((1i64 << k.bits.min(31)) - 1) as f32 };
            let minv = if k.con_signo { -maxv - 1.0 } else { 0.0 };
            let corrimiento = k.bits.saturating_sub(16);
            for yy in 0..h {
                let py = (y0 + yy) as i64 - py0 as i64;
                if py < 0 || py >= ph as i64 {
                    continue;
                }
                for xx in 0..w {
                    let px = (x0 + xx) as i64 - px0 as i64;
                    if px < 0 || px >= pw as i64 {
                        continue;
                    }
                    let mut val = ondas::suelo(v[(yy * w + xx) as usize] + 0.5).clamp(minv, maxv);
                    if k.con_signo {
                        val -= minv;
                    }
                    pl[py as usize * pw as usize + px as usize] = ((val as u64) >> corrimiento) as u16;
                }
            }
        }
    }
    // Canales: por la paleta (cmap) o directos.
    let bits_de = |c: usize| s.comps.get(c).map(|k| k.bits.min(16)).unwrap_or(8);
    struct Canal {
        comp: usize,
        col: Option<usize>,
    }
    let mut canales: Vec<Canal> = Vec::new();
    let con_paleta = cj.paleta.is_some() && !cj.cmap.is_empty();
    if con_paleta {
        for &(comp, tipo, col) in &cj.cmap {
            canales.push(Canal { comp: comp as usize, col: (tipo == 1).then_some(col as usize) });
        }
    } else {
        for c in 0..ncomp {
            canales.push(Canal { comp: c, col: None });
        }
    }
    // cdef: qué canal es color (y en qué orden) y cuál es alfa.
    let mut color: Vec<usize> = Vec::new();
    let mut alfa: Option<usize> = None;
    if !cj.cdef.is_empty() {
        let mut por_asoc: Vec<(u16, usize)> = Vec::new();
        for &(ch, tipo, asoc) in &cj.cdef {
            if ch as usize >= canales.len() {
                continue;
            }
            match tipo {
                0 => por_asoc.push((asoc, ch as usize)),
                1 | 2 => alfa = Some(ch as usize),
                _ => {}
            }
        }
        por_asoc.sort();
        color = por_asoc.into_iter().map(|x| x.1).collect();
    }
    let espacio = match cj.enumerado {
        Some(16) | Some(18) | Some(20) | Some(21) => Espacio::Rgb,
        Some(17) => Espacio::Gris,
        Some(12) => Espacio::Cmyk,
        _ => Espacio::Desconocido,
    };
    if color.is_empty() {
        let esperados = match espacio {
            Espacio::Gris => 1,
            Espacio::Rgb => 3,
            Espacio::Cmyk => 4,
            Espacio::Desconocido => match canales.len() {
                2 => 1,
                4 if cj.icc.is_none() => 3,
                n => n,
            },
        };
        color = (0..canales.len().min(esperados)).collect();
        if alfa.is_none() && canales.len() == esperados + 1 {
            alfa = Some(esperados);
        }
    }
    let n = color.len().max(1);
    let np = ow as usize * oh as usize;
    let mut datos = vec![0u8; np * n];
    let mut a = alfa.map(|_| vec![255u8; np]);
    // Muestra del canal `ch` en el píxel de salida (x, y) (rejilla de referencia reducida), a 8 bits.
    let muestra = |ch: &Canal, x: u32, y: u32| -> u8 {
        let k = &s.comps[ch.comp.min(ncomp - 1)];
        let (px0, py0, pw, ph, ref pl) = planos[ch.comp.min(ncomp - 1)];
        if pw == 0 || ph == 0 {
            return 0;
        }
        let cx = ((x / k.dx) as i64 - px0 as i64).clamp(0, pw as i64 - 1) as usize;
        let cy = ((y / k.dy) as i64 - py0 as i64).clamp(0, ph as i64 - 1) as usize;
        let v = pl[cy * pw as usize + cx] as u32;
        match (&cj.paleta, ch.col) {
            (Some((bs, ent)), Some(col)) => {
                let e = ent.get((v as usize).min(ent.len().saturating_sub(1))).and_then(|f| f.get(col)).copied().unwrap_or(0);
                let b = bs.get(col).map(|x| x.0).unwrap_or(8);
                a8(e, b)
            }
            _ => a8(v, bits_de(ch.comp)),
        }
    };
    // Camino rápido: sin paleta, sin submuestreo y con los planos del tamaño de la salida.
    let directo = !con_paleta
        && color.iter().chain(alfa.iter()).all(|&ch| {
            canales.get(ch).map(|c| {
                let k = &s.comps[c.comp.min(ncomp - 1)];
                let p = &planos[c.comp.min(ncomp - 1)];
                k.dx == 1 && k.dy == 1 && p.0 == ox0 && p.1 == oy0 && p.2 == ow && p.3 == oh
            }) == Some(true)
        });
    if directo {
        for (j, &ch) in color.iter().enumerate() {
            let c = canales[ch].comp.min(ncomp - 1);
            let b = bits_de(c);
            for (i, &v) in planos[c].4.iter().enumerate() {
                datos[i * n + j] = a8(v as u32, b);
            }
        }
        if let (Some(al), Some(av)) = (alfa, a.as_mut()) {
            let c = canales[al].comp.min(ncomp - 1);
            let b = bits_de(c);
            for (d, &v) in av.iter_mut().zip(planos[c].4.iter()) {
                *d = a8(v as u32, b);
            }
        }
    }
    for y in 0..if directo { 0 } else { oh } {
        for x in 0..ow {
            let (gx, gy) = (ox0 + x, oy0 + y);
            let i = (y * ow + x) as usize;
            for (j, &ch) in color.iter().enumerate() {
                if let Some(c) = canales.get(ch) {
                    datos[i * n + j] = muestra(c, gx, gy);
                }
            }
            if let (Some(al), Some(av)) = (alfa, a.as_mut()) {
                if let Some(c) = canales.get(al) {
                    av[i] = muestra(c, gx, gy);
                }
            }
        }
    }
    // sYCC → RGB.
    if cj.enumerado == Some(18) && n == 3 {
        for px in datos.chunks_exact_mut(3) {
            let (yy, cb, cr) = (px[0] as f32, px[1] as f32 - 128.0, px[2] as f32 - 128.0);
            px[0] = (yy + 1.402 * cr).round().clamp(0.0, 255.0) as u8;
            px[1] = (yy - 0.344_136 * cb - 0.714_136 * cr).round().clamp(0.0, 255.0) as u8;
            px[2] = (yy + 1.772 * cb).round().clamp(0.0, 255.0) as u8;
        }
    }
    Ok(Imagen { w: ow, h: oh, n, datos, alfa: a, espacio, icc: cj.icc, reduccion: red, bits: s.comps[0].bits, con_paleta })
}

/// De `bits` bits a 8 (redondeando; los de menos de 8 bits se estiran).
#[inline]
fn a8(v: u32, bits: u32) -> u8 {
    if bits == 8 {
        v.min(255) as u8
    } else if bits > 8 {
        (v >> (bits - 8)).min(255) as u8
    } else {
        let m = (1u32 << bits) - 1;
        ((v.min(m) * 255 + m / 2) / m) as u8
    }
}
