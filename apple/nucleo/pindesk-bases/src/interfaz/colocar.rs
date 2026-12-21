//! **El orden manual de una vista** (tablero y lista, §9.2 y §4.4), puro:
//! porte de `ui/tablero/ColocarAMano.kt`. Que registros `vm` hay que
//! escribir para que una fila quede en un sitio concreto de su columna (o
//! grupo).
//!
//! - Las claves llevan [`DIGITOS_DE_AZAR`] digitos al azar detras
//!   ([`entre_con_azar`]): dos aparatos que colocan a la vez una fila
//!   distinta en el mismo hueco no sacan la misma clave (y aun asi, el empate
//!   lo resuelve la antiguedad igual en todos).
//! - El motor pone primero las filas con orden manual y luego las demas por
//!   antiguedad (§6.5). Para dejar una fila detras de otras sin orden, esas
//!   se «materializan» con claves seguidas (sin azar: si dos aparatos
//!   materializan la misma fila le dan la misma clave).
//! - Si las vecinas ya empatan o una clave pasaria de
//!   [`orden::LARGO_MAXIMO`], se renumera la columna entera.

use std::collections::BTreeMap;

use crate::modelo::{IdFila, Orden};
use crate::orden;
use crate::repositorio::Azar;

pub const DIGITOS_DE_AZAR: usize = 3;

fn sufijo(azar: &mut Azar) -> String {
    let d = orden::DIGITOS.as_bytes();
    let mut s = String::new();
    for _ in 0..DIGITOS_DE_AZAR - 1 {
        s.push(d[azar.siguiente(d.len())] as char);
    }
    // Nunca acaba en «0» (§4.4).
    s.push(d[1 + azar.siguiente(d.len() - 1)] as char);
    s
}

/// Una clave estrictamente entre `a` y `b` (nada = sin limite) con
/// [`DIGITOS_DE_AZAR`] digitos al azar detras. Nada si no hay hueco.
pub fn entre_con_azar(a: Option<&Orden>, b: Option<&Orden>, azar: &mut Azar) -> Option<Orden> {
    let mut k = orden::entre_o_nula(a, b)?;
    for _ in 0..8 {
        let c = Orden::new(format!("{}{}", k.0, sufijo(azar)));
        // c > k > a siempre; solo falta que no pase de b.
        if b.is_none_or(|b| c < *b) {
            return Some(c);
        }
        match orden::entre_o_nula(a, Some(&k)) {
            Some(x) => k = x,
            None => return Some(k),
        }
    }
    Some(k)
}

/// Los registros `vm` para que `fila` quede en la posicion `indice` de
/// `lista` (la columna o el grupo tal como se ve, en orden; puede traer o
/// no a `fila`: el indice cuenta sin ella). `manual` es `vista.manual`.
/// Devuelve los cambios en el orden en que se escriben.
pub fn colocar(
    lista: &[IdFila],
    manual: &BTreeMap<IdFila, Orden>,
    fila: &IdFila,
    indice: usize,
    azar: &mut Azar,
) -> Vec<(IdFila, Orden)> {
    let l: Vec<IdFila> = lista.iter().filter(|f| *f != fila).cloned().collect();
    let i = indice.min(l.len());
    // Las que tienen orden manual van delante: su numero es el prefijo.
    let mut k = 0;
    while k < l.len() && manual.contains_key(&l[k]) {
        k += 1;
    }
    if i <= k {
        let antes = if i > 0 { manual.get(&l[i - 1]) } else { None };
        let despues = if i < k { manual.get(&l[i]) } else { None };
        return match entre_con_azar(antes, despues, azar) {
            Some(c) if !orden::necesita_renumerar(&c) => vec![(fila.clone(), c)],
            _ => renumerar(&l, fila, i),
        };
    }
    // Detras de filas sin orden: se les da uno seguido a las de delante, y
    // luego a la que se mueve.
    let mut r = Vec::new();
    let mut previa = if k > 0 {
        manual.get(&l[k - 1]).cloned()
    } else {
        None
    };
    for f in &l[k..i] {
        let c = orden::despues(previa.as_ref());
        if orden::necesita_renumerar(&c) {
            return renumerar(&l, fila, i);
        }
        r.push((f.clone(), c.clone()));
        previa = Some(c);
    }
    match entre_con_azar(previa.as_ref(), None, azar) {
        Some(c) if !orden::necesita_renumerar(&c) => {
            r.push((fila.clone(), c));
            r
        }
        _ => renumerar(&l, fila, i),
    }
}

/// Claves nuevas y cortas para toda la columna, con `fila` en `indice`.
pub fn renumerar(sin_la_fila: &[IdFila], fila: &IdFila, indice: usize) -> Vec<(IdFila, Orden)> {
    let mut todas = sin_la_fila.to_vec();
    todas.insert(indice.min(todas.len()), fila.clone());
    let claves = orden::renumerar(todas.len());
    todas.into_iter().zip(claves).collect()
}
