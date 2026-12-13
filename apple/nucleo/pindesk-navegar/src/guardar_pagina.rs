//! **La página del navegador en un solo HTML** (Android `GuardarLaPagina`,
//! afbfee67; el dueño: «guardar en el chat en PDF o en HTML»). El PDF ya lo
//! hacía el navegador (`PrintToPdf`); esto es el HTML.
//!
//! [`GUION`] copia la página tal como se ve, **sin guiones ni marcos** (ni
//! atributos `on…`, ni `javascript:`, ni contraseñas escritas), con los
//! estilos que la página deja leer ya dentro; [`incrustar`] mete dentro los
//! estilos de otros dominios y las imágenes (como `data:`), con topes
//! ([`MAX_IMAGENES`], [`MAX_BYTES_IMAGEN`], [`MAX_BYTES`]): lo que pase del
//! tope, o sea de anuncios, queda como enlace a la red. Un solo `.html` que
//! se abre sin red en el visor de HTML de PinDesk.

use base64::Engine as _;
use serde_json::Value;

pub const MAX_IMAGENES: usize = 80;
pub const MAX_BYTES_IMAGEN: usize = 3 * 1024 * 1024;
pub const MAX_BYTES: usize = 20 * 1024 * 1024;
/// Lo más que se acepta del guion (la página copiada, sin lo de fuera).
pub const MAX_HTML: usize = 30 * 1024 * 1024;

/// Lo que devuelve [`GUION`]: el HTML, los estilos que la página no dejó
/// leer (sus direcciones) y las imágenes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copia {
    pub html: String,
    pub estilos: Vec<String>,
    pub imagenes: Vec<String>,
}

/// Lo bajado: los bytes y su `Content-Type`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bajado {
    pub bytes: Vec<u8>,
    pub tipo: String,
}

/// **Lo que devolvió el guion**, en JSON (el objeto, o `null`).
pub fn leer_copia(crudo: &str) -> Option<Copia> {
    if crudo.len() > MAX_HTML * 2 {
        return None;
    }
    let v: Value = serde_json::from_str(crudo).ok()?;
    let html = v.get("html")?.as_str()?.to_string();
    if html.len() > MAX_HTML {
        return None;
    }
    let lista = |k: &str| -> Vec<String> {
        v.get(k)
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    Some(Copia {
        html,
        estilos: lista("estilos"),
        imagenes: lista("imagenes"),
    })
}

/// **Un nombre de archivo** a partir del título (o del dominio), sin
/// caracteres raros.
pub fn nombre(titulo: &str, direccion: &str, extension: &str) -> String {
    let base = if titulo.trim().is_empty() {
        crate::instantanea::dominio_de(direccion)
    } else {
        titulo.to_string()
    };
    let limpio: String = base
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') || c.is_control() {
                ' '
            } else {
                c
            }
        })
        .collect();
    let limpio: String = limpio.split_whitespace().collect::<Vec<_>>().join(" ");
    let limpio: String = limpio.chars().take(80).collect();
    let limpio = limpio.trim_end_matches(['.', ' ']);
    let limpio = if limpio.is_empty() { "pagina" } else { limpio };
    format!("{limpio}.{extension}")
}

/// **Mete dentro lo de fuera**: cada estilo de [`Copia::estilos`] (con sus
/// `url(…)` ya absolutos) en lugar de su `<link data-pd-estilo="n">`, y cada
/// imagen de [`Copia::imagenes`] como `data:` en lugar de `pd-img:n`. Lo que
/// no se baja, es de anuncios (`bloqueado`) o pasa los topes queda con su
/// dirección.
pub fn incrustar(
    c: &Copia,
    bajar: &mut dyn FnMut(&str, usize) -> Option<Bajado>,
    bloqueado: &dyn Fn(&str) -> bool,
) -> String {
    let mut html = c.html.clone();
    let mut total = 0usize;
    for (i, url) in c.estilos.iter().enumerate() {
        let marca = format!("<link data-pd-estilo=\"{i}\">");
        let b = if es_de_la_red(url) && !bloqueado(url) {
            bajar(url, MAX_BYTES_IMAGEN)
        } else {
            None
        };
        let nuevo = match b {
            Some(b) if total + b.bytes.len() <= MAX_BYTES => {
                total += b.bytes.len();
                let css = absolutizar_css(&String::from_utf8_lossy(&b.bytes), url);
                format!("<style>{}</style>", cerrar_estilo(&css))
            }
            _ => format!("<link rel=\"stylesheet\" href=\"{}\">", escapar(url)),
        };
        html = html.replacen(&marca, &nuevo, 1);
    }
    for (i, url) in c.imagenes.iter().enumerate() {
        let b = if i < MAX_IMAGENES && es_de_la_red(url) && !bloqueado(url) {
            bajar(url, MAX_BYTES_IMAGEN)
        } else {
            None
        };
        let nuevo = match b {
            Some(b) if total + b.bytes.len() <= MAX_BYTES => {
                let tipo = b
                    .tipo
                    .split(';')
                    .next()
                    .unwrap_or("")
                    .trim()
                    .to_ascii_lowercase();
                if tipo.starts_with("image/") && !tipo.contains(['"', '<', '>']) {
                    total += b.bytes.len();
                    format!(
                        "data:{tipo};base64,{}",
                        base64::engine::general_purpose::STANDARD.encode(&b.bytes)
                    )
                } else {
                    escapar(url)
                }
            }
            _ if url.starts_with("data:image/") => escapar(url),
            _ if es_de_la_red(url) => escapar(url),
            _ => String::new(),
        };
        html = html.replacen(&format!("\"pd-img:{i}\""), &format!("\"{nuevo}\""), 1);
    }
    html
}

/// Solo se baja lo de `http(s)`.
fn es_de_la_red(url: &str) -> bool {
    let u = url.trim_start().to_ascii_lowercase();
    u.starts_with("https://") || u.starts_with("http://")
}

/// Una hoja de estilos no puede cerrar su `<style>`.
fn cerrar_estilo(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut resto = css;
    while let Some(p) = buscar_sin_mayusculas(resto, "</style") {
        out.push_str(&resto[..p]);
        out.push_str("<\\/style");
        resto = &resto[p + "</style".len()..];
    }
    out.push_str(resto);
    out
}

fn buscar_sin_mayusculas(texto: &str, aguja: &str) -> Option<usize> {
    texto
        .as_bytes()
        .windows(aguja.len())
        .position(|w| w.eq_ignore_ascii_case(aguja.as_bytes()))
}

fn escapar(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
}

/// **Los `url(…)` relativos** de una hoja de estilos bajada de `base`,
/// absolutos.
pub fn absolutizar_css(css: &str, base: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut resto = css;
    while let Some(p) = buscar_sin_mayusculas(resto, "url(") {
        out.push_str(&resto[..p + 4]);
        resto = &resto[p + 4..];
        let Some(fin) = resto.find(')') else { break };
        let dentro = resto[..fin].trim();
        let comilla = dentro.starts_with(['"', '\'']);
        let u = dentro.trim_matches(['"', '\'']).trim();
        if u.starts_with("data:") || u.starts_with('#') || u.is_empty() {
            out.push_str(&resto[..fin]);
        } else {
            let a = resolver(base, u);
            if comilla || a.contains(['"', ' ', '\'']) {
                out.push('"');
                out.push_str(&a.replace('"', "%22"));
                out.push('"');
            } else {
                out.push_str(&a);
            }
        }
        resto = &resto[fin..];
    }
    out.push_str(resto);
    out
}

/// **Una dirección relativa, absoluta** frente a `base` (lo justo para hojas
/// de estilos: con esquema, `//`, `/`, `?` y rutas con `./` y `../`).
pub fn resolver(base: &str, rel: &str) -> String {
    let tiene_esquema = rel.split_once(':').is_some_and(|(e, _)| {
        !e.is_empty()
            && e.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && e.starts_with(|c: char| c.is_ascii_alphabetic())
    });
    if tiene_esquema {
        return rel.to_string();
    }
    let Some((esquema, tras)) = base.split_once("://") else {
        return rel.to_string();
    };
    if let Some(r) = rel.strip_prefix("//") {
        return format!("{esquema}://{r}");
    }
    let fin_host = tras.find(['/', '?', '#']).unwrap_or(tras.len());
    let origen = format!("{esquema}://{}", &tras[..fin_host]);
    let ruta = tras[fin_host..].split(['?', '#']).next().unwrap_or("");
    if rel.starts_with('?') {
        return format!("{origen}{ruta}{rel}");
    }
    let (ruta_rel, cola) = match rel.find(['?', '#']) {
        Some(p) => (&rel[..p], &rel[p..]),
        None => (rel, ""),
    };
    let junta = if ruta_rel.starts_with('/') {
        ruta_rel.to_string()
    } else {
        let carpeta = match ruta.rfind('/') {
            Some(p) => &ruta[..=p],
            None => "/",
        };
        format!("{carpeta}{ruta_rel}")
    };
    let mut trozos: Vec<&str> = Vec::new();
    let partes: Vec<&str> = junta.split('/').collect();
    for (i, t) in partes.iter().enumerate() {
        let ultimo = i + 1 == partes.len();
        match *t {
            "." => {
                if ultimo {
                    trozos.push("");
                }
            }
            ".." => {
                if trozos.len() > 1 {
                    trozos.pop();
                }
                if ultimo {
                    trozos.push("");
                }
            }
            x => trozos.push(x),
        }
    }
    let mut r = trozos.join("/");
    if !r.starts_with('/') {
        r.insert(0, '/');
    }
    format!("{origen}{r}{cola}")
}

/// **La copia de la página, en el navegador** (el de Android, tal cual): el
/// documento clonado sin `<script>`, `<noscript>`, `<iframe>`, `<object>`,
/// `<embed>` ni atributos `on…`; las direcciones absolutas; los estilos
/// legibles dentro, los otros marcados para bajarlos; las imágenes (la que
/// se ve de su `srcset`) marcadas para bajarlas; y los campos con lo escrito
/// (nunca una contraseña). Devuelve `{html, estilos, imagenes}`.
pub const GUION: &str = r#"
(function(){
  var abs = function (u) { try { return new URL(u, document.baseURI).href; } catch (e) { return u; } };
  var estilos = [], imagenes = [];
  var dentro = [];
  var hojas = document.styleSheets;
  for (var i = 0; i < hojas.length; i++) {
    var h = hojas[i];
    try { var r = h.cssRules, t = ''; for (var j = 0; j < r.length; j++) t += r[j].cssText + '\n'; dentro.push({ nodo: h.ownerNode, css: t, base: h.href || document.baseURI }); }
    catch (e) { if (h.href) dentro.push({ nodo: h.ownerNode, lejos: h.href }); }
  }
  var vivas = document.querySelectorAll('img');
  var copia = document.documentElement.cloneNode(true);
  var marcas = copia.querySelectorAll('style, link[rel~="stylesheet"]');
  var originales = document.documentElement.querySelectorAll('style, link[rel~="stylesheet"]');
  for (var k = 0; k < originales.length; k++) {
    var d = null; for (var q = 0; q < dentro.length; q++) if (dentro[q].nodo === originales[k]) d = dentro[q];
    var m = marcas[k]; if (!m) continue;
    if (d && d.css !== undefined) { var st = document.createElement('style'); st.textContent = d.css.replace(/url\(\s*(['"]?)([^'")]+)\1\s*\)/g, function (a, c, u) { return /^(data:|#)/.test(u) ? a : 'url("' + (function(){ try { return new URL(u, d.base).href; } catch (e) { return u; } })() + '")'; }); m.replaceWith(st); }
    else if (d && d.lejos) { var l = document.createElement('link'); l.setAttribute('data-pd-estilo', String(estilos.length)); estilos.push(d.lejos); m.replaceWith(l); }
    else m.remove();
  }
  var imgs = copia.querySelectorAll('img');
  for (var n = 0; n < imgs.length; n++) {
    var viva = vivas[n], src = (viva && (viva.currentSrc || viva.src)) || imgs[n].getAttribute('src');
    imgs[n].removeAttribute('srcset'); imgs[n].removeAttribute('sizes'); imgs[n].removeAttribute('loading');
    if (src) { imgs[n].setAttribute('src', 'pd-img:' + imagenes.length); imagenes.push(abs(src)); }
  }
  copia.querySelectorAll('source[srcset], picture source').forEach(function (s) { s.remove(); });
  copia.querySelectorAll('script, noscript, iframe, object, embed, frame, frameset, template').forEach(function (s) { s.remove(); });
  var todos = copia.querySelectorAll('*');
  for (var a = 0; a < todos.length; a++) {
    var e = todos[a];
    for (var b = e.attributes.length - 1; b >= 0; b--) { var at = e.attributes[b].name; if (/^on/i.test(at)) e.removeAttribute(at); }
    if (e.hasAttribute('href')) { var hr = e.getAttribute('href'); if (/^\s*javascript:/i.test(hr)) e.removeAttribute('href'); else if (e.tagName !== 'LINK' || !e.hasAttribute('data-pd-estilo')) e.setAttribute('href', abs(hr)); }
  }
  var campos = document.querySelectorAll('input, textarea'), copias = copia.querySelectorAll('input, textarea');
  for (var c2 = 0; c2 < campos.length && c2 < copias.length; c2++) { if (campos[c2].type === 'password') { copias[c2].removeAttribute('value'); continue; } if (campos[c2].tagName === 'TEXTAREA') copias[c2].textContent = campos[c2].value; else copias[c2].setAttribute('value', campos[c2].value); }
  copia.querySelectorAll('base').forEach(function (s) { s.remove(); });
  var cabeza = copia.querySelector('head');
  if (cabeza && !cabeza.querySelector('meta[charset]')) { var mc = document.createElement('meta'); mc.setAttribute('charset', 'utf-8'); cabeza.insertBefore(mc, cabeza.firstChild); }
  var html = '<!DOCTYPE html>\n<!-- ' + location.href.replace(/--/g, '%2D%2D') + ' -->\n' + copia.outerHTML;
  return { html: html, estilos: estilos, imagenes: imagenes };
})();
"#;

#[cfg(test)]
mod tests {
    use super::*;

    fn copia() -> Copia {
        Copia {
            html: concat!(
                "<html><head><link data-pd-estilo=\"0\"><link data-pd-estilo=\"1\"></head>",
                "<body><img src=\"pd-img:0\"><img src=\"pd-img:1\"><img src=\"pd-img:2\">",
                "<img src=\"pd-img:3\"></body></html>"
            )
            .into(),
            estilos: vec![
                "https://cdn.es/css/a.css".into(),
                "https://anuncios.es/b.css".into(),
            ],
            imagenes: vec![
                "https://a.es/foto.png".into(),
                "https://anuncios.es/banner.gif".into(),
                "https://a.es/grande.jpg".into(),
                "javascript:alert(1)".into(),
            ],
        }
    }

    #[test]
    fn lo_de_fuera_queda_dentro_salvo_anuncios_y_lo_grande() {
        let mut pedidas = Vec::new();
        let mut bajar = |u: &str, _tope: usize| {
            pedidas.push(u.to_string());
            match u {
                "https://cdn.es/css/a.css" => Some(Bajado {
                    bytes: b"body{background:url(../img/f.png)}</STYLE><script>".to_vec(),
                    tipo: "text/css".into(),
                }),
                "https://a.es/foto.png" => Some(Bajado {
                    bytes: vec![1, 2, 3],
                    tipo: "image/png; q=1".into(),
                }),
                _ => None,
            }
        };
        let html = incrustar(&copia(), &mut bajar, &|u| u.contains("anuncios.es"));
        assert!(html.contains(
            "<style>body{background:url(https://cdn.es/img/f.png)}<\\/style><script></style>"
        ));
        assert!(html.contains("<link rel=\"stylesheet\" href=\"https://anuncios.es/b.css\">"));
        assert!(html.contains("src=\"data:image/png;base64,AQID\""));
        assert!(html.contains("src=\"https://anuncios.es/banner.gif\""));
        assert!(html.contains("src=\"https://a.es/grande.jpg\""));
        assert!(html.contains("src=\"\""));
        assert!(!html.contains("javascript:"));
        assert!(!pedidas.iter().any(|u| u.contains("anuncios")));
    }

    #[test]
    fn lo_que_da_el_guion() {
        let c = leer_copia(r#"{"html":"<p>hola</p>","estilos":["https://a/b.css"],"imagenes":[]}"#)
            .unwrap();
        assert_eq!(c.html, "<p>hola</p>");
        assert_eq!(c.estilos, vec!["https://a/b.css".to_string()]);
        assert!(leer_copia("null").is_none());
        assert!(leer_copia("{}").is_none());
        assert!(leer_copia("no es json").is_none());
    }

    #[test]
    fn direcciones_relativas_absolutas() {
        let b = "https://a.es/css/tema/x.css?v=1";
        assert_eq!(resolver(b, "f.png"), "https://a.es/css/tema/f.png");
        assert_eq!(
            resolver(b, "../img/f.png?x#y"),
            "https://a.es/css/img/f.png?x#y"
        );
        assert_eq!(resolver(b, "../../../../f.png"), "https://a.es/f.png");
        assert_eq!(resolver(b, "/f.png"), "https://a.es/f.png");
        assert_eq!(resolver(b, "//cdn.es/f.png"), "https://cdn.es/f.png");
        assert_eq!(resolver(b, "https://b.es/f.png"), "https://b.es/f.png");
        assert_eq!(resolver("https://a.es", "f.png"), "https://a.es/f.png");
        assert_eq!(
            absolutizar_css(
                "a{b:url('x y.png')} c{d:url(data:image/png;base64,AA)} e{f:URL(#g)}",
                b
            ),
            "a{b:url(\"https://a.es/css/tema/x y.png\")} c{d:url(data:image/png;base64,AA)} e{f:URL(#g)}"
        );
    }

    #[test]
    fn el_nombre_del_html() {
        assert_eq!(
            nombre("Tema 3: «Ondas» / resumen", "https://a.es/", "html"),
            "Tema 3 «Ondas» resumen.html"
        );
        assert_eq!(nombre("  ", "https://www.uv.es/x", "html"), "uv.es.html");
        assert_eq!(nombre("", "", "html"), "pagina.html");
    }

    #[test]
    fn el_guion_quita_guiones_y_contrasenas() {
        for quita in [
            "script, noscript, iframe",
            "/^on/i",
            "javascript:",
            "'password'",
        ] {
            assert!(GUION.contains(quita), "{quita}");
        }
    }
}
