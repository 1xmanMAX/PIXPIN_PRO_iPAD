//! **Paginas que se mueven y se amplian solas** (10-nov-2026,
//! `GestosDeLaPagina.kt` de Android v0.203). El usuario: «lo que la app
//! comparte como HTML lo abro en el visor y hace zoom como si toda la pagina
//! fuera una imagen: los controles de la pagina crecen con todo; pero es un
//! lienzo, y solo deberia ampliarse el lienzo».
//!
//! Un plano exportado (la «Pagina web» del visor de planos,
//! `pindesk_cad::web`) o un lienzo exportado solo con sus dibujos
//! (`pindesk_motor2d::exportar_html`) llevan su propio pellizco, su arrastre
//! y sus botones fijos. Si el WebView2 amplia la pagina por su cuenta
//! (Ctrl+rueda, el pellizco del panel tactil), crece todo a la vez, botones
//! incluidos. Aqui se reconocen esas paginas para que el visor **no amplie
//! nada** y le deje la rueda y los dedos a la pagina.
//!
//! Se reconocen por:
//! - **Nuestra marca** ([`META`]), que llevan las exportaciones interactivas.
//! - **Su forma**, para las exportadas antes de la marca: la pagina del plano
//!   (su generador y su `#lienzo` con el `canvas#plano`) y el lienzo
//!   exportado que solo lleva dibujos (o espacios, los de Android).
//! - **Lo que dice cualquier pagina web** de si misma: `user-scalable=no` o
//!   `maximum-scale` de 1 o menos en su `viewport`, o un `touch-action` que
//!   quite el pellizco en `html`, `body` o `:root`.

use std::io::Read;
use std::path::Path;

/// El nombre de la marca.
pub const NOMBRE: &str = "pindesk-gestos";
/// Su valor.
pub const VALOR: &str = "propios";
/// La marca, tal cual va en la cabeza de una pagina exportada (la misma que
/// escribe el lienzo exportado).
pub const META: &str = pindesk_motor2d::exportar_html::META_GESTOS_PROPIOS;

/// Lo que se lee del principio del archivo: la cabeza y el arranque del
/// cuerpo caben de sobra.
pub const LO_QUE_SE_LEE: usize = 512 * 1024;

/// Si la pagina de `ruta` lleva sus propios gestos (lee solo el principio).
pub fn propios_de(ruta: &Path) -> bool {
    cabeza(ruta).is_some_and(|h| propios(&h))
}

/// El principio del archivo, como texto.
pub fn cabeza(ruta: &Path) -> Option<String> {
    let f = std::fs::File::open(ruta).ok()?;
    let mut b = Vec::with_capacity(64 * 1024);
    f.take(LO_QUE_SE_LEE as u64).read_to_end(&mut b).ok()?;
    Some(String::from_utf8_lossy(&b).into_owned())
}

/// Lo mismo, sobre el principio del HTML ya leido.
pub fn propios(html: &str) -> bool {
    marcada(html) || es_de_antes(html) || la_pagina_lo_dice(html)
}

/// Lleva nuestra marca.
pub fn marcada(html: &str) -> bool {
    etiquetas(html, "meta").any(|a| {
        valor(&a, "name").is_some_and(|n| n.trim().eq_ignore_ascii_case(NOMBRE))
            && valor(&a, "content").is_some_and(|c| c.trim().eq_ignore_ascii_case(VALOR))
    })
}

/// Una exportacion nuestra de antes de la marca. El plano: su generador y
/// el lienzo con el `canvas#plano`. El lienzo exportado: el generador
/// «PinDesk» y hojas que son todas de dibujo o espacio (con una nota o una
/// tabla, el zoom del visor sigue haciendo falta para leerlas).
pub fn es_de_antes(html: &str) -> bool {
    if html.contains("content=\"PinDesk · plano\"")
        && html.contains("<div id=\"lienzo\"><canvas id=\"plano\">")
    {
        return true;
    }
    if !html.contains("<meta name=\"generator\" content=\"PinDesk\"") {
        return false;
    }
    let mut tipos = Vec::new();
    let marca = "<div class=\"hoja\" id=\"hoja-";
    let mut resto = html;
    while let Some(i) = resto.find(marca) {
        resto = &resto[i + marca.len()..];
        let cifras = resto.bytes().take_while(u8::is_ascii_digit).count();
        if cifras == 0 {
            continue;
        }
        let Some(tras) = resto[cifras..].strip_prefix("\" data-tipo=\"") else {
            continue;
        };
        let largo = tras
            .bytes()
            .take_while(|b| b.is_ascii_alphanumeric() || *b == b'_')
            .count();
        if tras[largo..].starts_with('"') && largo > 0 {
            tipos.push(&tras[..largo]);
        }
    }
    !tipos.is_empty() && tipos.iter().all(|t| *t == "dibujo" || *t == "espacio")
}

/// Una pagina cualquiera que pide no ampliarse o que se queda el pellizco
/// en la raiz.
pub fn la_pagina_lo_dice(html: &str) -> bool {
    let viewport = etiquetas(html, "meta").any(|a| {
        valor(&a, "name").is_some_and(|n| n.trim().eq_ignore_ascii_case("viewport"))
            && valor(&a, "content").is_some_and(|c| viewport_sin_zoom(&c))
    });
    if viewport {
        return true;
    }
    let en_la_etiqueta = ["html", "body"].iter().any(|t| {
        etiquetas(html, t)
            .any(|a| valor(&a, "style").is_some_and(|s| touch_action_sin_pellizco(&s)))
    });
    en_la_etiqueta || reglas_de_la_raiz(html).any(touch_action_sin_pellizco)
}

/// `user-scalable=no|0` o `maximum-scale` de 1 o menos.
pub fn viewport_sin_zoom(contenido: &str) -> bool {
    let mut escalable = None;
    let mut maximo = None;
    for p in contenido.split([',', ';']) {
        let Some((k, v)) = p.split_once('=') else {
            continue;
        };
        let (k, v) = (k.trim().to_ascii_lowercase(), v.trim().to_ascii_lowercase());
        match k.as_str() {
            "user-scalable" => escalable = Some(v),
            "maximum-scale" => maximo = v.parse::<f64>().ok(),
            _ => {}
        }
    }
    if matches!(escalable.as_deref(), Some("no" | "0")) {
        return true;
    }
    maximo.is_some_and(|m| m > 0.0 && m <= 1.0)
}

/// Un valor de `touch-action` con el que el navegador no pellizca: `none`,
/// o solo `pan-…` sin `pinch-zoom`.
pub fn sin_pellizco(valor: &str) -> bool {
    let v = valor.trim().to_ascii_lowercase();
    let v = v.strip_suffix("!important").unwrap_or(&v).trim();
    if v == "none" {
        return true;
    }
    let mut palabras = v.split_whitespace().peekable();
    palabras.peek().is_some() && palabras.all(|p| p.starts_with("pan-"))
}

/// Si unas declaraciones de CSS llevan un `touch-action` sin pellizco.
fn touch_action_sin_pellizco(css: &str) -> bool {
    let bajo = css.to_ascii_lowercase();
    let mut resto = bajo.as_str();
    while let Some(i) = resto.find("touch-action") {
        resto = &resto[i + "touch-action".len()..];
        let Some(tras) = resto.trim_start().strip_prefix(':') else {
            continue;
        };
        let fin = tras.find([';', '}', '"', '\'']).unwrap_or(tras.len());
        if sin_pellizco(&tras[..fin]) {
            return true;
        }
    }
    false
}

/// Los cuerpos de las reglas de CSS cuyo selector es `html`, `body` o
/// `:root` (solo o en una lista, o al final de uno compuesto).
fn reglas_de_la_raiz(html: &str) -> impl Iterator<Item = &str> {
    let mut desde = 0;
    std::iter::from_fn(move || {
        while let Some(i) = html[desde..].find('{').map(|i| i + desde) {
            let inicio = html[..i]
                .rfind(['}', '{', '>', '<', ';'])
                .map_or(0, |k| k + 1);
            let fin = html[i + 1..].find('}').map_or(html.len(), |k| k + i + 1);
            desde = i + 1;
            let selector = &html[inicio..i];
            let de_la_raiz = selector.split(',').any(|s| {
                s.split(|c: char| c.is_whitespace() || c == '>')
                    .rfind(|t| !t.is_empty())
                    .is_some_and(|t| {
                        let t = t.to_ascii_lowercase();
                        t == "html" || t == "body" || t == ":root"
                    })
            });
            if de_la_raiz {
                return Some(&html[i + 1..fin]);
            }
        }
        None
    })
}

/// Los atributos de cada etiqueta `<nombre …>` de `html` (sin mirar
/// mayusculas).
fn etiquetas<'a>(
    html: &'a str,
    nombre: &'a str,
) -> impl Iterator<Item = Vec<(String, String)>> + 'a {
    let bajo = html.to_ascii_lowercase();
    let abre = format!("<{nombre}");
    let mut sitios = Vec::new();
    let mut desde = 0;
    while let Some(i) = bajo[desde..].find(&abre).map(|i| i + desde) {
        let tras = i + abre.len();
        desde = tras;
        // `<meta` y no `<metadata`.
        if bajo[tras..]
            .chars()
            .next()
            .is_some_and(|c| !(c.is_whitespace() || c == '>' || c == '/'))
        {
            continue;
        }
        let fin = bajo[tras..].find('>').map_or(bajo.len(), |k| k + tras);
        sitios.push((tras, fin));
    }
    sitios.into_iter().map(move |(a, b)| atributos(&html[a..b]))
}

/// Los atributos de lo de dentro de una etiqueta: `a="x"`, `a='x'` o `a=x`
/// (los nombres, en minusculas).
fn atributos(s: &str) -> Vec<(String, String)> {
    let b = s.as_bytes();
    let mut v = Vec::new();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && (b[i].is_ascii_whitespace() || b[i] == b'/') {
            i += 1;
        }
        let ini = i;
        while i < b.len() && !b[i].is_ascii_whitespace() && b[i] != b'=' && b[i] != b'/' {
            i += 1;
        }
        if i == ini {
            i += 1;
            continue;
        }
        let nombre = s[ini..i].to_ascii_lowercase();
        while i < b.len() && b[i].is_ascii_whitespace() {
            i += 1;
        }
        if i < b.len() && b[i] == b'=' {
            i += 1;
            while i < b.len() && b[i].is_ascii_whitespace() {
                i += 1;
            }
            let (a, f) = if i < b.len() && (b[i] == b'"' || b[i] == b'\'') {
                let q = b[i];
                let a = i + 1;
                let f = b[a..]
                    .iter()
                    .position(|c| *c == q)
                    .map_or(b.len(), |k| k + a);
                i = (f + 1).min(b.len());
                (a, f)
            } else {
                let a = i;
                while i < b.len() && !b[i].is_ascii_whitespace() {
                    i += 1;
                }
                // `name=x/>`: la barra cierra la etiqueta, no es del valor.
                let f = if i > a && b[i - 1] == b'/' { i - 1 } else { i };
                (a, f)
            };
            v.push((nombre, s[a..f].to_string()));
        } else {
            v.push((nombre, String::new()));
        }
    }
    v
}

fn valor(a: &[(String, String)], nombre: &str) -> Option<String> {
    a.iter().find(|(n, _)| n == nombre).map(|(_, v)| v.clone())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_marca_se_reconoce_con_cualquier_forma_de_escribirla() {
        assert!(propios(&format!("<html><head>{META}</head></html>")));
        assert!(marcada("<META NAME='pindesk-gestos' CONTENT='Propios'>"));
        assert!(marcada("<meta content=propios name=pindesk-gestos/>"));
        assert!(!marcada("<meta name=\"pindesk-gestos\" content=\"no\">"));
        assert!(!marcada(
            "<metadata name=\"pindesk-gestos\" content=\"propios\">"
        ));
        assert!(!propios(
            "<html><head><title>Hola</title></head><body>x</body></html>"
        ));
    }

    #[test]
    fn las_exportaciones_de_antes_se_reconocen_por_su_forma() {
        let plano = "<meta name=\"generator\" content=\"PinDesk · plano\">\n<div id=\"lienzo\"><canvas id=\"plano\"></canvas>";
        assert!(es_de_antes(plano));
        let lienzo = |tipos: &[&str]| {
            let mut s = String::from("<meta name=\"generator\" content=\"PinDesk\"/>\n");
            for (i, t) in tipos.iter().enumerate() {
                s.push_str(&format!(
                    "<div class=\"hoja\" id=\"hoja-{}\" data-tipo=\"{t}\" data-fondo=\"#fff\">",
                    i + 1
                ));
            }
            s
        };
        assert!(es_de_antes(&lienzo(&["dibujo", "dibujo"])));
        assert!(es_de_antes(&lienzo(&["dibujo", "espacio"])));
        // Con una nota o una tabla, el zoom del visor sigue haciendo falta.
        assert!(!es_de_antes(&lienzo(&["dibujo", "nota"])));
        assert!(!es_de_antes(&lienzo(&["tabla"])));
        assert!(!es_de_antes(&lienzo(&[])));
        // Sin el generador, no es nuestra.
        assert!(!es_de_antes(
            "<div class=\"hoja\" id=\"hoja-1\" data-tipo=\"dibujo\">"
        ));
    }

    #[test]
    fn una_pagina_cualquiera_lo_dice_con_su_viewport_o_su_touch_action() {
        assert!(viewport_sin_zoom("width=device-width, user-scalable=no"));
        assert!(viewport_sin_zoom("width=device-width;user-scalable=0"));
        assert!(viewport_sin_zoom("initial-scale=1, maximum-scale=1"));
        assert!(!viewport_sin_zoom("initial-scale=1, maximum-scale=5"));
        assert!(!viewport_sin_zoom("width=device-width, initial-scale=1"));
        assert!(propios(
            "<meta name=\"viewport\" content=\"width=device-width,initial-scale=1,maximum-scale=1,user-scalable=no\">"
        ));
        assert!(sin_pellizco("none"));
        assert!(sin_pellizco(" pan-x pan-y !important"));
        assert!(!sin_pellizco("pan-x pinch-zoom"));
        assert!(!sin_pellizco("manipulation"));
        assert!(!sin_pellizco("auto"));
        assert!(propios(
            "<style>html,body{margin:0;touch-action:none}</style>"
        ));
        assert!(propios(
            "<style>\n:root { touch-action: pan-x pan-y; }</style>"
        ));
        assert!(propios("<style>div, body{touch-action:none}</style>"));
        assert!(propios("<body style=\"touch-action: none\">"));
        // En otro elemento (el lienzo de la pagina), no: la pagina se amplia.
        assert!(!propios(
            "<style>#lienzo{touch-action:none} body{margin:0}</style>"
        ));
        assert!(!propios("<style>body .x{touch-action:none}</style>"));
        assert!(!propios("<style>html{touch-action:manipulation}</style>"));
    }

    #[test]
    fn el_lienzo_exportado_lleva_la_misma_marca() {
        assert_eq!(META, "<meta name=\"pindesk-gestos\" content=\"propios\">");
        assert!(marcada(META));
    }

    #[test]
    fn se_lee_solo_el_principio_del_archivo() {
        let d = std::env::temp_dir().join(format!("pindesk-gestos-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("plano.html");
        std::fs::write(&f, format!("<!DOCTYPE html><head>{META}</head>")).unwrap();
        assert!(propios_de(&f));
        let g = d.join("tarde.html");
        let mut s = "<p>x</p>".repeat(LO_QUE_SE_LEE / 8 + 10);
        s.push_str(META);
        std::fs::write(&g, s).unwrap();
        assert!(!propios_de(&g));
        assert!(!propios_de(&d.join("no-esta.html")));
        let _ = std::fs::remove_dir_all(&d);
    }
}
