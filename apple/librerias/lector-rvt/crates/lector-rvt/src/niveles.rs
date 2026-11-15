// Copyright 2026 Max Anthony Mamani Maquera (PinDesk).
// Basado en las medidas de rvt-rs (https://github.com/DrunkOnJava/rvt-rs,
// src/partition_level_records.rs, RE-24/RE-51/RE-107), Copyright 2026
// Griffin Long, bajo la Apache License, Version 2.0 (ver
// librerias/lector-rvt/NOTICE y LICENSE-APACHE). Cambios: escrito de nuevo,
// un solo recorrido por particion y el marcador sacado siempre del esquema.
//
// Licensed under the Apache License, Version 2.0 (the "License"); you may
// not use this file except in compliance with the License. You may obtain a
// copy of the License at http://www.apache.org/licenses/LICENSE-2.0
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
// WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.

//! Los niveles (`Level`) de un proyecto: nombre y cota, sacados del bloque
//! de nombre y cota que cada nivel tiene en su particion.
//!
//! El bloque (medido en proyectos de Revit 2023 a 2026):
//!
//! ```text
//! dueno     u64 (u32 en 2023)  el ElementId del nivel
//!           56 (28) bytes 0xFF
//!           3 bytes: 0 o 1, 0, 0
//!           u32 largo del nombre en unidades UTF-16
//! V         el nombre, UTF-16LE
//! …         parametros de largo variable
//! M         05 00 00 00 + etiqueta u16 de la clase `Plane` del esquema
//! M+55      f64 la cota en pies
//!           la misma cota (con los 24 bytes de antes) se repite mas adelante
//! ```
//!
//! Que el dueno sea un nivel se comprueba con su registro: el ElementId va
//! `0x12` bytes (`u64`, 2024+) o `0x0e` bytes (`u32`, 2023) antes de la
//! categoria `OST_Levels` (`-2000240`, la constante publica de la API de
//! Revit), escrita como `i64`.
//!
//! Es heuristico: no se decodifica el registro, se reconoce su forma. Solo se
//! acepta un bloque cuyo dueno esta en `Global/ElemTable`, que es un nivel y
//! cuya cota aparece dos veces. En familias no hay niveles de este tipo.

use std::collections::BTreeSet;

/// Un nivel.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Nivel {
    pub id: u32,
    pub nombre: String,
    /// Cota en pies (la unidad interna de Revit).
    pub cota_pies: f64,
    /// Cota en metros.
    pub cota_m: f64,
}

const BUSCAR_MARCADOR: usize = 2048;
const TRAS_MARCADOR: usize = 55;
const ANTES_DE_LA_COTA: usize = 24;
const MAX_CARACTERES: usize = 128;
const MAX_COTA_PIES: f64 = 1.0e7;

fn u32_en(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn u64_en(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

fn buscar(hay: &[u8], aguja: &[u8]) -> Option<usize> {
    if aguja.is_empty() || hay.len() < aguja.len() {
        return None;
    }
    let primero = aguja[0];
    let mut i = 0;
    while let Some(r) = hay.get(i..)?.iter().position(|&b| b == primero) {
        let p = i + r;
        if hay.get(p..p + aguja.len())? == aguja {
            return Some(p);
        }
        i = p + 1;
    }
    None
}

fn bloque(
    d: &[u8],
    corrida: usize,
    largo_corrida: usize,
    ancho_id: usize,
    marcador: &[u8; 6],
    declarados: &BTreeSet<u32>,
) -> Option<Nivel> {
    let pad = d.get(corrida + largo_corrida..corrida + largo_corrida + 3)?;
    if !matches!(pad[0], 0 | 1) || pad[1] != 0 || pad[2] != 0 {
        return None;
    }
    let dueno_en = corrida.checked_sub(ancho_id)?;
    let dueno = if ancho_id == 4 {
        u64::from(u32_en(d, dueno_en)?)
    } else {
        u64_en(d, dueno_en)?
    };
    let id = u32::try_from(dueno).ok().filter(|&i| i != 0)?;
    if !declarados.contains(&id) {
        return None;
    }
    let largo_en = corrida + largo_corrida + 3;
    let n = u32_en(d, largo_en)? as usize;
    if n == 0 || n > MAX_CARACTERES {
        return None;
    }
    let ini = largo_en + 4;
    let fin = ini + 2 * n;
    let unidades: Vec<u16> = d
        .get(ini..fin)?
        .chunks_exact(2)
        .map(|c| u16::from_le_bytes([c[0], c[1]]))
        .collect();
    let nombre = String::from_utf16(&unidades).ok()?;
    if nombre.chars().any(char::is_control) || nombre.trim().is_empty() {
        return None;
    }
    let ventana = d.get(fin..(fin + BUSCAR_MARCADOR).min(d.len()))?;
    let cota_en = fin + buscar(ventana, marcador)? + TRAS_MARCADOR;
    let cota = f64::from_le_bytes(d.get(cota_en..cota_en + 8)?.try_into().ok()?);
    if !cota.is_finite() || cota.abs() > MAX_COTA_PIES {
        return None;
    }
    let copia = d.get(cota_en.checked_sub(ANTES_DE_LA_COTA)?..cota_en + 8)?;
    let despues = d.get(cota_en + 8..(cota_en + 8 + BUSCAR_MARCADOR).min(d.len()))?;
    buscar(despues, copia)?;
    Some(Nivel {
        id,
        nombre,
        cota_pies: cota,
        cota_m: cota * 0.3048,
    })
}

/// `BuiltInCategory.OST_Levels` de la API publica de Revit.
pub const OST_LEVELS: i64 = -2_000_240;

/// Lo que se junta de todas las particiones antes de decidir.
#[derive(Debug, Default)]
pub struct Busqueda {
    candidatos: Vec<Nivel>,
    ids_de_nivel: BTreeSet<u32>,
}

impl Busqueda {
    /// Los bloques cuyo dueno es un nivel, sin repetir.
    pub fn niveles(self) -> Vec<Nivel> {
        let ids = self.ids_de_nivel;
        self.candidatos
            .into_iter()
            .filter(|n| ids.contains(&n.id))
            .collect()
    }
}

/// Los ElementId de los registros de categoria `OST_Levels`.
fn ids_de_nivel(d: &[u8], ancho_id: usize, ids: &mut BTreeSet<u32>) {
    let cat = OST_LEVELS.to_le_bytes();
    let atras = if ancho_id == 4 { 0x0e } else { 0x12 };
    let mut i = 0;
    while let Some(r) = d.get(i..).and_then(|x| buscar(x, &cat)) {
        let p = i + r;
        if let Some(q) = p.checked_sub(atras) {
            let id = if ancho_id == 4 {
                u32_en(d, q).map(u64::from)
            } else {
                u64_en(d, q)
            };
            if let Some(id) = id.and_then(|x| u32::try_from(x).ok()) {
                ids.insert(id);
            }
        }
        i = p + 1;
    }
}

/// Busca los bloques de nivel (y los registros de nivel) en una particion descomprimida.
pub fn buscar_en(
    d: &[u8],
    version: u32,
    etiqueta_plane: u16,
    declarados: &BTreeSet<u32>,
    busqueda: &mut Busqueda,
) {
    let (ancho_id, largo_corrida) = if version <= 2023 { (4, 28) } else { (8, 56) };
    ids_de_nivel(d, ancho_id, &mut busqueda.ids_de_nivel);
    let salida = &mut busqueda.candidatos;
    let mut marcador = [5u8, 0, 0, 0, 0, 0];
    marcador[4..].copy_from_slice(&etiqueta_plane.to_le_bytes());
    let mut i = 0usize;
    while i < d.len() {
        let Some(r) = d[i..].iter().position(|&b| b == 0xFF) else {
            break;
        };
        let ini = i + r;
        let largo = d[ini..].iter().take_while(|&&b| b == 0xFF).count();
        if largo == largo_corrida
            && let Some(n) = bloque(d, ini, largo_corrida, ancho_id, &marcador, declarados)
            && !salida.iter().any(|x| x.id == n.id)
        {
            salida.push(n);
        }
        i = ini + largo;
    }
}
