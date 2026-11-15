//! Campos personalizados: valores, listas de valores, codigos de esquema y alias.

use std::collections::HashMap;

use crate::bytes::{f64_en, i32_en, trozo, u16_en, u32_en};
use crate::cfb::{Carpeta, Compuesto};
use crate::modelo::{Alias, Campo, Duracion, Entidad, Valor};
use crate::texto;

use super::bloques::{Fijos, Variables};
use super::campos::{self, Familia, Pers};
use super::props::Props;
use super::registro::{Contexto, Dato, Registro};
use super::tipos;

/// Tope de pasos al subir por los padres de un valor de lista.
const MAX_PADRES: usize = 64;

#[derive(Debug, Clone)]
struct ValorLista {
    valor: Valor,
    padre: i32,
}

/// Todas las listas de valores del archivo (carpeta «TBkndOutlCode»).
#[derive(Debug, Default)]
pub struct Listas {
    valores: HashMap<i32, ValorLista>,
    por_guid: HashMap<[u8; 16], i32>,
}

impl Listas {
    pub fn leer(cfb: &Compuesto, carpeta: Option<Carpeta>, ctx: &Contexto) -> Listas {
        let mut l = Listas::default();
        let Some(dir) = carpeta else { return l };
        let mpp9 = ctx.ver == 9;
        let var = Variables::leer(
            &cfb.flujo_o_vacio(Some(dir), "VarMeta"),
            cfb.flujo_o_vacio(Some(dir), "Var2Data"),
            mpp9,
        );
        let fijos = Fijos::leer(
            cfb.flujo_o_vacio(Some(dir), "FixedMeta"),
            10,
            cfb.flujo_o_vacio(Some(dir), "FixedData"),
        );
        let fijos2 = Fijos::leer(
            cfb.flujo_o_vacio(Some(dir), "Fixed2Meta"),
            10,
            cfb.flujo_o_vacio(Some(dir), "Fixed2Data"),
        );
        let clave = if mpp9 { 1 } else { 22 };
        for i in 0..fijos.cantidad() {
            if fijos.indicadores(i) & 0x06 != 0 {
                continue;
            }
            let Some(r) = fijos.registro(i) else { continue };
            let Some(uid) = u16_en(r, 4).map(i32::from) else {
                continue;
            };
            let padre = u16_en(r, if ctx.v2013() { 10 } else { 8 }).unwrap_or(0) as i32;
            let Some(dato) = var.bloque(uid, clave) else {
                continue;
            };
            let r2 = if mpp9 { None } else { fijos2.registro(i) };
            let tipo = r2
                .and_then(|r2| u16_en(r2, if ctx.v2013() { 16 } else { 32 }))
                .unwrap_or(21);
            let valor = match tipo {
                4 | 27 => tipos::fecha_hora(trozo(dato, 0, 4)).map(Valor::Fecha),
                6 => i32_en(dato, 0).and_then(|d| {
                    let u = u16_en(dato, 4)
                        .and_then(|c| tipos::unidad(c).0)
                        .unwrap_or(ctx.unidad);
                    tipos::duracion(d, u, &ctx.conv).map(Valor::Duracion)
                }),
                9 => f64_en(dato, 0).map(|v| Valor::Costo(v / 100.0)),
                15 => f64_en(dato, 0).map(Valor::Numero),
                _ => Some(Valor::Texto(texto::utf16(dato))),
            };
            let Some(valor) = valor else { continue };
            if let Some(g) = r2.and_then(|r2| r2.get(..16)) {
                let mut guid = [0u8; 16];
                guid.copy_from_slice(g);
                if guid != [0u8; 16] {
                    l.por_guid.entry(guid).or_insert(uid);
                }
            }
            l.valores.entry(uid).or_insert(ValorLista { valor, padre });
        }
        l
    }

    /// El valor al que apunta una referencia (marca 0x0701 / 0x0401, ID unico y GUID).
    fn referido(&self, b: &[u8]) -> Option<&Valor> {
        let uid = i32_en(b, 2)?;
        if let Some(v) = self.valores.get(&uid) {
            return Some(&v.valor);
        }
        let mut guid = [0u8; 16];
        guid.copy_from_slice(b.get(6..22)?);
        self.por_guid
            .get(&guid)
            .and_then(|u| self.valores.get(u))
            .map(|v| &v.valor)
    }

    fn texto_de(&self, uid: i32) -> Option<String> {
        match &self.valores.get(&uid)?.valor {
            Valor::Texto(s) => Some(s.clone()),
            Valor::Numero(n) => Some(n.to_string()),
            _ => None,
        }
    }

    /// El texto de un codigo de esquema jerarquico: el valor precedido por sus padres, con puntos.
    fn ruta(&self, uid: i32) -> Option<String> {
        let mut partes = vec![self.texto_de(uid)?];
        let mut actual = uid;
        for _ in 0..MAX_PADRES {
            let padre = self.valores.get(&actual)?.padre;
            if padre == 0 || padre == actual {
                break;
            }
            match self.texto_de(padre) {
                Some(t) => partes.push(t),
                None => break,
            }
            actual = padre;
        }
        partes.reverse();
        Some(partes.join("."))
    }
}

/// Si un bloque variable es una referencia a un valor de lista.
fn es_referencia(b: &[u8]) -> bool {
    matches!(u16_en(b, 0), Some(0x0701) | Some(0x0401))
}

fn orden(f: Familia) -> u8 {
    match f {
        Familia::Texto => 0,
        Familia::Numero => 1,
        Familia::Fecha => 2,
        Familia::Comienzo => 3,
        Familia::Fin => 4,
        Familia::Costo => 5,
        Familia::Duracion => 6,
        Familia::Marca => 7,
        Familia::Codigo | Familia::IndiceCodigo => 8,
    }
}

/// Los campos personalizados con valor de un registro. `marca(n)`: el bit de la Marca n en el meta.
pub fn leer(reg: &Registro, e: Entidad, listas: &Listas, marca: &dyn Fn(u8) -> bool) -> Vec<Campo> {
    let mut salida: Vec<(u8, u8, Campo)> = Vec::new();
    for c in campos::tabla_de(e) {
        let Pers::P(fam, n) = c.4 else { continue };
        let valor = match fam {
            Familia::Marca => marca(n).then_some(Valor::SiNo(true)),
            Familia::Codigo => None,
            Familia::IndiceCodigo => codigo(reg, c.0, listas).map(Valor::Texto),
            Familia::Texto => match reg.dato(c.0) {
                Some(Dato::Var(b)) => {
                    let de_lista = (es_referencia(b) && b.len() >= 22)
                        .then(|| listas.referido(b))
                        .flatten();
                    match de_lista {
                        Some(Valor::Texto(s)) => texto::no_vacio(s.clone()),
                        Some(_) => None,
                        None => texto::no_vacio(texto::utf16(b)),
                    }
                    .map(Valor::Texto)
                }
                _ => None,
            },
            Familia::Numero => match reg.dato(c.0) {
                Some(Dato::Var(b)) if es_referencia(b) && b.len() >= 22 => match listas.referido(b)
                {
                    Some(Valor::Numero(v)) => Some(*v),
                    _ => None,
                },
                Some(Dato::Var(b)) | Some(Dato::Fijo(b)) => f64_en(b, 0),
                None => None,
            }
            .filter(|v| *v != 0.0)
            .map(Valor::Numero),
            Familia::Costo => reg.moneda(c.0).filter(|v| *v != 0.0).map(Valor::Costo),
            Familia::Fecha | Familia::Comienzo | Familia::Fin => match reg.dato(c.0) {
                // Cuatro bytes con la marca: una fecha sola en el offset 2, sin lista.
                Some(Dato::Var(b)) if es_referencia(b) && b.len() == 4 => {
                    u16_en(b, 2).and_then(tipos::fecha).map(|f| f.a_las(0))
                }
                Some(Dato::Var(b)) if es_referencia(b) && b.len() >= 22 => match listas.referido(b)
                {
                    Some(Valor::Fecha(f)) => Some(*f),
                    _ => None,
                },
                _ => reg.fecha(c.0),
            }
            .map(Valor::Fecha),
            Familia::Duracion => {
                // Sin campo de unidad, las duraciones personalizadas van en horas.
                let d: Option<Duracion> = match reg.dato(c.0) {
                    Some(Dato::Var(_)) | Some(Dato::Fijo(_)) => reg.duracion(c.0, c.2),
                    None => None,
                };
                d.filter(|d| d.valor != 0.0).map(Valor::Duracion)
            }
        };
        if let Some(valor) = valor {
            salida.push((
                orden(fam),
                n,
                Campo {
                    nombre: fam.nombre(n),
                    valor,
                },
            ));
        }
    }
    salida.sort_by_key(|x| (x.0, x.1));
    // Una misma tarea no trae dos veces el mismo campo.
    salida.dedup_by(|a, b| a.0 == b.0 && a.1 == b.1);
    salida.into_iter().map(|x| x.2).collect()
}

/// El texto de un codigo de esquema a partir de su campo indice.
fn codigo(reg: &Registro, id_indice: u16, listas: &Listas) -> Option<String> {
    if reg.ctx.ver == 9 {
        // MPP9: un entero con el ID unico del valor.
        let uid = reg.i32(id_indice).filter(|u| *u > 0)?;
        return texto::no_vacio(listas.texto_de(uid)?);
    }
    let b = reg.bytes(id_indice)?;
    let marca = u16_en(b, 0)?;
    let mut uid = i32_en(b, 2)?;
    if !listas.valores.contains_key(&uid) {
        let mut guid = [0u8; 16];
        guid.copy_from_slice(b.get(6..22)?);
        uid = *listas.por_guid.get(&guid)?;
    }
    let t = if marca >> 8 == 0x07 {
        listas.ruta(uid)
    } else {
        listas.texto_de(uid)
    };
    texto::no_vacio(t?)
}

/// Alias de MPP12/MPP14: en el «Props» de cada tabla, clave 71303169.
pub fn alias_de_tabla(props: &Props, salida: &mut Vec<Alias>) {
    let Some(b) = props.bytes(71_303_169) else {
        return;
    };
    let n = (u32_en(b, 8).unwrap_or(0) as usize).min(b.len() / 8);
    let mut vistos: HashMap<(Entidad, String), usize> = HashMap::new();
    for i in 0..n {
        let (Some(id), Some(off)) = (u32_en(b, 12 + 8 * i), u32_en(b, 16 + 8 * i)) else {
            break;
        };
        let Some((entidad, campo)) = campos::nombre_personalizado(id) else {
            continue;
        };
        let Some(alias) = texto::no_vacio(texto::utf16(trozo(
            b,
            (off as usize).saturating_add(4),
            usize::MAX,
        ))) else {
            continue;
        };
        poner_alias(
            salida,
            &mut vistos,
            Alias {
                entidad,
                campo,
                alias,
            },
        );
    }
}

fn poner_alias(salida: &mut Vec<Alias>, vistos: &mut HashMap<(Entidad, String), usize>, a: Alias) {
    // Si un campo aparece dos veces, vale el ultimo.
    match vistos.get(&(a.entidad, a.campo.clone())) {
        Some(&i) => salida[i] = a,
        None => {
            vistos.insert((a.entidad, a.campo.clone()), salida.len());
            salida.push(a);
        }
    }
}

/// Alias de MPP9: cadenas en un orden fijo dentro del «Props» del proyecto.
pub fn alias_mpp9(props: &Props, salida: &mut Vec<Alias>) {
    use Familia::*;
    // (primer indice, paso, familia, primer numero, cuantos)
    const TAREAS: &[(usize, usize, Familia, u8, u8)] = &[
        (118, 1, Texto, 1, 10),
        (128, 2, Comienzo, 1, 10),
        (129, 2, Fin, 1, 10),
        (149, 1, Numero, 1, 10),
        (159, 2, Duracion, 1, 10),
        (184, 1, Fecha, 1, 10),
        (194, 1, Texto, 11, 20),
        (214, 1, Numero, 11, 10),
        (227, 1, Codigo, 1, 10),
        (237, 1, Marca, 1, 20),
        (278, 1, Costo, 1, 10),
    ];
    const RECURSOS: &[(usize, usize, Familia, u8, u8)] = &[
        (52, 1, Texto, 1, 30),
        (82, 1, Comienzo, 1, 10),
        (92, 1, Fin, 1, 10),
        (102, 1, Numero, 1, 20),
        (122, 1, Duracion, 1, 10),
        (145, 1, Fecha, 1, 10),
        (155, 1, Codigo, 1, 10),
        (165, 1, Marca, 10, 1),
        (166, 1, Marca, 1, 9),
        (175, 1, Marca, 11, 10),
        (207, 1, Costo, 1, 10),
    ];
    for (clave, entidad, tabla) in [
        (1_048_577u32, Entidad::Tarea, TAREAS),
        (1_048_578, Entidad::Recurso, RECURSOS),
    ] {
        let Some(b) = props.bytes(clave) else {
            continue;
        };
        // Las cadenas van seguidas, cada una con su terminador.
        let mut cadenas: Vec<String> = Vec::new();
        let mut actual: Vec<u16> = Vec::new();
        for par in b.chunks_exact(2) {
            let u = u16::from_le_bytes([par[0], par[1]]);
            if u == 0 {
                cadenas.push(String::from_utf16_lossy(&actual));
                actual.clear();
                if cadenas.len() > 400 {
                    break;
                }
            } else {
                actual.push(u);
            }
        }
        for &(ini, paso, fam, n0, cuantos) in tabla {
            for k in 0..cuantos {
                if let Some(a) = cadenas
                    .get(ini + k as usize * paso)
                    .filter(|a| !a.trim().is_empty())
                {
                    salida.push(Alias {
                        entidad,
                        campo: fam.nombre(n0 + k),
                        alias: a.clone(),
                    });
                }
            }
        }
    }
}
