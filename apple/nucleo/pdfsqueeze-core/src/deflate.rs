//! Flate (zlib) encoding with a quality/speed knob. Output is always a standard
//! zlib stream, i.e. a valid `/FlateDecode` payload for any PDF reader.
//!
//! The backend is zlib-rs (through flate2): a port of zlib-ng, 1.5–3× faster
//! than miniz_oxide at the same level. Zopfli is still available but off by
//! default: measured on real documents it saves ~4.5 % of the Flate bytes at
//! 100–250× the time (a 311-page RFC: 47 s of zopfli for 47 KB).

use std::io::Write;
use std::num::NonZeroU64;

#[derive(Debug, Clone, Copy)]
pub struct Effort {
    pub zopfli_iterations: u8,
    pub zopfli_max_bytes: usize,
    /// zlib level (1..=9) for whatever zopfli does not take.
    pub level: u32,
}

impl Effort {
    /// Plain zlib at its best level: what every final stream gets.
    pub fn fast() -> Self {
        Effort {
            zopfli_iterations: 0,
            zopfli_max_bytes: 0,
            level: 9,
        }
    }
    /// A quick level to *compare* candidates. Rankings at level 4 and 9 agree
    /// (the gap is ~2 %, the same for every candidate); the winner alone is
    /// re-encoded with the final effort ([`crate::images::encode::squeeze`]).
    pub fn probe() -> Self {
        Effort {
            level: 4,
            ..Self::fast()
        }
    }
}

/// Below this size zopfli's fixed per-call cost (~200 ms in the Rust port)
/// buys a few dozen bytes at most: not worth it.
pub const ZOPFLI_MIN_BYTES: usize = 6 * 1024;

pub fn zlib(data: &[u8], effort: Effort) -> Vec<u8> {
    if effort.zopfli_iterations > 0
        && data.len() <= effort.zopfli_max_bytes
        && data.len() >= ZOPFLI_MIN_BYTES
    {
        // Zopfli cost grows super-linearly; scale iterations down for big inputs.
        let iters = if data.len() > (1 << 20) {
            1
        } else if data.len() > (256 << 10) {
            effort.zopfli_iterations.min(3)
        } else {
            effort.zopfli_iterations
        };
        let opts = zopfli::Options {
            iteration_count: NonZeroU64::new(iters as u64).unwrap(),
            ..Default::default()
        };
        let mut out = Vec::with_capacity(data.len() / 2);
        if zopfli::compress(opts, zopfli::Format::Zlib, data, &mut out).is_ok() {
            // Zopfli is not guaranteed to beat zlib-9 on every input; keep the best.
            let plain = zlib_level(data, 9);
            return if plain.len() < out.len() { plain } else { out };
        }
    }
    if effort.level >= 9 {
        return zlib_final(data);
    }
    zlib_level(data, effort.level)
}

/// Streams up to this size get both final levels; larger ones pick by sample.
const BOTH_LEVELS_MAX: usize = 256 * 1024;
const SAMPLE_CHUNK: usize = 64 * 1024;

/// The final encode (what `Effort::fast` asks for), with zlib-rs levels 8
/// and 9 (cambio propio, ver PROCEDENCIA.md).
///
/// In zlib-rs level 9 is not "8 but harder": measured on the Android bench
/// corpus, level 8 is ~2x faster *and* smaller on content streams (a CAD
/// drawing: −0.7 %, text −0.8 %) and on predicted photo rows (−7 %), while
/// 9 wins clearly on flat graphics and bilevel rows (up to −14 %). So small
/// streams get both and keep the smaller (never larger than level 9 alone);
/// large ones encode three 64 KB chunks with both levels and use 9 only when
/// it wins there by more than 0.5 %.
pub fn zlib_final(data: &[u8]) -> Vec<u8> {
    if data.len() <= BOTH_LEVELS_MAX {
        let (a, b) = (zlib_level(data, 8), zlib_level(data, 9));
        return if b.len() < a.len() { b } else { a };
    }
    let n = data.len();
    let (mut s8, mut s9) = (0usize, 0usize);
    for start in [0, n / 2 - SAMPLE_CHUNK / 2, n - SAMPLE_CHUNK] {
        let chunk = &data[start..start + SAMPLE_CHUNK];
        s8 += zlib_level(chunk, 8).len();
        s9 += zlib_level(chunk, 9).len();
    }
    let level = if (s9 as f64) < s8 as f64 * 0.995 {
        9
    } else {
        8
    };
    zlib_level(data, level)
}

pub fn zlib_best(data: &[u8]) -> Vec<u8> {
    zlib_level(data, 9)
}

pub fn zlib_level(data: &[u8], level: u32) -> Vec<u8> {
    let _fase = crate::fases::medir(crate::fases::Fase::Flate);
    let mut enc = flate2::write::ZlibEncoder::new(
        Vec::with_capacity(data.len() / 2 + 64),
        flate2::Compression::new(level.clamp(1, 9)),
    );
    enc.write_all(data).expect("in-memory write");
    enc.finish().expect("in-memory finish")
}

pub fn inflate(data: &[u8]) -> std::io::Result<Vec<u8>> {
    let _fase = crate::fases::medir(crate::fases::Fase::Inflate);
    use std::io::Read;
    let mut out = Vec::with_capacity(data.len() * 3);
    flate2::read::ZlibDecoder::new(data).read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn datos(n: usize, plano: bool) -> Vec<u8> {
        let mut s = 0x9E37_79B9u32;
        (0..n)
            .map(|i| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                if plano {
                    ((i / 97) % 7) as u8 * 30
                } else {
                    b"0123456789 .ml"[(s % 14) as usize] ^ (i % 3) as u8
                }
            })
            .collect()
    }

    #[test]
    fn el_nivel_final_va_y_vuelve_y_nunca_pierde_frente_al_9_en_lo_pequeno() {
        for plano in [true, false] {
            for n in [0, 10, 5_000, 200_000, 256 * 1024, 900_000] {
                let d = datos(n, plano);
                let z = zlib_final(&d);
                assert_eq!(inflate(&z).unwrap(), d, "n={n}");
                if n <= 256 * 1024 {
                    assert!(z.len() <= zlib_level(&d, 9).len(), "n={n}");
                    assert!(z.len() <= zlib_level(&d, 8).len(), "n={n}");
                }
            }
        }
        // `Effort::fast` (el de todos los flujos finales) pasa por aqui.
        let d = datos(50_000, false);
        assert_eq!(zlib(&d, Effort::fast()), zlib_final(&d));
    }
}
