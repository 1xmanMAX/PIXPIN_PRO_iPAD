//! **El filtro adaptativo por bloques en frecuencia, con particiones** (PBFDAF, el «multidelay block frequency
//! domain adaptive filter» de Soo y Pang, 1990), en su forma de solapar y guardar (overlap-save):
//!
//! - Bloques de `B` muestras, FFT de `2B`. La respuesta del eco (de `P·B` muestras) se parte en `P` trozos de `B`;
//!   cada trozo `p` es un filtro `W_p` en frecuencia que se aplica al espectro de la referencia de hace `p` bloques
//!   (`X_p`). El eco estimado es `Y = Σ_p W_p·X_p`; de su inversa valen las últimas `B` muestras.
//! - El error `e = d − y` (micrófono menos eco estimado) se lleva a frecuencia con `B` ceros delante, `E`, y cada
//!   partición se corrige con el gradiente normalizado por casilla: `W_p += μ(k)·conj(X_p)·E / (Σ_p|X_p|² + δ)`.
//! - **La restricción del gradiente**: cada `W_p` tiene que ser un filtro de `B` muestras (la otra mitad, cero en el
//!   tiempo); si no, el solape circular lo ensucia. Se impone por turnos, unas particiones en cada bloque.
//!
//! Escrito a partir de la teoría publicada (Soo y Pang 1990; Haykin, «Adaptive Filter Theory», cap. de filtros en el
//! dominio de la frecuencia). No copia código de ninguna implementación.

use crate::fft::{Complejo, Fft};

/// Un filtro de `P` particiones sobre `B + 1` casillas (las de una señal real de `2B` muestras).
#[derive(Clone)]
pub struct Filtro {
    pub w: Vec<Vec<Complejo>>,
    /// La siguiente partición a la que toca imponer la restricción.
    turno: usize,
}

impl Filtro {
    pub fn nuevo(particiones: usize, casillas: usize) -> Self {
        Filtro { w: vec![vec![Complejo::CERO; casillas]; particiones], turno: 0 }
    }

    pub fn poner_a_cero(&mut self) {
        for p in self.w.iter_mut() {
            p.iter_mut().for_each(|c| *c = Complejo::CERO);
        }
    }

    pub fn copiar_de(&mut self, otro: &Filtro) {
        for (a, b) in self.w.iter_mut().zip(&otro.w) {
            a.copy_from_slice(b);
        }
    }

    /// El eco estimado en frecuencia: `Y = Σ_p W_p·X_p`. `historia(p)` da `X_p`.
    pub fn estimar(&self, x: &[Vec<Complejo>], cabeza: usize, y: &mut [Complejo]) {
        let p_total = self.w.len();
        let casillas = self.w[0].len();
        y[..casillas].iter_mut().for_each(|c| *c = Complejo::CERO);
        for p in 0..p_total {
            let xp = &x[(cabeza + x.len() - p) % x.len()];
            let wp = &self.w[p];
            for k in 0..casillas {
                y[k] += wp[k] * xp[k];
            }
        }
    }

    /// **Aprende** con el error `e` en frecuencia y el paso por casilla `paso[k]` (ya normalizado por la potencia).
    pub fn adaptar(&mut self, x: &[Vec<Complejo>], cabeza: usize, e: &[Complejo], paso: &[f32]) {
        let p_total = self.w.len();
        let casillas = self.w[0].len();
        for p in 0..p_total {
            let xp = &x[(cabeza + x.len() - p) % x.len()];
            let wp = &mut self.w[p];
            for k in 0..casillas {
                let g = xp[k].conj() * e[k];
                wp[k] += g.escalar(paso[k]);
            }
        }
    }

    /// **La restricción del gradiente** en `cuantas` particiones (por turnos). `tmp` es de `2B` complejos.
    pub fn restringir(&mut self, fft: &Fft, cuantas: usize, tmp: &mut [Complejo], real: &mut [f32]) {
        let n = fft.tamano();
        let b = n / 2;
        for _ in 0..cuantas.min(self.w.len()) {
            let p = self.turno;
            self.turno = (self.turno + 1) % self.w.len();
            let wp = &mut self.w[p];
            tmp[..=b].copy_from_slice(&wp[..=b]);
            fft.a_real(tmp, real);
            // El filtro solo puede tener B muestras: la segunda mitad, a cero.
            real[b..].iter_mut().for_each(|v| *v = 0.0);
            fft.de_real(real, tmp);
            wp.copy_from_slice(&tmp[..=b]);
        }
    }

    /// La energía del filtro (para ver si diverge).
    pub fn energia(&self) -> f32 {
        self.w.iter().flat_map(|p| p.iter()).map(|c| c.norma2()).sum()
    }
}
