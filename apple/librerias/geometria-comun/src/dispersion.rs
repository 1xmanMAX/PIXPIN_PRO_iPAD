//! Una dispersion rapida para los mapas de la geometria (vertices por
//! posicion, lados por sus extremos), que son millones de claves chicas: la
//! de `std` (SipHash) se lleva buena parte del tiempo.
//!
//! Multiplica y gira con un multiplicador **secreto**, sacado una vez por
//! proceso de la semilla aleatoria de `std`: quien arma un archivo no puede
//! calcular de antemano claves que choquen (con un multiplicador fijo, un
//! archivo hostil convertiria cada mapa en una lista).

use std::collections::{HashMap, HashSet};
use std::hash::{BuildHasher, Hasher};
use std::sync::OnceLock;

fn secreto() -> u64 {
    static S: OnceLock<u64> = OnceLock::new();
    *S.get_or_init(|| {
        // La semilla de std, mezclada, e impar.
        let h = std::collections::hash_map::RandomState::new()
            .build_hasher()
            .finish();
        (h ^ 0x9E37_79B9_7F4A_7C15) | 1
    })
}

#[derive(Clone, Copy)]
pub struct Semilla(u64);

impl Default for Semilla {
    fn default() -> Self {
        Semilla(secreto())
    }
}

impl BuildHasher for Semilla {
    type Hasher = Rapida;
    fn build_hasher(&self) -> Rapida {
        Rapida {
            h: self.0,
            k: self.0,
        }
    }
}

pub struct Rapida {
    h: u64,
    k: u64,
}

impl Rapida {
    #[inline]
    fn mezclar(&mut self, x: u64) {
        self.h = (self.h.rotate_left(27) ^ x).wrapping_mul(self.k);
    }
}

impl Hasher for Rapida {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for c in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..c.len()].copy_from_slice(c);
            self.mezclar(u64::from_le_bytes(b));
        }
    }
    #[inline]
    fn write_u32(&mut self, x: u32) {
        self.mezclar(u64::from(x));
    }
    #[inline]
    fn write_u64(&mut self, x: u64) {
        self.mezclar(x);
    }
    #[inline]
    fn write_usize(&mut self, x: usize) {
        self.mezclar(x as u64);
    }
    #[inline]
    fn finish(&self) -> u64 {
        // Los bits altos de un producto son los buenos: se bajan.
        let x = self.h.wrapping_mul(self.k);
        x ^ (x >> 29)
    }
}

pub type Mapa<K, V> = HashMap<K, V, Semilla>;
pub type Conjunto<K> = HashSet<K, Semilla>;

pub fn mapa<K, V>(n: usize) -> Mapa<K, V> {
    HashMap::with_capacity_and_hasher(n, Semilla::default())
}

pub fn conjunto<K>(n: usize) -> Conjunto<K> {
    HashSet::with_capacity_and_hasher(n, Semilla::default())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reparte_claves_parecidas() {
        // Posiciones en rejilla (bits de f32 que cambian poco): sin choques
        // de mas.
        let mut m: Mapa<[u32; 3], u32> = mapa(0);
        let mut cubos = std::collections::HashSet::new();
        let s = Semilla::default();
        for x in 0..40u32 {
            for y in 0..40u32 {
                for z in 0..10u32 {
                    let k = [
                        (x as f32 * 0.25).to_bits(),
                        (y as f32 * 0.25).to_bits(),
                        (z as f32).to_bits(),
                    ];
                    m.insert(k, x);
                    cubos.insert(s.hash_one(k) >> 50);
                }
            }
        }
        assert_eq!(m.len(), 16_000);
        // 16 000 claves en 16 384 cubos: al azar se llenan ~62 %.
        assert!(cubos.len() > 8_000, "{}", cubos.len());
    }
}
