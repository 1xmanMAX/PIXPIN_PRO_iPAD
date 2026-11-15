//! Las cadenas: codigo de pagina de antes de 2007, UTF-16 de 2007+ y los
//! escapes `\U+XXXX` con que AutoCAD guarda en DXF lo que su pagina no tiene.

/// Los caracteres 0x80-0x9F de Windows-1252 (el resto coincide con Latin-1).
const CP1252_80: [u16; 32] = [
    0x20AC, 0x0081, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0x008D, 0x017D, 0x008F, 0x0090, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014,
    0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x009D, 0x017E, 0x0178,
];

/// Bytes de un texto en la pagina del plano (`$DWGCODEPAGE`). Se conoce
/// Windows-1252 (la de los planos en espanol, ingles, frances...); las demas
/// paginas de un byte se leen como Latin-1. Si los bytes ya son UTF-8
/// valido y tienen algo fuera de ASCII, se toman como UTF-8 (hay programas
/// que lo escriben asi aunque la cabecera diga otra cosa).
pub fn de_pagina(b: &[u8]) -> String {
    if b.is_ascii() {
        // Sin copia extra de validacion: ASCII es UTF-8.
        return String::from_utf8_lossy(b).into_owned();
    }
    if let Ok(s) = std::str::from_utf8(b) {
        return s.to_string();
    }
    b.iter()
        .map(|&c| match c {
            0x80..=0x9F => CP1252_80
                .get((c - 0x80) as usize)
                .and_then(|&u| char::from_u32(u as u32))
                .unwrap_or('?'),
            _ => c as char,
        })
        .collect()
}

/// UTF-16LE (los textos de 2007+). Se para en el primer cero.
pub fn de_utf16(b: &[u8]) -> String {
    let unidades = b
        .chunks_exact(2)
        .map(|c| match c {
            [a, b] => u16::from_le_bytes([*a, *b]),
            _ => 0,
        })
        .take_while(|&u| u != 0);
    char::decode_utf16(unidades)
        .map(|r| r.unwrap_or('\u{FFFD}'))
        .collect()
}

/// Como [`escapes_unicode`] pero sin copiar si no hay escapes.
pub fn escapes_unicode_owned(s: String) -> String {
    if !s.as_bytes().contains(&b'\\') {
        return s;
    }
    escapes_unicode(&s)
}

/// Cambia los `\U+XXXX` por su caracter (lo demas queda igual).
pub fn escapes_unicode(s: &str) -> String {
    // Casi ningun texto tiene una barra: un solo vistazo a los bytes.
    if !s.as_bytes().contains(&b'\\') || (!s.contains("\\U+") && !s.contains("\\u+")) {
        return s.to_string();
    }
    let mut r = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        let escape =
            matches!(b.get(i..i + 3), Some([b'\\', b'U' | b'u', b'+'])) && i + 7 <= b.len();
        if escape {
            if let Some(c) = s
                .get(i + 3..i + 7)
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .and_then(char::from_u32)
            {
                r.push(c);
                i += 7;
                continue;
            }
        }
        // Copiar el caracter entero (puede ser de varios bytes).
        let fin = (i + 1..=b.len())
            .find(|&j| s.is_char_boundary(j))
            .unwrap_or(b.len());
        r.push_str(s.get(i..fin).unwrap_or(""));
        i = fin;
    }
    r
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod pruebas {
    use super::*;

    #[test]
    fn paginas_y_escapes() {
        assert_eq!(de_pagina(b"caf\xe9 \x80"), "café €");
        assert_eq!(de_pagina("año".as_bytes()), "año");
        assert_eq!(de_utf16(&[0x41, 0, 0xf1, 0, 0, 0, 0x42, 0]), "Añ");
        assert_eq!(escapes_unicode("A\\U+00F1o \\U+2205 ñ"), "Año ∅ ñ");
        assert_eq!(escapes_unicode("\\U+zz"), "\\U+zz");
    }
}
