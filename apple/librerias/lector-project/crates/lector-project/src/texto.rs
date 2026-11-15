//! Decodificacion de texto: UTF-16LE, UTF-8 y las paginas de codigos de un byte.

use crate::paginas as p;

/// La tabla de la mitad alta de una pagina de un byte; `None` si no se conoce.
fn tabla(pagina: u32) -> Option<&'static [u16; 128]> {
    Some(match pagina {
        437 => &p::CP437,
        850 => &p::CP850,
        874 => &p::CP874,
        1250 => &p::CP1250,
        1251 => &p::CP1251,
        1252 => &p::CP1252,
        1253 => &p::CP1253,
        1254 => &p::CP1254,
        1255 => &p::CP1255,
        1256 => &p::CP1256,
        1257 => &p::CP1257,
        1258 => &p::CP1258,
        10000 => &p::CP10000,
        _ => return None,
    })
}

/// Un byte en la pagina dada. Una pagina desconocida se trata como 1252.
pub fn caracter(pagina: u32, b: u8) -> char {
    if b < 0x80 {
        return b as char;
    }
    let t = tabla(pagina).unwrap_or(&p::CP1252);
    char::from_u32(t[(b - 0x80) as usize] as u32).unwrap_or('\u{FFFD}')
}

/// Bytes en una pagina de codigos (1200 = UTF-16LE, 65001 = UTF-8), hasta el primer nulo.
pub fn de_pagina(pagina: u32, b: &[u8]) -> String {
    match pagina {
        1200 => utf16(b),
        65001 => {
            let fin = b.iter().position(|&c| c == 0).unwrap_or(b.len());
            String::from_utf8_lossy(&b[..fin]).into_owned()
        }
        _ => b
            .iter()
            .take_while(|&&c| c != 0)
            .map(|&c| caracter(pagina, c))
            .collect(),
    }
}

/// UTF-16LE hasta el primer `0x0000` o el final del bloque.
pub fn utf16(b: &[u8]) -> String {
    let unidades = b
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .take_while(|&u| u != 0);
    char::decode_utf16(unidades)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

/// Texto de un archivo de texto (MPX, XER, XML sin declaracion): UTF-8 si es valido, si no 1252.
pub fn utf8_o_1252(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| caracter(1252, c)).collect(),
    }
}

/// Texto vacio (o solo espacios) = sin valor.
pub fn no_vacio(s: String) -> Option<String> {
    if s.trim().is_empty() {
        None
    } else {
        Some(s)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn paginas() {
        assert_eq!(de_pagina(1252, &[0x80, b'a', 0x93, 0xE9, 0, b'z']), "€a“é");
        assert_eq!(de_pagina(1251, &[0xCF, 0xF0]), "Пр");
        assert_eq!(de_pagina(65001, "día".as_bytes()), "día");
        assert_eq!(de_pagina(9999, &[0xF1]), "ñ");
        assert_eq!(utf16(&[0x54, 0, 0xE1, 0, 0, 0, 0x41, 0]), "Tá");
        assert_eq!(utf16(&[0x54, 0, 0x41]), "T");
    }
}
