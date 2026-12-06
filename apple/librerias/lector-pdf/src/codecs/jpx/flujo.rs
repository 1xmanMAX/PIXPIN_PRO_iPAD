//! El flujo de código de JPEG 2000 (ISO 15444-1 anexo A): SIZ, COD/COC, QCD/QCC, RGN, POC, PPM/PPT, TLM/PLM/PLT
//! (se saltan), CRG/COM, y los tile-parts (SOT/SOD) juntados por tesela.

use super::Fallo;

#[derive(Clone, Debug)]
pub struct Componente {
    pub bits: u32,
    pub con_signo: bool,
    pub dx: u32,
    pub dy: u32,
}

#[derive(Clone, Debug)]
pub struct Siz {
    pub x1: u32,
    pub y1: u32,
    pub x0: u32,
    pub y0: u32,
    pub tw: u32,
    pub th: u32,
    pub tx0: u32,
    pub ty0: u32,
    pub comps: Vec<Componente>,
}

/// Estilo de codificación de un componente (COD/COC).
#[derive(Clone, Debug)]
pub struct Estilo {
    pub niveles: u32,
    pub xcb: u32,
    pub ycb: u32,
    pub cblk: u8,
    pub reversible: bool,
    /// (PPx, PPy) por resolución (0..=niveles).
    pub recintos: Vec<(u32, u32)>,
}

/// Lo de COD que vale para la tesela entera.
#[derive(Clone, Debug)]
pub struct Global {
    pub sop: bool,
    pub eph: bool,
    pub progresion: u8,
    pub capas: u32,
    pub mct: bool,
}

#[derive(Clone, Debug)]
pub struct Cuant {
    pub guarda: u32,
    /// 0 sin cuantizar, 1 derivada, 2 explícita.
    pub estilo: u8,
    /// (exponente, mantisa) por sub-banda, en el orden LL, (HL, LH, HH) de cada nivel.
    pub pasos: Vec<(u32, u32)>,
}

#[derive(Clone, Debug)]
pub struct Poc {
    pub rs: u32,
    pub cs: u32,
    pub lye: u32,
    pub re: u32,
    pub ce: u32,
    pub orden: u8,
}

/// Los parámetros que puede llevar la cabecera principal o la de una tesela.
#[derive(Clone, Debug, Default)]
pub struct Parametros {
    pub global: Option<Global>,
    pub estilo: Option<Estilo>,
    pub estilo_c: Vec<Option<Estilo>>,
    pub cuant: Option<Cuant>,
    pub cuant_c: Vec<Option<Cuant>>,
    pub roi: Vec<u32>,
    pub poc: Vec<Poc>,
}

pub struct Tesela {
    pub indice: u32,
    pub param: Parametros,
    /// Los datos de los tile-parts, en orden.
    pub datos: Vec<u8>,
    /// Cabeceras de paquetes empaquetadas (PPT), en orden.
    pub ppt: Vec<u8>,
    pub partes: u32,
}

pub struct Flujo {
    pub siz: Siz,
    pub principal: Parametros,
    pub teselas: Vec<Tesela>,
    /// Cabeceras empaquetadas de la cabecera principal (PPM), una por tile-part en el orden del flujo.
    pub ppm: Vec<Vec<u8>>,
    /// A qué tesela va cada tile-part (para repartir las PPM).
    pub orden_partes: Vec<u32>,
}

fn u16be(d: &[u8], i: usize) -> Result<u32, Fallo> {
    Ok(u16::from_be_bytes([*d.get(i).ok_or(Fallo::Corto)?, *d.get(i + 1).ok_or(Fallo::Corto)?]) as u32)
}
fn u32be(d: &[u8], i: usize) -> Result<u32, Fallo> {
    Ok(u32::from_be_bytes(d.get(i..i + 4).ok_or(Fallo::Corto)?.try_into().unwrap()))
}

fn estilo_de(d: &[u8], i: &mut usize, con_recintos: bool) -> Result<Estilo, Fallo> {
    let g = |k: usize| d.get(k).copied().ok_or(Fallo::Corto);
    let niveles = g(*i)? as u32;
    let xcb = g(*i + 1)? as u32 + 2;
    let ycb = g(*i + 2)? as u32 + 2;
    let cblk = g(*i + 3)?;
    let reversible = g(*i + 4)? == 1;
    *i += 5;
    if niveles > 32 || xcb > 10 || ycb > 10 || xcb + ycb > 12 {
        return Err(Fallo::NoSoportado("estilo de bloques"));
    }
    let mut recintos = Vec::new();
    for _ in 0..=niveles {
        if con_recintos {
            let v = g(*i)?;
            *i += 1;
            recintos.push(((v & 15) as u32, (v >> 4) as u32));
        } else {
            recintos.push((15, 15));
        }
    }
    Ok(Estilo { niveles, xcb, ycb, cblk, reversible, recintos })
}

fn cuant_de(d: &[u8]) -> Result<Cuant, Fallo> {
    let s = *d.first().ok_or(Fallo::Corto)?;
    let estilo = s & 0x1F;
    let guarda = (s >> 5) as u32;
    let mut pasos = Vec::new();
    match estilo {
        0 => {
            for &b in &d[1..] {
                pasos.push(((b >> 3) as u32, 0));
            }
        }
        1 | 2 => {
            let mut k = 1;
            while k + 1 < d.len() {
                let v = u16be(d, k)?;
                pasos.push((v >> 11, v & 0x7FF));
                k += 2;
            }
        }
        _ => return Err(Fallo::NoSoportado("cuantización")),
    }
    if pasos.is_empty() {
        return Err(Fallo::Corto);
    }
    Ok(Cuant { guarda, estilo, pasos })
}

fn marcador(p: &mut Parametros, m: u16, seg: &[u8], ncomp: usize) -> Result<(), Fallo> {
    let comp = |i: usize| -> Result<(usize, usize), Fallo> {
        if ncomp < 257 {
            Ok((*seg.get(i).ok_or(Fallo::Corto)? as usize, i + 1))
        } else {
            Ok((u16be(seg, i)? as usize, i + 2))
        }
    };
    match m {
        0xFF52 => {
            // COD.
            let scod = *seg.first().ok_or(Fallo::Corto)?;
            let progresion = *seg.get(1).ok_or(Fallo::Corto)?;
            let capas = u16be(seg, 2)?;
            let mct = *seg.get(4).ok_or(Fallo::Corto)? != 0;
            let mut i = 5;
            let e = estilo_de(seg, &mut i, scod & 1 != 0)?;
            p.global = Some(Global { sop: scod & 2 != 0, eph: scod & 4 != 0, progresion, capas: capas.max(1), mct });
            p.estilo = Some(e);
        }
        0xFF53 => {
            let (c, mut i) = comp(0)?;
            let scoc = *seg.get(i).ok_or(Fallo::Corto)?;
            i += 1;
            let e = estilo_de(seg, &mut i, scoc & 1 != 0)?;
            if c < ncomp {
                p.estilo_c[c] = Some(e);
            }
        }
        0xFF5C => p.cuant = Some(cuant_de(seg)?),
        0xFF5D => {
            let (c, i) = comp(0)?;
            let q = cuant_de(&seg[i.min(seg.len())..])?;
            if c < ncomp {
                p.cuant_c[c] = Some(q);
            }
        }
        0xFF5E => {
            let (c, i) = comp(0)?;
            let s = *seg.get(i + 1).ok_or(Fallo::Corto)? as u32;
            if c < ncomp {
                p.roi[c] = s;
            }
        }
        0xFF5F => {
            let ancho_c = if ncomp < 257 { 1 } else { 2 };
            let tam = 5 + 2 * ancho_c;
            let mut i = 0;
            while i + tam <= seg.len() {
                let leer_c = |k: usize| -> u32 {
                    if ancho_c == 1 {
                        seg[k] as u32
                    } else {
                        u16::from_be_bytes([seg[k], seg[k + 1]]) as u32
                    }
                };
                let rs = seg[i] as u32;
                let cs = leer_c(i + 1);
                let j = i + 1 + ancho_c;
                let lye = u16::from_be_bytes([seg[j], seg[j + 1]]) as u32;
                let re = seg[j + 2] as u32;
                let ce = leer_c(j + 3);
                let ce = if ce == 0 && ancho_c == 1 { 256 } else { ce };
                let orden = seg[j + 3 + ancho_c];
                p.poc.push(Poc { rs, cs, lye, re, ce, orden });
                i += tam;
            }
        }
        _ => {}
    }
    Ok(())
}

/// Lee el flujo de código entero (desde SOC).
pub fn leer(d: &[u8]) -> Result<Flujo, Fallo> {
    if d.len() < 4 || d[0] != 0xFF || d[1] != 0x4F {
        return Err(Fallo::Formato("sin SOC"));
    }
    let mut i = 2;
    let mut siz: Option<Siz> = None;
    let mut principal = Parametros::default();
    let mut ppm: Vec<(u32, Vec<u8>)> = Vec::new();
    // Cabecera principal.
    loop {
        let m = u16be(d, i)? as u16;
        if m == 0xFF90 {
            break;
        }
        let largo = u16be(d, i + 2)? as usize;
        if largo < 2 {
            return Err(Fallo::Formato("marcador"));
        }
        let seg = d.get(i + 4..i + 2 + largo).ok_or(Fallo::Corto)?;
        match m {
            0xFF51 => {
                let n = u16be(seg, 34)? as usize;
                let mut comps = Vec::new();
                for c in 0..n {
                    let k = 36 + 3 * c;
                    let s = *seg.get(k).ok_or(Fallo::Corto)?;
                    let dx = *seg.get(k + 1).ok_or(Fallo::Corto)? as u32;
                    let dy = *seg.get(k + 2).ok_or(Fallo::Corto)? as u32;
                    if dx == 0 || dy == 0 {
                        return Err(Fallo::Formato("submuestreo 0"));
                    }
                    comps.push(Componente { bits: (s & 0x7F) as u32 + 1, con_signo: s & 0x80 != 0, dx, dy });
                }
                let s = Siz {
                    x1: u32be(seg, 2)?,
                    y1: u32be(seg, 6)?,
                    x0: u32be(seg, 10)?,
                    y0: u32be(seg, 14)?,
                    tw: u32be(seg, 18)?,
                    th: u32be(seg, 22)?,
                    tx0: u32be(seg, 26)?,
                    ty0: u32be(seg, 30)?,
                    comps,
                };
                if s.x1 <= s.x0 || s.y1 <= s.y0 || s.tw == 0 || s.th == 0 || s.comps.is_empty() || s.comps.len() > 16384 {
                    return Err(Fallo::Formato("SIZ"));
                }
                principal.estilo_c = vec![None; s.comps.len()];
                principal.cuant_c = vec![None; s.comps.len()];
                principal.roi = vec![0; s.comps.len()];
                siz = Some(s);
            }
            0xFF60 => {
                // PPM: Zppm y luego (Nppm, Ippm) por tile-part.
                ppm.push((*seg.first().ok_or(Fallo::Corto)? as u32, seg[1..].to_vec()));
            }
            _ => {
                if let Some(s) = &siz {
                    marcador(&mut principal, m, seg, s.comps.len())?;
                } else {
                    return Err(Fallo::Formato("marcador antes de SIZ"));
                }
            }
        }
        i += 2 + largo;
    }
    let siz = siz.ok_or(Fallo::Formato("sin SIZ"))?;
    let ncomp = siz.comps.len();
    let ntx = (siz.x1 - siz.tx0).div_ceil(siz.tw) as u64;
    let nty = (siz.y1 - siz.ty0).div_ceil(siz.th) as u64;
    if ntx * nty > 65535 {
        return Err(Fallo::NoSoportado("demasiadas teselas"));
    }
    let mut teselas: Vec<Tesela> = Vec::new();
    let mut por_indice: std::collections::HashMap<u32, usize> = std::collections::HashMap::new();
    let mut orden_partes = Vec::new();
    // Tile-parts.
    while i + 12 <= d.len() {
        let m = u16be(d, i)?;
        if m == 0xFFD9 {
            break;
        }
        if m != 0xFF90 {
            return Err(Fallo::Formato("se esperaba SOT"));
        }
        let lsot = u16be(d, i + 2)? as usize;
        let isot = u16be(d, i + 4)?;
        let psot = u32be(d, i + 6)? as usize;
        let _tpsot = d[i + 10];
        let tnsot = d[i + 11];
        let fin = if psot == 0 { d.len() } else { (i + psot).min(d.len()) };
        if isot as u64 >= ntx * nty {
            return Err(Fallo::Formato("tesela fuera"));
        }
        let k = *por_indice.entry(isot).or_insert_with(|| {
            teselas.push(Tesela {
                indice: isot,
                param: Parametros { estilo_c: vec![None; ncomp], cuant_c: vec![None; ncomp], roi: vec![0; ncomp], ..Default::default() },
                datos: Vec::new(),
                ppt: Vec::new(),
                partes: 0,
            });
            teselas.len() - 1
        });
        orden_partes.push(isot);
        let t = &mut teselas[k];
        t.partes = t.partes.max(tnsot as u32);
        let mut j = i + 2 + lsot;
        // Cabecera del tile-part, hasta SOD.
        loop {
            if j + 2 > fin {
                break;
            }
            let m = u16be(d, j)? as u16;
            if m == 0xFF93 {
                j += 2;
                break;
            }
            let largo = u16be(d, j + 2)? as usize;
            if largo < 2 {
                return Err(Fallo::Formato("marcador de tesela"));
            }
            let seg = d.get(j + 4..j + 2 + largo).ok_or(Fallo::Corto)?;
            if m == 0xFF61 {
                t.ppt.extend_from_slice(seg.get(1..).unwrap_or(&[]));
            } else {
                marcador(&mut t.param, m, seg, ncomp)?;
            }
            j += 2 + largo;
        }
        if j < fin {
            t.datos.extend_from_slice(&d[j..fin]);
        }
        if fin <= i {
            break;
        }
        i = fin;
    }
    // PPM: los segmentos, en orden de Zppm, forman una sola cadena de (Nppm, Ippm).
    ppm.sort_by_key(|x| x.0);
    let todo: Vec<u8> = ppm.into_iter().flat_map(|x| x.1).collect();
    let mut ppm_partes = Vec::new();
    let mut k = 0;
    while k + 4 <= todo.len() {
        let n = u32::from_be_bytes(todo[k..k + 4].try_into().unwrap()) as usize;
        k += 4;
        let fin = (k + n).min(todo.len());
        ppm_partes.push(todo[k..fin].to_vec());
        k = fin;
    }
    Ok(Flujo { siz, principal, teselas, ppm: ppm_partes, orden_partes })
}
