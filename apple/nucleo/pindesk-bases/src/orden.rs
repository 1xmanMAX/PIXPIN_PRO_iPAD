//! **Orden fraccionario** (§4.4, `OrdenFraccionario.kt`): claves en base 62
//! (`0-9A-Za-z`) que se leen como la parte decimal de un numero (`"V"` =
//! 0,V). Entre dos claves siempre cabe otra. Ninguna clave acaba en `0`.
//! Es la misma cuenta que en Android, paso a paso (ver `notas-pt1.md` §3).

use crate::modelo::Orden;

pub const DIGITOS: &str = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const BASE: usize = 62;

/// Por encima de este largo se renumera el documento entero.
pub const LARGO_MAXIMO: usize = 32;

/// La primera clave de un documento vacio.
pub fn primera() -> Orden {
    Orden::new("V")
}

fn valor(c: u8) -> Option<usize> {
    DIGITOS.bytes().position(|d| d == c)
}

fn digito(i: usize) -> char {
    DIGITOS.as_bytes()[i] as char
}

pub fn es_valida(clave: &str) -> bool {
    !clave.is_empty() && clave.bytes().all(|c| valor(c).is_some()) && !clave.ends_with('0')
}

pub fn necesita_renumerar(clave: &Orden) -> bool {
    clave.0.encode_utf16().count() > LARGO_MAXIMO
}

/// Una clave estrictamente entre `a` y `b` (nula = sin limite). Exige `a < b`.
///
/// # Panics
/// Si no hay hueco (como `entre` en Android); usa [`entre_o_nula`].
pub fn entre(a: Option<&Orden>, b: Option<&Orden>) -> Orden {
    entre_o_nula(a, b).unwrap_or_else(|| panic!("no hay hueco entre {a:?} y {b:?}"))
}

pub fn entre_o_nula(a: Option<&Orden>, b: Option<&Orden>) -> Option<Orden> {
    let sa = a.map_or("", |o| o.0.as_str());
    let sb = b.map(|o| o.0.as_str());
    if sa.bytes().any(|c| valor(c).is_none())
        || sb.is_some_and(|s| s.bytes().any(|c| valor(c).is_none()))
    {
        return None;
    }
    if let Some(sb) = sb {
        if sa >= sb {
            return None;
        }
        // Nada por debajo de 0,000…
        if sb.trim_end_matches('0').is_empty() {
            return None;
        }
    }
    let Some(sb) = sb else {
        return Some(Orden::new(if sa.is_empty() {
            "V".to_string()
        } else {
            mas(sa)
        }));
    };
    if sa.is_empty() && !sb.ends_with('0') {
        return Some(Orden::new(menos(sb)));
    }
    Some(Orden::new(medio(sa, Some(sb))))
}

/// La clave mas corta mayor que `s`.
fn mas(s: &str) -> String {
    let b = s.as_bytes();
    if b[0] != b'z' {
        digito(valor(b[0]).unwrap_or(0) + 1).to_string()
    } else if s.len() > 1 {
        format!("z{}", mas(&s[1..]))
    } else {
        "z1".to_string()
    }
}

/// Una clave corta menor que `s` (que no acaba en «0»).
fn menos(s: &str) -> String {
    let b = s.as_bytes();
    let v = valor(b[0]).unwrap_or(0);
    if v > 1 {
        digito(v - 1).to_string()
    } else if b[0] == b'1' {
        if s.len() > 1 {
            "1".to_string()
        } else {
            "0z".to_string()
        }
    } else {
        format!("0{}", menos(&s[1..]))
    }
}

/// Digito medio con prefijo comun.
fn medio(a: &str, b: Option<&str>) -> String {
    if let Some(b) = b {
        let (ab, bb) = (a.as_bytes(), b.as_bytes());
        let mut n = 0;
        while n < bb.len() && (if n < ab.len() { ab[n] } else { b'0' }) == bb[n] {
            n += 1;
        }
        if n > 0 {
            let resto_a = if n < a.len() { &a[n..] } else { "" };
            return format!("{}{}", &b[..n], medio(resto_a, Some(&b[n..])));
        }
    }
    let da = a.bytes().next().and_then(valor).unwrap_or(0);
    let db = match b {
        Some(b) => b.bytes().next().and_then(valor).unwrap_or(0),
        None => BASE,
    };
    if db - da > 1 {
        return digito((da + db).div_ceil(2)).to_string();
    }
    match b {
        Some(b) if b.len() > 1 => b[..1].to_string(),
        _ => format!(
            "{}{}",
            digito(da),
            medio(if a.len() > 1 { &a[1..] } else { "" }, None)
        ),
    }
}

/// Detras de todas.
pub fn despues(a: Option<&Orden>) -> Orden {
    entre(a, None)
}

/// Delante de todas.
pub fn antes(b: Option<&Orden>) -> Orden {
    match b {
        None => primera(),
        Some(b) => entre(None, Some(b)),
    }
}

/// `n` claves crecientes entre `a` y `b`, repartidas para que sean cortas.
pub fn varias(a: Option<&Orden>, b: Option<&Orden>, n: usize) -> Vec<Orden> {
    if n == 0 {
        return Vec::new();
    }
    let m = entre(a, b);
    let izq = (n - 1) / 2;
    let mut v = varias(a, Some(&m), izq);
    v.push(m.clone());
    v.extend(varias(Some(&m), b, n - 1 - izq));
    v
}

/// Claves nuevas para `n` elementos desde cero.
pub fn renumerar(n: usize) -> Vec<Orden> {
    varias(None, None, n)
}
