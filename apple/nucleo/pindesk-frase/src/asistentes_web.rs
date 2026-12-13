//! **Los asistentes web** (Android `ee125307`, `AccesosRapidos` y
//! `AsistentesEnLaWeb`, 9-dic-2026; el usuario: «que pueda hablar con
//! ChatGPT, DeepSeek, Qwen o Claude en el navegador»): la lista de serie
//! (nombres propios, no se traducen) y **«abre ChatGPT»** dicho a la píldora
//! o al agente, que abre su web en el navegador de PinDesk.
//!
//! Portable y sin red: lo usan el agente (`pindesk_agente`) y el menú de
//! accesos del navegador (`apps/pindesk/src/navegar.rs`).

use crate::fechas::normalizar;

/// Un asistente web: su id, su nombre (propio) y su dirección.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AsistenteWeb {
    pub id: &'static str,
    pub nombre: &'static str,
    pub url: &'static str,
    /// Como se dice además de su nombre (llano, sin tildes).
    pub otros_nombres: &'static [&'static str],
}

/// **Los de serie**, en el orden del móvil.
pub const DE_SERIE: &[AsistenteWeb] = &[
    AsistenteWeb {
        id: "chatgpt",
        nombre: "ChatGPT",
        url: "https://chatgpt.com/",
        otros_nombres: &["chat gpt", "chat gepete", "chatgepete", "openai", "gpt"],
    },
    AsistenteWeb {
        id: "deepseek",
        nombre: "DeepSeek",
        url: "https://chat.deepseek.com/",
        otros_nombres: &["deep seek", "dipsik", "dip sik", "dipsic"],
    },
    AsistenteWeb {
        id: "qwen",
        nombre: "Qwen",
        url: "https://chat.qwen.ai/",
        otros_nombres: &["quen", "cuen", "kwen"],
    },
    AsistenteWeb {
        id: "claude",
        nombre: "Claude",
        url: "https://claude.ai/",
        otros_nombres: &["clod", "claud", "clode"],
    },
    AsistenteWeb {
        id: "gemini",
        nombre: "Gemini",
        url: "https://gemini.google.com/",
        otros_nombres: &["yemini", "geminis", "google gemini"],
    },
    AsistenteWeb {
        id: "perplexity",
        nombre: "Perplexity",
        url: "https://www.perplexity.ai/",
        otros_nombres: &["perplexiti", "perplejity"],
    },
    AsistenteWeb {
        id: "copilot",
        nombre: "Copilot",
        url: "https://copilot.microsoft.com/",
        otros_nombres: &["copiloto", "microsoft copilot", "co pilot"],
    },
    AsistenteWeb {
        id: "grok",
        nombre: "Grok",
        url: "https://grok.com/",
        otros_nombres: &["grog"],
    },
    AsistenteWeb {
        id: "lechat",
        nombre: "Le Chat",
        url: "https://chat.mistral.ai/",
        otros_nombres: &["mistral", "le chat de mistral"],
    },
];

/// El de `id`.
pub fn por_id(id: &str) -> Option<&'static AsistenteWeb> {
    DE_SERIE.iter().find(|a| a.id == id)
}

/// **El asistente que nombra `dicho`** (solo su nombre: «ChatGPT», «chat
/// gpt», «la web de DeepSeek»).
pub fn nombrado(dicho: &str) -> Option<&'static AsistenteWeb> {
    let q = normalizar(dicho.trim());
    let q = q.trim_matches(|c: char| !c.is_alphanumeric()).trim();
    let q = quitar_delante(
        q,
        &[
            "la web de",
            "la pagina de",
            "el sitio de",
            "la app de",
            "the website of",
            "the site of",
            "el",
            "la",
        ],
    );
    let q = quitar_detras(
        q,
        &[
            "en el navegador",
            "en la web",
            "en internet",
            "in the browser",
            "on the web",
            "web",
            "ai",
        ],
    );
    DE_SERIE
        .iter()
        .find(|a| normalizar(a.nombre) == q || a.id == q || a.otros_nombres.contains(&q))
}

/// **«Abre ChatGPT»**: el asistente si `pedido` es abrir uno (y nada más).
/// «Abre el chat de Física» o «abre el PDF Claude» no: eso es de la app.
pub fn abrir_dicho(pedido: &str) -> Option<&'static AsistenteWeb> {
    let q = normalizar(pedido.trim());
    let q = q
        .trim_end_matches(['.', '!', '?'])
        .trim_start_matches(['¡', '¿'])
        .trim();
    let q = quitar_delante(q, &["por favor", "porfa", "please"]);
    let q = quitar_detras(q, &["por favor", "porfa", "please"]);
    let verbos = [
        "abreme",
        "abre",
        "abrir",
        "abra",
        "entra en",
        "entra a",
        "ve a",
        "vete a",
        "llevame a",
        "ponme",
        "pon",
        "quiero hablar con",
        "habla con",
        "open",
        "go to",
        "launch",
        "take me to",
    ];
    let mut resto = None;
    for v in verbos {
        if let Some(r) = q.strip_prefix(v).and_then(|r| r.strip_prefix(' ')) {
            resto = Some(r.trim());
            break;
        }
    }
    nombrado(resto?)
}

/// **Una dirección escrita** como web (Android `AccesosRapidos.normalizar`):
/// con `https://` si no lo lleva; `None` si no es `http(s)`, lleva espacios
/// o el dominio no tiene punto.
pub fn direccion(texto: &str) -> Option<String> {
    let t = texto.trim();
    if t.is_empty() || t.chars().any(char::is_whitespace) {
        return None;
    }
    let minus = t.to_ascii_lowercase();
    let con_esquema = if minus.starts_with("https://") {
        t.to_string()
    } else if minus.starts_with("http://") {
        // Siempre cifrada.
        format!("https://{}", &t["http://".len()..])
    } else if t.contains("://") || minus.starts_with("javascript:") || minus.starts_with("file:") {
        return None;
    } else {
        format!("https://{t}")
    };
    let tras = con_esquema.split_once("://")?.1;
    let host = tras
        .split(['/', '?', '#'])
        .next()
        .unwrap_or_default()
        .rsplit('@')
        .next()
        .unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    if !host.contains('.') || host.starts_with('.') || host.ends_with('.') {
        return None;
    }
    if !host
        .chars()
        .all(|c| c.is_alphanumeric() || c == '.' || c == '-')
    {
        return None;
    }
    Some(if tras.contains('/') {
        con_esquema
    } else {
        format!("{con_esquema}/")
    })
}

/// **El asistente de una dirección** (`https://chat.qwen.ai/...` → Qwen),
/// por su dominio.
pub fn de_la_direccion(url: &str) -> Option<&'static AsistenteWeb> {
    let host = |u: &str| {
        u.split_once("://").map(|(_, r)| {
            r.split(['/', '?', '#'])
                .next()
                .unwrap_or(r)
                .to_ascii_lowercase()
        })
    };
    let h = host(url)?;
    DE_SERIE
        .iter()
        .find(|a| host(a.url).as_deref() == Some(h.as_str()))
}

fn quitar_delante<'a>(q: &'a str, opciones: &[&str]) -> &'a str {
    for o in opciones {
        if let Some(r) = q.strip_prefix(o).and_then(|r| r.strip_prefix(' ')) {
            return r.trim();
        }
    }
    q
}

fn quitar_detras<'a>(q: &'a str, opciones: &[&str]) -> &'a str {
    for o in opciones {
        if let Some(r) = q.strip_suffix(o).and_then(|r| r.strip_suffix(' ')) {
            return r.trim();
        }
    }
    q
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn abre_chatgpt_y_los_demas_por_su_nombre() {
        for (dicho, id) in [
            ("Abre ChatGPT", "chatgpt"),
            ("abre chat gpt", "chatgpt"),
            ("Ábreme DeepSeek, por favor", "deepseek"),
            ("abre dipsik", "deepseek"),
            ("Abre Qwen", "qwen"),
            ("abre Claude", "claude"),
            ("abre la web de Gemini", "gemini"),
            ("ve a Copilot", "copilot"),
            ("open Perplexity", "perplexity"),
            ("abre Grok en el navegador", "grok"),
            ("abre Le Chat", "lechat"),
            ("quiero hablar con ChatGPT", "chatgpt"),
        ] {
            assert_eq!(abrir_dicho(dicho).map(|a| a.id), Some(id), "{dicho}");
        }
    }

    #[test]
    fn lo_que_no_es_abrir_un_asistente_no_lo_es() {
        // Casos negativos: abrir otras cosas, o hablar de ellos.
        for dicho in [
            "abre el chat de Física",
            "abre el PDF Claude",
            "abre las tareas",
            "¿qué es ChatGPT?",
            "ChatGPT",
            "abre",
            "abre chatgpt y busca vuelos",
        ] {
            assert_eq!(abrir_dicho(dicho), None, "{dicho}");
        }
    }

    #[test]
    fn las_direcciones_son_https_y_los_ids_unicos() {
        for a in DE_SERIE {
            assert!(
                a.url.starts_with("https://") && a.url.ends_with('/'),
                "{}",
                a.url
            );
            assert_eq!(por_id(a.id), Some(a));
        }
        assert_eq!(nombrado("CHATGPT").map(|a| a.id), Some("chatgpt"));
        assert_eq!(nombrado("mistral").map(|a| a.id), Some("lechat"));
    }

    #[test]
    fn una_direccion_escrita_es_una_web() {
        assert_eq!(
            de_la_direccion("https://chat.qwen.ai/c/1").map(|a| a.id),
            Some("qwen")
        );
        assert!(de_la_direccion("https://qwen.ai.malo.com/").is_none());
        assert_eq!(
            direccion("chat.qwen.ai").as_deref(),
            Some("https://chat.qwen.ai/")
        );
        assert_eq!(
            direccion("http://ejemplo.es/a?b=1").as_deref(),
            Some("https://ejemplo.es/a?b=1")
        );
        // Casos negativos: ni otros esquemas, ni espacios, ni sin punto.
        for t in [
            "javascript:alert(1)",
            "file:///C:/x",
            "ftp://a.es",
            "mi web",
            "localhost",
            "https://.es",
            "",
        ] {
            assert_eq!(direccion(t), None, "{t}");
        }
    }
}
