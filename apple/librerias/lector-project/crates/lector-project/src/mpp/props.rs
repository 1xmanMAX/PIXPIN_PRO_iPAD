//! El bloque «Props»: un diccionario de clave numerica -> bytes.

use std::collections::HashMap;

use crate::bytes::{i32_en, trozo, u16_en, u32_en, u8_en};
use crate::texto;
use crate::tiempo::FechaHora;

use super::tipos;

#[derive(Debug, Default)]
pub struct Props {
    elementos: HashMap<u32, Vec<u8>>,
}

impl Props {
    /// Formato de MPP9, MPP12 y MPP14: (tamano, clave, tipo, datos, relleno a posicion par).
    pub fn leer(b: &[u8]) -> Props {
        let mut elementos = HashMap::new();
        let n = u16_en(b, 12).unwrap_or(0) as usize;
        let mut pos = 16usize;
        for _ in 0..n {
            let (Some(t), Some(clave)) = (u32_en(b, pos), u32_en(b, pos + 4)) else {
                break;
            };
            let t = t as usize;
            // El tamano viene del archivo: se compara con lo que queda, sin sumar (32 bits).
            if t < 1 || t > b.len().saturating_sub(pos + 12) {
                break;
            }
            elementos.insert(clave, b[pos + 12..pos + 12 + t].to_vec());
            pos += 12 + t + (t & 1);
        }
        Props { elementos }
    }

    /// Formato de Project 98: el tamano esta en el primer o en el tercer valor segun la clave.
    pub fn leer_mpp8(b: &[u8]) -> Props {
        let mut elementos = HashMap::new();
        let n = u16_en(b, 12).unwrap_or(0) as usize;
        let mut pos = 16usize;
        for _ in 0..n {
            let (Some(a), Some(clave), Some(c)) =
                (u32_en(b, pos), u32_en(b, pos + 4), u32_en(b, pos + 8))
            else {
                break;
            };
            let t = if u8_en(b, pos + 6) == Some(0x40) {
                a as usize
            } else if c == 65_536 {
                4
            } else {
                c as usize
            };
            if t < 1 || t > b.len().saturating_sub(pos + 12) {
                break;
            }
            elementos.insert(clave, b[pos + 12..pos + 12 + t].to_vec());
            pos += 12 + t + (t & 1);
        }
        Props { elementos }
    }

    pub fn bytes(&self, clave: u32) -> Option<&[u8]> {
        self.elementos.get(&clave).map(Vec::as_slice)
    }

    pub fn hay(&self, clave: u32) -> bool {
        self.elementos.contains_key(&clave)
    }

    pub fn u8(&self, clave: u32) -> Option<u8> {
        u8_en(self.bytes(clave)?, 0)
    }

    pub fn u16(&self, clave: u32) -> Option<u16> {
        u16_en(self.bytes(clave)?, 0)
    }

    pub fn i32(&self, clave: u32) -> Option<i32> {
        i32_en(self.bytes(clave)?, 0)
    }

    pub fn texto(&self, clave: u32) -> Option<String> {
        texto::no_vacio(texto::utf16(self.bytes(clave)?))
    }

    pub fn fecha(&self, clave: u32) -> Option<FechaHora> {
        tipos::fecha_hora(trozo(self.bytes(clave)?, 0, 4))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn relleno_a_par() {
        let mut b = vec![0u8; 16];
        b[12] = 2;
        b.extend([3, 0, 0, 0, 7, 0, 0, 0, 0, 0, 0, 0, b'a', b'b', b'c', 0]); // 3 bytes + relleno
        b.extend([2, 0, 0, 0, 9, 0, 0, 0, 0, 0, 0, 0, 0x34, 0x12]);
        let p = Props::leer(&b);
        assert_eq!(p.bytes(7), Some(&b"abc"[..]));
        assert_eq!(p.u16(9), Some(0x1234));
    }

    #[test]
    fn danado() {
        let mut b = vec![0u8; 16];
        b[12] = 0xFF;
        b[13] = 0xFF;
        b.extend([0xFF; 40]);
        assert!(Props::leer(&b).elementos.is_empty());
        assert!(Props::leer_mpp8(&b).elementos.is_empty());
        assert!(Props::leer(&[]).elementos.is_empty());
    }
}
