//! Lector minimo de XML: un arbol de elementos con su texto. Sin DTD ni entidades externas (se
//! rechazan), sin atributos (MSPDI no los usa para datos) y con tope de profundidad.

use crate::error::{ErrorLectura, Resultado};
use crate::texto;

const MAX_PROFUNDIDAD: usize = 64;

#[derive(Debug, Default)]
pub struct Elemento {
    /// Nombre sin prefijo de espacio de nombres.
    pub nombre: String,
    pub texto: String,
    pub hijos: Vec<Elemento>,
}

impl Elemento {
    pub fn hijo(&self, nombre: &str) -> Option<&Elemento> {
        self.hijos.iter().find(|h| h.nombre == nombre)
    }

    pub fn hijos_de<'a>(&'a self, nombre: &'a str) -> impl Iterator<Item = &'a Elemento> + 'a {
        self.hijos.iter().filter(move |h| h.nombre == nombre)
    }

    /// El texto de un hijo, sin espacios alrededor; vacio = `None`.
    pub fn valor(&self, nombre: &str) -> Option<&str> {
        self.hijo(nombre)
            .map(|h| h.texto.trim())
            .filter(|t| !t.is_empty())
    }
}

/// Pasa los bytes a texto segun la marca BOM o la declaracion `encoding`.
fn decodificar(b: &[u8]) -> String {
    if let Some(r) = b.strip_prefix(&[0xEF, 0xBB, 0xBF]) {
        return String::from_utf8_lossy(r).into_owned();
    }
    if b.starts_with(&[0xFF, 0xFE]) {
        return texto::utf16(&b[2..]);
    }
    if b.starts_with(&[0xFE, 0xFF]) {
        let unidades = b[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]));
        return char::decode_utf16(unidades)
            .map(|r| r.unwrap_or('\u{FFFD}'))
            .collect();
    }
    let cabeza = String::from_utf8_lossy(&b[..b.len().min(200)]).to_ascii_lowercase();
    let declarada = cabeza
        .split("encoding=")
        .nth(1)
        .map(|s| s.trim_start_matches(['"', '\'']).to_string());
    match declarada.as_deref() {
        Some(e)
            if e.starts_with("windows-125")
                || e.starts_with("iso-8859-1")
                || e.starts_with("us-ascii") =>
        {
            let pagina = e
                .strip_prefix("windows-")
                .and_then(|n| n.get(..4))
                .and_then(|n| n.parse().ok())
                .unwrap_or(1252);
            b.iter().map(|&c| texto::caracter(pagina, c)).collect()
        }
        _ => texto::utf8_o_1252(b),
    }
}

fn entidad(nombre: &str) -> Option<char> {
    Some(match nombre {
        "lt" => '<',
        "gt" => '>',
        "amp" => '&',
        "quot" => '"',
        "apos" => '\'',
        _ => {
            let n = nombre.strip_prefix('#')?;
            let v = match n.strip_prefix(['x', 'X']) {
                Some(h) => u32::from_str_radix(h, 16).ok()?,
                None => n.parse().ok()?,
            };
            char::from_u32(v)?
        }
    })
}

/// Texto con sus entidades resueltas; una entidad desconocida se deja tal cual.
fn con_entidades(s: &str, salida: &mut String) {
    let mut resto = s;
    while let Some(i) = resto.find('&') {
        salida.push_str(&resto[..i]);
        resto = &resto[i..];
        match resto[1..]
            .find(';')
            .filter(|f| *f <= 10)
            .and_then(|f| entidad(&resto[1..1 + f]).map(|c| (c, f)))
        {
            Some((c, f)) => {
                salida.push(c);
                resto = &resto[f + 2..];
            }
            None => {
                salida.push('&');
                resto = &resto[1..];
            }
        }
    }
    salida.push_str(resto);
}

fn mal(q: &str) -> ErrorLectura {
    ErrorLectura::Xml(q.to_string())
}

/// Lee el documento y devuelve su elemento raiz.
pub fn leer(bytes: &[u8]) -> Resultado<Elemento> {
    let texto = decodificar(bytes);
    let s = texto.as_str();
    let mut pila: Vec<Elemento> = vec![Elemento::default()];
    let mut i = 0usize;
    while i < s.len() {
        let Some(m) = s[i..].find('<') else {
            // Archivo cortado en mitad de un texto: se conserva lo que haya.
            if let Some(e) = pila.last_mut() {
                con_entidades(&s[i..], &mut e.texto);
            }
            break;
        };
        if m > 0 {
            if let Some(e) = pila.last_mut() {
                con_entidades(&s[i..i + m], &mut e.texto);
            }
        }
        i += m;
        let resto = &s[i..];
        if resto.starts_with("<!--") {
            i += resto
                .find("-->")
                .ok_or_else(|| mal("comentario sin cerrar"))?
                + 3;
        } else if resto.starts_with("<![CDATA[") {
            let f = resto.find("]]>").ok_or_else(|| mal("CDATA sin cerrar"))?;
            if let Some(e) = pila.last_mut() {
                e.texto.push_str(&resto[9..f]);
            }
            i += f + 3;
        } else if resto.starts_with("<?") {
            i += resto
                .find("?>")
                .ok_or_else(|| mal("instrucción sin cerrar"))?
                + 2;
        } else if resto.starts_with("<!") {
            // DOCTYPE, ENTITY...: no se admiten (entidades externas y expansiones).
            return Err(mal("trae DTD, que no se admite"));
        } else if let Some(cierre) = resto.strip_prefix("</") {
            let f = cierre.find('>').ok_or_else(|| mal("etiqueta sin cerrar"))?;
            if pila.len() < 2 {
                return Err(mal("cierre sin apertura"));
            }
            let e = pila.pop().unwrap_or_default();
            if let Some(padre) = pila.last_mut() {
                padre.hijos.push(e);
            }
            i += 2 + f + 1;
        } else {
            // Apertura: nombre, atributos (se saltan respetando las comillas) y `>` o `/>`.
            let cuerpo = &resto[1..];
            let mut fin = None;
            let mut comilla: Option<char> = None;
            for (k, c) in cuerpo.char_indices() {
                match comilla {
                    Some(q) if c == q => comilla = None,
                    Some(_) => {}
                    None if c == '"' || c == '\'' => comilla = Some(c),
                    None if c == '>' => {
                        fin = Some(k);
                        break;
                    }
                    None => {}
                }
            }
            let f = fin.ok_or_else(|| mal("etiqueta sin cerrar"))?;
            let dentro = &cuerpo[..f];
            let vacia = dentro.ends_with('/');
            let nombre = dentro
                .trim_end_matches('/')
                .split(|c: char| c.is_whitespace())
                .next()
                .unwrap_or("");
            if nombre.is_empty() {
                return Err(mal("etiqueta sin nombre"));
            }
            let local = nombre.rsplit(':').next().unwrap_or(nombre).to_string();
            let e = Elemento {
                nombre: local,
                texto: String::new(),
                hijos: Vec::new(),
            };
            if vacia {
                if let Some(padre) = pila.last_mut() {
                    padre.hijos.push(e);
                }
            } else {
                if pila.len() > MAX_PROFUNDIDAD {
                    return Err(mal("demasiados niveles"));
                }
                pila.push(e);
            }
            i += 1 + f + 1;
        }
    }
    // Un archivo cortado deja elementos abiertos: se cierran con lo que haya.
    while pila.len() > 1 {
        let e = pila.pop().unwrap_or_default();
        if let Some(padre) = pila.last_mut() {
            padre.hijos.push(e);
        }
    }
    let mut documento = pila.pop().unwrap_or_default();
    if documento.hijos.is_empty() {
        return Err(mal("no tiene elementos"));
    }
    Ok(documento.hijos.swap_remove(0))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn basico() {
        let x = "<?xml version=\"1.0\"?><!-- c --><p:Project xmlns:p=\"u\"><Name a='>'>A &amp; B&#233;</Name><V/><T><![CDATA[<x>]]></T></p:Project>";
        let r = leer(x.as_bytes()).unwrap();
        assert_eq!(r.nombre, "Project");
        assert_eq!(r.valor("Name"), Some("A & Bé"));
        assert_eq!(r.valor("T"), Some("<x>"));
        assert!(r.hijo("V").is_some());
    }

    #[test]
    fn rechaza_dtd_y_tolera_cortes() {
        assert!(leer(b"<!DOCTYPE x [<!ENTITY a 'b'>]><x>&a;</x>").is_err());
        assert_eq!(leer(b"<a><b>hola").unwrap().valor("b"), Some("hola"));
        assert!(leer(b"").is_err());
        assert!(leer(b"</a>").is_err());
        let hondo = "<a>".repeat(1000);
        assert!(leer(hondo.as_bytes()).is_err());
    }
}
