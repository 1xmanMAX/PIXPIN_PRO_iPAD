//! Los pares (codigo de grupo, valor) de un DXF, ASCII o binario, leidos
//! sobre la marcha sin copiar el fichero.

use crate::error::{Error, Resultado};

/// Un valor tal como viene.
#[derive(Debug, Clone, Copy)]
pub enum Valor<'a> {
    /// ASCII: la linea entera; binario: una cadena terminada en cero.
    Texto(&'a [u8]),
    Real(f64),
    Entero(i64),
    Binario(&'a [u8]),
}

/// Un par del fichero.
#[derive(Debug, Clone, Copy)]
pub struct Par<'a> {
    pub codigo: i32,
    pub valor: Valor<'a>,
}

/// Donde esta el primer salto de linea: de ocho en ocho bytes (un DXF
/// ASCII son millones de lineas cortas y esta busqueda es lo que mas se
/// repite al leerlo).
fn buscar_salto(b: &[u8]) -> Option<usize> {
    const UNOS: u64 = 0x0101_0101_0101_0101;
    const ALTOS: u64 = 0x8080_8080_8080_8080;
    let mut trozos = b.chunks_exact(8);
    let mut base = 0usize;
    for t in &mut trozos {
        let x = u64::from_le_bytes(t.try_into().unwrap_or([0; 8])) ^ (UNOS * b'\n' as u64);
        // Algun byte a cero (el truco de siempre: resta con acarreo).
        let cero = x.wrapping_sub(UNOS) & !x & ALTOS;
        if cero != 0 {
            return Some(base + (cero.trailing_zeros() / 8) as usize);
        }
        base += 8;
    }
    trozos
        .remainder()
        .iter()
        .position(|&c| c == b'\n')
        .map(|p| base + p)
}

/// Un entero corto en decimal (los codigos de grupo), sin pasar por texto.
fn entero_corto(t: &[u8]) -> Option<i32> {
    let (neg, d) = match t.split_first()? {
        (b'-', r) => (true, r),
        (b'+', r) => (false, r),
        _ => (false, t),
    };
    if d.is_empty() || d.len() > 9 {
        return None;
    }
    let mut n = 0i32;
    for &c in d {
        if !c.is_ascii_digit() {
            return None;
        }
        n = n * 10 + i32::from(c - b'0');
    }
    Some(if neg { -n } else { n })
}

/// 10^0..10^22: exactos en f64.
const POT10: [f64; 23] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15, 1e16,
    1e17, 1e18, 1e19, 1e20, 1e21, 1e22,
];

/// `[-+]ddd[.ddd]` sin exponente: mantisa < 2^53 y a lo sumo 22 decimales
/// es exacto (camino rapido de Clinger: un cociente de dos exactos con
/// redondeo correcto). Si no, `None` y se usa el de la biblioteca.
#[inline]
fn real_rapido(t: &[u8]) -> Option<f64> {
    let (neg, d) = match t.split_first()? {
        (b'-', r) => (true, r),
        (b'+', r) => (false, r),
        _ => (false, t),
    };
    let mut mant: u64 = 0;
    let mut cifras = 0u32;
    let mut dec = 0usize;
    let mut punto = false;
    for &c in d {
        match c {
            b'0'..=b'9' => {
                cifras += 1;
                if cifras > 19 {
                    return None;
                }
                mant = mant * 10 + u64::from(c - b'0');
                if punto {
                    dec += 1;
                }
            }
            b'.' if !punto => punto = true,
            _ => return None,
        }
    }
    if cifras == 0 || mant > (1u64 << 53) {
        return None;
    }
    let v = mant as f64 / *POT10.get(dec)?;
    Some(if neg { -v } else { v })
}

fn quitar_espacios(b: &[u8]) -> &[u8] {
    let ini = b
        .iter()
        .position(|c| !c.is_ascii_whitespace())
        .unwrap_or(b.len());
    let fin = b
        .iter()
        .rposition(|c| !c.is_ascii_whitespace())
        .map_or(ini, |p| p + 1);
    b.get(ini..fin.max(ini)).unwrap_or(&[])
}

impl<'a> Par<'a> {
    /// Como numero real (0 si no lo es).
    pub fn f(&self) -> f64 {
        match self.valor {
            Valor::Real(v) => v,
            Valor::Entero(v) => v as f64,
            Valor::Texto(t) => {
                let t = quitar_espacios(t);
                real_rapido(t)
                    .or_else(|| {
                        std::str::from_utf8(t)
                            .ok()
                            .and_then(|s| s.parse::<f64>().ok())
                    })
                    .filter(|v| v.is_finite())
                    .unwrap_or(0.0)
            }
            Valor::Binario(_) => 0.0,
        }
    }

    /// Como entero (0 si no lo es). Acepta «1.0» como 1.
    pub fn i(&self) -> i64 {
        match self.valor {
            Valor::Entero(v) => v,
            Valor::Real(v) => v as i64,
            Valor::Texto(t) => {
                let t = quitar_espacios(t);
                if let Some(n) = entero_corto(t) {
                    return n as i64;
                }
                let s = std::str::from_utf8(t).unwrap_or("");
                s.parse::<i64>()
                    .ok()
                    .or_else(|| s.parse::<f64>().ok().map(|f| f as i64))
                    .unwrap_or(0)
            }
            Valor::Binario(_) => 0,
        }
    }

    /// Los bytes de la cadena (sin el fin de linea).
    pub fn bytes(&self) -> &'a [u8] {
        match self.valor {
            Valor::Texto(t) => t,
            _ => &[],
        }
    }

    /// Como cadena (pagina de codigos o UTF-8, y escapes `\U+`).
    pub fn s(&self) -> String {
        match self.valor {
            Valor::Texto(t) => crate::texto::escapes_unicode_owned(crate::texto::de_pagina(t)),
            Valor::Real(v) => v.to_string(),
            Valor::Entero(v) => v.to_string(),
            Valor::Binario(_) => String::new(),
        }
    }

    /// Si la cadena es exactamente `t` (sin espacios alrededor).
    pub fn es(&self, t: &str) -> bool {
        quitar_espacios(self.bytes()) == t.as_bytes()
    }

    /// Los bytes de un dato binario (310...): en binario tal cual; en
    /// ASCII, el texto en hexadecimal.
    pub fn binario(&self) -> Vec<u8> {
        match self.valor {
            Valor::Binario(b) => b.to_vec(),
            Valor::Texto(t) => {
                let t = quitar_espacios(t);
                let h = |c: u8| match c {
                    b'0'..=b'9' => Some(c - b'0'),
                    b'a'..=b'f' => Some(c - b'a' + 10),
                    b'A'..=b'F' => Some(c - b'A' + 10),
                    _ => None,
                };
                t.chunks_exact(2)
                    .map_while(|p| Some(h(*p.first()?)? << 4 | h(*p.get(1)?)?))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    /// Un handle en hexadecimal.
    pub fn handle(&self) -> u64 {
        match self.valor {
            Valor::Texto(t) => std::str::from_utf8(quitar_espacios(t))
                .ok()
                .and_then(|s| u64::from_str_radix(s, 16).ok())
                .unwrap_or(0),
            Valor::Entero(v) => v as u64,
            _ => 0,
        }
    }
}

/// Que clase de valor lleva cada codigo en el DXF binario (DXF Reference,
/// «Group Code Value Types»).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Clase {
    Texto,
    Real,
    E16,
    E32,
    E64,
    Bool,
    Binario,
}

fn clase(c: i32) -> Clase {
    match c {
        10..=59 | 110..=149 | 210..=239 | 460..=469 | 1010..=1059 => Clase::Real,
        60..=79 | 170..=179 | 270..=289 | 370..=389 | 400..=409 | 1060..=1070 => Clase::E16,
        90..=99 | 420..=429 | 440..=459 | 1071 => Clase::E32,
        160..=169 => Clase::E64,
        290..=299 => Clase::Bool,
        310..=319 | 1004 => Clase::Binario,
        _ => Clase::Texto,
    }
}

/// El lector de pares.
pub struct Pares<'a> {
    datos: &'a [u8],
    pos: usize,
    binario: bool,
    /// Codigos de 1 byte (DXF binario de R12).
    codigo_corto: bool,
    linea: usize,
    devuelto: Option<Par<'a>>,
}

pub const CENTINELA: &[u8] = b"AutoCAD Binary DXF\r\n\x1a\0";

impl<'a> Pares<'a> {
    pub fn nuevo(datos: &'a [u8], binario: bool) -> Pares<'a> {
        let mut pos = 0;
        let mut codigo_corto = false;
        if binario {
            pos = CENTINELA.len();
            // R12: el primer par (0, "SECTION") lleva el codigo en un byte.
            codigo_corto = datos.get(pos) == Some(&0) && datos.get(pos + 1) == Some(&b'S');
        } else if datos.starts_with(&[0xEF, 0xBB, 0xBF]) {
            pos = 3;
        }
        Pares {
            datos,
            pos,
            binario,
            codigo_corto,
            linea: 0,
            devuelto: None,
        }
    }

    /// Para los mensajes de error.
    pub fn donde(&self) -> String {
        if self.binario {
            format!("byte {}", self.pos)
        } else {
            format!("linea {}", self.linea)
        }
    }

    /// Devuelve un par para que lo lea el siguiente `siguiente`.
    pub fn devolver(&mut self, p: Par<'a>) {
        self.devuelto = Some(p);
    }

    /// El siguiente par, o `None` al final del fichero.
    pub fn siguiente(&mut self) -> Resultado<Option<Par<'a>>> {
        if let Some(p) = self.devuelto.take() {
            return Ok(Some(p));
        }
        if self.binario {
            self.siguiente_binario()
        } else {
            self.siguiente_ascii()
        }
    }

    fn linea_ascii(&mut self) -> Option<&'a [u8]> {
        let resto = self.datos.get(self.pos..)?;
        if resto.is_empty() {
            return None;
        }
        let fin = buscar_salto(resto);
        let (linea, salto) = match fin {
            Some(f) => (resto.get(..f).unwrap_or(&[]), f + 1),
            None => (resto, resto.len()),
        };
        self.pos += salto;
        self.linea += 1;
        Some(linea.strip_suffix(b"\r").unwrap_or(linea))
    }

    /// La linea del codigo de grupo en una pasada (espacios, cifras, `\r`,
    /// `\n`), sin buscar el salto ni recortar aparte. `None`: lo raro va por
    /// el camino largo, desde donde estaba.
    #[inline]
    fn codigo_rapido(&mut self) -> Option<i32> {
        let d = self.datos;
        let mut i = self.pos;
        while matches!(d.get(i), Some(b' ' | b'\t')) {
            i += 1;
        }
        let neg = d.get(i) == Some(&b'-');
        if neg {
            i += 1;
        }
        let ini = i;
        let mut n = 0i32;
        while let Some(&c) = d.get(i) {
            if !c.is_ascii_digit() || i - ini >= 9 {
                break;
            }
            n = n * 10 + i32::from(c - b'0');
            i += 1;
        }
        if i == ini {
            return None;
        }
        while matches!(d.get(i), Some(b' ' | b'\t' | b'\r')) {
            i += 1;
        }
        match d.get(i) {
            Some(b'\n') => i += 1,
            None => {}
            _ => return None,
        }
        self.pos = i;
        self.linea += 1;
        Some(if neg { -n } else { n })
    }

    fn siguiente_ascii(&mut self) -> Resultado<Option<Par<'a>>> {
        if let Some(codigo) = self.codigo_rapido() {
            let valor = self.linea_ascii().unwrap_or(&[]);
            return Ok(Some(Par {
                codigo,
                valor: Valor::Texto(valor),
            }));
        }
        let codigo = loop {
            let Some(l) = self.linea_ascii() else {
                return Ok(None);
            };
            let t = quitar_espacios(l);
            if t.is_empty() {
                // Lineas en blanco sueltas al final o entre secciones.
                continue;
            }
            let c = entero_corto(t).ok_or_else(|| {
                Error::Corrupto(format!("codigo de grupo no valido en la {}", self.donde()))
            })?;
            break c;
        };
        let valor = self.linea_ascii().unwrap_or(&[]);
        Ok(Some(Par {
            codigo,
            valor: Valor::Texto(valor),
        }))
    }

    fn tomar(&mut self, n: usize) -> Resultado<&'a [u8]> {
        let fin = self
            .pos
            .checked_add(n)
            .ok_or(Error::Truncado("DXF binario"))?;
        let b = self
            .datos
            .get(self.pos..fin)
            .ok_or(Error::Truncado("DXF binario"))?;
        self.pos = fin;
        Ok(b)
    }

    fn siguiente_binario(&mut self) -> Resultado<Option<Par<'a>>> {
        if self.pos >= self.datos.len() {
            return Ok(None);
        }
        let codigo = if self.codigo_corto {
            let b = *self.tomar(1)?.first().unwrap_or(&0);
            if b == 255 {
                let c = self.tomar(2)?;
                i16::from_le_bytes([
                    c.first().copied().unwrap_or(0),
                    c.get(1).copied().unwrap_or(0),
                ]) as i32
            } else {
                b as i32
            }
        } else {
            let c = self.tomar(2)?;
            u16::from_le_bytes([
                c.first().copied().unwrap_or(0),
                c.get(1).copied().unwrap_or(0),
            ]) as i32
        };
        let num = |b: &[u8]| -> u64 { b.iter().rev().fold(0u64, |acc, &x| (acc << 8) | x as u64) };
        let valor = match clase(codigo) {
            Clase::Texto => {
                let resto = self.datos.get(self.pos..).unwrap_or(&[]);
                let fin = resto
                    .iter()
                    .position(|&c| c == 0)
                    .ok_or(Error::Truncado("DXF binario"))?;
                let t = resto.get(..fin).unwrap_or(&[]);
                self.pos += fin + 1;
                Valor::Texto(t)
            }
            Clase::Real => {
                let b = self.tomar(8)?;
                Valor::Real(f64::from_bits(num(b)))
            }
            Clase::E16 => Valor::Entero(num(self.tomar(2)?) as u16 as i16 as i64),
            Clase::E32 => Valor::Entero(num(self.tomar(4)?) as u32 as i32 as i64),
            Clase::E64 => Valor::Entero(num(self.tomar(8)?) as i64),
            Clase::Bool => Valor::Entero(num(self.tomar(1)?) as i64),
            Clase::Binario => {
                let n = *self.tomar(1)?.first().unwrap_or(&0) as usize;
                Valor::Binario(self.tomar(n)?)
            }
        };
        Ok(Some(Par { codigo, valor }))
    }
}

/// Si unos bytes parecen un DXF ASCII: el primer par es un codigo 0 o 999.
pub fn parece_ascii(datos: &[u8]) -> bool {
    let inicio = datos.get(..datos.len().min(4096)).unwrap_or(&[]);
    let inicio = inicio.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(inicio);
    let mut p = Pares::nuevo(inicio, false);
    match p.siguiente() {
        Ok(Some(par)) if par.codigo == 0 => par.es("SECTION"),
        Ok(Some(par)) if par.codigo == 999 => {
            matches!(p.siguiente(), Ok(Some(q)) if q.codigo == 0 && q.es("SECTION"))
        }
        _ => false,
    }
}
