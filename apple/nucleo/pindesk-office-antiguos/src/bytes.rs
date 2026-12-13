//! Lecturas de enteros en little-endian que **nunca se salen**: fuera del
//! trozo dan 0 (como `LectorDoc.u16`/`i32` en Android). Los desplazamientos
//! van en `i64`: las cuentas con lo que trae un archivo hostil no
//! desbordan, y uno negativo es «fuera».

/// El byte en `o`, o 0.
pub fn u8a(b: &[u8], o: i64) -> i32 {
    usize::try_from(o)
        .ok()
        .and_then(|o| b.get(o))
        .map_or(0, |&v| i32::from(v))
}

/// El `u16` en `o`, o 0 si no cabe entero.
pub fn u16a(b: &[u8], o: i64) -> i32 {
    match trozo_exacto(b, o, 2) {
        Some(s) => i32::from(u16::from_le_bytes([s[0], s[1]])),
        None => 0,
    }
}

/// El `i16` en `o`, o 0.
pub fn i16a(b: &[u8], o: i64) -> i32 {
    i32::from(u16a(b, o) as u16 as i16)
}

/// El `i32` en `o`, o 0 si no cabe entero.
pub fn i32a(b: &[u8], o: i64) -> i32 {
    match trozo_exacto(b, o, 4) {
        Some(s) => i32::from_le_bytes([s[0], s[1], s[2], s[3]]),
        None => 0,
    }
}

/// El `i64` en `o`, o 0.
pub fn i64a(b: &[u8], o: i64) -> i64 {
    match trozo_exacto(b, o, 8) {
        Some(s) => i64::from_le_bytes([s[0], s[1], s[2], s[3], s[4], s[5], s[6], s[7]]),
        None => 0,
    }
}

fn trozo_exacto(b: &[u8], o: i64, n: usize) -> Option<&[u8]> {
    let o = usize::try_from(o).ok()?;
    b.get(o..o.checked_add(n)?)
}

/// `b[a..z]` recortado a lo que hay (vacio si no hay nada).
pub fn trozo(b: &[u8], a: i64, z: i64) -> &[u8] {
    let n = b.len() as i64;
    let a = a.clamp(0, n) as usize;
    let z = z.clamp(0, n) as usize;
    if a >= z { &[] } else { &b[a..z] }
}

/// La pagina de codigos de Windows de Europa occidental, byte a caracter
/// (UTF-16). Los cinco huecos sin definir se quedan con su propio valor.
pub fn cp1252(v: u8) -> u16 {
    const ALTOS: [u16; 32] = [
        0x20AC, 0x81, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160,
        0x2039, 0x0152, 0x8D, 0x017D, 0x8F, 0x90, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013,
        0x2014, 0x02DC, 0x2122, 0x0161, 0x203A, 0x0153, 0x9D, 0x017E, 0x0178,
    ];
    if (0x80..0xA0).contains(&v) {
        ALTOS[usize::from(v - 0x80)]
    } else {
        u16::from(v)
    }
}

/// Unos bytes en CP-1252 como texto.
pub fn de_cp1252(b: &[u8]) -> String {
    let u: Vec<u16> = b.iter().map(|&v| cp1252(v)).collect();
    String::from_utf16_lossy(&u)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn fuera_del_trozo_es_cero_y_no_se_cuelga() {
        let b = [1u8, 2, 3, 4, 5];
        assert_eq!(u16a(&b, 0), 0x0201);
        assert_eq!(i32a(&b, 1), 0x0504_0302);
        // Caso negativo: lo que no cabe entero, o con desplazamiento malo.
        assert_eq!(i32a(&b, 2), 0);
        assert_eq!(u16a(&b, -1), 0);
        assert_eq!(u8a(&b, i64::MAX), 0);
        assert_eq!(trozo(&b, 3, 100), &[4, 5]);
        assert!(trozo(&b, 4, 2).is_empty());
        assert_eq!(i16a(&[0xFF, 0xFF], 0), -1);
        assert_eq!(de_cp1252(&[b'c', b'a', b'f', 0xE9, 0x80]), "café€");
    }
}
