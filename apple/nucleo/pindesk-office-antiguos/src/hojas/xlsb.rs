//! **Excel binario (`.xlsb`)** a [`LibroPlano`] (Android `LectorXlsb.kt`).
//! Es un ZIP como el `.xlsx`, pero cada parte es una secuencia de registros
//! BIFF12 en vez de XML. Lector propio a partir de la especificacion publica
//! [MS-XLSB]: las hojas del libro (`BrtBundleSh`) y sus relaciones, las
//! cadenas compartidas (`BrtSSTItem`), los estilos (formatos de numero,
//! letras, rellenos, bordes, alineacion) y, de cada hoja, sus celdas con su
//! valor —el de las formulas, **el ultimo que guardo Excel**: las formulas de
//! BIFF12 vienen compiladas y no se reescriben—, anchos, altos, unidas y lo
//! oculto.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use super::ods::MAX_CELDAS;
use super::{CeldaDeHoja, ColorDeHoja, EstiloDeHoja, HojaPlana, Letra, LibroPlano, Rango, Valor};
use crate::Motivo;
use crate::bytes::{i16a, i32a, i64a, u8a, u16a};
use crate::zipeo::Zip;

struct Registro {
    tipo: u32,
    ini: i64,
    largo: i64,
}

/// Los registros de `b`: tipo (1-2 bytes de 7 bits) y tamano (1-4 bytes de
/// 7 bits).
fn registros(b: &[u8]) -> Vec<Registro> {
    let mut l = Vec::new();
    let mut o = 0usize;
    while o < b.len() {
        let mut tipo = 0u32;
        let mut k = 0;
        while k < 2 && o < b.len() {
            let v = b[o];
            o += 1;
            tipo |= u32::from(v & 0x7F) << (7 * k);
            k += 1;
            if v & 0x80 == 0 {
                break;
            }
        }
        let mut largo = 0u32;
        k = 0;
        while k < 4 && o < b.len() {
            let v = b[o];
            o += 1;
            largo |= u32::from(v & 0x7F) << (7 * k);
            k += 1;
            if v & 0x80 == 0 {
                break;
            }
        }
        let largo = largo as usize;
        if o + largo > b.len() {
            break;
        }
        l.push(Registro {
            tipo,
            ini: o as i64,
            largo: largo as i64,
        });
        o += largo;
    }
    l
}

/// Una `XLWideString` en `o`: el texto y donde acaba.
fn cadena(b: &[u8], o: i64) -> (String, i64) {
    let n = i64::from(i32a(b, o));
    if n < 0 || o + 4 + 2 * n > b.len() as i64 {
        return (String::new(), o + 4);
    }
    let u: Vec<u16> = (0..n).map(|k| u16a(b, o + 4 + 2 * k) as u16).collect();
    (String::from_utf16_lossy(&u), o + 4 + 2 * n)
}

fn rk(v: i32) -> f64 {
    let d = if v & 2 != 0 {
        f64::from(v >> 2)
    } else {
        f64::from_bits((u64::from(v as u32 & 0xFFFF_FFFC)) << 32)
    };
    if v & 1 != 0 { d / 100.0 } else { d }
}

fn color_de(b: &[u8], o: i64) -> Option<ColorDeHoja> {
    if o + 8 > b.len() as i64 {
        return None;
    }
    let tipo = u8a(b, o) >> 1;
    let indice = u8a(b, o + 1) as u32;
    let tono = f64::from(i16a(b, o + 2)) / 32767.0;
    let rgb =
        ((u8a(b, o + 4) as u32) << 16) | ((u8a(b, o + 5) as u32) << 8) | (u8a(b, o + 6) as u32);
    let t = (tono * 1000.0).round() / 1000.0;
    match tipo {
        1 if indice != 64 && indice != 65 => Some(ColorDeHoja {
            indice: Some(indice),
            ..Default::default()
        }),
        2 => Some(ColorDeHoja::de_rgb(rgb)),
        3 => Some(ColorDeHoja {
            tema: Some(indice),
            tono: t,
            ..Default::default()
        }),
        _ => None,
    }
}

/// `i` si es un indice valido de una lista de `n`.
fn indice(n: usize, i: i32) -> Option<usize> {
    usize::try_from(i).ok().filter(|&i| i < n)
}

/// Los formatos de numero que Excel no escribe porque los trae de serie.
fn formato_integrado(id: i32) -> Option<&'static str> {
    Some(match id {
        1 => "0",
        2 => "0.00",
        3 => "#,##0",
        4 => "#,##0.00",
        9 => "0%",
        10 => "0.00%",
        11 => "0.00E+00",
        12 => "# ?/?",
        13 => "# ??/??",
        14 => "mm-dd-yy",
        15 => "d-mmm-yy",
        16 => "d-mmm",
        17 => "mmm-yy",
        18 => "h:mm AM/PM",
        19 => "h:mm:ss AM/PM",
        20 => "h:mm",
        21 => "h:mm:ss",
        22 => "m/d/yy h:mm",
        37 => "#,##0 ;(#,##0)",
        38 => "#,##0 ;[Red](#,##0)",
        39 => "#,##0.00;(#,##0.00)",
        40 => "#,##0.00;[Red](#,##0.00)",
        45 => "mm:ss",
        46 => "[h]:mm:ss",
        47 => "mmss.0",
        48 => "##0.0E+0",
        49 => "@",
        _ => return None,
    })
}

fn error(v: i32) -> &'static str {
    match v {
        0x00 => "#NULL!",
        0x07 => "#DIV/0!",
        0x0F => "#VALUE!",
        0x17 => "#REF!",
        0x1D => "#NAME?",
        0x24 => "#NUM!",
        0x2B => "#GETTING_DATA",
        _ => "#N/A",
    }
}

/// Los destinos de las relaciones de `xl/_rels/workbook.bin.rels`.
fn destinos(rels: &[u8]) -> HashMap<String, String> {
    let mut m = HashMap::new();
    if let Some(raiz) = pindesk_docs::xml::leer(&String::from_utf8_lossy(rels)) {
        for r in raiz.descendientes("Relationship") {
            let id = r.atributo("Id");
            let t = r.atributo("Target");
            if id.is_empty() || t.is_empty() {
                continue;
            }
            let ruta = match t.strip_prefix('/') {
                Some(x) => x.to_string(),
                None => format!("xl/{t}"),
            };
            m.insert(id.to_string(), ruta);
        }
    }
    m
}

/// **El `.xlsb` entero como [`LibroPlano`]**, mas el tema (`theme1.xml`)
/// para que la copia saque los mismos colores.
pub(crate) fn libro(z: &mut Zip) -> Result<(LibroPlano, Option<Vec<u8>>), Motivo> {
    let libro = z.parte("xl/workbook.bin")?.ok_or(Motivo::Danado)?;
    let destinos = destinos(&z.parte("xl/_rels/workbook.bin.rels")?.unwrap_or_default());
    let mut de1904 = false;
    struct Hoja {
        nombre: String,
        ruta: String,
        oculta: bool,
    }
    let mut hojas = Vec::new();
    for r in registros(&libro) {
        match r.tipo {
            0x99 if r.largo >= 4 => de1904 = i32a(&libro, r.ini) & 1 != 0,
            0x9C => {
                let estado = i32a(&libro, r.ini);
                let (rid, o) = cadena(&libro, r.ini + 8);
                let (nombre, _) = cadena(&libro, o);
                if let Some(ruta) = destinos.get(&rid) {
                    hojas.push(Hoja {
                        nombre,
                        ruta: ruta.clone(),
                        oculta: estado != 0,
                    });
                }
            }
            _ => {}
        }
    }
    let mut compartidas = Vec::new();
    if let Some(s) = z.parte("xl/sharedStrings.bin")? {
        for r in registros(&s) {
            if r.tipo == 0x13 {
                compartidas.push(cadena(&s, r.ini + 1).0);
            }
        }
    }
    // Estilos: formatos, letras, rellenos, bordes y los XF de celda.
    let mut codigos: HashMap<i32, String> = HashMap::new();
    let mut letras: Vec<Letra> = Vec::new();
    let mut rellenos: Vec<Option<ColorDeHoja>> = Vec::new();
    let mut bordes: Vec<u8> = Vec::new();
    let mut xfs: Vec<EstiloDeHoja> = Vec::new();
    if let Some(s) = z.parte("xl/styles.bin")? {
        let mut en_celdas = false;
        for r in registros(&s) {
            let o = r.ini;
            match r.tipo {
                0x2C if r.largo >= 6 => {
                    codigos.insert(u16a(&s, o), cadena(&s, o + 2).0);
                }
                0x2B if r.largo >= 25 => {
                    let grbit = u16a(&s, o + 2);
                    let nombre = cadena(&s, o + 21).0;
                    letras.push(Letra {
                        nombre: (!nombre.trim().is_empty()).then_some(nombre),
                        tamano: Some(f64::from(u16a(&s, o)) / 20.0),
                        negrita: u16a(&s, o + 4) >= 600,
                        cursiva: grbit & 2 != 0,
                        tachado: grbit & 8 != 0,
                        subrayado: u8a(&s, o + 8) != 0,
                        color: color_de(&s, o + 12),
                    });
                }
                0x2D if r.largo >= 12 => {
                    rellenos.push(if i32a(&s, o) == 1 {
                        color_de(&s, o + 4)
                    } else {
                        None
                    });
                }
                0x2E if r.largo >= 41 => {
                    // Arriba, abajo, izquierda, derecha: 10 bytes cada uno (estilo, nada, color).
                    let mut m = 0u8;
                    for (desp, bit) in [(1, 4u8), (11, 8), (21, 1), (31, 2)] {
                        if u8a(&s, o + desp) != 0 {
                            m |= bit;
                        }
                    }
                    bordes.push(m);
                }
                0x269 => en_celdas = true,
                0x26A => en_celdas = false,
                0x2F if en_celdas && r.largo >= 14 => {
                    let fmt = u16a(&s, o + 2);
                    let banderas = u16a(&s, o + 12);
                    let codigo = codigos
                        .get(&fmt)
                        .cloned()
                        .or_else(|| formato_integrado(fmt).map(str::to_string));
                    xfs.push(EstiloDeHoja {
                        letra: indice(letras.len(), u16a(&s, o + 4)).map(|i| letras[i].clone()),
                        relleno: indice(rellenos.len(), u16a(&s, o + 6)).and_then(|i| rellenos[i]),
                        bordes: indice(bordes.len(), u16a(&s, o + 8)).map_or(0, |i| bordes[i]),
                        horizontal: match banderas & 7 {
                            1 => Some("left"),
                            2 | 6 => Some("center"),
                            3 => Some("right"),
                            5 => Some("justify"),
                            _ => None,
                        },
                        vertical: match (banderas >> 3) & 7 {
                            0 => Some("top"),
                            1 => Some("center"),
                            _ => None,
                        },
                        ajustar: banderas & 0x40 != 0,
                        formato: codigo,
                    });
                }
                _ => {}
            }
        }
    }
    let letra_base = letras.first().cloned().unwrap_or_default();
    // La letra igual a la de por defecto no hace falta repetirla en cada estilo.
    let estilos: Vec<Arc<EstiloDeHoja>> = xfs
        .into_iter()
        .map(|mut e| {
            if e.letra.as_ref() == Some(&letra_base) {
                e.letra = None;
            }
            Arc::new(e)
        })
        .collect();
    let ninguno = Arc::new(EstiloDeHoja::default());
    let mut total = 0usize;
    let mut resultado = Vec::new();
    for h in hojas {
        let Some(b) = z.parte(&h.ruta)? else {
            continue;
        };
        let mut celdas = Vec::new();
        let mut anchos = BTreeMap::new();
        let mut ocultas = BTreeSet::new();
        let mut altos = BTreeMap::new();
        let mut filas_ocultas = BTreeSet::new();
        let mut unidas = Vec::new();
        let mut ancho_por_defecto = None;
        let mut fila: i32 = 0;
        for r in registros(&b) {
            let o = r.ini;
            match r.tipo {
                0x00 if r.largo >= 12 => {
                    fila = i32a(&b, o);
                    let alto = u16a(&b, o + 8);
                    let banderas = if r.largo >= 14 { u16a(&b, o + 12) } else { 0 };
                    if let Ok(f) = u32::try_from(fila) {
                        if banderas & 0x20 != 0 && (1..=8000).contains(&alto) {
                            altos.insert(f, f64::from(alto) / 20.0);
                        }
                        if banderas & 0x10 != 0 {
                            filas_ocultas.insert(f);
                        }
                    }
                }
                0x1E5 if r.largo >= 4 => {
                    let v = i32a(&b, o);
                    if v > 0 {
                        ancho_por_defecto = Some(f64::from(v) / 256.0);
                    }
                }
                0x3C if r.largo >= 18 => {
                    let c0 = i32a(&b, o).max(0);
                    let c1 = i32a(&b, o + 4).min(c0.saturating_add(1000)).min(16383);
                    let ancho = f64::from(i32a(&b, o + 8)) / 256.0;
                    let oculta = u16a(&b, o + 16) & 1 != 0;
                    for c in c0..=c1 {
                        if ancho > 0.0 {
                            anchos.insert(c as u32, ancho);
                        }
                        if oculta {
                            ocultas.insert(c as u32);
                        }
                    }
                }
                0xB0 if r.largo >= 16 => {
                    let v = [
                        i32a(&b, o),
                        i32a(&b, o + 8),
                        i32a(&b, o + 4),
                        i32a(&b, o + 12),
                    ];
                    if v.iter().all(|&x| x >= 0) {
                        unidas.push(Rango {
                            fila0: v[0] as u32,
                            col0: v[1] as u32,
                            fila1: v[2] as u32,
                            col1: v[3] as u32,
                        });
                    }
                }
                1..=11 if r.largo >= 8 => {
                    let col = i32a(&b, o);
                    let est = usize::try_from(i32a(&b, o + 4) & 0xFF_FFFF)
                        .ok()
                        .and_then(|i| estilos.get(i))
                        .cloned()
                        .unwrap_or_else(|| ninguno.clone());
                    let v = o + 8;
                    let valor = match r.tipo {
                        1 => (!est.es_ninguno()).then_some(Valor::Vacia),
                        2 if r.largo >= 12 => Some(Valor::Numero(rk(i32a(&b, v)))),
                        5 | 9 if r.largo >= 16 => {
                            Some(Valor::Numero(f64::from_bits(i64a(&b, v) as u64)))
                        }
                        6 | 8 => Some(Valor::Texto(cadena(&b, v).0)),
                        7 => usize::try_from(i32a(&b, v))
                            .ok()
                            .and_then(|i| compartidas.get(i))
                            .map(|t| Valor::Texto(t.clone())),
                        4 | 10 => Some(Valor::Logico(u8a(&b, v) != 0)),
                        3 | 11 => Some(Valor::Error(error(u8a(&b, v)).to_string())),
                        _ => None,
                    };
                    if let Some(valor) = valor
                        && (0..1_048_576).contains(&fila)
                        && (0..16384).contains(&col)
                    {
                        celdas.push(CeldaDeHoja {
                            fila: fila as u32,
                            col: col as u32,
                            valor,
                            estilo: est,
                            formula: None,
                        });
                        total += 1;
                        if total > MAX_CELDAS {
                            return Err(Motivo::Grande);
                        }
                    }
                }
                _ => {}
            }
        }
        resultado.push(HojaPlana {
            nombre: h.nombre,
            celdas,
            anchos,
            altos,
            unidas,
            ocultas,
            filas_ocultas,
            ancho_por_defecto,
            oculta: h.oculta,
        });
    }
    if resultado.is_empty() {
        return Err(Motivo::Danado);
    }
    let tema = z.parte("xl/theme/theme1.xml")?;
    Ok((
        LibroPlano {
            hojas: resultado,
            de1904,
            letra_por_defecto: letra_base,
        },
        tema,
    ))
}
