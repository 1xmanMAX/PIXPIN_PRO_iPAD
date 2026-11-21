//! **La lectura bit a bit** de los DWG R13+ (capitulo 2 de la Open Design
//! Specification): los bits van del mas alto al mas bajo de cada byte y los
//! valores de varios bytes en orden little-endian. Toda lectura comprueba
//! su limite y, si se pasa, da [`Error::Truncado`].

use crate::color::Color;
use crate::error::{Error, Resultado};
use crate::modelo::{Version, P2, P3};

/// Un lector de bits sobre un trozo de memoria.
#[derive(Clone)]
pub struct Bits<'a> {
    d: &'a [u8],
    /// Posicion en bits.
    pub pos: usize,
    /// Fin (exclusivo) en bits.
    pub fin: usize,
    pub v: Version,
}

const FUERA: Error = Error::Truncado("objeto");

impl<'a> Bits<'a> {
    pub fn nuevo(d: &'a [u8], v: Version) -> Bits<'a> {
        Bits {
            d,
            pos: 0,
            fin: d.len().saturating_mul(8),
            v,
        }
    }

    /// Un lector sobre los bits `[ini, fin)` de los mismos datos.
    pub fn trozo(&self, ini: usize, fin: usize) -> Bits<'a> {
        let fin = fin.min(self.d.len().saturating_mul(8));
        Bits {
            d: self.d,
            pos: ini.min(fin),
            fin,
            v: self.v,
        }
    }

    pub fn quedan(&self) -> usize {
        self.fin.saturating_sub(self.pos)
    }

    /// `n` bits (hasta 64) como numero, el primero el mas alto.
    #[inline]
    pub fn leer(&mut self, n: u32) -> Resultado<u64> {
        if n == 0 {
            return Ok(0);
        }
        if n > 64 {
            return Err(FUERA);
        }
        let fin = self.pos.checked_add(n as usize).ok_or(FUERA)?;
        if fin > self.fin {
            return Err(FUERA);
        }
        let ini = self.pos >> 3;
        let off = (self.pos & 7) as u32;
        // Camino rapido: los bits caben en 8 bytes leidos de una vez.
        if off + n <= 64 {
            if let Some(b) = self.d.get(ini..ini + 8) {
                let mut a = [0u8; 8];
                a.copy_from_slice(b);
                let w = u64::from_be_bytes(a) << off;
                self.pos = fin;
                return Ok(w >> (64 - n));
            }
        }
        // Una ventana de hasta 9 bytes con los bits pedidos.
        let bytes = (off + n).div_ceil(8) as usize;
        let trozo = self.d.get(ini..ini + bytes).ok_or(FUERA)?;
        let w = trozo.iter().fold(0u128, |w, &b| (w << 8) | b as u128);
        let sobran = bytes as u32 * 8 - off - n;
        let mascara = if n == 64 { u64::MAX } else { (1u64 << n) - 1 };
        self.pos = fin;
        Ok((w >> sobran) as u64 & mascara)
    }

    pub fn saltar(&mut self, bits: usize) -> Resultado<()> {
        let fin = self.pos.checked_add(bits).ok_or(FUERA)?;
        if fin > self.fin {
            return Err(FUERA);
        }
        self.pos = fin;
        Ok(())
    }

    /// B: un bit.
    #[inline]
    pub fn b(&mut self) -> Resultado<bool> {
        Ok(self.leer(1)? == 1)
    }
    /// BB: dos bits.
    pub fn bb(&mut self) -> Resultado<u8> {
        Ok(self.leer(2)? as u8)
    }
    /// RC: un byte.
    pub fn rc(&mut self) -> Resultado<u8> {
        Ok(self.leer(8)? as u8)
    }
    /// Bytes crudos (little-endian por byte).
    fn crudo(&mut self, n: u32) -> Resultado<u64> {
        let n = n.min(8);
        if n == 0 {
            return Ok(0);
        }
        // Los bytes en el orden del fichero y luego al reves (little-endian).
        let v = self.leer(8 * n)?;
        Ok(v.swap_bytes() >> (64 - 8 * n))
    }
    /// RS.
    pub fn rs(&mut self) -> Resultado<i16> {
        Ok(self.crudo(2)? as u16 as i16)
    }
    /// RL.
    pub fn rl(&mut self) -> Resultado<u32> {
        Ok(self.crudo(4)? as u32)
    }
    /// RD.
    pub fn rd(&mut self) -> Resultado<f64> {
        Ok(f64::from_bits(self.crudo(8)?))
    }
    /// 2RD.
    pub fn rd2(&mut self) -> Resultado<P2> {
        Ok([self.rd()?, self.rd()?])
    }
    /// BS.
    pub fn bs(&mut self) -> Resultado<i16> {
        Ok(match self.bb()? {
            0 => self.rs()?,
            1 => self.rc()? as i16,
            2 => 0,
            _ => 256,
        })
    }
    /// BL.
    pub fn bl(&mut self) -> Resultado<i32> {
        Ok(match self.bb()? {
            0 => self.rl()? as i32,
            1 => self.rc()? as i32,
            _ => 0,
        })
    }
    /// BL como cuenta: negativa o mayor que `max` es un fichero roto.
    pub fn cuenta(&mut self, max: usize) -> Resultado<usize> {
        let n = self.bl()?;
        if n < 0 || n as usize > max {
            return Err(Error::Corrupto(format!("cuenta imposible: {n}")));
        }
        // Cada elemento ocupa al menos un bit: mas que los que quedan es roto.
        if n as usize > self.quedan().saturating_add(64) {
            return Err(FUERA);
        }
        Ok(n as usize)
    }
    /// BLL (2010+): el numero de bytes en 3 bits fijos (los ficheros no usan
    /// el 3B variable que describe 2.4) y los bytes.
    pub fn bll(&mut self) -> Resultado<u64> {
        let n = self.leer(3)?;
        self.crudo(n as u32)
    }
    /// BD.
    pub fn bd(&mut self) -> Resultado<f64> {
        Ok(match self.bb()? {
            0 => self.rd()?,
            1 => 1.0,
            2 => 0.0,
            _ => return Err(Error::Corrupto("BD con codigo 3".into())),
        })
    }
    pub fn bd2(&mut self) -> Resultado<P2> {
        Ok([self.bd()?, self.bd()?])
    }
    pub fn bd3(&mut self) -> Resultado<P3> {
        Ok([self.bd()?, self.bd()?, self.bd()?])
    }
    /// DD: real con valor por defecto.
    pub fn dd(&mut self, def: f64) -> Resultado<f64> {
        Ok(match self.bb()? {
            0 => def,
            1 => {
                let mut b = def.to_le_bytes();
                for x in b.iter_mut().take(4) {
                    *x = self.rc()?;
                }
                f64::from_le_bytes(b)
            }
            2 => {
                let mut b = def.to_le_bytes();
                let (b4, b5) = (self.rc()?, self.rc()?);
                if let Some(x) = b.get_mut(4) {
                    *x = b4;
                }
                if let Some(x) = b.get_mut(5) {
                    *x = b5;
                }
                for x in b.iter_mut().take(4) {
                    *x = self.rc()?;
                }
                f64::from_le_bytes(b)
            }
            _ => self.rd()?,
        })
    }
    /// BT: grosor (2000+: un bit 1 = 0).
    pub fn bt(&mut self) -> Resultado<f64> {
        if self.v >= Version::R2000 && self.b()? {
            return Ok(0.0);
        }
        self.bd()
    }
    /// BE: extrusion (2000+: un bit 1 = 0,0,1).
    pub fn be(&mut self) -> Resultado<P3> {
        if self.v >= Version::R2000 && self.b()? {
            return Ok([0.0, 0.0, 1.0]);
        }
        self.bd3()
    }
    /// MC sin signo (el mapa de objetos).
    pub fn umc(&mut self) -> Resultado<u64> {
        let mut v = 0u64;
        for i in 0..9 {
            let b = self.rc()?;
            v |= ((b & 0x7f) as u64) << (7 * i);
            if b & 0x80 == 0 {
                return Ok(v);
            }
        }
        Err(Error::Corrupto("MC demasiado largo".into()))
    }
    /// MC con signo (el bit 0x40 del ultimo byte).
    pub fn mc(&mut self) -> Resultado<i64> {
        let mut v = 0i64;
        for i in 0..9 {
            let b = self.rc()?;
            if b & 0x80 == 0 {
                let neg = b & 0x40 != 0;
                v |= ((b & 0x3f) as i64) << (7 * i);
                return Ok(if neg { -v } else { v });
            }
            v |= ((b & 0x7f) as i64) << (7 * i);
        }
        Err(Error::Corrupto("MC demasiado largo".into()))
    }
    /// MS (tamano de objeto).
    pub fn ms(&mut self) -> Resultado<u64> {
        let mut v = 0u64;
        for i in 0..4 {
            let s = self.crudo(2)? as u16;
            v |= ((s & 0x7fff) as u64) << (15 * i);
            if s & 0x8000 == 0 {
                return Ok(v);
            }
        }
        Err(Error::Corrupto("MS demasiado largo".into()))
    }
    /// H: una referencia (codigo, valor).
    pub fn h(&mut self) -> Resultado<(u8, u64)> {
        let c = self.rc()?;
        let (codigo, n) = (c >> 4, c & 0x0f);
        if n > 8 {
            return Err(Error::Corrupto("handle de mas de 8 bytes".into()));
        }
        let mut v = 0u64;
        for _ in 0..n {
            v = (v << 8) | self.rc()? as u64;
        }
        Ok((codigo, v))
    }
    /// H resuelto respecto al handle del objeto (`base`).
    pub fn h_abs(&mut self, base: u64) -> Resultado<u64> {
        let (c, v) = self.h()?;
        Ok(match c {
            6 => base.wrapping_add(1),
            8 => base.wrapping_sub(1),
            0xA => base.wrapping_add(v),
            0xC => base.wrapping_sub(v),
            _ => v,
        })
    }
    /// T: cadena de 8 bits (BS largo y bytes en la pagina del plano).
    pub fn t8(&mut self) -> Resultado<String> {
        let n = self.bs()? as u16 as usize;
        if n.saturating_mul(8) > self.quedan() {
            return Err(FUERA);
        }
        let mut b = Vec::with_capacity(n);
        for _ in 0..n {
            b.push(self.rc()?);
        }
        while b.last() == Some(&0) {
            b.pop();
        }
        // Lo que no cabe en la pagina del plano va como `\U+XXXX` (como en DXF).
        Ok(crate::texto::escapes_unicode_owned(
            crate::texto::de_pagina(&b),
        ))
    }
    /// TU: cadena UTF-16 (BS caracteres).
    pub fn tu(&mut self) -> Resultado<String> {
        let n = self.bs()? as u16 as usize;
        if n.saturating_mul(16) > self.quedan() {
            return Err(FUERA);
        }
        let mut u = Vec::with_capacity(n);
        for _ in 0..n {
            u.push(self.crudo(2)? as u16);
        }
        while u.last() == Some(&0) {
            u.pop();
        }
        // Tambien aqui puede venir un `\U+XXXX` (lo deja asi Civil 3D en los
        // MTEXT de sus etiquetas: «m\U+00B2»), como en las de 8 bits y en DXF.
        // Android, 19-nov-2026 (ver PROCEDENCIA.md).
        Ok(crate::texto::escapes_unicode_owned(
            char::decode_utf16(u)
                .map(|r| r.unwrap_or('\u{FFFD}'))
                .collect(),
        ))
    }
    /// OT: tipo de objeto (2010+: dos bits y uno o dos bytes).
    pub fn ot(&mut self) -> Resultado<u16> {
        if self.v >= Version::R2010 {
            Ok(match self.bb()? {
                0 => self.rc()? as u16,
                1 => self.rc()? as u16 + 0x1f0,
                _ => self.crudo(2)? as u16,
            })
        } else {
            Ok(self.bs()? as u16)
        }
    }
    /// CMC de una tabla (capa): indice, y en 2004+ RGB y nombres.
    pub fn cmc(&mut self, cadenas: &mut Option<Bits<'a>>) -> Resultado<Color> {
        let i = self.bs()?;
        if self.v < Version::R2004 {
            return Ok(Color::de_aci(i as i32));
        }
        let rgb = self.bl()? as u32;
        let flags = self.rc()?;
        if flags & 1 != 0 {
            leer_tv(self, cadenas)?;
        }
        if flags & 2 != 0 {
            leer_tv(self, cadenas)?;
        }
        Ok(color_de_rgb(rgb, i))
    }
    /// ENC: el color de una entidad (2004+), su transparencia y si lleva
    /// handle de color de libro.
    pub fn enc(&mut self) -> Resultado<(Color, Option<u8>, bool)> {
        if self.v < Version::R2004 {
            return Ok((Color::de_aci(self.bs()? as i32), None, false));
        }
        let n = self.bs()? as u16;
        let flags = n & 0xff00;
        let indice = (n & 0x1ff) as i32;
        let mut color = Color::de_aci(indice);
        let mut transparencia = None;
        if flags & 0x8000 != 0 {
            let rgb = self.bl()? as u32;
            color = color_de_rgb(rgb, indice as i16);
        }
        let libro = flags & 0x4000 != 0;
        if flags & 0x2000 != 0 {
            let t = self.bl()? as u32;
            if t >> 24 == 3 {
                transparencia = Some(255 - (t & 0xff) as u8);
            }
        }
        Ok((color, transparencia, libro))
    }
}

/// El color de un BL de color verdadero (el byte alto dice la clase:
/// 0xC0 por capa, 0xC1 por bloque, 0xC2 RGB, 0xC3 indice).
pub fn color_de_rgb(rgb: u32, indice: i16) -> Color {
    match rgb >> 24 {
        0xC0 => Color::PorCapa,
        0xC1 => Color::PorBloque,
        0xC2 => Color::Rgb(rgb & 0x00ff_ffff),
        0xC3 => Color::de_aci((rgb & 0xff) as i32),
        0xC8 => Color::PorCapa,
        _ => Color::de_aci(indice as i32),
    }
}

/// TV: en 2007+ va en el flujo de cadenas (UTF-16); antes, en los datos.
pub fn leer_tv<'a>(d: &mut Bits<'a>, cadenas: &mut Option<Bits<'a>>) -> Resultado<String> {
    if d.v >= Version::R2007 {
        match cadenas {
            Some(s) => s.tu(),
            None => Ok(String::new()),
        }
    } else {
        d.t8()
    }
}

/// Donde empieza el flujo de cadenas de un objeto 2007+ cuyos datos acaban
/// en el bit `fin`, contando desde `ini` (capitulo 20.1).
pub fn flujo_de_cadenas<'a>(d: &Bits<'a>, ini: usize, fin: usize) -> Resultado<Option<Bits<'a>>> {
    if fin == 0 || fin <= ini {
        return Ok(None);
    }
    let mut b = d.trozo(fin - 1, fin);
    if !b.b()? {
        return Ok(None);
    }
    let mut p = fin.checked_sub(17).ok_or(FUERA)?;
    let mut m = d.trozo(p, fin);
    let mut tam = m.crudo(2)? as u16 as usize;
    if tam & 0x8000 != 0 {
        p = p.checked_sub(16).ok_or(FUERA)?;
        let mut m = d.trozo(p, fin);
        let alto = m.crudo(2)? as u16 as usize;
        tam = (tam & 0x7fff) | (alto << 15);
    }
    let comienzo = p.checked_sub(tam).ok_or(FUERA)?;
    if comienzo < ini {
        return Err(Error::Corrupto("flujo de cadenas fuera del objeto".into()));
    }
    Ok(Some(d.trozo(comienzo, p)))
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod pruebas {
    use super::*;

    #[test]
    fn ejemplos_de_la_especificacion() {
        // 5 BS: 257, 0, 256, 15, 0 (capitulo 2.2).
        let bits = "0000000001000000011011010000111110";
        let mut b = vec![0u8; bits.len().div_ceil(8)];
        for (i, c) in bits.chars().enumerate() {
            if c == '1' {
                b[i / 8] |= 0x80 >> (i % 8);
            }
        }
        let mut r = Bits::nuevo(&b, Version::R2000);
        assert_eq!(r.bs().unwrap(), 257);
        assert_eq!(r.bs().unwrap(), 0);
        assert_eq!(r.bs().unwrap(), 256);
        assert_eq!(r.bs().unwrap(), 15);
        assert_eq!(r.bs().unwrap(), 0);
        // MC: 10000010 00100100 = 4610; 11101001 10010111 11100110 00110101.
        let mut r = Bits::nuevo(
            &[0x82, 0x24, 0xE9, 0x97, 0xE6, 0x35, 0x85, 0x4B],
            Version::R2000,
        );
        assert_eq!(r.mc().unwrap(), 4610);
        assert_eq!(r.mc().unwrap(), 112823273);
        assert_eq!(r.mc().unwrap(), -1413);
        // MS: 00110001 11110100 10001101 00000000 = 4650033.
        let mut r = Bits::nuevo(&[0x31, 0xF4, 0x8D, 0x00], Version::R2000);
        assert_eq!(r.ms().unwrap(), 4650033);
        // Pasarse del final es un error, no un panico.
        let mut r = Bits::nuevo(&[0xff], Version::R2000);
        assert!(r.rl().is_err());
    }

    /// Una TU (2007+) con un `\U+XXXX` sale con su caracter, como las de
    /// 8 bits y las de DXF (Android, 19-nov-2026).
    #[test]
    fn la_cadena_utf16_cambia_los_escapes_unicode() {
        let texto: Vec<u16> = "5 m\\U+00B2".encode_utf16().collect();
        // BS con codigo 01 (un RC con la cuenta) y los caracteres en RS.
        let mut bits = String::from("01");
        bits += &format!("{:08b}", texto.len());
        for u in &texto {
            for byte in u.to_le_bytes() {
                bits += &format!("{byte:08b}");
            }
        }
        let mut b = vec![0u8; bits.len().div_ceil(8)];
        for (i, c) in bits.chars().enumerate() {
            if c == '1' {
                b[i / 8] |= 0x80 >> (i % 8);
            }
        }
        let mut r = Bits::nuevo(&b, Version::R2018);
        assert_eq!(r.tu().unwrap(), "5 m\u{B2}");
    }
}
