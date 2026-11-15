//! **Las aristas que marcan la forma** de una malla: se sueldan los
//! vertices por una clave (la que de quien llama: el punto como lo vera el
//! visor) y de cada lado se cuentan los triangulos que lo usan y la normal
//! y la pieza de los dos primeros. Salen los lados sueltos (un triangulo) y
//! los de dos triangulos que doblan (o que separan dos piezas); los de mas
//! de dos (mallas raras) no.
//!
//! Los mapas van con la dispersion rapida y con su tamano de una vez; el
//! orden de salida no depende de ellos (quien llama ordena).

use crate::dispersion::{self, Mapa};
use std::hash::Hash;

/// Vertices soldados por clave: el id de cada clave y el punto de la
/// primera vez que se vio.
pub struct Soldados<K, P> {
    ids: Mapa<K, u32>,
    /// El punto de cada id.
    pub pos: Vec<P>,
}

impl<K: Hash + Eq, P: Copy> Soldados<K, P> {
    /// Con sitio para `n` vertices.
    pub fn con_capacidad(n: usize) -> Self {
        Soldados {
            ids: dispersion::mapa(n),
            pos: Vec::with_capacity(n),
        }
    }

    /// El id de `p` (con clave `k`): el de la primera vez que se vio la
    /// clave, o uno nuevo.
    #[inline]
    pub fn id(&mut self, k: K, p: P) -> u32 {
        let pos = &mut self.pos;
        *self.ids.entry(k).or_insert_with(|| {
            pos.push(p);
            (pos.len() - 1) as u32
        })
    }
}

/// Por lado: cuantos triangulos y, de los dos primeros, su normal y su
/// pieza.
type Lado<N> = (u8, [(N, u32); 2]);

/// Los lados de una malla soldada.
pub struct Lados<N> {
    lados: Mapa<(u32, u32), Lado<N>>,
}

impl<N: Copy + Default> Lados<N> {
    /// Con sitio para los lados de `triangulos` triangulos.
    pub fn con_capacidad(triangulos: usize) -> Self {
        Lados {
            lados: dispersion::mapa(triangulos * 3 / 2 + 1),
        }
    }

    /// Un triangulo de vertices soldados `a, b, c` (distintos), con su
    /// normal y su pieza.
    #[inline]
    pub fn triangulo(&mut self, a: u32, b: u32, c: u32, n: N, pieza: u32) {
        for (x, y) in [(a, b), (b, c), (c, a)] {
            let e = self
                .lados
                .entry((x.min(y), x.max(y)))
                .or_insert((0, [(N::default(), 0); 2]));
            if e.0 < 2 {
                e.1[e.0 as usize] = (n, pieza);
            }
            e.0 = e.0.saturating_add(1);
        }
    }

    /// Los lados que son arista: sueltos, o de dos triangulos de piezas
    /// distintas o que `doblan` (con sus dos normales). En el orden del
    /// mapa: quien llama los ordena.
    pub fn aristas(self, doblan: impl Fn(N, N) -> bool) -> Vec<(u32, u32)> {
        self.lados
            .into_iter()
            .filter(|(_, (veces, c))| match veces {
                1 => true,
                2 => c[0].1 != c[1].1 || doblan(c[0].0, c[1].0),
                _ => false,
            })
            .map(|(k, _)| k)
            .collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un cubo de 12 triangulos: 12 aristas (las diagonales de las caras
    /// no). Sin una cara, sus 4 lados quedan sueltos (y siguen siendo
    /// arista); con una cara de otra pieza, igual 12.
    #[test]
    fn cubo() {
        let p: Vec<[i32; 3]> = (0..8)
            .map(|k| [k & 1, (k >> 1) & 1, (k >> 2) & 1])
            .collect();
        let caras = [
            ([0, 2, 6, 4], [-1, 0, 0]),
            ([1, 5, 7, 3], [1, 0, 0]),
            ([0, 4, 5, 1], [0, -1, 0]),
            ([2, 3, 7, 6], [0, 1, 0]),
            ([0, 1, 3, 2], [0, 0, -1]),
            ([4, 6, 7, 5], [0, 0, 1]),
        ];
        let correr = |sin: usize| {
            let mut s: Soldados<[i32; 3], [i32; 3]> = Soldados::con_capacidad(8);
            let mut l: Lados<[i32; 3]> = Lados::con_capacidad(12);
            for (k, (q, n)) in caras.iter().enumerate() {
                if k == sin {
                    continue;
                }
                let v = q.map(|i| s.id(p[i], p[i]));
                l.triangulo(v[0], v[1], v[2], *n, 0);
                l.triangulo(v[0], v[2], v[3], *n, 0);
            }
            l.aristas(|a, b| a != b).len()
        };
        assert_eq!(correr(usize::MAX), 12);
        assert_eq!(correr(0), 12);
    }
}
