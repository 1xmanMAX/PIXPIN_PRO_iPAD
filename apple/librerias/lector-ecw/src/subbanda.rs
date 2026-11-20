//! Una subbanda codificada (especificación §6.2 a §6.4): el byte de tipo y sus datos, a coeficientes cuantizados.

use crate::error::{corrupto, Error, Resultado};

/// Los tipos de codificación de una subbanda.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum Tipo {
    Raw = 1,
    Huffman = 2,
    Rango = 3,
    Rango8 = 4,
    Ceros = 5,
    RachaCeros = 6,
}

impl Tipo {
    pub fn de(b: u8) -> Option<Tipo> {
        Some(match b {
            1 => Tipo::Raw,
            2 => Tipo::Huffman,
            3 => Tipo::Rango,
            4 => Tipo::Rango8,
            5 => Tipo::Ceros,
            6 => Tipo::RachaCeros,
            _ => return None,
        })
    }
}

/// Va llenando la salida con los símbolos de 16 bits de HUFFMAN y RACHA_CEROS (especificación §6.3.1).
pub(crate) struct Emisor<'a> {
    s: &'a mut [i16],
    i: usize,
}

impl<'a> Emisor<'a> {
    pub(crate) fn nuevo(s: &'a mut [i16]) -> Self {
        Emisor { s, i: 0 }
    }
    pub(crate) fn lleno(&self) -> bool {
        self.i >= self.s.len()
    }
    /// Un símbolo: racha de ceros (bit 0x8000; longitud 0 = hasta el final) o valor en signo y magnitud.
    #[inline]
    pub(crate) fn simbolo(&mut self, p: u16) {
        if p & 0x8000 != 0 {
            let r = (p & 0x7fff) as usize;
            let fin = if r == 0 {
                self.s.len()
            } else {
                (self.i + r).min(self.s.len())
            };
            // La salida ya está a cero: basta con avanzar.
            self.s[self.i..fin].fill(0);
            self.i = fin;
        } else {
            let m = (p & 0x3fff) as i16;
            self.s[self.i] = if p & 0x4000 != 0 { -m } else { m };
            self.i += 1;
        }
    }
}

/// Decodifica la subbanda `b` (desde su byte de tipo) en `salida` (sus `ancho·alto` coeficientes en orden de filas).
pub fn decodificar(b: &[u8], salida: &mut [i16]) -> Resultado<()> {
    let Some(&t) = b.first() else {
        return corrupto("subbanda vacía");
    };
    let datos = &b[1..];
    match Tipo::de(t) {
        Some(Tipo::Raw) => {
            if datos.len() < 2 * salida.len() {
                return corrupto("subbanda RAW cortada");
            }
            for (v, par) in salida.iter_mut().zip(datos.chunks_exact(2)) {
                *v = i16::from_le_bytes([par[0], par[1]]);
            }
            Ok(())
        }
        Some(Tipo::Huffman) => crate::huffman::decodificar(datos, salida),
        Some(Tipo::Rango) => crate::rango::rango(datos, salida),
        Some(Tipo::Rango8) => crate::rango::rango8(datos, salida),
        Some(Tipo::Ceros) => {
            salida.fill(0);
            Ok(())
        }
        Some(Tipo::RachaCeros) => {
            let mut e = Emisor::nuevo(salida);
            let mut palabras = datos.chunks_exact(2);
            while !e.lleno() {
                let Some(p) = palabras.next() else {
                    return corrupto("subbanda de rachas cortada");
                };
                e.simbolo(u16::from_le_bytes([p[0], p[1]]));
            }
            Ok(())
        }
        None => Err(Error::Corrupto(format!(
            "tipo de subbanda desconocido ({t})"
        ))),
    }
}
