//! **El historial de una fila, como lo ve la interfaz** (§11.2;
//! `EntradaDeHistorial` y `RepositorioConHistorial.porDia/recuperar` de
//! Android). Lo guarda el almacen (`pindesk_almacen::historial`, registro a
//! registro); aqui se lee cada registro como un cambio de valor, de bloque
//! o de la fila entera, se agrupa por dia y se saca la operacion de
//! «Recuperar este valor».

use crate::fecha::Dia;
use crate::formato::codecs::valores_en_disco;
use crate::json::Objeto;
use crate::modelo::*;
use crate::servicios::{CambioBloque, Operacion};

/// El origen con que el deshacer de la interfaz apunta en el historial
/// (el mismo texto que `pindesk_almacen::historial::DESHACER`).
pub const DESHACER: &str = "deshacer";

/// Que le paso a la fila entera.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueLePaso {
    Creada,
    Borrada,
    Restaurada,
}

/// Lo que cambio.
#[derive(Clone, Debug, PartialEq)]
pub enum Cambio {
    Valor {
        prop: IdProp,
        antes: Option<Valor>,
        despues: Option<Valor>,
    },
    Bloque {
        bloque: IdBloque,
        antes: Option<Bloque>,
        despues: Option<Bloque>,
    },
    Fila(QueLePaso),
}

/// Una entrada del historial de una fila.
#[derive(Clone, Debug, PartialEq)]
pub struct EntradaDeHistorial {
    pub fila: IdFila,
    pub cambio: Cambio,
    pub cuando: i64,
    pub aparato: String,
    pub origen: String,
    pub choque: bool,
}

/// Un registro del almacen (`k`, `id`, el antes y el despues enteros) como
/// entrada; `ya_estaba`: si antes hubo entradas de la fila (una cabecera
/// que vuelve es una restauracion, no una creacion). `None` si no es algo
/// que se ensene (la cabecera que solo cambia, un registro desconocido).
pub fn de_registro(
    base: Option<&Base>,
    k: &str,
    id: &str,
    antes: Option<&Objeto>,
    despues: Option<&Objeto>,
    ya_estaba: bool,
) -> Option<Cambio> {
    match k {
        "x" => {
            let prop = IdProp::new(id);
            let tipo = base.and_then(|b| b.propiedad(&prop)).map(|p| p.tipo)?;
            let v = |o: Option<&Objeto>| {
                o.and_then(|o| o.get("v"))
                    .and_then(|j| valores_en_disco::leer(tipo, j))
            };
            Some(Cambio::Valor {
                prop,
                antes: v(antes),
                despues: v(despues),
            })
        }
        "b" => Some(Cambio::Bloque {
            bloque: IdBloque::new(id),
            antes: antes.and_then(valores_en_disco::bloque),
            despues: despues.and_then(valores_en_disco::bloque),
        }),
        "cab" => match (antes, despues) {
            (None, Some(_)) if ya_estaba => Some(Cambio::Fila(QueLePaso::Restaurada)),
            (None, Some(_)) => Some(Cambio::Fila(QueLePaso::Creada)),
            (Some(_), None) => Some(Cambio::Fila(QueLePaso::Borrada)),
            _ => None,
        },
        _ => None,
    }
}

/// Las entradas por dia (local con `desfase_ms`), del dia mas reciente al
/// mas antiguo; dentro de cada dia, de la mas nueva a la mas vieja.
pub fn por_dia(
    entradas: &[EntradaDeHistorial],
    desfase_ms: i64,
) -> Vec<(Dia, Vec<&EntradaDeHistorial>)> {
    let mut v: Vec<&EntradaDeHistorial> = entradas.iter().collect();
    v.sort_by_key(|e| std::cmp::Reverse(e.cuando));
    let mut salida: Vec<(Dia, Vec<&EntradaDeHistorial>)> = Vec::new();
    for e in v {
        let dia = Dia::de_ordinal((e.cuando + desfase_ms).div_euclid(86_400_000));
        match salida.last_mut() {
            Some((d, l)) if *d == dia => l.push(e),
            _ => salida.push((dia, vec![e])),
        }
    }
    salida
}

/// La operacion de «Recuperar este valor» (§11.2): vuelve a poner el
/// **antes** como una edicion nueva. Una fila borrada se restaura.
pub fn recuperar(base: &IdBase, e: &EntradaDeHistorial) -> Option<Operacion> {
    match &e.cambio {
        Cambio::Valor { prop, antes, .. } => Some(Operacion::PonerValor {
            base: base.clone(),
            fila: e.fila.clone(),
            prop: prop.clone(),
            v: antes.clone(),
        }),
        Cambio::Bloque { bloque, antes, .. } => Some(Operacion::EditarBloques {
            base: base.clone(),
            fila: e.fila.clone(),
            cambios: vec![match antes {
                Some(b) => CambioBloque::Poner(b.clone()),
                None => CambioBloque::Quitar(bloque.clone()),
            }],
        }),
        Cambio::Fila(QueLePaso::Borrada) => Some(Operacion::RestaurarFilas {
            base: base.clone(),
            filas: [e.fila.clone()].into(),
        }),
        Cambio::Fila(_) => None,
    }
}
