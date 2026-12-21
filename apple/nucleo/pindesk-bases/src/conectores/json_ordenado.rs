//! **JSON en el orden en que viene** (las claves de un objeto, tal cual), y
//! con lectura laxa como `Json { isLenient = true }` de Kotlin: claves y
//! valores sin comillas. Lo usan el JSON de fuera de los conectores y las
//! respuestas de la IA (`crate::ia`).

use crate::json::{Json, Objeto};

#[derive(Clone, Debug, PartialEq)]
pub enum Valor {
    Nulo,
    Logico(bool),
    Numero(String),
    Texto(String),
    /// Un valor sin comillas que no es numero, logico ni nulo (solo en la
    /// lectura laxa): `JsonPrimitive` con `isString = false` en Kotlin.
    Literal(String),
    Lista(Vec<Valor>),
    Objeto(Vec<(String, Valor)>),
}

impl Valor {
    pub fn a_json(&self) -> Json {
        match self {
            Valor::Nulo => Json::Nulo,
            Valor::Logico(b) => Json::Logico(*b),
            Valor::Numero(s) => Json::Numero(s.clone()),
            Valor::Texto(s) | Valor::Literal(s) => Json::Texto(s.clone()),
            Valor::Lista(l) => Json::Lista(l.iter().map(Valor::a_json).collect()),
            Valor::Objeto(c) => Json::Objeto(
                c.iter()
                    .map(|(k, v)| (k.clone(), v.a_json()))
                    .collect::<Objeto>(),
            ),
        }
    }
}

pub fn leer(s: &str) -> Option<Valor> {
    leer_con(s, false)
}

/// Laxo: claves y valores sin comillas (`{filas: [{a: hola}]}`).
pub fn leer_laxo(s: &str) -> Option<Valor> {
    leer_con(s, true)
}

fn leer_con(s: &str, laxo: bool) -> Option<Valor> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    let v = valor(&c, &mut i, 0, laxo)?;
    esp(&c, &mut i);
    (i == c.len()).then_some(v)
}

fn esp(c: &[char], i: &mut usize) {
    while *i < c.len() && matches!(c[*i], ' ' | '\t' | '\n' | '\r') {
        *i += 1;
    }
}

fn valor(c: &[char], i: &mut usize, hondo: usize, laxo: bool) -> Option<Valor> {
    if hondo > 200 {
        return None;
    }
    esp(c, i);
    match *c.get(*i)? {
        '{' => {
            *i += 1;
            let mut campos = Vec::new();
            esp(c, i);
            if c.get(*i) == Some(&'}') {
                *i += 1;
                return Some(Valor::Objeto(campos));
            }
            loop {
                esp(c, i);
                let k = if laxo && c.get(*i) != Some(&'"') {
                    let t = token(c, i);
                    if t.is_empty() {
                        return None;
                    }
                    t
                } else {
                    cadena(c, i)?
                };
                esp(c, i);
                if c.get(*i) != Some(&':') {
                    return None;
                }
                *i += 1;
                let v = valor(c, i, hondo + 1, laxo)?;
                match campos
                    .iter_mut()
                    .find(|(x, _): &&mut (String, Valor)| *x == k)
                {
                    Some(e) => e.1 = v,
                    None => campos.push((k, v)),
                }
                esp(c, i);
                match c.get(*i)? {
                    ',' => *i += 1,
                    '}' => {
                        *i += 1;
                        return Some(Valor::Objeto(campos));
                    }
                    _ => return None,
                }
            }
        }
        '[' => {
            *i += 1;
            let mut l = Vec::new();
            esp(c, i);
            if c.get(*i) == Some(&']') {
                *i += 1;
                return Some(Valor::Lista(l));
            }
            loop {
                l.push(valor(c, i, hondo + 1, laxo)?);
                esp(c, i);
                match c.get(*i)? {
                    ',' => *i += 1,
                    ']' => {
                        *i += 1;
                        return Some(Valor::Lista(l));
                    }
                    _ => return None,
                }
            }
        }
        '"' => cadena(c, i).map(Valor::Texto),
        _ => {
            let t = token(c, i);
            match t.as_str() {
                "null" => Some(Valor::Nulo),
                "true" => Some(Valor::Logico(true)),
                "false" => Some(Valor::Logico(false)),
                n if es_numero(n) => Some(Valor::Numero(n.to_string())),
                "" => None,
                _ if laxo => Some(Valor::Literal(t)),
                _ => None,
            }
        }
    }
}

fn token(c: &[char], i: &mut usize) -> String {
    let ini = *i;
    while *i < c.len() && !matches!(c[*i], ' ' | '\t' | '\n' | '\r' | ',' | ']' | '}' | ':') {
        *i += 1;
    }
    c[ini..*i].iter().collect()
}

fn es_numero(n: &str) -> bool {
    let b = n.as_bytes();
    let mut i = 0;
    if b.first() == Some(&b'-') {
        i += 1;
    }
    let ini = i;
    while i < b.len() && b[i].is_ascii_digit() {
        i += 1;
    }
    if i == ini {
        return false;
    }
    if i < b.len() && b[i] == b'.' {
        i += 1;
        let f = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == f {
            return false;
        }
    }
    if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
        i += 1;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            i += 1;
        }
        let f = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        if i == f {
            return false;
        }
    }
    i == b.len()
}

fn cadena(c: &[char], i: &mut usize) -> Option<String> {
    if c.get(*i) != Some(&'"') {
        return None;
    }
    *i += 1;
    let mut s = String::new();
    loop {
        let ch = *c.get(*i)?;
        *i += 1;
        match ch {
            '"' => return Some(s),
            '\\' => {
                let e = *c.get(*i)?;
                *i += 1;
                match e {
                    '"' => s.push('"'),
                    '\\' => s.push('\\'),
                    '/' => s.push('/'),
                    'b' => s.push('\u{8}'),
                    'f' => s.push('\u{c}'),
                    'n' => s.push('\n'),
                    'r' => s.push('\r'),
                    't' => s.push('\t'),
                    'u' => {
                        let mut u = hex4(c, i)?;
                        if (0xD800..0xDC00).contains(&u)
                            && c.get(*i) == Some(&'\\')
                            && c.get(*i + 1) == Some(&'u')
                        {
                            let mut j = *i + 2;
                            if let Some(b) = hex4(c, &mut j)
                                && (0xDC00..0xE000).contains(&b)
                            {
                                u = 0x10000 + ((u - 0xD800) << 10) + (b - 0xDC00);
                                *i = j;
                            }
                        }
                        s.push(char::from_u32(u).unwrap_or('\u{FFFD}'));
                    }
                    _ => return None,
                }
            }
            otro => s.push(otro),
        }
    }
}

fn hex4(c: &[char], i: &mut usize) -> Option<u32> {
    let t: String = c.get(*i..*i + 4)?.iter().collect();
    *i += 4;
    u32::from_str_radix(&t, 16).ok()
}
