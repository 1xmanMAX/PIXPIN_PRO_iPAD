//! **El adaptador de DeepSeek** (API compatible con OpenAI, `deepseek-flash`).
//!
//! El usuario pidio «DeepSeek 4.1 flash». Segun la pagina de modelos y
//! precios de DeepSeek (api-docs.deepseek.com/quick_start/pricing, mirada el
//! 13-oct-2026) el nombre de API es **`deepseek-flash`**, que hoy sirve
//! DeepSeek-V4.1-Flash-1214 (mirado otra vez el 1-ene-2027: el nombre no cambia y
//! se usa solo el ultimo); los nombres viejos `deepseek-v4-flash` y
//! `deepseek-v4-flash-vision-exp` aun se aceptan pero sus modelos se
//! retiraron. Contexto de 1M, piensa (por omision) o no, llama herramientas
//! y **ve imagenes** (guia de vision: bloques `image_url` con URL `data:`,
//! en los mensajes del usuario y en los resultados de herramienta, nunca en
//! los del asistente; Android `0ed8ffc8`). Si su API las rechaza, se baja un
//! escalon y se recuerda: [`vision`].
//!
//! Decisiones, segun sus guias:
//!
//! - **Pensar encendido** (`thinking: {type: enabled}`, esfuerzo `high`, el
//!   de fabrica) para tener el razonamiento visible en `reasoning_content`.
//!   Con herramientas su API **exige** devolver el `reasoning_content` de
//!   cada respuesta del asistente en las vueltas siguientes (400 si no): se
//!   guarda por id de llamada en la memoria del motor. Si aun asi contesta
//!   400 por el razonamiento (una conversacion vieja sin el), el motor
//!   repite la peticion **sin pensar**, que no lo pide.
//! - **Modo estricto en el agente** (1-ene-2027, [`estrictas`]): sus llamadas
//!   salen siempre con la forma del esquema. Solo existe en su URL beta y exige
//!   que TODOS los campos sean obligatorios: los opcionales van con «» cuando
//!   no se dijeron, y al volver se quitan ([`sin_vacios`]). El chat, con su
//!   catalogo entero, sigue sin el: reglas numeradas, un ejemplo de llamada y recordatorio final
//!   (`instrucciones.rs`), y la validacion estricta de siempre con reintento.
//! - `temperature`/`top_p` no se mandan: en modo pensar no tienen efecto.
//! - La conversacion va en la forma de `Mensaje::a_json` (es la de OpenAI).

use std::collections::HashMap;

use serde_json::{Value, json};

use crate::herramientas::Herramienta;
use crate::motor::{Mensaje, Peticion, Rol};

use super::{Proveedor, instrucciones, vision};

pub const URL: &str = "https://api.deepseek.com/chat/completions";
/// Donde funciona el modo estricto (guia «Tool Calls», mirada el 1-ene-2027).
pub const URL_ESTRICTA: &str = "https://api.deepseek.com/beta/chat/completions";
/// La lista de modelos (`GET /models`, no gasta tokens): la comprobacion
/// del puntito del estado de las IA (`nube::comprobar`).
pub const URL_MODELOS: &str = "https://api.deepseek.com/models";
pub const MODELO: &str = "deepseek-flash";
/// **El jefe con DeepSeek** (23-oct, `orquesta.rs`): DeepSeek-V4-Pro, mas
/// fuerte para planear y supervisar. Segun su pagina de modelos (mirada el
/// 23-oct) llama herramientas pero **no ve imagenes**.
pub const MODELO_PRO: &str = "deepseek-v4-pro";
pub const ESFUERZO: &str = "high";
/// Tope de salida de cada vuelta (el razonamiento cuenta dentro).
pub const MAX_TOKENS: u32 = 16_000;

/// **El cuerpo de la peticion.** `pensar`: el modo con razonamiento. Las
/// imagenes, con el escalon de ahora ([`vision::actual`]) y todas.
pub fn cuerpo(
    p: &Peticion,
    memoria: &HashMap<String, Value>,
    pensar: bool,
    max_tokens: u32,
) -> Value {
    cuerpo_con(p, memoria, pensar, max_tokens, vision::actual(), false)
}

/// [`cuerpo`] con **las imagenes** segun `escalon` ([`vision::Vision`]: en
/// su mensaje, del usuario o de herramienta; en un mensaje del usuario
/// detras de los resultados de la vuelta; o fuera) y, con `solo_la_ultima`
/// (la pildora), solo las de lo ultimo mirado. Nunca en uno del asistente.
pub fn cuerpo_con(
    p: &Peticion,
    memoria: &HashMap<String, Value>,
    pensar: bool,
    max_tokens: u32,
    escalon: vision::Vision,
    solo_la_ultima: bool,
) -> Value {
    let base = p
        .mensajes
        .first()
        .filter(|m| m.rol == Rol::Sistema)
        .map(Mensaje::texto_entero)
        .unwrap_or_default();
    // **Lo que cambia de una pregunta a otra, al final**: DeepSeek cobra mucho
    // menos lo que empieza igual que la vez anterior, y delante hacia que se
    // volviera a leer la conversacion entera.
    let (fijo, variable) = instrucciones::en_dos(Proveedor::DeepSeek, &base, &p.herramientas);
    let mut mensajes = vec![json!({"role": "system", "content": fijo})];
    mensajes.extend(vision::mensajes(
        &p.mensajes,
        escalon,
        solo_la_ultima,
        &mut |m, j| {
            // Una llamada escrita que se guardo como respuesta: fuera, o la imita.
            if m.rol == Rol::Asistente
                && let Some(t) = j["content"].as_str()
                && super::dsml::sin_marcas(t).len() < t.len()
            {
                j["content"] = json!(super::dsml::sin_marcas(t));
            }
            if !m.llamadas.is_empty() && j["content"].as_str().is_some_and(str::is_empty) {
                j["content"] = Value::Null;
            }
            if pensar && let Some(r) = m.llamadas.first().and_then(|l| memoria.get(&l.id)) {
                j["reasoning_content"] = r.clone();
            }
        },
    ));
    if !variable.is_empty() {
        mensajes.push(json!({"role": "system", "content": variable}));
    }
    let mut c = json!({
        "model": MODELO,
        "messages": mensajes,
        "max_tokens": max_tokens,
        "stream": true,
        "stream_options": {"include_usage": true},
        "thinking": {"type": if pensar { "enabled" } else { "disabled" }},
    });
    if pensar {
        c["reasoning_effort"] = json!(ESFUERZO);
    }
    if !p.herramientas.is_empty() {
        c["tools"] = Value::Array(p.herramientas.iter().map(Herramienta::a_json).collect());
        c["tool_choice"] = json!("auto");
    }
    c
}

/// **Las herramientas en modo estricto**, o `None` si alguna no se puede
/// (tienen que serlo todas): un objeto de campos libres.
pub fn estrictas(h: &[Herramienta]) -> Option<Vec<Value>> {
    h.iter()
        .map(|h| {
            let p = if h.parametros.get("properties").is_some() {
                estricto(&h.parametros)?
            } else if h.parametros.get("additionalProperties").and_then(Value::as_bool) == Some(true) {
                return None;
            } else {
                json!({"type": "object", "properties": {}, "required": [], "additionalProperties": false})
            };
            Some(json!({"type": "function", "function": {
                "name": h.nombre, "description": h.descripcion, "strict": true, "parameters": p}}))
        })
        .collect()
}

/// Lo que no se admite (o no hace falta) en un esquema estricto.
const NO_ADMITE: [&str; 9] =
    ["minLength", "maxLength", "minItems", "maxItems", "uniqueItems", "examples", "title", "$schema", "format"];

fn estricto(v: &Value) -> Option<Value> {
    let o = v.as_object()?;
    let mut s: serde_json::Map<String, Value> =
        o.iter().filter(|(k, _)| !NO_ADMITE.contains(&k.as_str())).map(|(k, v)| (k.clone(), v.clone())).collect();
    for k in ["anyOf", "oneOf"] {
        if let Some(Value::Array(l)) = s.remove(k) {
            s.insert("anyOf".into(), Value::Array(l.iter().map(estricto).collect::<Option<_>>()?));
        }
    }
    if let Some(i) = o.get("items") {
        s.insert("items".into(), estricto(i)?);
    }
    // Varios tipos a la vez, como alternativas.
    if let Some(Value::Array(tipos)) = o.get("type") {
        s.remove("type");
        let sueltos = tipos.iter().filter(|t| t.as_str() != Some("null")).map(|t| json!({"type": t})).collect();
        s.insert("anyOf".into(), Value::Array(sueltos));
    }
    if o.get("type").and_then(Value::as_str) == Some("array") && !s.contains_key("items") {
        return None;
    }
    if o.get("type").and_then(Value::as_str) == Some("object") {
        // Sin campos dichos puede llevar cualquiera: no se puede.
        let campos = o.get("properties")?.as_object()?;
        let obligatorios: Vec<&str> =
            o.get("required").and_then(Value::as_array).map(|r| r.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
        let mut nuevos = serde_json::Map::new();
        for (k, c) in campos {
            let c2 = estricto(c)?;
            nuevos.insert(k.clone(), if obligatorios.contains(&k.as_str()) { c2 } else { opcional(c2) });
        }
        s.insert("required".into(), nuevos.keys().cloned().map(Value::String).collect());
        s.insert("properties".into(), Value::Object(nuevos));
        s.insert("additionalProperties".into(), Value::Bool(false));
    }
    Some(Value::Object(s))
}

/// Un campo que puede faltar: «» si no se dijo.
fn opcional(mut c: Value) -> Value {
    const SI_NO: &str = "«» (texto vacío) si no lo dijo";
    let d = c.as_object_mut().and_then(|o| o.remove("description"));
    let d = d.as_ref().and_then(Value::as_str).filter(|d| !d.is_empty()).map_or(SI_NO.to_string(), |d| format!("{d}. {SI_NO}"));
    if c.get("type").and_then(Value::as_str) == Some("string") {
        if let Some(Value::Array(e)) = c.get_mut("enum")
            && !e.iter().any(|x| x == "")
        {
            e.push(json!(""));
        }
        c["description"] = json!(d);
        return c;
    }
    json!({"description": d, "anyOf": [c, {"type": "string", "enum": [""]}]})
}

/// **Los argumentos sin los campos que se dejaron en blanco** por obligacion del
/// modo estricto. Lo que no se entiende, tal cual.
pub fn sin_vacios(argumentos: &str, esquema: &Value) -> String {
    fn limpiar(v: &mut Value, e: &Value) {
        match v {
            Value::Object(o) => {
                let obligatorio =
                    |k: &str| e.get("required").and_then(Value::as_array).is_some_and(|r| r.iter().any(|x| x == k));
                o.retain(|k, x| obligatorio(k) || x != "");
                for (k, x) in o.iter_mut() {
                    if let Some(e) = e.pointer("/properties").and_then(|p| p.get(k)) {
                        limpiar(x, e);
                    }
                }
            }
            Value::Array(l) => {
                if let Some(e) = e.get("items") {
                    l.iter_mut().for_each(|x| limpiar(x, e));
                }
            }
            _ => {}
        }
    }
    let Ok(mut v) = serde_json::from_str::<Value>(argumentos) else { return argumentos.to_string() };
    limpiar(&mut v, esquema);
    v.to_string()
}

pub fn cabeceras(clave: &str) -> Vec<(&'static str, String)> {
    vec![("Authorization", format!("Bearer {clave}"))]
}

/// La peticion minima de «Probar».
pub fn cuerpo_de_prueba() -> Value {
    json!({
        "model": MODELO,
        "max_tokens": 8,
        "thinking": {"type": "disabled"},
        "messages": [{"role": "user", "content": "Responde solo: ok"}],
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::herramientas::catalogo;
    use crate::motor::LlamadaCruda;

    #[test]
    fn el_modo_estricto_pide_todos_los_campos_y_los_vacios_se_quitan() {
        let h = Herramienta {
            nombre: "anadir_tarea".into(),
            descripcion: "x".into(),
            parametros: json!({"type": "object", "required": ["texto"], "properties": {
                "texto": {"type": "string", "maxLength": 80}, "fecha": {"type": "string", "description": "cuándo"},
                "nivel": {"type": "string", "enum": ["a", "b"]}, "pagina": {"type": "integer"},
                "partes": {"type": "array", "items": {"type": "object", "properties": {"n": {"type": "number"}}}}}}),
        };
        let e = estrictas(std::slice::from_ref(&h)).unwrap();
        let p = &e[0]["function"]["parameters"];
        assert_eq!(e[0]["function"]["strict"], true);
        assert_eq!(p["required"].as_array().unwrap().len(), 5);
        assert_eq!(p["additionalProperties"], false);
        assert!(p["properties"]["texto"].get("maxLength").is_none() && p["properties"]["texto"].get("anyOf").is_none());
        assert!(p["properties"]["fecha"]["description"].as_str().unwrap().starts_with("cuándo. «»"));
        assert_eq!(p["properties"]["nivel"]["enum"], json!(["a", "b", ""]));
        assert_eq!(p["properties"]["pagina"]["anyOf"][0]["type"], "integer");
        assert_eq!(p["properties"]["partes"]["anyOf"][0]["items"]["additionalProperties"], false);
        // De vuelta, como si no los hubiera puesto; lo obligatorio se queda.
        let v: Value = serde_json::from_str(&sin_vacios(
            r#"{"texto":"","fecha":"","nivel":"a","pagina":"","partes":[{"n":""},{"n":2}]}"#, &h.parametros)).unwrap();
        assert_eq!(v, json!({"texto": "", "nivel": "a", "partes": [{}, {"n": 2}]}));
        assert_eq!(sin_vacios("roto", &h.parametros), "roto");
        // Campos libres: no se puede.
        let libre = Herramienta { parametros: json!({"type": "object", "properties": {"x": {"type": "object"}}}), ..h };
        assert!(estrictas(&[libre]).is_none());
    }

    #[test]
    fn el_cuerpo_lleva_modelo_pensar_y_herramientas() {
        let mut p = Peticion::nueva(vec![
            Mensaje::sistema("Base."),
            Mensaje::usuario_con_imagen("que es", vec![1], "image/jpeg"),
        ]);
        p.herramientas = catalogo();
        let c = cuerpo_con(
            &p,
            &HashMap::new(),
            true,
            MAX_TOKENS,
            vision::Vision::EnLaHerramienta,
            false,
        );
        assert_eq!(c["model"], "deepseek-flash");
        assert_eq!(c["thinking"]["type"], "enabled");
        assert_eq!(c["reasoning_effort"], "high");
        assert_eq!(c["tool_choice"], "auto");
        assert_eq!(c["tools"][0]["type"], "function");
        assert!(c.get("temperature").is_none() && c.get("chat_template_kwargs").is_none());
        let m = c["messages"].as_array().unwrap();
        assert_eq!(m.len(), 3);
        // Lo que cambia de un turno a otro, al final: lo de delante se cachea.
        assert!(m[2]["role"] == "system" && m[2]["content"].as_str().unwrap().contains("tool_calls"));
        assert!(m[0]["content"].as_str().unwrap().starts_with("Base."));
        assert_eq!(m[1]["content"][0]["type"], "image_url");
        let sin = cuerpo_con(
            &p,
            &HashMap::new(),
            false,
            MAX_TOKENS,
            vision::Vision::EnLaHerramienta,
            false,
        );
        assert_eq!(sin["thinking"]["type"], "disabled");
        assert!(sin.get("reasoning_effort").is_none());
    }

    #[test]
    fn el_razonamiento_vuelve_con_su_llamada() {
        let mut a = Mensaje::texto(Rol::Asistente, "");
        a.llamadas = vec![LlamadaCruda {
            id: "call_1".into(),
            nombre: "ocr".into(),
            argumentos: "{}".into(),
        }];
        let p = Peticion::nueva(vec![
            Mensaje::sistema("s"),
            Mensaje::usuario("lee"),
            a,
            Mensaje::resultado("call_1", "hecho"),
        ]);
        let memoria = HashMap::from([("call_1".to_string(), json!("pense en leer"))]);
        let c = cuerpo(&p, &memoria, true, 100);
        let asis = &c["messages"][2];
        assert_eq!(asis["reasoning_content"], "pense en leer");
        assert!(asis["content"].is_null());
        assert_eq!(asis["tool_calls"][0]["id"], "call_1");
        assert_eq!(c["messages"][3]["role"], "tool");
        // Sin pensar no se manda.
        assert!(
            cuerpo(&p, &memoria, false, 100)["messages"][2]
                .get("reasoning_content")
                .is_none()
        );
    }
}
