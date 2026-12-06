//! Las codificaciones de un solo byte (Anexo D), los nombres de glifo y las cadenas de texto del documento (7.9.2.2:
//! PDFDocEncoding, UTF-16BE con su marca o UTF-8 con la suya).

use super::tablas;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Base {
    Standard,
    WinAnsi,
    MacRoman,
    /// Sin codificación (fuente simbólica): el código tal cual.
    Ninguna,
}

pub fn tabla(b: Base) -> Option<&'static [u16; 256]> {
    match b {
        Base::Standard => Some(&tablas::STANDARD),
        Base::WinAnsi => Some(&tablas::WIN_ANSI),
        Base::MacRoman => Some(&tablas::MAC_ROMAN),
        Base::Ninguna => None,
    }
}

/// Un texto del documento (títulos, metadatos, etiquetas).
pub fn texto_pdf(b: &[u8]) -> String {
    if b.len() >= 2 && b[0] == 0xFE && b[1] == 0xFF {
        let u: Vec<u16> = b[2..].chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
        return limpiar(String::from_utf16_lossy(&u));
    }
    if b.len() >= 2 && b[0] == 0xFF && b[1] == 0xFE {
        let u: Vec<u16> = b[2..].chunks(2).map(|c| u16::from_le_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect();
        return limpiar(String::from_utf16_lossy(&u));
    }
    if b.len() >= 3 && b[..3] == [0xEF, 0xBB, 0xBF] {
        return limpiar(String::from_utf8_lossy(&b[3..]).into_owned());
    }
    let s: String = b
        .iter()
        .filter_map(|&c| {
            let u = tablas::PDF_DOC[c as usize] as u32;
            if u == 0 && c != 0 {
                None
            } else {
                char::from_u32(u)
            }
        })
        .collect();
    limpiar(s)
}

/// Sin los códigos de idioma de UTF-16 (`ESC xx ESC`) ni caracteres de control salvo los saltos.
fn limpiar(s: String) -> String {
    let mut out = String::with_capacity(s.len());
    let mut dentro = false;
    for c in s.chars() {
        if c == '\u{1b}' {
            dentro = !dentro;
            continue;
        }
        if dentro {
            continue;
        }
        if c == '\0' || (c.is_control() && c != '\n' && c != '\t') {
            if c == '\r' {
                out.push('\n');
            }
            continue;
        }
        out.push(c);
    }
    out
}

/// El texto Unicode de un nombre de glifo: la tabla, `uniXXXX[XXXX...]`, `uXXXX[XX]`, sufijos (`a.sc`) y ligaduras
/// con `_` (`f_f_i`).
pub fn unicode_de_nombre(n: &[u8]) -> Option<String> {
    let s = std::str::from_utf8(n).ok()?;
    let s = s.split('.').next().unwrap_or(s);
    if s.is_empty() {
        return None;
    }
    if s.contains('_') {
        let partes: Option<Vec<String>> = s.split('_').map(|p| uno(p)).collect();
        return partes.map(|v| v.concat());
    }
    uno(s)
}

fn uno(s: &str) -> Option<String> {
    if let Ok(i) = tablas::NOMBRES.binary_search_by(|(k, _)| (*k).cmp(s)) {
        return char::from_u32(tablas::NOMBRES[i].1).map(|c| c.to_string());
    }
    if let Some(h) = s.strip_prefix("uni") {
        if h.len() >= 4 && h.len() % 4 == 0 && h.bytes().all(|c| c.is_ascii_hexdigit()) {
            let mut out = String::new();
            let unidades: Vec<u16> = (0..h.len() / 4).filter_map(|k| u16::from_str_radix(&h[k * 4..k * 4 + 4], 16).ok()).collect();
            for c in char::decode_utf16(unidades) {
                out.push(c.ok()?);
            }
            return Some(out);
        }
    }
    if let Some(h) = s.strip_prefix('u') {
        if (4..=6).contains(&h.len()) && h.bytes().all(|c| c.is_ascii_hexdigit()) {
            return char::from_u32(u32::from_str_radix(h, 16).ok()?).map(|c| c.to_string());
        }
    }
    None
}

/// El pliegue de un carácter para buscar: minúsculas, sin tildes, ligaduras abiertas, comillas y guiones simples.
pub fn plegar(c: char, out: &mut String) {
    if c.is_ascii() {
        out.push(c.to_ascii_lowercase());
        return;
    }
    if let Ok(i) = tablas::PLIEGUE.binary_search_by(|(k, _)| k.cmp(&(c as u32))) {
        out.push_str(tablas::PLIEGUE[i].1);
        return;
    }
    // Marcas combinantes sueltas (U+0300–U+036F): fuera.
    if ('\u{300}'..='\u{36f}').contains(&c) {
        return;
    }
    for l in c.to_lowercase() {
        out.push(l);
    }
}

pub fn plegar_texto(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        plegar(c, &mut out);
    }
    out
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn nombres() {
        assert_eq!(unicode_de_nombre(b"aacute").as_deref(), Some("á"));
        assert_eq!(unicode_de_nombre(b"uni00F1").as_deref(), Some("ñ"));
        assert_eq!(unicode_de_nombre(b"u1F600").as_deref(), Some("😀"));
        assert_eq!(unicode_de_nombre(b"f_f_i").as_deref(), Some("ffi"));
        assert_eq!(unicode_de_nombre(b"a.sc").as_deref(), Some("a"));
        assert_eq!(unicode_de_nombre(b"Euro").as_deref(), Some("€"));
        assert_eq!(unicode_de_nombre(b"g123"), None);
    }

    #[test]
    fn textos() {
        assert_eq!(texto_pdf(b"\xfe\xff\x00C\x00a\x00f\x00\xe9"), "Café");
        assert_eq!(texto_pdf(b"Caf\xe9 \x80"), "Café •");
    }

    #[test]
    fn pliegue() {
        assert_eq!(plegar_texto("ÁRBOL Ñandú ﬁn Straße"), "arbol nandu fin strasse");
    }
}
