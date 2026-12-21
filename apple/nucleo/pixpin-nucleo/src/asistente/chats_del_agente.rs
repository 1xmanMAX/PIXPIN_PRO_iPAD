//! **Los chats y sus mensajes, para el agente, en el Mac** (Windows
//! `la_app/chats.rs`, Android `AccionesDeLaApp`): crear, renombrar y borrar
//! chats; fijar, copiar, borrar, reenviar y mover mensajes. Hace lo mismo
//! que los botones del chat (con las funciones del `Nucleo`) y lo que
//! borra, mueve o comparte pregunta antes, en el idioma de la app.
//! `nota_en_chat` va en [`super::nota_en_chat`]; Anki (`tarjetas_anki`) y
//! compartir (`compartir_chat`), aqui.

use std::path::Path;

use pindesk_ia::la_app as h;
use pindesk_ia::tareas::{Chat, FuenteTareas};
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Cuaderno, Mensaje};
use serde_json::{Value, json};

use crate::Nucleo;

/// Las herramientas de esta tabla.
pub(crate) fn es_suya(herramienta: &str) -> bool {
    [h::CREAR_CHAT, h::RENOMBRAR_CHAT, h::BORRAR_CHAT, h::REENVIAR, h::MOVER, h::FIJAR, h::COPIAR, h::BORRAR_MENSAJE, h::ANKI, h::COMPARTIR_CHAT]
        .contains(&herramienta)
}

const ESTE: &[&str] = &["este", "este chat", "esta", "aqui", "actual", "el actual", "el de ahora", "this", "this chat", "here", "current"];
const ULTIMO: &[&str] = &["ultimo", "el ultimo", "la ultima", "ultima", "el ultimo mensaje", "last", "the last one", "last message"];

/// Lo que necesita: el nucleo, los chats, el abierto y como preguntar.
pub(crate) struct Contexto<'a> {
    pub nucleo: &'a Nucleo,
    pub fuente: &'a dyn FuenteTareas,
    pub abierto: Option<&'a str>,
    pub texto: &'a dyn Fn(&str, &[(&str, String)]) -> String,
    pub confirmar: &'a dyn Fn(&str) -> bool,
    pub mandar: &'a mut dyn FnMut(&Value) -> Result<(), String>,
}

fn texto_de<'v>(args: &'v Value, k: &str) -> Option<&'v str> {
    args.get(k).and_then(Value::as_str).map(str::trim).filter(|t| !t.is_empty())
}

fn si_no(args: &Value, k: &str) -> Option<bool> {
    match args.get(k)? {
        Value::Bool(b) => Some(*b),
        Value::String(s) => match pindesk_ia::acciones::normalizar(s.trim()).as_str() {
            "true" | "si" | "yes" => Some(true),
            "false" | "no" => Some(false),
            _ => None,
        },
        _ => None,
    }
}

fn falta(que: &str) -> String {
    format!("No hice nada: falta información ({que}). Pregúntaselo al usuario en una frase.")
}

fn corto(t: &str) -> String {
    t.chars().take(60).collect()
}

/// Como se ve un mensaje: su nombre, o la primera linea de su texto.
fn visible(m: &Mensaje) -> String {
    if !m.nombre.trim().is_empty() {
        return m.nombre.trim().to_string();
    }
    let t = if m.texto.trim().is_empty() { m.transcripcion.clone().unwrap_or_default() } else { m.texto.clone() };
    t.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").trim_start_matches('#').trim().to_string()
}

/// El chat que dice `nombre` («este» o nada: el abierto).
fn el_chat(cx: &Contexto, nombre: Option<&str>, con_guardados: bool) -> Result<Chat, String> {
    let chats = cx.fuente.chats();
    let q = nombre.map(|n| pindesk_ia::acciones::normalizar(n.trim()));
    let abierto = || {
        cx.abierto
            .and_then(|a| chats.iter().find(|c| c.id == a).cloned())
            .ok_or_else(|| falta("qué chat: no hay ninguno abierto"))
    };
    let c = match q.as_deref() {
        None | Some("") => abierto()?,
        Some(q) if ESTE.contains(&q) => abierto()?,
        Some(_) => pindesk_ia::tareas::buscar_chat(&chats, nombre.unwrap_or_default())?.clone(),
    };
    if c.guardados && !con_guardados {
        return Err(falta("qué chat: «Mensajes guardados» no se puede cambiar así"));
    }
    Ok(c)
}

fn mensajes_de(raiz: &Path, id: &str) -> Vec<Mensaje> {
    Cuaderno::leer_de(&almacen::carpeta(raiz, id))
        .map(|c| c.mensajes.into_iter().filter(|m| !m.en_buzon && !cuaderno::es_de_sistema(m)).collect())
        .unwrap_or_default()
}

/// El mensaje que dice `consulta` en el chat `id` (vacio o «el ultimo»: el
/// ultimo); varios igual de parecidos, se pregunta cual.
fn el_mensaje(raiz: &Path, id: &str, consulta: Option<&str>) -> Result<Mensaje, String> {
    let todos = mensajes_de(raiz, id);
    if todos.is_empty() {
        return Err("en ese chat no hay nada así".into());
    }
    let q = consulta.map(|c| pindesk_ia::acciones::normalizar(c.trim())).unwrap_or_default();
    if q.is_empty() || ULTIMO.contains(&q.as_str()) {
        return todos.into_iter().max_by_key(|m| m.cuando).ok_or_else(|| "en ese chat no hay nada".into());
    }
    let consulta = consulta.unwrap_or_default();
    let mut puntuados: Vec<(u32, &Mensaje)> = todos
        .iter()
        .map(|m| {
            let nombre = pindesk_ia::tareas::parecido(consulta, &visible(m));
            let texto = pindesk_ia::tareas::parecido(consulta, &m.texto).saturating_sub(10);
            (nombre.max(texto), m)
        })
        .filter(|(p, _)| *p > 0)
        .collect();
    puntuados.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cuando.cmp(&a.1.cuando)));
    let Some(&(mejor, m)) = puntuados.first() else {
        return Err(falta(&format!("cuál: no encuentro «{consulta}» en ese chat")));
    };
    let empatados: std::collections::BTreeSet<String> =
        puntuados.iter().filter(|(p, _)| *p == mejor).map(|(_, m)| visible(m)).collect();
    if empatados.len() > 1 {
        let lista: Vec<String> = empatados.iter().take(5).map(|v| format!("«{}»", corto(v))).collect();
        return Err(falta(&format!("cuál de estos: {}", lista.join(", "))));
    }
    Ok(m.clone())
}

fn es_compartido(raiz: &Path, id: &str) -> bool {
    let chat = pindesk_proyecto::vista::chat_de_ficha(raiz, id).unwrap_or_else(|| id.to_string());
    let c = pindesk_sincro::compartidos::CompartidosEnDisco::nuevo(raiz);
    c.de(&chat).is_some() || c.de(id).is_some()
}

/// **Hace una de las de los chats** con los argumentos `args`.
pub(crate) fn hacer(herramienta: &str, args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let r = match herramienta {
        h::CREAR_CHAT => crear(args, cx),
        h::RENOMBRAR_CHAT => renombrar(args, cx),
        h::BORRAR_CHAT => borrar_chat(args, cx),
        h::REENVIAR => reenviar_o_mover(args, cx, false),
        h::MOVER => reenviar_o_mover(args, cx, true),
        h::FIJAR => fijar(args, cx),
        h::COPIAR => copiar(args, cx),
        h::BORRAR_MENSAJE => borrar_mensaje(args, cx),
        h::ANKI => anki(args, cx),
        h::COMPARTIR_CHAT => compartir(args, cx),
        otra => Err(format!("la herramienta «{otra}» no es de los chats")),
    };
    // Lo que falta se le dice al modelo como respuesta (que pregunte).
    match r {
        Err(e) if e.starts_with("No hice nada: falta") => Ok(e),
        otro => otro,
    }
}

fn crear(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let nombre = texto_de(args, "nombre").ok_or_else(|| falta("cómo se llama el chat nuevo"))?;
    let compartido = si_no(args, "compartido") == Some(true);
    if compartido && !(cx.confirmar)(&(cx.texto)("agente-preg-chat-compartido", &[("nombre", nombre.into())])) {
        return Ok("El usuario dijo que no; no creé nada.".into());
    }
    let ya = cx
        .fuente
        .chats()
        .iter()
        .any(|c| pindesk_ia::acciones::normalizar(&c.nombre) == pindesk_ia::acciones::normalizar(nombre));
    let (id, nota) = if compartido {
        match cx.nucleo.crear_chat_compartido(nombre.into()) {
            Ok(c) if c.compartido => (c.ficha.id, " Compartido: invita a sus personas desde Sincronizar."),
            Ok(c) => (c.ficha.id, " No se pudo compartir: quedó como chat normal."),
            Err(_) => (cx.nucleo.crear_chat(nombre.into()).map_err(|e| e.to_string())?.id, " No se pudo compartir: quedó como chat normal."),
        }
    } else {
        (cx.nucleo.crear_chat(nombre.into()).map_err(|e| e.to_string())?.id, "")
    };
    if si_no(args, "abrir") != Some(false) {
        (cx.mandar)(&json!({"pindesk": 1, "accion": "ventana_principal", "proyecto": id}))?;
    }
    Ok(format!("Creado el chat «{nombre}»{}.{nota}", if ya { " (ya había otro con ese nombre)" } else { "" }))
}

fn renombrar(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let nuevo = texto_de(args, "nombre").ok_or_else(|| falta("el nombre nuevo"))?;
    let c = el_chat(cx, texto_de(args, "chat"), false)?;
    cx.nucleo.renombrar_proyecto(c.id.clone(), nuevo.into()).map_err(|e| format!("no se pudo cambiar el nombre: {e}"))?;
    Ok(format!("Renombrado «{}» → «{nuevo}».", c.nombre))
}

fn borrar_chat(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let c = el_chat(cx, texto_de(args, "chat"), false)?;
    if !(cx.confirmar)(&(cx.texto)("agente-preg-borrar-chat", &[("nombre", c.nombre.clone())])) {
        return Ok("El usuario dijo que no; no borré nada.".into());
    }
    if !cx.nucleo.borrar_proyecto(c.id.clone()).map_err(|e| format!("no se pudo borrar: {e}"))? {
        return Err("ese chat ya no estaba".into());
    }
    Ok(format!("Borrado el chat «{}» (queda una copia de seguridad).", c.nombre))
}

fn reenviar_o_mover(args: &Value, cx: &mut Contexto, mover: bool) -> Result<String, String> {
    let raiz = cx.nucleo.ruta().to_path_buf();
    let desde = el_chat(cx, texto_de(args, "desde"), true)?;
    let m = el_mensaje(&raiz, &desde.id, texto_de(args, "mensaje"))?;
    let destino = el_chat(cx, Some(texto_de(args, "destino").ok_or_else(|| falta("a qué chat"))?), true)?;
    if destino.id == desde.id {
        return Err(falta(&format!("a qué otro chat (ya está en «{}»)", destino.nombre)));
    }
    let que = corto(&visible(&m));
    let pregunta = if mover {
        Some((cx.texto)("agente-preg-mover-mensaje", &[("mensaje", que.clone()), ("chat", destino.nombre.clone())]))
    } else if es_compartido(&raiz, &destino.id) {
        Some((cx.texto)("agente-preg-reenviar-compartido", &[("mensaje", que.clone()), ("chat", destino.nombre.clone())]))
    } else {
        None
    };
    if let Some(q) = pregunta
        && !(cx.confirmar)(&q)
    {
        return Ok("El usuario dijo que no; no hice nada.".into());
    }
    cx.nucleo
        .reenviar_mensajes(desde.id.clone(), vec![m.id.clone()], destino.id.clone())
        .map_err(|e| format!("no se pudo copiar: {e}"))?;
    if mover {
        cx.nucleo.borrar_mensajes(desde.id.clone(), vec![m.id.clone()]).map_err(|e| format!("no se pudo quitar: {e}"))?;
    }
    Ok(format!("{} «{que}» a «{}».", if mover { "Movido" } else { "Reenviado" }, destino.nombre))
}

fn fijar(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let raiz = cx.nucleo.ruta().to_path_buf();
    let c = el_chat(cx, texto_de(args, "chat"), true)?;
    let m = el_mensaje(&raiz, &c.id, texto_de(args, "mensaje"))?;
    let si = si_no(args, "fijar") != Some(false);
    cx.nucleo
        .cambiar_mensaje(c.id.clone(), m.id.clone(), crate::chats::CambioMensaje::Fijar { fijado: si })
        .map_err(|e| format!("no se pudo: {e}"))?
        .ok_or("ese mensaje ya no está")?;
    Ok(format!("{} «{}».", if si { "Fijado" } else { "Soltado" }, corto(&visible(&m))))
}

fn copiar(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let raiz = cx.nucleo.ruta().to_path_buf();
    let c = el_chat(cx, texto_de(args, "chat"), true)?;
    let m = el_mensaje(&raiz, &c.id, texto_de(args, "mensaje"))?;
    let texto = if m.texto.trim().is_empty() { m.transcripcion.clone().unwrap_or_default() } else { m.texto.clone() };
    if texto.trim().is_empty() {
        return Err("ese mensaje no tiene texto que copiar".into());
    }
    // El portapapeles del Mac, como «Copiar» del chat.
    (cx.mandar)(&json!({"pindesk": 1, "accion": "copiar_texto", "texto": texto}))?;
    Ok(format!("Copiado al portapapeles ({} caracteres).", texto.chars().count()))
}

fn borrar_mensaje(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let raiz = cx.nucleo.ruta().to_path_buf();
    let c = el_chat(cx, texto_de(args, "chat"), true)?;
    let m = el_mensaje(&raiz, &c.id, texto_de(args, "mensaje"))?;
    let que = corto(&visible(&m));
    // Una clase, una reunion o un cuaderno, con todo lo que contienen.
    let plan = cx.nucleo.plan_de_borrar(c.id.clone(), vec![m.id.clone()]).map_err(|e| e.to_string())?;
    let pregunta = if plan.cuantos > 0 {
        (cx.texto)("borr-cont-agente-pregunta", &[("nombre", que.clone()), ("n", plan.cuantos.to_string())])
    } else {
        (cx.texto)("agente-preg-borrar-mensaje", &[("mensaje", que.clone())])
    };
    if !(cx.confirmar)(&pregunta) {
        return Ok("El usuario dijo que no; no borré nada.".into());
    }
    let ids = if plan.todo.is_empty() { vec![m.id.clone()] } else { plan.todo.clone() };
    cx.nucleo.borrar_mensajes(c.id.clone(), ids).map_err(|e| format!("no se pudo borrar: {e}"))?;
    if plan.cuantos > 0 {
        return Ok(format!("Borrado «{que}» y los {} elementos que contenía, de «{}».", plan.cuantos, c.nombre));
    }
    Ok(format!("Borrado «{que}» de «{}».", c.nombre))
}

/// **Tarjetas a Anki**, como `anki` de Windows: las de `tarjetas` (se
/// escriben antes como nota en el chat) o las de la nota `mensaje`. Sin Anki
/// abierto deja el fichero para importar en `<raiz>/anki/`.
fn anki(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let raiz = cx.nucleo.ruta().to_path_buf();
    let (texto, chat) = match texto_de(args, "tarjetas") {
        Some(t) => {
            let texto = match texto_de(args, "titulo") {
                Some(ti) => format!("# {ti}\n\n{t}"),
                None => t.to_string(),
            };
            let c = el_chat(cx, texto_de(args, "chat"), true)?;
            if pindesk_anki::tarjetas::de_la_nota(&texto).is_empty() {
                return Err("no salió ninguna tarjeta: escribe una por línea como «pregunta :: respuesta»".into());
            }
            if es_compartido(&raiz, &c.id) && !(cx.confirmar)(&(cx.texto)("agente-preg-mandar-compartido", &[("chat", c.nombre.clone())])) {
                return Ok("El usuario dijo que no; no escribí ni mandé nada.".into());
            }
            (cx.mandar)(&json!({"pindesk": 1, "accion": "chat", "texto": texto, "proyecto": c.id}))?;
            (texto, c)
        }
        None => {
            let c = el_chat(cx, texto_de(args, "chat"), true)?;
            let consulta = texto_de(args, "mensaje").ok_or_else(|| falta("qué tarjetas (o de qué nota)"))?;
            let m = el_mensaje(&raiz, &c.id, Some(consulta))?;
            if matches!(m.clase, Some(cuaderno::Clase::Voz | cuaderno::Clase::Imagen)) {
                return Err(format!(
                    "«{}» es una clase grabada o una foto: sus tarjetas se mandan con «Enviar a Anki» del menú del mensaje (llevan las imágenes)",
                    corto(&visible(&m))
                ));
            }
            (m.texto, c)
        }
    };
    let mut tarjetas = pindesk_anki::tarjetas::de_la_nota(&texto);
    if tarjetas.is_empty() {
        return Err("esa nota no tiene tarjetas («pregunta :: respuesta»)".into());
    }
    let etiquetas = vec!["pindesk".to_string(), pindesk_anki::tarjetas::etiqueta(&chat.nombre)];
    for t in &mut tarjetas {
        t.etiquetas = etiquetas.clone();
    }
    let mazo = crate::anki::mazo_de(&chat.nombre);
    match pindesk_anki::conectar::anadir(&mazo, &tarjetas) {
        Ok(0) => Ok(format!("Esas tarjetas ya estaban en Anki ({mazo}).")),
        Ok(n) => Ok(format!("Mandadas {n} tarjetas a Anki, al mazo {mazo}.")),
        Err(pindesk_anki::conectar::Fallo::SinAnki) => {
            let ruta = crate::anki::a_fichero(&raiz, &mazo, &tarjetas, crate::ahora_ms(), None).map_err(|e| e.to_string())?;
            Ok(format!(
                "Anki no está abierto: dejé {} tarjetas en {} para «Archivo › Importar».",
                tarjetas.len(),
                ruta.display()
            ))
        }
        Err(e) => Err(format!("Anki no admitió las tarjetas: {e}")),
    }
}

/// **Comparte el chat** con personas, como `compartir` de Windows: pregunta,
/// lo comparte (`compartir_chat`) y abre Sincronizar para invitar.
fn compartir(args: &Value, cx: &mut Contexto) -> Result<String, String> {
    let c = el_chat(cx, texto_de(args, "chat"), false)?;
    if !(cx.confirmar)(&(cx.texto)("agente-preg-compartir-chat", &[("nombre", c.nombre.clone())])) {
        return Ok("El usuario dijo que no; no compartí nada.".into());
    }
    let ya = es_compartido(cx.nucleo.ruta(), &c.id);
    cx.nucleo.compartir_chat(c.id.clone()).map_err(|e| format!("no se pudo compartir: {e}"))?;
    (cx.mandar)(&json!({"pindesk": 1, "accion": "ventana", "cual": "sincronizar"}))?;
    Ok(format!(
        "{}: abiertas sus personas en Sincronizar para invitar (código y QR).",
        if ya { format!("«{}» ya era compartido", c.nombre) } else { format!("Compartiendo «{}»", c.nombre) }
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn crea_renombra_fija_reenvia_y_borra() {
        let dir = std::env::temp_dir().join(format!("pixpin-chats-agente-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = Nucleo::abrir(dir.to_string_lossy().into(), "Mac de prueba".into()).unwrap();
        let fuente = super::super::turno::FuenteDelMac {
            nucleo: n.clone(),
            desfase_ms: 0,
            ahora: pindesk_ia::fechas::Momento::de_ms_locales(0),
        };
        let pedidos = RefCell::new(Vec::new());
        let preguntas = RefCell::new(Vec::new());
        let mut mandar = |p: &Value| {
            pedidos.borrow_mut().push(p.clone());
            Ok(())
        };
        let confirmar = |q: &str| {
            preguntas.borrow_mut().push(q.to_string());
            true
        };
        let texto = |k: &str, _: &[(&str, String)]| k.to_string();
        let mut cx = Contexto { nucleo: &n, fuente: &fuente, abierto: None, texto: &texto, confirmar: &confirmar, mandar: &mut mandar };
        let r = hacer(h::CREAR_CHAT, &json!({"nombre": "Física"}), &mut cx).unwrap();
        assert_eq!(r, "Creado el chat «Física».");
        let r = hacer(h::RENOMBRAR_CHAT, &json!({"chat": "fisica", "nombre": "Física 2"}), &mut cx).unwrap();
        assert!(r.contains("Física 2"), "{r}");
        // Sin chat abierto, falta cual: se pregunta al modelo.
        assert!(hacer(h::RENOMBRAR_CHAT, &json!({"nombre": "x"}), &mut cx).unwrap().starts_with("No hice nada"));
        n.chat_guardados().unwrap();
        let fisica = n.chats().unwrap().into_iter().find(|c| c.nombre == "Física 2").unwrap();
        n.escribir_nota(fisica.id.clone(), "La energía cinética".into(), None).unwrap();
        let r = hacer(h::FIJAR, &json!({"chat": "Física 2"}), &mut cx).unwrap();
        assert_eq!(r, "Fijado «La energía cinética».");
        let r = hacer(h::REENVIAR, &json!({"desde": "Física 2", "destino": "Mensajes guardados"}), &mut cx).unwrap();
        assert_eq!(r, "Reenviado «La energía cinética» a «Mensajes guardados».");
        let r = hacer(h::BORRAR_MENSAJE, &json!({"chat": "Física 2", "mensaje": "energía"}), &mut cx).unwrap();
        assert!(r.starts_with("Borrado «La energía cinética»"), "{r}");
        let r = hacer(h::COMPARTIR_CHAT, &json!({"chat": "Física 2"}), &mut cx).unwrap();
        assert!(r.starts_with("Compartiendo «Física 2»"), "{r}");
        assert!(hacer(h::COMPARTIR_CHAT, &json!({"chat": "Física 2"}), &mut cx).unwrap().contains("ya era compartido"));
        assert!(pedidos.borrow().iter().any(|p| p["accion"] == "ventana" && p["cual"] == "sincronizar"));
        let r = hacer(h::BORRAR_CHAT, &json!({"chat": "Física 2"}), &mut cx).unwrap();
        assert!(r.starts_with("Borrado el chat"), "{r}");
        assert!(preguntas.borrow().iter().any(|q| q == "agente-preg-borrar-chat"));
        // Tarjetas: sin «::» no sale ninguna; con ellas se escribe la nota.
        let r = hacer(h::ANKI, &json!({"chat": "Mensajes guardados", "tarjetas": "nada"}), &mut cx);
        assert!(r.unwrap_err().contains("ninguna tarjeta"));
        let r = hacer(h::ANKI, &json!({"chat": "Mensajes guardados", "tarjetas": "¿2+2? :: 4"}), &mut cx).unwrap();
        assert!(r.contains("Anki"), "{r}");
        assert!(pedidos.borrow().iter().any(|p| p["accion"] == "chat" && p["texto"] == "¿2+2? :: 4"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
