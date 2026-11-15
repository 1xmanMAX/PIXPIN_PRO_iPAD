//! Interprete minimo de RTF: de una nota de Project a texto plano.

use crate::texto;

/// Grupos que no son texto del documento y se saltan enteros.
const DESTINOS: &[&str] = &[
    "fonttbl",
    "colortbl",
    "stylesheet",
    "info",
    "pict",
    "object",
    "header",
    "footer",
    "listtable",
    "listoverridetable",
    "rsidtbl",
    "generator",
    "themedata",
    "datastore",
    "filetbl",
    "revtbl",
    "xmlnstbl",
    "latentstyles",
    "colorschememapping",
];
const MAX_GRUPOS: usize = 512;

#[derive(Clone, Copy)]
struct Estado {
    saltar: bool,
    uc: usize,
}

/// Una nota (bytes de 8 bits) a texto plano. Si no es RTF se toma como texto en `pagina`.
pub fn nota(bytes: &[u8], pagina: u32) -> Option<String> {
    let fin = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    let bytes = &bytes[..fin];
    let s = if bytes.starts_with(b"{\\rtf") {
        a_texto(bytes, pagina)
    } else {
        texto::de_pagina(pagina, bytes)
            .replace("\r\n", "\n")
            .replace('\r', "\n")
    };
    let s = s.trim_end_matches([' ', '\n', '\r', '\t']).to_string();
    texto::no_vacio(s)
}

pub fn a_texto(b: &[u8], pagina_inicial: u32) -> String {
    let mut salida = String::new();
    let mut pagina = pagina_inicial;
    let mut pila: Vec<Estado> = Vec::new();
    let mut e = Estado {
        saltar: false,
        uc: 1,
    };
    // Caracteres de reserva que quedan por saltar tras un \u.
    let mut reserva = 0usize;
    // Byte inicial pendiente de una pagina de dos bytes.
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        match c {
            b'{' => {
                if pila.len() >= MAX_GRUPOS {
                    break;
                }
                pila.push(e);
                reserva = 0;
                i += 1;
                // {\* ...}: destino opcional.
                if b.get(i) == Some(&b'\\') && b.get(i + 1) == Some(&b'*') {
                    e.saltar = true;
                    i += 2;
                }
            }
            b'}' => {
                if let Some(a) = pila.pop() {
                    e = a;
                }
                reserva = 0;
                i += 1;
            }
            b'\\' => {
                i += 1;
                let Some(&s) = b.get(i) else { break };
                if s.is_ascii_alphabetic() {
                    let ini = i;
                    while i < b.len() && b[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let palabra = std::str::from_utf8(&b[ini..i]).unwrap_or("");
                    let ini_num = i;
                    if b.get(i) == Some(&b'-') {
                        i += 1;
                    }
                    while i < b.len() && b[i].is_ascii_digit() && i - ini_num < 11 {
                        i += 1;
                    }
                    let numero: Option<i64> = std::str::from_utf8(&b[ini_num..i])
                        .ok()
                        .and_then(|t| t.parse().ok());
                    if numero.is_none() {
                        i = ini_num;
                    }
                    // El espacio que sigue a la palabra de control es su separador.
                    if b.get(i) == Some(&b' ') {
                        i += 1;
                    }
                    if DESTINOS.contains(&palabra) {
                        e.saltar = true;
                        continue;
                    }
                    match palabra {
                        "ansicpg" => pagina = numero.unwrap_or(1252).clamp(0, 70_000) as u32,
                        "uc" => e.uc = numero.unwrap_or(1).clamp(0, 16) as usize,
                        "u" => {
                            let mut n = numero.unwrap_or(0xFFFD);
                            if n < 0 {
                                n += 65_536;
                            }
                            if !e.saltar {
                                salida.push(
                                    char::from_u32(n.clamp(0, 0x10_FFFF) as u32)
                                        .unwrap_or('\u{FFFD}'),
                                );
                            }
                            reserva = e.uc;
                        }
                        _ if e.saltar || reserva > 0 => {
                            if reserva > 0 && !e.saltar {
                                // Una palabra de control no es un caracter de reserva: se interpreta abajo.
                                poner_simbolo(palabra, &mut salida);
                            }
                        }
                        _ => poner_simbolo(palabra, &mut salida),
                    }
                } else {
                    i += 1;
                    match s {
                        b'\'' => {
                            let hex = b
                                .get(i..i + 2)
                                .and_then(|h| std::str::from_utf8(h).ok())
                                .and_then(|h| u8::from_str_radix(h, 16).ok());
                            i = (i + 2).min(b.len());
                            if reserva > 0 {
                                reserva -= 1;
                            } else if let (Some(h), false) = (hex, e.saltar) {
                                salida.push(texto::caracter(pagina, h));
                            }
                        }
                        b'\\' | b'{' | b'}' => {
                            poner(&mut salida, s as char, &mut reserva, e.saltar)
                        }
                        b'~' => poner(&mut salida, '\u{A0}', &mut reserva, e.saltar),
                        b'_' => poner(&mut salida, '-', &mut reserva, e.saltar),
                        b'\r' | b'\n' => poner(&mut salida, '\n', &mut reserva, e.saltar),
                        _ => {}
                    }
                }
            }
            b'\r' | b'\n' => i += 1,
            _ => {
                i += 1;
                poner(
                    &mut salida,
                    texto::caracter(pagina, c),
                    &mut reserva,
                    e.saltar,
                );
            }
        }
    }
    salida
}

fn poner(salida: &mut String, c: char, reserva: &mut usize, saltar: bool) {
    if *reserva > 0 {
        *reserva -= 1;
    } else if !saltar {
        salida.push(c);
    }
}

fn poner_simbolo(palabra: &str, salida: &mut String) {
    let c = match palabra {
        "par" | "line" | "row" => '\n',
        "tab" | "cell" => '\t',
        "emdash" => '—',
        "endash" => '–',
        "bullet" => '•',
        "lquote" => '‘',
        "rquote" => '’',
        "ldblquote" => '“',
        "rdblquote" => '”',
        _ => return,
    };
    salida.push(c);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ejemplo_de_project() {
        let r = b"{\\rtf1\\ansi\\ansicpg1252\\deff0\\deflang1033{\\fonttbl{\\f0\\fswiss\\fprq2\\fcharset0 Arial;}}\r\n{\\*\\generator Msftedit 5.41.15.1507;}\\viewkind4\\uc1\\pard\\f0\\fs16 Notes Example\\par\r\n}\r\n\0";
        assert_eq!(nota(r, 1252).as_deref(), Some("Notes Example"));
    }

    #[test]
    fn acentos() {
        let r = b"{\\rtf1 Hola \\'e1rbol\\par l\\u237?nea}";
        assert_eq!(nota(r, 1252).as_deref(), Some("Hola árbol\nlínea"));
        assert_eq!(
            nota(b"texto llano \xF1", 1252).as_deref(),
            Some("texto llano ñ")
        );
        assert_eq!(nota(b"{\\rtf1 }", 1252), None);
    }

    #[test]
    fn no_desborda() {
        let mut r = b"{\\rtf1".to_vec();
        r.extend(std::iter::repeat_n(b'{', 100_000));
        let _ = a_texto(&r, 1252);
        let _ = a_texto(b"{\\rtf1 \\u-99999999999999999999 \\'", 1252);
    }
}
