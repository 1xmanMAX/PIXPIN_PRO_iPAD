//! Mixed Raster Content: split a scanned page into a bilevel *mask* (where the
//! ink is), a low-resolution *foreground* (the ink colour) and a
//! low-resolution *background* (paper, photos). Text stays crisp at full
//! resolution while the expensive continuous-tone layers drop to ~⅓ / ¼ res.
//! Emitted as a Form XObject so the page content stream is untouched.

use crate::deflate::Effort;
use crate::images::encode::{self, Encoded};
use crate::images::quality;
use crate::images::race::Reference;
use crate::images::resample;
use crate::images::{ColorKind, RawImage};
use crate::options::Options;
use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

pub struct MrcLayers {
    pub mask: Encoded,
    pub fg: Encoded,
    pub bg: Encoded,
    pub ssim: f64,
    pub bg_scale: u32,
    pub fg_scale: u32,
    /// What a reader will show, as luma at the gate's reference scale
    /// (`ref_w`×`ref_h`): lets callers and tests inspect regions.
    pub recomposed_ref: Vec<u8>,
    pub ref_w: u32,
    pub ref_h: u32,
}

impl MrcLayers {
    pub fn total_len(&self) -> usize {
        self.mask.len() + self.fg.len() + self.bg.len() + 160
    }
}

// El indice `t` es tambien el umbral que se devuelve: el bucle por rango es lo claro.
#[allow(clippy::needless_range_loop)]
fn otsu(hist: &[u64; 256]) -> u8 {
    let total: u64 = hist.iter().sum();
    let sum_all: f64 = hist
        .iter()
        .enumerate()
        .map(|(i, &c)| i as f64 * c as f64)
        .sum();
    let (mut w_b, mut sum_b, mut best, mut thr) = (0u64, 0f64, 0f64, 128u8);
    for t in 0..256 {
        w_b += hist[t];
        if w_b == 0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0 {
            break;
        }
        sum_b += t as f64 * hist[t] as f64;
        let m_b = sum_b / w_b as f64;
        let m_f = (sum_all - sum_b) / w_f as f64;
        let between = w_b as f64 * w_f as f64 * (m_b - m_f).powi(2);
        if between > best {
            best = between;
            thr = t as u8;
        }
    }
    thr
}

struct Integral {
    w: usize,
    t: Vec<u32>,
}
impl Integral {
    fn new(src: impl Fn(usize, usize) -> u32, w: usize, h: usize) -> Self {
        let mut t = vec![0u32; (w + 1) * (h + 1)];
        for y in 0..h {
            let mut row = 0u32;
            for x in 0..w {
                row += src(x, y);
                t[(y + 1) * (w + 1) + x + 1] = t[y * (w + 1) + x + 1] + row;
            }
        }
        Integral { w, t }
    }
    fn sum(&self, x0: usize, y0: usize, x1: usize, y1: usize) -> u32 {
        let w = self.w + 1;
        self.t[y1 * w + x1] - self.t[y0 * w + x1] - self.t[y1 * w + x0] + self.t[y0 * w + x0]
    }
}

/// Ink mask: 1 = ink. Adaptive: darker than both the global Otsu threshold
/// and the local mean minus a margin (kills paper texture and shading).
pub fn segment(luma: &[u8], w: usize, h: usize) -> Vec<u8> {
    let _fase = crate::fases::medir(crate::fases::Fase::Segmentar);
    let mut hist = [0u64; 256];
    luma.iter().for_each(|&v| hist[v as usize] += 1);
    let t = otsu(&hist) as i32;
    let integ = Integral::new(|x, y| luma[y * w + x] as u32, w, h);
    const R: usize = 12;
    let mut mask = vec![0u8; w * h];
    // `v < mean - 18` with `mean = sum / n` (integer division) is
    // `(v + 19) * n <= sum`: no division per pixel, and the window sum is
    // only read for pixels dark enough to pass the global threshold (paper,
    // most of a page, never does). Same mask as before. Cambio propio.
    for y in 0..h {
        let (y0, y1) = (y.saturating_sub(R), (y + R + 1).min(h));
        let row = &luma[y * w..(y + 1) * w];
        for (x, &v) in row.iter().enumerate() {
            let v = v as i32;
            if v >= t + 8 {
                continue;
            }
            let (x0, x1) = (x.saturating_sub(R), (x + R + 1).min(w));
            let n = ((x1 - x0) * (y1 - y0)) as i64;
            let sum = integ.sum(x0, y0, x1, y1) as i64;
            if (v as i64 + 19) * n <= sum {
                mask[y * w + x] = 1;
            }
        }
    }
    // Remove isolated specks (single pixels with no ink neighbours).
    let mut clean = mask.clone();
    for y in 1..h.saturating_sub(1) {
        for x in 1..w.saturating_sub(1) {
            if mask[y * w + x] == 1 {
                let n = mask[(y - 1) * w + x]
                    + mask[(y + 1) * w + x]
                    + mask[y * w + x - 1]
                    + mask[y * w + x + 1];
                if n == 0 {
                    clean[y * w + x] = 0;
                }
            }
        }
    }
    clean
}

/// Block boundaries when `n` pixels are averaged down to `m` blocks: block
/// `i` covers `[edge[i], edge[i + 1])`, every pixel in exactly one block.
fn block_of(n: usize, m: usize) -> Vec<u32> {
    (0..n).map(|x| ((x * m) / n).min(m - 1) as u32).collect()
}

/// `m + 1` edges: block `j` of [`block_of`] is `[edge[j], edge[j + 1])`.
fn block_edges(n: usize, m: usize) -> Vec<usize> {
    let mut e = vec![n; m + 1];
    for (x, b) in block_of(n, m).into_iter().enumerate().rev() {
        e[b as usize] = x;
    }
    // Blocks with no pixel (m > n) start where the next one does.
    for j in (0..m).rev() {
        e[j] = e[j].min(e[j + 1]);
    }
    e
}

/// Per block of the `nw×nh` grid: the per-channel sum and the count of the
/// pixels whose mask value is `ink`. Per row and block span, the sums are kept
/// in registers and taken without a branch (`k` is 0 or 1): integer sums, so
/// exactly what the old per-pixel loop gave. Cambio propio.
fn block_sums(img: &RawImage, mask: &[u8], ink: u8, nw: usize, nh: usize) -> (Vec<u32>, Vec<u32>) {
    let (w, h) = (img.width as usize, img.height as usize);
    let ch = img.channels as usize;
    let by = block_of(h, nh);
    // `block_of` is monotone: block column j covers x in [xs[j], xs[j+1]).
    let xs = block_edges(w, nw);
    let mut acc = vec![0u32; nw * nh * ch];
    let mut cnt = vec![0u32; nw * nh];
    for y in 0..h {
        let row = by[y] as usize * nw;
        let px = &img.data[y * w * ch..(y + 1) * w * ch];
        let m = &mask[y * w..(y + 1) * w];
        for j in 0..nw {
            let (x0, x1) = (xs[j], xs[j + 1]);
            if x0 == x1 {
                continue;
            }
            let b = row + j;
            let mm = &m[x0..x1];
            let pp = &px[x0 * ch..x1 * ch];
            let mut n = 0u32;
            match ch {
                1 => {
                    let mut s = 0u32;
                    for (&mv, &p) in mm.iter().zip(pp) {
                        let k = (mv == ink) as u32;
                        n += k;
                        s += p as u32 * k;
                    }
                    acc[b] += s;
                }
                3 => {
                    let (mut s0, mut s1, mut s2) = (0u32, 0u32, 0u32);
                    for (&mv, p) in mm.iter().zip(pp.chunks_exact(3)) {
                        let k = (mv == ink) as u32;
                        n += k;
                        s0 += p[0] as u32 * k;
                        s1 += p[1] as u32 * k;
                        s2 += p[2] as u32 * k;
                    }
                    acc[b * 3] += s0;
                    acc[b * 3 + 1] += s1;
                    acc[b * 3 + 2] += s2;
                }
                _ => {
                    for (&mv, p) in mm.iter().zip(pp.chunks_exact(ch)) {
                        let k = (mv == ink) as u32;
                        n += k;
                        for c in 0..ch {
                            acc[b * ch + c] += p[c] as u32 * k;
                        }
                    }
                }
            }
            cnt[b] += n;
        }
    }
    (acc, cnt)
}

/// Average, per block of an `nw×nh` grid, of the pixels whose mask value is
/// `ink` (ink colour for the foreground, paper for the background). Blocks
/// with no such pixel are filled from their neighbours (left/up, then
/// right/down) so JPEG has no edges to ring against; `empty` is the value
/// when the whole plane has none.
///
/// This *is* the downscale: one O(pixels) pass per layer scale, instead of
/// painting over the ink at full resolution (four 300-dpi integral images,
/// ~140 MB) and then resampling the painted page for every candidate.
// Los canales indexan a la vez varios arreglos planos (acc, data), y el
// `if cnt > 0` guarda tambien `filled`: los bucles por indice se leen mejor.
#[allow(clippy::needless_range_loop, clippy::manual_checked_ops)]
fn masked_box(
    img: &RawImage,
    mask: &[u8],
    ink: u8,
    nw: u32,
    nh: u32,
    empty: u8,
    reach: usize,
) -> RawImage {
    let _fase = crate::fases::medir(crate::fases::Fase::Capas);
    let (w, h) = (img.width as usize, img.height as usize);
    let (nw, nh) = (nw as usize, nh as usize);
    let ch = img.channels as usize;
    let xs = block_edges(w, nw);
    let (acc, cnt) = block_sums(img, mask, ink, nw, nh);
    let mut data = vec![0u8; nw * nh * ch];
    let mut filled = vec![false; nw * nh];
    if reach == 0 {
        // Plain mean of the block's own pixels of that kind.
        for b in 0..nw * nh {
            if cnt[b] > 0 {
                for c in 0..ch {
                    data[b * ch + c] = (acc[b * ch + c] / cnt[b]) as u8;
                }
                filled[b] = true;
            }
        }
    } else {
        // Each pixel of the other kind counts as the local mean of this kind
        // around it (`reach` blocks each way): the page with the ink painted
        // over by the paper colour, box-downscaled, which is what the
        // full-resolution fill did. Averaging only the block's own paper
        // pixels instead leaves per-block noise that JPEG pays for and the
        // gate rejects on photo pages.
        // Pixels per block: its width times its height, no pass needed.
        let ys = block_edges(h, nh);
        let mut tot = vec![0u32; nw * nh];
        for y in 0..nh {
            for x in 0..nw {
                tot[y * nw + x] = ((xs[x + 1] - xs[x]) * (ys[y + 1] - ys[y])) as u32;
            }
        }
        // Block-level integral images of the counts and the sums.
        let iw = nw + 1;
        let mut icnt = vec![0u64; iw * (nh + 1)];
        let mut iacc = vec![0u64; iw * (nh + 1) * ch];
        for y in 0..nh {
            let mut rc = 0u64;
            let mut ra = vec![0u64; ch];
            for x in 0..nw {
                let b = y * nw + x;
                rc += cnt[b] as u64;
                let i = (y + 1) * iw + x + 1;
                icnt[i] = icnt[i - iw] + rc;
                for c in 0..ch {
                    ra[c] += acc[b * ch + c] as u64;
                    iacc[i * ch + c] = iacc[(i - iw) * ch + c] + ra[c];
                }
            }
        }
        let rect = |t: &[u64], k: usize, c: usize, x0: usize, y0: usize, x1: usize, y1: usize| {
            t[(y1 * iw + x1) * k + c] + t[(y0 * iw + x0) * k + c]
                - t[(y0 * iw + x1) * k + c]
                - t[(y1 * iw + x0) * k + c]
        };
        for y in 0..nh {
            let (y0, y1) = (y.saturating_sub(reach), (y + reach + 1).min(nh));
            for x in 0..nw {
                let (x0, x1) = (x.saturating_sub(reach), (x + reach + 1).min(nw));
                let b = y * nw + x;
                let n = rect(&icnt, 1, 0, x0, y0, x1, y1);
                if n == 0 {
                    continue;
                }
                let other = (tot[b] - cnt[b]) as u64;
                for c in 0..ch {
                    let local = rect(&iacc, ch, c, x0, y0, x1, y1) as f64 / n as f64;
                    let v = (acc[b * ch + c] as f64 + other as f64 * local) / tot[b].max(1) as f64;
                    data[b * ch + c] = v.round().clamp(0.0, 255.0) as u8;
                }
                filled[b] = true;
            }
        }
    }
    for i in 0..filled.len() {
        if !filled[i] {
            let src = if i % nw > 0 && filled[i - 1] {
                Some(i - 1)
            } else if i >= nw && filled[i - nw] {
                Some(i - nw)
            } else {
                None
            };
            if let Some(s) = src {
                for c in 0..ch {
                    data[i * ch + c] = data[s * ch + c];
                }
                filled[i] = true;
            }
        }
    }
    for i in (0..filled.len()).rev() {
        if !filled[i] {
            let src = if i % nw < nw - 1 && filled[i + 1] {
                Some(i + 1)
            } else if i + nw < filled.len() && filled[i + nw] {
                Some(i + nw)
            } else {
                None
            };
            for c in 0..ch {
                data[i * ch + c] = src.map_or(empty, |s| data[s * ch + c]);
            }
            filled[i] = true;
        }
    }
    RawImage {
        width: nw as u32,
        height: nh as u32,
        channels: img.channels,
        data,
        cs: img.cs,
        is_mask: false,
        orig_bpc: 8,
        lossy_decode: false,
    }
}

/// The mask layer: exact bilevel, JBIG2 vs G4 vs Flate raced in parallel.
fn encode_mask(mask_gray: &[u8], w: u32, h: u32, effort: Effort) -> Encoded {
    let ((flate, g4), jb) = rayon::join(
        || {
            rayon::join(
                || encode::bilevel_flate(mask_gray, w, h, Effort::probe(), false),
                || encode::ccitt_g4(mask_gray, w, h, false),
            )
        },
        || encode::jbig2(mask_gray, w, h, false),
    );
    let mut best = flate;
    for c in [g4, jb].into_iter().flatten() {
        if c.len() < best.len() {
            best = c;
        }
    }
    encode::squeeze(&mut best, effort);
    best.raw = None;
    best
}

pub fn build(img: &RawImage, opts: &Options, effort: Effort) -> Option<MrcLayers> {
    if !eligible(img) {
        return None;
    }
    let luma = img.luma();
    let reference = Reference::new(&luma, img.width, img.height);
    build_with(img, opts, effort, &luma, &reference, &|| true)
}

/// Whether [`build`] can do anything with `img` at all.
pub fn eligible(img: &RawImage) -> bool {
    !(img.channels == 4 || img.is_mask || img.width < 400 || img.height < 400)
}

/// [`build`] with the luma of `img` and its SSIM reference (the plane the
/// JPEG race gates against: the same one, built once). Cambio propio.
pub fn build_with(
    img: &RawImage,
    opts: &Options,
    effort: Effort,
    luma: &[u8],
    reference: &Reference,
    keep_going: &(dyn Fn() -> bool + Sync),
) -> Option<MrcLayers> {
    let _fase = crate::fases::medir(crate::fases::Fase::Mrc);
    let t0 = std::time::Instant::now();
    if !eligible(img) {
        return None;
    }
    let (w, h) = (img.width as usize, img.height as usize);
    let mask = segment(luma, w, h);
    let t_seg = t0.elapsed().as_millis();
    let ink: usize = mask.iter().map(|&m| m as usize).sum();
    let ink_frac = ink as f32 / (w * h) as f32;
    if !(0.003..=0.40).contains(&ink_frac) {
        log::debug!("mrc: ink fraction {ink_frac:.4} out of range");
        return None;
    }
    let mask_gray: Vec<u8> = mask.iter().map(|&m| if m == 1 { 255 } else { 0 }).collect();
    // The mask encoders (a third of a second at 300 dpi) run on another core
    // while the layers are searched.
    let (mask_enc, layers) = rayon::join(
        || encode_mask(&mask_gray, img.width, img.height, effort),
        || search_layers(img, opts, reference, &mask, &mask_gray, keep_going),
    );
    let (bg_scale, bg_enc, fg_scale, fg_enc, ssim, recomposed_ref, rw, rh) = layers?;
    log::debug!(
        "mrc done in {} ms (segment {t_seg}): bg/{bg_scale} fg/{fg_scale} mask {} bg {} fg {} ssim {ssim:.4}",
        t0.elapsed().as_millis(),
        mask_enc.len(),
        bg_enc.len(),
        fg_enc.len()
    );
    Some(MrcLayers {
        mask: mask_enc,
        fg: fg_enc,
        bg: bg_enc,
        ssim,
        bg_scale,
        fg_scale,
        recomposed_ref,
        ref_w: rw,
        ref_h: rh,
    })
}

/// (bg scale, bg, fg scale, fg, ssim, recomposed reference, ref w, ref h)
type Layers = (u32, Encoded, u32, Encoded, f64, Vec<u8>, u32, u32);

/// Background and foreground raced under the recomposition gate by
/// coordinate descent: background first (it dominates the bytes), then
/// foreground given the chosen background.
fn search_layers(
    img: &RawImage,
    opts: &Options,
    reference: &Reference,
    mask: &[u8],
    mask_gray: &[u8],
    keep_going: &(dyn Fn() -> bool + Sync),
) -> Option<Layers> {
    let cs = encode::cs_object(img.cs);
    let target = (opts.min_ssim - opts.mrc_ssim_slack).max(0.5);
    // Reference plane for the gate: images::race::Reference, shared with the
    // JPEG race; the mask is brought to the same size the same way.
    let (rw, rh) = (reference.w, reference.h);
    let ref_luma = &reference.luma;
    let mask_ref = if (rw, rh) == (img.width, img.height) {
        mask_gray.to_vec()
    } else {
        resample::resize(
            mask_gray,
            img.width,
            img.height,
            1,
            rw,
            rh,
            image::imageops::FilterType::Triangle,
        )
    };

    let encode_layer = |small: &RawImage, q: u8| -> Option<(Encoded, Vec<u8>)> {
        let mut e = encode::jpeg(small, q, true, cs.clone())?;
        let d = e.decoded.take()?;
        let l = resample::upscale(&d.luma(), d.width, d.height, 1, rw, rh);
        Some((e, l))
    };
    let bg_small = |scale: u32| {
        let (bw, bh) = ((img.width / scale).max(16), (img.height / scale).max(16));
        // About the 21-pixel window the full-resolution fill used.
        masked_box(img, mask, 0, bw, bh, 255, (10 / scale as usize).max(1))
    };
    // Ink colour per 4×4 block at full detail; coarser scales from it.
    let fg_base_scale = 4u32;
    let fg_base = masked_box(
        img,
        mask,
        1,
        (img.width / fg_base_scale).max(8),
        (img.height / fg_base_scale).max(8),
        0,
        0,
    );
    let fg_small = |scale: u32| -> RawImage {
        if scale == fg_base_scale {
            return fg_base.clone();
        }
        let (sw, sh) = ((img.width / scale).max(8), (img.height / scale).max(8));
        RawImage {
            width: sw,
            height: sh,
            data: resample::resize(
                &fg_base.data,
                fg_base.width,
                fg_base.height,
                img.channels,
                sw,
                sh,
                image::imageops::FilterType::Triangle,
            ),
            ..fg_base.clone()
        }
    };
    // Gate: global mean SSIM ≥ target AND the 10th percentile of content
    // tiles ≥ target − 0.08 (the degradation a page-level JPEG would show),
    // so a blurred photo cannot hide behind flat paper.
    let recompose = |bg_l: &[u8], fg_l: &[u8]| -> Vec<u8> {
        let mut rec = vec![0u8; (rw * rh) as usize];
        for i in 0..rec.len() {
            let a = mask_ref[i] as u32;
            rec[i] = ((fg_l[i] as u32 * a + bg_l[i] as u32 * (255 - a)) / 255) as u8;
        }
        rec
    };
    let gate = |bg_l: &[u8], fg_l: &[u8]| -> f64 {
        let rec = recompose(bg_l, fg_l);
        let (mean, p10) = quality::ssim_mean_and_p10(ref_luma, &rec, rw as usize, rh as usize, 96);
        if p10 < target - 0.08 {
            // Report the local failure as the score so callers reject it.
            p10.min(mean)
        } else {
            mean
        }
    };

    // Pass 1: background, with a safe foreground (scale 4, q 45). Scales go
    // coarse to fine and, within a scale, qualities low to high, so sizes
    // only grow: a candidate already larger than the best that passed is
    // not gated, and a scale whose cheapest JPEG is already larger ends the
    // search (finer scales are larger still).
    let (fg0, fg0_l) = encode_layer(&fg_base, 45)?;
    let mut best_bg: Option<(u32, Encoded, Vec<u8>)> = None;
    let mut gates = 0u32;
    'bg: for scale in [8u32, 6, 4, 3, 2]
        .into_iter()
        .filter(|&s| s <= opts.mrc_max_bg_scale.max(2))
    {
        if !keep_going() {
            return None;
        }
        let small = bg_small(scale);
        for (k, q) in [30u8, 45, 60].into_iter().enumerate() {
            let Some((e, l)) = encode_layer(&small, q) else {
                continue;
            };
            if best_bg.as_ref().is_some_and(|b| e.len() >= b.1.len()) {
                if k == 0 {
                    break 'bg;
                }
                continue 'bg;
            }
            let s = gate(&l, &fg0_l);
            gates += 1;
            log::debug!("mrc bg scale {scale} q{q}: {}B ssim {s:.4}", e.len());
            if s >= target {
                best_bg = Some((scale, e, l));
                continue 'bg;
            }
        }
    }
    let (bg_scale, bg_enc, bg_l) = best_bg?;
    // Pass 2: foreground given that background, same pruning.
    let mut best_fg: Option<(u32, Encoded, Vec<u8>, f64)> = None;
    let mut fg0 = Some((fg0, fg0_l));
    for (scale, q) in [(8u32, 30u8), (8, 45), (4, 30), (4, 45), (4, 60)]
        .into_iter()
        .filter(|&(s, _)| s <= opts.mrc_max_fg_scale.max(4))
    {
        if !keep_going() {
            return None;
        }
        let cand = if (scale, q) == (fg_base_scale, 45) {
            fg0.clone()
        } else {
            encode_layer(&fg_small(scale), q)
        };
        let Some((e, l)) = cand else { continue };
        if best_fg.as_ref().is_some_and(|b| e.len() >= b.1.len()) {
            continue;
        }
        let s = gate(&bg_l, &l);
        gates += 1;
        log::debug!("mrc fg scale {scale} q{q}: {}B ssim {s:.4}", e.len());
        if s >= target {
            best_fg = Some((scale, e, l, s));
        }
    }
    let (fg_scale, fg_enc, fg_l, ssim) = match best_fg {
        Some(b) => b,
        None => {
            let (e, l) = fg0.take()?;
            let s = gate(&bg_l, &l);
            (fg_base_scale, e, l, s)
        }
    };
    log::debug!("mrc layers: {gates} gates");
    if ssim < target {
        return None;
    }
    let recomposed_ref = recompose(&bg_l, &fg_l);
    Some((
        bg_scale,
        bg_enc,
        fg_scale,
        fg_enc,
        ssim,
        recomposed_ref,
        rw,
        rh,
    ))
}

fn image_stream(e: &Encoded, cs: Object, extra: impl FnOnce(&mut Dictionary)) -> Stream {
    let mut d = Dictionary::new();
    d.set("Type", Object::Name(b"XObject".to_vec()));
    d.set("Subtype", Object::Name(b"Image".to_vec()));
    d.set("Width", e.width as i64);
    d.set("Height", e.height as i64);
    d.set("ColorSpace", cs);
    d.set("BitsPerComponent", e.bpc as i64);
    if let Some(f) = e.filter {
        d.set("Filter", Object::Name(f.as_bytes().to_vec()));
    }
    if let Some(p) = &e.decode_parms {
        d.set("DecodeParms", Object::Dictionary(p.clone()));
    }
    extra(&mut d);
    Stream::new(d, e.data.clone())
}

/// Replace image object `id` with a Form XObject that paints bg then fg∘mask.
pub fn apply(doc: &mut Document, id: ObjectId, layers: &MrcLayers, kind: ColorKind) {
    let cs = encode::cs_object(kind);
    let mask_id = doc.add_object(Object::Stream(image_stream(
        &layers.mask,
        Object::Name(b"DeviceGray".to_vec()),
        |_| {},
    )));
    let fg_id = doc.add_object(Object::Stream(image_stream(&layers.fg, cs.clone(), |d| {
        d.set("SMask", Object::Reference(mask_id))
    })));
    let bg_id = doc.add_object(Object::Stream(image_stream(&layers.bg, cs, |d| {
        d.set("Interpolate", true)
    })));
    let mut xobjs = Dictionary::new();
    xobjs.set("Bg", Object::Reference(bg_id));
    xobjs.set("Fg", Object::Reference(fg_id));
    let mut res = Dictionary::new();
    res.set("XObject", Object::Dictionary(xobjs));
    let mut d = Dictionary::new();
    d.set("Type", Object::Name(b"XObject".to_vec()));
    d.set("Subtype", Object::Name(b"Form".to_vec()));
    d.set(
        "BBox",
        Object::Array(vec![0.into(), 0.into(), 1.into(), 1.into()]),
    );
    d.set("Resources", Object::Dictionary(res));
    let form = Stream::new(d, b"/Bg Do /Fg Do".to_vec());
    doc.objects.insert(id, Object::Stream(form));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `segment` as it was before the division-free version.
    fn segment_antes(luma: &[u8], w: usize, h: usize) -> Vec<u8> {
        let mut hist = [0u64; 256];
        luma.iter().for_each(|&v| hist[v as usize] += 1);
        let t = otsu(&hist) as i32;
        let integ = Integral::new(|x, y| luma[y * w + x] as u32, w, h);
        const R: usize = 12;
        let mut mask = vec![0u8; w * h];
        for y in 0..h {
            let (y0, y1) = (y.saturating_sub(R), (y + R + 1).min(h));
            for x in 0..w {
                let (x0, x1) = (x.saturating_sub(R), (x + R + 1).min(w));
                let n = ((x1 - x0) * (y1 - y0)) as i32;
                let mean = integ.sum(x0, y0, x1, y1) as i32 / n.max(1);
                let v = luma[y * w + x] as i32;
                if v < t + 8 && v < mean - 18 {
                    mask[y * w + x] = 1;
                }
            }
        }
        let mut clean = mask.clone();
        for y in 1..h.saturating_sub(1) {
            for x in 1..w.saturating_sub(1) {
                if mask[y * w + x] == 1 {
                    let n = mask[(y - 1) * w + x]
                        + mask[(y + 1) * w + x]
                        + mask[y * w + x - 1]
                        + mask[y * w + x + 1];
                    if n == 0 {
                        clean[y * w + x] = 0;
                    }
                }
            }
        }
        clean
    }

    /// The per-pixel accumulation `masked_box` had: (acc, cnt, tot).
    fn sumas_antes(
        img: &RawImage,
        mask: &[u8],
        ink: u8,
        nw: usize,
        nh: usize,
    ) -> (Vec<u32>, Vec<u32>, Vec<u32>) {
        let (w, h, ch) = (
            img.width as usize,
            img.height as usize,
            img.channels as usize,
        );
        let (bx, by) = (block_of(w, nw), block_of(h, nh));
        let mut acc = vec![0u32; nw * nh * ch];
        let mut cnt = vec![0u32; nw * nh];
        let mut tot = vec![0u32; nw * nh];
        for y in 0..h {
            for x in 0..w {
                let b = by[y] as usize * nw + bx[x] as usize;
                tot[b] += 1;
                if mask[y * w + x] == ink {
                    cnt[b] += 1;
                    for c in 0..ch {
                        acc[b * ch + c] += img.data[(y * w + x) * ch + c] as u32;
                    }
                }
            }
        }
        (acc, cnt, tot)
    }

    #[test]
    fn la_mascara_es_la_de_antes() {
        for (w, h, s) in [(620u32, 410u32, 3u64), (900, 1210, 8), (401, 403, 21)] {
            let img = crate::testgen::scanned_text_seeded(w, h, s);
            let luma = img.luma();
            let (w, h) = (w as usize, h as usize);
            assert_eq!(segment(&luma, w, h), segment_antes(&luma, w, h), "{w}x{h}");
        }
    }

    #[test]
    #[allow(clippy::needless_range_loop)]
    fn los_bordes_de_bloque_son_los_de_block_of() {
        for (n, m) in [(10, 3), (2480, 310), (7, 7), (5, 9), (1000, 1), (3508, 877)] {
            let e = block_edges(n, m);
            let b = block_of(n, m);
            assert_eq!(e.len(), m + 1);
            assert_eq!((e[0], e[m]), (0, n));
            for j in 0..m {
                for x in e[j]..e[j + 1] {
                    assert_eq!(b[x] as usize, j, "n={n} m={m} x={x}");
                }
            }
        }
    }

    #[test]
    fn las_sumas_por_bloque_son_las_de_antes() {
        let color = crate::testgen::scanned_text_with_photo(700, 900);
        let gris = crate::images::encode::to_gray(&color);
        let cmyk = RawImage {
            channels: 4,
            data: color
                .data
                .chunks_exact(3)
                .flat_map(|p| [p[0], p[1], p[2], p[0] / 2])
                .collect(),
            ..color.clone()
        };
        let mask = segment(&color.luma(), 700, 900);
        for img in [&color, &gris, &cmyk] {
            for (nw, nh, ink) in [
                (175, 225, 1u8),
                (87, 112, 0),
                (233, 300, 0),
                (700, 900, 1),
                (1000, 1000, 0),
            ] {
                let (acc, cnt, tot) = sumas_antes(img, &mask, ink, nw, nh);
                assert_eq!(
                    block_sums(img, &mask, ink, nw, nh),
                    (acc, cnt),
                    "{} canales {nw}x{nh}",
                    img.channels
                );
                let (xs, ys) = (block_edges(700, nw), block_edges(900, nh));
                for y in 0..nh {
                    for x in 0..nw {
                        assert_eq!(
                            tot[y * nw + x] as usize,
                            (xs[x + 1] - xs[x]) * (ys[y + 1] - ys[y])
                        );
                    }
                }
            }
        }
    }
}
