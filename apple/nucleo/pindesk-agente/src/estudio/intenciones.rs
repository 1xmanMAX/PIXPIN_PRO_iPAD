//! **Guardar, mandar y apuntar lo explicado, al instante** (Android
//! `IntencionesDeEstudio` y `AccionesDeEstudiar`, `8bf2ffc1`, 9-dic-2026):
//!
//! - «Guárdalo», «guarda eso en mensajes guardados», «guárdalo en el chat de
//!   Física», «mándale esto a Física» → [`GUARDAR`] con la última respuesta
//!   del agente (si la hay y el chat existe).
//! - «Apunta esto en mis notas de Cálculo» → [`APUNTAR`] (antes salía la
//!   tarea «esto en mis notas…»).
//!
//! Si es de aquí pero falta algo (no hay nada contestado, el chat no
//! existe), **al modelo** ([`DeEstudio::AlModelo`]), que pregunta; nunca a
//! otro camino rápido que lo malentienda. El recordatorio con «que me
//! llame» ya lo hace el camino de las tareas con su nivel de aviso
//! (`pindesk_frase::avisos::separar_nivel`, Android `86b6da0d`).

use serde_json::{Value, json};

use crate::app::{Chat, Clase};
use crate::nombres::Eleccion;

/// Guarda lo explicado en «Mensajes guardados» o en un chat.
pub const GUARDAR: &str = "guardar_en_chat";
/// Lo apunta en las notas de una asignatura.
pub const APUNTAR: &str = "apuntar_en_notas";

/// Lo leído.
#[derive(Debug, Clone, PartialEq)]
pub enum DeEstudio {
    /// Una orden al instante: la acción y sus argumentos.
    Orden(&'static str, Value),
    /// Es de aquí, pero que conteste el modelo (falta algo).
    AlModelo,
}

const OBJETOS: &[&str] = &[
    "lo que me dijiste",
    "lo que dijiste",
    "la explicacion",
    "la respuesta",
    "lo de antes",
    "the explanation",
    "the answer",
    "eso",
    "esto",
    "lo",
    "la",
    "las",
    "los",
    "that",
    "this",
    "it",
];

const CON_IMAGEN: &[&str] = &[
    "con la imagen",
    "con la foto",
    "con la captura",
    "con la zona",
    "with the image",
    "with the picture",
    "with the screenshot",
];

/// Lo que queda de `q` tras la palabra o frase entera `p` del principio.
fn tras<'a>(q: &'a str, p: &str) -> Option<&'a str> {
    let r = q.strip_prefix(p)?;
    if r.is_empty() {
        Some(r)
    } else {
        r.strip_prefix(' ')
    }
}

/// Lo de `q` tras la primera de `opciones` que va delante (la más larga), o
/// `q` tal cual.
fn quitar<'a>(q: &'a str, opciones: &[&str]) -> (&'a str, bool) {
    let mut o: Vec<&&str> = opciones.iter().collect();
    o.sort_by_key(|s| std::cmp::Reverse(s.len()));
    for p in o {
        if let Some(r) = tras(q, p) {
            return (r, true);
        }
    }
    (q, false)
}

/// `q` sin «con la imagen» al final: lo que queda y si lo llevaba.
fn sin_imagen_al_final(q: &str) -> (&str, bool) {
    for c in CON_IMAGEN {
        if let Some(r) = q.strip_suffix(c) {
            return (r.trim_end(), true);
        }
    }
    (q, false)
}

/// El nombre de un chat sin «el chat de» delante.
pub fn chat_dicho(n: &str) -> &str {
    let (n, _) = quitar(
        n.trim(),
        &[
            "el chat de",
            "chat de",
            "el chat del",
            "chat del",
            "the chat",
            "the",
            "el",
        ],
    );
    n.trim()
}

/// Cómo se dice «Mensajes guardados».
pub fn es_guardados(n: &str) -> bool {
    [
        "",
        "guardados",
        "mensajes guardados",
        "mis guardados",
        "mis mensajes guardados",
        "mis mensajes",
        "saved",
        "saved messages",
        "my saved messages",
    ]
    .contains(&n)
}

/// Cómo se dice «este chat».
pub fn es_este(n: &str) -> bool {
    [
        "este",
        "este chat",
        "aqui",
        "actual",
        "el actual",
        "chat",
        "this",
        "this chat",
        "here",
        "current",
    ]
    .contains(&n)
}

/// **«Guárdalo (con la imagen) (en X)»**: el destino y si lleva la imagen.
fn guardar(q: &str) -> Option<(String, bool)> {
    let verbos = [
        "guardamelo",
        "guardalos",
        "guardalas",
        "guardalo",
        "guardala",
        "guardame",
        "guarda",
        "save",
    ];
    let (r, si) = quitar(q, &verbos);
    if !si {
        return None;
    }
    let (r, _) = quitar(r, OBJETOS);
    let (r, img1) = quitar(r, CON_IMAGEN);
    let (r, img2) = sin_imagen_al_final(r);
    let destino = if r.is_empty() {
        String::new()
    } else {
        let (d, en) = quitar(r, &["en", "in", "to", "into"]);
        if !en {
            return None;
        }
        d.to_string()
    };
    Some((destino, img1 || img2))
}

/// **«Mándale esto a X»**: el destino y si lleva la imagen.
fn mandar(q: &str) -> Option<(String, bool)> {
    let verbos = [
        "mandaselos",
        "mandaselo",
        "mandale",
        "mandalo",
        "mandala",
        "manda",
        "enviaselo",
        "enviale",
        "envialo",
        "enviala",
        "envia",
        "reenvialo",
        "reenvia",
        "pasale",
        "pasalo",
        "send",
        "forward",
    ];
    let (r, si) = quitar(q, &verbos);
    if !si {
        return None;
    }
    let (r, _) = quitar(r, OBJETOS);
    let (r, img1) = quitar(r, CON_IMAGEN);
    let (r, img2) = sin_imagen_al_final(r);
    let (d, a) = quitar(r, &["a", "al", "to"]);
    if !a || d.is_empty() {
        return None;
    }
    Some((d.to_string(), img1 || img2))
}

/// **«Apunta esto en mis notas de X»**: la asignatura.
fn apuntar(q: &str) -> Option<String> {
    let verbos = [
        "apuntalo",
        "apuntala",
        "apunta",
        "anotalo",
        "anotala",
        "anota",
        "guardalo",
        "guarda",
        "ponlo",
        "pon",
        "escribelo",
        "escribe",
        "add",
        "save",
        "put",
        "write",
    ];
    let (r, si) = quitar(q, &verbos);
    if !si {
        return None;
    }
    let (r, _) = quitar(r, OBJETOS);
    let (r, en) = quitar(r, &["en", "in", "to", "into"]);
    if !en {
        return None;
    }
    let (r, _) = quitar(r, &["mis", "las", "my", "the"]);
    let (r, notas) = quitar(r, &["notas", "apuntes", "notes"]);
    if !notas {
        return None;
    }
    let (r, _) = quitar(r, &["de la", "de", "del", "for", "of", "on"]);
    let r = r.trim();
    (!r.is_empty()).then(|| r.to_string())
}

/// **Lo de estudiar en lo dicho** (`q`: llano, `crate::texto::llano`).
/// `delante`: la ventana de delante (en una nota o un lienzo, «guárdalo» a
/// secas es guardar lo que se edita: no es de aquí); `hay_respuesta`: si hay
/// algo contestado que guardar; `chats`: los de la app. `None`: no es de
/// aquí.
pub fn interpretar(
    q: &str,
    delante: Option<Clase>,
    hay_respuesta: bool,
    chats: &[Chat],
) -> Option<DeEstudio> {
    let q = q.trim();
    if q.is_empty() || q.len() > 160 {
        return None;
    }
    if let Some(asignatura) = apuntar(q) {
        if !hay_respuesta {
            return Some(DeEstudio::AlModelo);
        }
        return Some(DeEstudio::Orden(
            APUNTAR,
            json!({ "asignatura": asignatura }),
        ));
    }
    let g = guardar(q);
    let (destino, imagen) = g.clone().or_else(|| mandar(q))?;
    if g.is_some() && destino.is_empty() && matches!(delante, Some(Clase::Nota | Clase::Lienzo)) {
        return None;
    }
    if !hay_respuesta {
        return Some(DeEstudio::AlModelo);
    }
    let n = chat_dicho(&destino);
    let chat = if es_guardados(n) {
        String::new()
    } else if es_este(n) {
        if delante == Some(Clase::Chat) {
            "este".to_string()
        } else {
            return Some(DeEstudio::AlModelo);
        }
    } else if matches!(crate::ejecutar::elegir_chat(n, chats), Eleccion::Uno(_)) {
        n.to_string()
    } else {
        return Some(DeEstudio::AlModelo);
    };
    let mut args = json!({ "chat": chat });
    if imagen {
        args["con_imagen"] = json!(true);
    }
    Some(DeEstudio::Orden(GUARDAR, args))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::texto::llano;

    fn chats() -> Vec<Chat> {
        ["Física", "Obra Lima", "Asignaturas"]
            .iter()
            .enumerate()
            .map(|(i, n)| Chat {
                id: format!("c{i}"),
                nombre: n.to_string(),
                cuando: 0,
            })
            .collect()
    }

    fn leer(t: &str, delante: Option<Clase>, hay: bool) -> Option<DeEstudio> {
        interpretar(&llano(t), delante, hay, &chats())
    }

    #[test]
    fn guardar_y_mandar_al_instante() {
        assert_eq!(
            leer("Guárdalo", None, true),
            Some(DeEstudio::Orden(GUARDAR, json!({"chat": ""})))
        );
        assert_eq!(
            leer("guarda eso en mensajes guardados", None, true),
            Some(DeEstudio::Orden(GUARDAR, json!({"chat": ""})))
        );
        assert_eq!(
            leer("guárdalo en el chat de Física", None, true),
            Some(DeEstudio::Orden(GUARDAR, json!({"chat": "fisica"})))
        );
        assert_eq!(
            leer("mándale esto a Física con la imagen", None, true),
            Some(DeEstudio::Orden(
                GUARDAR,
                json!({"chat": "fisica", "con_imagen": true})
            ))
        );
        assert_eq!(
            leer("send this to Obra Lima", None, true),
            Some(DeEstudio::Orden(GUARDAR, json!({"chat": "obra lima"})))
        );
        assert_eq!(
            leer("guárdalo en este chat", Some(Clase::Chat), true),
            Some(DeEstudio::Orden(GUARDAR, json!({"chat": "este"})))
        );
    }

    #[test]
    fn apuntar_en_las_notas_de_una_asignatura() {
        assert_eq!(
            leer("Apunta esto en mis notas de Cálculo", None, true),
            Some(DeEstudio::Orden(APUNTAR, json!({"asignatura": "calculo"})))
        );
        assert_eq!(
            leer("add this to my notes for physics", None, true),
            Some(DeEstudio::Orden(APUNTAR, json!({"asignatura": "physics"})))
        );
    }

    #[test]
    fn si_falta_algo_contesta_el_modelo_y_lo_ajeno_no_es_de_aqui() {
        // Sin nada contestado, o un chat que no hay: al modelo.
        assert_eq!(leer("guárdalo", None, false), Some(DeEstudio::AlModelo));
        assert_eq!(
            leer("mándale esto a Química", None, true),
            Some(DeEstudio::AlModelo)
        );
        assert_eq!(
            leer("apunta esto en mis notas de Cálculo", None, false),
            Some(DeEstudio::AlModelo)
        );
        assert_eq!(
            leer("guárdalo en este chat", Some(Clase::Lector), true),
            Some(DeEstudio::AlModelo)
        );
        // Caso negativo: en una nota, «guárdalo» es guardar la nota; y lo
        // que no es de aquí.
        assert_eq!(leer("guárdalo", Some(Clase::Nota), true), None);
        assert_eq!(leer("abre las tareas", None, true), None);
        assert_eq!(
            leer("guarda la captura en el escritorio y ábrela", None, true),
            None
        );
        assert_eq!(leer("manda un mensaje", None, true), None);
    }
}
