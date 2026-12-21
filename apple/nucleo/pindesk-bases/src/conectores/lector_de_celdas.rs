//! **Como se lee una celda importada** (`LectorDeCeldas.kt`, §8.4), con las
//! decisiones que se toman **por columna** y no por celda:
//! - `decimal`: «1.234» es mil doscientos treinta y cuatro en espanol y uno
//!   coma dos en ingles; se decide mirando toda la columna (si alguna celda
//!   solo cuadra de una forma, manda esa) y, si no, por el idioma;
//! - `orden_fecha`: «03/04/2026» es 3 de abril (dia primero) o 4 de marzo
//!   (mes primero); igual: un primer numero > 12 es dia primero, un segundo
//!   > 12 es mes primero, y si no, el idioma.
//!
//! Las fechas aceptan ISO (con `T` o espacio, segundos, milisegundos y `Z`
//! u offset), `d/m/a` con `/`, `-` o `.`, anio de 2 cifras (`< 70` → 20xx),
//! hora `HH:mm(:ss)` con `a. m./p. m.`/`AM/PM`, meses en espanol e ingles
//! («8 dic 2026», «8 de diciembre de 2026», «Dec 8, 2026», «8-Dec-2026») y
//! el dia de la semana delante. Sin `regex`: cada patron va a mano.

use crate::conversion::{LectorDeTexto, sin_acentos};
use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::validacion::CIFRAS_MAX;

use super::{es_espacio_java, largo};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrdenFecha {
    DiaMes,
    MesDia,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LectorDeCeldas {
    pub decimal: char,
    pub orden_fecha: OrdenFecha,
}

impl Default for LectorDeCeldas {
    fn default() -> Self {
        LectorDeCeldas {
            decimal: ',',
            orden_fecha: OrdenFecha::DiaMes,
        }
    }
}

const MESES_ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const MESES_EN: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// El mes de un nombre (completo o de tres letras, en espanol o ingles).
pub fn mes(n: &str) -> Option<u32> {
    for lista in [MESES_ES, MESES_EN] {
        for (i, m) in lista.iter().enumerate() {
            if *m == n || m.chars().take(3).collect::<String>() == n {
                return Some(i as u32 + 1);
            }
        }
    }
    matches!(n, "sept" | "setiembre" | "set").then_some(9)
}

const MONEDAS: [&str; 7] = ["EUR", "USD", "GBP", "MXN", "ARS", "COP", "CLP"];

fn es_de_palabra(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// Quita `[€$£¥₹]` y los codigos de moneda como palabra suelta.
fn sin_moneda(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut out = String::with_capacity(t.len());
    let mut i = 0;
    'fuera: while i < c.len() {
        if matches!(c[i], '€' | '$' | '£' | '¥' | '₹') {
            i += 1;
            continue;
        }
        let antes_ok = i == 0 || !es_de_palabra(c[i - 1]);
        if antes_ok && i + 3 <= c.len() {
            let trozo: String = c[i..i + 3].iter().collect::<String>().to_ascii_uppercase();
            let despues_ok = i + 3 == c.len() || !es_de_palabra(c[i + 3]);
            if despues_ok && MONEDAS.contains(&trozo.as_str()) {
                i += 3;
                continue 'fuera;
            }
        }
        out.push(c[i]);
        i += 1;
    }
    out
}

fn cifras(c: &[char], i: usize, min: usize, max: usize) -> Option<(u32, usize)> {
    let mut j = i;
    while j < c.len() && j - i < max && c[j].is_ascii_digit() {
        j += 1;
    }
    if j - i < min {
        return None;
    }
    let s: String = c[i..j].iter().collect();
    s.parse().ok().map(|n| (n, j))
}

/// `^[+-]?\d{1,3}( \d{3})+([.,]\d+)?$`
fn miles_con_espacio(t: &str) -> bool {
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    if i < c.len() && (c[i] == '+' || c[i] == '-') {
        i += 1;
    }
    let Some((_, j)) = cifras(&c, i, 1, 3) else {
        return false;
    };
    i = j;
    let mut grupos = 0;
    while i + 4 <= c.len() && c[i] == ' ' && c[i + 1..i + 4].iter().all(char::is_ascii_digit) {
        i += 4;
        grupos += 1;
    }
    if grupos == 0 {
        return false;
    }
    if i < c.len() && (c[i] == '.' || c[i] == ',') {
        let ini = i + 1;
        i = ini;
        while i < c.len() && c[i].is_ascii_digit() {
            i += 1;
        }
        if i == ini {
            return false;
        }
    }
    i == c.len()
}

/// `^\d{1,3}(<m>\d{3})+$`
fn grupos_de_miles(t: &str, m: char) -> bool {
    let c: Vec<char> = t.chars().collect();
    let Some((_, mut i)) = cifras(&c, 0, 1, 3) else {
        return false;
    };
    let mut grupos = 0;
    while i + 4 <= c.len() && c[i] == m && c[i + 1..i + 4].iter().all(char::is_ascii_digit) {
        i += 4;
        grupos += 1;
    }
    grupos > 0 && i == c.len()
}

/// Cifras significativas de un decimal canonico (`precision` de Java).
fn precision(d: &Decimal) -> u32 {
    let c = d.coeficiente().unsigned_abs();
    if c == 0 {
        1
    } else {
        c.to_string().len() as u32
    }
}

impl LectorDeCeldas {
    pub fn nuevo(decimal: char, orden_fecha: OrdenFecha) -> LectorDeCeldas {
        LectorDeCeldas {
            decimal,
            orden_fecha,
        }
    }

    // ─────────────── Numeros ───────────────

    pub fn numero(&self, s: &str) -> Option<Decimal> {
        let mut t = s.trim().to_string();
        if t.is_empty() {
            return None;
        }
        let mut negativo = false;
        if t.starts_with('(') && t.ends_with(')') && t.len() >= 2 {
            negativo = true;
            t = t[1..t.len() - 1].trim().to_string();
        }
        // Un espacio normal entre cifras es un telefono o un codigo, no un numero.
        let c: Vec<char> = t.chars().collect();
        if c.windows(3)
            .any(|w| w[0].is_ascii_digit() && w[1] == ' ' && w[2].is_ascii_digit())
        {
            return None;
        }
        t = t.replace(['\u{a0}', '\u{202f}'], " ").replace('−', "-");
        let pct = t.ends_with('%');
        if pct {
            t.pop();
            t = t.trim().to_string();
        }
        t = sin_moneda(&t).trim().to_string();
        // Espacio de miles solo el no separable (ya pasado a « ») entre grupos de tres.
        if t.contains(' ') {
            if !miles_con_espacio(&t) {
                return None;
            }
            t = t.replace(' ', "");
        }
        t = t.replace('\'', "");
        if let Some(r) = t.strip_prefix('+') {
            t = r.to_string();
        }
        if let Some(r) = t.strip_prefix('-') {
            negativo = !negativo;
            t = r.to_string();
        }
        let primera = t.chars().next()?;
        if !primera.is_numeric() && primera != self.decimal {
            return None;
        }
        if !t
            .chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
        {
            return None;
        }
        let miles = if self.decimal == ',' { '.' } else { ',' };
        // Ceros a la izquierda («007», «08001»): es un codigo, no un numero.
        let b = t.as_bytes();
        if b.len() > 1 && b[0] == b'0' && b[1].is_ascii_digit() {
            return None;
        }
        let partes: Vec<&str> = t.split(self.decimal).collect();
        if partes.len() > 2 {
            return None;
        }
        let entera = partes[0];
        if entera.contains(miles) && !grupos_de_miles(entera, miles) {
            return None;
        }
        if partes.len() == 2 && (partes[1].is_empty() || partes[1].contains(miles)) {
            return None;
        }
        let mut normal = entera.replace(miles, "");
        if partes.len() == 2 {
            normal.push('.');
            normal.push_str(partes[1]);
        }
        if normal.is_empty() || normal == "." {
            return None;
        }
        let mut n = Decimal::leer(&normal)?;
        if negativo {
            n = n.neg();
        }
        if pct {
            n = n.mover_punto_izquierda(2);
        }
        let n = n.canonico();
        (precision(&n) <= CIFRAS_MAX).then_some(n)
    }

    // ─────────────── Fechas ───────────────

    pub fn fecha(&self, s: &str) -> Option<Instante> {
        let t0 = s.trim();
        if t0.is_empty() || largo(t0) > 60 {
            return None;
        }
        if let Some(i) = iso(t0) {
            return Some(i);
        }
        let t = quitar_dia_de_semana(&espacios_simples(&sin_acentos(t0)));
        let c: Vec<char> = t.chars().collect();
        let mut hora = None;
        let mut fin = c.len();
        for i in 0..c.len() {
            if let Some((h, mi, se, ampm)) = hora_desde(&c, i) {
                let mut h = h;
                match ampm {
                    Some('p') if h < 12 => h += 12,
                    Some('a') if h == 12 => h = 0,
                    _ => {}
                }
                if h > 23 || mi > 59 || se > 59 {
                    return None;
                }
                hora = Hora::nueva(h, mi, se);
                fin = i;
                break;
            }
        }
        let resto: String = c[..fin].iter().collect();
        let resto = resto.trim().trim_end_matches(',');
        let d = self.solo_fecha(resto)?;
        Some(Instante {
            fecha: d,
            hora,
            zona: None,
        })
    }

    /// Una fecha o un rango (`a/b` en ISO, `a → b`, `a – b`, `a - b`).
    pub fn fecha_o_rango(&self, s: &str) -> Option<(Instante, Option<Instante>)> {
        if let Some(f) = self.fecha(s) {
            return Some((f, None));
        }
        for sep in [" → ", " – ", " — ", "/", " - "] {
            let Some(i) = s.find(sep) else { continue };
            if i == 0 {
                continue;
            }
            let Some(a) = self.fecha(&s[..i]) else {
                continue;
            };
            let Some(b) = self.fecha(&s[i + sep.len()..]) else {
                continue;
            };
            return Some((a, Some(b)));
        }
        None
    }

    fn solo_fecha(&self, t: &str) -> Option<Dia> {
        let c: Vec<char> = t.chars().collect();
        let es_sep = |x: char| matches!(x, '/' | '.' | '-');
        // ^(\d{4})[/.\-](\d{1,2})[/.\-](\d{1,2})$
        if let Some((a, i)) = cifras(&c, 0, 4, 4)
            && i < c.len()
            && es_sep(c[i])
            && let Some((m, j)) = cifras(&c, i + 1, 1, 2)
            && j < c.len()
            && es_sep(c[j])
            && let Some((d, k)) = cifras(&c, j + 1, 1, 2)
            && k == c.len()
        {
            return Dia::nuevo(a as i32, m, d);
        }
        // ^(\d{1,2})([/.\-])(\d{1,2})\2(\d{2}|\d{4})$
        if let Some((x, i)) = cifras(&c, 0, 1, 2)
            && i < c.len()
            && es_sep(c[i])
            && let Some((y, j)) = cifras(&c, i + 1, 1, 2)
            && j < c.len()
            && c[j] == c[i]
            && let Some((_, k)) = cifras(&c, j + 1, 2, 4)
            && k == c.len()
            && (k - j - 1 == 2 || k - j - 1 == 4)
        {
            let anio = anio(&c[j + 1..k].iter().collect::<String>());
            let (dia, mes) = match self.orden_fecha {
                OrdenFecha::DiaMes => (x, y),
                OrdenFecha::MesDia => (y, x),
            };
            return Dia::nuevo(anio, mes, dia);
        }
        // ^(\d{1,2})(?: de |[ \-])([a-z]+)\.?(?: de |[ \-])(\d{4}|\d{2})$
        if let Some((d, i)) = cifras(&c, 0, 1, 2) {
            for tras in separadores_de_mes(&c, i) {
                let mut j = tras;
                while j < c.len() && c[j].is_ascii_lowercase() {
                    j += 1;
                }
                if j == tras {
                    continue;
                }
                let nombre: String = c[tras..j].iter().collect();
                let mut k = j;
                if k < c.len() && c[k] == '.' {
                    k += 1;
                }
                for y0 in separadores_de_mes(&c, k) {
                    let n = c.len() - y0;
                    if (n == 4 || n == 2) && c[y0..].iter().all(char::is_ascii_digit) {
                        let m = mes(&nombre)?;
                        return Dia::nuevo(anio(&c[y0..].iter().collect::<String>()), m, d);
                    }
                }
            }
        }
        // ^([a-z]+)\.? (\d{1,2})(?:st|nd|rd|th)?,? (\d{4})$
        let mut i = 0;
        while i < c.len() && c[i].is_ascii_lowercase() {
            i += 1;
        }
        if i > 0 {
            let nombre: String = c[..i].iter().collect();
            let mut j = i;
            if j < c.len() && c[j] == '.' {
                j += 1;
            }
            if j < c.len()
                && c[j] == ' '
                && let Some((d, mut k)) = cifras(&c, j + 1, 1, 2)
            {
                if k + 2 <= c.len() {
                    let suf: String = c[k..k + 2].iter().collect();
                    if matches!(suf.as_str(), "st" | "nd" | "rd" | "th") {
                        k += 2;
                    }
                }
                if k < c.len() && c[k] == ',' {
                    k += 1;
                }
                if k < c.len()
                    && c[k] == ' '
                    && let Some((a, f)) = cifras(&c, k + 1, 4, 4)
                    && f == c.len()
                {
                    let m = mes(&nombre)?;
                    return Dia::nuevo(a as i32, m, d);
                }
            }
        }
        None
    }

    // ─────────────── Lo demas ───────────────

    pub fn si_no(&self, s: &str) -> Option<bool> {
        match s.trim() {
            "☑" | "☒" | "■" => Some(true),
            "☐" | "□" => Some(false),
            _ => LectorDeTexto::si_no(s),
        }
    }

    pub fn es_url(&self, s: &str) -> bool {
        es_url(s)
    }

    pub fn es_correo(&self, s: &str) -> bool {
        es_correo(s)
    }

    /// El lector que mejor cuadra con `muestras` (las celdas no vacias de
    /// una columna). `decimal`/`orden`: los del idioma por defecto.
    pub fn para_columna<S: AsRef<str>>(
        muestras: &[S],
        decimal: char,
        orden: OrdenFecha,
    ) -> LectorDeCeldas {
        let coma = LectorDeCeldas::nuevo(',', orden);
        let punto = LectorDeCeldas::nuevo('.', orden);
        let con_coma = muestras
            .iter()
            .filter(|s| coma.numero(s.as_ref()).is_some())
            .count();
        let con_punto = muestras
            .iter()
            .filter(|s| punto.numero(s.as_ref()).is_some())
            .count();
        let decimal = match con_coma.cmp(&con_punto) {
            std::cmp::Ordering::Greater => ',',
            std::cmp::Ordering::Less => '.',
            std::cmp::Ordering::Equal => decimal,
        };
        let (mut dia_primero, mut mes_primero) = (0, 0);
        for s in muestras {
            let Some((a, b)) = dos_numeros_de_fecha(s.as_ref()) else {
                continue;
            };
            if a > 12 && b <= 12 {
                dia_primero += 1;
            }
            if b > 12 && a <= 12 {
                mes_primero += 1;
            }
        }
        let orden = match dia_primero.cmp(&mes_primero) {
            std::cmp::Ordering::Greater => OrdenFecha::DiaMes,
            std::cmp::Ordering::Less => OrdenFecha::MesDia,
            std::cmp::Ordering::Equal => orden,
        };
        LectorDeCeldas::nuevo(decimal, orden)
    }
}

/// `^(https?://|www\.)[^\s]+\.[^\s]+$`, sin mayusculas, sobre el texto recortado.
pub fn es_url(s: &str) -> bool {
    let t = s.trim();
    let bajo = t.to_lowercase();
    let resto = ["https://", "http://", "www."]
        .iter()
        .find_map(|p| bajo.starts_with(p).then(|| &t[p.len()..]));
    let Some(resto) = resto else { return false };
    if resto.chars().any(es_espacio_java) {
        return false;
    }
    let c: Vec<char> = resto.chars().collect();
    c.len() >= 3 && c[1..c.len() - 1].contains(&'.')
}

/// `^[^\s@]+@[^\s@]+\.[^\s@]+$` sobre el texto recortado.
pub fn es_correo(s: &str) -> bool {
    let t = s.trim();
    if t.chars().any(es_espacio_java) {
        return false;
    }
    let mut partes = t.split('@');
    let (Some(local), Some(dominio), None) = (partes.next(), partes.next(), partes.next()) else {
        return false;
    };
    let c: Vec<char> = dominio.chars().collect();
    !local.is_empty() && c.len() >= 3 && c[1..c.len() - 1].contains(&'.')
}

fn anio(s: &str) -> i32 {
    let n: i32 = s.parse().unwrap_or(0);
    if s.len() == 2 {
        if n < 70 { 2000 + n } else { 1900 + n }
    } else {
        n
    }
}

/// Las posiciones tras `(?: de |[ \-])` en `i`, en el orden del patron.
fn separadores_de_mes(c: &[char], i: usize) -> Vec<usize> {
    let mut r = Vec::new();
    if c.len() >= i + 4 && c[i..i + 4] == [' ', 'd', 'e', ' '] {
        r.push(i + 4);
    }
    if i < c.len() && (c[i] == ' ' || c[i] == '-') {
        r.push(i + 1);
    }
    r
}

/// `^\s*(\d{1,2})[/.\-](\d{1,2})[/.\-]\d{2,4}`
fn dos_numeros_de_fecha(s: &str) -> Option<(u32, u32)> {
    let c: Vec<char> = s.chars().collect();
    let mut i = 0;
    while i < c.len() && es_espacio_java(c[i]) {
        i += 1;
    }
    let es_sep = |x: char| matches!(x, '/' | '.' | '-');
    let (a, j) = cifras(&c, i, 1, 2)?;
    if j >= c.len() || !es_sep(c[j]) {
        return None;
    }
    let (b, k) = cifras(&c, j + 1, 1, 2)?;
    if k >= c.len() || !es_sep(c[k]) {
        return None;
    }
    cifras(&c, k + 1, 2, 4)?;
    Some((a, b))
}

/// `\s+` → « ».
fn espacios_simples(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut antes = false;
    for c in s.chars() {
        if es_espacio_java(c) {
            if !antes {
                out.push(' ');
            }
            antes = true;
        } else {
            out.push(c);
            antes = false;
        }
    }
    out
}

/// `^([a-z]+)\.?,? (?=\d)` fuera, salvo que sea un mes («dec 8, 2026»).
fn quitar_dia_de_semana(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() && c[i].is_ascii_lowercase() {
        i += 1;
    }
    if i == 0 {
        return t.to_string();
    }
    let nombre: String = c[..i].iter().collect();
    let mut j = i;
    if j < c.len() && c[j] == '.' {
        j += 1;
    }
    if j < c.len() && c[j] == ',' {
        j += 1;
    }
    if j + 1 < c.len() && c[j] == ' ' && c[j + 1].is_ascii_digit() && mes(&nombre).is_none() {
        return c[j + 1..].iter().collect();
    }
    t.to_string()
}

/// `(?:,? |t)(\d{1,2}):(\d{2})(?::(\d{2}))?(?: ?([ap])\.? ?m\.?)?$` desde `i`.
fn hora_desde(c: &[char], i: usize) -> Option<(u32, u32, u32, Option<char>)> {
    let mut j = i;
    match c.get(j)? {
        ',' => {
            j += 1;
            if c.get(j) != Some(&' ') {
                return None;
            }
            j += 1;
        }
        ' ' | 't' => j += 1,
        _ => return None,
    }
    let (h, k) = cifras(c, j, 1, 2)?;
    if c.get(k) != Some(&':') {
        return None;
    }
    let (mi, mut k) = cifras(c, k + 1, 2, 2)?;
    let mut se = 0;
    if c.get(k) == Some(&':')
        && let Some((s, f)) = cifras(c, k + 1, 2, 2)
    {
        se = s;
        k = f;
    }
    let mut ampm = None;
    if k < c.len() {
        let mut m = k;
        if c[m] == ' ' {
            m += 1;
        }
        let x = *c.get(m)?;
        if x != 'a' && x != 'p' {
            return None;
        }
        m += 1;
        if c.get(m) == Some(&'.') {
            m += 1;
        }
        if c.get(m) == Some(&' ') {
            m += 1;
        }
        if c.get(m) != Some(&'m') {
            return None;
        }
        m += 1;
        if c.get(m) == Some(&'.') {
            m += 1;
        }
        if m != c.len() {
            return None;
        }
        ampm = Some(x);
    }
    Some((h, mi, se, ampm))
}

/// `^(\d{4})-(\d{2})-(\d{2})(?:[T ](\d{2}):(\d{2})(?::(\d{2})(\.\d{1,9})?)?(Z|z|[+-]\d{2}:?\d{2})?)?$`
fn iso(t: &str) -> Option<Instante> {
    let c: Vec<char> = t.chars().collect();
    let (a, i) = cifras(&c, 0, 4, 4)?;
    if c.get(i) != Some(&'-') {
        return None;
    }
    let (m, i) = cifras(&c, i + 1, 2, 2)?;
    if c.get(i) != Some(&'-') {
        return None;
    }
    let (d, i) = cifras(&c, i + 1, 2, 2)?;
    if i == c.len() {
        return Dia::nuevo(a as i32, m, d).map(Instante::dia);
    }
    if c[i] != 'T' && c[i] != ' ' {
        return None;
    }
    let (h, i) = cifras(&c, i + 1, 2, 2)?;
    if c.get(i) != Some(&':') {
        return None;
    }
    let (mi, mut i) = cifras(&c, i + 1, 2, 2)?;
    let mut se = 0;
    if c.get(i) == Some(&':') {
        let (s, f) = cifras(&c, i + 1, 2, 2)?;
        se = s;
        i = f;
        if c.get(i) == Some(&'.') {
            let ini = i + 1;
            let mut f = ini;
            while f < c.len() && f - ini < 9 && c[f].is_ascii_digit() {
                f += 1;
            }
            if f == ini {
                return None;
            }
            i = f;
        }
    }
    let mut utc = false;
    if i < c.len() {
        match c[i] {
            'Z' | 'z' => {
                utc = true;
                i += 1;
            }
            '+' | '-' => {
                let (_, f) = cifras(&c, i + 1, 2, 2)?;
                let mut f = f;
                if c.get(f) == Some(&':') {
                    f += 1;
                }
                let (_, f) = cifras(&c, f, 2, 2)?;
                i = f;
            }
            _ => return None,
        }
    }
    if i != c.len() {
        return None;
    }
    let dia = Dia::nuevo(a as i32, m, d)?;
    let hora = Hora::nueva(h, mi, se)?;
    // «Z» es UTC; un desfase se guarda como hora local escrita, sin zona.
    Some(Instante::con_hora(dia, hora, utc.then_some("UTC")))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn n(l: &LectorDeCeldas, s: &str) -> Option<String> {
        l.numero(s).map(|d| d.texto_plano())
    }

    #[test]
    fn numeros_por_idioma() {
        let es = LectorDeCeldas::nuevo(',', OrdenFecha::DiaMes);
        let en = LectorDeCeldas::nuevo('.', OrdenFecha::MesDia);
        assert_eq!(n(&es, "1.234,50 €"), Some("1234.5".into()));
        assert_eq!(n(&en, "1,234.50"), Some("1234.5".into()));
        assert_eq!(n(&es, "(12)"), Some("-12".into()));
        assert_eq!(n(&es, "25 %"), Some("0.25".into()));
        assert_eq!(n(&es, "007"), None);
        assert_eq!(n(&es, "+34 600 123 456"), None);
        assert_eq!(n(&es, "1\u{a0}234,5"), Some("1234.5".into()));
        assert_eq!(n(&es, "12 EUR"), Some("12".into()));
        assert_eq!(n(&es, "12EUR"), None);
        assert_eq!(n(&es, "EUR 12"), Some("12".into()));
        assert_eq!(n(&es, "1234567890123456789012"), None);
    }

    #[test]
    fn fechas() {
        let es = LectorDeCeldas::default();
        let f = |s: &str| {
            es.fecha(s).map(|i| {
                format!(
                    "{:?}",
                    (
                        i.fecha.to_string(),
                        i.hora.map(|h| (h.hora, h.minuto)),
                        i.zona
                    )
                )
            })
        };
        assert!(f("2026-12-08T10:30:15.250Z").unwrap().contains("UTC"));
        assert!(f("8 de diciembre de 2026").unwrap().contains("2026-12-08"));
        assert!(f("Dec 8, 2026").unwrap().contains("2026-12-08"));
        assert!(
            f("martes, 8 dic 2026 5:30 p. m.")
                .unwrap()
                .contains("(17, 30)")
        );
        assert!(f("03/04/26").unwrap().contains("2026-04-03"));
        assert!(f("8-Dec-2026").unwrap().contains("2026-12-08"));
        assert_eq!(f("31/02/2026"), None);
        assert!(
            es.fecha_o_rango("2026-01-01/2026-01-05")
                .unwrap()
                .1
                .is_some()
        );
        assert!(es_url("www.ejemplo.com") && !es_url("ejemplo.com"));
        assert!(es_correo("a@b.co") && !es_correo("a@b"));
    }
}
