//! **Un lugar** (propiedad LUGAR, `LugarDeMapa.kt`, Android 0.288.1): nombre
//! o direccion y, si se saben, latitud y longitud. Puro y sin red.
//!
//! En la fila se guarda como **un texto que se lee solo**
//! ([`LugarDeMapa::texto`]): `Cafetería Luna, Calle Mayor 3 (40.416800,
//! -3.703800)`, o solo las coordenadas si no hay nombre. Asi un aparato que
//! no conoce el tipo lo ve y lo edita como Texto, la fusion no tiene casos
//! nuevos y al exportar e importar no se pierde nada. Las coordenadas van
//! siempre con seis decimales: «Sala (1, 2)» es un nombre, no un punto.

use std::borrow::Cow;

use crate::modelo::{Propiedad, TipoProp, Valor};

#[derive(Clone, Debug, PartialEq, Default)]
pub struct LugarDeMapa {
    pub nombre: String,
    /// Latitud y longitud, si se saben.
    pub punto: Option<(f64, f64)>,
}

/// Lo que se abre al pedir «Abrir en el mapa» (solo entonces sale algo del
/// equipo): el punto, el enlace que lleve el texto o la busqueda del nombre.
#[derive(Clone, Debug, PartialEq)]
pub enum QueAbrir {
    Punto(f64, f64),
    Enlace(String),
    Buscar(String),
}

impl LugarDeMapa {
    pub fn nuevo(nombre: &str, punto: Option<(f64, f64)>) -> LugarDeMapa {
        LugarDeMapa {
            nombre: nombre.into(),
            punto,
        }
    }

    pub fn coordenadas(&self) -> Option<String> {
        self.punto
            .map(|(la, lo)| format!("{}, {}", seis(la), seis(lo)))
    }

    /// Lo que se guarda.
    pub fn texto(&self) -> String {
        match self.coordenadas() {
            None => self.nombre.clone(),
            Some(c) if self.nombre.trim().is_empty() => c,
            Some(c) => format!("{} ({c})", self.nombre),
        }
    }

    /// Lo que se ensena, se ordena y se filtra: el nombre; sin el, las
    /// coordenadas.
    pub fn visible(&self) -> String {
        if self.nombre.trim().is_empty() {
            self.coordenadas().unwrap_or_default()
        } else {
            self.nombre.clone()
        }
    }

    /// Que se abre en el mapa; nada si esta vacio. Un enlace corto (sin
    /// coordenadas) se abre tal cual.
    pub fn que_abrir(&self) -> Option<QueAbrir> {
        if let Some((la, lo)) = self.punto {
            return Some(QueAbrir::Punto(la, lo));
        }
        if self.nombre.trim().is_empty() {
            return None;
        }
        Some(match enlace_en(&self.nombre) {
            Some(u) => QueAbrir::Enlace(u.to_string()),
            None => QueAbrir::Buscar(self.nombre.clone()),
        })
    }

    /// El valor guardado de una fila. Nunca falla: lo que no lleve
    /// coordenadas al final es un nombre.
    pub fn de(guardado: &str) -> LugarDeMapa {
        let t = guardado.trim();
        guardado_con_punto(t).unwrap_or_else(|| LugarDeMapa::nuevo(t, None))
    }

    /// **Lo que se escribe o se pega en el campo**: coordenadas (decimales,
    /// con coma o en grados), un enlace de mapa que las lleve (se queda con
    /// su nombre si lo dice) o, si no, un nombre o una direccion. Un enlace
    /// corto no dice donde esta y no se pregunta a nadie: se guarda tal cual.
    pub fn leer(escrito: &str) -> LugarDeMapa {
        let t = normalizado(escrito);
        let ya = LugarDeMapa::de(&t);
        if ya.punto.is_some() || t.is_empty() {
            return ya;
        }
        if let Some(p) = suelto(&t) {
            return LugarDeMapa::nuevo("", Some(p));
        }
        if t.get(..4).is_some_and(|x| x.eq_ignore_ascii_case("geo:"))
            && let Some(l) = de_geo(&t[4..])
        {
            return l;
        }
        let Some(url) = enlace_en(&t) else {
            return ya;
        };
        let Some(punto) = en_enlace(url) else {
            return ya;
        };
        let fuera = t.replace(url, "");
        let fuera = fuera.trim().trim_matches([',', ' ']);
        let nombre = if fuera.is_empty() {
            nombre_en(url)
        } else {
            fuera.to_string()
        };
        LugarDeMapa::nuevo(&nombre, Some(punto))
    }
}

/// Lo que se guarda de un texto cualquiera (importado, pegado, escrito en un
/// aparato viejo): en una linea y con sus coordenadas normalizadas.
pub fn normalizado(texto: &str) -> String {
    let linea = texto
        .split(['\n', '\r'])
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(", ");
    LugarDeMapa::de(&linea).texto()
}

/// El valor de `p` para buscar, ordenar, filtrar y calcular: el de un LUGAR
/// es su nombre, no sus coordenadas.
pub fn para_consultar<'a>(p: &Propiedad, v: Option<&'a Valor>) -> Option<Cow<'a, Valor>> {
    match v? {
        Valor::Texto(t) if p.tipo == TipoProp::Lugar => {
            Some(Cow::Owned(Valor::Texto(LugarDeMapa::de(t).visible())))
        }
        v => Some(Cow::Borrowed(v)),
    }
}

/// `t` para la consulta de una direccion web (`URLEncoder`, con `%20`).
pub fn codificado(t: &str) -> String {
    let mut s = String::new();
    for b in t.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.*".contains(&b) {
            s.push(b as char);
        } else {
            s.push_str(&format!("%{b:02X}"));
        }
    }
    s
}

/// Seis decimales, a la mitad hacia fuera (`BigDecimal` con `HALF_UP`), sin
/// «-0».
fn seis(v: f64) -> String {
    // Con sesenta decimales el valor binario sale exacto.
    let t = format!("{:.60}", v.abs());
    let (ent, dec) = t.split_once('.').unwrap_or((&t, "0000000"));
    let mut n: u64 = format!("{ent}{}", &dec[..6]).parse().unwrap_or(0);
    if dec.as_bytes()[6] >= b'5' {
        n += 1;
    }
    let signo = if v < 0.0 && n != 0 { "-" } else { "" };
    format!("{signo}{}.{:06}", n / 1_000_000, n % 1_000_000)
}

fn valido(la: f64, lo: f64) -> bool {
    (-90.0..=90.0).contains(&la) && (-180.0..=180.0).contains(&lo)
}

fn punto(a: &str, b: &str) -> Option<(f64, f64)> {
    let n = |s: &str| s.replace(',', ".").parse::<f64>().ok();
    let (la, lo) = (n(a)?, n(b)?);
    valido(la, lo).then_some((la, lo))
}

// ───────────── Leer a trozos (en Android, expresiones regulares) ─────────────

/// Un trozo de texto que se va comiendo por delante.
#[derive(Clone, Copy)]
struct Resto<'a>(&'a str);

impl<'a> Resto<'a> {
    fn espacios(&mut self) -> bool {
        let antes = self.0.len();
        self.0 = self.0.trim_start();
        self.0.len() != antes
    }

    fn literal(&mut self, l: &str) -> bool {
        match self.0.strip_prefix(l) {
            Some(r) => {
                self.0 = r;
                true
            }
            None => false,
        }
    }

    fn uno_de(&mut self, cs: &str) -> Option<char> {
        let c = self.0.chars().next().filter(|c| cs.contains(*c))?;
        self.0 = &self.0[c.len_utf8()..];
        Some(c)
    }

    fn cifras(&mut self, max: usize) -> Option<&'a str> {
        let n = self
            .0
            .bytes()
            .take(max)
            .take_while(u8::is_ascii_digit)
            .count();
        let (a, b) = self.0.split_at(n);
        self.0 = b;
        (n > 0).then_some(a)
    }

    /// `\d{1,enteros}([sep]\d+)?`.
    fn decimal(&mut self, enteros: usize, sep: &str) -> Option<&'a str> {
        let todo = self.0;
        self.cifras(enteros)?;
        let mut mas = *self;
        if mas.uno_de(sep).is_some() && mas.cifras(usize::MAX).is_some() {
            *self = mas;
        }
        Some(&todo[..todo.len() - self.0.len()])
    }

    /// Un numero con signo y punto decimal: `-?\d{1,3}(\.\d+)?`.
    fn numero(&mut self) -> Option<&'a str> {
        let todo = self.0;
        self.literal("-");
        self.decimal(3, ".")?;
        Some(&todo[..todo.len() - self.0.len()])
    }
}

/// `-?\d{1,enteros}\.\d{5,7}` y nada mas: como lo escribe esta app.
fn guardada(t: &str, enteros: usize) -> bool {
    let t = t.strip_prefix('-').unwrap_or(t);
    let cifras = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
    t.split_once('.').is_some_and(|(a, b)| {
        (1..=enteros).contains(&a.len()) && (5..=7).contains(&b.len()) && cifras(a) && cifras(b)
    })
}

/// «Nombre (lat, lon)» o «lat, lon», con las cifras que se guardan.
fn guardado_con_punto(t: &str) -> Option<LugarDeMapa> {
    let par = |s: &str| {
        let (a, b) = s.split_once(", ")?;
        (guardada(a, 2) && guardada(b, 3))
            .then(|| punto(a, b))
            .flatten()
    };
    if let Some(p) = par(t) {
        return Some(LugarDeMapa::nuevo("", Some(p)));
    }
    let (antes, dentro) = t.strip_suffix(')')?.rsplit_once('(')?;
    let nombre = antes.trim_end();
    if nombre.is_empty() || nombre.len() == antes.len() {
        return None;
    }
    Some(LugarDeMapa::nuevo(nombre, Some(par(dentro)?)))
}

/// Coordenadas y nada mas: «40.4168, -3.7038», «40,4168; -3,7038»,
/// «40°30'00"N 3°45'00"W».
fn suelto(t: &str) -> Option<(f64, f64)> {
    if let Some((a, b)) = con_coma_decimal(t) {
        return punto(&a, &b);
    }
    if let Some((a, b)) = con_punto_decimal(t) {
        // Dos numeros enteros («3 5») no son un punto: hace falta un decimal.
        return (a.contains('.') || b.contains('.'))
            .then(|| punto(a, b))
            .flatten();
    }
    en_grados(t)
}

fn con_coma_decimal(t: &str) -> Option<(String, String)> {
    fn uno(r: &mut Resto) -> Option<String> {
        let signo = if r.literal("-") { "-" } else { "" };
        let a = r.cifras(3)?;
        let b = r.literal(",").then(|| r.cifras(usize::MAX)).flatten()?;
        (b.len() >= 2).then(|| format!("{signo}{a}.{b}"))
    }
    let mut r = Resto(t);
    let a = uno(&mut r)?;
    separador(&mut r)?;
    let b = uno(&mut r)?;
    r.0.is_empty().then_some((a, b))
}

/// Una coma, un punto y coma o un espacio, con espacios alrededor.
fn separador(r: &mut Resto) -> Option<()> {
    let hueco = r.espacios();
    let signo = r.uno_de(",;").is_some();
    r.espacios();
    (hueco || signo).then_some(())
}

fn con_punto_decimal(t: &str) -> Option<(&str, &str)> {
    let mut r = Resto(t);
    r.uno_de("([");
    r.espacios();
    let a = r.numero()?;
    separador(&mut r)?;
    let b = r.numero()?;
    r.espacios();
    r.uno_de(")]");
    r.0.is_empty().then_some((a, b))
}

/// Un angulo en grados al principio de `t`: los grados, su letra y cuanto
/// ocupa.
fn angulo(t: &str) -> Option<(f64, char, usize)> {
    let n = |s: &str| s.replace(',', ".").parse::<f64>().unwrap_or(0.0);
    let mut r = Resto(t);
    let grados = n(r.decimal(3, ".,")?);
    r.espacios();
    r.uno_de("°º")?;
    r.espacios();
    let minutos = |r: &mut Resto| {
        let m = r.decimal(2, ".,")?;
        r.espacios();
        r.uno_de("'′’")?;
        r.espacios();
        Some(n(m))
    };
    let segundos = |r: &mut Resto| {
        let s = r.decimal(2, ".,")?;
        r.espacios();
        if !r.literal("''") {
            r.uno_de("\"″”")?;
        }
        r.espacios();
        Some(n(s))
    };
    // Los minutos y los segundos pueden faltar, cada uno por su lado.
    for (con_m, con_s) in [(true, true), (true, false), (false, true), (false, false)] {
        let mut x = r;
        let m = if con_m { minutos(&mut x) } else { Some(0.0) };
        let Some(m) = m else { continue };
        let s = if con_s { segundos(&mut x) } else { Some(0.0) };
        let Some(s) = s else { continue };
        if let Some(l) = x.uno_de("NSEWOnsewo") {
            let v = grados + m / 60.0 + s / 3600.0;
            return Some((v, l.to_ascii_uppercase(), t.len() - x.0.len()));
        }
    }
    None
}

fn en_grados(t: &str) -> Option<(f64, f64)> {
    let mut hallados = Vec::new();
    let mut i = 0;
    while i < t.len() {
        if let Some((v, l, largo)) = angulo(&t[i..]) {
            hallados.push((v, l));
            i += largo;
        } else {
            let c = t[i..].chars().next()?;
            // Fuera de los angulos no puede haber letras ni cifras.
            if c.is_alphanumeric() {
                return None;
            }
            i += c.len_utf8();
        }
    }
    if hallados.len() != 2 {
        return None;
    }
    let (mut la, mut lo) = (None, None);
    for (v, l) in hallados {
        match l {
            'N' => la = Some(v),
            'S' => la = Some(-v),
            'E' => lo = Some(v),
            _ => lo = Some(-v),
        }
    }
    let (la, lo) = (la?, lo?);
    valido(la, lo).then_some((la, lo))
}

/// `geo:40.4,-3.7?q=…(Nombre)`, sin el «geo:».
fn de_geo(s: &str) -> Option<LugarDeMapa> {
    let q = s.split_once("q=").map_or("", |(_, r)| r);
    let q = descodificado(q.split('&').next().unwrap_or(""));
    let nombre = q.split_once('(').map_or("", |(_, r)| r);
    let nombre = nombre.rsplit_once(')').map_or(nombre, |(a, _)| a).trim();
    if let Some(p) = suelto(q.split('(').next().unwrap_or("").trim()) {
        return Some(LugarDeMapa::nuevo(nombre, Some(p)));
    }
    let mut p = s.split(['?', ';']).next().unwrap_or("").split(',');
    let c = match (p.next(), p.next()) {
        (Some(a), Some(b)) => punto(a.trim(), b.trim()),
        _ => None,
    };
    let q = q.trim();
    match c {
        Some(c) if c != (0.0, 0.0) => Some(LugarDeMapa::nuevo(q, Some(c))),
        _ => (!q.is_empty()).then(|| LugarDeMapa::nuevo(q, None)),
    }
}

/// El primer enlace `http(s)://…` de `t`, hasta el primer espacio.
fn enlace_en(t: &str) -> Option<&str> {
    let bajo = t.to_ascii_lowercase();
    let i = ["http://", "https://"]
        .iter()
        .flat_map(|e| bajo.match_indices(e))
        .filter(|(i, e)| {
            t[i + e.len()..]
                .chars()
                .next()
                .is_some_and(|c| !c.is_whitespace())
        })
        .map(|(i, _)| i)
        .min()?;
    t[i..].split(char::is_whitespace).next()
}

/// Las coordenadas de un enlace de mapa: de donde son mas precisas (el sitio
/// marcado) a donde menos (el centro de la vista).
fn en_enlace(url: &str) -> Option<(f64, f64)> {
    let u = descodificado(url);
    /// `clave=` detras de alguno de `antes`.
    fn clave(r: &mut Resto, antes: &str, claves: &[&str]) -> Option<()> {
        r.uno_de(antes)?;
        claves
            .iter()
            .any(|c| {
                let mut x = *r;
                let si = x.literal(c) && x.literal("=");
                if si {
                    *r = x;
                }
                si
            })
            .then_some(())
    }
    type Lector = for<'a> fn(&mut Resto<'a>) -> Option<(&'a str, &'a str)>;
    let lectores: [Lector; 6] = [
        |r| {
            r.literal("!3d").then_some(())?;
            let a = r.numero()?;
            r.literal("!4d").then_some(())?;
            Some((a, r.numero()?))
        },
        |r| {
            const CLAVES: [&str; 10] = [
                "q",
                "query",
                "ll",
                "sll",
                "daddr",
                "destination",
                "center",
                "loc",
                "coordinate",
                "place",
            ];
            clave(r, "?&#", &CLAVES)?;
            r.literal("loc:");
            let a = r.numero()?;
            r.literal(",").then_some(())?;
            r.espacios();
            Some((a, r.numero()?))
        },
        |r| {
            clave(r, "?&#", &["mlat", "lat", "latitude"])?;
            let a = r.numero()?;
            clave(r, "&", &["mlon", "lon", "lng", "longitude"])?;
            Some((a, r.numero()?))
        },
        |r| {
            clave(r, "?&", &["cp"])?;
            let a = r.numero()?;
            r.literal("~").then_some(())?;
            Some((a, r.numero()?))
        },
        |r| {
            r.literal("@").then_some(())?;
            let a = r.numero()?;
            r.literal(",").then_some(())?;
            Some((a, r.numero()?))
        },
        |r| {
            r.literal("#map=").then_some(())?;
            r.decimal(usize::MAX, ".")?;
            r.literal("/").then_some(())?;
            let a = r.numero()?;
            r.literal("/").then_some(())?;
            Some((a, r.numero()?))
        },
    ];
    lectores.iter().find_map(|leer| {
        u.char_indices()
            .filter_map(|(i, _)| leer(&mut Resto(&u[i..])))
            .find_map(|(a, b)| punto(a, b))
    })
}

/// «…/place/Cafetería+Luna/@…» y «…?q=Cafetería».
fn nombre_en(url: &str) -> String {
    let hasta = |s: &str, fin: &[char]| {
        let x = s.split(fin).next().unwrap_or("");
        (!x.is_empty()).then(|| x.to_string())
    };
    let sitio = url
        .match_indices("/place/")
        .find_map(|(i, m)| hasta(&url[i + m.len()..], &['/', '@', '?']))
        .or_else(|| {
            url.match_indices(['?', '&']).find_map(|(i, _)| {
                let r = &url[i + 1..];
                let r = r.strip_prefix("q=").or_else(|| r.strip_prefix("query="))?;
                hasta(r, &['&', '#'])
            })
        });
    let n = sitio.map(|s| descodificado(&s)).unwrap_or_default();
    let n = n.trim();
    if !n.chars().any(char::is_alphabetic) || suelto(n).is_some() || n.starts_with("loc:") {
        String::new()
    } else {
        n.to_string()
    }
}

/// `URLDecoder`: «+» es un espacio y `%XX`, un byte. Mal escrito, tal cual.
fn descodificado(s: &str) -> String {
    let b = s.as_bytes();
    let mut v = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => v.push(b' '),
            b'%' => {
                let hex = s
                    .get(i + 1..i + 3)
                    .filter(|h| h.bytes().all(|c| c.is_ascii_hexdigit()))
                    .and_then(|h| u8::from_str_radix(h, 16).ok());
                let Some(x) = hex else {
                    return s.to_string();
                };
                v.push(x);
                i += 2;
            }
            c => v.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&v).into_owned()
}
