//! **El intérprete de los flujos de contenido, para el texto** (ISO 32000-1, 8.2–8.4 y 9.3–9.4): la matriz de la
//! página (`cm`, `q`/`Q`), el estado del texto (`Tc`, `Tw`, `Tz`, `TL`, `Tf`, `Tr`, `Ts`), su posición (`Td`, `TD`,
//! `Tm`, `T*`) y lo que se muestra (`Tj`, `TJ`, `'`, `"`), entrando en los formularios (`Do`) y saltando las imágenes
//! incrustadas (`BI ... ID ... EI`). Los trazos y rellenos no se dibujan: solo se sigue la matriz.
//!
//! Sale cada glifo con su caja en la vista de la página (puntos desde arriba a la izquierda de lo que se ve, ya
//! girado), su tamaño de letra, su dirección y si es negrita. `/ActualText` (14.9.4) manda sobre el texto de los
//! glifos que cubre (ligaduras, guiones de partición).

use super::fuentes::{Fuente, Tipo};
use crate::documento::Documento;
use crate::lexico::{es_blanco, Lexico, Tok};
use crate::objeto::{Dicc, Obj};
use crate::paginas::Pagina;
use std::collections::HashSet;
use std::sync::Arc;

/// Lo alto de la tinta sobre la línea base y lo bajo, en emes (las mayúsculas con tilde y las letras con rabo).
pub const ARRIBA: f64 = 0.86;
pub const ABAJO: f64 = 0.24;

const MAX_OPERACIONES: usize = 30_000_000;
const MAX_GLIFOS: usize = 2_000_000;
const MAX_FORMULARIOS: usize = 12;

#[derive(Clone, Debug)]
pub struct GlifoEnPagina {
    pub texto: String,
    /// La caja de la tinta en la vista (puntos).
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
    /// La línea base en la vista: el origen del glifo y donde acaba su avance.
    pub ox: f64,
    pub oy: f64,
    pub fx: f64,
    pub fy: f64,
    /// El tamaño de la letra en la vista (puntos).
    pub tam: f64,
    /// 0 de izquierda a derecha, 1 de arriba abajo, 2 de derecha a izquierda (boca abajo), 3 de abajo arriba.
    pub dir: u8,
    pub negrita: bool,
}

type M = [f64; 6];

fn mul(a: &M, b: &M) -> M {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn aplicar(m: &M, x: f64, y: f64) -> (f64, f64) {
    (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5])
}

const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[derive(Clone)]
struct Estado {
    ctm: M,
    tc: f64,
    tw: f64,
    th: f64,
    tl: f64,
    tfs: f64,
    ts: f64,
    tr: i64,
    fuente: Option<Arc<Fuente>>,
}

struct Interprete<'a> {
    doc: &'a Documento,
    pagina: &'a Pagina,
    glifos: Vec<GlifoEnPagina>,
    ops: usize,
    formularios: HashSet<u32>,
    /// Por cada BDC/BMC abierto: si trae /ActualText, el texto y desde qué glifo.
    marcas: Vec<Option<(String, usize)>>,
    w: f64,
    h: f64,
}

/// Los glifos de la página `p`, en el orden en que se dibujan.
pub fn glifos_de_pagina(doc: &Documento, p: &Pagina) -> crate::error::Resultado<Vec<GlifoEnPagina>> {
    let contenido = contenido_de(doc, p)?;
    let (w, h) = p.tamano();
    let mut it = Interprete { doc, pagina: p, glifos: Vec::new(), ops: 0, formularios: HashSet::new(), marcas: Vec::new(), w, h };
    let mut st = Estado { ctm: ID, tc: 0.0, tw: 0.0, th: 1.0, tl: 0.0, tfs: 0.0, ts: 0.0, tr: 0, fuente: None };
    let recursos = p.recursos.as_deref().map(|r| doc.resolver(r).como_dicc().cloned()).flatten();
    it.ejecutar(&contenido, recursos.as_ref(), &mut st, 0);
    Ok(it.glifos)
}

/// Los flujos de `/Contents`, decodificados y unidos.
pub fn contenido_de(doc: &Documento, p: &Pagina) -> crate::error::Resultado<Vec<u8>> {
    let Some(c) = p.diccionario().get(b"Contents") else { return Ok(Vec::new()) };
    let v = doc.resolver(c);
    let mut out = Vec::new();
    let mut uno = |o: &Obj| -> crate::error::Resultado<()> {
        let r = doc.resolver(o);
        if let Some(f) = r.como_flujo() {
            let d = doc.datos_flujo(f)?;
            out.extend_from_slice(&d.datos);
            out.push(b'\n');
        }
        Ok(())
    };
    match &*v {
        Obj::Lista(l) => {
            for o in l {
                match uno(o) {
                    Err(crate::error::Error::Clave) => return Err(crate::error::Error::Clave),
                    Err(e @ crate::error::Error::Limite(_)) => return Err(e),
                    _ => {}
                }
            }
        }
        o @ Obj::Flujo(_) => uno(o)?,
        _ => {}
    }
    Ok(out)
}

impl Interprete<'_> {
    fn fuente(&self, recursos: Option<&Dicc>, nombre: &[u8]) -> Option<Arc<Fuente>> {
        let doc = self.doc;
        let fuentes = doc.get(recursos?, b"Font")?;
        let v = fuentes.como_dicc()?.get(nombre)?;
        match v {
            Obj::Ref(r) => {
                if let Some(f) = doc.fuentes.lock().unwrap().get(&r.num) {
                    return Some(f.clone());
                }
                let o = doc.objeto(r.num)?;
                let f = Arc::new(Fuente::leer(doc, o.como_dicc()?));
                let mut c = doc.fuentes.lock().unwrap();
                if c.len() > 2048 {
                    c.clear();
                }
                c.insert(r.num, f.clone());
                Some(f)
            }
            Obj::Dicc(d) => Some(Arc::new(Fuente::leer(doc, d))),
            _ => None,
        }
    }

    fn ejecutar(&mut self, datos: &[u8], recursos: Option<&Dicc>, st: &mut Estado, prof: usize) {
        let mut l = Lexico::contenido(datos);
        let mut ops: Vec<Obj> = Vec::with_capacity(8);
        let mut pila: Vec<Estado> = Vec::new();
        let mut tm: M = ID;
        let mut tlm: M = ID;
        while let Some(t) = l.token() {
            let op = match t {
                Tok::Obj(o) => {
                    if ops.len() < 64 {
                        ops.push(o);
                    }
                    continue;
                }
                Tok::Op(op) => op,
            };
            self.ops += 1;
            if self.ops > MAX_OPERACIONES || self.glifos.len() > MAX_GLIFOS || self.doc.cancelado() {
                return;
            }
            let n = |i: usize| -> f64 { ops.get(i).and_then(|o| o.como_num()).unwrap_or(0.0) };
            let num = |ops: &Vec<Obj>, k: usize| -> Option<Vec<f64>> {
                if ops.len() < k {
                    return None;
                }
                ops[ops.len() - k..].iter().map(|o| o.como_num()).collect()
            };
            match op {
                b"q" => {
                    if pila.len() < 1024 {
                        pila.push(st.clone());
                    }
                }
                b"Q" => {
                    if let Some(s) = pila.pop() {
                        *st = s;
                    }
                }
                b"cm" => {
                    if let Some(v) = num(&ops, 6) {
                        st.ctm = mul(&[v[0], v[1], v[2], v[3], v[4], v[5]], &st.ctm);
                    }
                }
                b"BT" => {
                    tm = ID;
                    tlm = ID;
                }
                b"ET" => {}
                b"Tc" => st.tc = n(0),
                b"Tw" => st.tw = n(0),
                b"Tz" => st.th = n(0) / 100.0,
                b"TL" => st.tl = n(0),
                b"Ts" => st.ts = n(0),
                b"Tr" => st.tr = n(0) as i64,
                b"Tf" => {
                    if let (Some(Obj::Nombre(nom)), Some(t)) = (ops.first(), ops.get(1).and_then(|o| o.como_num())) {
                        st.fuente = self.fuente(recursos, nom);
                        st.tfs = t;
                    }
                }
                b"Td" => {
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, n(0), n(1)], &tlm);
                    tm = tlm;
                }
                b"TD" => {
                    st.tl = -n(1);
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, n(0), n(1)], &tlm);
                    tm = tlm;
                }
                b"Tm" => {
                    if let Some(v) = num(&ops, 6) {
                        tlm = [v[0], v[1], v[2], v[3], v[4], v[5]];
                        tm = tlm;
                    }
                }
                b"T*" => {
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -st.tl], &tlm);
                    tm = tlm;
                }
                b"Tj" => {
                    if let Some(Obj::Cadena(s)) = ops.last() {
                        let s = s.clone();
                        self.mostrar(&s, st, &mut tm);
                    }
                }
                b"'" => {
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -st.tl], &tlm);
                    tm = tlm;
                    if let Some(Obj::Cadena(s)) = ops.last() {
                        let s = s.clone();
                        self.mostrar(&s, st, &mut tm);
                    }
                }
                b"\"" => {
                    st.tw = n(0);
                    st.tc = n(1);
                    tlm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, -st.tl], &tlm);
                    tm = tlm;
                    if let Some(Obj::Cadena(s)) = ops.get(2) {
                        let s = s.clone();
                        self.mostrar(&s, st, &mut tm);
                    }
                }
                b"TJ" => {
                    if let Some(Obj::Lista(lista)) = ops.last() {
                        let lista = lista.clone();
                        for x in &lista {
                            match x {
                                Obj::Cadena(s) => self.mostrar(s, st, &mut tm),
                                o => {
                                    if let Some(v) = o.como_num() {
                                        let vertical = st.fuente.as_ref().is_some_and(|f| f.vertical);
                                        let d = -v / 1000.0 * st.tfs;
                                        if vertical {
                                            tm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, d], &tm);
                                        } else {
                                            tm = mul(&[1.0, 0.0, 0.0, 1.0, d * st.th, 0.0], &tm);
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                b"Do" => {
                    if let Some(Obj::Nombre(nom)) = ops.first() {
                        let nom = nom.clone();
                        self.formulario(recursos, &nom, st, prof);
                    }
                }
                b"BI" => saltar_imagen(&mut l),
                b"BDC" | b"BMC" => {
                    let mut actual = None;
                    if op == b"BDC" {
                        let props = match ops.get(1) {
                            Some(Obj::Dicc(d)) => Some(d.clone()),
                            Some(Obj::Nombre(nm)) => recursos
                                .and_then(|r| self.doc.get(r, b"Properties"))
                                .and_then(|p| p.como_dicc().and_then(|p| p.get(nm).map(|x| self.doc.resolver(x).clone())))
                                .and_then(|o| o.como_dicc().cloned()),
                            _ => None,
                        };
                        if let Some(t) = props.as_ref().and_then(|p| p.get(b"ActualText")).and_then(|o| o.como_cadena()) {
                            actual = Some((super::codificaciones::texto_pdf(t), self.glifos.len()));
                        }
                    }
                    if self.marcas.len() < 256 {
                        self.marcas.push(actual);
                    }
                }
                b"EMC" => {
                    if let Some(Some((t, desde))) = self.marcas.pop() {
                        if desde < self.glifos.len() {
                            for (k, g) in self.glifos[desde..].iter_mut().enumerate() {
                                g.texto = if k == 0 { t.clone() } else { String::new() };
                            }
                        }
                    }
                }
                _ => {}
            }
            ops.clear();
        }
    }

    fn formulario(&mut self, recursos: Option<&Dicc>, nombre: &[u8], st: &mut Estado, prof: usize) {
        if prof >= MAX_FORMULARIOS {
            return;
        }
        let doc = self.doc;
        let Some(xo) = recursos.and_then(|r| doc.get(r, b"XObject")) else { return };
        let Some(v) = xo.como_dicc().and_then(|d| d.get(nombre)).cloned() else { return };
        let r = v.como_ref();
        if let Some(r) = r {
            if self.formularios.contains(&r.num) {
                return; // un formulario que se dibuja a sí mismo
            }
        }
        let o = doc.resolver(&v);
        let Some(f) = o.como_flujo() else { return };
        if f.dicc.nombre(b"Subtype") != Some(b"Form") {
            return;
        }
        let Ok(datos) = doc.datos_flujo(f) else { return };
        let m = doc.get(&f.dicc, b"Matrix").and_then(|o| o.como_lista().map(|l| l.iter().filter_map(|x| x.como_num()).collect::<Vec<_>>()));
        let mut st2 = st.clone();
        if let Some(m) = m.filter(|m| m.len() == 6) {
            st2.ctm = mul(&[m[0], m[1], m[2], m[3], m[4], m[5]], &st.ctm);
        }
        let propios = doc.get(&f.dicc, b"Resources").and_then(|o| o.como_dicc().cloned());
        if let Some(r) = r {
            self.formularios.insert(r.num);
        }
        let rec = propios.as_ref().or(recursos);
        self.ejecutar(&datos.datos, rec, &mut st2, prof + 1);
        if let Some(r) = r {
            self.formularios.remove(&r.num);
        }
    }

    fn mostrar(&mut self, s: &[u8], st: &Estado, tm: &mut M) {
        let Some(f) = st.fuente.clone() else {
            return;
        };
        let tfs = st.tfs;
        let th = st.th;
        let simple = f.tipo != Tipo::Compuesta;
        let vertical = f.vertical;
        let negrita = f.negrita || st.tr == 2;
        let pagina = self.pagina;
        let (w, h) = (self.w, self.h);
        let ctm = st.ctm;
        let mut nuevos: Vec<GlifoEnPagina> = Vec::new();
        f.glifos(s, |g| {
            let trm = mul(&mul(&[tfs * th, 0.0, 0.0, tfs, 0.0, st.ts], tm), &ctm);
            let a = g.avance;
            let espacio = (simple || g.bytes == 1) && g.codigo == 32;
            // Las cuatro esquinas de la tinta y la línea base, en la vista.
            let (xa, xb, ya, yb) = if vertical { (-0.5, 0.5, -1.0 + ABAJO, ABAJO) } else { (0.0, a, -ABAJO, ARRIBA) };
            let esquinas = [(xa, ya), (xb, ya), (xb, yb), (xa, yb)].map(|(x, y)| {
                let (px, py) = aplicar(&trm, x, y);
                pagina.a_vista(px, py)
            });
            let (ox, oy) = {
                let (px, py) = aplicar(&trm, 0.0, 0.0);
                pagina.a_vista(px, py)
            };
            let (fx, fy) = {
                let (px, py) = if vertical { aplicar(&trm, 0.0, -1.0) } else { aplicar(&trm, a.max(1e-3), 0.0) };
                pagina.a_vista(px, py)
            };
            let (ux, uy) = {
                let (px, py) = aplicar(&trm, 0.0, 1.0);
                pagina.a_vista(px, py)
            };
            let tam = ((ux - ox).powi(2) + (uy - oy).powi(2)).sqrt();
            let (dx, dy) = (fx - ox, fy - oy);
            let dir = if dx.abs() >= dy.abs() {
                if dx >= 0.0 {
                    0
                } else {
                    2
                }
            } else if dy > 0.0 {
                1
            } else {
                3
            };
            let x0 = esquinas.iter().map(|p| p.0).fold(f64::INFINITY, f64::min);
            let x1 = esquinas.iter().map(|p| p.0).fold(f64::NEG_INFINITY, f64::max);
            let y0 = esquinas.iter().map(|p| p.1).fold(f64::INFINITY, f64::min);
            let y1 = esquinas.iter().map(|p| p.1).fold(f64::NEG_INFINITY, f64::max);
            let cx = (x0 + x1) / 2.0;
            let cy = (y0 + y1) / 2.0;
            let dentro = cx > -0.02 * w && cx < 1.02 * w && cy > -0.02 * h && cy < 1.02 * h;
            if let Some(t) = g.texto.map(abrir_ligaduras) {
                if dentro && tam > 0.05 && tam.is_finite() && !t.is_empty() {
                    nuevos.push(GlifoEnPagina { texto: t, x0, y0, x1, y1, ox, oy, fx, fy, tam, dir, negrita });
                }
            }
            // El avance (9.4.4).
            if vertical {
                // El avance vertical w1y de /W2 o /DW2 (9.7.4.3; −1000 por defecto).
                let (_, _, w1y) = f.vertical_de(g.cid, (a * 1000.0) as f32);
                let ty = w1y as f64 * 0.001 * tfs + st.tc + if espacio { st.tw } else { 0.0 };
                *tm = mul(&[1.0, 0.0, 0.0, 1.0, 0.0, ty], tm);
            } else {
                let tx = (a * tfs + st.tc + if espacio { st.tw } else { 0.0 }) * th;
                *tm = mul(&[1.0, 0.0, 0.0, 1.0, tx, 0.0], tm);
            }
        });
        self.glifos.extend(nuevos);
    }
}

/// Salta una imagen incrustada: el diccionario hasta `ID`, los datos hasta un `EI` entre blancos.
fn saltar_imagen(l: &mut Lexico) {
    // Hasta ID.
    while let Some(t) = l.token() {
        if let Tok::Op(b"ID") = t {
            break;
        }
    }
    let b = l.b;
    let mut p = l.pos + 1;
    while p + 2 <= b.len() {
        match memchr::memchr(b'E', &b[p..]) {
            Some(k) => {
                let i = p + k;
                if b.get(i + 1) == Some(&b'I') && (i == 0 || es_blanco(b[i - 1])) && b.get(i + 2).is_none_or(|&c| es_blanco(c)) {
                    l.pos = i + 2;
                    return;
                }
                p = i + 1;
            }
            None => break,
        }
    }
    l.pos = b.len();
}

/// Las ligaduras tipográficas (ﬁ, ﬂ, ﬀ...) como sus letras: es lo que se espera al copiar, buscar o leer en voz alta.
fn abrir_ligaduras(t: String) -> String {
    if !t.chars().any(|c| ('\u{fb00}'..='\u{fb06}').contains(&c)) {
        return t;
    }
    let mut o = String::with_capacity(t.len() + 2);
    for c in t.chars() {
        match c {
            '\u{fb00}' => o.push_str("ff"),
            '\u{fb01}' => o.push_str("fi"),
            '\u{fb02}' => o.push_str("fl"),
            '\u{fb03}' => o.push_str("ffi"),
            '\u{fb04}' => o.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => o.push_str("st"),
            c => o.push(c),
        }
    }
    o
}
