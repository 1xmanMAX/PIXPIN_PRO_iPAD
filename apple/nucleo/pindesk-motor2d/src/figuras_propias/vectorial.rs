//! **La figura vectorial de «Mias»** (Android `94caf066`,
//! `motor/FiguraVectorial.kt`, con «Tomar del PDF»): lo que se toma de un
//! PDF (una formula, una grafica) se guarda como el **SVG propio** que
//! escribe la libreria (`pixpinpdf::dibujo::tomar::svg`) y se pinta **en
//! vectores**: trayectos con su matriz, su relleno o su trazo, sus recortes y
//! sus imagenes. Puesta sobre otra hoja se ve nitida a cualquier aumento (no
//! es un PNG que se estira).
//!
//! Aqui va lo que no necesita la GPU:
//!
//! - [`leer`]: un lector propio y pequeno del subconjunto que escribe la
//!   libreria (`svg`, `defs`, `clipPath`, `g`, `path` con `d` M/L/H/V/Q/C/Z,
//!   `transform`, `fill`, `stroke` y compania, `image` en `data:`), sin DTD
//!   ni entidades: lo que no entiende lo salta. Lo que llega al sincronizar
//!   tambien pasa por aqui, asi que hay topes ([`MAX_BYTES`],
//!   [`MAX_PIEZAS`]).
//! - [`rasterizar`]: la reserva en pixeles (exportar, lo que solo sabe de
//!   mapas de bits). En la pantalla la figura se pinta en vectores con
//!   Direct2D (`apps/pindesk/src/figura_vectorial.rs`).

use std::collections::HashMap;

/// El tipo de una figura vectorial en la escena.
pub const MIME: &str = "image/svg+xml";
/// Su extension en la libreria (`<id>.svg`).
pub const EXTENSION: &str = "svg";
/// Lo mas grande que se lee.
pub const MAX_BYTES: usize = 24 * 1024 * 1024;
/// Las piezas que puede tener como mucho.
pub const MAX_PIEZAS: usize = 200_000;
/// Los «pixeles» de diseno de una figura vectorial por cada punto suyo
/// (solo cuentan su proporcion y su tamano de fabrica).
pub const PX_POR_PUNTO: f64 = 4.0;
/// El lado mayor de su reserva en pixeles.
pub const LADO_DE_RESERVA: u32 = 2048;

/// Una orden de un trayecto.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    /// Mover (2 numeros).
    M,
    /// Linea (2).
    L,
    /// Cuadratica (4).
    Q,
    /// Cubica (6).
    C,
    /// Cerrar (0).
    Z,
}

impl Paso {
    pub fn numeros(self) -> usize {
        match self {
            Paso::M | Paso::L => 2,
            Paso::Q => 4,
            Paso::C => 6,
            Paso::Z => 0,
        }
    }
}

/// Un trayecto: ordenes seguidas de sus numeros, en el espacio de su matriz.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Trayecto {
    pub ops: Vec<Paso>,
    pub nums: Vec<f32>,
}

/// Una matriz afin como en PDF: `[a b c d e f]` (x' = a·x + c·y + e).
pub type Matriz = [f64; 6];

pub const IDENTIDAD: Matriz = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// Un `clipPath`: su trayecto con su matriz y, si lo tiene, el recorte de
/// fuera.
#[derive(Debug, Clone, PartialEq)]
pub struct Recorte {
    pub id: String,
    pub trayecto: Trayecto,
    pub matriz: Matriz,
    pub par_impar: bool,
    pub padre: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Extremo {
    Plano,
    Redondo,
    Cuadrado,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Union {
    Inglete,
    Redonda,
    Bisel,
}

/// Un `path` que pinta.
#[derive(Debug, Clone, PartialEq)]
pub struct Camino {
    /// Los recortes que lo cortan, de fuera a dentro.
    pub recortes: Vec<String>,
    pub trayecto: Trayecto,
    pub matriz: Matriz,
    /// RGBA (0–1, sin premultiplicar) del relleno, con su opacidad.
    pub relleno: Option<[f32; 4]>,
    pub par_impar: bool,
    pub trazo: Option<[f32; 4]>,
    /// En las unidades de su matriz.
    pub grosor: f32,
    pub extremo: Extremo,
    pub union: Union,
    pub inglete: f32,
    pub guiones: Option<Vec<f32>>,
    pub fase: f32,
}

/// Una `image` en `data:` (PNG o JPEG).
#[derive(Debug, Clone, PartialEq)]
pub struct Imagen {
    pub recortes: Vec<String>,
    pub datos: Vec<u8>,
    pub matriz: Matriz,
    pub x: f64,
    pub y: f64,
    pub ancho: f64,
    pub alto: f64,
    pub opacidad: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Pieza {
    Camino(Camino),
    Imagen(Imagen),
}

impl Pieza {
    pub fn recortes(&self) -> &[String] {
        match self {
            Pieza::Camino(c) => &c.recortes,
            Pieza::Imagen(i) => &i.recortes,
        }
    }
}

/// **El dibujo**: su caja (el `viewBox`, en puntos) y sus piezas en orden
/// de pintado.
#[derive(Debug, Clone, PartialEq)]
pub struct Dibujo {
    pub x0: f64,
    pub y0: f64,
    pub ancho: f64,
    pub alto: f64,
    pub piezas: Vec<Pieza>,
    pub recortes: HashMap<String, Recorte>,
    /// Si lo escribio «Tomar del PDF» (`data-pindesk="tomar-1"`).
    pub propio: bool,
}

impl Dibujo {
    /// Lo que mide en «pixeles» de diseno ([`PX_POR_PUNTO`]).
    pub fn medida_de_diseno(&self) -> (u32, u32) {
        (
            ((self.ancho * PX_POR_PUNTO).round() as u32).max(1),
            ((self.alto * PX_POR_PUNTO).round() as u32).max(1),
        )
    }

    /// Los recortes de `p`, cada uno con los de sus padres delante (de fuera
    /// a dentro), sin repetir y con tope de profundidad.
    pub fn cadena_de_recortes<'a>(&'a self, p: &'a Pieza) -> Vec<&'a Recorte> {
        let mut v = Vec::new();
        for id in p.recortes() {
            let mut cadena = Vec::new();
            let mut actual = self.recortes.get(id);
            while let Some(r) = actual {
                if cadena.len() >= 32 || cadena.iter().any(|x: &&Recorte| x.id == r.id) {
                    break;
                }
                cadena.push(r);
                actual = r.padre.as_ref().and_then(|p| self.recortes.get(p));
            }
            cadena.reverse();
            for r in cadena {
                if !v.iter().any(|x: &&Recorte| x.id == r.id) {
                    v.push(r);
                }
            }
        }
        v
    }
}

/// Si `bytes` parecen un SVG (empiezan, tras blancos y la declaracion, por
/// `<svg` o `<?xml` con un `<svg` detras).
pub fn es_svg(bytes: &[u8]) -> bool {
    let ini = String::from_utf8_lossy(&bytes[..bytes.len().min(512)]);
    let ini = ini.trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t']);
    ini.starts_with("<svg") || (ini.starts_with("<?xml") && ini.contains("<svg"))
}

// ---------------------------------------------------------------------------
// Leer

/// **Lee el SVG**; `None` si no es un SVG que se entienda o pasa de los
/// topes.
pub fn leer(texto: &str) -> Option<Dibujo> {
    if texto.len() > MAX_BYTES {
        return None;
    }
    let minus = texto.to_ascii_lowercase();
    if minus.contains("<!doctype") || minus.contains("<!entity") {
        return None;
    }
    let (mut x0, mut y0, mut w, mut h) = (0.0, 0.0, 0.0, 0.0);
    let mut visto_svg = false;
    let mut propio = false;
    let mut piezas = Vec::new();
    let mut recortes: HashMap<String, Recorte> = HashMap::new();
    // Los recortes de los grupos abiertos (`<g clip-path>`) y el `clipPath`
    // que se esta leyendo (su id y el de fuera).
    let mut pila_grupos: Vec<Option<String>> = Vec::new();
    let mut en_clip: Option<(String, Option<String>)> = None;
    let mut en_defs = 0usize;
    let mut i = 0usize;
    let b = texto.as_bytes();
    let n = b.len();
    while i < n {
        let Some(a) = texto[i..].find('<').map(|k| k + i) else {
            break;
        };
        if texto[a..].starts_with("<!--") {
            i = texto[a..].find("-->").map_or(n, |k| a + k + 3);
            continue;
        }
        if texto[a..].starts_with("<?") {
            i = texto[a..].find("?>").map_or(n, |k| a + k + 2);
            continue;
        }
        let fin = fin_de_etiqueta(b, a)?;
        i = fin + 1;
        let dentro = &texto[a + 1..fin];
        if let Some(cierre) = dentro.strip_prefix('/') {
            match cierre.trim() {
                "g" => {
                    pila_grupos.pop();
                }
                "clipPath" => en_clip = None,
                "defs" => en_defs = en_defs.saturating_sub(1),
                _ => {}
            }
            continue;
        }
        let sola = dentro.ends_with('/');
        let cuerpo = if sola {
            &dentro[..dentro.len() - 1]
        } else {
            dentro
        };
        let nombre_fin = cuerpo
            .find(|c: char| c.is_whitespace())
            .unwrap_or(cuerpo.len());
        let nombre = &cuerpo[..nombre_fin];
        let at = atributos(&cuerpo[nombre_fin..]);
        match nombre {
            "svg" => {
                if !visto_svg {
                    visto_svg = true;
                    propio = at.get("data-pindesk").map(String::as_str) == Some("tomar-1");
                    match at.get("viewBox").map(|v| numeros(v)) {
                        Some(vb) if vb.len() >= 4 => {
                            (x0, y0, w, h) = (vb[0], vb[1], vb[2], vb[3]);
                        }
                        _ => {
                            w = medida(at.get("width")).unwrap_or(0.0);
                            h = medida(at.get("height")).unwrap_or(0.0);
                        }
                    }
                }
            }
            "defs" if !sola => en_defs += 1,
            "g" if !sola => pila_grupos.push(at.get("clip-path").and_then(|v| url(v))),
            "clipPath" if !sola => {
                en_clip = Some((
                    at.get("id").cloned().unwrap_or_default(),
                    at.get("clip-path").and_then(|v| url(v)),
                ));
            }
            "path" => {
                let Some(tr) = at.get("d").and_then(|d| trayecto(d)) else {
                    continue;
                };
                let m = matriz(at.get("transform").map(String::as_str));
                if let Some((id, padre)) = &en_clip {
                    if !id.is_empty() && !recortes.contains_key(id) {
                        recortes.insert(
                            id.clone(),
                            Recorte {
                                id: id.clone(),
                                trayecto: tr,
                                matriz: m,
                                par_impar: at.get("clip-rule").map(String::as_str)
                                    == Some("evenodd"),
                                padre: padre.clone(),
                            },
                        );
                    }
                    continue;
                }
                if en_defs > 0 {
                    continue;
                }
                if piezas.len() >= MAX_PIEZAS {
                    return None;
                }
                let opacidad = numero_de(at.get("opacity")).unwrap_or(1.0).clamp(0.0, 1.0) as f32;
                let relleno = match at.get("fill").map(String::as_str) {
                    Some("none") => None,
                    None => color("#000000", opacidad),
                    Some(f) => color(
                        f,
                        numero_de(at.get("fill-opacity")).unwrap_or(1.0) as f32 * opacidad,
                    ),
                };
                let trazo = at.get("stroke").filter(|s| *s != "none").and_then(|s| {
                    color(
                        s,
                        numero_de(at.get("stroke-opacity")).unwrap_or(1.0) as f32 * opacidad,
                    )
                });
                let guiones = at
                    .get("stroke-dasharray")
                    .filter(|s| *s != "none")
                    .map(|s| {
                        numeros(s)
                            .into_iter()
                            .map(|v| v as f32)
                            .filter(|v| *v >= 0.0)
                            .collect::<Vec<f32>>()
                    })
                    .filter(|v| !v.is_empty() && v.iter().any(|x| *x > 0.0))
                    .map(|v| {
                        if v.len() % 2 == 1 {
                            [v.clone(), v].concat()
                        } else {
                            v
                        }
                    });
                let mut cortes = grupos(&pila_grupos);
                cortes.extend(at.get("clip-path").and_then(|v| url(v)));
                piezas.push(Pieza::Camino(Camino {
                    recortes: cortes,
                    trayecto: tr,
                    matriz: m,
                    relleno,
                    par_impar: at.get("fill-rule").map(String::as_str) == Some("evenodd"),
                    trazo,
                    grosor: numero_de(at.get("stroke-width")).unwrap_or(1.0).max(0.0) as f32,
                    extremo: match at.get("stroke-linecap").map(String::as_str) {
                        Some("round") => Extremo::Redondo,
                        Some("square") => Extremo::Cuadrado,
                        _ => Extremo::Plano,
                    },
                    union: match at.get("stroke-linejoin").map(String::as_str) {
                        Some("round") => Union::Redonda,
                        Some("bevel") => Union::Bisel,
                        _ => Union::Inglete,
                    },
                    inglete: numero_de(at.get("stroke-miterlimit"))
                        .unwrap_or(4.0)
                        .max(1.0) as f32,
                    guiones,
                    fase: numero_de(at.get("stroke-dashoffset")).unwrap_or(0.0) as f32,
                }));
            }
            "image" => {
                if en_defs > 0 || en_clip.is_some() {
                    continue;
                }
                let Some(href) = at.get("href").or_else(|| at.get("xlink:href")) else {
                    continue;
                };
                let Some(datos) = de_data_uri(href) else {
                    continue;
                };
                if piezas.len() >= MAX_PIEZAS {
                    return None;
                }
                let mut cortes = grupos(&pila_grupos);
                cortes.extend(at.get("clip-path").and_then(|v| url(v)));
                piezas.push(Pieza::Imagen(Imagen {
                    recortes: cortes,
                    datos,
                    matriz: matriz(at.get("transform").map(String::as_str)),
                    x: numero_de(at.get("x")).unwrap_or(0.0),
                    y: numero_de(at.get("y")).unwrap_or(0.0),
                    ancho: medida(at.get("width")).unwrap_or(1.0),
                    alto: medida(at.get("height")).unwrap_or(1.0),
                    opacidad: numero_de(at.get("opacity")).unwrap_or(1.0).clamp(0.0, 1.0) as f32,
                }));
            }
            _ => {}
        }
    }
    if !(w > 0.0 && h > 0.0 && w.is_finite() && h.is_finite()) {
        return None;
    }
    Some(Dibujo {
        x0,
        y0,
        ancho: w,
        alto: h,
        piezas,
        recortes,
        propio,
    })
}

fn grupos(pila: &[Option<String>]) -> Vec<String> {
    pila.iter().flatten().cloned().collect()
}

/// El final de la etiqueta que empieza en `a` (respetando las comillas).
fn fin_de_etiqueta(t: &[u8], a: usize) -> Option<usize> {
    let mut comilla = 0u8;
    for (k, &c) in t.iter().enumerate().skip(a + 1) {
        if comilla != 0 {
            if c == comilla {
                comilla = 0;
            }
        } else if c == b'"' || c == b'\'' {
            comilla = c;
        } else if c == b'>' {
            return Some(k);
        }
    }
    None
}

pub(crate) fn atributos(s: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    let b = s.as_bytes();
    let mut k = 0;
    while k < b.len() {
        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1;
        }
        let ini = k;
        while k < b.len() && b[k] != b'=' && !b[k].is_ascii_whitespace() {
            k += 1;
        }
        let nombre = &s[ini..k];
        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1;
        }
        if k >= b.len() || b[k] != b'=' {
            k += 1;
            continue;
        }
        k += 1;
        while k < b.len() && b[k].is_ascii_whitespace() {
            k += 1;
        }
        if k >= b.len() {
            break;
        }
        let q = b[k];
        if q != b'"' && q != b'\'' {
            break;
        }
        let Some(fin) = s[k + 1..].find(q as char).map(|f| f + k + 1) else {
            break;
        };
        m.insert(
            nombre.to_string(),
            s[k + 1..fin]
                .replace("&quot;", "\"")
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&"),
        );
        k = fin + 1;
    }
    m
}

fn url(v: &str) -> Option<String> {
    let a = v.find("url(#")? + 5;
    let resto = &v[a..];
    let fin = resto.find(|c: char| c == ')' || c.is_whitespace())?;
    (fin > 0).then(|| resto[..fin].to_string())
}

fn medida(v: Option<&String>) -> Option<f64> {
    let t = v?.trim();
    let t = t
        .strip_suffix("pt")
        .or_else(|| t.strip_suffix("px"))
        .unwrap_or(t);
    t.trim().parse::<f64>().ok().filter(|x| x.is_finite())
}

fn numero_de(v: Option<&String>) -> Option<f64> {
    v?.trim().parse::<f64>().ok().filter(|x| x.is_finite())
}

/// El numero que empieza en `k` (signo, cifras, punto, exponente), o `None`.
fn numero_en(b: &[u8], k: usize) -> Option<(f64, usize)> {
    let mut j = k;
    if j < b.len() && (b[j] == b'+' || b[j] == b'-') {
        j += 1;
    }
    let cifras_ini = j;
    while j < b.len() && b[j].is_ascii_digit() {
        j += 1;
    }
    let mut hay = j > cifras_ini;
    if j < b.len() && b[j] == b'.' {
        j += 1;
        let d = j;
        while j < b.len() && b[j].is_ascii_digit() {
            j += 1;
        }
        hay |= j > d;
    }
    if !hay {
        return None;
    }
    if j < b.len() && (b[j] == b'e' || b[j] == b'E') {
        let mut e = j + 1;
        if e < b.len() && (b[e] == b'+' || b[e] == b'-') {
            e += 1;
        }
        let d = e;
        while e < b.len() && b[e].is_ascii_digit() {
            e += 1;
        }
        if e > d {
            j = e;
        }
    }
    let v = std::str::from_utf8(&b[k..j]).ok()?.parse::<f64>().ok()?;
    v.is_finite().then_some((v, j))
}

/// Todos los numeros de `s`, saltando lo demas.
fn numeros(s: &str) -> Vec<f64> {
    let b = s.as_bytes();
    let mut v = Vec::new();
    let mut k = 0;
    while k < b.len() {
        match numero_en(b, k) {
            Some((x, j)) => {
                v.push(x);
                k = j;
            }
            None => k += 1,
        }
    }
    v
}

/// `a` y luego `b` (como en PDF: el punto por `a` y el resultado por `b`).
pub fn mul(a: &Matriz, b: &Matriz) -> Matriz {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

/// `matrix`, `translate` y `scale`, de izquierda a derecha (lo de la
/// izquierda es lo de fuera).
fn matriz(t: Option<&str>) -> Matriz {
    let Some(t) = t else {
        return IDENTIDAD;
    };
    let mut m = IDENTIDAD;
    let mut resto = t;
    while let Some(p) = resto.find('(') {
        let nombre = resto[..p]
            .trim()
            .rsplit(|c: char| c.is_whitespace() || c == ',')
            .next()
            .unwrap_or("");
        let Some(c) = resto[p..].find(')').map(|c| c + p) else {
            break;
        };
        let v = numeros(&resto[p + 1..c]);
        let e = match nombre {
            "matrix" if v.len() >= 6 => Some([v[0], v[1], v[2], v[3], v[4], v[5]]),
            "translate" => Some([
                1.0,
                0.0,
                0.0,
                1.0,
                v.first().copied().unwrap_or(0.0),
                v.get(1).copied().unwrap_or(0.0),
            ]),
            "scale" => {
                let sx = v.first().copied().unwrap_or(1.0);
                Some([sx, 0.0, 0.0, v.get(1).copied().unwrap_or(sx), 0.0, 0.0])
            }
            _ => None,
        };
        if let Some(e) = e {
            m = mul(&e, &m);
        }
        resto = &resto[c + 1..];
    }
    m
}

fn color(v: &str, opacidad: f32) -> Option<[f32; 4]> {
    let s = v.trim();
    let hex = |t: &str| u32::from_str_radix(t, 16).ok();
    let rgb = if let Some(h) = s.strip_prefix('#') {
        match h.len() {
            6 => hex(h)?,
            3 => {
                let doble: String = h.chars().flat_map(|c| [c, c]).collect();
                hex(&doble)?
            }
            _ => return None,
        }
    } else if s == "black" {
        0
    } else if s == "white" {
        0xFF_FFFF
    } else {
        let dentro = s.strip_prefix("rgb(").and_then(|r| r.strip_suffix(')'))?;
        let v = numeros(dentro);
        if v.len() != 3 {
            return None;
        }
        let c = |x: f64| x.clamp(0.0, 255.0) as u32;
        (c(v[0]) << 16) | (c(v[1]) << 8) | c(v[2])
    };
    let canal = |k: u32| ((rgb >> k) & 0xFF) as f32 / 255.0;
    Some([canal(16), canal(8), canal(0), opacidad.clamp(0.0, 1.0)])
}

fn de_data_uri(h: &str) -> Option<Vec<u8>> {
    let resto = h.strip_prefix("data:")?;
    let coma = resto.find(',')?;
    if !resto[..coma].ends_with(";base64") {
        return None;
    }
    base64(&resto[coma + 1..])
}

/// Base64 (con blancos en medio, como el decodificador MIME de Java).
fn base64(s: &str) -> Option<Vec<u8>> {
    let mut v = Vec::with_capacity(s.len() * 3 / 4);
    let mut acc = 0u32;
    let mut bits = 0u32;
    for c in s.bytes() {
        let d = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            c if c.is_ascii_whitespace() => continue,
            _ => return None,
        } as u32;
        acc = (acc << 6) | d;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            v.push((acc >> bits) as u8);
            acc &= (1 << bits) - 1;
        }
    }
    Some(v)
}

/// **El `d` de un `path`** (absolutas y relativas: M L H V Q C Z).
pub fn trayecto(d: &str) -> Option<Trayecto> {
    let b = d.as_bytes();
    let n = b.len();
    let mut t = Trayecto::default();
    let (mut cx, mut cy, mut ix, mut iy) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
    let mut orden = b' ';
    let mut k = 0;
    let saltar = |k: &mut usize| {
        while *k < n && (b[*k].is_ascii_whitespace() || b[*k] == b',') {
            *k += 1;
        }
    };
    let numero = |k: &mut usize| -> Option<f64> {
        saltar(k);
        let (v, j) = numero_en(b, *k)?;
        *k = j;
        Some(v)
    };
    loop {
        saltar(&mut k);
        if k >= n {
            break;
        }
        let c = b[k];
        if c.is_ascii_alphabetic() {
            orden = c;
            k += 1;
        } else if orden == b' ' {
            return None;
        }
        let rel = orden.is_ascii_lowercase();
        match orden.to_ascii_uppercase() {
            o @ (b'M' | b'L') => {
                let x = numero(&mut k)?;
                let y = numero(&mut k)?;
                let (px, py) = if rel { (cx + x, cy + y) } else { (x, y) };
                t.ops.push(if o == b'M' { Paso::M } else { Paso::L });
                t.nums.extend([px as f32, py as f32]);
                if o == b'M' {
                    (ix, iy) = (px, py);
                    orden = if rel { b'l' } else { b'L' };
                }
                (cx, cy) = (px, py);
            }
            o @ (b'H' | b'V') => {
                let v = numero(&mut k)?;
                if o == b'H' {
                    cx = if rel { cx + v } else { v };
                } else {
                    cy = if rel { cy + v } else { v };
                }
                t.ops.push(Paso::L);
                t.nums.extend([cx as f32, cy as f32]);
            }
            b'Q' => {
                let mut v = [0.0f64; 4];
                for x in &mut v {
                    *x = numero(&mut k)?;
                }
                if rel {
                    for (j, x) in v.iter_mut().enumerate() {
                        *x += if j % 2 == 0 { cx } else { cy };
                    }
                }
                t.ops.push(Paso::Q);
                t.nums.extend(v.iter().map(|x| *x as f32));
                (cx, cy) = (v[2], v[3]);
            }
            b'C' => {
                let mut v = [0.0f64; 6];
                for x in &mut v {
                    *x = numero(&mut k)?;
                }
                if rel {
                    for (j, x) in v.iter_mut().enumerate() {
                        *x += if j % 2 == 0 { cx } else { cy };
                    }
                }
                t.ops.push(Paso::C);
                t.nums.extend(v.iter().map(|x| *x as f32));
                (cx, cy) = (v[4], v[5]);
            }
            b'Z' => {
                t.ops.push(Paso::Z);
                (cx, cy) = (ix, iy);
                orden = b' ';
                continue;
            }
            _ => return None,
        }
        if t.ops.len() > 2_000_000 {
            return None;
        }
    }
    (!t.ops.is_empty()).then_some(t)
}

// ---------------------------------------------------------------------------
// La reserva en pixeles

/// Lo que decodifica una imagen de dentro (PNG o JPEG) a RGBA sin
/// premultiplicar: `(ancho, alto, pixeles)`.
pub type Decodificar<'a> = &'a dyn Fn(&[u8]) -> Option<(u32, u32, Vec<u8>)>;

pub(crate) fn a_skia(t: &Trayecto) -> Option<tiny_skia::Path> {
    let mut pb = tiny_skia::PathBuilder::new();
    let mut k = 0;
    for o in &t.ops {
        let v = t.nums.get(k..k + o.numeros())?;
        match o {
            Paso::M => pb.move_to(v[0], v[1]),
            Paso::L => pb.line_to(v[0], v[1]),
            Paso::Q => pb.quad_to(v[0], v[1], v[2], v[3]),
            Paso::C => pb.cubic_to(v[0], v[1], v[2], v[3], v[4], v[5]),
            Paso::Z => pb.close(),
        }
        k += o.numeros();
    }
    pb.finish()
}

fn transformacion(m: &Matriz) -> tiny_skia::Transform {
    tiny_skia::Transform::from_row(
        m[0] as f32,
        m[1] as f32,
        m[2] as f32,
        m[3] as f32,
        m[4] as f32,
        m[5] as f32,
    )
}

fn pintura(c: &[f32; 4], alfa: f32) -> tiny_skia::Paint<'static> {
    let mut p = tiny_skia::Paint::default();
    p.set_color_rgba8(
        (c[0] * 255.0).round() as u8,
        (c[1] * 255.0).round() as u8,
        (c[2] * 255.0).round() as u8,
        (c[3] * alfa * 255.0).round().clamp(0.0, 255.0) as u8,
    );
    p.anti_alias = true;
    p
}

/// **La figura en pixeles**, de `ancho_px` de ancho (con su proporcion),
/// transparente donde no hay nada: RGBA sin premultiplicar. Las lineas mas
/// finas que un pixel, de un pixel (como en la pantalla).
pub fn rasterizar(
    d: &Dibujo,
    ancho_px: u32,
    decodificar: Decodificar<'_>,
) -> Option<(u32, u32, Vec<u8>)> {
    let w = ancho_px.clamp(1, 8192);
    let h = ((w as f64 * d.alto / d.ancho).round() as u32).clamp(1, 8192);
    let mut px = tiny_skia::Pixmap::new(w, h)?;
    let (sx, sy) = (w as f64 / d.ancho, h as f64 / d.alto);
    let base: Matriz = [sx, 0.0, 0.0, sy, -d.x0 * sx, -d.y0 * sy];
    for p in &d.piezas {
        // El recorte: la interseccion de los de la cadena.
        let mut mascara: Option<tiny_skia::Mask> = None;
        let mut vacia = false;
        for r in d.cadena_de_recortes(p) {
            let Some(camino) = a_skia(&r.trayecto) else {
                vacia = true;
                break;
            };
            let t = transformacion(&mul(&r.matriz, &base));
            let regla = if r.par_impar {
                tiny_skia::FillRule::EvenOdd
            } else {
                tiny_skia::FillRule::Winding
            };
            match &mut mascara {
                None => {
                    let mut m = tiny_skia::Mask::new(w, h)?;
                    m.fill_path(&camino, regla, true, t);
                    mascara = Some(m);
                }
                Some(m) => m.intersect_path(&camino, regla, true, t),
            }
        }
        if vacia {
            continue;
        }
        match p {
            Pieza::Camino(c) => {
                let Some(camino) = a_skia(&c.trayecto) else {
                    continue;
                };
                let m = mul(&c.matriz, &base);
                let t = transformacion(&m);
                if let Some(color) = &c.relleno {
                    let regla = if c.par_impar {
                        tiny_skia::FillRule::EvenOdd
                    } else {
                        tiny_skia::FillRule::Winding
                    };
                    px.fill_path(&camino, &pintura(color, 1.0), regla, t, mascara.as_ref());
                }
                if let Some(color) = &c.trazo {
                    let escala = (m[0] * m[3] - m[1] * m[2]).abs().sqrt();
                    let mut s = tiny_skia::Stroke {
                        width: c.grosor,
                        miter_limit: c.inglete,
                        line_cap: match c.extremo {
                            Extremo::Plano => tiny_skia::LineCap::Butt,
                            Extremo::Redondo => tiny_skia::LineCap::Round,
                            Extremo::Cuadrado => tiny_skia::LineCap::Square,
                        },
                        line_join: match c.union {
                            Union::Inglete => tiny_skia::LineJoin::Miter,
                            Union::Redonda => tiny_skia::LineJoin::Round,
                            Union::Bisel => tiny_skia::LineJoin::Bevel,
                        },
                        dash: c
                            .guiones
                            .as_ref()
                            .and_then(|g| tiny_skia::StrokeDash::new(g.clone(), c.fase)),
                    };
                    // Menos de un pixel: la linea fina de un pixel.
                    if (c.grosor as f64) * escala < 1.0 {
                        s.width = 0.0;
                    }
                    px.stroke_path(&camino, &pintura(color, 1.0), &s, t, mascara.as_ref());
                }
            }
            Pieza::Imagen(i) => {
                let Some((iw, ih, rgba)) = decodificar(&i.datos) else {
                    continue;
                };
                let Some(img) = pixmap_de(iw, ih, &rgba) else {
                    continue;
                };
                // La imagen va en su caja (x, y, ancho, alto) con su matriz.
                let caja: Matriz = [
                    i.ancho / iw.max(1) as f64,
                    0.0,
                    0.0,
                    i.alto / ih.max(1) as f64,
                    i.x,
                    i.y,
                ];
                let t = transformacion(&mul(&mul(&caja, &i.matriz), &base));
                let pintura = tiny_skia::PixmapPaint {
                    opacity: i.opacidad,
                    quality: tiny_skia::FilterQuality::Bilinear,
                    ..Default::default()
                };
                px.draw_pixmap(0, 0, img.as_ref(), &pintura, t, mascara.as_ref());
            }
        }
    }
    // De premultiplicado a RGBA corriente.
    let mut v = px.take();
    for q in v.chunks_exact_mut(4) {
        let a = q[3] as u32;
        if a > 0 && a < 255 {
            for c in &mut q[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
    Some((w, h, v))
}

fn pixmap_de(w: u32, h: u32, rgba: &[u8]) -> Option<tiny_skia::Pixmap> {
    if rgba.len() < w as usize * h as usize * 4 {
        return None;
    }
    let mut p = tiny_skia::Pixmap::new(w, h)?;
    for (d, s) in p.pixels_mut().iter_mut().zip(rgba.chunks_exact(4)) {
        *d = tiny_skia::ColorU8::from_rgba(s[0], s[1], s[2], s[3]).premultiply();
    }
    Some(p)
}
