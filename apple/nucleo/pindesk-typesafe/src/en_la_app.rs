//! **Ir rapido por la app** (Android `a1642fd5`, `IrEnLaApp` y
//! `EjecutorEnLaApp`): el agente dice el objetivo una vez («abre Ajustes ›
//! Voz», «llevame al chat de la obra») y **Jev elige el sitio** entre los
//! candidatos que da el mapa de la app (`pindesk_frase::mapa`), en una sola
//! peticion: un Noul (si alguno es el sitio) y una Choice (cual).
//!
//! **Tabla** ([`decidir`]), `p1` la opcion mas probable:
//!
//! | `hay_destino` | `p1` | se hace |
//! |---|---|---|
//! | ≥ SI | ≥ [`SEGURO`] | se va a ese sitio |
//! | ≥ SI | < [`SEGURO`] | se pregunta al modelo entre los dos primeros |
//! | < SI | — | se le pasa al modelo con el mapa |
//!
//! Con un solo candidato basta el Noul. Sin candidatos no se pregunta.

use serde_json::{Value, json};

use crate::preguntas::SI;
use crate::preguntas::en_la_app as q;
use crate::{Cliente, Error, Peticion};

/// Por encima, la Choice es clara.
pub const SEGURO: f64 = 0.6;
/// Cuantos candidatos van a Jev como mucho.
pub const MAX_CANDIDATOS: usize = 12;

pub fn estado(objetivo: &str, delante: &str, candidatos: &[String]) -> Value {
    json!({
        "objetivo": crate::recortar(objetivo, 400),
        "delante": crate::recortar(delante, 200),
        "candidatos": candidatos
            .iter()
            .take(MAX_CANDIDATOS)
            .map(|c| crate::recortar(c, 200))
            .collect::<Vec<_>>(),
    })
}

/// La peticion y la clave de cada candidato (en su orden).
pub fn peticion(objetivo: &str, delante: &str, candidatos: &[String]) -> (Peticion, Vec<String>) {
    let candidatos = &candidatos[..candidatos.len().min(MAX_CANDIDATOS)];
    let claves: Vec<(String, String)> = (0..candidatos.len())
        .map(|i| (format!("d{}", i + 1), candidatos[i].clone()))
        .collect();
    let mut p = Peticion::nueva(estado(objetivo, delante, candidatos)).con(q::HAY, q::hay());
    if candidatos.len() > 1 {
        p = p.con(q::DESTINO, q::destino(&claves));
    }
    (p, claves.into_iter().map(|(k, _)| k).collect())
}

/// Lo que dijo Jev: si hay sitio y la probabilidad de cada candidato, de mas
/// a menos probable (por indice).
#[derive(Debug, Clone, PartialEq)]
pub struct Senales {
    pub hay: f64,
    pub destinos: Vec<(usize, f64)>,
}

impl Senales {
    pub fn de(r: &crate::Respuestas, claves: &[String]) -> Result<Senales, Error> {
        let hay = r.noul(q::HAY)?;
        let mut destinos: Vec<(usize, f64)> = if claves.len() > 1 {
            let (_, probs) = r.choice(q::DESTINO)?;
            claves
                .iter()
                .enumerate()
                .map(|(i, k)| (i, probs.get(k).copied().unwrap_or(0.0)))
                .collect()
        } else {
            claves.iter().enumerate().map(|(i, _)| (i, 1.0)).collect()
        };
        destinos.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
        Ok(Senales { hay, destinos })
    }
}

/// Lo que se hace.
#[derive(Debug, Clone, PartialEq)]
pub enum Eleccion {
    /// Ir a este candidato (por indice).
    Ir(usize),
    /// Dudoso entre estos: que decida el modelo.
    Dudar(Vec<usize>),
    /// Ninguno: que lo haga el modelo con el mapa.
    Ninguno,
}

/// **La tabla.**
pub fn decidir(s: &Senales) -> Eleccion {
    let Some(&(primero, p1)) = s.destinos.first() else {
        return Eleccion::Ninguno;
    };
    if s.hay < SI {
        return Eleccion::Ninguno;
    }
    if p1 >= SEGURO {
        Eleccion::Ir(primero)
    } else {
        Eleccion::Dudar(s.destinos.iter().take(2).map(|(i, _)| *i).collect())
    }
}

/// **Pregunta y decide.** Sin candidatos, `Ninguno` sin preguntar.
pub fn elegir(
    cliente: &Cliente,
    objetivo: &str,
    delante: &str,
    candidatos: &[String],
) -> Result<(Eleccion, Senales), Error> {
    if candidatos.is_empty() {
        return Ok((
            Eleccion::Ninguno,
            Senales {
                hay: 0.0,
                destinos: Vec::new(),
            },
        ));
    }
    let (p, claves) = peticion(objetivo, delante, candidatos);
    let s = Senales::de(&cliente.preguntar(&p)?, &claves)?;
    Ok((decidir(&s), s))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::grabadas;
    use crate::transporte::Grabado;
    use std::sync::Arc;

    fn candidatos() -> Vec<String> {
        vec![
            "seccion «Ajustes › Voz»".into(),
            "pantalla «Tareas»: todas las listas".into(),
        ]
    }

    #[test]
    fn la_tabla() {
        let s = |hay, d: Vec<(usize, f64)>| Senales { hay, destinos: d };
        assert_eq!(decidir(&s(0.9, vec![(1, 0.8), (0, 0.2)])), Eleccion::Ir(1));
        assert_eq!(
            decidir(&s(0.9, vec![(0, 0.5), (1, 0.5)])),
            Eleccion::Dudar(vec![0, 1])
        );
        assert_eq!(decidir(&s(0.4, vec![(0, 0.9)])), Eleccion::Ninguno);
        assert_eq!(decidir(&s(0.9, vec![])), Eleccion::Ninguno);
    }

    #[test]
    fn elige_con_respuestas_grabadas() {
        let t = Arc::new(Grabado::nuevo(vec![Grabado::ok(&grabadas::respuesta(&[
            grabadas::noul(q::HAY, 0.95),
            grabadas::choice(q::DESTINO, "d1", &["d2"]),
        ]))]));
        let c = Cliente::con_transporte("k", t.clone()).con_cache_propio();
        let (e, s) = elegir(&c, "pon la voz en inglés", "Chat", &candidatos()).unwrap();
        assert_eq!(e, Eleccion::Ir(0));
        assert_eq!(s.destinos[0], (0, 0.8));
        assert_eq!(t.llamadas(), 1);
        // Sin candidatos no se pregunta.
        let vacio = Cliente::con_transporte("k", Arc::new(Grabado::default()));
        assert_eq!(elegir(&vacio, "x", "", &[]).unwrap().0, Eleccion::Ninguno);
        // Con uno solo, sin la Choice.
        let (p, claves) = peticion("x", "", &candidatos()[..1]);
        assert_eq!(claves, vec!["d1".to_string()]);
        assert_eq!(p.questions.len(), 1);
    }
}
