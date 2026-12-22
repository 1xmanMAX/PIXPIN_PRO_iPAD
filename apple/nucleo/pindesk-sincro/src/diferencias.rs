//! **«Dame tus cambios de este chat desde mi numero»** (sincro rapida,
//! capacidad [CAPACIDAD]). Puerto de `sincro/InventarioPorDiferencias.kt` de
//! Android 0.288.0.
//!
//! Un chat con un solo mensaje nuevo pagaba su inventario entero dos veces
//! (al preparar y al cerrar) en los dos lados. Con lo que ya habia —la
//! **base** acordada, igual en los dos, y los **cursores** del diario— basta
//! con lo que difiere de la base:
//!
//! 1. Quien dirige recuerda el cursor del otro ([`diario::Cursor::suyo`],
//!    que contesta `base`) y lo manda en `inventario`. Si no es el que tiene
//!    quien responde, **hay un hueco** y contesta el inventario entero.
//! 2. **Lo cambiado de cada lado** ([cambiados]) no se fia solo del diario:
//!    es lo que difiere de la base mirado entero en local, mas las marcas
//!    «para siempre», mas las claves de la base que ya no estan, mas lo que
//!    el diario apunto. Algo distinto que el diario no apunto es un hueco.
//! 3. Quien responde contesta solo los apuntes de lo cambiado en cualquiera
//!    de los dos lados.
//!
//! Fuera de lo cambiado cada clave esta igual en los dos lados y en la base:
//! el plan no da ningun paso para ella y al cerrar se queda como estaba. Por
//! eso el resultado es el mismo que con el inventario entero, y ante
//! cualquier duda se va por el.
//!
//! **En el PC el diario apunta «se escribio este cuaderno», sin decir que
//! mensaje** ([`diario::CambiadosDesde::sin_decir_cual`]). No quita nada:
//! lo cambiado sale de comparar con la base; el diario solo dice si se le
//! escapo algo, y con ese apunte no se le escapo. En el cable no se nota:
//! `cambiados` lleva las claves que difieren.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};

use serde::{Deserialize, Serialize};

use crate::base::{Base, Mapa};
use crate::diario::{CambiadosDesde, Cursor};
use crate::diferencia::MARCA_VIEJA;
use crate::mensajes::Apunte;

/// La del saludo. [`crate::VERSION`] sigue en 4.
pub const CAPACIDAD: &str = "desde1";

/// Por encima, mandar la lista de lo cambiado no compensa.
pub const TOPE_DE_CAMBIADOS: usize = 20_000;

/// El interruptor (como [`crate::diario::activo`]).
static ACTIVO: AtomicBool = AtomicBool::new(true);

pub fn activo() -> bool {
    ACTIVO.load(Ordering::SeqCst)
}

pub fn poner_activo(si: bool) {
    ACTIVO.store(si, Ordering::SeqCst);
}

/// Lo que acompana a un inventario por diferencias (`Respuesta::parcial`).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Parcial {
    /// El cursor de quien responde: donde quedaron identicos.
    pub desde: i64,
    /// Su numero ahora para ese chat.
    pub hasta: i64,
    /// Lo suyo que difiere de la base o que apunto su diario.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cambiados: Vec<String>,
    /// Las claves de la base que son la sena (`Apunte::alias`) de algo suyo.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub alias: Vec<String>,
}

/// **Lo de este lado que hay que mirar**, o `None` si no se puede ir por
/// diferencias: sin diario que lo diga, con marcas de antes de los codigos,
/// con una clave repetida, o con algo vivo distinto de la base que el diario
/// no apunto.
pub fn cambiados(
    apuntes: &[Apunte],
    base: &Base,
    del_diario: Option<&CambiadosDesde>,
) -> Option<BTreeSet<String>> {
    let diario = del_diario?;
    let mut salida = BTreeSet::new();
    let mut vistos: HashSet<&str> = HashSet::with_capacity(apuntes.len());
    for a in apuntes {
        if a.sena.starts_with(MARCA_VIEJA) || !vistos.insert(&a.sena) {
            return None;
        }
        let igual = base.mensajes.obtener(&a.sena) == Some(a.resumen.as_str());
        if a.borrado {
            // Dos marcas solo dan un paso si difieren en «para siempre».
            if a.fin || !igual {
                salida.insert(a.sena.clone());
            }
        } else if !igual {
            if !diario.sin_decir_cual && !diario.codigos.contains(&a.sena) {
                return None;
            }
            salida.insert(a.sena.clone());
        }
    }
    for k in base.mensajes.claves() {
        if !vistos.contains(k) {
            salida.insert(k.to_string());
        }
    }
    salida.extend(diario.codigos.iter().cloned());
    (salida.len() <= TOPE_DE_CAMBIADOS).then_some(salida)
}

/// Las claves de la base que son la sena de algo vivo de `apuntes`.
pub fn alias_en_la_base(apuntes: &[Apunte], base: &Base) -> Vec<String> {
    let l: BTreeSet<&String> = apuntes
        .iter()
        .filter_map(|a| a.alias.as_ref())
        .filter(|a| base.mensajes.contiene(a))
        .collect();
    l.into_iter().cloned().collect()
}

/// Lo que pide quien dirige (`inventario` con `cursor`).
pub struct Pedido<'a> {
    pub cursor: i64,
    pub sello: Option<&'a str>,
    pub cambiados: &'a [String],
}

/// **Lo que contesta quien responde**, o `None` si va el inventario entero.
/// `cursor` es el suyo con quien dirige, ya comprobado contra el diario;
/// `hasta`, su ultimo numero para el chat.
pub fn responder(
    apuntes: &[Apunte],
    base: Option<&Base>,
    cursor: Option<&Cursor>,
    pedido: &Pedido<'_>,
    hasta: i64,
    del_diario: Option<&CambiadosDesde>,
) -> Option<(Vec<Apunte>, Parcial)> {
    let (base, cursor) = (base?, cursor?);
    let sello = base.sello();
    // La base no es la misma, o el cursor es de otra vuelta: no se fia.
    if !activo()
        || pedido.sello != Some(sello.as_str())
        || (!cursor.sello.is_empty() && cursor.sello != sello)
    {
        return None;
    }
    // **El hueco**: no quedamos donde quien dirige cree.
    if cursor.n != pedido.cursor {
        return None;
    }
    let mios = cambiados(apuntes, base, del_diario)?;
    let todos: BTreeSet<&str> = mios
        .iter()
        .chain(pedido.cambiados)
        .map(String::as_str)
        .collect();
    if todos.len() > TOPE_DE_CAMBIADOS {
        return None;
    }
    let por_sena: HashMap<&str, &Apunte> = apuntes.iter().map(|a| (a.sena.as_str(), a)).collect();
    let sub = todos
        .iter()
        .filter_map(|k| por_sena.get(k).map(|a| (*a).clone()))
        .collect();
    Some((
        sub,
        Parcial {
            desde: cursor.n,
            hasta: cursor.n.max(hasta),
            cambiados: mios.into_iter().collect(),
            alias: alias_en_la_base(apuntes, base),
        },
    ))
}

/// **Si lo que llego vale como entrega por diferencias**: empieza donde
/// quien dirige se quedo, no retrocede, es de la misma base y solo trae
/// apuntes de lo cambiado.
pub fn vale_la_entrega(
    p: &Parcial,
    esperado: i64,
    apuntes: &[Apunte],
    mis_cambiados: &BTreeSet<String>,
    sello_de_base: Option<&str>,
    mi_sello: &str,
) -> bool {
    if p.desde != esperado || p.hasta < p.desde || sello_de_base != Some(mi_sello) {
        return false;
    }
    let suyos: HashSet<&str> = p.cambiados.iter().map(String::as_str).collect();
    let mut vistos = HashSet::new();
    apuntes.iter().all(|a| {
        (mis_cambiados.contains(&a.sena) || suyos.contains(a.sena.as_str()))
            && vistos.insert(&a.sena)
            && !a.sena.starts_with(MARCA_VIEJA)
    })
}

/// **Lo acordado al cerrar**, clave a clave: con `cambiados`, mirando solo
/// eso (lo demas sigue con lo que tenia); sin el, todo. `alias` son las
/// senas de los dos lados que ya van por codigo; `pasado`, lo que esta
/// vuelta puso o mando.
pub fn acordado(
    viejo: &Mapa,
    mios: &BTreeMap<String, String>,
    suyos: &BTreeMap<String, String>,
    cambiados: Option<&BTreeSet<String>>,
    alias: &HashSet<String>,
    pasado: &dyn Fn(&str) -> Option<String>,
) -> Mapa {
    let mut salida = Mapa::nuevo();
    let mut vistas: HashSet<&str> = HashSet::new();
    for k in mios
        .keys()
        .chain(suyos.keys())
        .map(String::as_str)
        .chain(viejo.claves())
    {
        if !vistas.insert(k) {
            continue;
        }
        if cambiados.is_some_and(|c| !c.contains(k)) {
            if let Some(v) = viejo.obtener(k) {
                salida.poner(k, v);
            }
            continue;
        }
        let (a, b) = (mios.get(k), suyos.get(k));
        let p = pasado(k);
        if let Some(a) = a.filter(|_| a == b) {
            salida.poner(k, a.clone());
        } else if let Some(p) = p.filter(|p| a == Some(p) || b == Some(p)) {
            salida.poner(k, p);
        } else if let Some(v) = viejo.obtener(k).filter(|_| !alias.contains(k)) {
            salida.poner(k, v);
        }
    }
    salida
}

#[cfg(test)]
mod pruebas;
