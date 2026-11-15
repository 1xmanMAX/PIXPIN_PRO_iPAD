//! El resumen que consume el visor de cronogramas de la app: tareas visibles con todo ya calculado
//! (duracion y holgura en dias, texto de predecesoras, vinculos) y los dias no laborables del
//! calendario del proyecto.

use std::collections::HashMap;

use crate::calendario::Calendarios;
use crate::json::Json;
use crate::modelo::{Proyecto, TipoVinculo};

/// Como mucho se sombrean estos dias alrededor del proyecto.
const MAX_DIAS: i32 = 4000;

pub fn resumen(p: &Proyecto) -> Json {
    let conv = p.propiedades.conversion;
    let id_de: HashMap<i32, i32> = p
        .tareas
        .iter()
        .filter(|t| !t.nula)
        .map(|t| (t.uid, t.id))
        .collect();
    let visibles: Vec<_> = p.tareas.iter().filter(|t| !t.nula && t.nivel > 0).collect();
    let titulo = p
        .propiedades
        .titulo
        .clone()
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            p.tareas
                .iter()
                .find(|t| !t.nula && t.nivel == 0)
                .map(|t| t.nombre.clone())
                .filter(|s| !s.trim().is_empty())
        });

    let tareas: Vec<Json> = visibles
        .iter()
        .map(|t| {
            let pred: Vec<String> = t
                .predecesoras
                .iter()
                .map(|v| match id_de.get(&v.predecesora) {
                    Some(id) if v.tipo == TipoVinculo::FC => id.to_string(),
                    Some(id) => format!("{id} {}", v.tipo.sigla()),
                    None => "?".to_string(),
                })
                .collect();
            let vinculos: Vec<Json> = t
                .predecesoras
                .iter()
                .filter(|v| id_de.contains_key(&v.predecesora))
                .map(|v| Json::Lista(vec![v.predecesora.into(), v.tipo.sigla().into()]))
                .collect();
            Json::objeto()
                .con("uid", t.uid)
                .con("id", t.id)
                .con(
                    "codigo",
                    t.edt
                        .clone()
                        .filter(|s| !s.is_empty())
                        .unwrap_or_else(|| t.id.to_string()),
                )
                .con("nombre", &t.nombre)
                .con("nivel", (t.nivel - 1).max(0))
                .con("inicio", t.inicio)
                .con("fin", t.fin)
                .con("dias", t.duracion.map(|d| conv.en_dias(d)))
                .con("avance", t.porcentaje)
                .con("hito", t.hito)
                .con("resumen", t.resumen)
                .con("critica", t.critica)
                .con("pred", pred.join(", "))
                .con("holgura", t.holgura_total.map(|d| conv.en_dias(d)))
                .con("costo", t.costo.filter(|c| *c > 0.0))
                .con("vinculos", Json::Lista(vinculos))
        })
        .collect();

    let primero = visibles
        .iter()
        .filter_map(|t| t.inicio.or(t.fin))
        .map(|f| f.fecha)
        .min();
    let ultimo = visibles
        .iter()
        .filter_map(|t| t.fin.or(t.inicio))
        .map(|f| f.fecha)
        .max();
    let libres = match (p.propiedades.calendario, primero, ultimo) {
        (Some(cal), Some(a), Some(b)) => {
            let cs = Calendarios::nuevo(&p.calendarios);
            let desde = a.mas_dias(-7);
            let dias = (b.0.saturating_sub(desde.0).saturating_add(7)).clamp(0, MAX_DIAS);
            Json::Lista(
                (0..=dias)
                    .map(|i| desde.mas_dias(i))
                    .filter(|f| !cs.es_laborable(Some(cal), *f))
                    .map(Json::from)
                    .collect(),
            )
        }
        _ => Json::Nulo,
    };
    Json::objeto()
        .con("titulo", titulo)
        .con("origen", p.propiedades.origen.texto())
        .con("tareas", Json::Lista(tareas))
        .con("libres", libres)
}

/// El resumen como texto JSON.
pub fn a_json(p: &Proyecto) -> String {
    resumen(p).escribir()
}
