//! **Lo que se dice en ingles** (Android `agente/DichosEnIngles.kt`,
//! `49ee1085`; el dueno: «unas cosas las digo en ingles y otras en
//! espanol», ver [`super::dos_idiomas`]): lo que [`super::lo_que_dice`] y el
//! fin de turno ([`super::turnos::FinDeTurno::pide_mas`]) miran ademas de lo
//! suyo, para que una frase mezclada («busca un vuelo a Juliaca and then…»,
//! «no wait, from Lima») se entienda igual. Todo sin tildes y en minusculas,
//! como lo normalizado ([`super::palabras`]).

/// Lo que, al final, deja la frase abierta (ademas de los conectores de
/// [`super::lo_que_dice`]: «and», «then», «to», «on»…).
const ABIERTO_AL_FINAL: [&str; 23] = [
    "also", "after", "into", "onto", "about", "by", "like", "than", "if", "when", "while", "plus",
    "my", "your", "our", "their", "his", "her", "its", "um", "uh", "erm", "hmm",
];

/// Lo que, tras «and» o «y», anuncia mas.
const TRAS_AND: [&str; 6] = ["finally", "next", "also", "too", "plus", "afterwards"];

/// **Si las palabras (ya normalizadas) acaban abiertas en ingles**: «and
/// also», «search it on my», «and after».
pub fn a_medias(p: &[String]) -> bool {
    let Some(u) = p.last() else {
        return false;
    };
    if ABIERTO_AL_FINAL.contains(&u.as_str()) {
        return true;
    }
    p.len() >= 2
        && ["and", "y", "e"].contains(&p[p.len() - 2].as_str())
        && TRAS_AND.contains(&u.as_str())
}

const DIAS: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];

/// Como empieza un retoque de lo pedido en ingles (las palabras juntas).
const ENMIENDAS: &[&str] = &[
    "no wait",
    "wait",
    "rather",
    "better",
    "with",
    "without",
    "only",
    "just",
    "also",
    "and also",
    "by",
    "next week",
    "this morning",
    "this afternoon",
    "this evening",
    "this week",
    "search it on",
    "search it in",
    "search on",
    "search in",
    "look it up",
    "do it",
    "put it",
    "send it",
    "make that",
];

/// **Si las palabras (ya normalizadas) empiezan como un retoque en
/// ingles** («no wait, from Lima», «better on Monday», «do it with
/// Google»). Lo largo lo mira [`super::lo_que_dice::es_enmienda`].
pub fn es_enmienda(p: &[String]) -> bool {
    if p.is_empty() {
        return false;
    }
    let junto = p.join(" ");
    let empieza = |e: &str| junto == e || junto.starts_with(&format!("{e} "));
    ENMIENDAS.iter().any(|e| empieza(e))
        || (p.len() >= 2
            && ["next", "on"].contains(&p[0].as_str())
            && DIAS.contains(&p[1].as_str()))
}

/// **Los conectores ingleses que dejan la frase abierta** al cerrar un
/// turno (`FinDeTurno.CONECTORES_EN`). Sin «in» ni «on», que en ingles
/// acaban muchas frases («log in», «turn it on»).
pub const CONECTORES_DEL_TURNO: [&str; 20] = [
    "and", "or", "but", "so", "then", "to", "the", "an", "of", "for", "with", "from", "my", "your",
    "because", "if", "when", "um", "uh", "erm",
];

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::llamada::palabras;

    #[test]
    fn lo_que_queda_abierto_en_ingles() {
        for si in [
            "open my tasks and also",
            "search it on my",
            "send it to Juan and then and finally",
            "y also",
            "book a flight, um",
        ] {
            assert!(a_medias(&palabras(si)), "{si}");
        }
        for no in ["open my tasks", "turn it on", "log in", "and", ""] {
            assert!(!a_medias(&palabras(no)), "{no}");
        }
    }

    #[test]
    fn los_retoques_en_ingles() {
        for si in [
            "no, wait, from Lima",
            "better on Monday",
            "on friday",
            "next Tuesday please",
            "do it with Google",
            "this afternoon",
            "search it on Google",
        ] {
            assert!(es_enmienda(&palabras(si)), "{si}");
        }
        for no in ["open my tasks", "nothing", "onboarding", "next", ""] {
            assert!(!es_enmienda(&palabras(no)), "{no}");
        }
    }
}
