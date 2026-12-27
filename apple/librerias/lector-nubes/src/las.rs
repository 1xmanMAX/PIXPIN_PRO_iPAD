//! **LAS** (ASPRS, 1.0 a 1.4): la cabecera, los registros de los formatos 0 a
//! 10 y, si viene comprimido (LAZ), la entrada a [`crate::laz`].

use rayon::prelude::*;

use crate::bytes::{f64_en, i32_en, u16_en, u32_en, u64_en};
use crate::laz;
use crate::recoger::{Llega, Recoger, Trozo};

/// Donde esta cada cosa en un registro.
#[derive(Debug, Clone, Copy)]
pub struct Formato {
    /// 6 en adelante: el registro nuevo, de 30 bytes.
    pub nuevo: bool,
    /// Donde empieza el color, si lo hay.
    pub color: Option<usize>,
}

impl Formato {
    fn de(id: u8) -> Option<Formato> {
        let color = match id {
            2 => Some(20),
            3 | 5 => Some(28),
            7 | 8 | 10 => Some(30),
            0 | 1 | 4 | 6 | 9 => None,
            _ => return None,
        };
        Some(Formato { nuevo: id >= 6, color })
    }
}

/// De los enteros del registro a las coordenadas.
#[derive(Debug, Clone, Copy)]
pub struct Escala {
    pub por: [f64; 3],
    pub mas: [f64; 3],
}

impl Escala {
    pub fn punto(&self, r: &[u8], f: Formato) -> Llega {
        let p = [0, 1, 2].map(|e| f64::from(i32_en(r, e * 4)) * self.por[e] + self.mas[e]);
        let clase = if f.nuevo { r.get(16).copied().unwrap_or(0) } else { r.get(15).copied().unwrap_or(0) & 31 };
        Llega {
            p,
            color: f.color.map(|c| [u16_en(r, c), u16_en(r, c + 2), u16_en(r, c + 4)]),
            intensidad: Some(f32::from(u16_en(r, 12))),
            clase: Some(clase),
        }
    }
}

pub fn leer(b: &[u8], r: &mut Recoger) -> Result<&'static str, String> {
    if b.len() < 227 {
        return Err("la cabecera del LAS esta cortada".into());
    }
    let (menor, cabecera) = (b[25], usize::from(u16_en(b, 94)));
    let datos = u32_en(b, 96) as usize;
    let id = b[104];
    let largo = usize::from(u16_en(b, 105));
    // Los bits altos del formato dicen que va comprimido.
    let comprimido = id & 0xC0 != 0;
    let f = Formato::de(id & 0x3F).ok_or_else(|| format!("formato de punto {} desconocido", id & 0x3F))?;
    let mut total = u64::from(u32_en(b, 107));
    if menor >= 4 && cabecera >= 375 {
        let t = u64_en(b, 247);
        if t > 0 {
            total = t;
        }
    }
    let e = Escala {
        por: [f64_en(b, 131), f64_en(b, 139), f64_en(b, 147)],
        mas: [f64_en(b, 155), f64_en(b, 163), f64_en(b, 171)],
    };
    if largo < 20 || f.color.is_some_and(|c| c + 6 > largo) {
        return Err("los registros del LAS no miden lo que dicen".into());
    }
    if !comprimido {
        let d = b.get(datos..).ok_or("al LAS le faltan los puntos")?;
        // Un fichero cortado, o que no llego a decir cuantos tiene.
        let caben = (d.len() / largo) as u64;
        let n = if total == 0 { caben } else { total.min(caben) };
        let reparto = r.reparto(n);
        const DE: usize = 1 << 18;
        let trozos: Vec<Trozo> = (0..(n as usize).div_ceil(DE))
            .into_par_iter()
            .map(|k| {
                let mut t = Trozo::default();
                for i in k * DE..((k + 1) * DE).min(n as usize) {
                    if reparto.se_queda(i as u64) {
                        t.poner(e.punto(&d[i * largo..(i + 1) * largo], f));
                    }
                }
                t
            })
            .collect();
        trozos.into_iter().for_each(|t| r.junta(t));
        return Ok("LAS");
    }
    // La ficha de la compresion, en un registro de cabecera de «laszip encoded».
    let mut i = cabecera;
    for _ in 0..u32_en(b, 100) {
        let Some(v) = b.get(i..i + 54) else { break };
        let n = usize::from(u16_en(v, 20));
        if v[2..].starts_with(b"laszip encoded") && u16_en(v, 18) == 22204 {
            let ficha = b.get(i + 54..i + 54 + n).ok_or("la ficha del LAZ esta cortada")?;
            laz::leer(b, datos, ficha, total, e, f, r)?;
            return Ok("LAZ");
        }
        i += 54 + n;
    }
    Err("al LAZ le falta la ficha de su compresion".into())
}
