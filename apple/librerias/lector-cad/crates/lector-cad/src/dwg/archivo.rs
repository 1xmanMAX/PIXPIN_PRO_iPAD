//! **Los contenedores** de un DWG: de donde salen las secciones logicas
//! (cabecera, clases, mapa de objetos y objetos) en cada familia de
//! versiones (capitulos 3, 4 y 5 de la Open Design Specification):
//!
//! - R13, R14 y 2000: registros de seccion al principio y objetos en
//!   posiciones absolutas del fichero.
//! - 2004, 2010, 2013 y 2018: cabecera cifrada con una secuencia fija,
//!   mapa de paginas y mapa de secciones, paginas comprimidas (LZ77 2004).
//! - 2007: cabecera y paginas con Reed-Solomon entrelazado y otra LZ77.

use std::borrow::Cow;

use super::comprimir;
use crate::error::{Error, Resultado};
use crate::modelo::Version;
use crate::Limites;

/// Las secciones que hacen falta.
pub struct Secciones<'a> {
    pub cabecera: Cow<'a, [u8]>,
    pub clases: Cow<'a, [u8]>,
    pub mapa: Cow<'a, [u8]>,
    /// Los objetos: en R13-2000 el fichero entero (posiciones absolutas).
    pub objetos: Cow<'a, [u8]>,
    pub plantilla: Option<Cow<'a, [u8]>>,
    /// AcDb:AcDsPrototype_1b (2013+): los SAB de los solidos [ODA 24].
    pub acds: Option<Cow<'a, [u8]>>,
    /// Version de mantenimiento (0x0B): cambia la cabecera de 2010+.
    pub mantenimiento: u8,
    pub codepage: u16,
}

const ROTO: Error = Error::Truncado("cabecera del fichero");

fn u16le(d: &[u8], o: usize) -> Resultado<u16> {
    match d.get(o..o + 2) {
        Some(&[a, b]) => Ok(u16::from_le_bytes([a, b])),
        _ => Err(ROTO),
    }
}
fn u32le(d: &[u8], o: usize) -> Resultado<u32> {
    match d.get(o..o + 4) {
        Some(&[a, b, c, e]) => Ok(u32::from_le_bytes([a, b, c, e])),
        _ => Err(ROTO),
    }
}
fn u64le(d: &[u8], o: usize) -> Resultado<u64> {
    let b = d.get(o..o + 8).ok_or(ROTO)?;
    let mut a = [0u8; 8];
    a.copy_from_slice(b);
    Ok(u64::from_le_bytes(a))
}

fn trozo(d: &[u8], ini: usize, n: usize) -> Resultado<&[u8]> {
    let fin = ini.checked_add(n).ok_or(ROTO)?;
    d.get(ini..fin)
        .ok_or(Error::Truncado("seccion fuera del fichero"))
}

pub fn leer<'a>(d: &'a [u8], v: Version, lim: &Limites) -> Resultado<Secciones<'a>> {
    match v {
        Version::R13 | Version::R14 | Version::R2000 => r13(d),
        Version::R2007 => r21(d, lim),
        _ => r18(d, lim),
    }
}

// ------------------------------------------------------------- R13-2000

const CENTINELA_CABECERA: [u8; 16] = [
    0xCF, 0x7B, 0x1F, 0x23, 0xFD, 0xDE, 0x38, 0xA9, 0x5F, 0x7C, 0x68, 0xB8, 0x4E, 0x6D, 0x33, 0x5F,
];
const CENTINELA_CLASES: [u8; 16] = [
    0x8D, 0xA1, 0xC4, 0xB8, 0xC4, 0xA9, 0xF8, 0xC5, 0xC0, 0xDC, 0xF4, 0x5F, 0xE7, 0xCF, 0xB6, 0x8A,
];

/// Una seccion con centinela y tamano (RL): los datos de despues.
fn con_centinela<'a>(d: &'a [u8], o: usize, centinela: &[u8; 16]) -> Resultado<&'a [u8]> {
    let c = trozo(d, o, 16)?;
    if c != centinela {
        return Err(Error::Corrupto("falta el centinela de una seccion".into()));
    }
    let n = u32le(d, o + 16)? as usize;
    trozo(d, o + 20, n)
}

fn r13(d: &[u8]) -> Resultado<Secciones<'_>> {
    let n = u32le(d, 0x15)? as usize;
    if n > 16 {
        return Err(Error::Corrupto("demasiados registros de seccion".into()));
    }
    let mut pos = [None; 6];
    for i in 0..n {
        let o = 0x19 + i * 9;
        let num = *d.get(o).ok_or(ROTO)? as usize;
        let ini = u32le(d, o + 1)? as usize;
        let tam = u32le(d, o + 5)? as usize;
        if let Some(p) = pos.get_mut(num) {
            *p = Some((ini, tam));
        }
    }
    let falta = || Error::Corrupto("falta una seccion".into());
    let (c0, _) = pos[0].ok_or_else(falta)?;
    let (c1, _) = pos[1].ok_or_else(falta)?;
    let (c2, t2) = pos[2].ok_or_else(falta)?;
    Ok(Secciones {
        cabecera: Cow::Borrowed(con_centinela(d, c0, &CENTINELA_CABECERA)?),
        clases: Cow::Borrowed(con_centinela(d, c1, &CENTINELA_CLASES)?),
        mapa: Cow::Borrowed(trozo(d, c2, t2)?),
        objetos: Cow::Borrowed(d),
        plantilla: None,
        acds: None,
        mantenimiento: *d.get(0x0B).unwrap_or(&0),
        codepage: u16le(d, 0x13).unwrap_or(0),
    })
}

// ------------------------------------------------------------ 2004+

/// La secuencia con que se enmascara la cabecera de 2004 (4.1).
fn secuencia(n: usize) -> Vec<u8> {
    let mut semilla: u32 = 1;
    (0..n)
        .map(|_| {
            semilla = semilla.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
            (semilla >> 16) as u8
        })
        .collect()
}

struct Pagina {
    direccion: u64,
}

/// Lee una pagina de sistema de 2004 (cabecera de 0x14 bytes y datos LZ77).
fn pagina_sistema(d: &[u8], dir: usize, tipo: u32, lim: &Limites) -> Resultado<Vec<u8>> {
    if u32le(d, dir)? != tipo {
        return Err(Error::Corrupto("pagina de sistema de otro tipo".into()));
    }
    let des = u32le(d, dir + 4)? as usize;
    let com = u32le(d, dir + 8)? as usize;
    let modo = u32le(d, dir + 12)?;
    if des > lim.max_descomprimido {
        return Err(Error::Limite("pagina de sistema"));
    }
    let datos = trozo(d, dir + 0x14, com)?;
    if modo == 2 {
        comprimir::r18(datos, des)
    } else {
        Ok(datos.get(..des.min(datos.len())).unwrap_or(&[]).to_vec())
    }
}

struct Descripcion {
    nombre: String,
    tam: u64,
    max: u64,
    comprimida: bool,
    cifrada: bool,
    paginas: Vec<(u32, u64, u64)>, // (pagina, tamano de datos, inicio)
}

fn r18<'a>(d: &'a [u8], lim: &Limites) -> Resultado<Secciones<'a>> {
    let mask = secuencia(0x6c);
    let raw = trozo(d, 0x80, 0x6c)?;
    let h: Vec<u8> = raw.iter().zip(&mask).map(|(a, b)| a ^ b).collect();
    if h.get(0..11) != Some(b"AcFssFcAJMB") {
        return Err(Error::Corrupto("cabecera de 2004 no valida".into()));
    }
    let seguridad = u32le(d, 0x18)?;
    if seguridad & 1 != 0 {
        return Err(Error::Cifrado);
    }
    let id_mapa_paginas = u32le(&h, 0x50)?;
    let dir_mapa_paginas = u64le(&h, 0x54)?.checked_add(0x100).ok_or(ROTO)?;
    let id_mapa_secciones = u32le(&h, 0x5C)?;
    let _ = id_mapa_paginas;
    let mapa = pagina_sistema(
        d,
        usize::try_from(dir_mapa_paginas).map_err(|_| ROTO)?,
        0x4163_0e3b,
        lim,
    )?;
    // El mapa de paginas: (numero, tamano), direcciones acumuladas.
    let mut paginas: std::collections::HashMap<u32, Pagina> = std::collections::HashMap::new();
    let mut dir = 0x100u64;
    let mut o = 0;
    while o + 8 <= mapa.len() {
        let num = u32le(&mapa, o)? as i32;
        let tam = u32le(&mapa, o + 4)? as u64;
        o += 8;
        if num < 0 {
            o += 16;
        } else {
            paginas.insert(num as u32, Pagina { direccion: dir });
        }
        dir = dir.saturating_add(tam);
        if paginas.len() > lim.max_objetos {
            return Err(Error::Limite("paginas"));
        }
    }
    let dir_sec = paginas
        .get(&id_mapa_secciones)
        .ok_or_else(|| Error::Corrupto("no esta el mapa de secciones".into()))?
        .direccion as usize;
    let sec = pagina_sistema(d, dir_sec, 0x4163_003b, lim)?;
    let n = u32le(&sec, 0)? as usize;
    let mut descs = Vec::new();
    let mut o = 0x14;
    for _ in 0..n.min(1024) {
        let tam = u64le(&sec, o)?;
        let npag = u32le(&sec, o + 8)? as usize;
        let max = u32le(&sec, o + 12)? as u64;
        let comprimida = u32le(&sec, o + 20)? == 2;
        let cifrada = u32le(&sec, o + 28)? == 1;
        let nombre_b = trozo(&sec, o + 32, 64)?;
        let fin = nombre_b.iter().position(|&c| c == 0).unwrap_or(64);
        let nombre = String::from_utf8_lossy(nombre_b.get(..fin).unwrap_or(&[])).into_owned();
        o += 96;
        let mut pags = Vec::with_capacity(npag.min(100_000));
        for _ in 0..npag {
            let p = u32le(&sec, o)?;
            let t = u32le(&sec, o + 4)? as u64;
            let ini = u64le(&sec, o + 8)?;
            pags.push((p, t, ini));
            o += 16;
        }
        descs.push(Descripcion {
            nombre,
            tam,
            max,
            comprimida,
            cifrada,
            paginas: pags,
        });
    }
    let cargar = |nombre: &str| -> Resultado<Option<Vec<u8>>> {
        let Some(s) = descs.iter().find(|s| s.nombre == nombre) else {
            return Ok(None);
        };
        if s.cifrada {
            return Err(Error::Cifrado);
        }
        let tam = usize::try_from(s.tam).map_err(|_| Error::Limite("seccion"))?;
        if tam > lim.max_descomprimido {
            return Err(Error::Limite("tamano de una seccion"));
        }
        let max = usize::try_from(s.max).map_err(|_| Error::Limite("pagina"))?;
        if max == 0 || max > lim.max_descomprimido {
            return Err(Error::Corrupto("tamano de pagina no valido".into()));
        }
        let mut r = vec![0u8; tam];
        for &(p, t, ini) in &s.paginas {
            let Some(pg) = paginas.get(&p) else {
                continue;
            };
            let dir = usize::try_from(pg.direccion).map_err(|_| ROTO)?;
            let cab_raw = trozo(d, dir, 32)?;
            // La cabecera de la pagina va enmascarada con su direccion.
            let m = 0x4164_536bu32 ^ (pg.direccion as u32);
            let mut cab = [0u32; 8];
            for (k, c) in cab.iter_mut().enumerate() {
                *c = u32le(cab_raw, k * 4)? ^ m;
            }
            let datos_tam = cab[2] as usize;
            let datos_tam = if datos_tam == 0 {
                t as usize
            } else {
                datos_tam
            };
            let datos = trozo(d, dir + 32, datos_tam)?;
            let ini = usize::try_from(ini).map_err(|_| ROTO)?;
            if ini >= tam {
                continue;
            }
            let largo = max.min(tam - ini);
            let des = if s.comprimida {
                comprimir::r18(datos, max)?
            } else {
                datos.to_vec()
            };
            let destino = r.get_mut(ini..ini + largo).ok_or(ROTO)?;
            let origen = des.get(..largo).unwrap_or(&des);
            if let Some(dd) = destino.get_mut(..origen.len()) {
                dd.copy_from_slice(origen);
            }
        }
        Ok(Some(r))
    };
    let falta = |n: &str| Error::Corrupto(format!("falta la seccion {n}"));
    Ok(Secciones {
        cabecera: Cow::Owned(cargar("AcDb:Header")?.ok_or_else(|| falta("AcDb:Header"))?),
        clases: Cow::Owned(cargar("AcDb:Classes")?.ok_or_else(|| falta("AcDb:Classes"))?),
        mapa: Cow::Owned(cargar("AcDb:Handles")?.ok_or_else(|| falta("AcDb:Handles"))?),
        objetos: Cow::Owned(cargar("AcDb:AcDbObjects")?.ok_or_else(|| falta("AcDb:AcDbObjects"))?),
        plantilla: cargar("AcDb:Template").ok().flatten().map(Cow::Owned),
        acds: cargar("AcDb:AcDsPrototype_1b")
            .ok()
            .flatten()
            .map(Cow::Owned),
        mantenimiento: *d.get(0x0B).unwrap_or(&0),
        codepage: u16le(d, 0x13).unwrap_or(0),
    })
}

// ------------------------------------------------------------------ 2007

/// Deshace el entrelazado de Reed-Solomon: `bloques` palabras de 255 bytes
/// con `k` de datos cada una (no se corrigen errores: se toman los datos).
fn sin_entrelazar(d: &[u8], bloques: usize, k: usize) -> Resultado<Vec<u8>> {
    if bloques == 0 {
        return Ok(Vec::new());
    }
    let total = bloques.checked_mul(k).ok_or(ROTO)?;
    if d.len() < total {
        return Err(ROTO);
    }
    // Se lee seguido (fila j: el byte j de cada bloque) y se escribe a saltos.
    let mut r = vec![0u8; total];
    for (j, fila) in d.chunks_exact(bloques).take(k).enumerate() {
        for (b, &x) in fila.iter().enumerate() {
            if let Some(t) = r.get_mut(b * k + j) {
                *t = x;
            }
        }
    }
    Ok(r)
}

/// Una pagina de sistema de 2007 (5.3).
fn sistema_r21(
    d: &[u8],
    pos: usize,
    comp: usize,
    descomp: usize,
    factor: usize,
    lim: &Limites,
) -> Resultado<Vec<u8>> {
    if descomp > lim.max_descomprimido || comp > lim.max_descomprimido || factor == 0 || factor > 64
    {
        return Err(Error::Corrupto(
            "pagina de sistema de 2007 no valida".into(),
        ));
    }
    let alineado = (comp + 7) & !7;
    let bloques = (alineado * factor).div_ceil(239);
    let datos = trozo(d, pos, bloques * 255)?;
    let plano = sin_entrelazar(datos, bloques, 239)?;
    let c = plano.get(..comp).ok_or(ROTO)?;
    if comp < descomp {
        comprimir::r21(c, descomp)
    } else {
        Ok(c.get(..descomp).unwrap_or(c).to_vec())
    }
}

fn r21<'a>(d: &'a [u8], lim: &Limites) -> Resultado<Secciones<'a>> {
    let seguridad = u32le(d, 0x18)?;
    if seguridad & 1 != 0 {
        return Err(Error::Cifrado);
    }
    let crudo = trozo(d, 0x80, 0x3d8)?;
    let cab = sin_entrelazar(crudo, 3, 239)?;
    let largo = u32le(&cab, 0x18)? as i32;
    let datos = cab.get(0x20..).ok_or(ROTO)?;
    let fh = if largo < 0 {
        datos
            .get(..(-(largo as i64)) as usize)
            .ok_or(ROTO)?
            .to_vec()
    } else {
        comprimir::r21(datos.get(..largo as usize).ok_or(ROTO)?, 0x110)?
    };
    let g = |o: usize| -> Resultado<usize> { usize::try_from(u64le(&fh, o)?).map_err(|_| ROTO) };
    let pm_factor = g(0x18)?;
    let pm_offset = g(0x38)?;
    let pm_comp = g(0x50)?;
    let pm_descomp = g(0x58)?;
    let sm_id = u64le(&fh, 0xC0)? as i64;
    let sm_comp = g(0xB0)?;
    let sm_descomp = g(0xC8)?;
    let sm_factor = g(0xD8)?;
    let pm = sistema_r21(
        d,
        pm_offset.checked_add(0x480).ok_or(ROTO)?,
        pm_comp,
        pm_descomp,
        pm_factor,
        lim,
    )?;
    // Mapa de paginas: (tamano, id) con posiciones acumuladas.
    let mut paginas: std::collections::HashMap<i64, (u64, u64)> = std::collections::HashMap::new();
    let mut desp = 0u64;
    let mut o = 0;
    while o + 16 <= pm.len() {
        let tam = u64le(&pm, o)?;
        let id = u64le(&pm, o + 8)? as i64;
        paginas.insert(id.abs(), (desp, tam));
        desp = desp.saturating_add(tam);
        o += 16;
        if paginas.len() > lim.max_objetos {
            return Err(Error::Limite("paginas"));
        }
    }
    let (sm_pos, _) = *paginas
        .get(&sm_id.abs())
        .ok_or_else(|| Error::Corrupto("no esta el mapa de secciones".into()))?;
    let sm_pos = usize::try_from(sm_pos).map_err(|_| ROTO)?;
    let sm = sistema_r21(
        d,
        sm_pos.checked_add(0x480).ok_or(ROTO)?,
        sm_comp,
        sm_descomp,
        sm_factor,
        lim,
    )?;
    // Mapa de secciones.
    struct Sec {
        nombre: String,
        tam: u64,
        cifrada: bool,
        codificacion: u64,
        paginas: Vec<(u64, i64, u64, u64)>, // (inicio, id, descomprimido, comprimido)
    }
    let mut secs: Vec<Sec> = Vec::new();
    let mut o = 0;
    while o + 64 <= sm.len() && secs.len() < 1024 {
        let tam = u64le(&sm, o)?;
        let cifrada = u64le(&sm, o + 16)? == 1;
        let nlen = usize::try_from(u64le(&sm, o + 32)?).map_err(|_| ROTO)?;
        let codificacion = u64le(&sm, o + 48)?;
        let npag = usize::try_from(u64le(&sm, o + 56)?).map_err(|_| ROTO)?;
        o += 64;
        if nlen > 512 || npag > lim.max_objetos {
            return Err(Error::Corrupto(
                "mapa de secciones de 2007 no valido".into(),
            ));
        }
        let nombre_b = trozo(&sm, o, nlen)?;
        let nombre = crate::texto::de_utf16(nombre_b);
        o += nlen;
        let mut pags = Vec::with_capacity(npag.min(100_000));
        for _ in 0..npag {
            let ini = u64le(&sm, o)?;
            let id = u64le(&sm, o + 16)? as i64;
            let des = u64le(&sm, o + 24)?;
            let com = u64le(&sm, o + 32)?;
            pags.push((ini, id, des, com));
            o += 56;
        }
        secs.push(Sec {
            nombre,
            tam,
            cifrada,
            codificacion,
            paginas: pags,
        });
    }
    let cargar = |nombre: &str| -> Resultado<Option<Vec<u8>>> {
        let Some(s) = secs.iter().find(|s| s.nombre == nombre) else {
            return Ok(None);
        };
        if s.cifrada {
            return Err(Error::Cifrado);
        }
        let tam = usize::try_from(s.tam).map_err(|_| Error::Limite("seccion"))?;
        if tam > lim.max_descomprimido {
            return Err(Error::Limite("tamano de una seccion"));
        }
        let mut r = vec![0u8; tam];
        for &(ini, id, des, com) in &s.paginas {
            let Some(&(pos, _)) = paginas.get(&id.abs()) else {
                continue;
            };
            let (ini, des, com) = (
                usize::try_from(ini).map_err(|_| ROTO)?,
                usize::try_from(des).map_err(|_| ROTO)?,
                usize::try_from(com).map_err(|_| ROTO)?,
            );
            if des > lim.max_descomprimido || com > lim.max_descomprimido {
                return Err(Error::Limite("pagina"));
            }
            let pos = usize::try_from(pos)
                .map_err(|_| ROTO)?
                .checked_add(0x480)
                .ok_or(ROTO)?;
            let alineado = (com + 7) & !7;
            let bloques = alineado.div_ceil(251);
            let crudo = trozo(d, pos, bloques * 255)?;
            let plano = if s.codificacion == 4 {
                sin_entrelazar(crudo, bloques, 251)?
            } else {
                crudo.to_vec()
            };
            let c = plano.get(..com).ok_or(ROTO)?;
            let datos = if com < des {
                comprimir::r21(c, des)?
            } else {
                c.to_vec()
            };
            if ini >= tam {
                continue;
            }
            let n = des.min(tam - ini).min(datos.len());
            if let (Some(dd), Some(oo)) = (r.get_mut(ini..ini + n), datos.get(..n)) {
                dd.copy_from_slice(oo);
            }
        }
        Ok(Some(r))
    };
    let falta = |n: &str| Error::Corrupto(format!("falta la seccion {n}"));
    Ok(Secciones {
        cabecera: Cow::Owned(cargar("AcDb:Header")?.ok_or_else(|| falta("AcDb:Header"))?),
        clases: Cow::Owned(cargar("AcDb:Classes")?.ok_or_else(|| falta("AcDb:Classes"))?),
        mapa: Cow::Owned(cargar("AcDb:Handles")?.ok_or_else(|| falta("AcDb:Handles"))?),
        objetos: Cow::Owned(cargar("AcDb:AcDbObjects")?.ok_or_else(|| falta("AcDb:AcDbObjects"))?),
        plantilla: cargar("AcDb:Template").ok().flatten().map(Cow::Owned),
        acds: cargar("AcDb:AcDsPrototype_1b")
            .ok()
            .flatten()
            .map(Cow::Owned),
        mantenimiento: *d.get(0x0B).unwrap_or(&0),
        codepage: u16le(d, 0x13).unwrap_or(0),
    })
}
