//! **El decodificador aritmético MQ** (ITU-T T.88 anexo E.3 e ISO 15444-1 anexo C.3, que es el mismo), con la tabla
//! E.1 de estimación de probabilidad. Lo usan JBIG2 (regiones genéricas, refinamiento, enteros) y JPEG 2000 (EBCOT).
//!
//! Cada contexto es un byte: `(índice << 1) | mps`. Pasado el final de los datos se alimentan unos (como manda el
//! BYTEIN ante un marcador), así que un flujo truncado acaba en ruido acotado, nunca en un pánico.

/// Tabla E.1: (Qe, NMPS, NLPS, SWITCH).
const QE: [(u16, u8, u8, u8); 47] = [
    (0x5601, 1, 1, 1),
    (0x3401, 2, 6, 0),
    (0x1801, 3, 9, 0),
    (0x0AC1, 4, 12, 0),
    (0x0521, 5, 29, 0),
    (0x0221, 38, 33, 0),
    (0x5601, 7, 6, 1),
    (0x5401, 8, 14, 0),
    (0x4801, 9, 14, 0),
    (0x3801, 10, 14, 0),
    (0x3001, 11, 17, 0),
    (0x2401, 12, 18, 0),
    (0x1C01, 13, 20, 0),
    (0x1601, 29, 21, 0),
    (0x5601, 15, 14, 1),
    (0x5401, 16, 14, 0),
    (0x5101, 17, 15, 0),
    (0x4801, 18, 16, 0),
    (0x3801, 19, 17, 0),
    (0x3401, 20, 18, 0),
    (0x3001, 21, 19, 0),
    (0x2801, 22, 19, 0),
    (0x2401, 23, 20, 0),
    (0x2201, 24, 21, 0),
    (0x1C01, 25, 22, 0),
    (0x1801, 26, 23, 0),
    (0x1601, 27, 24, 0),
    (0x1401, 28, 25, 0),
    (0x1201, 29, 26, 0),
    (0x1101, 30, 27, 0),
    (0x0AC1, 31, 28, 0),
    (0x09C1, 32, 29, 0),
    (0x08A1, 33, 30, 0),
    (0x0521, 34, 31, 0),
    (0x0441, 35, 32, 0),
    (0x02A1, 36, 33, 0),
    (0x0221, 37, 34, 0),
    (0x0141, 38, 35, 0),
    (0x0111, 39, 36, 0),
    (0x0085, 40, 37, 0),
    (0x0049, 41, 38, 0),
    (0x0025, 42, 39, 0),
    (0x0015, 43, 40, 0),
    (0x0009, 44, 41, 0),
    (0x0005, 45, 42, 0),
    (0x0001, 45, 43, 0),
    (0x5601, 46, 46, 0),
];

/// Por estado (`índice << 1 | mps`): (Qe, estado tras un MPS, estado tras un LPS), de la tabla E.1.
static ESTADOS: [(u16, u8, u8); 94] = {
    let mut t = [(0u16, 0u8, 0u8); 94];
    let mut i = 0;
    while i < 94 {
        let (qe, nmps, nlps, sw) = QE[i >> 1];
        let mps = (i & 1) as u8;
        let mps_lps = if sw == 1 { 1 - mps } else { mps };
        t[i] = (qe, (nmps << 1) | mps, (nlps << 1) | mps_lps);
        i += 1;
    }
    t
};

/// Estado de un contexto (índice en la tabla E.1 y el símbolo más probable).
#[inline]
pub const fn contexto(indice: u8, mps: u8) -> u8 {
    (indice << 1) | (mps & 1)
}

pub struct Mq<'a> {
    d: &'a [u8],
    bp: usize,
    c: u32,
    a: u32,
    ct: i32,
    /// Bytes leídos de más allá del final (para saber si el flujo se acabó antes de tiempo).
    pub pasados: u32,
}

impl<'a> Mq<'a> {
    /// INITDEC (E.3.5).
    pub fn nuevo(d: &'a [u8]) -> Mq<'a> {
        let mut m = Mq { d, bp: 0, c: 0, a: 0x8000, ct: 0, pasados: 0 };
        m.c = (m.b(0) as u32) << 16;
        m.byte_in();
        m.c <<= 7;
        m.ct -= 7;
        m.a = 0x8000;
        m
    }

    #[inline]
    fn b(&self, i: usize) -> u8 {
        self.d.get(self.bp + i).copied().unwrap_or(0xFF)
    }

    /// Dónde va la lectura (bytes consumidos).
    pub fn posicion(&self) -> usize {
        self.bp.min(self.d.len())
    }

    /// BYTEIN (E.3.4).
    #[inline]
    fn byte_in(&mut self) {
        let b = self.b(0);
        if b == 0xFF {
            let b1 = self.b(1);
            if b1 > 0x8F {
                // Marcador (o el final): se alimentan unos.
                self.c += 0xFF00;
                self.ct = 8;
                if self.bp >= self.d.len() {
                    self.pasados += 1;
                }
            } else {
                self.bp += 1;
                self.c += (self.b(0) as u32) << 9;
                self.ct = 7;
            }
        } else {
            self.bp += 1;
            self.c += (self.b(0) as u32) << 8;
            self.ct = 8;
        }
    }

    /// DECODE (E.3.2) con el contexto `cx`.
    #[inline(always)]
    pub fn bit(&mut self, cx: &mut u8) -> u32 {
        let e = ESTADOS[(*cx as usize).min(93)];
        let qe = e.0 as u32;
        let mps = (*cx & 1) as u32;
        self.a -= qe;
        if (self.c >> 16) < qe {
            // LPS_EXCHANGE.
            let d = if self.a < qe {
                *cx = e.1;
                mps
            } else {
                *cx = e.2;
                1 - mps
            };
            self.a = qe;
            self.renorm();
            d
        } else {
            self.c -= qe << 16;
            if self.a & 0x8000 == 0 {
                // MPS_EXCHANGE.
                let d = if self.a < qe {
                    *cx = e.2;
                    1 - mps
                } else {
                    *cx = e.1;
                    mps
                };
                self.renorm();
                d
            } else {
                mps
            }
        }
    }

    /// Hasta `max` decisiones seguidas del símbolo más probable en el contexto `cx` que no piden renormalizar (ni
    /// cambian el estado): se consumen de golpe y se devuelve cuántas. Lo que decodificaría `bit` una a una.
    #[inline(always)]
    pub fn mps_seguidos(&mut self, cx: &u8, max: u32) -> u32 {
        let qe = ESTADOS[(*cx as usize).min(93)].0 as u32;
        let ch = self.c >> 16;
        if self.a < 0x8000 + qe || ch < qe {
            return 0;
        }
        let n = ((self.a - 0x8000) / qe).min(ch / qe).min(max);
        self.a -= n * qe;
        self.c -= (n * qe) << 16;
        n
    }

    /// RENORMD (E.3.3).
    #[inline(always)]
    fn renorm(&mut self) {
        // Varios bits de una vez (lo que falta para que A vuelva a tener el bit 15), sin pasar de CT.
        let mut n = self.a.leading_zeros().saturating_sub(16);
        while n > 0 {
            if self.ct == 0 {
                self.byte_in();
            }
            let k = n.min(self.ct as u32);
            self.a <<= k;
            self.c <<= k;
            self.ct -= k as i32;
            n -= k;
        }
    }
}

/// Un decodificador de enteros de JBIG2 (anexo A.2): 512 contextos propios.
pub struct Entero {
    cx: Box<[u8; 512]>,
}

impl Default for Entero {
    fn default() -> Self {
        Entero { cx: Box::new([0; 512]) }
    }
}

impl Entero {
    #[inline]
    fn un_bit(&mut self, mq: &mut Mq, prev: &mut usize) -> u32 {
        let d = mq.bit(&mut self.cx[*prev & 511]);
        *prev = if *prev < 256 { (*prev << 1) | d as usize } else { (((*prev << 1) | d as usize) & 511) | 256 };
        d
    }

    fn n_bits(&mut self, mq: &mut Mq, prev: &mut usize, n: u32) -> i64 {
        let mut v = 0i64;
        for _ in 0..n {
            v = (v << 1) | self.un_bit(mq, prev) as i64;
        }
        v
    }

    /// `None` es el valor fuera de banda (OOB).
    pub fn leer(&mut self, mq: &mut Mq) -> Option<i64> {
        let mut prev: usize = 1;
        let s = self.un_bit(mq, &mut prev);
        let v = if self.un_bit(mq, &mut prev) == 0 {
            self.n_bits(mq, &mut prev, 2)
        } else if self.un_bit(mq, &mut prev) == 0 {
            self.n_bits(mq, &mut prev, 4) + 4
        } else if self.un_bit(mq, &mut prev) == 0 {
            self.n_bits(mq, &mut prev, 6) + 20
        } else if self.un_bit(mq, &mut prev) == 0 {
            self.n_bits(mq, &mut prev, 8) + 84
        } else if self.un_bit(mq, &mut prev) == 0 {
            self.n_bits(mq, &mut prev, 12) + 340
        } else {
            self.n_bits(mq, &mut prev, 32) + 4436
        };
        if s == 1 {
            if v == 0 {
                None
            } else {
                Some(-v)
            }
        } else {
            Some(v)
        }
    }
}

/// El decodificador IAID (A.3): `largo` bits con todos los anteriores como contexto.
pub struct EnteroId {
    largo: u32,
    cx: Vec<u8>,
}

impl EnteroId {
    pub fn nuevo(largo: u32) -> EnteroId {
        let largo = largo.min(24);
        EnteroId { largo, cx: vec![0; 1 << (largo + 1)] }
    }
    pub fn leer(&mut self, mq: &mut Mq) -> u32 {
        let mut prev = 1usize;
        for _ in 0..self.largo {
            let d = mq.bit(&mut self.cx[prev]);
            prev = (prev << 1) | d as usize;
        }
        (prev - (1 << self.largo)) as u32
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// La secuencia de prueba de T.88 H.2: 30 bytes que, con un solo contexto, dan esos 32 bytes de decisiones.
    #[test]
    fn secuencia_h2() {
        let cod = [
            0x84, 0xC7, 0x3B, 0xFC, 0xE1, 0xA1, 0x43, 0x04, 0x02, 0x20, 0x00, 0x00, 0x41, 0x0D, 0xBB, 0x86, 0xF4, 0x31, 0x7F, 0xFF, 0x88, 0xFF, 0x37, 0x47, 0x1A, 0xDB, 0x6A, 0xDF,
            0xFF, 0xAC,
        ];
        let esperado = [
            0x00, 0x02, 0x00, 0x51, 0x00, 0x00, 0x00, 0xC0, 0x03, 0x52, 0x87, 0x2A, 0xAA, 0xAA, 0xAA, 0xAA, 0x82, 0xC0, 0x20, 0x00, 0xFC, 0xD7, 0x9E, 0xF6, 0xBF, 0x7F, 0xED, 0x90,
            0x4F, 0x46, 0xA3, 0xBF,
        ];
        let mut mq = Mq::nuevo(&cod);
        let mut cx = 0u8;
        for (i, &e) in esperado.iter().enumerate() {
            let mut b = 0u8;
            for _ in 0..8 {
                b = (b << 1) | mq.bit(&mut cx) as u8;
            }
            assert_eq!(b, e, "byte {i}");
        }
    }
}
