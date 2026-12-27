//! Leer numeros de unos bytes sin salirse: fuera, cero o `None`.

pub fn u16_en(b: &[u8], i: usize) -> u16 {
    b.get(i..i + 2).map_or(0, |x| u16::from_le_bytes([x[0], x[1]]))
}

pub fn u32_en(b: &[u8], i: usize) -> u32 {
    b.get(i..i + 4).map_or(0, |x| u32::from_le_bytes([x[0], x[1], x[2], x[3]]))
}

pub fn i32_en(b: &[u8], i: usize) -> i32 {
    u32_en(b, i) as i32
}

pub fn u64_en(b: &[u8], i: usize) -> u64 {
    u64::from(u32_en(b, i)) | u64::from(u32_en(b, i + 4)) << 32
}

pub fn f32_en(b: &[u8], i: usize) -> f32 {
    f32::from_bits(u32_en(b, i))
}

pub fn f64_en(b: &[u8], i: usize) -> f64 {
    f64::from_bits(u64_en(b, i))
}

/// Un numero de un tipo de los de PLY y PCD.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    F32,
    F64,
}

impl Tipo {
    pub fn ancho(self) -> usize {
        match self {
            Tipo::I8 | Tipo::U8 => 1,
            Tipo::I16 | Tipo::U16 => 2,
            Tipo::I32 | Tipo::U32 | Tipo::F32 => 4,
            Tipo::F64 => 8,
        }
    }

    /// El que esta en `i`; `grande`, con el byte mayor delante.
    pub fn leer(self, b: &[u8], i: usize, grande: bool) -> f64 {
        let n = self.ancho();
        let Some(x) = b.get(i..i + n) else { return 0.0 };
        let mut v = [0u8; 8];
        for (k, c) in x.iter().enumerate() {
            v[if grande { n - 1 - k } else { k }] = *c;
        }
        let u = u64::from_le_bytes(v);
        match self {
            Tipo::I8 => f64::from(u as u8 as i8),
            Tipo::U8 => u as f64,
            Tipo::I16 => f64::from(u as u16 as i16),
            Tipo::U16 => u as f64,
            Tipo::I32 => f64::from(u as u32 as i32),
            Tipo::U32 => u as f64,
            Tipo::F32 => f64::from(f32::from_bits(u as u32)),
            Tipo::F64 => f64::from_bits(u),
        }
    }
}

/// Una linea sin su salto, y lo que queda detras.
pub fn linea(b: &[u8]) -> (&[u8], &[u8]) {
    match b.iter().position(|c| *c == b'\n') {
        Some(i) => (b[..i].strip_suffix(b"\r").unwrap_or(&b[..i]), &b[i + 1..]),
        None => (b, &[]),
    }
}
