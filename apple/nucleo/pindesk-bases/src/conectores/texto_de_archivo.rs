//! **El texto de un archivo de fuera, con su codificacion adivinada**
//! (`TextoDeArchivo.kt`, §8.4: «detecta UTF-8, UTF-16 y Windows-1252»).
//!
//! Por orden:
//! 1. una marca de orden de bytes (BOM) manda: UTF-8, UTF-16 LE o BE;
//! 2. sin marca, muchos bytes nulos en posiciones pares o impares es UTF-16
//!    sin BOM (lo que escriben algunas exportaciones de Windows);
//! 3. si los bytes son UTF-8 valido, UTF-8;
//! 4. si no, Windows-1252 (Latin-1 con las comillas tipograficas y el «€»
//!    de Excel). Los cinco huecos que Windows-1252 no define se leen como
//!    Latin-1, para no perder ningun byte.

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Codificacion {
    Utf8,
    Utf16Le,
    Utf16Be,
    Windows1252,
}

impl Codificacion {
    /// El nombre del enumerado de Android (`UTF8`, `UTF16LE`…).
    pub fn nombre(self) -> &'static str {
        match self {
            Codificacion::Utf8 => "UTF8",
            Codificacion::Utf16Le => "UTF16LE",
            Codificacion::Utf16Be => "UTF16BE",
            Codificacion::Windows1252 => "WINDOWS1252",
        }
    }

    /// El nombre que se ensenia (`UTF-8`, `windows-1252`…).
    pub fn etiqueta(self) -> &'static str {
        match self {
            Codificacion::Utf8 => "UTF-8",
            Codificacion::Utf16Le => "UTF-16LE",
            Codificacion::Utf16Be => "UTF-16BE",
            Codificacion::Windows1252 => "windows-1252",
        }
    }

    pub const TODAS: [Codificacion; 4] = [
        Codificacion::Utf8,
        Codificacion::Utf16Le,
        Codificacion::Utf16Be,
        Codificacion::Windows1252,
    ];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leido {
    pub texto: String,
    pub codificacion: Codificacion,
    pub con_bom: bool,
}

/// Lee `bytes` con la codificacion `forzada` o con la que se adivine.
pub fn leer(bytes: &[u8], forzada: Option<Codificacion>) -> Leido {
    let (cod, bom) = match forzada {
        Some(c) => (c, bom_de(bytes) == Some(c)),
        None => adivinar(bytes),
    };
    let desde = if bom {
        match cod {
            Codificacion::Utf8 => 3,
            Codificacion::Utf16Le | Codificacion::Utf16Be => 2,
            Codificacion::Windows1252 => 0,
        }
    } else {
        0
    };
    let b = &bytes[desde.min(bytes.len())..];
    let texto = match cod {
        Codificacion::Utf8 => String::from_utf8_lossy(b).into_owned(),
        Codificacion::Utf16Le => utf16(b, u16::from_le_bytes),
        Codificacion::Utf16Be => utf16(b, u16::from_be_bytes),
        Codificacion::Windows1252 => windows1252(b),
    };
    Leido {
        texto,
        codificacion: cod,
        con_bom: bom,
    }
}

/// La codificacion y si trae BOM.
pub fn adivinar(bytes: &[u8]) -> (Codificacion, bool) {
    if let Some(c) = bom_de(bytes) {
        return (c, true);
    }
    if let Some(c) = utf16_sin_bom(bytes) {
        return (c, false);
    }
    let c = if std::str::from_utf8(bytes).is_ok() {
        Codificacion::Utf8
    } else {
        Codificacion::Windows1252
    };
    (c, false)
}

fn bom_de(b: &[u8]) -> Option<Codificacion> {
    if b.starts_with(&[0xEF, 0xBB, 0xBF]) {
        Some(Codificacion::Utf8)
    } else if b.starts_with(&[0xFF, 0xFE]) {
        Some(Codificacion::Utf16Le)
    } else if b.starts_with(&[0xFE, 0xFF]) {
        Some(Codificacion::Utf16Be)
    } else {
        None
    }
}

fn utf16_sin_bom(b: &[u8]) -> Option<Codificacion> {
    let n = b.len().min(4096) & !1;
    if n < 4 {
        return None;
    }
    let (mut pares, mut impares) = (0usize, 0usize);
    for (i, &x) in b[..n].iter().enumerate() {
        if x == 0 {
            if i % 2 == 0 {
                pares += 1;
            } else {
                impares += 1;
            }
        }
    }
    let mitad = (n / 2) as f64;
    if impares as f64 > mitad * 0.3 && (pares as f64) < mitad * 0.05 {
        Some(Codificacion::Utf16Le)
    } else if pares as f64 > mitad * 0.3 && (impares as f64) < mitad * 0.05 {
        Some(Codificacion::Utf16Be)
    } else {
        None
    }
}

fn utf16(b: &[u8], de: fn([u8; 2]) -> u16) -> String {
    let unidades: Vec<u16> = b.chunks_exact(2).map(|c| de([c[0], c[1]])).collect();
    let mut s = String::from_utf16_lossy(&unidades);
    if b.len() % 2 == 1 {
        s.push('\u{FFFD}');
    }
    s
}

/// Los 32 caracteres de 0x80–0x9F en Windows-1252 (0 = sin definir: se deja
/// el de Latin-1).
const CP1252: [u32; 32] = [
    0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
    0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC,
    0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
];

fn windows1252(b: &[u8]) -> String {
    b.iter()
        .map(|&v| {
            let v = u32::from(v);
            let c = if (0x80..=0x9F).contains(&v) && CP1252[(v - 0x80) as usize] != 0 {
                CP1252[(v - 0x80) as usize]
            } else {
                v
            };
            char::from_u32(c).unwrap_or('\u{FFFD}')
        })
        .collect()
}

/// Codifica `texto` en Windows-1252 (para las pruebas y el exportador que lo
/// pida); lo que no cabe sale como `?`.
pub fn a_windows1252(texto: &str) -> Vec<u8> {
    texto
        .chars()
        .map(|c| {
            let v = c as u32;
            if v < 0x80 || (0xA0..=0xFF).contains(&v) {
                v as u8
            } else if let Some(i) = CP1252.iter().position(|&x| x == v && x != 0) {
                0x80 + i as u8
            } else if (0x80..=0x9F).contains(&v) {
                v as u8
            } else {
                b'?'
            }
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn adivina_cada_codificacion() {
        assert_eq!(adivinar(b"\xEF\xBB\xBFa,b"), (Codificacion::Utf8, true));
        assert_eq!(adivinar(b"\xFF\xFEa\0,\0"), (Codificacion::Utf16Le, true));
        assert_eq!(adivinar(b"a\0,\0b\0\n\0"), (Codificacion::Utf16Le, false));
        assert_eq!(adivinar(b"\0a\0,\0b\0\n"), (Codificacion::Utf16Be, false));
        assert_eq!(adivinar("ñandú".as_bytes()), (Codificacion::Utf8, false));
        assert_eq!(
            adivinar(b"Pa\xF1o \x80"),
            (Codificacion::Windows1252, false)
        );
        assert_eq!(leer(b"Pa\xF1o \x80", None).texto, "Paño €");
        assert_eq!(a_windows1252("Paño €"), b"Pa\xF1o \x80");
    }
}
