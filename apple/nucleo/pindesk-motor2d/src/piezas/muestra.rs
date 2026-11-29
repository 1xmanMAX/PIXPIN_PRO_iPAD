//! **La pieza de muestra** (`MuestraDePiezas` del movil, Android 0.250,
//! 23-nov-2026): lo que ensenan la previsualizacion del panel de piezas y
//! las miniaturas de su galeria. Es **la misma obra que al ponerla**
//! (`construir`, y el kit como lo pone `mano`), con lo que una pieza de dos
//! toques no sabe aun puesto por defecto: el bocadillo apunta abajo a la
//! izquierda y la insignia lleva el 1.

use super::catalogo::Entrada;
use super::construir::{self, Medidor};
use super::en_escena;
use super::zona_visible::Caja;
use super::{Receta, TipoDePieza};
use crate::Elemento;
use crate::escena::Escena;

/// El grupo de las muestras: fijo, para que el trazo a mano salga igual en
/// cada pintado.
pub const GRUPO: &str = "pieza-muestra";

/// **Los elementos de `receta`** (de la `entrada` elegida) a la escala
/// `escala` de la capa, con el kit de revision entero si `entrada` es el kit
/// (`acta` es la nota que va debajo de su cabecera).
pub fn elementos(
    entrada: Option<Entrada>,
    receta: &Receta,
    acta: Option<&Receta>,
    medidor: &Medidor,
    escala: f64,
    ahora: i64,
) -> Vec<Elemento> {
    let k = if escala.is_finite() && escala > 0.0 {
        escala
    } else {
        1.0
    };
    let mut r = receta.clone().con_escala(k);
    match r.tipo {
        TipoDePieza::Bocadillo if !r.numeros.contains_key("dx") => {
            r = r.con_n("dx", -60.0 * k).con_n("dy", 70.0 * k);
        }
        TipoDePieza::Insignia if !r.numeros.contains_key("numero") => {
            r = r.con_n("numero", 1.0);
        }
        _ => {}
    }
    let mut cabecera = construir::construir_en(&r, GRUPO, 0.0, 0.0, medidor, ahora);
    let (Some(Entrada::Kit), Some(acta)) = (entrada, acta) else {
        return cabecera;
    };
    // Como el kit al ponerse: el acta debajo de la cabecera, un poco metida.
    let acta = acta
        .clone()
        .con_escala(k)
        .con("cuerpo", en_escena::cuerpo_del_acta(&Escena::nueva()));
    let mut suelta =
        construir::construir_en(&acta, &format!("{GRUPO}-acta"), 0.0, 0.0, medidor, ahora);
    let (Some(arriba), Some(suya)) = (caja_de(&cabecera), caja_de(&suelta)) else {
        cabecera.extend(suelta);
        return cabecera;
    };
    let dx = arriba.x1 - suya.x1 + 6.0 * k;
    let dy = arriba.y2 - suya.y1 + 26.0 * k;
    for e in &mut suelta {
        e.mover(dx as f32, dy as f32);
    }
    cabecera.extend(suelta);
    cabecera
}

/// La caja comun de unos elementos; `None` si no hay ninguno.
pub fn caja_de(v: &[Elemento]) -> Option<Caja> {
    let mut it = v.iter().map(|e| Caja::de_tupla(e.caja()));
    let primera = it.next()?;
    Some(it.fold(primera, |a, b| {
        Caja::nueva(
            a.x1.min(b.x1),
            a.y1.min(b.y1),
            a.x2.max(b.x2),
            a.y2.max(b.y2),
        )
    }))
}

/// Una escena con solo la muestra, para pintarla con lo de siempre.
pub fn escena_de(elementos: Vec<Elemento>) -> Escena {
    let mut escena = Escena::nueva();
    for e in elementos {
        escena.anadir(e);
    }
    escena
}
