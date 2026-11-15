//! Conjuntos de propiedades del resumen del documento ([MS-OLEPS]): titulo, autor, fechas...

use std::collections::HashMap;

use crate::bytes::{trozo, u16_en, u32_en, u64_en};
use crate::texto;
use crate::tiempo::FechaHora;

#[derive(Debug, Clone, PartialEq)]
pub enum Propiedad {
    Entero(i32),
    Logico(bool),
    Texto(String),
    Fecha(FechaHora),
}

/// La seccion 1 de un flujo de propiedades: identificador -> valor.
pub fn leer(flujo: &[u8]) -> HashMap<u32, Propiedad> {
    let mut salida = HashMap::new();
    let Some(base) = u32_en(flujo, 44).map(|v| v as usize) else {
        return salida;
    };
    let sec = trozo(flujo, base, usize::MAX);
    let n = (u32_en(sec, 4).unwrap_or(0) as usize).min(sec.len() / 8);
    let pares: Vec<(u32, usize)> = (0..n)
        .filter_map(|i| Some((u32_en(sec, 8 + 8 * i)?, u32_en(sec, 12 + 8 * i)? as usize)))
        .collect();
    // La propiedad 1 (entero de 16 bits con signo) es la pagina de codigos de las cadenas de 8 bits.
    let mut pagina = 1252u32;
    for &(id, off) in &pares {
        if id == 1 && u16_en(sec, off) == Some(2) {
            pagina = u16_en(sec, off.saturating_add(4)).unwrap_or(1252) as u32;
        }
    }
    for (id, off) in pares {
        if id == 0 {
            continue;
        }
        if id == 1 {
            salida.insert(1, Propiedad::Entero(pagina as i32));
            continue;
        }
        let Some(tipo) = u16_en(sec, off) else {
            continue;
        };
        // Los offsets vienen del archivo: sumas saturadas para no desbordar en 32 bits.
        let (off4, off8) = (off.saturating_add(4), off.saturating_add(8));
        let v = match tipo {
            2 => u16_en(sec, off4).map(|v| Propiedad::Entero(v as i16 as i32)),
            3 => u32_en(sec, off4).map(|v| Propiedad::Entero(v as i32)),
            11 => u16_en(sec, off4).map(|v| Propiedad::Logico(v != 0)),
            30 => u32_en(sec, off4)
                .map(|l| Propiedad::Texto(texto::de_pagina(pagina, trozo(sec, off8, l as usize)))),
            31 => u32_en(sec, off4).map(|l| {
                Propiedad::Texto(texto::utf16(trozo(
                    sec,
                    off8,
                    (l as usize).saturating_mul(2),
                )))
            }),
            64 => u64_en(sec, off4).and_then(filetime).map(Propiedad::Fecha),
            _ => None,
        };
        if let Some(v) = v {
            salida.insert(id, v);
        }
    }
    salida
}

/// Intervalos de 100 ns desde 1601-01-01 (UTC) -> fecha y hora tal cual, sin pasar a hora local.
pub fn filetime(v: u64) -> Option<FechaHora> {
    if v == 0 {
        return None;
    }
    let minutos = (v / 600_000_000) as i64 - 11_644_473_600 / 60;
    // Fuera de un intervalo sensato es basura, no una fecha.
    (-200_000_000..4_000_000_000i64)
        .contains(&minutos)
        .then(|| FechaHora::de_minutos(minutos))
}

pub fn texto_de(p: &HashMap<u32, Propiedad>, id: u32) -> Option<String> {
    match p.get(&id) {
        Some(Propiedad::Texto(s)) => texto::no_vacio(s.clone()),
        _ => None,
    }
}

pub fn fecha_de(p: &HashMap<u32, Propiedad>, id: u32) -> Option<FechaHora> {
    match p.get(&id) {
        Some(Propiedad::Fecha(f)) => Some(*f),
        _ => None,
    }
}
