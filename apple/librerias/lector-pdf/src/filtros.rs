//! **Los filtros de los flujos** (ISO 32000-1, 7.4): Flate, LZW, ASCIIHex, ASCII85 y RunLength, con los predictores
//! PNG y TIFF. Los de imagen (DCT, JPX, JBIG2, CCITT) no se decodifican: el flujo se entrega crudo desde ahí, con el
//! nombre del filtro, para quien sepa qué hacer con él.
//!
//! Todo con un **tope de bytes de salida**: una bomba de compresión (unos KB que se inflan a GB) se corta al llegar.

use crate::error::{Error, Resultado};
use crate::objeto::Dicc;

/// El resultado de decodificar: los bytes y, si se paró en un filtro de imagen, cuál (con lo que quede por hacer).
#[derive(Debug)]
pub struct Decodificado {
    pub datos: Vec<u8>,
    /// El primer filtro que se dejó sin aplicar (`DCTDecode`, `JPXDecode`...), si hay.
    pub crudo: Option<String>,
}

fn param(p: Option<&Dicc>, k: &[u8], def: i64) -> i64 {
    p.and_then(|d| d.get(k)).and_then(|o| o.como_entero()).unwrap_or(def)
}

/// Aplica la cadena de filtros. `parms[i]` son los `/DecodeParms` del filtro `i` (ya resueltos).
pub fn decodificar(datos: &[u8], filtros: &[Vec<u8>], parms: &[Option<Dicc>], limite: usize) -> Resultado<Decodificado> {
    let mut actual: Option<Vec<u8>> = None;
    for (i, f) in filtros.iter().enumerate() {
        let entrada: &[u8] = actual.as_deref().unwrap_or(datos);
        let p = parms.get(i).and_then(|x| x.as_ref());
        let salida = match f.as_slice() {
            b"FlateDecode" | b"Fl" => predictor(inflar(entrada, limite)?, p, limite)?,
            b"LZWDecode" | b"LZW" => predictor(lzw(entrada, param(p, b"EarlyChange", 1) != 0, limite)?, p, limite)?,
            b"ASCIIHexDecode" | b"AHx" => ascii_hex(entrada),
            b"ASCII85Decode" | b"A85" => ascii85(entrada, limite)?,
            b"RunLengthDecode" | b"RL" => run_length(entrada, limite)?,
            b"Crypt" => {
                // El descifrado ya se hizo (o es /Identity): no hace nada aquí.
                entrada.to_vec()
            }
            otro => {
                return Ok(Decodificado {
                    datos: entrada.to_vec(),
                    crudo: Some(String::from_utf8_lossy(otro).into_owned()),
                })
            }
        };
        actual = Some(salida);
    }
    Ok(Decodificado { datos: actual.unwrap_or_else(|| datos.to_vec()), crudo: None })
}

/// Flate (zlib). Si el archivo trae el flujo sin la cabecera zlib, se prueba como deflate a secas; si está roto a
/// medias, vale lo que salió hasta el fallo (es lo que muestran los demás lectores).
pub fn inflar(entrada: &[u8], limite: usize) -> Resultado<Vec<u8>> {
    use miniz_oxide::inflate::{decompress_to_vec_with_limit, decompress_to_vec_zlib_with_limit, TINFLStatus};
    // Algunos escritores dejan blancos delante.
    let mut e = entrada;
    while let Some((&c, r)) = e.split_first() {
        if matches!(c, b' ' | b'\r' | b'\n' | b'\t') {
            e = r;
        } else {
            break;
        }
    }
    let zlib = e.len() >= 2 && (e[0] & 0x0F) == 8 && ((e[0] as u16) << 8 | e[1] as u16) % 31 == 0;
    let r = if zlib { decompress_to_vec_zlib_with_limit(e, limite) } else { decompress_to_vec_with_limit(e, limite) };
    match r {
        Ok(v) => Ok(v),
        Err(err) if err.status == TINFLStatus::HasMoreOutput => Err(Error::Limite("flujo descomprimido demasiado grande")),
        Err(err) => {
            if !err.output.is_empty() {
                Ok(err.output)
            } else if zlib {
                // Cabecera que parecía zlib y no lo era.
                match decompress_to_vec_with_limit(e, limite) {
                    Ok(v) => Ok(v),
                    Err(e2) if e2.status == TINFLStatus::HasMoreOutput => Err(Error::Limite("flujo descomprimido demasiado grande")),
                    Err(e2) => Ok(e2.output),
                }
            } else {
                Ok(Vec::new())
            }
        }
    }
}

/// Los predictores (7.4.4.4): TIFF 2 y PNG 10–15 (cada fila con su tipo delante).
pub fn predictor(datos: Vec<u8>, p: Option<&Dicc>, limite: usize) -> Resultado<Vec<u8>> {
    let pred = param(p, b"Predictor", 1);
    if pred < 2 {
        return Ok(datos);
    }
    let colores = param(p, b"Colors", 1).clamp(1, 32) as usize;
    let bpc = param(p, b"BitsPerComponent", 8).clamp(1, 16) as usize;
    let columnas = param(p, b"Columns", 1).clamp(1, 1 << 24) as usize;
    let bits_fila = colores * bpc * columnas;
    let fila = bits_fila.div_ceil(8);
    let bpp = (colores * bpc).div_ceil(8).max(1);
    if pred == 2 {
        let mut d = datos;
        for f in d.chunks_mut(fila) {
            tiff_fila(f, colores, bpc, columnas);
        }
        return Ok(d);
    }
    // PNG: cada fila lleva un byte con su tipo.
    let mut salida = Vec::with_capacity(datos.len());
    let mut previa = vec![0u8; fila];
    let mut actual = vec![0u8; fila];
    for trozo in datos.chunks(fila + 1) {
        if trozo.len() < 2 {
            break;
        }
        let tipo = trozo[0];
        let n = trozo.len() - 1;
        actual[..n].copy_from_slice(&trozo[1..]);
        for x in actual[n..].iter_mut() {
            *x = 0;
        }
        for i in 0..fila {
            let a = if i >= bpp { actual[i - bpp] } else { 0 } as i32;
            let b = previa[i] as i32;
            let c = if i >= bpp { previa[i - bpp] } else { 0 } as i32;
            let x = actual[i] as i32;
            actual[i] = match tipo {
                0 => x,
                1 => x + a,
                2 => x + b,
                3 => x + (a + b) / 2,
                4 => {
                    let pp = a + b - c;
                    let (pa, pb, pc) = ((pp - a).abs(), (pp - b).abs(), (pp - c).abs());
                    x + if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
                _ => x,
            } as u8;
        }
        salida.extend_from_slice(&actual[..n]);
        if salida.len() > limite {
            return Err(Error::Limite("flujo descomprimido demasiado grande"));
        }
        std::mem::swap(&mut previa, &mut actual);
    }
    Ok(salida)
}

fn tiff_fila(f: &mut [u8], colores: usize, bpc: usize, columnas: usize) {
    match bpc {
        8 => {
            for i in colores..f.len() {
                f[i] = f[i].wrapping_add(f[i - colores]);
            }
        }
        16 => {
            let paso = 2 * colores;
            let mut i = paso;
            while i + 1 < f.len() {
                let a = u16::from_be_bytes([f[i - paso], f[i - paso + 1]]);
                let b = u16::from_be_bytes([f[i], f[i + 1]]);
                let s = a.wrapping_add(b).to_be_bytes();
                f[i] = s[0];
                f[i + 1] = s[1];
                i += 2;
            }
        }
        1 | 2 | 4 => {
            let mascara = (1u16 << bpc) - 1;
            let total = colores * columnas;
            let leer = |f: &[u8], k: usize| -> u16 {
                let bit = k * bpc;
                let byte = f.get(bit / 8).copied().unwrap_or(0) as u16;
                (byte >> (8 - bpc - bit % 8)) & mascara
            };
            for k in colores..total {
                if (k * bpc) / 8 >= f.len() {
                    break;
                }
                let v = (leer(f, k) + leer(f, k - colores)) & mascara;
                let bit = k * bpc;
                let sh = 8 - bpc - bit % 8;
                let b = &mut f[bit / 8];
                *b = (*b & !((mascara as u8) << sh)) | ((v as u8) << sh);
            }
        }
        _ => {}
    }
}

/// LZW (7.4.4), códigos de 9 a 12 bits, 256 limpia y 257 termina.
pub fn lzw(entrada: &[u8], cambio_temprano: bool, limite: usize) -> Resultado<Vec<u8>> {
    let mut salida = Vec::with_capacity(entrada.len() * 3);
    // Cada entrada: (anterior, byte, primer byte, largo).
    let mut tabla: Vec<(u16, u8, u8, u32)> = Vec::with_capacity(4096);
    let reiniciar = |t: &mut Vec<(u16, u8, u8, u32)>| {
        t.clear();
        for i in 0..256u16 {
            t.push((u16::MAX, i as u8, i as u8, 1));
        }
        t.push((0, 0, 0, 0));
        t.push((0, 0, 0, 0));
    };
    reiniciar(&mut tabla);
    let mut ancho = 9u32;
    let mut acum: u32 = 0;
    let mut nbits = 0u32;
    let mut anterior: Option<u16> = None;
    let mut tmp = Vec::new();
    let emitir = |t: &Vec<(u16, u8, u8, u32)>, c: u16, out: &mut Vec<u8>, tmp: &mut Vec<u8>| {
        tmp.clear();
        let mut k = c;
        loop {
            let (ant, b, _, _) = t[k as usize];
            tmp.push(b);
            if ant == u16::MAX {
                break;
            }
            k = ant;
            if tmp.len() > 4096 {
                break;
            }
        }
        out.extend(tmp.iter().rev());
    };
    for &byte in entrada {
        acum = (acum << 8) | byte as u32;
        nbits += 8;
        while nbits >= ancho {
            let codigo = ((acum >> (nbits - ancho)) & ((1 << ancho) - 1)) as u16;
            nbits -= ancho;
            match codigo {
                256 => {
                    reiniciar(&mut tabla);
                    ancho = 9;
                    anterior = None;
                }
                257 => return Ok(salida),
                c => {
                    match anterior {
                        None => {
                            if (c as usize) < 256 {
                                salida.push(c as u8);
                            }
                        }
                        Some(a) => {
                            let primero;
                            if (c as usize) < tabla.len() && tabla[c as usize].3 > 0 {
                                primero = tabla[c as usize].2;
                                emitir(&tabla, c, &mut salida, &mut tmp);
                            } else if c as usize == tabla.len() {
                                primero = tabla[a as usize].2;
                                emitir(&tabla, a, &mut salida, &mut tmp);
                                salida.push(primero);
                            } else {
                                return Ok(salida); // código imposible: lo que haya
                            }
                            if tabla.len() < 4096 {
                                let (_, _, p0, l) = tabla[a as usize];
                                tabla.push((a, primero, p0, l + 1));
                            }
                        }
                    }
                    if (c as usize) < tabla.len() || anterior.is_none() {
                        anterior = Some(c.min(tabla.len() as u16 - 1));
                    }
                    let tope = tabla.len() + if cambio_temprano { 1 } else { 0 };
                    ancho = if tope >= 2048 {
                        12
                    } else if tope >= 1024 {
                        11
                    } else if tope >= 512 {
                        10
                    } else {
                        9
                    };
                    if salida.len() > limite {
                        return Err(Error::Limite("flujo descomprimido demasiado grande"));
                    }
                }
            }
        }
    }
    Ok(salida)
}

pub fn ascii_hex(entrada: &[u8]) -> Vec<u8> {
    let mut v = Vec::with_capacity(entrada.len() / 2);
    let mut alto: Option<u8> = None;
    for &c in entrada {
        if c == b'>' {
            break;
        }
        let d = match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            b'A'..=b'F' => c - b'A' + 10,
            _ => continue,
        };
        match alto.take() {
            Some(a) => v.push(a << 4 | d),
            None => alto = Some(d),
        }
    }
    if let Some(a) = alto {
        v.push(a << 4);
    }
    v
}

pub fn ascii85(entrada: &[u8], limite: usize) -> Resultado<Vec<u8>> {
    let mut v = Vec::with_capacity(entrada.len() * 4 / 5);
    let mut grupo = [0u32; 5];
    let mut n = 0usize;
    let mut e = entrada;
    if e.starts_with(b"<~") {
        e = &e[2..];
    }
    for &c in e {
        match c {
            b'~' => break,
            b'z' if n == 0 => v.extend_from_slice(&[0, 0, 0, 0]),
            b'!'..=b'u' => {
                grupo[n] = (c - b'!') as u32;
                n += 1;
                if n == 5 {
                    let x = grupo.iter().fold(0u64, |a, &d| a * 85 + d as u64) as u32;
                    v.extend_from_slice(&x.to_be_bytes());
                    n = 0;
                }
            }
            _ => {}
        }
        if v.len() > limite {
            return Err(Error::Limite("flujo descomprimido demasiado grande"));
        }
    }
    if n > 1 {
        for g in grupo.iter_mut().skip(n) {
            *g = 84;
        }
        let x = grupo.iter().fold(0u64, |a, &d| a * 85 + d as u64) as u32;
        v.extend_from_slice(&x.to_be_bytes()[..n - 1]);
    }
    Ok(v)
}

pub fn run_length(entrada: &[u8], limite: usize) -> Resultado<Vec<u8>> {
    let mut v = Vec::with_capacity(entrada.len() * 2);
    let mut i = 0;
    while i < entrada.len() {
        let l = entrada[i] as usize;
        i += 1;
        if l < 128 {
            let fin = (i + l + 1).min(entrada.len());
            v.extend_from_slice(&entrada[i..fin]);
            i = fin;
        } else if l > 128 {
            if let Some(&b) = entrada.get(i) {
                v.extend(std::iter::repeat_n(b, 257 - l));
            }
            i += 1;
        } else {
            break;
        }
        if v.len() > limite {
            return Err(Error::Limite("flujo descomprimido demasiado grande"));
        }
    }
    Ok(v)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::objeto::Obj;

    #[test]
    fn ascii() {
        assert_eq!(ascii_hex(b"48 65 6C 6c 6F>"), b"Hello");
        assert_eq!(ascii85(b"87cURD]i,\"Ebo80~>", 1000).unwrap(), b"Hello World!");
        assert_eq!(ascii85(b"z~>", 100).unwrap(), vec![0; 4]);
        assert_eq!(run_length(&[2, b'a', b'b', b'c', 254, b'x', 128], 100).unwrap(), b"abcxxx");
    }

    #[test]
    fn lzw_del_ejemplo_de_la_especificacion() {
        // 7.4.4.2, ejemplo: 45 45 45 45 45 65 45 45 45 66.
        let datos = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
        assert_eq!(lzw(&datos, true, 1000).unwrap(), vec![45, 45, 45, 45, 45, 65, 45, 45, 45, 66]);
    }

    #[test]
    fn flate_con_tope() {
        let grande = vec![0u8; 1_000_000];
        let z = miniz_oxide::deflate::compress_to_vec_zlib(&grande, 6);
        assert_eq!(inflar(&z, 2_000_000).unwrap().len(), 1_000_000);
        assert!(matches!(inflar(&z, 1000), Err(Error::Limite(_))));
        // Cortado a medias: lo que haya.
        let parte = inflar(&z[..z.len() / 2], 2_000_000).unwrap();
        assert!(parte.len() <= 1_000_000);
    }

    #[test]
    fn png_arriba() {
        let mut d = Dicc::default();
        d.poner(b"Predictor", Obj::Entero(12));
        d.poner(b"Columns", Obj::Entero(3));
        let datos = vec![2, 1, 2, 3, 2, 1, 1, 1];
        assert_eq!(predictor(datos, Some(&d), 100).unwrap(), vec![1, 2, 3, 2, 3, 4]);
    }

    #[test]
    fn tiff() {
        let mut d = Dicc::default();
        d.poner(b"Predictor", Obj::Entero(2));
        d.poner(b"Columns", Obj::Entero(4));
        assert_eq!(predictor(vec![1, 1, 1, 1], Some(&d), 100).unwrap(), vec![1, 2, 3, 4]);
    }
}
