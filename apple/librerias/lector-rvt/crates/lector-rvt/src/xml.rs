//! Un lector de XML minimo, solo para el Atom de `PartAtom` y
//! `ProjectInformation`. Sin DTD ni entidades externas (nada de bombas):
//! solo las cinco entidades predefinidas y las numericas. Tolerante: un XML
//! roto da el arbol hasta donde se entendio.

/// Un elemento: nombre (sin prefijo de espacio de nombres), atributos, texto e hijos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Nodo {
    pub nombre: String,
    pub atributos: Vec<(String, String)>,
    pub texto: String,
    pub hijos: Vec<Nodo>,
}

impl Nodo {
    pub fn hijo(&self, nombre: &str) -> Option<&Nodo> {
        self.hijos.iter().find(|h| h.nombre == nombre)
    }
    pub fn hijos_llamados<'a>(&'a self, nombre: &'a str) -> impl Iterator<Item = &'a Nodo> + 'a {
        self.hijos.iter().filter(move |h| h.nombre == nombre)
    }
    pub fn atributo(&self, nombre: &str) -> Option<&str> {
        self.atributos
            .iter()
            .find(|(k, _)| k == nombre)
            .map(|(_, v)| v.as_str())
    }
    /// El texto del hijo `nombre`, sin espacios a los lados (vacio = `None`).
    pub fn texto_de(&self, nombre: &str) -> Option<String> {
        self.hijo(nombre)
            .map(|h| h.texto.trim().to_string())
            .filter(|t| !t.is_empty())
    }
}

/// Topes del lector.
const MAX_PROFUNDIDAD: usize = 64;
const MAX_NODOS: usize = 200_000;

fn sin_prefijo(n: &str) -> &str {
    n.rsplit_once(':').map_or(n, |(_, l)| l)
}

/// Resuelve `&amp;`, `&#65;`, `&#x41;`… Lo desconocido queda tal cual.
pub fn desescapar(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        out.push_str(&resto[..i]);
        resto = &resto[i..];
        let Some(fin) = resto.find(';').filter(|&f| f <= 12) else {
            out.push('&');
            resto = &resto[1..];
            continue;
        };
        let ent = &resto[1..fin];
        let c = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            _ => ent
                .strip_prefix("#x")
                .or_else(|| ent.strip_prefix("#X"))
                .and_then(|h| u32::from_str_radix(h, 16).ok())
                .or_else(|| ent.strip_prefix('#').and_then(|d| d.parse().ok()))
                .and_then(char::from_u32),
        };
        match c {
            Some(c) => {
                out.push(c);
                resto = &resto[fin + 1..];
            }
            None => {
                out.push('&');
                resto = &resto[1..];
            }
        }
    }
    out.push_str(resto);
    out
}

fn atributos(s: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut r = s.trim_start();
    while let Some(eq) = r.find('=') {
        let nombre = r[..eq].trim();
        let tras = r[eq + 1..].trim_start();
        let Some(q) = tras.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            break;
        };
        let Some(fin) = tras[1..].find(q) else { break };
        if !nombre.is_empty() {
            out.push((
                sin_prefijo(nombre).to_string(),
                desescapar(&tras[1..1 + fin]),
            ));
        }
        r = tras[1 + fin + 1..].trim_start();
        if out.len() > 256 {
            break;
        }
    }
    out
}

/// Lee un documento y devuelve su elemento raiz (`None` si no hay ninguno).
pub fn leer(texto: &str) -> Option<Nodo> {
    // Pila de elementos abiertos; el fondo es un nodo ficticio.
    let mut pila: Vec<Nodo> = vec![Nodo::default()];
    let mut nodos = 0usize;
    let mut r = texto.strip_prefix('\u{FEFF}').unwrap_or(texto);
    while !r.is_empty() {
        let Some(lt) = r.find('<') else {
            if let Some(t) = pila.last_mut() {
                t.texto.push_str(&desescapar(r));
            }
            break;
        };
        if lt > 0
            && pila.len() > 1
            && let Some(t) = pila.last_mut()
        {
            t.texto.push_str(&desescapar(&r[..lt]));
        }
        r = &r[lt..];
        if let Some(x) = r.strip_prefix("<!--") {
            r = x.find("-->").map_or("", |f| &x[f + 3..]);
        } else if let Some(x) = r.strip_prefix("<![CDATA[") {
            let f = x.find("]]>").unwrap_or(x.len());
            if let Some(t) = pila.last_mut() {
                t.texto.push_str(&x[..f]);
            }
            r = x.get(f + 3..).unwrap_or("");
        } else if r.starts_with("<?") || r.starts_with("<!") {
            // Declaracion, instruccion o DOCTYPE: se salta (sin resolver nada).
            r = r.find('>').map_or("", |f| &r[f + 1..]);
        } else if let Some(x) = r.strip_prefix("</") {
            let f = x.find('>').unwrap_or(x.len());
            let nombre = sin_prefijo(x[..f].trim());
            // Cierra hasta el que coincide (tolerante con etiquetas sin cerrar).
            if let Some(k) = pila.iter().rposition(|n| n.nombre == nombre)
                && k > 0
            {
                while pila.len() > k {
                    let n = pila.pop()?;
                    pila.last_mut()?.hijos.push(n);
                }
            }
            r = x.get(f + 1..).unwrap_or("");
        } else {
            let x = &r[1..];
            // Fin de la etiqueta, sin cortar dentro de un atributo entre comillas.
            let mut f = None;
            let mut q: Option<char> = None;
            for (i, c) in x.char_indices() {
                match (q, c) {
                    (None, '"' | '\'') => q = Some(c),
                    (Some(a), b) if a == b => q = None,
                    (None, '>') => {
                        f = Some(i);
                        break;
                    }
                    _ => {}
                }
            }
            let Some(f) = f else { break };
            let dentro = &x[..f];
            let cerrado = dentro.ends_with('/');
            let dentro = dentro.trim_end_matches('/');
            let fin_nombre = dentro
                .find(|c: char| c.is_whitespace())
                .unwrap_or(dentro.len());
            let nodo = Nodo {
                nombre: sin_prefijo(&dentro[..fin_nombre]).to_string(),
                atributos: atributos(&dentro[fin_nombre..]),
                ..Default::default()
            };
            nodos += 1;
            if nodos > MAX_NODOS {
                break;
            }
            if cerrado {
                pila.last_mut()?.hijos.push(nodo);
            } else if pila.len() > MAX_PROFUNDIDAD {
                break;
            } else {
                pila.push(nodo);
            }
            r = &x[f + 1..];
        }
    }
    while pila.len() > 1 {
        let n = pila.pop()?;
        pila.last_mut()?.hijos.push(n);
    }
    pila.pop()?.hijos.into_iter().next()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn atom_minimo() {
        let x = r#"<?xml version="1.0"?><entry xmlns:A="u"><title>a &amp; b</title><A:taxonomy><term>adsk:revit</term></A:taxonomy><x y='1 > 0'/></entry>"#;
        let n = leer(x).unwrap();
        assert_eq!(n.nombre, "entry");
        assert_eq!(n.texto_de("title").as_deref(), Some("a & b"));
        assert_eq!(
            n.hijo("taxonomy").unwrap().texto_de("term").as_deref(),
            Some("adsk:revit")
        );
        assert_eq!(n.hijo("x").unwrap().atributo("y"), Some("1 > 0"));
    }

    #[test]
    fn roto_no_rompe() {
        for x in [
            "<a><b>",
            "<",
            "<a x='>",
            "</a>",
            "<a></b></a>",
            "&#xFFFFFFFF;<a/>",
        ] {
            let _ = leer(x);
        }
        assert_eq!(desescapar("&#x41;&#66;&zz;"), "AB&zz;");
    }
}
