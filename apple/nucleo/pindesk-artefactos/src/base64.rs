//! **Base64 estandar** (RFC 4648, con `=`): los archivos que van y vuelven de
//! Python ([`crate::python`]) y las fotos de [`crate::juntar`] en `data:`.
//! A mano para no traer una dependencia a un crate portable sin ninguna.

const ALFABETO: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Los bytes en base64, con relleno.
pub fn codificar(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for trozo in bytes.chunks(3) {
        let b = [
            trozo[0],
            trozo.get(1).copied().unwrap_or(0),
            trozo.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        s.push(ALFABETO[(n >> 18) as usize & 63] as char);
        s.push(ALFABETO[(n >> 12) as usize & 63] as char);
        s.push(if trozo.len() > 1 {
            ALFABETO[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        s.push(if trozo.len() > 2 {
            ALFABETO[n as usize & 63] as char
        } else {
            '='
        });
    }
    s
}

fn valor(c: u8) -> Option<u32> {
    Some(match c {
        b'A'..=b'Z' => c - b'A',
        b'a'..=b'z' => c - b'a' + 26,
        b'0'..=b'9' => c - b'0' + 52,
        b'+' | b'-' => 62,
        b'/' | b'_' => 63,
        _ => return None,
    } as u32)
}

/// De base64 (con o sin relleno; espacios y saltos de linea se saltan; vale
/// tambien el alfabeto de URL). `None` si hay algo que no es base64.
pub fn descodificar(texto: &str) -> Option<Vec<u8>> {
    let mut salida = Vec::with_capacity(texto.len() / 4 * 3);
    let mut acumulado = 0u32;
    let mut bits = 0u32;
    for &c in texto.as_bytes() {
        if c.is_ascii_whitespace() {
            continue;
        }
        if c == b'=' {
            break;
        }
        acumulado = (acumulado << 6) | valor(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            salida.push((acumulado >> bits) as u8);
            acumulado &= (1 << bits) - 1;
        }
    }
    Some(salida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_y_los_ejemplos_del_rfc() {
        for (claro, cifrado) in [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ] {
            assert_eq!(codificar(claro.as_bytes()), cifrado);
            assert_eq!(descodificar(cifrado).unwrap(), claro.as_bytes());
        }
        let todos: Vec<u8> = (0..=255).collect();
        assert_eq!(descodificar(&codificar(&todos)).unwrap(), todos);
        assert_eq!(codificar(&[1, 2, 3]), "AQID");
        assert_eq!(descodificar("AQ\nID").unwrap(), vec![1, 2, 3]);
        assert!(descodificar("no*vale").is_none());
    }
}
