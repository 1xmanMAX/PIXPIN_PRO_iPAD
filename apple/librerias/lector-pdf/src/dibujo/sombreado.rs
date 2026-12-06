//! **Los sombreados** (ISO 32000-1, 8.7.4.5): de función (tipo 1), axiales (2), radiales (3), mallas de triángulos
//! libres (4) y en retícula (5), y parches de Coons (6) y de producto tensorial (7).
//!
//! Se pintan **píxel a píxel en el espacio de la tesela**: cada píxel se lleva al espacio del sombreado y se calcula su
//! color (con una tabla de 1024 pasos para los de una variable). Las mallas se rasterizan como triángulos con el color
//! interpolado (Gouraud) y los parches se parten en una rejilla de triángulos según lo grandes que salen en pantalla.

use super::color::{a8, Espacio};
use super::funcion::Funcion;
use super::lista::{aplicar, inversa, M};
use crate::documento::Documento;
use crate::objeto::{Dicc, Obj};
use std::sync::{Arc, OnceLock};
use tiny_skia::Pixmap;

const PASOS: usize = 1024;
const MAX_TRIANGULOS: usize = 400_000;

#[derive(Clone, Copy)]
pub struct Vertice {
    pub x: f64,
    pub y: f64,
    /// El color ya en RGB, o (con función) el parámetro `t` en c[0].
    pub c: [f32; 3],
}

pub struct Parche {
    pub p: [[(f64, f64); 4]; 4],
    /// Colores de las esquinas: (u0,v0), (u0,v1), (u1,v1), (u1,v0).
    pub c: [[f32; 3]; 4],
}

pub struct Sombreado {
    pub tipo: u8,
    pub espacio: Arc<Espacio>,
    pub funcion: Option<Arc<Funcion>>,
    pub dominio: [f64; 4],
    pub coords: [f64; 6],
    pub extender: [bool; 2],
    pub matriz: M,
    pub caja: Option<[f64; 4]>,
    pub fondo: Option<[f32; 3]>,
    pub triangulos: Vec<[Vertice; 3]>,
    pub parches: Vec<Parche>,
    tabla: OnceLock<Vec<[u8; 3]>>,
}

fn nums(doc: &Documento, d: &Dicc, k: &[u8]) -> Option<Vec<f64>> {
    let l = doc.get(d, k)?;
    Some(l.como_lista()?.iter().map(|x| doc.resolver(x).como_num().unwrap_or(0.0)).collect())
}

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl Bits<'_> {
    fn leer(&mut self, n: u32) -> Option<u64> {
        if n == 0 || n > 32 {
            return Some(0);
        }
        if self.pos + n as usize > self.d.len() * 8 {
            return None;
        }
        let mut v = 0u64;
        for _ in 0..n {
            let b = self.d[self.pos / 8];
            v = (v << 1) | ((b >> (7 - self.pos % 8)) & 1) as u64;
            self.pos += 1;
        }
        Some(v)
    }
    fn alinear(&mut self) {
        self.pos = self.pos.div_ceil(8) * 8;
    }
}

impl Sombreado {
    pub fn leer(doc: &Documento, o: &Obj, recursos: Option<&Dicc>) -> Option<Sombreado> {
        let v = doc.resolver(o);
        let d = v.como_dicc()?.clone();
        let tipo = doc.get(&d, b"ShadingType")?.como_entero()?;
        if !(1..=7).contains(&tipo) {
            return None;
        }
        let espacio = Arc::new(Espacio::leer(doc, d.get(b"ColorSpace")?, recursos)?);
        let funcion = d.get(b"Function").and_then(|f| Funcion::leer(doc, f)).map(Arc::new);
        let dom = nums(doc, &d, b"Domain");
        let dominio = match (tipo, dom) {
            (1, Some(v)) if v.len() >= 4 => [v[0], v[1], v[2], v[3]],
            (1, _) => [0.0, 1.0, 0.0, 1.0],
            (_, Some(v)) if v.len() >= 2 => [v[0], v[1], 0.0, 0.0],
            _ => [0.0, 1.0, 0.0, 0.0],
        };
        let mut coords = [0.0; 6];
        if let Some(c) = nums(doc, &d, b"Coords") {
            for (i, x) in c.iter().take(6).enumerate() {
                coords[i] = *x;
            }
        }
        let ext = doc.get(&d, b"Extend").and_then(|e| e.como_lista().map(|l| l.iter().map(|x| doc.resolver(x).como_bool().unwrap_or(false)).collect::<Vec<_>>())).unwrap_or_default();
        let matriz = nums(doc, &d, b"Matrix").filter(|m| m.len() >= 6).map(|m| [m[0], m[1], m[2], m[3], m[4], m[5]]).unwrap_or(super::lista::ID);
        let caja = nums(doc, &d, b"BBox").filter(|b| b.len() >= 4).map(|b| [b[0].min(b[2]), b[1].min(b[3]), b[0].max(b[2]), b[1].max(b[3])]);
        let fondo = nums(doc, &d, b"Background").map(|b| b.iter().map(|x| *x as f32).collect::<Vec<_>>()).and_then(|b| espacio.a_rgb(&b));
        let mut s = Sombreado {
            tipo: tipo as u8,
            espacio,
            funcion,
            dominio,
            coords,
            extender: [ext.first().copied().unwrap_or(false), ext.get(1).copied().unwrap_or(false)],
            matriz,
            caja,
            fondo,
            triangulos: Vec::new(),
            parches: Vec::new(),
            tabla: OnceLock::new(),
        };
        if tipo >= 4 {
            let f = v.como_flujo()?;
            let datos = doc.datos_flujo(f).ok()?.datos;
            s.leer_malla(doc, &d, &datos)?;
        }
        if (tipo == 2 || tipo == 3 || tipo == 1) && s.funcion.is_none() {
            return None;
        }
        Some(s)
    }

    /// El color (RGB 0–1) de los valores de color del sombreado (o de `t` si hay función).
    fn color(&self, v: &[f64]) -> [f32; 3] {
        match &self.funcion {
            Some(f) => {
                let mut o = Vec::with_capacity(4);
                f.evaluar(v, &mut o);
                let o: Vec<f32> = o.iter().map(|&x| x as f32).collect();
                self.espacio.a_rgb(&o).unwrap_or([1.0; 3])
            }
            None => {
                let o: Vec<f32> = v.iter().map(|&x| x as f32).collect();
                self.espacio.a_rgb(&o).unwrap_or([1.0; 3])
            }
        }
    }

    /// La tabla de `t` (de t0 a t1) a color, para los axiales, radiales y las mallas con función.
    fn tabla(&self) -> &[[u8; 3]] {
        self.tabla.get_or_init(|| {
            let (t0, t1) = (self.dominio[0], self.dominio[1]);
            (0..PASOS)
                .map(|i| {
                    let t = t0 + (t1 - t0) * i as f64 / (PASOS - 1) as f64;
                    let c = self.color(&[t]);
                    [a8(c[0]), a8(c[1]), a8(c[2])]
                })
                .collect()
        })
    }

    fn leer_malla(&mut self, doc: &Documento, d: &Dicc, datos: &[u8]) -> Option<()> {
        let bpcoord = doc.get(d, b"BitsPerCoordinate").and_then(|o| o.como_entero()).unwrap_or(16).clamp(1, 32) as u32;
        let bpcomp = doc.get(d, b"BitsPerComponent").and_then(|o| o.como_entero()).unwrap_or(8).clamp(1, 16) as u32;
        let bpf = doc.get(d, b"BitsPerFlag").and_then(|o| o.como_entero()).unwrap_or(8).clamp(0, 8) as u32;
        let dec = nums(doc, d, b"Decode")?;
        let nc = if self.funcion.is_some() { 1 } else { self.espacio.componentes() };
        if dec.len() < 4 + 2 * nc {
            return None;
        }
        let mc = ((1u64 << bpcoord) - 1) as f64;
        let mk = ((1u64 << bpcomp) - 1) as f64;
        let mut b = Bits { d: datos, pos: 0 };
        let con_funcion = self.funcion.is_some();
        // Lee un punto y (si hace falta) un color.
        let punto = |b: &mut Bits| -> Option<(f64, f64)> {
            let x = b.leer(bpcoord)? as f64;
            let y = b.leer(bpcoord)? as f64;
            Some((dec[0] + x * (dec[1] - dec[0]) / mc, dec[2] + y * (dec[3] - dec[2]) / mc))
        };
        let colorv = |b: &mut Bits, s: &Sombreado| -> Option<[f32; 3]> {
            let mut v = [0f64; 8];
            for k in 0..nc.min(8) {
                let r = b.leer(bpcomp)? as f64;
                v[k] = dec[4 + 2 * k] + r * (dec[5 + 2 * k] - dec[4 + 2 * k]) / mk;
            }
            if con_funcion {
                Some([v[0] as f32, 0.0, 0.0])
            } else {
                Some(s.color(&v[..nc.min(8)]))
            }
        };
        match self.tipo {
            4 => {
                let mut previos: Vec<Vertice> = Vec::new();
                while self.triangulos.len() < MAX_TRIANGULOS {
                    let Some(f) = b.leer(bpf) else { break };
                    let Some((x, y)) = punto(&mut b) else { break };
                    let Some(c) = colorv(&mut b, self) else { break };
                    b.alinear();
                    let v = Vertice { x, y, c };
                    match f {
                        0 => {
                            previos.push(v);
                            if previos.len() >= 3 && previos.len() % 3 == 0 {
                                let n = previos.len();
                                self.triangulos.push([previos[n - 3], previos[n - 2], previos[n - 1]]);
                                let t = self.triangulos.last().copied().unwrap();
                                previos = t.to_vec();
                            }
                        }
                        1 | 2 if previos.len() >= 3 => {
                            let n = previos.len();
                            let (a, bb, cc) = (previos[n - 3], previos[n - 2], previos[n - 1]);
                            let t = if f == 1 { [bb, cc, v] } else { [a, cc, v] };
                            self.triangulos.push(t);
                            previos = t.to_vec();
                        }
                        _ => {}
                    }
                }
            }
            5 => {
                let por_fila = doc.get(d, b"VerticesPerRow").and_then(|o| o.como_entero()).unwrap_or(2).max(2) as usize;
                let mut todos: Vec<Vertice> = Vec::new();
                while todos.len() < MAX_TRIANGULOS * 2 {
                    let Some((x, y)) = punto(&mut b) else { break };
                    let Some(c) = colorv(&mut b, self) else { break };
                    b.alinear();
                    todos.push(Vertice { x, y, c });
                }
                let filas = todos.len() / por_fila;
                for r in 0..filas.saturating_sub(1) {
                    for k in 0..por_fila - 1 {
                        let a = todos[r * por_fila + k];
                        let bb = todos[r * por_fila + k + 1];
                        let c = todos[(r + 1) * por_fila + k];
                        let dd = todos[(r + 1) * por_fila + k + 1];
                        self.triangulos.push([a, bb, c]);
                        self.triangulos.push([bb, dd, c]);
                    }
                }
            }
            6 | 7 => {
                let tensor = self.tipo == 7;
                let mut prev: Option<([[(f64, f64); 4]; 4], [[f32; 3]; 4])> = None;
                while self.parches.len() < MAX_TRIANGULOS / 32 {
                    let Some(f) = b.leer(bpf) else { break };
                    let mut p = [[(0.0, 0.0); 4]; 4];
                    let mut c = [[0f32; 3]; 4];
                    // El orden de los puntos (8.7.4.5.7): el borde u=0, el de v=1, el de u=1, el de v=0 y el interior.
                    const BORDE: [(usize, usize); 12] = [(0, 0), (0, 1), (0, 2), (0, 3), (1, 3), (2, 3), (3, 3), (3, 2), (3, 1), (3, 0), (2, 0), (1, 0)];
                    const DENTRO: [(usize, usize); 4] = [(1, 1), (1, 2), (2, 2), (2, 1)];
                    let desde;
                    if f == 0 {
                        desde = 0;
                    } else {
                        let Some((pp, pc)) = prev else { break };
                        let (e, ce): ([(usize, usize); 4], [usize; 2]) = match f {
                            1 => ([(0, 3), (1, 3), (2, 3), (3, 3)], [1, 2]),
                            2 => ([(3, 3), (3, 2), (3, 1), (3, 0)], [2, 3]),
                            _ => ([(3, 0), (2, 0), (1, 0), (0, 0)], [3, 0]),
                        };
                        for k in 0..4 {
                            let (i, j) = BORDE[k];
                            p[i][j] = pp[e[k].0][e[k].1];
                        }
                        c[0] = pc[ce[0]];
                        c[1] = pc[ce[1]];
                        desde = 4;
                    }
                    let mut ok = true;
                    for &(i, j) in &BORDE[desde..] {
                        match punto(&mut b) {
                            Some(q) => p[i][j] = q,
                            None => ok = false,
                        }
                    }
                    if tensor {
                        for &(i, j) in &DENTRO {
                            match punto(&mut b) {
                                Some(q) => p[i][j] = q,
                                None => ok = false,
                            }
                        }
                    }
                    for k in (if f == 0 { 0 } else { 2 })..4 {
                        match colorv(&mut b, self) {
                            Some(x) => c[k] = x,
                            None => ok = false,
                        }
                    }
                    b.alinear();
                    if !ok {
                        break;
                    }
                    if !tensor {
                        interiores_de_coons(&mut p);
                    }
                    prev = Some((p, c));
                    self.parches.push(Parche { p, c });
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Pinta el sombreado en `destino` (de `ancho`×`alto`, premultiplicado, sin componer: luego se compone con la
    /// máscara), solo dentro de `region` (píxeles). `a_disp`: del espacio del sombreado a los píxeles.
    pub fn pintar(&self, a_disp: &M, region: [i32; 4], fondo: bool) -> Option<(Pixmap, i32, i32)> {
        let [x0, y0, x1, y1] = region;
        let (w, h) = ((x1 - x0).max(0) as u32, (y1 - y0).max(0) as u32);
        if w == 0 || h == 0 {
            return None;
        }
        let mut p = Pixmap::new(w, h)?;
        let datos = p.data_mut();
        let inv = inversa(a_disp)?;
        let caja = self.caja;
        let poner = |datos: &mut [u8], x: usize, y: usize, c: [u8; 3]| {
            let o = (y * w as usize + x) * 4;
            datos[o] = c[0];
            datos[o + 1] = c[1];
            datos[o + 2] = c[2];
            datos[o + 3] = 255;
        };
        let fondo_c = if fondo { self.fondo.map(|f| [a8(f[0]), a8(f[1]), a8(f[2])]) } else { None };
        match self.tipo {
            1 | 2 | 3 => {
                let tabla = if self.tipo != 1 { Some(self.tabla()) } else { None };
                let (t0, t1) = (self.dominio[0], self.dominio[1]);
                let inv1 = if self.tipo == 1 { inversa(&self.matriz) } else { None };
                let [ax, ay, bx, by, r0x, r1x] = self.coords;
                for yy in 0..h as usize {
                    for xx in 0..w as usize {
                        let (sx, sy) = aplicar(&inv, x0 as f64 + xx as f64 + 0.5, y0 as f64 + yy as f64 + 0.5);
                        if let Some(c) = caja {
                            if sx < c[0] || sx > c[2] || sy < c[1] || sy > c[3] {
                                continue;
                            }
                        }
                        let s = match self.tipo {
                            2 => {
                                let (dx, dy) = (bx - ax, by - ay);
                                let den = dx * dx + dy * dy;
                                if den <= 0.0 {
                                    None
                                } else {
                                    let s = ((sx - ax) * dx + (sy - ay) * dy) / den;
                                    recortar(s, self.extender)
                                }
                            }
                            3 => radial(sx, sy, [ax, ay, bx], [by, r0x, r1x], self.extender),
                            _ => {
                                let Some(i1) = &inv1 else { continue };
                                let (u, v) = aplicar(i1, sx, sy);
                                let d = self.dominio;
                                if u < d[0] || u > d[1] || v < d[2] || v > d[3] {
                                    None
                                } else {
                                    let c = self.color(&[u, v]);
                                    poner(datos, xx, yy, [a8(c[0]), a8(c[1]), a8(c[2])]);
                                    continue;
                                }
                            }
                        };
                        match s {
                            Some(s) => {
                                let t = s.clamp(0.0, 1.0);
                                let _ = (t0, t1);
                                let k = (t * (PASOS - 1) as f64 + 0.5) as usize;
                                poner(datos, xx, yy, tabla.unwrap()[k.min(PASOS - 1)]);
                            }
                            None => {
                                if let Some(f) = fondo_c {
                                    poner(datos, xx, yy, f);
                                }
                            }
                        }
                    }
                }
            }
            _ => {
                let tabla = if self.funcion.is_some() { Some(self.tabla()) } else { None };
                let tt = |c: [f32; 3]| -> [f32; 3] { c };
                let _ = tt;
                let tri = |v: [Vertice; 3], datos: &mut [u8]| {
                    let q: Vec<(f64, f64)> = v.iter().map(|p| aplicar(a_disp, p.x, p.y)).collect();
                    rasterizar(&q, &[v[0].c, v[1].c, v[2].c], x0, y0, w, h, datos, tabla, self.dominio);
                };
                for t in &self.triangulos {
                    tri(*t, datos);
                }
                for pa in &self.parches {
                    // Cuántas divisiones: según lo que mide el parche en pantalla.
                    let mut xmin = f64::MAX;
                    let mut xmax = f64::MIN;
                    let mut ymin = f64::MAX;
                    let mut ymax = f64::MIN;
                    for fila in &pa.p {
                        for &(x, y) in fila {
                            let (a, b) = aplicar(a_disp, x, y);
                            xmin = xmin.min(a);
                            xmax = xmax.max(a);
                            ymin = ymin.min(b);
                            ymax = ymax.max(b);
                        }
                    }
                    if xmax < x0 as f64 || ymax < y0 as f64 || xmin > x1 as f64 || ymin > y1 as f64 {
                        continue;
                    }
                    let lado = (xmax - xmin).max(ymax - ymin);
                    let n = ((lado / 6.0).ceil() as usize).clamp(2, 48);
                    let mut rej = vec![(0.0, 0.0, [0f32; 3]); (n + 1) * (n + 1)];
                    for i in 0..=n {
                        for j in 0..=n {
                            let (u, vv) = (i as f64 / n as f64, j as f64 / n as f64);
                            let (x, y) = tensor(&pa.p, u, vv);
                            let mut c = [0f32; 3];
                            for k in 0..3 {
                                c[k] = ((1.0 - u) * (1.0 - vv) * pa.c[0][k] as f64 + (1.0 - u) * vv * pa.c[1][k] as f64 + u * vv * pa.c[2][k] as f64 + u * (1.0 - vv) * pa.c[3][k] as f64) as f32;
                            }
                            rej[i * (n + 1) + j] = (x, y, c);
                        }
                    }
                    for i in 0..n {
                        for j in 0..n {
                            let a = rej[i * (n + 1) + j];
                            let b2 = rej[(i + 1) * (n + 1) + j];
                            let c = rej[i * (n + 1) + j + 1];
                            let d = rej[(i + 1) * (n + 1) + j + 1];
                            let mk = |p: (f64, f64, [f32; 3])| Vertice { x: p.0, y: p.1, c: p.2 };
                            tri([mk(a), mk(b2), mk(c)], datos);
                            tri([mk(b2), mk(d), mk(c)], datos);
                        }
                    }
                }
            }
        }
        Some((p, x0, y0))
    }
}

fn recortar(s: f64, ext: [bool; 2]) -> Option<f64> {
    if s < 0.0 {
        ext[0].then_some(0.0)
    } else if s > 1.0 {
        ext[1].then_some(1.0)
    } else {
        Some(s)
    }
}

/// El parámetro de un punto en un sombreado radial: el mayor `s` cuyo círculo pasa por el punto (8.7.4.5.4).
fn radial(px: f64, py: f64, c0r: [f64; 3], c1r: [f64; 3], ext: [bool; 2]) -> Option<f64> {
    let (x0, y0, r0) = (c0r[0], c0r[1], c0r[2]);
    let (x1, y1, r1) = (c1r[0], c1r[1], c1r[2]);
    let (cdx, cdy, dr) = (x1 - x0, y1 - y0, r1 - r0);
    let (pdx, pdy) = (px - x0, py - y0);
    let a = cdx * cdx + cdy * cdy - dr * dr;
    let b = pdx * cdx + pdy * cdy + r0 * dr;
    let c = pdx * pdx + pdy * pdy - r0 * r0;
    let valido = |s: f64| -> Option<f64> {
        if r0 + s * dr < 0.0 {
            return None;
        }
        recortar(s, ext)
    };
    if a.abs() < 1e-9 {
        if b.abs() < 1e-12 {
            return None;
        }
        return valido(c / (2.0 * b));
    }
    let disc = b * b - a * c;
    if disc < 0.0 {
        return None;
    }
    let raiz = disc.sqrt();
    let (s1, s2) = ((b + raiz) / a, (b - raiz) / a);
    let (mayor, menor) = if s1 > s2 { (s1, s2) } else { (s2, s1) };
    valido(mayor).or_else(|| valido(menor))
}

/// Los cuatro puntos interiores de un parche de Coons como tensor (8.7.4.5.8).
fn interiores_de_coons(p: &mut [[(f64, f64); 4]; 4]) {
    let f = |a: &[(f64, f64)], k: &[f64]| -> (f64, f64) {
        let mut x = 0.0;
        let mut y = 0.0;
        for (q, w) in a.iter().zip(k) {
            x += q.0 * w;
            y += q.1 * w;
        }
        (x / 9.0, y / 9.0)
    };
    let k = [-4.0, 6.0, 6.0, -2.0, -2.0, 3.0, 3.0, -1.0];
    p[1][1] = f(&[p[0][0], p[0][1], p[1][0], p[0][3], p[3][0], p[3][1], p[1][3], p[3][3]], &k);
    p[1][2] = f(&[p[0][3], p[0][2], p[1][3], p[0][0], p[3][3], p[3][2], p[1][0], p[3][0]], &k);
    p[2][1] = f(&[p[3][0], p[3][1], p[2][0], p[3][3], p[0][0], p[0][1], p[2][3], p[0][3]], &k);
    p[2][2] = f(&[p[3][3], p[3][2], p[2][3], p[3][0], p[0][3], p[0][2], p[2][0], p[0][0]], &k);
}

fn bern(t: f64) -> [f64; 4] {
    let s = 1.0 - t;
    [s * s * s, 3.0 * t * s * s, 3.0 * t * t * s, t * t * t]
}

fn tensor(p: &[[(f64, f64); 4]; 4], u: f64, v: f64) -> (f64, f64) {
    let bu = bern(u);
    let bv = bern(v);
    let mut x = 0.0;
    let mut y = 0.0;
    for i in 0..4 {
        for j in 0..4 {
            let w = bu[i] * bv[j];
            x += p[i][j].0 * w;
            y += p[i][j].1 * w;
        }
    }
    (x, y)
}

/// Rasteriza un triángulo con el color interpolado (o `t` y la tabla).
#[allow(clippy::too_many_arguments)]
fn rasterizar(q: &[(f64, f64)], c: &[[f32; 3]; 3], x0: i32, y0: i32, w: u32, h: u32, datos: &mut [u8], tabla: Option<&[[u8; 3]]>, dominio: [f64; 4]) {
    let (ax, ay) = q[0];
    let (bx, by) = q[1];
    let (cx, cy) = q[2];
    let area = (bx - ax) * (cy - ay) - (by - ay) * (cx - ax);
    if area.abs() < 1e-12 || !area.is_finite() {
        return;
    }
    let minx = (ax.min(bx).min(cx).floor() as i64 - x0 as i64).max(0);
    let maxx = (ax.max(bx).max(cx).ceil() as i64 - x0 as i64).min(w as i64 - 1);
    let miny = (ay.min(by).min(cy).floor() as i64 - y0 as i64).max(0);
    let maxy = (ay.max(by).max(cy).ceil() as i64 - y0 as i64).min(h as i64 - 1);
    if minx > maxx || miny > maxy {
        return;
    }
    let (t0, t1) = (dominio[0], dominio[1]);
    for yy in miny..=maxy {
        let py = y0 as f64 + yy as f64 + 0.5;
        for xx in minx..=maxx {
            let px = x0 as f64 + xx as f64 + 0.5;
            let w0 = ((bx - px) * (cy - py) - (by - py) * (cx - px)) / area;
            let w1 = ((cx - px) * (ay - py) - (cy - py) * (ax - px)) / area;
            let w2 = 1.0 - w0 - w1;
            // Un poco de margen para que no queden rendijas entre triángulos vecinos.
            if w0 < -1e-3 || w1 < -1e-3 || w2 < -1e-3 {
                continue;
            }
            let o = (yy as usize * w as usize + xx as usize) * 4;
            let col = match tabla {
                Some(t) => {
                    let tv = w0 * c[0][0] as f64 + w1 * c[1][0] as f64 + w2 * c[2][0] as f64;
                    let s = if (t1 - t0).abs() < 1e-12 { 0.0 } else { ((tv - t0) / (t1 - t0)).clamp(0.0, 1.0) };
                    t[((s * (PASOS - 1) as f64) + 0.5) as usize % PASOS]
                }
                None => {
                    let mut r = [0u8; 3];
                    for k in 0..3 {
                        r[k] = a8((w0 * c[0][k] as f64 + w1 * c[1][k] as f64 + w2 * c[2][k] as f64) as f32);
                    }
                    r
                }
            };
            datos[o] = col[0];
            datos[o + 1] = col[1];
            datos[o + 2] = col[2];
            datos[o + 3] = 255;
        }
    }
}

/// Un píxel suelto, para la prueba.
#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn radial_basico() {
        // Dos círculos concéntricos, de radio 0 a 10: un punto a 5 está en s = 0,5.
        let s = radial(5.0, 0.0, [0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [false, false]).unwrap();
        assert!((s - 0.5).abs() < 1e-9);
        assert!(radial(15.0, 0.0, [0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [false, false]).is_none());
        assert_eq!(radial(15.0, 0.0, [0.0, 0.0, 0.0], [0.0, 0.0, 10.0], [false, true]), Some(1.0));
    }

    #[test]
    fn tensor_esquinas() {
        let mut p = [[(0.0, 0.0); 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                p[i][j] = (i as f64, j as f64);
            }
        }
        assert_eq!(tensor(&p, 0.0, 0.0), (0.0, 0.0));
        let (x, y) = tensor(&p, 1.0, 1.0);
        assert!((x - 3.0).abs() < 1e-9 && (y - 3.0).abs() < 1e-9);

    }
}
