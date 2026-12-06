//! **Bytes a hexadecimal en minusculas, sin un `format!` por byte**
//! (Android 0.261, `Hex.kt`, 28-nov-2026).
//!
//! `bytes.iter().map(|b| format!("{b:02x}")).collect()` monta una cadena
//! nueva por cada byte: un resumen SHA-256 son 32, y se hace uno por mensaje
//! en cada vuelta de sincronizacion (`canonico::sha256_hex`). Esto da lo
//! mismo de una sola reserva; lo fija la prueba de abajo contra el formato.

const CIFRAS: &[u8; 16] = b"0123456789abcdef";

/// `bytes` en hexadecimal de dos cifras minusculas por byte.
pub fn hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        s.push(char::from(CIFRAS[usize::from(b >> 4)]));
        s.push(char::from(CIFRAS[usize::from(b & 0x0f)]));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La de antes: una cadena por byte.
    fn hex_de_antes(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn da_lo_mismo_que_el_formato_de_antes() {
        let todos: Vec<u8> = (0..=255).collect();
        assert_eq!(hex(&todos), hex_de_antes(&todos));
        assert_eq!(hex(&[]), "");
        assert_eq!(hex(&[0, 0x0f, 0xf0, 0xff]), "000ff0ff");
        // Muchos al azar (un generador lineal, sin dependencias).
        let mut x: u32 = 12345;
        for largo in 0..200 {
            let v: Vec<u8> = (0..largo)
                .map(|_| {
                    x = x.wrapping_mul(1_103_515_245).wrapping_add(12_345);
                    (x >> 16) as u8
                })
                .collect();
            assert_eq!(hex(&v), hex_de_antes(&v));
        }
    }

    /// `cargo test -p pindesk-sincro hex::pruebas::medida -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn medida() {
        let v: Vec<u8> = (0..32).collect();
        let vueltas = 200_000;
        let t = std::time::Instant::now();
        let mut n = 0;
        for _ in 0..vueltas {
            n += hex_de_antes(std::hint::black_box(&v)).len();
        }
        let antes = t.elapsed();
        let t = std::time::Instant::now();
        for _ in 0..vueltas {
            n += hex(std::hint::black_box(&v)).len();
        }
        let ahora = t.elapsed();
        println!("hex de 32 bytes x{vueltas}: antes {antes:?}, ahora {ahora:?} ({n})");
    }
}
