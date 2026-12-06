//! Mapas de bits de JBIG2: filas empaquetadas (el bit alto, el píxel de la izquierda), 1 = negro (5.6 de T.88).

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mapa {
    pub w: u32,
    pub h: u32,
    pub fila: usize,
    pub d: Vec<u8>,
}

/// Operadores de combinación (7.4.1.5, 7.4.8.5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Op {
    Or,
    And,
    Xor,
    Xnor,
    Reemplazar,
}

impl Op {
    pub fn de(v: u8) -> Op {
        match v {
            1 => Op::And,
            2 => Op::Xor,
            3 => Op::Xnor,
            4 => Op::Reemplazar,
            _ => Op::Or,
        }
    }
    #[inline]
    fn byte(self, d: u8, s: u8) -> u8 {
        match self {
            Op::Or => d | s,
            Op::And => d & s,
            Op::Xor => d ^ s,
            Op::Xnor => !(d ^ s),
            Op::Reemplazar => s,
        }
    }
}

/// Tope de píxeles de un mapa (contra archivos malos): 2^28 bits = 32 MB.
pub const MAX_BITS: u64 = 1 << 28;

impl Mapa {
    pub fn nuevo(w: u32, h: u32, valor: bool) -> Option<Mapa> {
        if w as u64 * h as u64 > MAX_BITS {
            return None;
        }
        let fila = (w as usize).div_ceil(8);
        Some(Mapa { w, h, fila, d: vec![if valor { 0xFF } else { 0 }; fila * h as usize] })
    }

    #[inline]
    pub fn px(&self, x: i64, y: i64) -> u32 {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return 0;
        }
        ((self.d[y as usize * self.fila + (x as usize >> 3)] >> (7 - (x & 7))) & 1) as u32
    }

    #[inline]
    pub fn poner(&mut self, x: u32, y: u32, v: u32) {
        let i = y as usize * self.fila + (x as usize >> 3);
        let m = 0x80u8 >> (x & 7);
        if v != 0 {
            self.d[i] |= m;
        } else {
            self.d[i] &= !m;
        }
    }

    pub fn fila(&self, y: u32) -> &[u8] {
        &self.d[y as usize * self.fila..(y as usize + 1) * self.fila]
    }

    /// Copia la fila `y - 1` en la `y`.
    pub fn repetir_fila(&mut self, y: u32) {
        if y == 0 {
            return;
        }
        let f = self.fila;
        let (a, b) = self.d.split_at_mut(y as usize * f);
        b[..f].copy_from_slice(&a[(y as usize - 1) * f..]);
    }

    /// Columnas `[x0, x0 + w)` en un mapa nuevo.
    pub fn recorte(&self, x0: u32, w: u32) -> Mapa {
        let mut m = Mapa::nuevo(w, self.h, false).unwrap_or_default();
        for y in 0..self.h {
            for x in 0..w {
                let v = self.px((x0 + x) as i64, y as i64);
                if v != 0 {
                    m.poner(x, y, 1);
                }
            }
        }
        m
    }

    /// Dibuja `s` con su esquina de arriba a la izquierda en (x, y), combinando con `op`; lo que cae fuera, no.
    pub fn combinar(&mut self, s: &Mapa, x: i64, y: i64, op: Op) {
        if s.w == 0 || s.h == 0 {
            return;
        }
        let x0 = x.max(0);
        let x1 = (x + s.w as i64).min(self.w as i64);
        if x0 >= x1 {
            return;
        }
        let y0 = y.max(0);
        let y1 = (y + s.h as i64).min(self.h as i64);
        // Byte a byte del destino: los 8 bits de la fuente que caen en cada uno, con la máscara de lo que cubre.
        let bx0 = (x0 >> 3) as usize;
        let bx1 = ((x1 - 1) >> 3) as usize;
        let alineado = x >= 0 && x & 7 == 0;
        for yy in y0..y1 {
            let sy = (yy - y) as usize;
            let src = &s.d[sy * s.fila..(sy + 1) * s.fila];
            let dst = &mut self.d[yy as usize * self.fila..(yy as usize + 1) * self.fila];
            if alineado && bx1 > bx0 {
                // Bytes enteros (todos menos el último), de golpe.
                let n = bx1 - bx0;
                let (dd, ss) = (&mut dst[bx0..bx1], &src[..n]);
                match op {
                    Op::Or => dd.iter_mut().zip(ss).for_each(|(d, s)| *d |= *s),
                    Op::And => dd.iter_mut().zip(ss).for_each(|(d, s)| *d &= *s),
                    Op::Xor => dd.iter_mut().zip(ss).for_each(|(d, s)| *d ^= *s),
                    Op::Xnor => dd.iter_mut().zip(ss).for_each(|(d, s)| *d = !(*d ^ *s)),
                    Op::Reemplazar => dd.copy_from_slice(ss),
                }
                let bi = bx1;
                let ini = (bi as i64) * 8;
                let v = ocho_bits(src, ini - x);
                let z = (x1 - ini).min(8) as u32;
                let m = !(0xFFu16 >> z) as u8;
                let d = dst[bi];
                dst[bi] = (d & !m) | (op.byte(d, v) & m);
                continue;
            }
            for bi in bx0..=bx1 {
                let ini = (bi as i64) * 8;
                let sp = ini - x;
                let v = ocho_bits(src, sp);
                let a = (x0 - ini).max(0) as u32;
                let z = (x1 - ini).min(8) as u32;
                let m = (0xFFu8 >> a) & !(0xFFu16 >> z) as u8;
                let d = dst[bi];
                dst[bi] = (d & !m) | (op.byte(d, v) & m);
            }
        }
    }
}

/// Los 8 bits de `f` que empiezan en el bit `p` (que puede ser negativo); lo de fuera, 0.
#[inline]
pub(crate) fn ocho_bits(f: &[u8], p: i64) -> u8 {
    if p >= 0 {
        let i = (p >> 3) as usize;
        let sh = (p & 7) as u32;
        let hi = f.get(i).copied().unwrap_or(0) as u16;
        let lo = f.get(i + 1).copied().unwrap_or(0) as u16;
        ((((hi << 8) | lo) << sh) >> 8) as u8
    } else if p > -8 {
        f.first().copied().unwrap_or(0) >> (-p) as u32
    } else {
        0
    }
}
