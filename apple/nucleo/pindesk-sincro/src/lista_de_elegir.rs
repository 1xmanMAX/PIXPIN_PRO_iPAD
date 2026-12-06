//! **Que chats salen en la lista de elegir que sincronizar** (Android
//! 82782bd3, `ChatsDeLaSincro`, 29-nov-2026). El usuario: en esa lista no
//! deben salir **«Enviados»** (no viaja nunca, [`crate::turno::ENVIADOS`])
//! ni **el chat del asistente**. Las dos reglas, aqui:
//!
//! - [`se_sincroniza`]: lo que puede viajar. «Enviados» no, venga de este
//!   aparato o del catalogo del otro.
//! - [`se_elige`]: lo que se ensena para marcar o desmarcar. Ademas de
//!   «Enviados», se queda fuera el chat del asistente: no es un chat que se
//!   decida mandar o no (el PC deja en el sus automatizaciones y figuras),
//!   asi que **sigue viajando como hasta ahora**, con lo que tuviera elegido
//!   antes con ese aparato (todo, si nunca se eligio), sin salir en la lista
//!   ([`repartir`], [`elegidos`]).

use std::collections::BTreeSet;

/// El nombre del chat del asistente (el de `almacen::NOMBRE_ASISTENTE` del
/// PC y `ChatDelAsistente.NOMBRE` de Android).
pub const NOMBRE_DEL_ASISTENTE: &str = "Asistente";

/// Si `chat` puede viajar.
pub fn se_sincroniza(chat: &str) -> bool {
    !crate::turno::es_local(Some(chat))
}

/// **Si `chat` es el del asistente**: el marcado aqui (`del_asistente`) o,
/// si no esta en este aparato (`aqui` falso), el que se llama asi alli.
pub fn es_del_asistente(
    chat: &str,
    nombre: Option<&str>,
    aqui: bool,
    del_asistente: &BTreeSet<String>,
) -> bool {
    del_asistente.contains(chat)
        || (!aqui && nombre.is_some_and(|n| n.trim().eq_ignore_ascii_case(NOMBRE_DEL_ASISTENTE)))
}

/// Si `chat` sale en la lista de elegir.
pub fn se_elige(
    chat: &str,
    nombre: Option<&str>,
    aqui: bool,
    del_asistente: &BTreeSet<String>,
) -> bool {
    se_sincroniza(chat) && !es_del_asistente(chat, nombre, aqui, del_asistente)
}

/// Lo que sale en la lista y lo que viaja sin salir en ella.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reparto {
    pub en_la_lista: Vec<String>,
    pub sin_ensenar: Vec<String>,
}

/// **Reparte** `candidatos` (los que se sincronizarian, en su orden) entre
/// la lista de elegir y los que van sin ensenarse. `nombre_de` da el nombre
/// de cada uno y si esta en este aparato.
pub fn repartir(
    candidatos: &[String],
    nombre_de: impl Fn(&str) -> (Option<String>, bool),
    del_asistente: &BTreeSet<String>,
) -> Reparto {
    let mut r = Reparto::default();
    for c in candidatos.iter().filter(|c| se_sincroniza(c)) {
        let (nombre, aqui) = nombre_de(c);
        if se_elige(c, nombre.as_deref(), aqui, del_asistente) {
            r.en_la_lista.push(c.clone());
        } else {
            r.sin_ensenar.push(c.clone());
        }
    }
    r
}

/// **Lo elegido de verdad** tras la lista: lo marcado en ella mas los que no
/// salen en ella y ya iban con ese aparato (`antes`; `None` si nunca se
/// eligio: van todos). Asi quitar el asistente de la lista no cambia si
/// viaja. «Enviados» no entra nunca.
pub fn elegidos(
    marcados: &BTreeSet<String>,
    reparto: &Reparto,
    antes: Option<&BTreeSet<String>>,
) -> BTreeSet<String> {
    marcados
        .iter()
        .filter(|c| se_sincroniza(c))
        .cloned()
        .chain(
            reparto
                .sin_ensenar
                .iter()
                .filter(|c| antes.is_none_or(|a| a.contains(*c)))
                .cloned(),
        )
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::turno::ENVIADOS;

    fn s(v: &[&str]) -> BTreeSet<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    /// Lo de aqui: «obra», «ia-1» (el del asistente, marcado), «Enviados».
    fn nombre_de(c: &str) -> (Option<String>, bool) {
        let (n, aqui) = match c {
            "general" => ("Conversación general", true),
            "obra" => ("Reforma Olmo", true),
            "ia-1" => ("Mi ayudante", true),
            "ia-del-pc" => ("Asistente", false),
            "huerto" => ("Huerto", false),
            _ => ("Enviados", true),
        };
        (Some(n.to_string()), aqui)
    }

    #[test]
    fn enviados_no_se_sincroniza_y_lo_demas_si() {
        assert!(!se_sincroniza(ENVIADOS));
        assert!(se_sincroniza("obra"));
        assert!(se_sincroniza("general"));
    }

    #[test]
    fn la_lista_de_elegir_no_trae_enviados_ni_el_asistente() {
        let candidatos: Vec<String> = ["general", "obra", "ia-1", ENVIADOS, "ia-del-pc", "huerto"]
            .iter()
            .map(|x| x.to_string())
            .collect();
        let r = repartir(&candidatos, nombre_de, &s(&["ia-1"]));
        assert_eq!(r.en_la_lista, vec!["general", "obra", "huerto"]);
        assert_eq!(r.sin_ensenar, vec!["ia-1", "ia-del-pc"]);
        // Uno de aqui que solo se llama «Asistente», sin marca, si sale: aqui
        // manda la marca.
        assert!(se_elige("x", Some("Asistente"), true, &s(&[])));
    }

    #[test]
    fn el_asistente_sigue_viajando_como_antes_y_enviados_nunca() {
        let candidatos: Vec<String> = ["obra", "ia-1", ENVIADOS, "huerto"]
            .iter()
            .map(|x| x.to_string())
            .collect();
        let r = repartir(&candidatos, nombre_de, &s(&["ia-1"]));
        // Nunca se eligio con ese aparato: va todo, el asistente tambien.
        assert_eq!(elegidos(&s(&["obra"]), &r, None), s(&["obra", "ia-1"]));
        // Se eligio sin el asistente: sigue sin ir.
        let antes = s(&["obra", "huerto"]);
        assert_eq!(elegidos(&s(&["obra"]), &r, Some(&antes)), s(&["obra"]));
        // Aunque algo marcara «Enviados», no entra.
        let antes = s(&["ia-1"]);
        assert_eq!(
            elegidos(&s(&["huerto", ENVIADOS]), &r, Some(&antes)),
            s(&["huerto", "ia-1"])
        );
    }
}
