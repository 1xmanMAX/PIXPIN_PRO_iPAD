//! **El tipo que se sugiere para cada columna importada**
//! (`DetectorDeTipos.kt`, §8.4): se mira el 95 % de las celdas no vacias,
//! en este orden: numero, fecha, casilla, URL, correo, seleccion (≤ 30
//! valores distintos que se repiten), multiple (listas «a, b» con ≤ 30
//! elementos distintos que se repiten) o texto. La primera columna es el
//! titulo. Con mas de [`MUESTRA`] filas solo mira una muestra repartida; los
//! recuentos de seleccion si usan la columna entera.

use std::collections::HashSet;

use crate::conversion::sin_acentos;
use crate::modelo::TipoProp;

use super::lector_de_celdas::{LectorDeCeldas, OrdenFecha};
use super::{en_blanco, es_espacio_java, largo};

pub const UMBRAL: f64 = 0.95;
pub const MAX_OPCIONES: usize = 30;
pub const MUESTRA: usize = 2_000;

pub fn sugerir(
    cabeceras: &[String],
    filas: &[Vec<String>],
    decimal: char,
    orden: OrdenFecha,
) -> Vec<TipoProp> {
    (0..cabeceras.len())
        .map(|c| {
            if c == 0 {
                TipoProp::Titulo
            } else {
                let celdas: Vec<&str> = filas
                    .iter()
                    .map(|f| f.get(c).map(String::as_str).unwrap_or(""))
                    .collect();
                tipo_de(&celdas, decimal, orden)
            }
        })
        .collect()
}

pub fn tipo_de(celdas: &[&str], decimal: char, orden: OrdenFecha) -> TipoProp {
    let llenas: Vec<&str> = celdas.iter().copied().filter(|s| !en_blanco(s)).collect();
    if llenas.is_empty() {
        return TipoProp::Texto;
    }
    let muestra: Vec<&str> = if llenas.len() <= MUESTRA {
        llenas.clone()
    } else {
        (0..MUESTRA)
            .map(|i| llenas[i * llenas.len() / MUESTRA])
            .collect()
    };
    let lector = LectorDeCeldas::para_columna(&muestra, decimal, orden);
    let cuadra = |f: &dyn Fn(&str) -> bool| {
        muestra.iter().filter(|s| f(s)).count() as f64 >= UMBRAL * muestra.len() as f64
    };
    if cuadra(&|s| lector.numero(s).is_some()) {
        TipoProp::Numero
    } else if cuadra(&|s| lector.fecha_o_rango(s).is_some()) {
        TipoProp::Fecha
    } else if cuadra(&|s| lector.si_no(s).is_some()) {
        TipoProp::Casilla
    } else if cuadra(&|s| lector.es_url(s)) {
        TipoProp::Url
    } else if cuadra(&|s| lector.es_correo(s)) {
        TipoProp::Correo
    } else if es_multiple(&llenas) && {
        // Listas «a, b» cuyos elementos son menos que las combinaciones:
        // multiple antes que seleccion.
        let elementos: HashSet<String> = llenas
            .iter()
            .flat_map(|s| elementos_de(s))
            .map(|e| clave(&e))
            .collect();
        let enteras: HashSet<String> = llenas.iter().map(|s| clave(s)).collect();
        elementos.len() < enteras.len()
    } {
        TipoProp::Multi
    } else if es_seleccion(&llenas) {
        TipoProp::Seleccion
    } else if es_multiple(&llenas) {
        TipoProp::Multi
    } else {
        TipoProp::Texto
    }
}

/// ≤ 30 valores distintos, cortos, y que se repiten.
pub fn es_seleccion(llenas: &[&str]) -> bool {
    if llenas.len() < 2 || llenas.iter().any(|s| largo(s) > 60 || s.contains('\n')) {
        return false;
    }
    let distintos: HashSet<String> = llenas.iter().map(|s| clave(s)).collect();
    distintos.len() <= MAX_OPCIONES && llenas.len() >= 2 * distintos.len()
}

/// Listas separadas por comas o punto y coma en al menos un 30 % de las
/// celdas, con elementos que se repiten.
pub fn es_multiple(llenas: &[&str]) -> bool {
    let con_lista = llenas
        .iter()
        .filter(|s| s.contains(',') || s.contains(';'))
        .count();
    if (con_lista as f64) < llenas.len() as f64 * 0.3 {
        return false;
    }
    let elementos: Vec<String> = llenas.iter().flat_map(|s| elementos_de(s)).collect();
    if elementos.iter().any(|e| largo(e) > 40) {
        return false;
    }
    let distintos: HashSet<String> = elementos.iter().map(|e| clave(e)).collect();
    (1..=MAX_OPCIONES).contains(&distintos.len()) && elementos.len() >= 2 * distintos.len()
}

pub fn elementos_de(s: &str) -> Vec<String> {
    s.split([',', ';'])
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .map(str::to_string)
        .collect()
}

/// Para agrupar valores iguales: sin tildes, sin mayusculas y sin espacios
/// de mas.
pub fn clave(s: &str) -> String {
    let t = sin_acentos(s.trim());
    let mut out = String::with_capacity(t.len());
    let mut antes = false;
    for c in t.chars() {
        if es_espacio_java(c) {
            if !antes {
                out.push(' ');
            }
            antes = true;
        } else {
            out.push(c);
            antes = false;
        }
    }
    out
}
