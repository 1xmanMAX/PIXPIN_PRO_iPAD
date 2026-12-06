//! **Los contornos de una fuente CFF** (Adobe TN 5176 «The Compact Font Format» y TN 5177 «The Type 2 Charstring
//! Format»), escritos desde esas notas: las INDEX, el Top DICT (`CharStrings`, `Private`, `FDArray`, `FDSelect`), las
//! `Subrs` locales (por FD en las CID) y globales con su sesgo, y el intérprete de los charstrings Type 2 completo
//! (pistas y máscaras contadas, `flex`, `hflex`, `hflex1`, `flex1`, aritmética, `seac` en `endchar` y `dotsection`).
//!
//! `ttf-parser` sigue leyendo el juego de caracteres, la codificación y los nombres; los contornos, aquí: su intérprete
//! se para en los operadores que no conoce (`dotsection`, frecuente en las fuentes convertidas de Type 1) y los
//! puntos de las íes y los puntos finales se perdían.

use tiny_skia::PathBuilder;

pub struct Cff<'a> {
    datos: &'a [u8],
    charstrings: Vec<(usize, usize)>,
    globales: Vec<(usize, usize)>,
    /// Las `Subrs` locales: una en las normales; una por FD en las CID.
    locales: Vec<Vec<(usize, usize)>>,
    /// En las CID, el FD de cada glifo.
    fd_de: Option<Vec<u8>>,
}

fn u16be(d: &[u8], i: usize) -> Option<usize> {
    Some(u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]) as usize)
}

fn desp(d: &[u8], i: usize, n: usize) -> Option<usize> {
    let mut v = 0usize;
    for k in 0..n {
        v = (v << 8) | *d.get(i + k)? as usize;
    }
    Some(v)
}

/// Una INDEX en `pos`: los trozos (inicio, fin) y dónde acaba.
fn index(d: &[u8], pos: usize) -> Option<(Vec<(usize, usize)>, usize)> {
    let n = u16be(d, pos)?;
    if n == 0 {
        return Some((Vec::new(), pos + 2));
    }
    let tam = *d.get(pos + 2)? as usize;
    if !(1..=4).contains(&tam) {
        return None;
    }
    let base = pos + 3 + (n + 1) * tam - 1;
    let mut v = Vec::with_capacity(n.min(65_536));
    let mut prev = desp(d, pos + 3, tam)?;
    for k in 1..=n {
        let o = desp(d, pos + 3 + k * tam, tam)?;
        let (a, b) = (base + prev, base + o);
        if b < a || b > d.len() {
            return None;
        }
        v.push((a, b));
        prev = o;
    }
    Some((v, base + prev))
}

/// Un DICT: (operador, operandos). Los de dos bytes van como 1200 + n.
fn dict(d: &[u8]) -> Vec<(u16, Vec<f64>)> {
    let mut out = Vec::new();
    let mut ops: Vec<f64> = Vec::new();
    let mut i = 0;
    while i < d.len() && out.len() < 512 {
        let b = d[i];
        match b {
            0..=21 => {
                let op = if b == 12 {
                    i += 1;
                    1200 + *d.get(i).unwrap_or(&0) as u16
                } else {
                    b as u16
                };
                out.push((op, std::mem::take(&mut ops)));
                i += 1;
            }
            28 => {
                ops.push(i16::from_be_bytes([*d.get(i + 1).unwrap_or(&0), *d.get(i + 2).unwrap_or(&0)]) as f64);
                i += 3;
            }
            29 => {
                let v = i32::from_be_bytes([*d.get(i + 1).unwrap_or(&0), *d.get(i + 2).unwrap_or(&0), *d.get(i + 3).unwrap_or(&0), *d.get(i + 4).unwrap_or(&0)]);
                ops.push(v as f64);
                i += 5;
            }
            30 => {
                // Real: nibbles hasta 0xf.
                let mut s = String::new();
                i += 1;
                'fuera: while i < d.len() {
                    for n in [d[i] >> 4, d[i] & 15] {
                        match n {
                            0..=9 => s.push((b'0' + n) as char),
                            0xa => s.push('.'),
                            0xb => s.push('E'),
                            0xc => s.push_str("E-"),
                            0xe => s.push('-'),
                            0xf => {
                                i += 1;
                                break 'fuera;
                            }
                            _ => {}
                        }
                    }
                    i += 1;
                }
                ops.push(s.parse().unwrap_or(0.0));
            }
            32..=246 => {
                ops.push(b as f64 - 139.0);
                i += 1;
            }
            247..=250 => {
                ops.push((b as f64 - 247.0) * 256.0 + *d.get(i + 1).unwrap_or(&0) as f64 + 108.0);
                i += 2;
            }
            251..=254 => {
                ops.push(-(b as f64 - 251.0) * 256.0 - *d.get(i + 1).unwrap_or(&0) as f64 - 108.0);
                i += 2;
            }
            _ => i += 1,
        }
        if ops.len() > 48 {
            ops.clear();
        }
    }
    out
}

fn op(dic: &[(u16, Vec<f64>)], k: u16) -> Option<&Vec<f64>> {
    dic.iter().find(|(o, _)| *o == k).map(|(_, v)| v)
}

fn subrs_de_private(d: &[u8], off: usize, tam: usize) -> Vec<(usize, usize)> {
    let Some(p) = d.get(off..off.saturating_add(tam).min(d.len())) else { return Vec::new() };
    let pd = dict(p);
    match op(&pd, 19).and_then(|v| v.first()) {
        Some(&s) if s >= 0.0 => index(d, off + s as usize).map(|x| x.0).unwrap_or_default(),
        _ => Vec::new(),
    }
}

impl<'a> Cff<'a> {
    pub fn leer(d: &'a [u8]) -> Option<Cff<'a>> {
        let hdr = *d.get(2)? as usize;
        let (_nombres, p) = index(d, hdr)?;
        let (tops, p) = index(d, p)?;
        let (_strings, p) = index(d, p)?;
        let (globales, _) = index(d, p)?;
        let &(a, b) = tops.first()?;
        let top = dict(&d[a..b]);
        let cs = op(&top, 17)?.first().copied()? as usize;
        let (charstrings, _) = index(d, cs)?;
        let mut locales = Vec::new();
        let mut fd_de = None;
        if let Some(fda) = op(&top, 1236).and_then(|v| v.first()).map(|&x| x as usize) {
            let (fds, _) = index(d, fda)?;
            for &(a, b) in &fds {
                let fdd = dict(&d[a..b]);
                let s = match op(&fdd, 18) {
                    Some(v) if v.len() >= 2 => subrs_de_private(d, v[1] as usize, v[0] as usize),
                    _ => Vec::new(),
                };
                locales.push(s);
            }
            if let Some(sel) = op(&top, 1237).and_then(|v| v.first()).map(|&x| x as usize) {
                let n = charstrings.len();
                let mut v = vec![0u8; n];
                match d.get(sel) {
                    Some(0) => {
                        for (g, x) in v.iter_mut().enumerate() {
                            *x = *d.get(sel + 1 + g).unwrap_or(&0);
                        }
                    }
                    Some(3) => {
                        let rangos = u16be(d, sel + 1)?;
                        for r in 0..rangos.min(65_535) {
                            let o = sel + 3 + r * 3;
                            let ini = u16be(d, o)?;
                            let fd = *d.get(o + 2)?;
                            let fin = u16be(d, o + 3).unwrap_or(n).min(n);
                            for x in v.iter_mut().take(fin).skip(ini) {
                                *x = fd;
                            }
                        }
                    }
                    _ => {}
                }
                fd_de = Some(v);
            }
        } else if let Some(v) = op(&top, 18) {
            if v.len() >= 2 {
                locales.push(subrs_de_private(d, v[1] as usize, v[0] as usize));
            }
        }
        Some(Cff { datos: d, charstrings, globales, locales, fd_de })
    }

    pub fn glifos(&self) -> usize {
        self.charstrings.len()
    }

    /// El contorno del glifo `g` (en unidades de la fuente). `por_codigo` da el glifo de un código de StandardEncoding
    /// (para `seac`).
    pub fn contorno(&self, g: u16, pb: &mut PathBuilder, por_codigo: &dyn Fn(u8) -> Option<u16>) -> bool {
        let Some(&(a, b)) = self.charstrings.get(g as usize) else { return false };
        let fd = self.fd_de.as_ref().and_then(|v| v.get(g as usize)).copied().unwrap_or(0) as usize;
        let locales: &[(usize, usize)] = self.locales.get(fd).map(|v| v.as_slice()).unwrap_or(&[]);
        let mut m = Maquina { c: self, locales, pb, pila: Vec::with_capacity(48), x: 0.0, y: 0.0, abierto: false, tallos: 0, ancho_hecho: false, ops: 0, fin: false, transitorio: [0.0; 32], dx: 0.0, dy: 0.0, por_codigo, prof_seac: 0 };
        m.ejecutar(&self.datos[a..b], 0);
        if m.abierto {
            m.pb.close();
        }
        true
    }
}

fn sesgo(n: usize) -> i64 {
    if n < 1240 {
        107
    } else if n < 33900 {
        1131
    } else {
        32768
    }
}

struct Maquina<'a, 'b> {
    c: &'a Cff<'a>,
    locales: &'a [(usize, usize)],
    pb: &'b mut PathBuilder,
    pila: Vec<f64>,
    x: f64,
    y: f64,
    abierto: bool,
    tallos: usize,
    ancho_hecho: bool,
    ops: usize,
    fin: bool,
    transitorio: [f64; 32],
    dx: f64,
    dy: f64,
    por_codigo: &'b dyn Fn(u8) -> Option<u16>,
    prof_seac: usize,
}

impl Maquina<'_, '_> {
    fn mover(&mut self, dx: f64, dy: f64) {
        if self.abierto {
            self.pb.close();
        }
        self.x += dx;
        self.y += dy;
        self.pb.move_to((self.x + self.dx) as f32, (self.y + self.dy) as f32);
        self.abierto = true;
    }

    fn linea(&mut self, dx: f64, dy: f64) {
        if !self.abierto {
            self.mover(0.0, 0.0);
        }
        self.x += dx;
        self.y += dy;
        self.pb.line_to((self.x + self.dx) as f32, (self.y + self.dy) as f32);
    }

    fn curva(&mut self, a: f64, b: f64, c: f64, d: f64, e: f64, f: f64) {
        if !self.abierto {
            self.mover(0.0, 0.0);
        }
        let (x1, y1) = (self.x + a, self.y + b);
        let (x2, y2) = (x1 + c, y1 + d);
        let (x3, y3) = (x2 + e, y2 + f);
        let (ox, oy) = (self.dx, self.dy);
        self.pb.cubic_to((x1 + ox) as f32, (y1 + oy) as f32, (x2 + ox) as f32, (y2 + oy) as f32, (x3 + ox) as f32, (y3 + oy) as f32);
        self.x = x3;
        self.y = y3;
    }

    /// El ancho opcional del primer operador que limpia la pila: si sobra un operando, va delante.
    fn quitar_ancho(&mut self, par: bool) {
        if !self.ancho_hecho {
            self.ancho_hecho = true;
            let sobra = if par { self.pila.len() % 2 == 1 } else { false };
            if sobra && !self.pila.is_empty() {
                self.pila.remove(0);
            }
        }
    }

    fn tallos(&mut self) {
        self.quitar_ancho(true);
        self.tallos += self.pila.len() / 2;
        self.pila.clear();
    }

    fn ejecutar(&mut self, cs: &[u8], prof: usize) {
        if prof > 10 {
            return;
        }
        let mut i = 0;
        while i < cs.len() && !self.fin {
            self.ops += 1;
            if self.ops > 200_000 || self.pila.len() > 96 {
                self.fin = true;
                return;
            }
            let b = cs[i];
            i += 1;
            match b {
                28 => {
                    let v = i16::from_be_bytes([*cs.get(i).unwrap_or(&0), *cs.get(i + 1).unwrap_or(&0)]);
                    self.pila.push(v as f64);
                    i += 2;
                }
                32..=246 => self.pila.push(b as f64 - 139.0),
                247..=250 => {
                    self.pila.push((b as f64 - 247.0) * 256.0 + *cs.get(i).unwrap_or(&0) as f64 + 108.0);
                    i += 1;
                }
                251..=254 => {
                    self.pila.push(-(b as f64 - 251.0) * 256.0 - *cs.get(i).unwrap_or(&0) as f64 - 108.0);
                    i += 1;
                }
                255 => {
                    let v = i32::from_be_bytes([*cs.get(i).unwrap_or(&0), *cs.get(i + 1).unwrap_or(&0), *cs.get(i + 2).unwrap_or(&0), *cs.get(i + 3).unwrap_or(&0)]);
                    self.pila.push(v as f64 / 65536.0);
                    i += 4;
                }
                1 | 3 | 18 | 23 => self.tallos(),
                19 | 20 => {
                    // hintmask/cntrmask: con operandos, son vstem implícitos.
                    if !self.pila.is_empty() {
                        self.tallos();
                    } else {
                        self.ancho_hecho = true;
                    }
                    i += self.tallos.div_ceil(8);
                }
                21 => {
                    if !self.ancho_hecho {
                        self.ancho_hecho = true;
                        if self.pila.len() > 2 {
                            self.pila.remove(0);
                        }
                    }
                    let (a, c) = (self.arg(0), self.arg(1));
                    self.mover(a, c);
                    self.pila.clear();
                }
                22 | 4 => {
                    if !self.ancho_hecho {
                        self.ancho_hecho = true;
                        if self.pila.len() > 1 {
                            self.pila.remove(0);
                        }
                    }
                    let a = self.arg(0);
                    if b == 22 {
                        self.mover(a, 0.0)
                    } else {
                        self.mover(0.0, a)
                    }
                    self.pila.clear();
                }
                5 => {
                    let p = std::mem::take(&mut self.pila);
                    for c in p.chunks_exact(2) {
                        self.linea(c[0], c[1]);
                    }
                }
                6 | 7 => {
                    let p = std::mem::take(&mut self.pila);
                    let mut h = b == 6;
                    for &v in &p {
                        if h {
                            self.linea(v, 0.0)
                        } else {
                            self.linea(0.0, v)
                        }
                        h = !h;
                    }
                }
                8 => {
                    let p = std::mem::take(&mut self.pila);
                    for c in p.chunks_exact(6) {
                        self.curva(c[0], c[1], c[2], c[3], c[4], c[5]);
                    }
                }
                24 => {
                    // rcurveline
                    let p = std::mem::take(&mut self.pila);
                    if p.len() >= 8 {
                        let n = (p.len() - 2) / 6;
                        for c in p[..n * 6].chunks_exact(6) {
                            self.curva(c[0], c[1], c[2], c[3], c[4], c[5]);
                        }
                        self.linea(p[n * 6], p[n * 6 + 1]);
                    }
                }
                25 => {
                    // rlinecurve
                    let p = std::mem::take(&mut self.pila);
                    if p.len() >= 8 {
                        let n = (p.len() - 6) / 2;
                        for c in p[..n * 2].chunks_exact(2) {
                            self.linea(c[0], c[1]);
                        }
                        let c = &p[n * 2..];
                        self.curva(c[0], c[1], c[2], c[3], c[4], c[5]);
                    }
                }
                26 | 27 => {
                    // vvcurveto / hhcurveto
                    let p = std::mem::take(&mut self.pila);
                    let (mut k, mut d1) = (0, 0.0);
                    if p.len() % 4 == 1 {
                        d1 = p[0];
                        k = 1;
                    }
                    while k + 4 <= p.len() {
                        let c = &p[k..k + 4];
                        if b == 26 {
                            self.curva(d1, c[0], c[1], c[2], 0.0, c[3]);
                        } else {
                            self.curva(c[0], d1, c[1], c[2], c[3], 0.0);
                        }
                        d1 = 0.0;
                        k += 4;
                    }
                }
                30 | 31 => {
                    // vhcurveto / hvcurveto
                    let p = std::mem::take(&mut self.pila);
                    let mut h = b == 31;
                    let mut k = 0;
                    while k + 4 <= p.len() {
                        let ultimo = k + 4 == p.len() - 1;
                        let extra = if ultimo { p[k + 4] } else { 0.0 };
                        let c = &p[k..k + 4];
                        if h {
                            self.curva(c[0], 0.0, c[1], c[2], extra, c[3]);
                        } else {
                            self.curva(0.0, c[0], c[1], c[2], c[3], extra);
                        }
                        h = !h;
                        k += 4;
                        if ultimo {
                            break;
                        }
                    }
                }
                10 | 29 => {
                    let n = self.pila.pop().unwrap_or(0.0) as i64;
                    let tabla: &[(usize, usize)] = if b == 10 { self.locales } else { &self.c.globales };
                    let idx = n + sesgo(tabla.len());
                    if idx >= 0 {
                        if let Some(&(a, z)) = tabla.get(idx as usize) {
                            let d = self.c.datos;
                            self.ejecutar(&d[a..z], prof + 1);
                        }
                    }
                }
                11 => return,
                14 => {
                    // endchar (con 4 operandos más: seac).
                    if !self.ancho_hecho {
                        self.ancho_hecho = true;
                        if self.pila.len() == 1 || self.pila.len() == 5 {
                            self.pila.remove(0);
                        }
                    }
                    if self.pila.len() >= 4 && self.prof_seac == 0 {
                        let n = self.pila.len();
                        let (adx, ady, bc, ac) = (self.pila[n - 4], self.pila[n - 3], self.pila[n - 2] as i64, self.pila[n - 1] as i64);
                        if self.abierto {
                            self.pb.close();
                            self.abierto = false;
                        }
                        for (cod, (ox, oy)) in [(bc, (0.0, 0.0)), (ac, (adx, ady))] {
                            if let Some(g) = (self.por_codigo)(cod.clamp(0, 255) as u8) {
                                if let Some(&(a, z)) = self.c.charstrings.get(g as usize) {
                                    let fd = self.c.fd_de.as_ref().and_then(|v| v.get(g as usize)).copied().unwrap_or(0) as usize;
                                    let locales: &[(usize, usize)] = self.c.locales.get(fd).map(|v| v.as_slice()).unwrap_or(&[]);
                                    let mut m2 = Maquina { c: self.c, locales, pb: &mut *self.pb, pila: Vec::new(), x: 0.0, y: 0.0, abierto: false, tallos: 0, ancho_hecho: false, ops: 0, fin: false, transitorio: [0.0; 32], dx: ox, dy: oy, por_codigo: self.por_codigo, prof_seac: 1 };
                                    let d = self.c.datos;
                                    m2.ejecutar(&d[a..z], 0);
                                    if m2.abierto {
                                        m2.pb.close();
                                    }
                                }
                            }
                        }
                    }
                    if self.abierto {
                        self.pb.close();
                        self.abierto = false;
                    }
                    self.fin = true;
                    return;
                }
                12 => {
                    let e = *cs.get(i).unwrap_or(&0);
                    i += 1;
                    self.escape(e);
                }
                _ => self.pila.clear(),
            }
        }
    }

    fn arg(&self, k: usize) -> f64 {
        self.pila.get(k).copied().unwrap_or(0.0)
    }

    fn escape(&mut self, e: u8) {
        let mut p = std::mem::take(&mut self.pila);
        let a = |k: usize| p.get(k).copied().unwrap_or(0.0);
        match e {
            0 => {} // dotsection (obsoleto)
            34 => {
                // hflex
                let (x0, y0) = (self.x, self.y);
                self.curva(a(0), 0.0, a(1), a(2), a(3), 0.0);
                self.curva(a(4), 0.0, a(5), -a(2), a(6), 0.0);
                let _ = (x0, y0);
            }
            35 => {
                self.curva(a(0), a(1), a(2), a(3), a(4), a(5));
                self.curva(a(6), a(7), a(8), a(9), a(10), a(11));
            }
            36 => {
                // hflex1
                let y0 = self.y;
                self.curva(a(0), a(1), a(2), a(3), a(4), 0.0);
                let dy = y0 - (self.y + a(7));
                self.curva(a(5), 0.0, a(6), a(7), a(8), dy);
                self.y = y0;
            }
            37 => {
                // flex1
                let (x0, y0) = (self.x, self.y);
                let dx = a(0) + a(2) + a(4) + a(6) + a(8);
                let dy = a(1) + a(3) + a(5) + a(7) + a(9);
                self.curva(a(0), a(1), a(2), a(3), a(4), a(5));
                let (ex, ey) = if dx.abs() > dy.abs() { (a(10), y0 - (self.y + a(7) + a(9))) } else { (x0 - (self.x + a(6) + a(8)), a(10)) };
                self.curva(a(6), a(7), a(8), a(9), ex, ey);
            }
            // Aritmética y almacenamiento (casi nunca se usan, pero no deben romper la pila).
            3 => {
                let (y, x) = (p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0));
                p.push(((x != 0.0) && (y != 0.0)) as i32 as f64);
            }
            4 => {
                let (y, x) = (p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0));
                p.push(((x != 0.0) || (y != 0.0)) as i32 as f64);
            }
            5 => {
                let x = p.pop().unwrap_or(0.0);
                p.push((x == 0.0) as i32 as f64);
            }
            9 => {
                let x = p.pop().unwrap_or(0.0);
                p.push(x.abs());
            }
            10 | 11 | 12 | 24 => {
                let (y, x) = (p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0));
                p.push(match e {
                    10 => x + y,
                    11 => x - y,
                    12 => {
                        if y == 0.0 {
                            0.0
                        } else {
                            x / y
                        }
                    }
                    _ => x * y,
                });
            }
            14 => {
                let x = p.pop().unwrap_or(0.0);
                p.push(-x);
            }
            15 => {
                let (y, x) = (p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0));
                p.push((x == y) as i32 as f64);
            }
            18 => {
                p.pop();
            }
            20 => {
                let (i, v) = (p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0));
                if (0.0..32.0).contains(&i) {
                    self.transitorio[i as usize] = v;
                }
            }
            21 => {
                let i = p.pop().unwrap_or(0.0);
                p.push(if (0.0..32.0).contains(&i) { self.transitorio[i as usize] } else { 0.0 });
            }
            22 => {
                let (v2, v1, s2, s1) = (p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0), p.pop().unwrap_or(0.0));
                p.push(if v1 <= v2 { s1 } else { s2 });
            }
            23 => p.push(0.5),
            26 => {
                let x = p.pop().unwrap_or(0.0);
                p.push(x.max(0.0).sqrt());
            }
            27 => {
                let x = p.last().copied().unwrap_or(0.0);
                p.push(x);
            }
            28 => {
                let n = p.len();
                if n >= 2 {
                    p.swap(n - 1, n - 2);
                }
            }
            29 => {
                let i = p.pop().unwrap_or(0.0);
                let n = p.len();
                let k = if i < 0.0 { 0 } else { i as usize };
                p.push(if k < n { p[n - 1 - k] } else { 0.0 });
            }
            30 => {
                let (j, n) = (p.pop().unwrap_or(0.0) as i64, p.pop().unwrap_or(0.0) as i64);
                let l = p.len() as i64;
                if n > 0 && n <= l {
                    let s = &mut p[(l - n) as usize..];
                    s.rotate_right(j.rem_euclid(n) as usize);
                }
            }
            _ => p.clear(),
        }
        // Los operadores de trazo vacían la pila; los aritméticos la dejan.
        if matches!(e, 0 | 34..=37) {
            p.clear();
        }
        self.pila = p;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn igual_que_ttf_parser_en_una_fuente_del_sistema() {
        // Si la máquina tiene una OpenType con CFF (Inter), los contornos propios miden lo mismo que los de ttf-parser
        // (que la lee bien: no usa `dotsection`).
        let Ok(d) = std::fs::read("/usr/share/fonts/opentype/inter/Inter-Regular.otf") else { return };
        let face = ttf_parser::Face::parse(&d, 0).unwrap();
        let crudo = face.raw_face().table(ttf_parser::Tag::from_bytes(b"CFF ")).unwrap();
        let c = Cff::leer(crudo).expect("se lee");
        assert_eq!(c.glifos(), face.number_of_glyphs() as usize);
        let mut probados = 0;
        for ch in ['a', 'i', 'g', '&', '8', '.', 'Q'] {
            let g = face.glyph_index(ch).unwrap();
            let mut pb = PathBuilder::new();
            assert!(c.contorno(g.0, &mut pb, &|_| None));
            let p = pb.finish().expect("contorno");
            let b = p.bounds();
            let r = face.glyph_bounding_box(g).unwrap();
            assert!((b.left() - r.x_min as f32).abs() <= 1.0 && (b.right() - r.x_max as f32).abs() <= 1.0, "{ch}: {b:?} {r:?}");
            assert!((b.top() - r.y_min as f32).abs() <= 1.0 && (b.bottom() - r.y_max as f32).abs() <= 1.0, "{ch}: {b:?} {r:?}");
            probados += 1;
        }
        assert_eq!(probados, 7);
    }

    #[test]
    fn dotsection_no_corta_el_glifo() {
        // Un CFF mínimo hecho a mano: un glifo con dos contornos y un `dotsection` (12 0) entre ellos.
        let cs: Vec<u8> = vec![
            139 + 10, 139 + 10, 21, // rmoveto 10 10
            139 + 50, 6, 139 + 50, 7, 139 - 50, 6, // hlineto 50, vlineto 50, hlineto -50
            12, 0, // dotsection
            139 + 70, 139 - 50, 21, // rmoveto 70 -50
            139 + 20, 6, 139 + 20, 7, 139 - 20, 6, 14, // cuadradito y endchar
        ];
        fn index(trozos: &[&[u8]]) -> Vec<u8> {
            if trozos.is_empty() {
                return vec![0, 0];
            }
            let mut v = vec![0, trozos.len() as u8, 1, 1];
            let mut o = 1u8;
            for t in trozos {
                o += t.len() as u8;
                v.push(o);
            }
            for t in trozos {
                v.extend_from_slice(t);
            }
            v
        }
        let nombre = index(&[b"F"]);
        let strings = index(&[]);
        let globales = vec![0u8, 0];
        let charstrings = index(&[&[139, 14], &cs]);
        // Top DICT: CharStrings (17) en la posición que toque.
        let cab = [1u8, 0, 4, 1];
        let largo_top = |off: u8| index(&[&[off, 17]]);
        let fijo = cab.len() + nombre.len() + largo_top(0).len() + strings.len() + globales.len();
        let top = index(&[&[(fijo as i32 + 139) as u8, 17]]);
        let mut d = Vec::new();
        d.extend_from_slice(&cab);
        d.extend_from_slice(&nombre);
        d.extend_from_slice(&top);
        d.extend_from_slice(&strings);
        d.extend_from_slice(&globales);
        assert_eq!(d.len(), fijo);
        d.extend_from_slice(&charstrings);
        let c = Cff::leer(&d).expect("se lee");
        let mut pb = PathBuilder::new();
        c.contorno(1, &mut pb, &|_| None);
        let b = pb.finish().unwrap().bounds();
        assert_eq!((b.left(), b.top(), b.right(), b.bottom()), (10.0, 10.0, 100.0, 60.0));
    }
}
