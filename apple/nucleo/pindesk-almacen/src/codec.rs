//! **Lo que pasa de un `Mensaje` a las columnas del almacen**, sin tocar el
//! disco (`CodecSqlite.kt`): la linea JSON, el tipo de documento de
//! registros, el texto normalizado para la busqueda y las celdas tipadas de
//! una fila de coleccion.

use pindesk_bases::formato::documento::DocumentoDeRegistros;
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

use crate::contrato::{Mensaje, ValorDeFila};

// Tipos de la columna `valores.tipo` (los de Android).
pub const T_TEXTO: i64 = 0;
pub const T_NUMERO: i64 = 1;
pub const T_CASILLA: i64 = 2;
pub const T_FECHA: i64 = 3;
pub const T_LISTA: i64 = 4;
pub const T_OTRO: i64 = 5;

/// La celda que marca la fila (propiedad vacia).
pub const PROPIEDAD_FILA: &str = "";

/// La linea de `guardados.jsonl` de un mensaje (la de `cuaderno::anadir`).
pub fn linea_de(m: &Mensaje) -> String {
    serde_json::to_string(m).unwrap_or_default()
}

/// Un mensaje de una linea, como lo lee el cuaderno (con su rescate de
/// claves repetidas); `None` si la linea no se entiende.
pub fn mensaje_de(linea: &str) -> Option<Mensaje> {
    let mut c = pindesk_proyecto::cuaderno::Cuaderno::leer(linea);
    if c.lineas_rotas == 0 && c.mensajes.len() == 1 {
        c.mensajes.pop()
    } else {
        None
    }
}

/// El tipo de documento de registros (§4.3) del texto: `fila`, `basedatos`,
/// `pagina`, o `None`.
pub fn doc(m: &Mensaje) -> Option<String> {
    DocumentoDeRegistros::tipo_de(Some(&m.texto))
}

/// Sin tildes ni mayusculas (especificacion §6.4): lo ASCII por el camino
/// rapido; lo demas por NFD sin las marcas combinantes, con las ligaduras
/// de Android.
pub fn normal(s: &str) -> String {
    if s.is_ascii() {
        return s.to_ascii_lowercase();
    }
    let sin_marcas: String = s.nfd().filter(|c| !is_combining_mark(*c)).collect();
    let mut sb = String::with_capacity(sin_marcas.len());
    for c in sin_marcas.to_lowercase().chars() {
        match c {
            'ß' => sb.push_str("ss"),
            'æ' => sb.push_str("ae"),
            'œ' => sb.push_str("oe"),
            'ø' => sb.push('o'),
            'ł' => sb.push('l'),
            'đ' => sb.push('d'),
            'ı' => sb.push('i'),
            otro => sb.push(otro),
        }
    }
    sb
}

/// Las palabras de un texto: normalizado y partido por todo lo que no sea
/// letra o cifra. La misma regla para el indice y para lo que se busca.
pub fn palabras(texto: &str) -> Vec<String> {
    normal(texto)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// La consulta FTS4: cada palabra como principio de palabra, todas
/// obligatorias. Solo letras y cifras. `None` si no queda ninguna.
pub fn consulta_fts(texto: &str) -> Option<String> {
    let mut p = palabras(texto);
    let mut vistas = std::collections::HashSet::new();
    p.retain(|x| vistas.insert(x.clone()));
    if p.is_empty() {
        return None;
    }
    Some(
        p.iter()
            .map(|x| format!("{x}*"))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

// ---- La coincidencia por subcadena de `AlmacenJsonl.buscar` de Android
// (`normalizar`, `palabrasDe`, `textoDeBusqueda`, `casa`): la que firma
// `sqlite::firma` y la que tendria que dar quien sirva esa busqueda.

/// Como `AlmacenJsonl.normalizar` de Android: en minusculas, NFD y sin las
/// marcas sin espacio (categoria general `Mn`, la `\p{Mn}` de Java). Sin las
/// ligaduras de [`normal`], que es la del indice FTS.
pub fn normalizar_para_subcadena(s: &str) -> String {
    use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
    s.to_lowercase()
        .nfd()
        .filter(|c| c.general_category() != GeneralCategory::NonspacingMark)
        .collect()
}

/// Las palabras de una consulta (`palabrasDe`): normalizada y partida solo
/// por espacio, tabulador y salto de linea.
pub fn palabras_de(consulta: &str) -> Vec<String> {
    normalizar_para_subcadena(consulta)
        .split([' ', '\t', '\n'])
        .filter(|p| !p.is_empty())
        .map(str::to_string)
        .collect()
}

/// El texto de un mensaje en el que se busca, ya normalizado
/// (`textoDeBusqueda`): texto, nombre y transcripcion.
pub fn texto_de_busqueda(m: &Mensaje) -> String {
    normalizar_para_subcadena(&format!(
        "{}\n{}\n{}",
        m.texto,
        m.nombre,
        m.transcripcion.as_deref().unwrap_or("")
    ))
}

/// Si `m` lleva todas las `palabras` como subcadena (`casa`).
pub fn casa(m: &Mensaje, palabras: &[String]) -> bool {
    let t = texto_de_busqueda(m);
    palabras.iter().all(|p| t.contains(p.as_str()))
}

/// Lo mismo en memoria: cada palabra buscada empieza alguna del texto.
pub fn coincide(del_texto: &[String], buscadas: &[String]) -> bool {
    buscadas
        .iter()
        .all(|b| del_texto.iter().any(|p| p.starts_with(b.as_str())))
}

fn registro(l: &str) -> Option<serde_json::Map<String, Value>> {
    if !l.starts_with('{') {
        return None;
    }
    match serde_json::from_str::<Value>(l).ok()? {
        Value::Object(o) => Some(o),
        _ => None,
    }
}

fn textos_de(v: &Value, sb: &mut String) {
    match v {
        Value::String(s) => {
            sb.push_str(s);
            sb.push('\n');
        }
        Value::Array(l) => l.iter().for_each(|e| textos_de(e, sb)),
        Value::Object(o) => {
            for k in ["n", "i", "u"] {
                if let Some(Value::String(s)) = o.get(k) {
                    sb.push_str(s);
                    sb.push('\n');
                }
            }
        }
        _ => {}
    }
}

/// El texto que entra en el indice de busqueda, ya normalizado. En una
/// fila o pagina de coleccion, los textos de dentro (no el JSON).
pub fn texto_buscable(m: &Mensaje) -> String {
    let mut sb = String::new();
    if doc(m).is_some() {
        for l in m.texto.split('\n') {
            let Some(o) = registro(l) else { continue };
            match o.get("k").and_then(Value::as_str) {
                Some("x") => {
                    if let Some(v) = o.get("v") {
                        textos_de(v, &mut sb);
                    }
                }
                Some("b") => {
                    if let Some(Value::String(s)) = o.get("x") {
                        sb.push_str(s);
                        sb.push('\n');
                    }
                }
                Some("cab" | "p" | "op" | "v") => {
                    if let Some(Value::String(s)) = o.get("nombre") {
                        sb.push_str(s);
                        sb.push('\n');
                    }
                }
                _ => {}
            }
        }
    } else {
        sb.push_str(&m.texto);
    }
    if !m.nombre.is_empty() {
        sb.push('\n');
        sb.push_str(&m.nombre);
    }
    if let Some(t) = &m.transcripcion {
        sb.push('\n');
        sb.push_str(t);
    }
    palabras(&sb).join(" ")
}

/// Una celda (o un elemento de una lista) de la tabla `valores`.
#[derive(Debug, Clone, PartialEq)]
pub struct Celda {
    pub propiedad: String,
    pub n: i64,
    pub tipo: i64,
    pub num: Option<f64>,
    pub txt: Option<String>,
    pub aux: Option<String>,
}

fn txt(o: &serde_json::Map<String, Value>, k: &str) -> Option<String> {
    match o.get(k)? {
        Value::Null => None,
        Value::String(s) => Some(s.clone()),
        otro => Some(otro.to_string()),
    }
}

fn escalar(prop: &str, n: i64, p: &Value) -> Celda {
    let c = |tipo, num, txt| Celda {
        propiedad: prop.to_string(),
        n,
        tipo,
        num,
        txt,
        aux: None,
    };
    match p {
        Value::String(s) => c(T_TEXTO, None, Some(s.clone())),
        Value::Bool(b) => c(T_CASILLA, Some(if *b { 1.0 } else { 0.0 }), None),
        Value::Number(x) => c(T_NUMERO, x.as_f64(), None),
        otro => c(T_OTRO, None, Some(otro.to_string())),
    }
}

fn celdas_de(prop: &str, v: &Value, salida: &mut Vec<Celda>) {
    match v {
        Value::Null => {}
        Value::Array(l) => {
            for (i, e) in l.iter().enumerate() {
                let i = i as i64;
                salida.push(match e {
                    Value::Object(o) => Celda {
                        propiedad: prop.to_string(),
                        n: i,
                        tipo: T_LISTA,
                        num: None,
                        txt: txt(o, "id")
                            .or_else(|| txt(o, "m"))
                            .or_else(|| txt(o, "u"))
                            .or_else(|| Some(e.to_string())),
                        aux: txt(o, "n"),
                    },
                    Value::Array(_) => Celda {
                        propiedad: prop.to_string(),
                        n: i,
                        tipo: T_LISTA,
                        num: None,
                        txt: Some(e.to_string()),
                        aux: None,
                    },
                    p => Celda {
                        tipo: T_LISTA,
                        ..escalar(prop, i, p)
                    },
                });
            }
        }
        Value::Object(o) => {
            let c = if matches!(o.get("i"), Some(x) if !x.is_array() && !x.is_object()) {
                Celda {
                    propiedad: prop.to_string(),
                    n: 0,
                    tipo: T_FECHA,
                    num: None,
                    txt: txt(o, "i"),
                    aux: txt(o, "f"),
                }
            } else if let Some(Value::Number(x)) = o.get("n") {
                Celda {
                    propiedad: prop.to_string(),
                    n: 0,
                    tipo: T_NUMERO,
                    num: x.as_f64(),
                    txt: None,
                    aux: None,
                }
            } else {
                Celda {
                    propiedad: prop.to_string(),
                    n: 0,
                    tipo: T_OTRO,
                    num: None,
                    txt: Some(v.to_string()),
                    aux: None,
                }
            };
            salida.push(c);
        }
        p => salida.push(escalar(prop, 0, p)),
    }
}

/// Las celdas de una fila de coleccion y su coleccion; `None` si `m` no es
/// una fila.
pub fn celdas(m: &Mensaje) -> Option<(String, Vec<Celda>)> {
    if doc(m).as_deref() != Some("fila") {
        return None;
    }
    let mut base = None;
    let mut salida = Vec::new();
    for l in m.texto.split('\n') {
        let Some(o) = registro(l) else { continue };
        match o.get("k").and_then(Value::as_str) {
            Some("cab") => base = o.get("base").and_then(Value::as_str).map(str::to_string),
            Some("x") => {
                if let (Some(id), Some(v)) = (o.get("id").and_then(Value::as_str), o.get("v")) {
                    celdas_de(id, v, &mut salida);
                }
            }
            _ => {}
        }
    }
    let coleccion = base?;
    salida.push(Celda {
        propiedad: PROPIEDAD_FILA.into(),
        n: 0,
        tipo: T_OTRO,
        num: Some(m.cuando as f64),
        txt: None,
        aux: None,
    });
    Some((coleccion, salida))
}

/// Los valores de `propiedad` en `filas` (en su orden), sin la tabla.
pub fn valores_de(filas: &[Mensaje], propiedad: &str) -> Vec<ValorDeFila> {
    let mut salida = Vec::new();
    for m in filas {
        for l in m.texto.split('\n') {
            let Some(o) = registro(l) else { continue };
            if o.get("k").and_then(Value::as_str) != Some("x")
                || o.get("id").and_then(Value::as_str) != Some(propiedad)
            {
                continue;
            }
            let Some(v) = o.get("v") else { continue };
            let texto = match v {
                Value::String(s) => Some(s.clone()),
                Value::Array(l) => Some(
                    l.iter()
                        .map(|e| e.as_str().map_or_else(|| e.to_string(), str::to_string))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                _ => None,
            };
            salida.push(ValorDeFila {
                fila: m.codigo_unico(),
                valor: v.clone(),
                numero: v.as_f64(),
                texto,
            });
        }
    }
    salida
}

/// Lo que ensena la lista de chats debajo del nombre.
pub fn vista_previa(m: &Mensaje) -> String {
    // Sin el marcador de tarea (`🔗xxxx`), como `CodecSqlite.vistaPrevia`.
    let visible = crate::marcador::visible(&m.texto);
    let t: &str = if visible.trim().is_empty() {
        &m.nombre
    } else {
        &visible
    };
    t.lines()
        .find(|l| !l.trim().is_empty())
        .unwrap_or("")
        .chars()
        .take(120)
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn normal_y_palabras_como_android() {
        assert_eq!(normal("Hormigón ÑANDÚ Straße"), "hormigon nandu strasse");
        assert_eq!(palabras("¿«Viga» de 30x40?"), vec!["viga", "de", "30x40"]);
        assert_eq!(consulta_fts("obra Obra viga"), Some("obra* viga*".into()));
        assert_eq!(consulta_fts("¡¿?!"), None);
        let t = palabras("Las obras del puente");
        assert!(coincide(&t, &palabras("obra pue")));
        assert!(!coincide(&t, &palabras("obra rio")));
    }

    #[test]
    fn celdas_de_una_fila() {
        let m = Mensaje {
            texto: "{\"base\":\"B\",\"doc\":\"fila\",\"formato\":1,\"k\":\"cab\"}\n{\"id\":\"n\",\"k\":\"x\",\"v\":2.5}\n{\"id\":\"t\",\"k\":\"x\",\"v\":[\"a\",\"b\"]}\n{\"id\":\"f\",\"k\":\"x\",\"v\":{\"i\":\"2026-12-01\"}}".into(),
            cuando: 7,
            ..Default::default()
        };
        let (b, c) = celdas(&m).unwrap();
        assert_eq!(b, "B");
        assert_eq!(c.len(), 5);
        assert_eq!(c[0].num, Some(2.5));
        assert_eq!(c[1].tipo, T_LISTA);
        assert_eq!(c[3].tipo, T_FECHA);
        assert_eq!(c[4].num, Some(7.0));
        let v = valores_de(std::slice::from_ref(&m), "t");
        assert_eq!(v[0].texto.as_deref(), Some("a\nb"));
        assert_eq!(texto_buscable(&m), "a b 2026 12 01");
    }
}
