//! **Las llamadas que DeepSeek escribe en vez de hacer.** A veces su modelo
//! manda la llamada a una herramienta como texto, en su idioma interno:
//!
//! ```text
//! <｜DSML｜ calls>
//! <｜DSML｜ invoke name="navegar_web">
//! <｜DSML｜ parameter name="objetivo" string="true">…</｜DSML｜ parameter>
//! </｜DSML｜ invoke>
//! </｜DSML｜ calls>
//! ```
//!
//! (con una o dos barras, con espacio o sin el, y `calls`, `function_calls` o
//! `tool_calls`). Salia tal cual en la respuesta, y se leia en voz alta (el
//! usuario, 2-ene-2027). Aqui se quita de lo que se ve mientras llega
//! ([`Filtro`]) y se convierte en la llamada que queria ser ([`llamadas`]).

use std::sync::atomic::{AtomicU32, Ordering};

use serde_json::{Map, Value};

use crate::motor::LlamadaCruda;

fn es_barra(c: char) -> bool {
    c == '｜' || c == '|'
}

/// Una marca `<｜DSML｜ algo>` que empieza en `t`: lo de dentro (con su `/` si
/// cierra) y cuanto ocupa. `Err(true)`: aun puede serlo, falta texto.
fn marca(t: &str) -> Result<(String, usize), bool> {
    let mut i = t.char_indices().peekable();
    if i.next().map(|(_, c)| c) != Some('<') {
        return Err(false);
    }
    let mut cierra = false;
    if i.peek().is_some_and(|(_, c)| *c == '/') {
        cierra = true;
        i.next();
    }
    let mut barras = |i: &mut std::iter::Peekable<std::str::CharIndices>| {
        let mut n = 0;
        while i.peek().is_some_and(|(_, c)| es_barra(*c)) {
            i.next();
            n += 1;
        }
        n
    };
    if barras(&mut i) == 0 {
        return Err(i.peek().is_none());
    }
    for letra in "DSML".chars() {
        match i.next() {
            None => return Err(true),
            Some((_, c)) if c == letra => {}
            Some(_) => return Err(false),
        }
    }
    if barras(&mut i) == 0 {
        return Err(i.peek().is_none());
    }
    let desde = i.peek().map_or(t.len(), |(k, _)| *k);
    match t[desde..].find('>') {
        Some(n) => {
            let dentro = t[desde..desde + n].trim();
            Ok((format!("{}{dentro}", if cierra { "/" } else { "" }), desde + n + 1))
        }
        None => Err(true),
    }
}

/// Donde empieza la primera marca de `t`, o lo que al final podria serlo.
fn primera(t: &str) -> Option<(usize, bool)> {
    t.match_indices('<').find_map(|(k, _)| match marca(&t[k..]) {
        Ok(_) => Some((k, true)),
        Err(true) => Some((k, false)),
        Err(false) => None,
    })
}

/// Lo que se ve de `t`: hasta la primera marca.
pub fn sin_marcas(t: &str) -> &str {
    match primera(t) {
        Some((k, true)) => t[..k].trim_end(),
        // A medias al final (un `<` suelto es texto).
        Some((k, false)) if t[k..].contains("DSML") => t[..k].trim_end(),
        _ => t,
    }
}

/// **Lo que llega, sin las marcas**: deja pasar el texto y, desde la primera
/// marca, nada mas.
#[derive(Default)]
pub struct Filtro {
    retenido: String,
    dentro: bool,
}

impl Filtro {
    /// Lo que ya se puede ensenar de `t`.
    pub fn pasar(&mut self, t: &str) -> String {
        if self.dentro {
            return String::new();
        }
        self.retenido.push_str(t);
        match primera(&self.retenido) {
            None => std::mem::take(&mut self.retenido),
            Some((k, entera)) => {
                self.dentro = entera;
                let sale = self.retenido[..k].to_string();
                self.retenido.drain(..k);
                sale
            }
        }
    }

    /// Lo retenido que al final no era una marca.
    pub fn acabar(&mut self) -> String {
        let t = std::mem::take(&mut self.retenido);
        if self.dentro || t.contains("DSML") { String::new() } else { t }
    }
}

/// El valor de `campo="…"`.
fn atributo<'a>(t: &'a str, campo: &str) -> Option<&'a str> {
    let t = &t[t.find(&format!("{campo}=\""))? + campo.len() + 2..];
    Some(&t[..t.find('"')?])
}

/// **Las llamadas escritas en `t`**, con sus argumentos en JSON. Lo que se dejo
/// en blanco no va. Una sin acabar no cuenta: podria faltarle algo.
pub fn llamadas(t: &str) -> Vec<LlamadaCruda> {
    static N: AtomicU32 = AtomicU32::new(0);
    let mut v = Vec::new();
    let mut ahora: Option<(String, Map<String, Value>)> = None;
    let mut campo: Option<(String, bool, usize)> = None;
    let mut i = 0;
    while let Some(n) = t[i..].find('<') {
        let k = i + n;
        let Ok((m, largo)) = marca(&t[k..]) else {
            i = k + 1;
            continue;
        };
        i = k + largo;
        if m.starts_with("invoke") {
            ahora = atributo(&m, "name").map(|n| (n.to_string(), Map::new()));
        } else if m.starts_with("parameter") {
            campo = atributo(&m, "name").map(|n| (n.to_string(), atributo(&m, "string") != Some("false"), i));
        } else if m.starts_with("/parameter") {
            if let (Some((_, a)), Some((nombre, texto, desde))) = (&mut ahora, campo.take()) {
                let crudo = &t[desde..k];
                let vacio = matches!(crudo.trim(), "" | "\"\"" | "null");
                if !vacio {
                    let valor = if texto {
                        Value::String(crudo.to_string())
                    } else {
                        serde_json::from_str(crudo.trim()).unwrap_or_else(|_| Value::String(crudo.to_string()))
                    };
                    a.insert(nombre, valor);
                }
            }
        } else if m.starts_with("/invoke")
            && let Some((nombre, a)) = ahora.take()
        {
            v.push(LlamadaCruda {
                // Distinto siempre: el resultado vuelve con el suyo.
                id: format!("escrita-{}", N.fetch_add(1, Ordering::Relaxed)),
                nombre,
                argumentos: Value::Object(a).to_string(),
            });
        }
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Lo que le salio al usuario.
    const DE_VERDAD: &str = "<｜｜DSML｜｜ calls>\n<｜｜DSML｜｜ invoke name=\"navegar_web\">\n\
        <｜｜DSML｜｜ parameter name=\"condiciones\" string=\"false\">[\"obra y autor original\", \"dinastía y fecha\"]</｜｜DSML｜｜ parameter>\n\
        <｜｜DSML｜｜ parameter name=\"consulta\" string=\"true\">人生如梦 出处</｜｜DSML｜｜ parameter>\n\
        <｜｜DSML｜｜ parameter name=\"fecha\" string=\"true\">\"\"</｜｜DSML｜｜ parameter>\n\
        <｜｜DSML｜｜ parameter name=\"texto_libre\" string=\"false\">false</｜｜DSML｜｜ parameter>\n\
        </｜｜DSML｜｜ invoke>\n</｜｜DSML｜｜ calls>";

    #[test]
    fn la_llamada_escrita_se_entiende() {
        for t in [DE_VERDAD.to_string(), DE_VERDAD.replace("｜｜ ", "｜").replace("｜｜", "｜"), DE_VERDAD.replace('｜', "|")] {
            let l = llamadas(&t);
            assert_eq!(l.len(), 1);
            assert_eq!(l[0].nombre, "navegar_web");
            let a: Value = serde_json::from_str(&l[0].argumentos).unwrap();
            assert_eq!(a, serde_json::json!({"condiciones": ["obra y autor original", "dinastía y fecha"],
                "consulta": "人生如梦 出处", "texto_libre": false}));
        }
        // A medias no se hace.
        assert!(llamadas(&DE_VERDAD[..DE_VERDAD.find("texto_libre").unwrap()]).is_empty());
    }

    #[test]
    fn lo_que_se_ve_no_lleva_ni_un_trozo_de_la_llamada() {
        let t = format!("Lo miro: 3 < 5 y a<b. {DE_VERDAD}");
        for paso in [1, 2, 3, 7, 50] {
            let letras: Vec<char> = t.chars().collect();
            let mut f = Filtro::default();
            let mut s: String = letras.chunks(paso).map(|c| f.pasar(&c.iter().collect::<String>())).collect();
            s.push_str(&f.acabar());
            assert_eq!(s, "Lo miro: 3 < 5 y a<b. ", "de {paso} en {paso}");
        }
        assert_eq!(sin_marcas(&t), "Lo miro: 3 < 5 y a<b.");
        // Sin llamada, todo pasa, tambien un `<` al final.
        let mut f = Filtro::default();
        assert_eq!(f.pasar("a <") + &f.pasar("| b") + &f.pasar("c <") + &f.acabar(), "a <| bc <");
        assert_eq!(sin_marcas("x < y"), "x < y");
    }
}
