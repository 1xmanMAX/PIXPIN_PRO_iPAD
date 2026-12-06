//! **Las funciones de PDF** (ISO 32000-1, 7.10): muestreadas (tipo 0), exponenciales (2), cosidas (3) y de
//! calculadora PostScript (4). Las usan los sombreados, las transformaciones de tinta de Separation/DeviceN y las
//! funciones de transferencia de las máscaras suaves.

use crate::documento::Documento;
use crate::lexico::{Lexico, Tok};
use crate::objeto::Obj;

const MAX_PROF: usize = 8;

/// `x` entre `a` y `b` (en cualquier orden), sin pánico aunque los límites vengan al revés o no sean números.
pub fn fijar(x: f64, a: f64, b: f64) -> f64 {
    let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
    if !(lo.is_finite() && hi.is_finite()) {
        return if x.is_finite() { x } else { 0.0 };
    }
    if x.is_nan() {
        return lo;
    }
    x.max(lo).min(hi)
}

trait Fijar {
    fn pipe_fijar(self, a: f64, b: f64) -> f64;
}

impl Fijar for f64 {
    fn pipe_fijar(self, a: f64, b: f64) -> f64 {
        fijar(self, a, b)
    }
}

#[derive(Debug, Clone)]
pub enum Funcion {
    Muestreada { dominio: Vec<[f64; 2]>, rango: Vec<[f64; 2]>, tam: Vec<usize>, codif: Vec<[f64; 2]>, decod: Vec<[f64; 2]>, muestras: Vec<f32> },
    Exponencial { dominio: [f64; 2], c0: Vec<f64>, c1: Vec<f64>, n: f64, rango: Option<Vec<[f64; 2]>> },
    Cosida { dominio: [f64; 2], partes: Vec<Funcion>, limites: Vec<f64>, codif: Vec<[f64; 2]>, rango: Option<Vec<[f64; 2]>> },
    Calculadora { dominio: Vec<[f64; 2]>, rango: Vec<[f64; 2]>, prog: Vec<Op> },
    /// Una lista de funciones de una entrada, una por salida.
    Varias(Vec<Funcion>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Op {
    Num(f64),
    Oper(u8),
    /// `{ ... } if` y `{ ... } { ... } ifelse`: las posiciones del bloque «sí», del «no» y del final.
    Si { si: usize, no: usize, fin: usize },
}

fn pares(o: Option<&Obj>, doc: &Documento) -> Vec<[f64; 2]> {
    let Some(o) = o else { return Vec::new() };
    let v = doc.resolver(o);
    let l: Vec<f64> = v.como_lista().unwrap_or(&[]).iter().map(|x| doc.resolver(x).como_num().unwrap_or(0.0)).collect();
    l.chunks(2).filter(|c| c.len() == 2).map(|c| [c[0], c[1]]).collect()
}

fn nums(o: Option<&Obj>, doc: &Documento) -> Option<Vec<f64>> {
    let v = doc.resolver(o?);
    Some(v.como_lista()?.iter().map(|x| doc.resolver(x).como_num().unwrap_or(0.0)).collect())
}

impl Funcion {
    pub fn leer(doc: &Documento, o: &Obj) -> Option<Funcion> {
        Self::leer_prof(doc, o, 0)
    }

    fn leer_prof(doc: &Documento, o: &Obj, prof: usize) -> Option<Funcion> {
        if prof > MAX_PROF {
            return None;
        }
        let v = doc.resolver(o);
        if let Some(l) = v.como_lista() {
            let fs: Option<Vec<Funcion>> = l.iter().map(|x| Self::leer_prof(doc, x, prof + 1)).collect();
            return fs.map(Funcion::Varias);
        }
        let d = v.como_dicc()?;
        let tipo = d.get(b"FunctionType").and_then(|x| doc.resolver(x).como_entero())?;
        let dominio = pares(d.get(b"Domain"), doc);
        let rango = pares(d.get(b"Range"), doc);
        match tipo {
            0 => {
                let f = v.como_flujo()?;
                let tam: Vec<usize> = nums(d.get(b"Size"), doc)?.iter().map(|x| x.max(1.0) as usize).collect();
                if tam.is_empty() || dominio.len() != tam.len() || rango.is_empty() {
                    return None;
                }
                let total: usize = tam.iter().try_fold(1usize, |a, &b| a.checked_mul(b))?;
                let n = rango.len();
                if total.checked_mul(n)? > 4_000_000 {
                    return None;
                }
                let bps = d.get(b"BitsPerSample").and_then(|x| doc.resolver(x).como_entero()).unwrap_or(8) as u32;
                if ![1, 2, 4, 8, 12, 16, 24, 32].contains(&bps) {
                    return None;
                }
                let datos = doc.datos_flujo(f).ok()?.datos;
                let mut codif = pares(d.get(b"Encode"), doc);
                if codif.len() != tam.len() {
                    codif = tam.iter().map(|&s| [0.0, (s - 1) as f64]).collect();
                }
                let mut decod = pares(d.get(b"Decode"), doc);
                if decod.len() != n {
                    decod = rango.clone();
                }
                let maxv = ((1u64 << bps) - 1) as f64;
                let mut muestras = Vec::with_capacity(total * n);
                let mut bit = 0usize;
                for _ in 0..total * n {
                    let mut x = 0u64;
                    for _ in 0..bps {
                        let byte = datos.get(bit / 8).copied().unwrap_or(0);
                        x = (x << 1) | ((byte >> (7 - bit % 8)) & 1) as u64;
                        bit += 1;
                    }
                    muestras.push((x as f64 / maxv) as f32);
                }
                Some(Funcion::Muestreada { dominio, rango, tam, codif, decod, muestras })
            }
            2 => {
                let c0 = nums(d.get(b"C0"), doc).unwrap_or_else(|| vec![0.0]);
                let c1 = nums(d.get(b"C1"), doc).unwrap_or_else(|| vec![1.0]);
                let n = d.get(b"N").and_then(|x| doc.resolver(x).como_num()).unwrap_or(1.0);
                let dom = dominio.first().copied().unwrap_or([0.0, 1.0]);
                Some(Funcion::Exponencial { dominio: dom, c0, c1, n, rango: (!rango.is_empty()).then_some(rango) })
            }
            3 => {
                let fs = doc.resolver(d.get(b"Functions")?);
                let partes: Option<Vec<Funcion>> = fs.como_lista()?.iter().map(|x| Self::leer_prof(doc, x, prof + 1)).collect();
                let partes = partes?;
                let limites = nums(d.get(b"Bounds"), doc).unwrap_or_default();
                let codif = pares(d.get(b"Encode"), doc);
                if partes.is_empty() || limites.len() + 1 != partes.len() {
                    return None;
                }
                let dom = dominio.first().copied().unwrap_or([0.0, 1.0]);
                Some(Funcion::Cosida { dominio: dom, partes, limites, codif, rango: (!rango.is_empty()).then_some(rango) })
            }
            4 => {
                let f = v.como_flujo()?;
                let datos = doc.datos_flujo(f).ok()?.datos;
                let prog = compilar(&datos)?;
                Some(Funcion::Calculadora { dominio, rango, prog })
            }
            _ => None,
        }
    }

    /// Cuántas salidas da (para saber cuántos componentes de color salen).
    pub fn salidas(&self) -> usize {
        match self {
            Funcion::Muestreada { rango, .. } | Funcion::Calculadora { rango, .. } => rango.len(),
            Funcion::Exponencial { c0, .. } => c0.len(),
            Funcion::Cosida { partes, .. } => partes.first().map(|p| p.salidas()).unwrap_or(0),
            Funcion::Varias(v) => v.len(),
        }
    }

    pub fn evaluar(&self, x: &[f64], out: &mut Vec<f64>) {
        out.clear();
        self.eval_en(x, out, 0);
    }

    fn eval_en(&self, x: &[f64], out: &mut Vec<f64>, prof: usize) {
        if prof > MAX_PROF {
            return;
        }
        match self {
            Funcion::Varias(fs) => {
                let mut t = Vec::new();
                for f in fs {
                    t.clear();
                    f.eval_en(x, &mut t, prof + 1);
                    out.push(t.first().copied().unwrap_or(0.0));
                }
            }
            Funcion::Exponencial { dominio, c0, c1, n, rango } => {
                let x = x.first().copied().unwrap_or(0.0).pipe_fijar(dominio[0], dominio[1]);
                let p = if *n == 1.0 { x } else { x.max(0.0).powf(*n) };
                for i in 0..c0.len().max(c1.len()) {
                    let a = c0.get(i).copied().unwrap_or(0.0);
                    let b = c1.get(i).copied().unwrap_or(1.0);
                    let mut y = a + p * (b - a);
                    if let Some(r) = rango.as_ref().and_then(|r| r.get(i)) {
                        y = fijar(y, r[0], r[1]);
                    }
                    out.push(y);
                }
            }
            Funcion::Cosida { dominio, partes, limites, codif, rango } => {
                let x = x.first().copied().unwrap_or(0.0).pipe_fijar(dominio[0], dominio[1]);
                let k = limites.iter().position(|&b| x < b).unwrap_or(limites.len());
                let a = if k == 0 { dominio[0] } else { limites[k - 1] };
                let b = if k == limites.len() { dominio[1] } else { limites[k] };
                let e = codif.get(k).copied().unwrap_or([0.0, 1.0]);
                let xe = if (b - a).abs() < 1e-12 { e[0] } else { e[0] + (x - a) * (e[1] - e[0]) / (b - a) };
                partes[k].eval_en(&[xe], out, prof + 1);
                if let Some(r) = rango {
                    for (y, r) in out.iter_mut().zip(r) {
                        *y = fijar(*y, r[0], r[1]);
                    }
                }
            }
            Funcion::Muestreada { dominio, rango, tam, codif, decod, muestras } => {
                let m = tam.len();
                let n = rango.len();
                // Posición (real) en la rejilla de muestras de cada entrada.
                let mut pos = [0f64; 8];
                for i in 0..m.min(8) {
                    let d = dominio[i];
                    let xi = x.get(i).copied().unwrap_or(0.0).pipe_fijar(d[0], d[1]);
                    let e = codif[i];
                    let v = if (d[1] - d[0]).abs() < 1e-12 { e[0] } else { e[0] + (xi - d[0]) * (e[1] - e[0]) / (d[1] - d[0]) };
                    pos[i] = v.clamp(0.0, (tam[i] - 1) as f64);
                }
                // Interpolación multilineal (2^m esquinas, con m ≤ 8).
                let m = m.min(8);
                let mut acc = [0f64; 32];
                for esquina in 0..(1usize << m) {
                    let mut peso = 1.0;
                    let mut idx = 0usize;
                    let mut paso = 1usize;
                    for i in 0..m {
                        let base = pos[i].floor() as usize;
                        let fr = pos[i] - base as f64;
                        let arriba = esquina >> i & 1 == 1;
                        let j = if arriba { (base + 1).min(tam[i] - 1) } else { base };
                        peso *= if arriba { fr } else { 1.0 - fr };
                        idx += j * paso;
                        paso *= tam[i];
                    }
                    if peso == 0.0 {
                        continue;
                    }
                    for k in 0..n.min(32) {
                        acc[k] += peso * muestras.get(idx * n + k).copied().unwrap_or(0.0) as f64;
                    }
                }
                for k in 0..n.min(32) {
                    let dd = decod[k];
                    let y = dd[0] + acc[k] * (dd[1] - dd[0]);
                    out.push(fijar(y, rango[k][0], rango[k][1]));
                }
            }
            Funcion::Calculadora { dominio, rango, prog } => {
                let mut pila: Vec<f64> = Vec::with_capacity(16);
                for (i, &v) in x.iter().enumerate() {
                    let d = dominio.get(i).copied().unwrap_or([f64::MIN, f64::MAX]);
                    pila.push(fijar(v, d[0], d[1]));
                }
                ejecutar(prog, 0, prog.len(), &mut pila, 0);
                let n = rango.len();
                let ini = pila.len().saturating_sub(n);
                for k in 0..n {
                    let y = pila.get(ini + k).copied().unwrap_or(0.0);
                    out.push(if y.is_finite() { fijar(y, rango[k][0], rango[k][1]) } else { rango[k][0] });
                }
            }
        }
    }
}

// Los operadores de la calculadora (7.10.5.2), con un código de un byte.
const OPS: &[&[u8]] = &[
    b"abs", b"add", b"atan", b"ceiling", b"cos", b"cvi", b"cvr", b"div", b"exp", b"floor", b"idiv", b"ln", b"log", b"mod",
    b"mul", b"neg", b"round", b"sin", b"sqrt", b"sub", b"truncate", b"and", b"bitshift", b"eq", b"false", b"ge", b"gt",
    b"le", b"lt", b"ne", b"not", b"or", b"true", b"xor", b"copy", b"dup", b"exch", b"index", b"pop", b"roll",
];

fn codigo(n: &[u8]) -> Option<u8> {
    OPS.iter().position(|o| *o == n).map(|p| p as u8)
}

/// Compila `{ ... }` a una lista plana con los `if`/`ifelse` resueltos a saltos.
pub fn compilar(datos: &[u8]) -> Option<Vec<Op>> {
    let mut l = Lexico::contenido(datos);
    // Hasta la primera llave.
    let ini = memchr::memchr(b'{', datos)?;
    l.pos = ini + 1;
    let mut prog = Vec::new();
    bloque(&mut l, &mut prog, 0)?;
    Some(prog)
}

/// Lee un bloque hasta su `}` (ya pasada la `{`).
fn bloque(l: &mut Lexico, prog: &mut Vec<Op>, prof: usize) -> Option<()> {
    if prof > 64 || prog.len() > 100_000 {
        return None;
    }
    // Los bloques `{...}` pendientes de un if/ifelse: (inicio, fin) dentro de prog.
    let mut pendientes: Vec<(usize, usize)> = Vec::new();
    loop {
        l.saltar();
        let c = *l.b.get(l.pos)?;
        if c == b'}' {
            l.pos += 1;
            return Some(());
        }
        if c == b'{' {
            l.pos += 1;
            // Un hueco para el salto; el bloque va detrás.
            let hueco = prog.len();
            prog.push(Op::Si { si: 0, no: 0, fin: 0 });
            let ini = prog.len();
            bloque(l, prog, prof + 1)?;
            let fin = prog.len();
            // Se marca como «bloque suelto»: si=ini, fin=fin. Se resuelve con if/ifelse.
            prog[hueco] = Op::Si { si: ini, no: usize::MAX, fin };
            pendientes.push((hueco, fin));
            continue;
        }
        match l.token()? {
            Tok::Obj(o) => {
                if let Some(v) = o.como_num() {
                    prog.push(Op::Num(v));
                } else if let Some(b) = o.como_bool() {
                    prog.push(Op::Num(if b { 1.0 } else { 0.0 }));
                }
            }
            Tok::Op(b"if") => {
                // { a } if: el bloque ya está; su hueco salta al final si la condición es falsa.
                let (h, fin) = pendientes.pop()?;
                if let Op::Si { si, .. } = prog[h] {
                    prog[h] = Op::Si { si, no: fin, fin };
                }
            }
            Tok::Op(b"ifelse") => {
                let (h2, fin2) = pendientes.pop()?;
                let (h1, _fin1) = pendientes.pop()?;
                let (si1, fin1) = match prog[h1] {
                    Op::Si { si, fin, .. } => (si, fin),
                    _ => return None,
                };
                let si2 = match prog[h2] {
                    Op::Si { si, .. } => si,
                    _ => return None,
                };
                // h1: si es cierto, de si1 a fin1 y luego a fin2; si no, de si2 a fin2. h2 se queda como un no-op.
                prog[h1] = Op::Si { si: si1, no: si2, fin: fin2 };
                prog[h2] = Op::Si { si: usize::MAX, no: usize::MAX, fin: fin2 };
                let _ = fin1;
            }
            Tok::Op(o) => {
                if let Some(c) = codigo(o) {
                    prog.push(Op::Oper(c));
                }
            }
        }
    }
}

fn ejecutar(prog: &[Op], ini: usize, fin: usize, p: &mut Vec<f64>, prof: usize) {
    if prof > 64 {
        return;
    }
    let mut i = ini;
    let mut pasos = 0usize;
    while i < fin && i < prog.len() {
        pasos += 1;
        if pasos > 200_000 || p.len() > 1000 {
            return;
        }
        match &prog[i] {
            Op::Num(v) => p.push(*v),
            Op::Si { si, no, fin: f } => {
                if *si == usize::MAX {
                    // El segundo bloque de un ifelse, ya ejecutado (o no) por el primero.
                    i = *f;
                    continue;
                }
                if *no == usize::MAX {
                    // Bloque sin if: se salta.
                    i = *f;
                    continue;
                }
                let c = p.pop().unwrap_or(0.0) != 0.0;
                if *no == *f {
                    // if
                    if c {
                        ejecutar(prog, *si, *f, p, prof + 1);
                    }
                    i = *f;
                    continue;
                }
                // ifelse: el primer bloque acaba donde empieza el hueco del segundo (no - 1).
                if c {
                    ejecutar(prog, *si, no - 1, p, prof + 1);
                } else {
                    let fin2 = match prog.get(no - 1) {
                        Some(Op::Si { fin, .. }) => *fin,
                        _ => *f,
                    };
                    ejecutar(prog, *no, fin2, p, prof + 1);
                }
                i = *f;
                continue;
            }
            Op::Oper(c) => oper(*c, p),
        }
        i += 1;
    }
}

fn oper(c: u8, p: &mut Vec<f64>) {
    let n = OPS[c as usize];
    let mut uno = |f: &dyn Fn(f64) -> f64| {
        let a = p.pop().unwrap_or(0.0);
        p.push(f(a));
    };
    match n {
        b"abs" => uno(&|a| a.abs()),
        b"ceiling" => uno(&|a| a.ceil()),
        b"cos" => uno(&|a| a.to_radians().cos()),
        b"sin" => uno(&|a| a.to_radians().sin()),
        b"cvi" | b"truncate" => uno(&|a| a.trunc()),
        b"cvr" => {}
        b"exp" => {
            let e = p.pop().unwrap_or(1.0);
            let b = p.pop().unwrap_or(0.0);
            p.push(b.powf(e));
        }
        b"floor" => uno(&|a| a.floor()),
        b"ln" => uno(&|a| a.ln()),
        b"log" => uno(&|a| a.log10()),
        b"neg" => uno(&|a| -a),
        b"round" => uno(&|a| (a + 0.5).floor()),
        b"sqrt" => uno(&|a| a.max(0.0).sqrt()),
        b"not" => uno(&|a| if a == 0.0 { 1.0 } else if a == 1.0 { 0.0 } else { !(a as i64) as f64 }),
        b"true" => p.push(1.0),
        b"false" => p.push(0.0),
        b"dup" => {
            let a = p.last().copied().unwrap_or(0.0);
            p.push(a);
        }
        b"pop" => {
            p.pop();
        }
        b"exch" => {
            let l = p.len();
            if l >= 2 {
                p.swap(l - 1, l - 2);
            }
        }
        b"copy" => {
            let n = p.pop().unwrap_or(0.0).max(0.0) as usize;
            let l = p.len();
            if n <= l && n < 100 {
                for k in 0..n {
                    p.push(p[l - n + k]);
                }
            }
        }
        b"index" => {
            let n = p.pop().unwrap_or(0.0).max(0.0) as usize;
            let l = p.len();
            p.push(if n < l { p[l - 1 - n] } else { 0.0 });
        }
        b"roll" => {
            let j = p.pop().unwrap_or(0.0) as i64;
            let n = p.pop().unwrap_or(0.0).max(0.0) as usize;
            let l = p.len();
            if n > 0 && n <= l {
                let s = &mut p[l - n..];
                let j = j.rem_euclid(n as i64) as usize;
                s.rotate_right(j);
            }
        }
        b"atan" => {
            let den = p.pop().unwrap_or(1.0);
            let num = p.pop().unwrap_or(0.0);
            let mut a = num.atan2(den).to_degrees();
            if a < 0.0 {
                a += 360.0;
            }
            p.push(a);
        }
        _ => {
            let b = p.pop().unwrap_or(0.0);
            let a = p.pop().unwrap_or(0.0);
            let r = match n {
                b"add" => a + b,
                b"sub" => a - b,
                b"mul" => a * b,
                b"div" => {
                    if b == 0.0 {
                        0.0
                    } else {
                        a / b
                    }
                }
                b"idiv" => {
                    if b as i64 == 0 {
                        0.0
                    } else {
                        ((a as i64) / (b as i64)) as f64
                    }
                }
                b"mod" => {
                    if b as i64 == 0 {
                        0.0
                    } else {
                        ((a as i64) % (b as i64)) as f64
                    }
                }
                b"and" => ((a as i64) & (b as i64)) as f64,
                b"or" => ((a as i64) | (b as i64)) as f64,
                b"xor" => ((a as i64) ^ (b as i64)) as f64,
                b"bitshift" => {
                    let s = b as i64;
                    if s >= 0 {
                        ((a as i64).wrapping_shl(s.min(63) as u32)) as f64
                    } else {
                        ((a as i64) >> (-s).min(63)) as f64
                    }
                }
                b"eq" => (a == b) as i32 as f64,
                b"ne" => (a != b) as i32 as f64,
                b"ge" => (a >= b) as i32 as f64,
                b"gt" => (a > b) as i32 as f64,
                b"le" => (a <= b) as i32 as f64,
                b"lt" => (a < b) as i32 as f64,
                _ => 0.0,
            };
            p.push(r);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn calc(src: &str, x: &[f64], n: usize) -> Vec<f64> {
        let prog = compilar(src.as_bytes()).unwrap();
        let f = Funcion::Calculadora { dominio: vec![[-1e9, 1e9]; x.len()], rango: vec![[-1e9, 1e9]; n], prog };
        let mut o = Vec::new();
        f.evaluar(x, &mut o);
        o
    }

    #[test]
    fn calculadora() {
        assert_eq!(calc("{ 2 mul 1 add }", &[3.0], 1), vec![7.0]);
        assert_eq!(calc("{ dup 0.5 gt { pop 1 } { pop 0 } ifelse }", &[0.7], 1), vec![1.0]);
        assert_eq!(calc("{ dup 0.5 gt { pop 1 } { pop 0 } ifelse }", &[0.2], 1), vec![0.0]);
        assert_eq!(calc("{ dup 0.5 lt { 2 mul } if }", &[0.2], 1), vec![0.4]);
        assert_eq!(calc("{ 1 exch sub 0 0 }", &[0.25], 3), vec![0.75, 0.0, 0.0]);
        assert_eq!(calc("{ 3 2 roll }", &[1.0, 2.0, 3.0], 3), vec![2.0, 3.0, 1.0]);
    }
}
