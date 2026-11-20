//! **Si lo que dijo el usuario esta entero** (Android `LoQueDice.kt`,
//! `5b9e1c6f`; el dueno: «corta lo que oye muy rapido, no me deja terminar:
//! le digo "busca un vuelo a Juliaca y luego…", coge lo primero y se pone a
//! trabajar, y lo siguiente lo toma como otro pedido»). Puro: lo usa la
//! pildora del agente antes de dar un pedido hablado por bueno.
//!
//! - [`a_medias`]: acaba en algo que pide mas («y», «pero», «y luego»,
//!   «búscalo en», «…»): no se actua, se espera [`ESPERA_A_MEDIAS_MS`] y se
//!   le une lo siguiente.
//! - [`es_enmienda`]: es un retoque de lo de antes («en Google», «para
//!   mañana», «a las cinco», «mejor en Iberia»): se une al pedido en marcha,
//!   que se rehace con el cambio.
//! - [`unir`]: dos trozos de lo dicho en un pedido.
//! - [`MARCA_A_MEDIAS`]: lo que contesta el modelo (y solo eso) si ve que lo
//!   dicho esta cortado; entonces se espera callado.
//! - El fin de turno de la pildora es mas largo que el de la llamada
//!   ([`FIN_DE_TURNO_MS`]), y lo que llega en la [`GRACIA_MS`] tras dar un
//!   pedido por bueno se le une (lo empezado se cancela).

use super::turnos::FinDeTurno;

/// La marca de «esta cortado, espero».
pub const MARCA_A_MEDIAS: &str = "◐";
/// El silencio que cierra una frase en la pildora (la llamada: 0,7 s).
pub const FIN_DE_TURNO_MS: i64 = 1_200;
/// Lo que se espera a que siga algo dicho a medias.
pub const ESPERA_A_MEDIAS_MS: u64 = 4_000;
/// Si sigue hablando en este rato tras darse un pedido por bueno, se une.
pub const GRACIA_MS: u64 = 2_500;

/// Lo que, tras «y», «pero» u «o», deja la frase abierta.
const TRAS_Y: [&str; 8] = [
    "luego", "despues", "tambien", "ademas", "encima", "entonces", "otra", "otro",
];
const Y: [&str; 8] = ["y", "e", "o", "u", "pero", "and", "or", "but"];
/// Lo de ingles que no acaba una frase.
const CONECTORES_EN: [&str; 17] = [
    "and", "or", "but", "then", "to", "in", "on", "at", "for", "with", "the", "a", "an", "of",
    "from", "because", "so",
];
/// Los pronombres pegados al verbo («búscalo», «ábrela», «mándame»).
const ENCLITICOS: [&str; 8] = ["lo", "la", "los", "las", "le", "me", "te", "nos"];
const PREPOSICIONES: [&str; 7] = ["en", "con", "para", "por", "a", "de", "desde"];

/// **Si `t` esta a medias**: acaba en un conector, en «y luego», en
/// «búscalo en…» o en puntos suspensivos. El punto final no cuenta (el
/// reconocedor lo pone siempre, aunque la frase siga).
pub fn a_medias(t: &str) -> bool {
    let limpio = t.trim();
    if limpio.is_empty() {
        return false;
    }
    if limpio.ends_with('…') || limpio.ends_with("...") {
        return true;
    }
    let p = super::palabras(limpio);
    let Some(u) = p.last() else {
        return false;
    };
    if FinDeTurno::pide_mas(limpio)
        || CONECTORES_EN.contains(&u.as_str())
        || super::dichos_en_ingles::a_medias(&p)
    {
        return true;
    }
    if p.len() >= 2 && Y.contains(&p[p.len() - 2].as_str()) && TRAS_Y.contains(&u.as_str()) {
        return true;
    }
    // «búscalo en», «hazlo para»: un verbo con su pronombre y una preposicion.
    p.len() >= 2
        && PREPOSICIONES.contains(&u.as_str())
        && ENCLITICOS
            .iter()
            .any(|e| p[p.len() - 2].len() > e.len() + 2 && p[p.len() - 2].ends_with(e))
}

/// Como empieza un retoque (palabras sueltas o frases, sin tildes).
const ENMIENDAS: &[&str] = &[
    "en",
    "para",
    "por",
    "a las",
    "a la",
    "al",
    "desde",
    "hasta",
    "mejor",
    "no",
    "pero",
    "que sea",
    "que salga",
    "que llegue",
    "buscalo",
    "busca en",
    "buscalo en",
    "hazlo",
    "ponlo",
    "con",
    "sin",
    "solo",
    "el lunes",
    "el martes",
    "el miercoles",
    "el jueves",
    "el viernes",
    "el sabado",
    "el domingo",
    "el dia",
    "manana",
    "hoy",
    "pasado",
    "esta tarde",
    "esta noche",
    "esta manana",
    "y que",
    "y tambien",
    "tambien",
    "ah",
    "o sea",
    "quiero decir",
    "in",
    "on",
    "for",
    "at",
    "from",
    "instead",
    "actually",
    "i mean",
    "make it",
    "tomorrow",
];

/// **Si `t` retoca lo pedido antes**: corto (unas ocho palabras como mucho)
/// y empieza como un retoque.
pub fn es_enmienda(t: &str) -> bool {
    let p = super::palabras(t);
    if p.is_empty() || p.len() > 8 {
        return false;
    }
    let junto = p.join(" ");
    ENMIENDAS
        .iter()
        .any(|e| junto == *e || junto.starts_with(&format!("{e} ")))
        || super::dichos_en_ingles::es_enmienda(&p)
}

/// **Une** lo dicho antes y lo de ahora en un solo pedido.
pub fn unir(antes: &str, ahora: &str) -> String {
    let a = antes
        .trim()
        .trim_end_matches('…')
        .trim_end_matches("...")
        .trim_end();
    let b = ahora.trim();
    match (a.is_empty(), b.is_empty()) {
        (true, _) => b.to_string(),
        (_, true) => a.to_string(),
        _ => format!("{a} {b}"),
    }
}

/// Si la respuesta del modelo es solo la marca de «esta a medias».
pub fn es_marca_a_medias(respuesta: &str) -> bool {
    respuesta.trim() == MARCA_A_MEDIAS
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_queda_a_medias_espera() {
        for si in [
            "busca un vuelo a Juliaca y luego",
            "busca un vuelo a Juliaca y luego.",
            "ábrelo y",
            "búscalo en",
            "mándamelo para",
            "pon una tarea para el…",
            "search flights to Lima and",
            "pero",
            // Mezclado (Android `49ee1085`).
            "abre el chat de la obra and also",
            "busca el plano in my",
        ] {
            assert!(a_medias(si), "{si}");
        }
        for no in [
            "abre las tareas",
            "busca un vuelo a Juliaca",
            "pon una tarea para mañana",
            "open the calendar",
            "",
        ] {
            assert!(!a_medias(no), "{no}");
        }
    }

    #[test]
    fn los_retoques_se_unen_al_pedido() {
        for si in [
            "en Google",
            "para mañana",
            "a las cinco",
            "mejor en Iberia",
            "no, desde Lima",
            "el viernes",
            "tomorrow",
            "no wait, from Lima",
            "better on Monday",
        ] {
            assert!(es_enmienda(si), "{si}");
        }
        for no in [
            "abre las tareas",
            "busca un vuelo a Juliaca para el viernes por la tarde con equipaje",
            "nota nueva",
            "",
        ] {
            assert!(!es_enmienda(no), "{no}");
        }
        assert_eq!(
            unir("busca un vuelo a Juliaca y luego…", "un hotel"),
            "busca un vuelo a Juliaca y luego un hotel"
        );
        assert_eq!(unir("", "hola"), "hola");
        assert!(es_marca_a_medias(" ◐\n"));
        assert!(!es_marca_a_medias("◐ espera"));
    }
}
