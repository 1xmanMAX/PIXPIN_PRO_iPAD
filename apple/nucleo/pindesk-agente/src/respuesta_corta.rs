//! **Respuestas cortas al actuar** (Android `RespuestaCorta`, 21-nov-2026,
//! el dueño: «a "haz esto" dice "claro, lo voy a hacer", lo hace y luego
//! explica "he hecho esto, esto y esto". Sobra: ya lo estoy viendo; alarga la
//! conversación y los tokens. Al terminar basta un "Listo, ya lo puse"»).
//!
//! - **Sin preámbulo**: se quita del principio de la respuesta final
//!   («Claro, …», «¡Perfecto! …», «Sure, …»).
//! - **Tras una acción que se ve** (abrir, apuntar, tachar, marcar…), una
//!   frase muy corta en el idioma del usuario: la primera, si es corta
//!   ([`MAX_PALABRAS`]); si no, «Listo.» ([`listo`]).
//! - **Se detalla solo si hace falta**: si algo falló o falta un dato, si hay
//!   que elegir (una pregunta), si la acción no se ve (lo que solo lee:
//!   buscar, leer, contestar) o si su resultado ya es la respuesta. Eso no se
//!   toca nunca.
//!
//! Sin expresiones regulares (el nucleo no las trae): palabras sueltas.

use crate::texto::llano;

/// Lo más largo que se deja tras una acción que se ve (en palabras).
pub const MAX_PALABRAS: usize = 6;
/// Lo más largo que se deja de lo que dice una acción que no se ve.
pub const MAX_PALABRAS_SIN_VERSE: usize = 14;
/// Lo más que se dice de una lista de tareas: tantas, y de cada una tantas
/// palabras.
pub const TAREAS_DICHAS: usize = 5;
pub const PALABRAS_POR_TAREA: usize = 6;

/// El «Listo.» de cada idioma (el que no esté, en español).
const LISTO: &[(&str, &str)] = &[
    ("es", "Listo."),
    ("en", "Done."),
    ("pt", "Pronto."),
    ("fr", "C'est fait."),
    ("it", "Fatto."),
    ("de", "Erledigt."),
    ("ca", "Fet."),
    ("nl", "Klaar."),
    ("pl", "Gotowe."),
    ("ru", "Готово."),
    ("zh", "好了。"),
    ("ja", "完了しました。"),
    ("ko", "완료했어요."),
    ("ar", "تم."),
    ("tr", "Tamam."),
    ("hi", "हो गया।"),
    ("id", "Selesai."),
];

/// **«Listo.»** en `idioma` (código de dos letras).
pub fn listo(idioma: &str) -> &'static str {
    let i: String = idioma.to_lowercase().chars().take(2).collect();
    LISTO
        .iter()
        .find(|(k, _)| *k == i)
        .map_or("Listo.", |(_, v)| v)
}

const INGLES: &[&str] = &[
    "the", "my", "your", "open", "go", "show", "add", "set", "remind", "did", "do", "does", "done",
    "what", "undo", "search", "find", "please", "it", "this", "that", "is", "are", "have", "you",
    "and", "then", "page", "next", "back", "to", "in", "on", "put", "make", "create", "turn",
    "switch", "share", "send",
];
const ESPANOL: &[&str] = &[
    "el",
    "la",
    "los",
    "las",
    "mi",
    "mis",
    "abre",
    "ve",
    "pon",
    "apunta",
    "busca",
    "que",
    "qué",
    "lo",
    "has",
    "hiciste",
    "deshaz",
    "deshazlo",
    "y",
    "en",
    "de",
    "del",
    "al",
    "un",
    "una",
    "por",
    "para",
    "con",
    "página",
    "pagina",
    "siguiente",
    "vuelve",
    "cambia",
    "comparte",
    "manda",
    "envía",
    "envia",
];

/// Las palabras de `t` en minúsculas (con su tilde), sin signos.
fn palabras_de(t: &str) -> Vec<String> {
    t.to_lowercase()
        .split(|c: char| !(c.is_alphanumeric() || c == '\''))
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// **El idioma de lo que dijo** («es» o «en»; en la duda, `por_defecto`):
/// en el que se le contesta.
pub fn idioma_de(pedido: &str, por_defecto: &str) -> &'static str {
    let w = palabras_de(pedido);
    let en = w.iter().filter(|p| INGLES.contains(&p.as_str())).count();
    let es = w.iter().filter(|p| ESPANOL.contains(&p.as_str())).count()
        + pedido.chars().filter(|c| "ñáéíóú¿¡".contains(*c)).count();
    if en > es {
        "en"
    } else if es > en || por_defecto != "en" {
        "es"
    } else {
        "en"
    }
}

/// Cuántas palabras tiene `t` (las que llevan letra o número).
pub fn palabras(t: &str) -> usize {
    t.split_whitespace()
        .filter(|w| w.chars().any(char::is_alphanumeric))
        .count()
}

/// Las frases de `t` (por su punto, su exclamación, su pregunta o su salto
/// de línea).
pub fn frases(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut actual = String::new();
    let mut tras_fin = false;
    for c in t.trim().chars() {
        if c == '\n' {
            if !actual.trim().is_empty() {
                v.push(actual.trim().to_string());
            }
            actual.clear();
            tras_fin = false;
            continue;
        }
        if tras_fin && c.is_whitespace() {
            if !actual.trim().is_empty() {
                v.push(actual.trim().to_string());
            }
            actual.clear();
            tras_fin = false;
            continue;
        }
        actual.push(c);
        tras_fin = ".!?…。".contains(c);
    }
    if !actual.trim().is_empty() {
        v.push(actual.trim().to_string());
    }
    v
}

/// Lo que suena a preámbulo al principio («claro», «perfecto», «sure»…),
/// en llano: tiene que ir seguido de un signo.
const PREAMBULO: &[&str] = &[
    "claro que si",
    "claro",
    "por supuesto",
    "perfecto",
    "genial",
    "vale",
    "okay",
    "okey",
    "ok",
    "de acuerdo",
    "entendido",
    "muy bien",
    "bien",
    "sure",
    "of course",
    "great",
    "alright",
    "all right",
    "got it",
    "certainly",
    "absolutely",
    "no problem",
];

/// `t` sin el preámbulo de delante (si lo tiene).
pub fn sin_preambulo(t: &str) -> String {
    let s = t.trim_start().trim_start_matches(['¡', '¿']).trim_start();
    for p in PREAMBULO {
        // Lo de delante, con tantas letras como el preámbulo (el llano tiene
        // las mismas palabras, sin tildes).
        let n = p.chars().count();
        let cabeza: String = s.chars().take(n).collect();
        if llano(&cabeza) != *p {
            continue;
        }
        let resto: String = s.chars().skip(n).collect();
        let sin_signos = resto.trim_start_matches(|c: char| ",.!:—-".contains(c));
        if sin_signos.len() < resto.len() {
            return sin_signos.trim_start().to_string();
        }
    }
    t.trim().to_string()
}

/// **Si suena a lo de antes de una herramienta** («voy a…», «déjame…», «let
/// me…»): lo que iba a hacer, no lo hecho.
pub fn parece_antes_de_herramienta(t: &str) -> bool {
    let q = llano(t.trim_start().trim_start_matches(['¡', '¿']));
    const ANTES: &[&str] = &[
        "voy a",
        "vamos a",
        "dejame",
        "un momento",
        "un segundo",
        "primero",
        "ahora voy",
        "ahora abro",
        "ahora busco",
        "ahora miro",
        "ahora lo",
        "buscando",
        "abriendo",
        "mirando",
        "leyendo",
        "espera",
        "a ver",
        "let me",
        "i ll",
        "i will",
        "first",
        "one moment",
        "looking",
        "opening",
        "searching",
    ];
    ANTES
        .iter()
        .any(|a| q == *a || q.starts_with(&format!("{a} ")))
}

/// Lo que obliga a dejarla como está: una pregunta (hay que elegir) o un
/// fallo dicho.
fn con_detalle(t: &str) -> bool {
    if t.contains('?') {
        return true;
    }
    let q = format!(" {} ", llano(t).replace('\'', " "));
    [
        " no pude ",
        " no puedo ",
        " fallo ",
        " error ",
        " no encontr",
        " no hay ",
        " no sale ",
        " couldn t ",
        " couldnt ",
        " could not ",
        " cannot ",
        " can not ",
        " can t ",
        " failed ",
        " not found ",
        " no result",
    ]
    .iter()
    .any(|p| q.contains(p))
}

/// `t` sin la pregunta de cortesía del final («¿Algo más?», «Anything
/// else?»).
fn sin_coletilla(t: &str) -> String {
    let t = t.trim();
    if !t.ends_with('?') {
        return t.to_string();
    }
    // La última frase: lo de tras el último fin de frase o el último «¿».
    let corte = t[..t.len() - 1]
        .rfind(|c: char| ".!?\n".contains(c))
        .map_or(0, |i| i + 1);
    let corte = t[corte..].find('¿').map_or(corte, |i| corte + i);
    let ultima = llano(&t[corte..]);
    let ultima = ultima.trim();
    let mut coletillas: Vec<String> = Vec::new();
    for p in [
        "",
        "necesitas ",
        "quieres ",
        "deseas ",
        "te ayudo con ",
        "te ayudo en ",
    ] {
        for c in ["algo mas", "alguna cosa mas", "nada mas"] {
            for s in ["", " que pueda hacer", " que haga"] {
                coletillas.push(format!("{p}{c}{s}"));
            }
        }
    }
    for e in [
        "anything else",
        "is there anything else",
        "anything else i can do",
        "anything else you need",
        "is there anything else i can do",
        "is there anything else you need",
        "can i help with anything else",
        "may i help with anything else",
    ] {
        coletillas.push(e.to_string());
    }
    if coletillas.iter().any(|c| c == ultima) {
        t[..corte].trim().to_string()
    } else {
        t.to_string()
    }
}

/// «He apuntado…», «I've added…»: repetir lo que ya ve.
fn es_he_hecho(t: &str) -> bool {
    let q = llano(t).replace('\'', " ");
    let mut w: Vec<&str> = q.split_whitespace().collect();
    if w.first()
        .is_some_and(|p| ["ya", "te", "le", "os", "les"].contains(p))
    {
        w.remove(0);
    }
    if w.first()
        .is_some_and(|p| ["lo", "la", "los", "las"].contains(p))
    {
        w.remove(0);
    }
    matches!(
        w.as_slice(),
        ["he" | "hemos" | "ive" | "weve", ..] | ["i" | "we", "ve" | "have", ..]
    )
}

fn mayuscula(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn corta(t: &str, pedido: &str) -> String {
    let l = listo(idioma_de(pedido, "es")).to_string();
    let s = mayuscula(&sin_preambulo(t));
    if s.is_empty() {
        return l;
    }
    let Some(primera) = frases(&s).into_iter().next() else {
        return l;
    };
    if parece_antes_de_herramienta(&primera) {
        return l;
    }
    if es_he_hecho(&primera) && palabras(&primera) > 3 {
        return l;
    }
    if palabras(&primera) <= MAX_PALABRAS {
        primera
    } else {
        l
    }
}

/// **La respuesta final del modelo tras actuar**, corta. `hechas`: las
/// acciones hechas bien en el turno; `visibles`: si todas se ven (ninguna
/// solo lee); `detalle`: si algo falló, faltó o se dijo que no (se deja como
/// está). Con `pedido` se sabe el idioma del «Listo.».
pub fn tras_actuar(
    texto: &str,
    hechas: &[String],
    visibles: bool,
    detalle: bool,
    pedido: &str,
) -> String {
    let t = texto.trim();
    if t.is_empty() || hechas.is_empty() || !visibles || detalle {
        return t.to_string();
    }
    let s = sin_coletilla(t);
    if s.is_empty() {
        return listo(idioma_de(pedido, "es")).to_string();
    }
    if con_detalle(&s) {
        return t.to_string();
    }
    corta(&s, pedido)
}

/// **«¿Qué tengo pendiente?», dicho corto** (22-nov-2026, el banco: se
/// decía solo «Tareas pendientes (4):»): «Tienes 4 tareas pendientes:
/// comprar cemento, … y llamar al aparejador.». Como mucho
/// [`TAREAS_DICHAS`], cada una recortada a [`PALABRAS_POR_TAREA`] palabras,
/// sin su fecha ni la lista. `texto`: lo que da `consultar_tareas`; si no
/// tiene esa forma, `None`.
pub fn de_las_tareas(texto: &str, pedido: &str) -> Option<String> {
    let lineas: Vec<&str> = texto
        .trim()
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let cabecera = *lineas.first()?;
    let tareas: Vec<String> = lineas
        .iter()
        .filter_map(|l| l.strip_prefix('☐').or_else(|| l.strip_prefix('☑')))
        .map(|t| t.split(" — ").next().unwrap_or("").trim().to_string())
        .filter(|t| !t.is_empty())
        .collect();
    if tareas.is_empty() {
        return None;
    }
    // «Tareas pendientes (4):» → que = «pendientes», cuantas = 4.
    let (que, cuantas) = cabecera
        .strip_prefix("Tareas")
        .and_then(|r| {
            let r = r.trim_end_matches(':').trim();
            let abre = r.rfind('(')?;
            let n: usize = r[abre + 1..].trim_end_matches(')').trim().parse().ok()?;
            Some((r[..abre].trim().to_string(), n))
        })
        .unwrap_or((String::new(), tareas.len()));
    let ingles = idioma_de(pedido, "es") == "en";
    let inicio = if ingles {
        format!("You have {cuantas}:")
    } else if !que.is_empty() {
        format!("Tienes {cuantas} tareas {que}:")
    } else {
        format!("Tienes {cuantas} tareas:")
    };
    let dichas: Vec<String> = tareas
        .iter()
        .take(TAREAS_DICHAS)
        .map(|t| {
            let p: Vec<&str> = t.split_whitespace().collect();
            let corta = if p.len() > PALABRAS_POR_TAREA {
                format!("{}…", p[..PALABRAS_POR_TAREA].join(" "))
            } else {
                t.clone()
            };
            // «Comprar cemento» en medio de la frase va en minúscula (no un
            // nombre: «Marta», «PDF»).
            let mut c = corta.chars();
            match (c.next(), c.next()) {
                (Some(a), Some(b)) if a.is_uppercase() && b.is_lowercase() => {
                    a.to_lowercase().chain(corta.chars().skip(1)).collect()
                }
                _ => corta,
            }
        })
        .collect();
    let resto = cuantas.saturating_sub(dichas.len());
    let y = if ingles { "and" } else { "y" };
    let lista = if resto > 0 {
        format!(
            "{}{}",
            dichas.join(", "),
            if ingles {
                format!(" and {resto} more")
            } else {
                format!(" y {resto} más")
            }
        )
    } else if dichas.len() == 1 {
        dichas[0].clone()
    } else {
        format!(
            "{} {y} {}",
            dichas[..dichas.len() - 1].join(", "),
            dichas[dichas.len() - 1]
        )
    };
    Some(format!("{inicio} {lista}."))
}

/// **Lo que se dice tras una orden hecha al instante** (sin modelo): el
/// texto de la acción si ya es corto; si es largo y la acción se ve,
/// «Listo.»; si no, su primera frase.
pub fn de_lo_local(texto: &str, visible: bool, pedido: &str) -> String {
    let t = texto.trim();
    let l = listo(idioma_de(pedido, "es")).to_string();
    if t.is_empty() {
        return l;
    }
    let tope = if visible {
        MAX_PALABRAS
    } else {
        MAX_PALABRAS_SIN_VERSE
    };
    if palabras(t) <= tope {
        return t.to_string();
    }
    let fs = frases(t);
    if let Some(p) = fs.first().filter(|p| palabras(p) <= tope) {
        return p.clone();
    }
    if con_detalle(t) || !visible {
        return fs.into_iter().next().unwrap_or_else(|| t.to_string());
    }
    l
}

#[cfg(test)]
mod pruebas {
    //! Las de `RespuestaCortaTest.kt` que no necesitan el planificador (esas
    //! van en `tests/arnes.rs`).
    use super::*;

    fn hechas(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn tras_actuar_sin_preambulo_ni_repetir_lo_hecho() {
        let t = "¡Claro! He apuntado la tarea «comprar pan» en tu lista Compras para mañana a las 10:00, y te avisaré a esa hora para que no se te olvide. ¿Algo más?";
        assert_eq!(
            tras_actuar(
                t,
                &hechas(&["anadir_tarea"]),
                true,
                false,
                "apunta comprar pan para mañana a las 10"
            ),
            "Listo."
        );
        let en = "Sure! I've added the task buy bread to your Shopping list for tomorrow at 10 and I'll remind you then.";
        assert_eq!(
            tras_actuar(
                en,
                &hechas(&["anadir_tarea"]),
                true,
                false,
                "add buy bread to my list for tomorrow"
            ),
            "Done."
        );
    }

    #[test]
    fn lo_corto_y_lo_que_hay_que_elegir_se_deja() {
        let a = hechas(&["abrir_documento"]);
        assert_eq!(
            tras_actuar(
                "Abierto «DeepSeek-R1».",
                &a,
                true,
                false,
                "abre el de deepseek"
            ),
            "Abierto «DeepSeek-R1»."
        );
        let elegir = "Hay dos listas que se llaman Compras: ¿en cuál la pongo?";
        assert_eq!(tras_actuar(elegir, &a, true, false, "apunta pan"), elegir);
        let charla = "El hormigón HA-25 aguanta 25 megapascales a los 28 días, que es lo normal en una losa.";
        assert_eq!(
            tras_actuar(charla, &[], true, false, "qué es el HA-25"),
            charla
        );
        let largo = "Abrí Tareas pero no pude apuntarla porque la lista Compras ya no existe en este equipo.";
        assert_eq!(tras_actuar(largo, &a, true, true, "apunta pan"), largo);
        // Lo que no se ve (buscar, leer) se deja entero.
        let leido = "Tienes dos tareas pendientes en la pantalla: comprar pan y llamar a Juan por lo de la obra.";
        assert_eq!(tras_actuar(leido, &a, false, false, "¿qué tengo?"), leido);
        // «Voy a…» al final es lo que iba a hacer: con «Listo.» basta.
        assert_eq!(
            tras_actuar(
                "Voy a abrir las tareas ahora mismo para ti.",
                &a,
                true,
                false,
                "abre tareas"
            ),
            "Listo."
        );
    }

    #[test]
    fn lo_de_al_instante_tambien_es_corto() {
        let t = de_lo_local(
            "Apuntada «comprar pan» en la lista Compras para mañana a las 10:00; te avisaré a esa hora.",
            true,
            "apunta comprar pan mañana a las 10",
        );
        assert!(palabras(&t) <= MAX_PALABRAS, "{t}");
        assert_eq!(
            de_lo_local(
                "Llevado al primero de 5 (Obra). 1. Obra: «DeepSeek-R1» (DeepSeek-R1.pdf) [id=a1] 2. Casa: «Otro» [id=b2]",
                false,
                "busca deepseek en los chats"
            ),
            "Llevado al primero de 5 (Obra)."
        );
    }

    #[test]
    fn las_tareas_se_dicen_cortas() {
        let t = "Tareas pendientes (4):\nInbox:\n  ☐ Comprar cemento\n  ☐ Enviar presupuesto a Marta — hoy 17:00\n  ☐ Revisar plano de instalaciones\n  ☐ Llamar al aparejador — mañana 09:00";
        assert_eq!(
            de_las_tareas(t, "¿qué tengo pendiente?").unwrap(),
            "Tienes 4 tareas pendientes: comprar cemento, enviar presupuesto a Marta, revisar plano de instalaciones y llamar al aparejador."
        );
        assert!(
            de_las_tareas(t, "what do i have to do")
                .unwrap()
                .starts_with("You have 4:")
        );
        assert_eq!(de_las_tareas("No hay tareas.", "¿qué tengo?"), None);
    }

    #[test]
    fn el_listo_va_en_el_idioma_del_usuario() {
        assert_eq!(idioma_de("open my tasks please", "es"), "en");
        assert_eq!(idioma_de("abre mis tareas", "en"), "es");
        assert_eq!(listo("en"), "Done.");
        assert_eq!(listo("xx"), "Listo.");
    }
}
