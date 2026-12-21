//! **«Guardar coleccion como plantilla»** (`PlantillasPropias.kt` y
//! `DocumentoDePlantilla` de `PlantillasEnMesa.kt`, §10.3). Puro.
//!
//! Se guarda el esquema, las vistas, las plantillas de fila y, si se pide,
//! las filas como ejemplo. Lo que no tiene sentido fuera de la coleccion se
//! quita: los permisos, lo borrado, la coleccion que la contenia y las
//! relaciones de las filas con otras filas.
//!
//! **El documento `plantilla`**: la plantilla escrita como un registro JSON
//! por linea, con los mismos registros que una `basedatos` (asi la
//! sincronizacion la junta registro a registro) y un registro `ej` por fila
//! de ejemplo. No es una `basedatos` a proposito: no se lista como
//! coleccion.

use crate::formato::codecs::{basedatos, fila as codec_fila};
use crate::formato::documento::{self, DocumentoDeRegistros};
use crate::json::{Json, Objeto};
use crate::modelo::*;
use crate::servicios::PlantillaDeBase;

pub const PREFIJO: &str = "propia:";
pub const DOC: &str = "plantilla";
const EJEMPLO: &str = "ej";

pub fn desde_coleccion(
    base: &Base,
    filas: &[Fila],
    id: &str,
    nombre: &str,
    con_filas: bool,
) -> PlantillaDeBase {
    let vivas: Vec<Propiedad> = base
        .propiedades
        .iter()
        .filter(|p| p.borrada.is_none())
        .cloned()
        .collect();
    let mut esquema = base.clone();
    esquema.id = IdBase::new(format!("{PREFIJO}{id}"));
    esquema.nombre = nombre.into();
    esquema.chat = String::new();
    esquema.dentro_de = None;
    esquema.permisos = Permisos::default();
    esquema.vistas = base
        .vistas
        .iter()
        .filter(|v| v.borrada.is_none())
        .map(|v| Vista {
            manual: Default::default(),
            ..v.clone()
        })
        .collect();
    esquema.plantillas = base
        .plantillas
        .iter()
        .filter(|p| p.borrada.is_none())
        .cloned()
        .collect();
    let relaciones: Vec<IdProp> = vivas
        .iter()
        .filter(|p| p.tipo == TipoProp::Relacion)
        .map(|p| p.id.clone())
        .collect();
    esquema.propiedades = vivas;
    let ejemplos = if con_filas {
        filas
            .iter()
            .map(|f| {
                let mut f = f.clone();
                f.valores.retain(|k, v| {
                    !relaciones.contains(k)
                        && esquema.propiedad(k).is_some()
                        && !matches!(v, Valor::Relacion(_))
                });
                f
            })
            .collect()
    } else {
        Vec::new()
    };
    PlantillaDeBase {
        id: id.into(),
        nombre: nombre.into(),
        esquema,
        filas_de_ejemplo: ejemplos,
    }
}

/// Cuantas relaciones con otras colecciones de usuario tiene (se avisa: al
/// usarla apuntaran a la misma coleccion de antes).
pub fn relaciones_con_otras(p: &PlantillaDeBase) -> usize {
    p.esquema
        .vivas()
        .iter()
        .filter(|x| {
            matches!(&x.config, ConfigProp::Relacion { destino, .. } if !destino.es_del_sistema())
        })
        .count()
}

fn sin_meta() -> MetaFila {
    MetaFila::simple(0, 0, None, None, "")
}

/// El documento `plantilla` de `p`, creada en `creada` (ms).
pub fn escribir(p: &PlantillaDeBase, creada: i64) -> String {
    let mut esquema = p.esquema.clone();
    esquema.nombre = p.nombre.clone();
    let Some(d) = DocumentoDeRegistros::leer(&basedatos::escribir(&esquema)) else {
        return String::new();
    };
    let mut cab = d.cabecera.clone();
    cab.insert("doc".into(), Json::Texto(DOC.into()));
    cab.insert("plantilla".into(), Json::Texto(p.id.clone()));
    cab.insert("creada".into(), Json::Numero(creada.to_string()));
    let mut registros: Vec<Objeto> = d.registros.iter().map(|r| r.json.clone()).collect();
    for (i, f) in p.filas_de_ejemplo.iter().enumerate() {
        let id = IdFila::new(format!("e{i:04}"));
        let mut f = f.clone();
        f.id = id.clone();
        f.base = esquema.id.clone();
        f.meta = sin_meta();
        let mut o = Objeto::new();
        o.insert("doc".into(), Json::Texto(codec_fila::escribir(&f)));
        o.insert("id".into(), Json::Texto(id.0.clone()));
        o.insert("k".into(), Json::Texto(EJEMPLO.into()));
        registros.push(o);
    }
    documento::escribir(&cab, &registros, &d.sueltas)
}

/// La plantilla de `texto`; nada si no es un documento `plantilla` o su
/// esquema no se entiende.
pub fn leer(texto: &str) -> Option<PlantillaDeBase> {
    let d = DocumentoDeRegistros::leer(texto).filter(|d| d.tipo() == Some(DOC))?;
    let id = d.cabecera.get("plantilla")?.como_texto()?.to_string();
    let mut cab = d.cabecera.clone();
    cab.remove("plantilla");
    cab.remove("creada");
    cab.insert("doc".into(), Json::Texto(basedatos::DOC.into()));
    let registros: Vec<Objeto> = d
        .registros
        .iter()
        .filter(|r| r.k != EJEMPLO)
        .map(|r| r.json.clone())
        .collect();
    let texto_base = documento::escribir(&cab, &registros, &d.sueltas);
    let esquema = basedatos::leer(&texto_base, &IdBase::new(format!("{PREFIJO}{id}")), "").ok()?;
    let filas = d
        .registros
        .iter()
        .filter(|r| r.k == EJEMPLO)
        .filter_map(|r| {
            let doc = r.json.get("doc")?.como_texto()?;
            let mut f = codec_fila::leer(doc, &IdFila::new(r.id.clone()), &sin_meta(), &|p| {
                esquema.propiedad(p).cloned()
            })
            .ok()?;
            f.base = esquema.id.clone();
            Some(f)
        })
        .collect();
    Some(PlantillaDeBase {
        id,
        nombre: esquema.nombre.clone(),
        esquema,
        filas_de_ejemplo: filas,
    })
}

/// Cuando se creo (ordena la lista igual en todos los aparatos).
pub fn creada(texto: &str) -> Option<i64> {
    let d = DocumentoDeRegistros::leer(texto).filter(|d| d.tipo() == Some(DOC))?;
    match d.cabecera.get("creada")? {
        Json::Numero(n) => n.parse().ok(),
        _ => None,
    }
}
