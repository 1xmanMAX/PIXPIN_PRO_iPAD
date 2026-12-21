//! **La copia completa de una coleccion en JSON** (`FormatoJson.kt`, §8.4:
//! «se vuelve a importar sin perdida») y el **JSON de fuera**
//! (`LectorJson`).
//!
//! La copia es el documento de la base y el de cada fila **tal como van en
//! disco** (§4.3), cada linea como objeto JSON (o como cadena si no lo es:
//! las lineas que se conservan sin entender), mas la meta de cada fila. Asi
//! la ida y vuelta es exacta por construccion. Una fila por linea:
//!
//! ```text
//! {"formato":"pindesk-coleccion","version":1,"id":"…","chat":"…",
//! "base":[{"doc":"basedatos",…,"k":"cab"},{"id":"tit001","k":"p",…},…],
//! "filas":[
//! {"doc":[…],"id":"…","meta":{…}},
//! …
//! ]}
//! ```

use std::io::{self, Write};

use crate::formato::{basedatos, fila};
use crate::json::{self, Json, Objeto};
use crate::modelo::{Base, Fila, IdBase, IdFila, MetaFila};

use super::TablaImportada;
use super::detector_de_tipos;
use super::lector_csv::{Tablas, extension};
use super::lector_de_celdas::OrdenFecha;

pub const FORMATO: &str = "pindesk-coleccion";
pub const VERSION: i32 = 1;

#[derive(Clone, Debug, PartialEq)]
pub struct Coleccion {
    pub base: Base,
    pub filas: Vec<Fila>,
}

// ─────────────── Escribir ───────────────

pub fn texto(base: &Base, filas: &[Fila]) -> String {
    let mut v = Vec::new();
    escribir(base, filas, &mut v).expect("escribir en memoria");
    String::from_utf8(v).expect("UTF-8")
}

pub fn escribir<'a, W: Write>(
    base: &Base,
    filas: impl IntoIterator<Item = &'a Fila>,
    w: &mut W,
) -> io::Result<()> {
    let mut sb = String::new();
    sb.push_str("{\"formato\":\"");
    sb.push_str(FORMATO);
    sb.push_str("\",\"version\":");
    sb.push_str(&VERSION.to_string());
    sb.push_str(",\"id\":");
    json::cadena(base.id.as_str(), &mut sb);
    sb.push_str(",\"chat\":");
    json::cadena(&base.chat, &mut sb);
    sb.push_str(",\n\"base\":");
    json::escribir_en(&lineas(&basedatos::escribir(base)), &mut sb);
    sb.push_str(",\n\"filas\":[");
    w.write_all(sb.as_bytes())?;
    let mut alguna = false;
    for f in filas {
        sb.clear();
        sb.push_str(if alguna { ",\n" } else { "\n" });
        alguna = true;
        let mut meta = Objeto::new();
        meta.insert("aparato".into(), Json::texto(&f.meta.aparato_creador));
        meta.insert("chat".into(), Json::texto(&f.meta.chat));
        meta.insert("creado".into(), Json::entero(f.meta.creado));
        meta.insert(
            "creadoPor".into(),
            f.meta
                .creado_por
                .clone()
                .map(Json::Texto)
                .unwrap_or(Json::Nulo),
        );
        meta.insert("editado".into(), Json::entero(f.meta.editado));
        meta.insert(
            "editadoPor".into(),
            f.meta
                .editado_por
                .clone()
                .map(Json::Texto)
                .unwrap_or(Json::Nulo),
        );
        if let Some(p) = &f.meta.padre {
            meta.insert("padre".into(), Json::texto(p.as_str()));
        }
        let mut o = Objeto::new();
        o.insert("doc".into(), lineas(&fila::escribir(f)));
        o.insert("id".into(), Json::texto(f.id.as_str()));
        o.insert("meta".into(), Json::Objeto(meta));
        json::escribir_en(&Json::Objeto(o), &mut sb);
        w.write_all(sb.as_bytes())?;
    }
    w.write_all(if alguna { b"\n]}\n" } else { b"]}\n" })
}

/// Cada linea del documento: su objeto si se vuelve a escribir igual; si
/// no, la linea literal.
fn lineas(doc: &str) -> Json {
    Json::Lista(
        doc.split('\n')
            .map(|l| match json::objeto(l) {
                Some(o) if json::escribir_objeto(&o) == l => Json::Objeto(o),
                _ => Json::texto(l),
            })
            .collect(),
    )
}

// ─────────────── Leer ───────────────

pub fn es_propio(e: &Json) -> bool {
    e.como_objeto()
        .and_then(|o| o.get("formato"))
        .and_then(Json::contenido)
        .is_some_and(|f| f == FORMATO)
}

/// `None` si no es el formato propio o no se entiende.
pub fn leer(texto: &str) -> Option<Coleccion> {
    leer_json(&json::leer(
        texto.strip_prefix('\u{feff}').unwrap_or(texto),
    )?)
}

pub fn leer_json(e: &Json) -> Option<Coleccion> {
    if !es_propio(e) {
        return None;
    }
    let o = e.como_objeto()?;
    let id = o.get("id").and_then(primitivo)?;
    let chat = o.get("chat").and_then(primitivo).unwrap_or_default();
    let base = basedatos::leer(&texto_de(o.get("base")?)?, &IdBase::new(id), &chat).ok()?;
    let mut filas = Vec::new();
    if let Some(Json::Lista(lista)) = o.get("filas") {
        for fe in lista {
            let f = fe.como_objeto()?;
            let vacio = Objeto::new();
            let m = f.get("meta").and_then(Json::como_objeto).unwrap_or(&vacio);
            let s = |k: &str| m.get(k).and_then(Json::como_texto).map(str::to_string);
            let n = |k: &str| match m.get(k) {
                Some(Json::Numero(x)) => x.parse::<i64>().unwrap_or(0),
                _ => 0,
            };
            let meta = MetaFila {
                creado: n("creado"),
                editado: n("editado"),
                creado_por: s("creadoPor"),
                editado_por: s("editadoPor"),
                chat: s("chat").unwrap_or_else(|| base.chat.clone()),
                padre: s("padre").map(IdFila::new),
                aparato_creador: s("aparato").unwrap_or_default(),
            };
            let fid = IdFila::new(f.get("id").and_then(primitivo)?);
            let esquema = |p: &crate::modelo::IdProp| base.propiedad(p).cloned();
            filas.push(fila::leer(&texto_de(f.get("doc")?)?, &fid, &meta, &esquema).ok()?);
        }
    }
    Some(Coleccion { base, filas })
}

fn primitivo(e: &Json) -> Option<String> {
    match e {
        Json::Lista(_) | Json::Objeto(_) => None,
        otro => otro.contenido(),
    }
}

fn texto_de(e: &Json) -> Option<String> {
    let Json::Lista(l) = e else { return None };
    Some(
        l.iter()
            .map(|x| match x {
                Json::Texto(s) => s.clone(),
                otro => json::escribir(otro),
            })
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

// ─────────────── JSON de fuera ───────────────

pub fn puede_importar(mime: &str, nombre: &str) -> bool {
    extension(nombre) == "json" || mime == "application/json"
}

/// **JSON de fuera** (§8.4): un array de objetos (`[{"Nombre":"…"}, …]`),
/// tambien dentro de un objeto con una sola lista (`{"datos":[…]}`). Las
/// columnas son las claves en el orden en que aparecen; un valor anidado se
/// guarda como su JSON.
pub fn tabla(texto: &str) -> Option<TablaImportada> {
    let t = texto.strip_prefix('\u{feff}').unwrap_or(texto);
    tabla_de(&super::json_ordenado::leer(t)?)
}

fn tabla_de(e: &super::json_ordenado::Valor) -> Option<TablaImportada> {
    use super::json_ordenado::Valor as V;
    let es_lista_de_objetos = |v: &V| matches!(v, V::Lista(a) if !a.is_empty() && a.iter().all(|x| matches!(x, V::Objeto(_))));
    let lista: &Vec<V> = match e {
        V::Lista(a) => a,
        V::Objeto(o) => {
            let mut candidatas = o.iter().map(|(_, v)| v).filter(|v| es_lista_de_objetos(v));
            let una = candidatas.next()?;
            if candidatas.next().is_some() {
                return None;
            }
            let V::Lista(a) = una else { return None };
            a
        }
        _ => return None,
    };
    let mut claves: Vec<String> = Vec::new();
    for o in lista {
        if let V::Objeto(campos) = o {
            for (k, _) in campos {
                if !claves.contains(k) {
                    claves.push(k.clone());
                }
            }
        }
    }
    if claves.is_empty() {
        return None;
    }
    let filas: Vec<Vec<String>> = lista
        .iter()
        .filter_map(|o| match o {
            V::Objeto(c) => Some(
                claves
                    .iter()
                    .map(|k| celda(c.iter().find(|(x, _)| x == k).map(|(_, v)| v)))
                    .collect(),
            ),
            _ => None,
        })
        .collect();
    let tipos = detector_de_tipos::sugerir(&claves, &filas, '.', OrdenFecha::DiaMes);
    Some(TablaImportada {
        cabeceras: Tablas::cabeceras_limpias(&claves),
        filas,
        tipos_sugeridos: tipos,
    })
}

fn celda(v: Option<&super::json_ordenado::Valor>) -> String {
    use super::json_ordenado::Valor as V;
    match v {
        None | Some(V::Nulo) => String::new(),
        Some(V::Logico(b)) => b.to_string(),
        Some(V::Numero(s)) | Some(V::Texto(s)) => s.clone(),
        Some(V::Lista(a)) if a.iter().all(|x| matches!(x, V::Texto(_))) => a
            .iter()
            .map(|x| match x {
                V::Texto(s) => s.as_str(),
                _ => "",
            })
            .collect::<Vec<_>>()
            .join(", "),
        Some(otro) => json::escribir(&otro.a_json()),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn json_de_fuera_en_orden() {
        let t = tabla(r#"{"datos":[{"z":1,"a":"x"},{"a":"y","b":[1,2]}]}"#).unwrap();
        assert_eq!(t.cabeceras, vec!["z", "a", "b"]);
        assert_eq!(t.filas[1], vec!["", "y", "[1,2]"]);
        assert!(tabla("[1,2]").is_none());
        assert!(tabla("no").is_none());
    }
}
