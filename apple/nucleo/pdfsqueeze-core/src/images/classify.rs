//! Cheap content statistics that drive candidate selection.

use super::{luma_of, RawImage};
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Exactly two values (0/255) per channel — line art, masks, scans.
    Bilevel,
    /// ≤256 distinct colours — logos, charts, screenshots of UIs.
    Palette,
    /// Continuous tone — photographs, gradients, scans of photos.
    Continuous,
}

#[derive(Debug, Clone)]
pub struct Stats {
    pub kind: Kind,
    pub unique_colors: usize,
    /// True when R≈G≈B everywhere (within `gray_tolerance`).
    pub is_gray: bool,
    /// True when R==G==B exactly (a lossless gray conversion is possible).
    pub is_gray_exact: bool,
    /// Fraction of luma samples that read as paper/background (>= 190).
    pub white_frac: f32,
    /// Fraction of luma samples near black (<= 40).
    pub dark_frac: f32,
    /// Looks like a scanned/typed text page: bright background, sparse dark ink.
    pub text_like: bool,
    /// Fraction of pixels that are exactly 0 or 255 in luma.
    pub extreme_frac: f32,
}

pub fn stats(img: &RawImage) -> Stats {
    let _fase = crate::fases::medir(crate::fases::Fase::Clasificar);
    let npix = (img.width * img.height) as usize;
    let ch = img.channels as usize;
    let stride = (npix / 200_000).max(1); // sample at most ~200k pixels
    let mut uniq: HashSet<u32> = HashSet::new();
    let mut is_gray = true;
    let mut is_gray_exact = true;
    let mut white = 0usize;
    let mut dark = 0usize;
    let mut extreme = 0usize;
    let mut sampled = 0usize;
    let mut i = 0;
    while i < npix {
        let p = &img.data[i * ch..i * ch + ch];
        let key = match ch {
            1 => p[0] as u32,
            3 => (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32,
            _ => (p[0] as u32) << 24 | (p[1] as u32) << 16 | (p[2] as u32) << 8 | p[3] as u32,
        };
        if uniq.len() <= 4096 {
            uniq.insert(key);
        }
        if ch == 3 {
            let (r, g, b) = (p[0] as i32, p[1] as i32, p[2] as i32);
            let spread = (r - g).abs().max((g - b).abs()).max((r - b).abs());
            if spread > 0 {
                is_gray_exact = false;
            }
            if spread > 6 {
                is_gray = false;
            }
        } else if ch == 4 {
            is_gray = false;
            is_gray_exact = false;
        }
        // Only the sampled pixels: a full luma plane here was 8.7 MB per
        // 300-dpi page, built twice per image to read 200 000 values.
        let l = luma_of(p);
        if l >= 190 {
            white += 1;
        }
        if l <= 40 {
            dark += 1;
        }
        if l == 0 || l == 255 {
            extreme += 1;
        }
        sampled += 1;
        i += stride;
    }
    let sampled = sampled.max(1) as f32;
    let white_frac = white as f32 / sampled;
    let dark_frac = dark as f32 / sampled;
    let extreme_frac = extreme as f32 / sampled;
    let unique_colors = uniq.len();
    // A sample cannot prove R==G==B everywhere, and an "exact" gray
    // conversion is taken as lossless: check every pixel (cheap, one pass).
    if is_gray_exact && ch == 3 && stride > 1 {
        is_gray_exact = img
            .data
            .chunks_exact(3)
            .all(|p| p[0] == p[1] && p[1] == p[2]);
    }
    let bilevel = unique_colors <= 2 && img.data.iter().all(|&v| v == 0 || v == 255);
    let kind = if bilevel {
        Kind::Bilevel
    } else if unique_colors <= 256 && stride == 1 {
        Kind::Palette
    } else {
        Kind::Continuous
    };
    let text_like = white_frac > 0.50
        && dark_frac > 0.005
        && dark_frac < 0.35
        && img.width >= 600
        && img.height >= 600;
    Stats {
        kind,
        unique_colors,
        is_gray: is_gray && ch != 4,
        is_gray_exact: is_gray_exact && ch == 3,
        white_frac,
        dark_frac,
        text_like,
        extreme_frac,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gris(w: u32, h: u32) -> RawImage {
        let data = (0..w * h).flat_map(|i| [(i % 251) as u8; 3]).collect();
        RawImage {
            width: w,
            height: h,
            channels: 3,
            data,
            cs: super::super::ColorKind::Rgb,
            is_mask: false,
            orig_bpc: 8,
            lossy_decode: false,
        }
    }

    #[test]
    fn un_solo_pixel_de_color_que_la_muestra_no_ve_impide_el_gris_exacto() {
        // 1000x1000: se muestrea uno de cada cinco pixeles.
        let mut img = gris(1000, 1000);
        assert!(stats(&img).is_gray_exact);
        // El pixel 1 no cae en la muestra (0, 5, 10...).
        img.data[3] = 7;
        let s = stats(&img);
        assert!(!s.is_gray_exact, "pasarlo a gris perderia ese pixel");
        assert!(s.is_gray, "pero a ojo sigue siendo gris");
    }
}
