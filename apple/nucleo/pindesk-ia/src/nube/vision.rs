//! **DeepSeek ve imagenes** (Android `0ed8ffc8`, 15-nov-2026, `Nube.kt`:
//! `VisionDeDeepSeek`, `imagenRechazada`, `DeepSeek.conImagen`).
//!
//! `deepseek-flash` (V4.1 Flash) ve imagenes de serie
//! (api-docs.deepseek.com/guides/vision): bloques `image_url` con un
//! `data:image/jpeg;base64,…`, en los mensajes `user`, `system` y `tool` (en
//! los `assistant` dan 400); JPEG, PNG, GIF o WebP; hasta 8192 px por lado y
//! 1024 tokens por imagen (la reduce el a ~1300×1300). Si la API las rechaza
//! (un 400 que habla de imagenes) se baja un escalon y **se recuerda
//! mientras dure la app** ([`actual`]):
//!
//! 1. [`Vision::EnLaHerramienta`]: lo que dice la documentacion; la captura
//!    va en el propio resultado de la herramienta.
//! 2. [`Vision::EnElUsuario`]: el resultado solo con su texto y, detras de
//!    los resultados de esa vuelta, un mensaje del usuario con sus imagenes
//!    (lo que hacen las API que solo las dejan en `user`).
//! 3. [`Vision::Sin`]: sin imagenes; en su sitio, una nota. El motor dice
//!    entonces que no ve ([`ve`]) y lo que se mira vuelve a ir en texto (el
//!    OCR del PC: la pildora, `agente_global::ver`).
//!
//! **Ligero** ([`con_imagen`]): el agente de la pildora solo manda las
//! imagenes de lo ultimo mirado; las de antes se cambian por
//! [`IMAGEN_ANTERIOR`] (siempre igual: no rompe la cache del prefijo).
//!
//! Solo depende de `motor` y de `serde_json`: lo puro, con sus pruebas.

use std::collections::BTreeSet;
use std::sync::atomic::{AtomicU8, Ordering};

use serde_json::{Value, json};

use crate::motor::{Mensaje, Parte, Rol};

/// **Como le llegan las imagenes a DeepSeek** (los escalones, de mas a
/// menos).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Vision {
    EnLaHerramienta,
    EnElUsuario,
    Sin,
}

impl Vision {
    fn de(n: u8) -> Vision {
        match n {
            0 => Vision::EnLaHerramienta,
            1 => Vision::EnElUsuario,
            _ => Vision::Sin,
        }
    }

    fn n(self) -> u8 {
        match self {
            Vision::EnLaHerramienta => 0,
            Vision::EnElUsuario => 1,
            Vision::Sin => 2,
        }
    }

    /// **El escalon siguiente** tras un rechazo con este: con imagenes en un
    /// resultado de herramienta, primero en el usuario; si no, sin ellas.
    pub fn siguiente(self, en_un_resultado: bool) -> Vision {
        if self == Vision::EnLaHerramienta && en_un_resultado {
            Vision::EnElUsuario
        } else {
            Vision::Sin
        }
    }
}

/// El escalon de ahora, para todo el proceso.
static ESCALON: AtomicU8 = AtomicU8::new(0);

/// **El escalon con el que se habla a DeepSeek** ahora.
pub fn actual() -> Vision {
    Vision::de(ESCALON.load(Ordering::Relaxed))
}

/// **Baja a `v`** (nunca sube: lo rechazado sigue rechazado mientras dure la
/// app). Devuelve el escalon que queda.
pub fn bajar_a(v: Vision) -> Vision {
    let antes = ESCALON.fetch_max(v.n(), Ordering::Relaxed);
    Vision::de(antes.max(v.n()))
}

/// Las pruebas que tocan el escalon de todo el proceso, de una en una.
#[cfg(test)]
pub(crate) static PRUEBAS: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// Vuelve al primer escalon (las pruebas).
pub fn reiniciar() {
    ESCALON.store(0, Ordering::Relaxed);
}

/// **Si DeepSeek recibe imagenes ahora** (no las ha rechazado).
pub fn ve() -> bool {
    actual() != Vision::Sin
}

/// La nota que va donde habia una imagen que DeepSeek no recibe
/// ([`Vision::Sin`]).
pub const SIN_IMAGEN: &str = "(aquí iba una imagen, pero no te llega: contesta con el texto; si hace falta, pide leer lo que se ve)";

/// La nota que deja una imagen de antes, quitada para ir ligero
/// ([`con_imagen`]). Siempre igual: no rompe la cache.
pub const IMAGEN_ANTERIOR: &str =
    "(aquí iba una imagen de antes; ya no va para ir ligero: si la necesitas, vuelve a mirar)";

/// El texto del mensaje del usuario que lleva las imagenes de los
/// resultados ([`Vision::EnElUsuario`]).
pub const DEL_RESULTADO: &str = "(la imagen del resultado de la herramienta de antes)";

/// **Si un 400 de DeepSeek rechaza las imagenes** («image», «image_url»,
/// «multimodal», «vision», o que el `content` tenia que ser texto). Uno que
/// habla del razonamiento no (ese es el otro respaldo). Solo cuenta si la
/// peticion llevaba imagenes: lo mira quien llama ([`imagenes`]).
pub fn imagen_rechazada(cuerpo: &str) -> bool {
    let b = cuerpo.to_lowercase();
    if b.contains("reasoning") {
        return false;
    }
    b.contains("image")
        || b.contains("multimodal")
        || b.contains("vision")
        || b.contains("content type")
        || (b.contains("content")
            && [
                "must be a string",
                "expected a string",
                "should be a string",
                "unknown variant",
            ]
            .iter()
            .any(|x| b.contains(x)))
}

/// **Que mensajes conservan sus imagenes** (sus indices). Con
/// `solo_la_ultima` (el agente de la pildora): solo el ultimo que trae
/// imagenes y los resultados de herramienta de su misma tanda. Sin el,
/// todos los que traen.
pub fn con_imagen(mensajes: &[Mensaje], solo_la_ultima: bool) -> BTreeSet<usize> {
    let todas: Vec<usize> = (0..mensajes.len())
        .filter(|&i| mensajes[i].tiene_imagen())
        .collect();
    let Some(&ultima) = todas.last().filter(|_| solo_la_ultima) else {
        return todas.into_iter().collect();
    };
    if mensajes[ultima].rol != Rol::Herramienta {
        return BTreeSet::from([ultima]);
    }
    let mut desde = ultima;
    while desde > 0 && mensajes[desde - 1].rol == Rol::Herramienta {
        desde -= 1;
    }
    todas.into_iter().filter(|&i| i >= desde).collect()
}

/// **Si la peticion lleva alguna imagen**, y si alguna va en un resultado
/// de herramienta (lo que decide el escalon siguiente).
pub fn imagenes(mensajes: &[Mensaje], solo_la_ultima: bool) -> (bool, bool) {
    let guardan = con_imagen(mensajes, solo_la_ultima);
    let en_resultado = guardan.iter().any(|&i| mensajes[i].rol == Rol::Herramienta);
    (!guardan.is_empty(), en_resultado)
}

/// `m` sin sus imagenes; con `nota`, esa nota en su sitio.
fn sin_imagenes(m: &Mensaje, nota: Option<&str>) -> Mensaje {
    let mut c = m.clone();
    if !m.tiene_imagen() {
        return c;
    }
    c.partes.retain(|p| !matches!(p, Parte::Imagen { .. }));
    if let Some(n) = nota {
        c.partes.push(Parte::Texto(format!("\n{n}")));
    }
    c
}

/// El bloque `image_url` de una imagen.
pub fn bloque_de_imagen(bytes: &[u8], mime: &str) -> Value {
    json!({
        "type": "image_url",
        "image_url": {"url": format!("data:{mime};base64,{}", crate::base64::codificar(bytes))}
    })
}

/// **El mensaje en la forma de OpenAI con sus imagenes**, tambien si es un
/// resultado de herramienta (lo que [`Mensaje::a_json`] no hace, por la
/// forma de OpenAI de siempre).
pub fn a_json(m: &Mensaje) -> Value {
    let mut j = m.a_json();
    if m.tiene_imagen() {
        j["content"] = Value::Array(
            m.partes
                .iter()
                .map(|p| match p {
                    Parte::Texto(t) => json!({"type": "text", "text": t}),
                    Parte::Imagen { bytes, mime } => bloque_de_imagen(bytes, mime),
                    Parte::Documento { .. } => json!({"type": "text",
                        "text": "(Venia un documento entero, pero este modelo no lee documentos: pidele el texto.)"}),
                })
                .collect(),
        );
    }
    j
}

/// **Los mensajes para DeepSeek** (sin el de sistema, que pone quien llama),
/// con las imagenes segun `vision` y, con `solo_la_ultima`, solo las de lo
/// ultimo mirado. Nunca en uno del asistente (400). `asistente` ajusta cada
/// mensaje del asistente ya en JSON (el `content` nulo con llamadas y su
/// `reasoning_content`).
pub fn mensajes(
    todos: &[Mensaje],
    vision: Vision,
    solo_la_ultima: bool,
    asistente: &mut dyn FnMut(&Mensaje, &mut Value),
) -> Vec<Value> {
    let guardan = con_imagen(todos, solo_la_ultima);
    let mut fuera = Vec::with_capacity(todos.len() + 1);
    // Las imagenes de los resultados de esta tanda, para el usuario de detras.
    let mut pendientes: Vec<Value> = Vec::new();
    let soltar = |fuera: &mut Vec<Value>, pendientes: &mut Vec<Value>| {
        if pendientes.is_empty() {
            return;
        }
        let mut contenido = vec![json!({"type": "text", "text": DEL_RESULTADO})];
        contenido.append(pendientes);
        fuera.push(json!({"role": "user", "content": contenido}));
    };
    for (i, m) in todos.iter().enumerate() {
        if i == 0 && m.rol == Rol::Sistema {
            continue;
        }
        if m.rol != Rol::Herramienta {
            soltar(&mut fuera, &mut pendientes);
        }
        let mut j = if !m.tiene_imagen() {
            m.a_json()
        } else if !guardan.contains(&i) {
            let nota = (m.rol != Rol::Asistente).then_some(IMAGEN_ANTERIOR);
            sin_imagenes(m, nota).a_json()
        } else if vision == Vision::Sin || matches!(m.rol, Rol::Asistente | Rol::Sistema) {
            let nota = (vision == Vision::Sin && m.rol != Rol::Asistente).then_some(SIN_IMAGEN);
            sin_imagenes(m, nota).a_json()
        } else if m.rol == Rol::Herramienta && vision == Vision::EnElUsuario {
            for p in &m.partes {
                if let Parte::Imagen { bytes, mime } = p {
                    pendientes.push(bloque_de_imagen(bytes, mime));
                }
            }
            sin_imagenes(m, None).a_json()
        } else {
            a_json(m)
        };
        if m.rol == Rol::Asistente {
            asistente(m, &mut j);
        }
        fuera.push(j);
    }
    soltar(&mut fuera, &mut pendientes);
    fuera
}

/// **Sin las imagenes de los resultados** (otro modelo de DeepSeek, del que
/// no se sabe si ve: como antes de la vision del flash).
pub fn sin_las_de_los_resultados(todos: &[Mensaje]) -> Vec<Mensaje> {
    todos
        .iter()
        .map(|m| {
            if m.rol == Rol::Herramienta && m.tiene_imagen() {
                sin_imagenes(m, None)
            } else {
                m.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    //! Las de `VisionDeDeepSeekTest` de Android (lo puro: el cuerpo, los
    //! escalones y que 400 cuentan). El respaldo contra un servidor de
    //! mentira esta en `nube/pruebas.rs`.

    use super::*;
    use crate::motor::LlamadaCruda;

    const FOTO: [u8; 4] = [9, 8, 7, 6];

    fn data_url() -> String {
        format!("data:image/jpeg;base64,{}", crate::base64::codificar(&FOTO))
    }

    fn llamada(ids: &[&str]) -> Mensaje {
        let mut a = Mensaje::texto(Rol::Asistente, "");
        a.llamadas = ids
            .iter()
            .map(|id| LlamadaCruda {
                id: id.to_string(),
                nombre: "ver_pantalla".into(),
                argumentos: "{}".into(),
            })
            .collect();
        a
    }

    fn captura(id: &str) -> Mensaje {
        Mensaje::resultado_con_imagen(
            id,
            "Captura de la pantalla (460×1024 px).",
            FOTO.to_vec(),
            "image/jpeg",
        )
    }

    fn json_de(m: &[Mensaje], v: Vision, solo: bool) -> Vec<Value> {
        mensajes(m, v, solo, &mut |_, _| {})
    }

    fn rol(j: &Value) -> &str {
        j["role"].as_str().unwrap_or("")
    }

    fn imagenes_de(j: &Value) -> Vec<String> {
        j["content"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter(|p| p["type"] == "image_url")
                    .map(|p| p["image_url"]["url"].as_str().unwrap_or("").to_string())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn turno_con_captura() -> Vec<Mensaje> {
        vec![
            Mensaje::sistema("sistema"),
            Mensaje::usuario("¿qué ves?"),
            llamada(&["c1"]),
            captura("c1"),
        ]
    }

    #[test]
    fn la_foto_del_usuario_va_como_image_url_en_base64() {
        let m = vec![
            Mensaje::sistema("s"),
            Mensaje::usuario_con_imagen("¿qué es esto?", FOTO.to_vec(), "image/jpeg"),
        ];
        let ms = json_de(&m, Vision::EnLaHerramienta, false);
        let u = ms.last().unwrap();
        assert_eq!(rol(u), "user");
        assert_eq!(imagenes_de(u), vec![data_url()]);
        let tipos: Vec<&str> = u["content"]
            .as_array()
            .unwrap()
            .iter()
            .map(|p| p["type"].as_str().unwrap())
            .collect();
        assert_eq!(tipos, ["image_url", "text"]);
    }

    #[test]
    fn la_captura_va_en_el_propio_resultado_de_la_herramienta() {
        let ms = json_de(&turno_con_captura(), Vision::EnLaHerramienta, true);
        let tool: Vec<&Value> = ms.iter().filter(|j| rol(j) == "tool").collect();
        assert_eq!(tool.len(), 1);
        assert_eq!(tool[0]["tool_call_id"], "c1");
        assert_eq!(imagenes_de(tool[0]), vec![data_url()]);
        assert!(
            tool[0]["content"]
                .as_array()
                .unwrap()
                .iter()
                .any(|p| p["type"] == "text")
        );
        // Nunca en uno del asistente (400) ni en el sistema.
        assert!(
            ms.iter()
                .filter(|j| rol(j) != "tool")
                .all(|j| imagenes_de(j).is_empty())
        );
        assert_eq!(ms.last(), Some(tool[0]));
    }

    #[test]
    fn en_el_usuario_el_resultado_va_en_texto_y_las_imagenes_detras_de_la_tanda() {
        let m = vec![
            Mensaje::sistema("s"),
            Mensaje::usuario("mira"),
            llamada(&["c1", "c2"]),
            captura("c1"),
            Mensaje::resultado("c2", "texto leído"),
        ];
        let ms = json_de(&m, Vision::EnElUsuario, false);
        let roles: Vec<&str> = ms.iter().map(rol).collect();
        // (El de sistema lo pone quien llama.)
        assert_eq!(roles, ["user", "assistant", "tool", "tool", "user"]);
        // Los dos resultados, seguidos y en texto (la API quiere los `tool`
        // justo detras de la llamada).
        assert!(ms[2]["content"].is_string());
        assert!(ms[2]["content"].as_str().unwrap().contains("Captura"));
        assert_eq!(imagenes_de(&ms[4]), vec![data_url()]);
    }

    #[test]
    fn sin_vision_no_va_ninguna_imagen_y_queda_una_nota() {
        let m = vec![
            Mensaje::sistema("s"),
            Mensaje::usuario_con_imagen("¿qué es?", FOTO.to_vec(), "image/jpeg"),
            llamada(&["c1"]),
            captura("c1"),
        ];
        let ms = json_de(&m, Vision::Sin, false);
        assert!(!Value::Array(ms.clone()).to_string().contains("image_url"));
        let tool = ms.iter().find(|j| rol(j) == "tool").unwrap();
        assert!(tool["content"].as_str().unwrap().contains(SIN_IMAGEN));
    }

    #[test]
    fn el_agente_solo_manda_la_ultima_captura() {
        let m = vec![
            Mensaje::sistema("s"),
            Mensaje::usuario("¿qué ves?"),
            llamada(&["c1"]),
            captura("c1"),
            Mensaje::texto(Rol::Asistente, "Un plano."),
            Mensaje::usuario("¿y ahora?"),
            llamada(&["c2"]),
            captura("c2"),
        ];
        let ms = json_de(&m, Vision::EnLaHerramienta, true);
        let tools: Vec<&Value> = ms.iter().filter(|j| rol(j) == "tool").collect();
        assert!(imagenes_de(tools[0]).is_empty());
        assert!(
            tools[0]["content"]
                .as_str()
                .unwrap()
                .contains(IMAGEN_ANTERIOR)
        );
        assert_eq!(imagenes_de(tools[1]), vec![data_url()]);
        assert_eq!(
            Value::Array(ms).to_string().matches("data:image/").count(),
            1
        );
        // El chat (sin «solo la ultima») las guarda todas.
        let chat = json_de(&m, Vision::EnLaHerramienta, false);
        assert_eq!(
            chat.iter().filter(|j| !imagenes_de(j).is_empty()).count(),
            2
        );
    }

    #[test]
    fn las_de_una_misma_tanda_van_todas() {
        let m = vec![
            Mensaje::sistema("s"),
            Mensaje::usuario("x"),
            llamada(&["a", "b"]),
            captura("a"),
            captura("b"),
        ];
        assert_eq!(con_imagen(&m, true), BTreeSet::from([3, 4]));
        assert_eq!(imagenes(&m, true), (true, true));
        let foto = vec![Mensaje::usuario_con_imagen("x", FOTO.to_vec(), "image/png")];
        assert_eq!(imagenes(&foto, true), (true, false));
        assert_eq!(imagenes(&[Mensaje::usuario("hola")], true), (false, false));
    }

    #[test]
    fn los_escalones_bajan_y_no_suben() {
        assert_eq!(Vision::EnLaHerramienta.siguiente(true), Vision::EnElUsuario);
        assert_eq!(Vision::EnLaHerramienta.siguiente(false), Vision::Sin);
        assert_eq!(Vision::EnElUsuario.siguiente(true), Vision::Sin);
        let _g = PRUEBAS.lock().unwrap_or_else(|e| e.into_inner());
        reiniciar();
        assert!(ve());
        assert_eq!(bajar_a(Vision::EnElUsuario), Vision::EnElUsuario);
        assert!(ve());
        assert_eq!(bajar_a(Vision::EnLaHerramienta), Vision::EnElUsuario);
        assert_eq!(bajar_a(Vision::Sin), Vision::Sin);
        assert!(!ve());
        reiniciar();
        assert_eq!(actual(), Vision::EnLaHerramienta);
    }

    #[test]
    fn que_400_cuentan_como_imagen_rechazada() {
        let rechazo = r#"{"error":{"message":"Failed to deserialize the JSON body: messages[3].content: unknown variant `image_url`, expected `text`","type":"invalid_request_error"}}"#;
        assert!(imagen_rechazada(rechazo));
        assert!(imagen_rechazada(
            r#"{"error":{"message":"multimodal input is not supported"}}"#
        ));
        assert!(imagen_rechazada(
            r#"{"error":{"message":"messages[2].content must be a string"}}"#
        ));
        assert!(imagen_rechazada(
            r#"{"error":{"message":"This model does not support image input"}}"#
        ));
        assert!(!imagen_rechazada(
            r#"{"error":{"message":"Missing reasoning_content field"}}"#
        ));
        assert!(!imagen_rechazada(
            r#"{"error":{"message":"Invalid tool_choice"}}"#
        ));
    }

    #[test]
    fn otro_modelo_sin_las_imagenes_de_los_resultados() {
        let m = sin_las_de_los_resultados(&turno_con_captura());
        assert!(!m[3].tiene_imagen());
        assert_eq!(m[3].texto_entero(), "Captura de la pantalla (460×1024 px).");
        let foto = vec![Mensaje::usuario_con_imagen("x", FOTO.to_vec(), "image/png")];
        assert!(sin_las_de_los_resultados(&foto)[0].tiene_imagen());
    }
}
