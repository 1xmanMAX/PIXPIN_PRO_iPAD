//! **Normalizacion de texto del motor de consultas** (`Normal.kt`; §3,
//! §6.1, §6.4): sin tildes ni mayusculas (la de `Mensajes.buscar`,
//! [`sin_acentos`]), orden natural y tolerancia a erratas (la regla de
//! `BuscadorDeAjustes`: distancia de edicion con las letras bailadas
//! contando como una, solo en palabras de 5 caracteres o mas).
//!
//! Las longitudes se cuentan en caracteres (en Android, unidades UTF-16:
//! solo difiere fuera del plano basico).

use std::cmp::Ordering;
use std::ops::Range;

use crate::conversion::sin_acentos;

/// Palabras de 5 caracteres o mas admiten una errata (§6.4).
pub const ERRATA_DESDE: usize = 5;

/// Para comparar: sin espacios en los extremos, en minusculas y sin tildes.
pub fn texto(s: &str) -> String {
    sin_acentos(s.trim())
}

/// TELEFONO compara solo los digitos (§6.1).
pub fn digitos(s: &str) -> String {
    s.chars().filter(char::is_ascii_digit).collect()
}

/// Letra o cifra (`Char.isLetterOrDigit`).
pub fn es_de_palabra(c: char) -> bool {
    c.is_alphanumeric()
}

/// Las palabras de una busqueda: normalizadas, de 2 caracteres o mas
/// (§6.4), sin repetir y en su orden.
pub fn palabras(s: Option<&str>) -> Vec<String> {
    let Some(s) = s.filter(|s| !s.trim().is_empty()) else {
        return Vec::new();
    };
    let n = sin_acentos(s);
    let mut r: Vec<String> = Vec::new();
    for (d, h) in tramos(&n) {
        let w = &n[d..h];
        if w.chars().count() >= 2 && !r.iter().any(|x| x == w) {
            r.push(w.to_string());
        }
    }
    r
}

/// Los tramos (en bytes) de las palabras de un texto: trozos de letras y
/// cifras.
pub fn tramos(n: &str) -> Vec<(usize, usize)> {
    let mut r = Vec::new();
    let mut desde: Option<usize> = None;
    for (i, c) in n.char_indices() {
        match (es_de_palabra(c), desde) {
            (true, None) => desde = Some(i),
            (false, Some(d)) => {
                r.push((d, i));
                desde = None;
            }
            _ => {}
        }
    }
    if let Some(d) = desde {
        r.push((d, n.len()));
    }
    r
}

/// Recorre las palabras de un texto ya normalizado hasta que `f` diga que si.
pub fn cada_palabra(n: &str, mut f: impl FnMut(&str) -> bool) -> bool {
    let mut desde: Option<usize> = None;
    for (i, c) in n.char_indices() {
        match (es_de_palabra(c), desde) {
            (true, None) => desde = Some(i),
            (false, Some(d)) => {
                if f(&n[d..i]) {
                    return true;
                }
                desde = None;
            }
            _ => {}
        }
    }
    match desde {
        Some(d) => f(&n[d..]),
        None => false,
    }
}

/// ¿Alguna palabra de `n` (normalizado) empieza por `q`? Busca `q` al
/// principio de palabra sin trocear.
pub fn empieza_palabra(n: &str, q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    let mut desde = 0;
    while let Some(k) = n[desde..].find(q) {
        let i = desde + k;
        if n[..i].chars().next_back().is_none_or(|c| !es_de_palabra(c)) {
            return true;
        }
        desde = i + n[i..].chars().next().map_or(1, char::len_utf8);
    }
    false
}

/// ¿La palabra buscada `q` casa con la palabra `p`? Por el principio
/// («plan» encuentra «planos») o, si `q` tiene 5 caracteres o mas, con una
/// errata (letra de mas, de menos, cambiada o dos letras bailadas), tambien
/// por el principio.
pub fn casa(q: &str, p: &str) -> bool {
    if p.starts_with(q) {
        return true;
    }
    let qc: Vec<char> = q.chars().collect();
    if qc.len() < ERRATA_DESDE {
        return false;
    }
    let pc: Vec<char> = p.chars().collect();
    if distancia(&qc, &pc, 1) <= 1 {
        return true;
    }
    pc.len() > qc.len() && distancia(&qc, &pc[..qc.len()], 1) <= 1
}

/// Distancia de edicion (Damerau restringida) entre `a` y `b`, hasta
/// `tope`; si la supera, `tope + 1`.
pub fn distancia(a: &[char], b: &[char], tope: usize) -> usize {
    if a.len().abs_diff(b.len()) > tope {
        return tope + 1;
    }
    let mut antes_de_antes = vec![0usize; b.len() + 1];
    let mut antes: Vec<usize> = (0..=b.len()).collect();
    let mut ahora = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        ahora[0] = i;
        let mut minimo = i;
        for j in 1..=b.len() {
            let igual = usize::from(a[i - 1] != b[j - 1]);
            let mut v = (antes[j] + 1)
                .min(ahora[j - 1] + 1)
                .min(antes[j - 1] + igual);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                v = v.min(antes_de_antes[j - 2] + 1);
            }
            ahora[j] = v;
            minimo = minimo.min(v);
        }
        if minimo > tope {
            return tope + 1;
        }
        std::mem::swap(&mut antes_de_antes, &mut antes);
        std::mem::swap(&mut antes, &mut ahora);
    }
    antes[b.len()]
}

fn unidad(c: char) -> u32 {
    // Comparar como Java (unidades UTF-16): fuera del plano basico, el
    // sustituto alto (0xD800…) va antes que 0xE000…0xFFFF.
    let u = c as u32;
    if u > 0xFFFF { 0xD800 } else { u }
}

/// **Orden natural** sobre textos **ya normalizados**: las cifras se
/// comparan por su valor («a-9» < «a-10»); con el mismo valor y distintos
/// ceros a la izquierda se sigue comparando.
pub fn natural(x: &str, y: &str) -> Ordering {
    let mut a = x.chars().peekable();
    let mut b = y.chars().peekable();
    while let (Some(&ci), Some(&cj)) = (a.peek(), b.peek()) {
        if ci.is_ascii_digit() && cj.is_ascii_digit() {
            let corre = |it: &mut std::iter::Peekable<std::str::Chars>| {
                while it.peek() == Some(&'0') {
                    it.next();
                }
                let mut s = String::new();
                while let Some(&c) = it.peek() {
                    if !c.is_ascii_digit() {
                        break;
                    }
                    s.push(c);
                    it.next();
                }
                s
            };
            let da = corre(&mut a);
            let db = corre(&mut b);
            let k = da.len().cmp(&db.len()).then_with(|| da.cmp(&db));
            if k != Ordering::Equal {
                return k;
            }
        } else {
            if ci != cj {
                return unidad(ci)
                    .cmp(&unidad(cj))
                    .then((ci as u32).cmp(&(cj as u32)));
            }
            a.next();
            b.next();
        }
    }
    a.count().cmp(&b.count())
}

/// **Resaltado** (§6.4): los tramos de `texto` (sin normalizar; en bytes)
/// donde empieza una palabra que casa con alguna de las palabras de
/// `busqueda`.
pub fn coincidencias(texto: &str, busqueda: Option<&str>) -> Vec<Range<usize>> {
    let qs = palabras(busqueda);
    if qs.is_empty() || texto.is_empty() {
        return Vec::new();
    }
    let orig: Vec<(usize, char)> = texto.char_indices().collect();
    let norm: Vec<char> = sin_acentos(texto).chars().collect();
    if norm.len() != orig.len() {
        return Vec::new();
    }
    let byte = |i: usize| orig.get(i).map_or(texto.len(), |x| x.0);
    let mut r = Vec::new();
    let mut i = 0;
    while i < norm.len() {
        while i < norm.len() && !es_de_palabra(norm[i]) {
            i += 1;
        }
        let d = i;
        while i < norm.len() && es_de_palabra(norm[i]) {
            i += 1;
        }
        if i == d {
            continue;
        }
        let p: String = norm[d..i].iter().collect();
        for q in &qs {
            if casa(q, &p) {
                let lq = q.chars().count();
                let largo = if p.starts_with(q.as_str()) {
                    lq
                } else {
                    lq.min(i - d)
                };
                r.push(byte(d)..byte(d + largo));
                break;
            }
        }
    }
    r
}

/// Un fragmento de `texto` de unos `largo` caracteres alrededor de la
/// primera coincidencia (o nada si no la hay).
pub fn fragmento(texto: &str, busqueda: Option<&str>, largo: usize) -> Option<String> {
    let c = coincidencias(texto, busqueda).into_iter().next()?;
    let cs: Vec<char> = texto.chars().collect();
    let pos = |b: usize| texto[..b].chars().count();
    let (primero, ultimo) = (pos(c.start), pos(c.end) - 1);
    let mut desde = primero.saturating_sub(largo / 3);
    // Sin cortar palabras: se empieza en la siguiente palabra entera y se
    // acaba en la ultima que quepa.
    if desde > 0 && es_de_palabra(cs[desde - 1]) {
        while desde < primero && es_de_palabra(cs[desde]) {
            desde += 1;
        }
    }
    while desde < primero && !es_de_palabra(cs[desde]) {
        desde += 1;
    }
    let mut hasta = (desde + largo).min(cs.len()).max(ultimo + 1);
    if hasta < cs.len() && es_de_palabra(cs[hasta]) {
        let mut h = hasta;
        while h > ultimo + 1 && es_de_palabra(cs[h - 1]) {
            h -= 1;
        }
        if h > ultimo + 1 {
            hasta = h;
        }
    }
    let pre = if desde > 0 { "…" } else { "" };
    let pos = if hasta < cs.len() { "…" } else { "" };
    let medio: String = cs[desde..hasta].iter().collect();
    Some(format!("{pre}{}{pos}", medio.trim()))
}
