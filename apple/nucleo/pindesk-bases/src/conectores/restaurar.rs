//! **Restaurar una copia JSON** (`Restaurar.kt`) como coleccion nueva: el
//! esquema entero (propiedades con sus ids, opciones, vistas con su orden
//! manual, plantillas, reglas) y cada fila con su id, su marca de creacion,
//! su padre, sus valores y su cuerpo. Con los mismos ids, las relaciones
//! dentro de la coleccion y el orden manual siguen apuntando bien. Un solo
//! lote: deshacer de un toque.

use crate::modelo::{IdBase, IdFila};
use crate::repositorio::RepositorioDeBases;
use crate::servicios::{Operacion, PlantillaDeBase};

use super::formato_json::Coleccion;
use super::importador::ErrorDeImportacion;

#[derive(Clone, Debug, PartialEq)]
pub struct Restaurada {
    pub base: Option<IdBase>,
    pub filas: Vec<IdFila>,
    pub error: Option<ErrorDeImportacion>,
}

pub fn coleccion(
    repo: &mut dyn RepositorioDeBases,
    c: &Coleccion,
    dentro_de: Option<IdFila>,
    nombre: Option<&str>,
) -> Restaurada {
    let nombre = nombre.unwrap_or(&c.base.nombre).to_string();
    let id = repo.crear_base(
        &nombre,
        dentro_de,
        Some(&PlantillaDeBase {
            id: "copia".into(),
            nombre: nombre.clone(),
            esquema: c.base.clone(),
            filas_de_ejemplo: Vec::new(),
        }),
    );
    if c.filas.is_empty() {
        return Restaurada {
            base: Some(id),
            filas: Vec::new(),
            error: None,
        };
    }
    let ops = c
        .filas
        .iter()
        .map(|f| Operacion::CrearFila {
            base: id.clone(),
            valores: f
                .valores
                .iter()
                .filter(|(p, _)| c.base.propiedad(p).is_none_or(|x| !x.tipo.es_calculado()))
                .map(|(p, v)| (p.clone(), v.clone()))
                .collect(),
            cuerpo: f.cuerpo.clone(),
            plantilla: None,
            id: Some(f.id.clone()),
            marca: Some(f.meta.marca()),
            padre: f.meta.padre.clone(),
        })
        .collect();
    match repo.aplicar(&Operacion::Lote {
        base: id.clone(),
        ops,
        etiqueta: "restaurar".into(),
    }) {
        Ok(a) => Restaurada {
            base: Some(id),
            filas: a.creadas,
            error: None,
        },
        Err(_) => Restaurada {
            base: Some(id),
            filas: Vec::new(),
            error: Some(ErrorDeImportacion::NoSePudoEscribir),
        },
    }
}
