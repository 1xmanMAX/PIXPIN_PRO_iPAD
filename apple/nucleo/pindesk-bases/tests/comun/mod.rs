//! Lee `tests/datos/casos-formulas.json` (copia sin tocar de
//! `docs/casos-formulas.json` de Android, commit de139b00; `CasosDeFormulas.kt`):
//! las colecciones de muestra, `ahora` y los casos. Lo usan el ejecutor de
//! casos, el fuzz, la prueba de rendimiento y las pruebas de formulas.

#![allow(dead_code)]

use std::collections::{BTreeMap, HashMap};
use std::sync::Arc;

use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formato::{basedatos, valores_en_disco};
use pindesk_bases::formulas::{Ahora, Contexto, ResolverRelacion};
use pindesk_bases::json::{self, Json, Objeto};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_bases::servicios::Dato;

pub const ARCHIVO: &str = include_str!("../datos/casos-formulas.json");

pub struct Coleccion {
    pub base: Arc<Base>,
    pub esquema: Arc<Vec<Propiedad>>,
    pub filas: Arc<InstantaneaFilas>,
}

pub struct Juego {
    pub colecciones: Vec<Coleccion>,
    pub ahora: Ahora,
    pub casos: Vec<Objeto>,
}

impl Juego {
    pub fn col(&self, id: &str) -> &Coleccion {
        self.colecciones
            .iter()
            .find(|c| c.base.id.as_str() == id)
            .unwrap_or_else(|| panic!("coleccion {id}"))
    }

    pub fn resolver(&self) -> impl ResolverRelacion + '_ {
        move |b: &IdBase| {
            self.colecciones
                .iter()
                .find(|c| &c.base.id == b)
                .map(|c| c.esquema.clone())
        }
    }

    pub fn contexto(&self) -> Contexto {
        self.contexto_en(self.ahora.clone())
    }

    pub fn contexto_en(&self, ahora: Ahora) -> Contexto {
        let filas: HashMap<IdBase, Arc<InstantaneaFilas>> = self
            .colecciones
            .iter()
            .map(|c| (c.base.id.clone(), c.filas.clone()))
            .collect();
        let bases: HashMap<IdBase, Arc<Base>> = self
            .colecciones
            .iter()
            .map(|c| (c.base.id.clone(), c.base.clone()))
            .collect();
        let mut ctx = Contexto::new(
            ahora,
            Arc::new(move |b| filas.get(b).cloned()),
            Arc::new(move |b| bases.get(b).cloned()),
        );
        ctx.yo = ["ap:K7Q2".to_string()].into();
        ctx
    }
}

fn texto_de(o: &Objeto, k: &str) -> Option<String> {
    match o.get(k)? {
        Json::Lista(_) | Json::Objeto(_) => None,
        j => j.contenido(),
    }
}

pub fn texto(o: &Objeto, k: &str) -> Option<String> {
    texto_de(o, k)
}

pub fn entero(o: &Objeto, k: &str) -> i32 {
    texto_de(o, k)
        .and_then(|t| t.parse().ok())
        .unwrap_or_else(|| panic!("entero {k}"))
}

pub fn objeto<'a>(o: &'a Objeto, k: &str) -> Option<&'a Objeto> {
    o.get(k).and_then(Json::como_objeto)
}

pub fn cargar() -> Juego {
    let raiz = json::leer(ARCHIVO).expect("json");
    let raiz = raiz.como_objeto().expect("objeto");
    let cols = match raiz.get("colecciones") {
        Some(Json::Lista(l)) => l
            .iter()
            .map(|c| coleccion(c.como_objeto().unwrap()))
            .collect(),
        _ => panic!("colecciones"),
    };
    let ahora = Ahora::leer(&texto(raiz, "ahora").unwrap()).expect("ahora");
    let casos = match raiz.get("casos") {
        Some(Json::Lista(l)) => l.iter().map(|c| c.como_objeto().unwrap().clone()).collect(),
        _ => panic!("casos"),
    };
    Juego {
        colecciones: cols,
        ahora,
        casos,
    }
}

fn coleccion(o: &Objeto) -> Coleccion {
    let id = IdBase::new(texto(o, "id").unwrap());
    let registros = match o.get("registros") {
        Some(Json::Lista(l)) => l.iter().map(json::escribir).collect::<Vec<_>>().join("\n"),
        _ => panic!("registros"),
    };
    let chat = format!("chat-{id}");
    let base = basedatos::leer(&registros, &id, &chat)
        .ok()
        .unwrap_or_else(|| panic!("no se lee la coleccion {id}"));
    let mut filas = Vec::new();
    if let Some(Json::Lista(l)) = o.get("filas") {
        for e in l {
            let f = e.como_objeto().unwrap();
            let mut valores = BTreeMap::new();
            for (k, v) in objeto(f, "x").unwrap() {
                let p = base
                    .propiedades
                    .iter()
                    .find(|p| p.id.as_str() == k)
                    .unwrap_or_else(|| panic!("propiedad {k}"));
                let valor = valores_en_disco::leer(p.tipo, v)
                    .unwrap_or_else(|| panic!("valor {k} = {v:?}"));
                valores.insert(p.id.clone(), valor);
            }
            let creado: i64 = texto(f, "creado").unwrap().parse().unwrap();
            let editado: i64 = texto(f, "editado").map_or(creado, |t| t.parse().unwrap());
            let creado_por = texto(f, "creadoPor");
            filas.push(Fila::nueva(
                IdFila::new(texto(f, "id").unwrap()),
                id.clone(),
                valores,
                Vec::new(),
                MetaFila::simple(creado, editado, creado_por.as_deref(), None, &chat),
            ));
        }
    }
    Coleccion {
        esquema: Arc::new(base.propiedades.clone()),
        filas: Arc::new(InstantaneaFilas::de(id, filas, 1)),
        base: Arc::new(base),
    }
}

fn instante(t: &str, z: Option<&str>) -> Instante {
    match t.split_once('T') {
        Some((d, h)) => Instante::con_hora(Dia::leer(d).unwrap(), Hora::leer(h).unwrap(), z),
        None => Instante::dia(Dia::leer(t).unwrap()),
    }
}

/// El dato esperado de un caso (`{num}`, `{txt}`, `{log}`, `{fecha}`, `{lista}`, `{vacio}`).
pub fn dato(e: &Objeto) -> Dato {
    if let Some(n) = texto(e, "num") {
        Dato::Num(Decimal::leer(&n).unwrap_or_else(|| panic!("numero {n}")))
    } else if let Some(t) = texto(e, "txt") {
        Dato::Txt(t)
    } else if let Some(l) = texto(e, "log") {
        Dato::Logico(l == "true")
    } else if let Some(f) = objeto(e, "fecha") {
        let z = texto(f, "z");
        Dato::Fecha {
            inicio: instante(&texto(f, "i").unwrap(), z.as_deref()),
            fin: texto(f, "f").map(|x| instante(&x, z.as_deref())),
        }
    } else if let Some(Json::Lista(l)) = e.get("lista") {
        Dato::Lista(l.iter().map(|x| dato(x.como_objeto().unwrap())).collect())
    } else if e.contains_key("vacio") {
        Dato::Vacio
    } else {
        panic!("dato desconocido: {e:?}")
    }
}

/// Igualdad de datos para las pruebas: los numeros por valor, las listas elemento a elemento.
pub fn iguales(a: &Dato, b: &Dato) -> bool {
    match (a, b) {
        (Dato::Num(x), Dato::Num(y)) => x == y || x.cmp(y) == std::cmp::Ordering::Equal,
        (Dato::Lista(x), Dato::Lista(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| iguales(p, q))
        }
        _ => a == b,
    }
}
