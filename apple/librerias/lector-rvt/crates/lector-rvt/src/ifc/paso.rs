//! El escritor STEP (ISO 10303-21): entidades numeradas, cadenas con su
//! escape y GlobalId deterministas.

use std::fmt::Write as _;

pub struct Escritor {
    /// La cabecera y lo escrito (al terminar solo falta el cierre).
    cuerpo: String,
    n: usize,
    semilla: u64,
}

fn fnv(s: &[u8], h0: u64) -> u64 {
    let mut h = h0;
    for b in s {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

const B64: &[u8; 64] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$";

/// Un GlobalId de IFC (22 caracteres) a partir de 128 bits.
pub fn guid_de(bits: u128) -> String {
    let mut out = [0u8; 22];
    // El primer caracter lleva 2 bits; los demas, 6 cada uno.
    out[0] = B64[((bits >> 126) & 0x3) as usize];
    for (k, c) in out.iter_mut().enumerate().skip(1) {
        let sh = 126 - 6 * k as u32;
        *c = B64[((bits >> sh) & 0x3f) as usize];
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// El GlobalId de una clave, con una semilla.
pub fn guid(semilla: u64, clave: &str) -> String {
    let a = fnv(clave.as_bytes(), semilla ^ 0xcbf2_9ce4_8422_2325);
    let b = fnv(clave.as_bytes(), a.rotate_left(17) ^ 0x9e37_79b9_7f4a_7c15);
    guid_de((u128::from(a) << 64) | u128::from(b))
}

/// Una cadena STEP: entre comillas, con `'` doblada, `\` doblada y lo que no
/// es ASCII imprimible en `\X2\…\X0\` (UTF-16 en hexadecimal).
pub fn texto(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('\'');
    let mut ancho = String::new();
    let volcar = |o: &mut String, ancho: &mut String| {
        if !ancho.is_empty() {
            o.push_str("\\X2\\");
            o.push_str(ancho);
            o.push_str("\\X0\\");
            ancho.clear();
        }
    };
    for c in s.chars() {
        if (' '..='~').contains(&c) {
            volcar(&mut o, &mut ancho);
            match c {
                '\'' => o.push_str("''"),
                '\\' => o.push_str("\\\\"),
                _ => o.push(c),
            }
        } else if !c.is_control() {
            let mut b = [0u16; 2];
            for u in c.encode_utf16(&mut b) {
                let _ = write!(ancho, "{u:04X}");
            }
        }
    }
    volcar(&mut o, &mut ancho);
    o.push('\'');
    o
}

pub use geometria_comun::paso::{real, real_en};

/// La semilla numerica de los GlobalId de un documento.
pub fn semilla(semilla: &str) -> u64 {
    fnv(semilla.as_bytes(), 0xcbf2_9ce4_8422_2325)
}

impl Escritor {
    /// `archivo` va en la cabecera, que se escribe ya.
    pub fn nuevo(semilla: &str, archivo: &str) -> Self {
        let mut s = String::with_capacity(1 << 16);
        s.push_str("ISO-10303-21;\nHEADER;\n");
        s.push_str("FILE_DESCRIPTION(('ViewDefinition [ReferenceView_V1.2]'),'2;1');\n");
        let _ = writeln!(
            s,
            "FILE_NAME({},'',(''),(''),'lector-rvt {}','lector-rvt','');",
            texto(archivo),
            crate::VERSION
        );
        s.push_str("FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n");
        Self {
            cuerpo: s,
            n: 0,
            semilla: self::semilla(semilla),
        }
    }

    /// Una entidad: devuelve su numero.
    pub fn ent(&mut self, s: &str) -> usize {
        self.n += 1;
        let _ = writeln!(self.cuerpo, "#{}={};", self.n, s);
        self.n
    }

    /// Una entidad con GlobalId (primer atributo) a partir de una clave,
    /// escrita de una vez (sin armar antes la entidad aparte).
    pub fn ent_g(&mut self, clase: &str, clave: &str, resto: &str) -> usize {
        let g = guid(self.semilla, clave);
        self.n += 1;
        let _ = writeln!(self.cuerpo, "#{}={clase}('{g}',{resto});", self.n);
        self.n
    }

    /// El archivo completo (el cuerpo ya escrito, mas el cierre).
    pub fn terminar(mut self) -> String {
        self.cuerpo.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
        self.cuerpo
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cadenas_reales_y_guid() {
        assert_eq!(texto("it's"), "'it''s'");
        assert_eq!(texto("año"), "'a\\X2\\00F1\\X0\\o'");
        assert_eq!(real(1.0), "1.");
        assert_eq!(real(0.5), "0.5");
        assert_eq!(real(1e-20), "0.");
        assert!(real(1.5e30).ends_with('.'));
        assert_eq!(real(-2.25), "-2.25");
        let g = guid(1, "x");
        assert_eq!(g.len(), 22);
        assert_eq!(g, guid(1, "x"));
        assert_ne!(g, guid(1, "y"));
        assert!(g.bytes().all(|b| B64.contains(&b)));
    }
}
