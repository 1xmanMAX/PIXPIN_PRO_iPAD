//! **Lo que cada vista de un Revit dibuja encima del modelo** (12-nov-2026, el usuario: «aprovechar todo lo que hay
//! dentro de un Revit: planos, esquemas, elementos»): sus textos, sus cotas con su medida, sus etiquetas con su
//! rótulo, sus líneas y componentes de detalle, sus regiones, las marcas de sección, los niveles y los ejes en un
//! alzado; y de cada lámina, su cajetín relleno, sus ventanas y sus tablas.
//!
//! Va **al lado del modelo leído**, en `<modelo>.px3d.vistas.jsonl`: un renglón de JSON por vista o lámina, que
//! empieza siempre por `{"id":N,`, para que la app encuentre el suyo sin leer los demás (el de arquitectura de
//! muestra son 600 vistas). Todo va ya **en el plano de la vista y en metros** (`x` a la derecha, `y` hacia arriba,
//! desde el origen de la vista): la app solo corta el modelo por ese plano y pone esto encima. En una lámina, en
//! metros de papel.
//!
//! De dónde sale cada cosa: `lector_rvt::anotaciones` (lo que guarda el cuerpo de cada anotación) y
//! `lector_rvt::dibujos` (las rectas, arcos y textos de cada símbolo); aquí se colocan, se les da tamaño con la
//! escala de la vista y se escribe cada rótulo con el parámetro que nombra.

use super::datos::{Objeto, lista, numero, texto};
use lector_rvt::anotaciones::{ClaseCota, Formato, Rotulo};
use lector_rvt::dibujos::{Dibujo, Forma};
use lector_rvt::elementos::ElementoModelo;
use lector_rvt::geometria::modelo::GeometriaModelo;
use lector_rvt::geometria::{aplicar, componer, girar};
use lector_rvt::modelo::Modelo;
use lector_rvt::parametros::ValorParametro;
use lector_rvt::vistas::{ClaseVista, Hoja, Ventana, Vista};
use std::collections::HashMap;
use std::fmt::Write;

/// La versión de este formato (sube si cambia lo que significa un campo).
pub const VERSION: u32 = 1;

const PIE: f64 = 0.3048;
type V3 = [f64; 3];

/// Las capas de lo que se dibuja, en el orden de su número.
pub const CAPAS: [&str; 12] = [
    "Anotacion - Textos",
    "Anotacion - Cotas",
    "Anotacion - Etiquetas",
    "Anotacion - Lineas de detalle",
    "Anotacion - Regiones",
    "Anotacion - Simbolos",
    "Anotacion - Niveles",
    "Anotacion - Ejes",
    "Anotacion - Secciones",
    "Cajetin",
    "Tablas",
    "Simbolos de planta",
];
const TEXTOS: u8 = 0;
const COTAS: u8 = 1;
const ETIQUETAS: u8 = 2;
const DETALLE: u8 = 3;
const REGIONES: u8 = 4;
const SIMBOLOS: u8 = 5;
const NIVELES: u8 = 6;
const EJES: u8 = 7;
const SECCIONES: u8 = 8;
const CAJETIN: u8 = 9;
const TABLAS: u8 = 10;
const DE_PLANTA: u8 = 11;

/// Cuántas rayas, textos y triángulos caben en el renglón de una vista (lo demás se deja: una vista con cien mil
/// rayas de detalle no se abre en un teléfono).
const MAX_RAYAS: usize = 120_000;
const MAX_TEXTOS: usize = 20_000;
const MAX_TRIANGULOS: usize = 60_000;

fn resta(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn suma(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn por(a: V3, k: f64) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn punto(a: V3, b: V3) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn largo(a: V3) -> f64 {
    punto(a, a).sqrt()
}
fn unidad(a: V3) -> V3 {
    let l = largo(a);
    if l > 1e-12 { por(a, 1.0 / l) } else { a }
}

/// El plano de una vista: su origen (pies) y sus ejes (a la derecha, hacia arriba, hacia quien mira).
#[derive(Clone, Copy, Debug)]
pub struct Marco {
    pub o: V3,
    pub x: V3,
    pub y: V3,
    pub z: V3,
}

impl Marco {
    /// Un punto del modelo (pies) en el plano de la vista (metros).
    fn en(&self, p: V3) -> [f64; 2] {
        let d = resta(p, self.o);
        [punto(d, self.x) * PIE, punto(d, self.y) * PIE]
    }
    /// Un vector del modelo en el plano (metros por pie de vector).
    fn dir(&self, v: V3) -> [f64; 2] {
        [punto(v, self.x) * PIE, punto(v, self.y) * PIE]
    }
}

/// Un texto ya colocado.
struct Letrero {
    capa: u8,
    x: f64,
    y: f64,
    alto: f64,
    /// Grados, antihorario.
    giro: f64,
    /// 0 izquierda, 1 derecha, 2 centro.
    h: u8,
    /// 0 arriba, 1 medio, 2 abajo (la línea de base).
    v: u8,
    t: String,
}

/// Lo que se dibuja de una vista, en su plano y en metros.
#[derive(Default)]
struct Lienzo {
    /// capa, x0, y0, x1, y1…
    l: Vec<f64>,
    /// capa, cx, cy, r, a0, a1 (grados, antihorario)…
    a: Vec<f64>,
    t: Vec<Letrero>,
    /// capa, x0, y0, x1, y1, x2, y2…
    r: Vec<f64>,
}

impl Lienzo {
    fn raya(&mut self, capa: u8, p: [f64; 2], q: [f64; 2]) {
        if self.l.len() >= MAX_RAYAS * 5
            || !(p[0].is_finite() && p[1].is_finite() && q[0].is_finite() && q[1].is_finite())
        {
            return;
        }
        if (p[0] - q[0]).abs() < 1e-6 && (p[1] - q[1]).abs() < 1e-6 {
            return;
        }
        self.l.extend([f64::from(capa), p[0], p[1], q[0], q[1]]);
    }
    fn quebrada(&mut self, capa: u8, p: &[[f64; 2]]) {
        for w in p.windows(2) {
            self.raya(capa, w[0], w[1]);
        }
    }
    fn arco(&mut self, capa: u8, c: [f64; 2], r: f64, a0: f64, a1: f64) {
        if self.a.len() >= MAX_RAYAS * 6
            || !(c[0].is_finite()
                && c[1].is_finite()
                && r.is_finite()
                && a0.is_finite()
                && a1.is_finite())
            || r < 1e-6
        {
            return;
        }
        self.a.extend([f64::from(capa), c[0], c[1], r, a0, a1]);
    }
    fn circulo(&mut self, capa: u8, c: [f64; 2], r: f64) {
        self.arco(capa, c, r, 0.0, 360.0);
    }
    #[allow(clippy::too_many_arguments)]
    fn letrero(&mut self, capa: u8, p: [f64; 2], alto: f64, giro: f64, h: u8, v: u8, t: &str) {
        let t = t.trim();
        if t.is_empty()
            || self.t.len() >= MAX_TEXTOS
            || !(p[0].is_finite() && p[1].is_finite() && alto.is_finite() && giro.is_finite())
            || alto < 1e-7
        {
            return;
        }
        let t: String = t
            .chars()
            .take(400)
            .map(|c| if c == '\t' || c == '\n' { ' ' } else { c })
            .collect();
        self.t.push(Letrero {
            capa,
            x: p[0],
            y: p[1],
            alto,
            giro,
            h,
            v,
            t,
        });
    }
    fn triangulo(&mut self, capa: u8, p: [f64; 2], q: [f64; 2], s: [f64; 2]) {
        if self.r.len() >= MAX_TRIANGULOS * 7
            || ![p, q, s]
                .iter()
                .all(|c| c[0].is_finite() && c[1].is_finite())
        {
            return;
        }
        self.r
            .extend([f64::from(capa), p[0], p[1], q[0], q[1], s[0], s[1]]);
    }
    /// Lo de las capas `capas` recortado a la caja `c` (x0, y0, x1, y1): cada raya, a su trozo dentro; cada arco, fuera
    /// si su círculo no toca la caja; cada triángulo, fuera si cae entero a un lado.
    fn recortar(&mut self, capas: &[u8], c: [f64; 4]) {
        let es = |x: f64| capas.contains(&(x as u8));
        let mut l = Vec::with_capacity(self.l.len());
        for k in self.l.chunks_exact(5) {
            if !es(k[0]) {
                l.extend_from_slice(k);
            } else if let Some((p, q)) = recortado([k[1], k[2]], [k[3], k[4]], c) {
                if (p[0] - q[0]).abs() > 1e-6 || (p[1] - q[1]).abs() > 1e-6 {
                    l.extend([k[0], p[0], p[1], q[0], q[1]]);
                }
            }
        }
        self.l = l;
        let mut a = Vec::with_capacity(self.a.len());
        for k in self.a.chunks_exact(6) {
            let fuera = k[1] + k[3] < c[0]
                || k[1] - k[3] > c[2]
                || k[2] + k[3] < c[1]
                || k[2] - k[3] > c[3];
            if !(es(k[0]) && fuera) {
                a.extend_from_slice(k);
            }
        }
        self.a = a;
        let mut r = Vec::with_capacity(self.r.len());
        for k in self.r.chunks_exact(7) {
            let xs = [k[1], k[3], k[5]];
            let ys = [k[2], k[4], k[6]];
            let fuera = xs.iter().all(|x| *x < c[0])
                || xs.iter().all(|x| *x > c[2])
                || ys.iter().all(|y| *y < c[1])
                || ys.iter().all(|y| *y > c[3]);
            if !(es(k[0]) && fuera) {
                r.extend_from_slice(k);
            }
        }
        self.r = r;
    }
    fn vacio(&self) -> bool {
        self.l.is_empty() && self.a.is_empty() && self.t.is_empty() && self.r.is_empty()
    }
    /// La caja de lo dibujado.
    fn caja(&self) -> Option<[f64; 4]> {
        let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        let mut pon = |x: f64, y: f64| {
            c[0] = c[0].min(x);
            c[1] = c[1].min(y);
            c[2] = c[2].max(x);
            c[3] = c[3].max(y);
        };
        for k in self.l.chunks_exact(5) {
            pon(k[1], k[2]);
            pon(k[3], k[4]);
        }
        for k in self.a.chunks_exact(6) {
            pon(k[1] - k[3], k[2] - k[3]);
            pon(k[1] + k[3], k[2] + k[3]);
        }
        (c[0] <= c[2]).then_some(c)
    }
}

/// El trozo del segmento `p`–`q` dentro de la caja `c` (x0, y0, x1, y1), o `None` si queda fuera (Liang-Barsky).
fn recortado(p: [f64; 2], q: [f64; 2], c: [f64; 4]) -> Option<([f64; 2], [f64; 2])> {
    let (dx, dy) = (q[0] - p[0], q[1] - p[1]);
    let (mut t0, mut t1) = (0.0f64, 1.0f64);
    for (a, b) in [
        (-dx, p[0] - c[0]),
        (dx, c[2] - p[0]),
        (-dy, p[1] - c[1]),
        (dy, c[3] - p[1]),
    ] {
        if a == 0.0 {
            if b < 0.0 {
                return None;
            }
            continue;
        }
        let r = b / a;
        if a < 0.0 {
            if r > t1 {
                return None;
            }
            t0 = t0.max(r);
        } else {
            if r < t0 {
                return None;
            }
            t1 = t1.min(r);
        }
    }
    Some((
        [p[0] + dx * t0, p[1] + dy * t0],
        [p[0] + dx * t1, p[1] + dy * t1],
    ))
}

/// Un número con hasta cinco decimales (una lámina va en metros de papel: hace falta la centésima de milímetro).
fn fino(x: f64) -> String {
    if !x.is_finite() {
        return "0".into();
    }
    let r = (x * 100_000.0).round() / 100_000.0;
    if r == r.trunc() && r.abs() < 1e15 {
        return format!("{}", r as i64);
    }
    let mut s = format!("{r:.5}");
    while s.ends_with('0') {
        s.pop();
    }
    s
}

fn lista_fina(v: &[f64], cada: usize) -> String {
    let mut o = String::with_capacity(v.len() * 8);
    o.push('[');
    for (i, x) in v.iter().enumerate() {
        if i > 0 {
            o.push(',');
        }
        if i % cada == 0 {
            let _ = write!(o, "{}", *x as i64);
        } else {
            o.push_str(&fino(*x));
        }
    }
    o.push(']');
    o
}

// ---------------------------------------------------------------------------------------------------- medidas

/// Una longitud en pies, como la escribe el proyecto (sin la unidad, como en una cota).
pub fn longitud(pies: f64, f: Option<&Formato>) -> String {
    let (unidad, precision) = f
        .map(|f| (f.unidad.as_str(), f.precision))
        .unwrap_or(("meters", 0.01));
    let en = |k: f64| redondeado(pies * k, precision);
    match unidad {
        "millimeters" => en(304.8),
        "centimeters" => en(30.48),
        "decimeters" => en(3.048),
        "meters" | "metersCentimeters" => en(PIE),
        "feet" | "usSurveyFeet" => en(1.0),
        "inches" => en(12.0),
        "feetFractionalInches" | "fractionalInches" => {
            pies_y_pulgadas(pies, unidad == "fractionalInches")
        }
        _ => redondeado(pies * PIE, 0.01),
    }
}

/// Un área en pies cuadrados, como la escribe el proyecto (con su unidad, como en la etiqueta de una habitación).
pub fn area(pies2: f64, f: Option<&Formato>) -> String {
    let (unidad, precision) = f
        .map(|f| (f.unidad.as_str(), f.precision))
        .unwrap_or(("squareMeters", 0.01));
    match unidad {
        "squareFeet" => format!("{} SF", redondeado(pies2, precision)),
        _ => format!(
            "{} m²",
            redondeado(
                pies2 * PIE * PIE,
                if unidad == "squareMeters" {
                    precision
                } else {
                    0.01
                }
            )
        ),
    }
}

/// `x` redondeado a `paso` (0,01; 1; 5…), con los decimales que el paso pide.
fn redondeado(x: f64, paso: f64) -> String {
    if !x.is_finite() {
        return String::new();
    }
    let paso = if paso.is_finite() && paso > 1e-9 {
        paso
    } else {
        0.01
    };
    let r = (x / paso).round() * paso;
    let mut decimales = 0;
    let mut p = paso;
    while decimales < 6 && (p - p.round()).abs() > 1e-9 {
        p *= 10.0;
        decimales += 1;
    }
    let r = if r == 0.0 { 0.0 } else { r };
    format!("{r:.decimales$}")
}

/// 12' - 6 1/2" (al 1/16 de pulgada).
fn pies_y_pulgadas(pies: f64, solo_pulgadas: bool) -> String {
    let signo = if pies < 0.0 { "-" } else { "" };
    let dieciseisavos = (pies.abs() * 12.0 * 16.0).round() as i64;
    let (enteras, resto) = (dieciseisavos / 16, dieciseisavos % 16);
    let fraccion = |r: i64| -> String {
        if r == 0 {
            return String::new();
        }
        let (mut n, mut d) = (r, 16);
        while n % 2 == 0 {
            n /= 2;
            d /= 2;
        }
        format!(" {n}/{d}")
    };
    if solo_pulgadas {
        return format!("{signo}{enteras}{}\"", fraccion(resto));
    }
    format!(
        "{signo}{}' - {}{}\"",
        enteras / 12,
        enteras % 12,
        fraccion(resto)
    )
}

// ---------------------------------------------------------------------------------------------------- el dibujo

/// Lo que hace falta para dibujar: el modelo, su geometría y los índices.
pub struct Fuente<'a> {
    pub m: &'a Modelo,
    pub g: &'a GeometriaModelo,
    vista: HashMap<u32, &'a Vista>,
    /// De cada vista: la lámina y la ventana en que está.
    en_hoja: HashMap<u32, (&'a Hoja, &'a Ventana)>,
    /// El área de cada habitación (pies cuadrados), de su sólido.
    areas: HashMap<u32, f64>,
    proyecto: Option<&'a ElementoModelo>,
}

/// Con qué se rellena un rótulo.
#[derive(Clone, Copy, Default)]
struct Contexto<'a> {
    /// El elemento del que habla (lo etiquetado, o el propio ejemplar).
    elemento: Option<&'a ElementoModelo>,
    /// La vista de la que habla (el título de una ventana, la cabeza de una sección).
    vista: Option<&'a Vista>,
    /// La lámina (un cajetín).
    hoja: Option<&'a Hoja>,
}

impl<'a> Fuente<'a> {
    pub fn nueva(m: &'a Modelo, g: &'a GeometriaModelo) -> Self {
        let vista: HashMap<u32, &Vista> = m.vistas.iter().map(|v| (v.id, v)).collect();
        let mut en_hoja = HashMap::new();
        for h in &m.hojas {
            for w in &h.ventanas {
                if let Some(v) = w.vista {
                    en_hoja.entry(v).or_insert((h, w));
                }
            }
        }
        // El área de una habitación: la de las caras de su sólido que miran hacia abajo (su suelo).
        let mut areas = HashMap::new();
        for e in m.elementos.iter().filter(|e| e.clase == "RoomElem") {
            let malla = g.mundo(e.id);
            let mut a = 0.0f64;
            for t in malla.indices.chunks_exact(3) {
                let p = |i: u32| {
                    malla
                        .posiciones
                        .get(i as usize)
                        .map(|q| [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])])
                };
                let (Some(p0), Some(p1), Some(p2)) = (p(t[0]), p(t[1]), p(t[2])) else {
                    continue;
                };
                let (u, v) = (resta(p1, p0), resta(p2, p0));
                let nz = u[0] * v[1] - u[1] * v[0];
                let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], nz];
                // Horizontal y hacia abajo.
                if nz < 0.0 && nz.abs() > 0.999 * largo(n) {
                    a += -nz / 2.0;
                }
            }
            if a > 0.01 {
                areas.insert(e.id, a);
            }
        }
        Fuente {
            m,
            g,
            vista,
            en_hoja,
            areas,
            proyecto: m.elementos.iter().find(|e| e.clase == "ProjectInfo"),
        }
    }

    fn formato_de_cota(&self, estilo: Option<u32>) -> Option<&Formato> {
        let a = &self.m.anotaciones;
        estilo
            .and_then(|s| {
                a.formatos_de_cota
                    .binary_search_by_key(&s, |x| x.0)
                    .ok()
                    .map(|i| &a.formatos_de_cota[i].1)
            })
            .or(a.longitud.as_ref())
    }

    /// El valor de un parámetro de un elemento (o de su tipo), como se escribe en un plano.
    fn parametro(&self, e: &ElementoModelo, id: i64) -> Option<String> {
        fn de(x: &ElementoModelo, id: i64) -> Option<&lector_rvt::parametros::Parametro> {
            x.parametros.iter().find(|p| p.id == id)
        }
        let del_tipo = e
            .tipo
            .and_then(|t| self.m.elemento(t))
            .and_then(|t| de(t, id));
        // Un cero en el ejemplar (el ancho de una puerta, que es de su tipo) no dice nada si el tipo dice otra cosa.
        let suyo = de(e, id).filter(|p| {
            !(matches!(p.valor, ValorParametro::Real(x) if x == 0.0) && del_tipo.is_some())
        });
        let p = suyo.or(del_tipo)?;
        // Un parámetro de familia o compartido sin especie es de texto (Comments, Finish, Tail Note, Label…): vacío,
        // Revit lo guarda como un cero y no escribe nada (salía un «0» suelto en las soldaduras y las cajas de detalle).
        if texto_vacio(&p.valor, self.definicion(id)) {
            return None;
        }
        self.valor(id, &p.valor)
    }

    /// La definición de un parámetro del proyecto, de familia o compartido (los integrados no tienen).
    fn definicion(&self, id: i64) -> Option<&lector_rvt::parametros::Definicion> {
        let i = u32::try_from(id).ok()?;
        self.m
            .definiciones
            .binary_search_by_key(&i, |d| d.id)
            .ok()
            .map(|k| &self.m.definiciones[k])
    }

    fn valor(&self, id: i64, v: &ValorParametro) -> Option<String> {
        match v {
            ValorParametro::Texto(t) => {
                let t = t.trim();
                (!t.is_empty()).then(|| t.to_string())
            }
            ValorParametro::Real(x) if !x.is_finite() => None,
            ValorParametro::Real(x) => {
                let especie = u32::try_from(id)
                    .ok()
                    .and_then(|i| self.m.definiciones.binary_search_by_key(&i, |d| d.id).ok())
                    .and_then(|k| self.m.definiciones[k].especie.as_deref());
                let especie = especie.map(|e| {
                    e.rsplit(':')
                        .next()
                        .unwrap_or(e)
                        .split('-')
                        .next()
                        .unwrap_or(e)
                });
                Some(match especie {
                    Some("length" | "distance" | "sheetLength" | "sectionDimension") => {
                        longitud(*x, self.m.anotaciones.longitud.as_ref())
                    }
                    Some("area") => area(*x, self.m.anotaciones.area.as_ref()),
                    Some("angle" | "rotationAngle") => {
                        format!("{}°", redondeado(x.to_degrees(), 0.01))
                    }
                    _ if lector_rvt::parametros::es_longitud(id) => {
                        longitud(*x, self.m.anotaciones.longitud.as_ref())
                    }
                    _ => numero(*x),
                })
            }
            ValorParametro::Entero(x) => Some(x.to_string()),
            ValorParametro::Id(x) => u32::try_from(*x)
                .ok()
                .filter(|x| *x > 0)
                .and_then(|x| self.m.nombre(x))
                .map(str::to_string),
        }
    }

    /// La escala de una vista, como se escribe («1 : 100»).
    fn escala_escrita(v: &Vista) -> Option<String> {
        v.escala
            .filter(|e| *e > 0.0 && *e <= 1.0)
            .map(|e| format!("1 : {}", (1.0 / e).round() as i64))
    }

    /// Lo que escribe un parámetro de un rótulo.
    fn rotulado(&self, c: &Contexto<'_>, id: i64) -> Option<String> {
        let no_vacio = |s: Option<&str>| {
            s.map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        // La lámina.
        if let Some(h) = c.hoja {
            let k = &h.cajetin;
            match id {
                -1007400 => return no_vacio(Some(&h.nombre)),
                -1007401 => return no_vacio(h.numero.as_deref()),
                -1007402 => {
                    // La escala de sus vistas: la de todas si es una sola.
                    let mut e: Vec<String> = h
                        .ventanas
                        .iter()
                        .filter_map(|w| self.vista.get(&w.vista?))
                        .filter(|v| {
                            v.clase != ClaseVista::Tabla
                                && v.clase != ClaseVista::Leyenda
                                && v.clase != ClaseVista::Render
                                && v.clase != ClaseVista::Vista3d
                        })
                        .filter_map(|v| Self::escala_escrita(v))
                        .collect();
                    e.sort();
                    e.dedup();
                    return match e.len() {
                        0 => None,
                        1 => e.pop(),
                        _ => Some("As indicated".to_string()),
                    };
                }
                -1007403 => return no_vacio(k.fecha_emision.as_deref()),
                -1007404 => return no_vacio(k.dibujado_por.as_deref()),
                -1007405 => return no_vacio(k.comprobado_por.as_deref()),
                -1007406 => return no_vacio(k.disenado_por.as_deref()),
                -1007407 => return no_vacio(k.aprobado_por.as_deref()),
                _ => {}
            }
        }
        // La vista (el título de una ventana, la cabeza de una sección o de un alzado).
        if let Some(v) = c.vista {
            match id {
                -1005203 | -1005112 => return no_vacio(Some(&v.nombre)),
                -1005204 => return Self::escala_escrita(v),
                -1005201 | -1006602 => {
                    return self
                        .en_hoja
                        .get(&v.id)
                        .and_then(|(_, w)| no_vacio(w.numero_detalle.as_deref()));
                }
                -1006601 => {
                    return self
                        .en_hoja
                        .get(&v.id)
                        .and_then(|(h, _)| no_vacio(h.numero.as_deref()));
                }
                _ => {}
            }
        }
        if let Some(e) = c.elemento {
            match id {
                // Un nivel o un eje: su nombre y su cota.
                -1008000 => return no_vacio(e.nombre.as_deref()),
                -1007102 => {
                    return self
                        .m
                        .niveles
                        .iter()
                        .find(|n| n.id == e.id)
                        .map(|n| longitud(n.cota_pies, self.m.anotaciones.longitud.as_ref()));
                }
                // El área de una habitación.
                -1006902 => {
                    return self
                        .areas
                        .get(&e.id)
                        .map(|a| area(*a, self.m.anotaciones.area.as_ref()));
                }
                // Familia y tipo, tipo, familia.
                -1002052 | -1002050 | -1002051 | -1002001 | -1002002 => {
                    let tipo = e.tipo.and_then(|t| self.m.nombre(t));
                    let familia = e
                        .familia
                        .and_then(|f| self.m.familias.iter().find(|x| x.id == f))
                        .map(|f| f.nombre.as_str());
                    return match id {
                        -1002050 | -1002001 => no_vacio(tipo),
                        -1002051 | -1002002 => no_vacio(familia),
                        _ => no_vacio(Some(
                            &[familia, tipo]
                                .iter()
                                .flatten()
                                .copied()
                                .collect::<Vec<_>>()
                                .join(": "),
                        )),
                    };
                }
                _ => {}
            }
            if let Some(x) = self.parametro(e, id) {
                return Some(x);
            }
        }
        // Los datos del proyecto (en un cajetín).
        self.proyecto.and_then(|p| self.parametro(p, id))
    }

    /// Lo que una columna de una tabla escribe de un elemento.
    pub(super) fn de_elemento(&self, e: &ElementoModelo, parametro: i64) -> Option<String> {
        self.rotulado(
            &Contexto {
                elemento: Some(e),
                vista: None,
                hoja: None,
            },
            parametro,
        )
    }

    /// Lo que una columna de la lista de láminas escribe de una.
    pub(super) fn de_hoja(
        &self,
        h: &Hoja,
        e: Option<&ElementoModelo>,
        parametro: i64,
    ) -> Option<String> {
        self.rotulado(
            &Contexto {
                elemento: e,
                vista: None,
                hoja: Some(h),
            },
            parametro,
        )
    }

    /// El texto entero de un rótulo.
    fn texto_de_rotulo(&self, c: &Contexto<'_>, r: &Rotulo) -> String {
        let mut o = String::new();
        for p in &r.partes {
            let Some(v) = self.rotulado(c, p.parametro) else {
                continue;
            };
            if p.salto && !o.is_empty() {
                o.push('\n');
            } else if !o.is_empty() {
                for _ in 0..p.espacios.clamp(0, 8) {
                    o.push(' ');
                }
            }
            o.push_str(&p.prefijo);
            o.push_str(&v);
            o.push_str(&p.sufijo);
        }
        o
    }
}

/// El dibujo de un símbolo (o de un elemento con rectas propias) puesto con `t` (de sus coordenadas al modelo, en
/// pies) en el plano `mc`. `papel`: cuánto mide en el modelo un pie de papel del símbolo (para el alto de sus
/// letras). `eje`: por dónde mira la vista (para lo que solo se ve mirando por un eje); `None`, todo.
#[allow(clippy::too_many_arguments)]
fn poner_dibujo(
    l: &mut Lienzo,
    f: &Fuente<'_>,
    mc: &Marco,
    d: &Dibujo,
    t: &[f64; 12],
    capa: u8,
    papel: f64,
    solo_condicionado: bool,
    prof: usize,
) {
    let se_ve = |solo: Option<[f32; 3]>| -> bool {
        match solo {
            None => !solo_condicionado,
            Some(e) => {
                let v = unidad(girar(
                    t,
                    [f64::from(e[0]), f64::from(e[1]), f64::from(e[2])],
                ));
                punto(v, mc.z).abs() > 0.99
            }
        }
    };
    for c in &d.curvas {
        // Las «líneas invisibles» de una familia (las guías con que se alinean los rótulos de un cajetín) no se
        // dibujan: en Revit solo se ven editando la familia (el usuario, 13-nov-2026: los rótulos del cajetín salían
        // tachados por una raya y con otra vertical pasando por el principio de todos).
        if !se_ve(c.solo_por) || es_invisible(f, c.estilo) {
            continue;
        }
        poner_forma(l, mc, &c.forma, t, capa);
    }
    for x in &d.textos {
        // «?» solo es lo que Revit pinta en un rótulo sin valor (guardado así en el gráfico del símbolo): el valor de
        // verdad lo pone `poner_rotulos`, y un «?» suelto en una planta no dice nada.
        if !se_ve(x.solo_por) || x.texto.trim() == "?" {
            continue;
        }
        // En un símbolo va en pies de papel (`papel` = 1 y su escala 1); en el modelo, por la escala que diga.
        let factor = if (x.escala - 1.0).abs() > 1e-9 {
            x.escala
        } else {
            papel
        };
        let ex = girar(t, x.x);
        let (alto, ancho) = (x.alto * factor, x.ancho * factor);
        let dx = mc.dir(ex);
        let giro = dx[1].atan2(dx[0]).to_degrees();
        let corrido = match x.alineacion {
            1 => ancho,
            2 => ancho / 2.0,
            _ => 0.0,
        };
        // Partido en renglones que caben en el ancho de su caja, como lo escribe Revit (la nota de las cajas de detalle
        // de las muestras salía en un solo renglón que se salía de su vista y pisaba el cajetín).
        for (n, renglon) in renglones(&x.texto, x.alto, x.ancho).iter().enumerate() {
            // Cada renglón, un alto y medio más abajo.
            let p = suma(
                x.origen,
                suma(por(x.x, corrido), por(x.y, -(n as f64) * 1.5 * alto)),
            );
            l.letrero(
                capa,
                mc.en(aplicar(t, p)),
                alto * largo(ex) * PIE,
                giro,
                x.alineacion,
                0,
                renglon,
            );
        }
    }
    // El relleno (las caras que solo se ven en planta): sus triángulos.
    // (No el de lo que las familias del modelo dibujan en planta: son máscaras que tapan, cientos de miles.)
    if !solo_condicionado && !d.relleno.vacia() && se_ve(Some([0.0, 0.0, 1.0])) {
        let p = |i: u32| {
            d.relleno.posiciones.get(i as usize).map(|q| {
                mc.en(aplicar(
                    t,
                    [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])],
                ))
            })
        };
        for tr in d.relleno.indices.chunks_exact(3) {
            if let (Some(a), Some(b), Some(c)) = (p(tr[0]), p(tr[1]), p(tr[2])) {
                l.triangulo(capa, a, b, c);
            }
        }
    }
    // Las regiones de relleno sólido del símbolo (13-nov-2026, el usuario: los puntos de las barras del detalle
    // «Drilled Pier» desaparecieron con las líneas invisibles: en Revit son círculos rellenos, no sus contornos). Las
    // máscaras y las tramas no: ver `lector_rvt::dibujos::Relleno`.
    if !solo_condicionado && !d.macizo.vacia() {
        poner_malla(l, mc, &d.macizo, t, capa);
    }
    if prof < 4 {
        for an in &d.anidados {
            if !se_ve(an.solo_por) {
                continue;
            }
            let tt = componer(t, &an.transformacion);
            poner_elemento(l, f, mc, an.simbolo, &tt, capa, papel, false, prof + 1);
        }
    }
}

/// Los triángulos de `m` puestos con `t` en el plano `mc` (los que de canto no tapan nada, fuera).
fn poner_malla(
    l: &mut Lienzo,
    mc: &Marco,
    m: &lector_rvt::geometria::Malla,
    t: &[f64; 12],
    capa: u8,
) {
    let p = |i: u32| {
        m.posiciones.get(i as usize).map(|q| {
            mc.en(aplicar(
                t,
                [f64::from(q[0]), f64::from(q[1]), f64::from(q[2])],
            ))
        })
    };
    for tr in m.indices.chunks_exact(3) {
        if let (Some(a), Some(b), Some(c)) = (p(tr[0]), p(tr[1]), p(tr[2])) {
            let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
            if area.abs() > 1e-12 {
                l.triangulo(capa, a, b, c);
            }
        }
    }
}

/// Lo 2D de un elemento con su gráfico (sus rectas y las de los símbolos de sus ejemplares).
#[allow(clippy::too_many_arguments)]
fn poner_elemento(
    l: &mut Lienzo,
    f: &Fuente<'_>,
    mc: &Marco,
    id: u32,
    t: &[f64; 12],
    capa: u8,
    papel: f64,
    solo_condicionado: bool,
    prof: usize,
) {
    if prof > 6 {
        return;
    }
    let Some(g) = f.g.elementos.get(&id) else {
        return;
    };
    if let Some(d) = g.dibujo.as_deref() {
        poner_dibujo(l, f, mc, d, t, capa, papel, solo_condicionado, prof);
    }
    for e in &g.ejemplares {
        let tt = componer(t, &e.transformacion);
        poner_elemento(
            l,
            f,
            mc,
            e.simbolo,
            &tt,
            capa,
            papel,
            solo_condicionado,
            prof + 1,
        );
    }
}

/// `OST_InvisibleLines`: el estilo de las «líneas invisibles».
const LINEAS_INVISIBLES: i64 = -2000064;

/// Si el estilo gráfico `estilo` (un `GStyleElem`) es el de las líneas invisibles.
fn es_invisible(f: &Fuente<'_>, estilo: u32) -> bool {
    estilo != 0
        && f.m
            .estilo(estilo)
            .is_some_and(|e| e.categoria == Some(LINEAS_INVISIBLES))
}

const IDENTIDAD: [f64; 12] = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0];

fn poner_forma(l: &mut Lienzo, mc: &Marco, forma: &Forma, t: &[f64; 12], capa: u8) {
    match forma {
        Forma::Linea([p, q]) => l.raya(capa, mc.en(aplicar(t, *p)), mc.en(aplicar(t, *q))),
        Forma::Poli(p) => {
            let q: Vec<[f64; 2]> = p.iter().map(|x| mc.en(aplicar(t, *x))).collect();
            l.quebrada(capa, &q);
        }
        Forma::Arco { c, x, y, r, t0, t1 } => poner_elipse(
            l,
            mc,
            aplicar(t, *c),
            por(girar(t, *x), *r),
            por(girar(t, *y), *r),
            *t0,
            *t1,
            capa,
        ),
        Forma::Elipse {
            c,
            x,
            y,
            rx,
            ry,
            t0,
            t1,
        } => poner_elipse(
            l,
            mc,
            aplicar(t, *c),
            por(girar(t, *x), *rx),
            por(girar(t, *y), *ry),
            *t0,
            *t1,
            capa,
        ),
    }
}

/// `c + cos t·ex + sin t·ey` de `t0` a `t1` (entero si no hay tramo): un arco de verdad si en el plano de la vista
/// es un círculo; si no, una quebrada.
#[allow(clippy::too_many_arguments)]
fn poner_elipse(l: &mut Lienzo, mc: &Marco, c: V3, ex: V3, ey: V3, t0: f64, t1: f64, capa: u8) {
    let entero = (t1 - t0).abs() < 1e-9 || (t1 - t0).abs() >= std::f64::consts::TAU - 1e-9;
    let (t0, t1) = if entero {
        (0.0, std::f64::consts::TAU)
    } else if t1 < t0 {
        (t0, t1 + std::f64::consts::TAU)
    } else {
        (t0, t1)
    };
    let (x2, y2) = (mc.dir(ex), mc.dir(ey));
    let (rx, ry) = (x2[0].hypot(x2[1]), y2[0].hypot(y2[1]));
    let centro = mc.en(c);
    let cruz = x2[0] * y2[1] - x2[1] * y2[0];
    let recto =
        (x2[0] * y2[0] + x2[1] * y2[1]).abs() < 1e-6 * rx.max(ry).max(1e-9) * rx.max(ry).max(1e-9);
    if rx > 1e-7 && (rx - ry).abs() < 1e-6 * rx.max(1.0) && recto {
        if entero {
            l.circulo(capa, centro, rx);
            return;
        }
        let base = x2[1].atan2(x2[0]);
        let (a0, a1) = if cruz > 0.0 {
            (base + t0, base + t1)
        } else {
            (base - t1, base - t0)
        };
        l.arco(capa, centro, rx, a0.to_degrees(), a1.to_degrees());
        return;
    }
    let pasos = (((t1 - t0).abs() / (std::f64::consts::PI / 18.0)).ceil() as usize).clamp(2, 72);
    let mut p = Vec::with_capacity(pasos + 1);
    for k in 0..=pasos {
        let a = t0 + (t1 - t0) * k as f64 / pasos as f64;
        p.push([
            centro[0] + a.cos() * x2[0] + a.sin() * y2[0],
            centro[1] + a.cos() * x2[1] + a.sin() * y2[1],
        ]);
    }
    l.quebrada(capa, &p);
}

/// Si `v` es lo que Revit guarda en un parámetro de texto vacío: un cero en uno con definición y sin especie (los de
/// texto de una familia o compartidos no la dicen; los de medida, sí).
fn texto_vacio(v: &ValorParametro, d: Option<&lector_rvt::parametros::Definicion>) -> bool {
    matches!(v, ValorParametro::Real(x) if *x == 0.0) && d.is_some_and(|d| d.especie.is_none())
}

/// La matriz que pone un símbolo de papel en el modelo: en `p`, con el papel sobre el plano de la vista, girado
/// `giro` y a la escala de la vista (`k` pies de modelo por pie de papel).
fn de_papel(mc: &Marco, p: V3, giro: f64, k: f64) -> [f64; 12] {
    let (s, c) = giro.sin_cos();
    let ex = por(suma(por(mc.x, c), por(mc.y, s)), k);
    let ey = por(suma(por(mc.x, -s), por(mc.y, c)), k);
    let ez = por(mc.z, k);
    [
        ex[0], ey[0], ez[0], ex[1], ey[1], ez[1], ex[2], ey[2], ez[2], p[0], p[1], p[2],
    ]
}

/// Los rótulos de un símbolo puesto con `t`.
#[allow(clippy::too_many_arguments)]
fn poner_rotulos(
    l: &mut Lienzo,
    f: &Fuente<'_>,
    mc: &Marco,
    simbolo: u32,
    t: &[f64; 12],
    capa: u8,
    papel: f64,
    c: &Contexto<'_>,
) -> usize {
    let mut puestos = 0;
    for r in f.m.anotaciones.rotulos_de(simbolo) {
        let texto = f.texto_de_rotulo(c, r);
        if texto.trim().is_empty() {
            continue;
        }
        let ex = girar(t, r.base);
        let k = largo(ex) * papel;
        let alto_papel = r
            .tipo
            .and_then(|x| f.m.anotaciones.alto_de(x))
            .unwrap_or(0.0078);
        let dx = mc.dir(ex);
        let giro = dx[1].atan2(dx[0]).to_degrees();
        let renglones: Vec<&str> = texto.split('\n').collect();
        let n = renglones.len() as f64;
        for (i, renglon) in renglones.iter().enumerate() {
            // Con varios renglones, repartidos alrededor de su punto según su alineación vertical.
            let salto = 1.5 * alto_papel * papel;
            let baja = match r.vertical {
                1 => (i as f64 - (n - 1.0) / 2.0) * salto,
                2 => (i as f64 - (n - 1.0)) * salto,
                _ => i as f64 * salto,
            };
            let p = suma(r.origen, por(unidad(r.arriba), -baja));
            l.letrero(
                capa,
                mc.en(aplicar(t, p)),
                alto_papel * k * PIE,
                giro,
                r.alineacion,
                r.vertical,
                renglon,
            );
            puestos += 1;
        }
    }
    puestos
}

/// Un texto partido en renglones que caben en `ancho` (a ojo: una letra mide 0,6 de su alto).
fn renglones(t: &str, alto: f64, ancho: f64) -> Vec<String> {
    let caben = if ancho > alto {
        ((ancho / (alto * 0.55)) * 1.15).floor() as usize
    } else {
        usize::MAX
    };
    let mut o = Vec::new();
    for parrafo in t.split('\n') {
        let mut r = String::new();
        for palabra in parrafo.split(' ') {
            if !r.is_empty() && r.chars().count() + 1 + palabra.chars().count() > caben {
                o.push(std::mem::take(&mut r));
            }
            if !r.is_empty() {
                r.push(' ');
            }
            r.push_str(palabra);
        }
        o.push(r);
    }
    o
}

/// Una punta de flecha rellena en `p`, viniendo desde `desde`.
fn punta(l: &mut Lienzo, capa: u8, p: [f64; 2], desde: [f64; 2], tam: f64) {
    let (dx, dy) = (desde[0] - p[0], desde[1] - p[1]);
    let n = dx.hypot(dy);
    if n < 1e-9 {
        return;
    }
    let (ux, uy) = (dx / n, dy / n);
    let a = [
        p[0] + ux * tam - uy * tam * 0.28,
        p[1] + uy * tam + ux * tam * 0.28,
    ];
    let b = [
        p[0] + ux * tam + uy * tam * 0.28,
        p[1] + uy * tam - ux * tam * 0.28,
    ];
    l.triangulo(capa, p, a, b);
}

/// Las anotaciones propias de una vista (lo que tiene a esa vista por dueña).
fn anotar(l: &mut Lienzo, f: &Fuente<'_>, v: &Vista, mc: &Marco, de_la_vista: &PorVista<'_>) {
    let a = &f.m.anotaciones;
    let escala = v.escala.filter(|e| *e > 0.0).unwrap_or(0.01);
    // Pies de modelo por pie de papel.
    let k = 1.0 / escala;
    let mm = k / 304.8;
    // --- Notas de texto ---
    for n in de_la_vista
        .notas
        .get(&v.id)
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        let alto_papel = n.tipo.and_then(|t| a.alto_de(t)).unwrap_or(0.0082);
        let alto = alto_papel * k;
        let dx = mc.dir(n.base);
        let giro = dx[1].atan2(dx[0]).to_degrees();
        let ancho = n.ancho * k;
        let corrido = match n.alineacion {
            1 => ancho,
            2 => ancho / 2.0,
            _ => 0.0,
        };
        let arriba = unidad(n.arriba);
        for (i, r) in renglones(&n.texto, alto, ancho).iter().enumerate() {
            let p = suma(
                suma(n.origen, por(unidad(n.base), corrido)),
                por(arriba, -(i as f64) * 1.5 * alto),
            );
            l.letrero(TEXTOS, mc.en(p), alto * PIE, giro, n.alineacion, 0, r);
        }
        for fl in &n.flechas {
            let (p, c, an) = (mc.en(fl.punta), mc.en(fl.codo), mc.en(fl.ancla));
            l.raya(TEXTOS, p, c);
            l.raya(TEXTOS, c, an);
            punta(l, TEXTOS, p, c, 2.5 * mm * PIE);
        }
    }
    // --- Cotas ---
    for c in de_la_vista
        .cotas
        .get(&v.id)
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        let alto = c.estilo.and_then(|s| a.alto_de(s)).unwrap_or(0.0078) * k;
        let formato = f.formato_de_cota(c.estilo);
        match c.clase {
            ClaseCota::Lineal | ClaseCota::LongitudDeArco => {
                let Some((o, d)) = c.linea else { continue };
                let d = unidad(d);
                if largo(d) < 0.5 {
                    continue;
                }
                // Cada punto acotado, llevado a la línea de cota.
                let mut pies: Vec<(f64, V3)> = c
                    .puntos
                    .iter()
                    .map(|p| (punto(resta(*p, o), d), *p))
                    .collect();
                pies.sort_by(|x, y| x.0.total_cmp(&y.0));
                let d2 = mc.dir(d);
                let n2 = d2[0].hypot(d2[1]);
                if n2 < 1e-9 || pies.len() < 2 {
                    continue;
                }
                let (ux, uy) = (d2[0] / n2, d2[1] / n2);
                let marca = 1.4 * mm * PIE;
                let (ini, fin) = (pies[0].0, pies[pies.len() - 1].0);
                let extra = 2.0 * mm;
                l.raya(
                    COTAS,
                    mc.en(suma(o, por(d, ini - extra))),
                    mc.en(suma(o, por(d, fin + extra))),
                );
                for (s, p) in &pies {
                    let en_linea = suma(o, por(d, *s));
                    let (q, r) = (mc.en(en_linea), mc.en(*p));
                    // La línea de referencia, desde cerca del punto hasta pasar un poco la cota.
                    let (vx, vy) = (q[0] - r[0], q[1] - r[1]);
                    let lv = vx.hypot(vy);
                    if lv > 3.0 * mm * PIE {
                        let (wx, wy) = (vx / lv, vy / lv);
                        l.raya(
                            COTAS,
                            [r[0] + wx * 1.5 * mm * PIE, r[1] + wy * 1.5 * mm * PIE],
                            [q[0] + wx * 2.0 * mm * PIE, q[1] + wy * 2.0 * mm * PIE],
                        );
                    }
                    // La marca: una raya a 45°.
                    let (tx, ty) = ((ux - uy) * marca, (uy + ux) * marca);
                    l.raya(COTAS, [q[0] - tx, q[1] - ty], [q[0] + tx, q[1] + ty]);
                }
                // El número de cada tramo: sobre la línea, en su sitio.
                let mut giro = uy.atan2(ux).to_degrees();
                if giro > 90.0 + 1e-6 || giro <= -90.0 + 1e-6 {
                    giro += 180.0;
                }
                let g = giro.to_radians();
                let (nx, ny) = (-g.sin(), g.cos());
                for tr in &c.tramos {
                    if tr.valor < 0.0 && c.tramos.len() > 1 {
                        continue;
                    }
                    let s = punto(resta(tr.origen, o), d);
                    let q = mc.en(suma(o, por(d, s)));
                    let sep = 0.9 * mm * PIE;
                    l.letrero(
                        COTAS,
                        [q[0] + nx * sep, q[1] + ny * sep],
                        alto * PIE,
                        giro,
                        2,
                        2,
                        &longitud(tr.valor.abs(), formato),
                    );
                }
            }
            ClaseCota::Radial => {
                let (Some(centro), Some(tr)) = (c.centro, c.tramos.first()) else {
                    continue;
                };
                let en_arco = c.puntos.first().copied().unwrap_or(tr.origen);
                let (pc, pa, pt) = (mc.en(centro), mc.en(en_arco), mc.en(tr.origen));
                l.raya(COTAS, pc, pa);
                l.raya(COTAS, pa, pt);
                punta(l, COTAS, pa, pc, 2.5 * mm * PIE);
                l.letrero(
                    COTAS,
                    pt,
                    alto * PIE,
                    0.0,
                    0,
                    2,
                    &format!("R {}", longitud(tr.valor.abs(), formato)),
                );
            }
            ClaseCota::Angular => {
                let Some(tr) = c.tramos.first() else { continue };
                if let (Some(centro), Some(r)) = (c.centro, c.radio.filter(|r| *r > 0.0)) {
                    // El arco, alrededor de donde va el número, con el ángulo que mide.
                    let (pc, pt) = (mc.en(centro), mc.en(tr.origen));
                    let medio = (pt[1] - pc[1]).atan2(pt[0] - pc[0]).to_degrees();
                    let mitad = tr.valor.abs().to_degrees() / 2.0;
                    if mitad > 0.01 && mitad <= 180.0 {
                        l.arco(COTAS, pc, r * PIE, medio - mitad, medio + mitad);
                    }
                }
                l.letrero(
                    COTAS,
                    mc.en(tr.origen),
                    alto * PIE,
                    0.0,
                    2,
                    2,
                    &format!(
                        "{}°",
                        redondeado(tr.valor.abs().to_degrees(), 0.01)
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                    ),
                );
            }
            ClaseCota::Elevacion => {
                let (Some(p), Some(tr)) = (c.puntos.first().copied(), c.tramos.first()) else {
                    continue;
                };
                let q = mc.en(p);
                // La señal: un triángulo con la punta en el punto.
                let s = 1.6 * mm * PIE;
                l.raya(COTAS, q, [q[0] - s * 0.6, q[1] + s]);
                l.raya(COTAS, q, [q[0] + s * 0.6, q[1] + s]);
                l.raya(
                    COTAS,
                    [q[0] - s * 0.6, q[1] + s],
                    [q[0] + s * 0.6, q[1] + s],
                );
                let mut donde = q;
                if let Some(b) = c.quiebro.filter(|b| largo(*b) > 1e-6 && largo(*b) < 1e5) {
                    let cod = mc.en(suma(p, b));
                    l.raya(COTAS, q, cod);
                    let lado = if cod[0] >= q[0] { 1.0 } else { -1.0 };
                    let h = c
                        .tramo_horizontal
                        .filter(|h| h.is_finite() && h.abs() < 1e4)
                        .unwrap_or(0.0)
                        .abs()
                        * PIE;
                    let fin = [cod[0] + lado * h.max(2.0 * mm * PIE), cod[1]];
                    l.raya(COTAS, cod, fin);
                    donde = [(cod[0] + fin[0]) / 2.0, cod[1]];
                } else {
                    donde = [donde[0], donde[1] + s];
                }
                // La cota, en metros con tres decimales salvo que el estilo diga otra cosa.
                let escrito = match formato {
                    Some(x) if x.unidad != "millimeters" => longitud(tr.valor, Some(x)),
                    _ => redondeado(tr.valor * PIE, 0.001),
                };
                let escrito = if tr.valor >= 0.0 {
                    format!("+{escrito}")
                } else {
                    escrito
                };
                l.letrero(
                    COTAS,
                    [donde[0], donde[1] + 0.6 * mm * PIE],
                    alto * PIE,
                    0.0,
                    2,
                    2,
                    &escrito,
                );
            }
        }
    }
    // --- Etiquetas ---
    for e in de_la_vista
        .etiquetas
        .get(&v.id)
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        let Some(sim) = e.simbolo else { continue };
        let t = de_papel(mc, e.cabeza, e.giro, k);
        poner_elemento(l, f, mc, sim, &t, ETIQUETAS, 1.0, false, 0);
        let ctx = Contexto {
            elemento: e.etiquetado.and_then(|x| f.m.elemento(x)),
            vista: Some(v),
            hoja: None,
        };
        poner_rotulos(l, f, mc, sim, &t, ETIQUETAS, 1.0, &ctx);
    }
    // --- Lo demás que es de esta vista: líneas y componentes de detalle, regiones, símbolos ---
    for e in de_la_vista
        .elementos
        .get(&v.id)
        .map(Vec::as_slice)
        .unwrap_or(&[])
    {
        let capa = match e.clase.as_str() {
            "CurveElem" => DETALLE,
            "FilledRegion" => REGIONES,
            _ if e.categoria == Some(-2000280) => CAJETIN,
            _ => SIMBOLOS,
        };
        if e.clase == "FamilyInstance" {
            // Un ejemplar 2D (un componente de detalle, una anotación genérica, un cajetín): su símbolo con su matriz.
            let (Some(t), Some(sim)) = (e.transformacion, e.simbolo_geometria.or(e.tipo)) else {
                continue;
            };
            // Un símbolo de anotación viene en pies de papel y su matriz ya lleva la escala de la vista.
            poner_elemento(l, f, mc, sim, &t, capa, 1.0, false, 0);
            let hoja = (capa == CAJETIN)
                .then(|| f.m.hojas.iter().find(|h| h.id == v.id))
                .flatten();
            let ctx = Contexto {
                elemento: Some(e),
                vista: Some(v),
                hoja,
            };
            poner_rotulos(l, f, mc, sim, &t, capa, 1.0, &ctx);
            continue;
        }
        let Some(g) = f.g.elementos.get(&e.id) else {
            continue;
        };
        poner_elemento(l, f, mc, e.id, &IDENTIDAD, capa, k, false, 0);
        if e.clase == "FilledRegion" && !g.malla.vacia() {
            // Su contorno (los lados de un solo triángulo) y su relleno.
            let p = |i: u32| {
                g.malla
                    .posiciones
                    .get(i as usize)
                    .map(|q| mc.en([f64::from(q[0]), f64::from(q[1]), f64::from(q[2])]))
            };
            let mut lados: HashMap<(u32, u32), u8> = HashMap::new();
            for t in g.malla.indices.chunks_exact(3) {
                for j in 0..3 {
                    let (x, y) = (t[j], t[(j + 1) % 3]);
                    *lados.entry((x.min(y), x.max(y))).or_insert(0) += 1;
                }
                if let (Some(p0), Some(p1), Some(p2)) = (p(t[0]), p(t[1]), p(t[2])) {
                    l.triangulo(REGIONES, p0, p1, p2);
                }
            }
            let mut borde: Vec<(u32, u32)> = lados
                .into_iter()
                .filter(|(_, n)| *n == 1)
                .map(|(k, _)| k)
                .collect();
            borde.sort_unstable();
            for (x, y) in borde {
                if let (Some(p0), Some(p1)) = (p(x), p(y)) {
                    l.raya(REGIONES, p0, p1);
                }
            }
        }
    }
}

/// Las anotaciones y los elementos de cada vista, por su vista.
struct PorVista<'a> {
    notas: HashMap<u32, Vec<&'a lector_rvt::anotaciones::Nota>>,
    cotas: HashMap<u32, Vec<&'a lector_rvt::anotaciones::Cota>>,
    etiquetas: HashMap<u32, Vec<&'a lector_rvt::anotaciones::Etiqueta>>,
    elementos: HashMap<u32, Vec<&'a ElementoModelo>>,
}

impl<'a> PorVista<'a> {
    fn de(f: &Fuente<'a>) -> Self {
        let a = &f.m.anotaciones;
        let mut p = PorVista {
            notas: HashMap::new(),
            cotas: HashMap::new(),
            etiquetas: HashMap::new(),
            elementos: HashMap::new(),
        };
        for n in &a.notas {
            p.notas.entry(n.vista).or_default().push(n);
        }
        for c in &a.cotas {
            p.cotas.entry(c.vista).or_default().push(c);
        }
        for e in &a.etiquetas {
            p.etiquetas.entry(e.vista).or_default().push(e);
        }
        for e in &f.m.elementos {
            let Some(v) = e.vista else { continue };
            if e.es_tipo {
                continue;
            }
            // Lo que dibuja algo: un ejemplar 2D, o un elemento con gráfico.
            let ejemplar = e.clase == "FamilyInstance" && e.transformacion.is_some();
            if ejemplar || f.g.elementos.contains_key(&e.id) {
                p.elementos.entry(v).or_default().push(e);
            }
        }
        p
    }
}

/// La clase de una vista, como la dice la app.
fn clase_de(f: &Fuente<'_>, v: &Vista) -> &'static str {
    match v.clase {
        ClaseVista::Planta
            if v.clase_de_planta == Some(2) || v.cota_corte.is_some_and(|c| c < -1e8) =>
        {
            "techo"
        }
        ClaseVista::Planta => "planta",
        ClaseVista::Seccion => {
            // Un alzado lo genera una flecha de alzado; una sección, una marca de sección.
            match v
                .visor
                .and_then(|x| f.m.elemento(x))
                .map(|e| e.clase.as_str())
            {
                Some("InteriorElevArrow") => "alzado",
                _ => "seccion",
            }
        }
        ClaseVista::Hoja => "lamina",
        ClaseVista::Dibujo if v.numero_hoja.is_some() => "lamina",
        ClaseVista::Dibujo => "dibujo",
        ClaseVista::Leyenda => "leyenda",
        _ => "otra",
    }
}

/// El plano de una vista.
fn marco_de(v: &Vista) -> Option<Marco> {
    let (o, x, y) = (v.origen?, unidad(v.derecha?), unidad(v.arriba?));
    let z = v.direccion.map(unidad).unwrap_or([
        x[1] * y[2] - x[2] * y[1],
        x[2] * y[0] - x[0] * y[2],
        x[0] * y[1] - x[1] * y[0],
    ]);
    ([o, x, y, z].iter().flatten().all(|c| c.is_finite()) && largo(x) > 0.5 && largo(y) > 0.5)
        .then_some(Marco { o, x, y, z })
}

/// El plano de una vista de la clase `clase`. **Una lámina sin plano guardado va en el del papel** (origen 0, `x` a la
/// derecha, `y` arriba: el de todas las láminas de los Revit de muestra): sin esto se quedaba fuera del índice y la
/// app la listaba por su cajetín (`datos.json`) sin poderla abrir (el usuario, 14-nov-2026: «no puedo ver las láminas»).
fn marco_de_la_vista(v: &Vista, clase: &str) -> Option<Marco> {
    marco_de(v).or_else(|| {
        (clase == "lamina").then_some(Marco {
            o: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
        })
    })
}

/// El renglón de una vista (o de una lámina): `None` si no es de las que se dibujan.
fn renglon(
    f: &Fuente<'_>,
    v: &Vista,
    por_vista: &PorVista<'_>,
    tablas: &HashMap<u32, &super::tablas::Hecha>,
) -> Option<(String, String)> {
    let clase = clase_de(f, v);
    if clase == "otra" || v.es_plantilla {
        return None;
    }
    let mc = marco_de_la_vista(v, clase)?;
    let mut l = Lienzo::default();
    anotar(&mut l, f, v, &mc, por_vista);
    let escala = v.escala.filter(|e| *e > 0.0).unwrap_or(0.01);
    let k = 1.0 / escala;
    let mm = k / 304.8 * PIE;
    let recorte = v
        .recorte
        .as_ref()
        .filter(|r| r.activo && r.ejes.iter().flatten().all(|c| c.is_finite()));
    // El recorte en el plano de la vista (sus dos primeros ejes son los de la vista).
    let caja_de_recorte = recorte.map(|r| {
        let o = mc.en(r.origen);
        [
            o[0] + r.min[0] * PIE,
            o[1] + r.min[1] * PIE,
            o[0] + r.max[0] * PIE,
            o[1] + r.max[1] * PIE,
        ]
    });
    if let Some(c) = caja_de_recorte.filter(|_| clase != "lamina") {
        // Las líneas de detalle y las regiones son del modelo para el recorte: Revit las corta en él (los textos, las
        // cotas y las etiquetas no: son anotaciones).
        l.recortar(&[DETALLE, REGIONES], c);
    }
    let mut o = Objeto::nuevo();
    // Lo que va también en el índice del primer renglón (la lista de vistas de la app).
    let mut i = Objeto::nuevo();
    for x in [&mut o, &mut i] {
        x.crudo("id", &v.id.to_string());
        x.crudo("clase", &texto(clase));
        x.texto("nombre", Some(&v.nombre));
        if (0.0..=1.0).contains(&escala) && clase != "lamina" {
            x.crudo("escala", &numero((1.0 / escala).round()));
        }
        if let Some((h, w)) = f.en_hoja.get(&v.id) {
            x.texto("hoja", h.numero.as_deref());
            x.texto("detalle", w.numero_detalle.as_deref());
        }
        if clase == "lamina" {
            x.texto("numero", v.numero_hoja.as_deref());
        }
        if let Some(n) = v
            .nivel
            .and_then(|k| f.m.niveles.iter().find(|n| n.id == k))
            .filter(|_| clase == "planta" || clase == "techo")
        {
            x.texto("nivel", Some(&n.nombre));
            x.crudo("cota_nivel", &numero(n.cota_m));
        }
    }
    match clase {
        "planta" | "techo" => {
            if let Some(c) = v.cota_corte.filter(|c| c.abs() < 1e6) {
                o.crudo("corte", &numero(c * PIE));
            }
            if let Some(c) = v.cota_fondo.filter(|c| c.abs() < 1e6) {
                o.crudo("suelo", &numero(c * PIE));
            }
            if let Some(c) = v.cota_techo.filter(|c| c.abs() < 1e6) {
                o.crudo("techo", &numero(c * PIE));
            }
            if clase == "planta" {
                en_planta(&mut l, f, v, &mc, mm, caja_de_recorte);
            }
        }
        "seccion" | "alzado" => {
            // Hasta dónde se ve hacia el fondo (el tercer eje del recorte, si corta).
            if let Some(r) = recorte.filter(|r| r.activos[2][0] || r.activos[2][1]) {
                let fondo = r.max[2].abs().max(r.min[2].abs());
                if fondo.is_finite() && fondo > 0.0 && fondo < 1e5 {
                    o.crudo("fondo", &numero(fondo * PIE));
                }
            }
            en_alzado(&mut l, f, v, &mc, mm, caja_de_recorte);
        }
        _ => {}
    }
    o.crudo("o", &lista(mc.o.iter().map(|c| fino(c * PIE))));
    o.crudo("x", &lista(mc.x.iter().map(|c| fino(*c))));
    o.crudo("y", &lista(mc.y.iter().map(|c| fino(*c))));
    o.crudo("z", &lista(mc.z.iter().map(|c| fino(*c))));
    if let Some(c) = caja_de_recorte.filter(|_| clase != "lamina") {
        o.crudo("recorte", &lista(c.iter().map(|x| fino(*x))));
    }
    if !v.ocultos.is_empty() && clase != "lamina" {
        o.crudo(
            "ocultos",
            &lista(v.ocultos.iter().take(5000).map(|i| i.to_string())),
        );
    }
    if clase == "lamina" {
        let h = f.m.hojas.iter().find(|h| h.id == v.id);
        // Las tablas puestas en la hoja.
        for t in
            f.m.anotaciones
                .tablas_en_hojas
                .iter()
                .filter(|t| t.hoja == v.id)
        {
            if let Some(hecha) = tablas.get(&t.tabla) {
                let (mut rayas, mut letreros) = (Vec::new(), Vec::new());
                super::tablas::dibujar(
                    &mut |_, p: [f64; 2], q: [f64; 2]| rayas.push((p, q)),
                    &mut |p: [f64; 2], alto: f64, h: u8, s: &str| {
                        letreros.push((p, alto, h, s.to_string()))
                    },
                    hecha,
                    [t.origen[0] * PIE, t.origen[1] * PIE],
                );
                for (p, q) in rayas {
                    l.raya(TABLAS, p, q);
                }
                for (p, alto, h, s) in letreros {
                    l.letrero(TABLAS, p, alto, 0.0, h, 1, &s);
                }
            }
        }
        // El papel: la caja del cajetín.
        if let Some(c) = l.caja() {
            o.crudo("papel", &lista(c.iter().map(|x| fino(*x))));
        }
        let ventanas: Vec<String> = h
            .map(|h| h.ventanas.as_slice())
            .unwrap_or(&[])
            .iter()
            .filter_map(|w| {
                let vista = f.vista.get(&w.vista?)?;
                let d = w.desplazamiento?;
                let mut x = Objeto::nuevo();
                x.crudo("vista", &vista.id.to_string());
                x.texto("nombre", Some(&vista.nombre));
                x.crudo("clase", &texto(clase_de(f, vista)));
                x.crudo("escala", &fino(w.escala.or(vista.escala).unwrap_or(0.01)));
                x.crudo("o", &lista([fino(d[0] * PIE), fino(d[1] * PIE)]));
                if w.giro != 0 {
                    x.crudo("giro", &w.giro.to_string());
                }
                x.texto("detalle", w.numero_detalle.as_deref());
                if let Some(r) = w.rotulo {
                    x.crudo("rotulo", &lista([fino(r[0] * PIE), fino(r[1] * PIE)]));
                }
                Some(x.fin())
            })
            .collect();
        if !ventanas.is_empty() {
            o.crudo("ventanas", &lista(ventanas));
        }
    }
    if l.vacio()
        && clase != "planta"
        && clase != "techo"
        && clase != "seccion"
        && clase != "alzado"
        && clase != "lamina"
    {
        // Una vista de dibujo o una leyenda sin nada que se sepa dibujar.
        return None;
    }
    if !l.l.is_empty() {
        o.crudo("l", &lista_fina(&l.l, 5));
    }
    if !l.a.is_empty() {
        o.crudo("a", &lista_fina(&l.a, 6));
    }
    if !l.r.is_empty() {
        o.crudo("r", &lista_fina(&l.r, 7));
    }
    if !l.t.is_empty() {
        o.crudo(
            "t",
            &lista(l.t.iter().map(|t| {
                format!(
                    "[{},{},{},{},{},{},{},{}]",
                    t.capa,
                    fino(t.x),
                    fino(t.y),
                    fino(t.alto),
                    numero(t.giro),
                    t.h,
                    t.v,
                    texto(&t.t)
                )
            })),
        );
    }
    // Cuánto dibuja de suyo (para decir en la lista cuáles traen anotaciones).
    i.crudo(
        "anotaciones",
        &(l.l.len() / 5 + l.a.len() / 6 + l.t.len()).to_string(),
    );
    Some((o.fin(), i.fin()))
}

/// Lo que una planta dibuja del modelo sin cortarlo: las marcas de las secciones que la cruzan y lo que las
/// familias dibujan solo en planta (el abatimiento de una puerta).
fn en_planta(
    l: &mut Lienzo,
    f: &Fuente<'_>,
    v: &Vista,
    mc: &Marco,
    mm: f64,
    recorte: Option<[f64; 4]>,
) {
    let dentro = |p: [f64; 2]| {
        recorte.is_none_or(|c| p[0] >= c[0] && p[0] <= c[2] && p[1] >= c[1] && p[1] <= c[3])
    };
    let corte = v.cota_corte.filter(|c| c.abs() < 1e6);
    // --- Las marcas de sección ---
    for s in &f.m.anotaciones.marcas {
        let Some(sv) = f.vista.get(&s.vista) else {
            continue;
        };
        // Solo las de las secciones que están en una lámina (las de trabajo, sin colocar, llenarían la planta de marcas).
        if sv.es_plantilla || v.ocultos.contains(&s.id) || !f.en_hoja.contains_key(&sv.id) {
            continue;
        }
        // Solo las que pasan por la altura de corte de esta planta (y solo secciones de edificio: las de detalle
        // llenarían la planta).
        let Some(r) = sv.recorte.as_ref() else {
            continue;
        };
        let (z0, z1) = (r.origen[2] + r.min[1], r.origen[2] + r.max[1]);
        if corte.is_some_and(|c| c < z0 || c > z1) || sv.escala.is_some_and(|e| e > 0.021) {
            continue;
        }
        let (a, b) = (mc.en(s.a), mc.en(s.b));
        if !dentro(a) && !dentro(b) {
            continue;
        }
        l.raya(SECCIONES, a, b);
        // En cada extremo, un círculo con el número de detalle y la lámina, y la flecha hacia donde mira.
        let mira = mc.dir(por(sv.direccion.unwrap_or([0.0, 0.0, 0.0]), -1.0));
        let n = mira[0].hypot(mira[1]);
        let radio = 4.5 * mm;
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let ld = dx.hypot(dy).max(1e-9);
        for (p, lado) in [(a, -1.0), (b, 1.0)] {
            let c = [p[0] + dx / ld * radio * lado, p[1] + dy / ld * radio * lado];
            l.circulo(SECCIONES, c, radio);
            if n > 1e-9 {
                let (ux, uy) = (mira[0] / n, mira[1] / n);
                let punta_ = [c[0] + ux * radio * 1.7, c[1] + uy * radio * 1.7];
                l.triangulo(
                    SECCIONES,
                    punta_,
                    [c[0] - uy * radio, c[1] + ux * radio],
                    [c[0] + uy * radio, c[1] - ux * radio],
                );
            }
            let (detalle, hoja) = f
                .en_hoja
                .get(&sv.id)
                .map(|(h, w)| (w.numero_detalle.clone(), h.numero.clone()))
                .unwrap_or((None, None));
            match (detalle, hoja) {
                (Some(d), Some(h)) => {
                    l.raya(SECCIONES, [c[0] - radio, c[1]], [c[0] + radio, c[1]]);
                    l.letrero(
                        SECCIONES,
                        [c[0], c[1] + radio * 0.15],
                        radio * 0.5,
                        0.0,
                        2,
                        2,
                        &d,
                    );
                    l.letrero(
                        SECCIONES,
                        [c[0], c[1] - radio * 0.15],
                        radio * 0.42,
                        0.0,
                        2,
                        0,
                        &h,
                    );
                }
                _ => l.letrero(
                    SECCIONES,
                    c,
                    radio * 0.42,
                    0.0,
                    2,
                    1,
                    &sv.nombre.chars().take(14).collect::<String>(),
                ),
            }
        }
    }
    // --- Lo que las familias dibujan solo en planta ---
    let (Some(corte), Some(nivel)) = (
        corte,
        v.nivel.and_then(|i| f.m.niveles.iter().find(|n| n.id == i)),
    ) else {
        return;
    };
    let suelo = nivel.cota_pies - 0.5;
    for e in &f.m.elementos {
        if e.es_tipo || e.vista.is_some() || e.clase != "FamilyInstance" {
            continue;
        }
        let Some(c) = e.caja else { continue };
        if c[5] < suelo || c[2] > corte || v.ocultos.contains(&e.id) {
            continue;
        }
        if !f.g.elementos.contains_key(&e.id) {
            continue;
        }
        let centro = mc.en([(c[0] + c[3]) / 2.0, (c[1] + c[4]) / 2.0, c[2]]);
        if !dentro(centro) {
            continue;
        }
        poner_elemento(l, f, mc, e.id, &IDENTIDAD, DE_PLANTA, 1.0, true, 0);
    }
}

/// Lo que un alzado o una sección dibuja del modelo sin cortarlo: la línea de cada nivel con su nombre y su cota,
/// y cada eje que se ve de canto.
fn en_alzado(
    l: &mut Lienzo,
    f: &Fuente<'_>,
    v: &Vista,
    mc: &Marco,
    mm: f64,
    recorte: Option<[f64; 4]>,
) {
    let Some(c) = recorte else { return };
    // Un detalle a 1:20 o más grande no lleva niveles ni ejes de todo el edificio.
    if (c[3] - c[1]) < 1.0 || mc.y[2].abs() < 0.9 {
        return;
    }
    let alto = 2.5 * mm;
    let formato = f.m.anotaciones.longitud.as_ref();
    for n in &f.m.niveles {
        if v.ocultos.contains(&n.id) || f.m.elemento(n.id).is_some_and(|e| e.contenedor.is_some()) {
            continue;
        }
        let y = (n.cota_pies - mc.o[2]) * PIE * mc.y[2].signum();
        if y < c[1] - 1e-6 || y > c[3] + 1e-6 {
            continue;
        }
        let (x0, x1) = (c[0] - 4.0 * mm, c[2] + 14.0 * mm);
        l.raya(NIVELES, [x0, y], [x1, y]);
        // La señal de nivel y, encima, su nombre; debajo, su cota.
        l.raya(NIVELES, [x1, y], [x1 + 2.0 * mm, y + 2.0 * mm]);
        l.raya(
            NIVELES,
            [x1 + 2.0 * mm, y + 2.0 * mm],
            [x1 - 2.0 * mm, y + 2.0 * mm],
        );
        l.raya(NIVELES, [x1 - 2.0 * mm, y + 2.0 * mm], [x1, y]);
        l.letrero(
            NIVELES,
            [x1 + 3.0 * mm, y + 0.8 * mm],
            alto,
            0.0,
            0,
            2,
            &n.nombre,
        );
        let cota = match formato {
            Some(x) if x.unidad != "millimeters" => longitud(n.cota_pies, Some(x)),
            _ => redondeado(n.cota_m, 0.001),
        };
        l.letrero(
            NIVELES,
            [x1 + 3.0 * mm, y - 0.8 * mm],
            alto * 0.85,
            0.0,
            0,
            0,
            &cota,
        );
    }
    // Los ejes que se ven de canto: su plano contiene la dirección en que se mira.
    for g in &f.m.ejes {
        // Un eje en arco no se ve de canto.
        if v.ocultos.contains(&g.id) || g.medio.is_some() {
            continue;
        }
        let d = unidad(resta(g.b, g.a));
        if (punto(d, mc.z)).abs() < 0.995 {
            continue;
        }
        let x = mc.en(g.a)[0];
        if x < c[0] - 1e-6 || x > c[2] + 1e-6 {
            continue;
        }
        let radio = 4.0 * mm;
        l.raya(EJES, [x, c[1] - 2.0 * mm], [x, c[3] + 6.0 * mm]);
        l.circulo(EJES, [x, c[3] + 6.0 * mm + radio], radio);
        let nombre: String = g.nombre.chars().take(8).collect();
        // Que quepa en el círculo (una letra mide unos 0,6 de su alto): «Block 39» se salía.
        let alto = (radio * 0.8).min(radio * 1.7 / (0.6 * nombre.chars().count().max(1) as f64));
        l.letrero(EJES, [x, c[3] + 6.0 * mm + radio], alto, 0.0, 2, 1, &nombre);
    }
}

/// **El archivo de las vistas**: un renglón por vista o lámina con lo que dibuja, y delante uno con la versión y
/// las capas. `tablas`: las ya calculadas (para dibujar las que están en una lámina).
pub fn jsonl(m: &Modelo, g: &GeometriaModelo, tablas: &[super::tablas::Hecha]) -> String {
    let f = Fuente::nueva(m, g);
    let por_vista = PorVista::de(&f);
    let de_tabla: HashMap<u32, &super::tablas::Hecha> = tablas.iter().map(|t| (t.id, t)).collect();
    let (mut cuerpo, mut indice) = (String::new(), Vec::new());
    for v in &m.vistas {
        if let Some((r, i)) = renglon(&f, v, &por_vista, &de_tabla) {
            cuerpo.push_str(&r);
            cuerpo.push('\n');
            indice.push(i);
        }
    }
    // El primer renglón: la versión, las capas y el índice (lo único que se lee para la lista de vistas).
    let mut o =
        String::with_capacity(cuerpo.len() + indice.iter().map(String::len).sum::<usize>() + 512);
    let _ = writeln!(
        o,
        "{{\"version\":{VERSION},\"capas\":{},\"indice\":{}}}",
        lista(CAPAS.iter().map(|c| texto(c))),
        lista(indice)
    );
    o.push_str(&cuerpo);
    o
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_medidas_se_escriben_como_en_un_plano() {
        let mm = Formato {
            unidad: "millimeters".into(),
            precision: 1.0,
        };
        let m2 = Formato {
            unidad: "meters".into(),
            precision: 0.01,
        };
        let pp = Formato {
            unidad: "feetFractionalInches".into(),
            precision: 0.0026,
        };
        assert_eq!(longitud(9.842519685039363, Some(&mm)), "3000");
        assert_eq!(longitud(9.842519685039363, Some(&m2)), "3.00");
        assert_eq!(longitud(12.541666666666666, Some(&pp)), "12' - 6 1/2\"");
        assert_eq!(longitud(1.0, None), "0.30");
        assert_eq!(
            area(
                107.639,
                Some(&Formato {
                    unidad: "squareMeters".into(),
                    precision: 1.0
                })
            ),
            "10 m²"
        );
        assert_eq!(redondeado(-0.0001, 0.01), "0.00");
        assert_eq!(redondeado(12.5, 5.0), "15");
        // Caso negativo: lo que no es un número no escribe nada.
        assert_eq!(redondeado(f64::NAN, 1.0), "");
    }

    fn vista(clase: ClaseVista, con_plano: bool) -> Vista {
        Vista {
            id: 7,
            nombre: "A101".into(),
            clase,
            clase_revit: String::new(),
            es_plantilla: false,
            escala: None,
            origen: con_plano.then_some([1.0, 2.0, 3.0]),
            direccion: None,
            derecha: con_plano.then_some([0.0, 1.0, 0.0]),
            arriba: con_plano.then_some([0.0, 0.0, 1.0]),
            tipo: None,
            plantilla: None,
            nivel: None,
            visor: None,
            dibujo: None,
            recorte: None,
            cota_corte: None,
            ocultos: Vec::new(),
            clase_de_planta: None,
            cota_fondo: None,
            cota_techo: None,
            numero_hoja: Some("A101".into()),
            cajetin: None,
        }
    }

    #[test]
    fn una_lamina_sin_plano_guardado_va_en_el_del_papel() {
        let m = marco_de_la_vista(&vista(ClaseVista::Hoja, false), "lamina")
            .expect("la lámina tiene que quedarse en el índice");
        assert_eq!(
            (m.o, m.x, m.y),
            ([0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0])
        );
        // Con su plano, el suyo.
        assert_eq!(
            marco_de_la_vista(&vista(ClaseVista::Hoja, true), "lamina")
                .unwrap()
                .o,
            [1.0, 2.0, 3.0]
        );
        // Caso negativo: una planta sin plano no se sabe dónde va, y sigue fuera.
        assert!(marco_de_la_vista(&vista(ClaseVista::Planta, false), "planta").is_none());
    }

    #[test]
    fn las_lineas_invisibles_de_un_simbolo_no_se_dibujan() {
        let mut m = Modelo::default();
        m.estilos.push(lector_rvt::modelo::EstiloGrafico {
            id: 5,
            categoria: Some(LINEAS_INVISIBLES),
            material: None,
        });
        m.estilos.push(lector_rvt::modelo::EstiloGrafico {
            id: 6,
            categoria: Some(-2000281),
            material: None,
        });
        let g = GeometriaModelo::default();
        let f = Fuente::nueva(&m, &g);
        let mc = Marco {
            o: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
        };
        let raya = |estilo| lector_rvt::dibujos::Curva {
            forma: Forma::Linea([[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]]),
            estilo,
            solo_por: None,
        };
        let d = Dibujo {
            curvas: vec![raya(5), raya(6), raya(0)],
            ..Default::default()
        };
        let mut l = Lienzo::default();
        poner_dibujo(&mut l, &f, &mc, &d, &IDENTIDAD, CAJETIN, 1.0, false, 0);
        // La del cajetín y la sin estilo, sí; la invisible (la guía que tachaba los rótulos), no.
        assert_eq!(l.l.len(), 10);
        assert!(es_invisible(&f, 5) && !es_invisible(&f, 6) && !es_invisible(&f, 0));
        // Caso negativo: un estilo que no está en el modelo no se esconde.
        assert!(!es_invisible(&f, 99));
    }

    #[test]
    fn el_relleno_solido_de_un_simbolo_se_dibuja() {
        let m = Modelo::default();
        let g = GeometriaModelo::default();
        let f = Fuente::nueva(&m, &g);
        let mc = Marco {
            o: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
        };
        // Un triángulo de verdad y uno de canto (sin área), que no tapa nada.
        let macizo = lector_rvt::geometria::Malla {
            posiciones: vec![
                [0.0, 0.0, 0.0],
                [1.0, 0.0, 0.0],
                [0.0, 1.0, 0.0],
                [1.0, 1.0, 0.0],
            ],
            indices: vec![0, 1, 2, 0, 1, 1],
            ..Default::default()
        };
        let d = Dibujo {
            macizo,
            ..Default::default()
        };
        let mut l = Lienzo::default();
        poner_dibujo(&mut l, &f, &mc, &d, &IDENTIDAD, SIMBOLOS, 1.0, false, 0);
        assert_eq!(l.r.len(), 7);
        assert_eq!(l.r[0], f64::from(SIMBOLOS));
        // Caso negativo: lo de una familia del modelo en planta (solo lo condicionado) no lleva su relleno.
        let mut l2 = Lienzo::default();
        poner_dibujo(&mut l2, &f, &mc, &d, &IDENTIDAD, SIMBOLOS, 1.0, true, 0);
        assert!(l2.r.is_empty());
    }

    #[test]
    fn un_texto_vacio_no_escribe_un_cero() {
        use lector_rvt::parametros::{ClaseDefinicion, Definicion};
        let def = |especie: Option<&str>| Definicion {
            id: 1,
            nombre: "Finish".into(),
            clase: ClaseDefinicion::Familia,
            guid: None,
            especie: especie.map(str::to_string),
            grupo: None,
            tipo_forge: None,
            categorias: Vec::new(),
            de_instancia: None,
        };
        assert!(texto_vacio(&ValorParametro::Real(0.0), Some(&def(None))));
        // Caso negativo: una longitud de cero es una medida, un número que no es cero se escribe, y un integrado (sin
        // definición) también.
        assert!(!texto_vacio(
            &ValorParametro::Real(0.0),
            Some(&def(Some("autodesk.spec.aec:length-1.0.0")))
        ));
        assert!(!texto_vacio(&ValorParametro::Real(2.0), Some(&def(None))));
        assert!(!texto_vacio(&ValorParametro::Real(0.0), None));
        assert!(!texto_vacio(&ValorParametro::Entero(0), Some(&def(None))));
    }

    #[test]
    fn el_detalle_se_recorta_a_la_vista_y_lo_anotado_no() {
        let mut l = Lienzo::default();
        l.raya(DETALLE, [-5.0, 0.5], [5.0, 0.5]);
        l.raya(DETALLE, [3.0, 3.0], [4.0, 4.0]);
        l.raya(TEXTOS, [-5.0, 0.5], [5.0, 0.5]);
        l.arco(REGIONES, [10.0, 10.0], 1.0, 0.0, 90.0);
        l.arco(REGIONES, [1.5, 0.5], 1.0, 0.0, 90.0);
        l.triangulo(REGIONES, [3.0, 3.0], [4.0, 3.0], [4.0, 4.0]);
        l.triangulo(REGIONES, [-1.0, 0.5], [0.5, 0.5], [0.5, 1.0]);
        l.recortar(&[DETALLE, REGIONES], [0.0, 0.0, 2.0, 2.0]);
        // La raya de detalle, a su trozo dentro; la que cae fuera, nada; la del texto, entera.
        assert_eq!(
            l.l,
            vec![
                f64::from(DETALLE),
                0.0,
                0.5,
                2.0,
                0.5,
                f64::from(TEXTOS),
                -5.0,
                0.5,
                5.0,
                0.5
            ]
        );
        // El arco lejos se va y el que toca la caja se queda; igual el triángulo.
        assert_eq!(l.a.len(), 6);
        assert_eq!(l.r.len(), 7);
        // Caso negativo: un segmento paralelo a un lado y fuera de la caja no tiene trozo.
        assert!(recortado([-1.0, 3.0], [5.0, 3.0], [0.0, 0.0, 2.0, 2.0]).is_none());
    }

    #[test]
    fn un_texto_largo_se_parte_en_su_caja() {
        assert_eq!(
            renglones("Walking bridge to carport", 1.0, 8.0),
            vec!["Walking bridge", "to carport"]
        );
        assert_eq!(renglones("Deck", 1.0, 0.0), vec!["Deck"]);
        assert_eq!(renglones("a\nb", 1.0, 100.0), vec!["a", "b"]);
    }

    #[test]
    fn un_arco_en_el_plano_sale_arco_y_de_canto_quebrada() {
        let mc = Marco {
            o: [0.0; 3],
            x: [1.0, 0.0, 0.0],
            y: [0.0, 1.0, 0.0],
            z: [0.0, 0.0, 1.0],
        };
        let mut l = Lienzo::default();
        poner_elipse(
            &mut l,
            &mc,
            [0.0; 3],
            [2.0, 0.0, 0.0],
            [0.0, 2.0, 0.0],
            0.0,
            std::f64::consts::FRAC_PI_2,
            0,
        );
        assert_eq!(l.a.len(), 6);
        assert!(
            (l.a[3] - 2.0 * PIE).abs() < 1e-9
                && l.a[4].abs() < 1e-9
                && (l.a[5] - 90.0).abs() < 1e-9
        );
        // Visto del revés (un espejo), el mismo arco va de -90 a 0.
        let mut l = Lienzo::default();
        poner_elipse(
            &mut l,
            &mc,
            [0.0; 3],
            [2.0, 0.0, 0.0],
            [0.0, -2.0, 0.0],
            0.0,
            std::f64::consts::FRAC_PI_2,
            0,
        );
        assert!((l.a[4] + 90.0).abs() < 1e-9 && l.a[5].abs() < 1e-9);
        // De canto no es un círculo: una quebrada.
        let mut l = Lienzo::default();
        poner_elipse(
            &mut l,
            &mc,
            [0.0; 3],
            [2.0, 0.0, 0.0],
            [0.0, 0.0, 2.0],
            0.0,
            0.0,
            0,
        );
        assert!(l.a.is_empty() && !l.l.is_empty());
    }
}
