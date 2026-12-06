//! **Las fuentes para dibujar** (ISO 32000-1, 9.6–9.7): de cada código, el contorno de su glifo.
//!
//! - TrueType (`/FontFile2`) y OpenType (`/FontFile3 /OpenType`), con `ttf-parser`: en las simples, el glifo se busca
//!   como dice 9.6.6.4 (tabla (3,0) con 0xF000 en las simbólicas, (3,1) por el Unicode del nombre del glifo, (1,0),
//!   y por nombre en `post`); en las CID, con `/CIDToGIDMap`.
//! - CFF (`/FontFile3 /Type1C` y `/CIDFontType0C`), con el lector de CFF de `ttf-parser`: por nombre, por la
//!   codificación propia o por CID (CFF con CID).
//! - Type 1 (`/FontFile`), con el lector propio ([super::type1]).
//! - Type 3: no tiene contornos (sus glifos son flujos de contenido; los pinta el intérprete).
//! - Sin fuente incrustada: un sustituto de los que van en la .so (Liberation Sans/Serif/Mono para las de texto,
//!   DejaVu Sans para Symbol y ZapfDingbats), estirado a lo ancho para que respete `/Widths`.
//!
//! Los contornos se guardan por fuente y código (la caché de glifos): un glifo se lee una vez por documento.

use super::type1::Type1;
use crate::documento::Documento;
use crate::objeto::{Dicc, Obj};
use crate::texto::fuentes::{Fuente as Metricas, Glifo, Tipo};
use crate::texto::tablas;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use tiny_skia::{Path, PathBuilder, Transform};

enum Programa {
    Ttf(Arc<Vec<u8>>),
    Cff(Arc<Vec<u8>>),
    Type1(Box<Type1>),
    Nada,
}

#[derive(Clone, Copy, PartialEq)]
enum Sustituto {
    No,
    Texto,
    Simbolo,
    Dingbats,
}

pub struct FuenteDib {
    pub metricas: Arc<Metricas>,
    programa: Programa,
    /// Del espacio del glifo al del texto.
    pub matriz: [f64; 6],
    simbolica: bool,
    sustituto: Sustituto,
    /// Simples: el nombre de glifo de cada código (por `/Differences`) y su Unicode (por la codificación base).
    nombres: Vec<Option<Vec<u8>>>,
    unicodes: Vec<Option<u32>>,
    /// Si el diccionario trae `/Encoding` (si no, en Type1/CFF manda la codificación propia).
    con_codificacion: bool,
    /// Si la codificación base la dice el PDF (`/Encoding /MacRomanEncoding` o `/BaseEncoding`): entonces manda sobre la
    /// propia de la fuente aunque sea simbólica (9.6.6.1).
    base_explicita: bool,
    cid_a_gid: Option<Vec<u16>>,
    /// CFF con CID: de CID a glifo.
    cff_cid: OnceLock<HashMap<u16, u16>>,
    cache: Mutex<HashMap<u32, Option<Arc<Path>>>>,
    /// Type3: los `CharProcs`, sus recursos y la matriz.
    pub type3: Option<Type3>,
    pub falta: bool,
    /// Sustituta sin `/Widths`: el avance sale de la propia sustituta (tiene las métricas de la estándar).
    avances_propios: bool,
    avances: Mutex<HashMap<u32, f64>>,
}

pub struct Type3 {
    pub procs: Dicc,
    pub recursos: Option<Dicc>,
    pub matriz: [f64; 6],
    pub nombres: Vec<Option<Vec<u8>>>,
}

/// Los nombres de glifo (de la tabla de Adobe) que dan este Unicode.
pub fn nombres_de(u: u32) -> &'static [&'static str] {
    static M: OnceLock<HashMap<u32, Vec<&'static str>>> = OnceLock::new();
    let m = M.get_or_init(|| {
        let mut m: HashMap<u32, Vec<&'static str>> = HashMap::new();
        for (n, c) in tablas::NOMBRES.iter() {
            m.entry(*c).or_default().push(n);
        }
        m
    });
    m.get(&u).map(|v| v.as_slice()).unwrap_or(&[])
}

fn nombre_de_unicode(u: u32) -> Vec<String> {
    let mut v: Vec<String> = nombres_de(u).iter().map(|s| s.to_string()).collect();
    v.push(format!("uni{:04X}", u));
    v.push(format!("u{:04X}", u));
    v
}

/// Symbol (Anexo D.5) → Unicode.
fn symbol_a_unicode(c: u8) -> Option<u32> {
    const MAY: &str = "ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ";
    const MIN: &str = "αβχδεφγηιϕκλμνοπθρστυϖωξψζ";
    Some(match c {
        b'A'..=b'Z' => MAY.chars().nth((c - b'A') as usize)? as u32,
        b'a'..=b'z' => MIN.chars().nth((c - b'a') as usize)? as u32,
        0x22 => 0x2200,
        0x24 => 0x2203,
        0x27 => 0x220B,
        0x2A => 0x2217,
        0x2D => 0x2212,
        0x40 => 0x2245,
        0x5C => 0x2234,
        0x5E => 0x22A5,
        0x60 => 0xF8E5,
        0x7E => 0x223C,
        0x20..=0x7E => c as u32,
        0xA0 => 0x20AC,
        0xA1 => 0x3D2,
        0xA2 => 0x2032,
        0xA3 => 0x2264,
        0xA4 => 0x2044,
        0xA5 => 0x221E,
        0xA6 => 0x192,
        0xA7 => 0x2663,
        0xA8 => 0x2666,
        0xA9 => 0x2665,
        0xAA => 0x2660,
        0xAB => 0x2194,
        0xAC => 0x2190,
        0xAD => 0x2191,
        0xAE => 0x2192,
        0xAF => 0x2193,
        0xB0 => 0xB0,
        0xB1 => 0xB1,
        0xB2 => 0x2033,
        0xB3 => 0x2265,
        0xB4 => 0xD7,
        0xB5 => 0x221D,
        0xB6 => 0x2202,
        0xB7 => 0x2022,
        0xB8 => 0xF7,
        0xB9 => 0x2260,
        0xBA => 0x2261,
        0xBB => 0x2248,
        0xBC => 0x2026,
        0xBD => 0x23D0,
        0xBE => 0x23AF,
        0xBF => 0x21B5,
        0xC0 => 0x2135,
        0xC1 => 0x2111,
        0xC2 => 0x211C,
        0xC3 => 0x2118,
        0xC4 => 0x2297,
        0xC5 => 0x2295,
        0xC6 => 0x2205,
        0xC7 => 0x2229,
        0xC8 => 0x222A,
        0xC9 => 0x2283,
        0xCA => 0x2287,
        0xCB => 0x2284,
        0xCC => 0x2282,
        0xCD => 0x2286,
        0xCE => 0x2208,
        0xCF => 0x2209,
        0xD0 => 0x2220,
        0xD1 => 0x2207,
        0xD2 | 0xE2 => 0xAE,
        0xD3 | 0xE3 => 0xA9,
        0xD4 | 0xE4 => 0x2122,
        0xD5 => 0x220F,
        0xD6 => 0x221A,
        0xD7 => 0x22C5,
        0xD8 => 0xAC,
        0xD9 => 0x2227,
        0xDA => 0x2228,
        0xDB => 0x21D4,
        0xDC => 0x21D0,
        0xDD => 0x21D1,
        0xDE => 0x21D2,
        0xDF => 0x21D3,
        0xE0 => 0x25CA,
        0xE1 => 0x2329,
        0xE5 => 0x2211,
        0xE6 => 0x239B,
        0xE7 => 0x239C,
        0xE8 => 0x239D,
        0xE9 => 0x23A1,
        0xEA => 0x23A2,
        0xEB => 0x23A3,
        0xEC => 0x23A7,
        0xED => 0x23A8,
        0xEE => 0x23A9,
        0xEF => 0x23AA,
        0xF1 => 0x232A,
        0xF2 => 0x222B,
        0xF3 => 0x2320,
        0xF4 => 0x23AE,
        0xF5 => 0x2321,
        0xF6 => 0x239E,
        0xF7 => 0x239F,
        0xF8 => 0x23A0,
        0xF9 => 0x23A4,
        0xFA => 0x23A5,
        0xFB => 0x23A6,
        0xFC => 0x23AB,
        0xFD => 0x23AC,
        0xFE => 0x23AD,
        _ => return None,
    })
}

/// ZapfDingbats → Unicode (los de la tabla de Dingbats; algunos, por el más parecido).
fn dingbats_a_unicode(c: u8) -> Option<u32> {
    Some(match c {
        0x20 => 0x20,
        0x25 => 0x260E,
        0x2A => 0x261B,
        0x2B => 0x261E,
        0x48 => 0x2605,
        0x6C => 0x25CF,
        0x6E => 0x25A0,
        0x73 => 0x25B2,
        0x74 => 0x25BC,
        0x75 => 0x25C6,
        0x77 => 0x25D7,
        0x21..=0x7E => 0x2700 + (c as u32 - 0x20),
        0xA1..=0xA7 => 0x2761 + (c as u32 - 0xA1),
        0xA8 => 0x2663,
        0xA9 => 0x2666,
        0xAA => 0x2665,
        0xAB => 0x2660,
        0xAC..=0xB5 => 0x2460 + (c as u32 - 0xAC),
        0xB6..=0xD4 => 0x2776 + (c as u32 - 0xB6),
        0xD5 => 0x2192,
        0xD6 => 0x2194,
        0xD7 => 0x2195,
        0xD8..=0xEF => 0x2798 + (c as u32 - 0xD8),
        0xF1..=0xFE => 0x27B1 + (c as u32 - 0xF1),
        _ => return None,
    })
}

/// Los sustitutos incrustados, inflados una vez.
fn incrustada(i: usize) -> Option<Arc<Vec<u8>>> {
    static DATOS: [&[u8]; 13] = [
        include_bytes!("fuentes/sans-regular.ttf.z"),
        include_bytes!("fuentes/sans-bold.ttf.z"),
        include_bytes!("fuentes/sans-italic.ttf.z"),
        include_bytes!("fuentes/sans-bolditalic.ttf.z"),
        include_bytes!("fuentes/serif-regular.ttf.z"),
        include_bytes!("fuentes/serif-bold.ttf.z"),
        include_bytes!("fuentes/serif-italic.ttf.z"),
        include_bytes!("fuentes/serif-bolditalic.ttf.z"),
        include_bytes!("fuentes/mono-regular.ttf.z"),
        include_bytes!("fuentes/mono-bold.ttf.z"),
        include_bytes!("fuentes/mono-italic.ttf.z"),
        include_bytes!("fuentes/mono-bolditalic.ttf.z"),
        include_bytes!("fuentes/simbolos.ttf.z"),
    ];
    static CACHE: OnceLock<Vec<OnceLock<Option<Arc<Vec<u8>>>>>> = OnceLock::new();
    let c = CACHE.get_or_init(|| (0..13).map(|_| OnceLock::new()).collect());
    c.get(i)?
        .get_or_init(|| miniz_oxide::inflate::decompress_to_vec_zlib(DATOS[i]).ok().map(Arc::new))
        .clone()
}

/// Qué sustituto le toca a una fuente no incrustada (por su nombre y su descriptor).
fn elegir_sustituto(nombre: &str, flags: i64, peso: f64, angulo: f64) -> (usize, Sustituto) {
    let n = nombre.to_ascii_lowercase();
    if n.contains("symbol") && !n.contains("symbolmt") || n == "symbolmt" {
        return (12, Sustituto::Simbolo);
    }
    if n.contains("dingbat") {
        return (12, Sustituto::Dingbats);
    }
    let mono = flags & 1 != 0 || ["courier", "mono", "consola", "typewriter", "fixed", "lucidaconsole"].iter().any(|k| n.contains(k));
    let serif = !mono
        && (flags & 2 != 0 || ["times", "serif", "roman", "georgia", "garamond", "cambria", "book", "palatino", "century", "minion", "baskerville"].iter().any(|k| n.contains(k)))
        && !n.contains("sans");
    let negrita = peso >= 600.0 || flags & (1 << 18) != 0 || ["bold", "black", "heavy", "semibold", "demi"].iter().any(|k| n.contains(k));
    let cursiva = flags & 64 != 0 || angulo.abs() > 0.5 || n.contains("italic") || n.contains("oblique");
    let fam = if mono { 8 } else if serif { 4 } else { 0 };
    (fam + negrita as usize + 2 * cursiva as usize, Sustituto::Texto)
}

struct Constructor<'a>(&'a mut PathBuilder);

impl ttf_parser::OutlineBuilder for Constructor<'_> {
    fn move_to(&mut self, x: f32, y: f32) {
        self.0.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.0.line_to(x, y);
    }
    fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
        self.0.quad_to(x1, y1, x, y);
    }
    fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
        self.0.cubic_to(x1, y1, x2, y2, x, y);
    }
    fn close(&mut self) {
        self.0.close();
    }
}

fn base_por_nombre(n: &[u8]) -> Option<&'static [u16; 256]> {
    match n {
        b"WinAnsiEncoding" => Some(&tablas::WIN_ANSI),
        b"MacRomanEncoding" => Some(&tablas::MAC_ROMAN),
        b"StandardEncoding" => Some(&tablas::STANDARD),
        _ => None,
    }
}

impl FuenteDib {
    pub fn cargar(doc: &Documento, d: &Dicc, metricas: Arc<Metricas>) -> FuenteDib {
        let sub = d.nombre(b"Subtype").unwrap_or(b"Type1").to_vec();
        let mut f = FuenteDib {
            metricas,
            programa: Programa::Nada,
            matriz: [0.001, 0.0, 0.0, 0.001, 0.0, 0.0],
            simbolica: false,
            sustituto: Sustituto::No,
            nombres: vec![None; 256],
            unicodes: vec![None; 256],
            con_codificacion: false,
            base_explicita: false,
            cid_a_gid: None,
            cff_cid: OnceLock::new(),
            cache: Mutex::new(HashMap::new()),
            type3: None,
            falta: false,
            avances_propios: false,
            avances: Mutex::new(HashMap::new()),
        };
        // La fuente que tiene el descriptor: la descendiente en las compuestas.
        let desc = if sub == b"Type0" {
            doc.get(d, b"DescendantFonts").and_then(|o| o.como_lista().and_then(|l| l.first().map(|x| doc.resolver(x).clone()))).and_then(|o| o.como_dicc().cloned())
        } else {
            None
        };
        let fd: &Dicc = desc.as_ref().unwrap_or(d);
        let desc_sub = fd.nombre(b"Subtype").unwrap_or(b"").to_vec();
        let descriptor = doc.get(fd, b"FontDescriptor").and_then(|o| o.como_dicc().cloned()).unwrap_or_default();
        let flags = doc.get(&descriptor, b"Flags").and_then(|o| o.como_entero()).unwrap_or(0);
        f.simbolica = flags & 4 != 0;

        if sub == b"Type3" {
            let matriz = doc
                .get(d, b"FontMatrix")
                .and_then(|o| o.como_lista().map(|l| l.iter().filter_map(|x| doc.resolver(x).como_num()).collect::<Vec<_>>()))
                .filter(|m| m.len() >= 6)
                .map(|m| [m[0], m[1], m[2], m[3], m[4], m[5]])
                .unwrap_or([0.001, 0.0, 0.0, 0.001, 0.0, 0.0]);
            f.matriz = matriz;
            f.leer_codificacion(doc, d, None);
            f.type3 = Some(Type3 {
                procs: doc.get(d, b"CharProcs").and_then(|o| o.como_dicc().cloned()).unwrap_or_default(),
                recursos: doc.get(d, b"Resources").and_then(|o| o.como_dicc().cloned()),
                matriz,
                nombres: f.nombres.clone(),
            });
            return f;
        }

        // El programa incrustado.
        let flujo = |k: &[u8]| doc.get(&descriptor, k).and_then(|o| o.como_flujo().cloned());
        if let Some(fl) = flujo(b"FontFile2") {
            if let Ok(x) = doc.datos_flujo(&fl) {
                f.programa = Programa::Ttf(Arc::new(x.datos));
            }
        } else if let Some(fl) = flujo(b"FontFile3") {
            let st = fl.dicc.nombre(b"Subtype").unwrap_or(b"").to_vec();
            if let Ok(x) = doc.datos_flujo(&fl) {
                let datos = x.datos;
                let es_otf = st == b"OpenType" || datos.starts_with(b"OTTO") || datos.starts_with(&[0, 1, 0, 0]) || datos.starts_with(b"true");
                f.programa = if es_otf { Programa::Ttf(Arc::new(datos)) } else { Programa::Cff(Arc::new(datos)) };
            }
        } else if let Some(fl) = flujo(b"FontFile") {
            if let Ok(x) = doc.datos_flujo(&fl) {
                // Algunos generadores meten un CFF o un TrueType en /FontFile.
                if x.datos.starts_with(&[0, 1, 0, 0]) || x.datos.starts_with(b"OTTO") || x.datos.starts_with(b"true") {
                    f.programa = Programa::Ttf(Arc::new(x.datos));
                } else if let Some(t) = Type1::leer(&x.datos) {
                    f.programa = Programa::Type1(Box::new(t));
                } else if x.datos.first() == Some(&1) {
                    f.programa = Programa::Cff(Arc::new(x.datos));
                }
            }
        }
        // Que el programa se pueda leer de verdad.
        let valido = match &f.programa {
            Programa::Ttf(b) => ttf_parser::Face::parse(b, 0).is_ok(),
            Programa::Cff(b) => ttf_parser::cff::Table::parse(b).is_some(),
            Programa::Type1(_) => true,
            Programa::Nada => false,
        };
        if !valido {
            f.programa = Programa::Nada;
        }

        // Matriz del glifo.
        match &f.programa {
            Programa::Ttf(b) => {
                if let Ok(face) = ttf_parser::Face::parse(b, 0) {
                    let u = face.units_per_em().max(16) as f64;
                    f.matriz = [1.0 / u, 0.0, 0.0, 1.0 / u, 0.0, 0.0];
                }
            }
            Programa::Cff(b) => {
                if let Some(t) = ttf_parser::cff::Table::parse(b) {
                    let m = t.matrix();
                    let v = [m.sx as f64, m.ky as f64, m.kx as f64, m.sy as f64, m.tx as f64, m.ty as f64];
                    if (v[0] * v[3] - v[1] * v[2]).abs() > 1e-12 {
                        f.matriz = v;
                    }
                }
            }
            Programa::Type1(t) => f.matriz = t.matriz,
            Programa::Nada => {}
        }

        if matches!(f.programa, Programa::Nada) {
            let base = doc.get(fd, b"BaseFont").and_then(|o| o.como_nombre().map(|n| String::from_utf8_lossy(n).into_owned())).unwrap_or_default();
            let base = match base.find('+') {
                Some(6) => base[7..].to_string(),
                _ => base,
            };
            let peso = doc.get(&descriptor, b"FontWeight").and_then(|o| o.como_num()).unwrap_or(0.0);
            let angulo = doc.get(&descriptor, b"ItalicAngle").and_then(|o| o.como_num()).unwrap_or(0.0);
            let (i, s) = elegir_sustituto(&base, flags, peso, angulo);
            if let Some(b) = incrustada(i) {
                if let Ok(face) = ttf_parser::Face::parse(&b, 0) {
                    let u = face.units_per_em().max(16) as f64;
                    f.matriz = [1.0 / u, 0.0, 0.0, 1.0 / u, 0.0, 0.0];
                }
                f.programa = Programa::Ttf(b);
                f.sustituto = s;

                // Una no incrustada con nombre de las 14 nunca es simbólica, salvo Symbol y Dingbats.
                if s == Sustituto::Texto {
                    f.simbolica = false;
                }
            } else {
                f.falta = true;
            }
            // Una compuesta (CJK casi siempre) sin incrustar: las sustitutas solo traen letras latinas, griegas y
            // cirílicas. Se pinta lo que se pueda, pero se avisa (la app puede preferir el dibujo del sistema, que tiene
            // las fuentes CJK del teléfono).
            if sub == b"Type0" {
                f.falta = true;
            }
        }

        // Sin /Widths (lo pide la especificación, pero hay quien no los pone): el avance de cada glifo, del programa.
        f.avances_propios = sub != b"Type0" && d.get(b"Widths").is_none() && !matches!(f.programa, Programa::Nada);
        if sub == b"Type0" {
            if desc_sub == b"CIDFontType2" {
                match doc.get(fd, b"CIDToGIDMap") {
                    Some(v) => {
                        if let Some(fl) = v.como_flujo() {
                            if let Ok(x) = doc.datos_flujo(fl) {
                                f.cid_a_gid = Some(x.datos.chunks(2).map(|c| u16::from_be_bytes([c[0], *c.get(1).unwrap_or(&0)])).collect());
                            }
                        }
                    }
                    None => {}
                }
            }
        } else {
            f.leer_codificacion(doc, d, Some(&sub));
        }
        f
    }

    fn leer_codificacion(&mut self, doc: &Documento, d: &Dicc, sub: Option<&[u8]>) {
        let mut base: Option<&'static [u16; 256]> = None;
        match d.get(b"Encoding").map(|o| doc.resolver(o)) {
            Some(v) => match &*v {
                Obj::Nombre(n) => {
                    base = base_por_nombre(n);
                    self.con_codificacion = base.is_some();
                    self.base_explicita = base.is_some();
                }
                Obj::Dicc(e) => {
                    self.con_codificacion = true;
                    base = e.nombre(b"BaseEncoding").and_then(base_por_nombre);
                    self.base_explicita = base.is_some();
                    if let Some(l) = doc.get(e, b"Differences") {
                        let mut c = 0usize;
                        for x in l.como_lista().unwrap_or(&[]) {
                            match x {
                                Obj::Entero(n) => c = (*n).clamp(0, 255) as usize,
                                Obj::Nombre(n) => {
                                    if c < 256 {
                                        self.nombres[c] = Some(n.to_vec());
                                    }
                                    c += 1;
                                }
                                _ => {}
                            }
                        }
                    }
                }
                _ => {}
            },
            None => {}
        }
        // Sin base: la estándar en las no simbólicas (para el TrueType, la WinAnsi de hecho).
        let base = base.or(if self.simbolica && self.sustituto == Sustituto::No && !self.base_explicita {
            None
        } else if sub == Some(b"TrueType") {
            Some(&tablas::WIN_ANSI)
        } else {
            Some(&tablas::STANDARD)
        });
        for c in 0..256 {
            self.unicodes[c] = match &self.nombres[c] {
                Some(n) => crate::texto::codificaciones::unicode_de_nombre(n).and_then(|s| {
                    let mut it = s.chars();
                    let a = it.next()?;
                    it.next().is_none().then_some(a as u32)
                }),
                None => base.map(|b| b[c] as u32).filter(|&u| u != 0),
            };
        }
    }

    /// El avance del glifo en el espacio del texto (sin el tamaño): el de `/Widths`, o el de la sustituta.
    pub fn avance(&self, g: &Glifo) -> f64 {
        if !self.avances_propios {
            return g.avance;
        }
        if let Some(a) = self.avances.lock().unwrap().get(&g.codigo) {
            return *a;
        }
        let c = g.codigo as u8;
        let a = (|| match &self.programa {
            Programa::Ttf(b) => {
                let face = ttf_parser::Face::parse(b, 0).ok()?;
                let gid = self.gid_ttf(&face, c)?;
                Some(face.glyph_hor_advance(ttf_parser::GlyphId(gid))? as f64 * self.matriz[0])
            }
            Programa::Cff(b) => {
                let t = ttf_parser::cff::Table::parse(b)?;
                let gid = self.gid_cff(&t, c)?;
                Some(t.glyph_width(ttf_parser::GlyphId(gid))? as f64 * self.matriz[0])
            }
            Programa::Type1(t) => {
                let n = self.nombre_type1(t, c)?;
                Some(t.avance(&n)? * self.matriz[0])
            }
            Programa::Nada => None,
        })()
        .unwrap_or(g.avance);
        self.avances.lock().unwrap().insert(g.codigo, a);
        a
    }

    /// El contorno del glifo (en el espacio del glifo: hay que aplicar [Self::matriz]).
    pub fn forma(&self, g: &Glifo) -> Option<Arc<Path>> {
        if self.type3.is_some() {
            return None;
        }
        let clave = if self.metricas.tipo == Tipo::Compuesta { g.cid } else { g.codigo };
        if let Some(p) = self.cache.lock().unwrap().get(&clave) {
            return p.clone();
        }
        let p = self.leer_forma(g).map(Arc::new);
        let mut c = self.cache.lock().unwrap();
        if c.len() > 20_000 {
            c.clear();
        }
        c.insert(clave, p.clone());
        p
    }

    fn leer_forma(&self, g: &Glifo) -> Option<Path> {
        let compuesta = self.metricas.tipo == Tipo::Compuesta;
        let codigo = g.codigo;
        let mut pb = PathBuilder::new();
        let mut ancho_programa: Option<f64> = None;
        match &self.programa {
            Programa::Ttf(b) => {
                let face = ttf_parser::Face::parse(b, 0).ok()?;
                let gid = if compuesta && self.sustituto == Sustituto::No {
                    let cid = g.cid;
                    match &self.cid_a_gid {
                        Some(m) => *m.get(cid as usize)?,
                        None => {
                            // OpenType CFF con CID: por el CID del CFF de dentro.
                            if let Some(cff) = face.tables().cff {
                                self.gid_por_cid_cff(&cff, cid as u16).unwrap_or(cid as u16)
                            } else {
                                cid as u16
                            }
                        }
                    }
                } else if compuesta {
                    // Sustituto de una compuesta: por el texto del glifo.
                    let u = g.texto.as_ref().and_then(|s| s.chars().next())? as u32;
                    face.glyph_index(char::from_u32(u)?)?.0
                } else {
                    self.gid_ttf(&face, codigo as u8)?
                };
                let gid = ttf_parser::GlyphId(gid);
                ancho_programa = face.glyph_hor_advance(gid).map(|a| a as f64);
                // Una OpenType con CFF: sus contornos con el intérprete propio (ver [super::cff]).
                let cff_crudo = face.raw_face().table(ttf_parser::Tag::from_bytes(b"CFF "));
                let hecho = match (cff_crudo.and_then(super::cff::Cff::leer), face.tables().cff) {
                    (Some(c), Some(t)) => c.contorno(gid.0, &mut pb, &|cod| por_codigo_estandar(&t, cod)),
                    _ => false,
                };
                if !hecho {
                    face.outline_glyph(gid, &mut Constructor(&mut pb));
                }
            }
            Programa::Cff(b) => {
                let t = ttf_parser::cff::Table::parse(b)?;
                let gid = if compuesta {
                    self.gid_por_cid_cff(&t, g.cid as u16).unwrap_or(g.cid as u16)
                } else {
                    self.gid_cff(&t, codigo as u8)?
                };
                match super::cff::Cff::leer(b) {
                    Some(c) => {
                        c.contorno(gid, &mut pb, &|cod| por_codigo_estandar(&t, cod));
                    }
                    None => {
                        let _ = t.outline(ttf_parser::GlyphId(gid), &mut Constructor(&mut pb));
                    }
                }
            }
            Programa::Type1(t) => {
                let n = self.nombre_type1(t, codigo as u8)?;
                return t.forma(&n);
            }
            Programa::Nada => return None,
        }
        let p = pb.finish()?;
        // Un sustituto se estira (o encoge) a lo ancho hasta el ancho que dice el PDF.
        if self.sustituto != Sustituto::No && !self.avances_propios {
            if let Some(ap) = ancho_programa.filter(|&a| a > 0.0) {
                let quiere = g.avance / self.matriz[0];
                if quiere > 0.0 {
                    let k = (quiere / ap).clamp(0.4, 2.5);
                    if (k - 1.0).abs() > 0.02 {
                        return p.transform(Transform::from_scale(k as f32, 1.0));
                    }
                }
            }
        }
        Some(p)
    }

    /// El nombre del glifo de un código en una Type 1: `/Differences`, la codificación propia o la estándar, o por
    /// su Unicode.
    fn nombre_type1(&self, t: &Type1, c: u8) -> Option<String> {
        let c = c as usize;
        let mut candidatos: Vec<String> = Vec::new();
        if let Some(n) = &self.nombres[c] {
            candidatos.push(String::from_utf8_lossy(n).into_owned());
        }
        if self.usa_la_propia() {
            match &t.codificacion {
                Some(e) => {
                    if let Some(n) = &e[c] {
                        candidatos.push(n.clone());
                    }
                }
                None => {
                    if let Some(n) = super::type1::nombre_estandar(c as u8) {
                        candidatos.push(n.to_string());
                    }
                }
            }
        }
        if let Some(u) = self.unicodes[c] {
            candidatos.extend(nombre_de_unicode(u));
        }
        candidatos.into_iter().find(|n| t.tiene(n))
    }

    /// Si manda la codificación propia del programa (Type1/CFF): sin `/Encoding`, o simbólica sin base dicha (9.6.6.1).
    fn usa_la_propia(&self) -> bool {
        !self.con_codificacion || (self.simbolica && !self.base_explicita)
    }

    fn gid_por_cid_cff(&self, t: &ttf_parser::cff::Table, cid: u16) -> Option<u16> {
        let m = self.cff_cid.get_or_init(|| {
            let mut m = HashMap::new();
            for g in 0..t.number_of_glyphs() {
                if let Some(c) = t.glyph_cid(ttf_parser::GlyphId(g)) {
                    m.insert(c, g);
                }
            }
            m
        });
        if m.is_empty() {
            None
        } else {
            m.get(&cid).copied()
        }
    }

    fn gid_cff(&self, t: &ttf_parser::cff::Table, c: u8) -> Option<u16> {
        if let Some(n) = &self.nombres[c as usize] {
            if let Some(g) = std::str::from_utf8(n).ok().and_then(|n| t.glyph_index_by_name(n)) {
                return Some(g.0);
            }
        }
        if self.usa_la_propia() {
            if let Some(g) = t.glyph_index(c) {
                if g.0 != 0 {
                    return Some(g.0);
                }
            }
        }
        if let Some(u) = self.unicodes[c as usize] {
            for n in nombre_de_unicode(u) {
                if let Some(g) = t.glyph_index_by_name(&n) {
                    return Some(g.0);
                }
            }
        }
        t.glyph_index(c).map(|g| g.0)
    }

    fn gid_ttf(&self, face: &ttf_parser::Face, c: u8) -> Option<u16> {
        let u = match self.sustituto {
            Sustituto::Simbolo => symbol_a_unicode(c),
            Sustituto::Dingbats => dingbats_a_unicode(c),
            _ => self.unicodes[c as usize],
        };
        let cmap = face.tables().cmap;
        let sub = |p: u16, e: Option<u16>| cmap.and_then(|m| m.subtables.into_iter().find(|s| plataforma(s.platform_id) == p && e.map(|e| s.encoding_id == e).unwrap_or(true)));
        let por = |s: Option<ttf_parser::cmap::Subtable>, k: u32| -> Option<u16> { s?.glyph_index(k).map(|g| g.0).filter(|&g| g != 0) };
        if self.sustituto != Sustituto::No {
            let s = sub(3, Some(1)).or_else(|| sub(0, None));
            return por(s, u?).or_else(|| por(s, 0x20));
        }
        let ms_unicode = sub(3, Some(1)).or_else(|| sub(3, Some(10))).or_else(|| sub(0, None));
        let ms_simbolo = sub(3, Some(0));
        let mac = sub(1, Some(0));
        if !self.simbolica || ms_simbolo.is_none() {
            if let Some(u) = u {
                if let Some(g) = por(ms_unicode, u) {
                    return Some(g);
                }
            }
        }
        for base in [0u32, 0xF000, 0xF100, 0xF200] {
            if let Some(g) = por(ms_simbolo, base + c as u32) {
                return Some(g);
            }
        }
        if let Some(n) = &self.nombres[c as usize] {
            if let Some(g) = std::str::from_utf8(n).ok().and_then(|n| face.glyph_index_by_name(n)) {
                return Some(g.0);
            }
        }
        if let Some(g) = por(mac, c as u32) {
            return Some(g);
        }
        if let Some(u) = u {
            if let Some(g) = por(ms_unicode, u) {
                return Some(g);
            }
        }
        if let Some(g) = por(ms_unicode, c as u32) {
            return Some(g);
        }
        // Sin tabla que valga: el código es el glifo (lo hacen muchos subconjuntos).
        if cmap.map(|m| m.subtables.is_empty()).unwrap_or(true) || ms_unicode.is_none() && ms_simbolo.is_none() && mac.is_none() {
            return Some(c as u16);
        }
        None
    }
}

/// El glifo de un código de StandardEncoding en un CFF (lo pide `seac`).
fn por_codigo_estandar(t: &ttf_parser::cff::Table, c: u8) -> Option<u16> {
    let n = super::type1::nombre_estandar(c)?;
    t.glyph_index_by_name(n).map(|g| g.0)
}

fn plataforma(p: ttf_parser::PlatformId) -> u16 {
    match p {
        ttf_parser::PlatformId::Unicode => 0,
        ttf_parser::PlatformId::Macintosh => 1,
        ttf_parser::PlatformId::Iso => 2,
        ttf_parser::PlatformId::Windows => 3,
        ttf_parser::PlatformId::Custom => 4,
    }
}
