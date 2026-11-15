//! Un hasher rapido para claves cortas (handles, nombres): multiplicacion
//! plegada (128 bits, se juntan las dos mitades) con una semilla al azar
//! por proceso, para que un fichero hecho a proposito no pueda elegir
//! colisiones. El de la biblioteca (SipHash) es varias veces mas lento con
//! los millones de handles de un DWG grande.
use std::hash::{BuildHasher, Hasher};

/// El constructor de [`H`] (con la semilla del proceso).
#[derive(Clone, Copy)]
pub struct Rapido {
    semilla: u64,
    mult: u64,
}

impl Default for Rapido {
    fn default() -> Self {
        static SEMILLA: std::sync::OnceLock<(u64, u64)> = std::sync::OnceLock::new();
        let (semilla, mult) = *SEMILLA.get_or_init(|| {
            let r = std::collections::hash_map::RandomState::new();
            // El multiplicador impar y con bits altos (que mezcle).
            (
                r.hash_one(0x5eed_u64),
                r.hash_one(0xface_u64) | 0x9E37_79B9_0000_0001,
            )
        });
        Rapido { semilla, mult }
    }
}

#[inline]
fn mezclar(a: u64, b: u64) -> u64 {
    let p = u128::from(a).wrapping_mul(u128::from(b));
    (p as u64) ^ ((p >> 64) as u64)
}

pub struct H {
    estado: u64,
    mult: u64,
}

impl Hasher for H {
    #[inline]
    fn finish(&self) -> u64 {
        self.estado
    }
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        let mut trozos = bytes.chunks_exact(8);
        for c in &mut trozos {
            let mut b = [0u8; 8];
            b.copy_from_slice(c);
            self.write_u64(u64::from_le_bytes(b));
        }
        let resto = trozos.remainder();
        if !resto.is_empty() {
            let mut b = [0u8; 8];
            for (d, s) in b.iter_mut().zip(resto) {
                *d = *s;
            }
            self.write_u64(u64::from_le_bytes(b));
        }
        self.write_u64(bytes.len() as u64);
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.estado = mezclar(self.estado ^ i, self.mult);
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.write_u64(u64::from(i))
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.write_u64(i as u64)
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.write_u64(u64::from(i))
    }
}

impl BuildHasher for Rapido {
    type Hasher = H;
    #[inline]
    fn build_hasher(&self) -> H {
        H {
            estado: self.semilla,
            mult: self.mult,
        }
    }
}

/// Un `HashMap` con [`Rapido`].
pub type Mapa<K, V> = std::collections::HashMap<K, V, Rapido>;
/// Un `HashSet` con [`Rapido`].
pub type Conjunto<K> = std::collections::HashSet<K, Rapido>;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn distingue_claves_parecidas() {
        let mut m: Mapa<Vec<u8>, usize> = Mapa::default();
        for (i, k) in [
            &b""[..],
            b"\0",
            b"\0\0",
            b"a",
            b"a\0",
            b"abcdefgh",
            b"abcdefgh\0",
        ]
        .iter()
        .enumerate()
        {
            m.insert(k.to_vec(), i);
        }
        assert_eq!(m.len(), 7);
        let mut h: Mapa<u64, u64> = Mapa::default();
        for i in 0..10_000u64 {
            h.insert(i << 20, i);
        }
        assert!((0..10_000u64).all(|i| h.get(&(i << 20)) == Some(&i)));
    }
}
