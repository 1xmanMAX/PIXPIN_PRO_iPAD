//! **La potencia de un marco de 400 muestras**, con una FFT de radix mixto
//! (400 = 4 · 4 · 5 · 5) en `f64`.
//!
//! La comparten el log-mel de Whisper (`whisper::mel`) y el de Qwen3-ASR
//! (`qwen3::mel`). Antes cada uno hacia la DFT a mano: 201 cubos por 400
//! muestras, unos 80 mil productos por marco (32 millones por segundo de
//! audio). Esta hace unos 30 mil y, al ir en `f64`, sale igual o mas fina
//! que aquella en `f32` (ver las pruebas de equivalencia de cada mel). Es la
//! misma optimizacion que Android (`MelQwen3.Fft`, 28-nov-2026).

use std::f64::consts::PI;
use std::sync::OnceLock;

/// Las muestras de un marco.
pub const N_FFT: usize = 400;
/// Cubos de frecuencia de una FFT real de 400: 0..=200.
pub const CUBOS: usize = N_FFT / 2 + 1;

/// Hann periodica (`torch.hann_window(400)`: divide por N, no por N - 1),
/// coseno y seno de los giros `W_400^j`.
struct Tablas {
    hann: [f64; N_FFT],
    cos: [f64; N_FFT],
    sen: [f64; N_FFT],
}

fn tablas() -> &'static Tablas {
    static TABLAS: OnceLock<Tablas> = OnceLock::new();
    TABLAS.get_or_init(|| {
        let mut t = Tablas {
            hann: [0.0; N_FFT],
            cos: [0.0; N_FFT],
            sen: [0.0; N_FFT],
        };
        for j in 0..N_FFT {
            let a = 2.0 * PI * j as f64 / N_FFT as f64;
            t.hann[j] = 0.5 - 0.5 * a.cos();
            t.cos[j] = a.cos();
            t.sen[j] = -a.sin();
        }
        t
    })
}

/// La base de cada paso: 4 mientras se pueda (salvo 8, que da 2 · 4) y si
/// no el menor primo que divida.
fn factor(m: usize) -> usize {
    if m % 4 == 0 && m != 8 {
        return 4;
    }
    let mut p = 2;
    while p * p <= m {
        if m % p == 0 {
            return p;
        }
        p += 1;
    }
    m
}

/// La memoria de una transformada: no es de compartir entre hilos, cada
/// log-mel crea la suya (son 13 kB).
pub struct Fft400 {
    marco: [f64; N_FFT],
    re: [f64; N_FFT],
    im: [f64; N_FFT],
}

impl Default for Fft400 {
    fn default() -> Self {
        Self::new()
    }
}

impl Fft400 {
    pub fn new() -> Self {
        Self {
            marco: [0.0; N_FFT],
            re: [0.0; N_FFT],
            im: [0.0; N_FFT],
        }
    }

    /// `|X_k|^2` de los 201 cubos de `trozo` (400 muestras) con la Hann ya
    /// aplicada.
    pub fn potencia(&mut self, trozo: &[f32], potencia: &mut [f32; CUBOS]) {
        let t = tablas();
        for ((m, &x), h) in self.marco.iter_mut().zip(trozo).zip(&t.hann) {
            *m = x as f64 * h;
        }
        paso(&self.marco, &mut self.re, &mut self.im, t, 0, 1, N_FFT, 0);
        for (k, p) in potencia.iter_mut().enumerate() {
            *p = (self.re[k] * self.re[k] + self.im[k] * self.im[k]) as f32;
        }
    }
}

/// Decimacion en el tiempo: las `p` subtransformadas de `q = m / p` y luego
/// las mariposas de base `p`, `X[k + s·q] = Σ_r W_m^(r·(k + s·q)) · Y_r[k]`
/// con `W_m = W_n^(n/m)`.
#[allow(clippy::too_many_arguments)]
fn paso(
    x: &[f64; N_FFT],
    re: &mut [f64; N_FFT],
    im: &mut [f64; N_FFT],
    t: &Tablas,
    desde: usize,
    salto: usize,
    m: usize,
    sale: usize,
) {
    if m == 1 {
        re[sale] = x[desde];
        im[sale] = 0.0;
        return;
    }
    let p = factor(m);
    let q = m / p;
    for r in 0..p {
        paso(x, re, im, t, desde + r * salto, salto * p, q, sale + r * q);
    }
    let escala = N_FFT / m;
    // `p` nunca pasa de 5 con 400 (4, 4, 5, 5).
    let (mut t_re, mut t_im) = ([0f64; 5], [0f64; 5]);
    for k in 0..q {
        for s in 0..p {
            let (mut sr, mut si) = (0.0, 0.0);
            // El giro de r·(k + s·q) en W_m es (r·(k + s·q)·escala) mod n en
            // W_n: se avanza sumando, sin dividir.
            let avance = ((k + s * q) * escala) % N_FFT;
            let mut w = 0;
            for r in 0..p {
                let (a, b) = (re[sale + r * q + k], im[sale + r * q + k]);
                let (c, d) = (t.cos[w], t.sen[w]);
                sr += a * c - b * d;
                si += a * d + b * c;
                w += avance;
                if w >= N_FFT {
                    w -= N_FFT;
                }
            }
            t_re[s] = sr;
            t_im[s] = si;
        }
        for s in 0..p {
            re[sale + k + s * q] = t_re[s];
            im[sale + k + s * q] = t_im[s];
        }
    }
}

/// **Donde empieza y acaba lo que no es cero de cada filtro**: cada
/// triangulo ocupa unos pocos cubos de los 201 y multiplicar la fila entera
/// era sumar ceros. Sumar solo `[desde, hasta)` da exactamente lo mismo
/// (sumar `0 · x` con `x` finito no cambia un `f32`).
pub fn tramos(filtros: &[f32], bandas: usize) -> Vec<(usize, usize)> {
    (0..bandas)
        .map(|b| {
            let fila = &filtros[b * CUBOS..(b + 1) * CUBOS];
            let desde = fila.iter().position(|&x| x != 0.0).unwrap_or(CUBOS);
            let hasta = fila
                .iter()
                .rposition(|&x| x != 0.0)
                .map_or(desde, |i| i + 1);
            (desde, hasta)
        })
        .collect()
}

/// La DFT a mano de antes, en `f32` y con ocho sumas a la vez: la
/// referencia de las pruebas de equivalencia.
#[cfg(test)]
pub fn potencia_dft_anterior(trozo: &[f32], potencia: &mut [f32; CUBOS]) {
    static TABLAS: OnceLock<(Vec<f32>, Vec<f32>)> = OnceLock::new();
    let (cos, sin) = TABLAS.get_or_init(|| {
        let mut cos = vec![0f32; CUBOS * N_FFT];
        let mut sin = vec![0f32; CUBOS * N_FFT];
        for n in 0..N_FFT {
            let hann = 0.5 - 0.5 * (2.0 * PI * n as f64 / N_FFT as f64).cos();
            for k in 0..CUBOS {
                let a = 2.0 * PI * ((k * n) % N_FFT) as f64 / N_FFT as f64;
                cos[k * N_FFT + n] = (hann * a.cos()) as f32;
                sin[k * N_FFT + n] = (hann * a.sin()) as f32;
            }
        }
        (cos, sin)
    });
    for (k, p) in potencia.iter_mut().enumerate() {
        let c = &cos[k * N_FFT..(k + 1) * N_FFT];
        let s = &sin[k * N_FFT..(k + 1) * N_FFT];
        let (mut re, mut im) = ([0f32; 8], [0f32; 8]);
        for ((t, c), s) in trozo
            .chunks_exact(8)
            .zip(c.chunks_exact(8))
            .zip(s.chunks_exact(8))
        {
            for j in 0..8 {
                re[j] += t[j] * c[j];
                im[j] += t[j] * s[j];
            }
        }
        let (re, im): (f32, f32) = (re.iter().sum(), im.iter().sum());
        *p = re * re + im * im;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_fft_da_la_dft_exacta_en_f64() {
        // Contra la definicion en f64, cubo a cubo.
        let trozo: Vec<f32> = (0..N_FFT)
            .map(|i| ((i * 7919) % 1000) as f32 / 500.0 - 1.0)
            .collect();
        let mut rapida = [0f32; CUBOS];
        Fft400::new().potencia(&trozo, &mut rapida);
        let t = tablas();
        for (k, &p) in rapida.iter().enumerate() {
            let (mut re, mut im) = (0f64, 0f64);
            for (n, &x) in trozo.iter().enumerate() {
                let a = 2.0 * PI * ((k * n) % N_FFT) as f64 / N_FFT as f64;
                re += x as f64 * t.hann[n] * a.cos();
                im -= x as f64 * t.hann[n] * a.sin();
            }
            let exacta = re * re + im * im;
            assert!(
                (p as f64 - exacta).abs() <= 1e-6 * exacta.max(1.0),
                "cubo {k}: {p} frente a {exacta}"
            );
        }
    }

    #[test]
    fn los_tramos_cubren_todo_lo_que_no_es_cero() {
        let mut w = vec![0f32; 3 * CUBOS];
        w[5] = 1.0;
        w[9] = 2.0;
        w[CUBOS + 200] = 3.0;
        let t = tramos(&w, 3);
        assert_eq!(t, vec![(5, 10), (200, 201), (CUBOS, CUBOS)]);
    }
}
