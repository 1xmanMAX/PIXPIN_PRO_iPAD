//! **Jev ejecuta** (Android `EjecutorDeJev`, en `ViaRapida.kt`; el dueño:
//! «que haga el método de Jev: leer el HTML de la página y saber
//! directamente qué elemento elegir, sin dar vueltas haciendo capturas»).
//!
//! Por cada página, **una sola petición** a Jev con todas las preguntas
//! juntas (las de `pindesk_typesafe::preguntas::navegar`):
//!
//! - `captcha`, `muro` y `logrado` (Noul).
//! - `paso` (Choice sobre los elementos, `e12`…) con su Noul compañero
//!   `hay_paso` (para saber cuándo no vale ninguno).
//! - `campo_<clave>` (Choice sobre los campos) y `hay_<clave>`, por cada
//!   dato del encargo aún sin poner: **dónde** va «Madrid». El valor lo
//!   escribió Claude; Jev no escribe.
//! - `mejor` (Choice sobre las fichas, `a0`…).
//!
//! Los juicios de Jev; las decisiones, en código ([`crate::via_rapida`]).

use std::collections::{BTreeMap, HashSet};

use pindesk_typesafe::preguntas::navegar as q;
use pindesk_typesafe::{Peticion, Respuestas};
use serde_json::{Map, Value, json};

use crate::encargo::{Dato, Encargo, clave};
use crate::instantanea::{Elemento, Instantanea};
use crate::seguridad;
use crate::texto::cortar;

pub const MAX_CANDIDATOS: usize = 60;
pub const MAX_CAMPOS: usize = 30;
pub const MAX_FICHAS: usize = 30;
pub const MAX_DATOS: usize = 6;
const TEXTO: usize = 1200;

/// **A quien se le pregunta**: el cliente de TypeSafe (o uno de mentira).
pub trait Preguntar {
    fn preguntar(&self, p: &Peticion) -> Result<Respuestas, String>;
}

impl Preguntar for pindesk_typesafe::Cliente {
    fn preguntar(&self, p: &Peticion) -> Result<Respuestas, String> {
        pindesk_typesafe::Cliente::preguntar(self, p).map_err(|e| e.to_string())
    }
}

/// **Una Choice leída entera**: la elegida, su probabilidad y su ventaja
/// sobre la segunda.
#[derive(Debug, Clone, PartialEq)]
pub struct Eleccion {
    pub elegida: String,
    pub probabilidad: f64,
    /// La elegida entre la segunda (sin segunda, muy grande).
    pub ventaja: f64,
    pub probabilidades: BTreeMap<String, f64>,
}

impl Eleccion {
    pub fn de(elegida: &str, probabilidades: &BTreeMap<String, f64>) -> Eleccion {
        let p = probabilidades.get(elegida).copied().unwrap_or(0.0);
        let segunda = probabilidades
            .iter()
            .filter(|(k, _)| k.as_str() != elegida)
            .map(|(_, v)| *v)
            .fold(0.0f64, f64::max);
        Eleccion {
            elegida: elegida.to_string(),
            probabilidad: p,
            ventaja: if segunda <= 0.0 {
                f64::INFINITY
            } else {
                p / segunda
            },
            probabilidades: probabilidades.clone(),
        }
    }

    /// La probabilidad de una opción («a1»).
    pub fn de_la(&self, k: &str) -> f64 {
        self.probabilidades.get(k).copied().unwrap_or(0.0)
    }
}

/// Lo que contestó Jev de una página.
#[derive(Debug, Clone, PartialEq)]
pub struct Lectura {
    pub captcha: f64,
    pub muro: f64,
    pub logrado: f64,
    pub paso: Option<Eleccion>,
    pub hay_paso: f64,
    /// Por clave del dato: la elección del campo y si hay uno.
    pub campos: Vec<(String, Eleccion, f64)>,
    pub mejor: Option<Eleccion>,
    /// Cuántas preguntas fueron en la petición.
    pub preguntas: usize,
}

const PULSABLES: [&str; 4] = ["enlace", "boton", "opcion", "casilla"];

/// **Los elementos que se pueden pulsar**, los del contenido primero y los
/// que más se parecen al objetivo antes (Jev se inclina un poco por la
/// primera opción). Sin los desactivados, los sensibles ni los ya pulsados.
pub fn candidatos<'a>(
    encargo: &Encargo,
    p: &'a Instantanea,
    evitar: &HashSet<i64>,
) -> Vec<&'a Elemento> {
    let valores: Vec<&str> = encargo.datos.iter().map(|d| d.valor.as_str()).collect();
    let buscadas = crate::consultas::palabras(&format!(
        "{} {} {}",
        encargo.objetivo,
        encargo.respuesta,
        valores.join(" ")
    ));
    let todos: Vec<&Elemento> = p
        .elementos
        .iter()
        .filter(|e| {
            PULSABLES.contains(&e.rol.as_str())
                && !e.desactivado
                && !e.sensible
                && !evitar.contains(&e.id)
                && (!e.nombre.trim().is_empty() || e.contexto.is_some())
        })
        .collect();
    let contenido: Vec<&Elemento> = todos.iter().copied().filter(|e| e.zona.is_none()).collect();
    let mut lista: Vec<&Elemento> = if contenido.len() >= 6 {
        let mut l = contenido;
        l.extend(
            todos
                .iter()
                .copied()
                .filter(|e| e.zona.as_deref() == Some("menu"))
                .take(10),
        );
        l
    } else {
        todos
    };
    let parecido = |e: &Elemento| {
        crate::consultas::palabras(&format!(
            "{} {}",
            e.nombre,
            e.contexto.as_deref().unwrap_or("")
        ))
        .iter()
        .filter(|w| buscadas.contains(w))
        .count()
    };
    // Estable: a igualdad, el orden de la página.
    lista.sort_by(|a, b| {
        let za = usize::from(a.zona.is_some());
        let zb = usize::from(b.zona.is_some());
        za.cmp(&zb).then_with(|| parecido(b).cmp(&parecido(a)))
    });
    lista.truncate(MAX_CANDIDATOS);
    lista
}

/// **Los campos donde poner un dato**: los editables y las listas, nunca los
/// de contraseña o pago.
pub fn campos(p: &Instantanea) -> Vec<&Elemento> {
    p.elementos
        .iter()
        .filter(|e| {
            (e.editable() || e.rol == "lista")
                && !e.desactivado
                && !seguridad::es_campo_prohibido(e)
        })
        .take(MAX_CAMPOS)
        .collect()
}

fn opciones(l: &[(String, String)]) -> Value {
    let mut m = Map::new();
    for (k, v) in l {
        m.insert(k.clone(), Value::String(v.clone()));
    }
    Value::Object(m)
}

/// **El estado y las preguntas de una página** (sin mandar nada): lo que
/// [`leer`] le manda a Jev. `evitar`: elementos ya pulsados aquí.
pub fn peticion(
    encargo: &Encargo,
    p: &Instantanea,
    hechos: &[String],
    pendientes: &[Dato],
    evitar: &HashSet<i64>,
) -> (Peticion, Vec<String>) {
    let cand: Vec<(String, String)> = candidatos(encargo, p, evitar)
        .iter()
        .map(|e| (format!("e{}", e.id), p.descripcion(e)))
        .collect();
    let camp: Vec<(String, String)> = campos(p)
        .iter()
        .map(|e| (format!("e{}", e.id), p.descripcion(e)))
        .collect();
    let fichas: Vec<(String, String)> = p
        .articulos
        .iter()
        .take(MAX_FICHAS)
        .map(|a| (format!("a{}", a.n), a.renglon()))
        .collect();
    let respuesta = if encargo.respuesta.trim().is_empty() {
        &encargo.objetivo
    } else {
        &encargo.respuesta
    };
    let estado = json!({
        "objetivo": cortar(&encargo.objetivo, 400),
        "encargo": {
            "respuesta": cortar(respuesta, 200),
            "condiciones": encargo.condiciones,
            "datos": encargo.datos.iter().map(|d| json!({"clave": d.clave, "etiqueta": d.etiqueta, "valor": d.valor})).collect::<Vec<_>>(),
        },
        "hechos": hechos.iter().rev().take(6).rev().collect::<Vec<_>>(),
        "pagina": {
            "titulo": p.titulo,
            "url": cortar(&p.url, 200),
            "encabezados": p.encabezados,
            "texto": cortar(&p.texto, TEXTO),
        },
        "candidatos": opciones(&cand),
        "campos": opciones(&camp),
        "fichas": opciones(&fichas),
    });
    let mut pet = Peticion::nueva(estado)
        .con(q::CAPTCHA, q::captcha())
        .con(q::MURO, q::muro())
        .con(q::LOGRADO, q::logrado());
    let mut nombres = vec![
        q::CAPTCHA.to_string(),
        q::MURO.to_string(),
        q::LOGRADO.to_string(),
    ];
    if !cand.is_empty() {
        pet = pet
            .con(q::HAY_PASO, q::hay_paso())
            .con(q::PASO, q::paso(&cand));
        nombres.extend([q::HAY_PASO.to_string(), q::PASO.to_string()]);
    }
    if !camp.is_empty() {
        for d in pendientes.iter().take(MAX_DATOS) {
            let k = clave(&d.clave);
            let (hay, campo) = (format!("{}{k}", q::HAY_CAMPO), format!("{}{k}", q::CAMPO));
            pet = pet.con(&hay, q::hay_campo(&d.clave, &d.etiqueta)).con(
                &campo,
                q::campo(&d.clave, &d.etiqueta, &cortar(&d.valor, 40), &camp),
            );
            nombres.extend([hay, campo]);
        }
    }
    if fichas.len() >= 2 {
        pet = pet.con(q::MEJOR, q::mejor(&fichas));
        nombres.push(q::MEJOR.to_string());
    }
    (pet, nombres)
}

fn eleccion(r: &Respuestas, nombre: &str) -> Result<Eleccion, String> {
    let (e, probs) = r.choice(nombre).map_err(|e| e.to_string())?;
    Ok(Eleccion::de(e, probs))
}

/// **Una petición para la página `p`**. Falla si Jev no contesta (nunca es
/// un «no»).
pub fn leer(
    jev: &dyn Preguntar,
    encargo: &Encargo,
    p: &Instantanea,
    hechos: &[String],
    pendientes: &[Dato],
    evitar: &HashSet<i64>,
) -> Result<Lectura, String> {
    let (pet, nombres) = peticion(encargo, p, hechos, pendientes, evitar);
    let r = jev.preguntar(&pet)?;
    let noul = |n: &str| r.noul(n).map_err(|e| e.to_string());
    let con_paso = nombres.iter().any(|n| n == q::PASO);
    let mut campos_l = Vec::new();
    for d in pendientes.iter().take(MAX_DATOS) {
        let k = clave(&d.clave);
        let (hay, campo) = (format!("{}{k}", q::HAY_CAMPO), format!("{}{k}", q::CAMPO));
        if nombres.contains(&campo) {
            campos_l.push((d.clave.clone(), eleccion(&r, &campo)?, noul(&hay)?));
        }
    }
    Ok(Lectura {
        captcha: noul(q::CAPTCHA)?,
        muro: noul(q::MURO)?,
        logrado: noul(q::LOGRADO)?,
        paso: if con_paso {
            Some(eleccion(&r, q::PASO)?)
        } else {
            None
        },
        hay_paso: if con_paso { noul(q::HAY_PASO)? } else { 0.0 },
        campos: campos_l,
        mejor: if nombres.iter().any(|n| n == q::MEJOR) {
            Some(eleccion(&r, q::MEJOR)?)
        } else {
            None
        },
        preguntas: nombres.len(),
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::pruebas::FICHAS;

    #[test]
    fn los_candidatos_el_contenido_primero_y_sin_lo_sensible() {
        let p = Instantanea::de_json(FICHAS).unwrap();
        let e = Encargo {
            objetivo: "vuelos a Barcelona".into(),
            consulta: "x".into(),
            ..Default::default()
        };
        let c: Vec<i64> = candidatos(&e, &p, &HashSet::from([31]))
            .iter()
            .map(|e| e.id)
            .collect();
        assert_eq!(c, vec![21, 4, 30]);
        assert_eq!(clave("Fecha de ida"), "fecha_ida");
    }

    #[test]
    fn la_eleccion_entera() {
        let probs = BTreeMap::from([("e3".to_string(), 0.8), ("e4".to_string(), 0.2)]);
        let e = Eleccion::de("e3", &probs);
        assert!((e.probabilidad - 0.8).abs() < 1e-9);
        assert!((e.ventaja - 4.0).abs() < 1e-9);
        assert!((e.de_la("e4") - 0.2).abs() < 1e-9);
    }
}
