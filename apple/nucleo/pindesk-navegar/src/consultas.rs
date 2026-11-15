//! **Las reglas para sacar una busqueda de lo dicho** (Android `Consultas`
//! y `ExploradorSencillo`, en `Explorador.kt`): «busca una gráfica RTX en
//! PcComponentes» → «gráfica RTX» y «PcComponentes». Y el orden de los
//! resultados de una busqueda sin Jev: las palabras del objetivo en el
//! titulo, el resumen y la direccion, con premio si es la tienda dicha.

use crate::instantanea::dominio_de;
use crate::texto::plano;

/// Un resultado de una busqueda.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Resultado {
    pub titulo: String,
    pub url: String,
    pub resumen: String,
}

const VERBOS: &[&[&str]] = &[
    &["buscame"],
    &["buscales"],
    &["busca"],
    &["buscar"],
    &["encuentrame"],
    &["encuentra"],
    &["mirame"],
    &["mira"],
    &["averigua"],
    &["consulta"],
    &["quiero"],
    &["necesito"],
    &["search", "for"],
    &["search"],
    &["find", "me"],
    &["find"],
    &["look", "for"],
    &["look", "up"],
    &["look"],
];
const RELLENO: &[&[&str]] = &[
    &["en", "internet"],
    &["en", "la", "web"],
    &["por", "internet"],
    &["online"],
    &["on", "the", "web"],
    &["on", "the", "internet"],
    &["por", "favor"],
    &["please"],
];
const PREPOSICIONES: &[&str] = &["en", "de", "on", "at", "from"];
const NO_TIENDA: &[&str] = &[
    "rojo", "azul", "negro", "blanco", "segunda", "oferta", "stock", "espana", "spain", "venta",
];
const ARTICULOS: &[&str] = &[
    "un", "una", "unos", "unas", "el", "la", "los", "las", "a", "an", "the", "algun", "alguna",
];
const TLD: &[&str] = &[
    "com", "es", "net", "org", "io", "dev", "co", "uk", "de", "fr", "it", "pt", "mx", "ar", "cl",
    "eu", "info", "app", "shop", "store",
];

/// La palabra tal cual, sin la puntuacion de los bordes, en plano.
fn llana(p: &str) -> String {
    plano(p.trim_matches(|c: char| !c.is_alphanumeric()))
}

/// Quita del principio de `ws` la primera de `frases` que este.
fn quitar_al_principio(ws: &mut Vec<String>, frases: &[&[&str]]) -> bool {
    for f in frases {
        if ws.len() >= f.len() && f.iter().enumerate().all(|(k, x)| llana(&ws[k]) == *x) {
            ws.drain(..f.len());
            return true;
        }
    }
    false
}

/// **Lo buscado y la tienda o web donde**, si se dice.
pub fn partir(objetivo: &str) -> (String, Option<String>) {
    let t = objetivo.trim().trim_end_matches(['.', '!', '?']);
    let mut ws: Vec<String> = t.split_whitespace().map(str::to_string).collect();
    quitar_al_principio(&mut ws, &[&["por", "favor"]]);
    quitar_al_principio(&mut ws, VERBOS);
    // El relleno, donde este.
    let mut i = 0;
    while i < ws.len() {
        let quitado = RELLENO.iter().find(|f| {
            ws.len() >= i + f.len() && f.iter().enumerate().all(|(k, x)| llana(&ws[i + k]) == *x)
        });
        match quitado {
            Some(f) => {
                ws.drain(i..i + f.len());
            }
            None => i += 1,
        }
    }
    if let Some(u) = ws.last_mut() {
        *u = u.trim_end_matches([',', ';', '.']).to_string();
        if u.is_empty() {
            ws.pop();
        }
    }
    let mut sitio = None;
    // La primera preposicion cuyo resto (corto) llega al final.
    for i in 1..ws.len() {
        if !PREPOSICIONES.contains(&llana(&ws[i]).as_str()) {
            continue;
        }
        let mut j = i + 1;
        let resto_llano: Vec<String> = ws[j..].iter().map(|w| llana(w)).collect();
        if resto_llano.len() >= 2 && resto_llano[0] == "la" && resto_llano[1] == "tienda" {
            j += 2;
        } else if resto_llano.len() >= 3
            && resto_llano[0] == "la"
            && matches!(resto_llano[1].as_str(), "web" | "pagina")
            && resto_llano[2] == "de"
        {
            j += 3;
        }
        let cand = ws[j..].join(" ");
        let cand = cand
            .trim_end_matches(['.', ',', ';', '!', '?'])
            .trim()
            .to_string();
        let n = cand.chars().count();
        if !(2..=41).contains(&n) || !cand.chars().next().is_some_and(char::is_alphanumeric) {
            continue;
        }
        // La primera que llega al final decide (como la expresion de Android).
        let primera = llana(cand.split_whitespace().next().unwrap_or(""));
        let vale = cand.split_whitespace().count() <= 3
            && !primera.starts_with(|c: char| c.is_ascii_digit())
            && !NO_TIENDA.iter().any(|x| primera.starts_with(x));
        if vale {
            sitio = Some(cand);
            ws.truncate(i);
        }
        break;
    }
    if ws
        .first()
        .is_some_and(|w| ARTICULOS.contains(&llana(w).as_str()))
    {
        ws.remove(0);
    }
    let que = ws.join(" ").trim().to_string();
    let que = if que.is_empty() {
        objetivo.trim().to_string()
    } else {
        que
    };
    (que, sitio)
}

/// **La busqueda** para un objetivo: lo buscado y, si se dijo, la tienda.
pub fn de(objetivo: &str) -> String {
    let (que, sitio) = partir(objetivo);
    let s = match sitio {
        Some(x) => format!("{que} {x}"),
        None => que,
    };
    s.chars().take(120).collect()
}

/// **Una direccion que venga en lo dicho** («abre pccomponentes.com y
/// busca…»), o `None`.
pub fn url_en(objetivo: &str) -> Option<String> {
    for w in objetivo.split_whitespace() {
        let w = w
            .trim_end_matches(['.', ',', ')', '»'])
            .trim_start_matches(['(', '«']);
        let bajo = w.to_lowercase();
        if bajo.starts_with("https://") || bajo.starts_with("http://") {
            return Some(w.to_string());
        }
        let dominio = bajo.split('/').next().unwrap_or("");
        let partes: Vec<&str> = dominio.split('.').collect();
        if partes.len() >= 2
            && partes
                .iter()
                .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
            && partes[0]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_alphanumeric())
            && TLD.contains(partes.last().unwrap_or(&""))
        {
            return Some(w.to_string());
        }
    }
    None
}

const VACIAS: &[&str] = &[
    "el", "la", "los", "las", "un", "una", "unos", "unas", "de", "del", "en", "y", "o", "con",
    "para", "por", "que", "al", "lo", "mi", "me", "the", "a", "an", "of", "in", "on", "for", "and",
    "or", "to", "with", "at", "from", "busca", "buscar", "search", "find", "tienda", "store",
    "web",
];

/// Las palabras con sentido de un texto, en minusculas y sin tildes.
pub fn palabras(t: &str) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for p in plano(t).split(|c: char| !c.is_alphanumeric()) {
        if p.chars().count() >= 2 && !VACIAS.contains(&p) && !v.iter().any(|x| x == p) {
            v.push(p.to_string());
        }
    }
    v
}

/// **El orden de las reglas** (sin Jev): los indices de `resultados`, de
/// mejor a peor, con la confianza de que lleven al objetivo (0..1).
pub fn ordenar(objetivo: &str, resultados: &[Resultado]) -> Vec<(usize, f64)> {
    let (que, sitio) = partir(objetivo);
    let buscadas = palabras(&que);
    let tienda = sitio
        .map(|s| palabras(&s).concat())
        .filter(|t| t.chars().count() >= 3);
    let mut v: Vec<(usize, f64)> = resultados
        .iter()
        .enumerate()
        .map(|(i, r)| {
            let dominio = dominio_de(&r.url).replace(['-', '.'], "");
            let ps = palabras(&format!("{} {} {}", r.titulo, r.resumen, r.url));
            let coinciden = if buscadas.is_empty() {
                0.0
            } else {
                buscadas.iter().filter(|b| ps.contains(b)).count() as f64 / buscadas.len() as f64
            };
            let de_la_tienda = tienda
                .as_ref()
                .is_some_and(|t| dominio.contains(t.as_str()));
            let c = 0.55 * coinciden
                + if de_la_tienda { 0.4 } else { 0.0 }
                + if tienda.is_none() { 0.1 } else { 0.0 }
                - 0.02 * i as f64;
            (i, c.clamp(0.0, 1.0))
        })
        .collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn saca_la_busqueda_y_la_tienda_de_lo_dicho() {
        assert_eq!(
            partir("busca una GPU en PcComponentes"),
            ("GPU".into(), Some("PcComponentes".into()))
        );
        assert_eq!(
            de("Búscame una GPU en PcComponentes, por favor"),
            "GPU PcComponentes"
        );
        assert_eq!(
            partir("search for an RTX 4070 on Amazon"),
            ("RTX 4070".into(), Some("Amazon".into()))
        );
        // Caso negativo: «de 16 GB» no es una tienda.
        assert_eq!(
            partir("busca una tarjeta gráfica de 16 GB"),
            ("tarjeta gráfica de 16 GB".into(), None)
        );
        assert_eq!(
            url_en("abre pccomponentes.com y busca una RTX").as_deref(),
            Some("pccomponentes.com")
        );
        assert_eq!(url_en("busca una RTX barata"), None);
    }

    #[test]
    fn las_reglas_ponen_primero_la_tienda_dicha() {
        let r = vec![
            Resultado {
                titulo: "Foro: ¿qué GPU compro?".into(),
                url: "https://www.forocoches.com/gpu".into(),
                resumen: "opiniones".into(),
            },
            Resultado {
                titulo: "Tarjetas gráficas GPU | PcComponentes".into(),
                url: "https://www.pccomponentes.com/tarjetas-graficas".into(),
                resumen: "las mejores GPU".into(),
            },
        ];
        let orden = ordenar("busca una GPU en PcComponentes", &r);
        assert_eq!(orden[0].0, 1);
        assert!(orden[0].1 >= crate::navegante::ABRIR_SOLO, "{orden:?}");
    }
}
