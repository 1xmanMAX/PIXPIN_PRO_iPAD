//! La transformada inversa (especificación §8): síntesis separable con el filtro de 3 tomas, primero en X fila a
//! fila y luego en Y, sobre una ventana. Los índices que se salen de la ventana de entrada se replican: en el borde
//! de la imagen es la réplica del formato (§8.2); dentro de la imagen solo afecta a salidas que no se piden, porque
//! la ventana de entrada se calcula con las dependencias de §8.4.

/// Una ventana de entrada de un nivel: desde `x0, y0`, de `ancho × alto` muestras, en orden de filas.
pub(crate) struct Ventana<'a> {
    pub datos: &'a [f32],
    pub x0: i64,
    pub y0: i64,
    pub ancho: usize,
    pub alto: usize,
}

/// La ventana de entrada que hace falta para las salidas `[o0, o0 + n)` de un nivel con `entradas` muestras
/// (especificación §8.4): devuelve el primer índice y cuántos.
pub(crate) fn dependencias(o0: i64, n: i64, entradas: i64) -> (i64, i64) {
    let a = (o0 - 1).div_euclid(2).max(0);
    let b = ((o0 + n - 2).div_euclid(2) + 1).min(entradas - 1);
    (a, b - a + 1)
}

/// Para cada salida `x` de `[o0, o0 + n)`: los tres índices (relativos a la ventana de entrada que empieza en `e0`
/// y mide `m`) que usa y si es par. Par: `L[i]`, `H[i-1]`, `H[i]`; impar: `L[i]`, `L[i+1]`, `H[i]`.
fn indices(o0: i64, n: usize, e0: i64, m: usize) -> Vec<(usize, usize, usize, bool)> {
    let c = |i: i64| (i - e0).clamp(0, m as i64 - 1) as usize;
    (0..n as i64)
        .map(|d| {
            let x = o0 + d;
            let i = x.div_euclid(2);
            if x % 2 == 0 {
                (c(i), c(i - 1), c(i), true)
            } else {
                (c(i), c(i + 1), c(i), false)
            }
        })
        .collect()
}

/// Síntesis 1D de una fila: `l` y `h` son la fila de entrada; `ix` los índices de [`indices`].
#[inline]
fn fila(l: &[f32], h: &[f32], ix: &[(usize, usize, usize, bool)], salida: &mut [f32]) {
    for (o, &(a, b, c, par)) in salida.iter_mut().zip(ix) {
        *o = if par {
            l[a] - (h[b] + h[c]) * 0.5
        } else {
            (l[a] + l[b]) * 0.5 + h[c]
        };
    }
}

/// Reconstruye la ventana de salida `[ox0, ox0+ow) × [oy0, oy0+oh)` de un nivel a partir de sus cuatro subbandas
/// (todas sobre la misma ventana de entrada).
#[allow(clippy::too_many_arguments)]
pub(crate) fn sintetizar(
    ll: &Ventana,
    lh: &[f32],
    hl: &[f32],
    hh: &[f32],
    ox0: i64,
    oy0: i64,
    ow: usize,
    oh: usize,
) -> Vec<f32> {
    let (iw, ih) = (ll.ancho, ll.alto);
    let ix = indices(ox0, ow, ll.x0, iw);
    // 1. En X: Lfila = síntesis(LL, HL), Hfila = síntesis(LH, HH), para cada fila de entrada.
    let mut lf = vec![0f32; ow * ih];
    let mut hf = vec![0f32; ow * ih];
    for j in 0..ih {
        let r = j * iw..(j + 1) * iw;
        fila(
            &ll.datos[r.clone()],
            &hl[r.clone()],
            &ix,
            &mut lf[j * ow..(j + 1) * ow],
        );
        fila(&lh[r.clone()], &hh[r], &ix, &mut hf[j * ow..(j + 1) * ow]);
    }
    // 2. En Y: O = síntesis(Lfila, Hfila), fila de salida a fila de salida.
    let iy = indices(oy0, oh, ll.y0, ih);
    let mut o = vec![0f32; ow * oh];
    for (y, &(a, b, c, par)) in iy.iter().enumerate() {
        let s = &mut o[y * ow..(y + 1) * ow];
        let la = &lf[a * ow..(a + 1) * ow];
        let hc = &hf[c * ow..(c + 1) * ow];
        if par {
            let hb = &hf[b * ow..(b + 1) * ow];
            for x in 0..ow {
                s[x] = la[x] - (hb[x] + hc[x]) * 0.5;
            }
        } else {
            let lb = &lf[b * ow..(b + 1) * ow];
            for x in 0..ow {
                s[x] = (la[x] + lb[x]) * 0.5 + hc[x];
            }
        }
    }
    o
}

/// La síntesis 1D de la especificación sobre secuencias enteras (`2n` salidas), para las pruebas.
pub fn sintesis_1d(l: &[f32], h: &[f32]) -> Vec<f32> {
    let n = l.len();
    let ix = indices(0, 2 * n, 0, n);
    let mut o = vec![0f32; 2 * n];
    fila(l, h, &ix, &mut o);
    o
}
