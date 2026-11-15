//! Los textos de STEP (ISO 10303-21, 6.3.3). Dentro de las comillas:
//! `''` es una comilla, `\\` una barra, `\S\c` el caracter `c` + 128 de la
//! pagina activa (ISO 8859-1 si no se cambia con `\P?\`), `\X\hh` un byte en
//! hexadecimal, `\X2\hhhh…\X0\` caracteres de 16 bits y `\X4\hhhhhhhh…\X0\`
//! de 32. Muchos programas escriben ademas UTF-8 directo (no es legal, pero
//! se acepta); un byte suelto que no es UTF-8 se lee como Latin-1.

pub fn decodificar(b: &[u8]) -> String {
    // Lo comun: ASCII sin escapes.
    if !b.iter().any(|&c| c == b'\\' || c == b'\'' || c >= 0x80)
        && let Ok(s) = std::str::from_utf8(b)
    {
        return s.to_owned();
    }
    let mut out = String::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'\'' => {
                out.push('\'');
                i += if b.get(i + 1) == Some(&b'\'') { 2 } else { 1 };
            }
            b'\\' => i = escape(b, i, &mut out),
            0x80.. => {
                // UTF-8 directo, o Latin-1 si no lo es.
                let largo = match c {
                    0xC2..=0xDF => 2,
                    0xE0..=0xEF => 3,
                    0xF0..=0xF4 => 4,
                    _ => 0,
                };
                match b
                    .get(i..i + largo)
                    .and_then(|s| std::str::from_utf8(s).ok())
                {
                    Some(s) if largo > 0 => {
                        out.push_str(s);
                        i += largo;
                    }
                    _ => {
                        out.push(char::from(c));
                        i += 1;
                    }
                }
            }
            _ => {
                out.push(char::from(c));
                i += 1;
            }
        }
    }
    out
}

fn hex(c: u8) -> Option<u32> {
    (c as char).to_digit(16)
}

/// Traduce el escape que empieza en `b[i] == '\\'`; devuelve donde sigue.
fn escape(b: &[u8], i: usize, out: &mut String) -> usize {
    let r = |k: usize| b.get(i + k).copied();
    match (r(1), r(2)) {
        (Some(b'\\'), _) => {
            out.push('\\');
            i + 2
        }
        (Some(b'S'), Some(b'\\')) => match r(3) {
            Some(c) => {
                out.push(char::from(c.wrapping_add(128)));
                i + 4
            }
            None => {
                out.push('\\');
                i + 1
            }
        },
        // `\PA\`: cambio de pagina de ISO 8859. Se ignora (se sigue en Latin-1).
        (Some(b'P'), Some(p)) if p.is_ascii_uppercase() && r(3) == Some(b'\\') => i + 4,
        (Some(b'X'), Some(b'\\')) => match (r(3).and_then(hex), r(4).and_then(hex)) {
            (Some(h), Some(l)) => {
                out.push(char::from_u32(h * 16 + l).unwrap_or('\u{FFFD}'));
                i + 5
            }
            _ => {
                out.push('\\');
                i + 1
            }
        },
        (Some(b'X'), Some(t @ (b'2' | b'4'))) if r(3) == Some(b'\\') => {
            let ancho = if t == b'2' { 4 } else { 8 };
            let mut j = i + 4;
            let mut previo: Option<u32> = None;
            loop {
                if b.get(j..j + 4) == Some(b"\\X0\\") {
                    j += 4;
                    break;
                }
                let Some(trozo) = b.get(j..j + ancho) else {
                    // Sin `\X0\`: se corta aqui.
                    j = b.len();
                    break;
                };
                let Some(v) = trozo
                    .iter()
                    .try_fold(0u32, |a, &c| hex(c).map(|h| a.wrapping_mul(16) | h))
                else {
                    break;
                };
                j += ancho;
                // Pares sustitutos de UTF-16 en `\X2\`.
                if (0xD800..0xDC00).contains(&v) {
                    previo = Some(v);
                    continue;
                }
                let ch = match previo.take() {
                    Some(alto) if (0xDC00..0xE000).contains(&v) => {
                        char::from_u32(0x10000 + ((alto - 0xD800) << 10) + (v - 0xDC00))
                    }
                    _ => char::from_u32(v),
                };
                out.push(ch.unwrap_or('\u{FFFD}'));
            }
            j
        }
        _ => {
            out.push('\\');
            i + 1
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::decodificar;

    #[test]
    fn escapes_de_step() {
        assert_eq!(decodificar(b"Planta \\X2\\00F1\\X0\\o"), "Planta ño");
        assert_eq!(decodificar(b"caf\\X\\E9"), "café");
        assert_eq!(decodificar(b"\\S\\i"), "é");
        assert_eq!(decodificar(b"a''b\\\\c"), "a'b\\c");
        assert_eq!(decodificar(b"\\X4\\0001F600\\X0\\"), "😀");
        assert_eq!(decodificar(b"\\X2\\D83DDE00\\X0\\"), "😀");
        assert_eq!(decodificar("ñandú".as_bytes()), "ñandú");
        assert_eq!(decodificar(b"\xF1"), "ñ");
        assert_eq!(decodificar(b"\\PA\\x"), "x");
    }

    #[test]
    fn escapes_rotos_no_revientan() {
        for t in [
            &b"\\"[..],
            b"\\X2\\00",
            b"\\X\\Z",
            b"\\S\\",
            b"\\X4\\zz",
            b"\\X2\\0041",
        ] {
            let _ = decodificar(t);
        }
        assert_eq!(decodificar(b"\\X2\\0041"), "A");
    }
}
