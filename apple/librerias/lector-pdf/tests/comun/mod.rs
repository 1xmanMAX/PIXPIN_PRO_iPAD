//! **Un escritor de PDF de prueba**, propio y pequeño: arma documentos inventados con lo que hay que probar (tabla
//! clásica o flujo de referencias, paquetes de objetos, actualizaciones incrementales, cifrado, archivos rotos y de
//! miles de páginas). Nada de esto sale de archivos de nadie.
#![allow(dead_code)]

use pixpinpdf::cifrado;
use pixpinpdf::Ref;
use std::fmt::Write as _;

/// Un valor PDF para escribir (las cadenas se cifran al escribir si hace falta).
#[derive(Clone, Debug)]
pub enum V {
    N(i64),
    F(f64),
    S(Vec<u8>),
    Nm(String),
    A(Vec<V>),
    D(Vec<(String, V)>),
    R(u32),
    B(bool),
    Nulo,
}

pub fn n(x: i64) -> V {
    V::N(x)
}
/// Una cadena en latín-1 (lo que PDFDocEncoding y WinAnsi tienen en común para las letras con tilde).
pub fn s(x: &str) -> V {
    V::S(lat1(x))
}
pub fn lat1(x: &str) -> Vec<u8> {
    x.chars().map(|c| if (c as u32) < 256 { c as u8 } else { b'?' }).collect()
}
pub fn nm(x: &str) -> V {
    V::Nm(x.to_string())
}
pub fn r(x: u32) -> V {
    V::R(x)
}
pub fn a(v: Vec<V>) -> V {
    V::A(v)
}
pub fn d(v: Vec<(&str, V)>) -> V {
    V::D(v.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}
pub fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> V {
    a(vec![V::F(x0), V::F(y0), V::F(x1), V::F(y1)])
}
/// Texto UTF-16BE con su marca.
pub fn u16s(x: &str) -> V {
    let mut b = vec![0xFE, 0xFF];
    for u in x.encode_utf16() {
        b.extend_from_slice(&u.to_be_bytes());
    }
    V::S(b)
}

#[derive(Clone)]
pub enum Cuerpo {
    Valor(V),
    Flujo(Vec<(String, V)>, Vec<u8>),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cifra {
    Rc4_40,
    Rc4_128,
    Aes128,
    Aes256,
}

#[derive(Default, Clone)]
pub struct Opciones {
    pub xref_flujo: bool,
    pub paquetes: bool,
    pub comprimir: bool,
    pub cifrado: Option<(Cifra, String, String)>, // (método, usuario, propietario)
}

pub struct Escritor {
    pub objs: Vec<Option<Cuerpo>>,
    pub raiz: u32,
    pub info: Option<u32>,
}

pub const ID0: &[u8] = b"0123456789abcdef";

struct Clave {
    metodo: Cifra,
    clave: Vec<u8>,
}

impl Clave {
    fn cifrar(&self, num: u32, datos: &[u8]) -> Vec<u8> {
        let r = Ref { num, gen: 0 };
        match self.metodo {
            Cifra::Rc4_40 | Cifra::Rc4_128 => cifrado::rc4(&cifrado::clave_de_objeto(&self.clave, r, false), datos),
            Cifra::Aes128 => {
                let iv = iv_de(num);
                cifrado::aes_cifrar(&cifrado::clave_de_objeto(&self.clave, r, true), iv, datos)
            }
            Cifra::Aes256 => cifrado::aes_cifrar(&self.clave, iv_de(num), datos),
        }
    }
}

fn iv_de(num: u32) -> [u8; 16] {
    let mut iv = [0u8; 16];
    for (i, b) in iv.iter_mut().enumerate() {
        *b = (num as u8).wrapping_mul(31).wrapping_add(i as u8 * 7);
    }
    iv
}

fn escribir_v(v: &V, o: &mut Vec<u8>, cif: Option<(&Clave, u32)>) {
    match v {
        V::N(x) => o.extend_from_slice(x.to_string().as_bytes()),
        V::F(x) => o.extend_from_slice(format!("{x:.4}").as_bytes()),
        V::B(b) => o.extend_from_slice(if *b { b"true" } else { b"false" }),
        V::Nulo => o.extend_from_slice(b"null"),
        V::S(b) => {
            let b = match cif {
                Some((c, num)) => c.cifrar(num, b),
                None => b.clone(),
            };
            o.push(b'<');
            for x in b {
                o.extend_from_slice(format!("{x:02X}").as_bytes());
            }
            o.push(b'>');
        }
        V::Nm(n) => {
            o.push(b'/');
            o.extend_from_slice(n.as_bytes());
        }
        V::A(l) => {
            o.push(b'[');
            for (i, x) in l.iter().enumerate() {
                if i > 0 {
                    o.push(b' ');
                }
                escribir_v(x, o, cif);
            }
            o.push(b']');
        }
        V::D(l) => {
            o.extend_from_slice(b"<<");
            for (k, x) in l {
                o.push(b'/');
                o.extend_from_slice(k.as_bytes());
                o.push(b' ');
                escribir_v(x, o, cif);
                o.push(b' ');
            }
            o.extend_from_slice(b">>");
        }
        V::R(n) => o.extend_from_slice(format!("{n} 0 R").as_bytes()),
    }
}

pub fn zlib(b: &[u8]) -> Vec<u8> {
    miniz_oxide::deflate::compress_to_vec_zlib(b, 6)
}

impl Escritor {
    pub fn nuevo() -> Escritor {
        Escritor { objs: vec![None], raiz: 0, info: None }
    }

    pub fn reservar(&mut self) -> u32 {
        self.objs.push(None);
        (self.objs.len() - 1) as u32
    }

    pub fn poner(&mut self, num: u32, v: V) {
        self.objs[num as usize] = Some(Cuerpo::Valor(v));
    }

    pub fn obj(&mut self, v: V) -> u32 {
        let k = self.reservar();
        self.poner(k, v);
        k
    }

    pub fn flujo(&mut self, dicc: Vec<(&str, V)>, datos: &[u8]) -> u32 {
        let k = self.reservar();
        self.objs[k as usize] = Some(Cuerpo::Flujo(dicc.into_iter().map(|(a, b)| (a.to_string(), b)).collect(), datos.to_vec()));
        k
    }

    fn clave(&self, op: &Opciones) -> Option<(Clave, V)> {
        let (m, u, o) = op.cifrado.clone()?;
        let (u, o) = (u.as_bytes().to_vec(), o.as_bytes().to_vec());
        let p: i32 = -44;
        match m {
            Cifra::Rc4_40 | Cifra::Rc4_128 | Cifra::Aes128 => {
                let (v, r, largo) = match m {
                    Cifra::Rc4_40 => (1, 2, 5),
                    Cifra::Rc4_128 => (2, 3, 16),
                    _ => (4, 4, 16),
                };
                let ov = cifrado::valor_o_r4(&o, &u, r, largo);
                let k = cifrado::clave_r4(&u, &ov, p, ID0, r, largo, true);
                let uv = cifrado::valor_u_r4(&k, ID0, r);
                let mut e = vec![
                    ("Filter".to_string(), nm("Standard")),
                    ("V".to_string(), n(v)),
                    ("R".to_string(), n(r)),
                    ("Length".to_string(), n(largo as i64 * 8)),
                    ("O".to_string(), V::S(ov)),
                    ("U".to_string(), V::S(uv)),
                    ("P".to_string(), n(p as i64)),
                ];
                if m == Cifra::Aes128 {
                    e.push(("CF".to_string(), d(vec![("StdCF", d(vec![("CFM", nm("AESV2")), ("Length", n(16)), ("AuthEvent", nm("DocOpen"))]))])));
                    e.push(("StmF".to_string(), nm("StdCF")));
                    e.push(("StrF".to_string(), nm("StdCF")));
                }
                Some((Clave { metodo: m, clave: k }, V::D(e)))
            }
            Cifra::Aes256 => {
                let k: [u8; 32] = std::array::from_fn(|i| (i as u8).wrapping_mul(13).wrapping_add(5));
                let sales = [[1u8; 8], [2u8; 8], [3u8; 8], [4u8; 8]];
                let (ov, uv, oe, ue) = cifrado::valores_r6(&u, &o, &k, sales);
                let e = vec![
                    ("Filter".to_string(), nm("Standard")),
                    ("V".to_string(), n(5)),
                    ("R".to_string(), n(6)),
                    ("Length".to_string(), n(256)),
                    ("O".to_string(), V::S(ov)),
                    ("U".to_string(), V::S(uv)),
                    ("OE".to_string(), V::S(oe)),
                    ("UE".to_string(), V::S(ue)),
                    ("Perms".to_string(), V::S(vec![0; 16])),
                    ("P".to_string(), n(p as i64)),
                    ("CF".to_string(), d(vec![("StdCF", d(vec![("CFM", nm("AESV3")), ("Length", n(32)), ("AuthEvent", nm("DocOpen"))]))])),
                    ("StmF".to_string(), nm("StdCF")),
                    ("StrF".to_string(), nm("StdCF")),
                ];
                Some((Clave { metodo: m, clave: k.to_vec() }, V::D(e)))
            }
        }
    }

    /// Escribe el archivo entero.
    pub fn escribir(&self, op: &Opciones) -> Vec<u8> {
        let mut out = b"%PDF-1.7\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let clave = self.clave(op);
        let mut total = self.objs.len() as u32;
        let encrypt_num = clave.as_ref().map(|_| {
            total += 1;
            total - 1
        });
        let mut ofs: Vec<(u32, usize)> = Vec::new();
        let mut empaquetados: Vec<(u32, u32, u32)> = Vec::new(); // (num, paquete, idx)
        let mut cuerpo_paquete = Vec::new();
        let mut cabeza_paquete = String::new();
        let mut en_paquete: Vec<u32> = Vec::new();
        for (num, c) in self.objs.iter().enumerate() {
            let num = num as u32;
            let Some(c) = c else { continue };
            match c {
                Cuerpo::Valor(v) if op.paquetes && clave.is_none() => {
                    let _ = write!(cabeza_paquete, "{} {} ", num, cuerpo_paquete.len());
                    escribir_v(v, &mut cuerpo_paquete, None);
                    cuerpo_paquete.push(b'\n');
                    en_paquete.push(num);
                }
                Cuerpo::Valor(v) => {
                    ofs.push((num, out.len()));
                    out.extend_from_slice(format!("{num} 0 obj\n").as_bytes());
                    escribir_v(v, &mut out, clave.as_ref().map(|(c, _)| (c, num)));
                    out.extend_from_slice(b"\nendobj\n");
                }
                Cuerpo::Flujo(dicc, datos) => {
                    let mut datos = datos.clone();
                    let mut dicc = dicc.clone();
                    if op.comprimir && !dicc.iter().any(|(k, _)| k == "Filter") {
                        datos = zlib(&datos);
                        dicc.push(("Filter".into(), nm("FlateDecode")));
                    }
                    if let Some((c, _)) = &clave {
                        datos = c.cifrar(num, &datos);
                    }
                    dicc.retain(|(k, _)| k != "Length");
                    dicc.push(("Length".into(), n(datos.len() as i64)));
                    ofs.push((num, out.len()));
                    out.extend_from_slice(format!("{num} 0 obj\n").as_bytes());
                    escribir_v(&V::D(dicc), &mut out, clave.as_ref().map(|(c, _)| (c, num)));
                    out.extend_from_slice(b"\nstream\n");
                    out.extend_from_slice(&datos);
                    out.extend_from_slice(b"\nendstream\nendobj\n");
                }
            }
        }
        if !en_paquete.is_empty() {
            let pnum = total;
            total += 1;
            let mut datos = cabeza_paquete.into_bytes();
            let primero = datos.len();
            datos.extend_from_slice(&cuerpo_paquete);
            let z = zlib(&datos);
            ofs.push((pnum, out.len()));
            out.extend_from_slice(
                format!("{pnum} 0 obj\n<</Type/ObjStm/N {}/First {}/Filter/FlateDecode/Length {}>>\nstream\n", en_paquete.len(), primero, z.len()).as_bytes(),
            );
            out.extend_from_slice(&z);
            out.extend_from_slice(b"\nendstream\nendobj\n");
            for (i, n) in en_paquete.iter().enumerate() {
                empaquetados.push((*n, pnum, i as u32));
            }
        }
        if let (Some(e), Some((_, dicc))) = (encrypt_num, &clave) {
            ofs.push((e, out.len()));
            out.extend_from_slice(format!("{e} 0 obj\n").as_bytes());
            escribir_v(dicc, &mut out, None);
            out.extend_from_slice(b"\nendobj\n");
        }
        let mut trailer = vec![("Size".to_string(), n(total as i64 + 1)), ("Root".to_string(), r(self.raiz))];
        if let Some(i) = self.info {
            trailer.push(("Info".into(), r(i)));
        }
        trailer.push(("ID".into(), a(vec![V::S(ID0.to_vec()), V::S(ID0.to_vec())])));
        if let Some(e) = encrypt_num {
            trailer.push(("Encrypt".into(), r(e)));
        }
        escribir_xref(&mut out, &ofs, &empaquetados, total, trailer, op.xref_flujo || op.paquetes, None);
        out
    }
}

/// La tabla (clásica o flujo) y el trailer. `prev`: la sección anterior (para una actualización incremental).
pub fn escribir_xref(out: &mut Vec<u8>, ofs: &[(u32, usize)], paq: &[(u32, u32, u32)], total: u32, mut trailer: Vec<(String, V)>, flujo: bool, prev: Option<usize>) {
    if let Some(p) = prev {
        trailer.push(("Prev".into(), n(p as i64)));
    }
    let inicio = out.len();
    if flujo {
        let xnum = total;
        let mut filas: Vec<(u32, [u8; 7])> = Vec::new();
        for &(num, o) in ofs {
            let mut f = [0u8; 7];
            f[0] = 1;
            f[1..5].copy_from_slice(&(o as u32).to_be_bytes());
            filas.push((num, f));
        }
        for &(num, p, i) in paq {
            let mut f = [0u8; 7];
            f[0] = 2;
            f[1..5].copy_from_slice(&p.to_be_bytes());
            f[5..7].copy_from_slice(&(i as u16).to_be_bytes());
            filas.push((num, f));
        }
        let mut f = [0u8; 7];
        f[0] = 1;
        f[1..5].copy_from_slice(&(inicio as u32).to_be_bytes());
        filas.push((xnum, f));
        filas.sort_by_key(|x| x.0);
        // Índice por tramos seguidos.
        let mut index = Vec::new();
        let mut datos = Vec::new();
        let mut k = 0;
        while k < filas.len() {
            let ini = filas[k].0;
            let mut j = k;
            while j + 1 < filas.len() && filas[j + 1].0 == filas[j].0 + 1 {
                j += 1;
            }
            index.push(n(ini as i64));
            index.push(n((j - k + 1) as i64));
            for f in &filas[k..=j] {
                datos.extend_from_slice(&f.1);
            }
            k = j + 1;
        }
        // Con predictor PNG «arriba», como hacen muchos escritores.
        let mut pred = Vec::new();
        let mut previa = [0u8; 7];
        for fila in datos.chunks(7) {
            pred.push(2);
            for i in 0..7 {
                pred.push(fila[i].wrapping_sub(previa[i]));
            }
            previa.copy_from_slice(fila);
        }
        let z = zlib(&pred);
        trailer.retain(|(k, _)| k != "Size");
        let mut dicc = vec![
            ("Type".to_string(), nm("XRef")),
            ("Size".to_string(), n(xnum as i64 + 1)),
            ("W".to_string(), a(vec![n(1), n(4), n(2)])),
            ("Index".to_string(), V::A(index)),
            ("Filter".to_string(), nm("FlateDecode")),
            ("DecodeParms".to_string(), d(vec![("Predictor", n(12)), ("Columns", n(7))])),
            ("Length".to_string(), n(z.len() as i64)),
        ];
        dicc.extend(trailer);
        out.extend_from_slice(format!("{xnum} 0 obj\n").as_bytes());
        escribir_v(&V::D(dicc), out, None);
        out.extend_from_slice(b"\nstream\n");
        out.extend_from_slice(&z);
        out.extend_from_slice(b"\nendstream\nendobj\n");
    } else {
        out.extend_from_slice(b"xref\n");
        let mut lista: Vec<(u32, usize)> = ofs.to_vec();
        lista.sort();
        if prev.is_none() {
            out.extend_from_slice(b"0 1\n0000000000 65535 f\r\n");
        }
        let mut k = 0;
        while k < lista.len() {
            let ini = lista[k].0;
            let mut j = k;
            while j + 1 < lista.len() && lista[j + 1].0 == lista[j].0 + 1 {
                j += 1;
            }
            out.extend_from_slice(format!("{} {}\n", ini, j - k + 1).as_bytes());
            for &(_, o) in &lista[k..=j] {
                out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
            }
            k = j + 1;
        }
        out.extend_from_slice(b"trailer\n");
        escribir_v(&V::D(trailer), out, None);
        out.push(b'\n');
    }
    out.extend_from_slice(format!("startxref\n{inicio}\n%%EOF\n").as_bytes());
}

/// Una cadena de texto para el contenido: `(...)` con escapes.
pub fn lit(b: &[u8]) -> String {
    let mut s = String::from("(");
    for &c in b {
        match c {
            b'(' | b')' | b'\\' => {
                s.push('\\');
                s.push(c as char);
            }
            32..=126 => s.push(c as char),
            _ => {
                let _ = write!(s, "\\{c:03o}");
            }
        }
    }
    s.push(')');
    s
}

/// Un documento sencillo: páginas con el contenido dado, Helvetica WinAnsi como /F1.
pub fn sencillo(paginas: &[String], op: &Opciones) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let raiz_paginas = w.reservar();
    let mut kids = Vec::new();
    for c in paginas {
        let cont = w.flujo(vec![], c.as_bytes());
        let p = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz_paginas)), ("Contents", r(cont))]));
        kids.push(r(p));
    }
    let res = d(vec![("Font", d(vec![("F1", r(f1))]))]);
    w.poner(
        raiz_paginas,
        d(vec![("Type", nm("Pages")), ("Kids", a(kids)), ("Count", n(paginas.len() as i64)), ("MediaBox", rect(0.0, 0.0, 612.0, 792.0)), ("Resources", res)]),
    );
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz_paginas))]));
    w.escribir(op)
}

/// Contenido de una línea de texto con /F1 en (x, y).
pub fn linea(x: f64, y: f64, tam: f64, texto: &[u8]) -> String {
    format!("BT /F1 {tam} Tf {x} {y} Td {} Tj ET\n", lit(texto))
}

/// Un generador pseudoaleatorio determinista (xorshift).
pub struct Azar(pub u64);
impl Azar {
    pub fn sig(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        x
    }
    pub fn hasta(&mut self, n: usize) -> usize {
        (self.sig() % n.max(1) as u64) as usize
    }
}

pub const PALABRAS: &[&str] = &[
    "obra", "plano", "estructura", "cimiento", "columna", "viga", "losa", "muro", "acero", "concreto", "presupuesto", "partida",
    "metrado", "ventana", "puerta", "escalera", "techo", "drenaje", "tubería", "eléctrico", "sanitario", "proyecto", "memoria",
    "cálculo", "diseño", "norma", "carga", "sismo", "zapata", "encofrado",
];

/// **Un documento largo**: `n` páginas con un árbol de `/Pages` de diez en diez (lo heredado en la raíz), cada una
/// con `renglones` renglones de palabras inventadas. En la página `marca.0` va la frase `marca.1`.
pub fn grande(total: usize, renglones: usize, marca: (usize, &str), op: &Opciones) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let mut az = Azar(0x9E3779B97F4A7C15);
    let mut hojas = Vec::with_capacity(total);
    for i in 0..total {
        let mut c = String::new();
        c += &linea(72.0, 760.0, 14.0, &lat1(&format!("Hoja {} de {}", i + 1, total)));
        for k in 0..renglones {
            let mut t = String::new();
            for _ in 0..9 {
                t.push_str(PALABRAS[az.hasta(PALABRAS.len())]);
                t.push(' ');
            }
            if i == marca.0 && k == renglones / 2 {
                t = format!("{} {}", t.trim_end(), marca.1);
            }
            c += &linea(72.0, 730.0 - 14.0 * k as f64, 10.0, &lat1(t.trim_end()));
        }
        let cont = w.flujo(vec![], c.as_bytes());
        hojas.push(cont);
    }
    // Árbol de diez en diez.
    let mut nivel: Vec<(u32, usize)> = Vec::new(); // (objeto, páginas debajo)
    let mut paginas_obj = Vec::new();
    for &cont in &hojas {
        let p = w.reservar();
        paginas_obj.push((p, cont));
        nivel.push((p, 1));
    }
    let mut padres_de: std::collections::HashMap<u32, u32> = std::collections::HashMap::new();
    while nivel.len() > 1 {
        let mut sig = Vec::new();
        for grupo in nivel.chunks(10) {
            let pn = w.reservar();
            let cuenta: usize = grupo.iter().map(|g| g.1).sum();
            for g in grupo {
                padres_de.insert(g.0, pn);
            }
            w.poner(pn, d(vec![("Type", nm("Pages")), ("Kids", a(grupo.iter().map(|g| r(g.0)).collect())), ("Count", n(cuenta as i64))]));
            sig.push((pn, cuenta));
        }
        nivel = sig;
    }
    let raiz = nivel[0].0;
    for (p, cont) in paginas_obj {
        let padre = padres_de.get(&p).copied().unwrap_or(raiz);
        w.poner(p, d(vec![("Type", nm("Page")), ("Parent", r(padre)), ("Contents", r(cont))]));
    }
    // Lo heredado, en la raíz.
    if let Some(Cuerpo::Valor(V::D(v))) = &mut w.objs[raiz as usize] {
        v.push(("MediaBox".into(), rect(0.0, 0.0, 595.0, 842.0)));
        v.push(("Resources".into(), d(vec![("Font", d(vec![("F1", r(f1))]))])));
    }
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(op)
}
