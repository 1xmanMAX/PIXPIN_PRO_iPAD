//! **ID automatico** (tipo ID, §3, y decision 4; `IdsAutomaticos.kt`).
//!
//! - Al crear una fila se le da `max(n visto) + 1` ([`siguiente`]).
//! - Dos aparatos sin conexion pueden dar el mismo numero: [`duplicados`]
//!   los encuentra y [`renumerar`] prepara «Renumerar»: **la fila mas
//!   antigua conserva el numero** (marca de creacion en ms, el aparato y el
//!   id) y las mas nuevas reciben `max + 1`, `max + 2`… por antiguedad.
//!   Nunca se renumera sola.

use std::collections::BTreeMap;

use crate::modelo::{ConfigProp, Fila, IdBase, IdFila, IdProp, Valor};
use crate::servicios::Operacion;

pub fn numero(f: &Fila, prop: &IdProp) -> Option<i64> {
    match f.valores.get(prop) {
        Some(Valor::Ident(n)) => Some(*n),
        _ => None,
    }
}

pub fn siguiente<'a>(filas: impl IntoIterator<Item = &'a Fila>, prop: &IdProp) -> i64 {
    filas
        .into_iter()
        .filter_map(|f| numero(f, prop))
        .max()
        .unwrap_or(0)
        + 1
}

/// Numeros repetidos y sus filas, de la mas antigua a la mas nueva.
pub fn duplicados<'a>(
    filas: impl IntoIterator<Item = &'a Fila>,
    prop: &IdProp,
) -> BTreeMap<i64, Vec<&'a Fila>> {
    let mut m: BTreeMap<i64, Vec<&'a Fila>> = BTreeMap::new();
    for f in filas {
        if let Some(n) = numero(f, prop) {
            m.entry(n).or_default().push(f);
        }
    }
    m.retain(|_, l| l.len() > 1);
    for l in m.values_mut() {
        l.sort_by(|a, b| Fila::por_antiguedad(a, b));
    }
    m
}

/// Las filas con el numero repetido que no son la mas antigua.
pub fn a_renumerar<'a>(filas: impl IntoIterator<Item = &'a Fila>, prop: &IdProp) -> Vec<&'a Fila> {
    let mut v: Vec<&Fila> = duplicados(filas, prop)
        .into_values()
        .flat_map(|l| l.into_iter().skip(1))
        .collect();
    v.sort_by(|a, b| Fila::por_antiguedad(a, b));
    v
}

/// Nuevo numero para cada fila que pierde el suyo, en orden de antiguedad.
pub fn renumerar(filas: &[Fila], prop: &IdProp) -> Vec<(IdFila, i64)> {
    let mut max = filas
        .iter()
        .filter_map(|f| numero(f, prop))
        .max()
        .unwrap_or(0);
    a_renumerar(filas, prop)
        .into_iter()
        .map(|f| {
            max += 1;
            (f.id.clone(), max)
        })
        .collect()
}

/// «Renumerar» como una sola operacion que se puede deshacer.
pub fn operacion_renumerar(
    base: &IdBase,
    filas: &[Fila],
    prop: &IdProp,
    etiqueta: &str,
) -> Option<Operacion> {
    let r = renumerar(filas, prop);
    if r.is_empty() {
        return None;
    }
    Some(Operacion::Lote {
        base: base.clone(),
        ops: r
            .into_iter()
            .map(|(id, n)| Operacion::PonerValor {
                base: base.clone(),
                fila: id,
                prop: prop.clone(),
                v: Some(Valor::Ident(n)),
            })
            .collect(),
        etiqueta: etiqueta.into(),
    })
}

/// 1…N por antiguedad, para todas las filas.
pub fn renumerar_todo(filas: &[Fila], _prop: &IdProp) -> Vec<(IdFila, i64)> {
    let mut v: Vec<&Fila> = filas.iter().collect();
    v.sort_by(|a, b| Fila::por_antiguedad(a, b));
    v.into_iter()
        .enumerate()
        .map(|(i, f)| (f.id.clone(), i as i64 + 1))
        .collect()
}

/// «P-014»: prefijo y numero con ceros hasta `digitos` (0…18).
pub fn texto(n: i64, cfg: &ConfigProp) -> String {
    let (prefijo, digitos) = match cfg {
        ConfigProp::Id { prefijo, digitos } => (prefijo.as_str(), *digitos),
        _ => ("", 3),
    };
    let ancho = digitos.clamp(0, 18) as usize;
    // `padStart` rellena el texto entero (signo incluido).
    let num = n.to_string();
    let relleno = ancho.saturating_sub(num.chars().count());
    format!("{prefijo}{}{num}", "0".repeat(relleno))
}
