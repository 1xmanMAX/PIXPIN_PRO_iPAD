//! **Las fuentes Type 1** (`/FontFile`), escrito desde la especificación de Adobe («Adobe Type 1 Font Format»):
//! la parte en claro (`/FontMatrix`, `/Encoding`), el descifrado `eexec` (r = 55665) de la parte privada, las
//! `/Subrs` y las `/CharStrings` (cada una descifrada con r = 4330 y `lenIV` bytes de relleno) y el intérprete de
//! los charstrings: `hsbw`/`sbw`, líneas y curvas relativas, `closepath`, subrutinas, `seac` (acentos compuestos),
//! `div`, `callothersubr`/`pop` (con el *flex* de las otherSubrs 0, 1 y 2 y el cambio de pistas de la 3) y
//! `setcurrentpoint`. Las pistas (`hstem`, `vstem`...) se ignoran: el antialias no las necesita.

use std::collections::HashMap;
use tiny_skia::{Path, PathBuilder};

pub struct Type1 {
    pub matriz: [f64; 6],
    /// La codificación propia de la fuente (nombre de glifo por código); `None` si es StandardEncoding.
    pub codificacion: Option<Vec<Option<String>>>,
    glifos: HashMap<String, Vec<u8>>,
    subrs: Vec<Vec<u8>>,
}

fn descifrar(datos: &[u8], mut r: u16, saltar: usize) -> Vec<u8> {
    const C1: u16 = 52845;
    const C2: u16 = 22719;
    let mut out = Vec::with_capacity(datos.len());
    for &c in datos {
        let p = c ^ (r >> 8) as u8;
        r = (c as u16).wrapping_add(r).wrapping_mul(C1).wrapping_add(C2);
        out.push(p);
    }
    if out.len() >= saltar {
        out.drain(..saltar);
    } else {
        out.clear();
    }
    out
}

fn es_blanco(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | b'\n' | b'\x0c' | 0)
}

fn es_hex(c: u8) -> bool {
    c.is_ascii_hexdigit()
}

/// Quita los segmentos PFB (0x80 0x01/0x02) si los hay.
fn sin_pfb(d: &[u8]) -> Vec<u8> {
    if d.first() != Some(&0x80) {
        return d.to_vec();
    }
    let mut out = Vec::with_capacity(d.len());
    let mut i = 0;
    while i + 6 <= d.len() && d[i] == 0x80 {
        let t = d[i + 1];
        if t == 3 {
            break;
        }
        let n = u32::from_le_bytes([d[i + 2], d[i + 3], d[i + 4], d[i + 5]]) as usize;
        let ini = i + 6;
        let fin = ini.saturating_add(n).min(d.len());
        out.extend_from_slice(&d[ini..fin]);
        i = fin;
    }
    out
}

fn buscar(p: &[u8], a: &[u8], desde: usize) -> Option<usize> {
    if desde >= p.len() {
        return None;
    }
    memchr::memmem::find(&p[desde..], a).map(|k| k + desde)
}

/// Lee el número que hay en `p[i..]` (saltando blancos) y dónde acaba.
fn numero(p: &[u8], mut i: usize) -> Option<(f64, usize)> {
    while i < p.len() && es_blanco(p[i]) {
        i += 1;
    }
    let ini = i;
    while i < p.len() && (p[i].is_ascii_digit() || matches!(p[i], b'-' | b'+' | b'.' | b'e' | b'E')) {
        i += 1;
    }
    let s = std::str::from_utf8(&p[ini..i]).ok()?;
    Some((s.parse().ok()?, i))
}

fn palabra(p: &[u8], mut i: usize) -> Option<(&[u8], usize)> {
    while i < p.len() && es_blanco(p[i]) {
        i += 1;
    }
    let ini = i;
    while i < p.len() && !es_blanco(p[i]) && !matches!(p[i], b'/' | b'[' | b']' | b'{' | b'}' | b'(' | b')') {
        i += 1;
    }
    if i == ini {
        return None;
    }
    Some((&p[ini..i], i))
}

impl Type1 {
    pub fn leer(datos: &[u8]) -> Option<Type1> {
        let d = sin_pfb(datos);
        let e = buscar(&d, b"eexec", 0)?;
        let claro = &d[..e];
        let mut ini = e + 5;
        while ini < d.len() && es_blanco(d[ini]) {
            ini += 1;
        }
        let resto = &d[ini..];
        // La parte cifrada puede ir en hexadecimal (PFA).
        let binario: Vec<u8> = if resto.len() >= 4 && resto[..4].iter().all(|&c| es_hex(c)) {
            let mut v = Vec::with_capacity(resto.len() / 2);
            let mut alto: Option<u8> = None;
            for &c in resto {
                let x = match c {
                    b'0'..=b'9' => c - b'0',
                    b'a'..=b'f' => c - b'a' + 10,
                    b'A'..=b'F' => c - b'A' + 10,
                    _ if es_blanco(c) => continue,
                    _ => break,
                };
                match alto.take() {
                    Some(a) => v.push(a << 4 | x),
                    None => alto = Some(x),
                }
            }
            v
        } else {
            resto.to_vec()
        };
        let privado = descifrar(&binario, 55665, 4);

        let mut matriz = [0.001, 0.0, 0.0, 0.001, 0.0, 0.0];
        if let Some(p) = buscar(claro, b"/FontMatrix", 0) {
            if let Some(a) = buscar(claro, b"[", p) {
                let mut i = a + 1;
                let mut v = Vec::new();
                while v.len() < 6 {
                    match numero(claro, i) {
                        Some((x, j)) => {
                            v.push(x);
                            i = j;
                        }
                        None => break,
                    }
                }
                if v.len() == 6 && v.iter().all(|x| x.is_finite()) && (v[0] * v[3] - v[1] * v[2]).abs() > 1e-12 {
                    matriz = [v[0], v[1], v[2], v[3], v[4], v[5]];
                }
            }
        }
        let codificacion = leer_codificacion(claro);

        // lenIV: los bytes de relleno de cada charstring; -1 quiere decir que no van cifrados.
        let mut len_iv: Option<usize> = Some(4);
        if let Some(p) = buscar(&privado, b"/lenIV", 0) {
            if let Some((x, _)) = numero(&privado, p + 6) {
                if x < 0.0 {
                    len_iv = None;
                } else if x <= 16.0 {
                    len_iv = Some(x as usize);
                }
            }
        }
        let descifrar_cs = |b: &[u8]| match len_iv {
            Some(n) => descifrar(b, 4330, n),
            None => b.to_vec(),
        };

        // /Subrs n array  dup i len RD <bin> NP ...
        let mut subrs: Vec<Vec<u8>> = Vec::new();
        let fin_subrs = buscar(&privado, b"/CharStrings", 0).unwrap_or(privado.len());
        if let Some(p) = buscar(&privado, b"/Subrs", 0).filter(|&p| p < fin_subrs) {
            if let Some((n, mut i)) = numero(&privado, p + 6) {
                let n = (n.max(0.0) as usize).min(65_536);
                subrs = vec![Vec::new(); n];
                while let Some(k) = buscar(&privado, b"dup", i).filter(|&k| k < fin_subrs) {
                    let Some((idx, j)) = numero(&privado, k + 3) else { break };
                    let Some((largo, j)) = numero(&privado, j) else { break };
                    let Some((_rd, j)) = palabra(&privado, j) else { break };
                    let a = j + 1;
                    let largo = largo.max(0.0) as usize;
                    let b = a.saturating_add(largo);
                    if b > privado.len() {
                        break;
                    }
                    if (idx as usize) < subrs.len() {
                        subrs[idx as usize] = descifrar_cs(&privado[a..b]);
                    }
                    i = b;
                }
            }
        }
        // /CharStrings n dict dup begin  /name len RD <bin> ND ...
        let mut glifos = HashMap::new();
        if let Some(p) = buscar(&privado, b"/CharStrings", 0) {
            let mut i = p + 12;
            // Hasta «begin».
            if let Some(b) = buscar(&privado, b"begin", i) {
                i = b + 5;
            }
            loop {
                while i < privado.len() && es_blanco(privado[i]) {
                    i += 1;
                }
                if i >= privado.len() || privado[i] != b'/' {
                    // «end» o basura: se acaba.
                    break;
                }
                let Some((nombre, j)) = palabra(&privado, i + 1) else { break };
                let nombre = String::from_utf8_lossy(nombre).into_owned();
                let Some((largo, j)) = numero(&privado, j) else { break };
                let Some((_rd, j)) = palabra(&privado, j) else { break };
                let a = j + 1;
                let b = a.saturating_add(largo.max(0.0) as usize);
                if b > privado.len() {
                    break;
                }
                glifos.insert(nombre, descifrar_cs(&privado[a..b]));
                // Tras los datos: «ND» o «|-» (y quizá «noaccess def»).
                i = b;
                if let Some((_, j)) = palabra(&privado, i) {
                    i = j;
                }
                if glifos.len() > 65_536 {
                    break;
                }
            }
        }
        if glifos.is_empty() {
            return None;
        }
        Some(Type1 { matriz, codificacion, glifos, subrs })
    }

    pub fn tiene(&self, nombre: &str) -> bool {
        self.glifos.contains_key(nombre)
    }

    /// El avance de un glifo (el `wx` de su `hsbw`/`sbw`), en unidades del glifo.
    pub fn avance(&self, nombre: &str) -> Option<f64> {
        let cs = self.glifos.get(nombre)?;
        let mut m = Maquina::nueva(self);
        m.solo_avance = true;
        m.ejecutar(cs, 0);
        m.avance
    }

    /// El contorno de un glifo (en unidades del glifo).
    pub fn forma(&self, nombre: &str) -> Option<Path> {
        let cs = self.glifos.get(nombre).or_else(|| self.glifos.get(".notdef"))?;
        let mut m = Maquina::nueva(self);
        m.ejecutar(cs, 0);
        m.pb.finish()
    }
}

fn leer_codificacion(claro: &[u8]) -> Option<Vec<Option<String>>> {
    let p = buscar(claro, b"/Encoding", 0)?;
    let (w, _) = palabra(claro, p + 9)?;
    if w == b"StandardEncoding" {
        return None;
    }
    let mut v: Vec<Option<String>> = vec![None; 256];
    let mut i = p + 9;
    let fin = buscar(claro, b"readonly def", i).or_else(|| buscar(claro, b"def", i)).unwrap_or(claro.len());
    while let Some(k) = buscar(claro, b"dup", i).filter(|&k| k < fin) {
        let Some((c, j)) = numero(claro, k + 3) else {
            i = k + 3;
            continue;
        };
        let mut j = j;
        while j < claro.len() && es_blanco(claro[j]) {
            j += 1;
        }
        if claro.get(j) == Some(&b'/') {
            if let Some((n, j2)) = palabra(claro, j + 1) {
                if (0.0..256.0).contains(&c) {
                    v[c as usize] = Some(String::from_utf8_lossy(n).into_owned());
                }
                j = j2;
            }
        }
        i = j.max(k + 3);
    }
    Some(v)
}

/// El nombre de glifo de StandardEncoding para un código (lo pide `seac`).
pub fn nombre_estandar(c: u8) -> Option<&'static str> {
    let u = crate::texto::tablas::STANDARD[c as usize] as u32;
    if u == 0 {
        return None;
    }
    super::fuentes::nombres_de(u).first().copied()
}

struct Maquina<'a> {
    f: &'a Type1,
    pb: PathBuilder,
    pila: Vec<f64>,
    ps: Vec<f64>,
    x: f64,
    y: f64,
    sbx: f64,
    abierto: bool,
    flex: Option<Vec<(f64, f64)>>,
    ops: usize,
    /// Desplazamiento (para el acento de `seac`).
    dx: f64,
    dy: f64,
    hecho: bool,
    avance: Option<f64>,
    solo_avance: bool,
}

impl<'a> Maquina<'a> {
    fn nueva(f: &'a Type1) -> Self {
        Maquina { f, pb: PathBuilder::new(), pila: Vec::with_capacity(24), ps: Vec::new(), x: 0.0, y: 0.0, sbx: 0.0, abierto: false, flex: None, ops: 0, dx: 0.0, dy: 0.0, hecho: false, avance: None, solo_avance: false }
    }

    fn mover(&mut self) {
        if let Some(f) = &mut self.flex {
            f.push((self.x, self.y));
            return;
        }
        if self.abierto {
            self.pb.close();
        }
        self.pb.move_to((self.x + self.dx) as f32, (self.y + self.dy) as f32);
        self.abierto = true;
    }

    fn linea(&mut self) {
        if !self.abierto {
            self.pb.move_to((self.x + self.dx) as f32, (self.y + self.dy) as f32);
            self.abierto = true;
            return;
        }
        self.pb.line_to((self.x + self.dx) as f32, (self.y + self.dy) as f32);
    }

    fn curva(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        let (x1, y1) = (self.x + a, self.y + b);
        let (x2, y2) = (x1 + c, y1 + d);
        let (x3, y3) = (x2 + e, y2 + f);
        if !self.abierto {
            self.pb.move_to((self.x + self.dx) as f32, (self.y + self.dy) as f32);
            self.abierto = true;
        }
        let (dx, dy) = (self.dx, self.dy);
        self.pb.cubic_to((x1 + dx) as f32, (y1 + dy) as f32, (x2 + dx) as f32, (y2 + dy) as f32, (x3 + dx) as f32, (y3 + dy) as f32);
        self.x = x3;
        self.y = y3;
    }

    fn ejecutar(&mut self, cs: &[u8], prof: usize) {
        if prof > 10 {
            return;
        }
        let mut i = 0;
        while i < cs.len() && !self.hecho {
            self.ops += 1;
            if self.ops > 100_000 || self.pila.len() > 64 {
                self.hecho = true;
                return;
            }
            let v = cs[i];
            i += 1;
            if v >= 32 {
                let n = match v {
                    32..=246 => v as f64 - 139.0,
                    247..=250 => {
                        let w = *cs.get(i).unwrap_or(&0) as f64;
                        i += 1;
                        (v as f64 - 247.0) * 256.0 + w + 108.0
                    }
                    251..=254 => {
                        let w = *cs.get(i).unwrap_or(&0) as f64;
                        i += 1;
                        -(v as f64 - 251.0) * 256.0 - w - 108.0
                    }
                    _ => {
                        let b = cs.get(i..i + 4).unwrap_or(&[0, 0, 0, 0]);
                        i += 4;
                        i32::from_be_bytes([b[0], b[1], b[2], b[3]]) as f64
                    }
                };
                self.pila.push(n);
                continue;
            }
            let p = std::mem::take(&mut self.pila);
            let a = |k: usize| p.get(k).copied().unwrap_or(0.0);
            match v {
                13 => {
                    // hsbw: sbx wx
                    self.sbx = a(0);
                    self.x = a(0);
                    self.y = 0.0;
                    self.avance = Some(a(1));
                    if self.solo_avance {
                        self.hecho = true;
                        return;
                    }
                }
                21 => {
                    self.x += a(0);
                    self.y += a(1);
                    self.mover();
                }
                22 => {
                    self.x += a(0);
                    self.mover();
                }
                4 => {
                    self.y += a(0);
                    self.mover();
                }
                5 => {
                    self.x += a(0);
                    self.y += a(1);
                    self.linea();
                }
                6 => {
                    self.x += a(0);
                    self.linea();
                }
                7 => {
                    self.y += a(0);
                    self.linea();
                }
                8 => self.curva(a(0), a(1), a(2), a(3), a(4), a(5)),
                30 => self.curva(0.0, a(0), a(1), a(2), a(3), 0.0),
                31 => self.curva(a(0), 0.0, a(1), a(2), 0.0, a(3)),
                9 => {
                    if self.abierto {
                        self.pb.close();
                        self.abierto = false;
                    }
                }
                10 => {
                    // callsubr: los argumentos de la subrutina se quedan en la pila.
                    let mut q = p.clone();
                    let n = q.pop().unwrap_or(-1.0);
                    self.pila = q;
                    if n >= 0.0 {
                        if let Some(s) = self.f.subrs.get(n as usize) {
                            let s = s.clone();
                            self.ejecutar(&s, prof + 1);
                        }
                    }
                    continue;
                }
                11 => {
                    self.pila = p;
                    return;
                }
                14 => {
                    if self.abierto {
                        self.pb.close();
                        self.abierto = false;
                    }
                    self.hecho = true;
                    return;
                }
                1 | 3 => {}
                12 => {
                    let e = *cs.get(i).unwrap_or(&0);
                    i += 1;
                    match e {
                        7 => {
                            // sbw: sbx sby wx wy
                            self.sbx = a(0);
                            self.x = a(0);
                            self.y = a(1);
                            self.avance = Some(a(2));
                            if self.solo_avance {
                                self.hecho = true;
                                return;
                            }
                        }
                        6 => {
                            // seac: asb adx ady bchar achar
                            let (asb, adx, ady) = (a(0), a(1), a(2));
                            let (b, ac) = (a(3) as i64, a(4) as i64);
                            if let (Some(nb), Some(na)) = (nombre_estandar(b.clamp(0, 255) as u8), nombre_estandar(ac.clamp(0, 255) as u8)) {
                                if let Some(base) = self.f.glifos.get(nb) {
                                    let mut m = Maquina::nueva(self.f);
                                    m.ejecutar(base, prof + 1);
                                    if let Some(acc) = self.f.glifos.get(na) {
                                        let mut m2 = Maquina::nueva(self.f);
                                        m2.pb = std::mem::take(&mut m.pb);
                                        m2.dx = adx - asb;
                                        m2.dy = ady;
                                        m2.ejecutar(acc, prof + 1);
                                        m.pb = std::mem::take(&mut m2.pb);
                                    }
                                    self.pb = std::mem::take(&mut m.pb);
                                }
                            }
                            self.hecho = true;
                            return;
                        }
                        12 => {
                            // div
                            let mut q = p.clone();
                            let d = q.pop().unwrap_or(1.0);
                            let n = q.pop().unwrap_or(0.0);
                            q.push(if d == 0.0 { 0.0 } else { n / d });
                            self.pila = q;
                            continue;
                        }
                        16 => {
                            // callothersubr: args... n othersubr#
                            let mut q = p.clone();
                            let num = q.pop().unwrap_or(-1.0) as i64;
                            let n = (q.pop().unwrap_or(0.0).max(0.0) as usize).min(q.len());
                            let args: Vec<f64> = q.split_off(q.len() - n);
                            self.pila = q;
                            match num {
                                1 => {
                                    // Empieza el flex: los rmoveto que vienen son sus puntos.
                                    self.flex = Some(Vec::new());
                                    self.ps.clear();
                                }
                                2 => {}
                                0 => {
                                    // Acaba: el primero es el de referencia; con los otros seis, dos curvas.
                                    if let Some(pts) = self.flex.take() {
                                        if pts.len() >= 7 {
                                            let q = &pts[1..7];
                                            if !self.abierto {
                                                self.pb.move_to((pts[0].0 + self.dx) as f32, (pts[0].1 + self.dy) as f32);
                                                self.abierto = true;
                                            }
                                            let (dx, dy) = (self.dx, self.dy);
                                            for c in q.chunks(3) {
                                                self.pb.cubic_to((c[0].0 + dx) as f32, (c[0].1 + dy) as f32, (c[1].0 + dx) as f32, (c[1].1 + dy) as f32, (c[2].0 + dx) as f32, (c[2].1 + dy) as f32);
                                            }
                                            self.x = q[5].0;
                                            self.y = q[5].1;
                                        }
                                    }
                                    // `pop pop setcurrentpoint` recoge el punto final.
                                    self.ps = vec![self.y, self.x];
                                }
                                3 => {
                                    // Cambio de pistas: devuelve la subrutina 3.
                                    self.ps = vec![3.0];
                                }
                                _ => {
                                    self.ps = args.into_iter().rev().collect();
                                }
                            }
                            continue;
                        }
                        17 => {
                            // pop: de la pila de PostScript a la de los charstrings.
                            let mut q = p.clone();
                            q.push(self.ps.pop().unwrap_or(0.0));
                            self.pila = q;
                            continue;
                        }
                        33 => {
                            self.x = a(0);
                            self.y = a(1);
                        }
                        _ => {}
                    }
                }
                _ => {}
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cifrar(d: &[u8], mut r: u16, relleno: usize) -> Vec<u8> {
        let mut entrada = vec![0u8; relleno];
        entrada.extend_from_slice(d);
        let mut out = Vec::new();
        for p in entrada {
            let c = p ^ (r >> 8) as u8;
            r = (c as u16).wrapping_add(r).wrapping_mul(52845).wrapping_add(22719);
            out.push(c);
        }
        out
    }

    fn num(v: i32, o: &mut Vec<u8>) {
        if (-107..=107).contains(&v) {
            o.push((v + 139) as u8);
        } else {
            o.push(255);
            o.extend_from_slice(&v.to_be_bytes());
        }
    }

    /// Una fuente Type 1 mínima con un cuadrado (`/square`) y una subrutina.
    pub fn fuente_de_prueba() -> Vec<u8> {
        let mut cs = Vec::new();
        num(50, &mut cs);
        num(600, &mut cs);
        cs.push(13); // hsbw
        num(0, &mut cs);
        num(0, &mut cs);
        cs.push(21); // rmoveto
        num(500, &mut cs);
        cs.push(6); // hlineto
        num(0, &mut cs);
        cs.push(10); // callsubr 0 (vlineto 500)
        num(-500, &mut cs);
        cs.push(6);
        cs.push(9);
        cs.push(14);
        let mut s0 = Vec::new();
        num(500, &mut s0);
        s0.push(7);
        s0.push(11);
        let cs_c = cifrar(&cs, 4330, 4);
        let s0_c = cifrar(&s0, 4330, 4);
        let mut privado = Vec::new();
        privado.extend_from_slice(b"dup /Private 8 dict dup begin /lenIV 4 def /Subrs 1 array\ndup 0 ");
        privado.extend_from_slice(format!("{} RD ", s0_c.len()).as_bytes());
        privado.extend_from_slice(&s0_c);
        privado.extend_from_slice(b" NP\nND\n2 index /CharStrings 2 dict dup begin\n/square ");
        privado.extend_from_slice(format!("{} RD ", cs_c.len()).as_bytes());
        privado.extend_from_slice(&cs_c);
        let nd = cifrar(&[139, 139, 13, 14], 4330, 4);
        privado.extend_from_slice(format!(" ND\n/.notdef {} RD ", nd.len()).as_bytes());
        privado.extend_from_slice(&nd);
        privado.extend_from_slice(b" ND\nend end\n");
        let mut f = b"%!PS-AdobeFont-1.0: Prueba\n/FontMatrix [0.001 0 0 0.001 0 0] readonly def\n/Encoding 256 array\n0 1 255 {1 index exch /.notdef put} for\ndup 65 /square put\nreadonly def\ncurrentfile eexec\n".to_vec();
        f.extend_from_slice(&cifrar(&privado, 55665, 4));
        f
    }

    #[test]
    fn fuente_del_sistema() {
        // Si la máquina tiene una Type 1 (p. ej. Bitstream Charter), que se lea y dé sus avances.
        let Ok(d) = std::fs::read("/usr/share/fonts/X11/Type1/c0648bt_.pfb") else { return };
        let t = Type1::leer(&d).expect("se lee");
        assert_eq!(t.avance("y"), Some(495.0));
        assert!(t.forma("Aacute").is_some());
    }

    #[test]
    fn cuadrado() {
        let t = Type1::leer(&fuente_de_prueba()).expect("se lee");
        assert_eq!(t.codificacion.as_ref().unwrap()[65].as_deref(), Some("square"));
        let p = t.forma("square").expect("forma");
        let b = p.bounds();
        assert_eq!((b.left(), b.top(), b.right(), b.bottom()), (50.0, 0.0, 550.0, 500.0));
    }
}
