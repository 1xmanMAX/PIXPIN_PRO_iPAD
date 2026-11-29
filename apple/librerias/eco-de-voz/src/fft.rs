//! **La transformada rápida de Fourier** (radix 2, iterativa, en el sitio). Solo lo que hace falta aquí: tamaños
//! potencia de dos (256 en el cancelador), señales reales que se transforman como complejas y su inversa normalizada.

use std::ops::{Add, AddAssign, Mul, Sub};

/// Un número complejo de `f32`.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Complejo {
    pub re: f32,
    pub im: f32,
}

impl Complejo {
    pub const CERO: Complejo = Complejo { re: 0.0, im: 0.0 };

    #[inline]
    pub fn new(re: f32, im: f32) -> Self {
        Complejo { re, im }
    }

    /// El conjugado.
    #[inline]
    pub fn conj(self) -> Self {
        Complejo { re: self.re, im: -self.im }
    }

    /// El módulo al cuadrado (la potencia).
    #[inline]
    pub fn norma2(self) -> f32 {
        self.re * self.re + self.im * self.im
    }

    #[inline]
    pub fn escalar(self, k: f32) -> Self {
        Complejo { re: self.re * k, im: self.im * k }
    }
}

impl Add for Complejo {
    type Output = Complejo;
    #[inline]
    fn add(self, o: Complejo) -> Complejo {
        Complejo { re: self.re + o.re, im: self.im + o.im }
    }
}

impl AddAssign for Complejo {
    #[inline]
    fn add_assign(&mut self, o: Complejo) {
        self.re += o.re;
        self.im += o.im;
    }
}

impl Sub for Complejo {
    type Output = Complejo;
    #[inline]
    fn sub(self, o: Complejo) -> Complejo {
        Complejo { re: self.re - o.re, im: self.im - o.im }
    }
}

impl Mul for Complejo {
    type Output = Complejo;
    #[inline]
    fn mul(self, o: Complejo) -> Complejo {
        Complejo { re: self.re * o.re - self.im * o.im, im: self.re * o.im + self.im * o.re }
    }
}

/// Una FFT de tamaño fijo, con sus giros y la permutación de bits ya calculados.
pub struct Fft {
    n: usize,
    giros: Vec<Complejo>,
    inversion: Vec<u32>,
}

impl Fft {
    /// Para `n` muestras (potencia de dos, al menos 2).
    pub fn nueva(n: usize) -> Fft {
        assert!(n >= 2 && n.is_power_of_two(), "la FFT pide una potencia de dos");
        let bits = n.trailing_zeros();
        let inversion = (0..n as u32).map(|i| i.reverse_bits() >> (32 - bits)).collect();
        let giros = (0..n / 2)
            .map(|k| {
                let a = -2.0 * std::f64::consts::PI * k as f64 / n as f64;
                Complejo::new(a.cos() as f32, a.sin() as f32)
            })
            .collect();
        Fft { n, giros, inversion }
    }

    pub fn tamano(&self) -> usize {
        self.n
    }

    /// La directa, en el sitio: `X[k] = Σ x[t]·e^(−2πi·kt/n)`.
    pub fn directa(&self, x: &mut [Complejo]) {
        self.mariposas(x, false);
    }

    /// La inversa, en el sitio y normalizada (`1/n`): `inversa(directa(x)) == x`.
    pub fn inversa(&self, x: &mut [Complejo]) {
        self.mariposas(x, true);
        let k = 1.0 / self.n as f32;
        for v in x.iter_mut() {
            *v = v.escalar(k);
        }
    }

    /// La directa de una señal real: `salida` (n complejos) con el espectro entero.
    pub fn de_real(&self, entrada: &[f32], salida: &mut [Complejo]) {
        debug_assert_eq!(entrada.len(), self.n);
        for (s, &e) in salida.iter_mut().zip(entrada) {
            *s = Complejo::new(e, 0.0);
        }
        self.directa(salida);
    }

    /// La inversa de un espectro del que solo vale la mitad de abajo (`0..=n/2`, el de una señal real): se completa
    /// con su simetría, se invierte y se deja la parte real en `salida`.
    pub fn a_real(&self, espectro: &mut [Complejo], salida: &mut [f32]) {
        let n = self.n;
        espectro[0].im = 0.0;
        espectro[n / 2].im = 0.0;
        for k in 1..n / 2 {
            espectro[n - k] = espectro[k].conj();
        }
        self.inversa(espectro);
        for (s, e) in salida.iter_mut().zip(espectro.iter()) {
            *s = e.re;
        }
    }

    fn mariposas(&self, x: &mut [Complejo], inversa: bool) {
        let n = self.n;
        debug_assert_eq!(x.len(), n);
        for i in 0..n {
            let j = self.inversion[i] as usize;
            if j > i {
                x.swap(i, j);
            }
        }
        let mut largo = 2;
        while largo <= n {
            let mitad = largo / 2;
            let paso = n / largo;
            let mut inicio = 0;
            while inicio < n {
                for k in 0..mitad {
                    let mut g = self.giros[k * paso];
                    if inversa {
                        g = g.conj();
                    }
                    let a = x[inicio + k];
                    let b = x[inicio + k + mitad] * g;
                    x[inicio + k] = a + b;
                    x[inicio + k + mitad] = a - b;
                }
                inicio += largo;
            }
            largo *= 2;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_y_un_tono() {
        let f = Fft::nueva(256);
        let x: Vec<f32> = (0..256).map(|t| (2.0 * std::f32::consts::PI * 8.0 * t as f32 / 256.0).cos()).collect();
        let mut esp = vec![Complejo::CERO; 256];
        f.de_real(&x, &mut esp);
        // Un coseno de 8 ciclos: toda la energía en las casillas 8 y 248.
        assert!((esp[8].re - 128.0).abs() < 1e-2, "{:?}", esp[8]);
        assert!(esp[9].norma2() < 1e-4);
        let mut y = vec![0.0f32; 256];
        f.a_real(&mut esp, &mut y);
        for (a, b) in x.iter().zip(&y) {
            assert!((a - b).abs() < 1e-5);
        }
    }
}
