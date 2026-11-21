//! **Un arbol JSON como el de kotlinx**, lo justo para el
//! `.replanteo.json`: conserva el orden de las claves y el texto de los
//! numeros, y se escribe con la sangria de `Json { prettyPrint = true;
//! prettyPrintIndent = "  " }`. Es una copia corta de
//! `pindesk_sincro::canonico` (que no se puede usar desde aqui: la
//! sincronizacion depende de este crate para juntar el avance al llegar).

use std::cmp::Ordering;

const HONDURA_MAXIMA: usize = 256;

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Nulo,
    /// Lo que vino sin comillas (numero, `true`, `false`), con su texto.
    Literal(String),
    Cadena(String),
    Lista(Vec<Json>),
    Objeto(Vec<(String, Json)>),
}

impl Json {
    pub fn cadena(s: impl Into<String>) -> Json {
        Json::Cadena(s.into())
    }

    pub fn numero(n: i64) -> Json {
        Json::Literal(n.to_string())
    }

    pub fn booleano(b: bool) -> Json {
        Json::Literal(if b { "true" } else { "false" }.to_string())
    }

    pub fn obtener(&self, clave: &str) -> Option<&Json> {
        match self {
            Json::Objeto(o) => o.iter().find(|(k, _)| k == clave).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn como_lista(&self) -> Option<&[Json]> {
        match self {
            Json::Lista(l) => Some(l),
            _ => None,
        }
    }

    /// Una cadena (`JsonPrimitive.isString`).
    pub fn como_cadena(&self) -> Option<&str> {
        match self {
            Json::Cadena(s) => Some(s),
            _ => None,
        }
    }

    /// `JsonPrimitive.content`: el texto de una cadena o de un literal, o
    /// `null`. Nada para listas y objetos.
    pub fn contenido(&self) -> Option<&str> {
        match self {
            Json::Nulo => Some("null"),
            Json::Literal(t) | Json::Cadena(t) => Some(t),
            _ => None,
        }
    }

    /// Lee un texto JSON (estricto, y cualquier palabra sin comillas como
    /// literal, como el lector de arboles de kotlinx).
    pub fn analizar(texto: &str) -> Option<Json> {
        let mut l = Lector {
            b: texto.as_bytes(),
            t: texto,
            pos: 0,
        };
        l.blancos();
        let v = l.valor(0)?;
        l.blancos();
        (l.pos == l.b.len()).then_some(v)
    }

    /// Con la sangria de kotlinx: cada elemento y cada clave en su linea,
    /// `"clave": valor`, y lo vacio como `[]` y `{}`. Sin `\n` al final.
    pub fn a_texto_con_sangria(&self, sangria: &str) -> String {
        let mut s = String::new();
        self.escribir(sangria, 0, &mut s);
        s
    }

    fn escribir(&self, sangria: &str, nivel: usize, s: &mut String) {
        let linea = |nivel: usize, s: &mut String| {
            s.push('\n');
            for _ in 0..nivel {
                s.push_str(sangria);
            }
        };
        match self {
            Json::Nulo => s.push_str("null"),
            Json::Literal(t) => s.push_str(t),
            Json::Cadena(t) => entrecomillada(t, s),
            Json::Lista(l) if l.is_empty() => s.push_str("[]"),
            Json::Objeto(o) if o.is_empty() => s.push_str("{}"),
            Json::Lista(l) => {
                s.push('[');
                for (i, e) in l.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    linea(nivel + 1, s);
                    e.escribir(sangria, nivel + 1, s);
                }
                linea(nivel, s);
                s.push(']');
            }
            Json::Objeto(o) => {
                s.push('{');
                for (i, (k, v)) in o.iter().enumerate() {
                    if i > 0 {
                        s.push(',');
                    }
                    linea(nivel + 1, s);
                    entrecomillada(k, s);
                    s.push_str(": ");
                    v.escribir(sangria, nivel + 1, s);
                }
                linea(nivel, s);
                s.push('}');
            }
        }
    }
}

/// El orden de `String.compareTo` de Kotlin: por unidades UTF-16.
pub fn comparar_como_kotlin(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Las comillas y los escapes de kotlinx (`printQuoted`).
fn entrecomillada(t: &str, s: &mut String) {
    s.push('"');
    for c in t.chars() {
        match c {
            '"' => s.push_str("\\\""),
            '\\' => s.push_str("\\\\"),
            '\n' => s.push_str("\\n"),
            '\r' => s.push_str("\\r"),
            '\t' => s.push_str("\\t"),
            '\u{8}' => s.push_str("\\b"),
            '\u{c}' => s.push_str("\\f"),
            c if (c as u32) < 0x20 => s.push_str(&format!("\\u{:04x}", c as u32)),
            c => s.push(c),
        }
    }
    s.push('"');
}

struct Lector<'a> {
    b: &'a [u8],
    t: &'a str,
    pos: usize,
}

impl Lector<'_> {
    fn blancos(&mut self) {
        while matches!(self.b.get(self.pos), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    fn valor(&mut self, hondura: usize) -> Option<Json> {
        if hondura > HONDURA_MAXIMA {
            return None;
        }
        match self.b.get(self.pos)? {
            b'{' => self.objeto(hondura),
            b'[' => self.lista(hondura),
            b'"' => self.cadena().map(Json::Cadena),
            _ => self.literal(),
        }
    }

    fn objeto(&mut self, hondura: usize) -> Option<Json> {
        self.pos += 1;
        let mut o: Vec<(String, Json)> = Vec::new();
        self.blancos();
        if self.b.get(self.pos) == Some(&b'}') {
            self.pos += 1;
            return Some(Json::Objeto(o));
        }
        loop {
            self.blancos();
            if self.b.get(self.pos) != Some(&b'"') {
                return None;
            }
            let k = self.cadena()?;
            self.blancos();
            if self.b.get(self.pos) != Some(&b':') {
                return None;
            }
            self.pos += 1;
            self.blancos();
            let v = self.valor(hondura + 1)?;
            // Una clave repetida: el ultimo valor en el sitio del primero.
            match o.iter_mut().find(|(c, _)| *c == k) {
                Some(par) => par.1 = v,
                None => o.push((k, v)),
            }
            self.blancos();
            match self.b.get(self.pos)? {
                b',' => self.pos += 1,
                b'}' => {
                    self.pos += 1;
                    return Some(Json::Objeto(o));
                }
                _ => return None,
            }
        }
    }

    fn lista(&mut self, hondura: usize) -> Option<Json> {
        self.pos += 1;
        let mut l = Vec::new();
        self.blancos();
        if self.b.get(self.pos) == Some(&b']') {
            self.pos += 1;
            return Some(Json::Lista(l));
        }
        loop {
            self.blancos();
            l.push(self.valor(hondura + 1)?);
            self.blancos();
            match self.b.get(self.pos)? {
                b',' => self.pos += 1,
                b']' => {
                    self.pos += 1;
                    return Some(Json::Lista(l));
                }
                _ => return None,
            }
        }
    }

    fn cadena(&mut self) -> Option<String> {
        self.pos += 1;
        let mut s = String::new();
        loop {
            let inicio = self.pos;
            while let Some(&b) = self.b.get(self.pos) {
                if b == b'"' || b == b'\\' {
                    break;
                }
                self.pos += 1;
            }
            s.push_str(&self.t[inicio..self.pos]);
            match self.b.get(self.pos)? {
                b'"' => {
                    self.pos += 1;
                    return Some(s);
                }
                _ => {
                    self.pos += 1;
                    self.escape(&mut s)?;
                }
            }
        }
    }

    fn escape(&mut self, s: &mut String) -> Option<()> {
        let b = *self.b.get(self.pos)?;
        self.pos += 1;
        match b {
            b'"' => s.push('"'),
            b'\\' => s.push('\\'),
            b'/' => s.push('/'),
            b'b' => s.push('\u{8}'),
            b'f' => s.push('\u{c}'),
            b'n' => s.push('\n'),
            b'r' => s.push('\r'),
            b't' => s.push('\t'),
            b'u' => {
                let alto = self.cuatro_hex()?;
                let c = match alto {
                    0xD800..=0xDBFF => {
                        if self.b.get(self.pos) == Some(&b'\\')
                            && self.b.get(self.pos + 1) == Some(&b'u')
                        {
                            let guardado = self.pos;
                            self.pos += 2;
                            let bajo = self.cuatro_hex()?;
                            if (0xDC00..=0xDFFF).contains(&bajo) {
                                char::from_u32(0x10000 + ((alto - 0xD800) << 10) + (bajo - 0xDC00))
                                    .unwrap_or('?')
                            } else {
                                self.pos = guardado;
                                '?'
                            }
                        } else {
                            '?'
                        }
                    }
                    0xDC00..=0xDFFF => '?',
                    _ => char::from_u32(alto).unwrap_or('?'),
                };
                s.push(c);
            }
            _ => return None,
        }
        Some(())
    }

    fn cuatro_hex(&mut self) -> Option<u32> {
        let trozo = self.b.get(self.pos..self.pos + 4)?;
        let mut n = 0u32;
        for &b in trozo {
            n = (n << 4) | (b as char).to_digit(16)?;
        }
        self.pos += 4;
        Some(n)
    }

    fn literal(&mut self) -> Option<Json> {
        let inicio = self.pos;
        while let Some(&b) = self.b.get(self.pos) {
            if matches!(
                b,
                b' ' | b'\t'
                    | b'\n'
                    | b'\r'
                    | b','
                    | b':'
                    | b'{'
                    | b'}'
                    | b'['
                    | b']'
                    | b'"'
                    | b'\\'
            ) {
                break;
            }
            self.pos += 1;
        }
        if self.pos == inicio {
            return None;
        }
        let p = &self.t[inicio..self.pos];
        Some(if p == "null" {
            Json::Nulo
        } else {
            Json::Literal(p.to_string())
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta_con_la_sangria_de_kotlinx() {
        let t = "{\n  \"a\": [\n    1,\n    \"b\\n\"\n  ],\n  \"c\": {},\n  \"d\": [],\n  \"e\": 1.50\n}";
        let j = Json::analizar(t).unwrap();
        assert_eq!(j.a_texto_con_sangria("  "), t);
        assert_eq!(j.obtener("e").and_then(Json::contenido), Some("1.50"));
        // Caso negativo: lo que no es JSON no se lee.
        assert!(Json::analizar("{roto").is_none());
        assert!(Json::analizar("{} x").is_none());
    }

    #[test]
    fn el_orden_de_kotlin_va_por_utf16() {
        assert_eq!(comparar_como_kotlin("A", "B"), Ordering::Less);
        // Fuera del plano basico, al reves que Rust.
        assert_eq!(
            comparar_como_kotlin("\u{1F600}", "\u{FFFD}"),
            Ordering::Less
        );
        assert_eq!("\u{1F600}".cmp("\u{FFFD}"), Ordering::Greater);
    }
}
