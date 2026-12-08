//! Codec racing: encode an image every plausible way, measure, keep the
//! smallest candidate that satisfies the quality constraint.
//!
//! Cost model (what made the race slow and what it does about it):
//! * every Flate candidate is compared at a quick zlib level and only the
//!   winner is re-encoded at the final level ([`encode::squeeze`]);
//! * exact Flate of a continuous-tone image is tried *after* the JPEG search
//!   and only when a 1/8 sample says it could win (on a photo it never does,
//!   and it was two full-size deflates of up to 36 MB);
//! * the JPEG quality search interpolates on the SSIM curve instead of
//!   bisecting, and never searches above the quality of a JPEG source at
//!   its own resolution (re-encoding finer than the source only adds bytes).

use super::classify::{self, Kind, Stats};
use super::encode::{self, Encoded};
use super::quality;
use super::resample;
use super::RawImage;
use crate::deflate::Effort;
use crate::options::Options;
use lopdf::Object;
use std::borrow::Cow;

#[derive(Clone)]
pub struct RaceContext<'a> {
    pub opts: &'a Options,
    pub effort: Effort,
    /// Effective DPI at the largest placement, when known.
    pub effective_dpi: Option<f32>,
    /// The image's current /ColorSpace object (kept for exact candidates).
    pub orig_cs: Option<Object>,
    /// Colour-key masking (`/Mask [..]`) depends on exact sample values.
    pub color_key_mask: bool,
    /// The image is an SMask (soft mask): always gray, never palette/bilevel.
    pub is_smask: bool,
    /// The source is already in a lossy codec (DCT/JPX): exact Flate
    /// re-encodes of continuous-tone content cannot win and are skipped.
    pub source_lossy: bool,
    /// A candidate already in hand (e.g. MRC layers) sets the size a lossy
    /// JPEG must beat; the search aborts as soon as that is impossible.
    pub size_budget: Option<usize>,
    /// Estimated quality (1..=100) of a JPEG source, from its tables.
    pub source_quality: Option<u8>,
    /// There are more worker threads than images in flight: the two ends of
    /// the JPEG search are encoded in parallel instead of one after another.
    pub spare_threads: bool,
    /// `classify::stats(img)` when the caller already has it.
    pub stats: Option<&'a Stats>,
    /// The SSIM reference of `img` when the caller already built it (the
    /// MRC uses the very same plane). Cambio propio, ver PROCEDENCIA.md.
    pub reference: Option<&'a Reference>,
    /// Asked between costly steps (each JPEG probe): `false` = cancelled,
    /// stop now. Cambio propio (cancelar sin esperar a que acabe la imagen).
    pub keep_going: Option<&'a (dyn Fn() -> bool + Sync)>,
}

fn keep_going(ctx: &RaceContext) -> bool {
    ctx.keep_going.is_none_or(|f| f())
}

#[derive(Debug)]
pub struct RaceResult {
    pub best: Encoded,
    pub ssim: Option<f64>,
    pub candidates: u32,
    pub kind: Kind,
    pub stats: Stats,
    pub action: String,
}

fn device_cs(kind: super::ColorKind) -> Object {
    encode::cs_object(kind)
}

pub fn race(img: &RawImage, ctx: &RaceContext) -> Option<RaceResult> {
    let t0 = std::time::Instant::now();
    let stats = match ctx.stats {
        Some(s) => s.clone(),
        None => classify::stats(img),
    };
    let opts = ctx.opts;
    // Phase 1 races at a quick level; phase 2 re-encodes only the winner.
    let full_effort = ctx.effort;
    let ctx = &RaceContext {
        effort: Effort::probe(),
        ..ctx.clone()
    };
    let mut cands: Vec<(Encoded, Option<f64>)> = Vec::new();
    let orig_cs = ctx.orig_cs.clone().unwrap_or_else(|| device_cs(img.cs));
    // The luma and the SSIM reference are built only where they are used:
    // the lossy branch (never in the lossless profile) and the bilevel one,
    // which exclude each other (cambio propio, ver PROCEDENCIA.md).
    let exact_ok = !img.lossy_decode;

    // ---- exact candidates -------------------------------------------------
    if exact_ok {
        if img.is_mask
            || (stats.kind == Kind::Bilevel && (img.channels == 1 || stats.is_gray_exact))
        {
            let luma;
            let g = if img.channels == 1 {
                &img.data
            } else {
                luma = img.luma();
                &luma
            };
            let ((flate, g4), jb) = rayon::join(
                || {
                    rayon::join(
                        || encode::bilevel_flate(g, img.width, img.height, ctx.effort, img.is_mask),
                        || encode::ccitt_g4(g, img.width, img.height, img.is_mask),
                    )
                },
                || encode::jbig2(g, img.width, img.height, img.is_mask),
            );
            cands.push((flate, None));
            cands.extend([g4, jb].into_iter().flatten().map(|c| (c, None)));
        } else if !ctx.color_key_mask {
            if stats.is_gray_exact && !ctx.is_smask {
                let g = encode::to_gray(img);
                for c in encode::flate(&g, ctx.effort, Some(device_cs(super::ColorKind::Gray))) {
                    cands.push((c, None));
                }
                if stats.kind == Kind::Palette {
                    if let Some(c) =
                        encode::indexed(&g, ctx.effort, device_cs(super::ColorKind::Gray))
                    {
                        cands.push((c, None));
                    }
                }
            }
            if stats.kind == Kind::Palette && !ctx.is_smask {
                if let Some(c) = encode::indexed(img, ctx.effort, orig_cs.clone()) {
                    cands.push((c, None));
                }
            }
        }
    }
    let exact_flate =
        exact_ok && !img.is_mask && !(ctx.source_lossy && stats.kind == Kind::Continuous);
    if exact_flate && stats.kind != Kind::Continuous {
        for c in encode::flate(img, ctx.effort, None) {
            cands.push((c, None));
        }
    }

    // ---- lossy candidates -------------------------------------------------
    let lossy_allowed = opts.allow_lossy
        && !img.is_mask
        && !ctx.color_key_mask
        && stats.kind != Kind::Bilevel
        && img.cs != super::ColorKind::Other3;
    let mut best_ssim: Option<f64> = None;
    if lossy_allowed && keep_going(ctx) {
        let own;
        let reference = match ctx.reference {
            Some(r) => r,
            None => {
                own = Reference::new(&img.luma(), img.width, img.height);
                &own
            }
        };
        // Downsample plan from the effective DPI.
        let mut work: Cow<RawImage> = Cow::Borrowed(img);
        let mut scaled = false;
        if let (Some(dpi), Some(max)) = (ctx.effective_dpi, opts.max_dpi) {
            if dpi > max * 1.15 {
                let s = (max / dpi).max(opts.min_scale);
                let nw = ((img.width as f32 * s).round() as u32).max(16);
                let nh = ((img.height as f32 * s).round() as u32).max(16);
                if nw < img.width && nh < img.height {
                    work = Cow::Owned(RawImage {
                        width: nw,
                        height: nh,
                        channels: img.channels,
                        data: resample::downscale(
                            &img.data,
                            img.width,
                            img.height,
                            img.channels,
                            nw,
                            nh,
                        ),
                        cs: img.cs,
                        is_mask: img.is_mask,
                        orig_bpc: img.orig_bpc,
                        lossy_decode: img.lossy_decode,
                    });
                    scaled = true;
                }
            }
        }
        if stats.is_gray && img.channels == 3 {
            work = Cow::Owned(encode::to_gray(&work));
        }
        let work = work.as_ref();
        // Keep the original colour space object (ICC profiles included) whenever
        // the channel count is unchanged; resampling does not alter colour semantics.
        let work_cs = if work.channels == img.channels {
            orig_cs.clone()
        } else {
            device_cs(work.cs)
        };
        // Gray/downsampled Flate candidates for flat content.
        let reshaped = scaled || work.channels != img.channels;
        let wstats = if reshaped {
            classify::stats(work)
        } else {
            stats.clone()
        };
        if wstats.kind == Kind::Palette && reshaped {
            let s = reference.gate(work);
            if s >= opts.min_ssim {
                if let Some(c) = encode::indexed(work, ctx.effort, work_cs.clone()) {
                    cands.push((lossy_of(c, work.clone()), Some(s)));
                }
                for c in encode::flate(work, ctx.effort, Some(work_cs.clone())) {
                    cands.push((lossy_of(c, work.clone()), Some(s)));
                }
            }
        }
        // Near-bilevel gray → true bilevel, gated.
        if work.channels == 1 && wstats.extreme_frac > 0.85 {
            let bits: Vec<u8> = work
                .data
                .iter()
                .map(|&v| if v >= 128 { 255 } else { 0 })
                .collect();
            let bw = RawImage {
                data: bits,
                ..work.clone()
            };
            let s = reference.gate(&bw);
            if s >= opts.min_ssim {
                let bits = &bw.data;
                cands.push((
                    lossy_of(
                        encode::bilevel_flate(bits, work.width, work.height, ctx.effort, false),
                        bw.clone(),
                    ),
                    Some(s),
                ));
                if let Some(c) = encode::ccitt_g4(bits, work.width, work.height, false) {
                    cands.push((lossy_of(c, bw.clone()), Some(s)));
                }
                if let Some(c) = encode::jbig2(bits, work.width, work.height, false) {
                    cands.push((lossy_of(c, bw.clone()), Some(s)));
                }
            }
        }
        // JPEG quality search, 4:2:0 first (cheaper), 4:4:4 as fallback.
        if work.channels != 4 {
            // Finer than the source at the source's own resolution only adds bytes.
            let ceiling = if scaled || work.channels != img.channels {
                None
            } else {
                ctx.source_quality
            };
            let mut over_budget = false;
            for sub in [true, false] {
                if sub && work.channels == 1 {
                    continue;
                }
                match jpeg_search(work, reference, opts, sub, work_cs.clone(), ctx, ceiling) {
                    Search::Found(c, s) => {
                        best_ssim = Some(best_ssim.map_or(s, |b: f64| b.max(s)));
                        cands.push((c, Some(s)));
                        // Only try 4:4:4 if 4:2:0 was rejected or the image is small
                        // enough that chroma detail matters.
                        if sub && work.width * work.height > 400 * 400 {
                            break;
                        }
                    }
                    // 4:4:4 is never smaller than 4:2:0 at the same quality, and a
                    // full-size JPEG is never smaller than a downsampled one.
                    Search::OverBudget => {
                        over_budget = true;
                        break;
                    }
                    Search::Failed => {}
                }
            }
            // Downsampling might have been what killed quality: retry at full size.
            if scaled && !over_budget && cands.iter().all(|(c, _)| !c.lossy) {
                let full: Cow<RawImage> = if stats.is_gray && img.channels == 3 {
                    Cow::Owned(encode::to_gray(img))
                } else {
                    Cow::Borrowed(img)
                };
                let cs = if full.channels == img.channels {
                    orig_cs.clone()
                } else {
                    device_cs(full.cs)
                };
                let ceiling = (full.channels == img.channels)
                    .then_some(ctx.source_quality)
                    .flatten();
                if let Search::Found(c, s) =
                    jpeg_search(&full, reference, opts, true, cs, ctx, ceiling)
                {
                    cands.push((c, Some(s)));
                }
            }
        }
    }
    if !keep_going(ctx) {
        return None;
    }
    // Exact Flate of continuous tone, last and only if it can win: a photo
    // deflates to ~half its raw size, a JPEG of it to a tenth.
    if exact_flate && stats.kind == Kind::Continuous {
        let best_lossy = cands
            .iter()
            .filter(|(c, _)| c.lossy)
            .map(|(c, _)| c.len())
            .min();
        let hopeless = best_lossy.is_some_and(|l| flate_estimate(img) > 2 * l);
        if !hopeless {
            for c in encode::flate(img, ctx.effort, None) {
                cands.push((c, None));
            }
        }
    }

    let candidates = cands.len() as u32;
    let (mut best, ssim) = cands.into_iter().min_by_key(|(c, _)| c.len())?;
    let t_sq = std::time::Instant::now();
    encode::squeeze(&mut best, full_effort);
    best.raw = None;
    log::debug!(
        "race {}x{} kind={:?}: {} candidates, best={} {}B, squeeze {} ms, total {} ms",
        img.width,
        img.height,
        stats.kind,
        candidates,
        best.label,
        best.len(),
        t_sq.elapsed().as_millis(),
        t0.elapsed().as_millis()
    );
    let action = format!(
        "{}{}",
        best.label,
        if best.width != img.width {
            format!(
                " {}x{}→{}x{}",
                img.width, img.height, best.width, best.height
            )
        } else {
            String::new()
        }
    );
    Some(RaceResult {
        best,
        ssim,
        candidates,
        kind: stats.kind,
        stats,
        action,
    })
}

/// Size a PNG-predicted Flate of `img` would have, from one band of 16 rows
/// in every 8 at the probe level (level 1 is no estimate: on flat graphics
/// it comes out several times larger than level 9).
fn flate_estimate(img: &RawImage) -> usize {
    let row = img.width as usize * img.channels as usize;
    let h = img.height as usize;
    if row == 0 || h == 0 {
        return 0;
    }
    let mut sample = Vec::new();
    let mut rows = 0usize;
    let mut y = 0;
    while y < h {
        let n = 16.min(h - y);
        sample.extend_from_slice(&img.data[y * row..(y + n) * row]);
        rows += n;
        y += 128;
    }
    let predicted = encode::png_predict(&sample, img.width as usize, img.channels as usize);
    crate::deflate::zlib(&predicted, Effort::probe()).len() * h / rows.max(1)
}

fn lossy_of(mut c: Encoded, decoded: RawImage) -> Encoded {
    c.lossy = true;
    c.decoded = Some(decoded);
    c
}

/// Reference plane for the quality gate: the original luma, box-downscaled
/// once to at most ~1.5 MP. Every candidate is brought to the same size, so
/// downsampling is still penalised while the per-candidate cost stays bounded
/// (no 3.6 MP upscale + SSIM per search step on a 300-dpi scan).
pub struct Reference {
    pub(crate) luma: Vec<u8>,
    pub(crate) w: u32,
    pub(crate) h: u32,
}

impl Reference {
    pub fn new(orig_luma: &[u8], w: u32, h: u32) -> Self {
        const CAP: u64 = 1_500_000;
        let n = w as u64 * h as u64;
        if n <= CAP {
            return Reference {
                luma: orig_luma.to_vec(),
                w,
                h,
            };
        }
        let f = ((n as f64 / CAP as f64).sqrt()).ceil() as u32;
        let (nw, nh) = ((w / f).max(8), (h / f).max(8));
        Reference {
            luma: resample::resize(
                orig_luma,
                w,
                h,
                1,
                nw,
                nh,
                image::imageops::FilterType::Triangle,
            ),
            w: nw,
            h: nh,
        }
    }

    fn gate(&self, cand: &RawImage) -> f64 {
        let _fase = crate::fases::medir(crate::fases::Fase::Ssim);
        let l = cand.luma();
        let l = if cand.width != self.w || cand.height != self.h {
            resample::resize(
                &l,
                cand.width,
                cand.height,
                1,
                self.w,
                self.h,
                image::imageops::FilterType::Triangle,
            )
        } else {
            l
        };
        quality::ssim(&self.luma, &l, self.w as usize, self.h as usize)
    }
}

// Vive un instante en la pila y se consume enseguida; meterlo en Box no gana nada.
#[allow(clippy::large_enum_variant)]
enum Search {
    Found(Encoded, f64),
    OverBudget,
    Failed,
}

/// One JPEG of the search, encoded, decoded back and gated.
fn probe(
    work: &RawImage,
    reference: &Reference,
    q: u8,
    sub420: bool,
    cs: &Object,
) -> Option<(Encoded, f64)> {
    let mut e = encode::jpeg(work, q, sub420, cs.clone())?;
    let s = reference.gate(e.decoded.as_ref()?);
    e.decoded = None;
    Some((e, s))
}

/// Next quality to try inside the bracket `lo` (fails, SSIM `s_lo`) ..
/// `hi` (passes, `s_hi`): where the chord between the two crosses the
/// target, kept one step inside the ends. SSIM rises with quality in a
/// concave curve, so the chord lands at or above the answer and the search
/// closes from above; after two moves of the same end it bisects instead
/// (Illinois rule), which bounds the worst case at the bisection's.
pub(crate) fn next_quality(lo: u8, s_lo: f64, hi: u8, s_hi: f64, target: f64, bisect: bool) -> u8 {
    let q = if bisect || s_hi <= s_lo {
        (lo as f64 + hi as f64) / 2.0
    } else {
        let t = ((target - s_lo) / (s_hi - s_lo)).clamp(0.0, 1.0);
        lo as f64 + t * (hi as f64 - lo as f64)
    };
    (q.round() as u8).clamp(lo + 1, hi - 1)
}

/// Lowest JPEG quality that still satisfies `min_ssim` (SSIM is monotone
/// enough in quality for a bracketing search to be sound).
fn jpeg_search(
    work: &RawImage,
    reference: &Reference,
    opts: &Options,
    sub420: bool,
    cs: Object,
    ctx: &RaceContext,
    ceiling: Option<u8>,
) -> Search {
    let t0 = std::time::Instant::now();
    let budget = ctx.size_budget;
    let target = opts.min_ssim;
    let lo = opts.jpeg_min_quality.min(opts.jpeg_max_quality);
    let mut hi = opts.jpeg_max_quality;
    if let Some(c) = ceiling {
        hi = hi.min(c.saturating_add(3)).max(lo);
    }
    // Probe the floor first: the lowest quality is the smallest JPEG we can
    // make. If it passes the gate it is the answer; if it is already larger
    // than the budget, no higher quality can win either. With idle cores the
    // ceiling is encoded at the same time (it is needed whenever the floor
    // fails, which is the common case).
    let (floor, top) = if ctx.spare_threads && budget.is_none() && hi > lo {
        let (f, t) = rayon::join(
            || probe(work, reference, lo, sub420, &cs),
            || probe(work, reference, hi, sub420, &cs),
        );
        (f, Some(t))
    } else {
        (probe(work, reference, lo, sub420, &cs), None)
    };
    let Some((floor, s_floor)) = floor else {
        return Search::Failed;
    };
    let label = if sub420 { "420" } else { "444" };
    if let Some(b) = budget {
        if floor.len() >= b {
            log::debug!(
                "  jpeg-{label} {}x{}: floor {}B ≥ budget {}B, skipped",
                work.width,
                work.height,
                floor.len(),
                b
            );
            return Search::OverBudget;
        }
    }
    if s_floor >= target || hi <= lo {
        log::debug!(
            "  jpeg-{label} {}x{}: floor q{lo} {}, 1 step",
            work.width,
            work.height,
            if s_floor >= target { "passes" } else { "fails" }
        );
        return if s_floor >= target {
            Search::Found(floor, s_floor)
        } else {
            Search::Failed
        };
    }
    // Then the ceiling; if even that fails, bail early.
    let top = match top {
        Some(t) => t,
        None => probe(work, reference, hi, sub420, &cs),
    };
    let Some((top, s_top)) = top else {
        return Search::Failed;
    };
    if s_top < target {
        return Search::Failed;
    }
    let mut steps = 2u32;
    let (mut lo, mut s_lo) = (lo, s_floor);
    let (mut best, mut s_hi) = (top, s_top);
    let step = opts.jpeg_quality_step.max(1);
    let mut same_end = 0u8;
    let mut last_moved_hi: Option<bool> = None;
    while hi - lo > step {
        if !keep_going(ctx) {
            return Search::Failed;
        }
        let mid = next_quality(lo, s_lo, hi, s_hi, target, same_end >= 2);
        let Some((c, s)) = probe(work, reference, mid, sub420, &cs) else {
            break;
        };
        steps += 1;
        let moved_hi = s >= target;
        same_end = if last_moved_hi == Some(moved_hi) {
            same_end + 1
        } else {
            1
        };
        last_moved_hi = Some(moved_hi);
        if moved_hi {
            hi = mid;
            s_hi = s;
            best = c;
        } else {
            lo = mid;
            s_lo = s;
        }
    }
    log::debug!(
        "  jpeg-{label} {}x{}: {steps} steps → q{hi}, {} ms",
        work.width,
        work.height,
        t0.elapsed().as_millis()
    );
    Search::Found(best, s_hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_siguiente_calidad_cae_dentro_del_intervalo() {
        // La cuerda corta el objetivo a un cuarto del intervalo.
        assert_eq!(next_quality(35, 0.90, 95, 0.98, 0.92, false), 50);
        // Cerca de un extremo, y pegada: se queda un paso dentro.
        assert_eq!(next_quality(35, 0.969, 95, 0.99, 0.97, false), 38);
        assert_eq!(next_quality(35, 0.9699, 95, 0.99, 0.97, false), 36);
        assert_eq!(next_quality(35, 0.90, 95, 0.9701, 0.97, false), 94);
        // Con la regla de Illinois, la mitad.
        assert_eq!(next_quality(35, 0.90, 95, 0.98, 0.92, true), 65);
        // Curva plana (no deberia pasar): biseccion, no division por cero.
        assert_eq!(next_quality(40, 0.97, 60, 0.97, 0.97, false), 50);
    }
}
