//! **La transformada inversa de ondículas** (ISO 15444-1 anexo F): 5-3 reversible (F-5, F-6) y 9-7 irreversible
//! (F-7, tabla F.4) por elevación, con la extensión simétrica periódica (F-4) y el caso de un solo coeficiente.
//! Todo en `f32` (los enteros de la 5-3 son exactos en f32 hasta 2^24).
//!
//! Las filas se elevan una a una y las columnas de 16 en 16 («carriles» seguidos en memoria, que el compilador
//! vectoriza); filas y grupos de columnas van en varios hilos si hay muchos.

const ALFA: f32 = -1.586_134_342_059_924;
const BETA: f32 = -0.052_980_118_572_961;
const GAMMA: f32 = 0.882_911_075_530_934;
const DELTA: f32 = 0.443_506_852_043_971;
const K: f32 = 1.230_174_104_914_001;

const MARGEN: usize = 4;
const CARRILES: usize = 16;

/// Índice reflejado (extensión simétrica periódica) de `i` en una señal de largo `n` ≥ 2.
#[inline]
fn reflejar(i: isize, n: usize) -> usize {
    let p = 2 * (n as isize - 1);
    let m = i.rem_euclid(p);
    (if m < n as isize { m } else { p - m }) as usize
}

/// `floor` sin llamar a la biblioteca matemática (en x86-64 sin SSE4.1 lo es): exacto para |x| < 2^31.
#[inline(always)]
pub(crate) fn suelo(x: f32) -> f32 {
    let t = x as i32 as f32;
    if t > x {
        t - 1.0
    } else {
        t
    }
}

#[inline(always)]
fn paso<const L: usize, F: Fn(f32, f32, f32) -> f32>(t: &mut [f32], desde: usize, hasta: usize, primera_par: bool, f: F) {
    // Recorre k = desde, desde+2, ... (las posiciones de una paridad), con sus dos vecinas.
    let mut k = if primera_par == (desde % 2 == 0) { desde } else { desde + 1 };
    while k < hasta {
        let (a, b) = t.split_at_mut(k * L);
        let (c, d) = b.split_at_mut(L);
        let ant = &a[(k - 1) * L..k * L];
        let sig = &d[..L];
        for j in 0..L {
            c[j] = f(c[j], ant[j], sig[j]);
        }
        k += 2;
    }
}

/// Eleva una señal ya extendida (`n + 2·MARGEN` posiciones de `L` carriles). `par`: si la primera muestra real
/// tiene coordenada absoluta impar (entonces es de paso alto).
#[inline(always)]
fn elevar<const L: usize>(t: &mut [f32], n: usize, par: usize, reversible: bool) {
    let total = n + 2 * MARGEN;
    // La posición k del búfer es de paso bajo si k + par + MARGEN es par.
    let bajas_pares = (par + MARGEN) % 2 == 0;
    if reversible {
        paso::<L, _>(t, 1, total - 1, bajas_pares, |x, a, b| x - suelo((a + b + 2.0) * 0.25));
        paso::<L, _>(t, 2, total - 2, !bajas_pares, |x, a, b| x + suelo((a + b) * 0.5));
    } else {
        let (kb, ka) = if bajas_pares { (K, 1.0 / K) } else { (1.0 / K, K) };
        for (k, v) in t[..total * L].chunks_exact_mut(L).enumerate() {
            let f = if k % 2 == 0 { kb } else { ka };
            v.iter_mut().for_each(|x| *x *= f);
        }
        paso::<L, _>(t, 1, total - 1, bajas_pares, |x, a, b| x - DELTA * (a + b));
        paso::<L, _>(t, 2, total - 2, !bajas_pares, |x, a, b| x - GAMMA * (a + b));
        paso::<L, _>(t, 3, total - 3, bajas_pares, |x, a, b| x - BETA * (a + b));
        paso::<L, _>(t, 4, total - 4, !bajas_pares, |x, a, b| x - ALFA * (a + b));
    }
}

/// La síntesis 1D de `L` señales a la vez ya cargadas en `t` (posiciones MARGEN..MARGEN+n); rellena la extensión.
#[inline(always)]
fn sintesis<const L: usize>(t: &mut [f32], n: usize, par: usize, reversible: bool) {
    if n == 1 {
        if par == 1 {
            t[MARGEN * L..(MARGEN + 1) * L].iter_mut().for_each(|v| *v /= 2.0);
        }
        return;
    }
    for k in 0..MARGEN {
        let i = k as isize - MARGEN as isize;
        let src = reflejar(i, n) + MARGEN;
        t.copy_within(src * L..(src + 1) * L, k * L);
        let src2 = reflejar((n + k) as isize, n) + MARGEN;
        let dst2 = MARGEN + n + k;
        t.copy_within(src2 * L..(src2 + 1) * L, dst2 * L);
    }
    elevar::<L>(t, n, par, reversible);
}

fn filas(a: &mut [f32], w: usize, par: usize, reversible: bool) {
    let mut t = vec![0f32; w + 2 * MARGEN];
    for fila in a.chunks_exact_mut(w) {
        t[MARGEN..MARGEN + w].copy_from_slice(fila);
        sintesis::<1>(&mut t, w, par, reversible);
        fila.copy_from_slice(&t[MARGEN..MARGEN + w]);
    }
}

/// Las columnas [x, x + 16) de `a` (w × h); las que falten se rellenan con ceros y no se escriben de vuelta.
///
/// # Seguridad
/// `a` apunta a w·h valores; quien llama garantiza que nadie más toca esas columnas a la vez.
unsafe fn columnas(a: *mut f32, w: usize, h: usize, x: usize, par: usize, reversible: bool, t: &mut [f32]) {
    let l = (w - x).min(CARRILES);
    for y in 0..h {
        let o = (MARGEN + y) * CARRILES;
        let src = std::slice::from_raw_parts(a.add(y * w + x), l);
        t[o..o + l].copy_from_slice(src);
        t[o + l..o + CARRILES].fill(0.0);
    }
    sintesis::<CARRILES>(t, h, par, reversible);
    for y in 0..h {
        let o = (MARGEN + y) * CARRILES;
        let dst = std::slice::from_raw_parts_mut(a.add(y * w + x), l);
        dst.copy_from_slice(&t[o..o + l]);
    }
}

struct Puntero(*mut f32);
// SAFETY: se reparte por grupos de columnas que no se pisan (ver `nivel`).
unsafe impl Send for Puntero {}
unsafe impl Sync for Puntero {}

/// Un nivel de síntesis 2D: `a` (w×h, filas seguidas) ya tiene las cuatro bandas entrelazadas en su sitio;
/// (x0, y0) es la esquina en coordenadas de esa resolución (para la paridad).
pub fn nivel(a: &mut [f32], w: usize, h: usize, x0: u32, y0: u32, reversible: bool) {
    if w == 0 || h == 0 || a.len() < w * h {
        return;
    }
    let (px, py) = ((x0 & 1) as usize, (y0 & 1) as usize);
    #[cfg(feature = "paralelo")]
    if w * h >= 1 << 16 {
        use rayon::prelude::*;
        let filas_por_trozo = (4096 / w).max(8);
        a[..w * h].par_chunks_mut(w * filas_por_trozo).for_each(|c| filas(c, w, px, reversible));
        let p = Puntero(a.as_mut_ptr());
        let grupos: Vec<usize> = (0..w).step_by(CARRILES).collect();
        grupos.par_iter().for_each_init(
            || vec![0f32; (h + 2 * MARGEN) * CARRILES],
            |t, &x| {
                let p = &p;
                // SAFETY: cada grupo es un rango de columnas distinto de la misma matriz w × h.
                unsafe { columnas(p.0, w, h, x, py, reversible, t) }
            },
        );
        return;
    }
    filas(&mut a[..w * h], w, px, reversible);
    let mut t = vec![0f32; (h + 2 * MARGEN) * CARRILES];
    let p = a.as_mut_ptr();
    let mut x = 0;
    while x < w {
        // SAFETY: un solo hilo, columnas dentro de la matriz.
        unsafe { columnas(p, w, h, x, py, reversible, &mut t) };
        x += CARRILES;
    }
}
