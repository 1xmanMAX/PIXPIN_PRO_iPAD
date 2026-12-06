//! **Las fuentes, para sacar texto** (ISO 32000-1, 9.5 a 9.10): qué código es cada glifo, qué ancho tiene y qué
//! texto Unicode representa. Fuentes simples (Type1, TrueType, MMType1) con su codificación base (Standard, WinAnsi,
//! MacRoman) y sus `/Differences`; Type3 con su `/FontMatrix`; Type0 compuestas con su CMap de codificación
//! (Identity-H/V, los Unicode predefinidos o uno incrustado) y sus anchos `/W`; y en todas, el `/ToUnicode`, que
//! manda sobre lo demás.
//!
//! No se leen los programas de las fuentes (los glifos): para el texto no hacen falta.

use super::codificaciones::{tabla, unicode_de_nombre, Base};
use crate::documento::Documento;
use crate::lexico::{Lexico, Tok};
use crate::objeto::{Dicc, Obj};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tipo {
    Simple,
    Type3,
    Compuesta,
}

/// Un CMap: rangos de códigos (con su largo en bytes) y, si es de codificación, código → CID; si es `/ToUnicode`,
/// código → texto.
#[derive(Default, Debug, Clone)]
pub struct CMap {
    /// (largo, desde, hasta) de cada rango de `begincodespacerange`.
    pub espacios: Vec<(usize, u32, u32)>,
    pub cids: Vec<(u32, u32, u32)>,
    pub cid_sueltos: HashMap<u32, u32>,
    pub textos: HashMap<u32, String>,
    /// Rangos grandes de bfrange: (desde, hasta, primer texto en UTF-16).
    pub rangos_texto: Vec<(u32, u32, Vec<u16>)>,
}

impl CMap {
    fn texto(&self, c: u32) -> Option<String> {
        if let Some(t) = self.textos.get(&c) {
            return Some(t.clone());
        }
        for (a, b, base) in &self.rangos_texto {
            if (*a..=*b).contains(&c) {
                let mut u = base.clone();
                if let Some(l) = u.last_mut() {
                    *l = l.wrapping_add((c - a) as u16);
                }
                return Some(String::from_utf16_lossy(&u));
            }
        }
        None
    }

    fn cid(&self, c: u32) -> Option<u32> {
        if let Some(v) = self.cid_sueltos.get(&c) {
            return Some(*v);
        }
        self.cids.iter().find(|(a, b, _)| (*a..=*b).contains(&c)).map(|(a, _, v)| v + (c - a))
    }

    /// El largo del código que empieza en `b` según los rangos (el más corto que encaje).
    fn largo(&self, b: &[u8]) -> Option<usize> {
        for n in 1..=4usize {
            if b.len() < n {
                break;
            }
            let v = b[..n].iter().fold(0u32, |a, &x| (a << 8) | x as u32);
            if self.espacios.iter().any(|&(l, a, z)| l == n && v >= a && v <= z) {
                return Some(n);
            }
        }
        None
    }
}

fn hex_a_u32(b: &[u8]) -> u32 {
    b.iter().take(4).fold(0u32, |a, &x| (a << 8) | x as u32)
}

fn utf16(b: &[u8]) -> Vec<u16> {
    b.chunks(2).map(|c| if c.len() == 2 { u16::from_be_bytes([c[0], c[1]]) } else { c[0] as u16 }).collect()
}

/// Lee un CMap (de codificación o `/ToUnicode`) de su texto.
pub fn leer_cmap(datos: &[u8]) -> CMap {
    let mut m = CMap::default();
    let mut l = Lexico::contenido(datos);
    let mut pila: Vec<Obj> = Vec::new();
    let mut modo: &[u8] = b"";
    let mut total = 0usize;
    while let Some(t) = l.token() {
        total += 1;
        if total > 2_000_000 {
            break;
        }
        match t {
            Tok::Obj(o) => {
                pila.push(o);
                if pila.len() > 4096 {
                    pila.clear();
                }
            }
            Tok::Op(op) => {
                match op {
                    b"begincodespacerange" | b"beginbfchar" | b"beginbfrange" | b"begincidrange" | b"begincidchar" => {
                        modo = match op {
                            b"begincodespacerange" => b"cs",
                            b"beginbfchar" => b"bfc",
                            b"beginbfrange" => b"bfr",
                            b"begincidrange" => b"cidr",
                            _ => b"cidc",
                        };
                        pila.clear();
                        continue;
                    }
                    b"endcodespacerange" | b"endbfchar" | b"endbfrange" | b"endcidrange" | b"endcidchar" => {
                        match modo {
                            b"cs" => {
                                for p in pila.chunks(2) {
                                    if let [Obj::Cadena(a), Obj::Cadena(b)] = p {
                                        if !a.is_empty() && a.len() <= 4 {
                                            m.espacios.push((a.len(), hex_a_u32(a), hex_a_u32(b)));
                                        }
                                    }
                                }
                            }
                            b"bfc" => {
                                for p in pila.chunks(2) {
                                    if let [Obj::Cadena(a), destino] = p {
                                        let t = match destino {
                                            Obj::Cadena(d) => Some(String::from_utf16_lossy(&utf16(d))),
                                            Obj::Nombre(n) => unicode_de_nombre(n),
                                            _ => None,
                                        };
                                        if let Some(t) = t {
                                            m.textos.insert(hex_a_u32(a), t);
                                        }
                                    }
                                }
                            }
                            b"bfr" => {
                                for p in pila.chunks(3) {
                                    if let [Obj::Cadena(a), Obj::Cadena(b), destino] = p {
                                        let (a, b) = (hex_a_u32(a), hex_a_u32(b));
                                        if b < a || b - a > 65_535 {
                                            continue;
                                        }
                                        match destino {
                                            Obj::Cadena(d) => {
                                                let u = utf16(d);
                                                if b - a > 256 {
                                                    m.rangos_texto.push((a, b, u));
                                                } else {
                                                    for c in a..=b {
                                                        let mut v = u.clone();
                                                        if let Some(x) = v.last_mut() {
                                                            *x = x.wrapping_add((c - a) as u16);
                                                        }
                                                        m.textos.insert(c, String::from_utf16_lossy(&v));
                                                    }
                                                }
                                            }
                                            Obj::Lista(lista) => {
                                                for (k, d) in lista.iter().enumerate() {
                                                    if let Some(d) = d.como_cadena() {
                                                        if a as usize + k > b as usize {
                                                            break;
                                                        }
                                                        m.textos.insert(a + k as u32, String::from_utf16_lossy(&utf16(d)));
                                                    }
                                                }
                                            }
                                            _ => {}
                                        }
                                    }
                                }
                            }
                            b"cidr" => {
                                for p in pila.chunks(3) {
                                    if let [Obj::Cadena(a), Obj::Cadena(b), c] = p {
                                        if let Some(c) = c.como_entero() {
                                            m.cids.push((hex_a_u32(a), hex_a_u32(b), c.max(0) as u32));
                                        }
                                    }
                                }
                            }
                            b"cidc" => {
                                for p in pila.chunks(2) {
                                    if let [Obj::Cadena(a), c] = p {
                                        if let Some(c) = c.como_entero() {
                                            m.cid_sueltos.insert(hex_a_u32(a), c.max(0) as u32);
                                        }
                                    }
                                }
                            }
                            _ => {}
                        }
                        modo = b"";
                    }
                    _ => {}
                }
                pila.clear();
            }
        }
    }
    m
}

/// Los anchos de las 14 fuentes estándar, de la tabla de métricas pública, para ASCII 32–126 (en milésimas de eme).
const HELVETICA: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, 556, 556, 556, 556, 556, 556, 556,
    556, 556, 556, 278, 278, 584, 584, 584, 556, 1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833,
    722, 778, 667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, 333, 556, 556, 500, 556,
    556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, 556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334,
    260, 334, 584,
];
const TIMES: [u16; 95] = [
    250, 333, 408, 500, 500, 833, 778, 180, 333, 333, 500, 564, 250, 333, 250, 278, 500, 500, 500, 500, 500, 500, 500,
    500, 500, 500, 278, 278, 564, 564, 564, 444, 921, 722, 667, 667, 722, 611, 556, 722, 722, 333, 389, 722, 611, 889,
    722, 722, 556, 722, 667, 556, 611, 722, 722, 944, 722, 722, 611, 333, 278, 333, 469, 500, 333, 444, 500, 444, 500,
    444, 333, 500, 500, 278, 278, 500, 278, 778, 500, 500, 500, 500, 333, 389, 278, 500, 500, 722, 500, 500, 444, 480,
    200, 480, 541,
];

fn ancho_estandar(nombre: &str, c: char) -> f32 {
    let n = nombre.to_ascii_lowercase();
    if n.contains("courier") || n.contains("mono") {
        return 600.0;
    }
    let t = if n.contains("times") || n.contains("serif") && !n.contains("sans") { &TIMES } else { &HELVETICA };
    let u = c as u32;
    if (32..=126).contains(&u) {
        t[(u - 32) as usize] as f32
    } else if n.contains("symbol") || n.contains("dingbat") {
        600.0
    } else {
        // Letras acentuadas: como su base, más o menos.
        500.0
    }
}

/// Símbolos de la fuente Symbol (sus letras griegas) para las que no traen codificación.
fn symbol(c: u8) -> Option<char> {
    const MAY: &str = "ΑΒΧΔΕΦΓΗΙϑΚΛΜΝΟΠΘΡΣΤΥςΩΞΨΖ";
    const MIN: &str = "αβχδεφγηιϕκλμνοπθρστυϖωξψζ";
    match c {
        b'A'..=b'Z' => MAY.chars().nth((c - b'A') as usize),
        b'a'..=b'z' => MIN.chars().nth((c - b'a') as usize),
        _ => None,
    }
}

pub struct Fuente {
    pub tipo: Tipo,
    pub nombre: String,
    pub negrita: bool,
    pub vertical: bool,
    /// Simple y Type3: el texto de cada código.
    simples: Vec<Option<String>>,
    /// Simple y Type3: el ancho de cada código (milésimas de eme; en Type3, en unidades del glifo).
    anchos: Vec<f32>,
    ancho_falta: f32,
    /// Compuesta: el CMap de codificación (None = Identity de 2 bytes) y si sus códigos son Unicode.
    codificacion: Option<CMap>,
    codigo_unicode: bool,
    cid_anchos: HashMap<u32, f32>,
    dw: f32,
    /// Métricas verticales (9.7.4.3): `/DW2` (vy, w1y) y `/W2` por CID (w1y, vx, vy), en milésimas de eme.
    dw2: (f32, f32),
    cid_vert: HashMap<u32, (f32, f32, f32)>,
    a_unicode: Option<CMap>,
    /// Escala del espacio del glifo al del texto (0.001, salvo Type3).
    pub escala: f64,
}

/// Un glifo ya decodificado.
pub struct Glifo {
    pub codigo: u32,
    /// El CID (en las compuestas, por su CMap; en las simples, el propio código): lo que usa el dibujo.
    pub cid: u32,
    pub bytes: usize,
    pub texto: Option<String>,
    /// El desplazamiento horizontal en el espacio del texto (ancho × escala), sin el tamaño.
    pub avance: f64,
}

impl Fuente {
    /// Métricas verticales del CID (9.7.4.3), en milésimas de eme: (vx, vy, w1y). `w0`: su ancho horizontal.
    pub fn vertical_de(&self, cid: u32, w0: f32) -> (f32, f32, f32) {
        match self.cid_vert.get(&cid) {
            Some(&(w1y, vx, vy)) => (vx, vy, w1y),
            None => (w0 / 2.0, self.dw2.0, self.dw2.1),
        }
    }
}

impl Fuente {
    pub fn leer(doc: &Documento, d: &Dicc) -> Fuente {
        let sub = d.nombre(b"Subtype").unwrap_or(b"Type1").to_vec();
        let base_font = d.get(b"BaseFont").map(|o| doc.resolver(o).como_nombre().map(|n| String::from_utf8_lossy(n).into_owned())).flatten().unwrap_or_default();
        let nombre = match base_font.find('+') {
            Some(6) => base_font[7..].to_string(),
            _ => base_font.clone(),
        };
        let a_unicode = doc.get(d, b"ToUnicode").and_then(|o| o.como_flujo().and_then(|f| doc.datos_flujo(f).ok())).map(|x| leer_cmap(&x.datos));
        let mut f = Fuente {
            tipo: Tipo::Simple,
            negrita: false,
            vertical: false,
            simples: Vec::new(),
            anchos: Vec::new(),
            ancho_falta: 0.0,
            codificacion: None,
            codigo_unicode: false,
            cid_anchos: HashMap::new(),
            dw: 1000.0,
            dw2: (880.0, -1000.0),
            cid_vert: HashMap::new(),
            a_unicode,
            escala: 0.001,
            nombre: nombre.clone(),
        };
        let descriptor_de = |dd: &Dicc| doc.get(dd, b"FontDescriptor").and_then(|o| o.como_dicc().cloned());
        let mut descriptor = descriptor_de(d);
        if sub == b"Type0" {
            f.tipo = Tipo::Compuesta;
            let desc = doc.get(d, b"DescendantFonts").and_then(|o| o.como_lista().and_then(|l| l.first().map(|x| doc.resolver(x).clone())));
            if let Some(dd) = desc.as_ref().and_then(|o| o.como_dicc()) {
                descriptor = descriptor_de(dd);
                f.dw = doc.get(dd, b"DW").and_then(|o| o.como_num()).unwrap_or(1000.0) as f32;
                if let Some(w) = doc.get(dd, b"W") {
                    if let Some(l) = w.como_lista() {
                        f.cid_anchos = anchos_w(doc, l);
                    }
                }
                if let Some(v) = doc.get(dd, b"DW2").and_then(|o| o.como_lista().map(|l| l.iter().filter_map(|x| doc.resolver(x).como_num()).collect::<Vec<_>>())) {
                    if v.len() >= 2 {
                        f.dw2 = (v[0] as f32, v[1] as f32);
                    }
                }
                if let Some(w2) = doc.get(dd, b"W2") {
                    if let Some(l) = w2.como_lista() {
                        f.cid_vert = metricas_w2(doc, l);
                    }
                }
            }
            match d.get(b"Encoding").map(|o| doc.resolver(o)) {
                Some(v) => match &*v {
                    Obj::Nombre(n) => {
                        let n = String::from_utf8_lossy(n).into_owned();
                        f.vertical = n.ends_with("-V");
                        if n.starts_with("Identity") {
                            f.codificacion = None;
                        } else if n.contains("UCS2") || n.contains("UTF16") {
                            f.codigo_unicode = true;
                            f.codificacion = Some(CMap { espacios: vec![(2, 0, 0xFFFF)], ..Default::default() });
                        } else if n.contains("UTF8") {
                            f.codigo_unicode = true;
                            f.codificacion = Some(CMap {
                                espacios: vec![(1, 0, 0x7F), (2, 0xC280, 0xDFBF), (3, 0xE08080, 0xEFBFBF), (4, 0xF0808080, 0xF48FBFBF)],
                                ..Default::default()
                            });
                        } else {
                            // CMap predefinido de CJK que no se trae: un byte bajo 0x80, dos por encima.
                            f.codificacion = Some(CMap { espacios: vec![(1, 0, 0x80), (2, 0x8100, 0xFFFF)], ..Default::default() });
                        }
                    }
                    Obj::Flujo(fl) => {
                        if let Ok(x) = doc.datos_flujo(fl) {
                            let m = leer_cmap(&x.datos);
                            f.vertical = fl.dicc.get(b"WMode").and_then(|o| o.como_entero()) == Some(1);
                            f.codificacion = Some(m);
                        }
                    }
                    _ => {}
                },
                None => {}
            }
        } else {
            if sub == b"Type3" {
                f.tipo = Tipo::Type3;
                if let Some(m) = doc.get(d, b"FontMatrix").and_then(|o| o.como_lista().map(|l| l.iter().filter_map(|x| x.como_num()).collect::<Vec<_>>())) {
                    if m.len() >= 4 && m[0].abs() > 1e-9 {
                        f.escala = m[0].abs();
                    }
                }
            }
            let flags = descriptor.as_ref().and_then(|dd| doc.get(dd, b"Flags")).and_then(|o| o.como_entero()).unwrap_or(0);
            let simbolica = flags & 4 != 0 && flags & 32 == 0;
            let estandar_simbolo = nombre.starts_with("Symbol") || nombre.starts_with("ZapfDingbats");
            let mut base = if sub == b"TrueType" { Base::WinAnsi } else { Base::Standard };
            if simbolica || estandar_simbolo {
                base = Base::Ninguna;
            }
            let mut difs: Vec<(usize, Vec<u8>)> = Vec::new();
            match d.get(b"Encoding").map(|o| doc.resolver(o)) {
                Some(v) => match &*v {
                    Obj::Nombre(n) => base = base_por_nombre(n).unwrap_or(base),
                    Obj::Dicc(e) => {
                        if let Some(b) = e.nombre(b"BaseEncoding").and_then(base_por_nombre) {
                            base = b;
                        } else if sub != b"Type3" && !simbolica && !estandar_simbolo {
                            base = if sub == b"TrueType" { Base::WinAnsi } else { Base::Standard };
                        }
                        if let Some(l) = doc.get(e, b"Differences") {
                            let mut c = 0usize;
                            for x in l.como_lista().unwrap_or(&[]) {
                                match x {
                                    Obj::Entero(n) => c = (*n).clamp(0, 255) as usize,
                                    Obj::Nombre(n) => {
                                        if c < 256 {
                                            difs.push((c, n.to_vec()));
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
            let t = tabla(base);
            f.simples = (0..256usize)
                .map(|c| match t {
                    Some(t) => {
                        let u = t[c];
                        if u == 0 {
                            None
                        } else {
                            char::from_u32(u as u32).map(|x| x.to_string())
                        }
                    }
                    None => {
                        if nombre.starts_with("Symbol") {
                            symbol(c as u8).map(|x| x.to_string()).or_else(|| if (32..127).contains(&c) { Some((c as u8 as char).to_string()) } else { None })
                        } else if (32..127).contains(&c) || c >= 160 {
                            char::from_u32(c as u32).map(|x| x.to_string())
                        } else {
                            None
                        }
                    }
                })
                .collect();
            for (c, n) in &difs {
                // Un nombre que no se sabe (`g12`, `glyph7`) deja el código sin texto: inventarlo sería peor.
                f.simples[*c] = unicode_de_nombre(n);
            }
            // Anchos.
            let primero = doc.get(d, b"FirstChar").and_then(|o| o.como_entero()).unwrap_or(0).clamp(0, 255) as usize;
            f.ancho_falta = descriptor.as_ref().and_then(|dd| doc.get(dd, b"MissingWidth")).and_then(|o| o.como_num()).unwrap_or(0.0) as f32;
            let anchos = doc.get(d, b"Widths").and_then(|o| o.como_lista().map(|l| l.iter().map(|x| doc.resolver(x).como_num().unwrap_or(0.0) as f32).collect::<Vec<_>>()));
            f.anchos = vec![-1.0; 256];
            if let Some(w) = anchos {
                for (k, a) in w.into_iter().enumerate() {
                    if primero + k < 256 {
                        f.anchos[primero + k] = a;
                    }
                }
            }
            if f.tipo == Tipo::Simple {
                for c in 0..256 {
                    if f.anchos[c] < 0.0 {
                        f.anchos[c] = if f.ancho_falta > 0.0 {
                            f.ancho_falta
                        } else {
                            let ch = f.simples[c].as_ref().and_then(|s| s.chars().next()).unwrap_or(c as u8 as char);
                            ancho_estandar(&nombre, ch)
                        };
                    }
                }
            } else {
                for a in f.anchos.iter_mut() {
                    if *a < 0.0 {
                        *a = 0.0;
                    }
                }
            }
        }
        let peso = descriptor.as_ref().and_then(|dd| doc.get(dd, b"FontWeight")).and_then(|o| o.como_num()).unwrap_or(0.0);
        let flags = descriptor.as_ref().and_then(|dd| doc.get(dd, b"Flags")).and_then(|o| o.como_entero()).unwrap_or(0);
        let n = nombre.to_ascii_lowercase();
        f.negrita = peso >= 600.0
            || flags & (1 << 18) != 0
            || ["bold", "black", "heavy", "semibold", "demi"].iter().any(|k| n.contains(k));
        f
    }

    /// Recorre los glifos de una cadena mostrada con `Tj`/`TJ`.
    pub fn glifos(&self, b: &[u8], mut cada: impl FnMut(Glifo)) {
        match self.tipo {
            Tipo::Simple | Tipo::Type3 => {
                for &c in b {
                    let texto = self.a_unicode.as_ref().and_then(|m| m.texto(c as u32)).or_else(|| self.simples.get(c as usize).cloned().flatten());
                    let a = self.anchos.get(c as usize).copied().unwrap_or(0.0) as f64;
                    cada(Glifo { codigo: c as u32, cid: c as u32, bytes: 1, texto, avance: a * self.escala });
                }
            }
            Tipo::Compuesta => {
                let mut i = 0;
                while i < b.len() {
                    let n = match &self.codificacion {
                        None => self.a_unicode.as_ref().filter(|m| !m.espacios.is_empty()).and_then(|m| m.largo(&b[i..])).unwrap_or(2),
                        Some(m) => m.largo(&b[i..]).unwrap_or(if m.espacios.iter().any(|e| e.0 == 1) { 1 } else { 2 }),
                    }
                    .min(b.len() - i);
                    let codigo = b[i..i + n].iter().fold(0u32, |a, &x| (a << 8) | x as u32);
                    let cid = match &self.codificacion {
                        None => codigo,
                        Some(m) => m.cid(codigo).unwrap_or(if self.codigo_unicode { codigo } else { 0 }),
                    };
                    let mut texto = self.a_unicode.as_ref().and_then(|m| m.texto(codigo));
                    if texto.is_none() && self.codigo_unicode {
                        texto = if n <= 2 {
                            char::from_u32(codigo).map(|c| c.to_string())
                        } else {
                            std::str::from_utf8(&b[i..i + n]).ok().map(|s| s.to_string())
                        };
                    }
                    let a = self.cid_anchos.get(&cid).copied().unwrap_or(self.dw) as f64;
                    cada(Glifo { codigo, cid, bytes: n, texto, avance: a * self.escala });
                    i += n;
                }
            }
        }
    }
}

fn base_por_nombre(n: &[u8]) -> Option<Base> {
    match n {
        b"WinAnsiEncoding" => Some(Base::WinAnsi),
        b"MacRomanEncoding" => Some(Base::MacRoman),
        b"StandardEncoding" | b"MacExpertEncoding" => Some(Base::Standard),
        _ => None,
    }
}

/// `/W2` (9.7.4.3): `c [w1y vx vy ...]` o `c_primero c_ultimo w1y vx vy`.
fn metricas_w2(doc: &Documento, l: &[Obj]) -> HashMap<u32, (f32, f32, f32)> {
    let mut m = HashMap::new();
    let num = |o: &Obj| doc.resolver(o).como_num().unwrap_or(0.0) as f32;
    let mut i = 0;
    while i < l.len() && m.len() < 200_000 {
        let Some(c) = doc.resolver(&l[i]).como_entero() else {
            i += 1;
            continue;
        };
        match l.get(i + 1).map(|o| doc.resolver(o).clone()) {
            Some(Obj::Lista(vs)) => {
                for (k, t) in vs.chunks_exact(3).enumerate() {
                    m.insert((c.max(0) as u32).saturating_add(k as u32), (num(&t[0]), num(&t[1]), num(&t[2])));
                }
                i += 2;
            }
            Some(o) => {
                let hasta = o.como_entero().unwrap_or(c);
                let (Some(a), Some(b), Some(cc)) = (l.get(i + 2), l.get(i + 3), l.get(i + 4)) else { break };
                let v = (num(a), num(b), num(cc));
                let (x, y) = (c.max(0) as u32, hasta.max(0) as u32);
                if y >= x && y - x <= 65_535 {
                    for cid in x..=y {
                        m.insert(cid, v);
                    }
                }
                i += 5;
            }
            None => break,
        }
    }
    m
}

fn anchos_w(doc: &Documento, l: &[Obj]) -> HashMap<u32, f32> {
    let mut m = HashMap::new();
    let mut i = 0;
    while i < l.len() && m.len() < 200_000 {
        let Some(c) = doc.resolver(&l[i]).como_entero() else {
            i += 1;
            continue;
        };
        let sig = l.get(i + 1).map(|o| doc.resolver(o).clone());
        match sig {
            Some(Obj::Lista(ws)) => {
                for (k, w) in ws.iter().enumerate() {
                    if let Some(w) = w.como_num() {
                        m.insert((c.max(0) as u32).saturating_add(k as u32), w as f32);
                    }
                }
                i += 2;
            }
            Some(o) => {
                let hasta = o.como_entero().unwrap_or(c);
                let w = l.get(i + 2).and_then(|x| doc.resolver(x).como_num()).unwrap_or(1000.0) as f32;
                let (a, b) = (c.max(0) as u32, hasta.max(0) as u32);
                if b >= a && b - a <= 65_535 {
                    for cid in a..=b {
                        m.insert(cid, w);
                    }
                }
                i += 3;
            }
            None => break,
        }
    }
    m
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn to_unicode() {
        let m = leer_cmap(
            b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap 1 begincodespacerange <0000> <FFFF> endcodespacerange \
              2 beginbfchar <0003> <0020> <0010> <00660069> endbfchar \
              1 beginbfrange <0020> <0022> <0041> endbfrange 1 beginbfrange <0030> <0031> [<00E1> <00F1>] endbfrange endcmap",
        );
        assert_eq!(m.texto(3).as_deref(), Some(" "));
        assert_eq!(m.texto(0x10).as_deref(), Some("fi"));
        assert_eq!(m.texto(0x22).as_deref(), Some("C"));
        assert_eq!(m.texto(0x31).as_deref(), Some("ñ"));
        assert_eq!(m.largo(&[0, 3]), Some(2));
    }
}
