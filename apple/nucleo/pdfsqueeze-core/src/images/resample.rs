//! Resampling helpers on interleaved 8-bit buffers.
//!
//! **Cambio propio de PixPin (dic-2026, ver PROCEDENCIA.md):** `resize` ya no
//! llama a `image::imageops::resize`, que era la fase mas lenta del
//! compresor (mas que codificar los JPEG): pasaba cada pixel a `Rgba<f32>`
//! (cuatro canales tambien en gris), guardaba la imagen intermedia entera
//! (16 bytes por pixel: ~90 MB para una hoja de 300 ppp) y recorria por
//! columnas llamando al nucleo del filtro a traves de un puntero en cada
//! muestra. Aqui se hace **la misma aritmetica en el mismo orden** —los
//! mismos pesos en `f32`, la misma suma muestra a muestra, el mismo
//! recorte y redondeo— por filas, con los pesos calculados una vez, solo
//! con los canales que hay y una fila intermedia por hilo. El resultado es
//! identico byte a byte al de `image` 0.25 (lo vigila
//! `es_identico_al_de_image`), asi que ninguna decision del compresor cambia.

use image::imageops::FilterType;
use image::{ImageBuffer, Luma, Rgb, Rgba};
use rayon::prelude::*;

pub fn resize(
    data: &[u8],
    w: u32,
    h: u32,
    channels: u8,
    nw: u32,
    nh: u32,
    filter: FilterType,
) -> Vec<u8> {
    let _fase = crate::fases::medir(crate::fases::Fase::Remuestreo);
    let (nw, nh) = (nw.max(1), nh.max(1));
    if !matches!(channels, 1 | 3 | 4) {
        return data.to_vec();
    }
    let kernel: fn(f32) -> f32 = match filter {
        FilterType::Triangle => triangle,
        FilterType::Lanczos3 => lanczos3,
        _ => return resize_image(data, w, h, channels, nw, nh, filter),
    };
    let support = match filter {
        FilterType::Triangle => 1.0,
        _ => 3.0,
    };
    let ch = channels as usize;
    if w == 0 || h == 0 {
        return vec![0; nw as usize * nh as usize * ch];
    }
    if (nw, nh) == (w, h) {
        return data.to_vec();
    }
    let (w, h, nw, nh) = (w as usize, h as usize, nw as usize, nh as usize);
    let cols = taps(w, nw, support, kernel);
    let rows = taps(h, nh, support, kernel);
    let mut out = vec![0u8; nw * nh * ch];
    // Filas de salida en tandas: cada tanda reutiliza su fila intermedia.
    let tanda = (nh / (4 * rayon::current_num_threads().max(1))).clamp(8, 256);
    out.par_chunks_mut(nw * ch * tanda)
        .enumerate()
        .for_each(|(k, bloque)| {
            let mut fila = vec![0f32; w * ch];
            for (j, salida) in bloque.chunks_mut(nw * ch).enumerate() {
                let (top, ws) = &rows[k * tanda + j];
                // Vertical: t = 0 + v0*w0 + v1*w1 + ..., en f32 y en este orden.
                fila.iter_mut().for_each(|t| *t = 0.0);
                for (i, &wt) in ws.iter().enumerate() {
                    let src = &data[(top + i) * w * ch..(top + i + 1) * w * ch];
                    for (t, &v) in fila.iter_mut().zip(src) {
                        *t += v as f32 * wt;
                    }
                }
                // Horizontal, con el recorte y el redondeo de `image`.
                // Each channel keeps its own running sum in tap order, so the
                // values are the same as summing one channel at a time.
                let a_u8 = |t: f32| t.clamp(0.0, 255.0).round() as u8;
                for ((left, ws), px) in cols.iter().zip(salida.chunks_exact_mut(ch)) {
                    let seg = &fila[left * ch..(left + ws.len()) * ch];
                    match ch {
                        1 => {
                            let mut t = 0f32;
                            for (&v, &wt) in seg.iter().zip(ws) {
                                t += v * wt;
                            }
                            px[0] = a_u8(t);
                        }
                        3 => {
                            let (mut t0, mut t1, mut t2) = (0f32, 0f32, 0f32);
                            for (v, &wt) in seg.chunks_exact(3).zip(ws) {
                                t0 += v[0] * wt;
                                t1 += v[1] * wt;
                                t2 += v[2] * wt;
                            }
                            px[0] = a_u8(t0);
                            px[1] = a_u8(t1);
                            px[2] = a_u8(t2);
                        }
                        _ => {
                            let mut t = [0f32; 4];
                            for (v, &wt) in seg.chunks_exact(4).zip(ws) {
                                for c in 0..4 {
                                    t[c] += v[c] * wt;
                                }
                            }
                            for c in 0..4 {
                                px[c] = a_u8(t[c]);
                            }
                        }
                    }
                }
            }
        });
    out
}

/// Pesos de cada pixel de salida sobre un eje: (primera muestra, pesos
/// normalizados), calculados como `image::imageops::sample`.
fn taps(
    len: usize,
    new_len: usize,
    support: f32,
    kernel: fn(f32) -> f32,
) -> Vec<(usize, Vec<f32>)> {
    let ratio = len as f32 / new_len as f32;
    let sratio = if ratio < 1.0 { 1.0 } else { ratio };
    let src_support = support * sratio;
    (0..new_len)
        .map(|o| {
            let input = (o as f32 + 0.5) * ratio;
            let left = ((input - src_support).floor() as i64).clamp(0, len as i64 - 1);
            let right = ((input + src_support).ceil() as i64).clamp(left + 1, len as i64);
            let input = input - 0.5;
            let mut ws: Vec<f32> = Vec::with_capacity((right - left) as usize);
            let mut sum = 0.0;
            for i in left..right {
                let w = kernel((i as f32 - input) / sratio);
                ws.push(w);
                sum += w;
            }
            for w in ws.iter_mut() {
                *w /= sum;
            }
            (left as usize, ws)
        })
        .collect()
}

fn triangle(x: f32) -> f32 {
    if x.abs() < 1.0 {
        1.0 - x.abs()
    } else {
        0.0
    }
}

fn sinc(t: f32) -> f32 {
    let a = t * std::f32::consts::PI;
    if t == 0.0 {
        1.0
    } else {
        a.sin() / a
    }
}

fn lanczos3(x: f32) -> f32 {
    if x.abs() < 3.0 {
        sinc(x) * sinc(x / 3.0)
    } else {
        0.0
    }
}

/// Lo de antes, para los filtros que el compresor no usa.
fn resize_image(
    data: &[u8],
    w: u32,
    h: u32,
    channels: u8,
    nw: u32,
    nh: u32,
    filter: FilterType,
) -> Vec<u8> {
    match channels {
        1 => {
            let img: ImageBuffer<Luma<u8>, _> =
                ImageBuffer::from_raw(w, h, data.to_vec()).expect("size");
            image::imageops::resize(&img, nw, nh, filter).into_raw()
        }
        3 => {
            let img: ImageBuffer<Rgb<u8>, _> =
                ImageBuffer::from_raw(w, h, data.to_vec()).expect("size");
            image::imageops::resize(&img, nw, nh, filter).into_raw()
        }
        _ => {
            // CMYK resampled channel-wise; Rgba is just four independent planes here.
            let img: ImageBuffer<Rgba<u8>, _> =
                ImageBuffer::from_raw(w, h, data.to_vec()).expect("size");
            image::imageops::resize(&img, nw, nh, filter).into_raw()
        }
    }
}

pub fn downscale(data: &[u8], w: u32, h: u32, channels: u8, nw: u32, nh: u32) -> Vec<u8> {
    resize(data, w, h, channels, nw, nh, FilterType::Lanczos3)
}

pub fn upscale(data: &[u8], w: u32, h: u32, channels: u8, nw: u32, nh: u32) -> Vec<u8> {
    resize(data, w, h, channels, nw, nh, FilterType::Triangle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ruido(n: usize, semilla: u32) -> Vec<u8> {
        let mut s = semilla | 1;
        (0..n)
            .map(|i| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                // Bordes duros y degradados: lo que hace sonar al Lanczos.
                if (i / 7) % 5 == 0 {
                    (s % 256) as u8
                } else if s.is_multiple_of(3) {
                    255
                } else {
                    (i % 256) as u8
                }
            })
            .collect()
    }

    #[test]
    fn es_identico_al_de_image() {
        let casos = [
            (64, 48, 32, 24),
            (640, 480, 213, 160),
            (100, 37, 251, 90),
            (9, 9, 3, 2),
            (1, 50, 1, 7),
            (300, 7, 1000, 7),
            (777, 333, 512, 333),
            (2480, 120, 1653, 80),
        ];
        for (k, &(w, h, nw, nh)) in casos.iter().enumerate() {
            for ch in [1u8, 3, 4] {
                let data = ruido(w * h * ch as usize, (k as u32 + 1) * 77 + ch as u32);
                for f in [FilterType::Triangle, FilterType::Lanczos3] {
                    let a = resize(&data, w as u32, h as u32, ch, nw, nh, f);
                    let b = resize_image(&data, w as u32, h as u32, ch, nw, nh, f);
                    assert!(
                        a == b,
                        "{w}x{h}x{ch} -> {nw}x{nh} {f:?}: {} bytes distintos",
                        a.iter().zip(&b).filter(|(p, q)| p != q).count()
                    );
                }
            }
        }
    }
}
