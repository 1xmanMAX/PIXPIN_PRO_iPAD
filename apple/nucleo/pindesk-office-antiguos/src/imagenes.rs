//! Lo poco que hace falta saber de una imagen incrustada para escribirla en
//! un `.docx`/`.pptx` (Android `Imagenes.kt`): que es (por su firma) y cuanto
//! mide en pixeles (por su cabecera), sin decodificarla. Y los registros BLIP
//! de Office Art (el dibujo de Word/PowerPoint 97-2003, [MS-ODRAW]), que
//! guardan la imagen tras unas cabeceras.

use std::io::Read;

use crate::bytes::{i32a, trozo, u16a};

/// La extension por los primeros bytes; `None` si no se reconoce.
pub fn extension(b: &[u8]) -> Option<&'static str> {
    let n = b.len();
    let empieza = |p: &[u8]| b.starts_with(p);
    if n >= 8 && b[0] == 0x89 && b[1] == b'P' && b[2] == b'N' {
        return Some("png");
    }
    if n >= 3 && b[0] == 0xFF && b[1] == 0xD8 {
        return Some("jpeg");
    }
    if n >= 6 && empieza(b"GIF") {
        return Some("gif");
    }
    if n >= 2 && empieza(b"BM") {
        return Some("bmp");
    }
    if n >= 44 && i32a(b, 0) == 1 && b[40] == b' ' && b[41] == b'E' {
        return Some("emf");
    }
    if n >= 4
        && (i32a(b, 0) as u32 == 0x9AC6_CDD7
            || ((b[0] == 1 || b[0] == 2) && b[1] == 0 && b[2] == 9 && b[3] == 0))
    {
        return Some("wmf");
    }
    if n >= 4 && (empieza(b"II") || empieza(b"MM")) && (b[2] == 42 || b[3] == 42) {
        return Some("tiff");
    }
    if n >= 12 && empieza(b"RIFF") && &b[8..12] == b"WEBP" {
        return Some("webp");
    }
    if n > 5 {
        let cab: String = b[..n.min(256)].iter().map(|&c| char::from(c)).collect();
        let cab = cab.trim_start();
        if cab.starts_with("<svg") || (cab.starts_with("<?xml") && cab.contains("<svg")) {
            return Some("svg");
        }
    }
    None
}

fn be32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(o..o + 4)?.try_into().ok()?))
}

fn be16(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from(u16::from_be_bytes(
        b.get(o..o + 2)?.try_into().ok()?,
    )))
}

/// Ancho y alto en pixeles, si la cabecera lo dice (PNG, JPEG, GIF, BMP).
pub fn medida(b: &[u8]) -> Option<(u32, u32)> {
    let r = match extension(b)? {
        "png" => (be32(b, 16)?, be32(b, 20)?),
        "gif" => (u16a(b, 6) as u32, u16a(b, 8) as u32),
        "bmp" => (i32a(b, 18) as u32, i32a(b, 22).unsigned_abs()),
        "jpeg" => {
            let mut i = 2usize;
            let mut r = None;
            while i + 9 < b.len() {
                if b[i] != 0xFF {
                    i += 1;
                    continue;
                }
                let m = b[i + 1];
                if (0xC0..=0xCF).contains(&m) && m != 0xC4 && m != 0xC8 && m != 0xCC {
                    r = Some((be16(b, i + 7)?, be16(b, i + 5)?));
                    break;
                }
                if m == 0xD8 || m == 0x01 || (0xD0..=0xD7).contains(&m) {
                    i += 2;
                    continue;
                }
                i += 2 + be16(b, i + 2)? as usize;
            }
            r?
        }
        _ => return None,
    };
    let vale = |v: u32| (1..=100_000).contains(&v);
    (vale(r.0) && vale(r.1)).then_some(r)
}

/// La imagen de un registro BLIP de Office Art que empieza en `o` (cabecera
/// de 8 bytes incluida), o `None` si no es un BLIP. Los metarchivos
/// (EMF/WMF/PICT) pueden venir comprimidos con zlib; un DIB se vuelve BMP.
pub fn de_blip(b: &[u8], o: i64) -> Option<Vec<u8>> {
    if o < 0 || o + 8 > b.len() as i64 {
        return None;
    }
    let ver_inst = u16a(b, o);
    let tipo = u16a(b, o + 2);
    let largo = i32a(b, o + 4);
    if largo < 0 || o + 8 + i64::from(largo) > b.len() as i64 {
        return None;
    }
    let dos = (ver_inst >> 4) & 1 == 1;
    let datos = o + 8;
    let fin = datos + i64::from(largo);
    match tipo {
        0xF01A..=0xF01C => {
            // EMF, WMF, PICT: uid(s), cabecera de metarchivo de 34 bytes.
            let h = datos + if dos { 32 } else { 16 };
            if h + 34 > fin {
                return None;
            }
            let comprimido = crate::bytes::u8a(b, h + 32) == 0;
            let crudo = trozo(b, h + 34, fin);
            if comprimido {
                inflar(crudo)
            } else {
                Some(crudo.to_vec())
            }
        }
        0xF01D | 0xF01E | 0xF01F | 0xF029 | 0xF02A => {
            let h = datos + if dos { 32 } else { 16 } + 1;
            if h >= fin {
                return None;
            }
            let crudo = trozo(b, h, fin);
            Some(if tipo == 0xF01F {
                dib_a_bmp(crudo)
            } else {
                crudo.to_vec()
            })
        }
        _ => None,
    }
}

fn inflar(b: &[u8]) -> Option<Vec<u8>> {
    let mut sale = Vec::new();
    flate2::read::ZlibDecoder::new(b)
        .take(64 * 1024 * 1024)
        .read_to_end(&mut sale)
        .ok()?;
    Some(sale)
}

/// Un DIB (BITMAPINFOHEADER + pixeles) con la cabecera de archivo BMP
/// delante.
pub fn dib_a_bmp(dib: &[u8]) -> Vec<u8> {
    if dib.len() < 40 {
        return dib.to_vec();
    }
    let cab = i32a(dib, 0);
    let bits = u16a(dib, 14);
    let usados = i32a(dib, 32);
    let paleta = if bits <= 8 {
        (if usados > 0 {
            usados
        } else {
            1i32 << bits.clamp(0, 16)
        })
        .saturating_mul(4)
    } else if i32a(dib, 16) == 3 {
        12
    } else {
        0
    };
    let offset = 14i32.saturating_add(cab).saturating_add(paleta);
    let total = 14 + dib.len() as i32;
    let mut h = Vec::with_capacity(14 + dib.len());
    h.extend_from_slice(b"BM");
    h.extend_from_slice(&total.to_le_bytes());
    h.extend_from_slice(&[0, 0, 0, 0]);
    h.extend_from_slice(&offset.to_le_bytes());
    h.extend_from_slice(dib);
    h
}

/// Recorre registros de Office Art entre `desde` y `hasta` y devuelve las
/// imagenes que encuentre, en orden: los BLIP sueltos, los de dentro de un
/// FBSE y los de los contenedores (que se abren).
pub fn blips_en(b: &[u8], desde: i64, hasta: i64, profundidad: u32) -> Vec<Vec<u8>> {
    let mut r = Vec::new();
    let mut o = desde;
    let fin = hasta.min(b.len() as i64);
    while o + 8 <= fin && profundidad < 12 {
        let ver = u16a(b, o) & 0xF;
        let tipo = u16a(b, o + 2);
        let largo = i64::from(i32a(b, o + 4));
        if largo < 0 || o + 8 + largo > fin {
            break;
        }
        if ver == 0xF {
            r.extend(blips_en(b, o + 8, o + 8 + largo, profundidad + 1));
        } else if tipo == 0xF007 {
            let cb_nombre = i64::from(crate::bytes::u8a(b, o + 8 + 33));
            let dentro = o + 8 + 36 + cb_nombre;
            if dentro + 8 <= o + 8 + largo
                && let Some(x) = de_blip(b, dentro)
            {
                r.push(x);
            }
        } else if (0xF018..=0xF117).contains(&tipo)
            && let Some(x) = de_blip(b, o)
        {
            r.push(x);
        }
        o += 8 + largo;
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn firmas_y_medidas() {
        let png = crate::pruebas::foto_de_prueba();
        assert_eq!(extension(&png), Some("png"));
        assert_eq!(medida(&png), Some((4, 2)));
        assert_eq!(extension(b"GIF89a.."), Some("gif"));
        assert_eq!(extension(b"<svg xmlns='x'/>"), Some("svg"));
        // Caso negativo: lo que no es imagen.
        assert_eq!(extension(b"hola mundo"), None);
        assert_eq!(medida(b"hola mundo"), None);
        assert_eq!(de_blip(b"corto", 0), None);
    }
}
