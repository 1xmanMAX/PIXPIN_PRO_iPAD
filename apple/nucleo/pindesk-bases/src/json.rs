//! **JSON canonico de los registros** (§4.3), hecho a mano para que salga
//! byte a byte como en Android (`JsonCanonico.kt`, kotlinx.serialization):
//!
//! - un objeto en una sola linea, claves ordenadas por unidades UTF-16 (como
//!   `String.compareTo`) en todos los niveles, sin espacios;
//! - en las cadenas solo se escapan `"`, `\` y los de control (`\b \t \n \f
//!   \r`, los demas como `\u00xx` en minusculas); lo demas va tal cual;
//! - los numeros (y cualquier literal sin comillas que kotlinx acepte) se
//!   conservan **como llegaron**: [`Json::Numero`] guarda su texto.
//!
//! Por eso no se usa serde_json: su `Map` ordena por bytes y sus numeros no
//! guardan el texto original sin `arbitrary_precision`, que cambiaria el
//! resto del workspace.

use std::cmp::Ordering;
use std::collections::BTreeMap;

/// Un objeto JSON. Las claves se guardan en un `BTreeMap` (por bytes); al
/// escribir se ordenan por UTF-16.
pub type Objeto = BTreeMap<String, Json>;

/// Un valor JSON. [`Json::Numero`] guarda el literal tal cual (`"1.50"`,
/// `"1E+3"`): kotlinx tambien lo hace.
#[derive(Clone, Debug, PartialEq)]
pub enum Json {
    Nulo,
    Logico(bool),
    Numero(String),
    Texto(String),
    Lista(Vec<Json>),
    Objeto(Objeto),
}

/// Compara como `String.compareTo` de Kotlin (unidades UTF-16).
pub fn comparar_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

impl Json {
    pub fn texto(s: impl Into<String>) -> Json {
        Json::Texto(s.into())
    }

    pub fn entero(n: i64) -> Json {
        Json::Numero(n.to_string())
    }

    pub fn como_objeto(&self) -> Option<&Objeto> {
        match self {
            Json::Objeto(o) => Some(o),
            _ => None,
        }
    }

    pub fn como_texto(&self) -> Option<&str> {
        match self {
            Json::Texto(s) => Some(s),
            _ => None,
        }
    }

    /// El `content` de un primitivo de kotlinx (nulo: `"null"`).
    pub fn contenido(&self) -> Option<String> {
        match self {
            Json::Nulo => Some("null".into()),
            Json::Logico(b) => Some(b.to_string()),
            Json::Numero(s) | Json::Texto(s) => Some(s.clone()),
            _ => None,
        }
    }

    /// Un primitivo sin comillas (numero, logico o nulo): `isString` falso.
    pub fn es_primitivo_sin_comillas(&self) -> bool {
        matches!(self, Json::Nulo | Json::Logico(_) | Json::Numero(_))
    }
}

// ───────────── Leer ─────────────

struct Lector<'a> {
    s: &'a str,
    b: &'a [u8],
    i: usize,
}

fn es_separador(c: u8) -> bool {
    matches!(
        c,
        b' ' | b'\n' | b'\r' | b'\t' | b',' | b':' | b'{' | b'}' | b'[' | b']' | b'"'
    )
}

impl<'a> Lector<'a> {
    fn espacios(&mut self) {
        while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\n' | b'\r' | b'\t') {
            self.i += 1;
        }
    }

    fn valor(&mut self, hondo: usize) -> Option<Json> {
        if hondo > 512 {
            return None;
        }
        self.espacios();
        match *self.b.get(self.i)? {
            b'{' => {
                self.i += 1;
                let mut o = Objeto::new();
                self.espacios();
                if self.b.get(self.i) == Some(&b'}') {
                    self.i += 1;
                    return Some(Json::Objeto(o));
                }
                loop {
                    self.espacios();
                    if self.b.get(self.i) != Some(&b'"') {
                        return None;
                    }
                    let k = self.cadena()?;
                    self.espacios();
                    if self.b.get(self.i) != Some(&b':') {
                        return None;
                    }
                    self.i += 1;
                    let v = self.valor(hondo + 1)?;
                    // Como kotlinx: una clave repetida, manda la ultima.
                    o.insert(k, v);
                    self.espacios();
                    match self.b.get(self.i)? {
                        b',' => self.i += 1,
                        b'}' => {
                            self.i += 1;
                            return Some(Json::Objeto(o));
                        }
                        _ => return None,
                    }
                }
            }
            b'[' => {
                self.i += 1;
                let mut l = Vec::new();
                self.espacios();
                if self.b.get(self.i) == Some(&b']') {
                    self.i += 1;
                    return Some(Json::Lista(l));
                }
                loop {
                    l.push(self.valor(hondo + 1)?);
                    self.espacios();
                    match self.b.get(self.i)? {
                        b',' => self.i += 1,
                        b']' => {
                            self.i += 1;
                            return Some(Json::Lista(l));
                        }
                        _ => return None,
                    }
                }
            }
            b'"' => self.cadena().map(Json::Texto),
            c if es_separador(c) => None,
            _ => {
                // Literal sin comillas: kotlinx lo guarda tal cual.
                let ini = self.i;
                while self.i < self.b.len() && !es_separador(self.b[self.i]) {
                    self.i += 1;
                }
                let t = &self.s[ini..self.i];
                Some(match t {
                    "null" => Json::Nulo,
                    "true" => Json::Logico(true),
                    "false" => Json::Logico(false),
                    _ => Json::Numero(t.to_string()),
                })
            }
        }
    }

    fn hex4(&mut self) -> Option<u16> {
        let t = self.s.get(self.i..self.i + 4)?;
        let n = u16::from_str_radix(t, 16).ok()?;
        if !t.bytes().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        self.i += 4;
        Some(n)
    }

    /// Una cadena entre comillas (en `"`).
    fn cadena(&mut self) -> Option<String> {
        self.i += 1;
        let mut out = String::new();
        loop {
            let ini = self.i;
            while self.i < self.b.len() && self.b[self.i] != b'"' && self.b[self.i] != b'\\' {
                self.i += 1;
            }
            out.push_str(&self.s[ini..self.i]);
            match *self.b.get(self.i)? {
                b'"' => {
                    self.i += 1;
                    return Some(out);
                }
                _ => {
                    self.i += 1;
                    let e = *self.b.get(self.i)?;
                    self.i += 1;
                    match e {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{8}'),
                        b'f' => out.push('\u{c}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let a = self.hex4()?;
                            if (0xD800..0xDC00).contains(&a) {
                                // Par sustituto: tiene que venir el segundo.
                                if self.b.get(self.i) != Some(&b'\\')
                                    || self.b.get(self.i + 1) != Some(&b'u')
                                {
                                    return None;
                                }
                                self.i += 2;
                                let bb = self.hex4()?;
                                let c = char::decode_utf16([a, bb]).next()?.ok()?;
                                out.push(c);
                            } else {
                                out.push(char::from_u32(u32::from(a))?);
                            }
                        }
                        _ => return None,
                    }
                }
            }
        }
    }
}

/// Lee un texto JSON entero (con espacios alrededor). `None` si no es JSON
/// o si sobra algo detras.
pub fn leer(s: &str) -> Option<Json> {
    let mut l = Lector {
        s,
        b: s.as_bytes(),
        i: 0,
    };
    let v = l.valor(0)?;
    l.espacios();
    (l.i == l.b.len()).then_some(v)
}

/// Lee una linea como objeto JSON (`JsonCanonico.objeto`): `None` si no lo es.
pub fn objeto(linea: &str) -> Option<Objeto> {
    match leer(linea)? {
        Json::Objeto(o) => Some(o),
        _ => None,
    }
}

// ───────────── Escribir ─────────────

const HEX: &[u8; 16] = b"0123456789abcdef";

/// Una cadena con las comillas y los escapes canonicos.
pub fn cadena(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                let n = c as usize;
                out.push_str("\\u00");
                out.push(HEX[n >> 4] as char);
                out.push(HEX[n & 15] as char);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Las claves de un objeto en el orden canonico.
pub fn claves_ordenadas(o: &Objeto) -> Vec<&String> {
    let mut k: Vec<&String> = o.keys().collect();
    k.sort_by(|a, b| comparar_utf16(a, b));
    k
}

pub fn escribir_en(e: &Json, out: &mut String) {
    match e {
        Json::Objeto(o) => {
            out.push('{');
            for (i, k) in claves_ordenadas(o).into_iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                cadena(k, out);
                out.push(':');
                escribir_en(&o[k], out);
            }
            out.push('}');
        }
        Json::Lista(l) => {
            out.push('[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                escribir_en(x, out);
            }
            out.push(']');
        }
        Json::Nulo => out.push_str("null"),
        Json::Logico(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Numero(n) => out.push_str(n),
        Json::Texto(s) => cadena(s, out),
    }
}

/// `JsonCanonico.escribir`.
pub fn escribir(e: &Json) -> String {
    let mut s = String::new();
    escribir_en(e, &mut s);
    s
}

pub fn escribir_objeto(o: &Objeto) -> String {
    let mut s = String::new();
    escribir_en(&Json::Objeto(o.clone()), &mut s);
    s
}

// ───────────── El `resto` de un registro conocido ─────────────

/// Marca interna (nunca se escribe): este resto es parcial, solo vale
/// dentro de un objeto o lista que siga existiendo.
const PARCIAL: &str = "\u{0}parcial";
const LISTA: &str = "\u{0}lista";

/// **Lo que `original` tiene y `reescrito` no** (`JsonCanonico.diferencia`):
/// claves desconocidas a cualquier profundidad y, en listas del mismo largo,
/// elemento a elemento. `None` si no hay nada.
pub fn diferencia(original: &Json, reescrito: Option<&Json>) -> Option<Json> {
    let Some(reescrito) = reescrito else {
        return Some(original.clone());
    };
    match (original, reescrito) {
        (Json::Objeto(o), Json::Objeto(r)) => {
            let mut m = Objeto::new();
            for (k, v) in o {
                if let Some(d) = diferencia(v, r.get(k)) {
                    m.insert(k.clone(), d);
                }
            }
            if m.is_empty() {
                None
            } else {
                m.insert(PARCIAL.into(), Json::Logico(true));
                Some(Json::Objeto(m))
            }
        }
        (Json::Lista(o), Json::Lista(r)) if o.len() == r.len() => {
            let mut m = Objeto::new();
            for (i, v) in o.iter().enumerate() {
                if let Some(d) = diferencia(v, r.get(i)) {
                    m.insert(i.to_string(), d);
                }
            }
            if m.is_empty() {
                None
            } else {
                m.insert(LISTA.into(), Json::entero(o.len() as i64));
                Some(Json::Objeto(m))
            }
        }
        // El valor conocido manda: el registro se reescribe con lo del modelo.
        _ => None,
    }
}

/// `diferencia` de dos objetos, como objeto (`Registros.resto`).
pub fn resto_de(original: &Objeto, reescrito: &Objeto) -> Option<Objeto> {
    match diferencia(
        &Json::Objeto(original.clone()),
        Some(&Json::Objeto(reescrito.clone())),
    )? {
        Json::Objeto(o) => Some(o),
        _ => None,
    }
}

fn es_parcial(e: &Json) -> bool {
    matches!(e, Json::Objeto(o) if o.contains_key(PARCIAL) || o.contains_key(LISTA))
}

/// **Vuelve a poner `resto`** (de [`diferencia`]) en `base`. Lo de `base` manda.
pub fn mezclar(base: Json, resto: Option<&Json>) -> Json {
    let Some(Json::Objeto(resto)) = resto else {
        return base;
    };
    let largo = resto
        .get(LISTA)
        .and_then(Json::contenido)
        .and_then(|c| c.parse::<i32>().ok());
    if let Some(largo) = largo {
        let Json::Lista(l) = base else {
            return base;
        };
        if l.len() as i64 != i64::from(largo) {
            return Json::Lista(l);
        }
        return Json::Lista(
            l.into_iter()
                .enumerate()
                .map(|(i, v)| mezclar(v, resto.get(&i.to_string())))
                .collect(),
        );
    }
    if !resto.contains_key(PARCIAL) {
        return base;
    }
    let Json::Objeto(mut m) = base else {
        return base;
    };
    for (k, v) in resto {
        if k == PARCIAL {
            continue;
        }
        match m.remove(k) {
            Some(actual) => {
                m.insert(k.clone(), mezclar(actual, Some(v)));
            }
            None => {
                if !es_parcial(v) {
                    m.insert(k.clone(), v.clone());
                }
            }
        }
    }
    Json::Objeto(m)
}

/// [`mezclar`] sobre un objeto.
pub fn mezclar_objeto(base: Objeto, resto: Option<&Objeto>) -> Objeto {
    match resto {
        None => base,
        Some(r) => match mezclar(Json::Objeto(base), Some(&Json::Objeto(r.clone()))) {
            Json::Objeto(o) => o,
            _ => Objeto::new(),
        },
    }
}

/// Un objeto `resto` hecho a mano (`JsonCanonico.restoDe`).
pub fn resto_hecho(claves: Objeto) -> Option<Objeto> {
    if claves.is_empty() {
        return None;
    }
    let mut m = claves;
    m.insert(PARCIAL.into(), Json::Logico(true));
    Some(m)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn json_canonico_escapa_lo_justo_y_ordena_las_claves() {
        // CodecTest `json canonico escapa lo justo y ordena las claves`.
        let mut o = Objeto::new();
        o.insert("b".into(), Json::texto("a\"b\\c\nd\u{1}é/"));
        o.insert("a".into(), Json::entero(1));
        let t = escribir_objeto(&o);
        assert_eq!(t, "{\"a\":1,\"b\":\"a\\\"b\\\\c\\nd\\u0001é/\"}");
        assert_eq!(objeto(&t), Some(o));
    }

    #[test]
    fn literales_y_errores() {
        assert_eq!(leer("1.50"), Some(Json::Numero("1.50".into())));
        assert_eq!(leer(" {\"a\" : [1, true, null]} "), {
            let mut o = Objeto::new();
            o.insert(
                "a".into(),
                Json::Lista(vec![Json::entero(1), Json::Logico(true), Json::Nulo]),
            );
            Some(Json::Objeto(o))
        });
        assert_eq!(leer("{\"a\":1}x"), None);
        assert_eq!(leer("{a:1}"), None);
        assert_eq!(leer("{\"a\":1,}"), None);
        assert_eq!(leer("\"\\ud83d\\ude00\""), Some(Json::texto("😀")));
        assert_eq!(leer("\"\\ud83d\""), None);
        // Las claves por UTF-16: U+FF5E va detras de U+1F600 en bytes, delante en UTF-16.
        let mut o = Objeto::new();
        o.insert("😀".into(), Json::entero(1));
        o.insert("～".into(), Json::entero(2));
        assert_eq!(escribir_objeto(&o), "{\"😀\":1,\"～\":2}");
    }

    #[test]
    fn diferencia_y_mezcla() {
        let orig =
            objeto(r#"{"a":1,"cfg":{"x":1,"z":2},"l":[{"p":1,"q":2}],"n":{"m":1}}"#).unwrap();
        let reesc = objeto(r#"{"a":1,"cfg":{"x":1},"l":[{"p":1}]}"#).unwrap();
        let resto = resto_de(&orig, &reesc).unwrap();
        let vuelta = mezclar_objeto(reesc.clone(), Some(&resto));
        assert_eq!(vuelta, orig);
        // Sin la lista (o con otro largo), lo de dentro no resucita.
        let sin_lista = objeto(r#"{"a":1,"cfg":{"x":1}}"#).unwrap();
        let v = mezclar_objeto(sin_lista, Some(&resto));
        assert!(!v.contains_key("l"));
        assert!(v.contains_key("n"));
    }
}
