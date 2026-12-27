//! **Gaussian splatting**: `.splat` (32 bytes por mancha) y `.spz` (el de
//! Niantic, en gzip). Cada mancha se ensena como un punto de su color.

use std::io::Read;

use crate::bytes::{f32_en, u32_en};
use crate::recoger::{Llega, Recoger};

/// Del primer armonico esferico (el color sin direccion) a un byte.
pub fn color_de_armonico(v: f64) -> u8 {
    ((0.5 + 0.282_094_791_773_878_14 * v).clamp(0.0, 1.0) * 255.0) as u8
}

/// Las casi transparentes son niebla: tapan la escena.
pub fn se_ve(opacidad: f64) -> bool {
    opacidad >= 0.1
}

pub fn leer_splat(b: &[u8], r: &mut Recoger) -> Result<(), String> {
    if b.len() < 32 || b.len() % 32 != 0 {
        return Err("no es un .splat".into());
    }
    let n = (b.len() / 32) as u64;
    let reparto = r.reparto(n);
    r.blanco = 255;
    for (i, m) in b.chunks_exact(32).enumerate() {
        if reparto.se_queda(i as u64) && se_ve(f64::from(m[27]) / 255.0) {
            r.poner(Llega {
                // Con la Y hacia abajo, como salen del entrenamiento.
                p: [f64::from(f32_en(m, 0)), f64::from(f32_en(m, 8)), -f64::from(f32_en(m, 4))],
                color: Some([m[24], m[25], m[26]].map(u16::from)),
                ..Llega::default()
            });
        }
    }
    Ok(())
}

pub fn leer_spz(b: &[u8], r: &mut Recoger) -> Result<(), String> {
    let mut d = Vec::new();
    // Un tope: un fichero hecho a mala idea no llena la memoria.
    flate2::read::GzDecoder::new(b).take(2 << 30).read_to_end(&mut d).map_err(|_| "no es un SPZ")?;
    if u32_en(&d, 0) != 0x5053_474e {
        return Err("no es un SPZ".into());
    }
    let (version, n, decimales) = (u32_en(&d, 4), u32_en(&d, 8) as usize, u32::from(d[13]));
    if !(1..=3).contains(&version) || decimales > 24 {
        return Err(format!("un SPZ de la version {version} no se lee"));
    }
    // Uno detras de otro: posiciones, opacidades, colores...
    let ancho = if version == 1 { 6 } else { 9 };
    let (pos, op) = (16, 16 + n * ancho);
    let col = op + n;
    if d.len() < col + n * 3 {
        return Err("el SPZ esta cortado".into());
    }
    let reparto = r.reparto(n as u64);
    r.blanco = 255;
    let k = 1.0 / f64::from(1u32 << decimales);
    for i in (0..n).filter(|i| reparto.se_queda(*i as u64) && se_ve(f64::from(d[op + i]) / 255.0)) {
        let e = |c: usize| {
            let j = pos + i * ancho + c * ancho / 3;
            if version == 1 {
                medio_real(u16::from_le_bytes([d[j], d[j + 1]]))
            } else {
                let v = i32::from_le_bytes([0, d[j], d[j + 1], d[j + 2]]) >> 8;
                f64::from(v) * k
            }
        };
        r.poner(Llega {
            // Aqui la Y va hacia arriba.
            p: [e(0), -e(2), e(1)],
            color: Some([0, 1, 2].map(|c| {
                u16::from(color_de_armonico((f64::from(d[col + i * 3 + c]) / 255.0 - 0.5) / 0.15))
            })),
            ..Llega::default()
        });
    }
    Ok(())
}

/// Un real de 16 bits.
fn medio_real(v: u16) -> f64 {
    let (s, e, m) = (v >> 15, i32::from(v >> 10 & 31), f64::from(v & 1023));
    let x = match e {
        0 => m * 2f64.powi(-24),
        31 => f64::NAN,
        _ => (1.0 + m / 1024.0) * 2f64.powi(e - 15),
    };
    if s == 1 { -x } else { x }
}
