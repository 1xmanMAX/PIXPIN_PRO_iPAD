//! **Lo que Kotlin y Java hacen con el texto**, para salir igual que el
//! movil: `String.format("%.3f")` (que redondea la mitad hacia arriba, no a
//! par como Rust), quitar los acentos como `Normalizer` NFD, el
//! `hashCode` de un `String`, leer un fichero en UTF-8 o en windows-1252 y
//! la fecha `aaaa-mm-dd hh:mm:ss`.

/// `String.format(Locale.ROOT, "%.{decimales}f", v)`: el valor exacto del
/// `double` redondeado a la mitad hacia arriba (`RoundingMode.HALF_UP`).
pub fn con_decimales(v: f64, decimales: usize) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }
    // El desarrollo decimal exacto (un double tiene como mucho 1074 cifras
    // tras la coma): con eso se redondea como Java.
    let exacto = format!("{:.1100}", v.abs());
    let (entera, fraccion) = exacto.split_once('.').unwrap_or((&exacto, ""));
    let mut cifras: Vec<u8> = entera
        .bytes()
        .chain(fraccion.bytes().take(decimales))
        .collect();
    let sube = fraccion
        .as_bytes()
        .get(decimales)
        .is_some_and(|&c| c >= b'5');
    if sube {
        let mut i = cifras.len();
        loop {
            if i == 0 {
                cifras.insert(0, b'1');
                break;
            }
            i -= 1;
            if cifras[i] == b'9' {
                cifras[i] = b'0';
            } else {
                cifras[i] += 1;
                break;
            }
        }
    }
    let largo_entera = cifras.len() - decimales;
    let mut s = String::new();
    if v.is_sign_negative() {
        s.push('-');
    }
    s.push_str(std::str::from_utf8(&cifras[..largo_entera]).unwrap_or("0"));
    if decimales > 0 {
        s.push('.');
        s.push_str(std::str::from_utf8(&cifras[largo_entera..]).unwrap_or(""));
    }
    s
}

/// La letra sin su acento (lo que deja `Normalizer.normalize(NFD)` antes de
/// quitar las marcas), en minuscula. `None` si no es una letra latina con
/// acento conocida.
fn sin_acento(c: char) -> Option<char> {
    Some(match c {
        'à' | 'á' | 'â' | 'ã' | 'ä' | 'å' | 'ā' | 'ă' | 'ą' => 'a',
        'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => 'c',
        'ď' => 'd',
        'è' | 'é' | 'ê' | 'ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => 'e',
        'ĝ' | 'ğ' | 'ġ' | 'ģ' => 'g',
        'ĥ' => 'h',
        'ì' | 'í' | 'î' | 'ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' => 'i',
        'ĵ' => 'j',
        'ķ' => 'k',
        'ĺ' | 'ļ' | 'ľ' => 'l',
        'ñ' | 'ń' | 'ņ' | 'ň' => 'n',
        'ò' | 'ó' | 'ô' | 'õ' | 'ö' | 'ō' | 'ŏ' | 'ő' => 'o',
        'ŕ' | 'ŗ' | 'ř' => 'r',
        'ś' | 'ŝ' | 'ş' | 'š' => 's',
        'ţ' | 'ť' => 't',
        'ù' | 'ú' | 'û' | 'ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => 'u',
        'ŵ' => 'w',
        'ý' | 'ÿ' | 'ŷ' => 'y',
        'ź' | 'ż' | 'ž' => 'z',
        _ => return None,
    })
}

/// `Normalizer.normalize(s.trim().lowercase(), NFD).filter { ... }`: en
/// minusculas, sin acentos y solo con lo que `deja` acepta.
pub fn limpio(s: &str, deja: impl Fn(char) -> bool) -> String {
    s.trim()
        .to_lowercase()
        .chars()
        .map(|c| sin_acento(c).unwrap_or(c))
        .filter(|&c| deja(c))
        .collect()
}

/// `String.hashCode()` de Java: por unidades UTF-16, con desbordamiento.
pub fn hash_java(s: &str) -> i32 {
    s.encode_utf16()
        .fold(0i32, |h, u| h.wrapping_mul(31).wrapping_add(i32::from(u)))
}

/// Lo que `windows-1252` pone en 0x80..0x9F (los huecos, el de reemplazo).
const CP1252_ALTO: [char; 32] = [
    '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}', 'Ž',
    '\u{FFFD}', '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{FFFD}',
    'ž', 'Ÿ',
];

/// **El texto de unos bytes**: UTF-8 si lo es (sin la marca del principio);
/// si no, windows-1252, la pagina en que suele escribir Civil 3D en español.
pub fn texto_de(b: &[u8]) -> String {
    let t = match std::str::from_utf8(b) {
        Ok(t) => t.to_string(),
        Err(_) => b
            .iter()
            .map(|&x| match x {
                0x80..=0x9F => CP1252_ALTO[(x - 0x80) as usize],
                _ => char::from(x),
            })
            .collect(),
    };
    t.strip_prefix('\u{FEFF}').map(str::to_string).unwrap_or(t)
}

/// `aaaa-mm-dd hh:mm:ss` de unos milisegundos (ya en la hora que se quiera).
pub fn fecha_y_hora(ms: i64) -> String {
    let s = ms.div_euclid(1000);
    let dias = s.div_euclid(86_400);
    let resto = s.rem_euclid(86_400);
    // De dias desde 1970 a fecha civil (Howard Hinnant).
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        resto / 3600,
        (resto / 60) % 60,
        resto % 60
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn redondea_la_mitad_hacia_arriba_como_java() {
        assert_eq!(con_decimales(0.125, 2), "0.13");
        assert_eq!(con_decimales(2.5, 0), "3");
        assert_eq!(con_decimales(1002.0, 4), "1002.0000");
        assert_eq!(con_decimales(9.9996, 3), "10.000");
        assert_eq!(con_decimales(-1.25, 3), "-1.250");
        assert_eq!(con_decimales(-0.0001, 3), "-0.000");
        // Lo que en binario queda por debajo de la mitad no sube.
        assert_eq!(con_decimales(1.005, 2), "1.00");
    }

    #[test]
    fn acentos_hash_y_paginas_de_windows() {
        assert_eq!(
            limpio(" Descripción ", |c| c.is_ascii_alphanumeric()),
            "descripcion"
        );
        assert_eq!(limpio("Coord. Ñ", |c| c.is_ascii_alphanumeric()), "coordn");
        assert_eq!(hash_java("borde"), 93_924_614);
        assert_eq!(hash_java(""), 0);
        assert_eq!(texto_de(b"Estaci\xf3n"), "Estación");
        assert_eq!(texto_de("\u{FEFF}hola".as_bytes()), "hola");
        assert_eq!(texto_de(b"\x80"), "€");
    }

    #[test]
    fn la_fecha_de_unos_milisegundos() {
        assert_eq!(fecha_y_hora(1_800_000_000_000), "2027-01-15 08:00:00");
        assert_eq!(fecha_y_hora(0), "1970-01-01 00:00:00");
        assert_eq!(fecha_y_hora(-1000), "1969-12-31 23:59:59");
    }
}
