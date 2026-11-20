//! **Un codificador de ECW para las pruebas**: escribe archivos v2 sintéticos a partir de coeficientes ya
//! cuantizados (no hace la transformada directa: no le hace falta), con cualquiera de los seis tipos de subbanda.
//! Escrito a partir de la especificación, como el lector; el de rango es el algoritmo público de Schindler.
#![allow(dead_code)]

use lector_ecw::pruebas::Modelo;

/// Generador pseudoaleatorio pequeño y repetible (xorshift64*).
pub struct Azar(pub u64);
impl Azar {
    pub fn sig(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
    pub fn hasta(&mut self, n: u64) -> u64 {
        self.sig() % n.max(1)
    }
    pub fn entre(&mut self, a: i32, b: i32) -> i32 {
        a + self.hasta((b - a + 1) as u64) as i32
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cod {
    Raw,
    Huffman,
    Rango,
    Rango8,
    Ceros,
    Racha,
}
pub const TODOS: [Cod; 6] = [
    Cod::Raw,
    Cod::Huffman,
    Cod::Rango,
    Cod::Rango8,
    Cod::Ceros,
    Cod::Racha,
];

/// Los símbolos de 16 bits (rachas de ceros y valores en signo y magnitud) de una secuencia.
pub fn simbolos(c: &[i16]) -> Vec<u16> {
    let mut s = Vec::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == 0 {
            let mut j = i;
            while j < c.len() && c[j] == 0 && j - i < 0x7fff {
                j += 1;
            }
            s.push(0x8000 | (j - i) as u16);
            i = j;
        } else {
            let v = c[i] as i32;
            assert!(
                v.abs() <= 0x3fff,
                "valor fuera de rango para Huffman/rachas"
            );
            s.push(if v < 0 {
                0x4000 | (-v) as u16
            } else {
                v as u16
            });
            i += 1;
        }
    }
    s
}

/// Codificador de rango (Schindler), con el mismo modelo que el decodificador.
struct Rango {
    bajo: u32,
    rango: u32,
    ayuda: u32,
    buf: u32,
    bytes: u32,
    sal: Vec<u8>,
    m: Modelo,
}
const TOP: u32 = 1 << 31;
const FONDO: u32 = 1 << 23;
const DESP: u32 = 23;
impl Rango {
    fn nuevo() -> Self {
        Rango {
            bajo: 0,
            rango: TOP,
            ayuda: 0,
            buf: 0,
            bytes: 0,
            sal: Vec::new(),
            m: Modelo::nuevo(),
        }
    }
    fn normalizar(&mut self) {
        while self.rango <= FONDO {
            if self.bajo < (0xff << DESP) {
                self.sal.push(self.buf as u8);
                for _ in 0..self.ayuda {
                    self.sal.push(0xff);
                }
                self.ayuda = 0;
                self.buf = self.bajo >> DESP;
            } else if self.bajo & TOP != 0 {
                self.sal.push((self.buf + 1) as u8);
                for _ in 0..self.ayuda {
                    self.sal.push(0);
                }
                self.ayuda = 0;
                self.buf = self.bajo >> DESP;
            } else {
                self.ayuda += 1;
            }
            self.rango <<= 8;
            self.bajo = (self.bajo << 8) & (TOP - 1);
            self.bytes += 1;
        }
    }
    fn simbolo(&mut self, s: usize) {
        let (f, a) = self.m.frecuencia(s);
        self.normalizar();
        let r = self.rango >> 12;
        let tmp = r * a;
        if a + f < 4096 {
            self.rango = r * f;
        } else {
            self.rango -= tmp;
        }
        self.bajo += tmp;
        self.m.actualizar(s);
    }
    fn fin(mut self) -> Vec<u8> {
        self.normalizar();
        self.bytes += 5;
        let tmp = if (self.bajo & (FONDO - 1)) < ((self.bytes & 0xff_ffff) >> 1) {
            self.bajo >> DESP
        } else {
            (self.bajo >> DESP) + 1
        };
        if tmp > 0xff {
            self.sal.push((self.buf + 1) as u8);
            for _ in 0..self.ayuda {
                self.sal.push(0);
            }
        } else {
            self.sal.push(self.buf as u8);
            for _ in 0..self.ayuda {
                self.sal.push(0xff);
            }
        }
        self.sal.push(tmp as u8);
        self.sal.push((self.bytes >> 16) as u8);
        self.sal.push((self.bytes >> 8) as u8);
        self.sal.push(self.bytes as u8);
        self.sal
    }
}

/// Codifica bytes con el codificador de rango (el primer byte emitido es la cabecera 0).
pub fn rango_bytes(b: &[u8]) -> Vec<u8> {
    let mut r = Rango::nuevo();
    for &x in b {
        r.simbolo(x as usize);
    }
    // El símbolo de fin (el decodificador no llega a leerlo).
    r.simbolo(256);
    r.fin()
}

/// Un árbol de Huffman: hojas (símbolo) e internos.
enum Arbol {
    Hoja(u16),
    Interno(Box<Arbol>, Box<Arbol>),
}

fn huffman(c: &[i16]) -> Vec<u8> {
    let s = simbolos(c);
    let mut frec: std::collections::BTreeMap<u16, u64> = Default::default();
    for &p in &s {
        *frec.entry(p).or_default() += 1;
    }
    // Montículo sencillo (vectores ordenados): suficiente para las pruebas.
    let mut cola: Vec<(u64, u64, Arbol)> = frec
        .iter()
        .enumerate()
        .map(|(i, (&p, &f))| (f, i as u64, Arbol::Hoja(p)))
        .collect();
    let mut orden = cola.len() as u64;
    while cola.len() > 1 {
        cola.sort_by_key(|b| std::cmp::Reverse((b.0, b.1)));
        let a = cola.pop().unwrap();
        let b = cola.pop().unwrap();
        cola.push((
            a.0 + b.0,
            orden,
            Arbol::Interno(Box::new(a.2), Box::new(b.2)),
        ));
        orden += 1;
    }
    let raiz = cola.pop().map(|x| x.2).unwrap_or(Arbol::Hoja(0x8000));
    let mut arbol = Vec::new();
    let mut codigos: std::collections::HashMap<u16, (u64, u32)> = Default::default();
    let mut nodos = 0u16;
    fn ir(
        a: &Arbol,
        cod: u64,
        d: u32,
        out: &mut Vec<u8>,
        cods: &mut std::collections::HashMap<u16, (u64, u32)>,
        n: &mut u16,
    ) {
        *n += 1;
        match a {
            Arbol::Hoja(p) => {
                let p = *p;
                if p & 0x3ff0 == 0 && (p & 0x8000 == 0 || p & 0x4000 == 0) {
                    out.push(0x40 | (((p >> 10) & 0x30) as u8) | (p & 0xf) as u8);
                } else {
                    out.push(0x80);
                    out.extend_from_slice(&p.to_le_bytes());
                }
                cods.insert(p, (cod, d));
            }
            Arbol::Interno(c0, c1) => {
                out.push(0);
                ir(c0, cod, d + 1, out, cods, n);
                ir(c1, cod | (1 << d), d + 1, out, cods, n);
            }
        }
    }
    ir(&raiz, 0, 0, &mut arbol, &mut codigos, &mut nodos);
    let mut o = vec![2u8];
    o.extend_from_slice(&nodos.to_le_bytes());
    o.extend(arbol);
    let (mut acum, mut nb) = (0u64, 0u32);
    for p in &s {
        let (c, d) = codigos[p];
        for k in 0..d {
            acum |= ((c >> k) & 1) << nb;
            nb += 1;
            if nb == 8 {
                o.push(acum as u8);
                acum = 0;
                nb = 0;
            }
        }
    }
    if nb > 0 {
        o.push(acum as u8);
    }
    o.push(0); // el byte de relleno del codificador
    o
}

/// Codifica una subbanda con `cod`; si no se puede (CEROS con valores, RANGO8 con saltos grandes), con RAW.
pub fn subbanda(cod: Cod, c: &[i16]) -> Vec<u8> {
    let pequenos = c.iter().all(|v| (v.abs() as i32) <= 0x3fff);
    match cod {
        Cod::Ceros if c.iter().all(|&v| v == 0) => vec![5],
        Cod::Racha if pequenos => {
            let mut o = vec![6];
            for p in simbolos(c) {
                o.extend_from_slice(&p.to_le_bytes());
            }
            o
        }
        Cod::Huffman if pequenos => huffman(c),
        Cod::Rango => {
            let b: Vec<u8> = c.iter().flat_map(|v| v.to_le_bytes()).collect();
            let mut o = vec![3];
            o.extend(rango_bytes(&b));
            o
        }
        Cod::Rango8
            if !c.is_empty()
                && c.windows(2)
                    .all(|w| (-128..=127).contains(&(w[1] as i32 - w[0] as i32))) =>
        {
            let base = c[0];
            let mut b = base.to_be_bytes().to_vec();
            let mut previo = base;
            for &v in c {
                b.push((v as i32 - previo as i32) as i8 as u8);
                previo = v;
            }
            let mut o = vec![4];
            o.extend(rango_bytes(&b));
            o
        }
        _ => {
            let mut o = vec![1];
            for v in c {
                o.extend_from_slice(&v.to_le_bytes());
            }
            o
        }
    }
}

/// Lo que hace falta para escribir un ECW sintético.
pub struct Sintetico {
    pub ancho: u32,
    pub alto: u32,
    pub bandas: u16,
    /// 1 gris, 2 YUV, 3 multibanda.
    pub color: u8,
    pub bloque: (u16, u16),
    pub escala: u16,
    /// Tamaños de los niveles, del 0 al N-1.
    pub niveles: Vec<(u32, u32)>,
    /// `[nivel][banda]`.
    pub pasos: Vec<Vec<u32>>,
    /// `[nivel][banda][subbanda]` = coeficientes del nivel entero (orden de filas). Nivel 0: LL, LH, HL, HH.
    pub coef: Vec<Vec<Vec<Vec<i16>>>>,
    /// Tabla de bloques comprimida con este código (None: RAW).
    pub tabla: Option<Cod>,
}

impl Sintetico {
    /// Uno al azar: niveles de mitad en mitad, coeficientes pequeños (y LL del nivel 0 en 0…255 / paso).
    pub fn azar(
        a: &mut Azar,
        ancho: u32,
        alto: u32,
        n: usize,
        bandas: u16,
        color: u8,
        bloque: (u16, u16),
    ) -> Self {
        let mut niveles = vec![(0, 0); n];
        let (mut w, mut h) = (ancho, alto);
        for k in (0..n).rev() {
            w = w.div_ceil(2);
            h = h.div_ceil(2);
            niveles[k] = (w, h);
        }
        let pasos: Vec<Vec<u32>> = (0..n)
            .map(|k| (0..bandas).map(|b| 1 + (k as u32) + b as u32 % 2).collect())
            .collect();
        let mut coef = Vec::new();
        for (k, &(w, h)) in niveles.iter().enumerate() {
            let ns = if k == 0 { 4 } else { 3 };
            let mut por_banda = Vec::new();
            #[allow(clippy::needless_range_loop)]
            for b in 0..bandas as usize {
                let mut subs = Vec::new();
                for s in 0..ns {
                    let ll = k == 0 && s == 0;
                    let v: Vec<i16> = (0..(w * h) as usize)
                        .map(|_| {
                            if ll {
                                let y = b == 0 || color != 2;
                                let lim = if y { 255 } else { 60 };
                                let v = if y {
                                    a.entre(0, lim)
                                } else {
                                    a.entre(-lim, lim)
                                };
                                (v / pasos[0][b] as i32) as i16
                            } else if a.hasta(3) == 0 {
                                a.entre(-12, 12) as i16
                            } else {
                                0
                            }
                        })
                        .collect();
                    subs.push(v);
                }
                por_banda.push(subs);
            }
            coef.push(por_banda);
        }
        Sintetico {
            ancho,
            alto,
            bandas,
            color,
            bloque,
            escala: 1,
            niveles,
            pasos,
            coef,
            tabla: None,
        }
    }

    /// Los bytes del archivo; `codigo(i)` elige el tipo de la subbanda número `i` (contando todas).
    pub fn escribir(&self, mut codigo: impl FnMut(usize) -> Cod) -> Vec<u8> {
        let n = self.niveles.len();
        let mut o = vec![0x65, 2, 1, self.color, n as u8, 4];
        o.extend_from_slice(&self.ancho.to_be_bytes());
        o.extend_from_slice(&self.alto.to_be_bytes());
        o.extend_from_slice(&self.bandas.to_be_bytes());
        o.extend_from_slice(&self.escala.to_be_bytes());
        o.extend_from_slice(&self.bloque.0.to_be_bytes());
        o.extend_from_slice(&self.bloque.1.to_be_bytes());
        o.extend_from_slice(&10u16.to_be_bytes());
        o.push(1);
        for v in [0.25f64, -0.25, 400_000.0, 5_000_000.0] {
            o.extend_from_slice(&v.to_le_bytes());
        }
        let mut t = [0u8; 16];
        t[..5].copy_from_slice(b"WGS84");
        o.extend_from_slice(&t);
        let mut t = [0u8; 16];
        t[..6].copy_from_slice(b"NUTM31");
        o.extend_from_slice(&t);
        for (k, &(w, h)) in self.niveles.iter().enumerate() {
            o.push(k as u8);
            o.extend_from_slice(&w.to_be_bytes());
            o.extend_from_slice(&h.to_be_bytes());
            for p in &self.pasos[k] {
                o.extend_from_slice(&p.to_be_bytes());
            }
        }
        // Los bloques.
        let (bx, by) = (self.bloque.0 as u32, self.bloque.1 as u32);
        let mut bloques: Vec<Vec<u8>> = Vec::new();
        let mut i_sub = 0usize;
        for (k, &(w, h)) in self.niveles.iter().enumerate() {
            for j in 0..h.div_ceil(by) {
                for i in 0..w.div_ceil(bx) {
                    let bw = bx.min(w - i * bx);
                    let bh = by.min(h - j * by);
                    let mut subs: Vec<Vec<u8>> = Vec::new();
                    for banda in &self.coef[k] {
                        for s in banda {
                            let mut c = Vec::new();
                            for y in 0..bh {
                                for x in 0..bw {
                                    c.push(s[((j * by + y) * w + i * bx + x) as usize]);
                                }
                            }
                            subs.push(subbanda(codigo(i_sub), &c));
                            i_sub += 1;
                        }
                    }
                    let mut b = Vec::new();
                    let mut d = 0u32;
                    for s in &subs[..subs.len() - 1] {
                        d += s.len() as u32;
                        b.extend_from_slice(&d.to_be_bytes());
                    }
                    for s in subs {
                        b.extend(s);
                    }
                    bloques.push(b);
                }
            }
        }
        let mut desp = vec![0u64];
        for b in &bloques {
            desp.push(desp.last().unwrap() + b.len() as u64);
        }
        let crudo: Vec<u8> = desp.iter().flat_map(|d| d.to_le_bytes()).collect();
        let tabla = match self.tabla {
            None => {
                let mut t = vec![1u8];
                t.extend(crudo);
                t
            }
            Some(c) => {
                let v: Vec<i16> = crudo
                    .chunks_exact(2)
                    .map(|p| i16::from_le_bytes([p[0], p[1]]))
                    .collect();
                let t = subbanda(c, &v);
                assert_ne!(t[0], 1, "la tabla tenía que salir comprimida");
                t
            }
        };
        o.extend_from_slice(&(tabla.len() as u32).to_be_bytes());
        o.extend(tabla);
        for b in bloques {
            o.extend(b);
        }
        o
    }

    /// Las bandas reconstruidas de la resolución `r` con las fórmulas explícitas de la especificación (§8.3),
    /// imagen entera, como referencia independiente del lector.
    pub fn referencia(&self, r: usize) -> Vec<Vec<f32>> {
        let n = self.niveles.len();
        let mut res = Vec::new();
        for b in 0..self.bandas as usize {
            let (w0, h0) = self.niveles[0];
            let deq = |k: usize, s: usize| -> Vec<f32> {
                self.coef[k][b][s]
                    .iter()
                    .map(|&q| (q as f32 * self.pasos[k][b] as f32) / self.escala as f32)
                    .collect()
            };
            let mut ll = deq(0, 0);
            let (mut w, mut h) = (w0, h0);
            for k in 0..r.min(n) {
                let (lh, hl, hh) = if k == 0 {
                    (deq(0, 1), deq(0, 2), deq(0, 3))
                } else {
                    (deq(k, 0), deq(k, 1), deq(k, 2))
                };
                let (ow, oh) = if k + 1 < n {
                    self.niveles[k + 1]
                } else {
                    (self.ancho, self.alto)
                };
                let g = |a: &Vec<f32>, i: i64, j: i64| {
                    a[((j.clamp(0, h as i64 - 1)) * w as i64 + i.clamp(0, w as i64 - 1)) as usize]
                };
                let mut o = vec![0f32; (ow * oh) as usize];
                for y in 0..oh as i64 {
                    for x in 0..ow as i64 {
                        let (i, j) = (x / 2, y / 2);
                        let v = match (x % 2, y % 2) {
                            (0, 0) => {
                                g(&ll, i, j)
                                    - (g(&hl, i - 1, j) + g(&hl, i, j)) / 2.0
                                    - (g(&lh, i, j - 1) + g(&lh, i, j)) / 2.0
                                    + (g(&hh, i - 1, j - 1)
                                        + g(&hh, i, j - 1)
                                        + g(&hh, i - 1, j)
                                        + g(&hh, i, j))
                                        / 4.0
                            }
                            (1, 0) => {
                                (g(&ll, i, j) + g(&ll, i + 1, j)) / 2.0 + g(&hl, i, j)
                                    - (g(&lh, i, j - 1)
                                        + g(&lh, i + 1, j - 1)
                                        + g(&lh, i, j)
                                        + g(&lh, i + 1, j))
                                        / 4.0
                                    - (g(&hh, i, j - 1) + g(&hh, i, j)) / 2.0
                            }
                            (0, 1) => {
                                (g(&ll, i, j) + g(&ll, i, j + 1)) / 2.0 + g(&lh, i, j)
                                    - (g(&hl, i - 1, j)
                                        + g(&hl, i, j)
                                        + g(&hl, i - 1, j + 1)
                                        + g(&hl, i, j + 1))
                                        / 4.0
                                    - (g(&hh, i - 1, j) + g(&hh, i, j)) / 2.0
                            }
                            _ => {
                                (g(&ll, i, j)
                                    + g(&ll, i + 1, j)
                                    + g(&ll, i, j + 1)
                                    + g(&ll, i + 1, j + 1))
                                    / 4.0
                                    + (g(&hl, i, j) + g(&hl, i, j + 1)) / 2.0
                                    + (g(&lh, i, j) + g(&lh, i + 1, j)) / 2.0
                                    + g(&hh, i, j)
                            }
                        };
                        o[(y * ow as i64 + x) as usize] = v;
                    }
                }
                ll = o;
                w = ow;
                h = oh;
            }
            res.push(ll);
        }
        res
    }
}

/// Desde una cadena hexadecimal (con espacios o saltos).
pub fn hex(s: &str) -> Vec<u8> {
    let s: String = s.chars().filter(|c| c.is_ascii_hexdigit()).collect();
    (0..s.len() / 2)
        .map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap())
        .collect()
}
