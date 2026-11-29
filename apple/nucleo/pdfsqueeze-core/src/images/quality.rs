//! Perceptual quality metrics on 8-bit luma planes.

const R: usize = 3; // window radius → 7×7
const WIN: usize = 2 * R + 1;

/// Mean SSIM (Wang et al. 2004) with a 7×7 uniform window, evaluated every
/// second pixel. Both planes must be `w×h`.
pub fn ssim(a: &[u8], b: &[u8], w: usize, h: usize) -> f64 {
    if w < WIN || h < WIN {
        return if a == b {
            1.0
        } else {
            psnr_to_pseudo_ssim(psnr(a, b))
        };
    }
    let mut total = 0f64;
    let mut count = 0usize;
    ssim_windows(a, b, w, h, |_, _, s| {
        total += s;
        count += 1;
    });
    if count == 0 {
        1.0
    } else {
        (total / count as f64).clamp(0.0, 1.0)
    }
}

/// Column sums of the 7 rows under the window: a, b, a², b², ab.
struct Columns {
    a: Vec<u32>,
    b: Vec<u32>,
    aa: Vec<u32>,
    bb: Vec<u32>,
    ab: Vec<u32>,
}

impl Columns {
    fn add(&mut self, ra: &[u8], rb: &[u8]) {
        for x in 0..ra.len() {
            let (pa, pb) = (ra[x] as u32, rb[x] as u32);
            self.a[x] += pa;
            self.b[x] += pb;
            self.aa[x] += pa * pa;
            self.bb[x] += pb * pb;
            self.ab[x] += pa * pb;
        }
    }
    fn sub(&mut self, ra: &[u8], rb: &[u8]) {
        for x in 0..ra.len() {
            let (pa, pb) = (ra[x] as u32, rb[x] as u32);
            self.a[x] -= pa;
            self.b[x] -= pb;
            self.aa[x] -= pa * pa;
            self.bb[x] -= pb * pb;
            self.ab[x] -= pa * pb;
        }
    }
}

/// Every 7×7 window SSIM on the stride-2 grid (centres at 3, 5, 7, ...),
/// handed to `f(cx, cy, ssim)`.
///
/// Streaming: per-column sums over the 7 rows of the window are slid down
/// two rows at a time, then summed across with a prefix along the row.
/// Memory is O(w) instead of five (w+1)×(h+1) `f64` integral images (60 MB
/// at 1.5 MP, the reference size of the quality gate), and every sum is an
/// exact integer, so the values are those of the integral-image version.
fn ssim_windows(a: &[u8], b: &[u8], w: usize, h: usize, mut f: impl FnMut(usize, usize, f64)) {
    let c1 = (0.01f64 * 255.0).powi(2);
    let c2 = (0.03f64 * 255.0).powi(2);
    let win = (WIN * WIN) as f64;
    let row = |y: usize| y * w..(y + 1) * w;
    let mut cols = Columns {
        a: vec![0; w],
        b: vec![0; w],
        aa: vec![0; w],
        bb: vec![0; w],
        ab: vec![0; w],
    };
    for y in 0..WIN {
        cols.add(&a[row(y)], &b[row(y)]);
    }
    // Prefix sums along the row (u64: 7·255²·w overflows u32 past ~9 kpx).
    let mut pre = vec![[0u64; 5]; w + 1];
    let mut y = R;
    while y + R < h {
        for x in 0..w {
            let p = pre[x];
            pre[x + 1] = [
                p[0] + cols.a[x] as u64,
                p[1] + cols.b[x] as u64,
                p[2] + cols.aa[x] as u64,
                p[3] + cols.bb[x] as u64,
                p[4] + cols.ab[x] as u64,
            ];
        }
        let mut x = R;
        while x + R < w {
            let (p0, p1) = (pre[x - R], pre[x + R + 1]);
            let ma = (p1[0] - p0[0]) as f64 / win;
            let mb = (p1[1] - p0[1]) as f64 / win;
            let va = (p1[2] - p0[2]) as f64 / win - ma * ma;
            let vb = (p1[3] - p0[3]) as f64 / win - mb * mb;
            let cov = (p1[4] - p0[4]) as f64 / win - ma * mb;
            let s = ((2.0 * ma * mb + c1) * (2.0 * cov + c2))
                / ((ma * ma + mb * mb + c1) * (va + vb + c2));
            f(x, y, s);
            x += 2;
        }
        // Slide the 7-row window down by two rows.
        for k in 0..2 {
            let entering = y + R + 1 + k;
            if entering < h {
                let leaving = y - R + k;
                cols.sub(&a[row(leaving)], &b[row(leaving)]);
                cols.add(&a[row(entering)], &b[row(entering)]);
            }
        }
        y += 2;
    }
}

/// Mean SSIM plus a low percentile over `tile`×`tile` tiles, so a locally
/// destroyed region (a photo blurred inside a page of flat paper) cannot hide
/// behind a high global average. Returns (mean, p10_of_tiles).
///
/// One pass: each window counts for the global mean and, when it lies
/// entirely inside one tile, for that tile. Those are exactly the windows an
/// SSIM of the tile on its own evaluates (tiles start on even pixels, so the
/// stride-2 grids coincide), at half the cost and without copying tiles.
pub fn ssim_mean_and_p10(a: &[u8], b: &[u8], w: usize, h: usize, tile: usize) -> (f64, f64) {
    if w < WIN || h < WIN {
        let s = ssim(a, b, w, h);
        return (s, s);
    }
    let tile = tile.max(16);
    let (tx, ty) = (w.div_ceil(tile), h.div_ceil(tile));
    let mut sums = vec![(0f64, 0u32); tx * ty];
    let mut total = 0f64;
    let mut count = 0usize;
    ssim_windows(a, b, w, h, |x, y, s| {
        total += s;
        count += 1;
        let (i, j) = ((x - R) / tile, (y - R) / tile);
        if (x + R) / tile == i && (y + R) / tile == j {
            let t = &mut sums[j * tx + i];
            t.0 += s;
            t.1 += 1;
        }
    });
    let mean = if count == 0 {
        1.0
    } else {
        (total / count as f64).clamp(0.0, 1.0)
    };
    let mut tiles = Vec::new();
    for j in 0..ty {
        let (y0, th) = (j * tile, (h - j * tile).min(tile));
        for i in 0..tx {
            let (x0, tw) = (i * tile, (w - i * tile).min(tile));
            if tw < 8 || th < 8 {
                continue;
            }
            // Flat paper tiles are trivially identical; only tiles with
            // content in the original are informative.
            let (mut mn, mut mx) = (255u8, 0u8);
            for yy in y0..y0 + th {
                for &v in &a[yy * w + x0..yy * w + x0 + tw] {
                    mn = mn.min(v);
                    mx = mx.max(v);
                }
            }
            if mx - mn >= 24 {
                let (sum, n) = sums[j * tx + i];
                tiles.push(if n == 0 {
                    1.0
                } else {
                    (sum / n as f64).clamp(0.0, 1.0)
                });
            }
        }
    }
    if tiles.is_empty() {
        return (mean, mean);
    }
    tiles.sort_by(|p, q| p.partial_cmp(q).unwrap());
    let p10 = tiles[(tiles.len() as f64 * 0.10) as usize];
    (mean, p10)
}

pub fn psnr(a: &[u8], b: &[u8]) -> f64 {
    let n = a.len().min(b.len());
    if n == 0 {
        return 0.0;
    }
    let mse: f64 = a
        .iter()
        .zip(b)
        .map(|(&x, &y)| {
            let d = x as f64 - y as f64;
            d * d
        })
        .sum::<f64>()
        / n as f64;
    if mse <= 1e-9 {
        99.0
    } else {
        10.0 * (255.0f64 * 255.0 / mse).log10()
    }
}

fn psnr_to_pseudo_ssim(p: f64) -> f64 {
    ((p - 20.0) / 30.0).clamp(0.0, 1.0)
}

/// SSIM on planes that may be large: both are box-downscaled to ≤ ~1.5 MP
/// first so memory stays bounded and the cost is predictable.
pub fn ssim_capped(a: &[u8], b: &[u8], w: u32, h: u32) -> f64 {
    const CAP: u64 = 1_500_000;
    let n = w as u64 * h as u64;
    if n <= CAP {
        return ssim(a, b, w as usize, h as usize);
    }
    let f = ((n as f64 / CAP as f64).sqrt()).ceil() as u32;
    let (nw, nh) = ((w / f).max(8), (h / f).max(8));
    let a2 = super::resample::resize(a, w, h, 1, nw, nh, image::imageops::FilterType::Triangle);
    let b2 = super::resample::resize(b, w, h, 1, nw, nh, image::imageops::FilterType::Triangle);
    ssim(&a2, &b2, nw as usize, nh as usize)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identical_is_one() {
        let a: Vec<u8> = (0..64 * 64).map(|i| (i % 251) as u8).collect();
        assert!((ssim(&a, &a, 64, 64) - 1.0).abs() < 1e-9);
    }
    #[test]
    fn noise_lowers_ssim() {
        let a: Vec<u8> = (0..64 * 64).map(|i| ((i / 64) * 4) as u8).collect();
        let b: Vec<u8> = a
            .iter()
            .enumerate()
            .map(|(i, &v)| v.wrapping_add(((i * 7919) % 41) as u8))
            .collect();
        let s = ssim(&a, &b, 64, 64);
        assert!(s < 0.9, "{}", s);
    }

    /// The integral-image SSIM this module used before the streaming one:
    /// both must agree to rounding.
    #[allow(clippy::needless_range_loop)]
    fn ssim_integral(a: &[u8], b: &[u8], w: usize, h: usize) -> f64 {
        let n = (w + 1) * (h + 1);
        let mut t = vec![[0f64; 5]; n];
        for y in 0..h {
            let mut r = [0f64; 5];
            for x in 0..w {
                let (pa, pb) = (a[y * w + x] as f64, b[y * w + x] as f64);
                let v = [pa, pb, pa * pa, pb * pb, pa * pb];
                for k in 0..5 {
                    r[k] += v[k];
                    t[(y + 1) * (w + 1) + x + 1][k] = t[y * (w + 1) + x + 1][k] + r[k];
                }
            }
        }
        let sum = |k: usize, x0: usize, y0: usize, x1: usize, y1: usize| {
            t[y1 * (w + 1) + x1][k] - t[y0 * (w + 1) + x1][k] - t[y1 * (w + 1) + x0][k]
                + t[y0 * (w + 1) + x0][k]
        };
        let (c1, c2) = ((0.01f64 * 255.0).powi(2), (0.03f64 * 255.0).powi(2));
        let (mut total, mut count) = (0f64, 0usize);
        let mut y = R;
        while y + R < h {
            let mut x = R;
            while x + R < w {
                let (x0, y0, x1, y1) = (x - R, y - R, x + R + 1, y + R + 1);
                let ma = sum(0, x0, y0, x1, y1) / 49.0;
                let mb = sum(1, x0, y0, x1, y1) / 49.0;
                let va = sum(2, x0, y0, x1, y1) / 49.0 - ma * ma;
                let vb = sum(3, x0, y0, x1, y1) / 49.0 - mb * mb;
                let cov = sum(4, x0, y0, x1, y1) / 49.0 - ma * mb;
                total += ((2.0 * ma * mb + c1) * (2.0 * cov + c2))
                    / ((ma * ma + mb * mb + c1) * (va + vb + c2));
                count += 1;
                x += 2;
            }
            y += 2;
        }
        (total / count as f64).clamp(0.0, 1.0)
    }

    fn ruido(w: usize, h: usize, semilla: u32) -> (Vec<u8>, Vec<u8>) {
        let mut s = semilla | 1;
        let mut r = move || {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            s
        };
        let a: Vec<u8> = (0..w * h)
            .map(|i| (((i % w) * 3 + i / w) as u8) ^ (r() % 7) as u8)
            .collect();
        let b: Vec<u8> = a
            .iter()
            .map(|&v| v.wrapping_add((r() % 23) as u8))
            .collect();
        (a, b)
    }

    #[test]
    fn el_ssim_por_franjas_es_el_de_las_imagenes_integrales() {
        // Pares, impares y justo del tamano de la ventana (7).
        for (w, h) in [(64, 64), (7, 7), (8, 9), (131, 77), (300, 41)] {
            let (a, b) = ruido(w, h, (w * h) as u32);
            let r = ssim_integral(&a, &b, w, h);
            let s = ssim(&a, &b, w, h);
            assert!((r - s).abs() < 1e-9, "{w}x{h}: {r} vs {s}");
        }
    }

    #[test]
    fn las_teselas_de_una_pasada_son_las_de_cada_tesela_suelta() {
        let (w, h, tile) = (250, 190, 96);
        let (a, mut b) = ruido(w, h, 5);
        // Una zona destrozada: la media global apenas lo nota, el p10 si.
        for y in 100..190 {
            for x in 0..96 {
                b[y * w + x] = 128;
            }
        }
        let (mean, p10) = ssim_mean_and_p10(&a, &b, w, h, tile);
        assert!((mean - ssim(&a, &b, w, h)).abs() < 1e-12);
        let mut tiles = Vec::new();
        for y0 in (0..h).step_by(tile) {
            for x0 in (0..w).step_by(tile) {
                let (tw, th) = ((w - x0).min(tile), (h - y0).min(tile));
                let mut ta = Vec::new();
                let mut tb = Vec::new();
                for yy in y0..y0 + th {
                    ta.extend_from_slice(&a[yy * w + x0..yy * w + x0 + tw]);
                    tb.extend_from_slice(&b[yy * w + x0..yy * w + x0 + tw]);
                }
                tiles.push(ssim(&ta, &tb, tw, th));
            }
        }
        tiles.sort_by(|p, q| p.partial_cmp(q).unwrap());
        let esperado = tiles[(tiles.len() as f64 * 0.10) as usize];
        assert!((p10 - esperado).abs() < 1e-12, "{p10} vs {esperado}");
        assert!(
            p10 < mean - 0.1,
            "la zona rota tira del p10: {p10} vs {mean}"
        );
    }
}
