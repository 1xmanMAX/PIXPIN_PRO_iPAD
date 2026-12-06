//! **La sintaxis de un PDF** (ISO 32000-1, 7.2 y 7.3): blancos, comentarios, números, cadenas literales y
//! hexadecimales, nombres, listas, diccionarios y referencias. Sirve igual para los objetos del archivo y para los
//! flujos de contenido (donde además hay operadores).
//!
//! Es tolerante como pide la práctica: números con signos de más, cadenas sin cerrar, `>>` que faltan. Nunca entra en
//! bucle (cada paso avanza o termina) y la anidación de listas y diccionarios está acotada ([PROFUNDIDAD]).

use crate::objeto::{Dicc, Obj, Ref};

/// Anidación máxima de listas y diccionarios: más que esto es un archivo hecho para tumbar al lector.
pub const PROFUNDIDAD: usize = 64;

#[inline]
pub fn es_blanco(b: u8) -> bool {
    matches!(b, 0 | 9 | 10 | 12 | 13 | 32)
}

#[inline]
pub fn es_delim(b: u8) -> bool {
    matches!(b, b'(' | b')' | b'<' | b'>' | b'[' | b']' | b'{' | b'}' | b'/' | b'%')
}

#[inline]
pub fn es_regular(b: u8) -> bool {
    !es_blanco(b) && !es_delim(b)
}

/// Un trozo de un flujo de contenido: un operando o un operador.
#[derive(Debug)]
pub enum Tok<'a> {
    Obj(Obj),
    Op(&'a [u8]),
}

pub struct Lexico<'a> {
    pub b: &'a [u8],
    pub pos: usize,
    /// Si `n g R` se lee como referencia (en los objetos del archivo sí; en el contenido de una página no).
    pub refs: bool,
}

impl<'a> Lexico<'a> {
    pub fn new(b: &'a [u8], pos: usize) -> Self {
        Lexico { b, pos: pos.min(b.len()), refs: true }
    }

    pub fn contenido(b: &'a [u8]) -> Self {
        Lexico { b, pos: 0, refs: false }
    }

    #[inline]
    pub fn fin(&self) -> bool {
        self.pos >= self.b.len()
    }

    #[inline]
    fn mira(&self) -> Option<u8> {
        self.b.get(self.pos).copied()
    }

    pub fn saltar(&mut self) {
        while let Some(c) = self.mira() {
            if es_blanco(c) {
                self.pos += 1;
            } else if c == b'%' {
                while let Some(c) = self.mira() {
                    if c == b'\n' || c == b'\r' {
                        break;
                    }
                    self.pos += 1;
                }
            } else {
                break;
            }
        }
    }

    /// Una palabra suelta (operador o `obj`, `stream`, `R`...), sin consumirla si no hay.
    pub fn palabra(&mut self) -> Option<&'a [u8]> {
        self.saltar();
        let ini = self.pos;
        while let Some(c) = self.mira() {
            if !es_regular(c) {
                break;
            }
            self.pos += 1;
        }
        if self.pos > ini {
            Some(&self.b[ini..self.pos])
        } else {
            None
        }
    }

    /// Si viene la palabra `p` (seguida de algo que no sea regular), la consume.
    pub fn espera(&mut self, p: &[u8]) -> bool {
        self.saltar();
        let fin = self.pos + p.len();
        if fin <= self.b.len() && &self.b[self.pos..fin] == p && self.b.get(fin).is_none_or(|&c| !es_regular(c)) {
            self.pos = fin;
            true
        } else {
            false
        }
    }

    /// Un entero sin signo suelto (para `n g obj` y las tablas).
    pub fn entero(&mut self) -> Option<u64> {
        self.saltar();
        let ini = self.pos;
        let mut v: u64 = 0;
        while let Some(c) = self.mira() {
            if !c.is_ascii_digit() {
                break;
            }
            v = v.checked_mul(10)?.checked_add((c - b'0') as u64)?;
            self.pos += 1;
        }
        if self.pos == ini || self.mira().is_some_and(es_regular) {
            self.pos = ini;
            None
        } else {
            Some(v)
        }
    }

    /// El siguiente objeto. `None` al final o ante algo que no es un objeto (un operador, `>>`, `]`...): en ese
    /// caso no avanza, para que quien llame decida.
    pub fn objeto(&mut self) -> Option<Obj> {
        self.objeto_en(0)
    }

    fn objeto_en(&mut self, prof: usize) -> Option<Obj> {
        self.saltar();
        let c = self.mira()?;
        match c {
            b'/' => Some(Obj::Nombre(self.nombre())),
            b'(' => Some(Obj::Cadena(self.cadena())),
            b'<' => {
                if self.b.get(self.pos + 1) == Some(&b'<') {
                    self.pos += 2;
                    Some(Obj::Dicc(self.dicc(prof + 1)))
                } else {
                    Some(Obj::Cadena(self.hex()))
                }
            }
            b'[' => {
                self.pos += 1;
                Some(self.lista(prof + 1))
            }
            b'+' | b'-' | b'.' | b'0'..=b'9' => {
                let ini = self.pos;
                let n = self.numero();
                if let (true, Obj::Entero(num)) = (self.refs, &n) {
                    // ¿`n g R`?
                    let guarda = self.pos;
                    if *num >= 0 && *num < u32::MAX as i64 && self.b[ini].is_ascii_digit() {
                        if let Some(g) = self.entero() {
                            if g <= u16::MAX as u64 && self.espera(b"R") {
                                return Some(Obj::Ref(Ref { num: *num as u32, gen: g as u16 }));
                            }
                        }
                    }
                    self.pos = guarda;
                }
                Some(n)
            }
            _ if es_regular(c) => {
                let ini = self.pos;
                let p = self.palabra()?;
                match p {
                    b"true" => Some(Obj::Bool(true)),
                    b"false" => Some(Obj::Bool(false)),
                    b"null" => Some(Obj::Nulo),
                    _ => {
                        self.pos = ini;
                        None
                    }
                }
            }
            _ => None,
        }
    }

    fn lista(&mut self, prof: usize) -> Obj {
        let mut v = Vec::new();
        if prof > PROFUNDIDAD {
            self.saltar_hasta_cierre(b'[', b']');
            return Obj::Lista(v);
        }
        loop {
            self.saltar();
            match self.mira() {
                None => break,
                Some(b']') => {
                    self.pos += 1;
                    break;
                }
                Some(b'>') if self.b.get(self.pos + 1) == Some(&b'>') => break, // lista sin cerrar dentro de un dicc
                _ => {}
            }
            match self.objeto_en(prof) {
                Some(o) => v.push(o),
                None => {
                    // Algo raro (un operador, `R` suelta, `}`): se salta una palabra o un byte.
                    if self.palabra().is_none() {
                        self.pos += 1;
                    }
                }
            }
        }
        Obj::Lista(v)
    }

    fn dicc(&mut self, prof: usize) -> Dicc {
        let mut d = Dicc::default();
        if prof > PROFUNDIDAD {
            self.saltar_hasta_cierre_dicc();
            return d;
        }
        loop {
            self.saltar();
            match self.mira() {
                None => break,
                Some(b'>') => {
                    self.pos += if self.b.get(self.pos + 1) == Some(&b'>') { 2 } else { 1 };
                    break;
                }
                Some(b'/') => {
                    let k = self.nombre();
                    self.saltar();
                    if self.mira() == Some(b'>') {
                        d.0.push((k, Obj::Nulo));
                        continue;
                    }
                    match self.objeto_en(prof) {
                        Some(v) => {
                            if !d.0.iter().any(|(kk, _)| *kk == k) {
                                d.0.push((k, v));
                            }
                        }
                        None => {
                            // Valor que no es objeto (p. ej. `stream` tras un dicc sin cerrar): se deja.
                            if self.mira().is_some_and(es_regular) {
                                let guarda = self.pos;
                                if let Some(p) = self.palabra() {
                                    if p == b"stream" || p == b"endobj" || p == b"obj" {
                                        self.pos = guarda;
                                        break;
                                    }
                                }
                            } else {
                                self.pos += 1;
                            }
                        }
                    }
                }
                Some(_) => {
                    // Basura entre claves: una palabra o un byte. Si es `stream`/`endobj`, el dicc no se cerró.
                    let guarda = self.pos;
                    match self.palabra() {
                        Some(b"stream") | Some(b"endobj") => {
                            self.pos = guarda;
                            break;
                        }
                        Some(_) => {}
                        None => {
                            if self.objeto_en(prof).is_none() {
                                self.pos += 1;
                            }
                        }
                    }
                }
            }
        }
        d
    }

    fn saltar_hasta_cierre(&mut self, abre: u8, cierra: u8) {
        let mut n = 1usize;
        while let Some(c) = self.mira() {
            self.pos += 1;
            if c == abre {
                n += 1;
            } else if c == cierra {
                n -= 1;
                if n == 0 {
                    return;
                }
            }
        }
    }

    fn saltar_hasta_cierre_dicc(&mut self) {
        let mut n = 1usize;
        while self.pos + 1 < self.b.len() {
            if self.b[self.pos] == b'<' && self.b[self.pos + 1] == b'<' {
                n += 1;
                self.pos += 2;
            } else if self.b[self.pos] == b'>' && self.b[self.pos + 1] == b'>' {
                n -= 1;
                self.pos += 2;
                if n == 0 {
                    return;
                }
            } else {
                self.pos += 1;
            }
        }
        self.pos = self.b.len();
    }

    pub fn nombre(&mut self) -> Box<[u8]> {
        self.pos += 1; // '/'
        let mut v = Vec::new();
        while let Some(c) = self.mira() {
            if !es_regular(c) {
                break;
            }
            if c == b'#' {
                let h = |x: Option<&u8>| x.and_then(|&b| (b as char).to_digit(16));
                if let (Some(a), Some(b)) = (h(self.b.get(self.pos + 1)), h(self.b.get(self.pos + 2))) {
                    v.push((a * 16 + b) as u8);
                    self.pos += 3;
                    continue;
                }
            }
            v.push(c);
            self.pos += 1;
        }
        v.into_boxed_slice()
    }

    /// Un número: entero si no lleva punto (y cabe), real si lo lleva. Tolera `--5`, `+.5`, `4.`, `1.2.3`, `-`.
    pub fn numero(&mut self) -> Obj {
        let mut neg = false;
        while let Some(c) = self.mira() {
            match c {
                b'-' => neg = !neg,
                b'+' => {}
                _ => break,
            }
            self.pos += 1;
        }
        let mut ent: i64 = 0;
        let mut desborda = false;
        let mut real = 0.0f64;
        let mut hay = false;
        while let Some(c) = self.mira() {
            if !c.is_ascii_digit() {
                break;
            }
            hay = true;
            let d = (c - b'0') as i64;
            match ent.checked_mul(10).and_then(|x| x.checked_add(d)) {
                Some(x) if !desborda => ent = x,
                _ => desborda = true,
            }
            real = real * 10.0 + d as f64;
            self.pos += 1;
        }
        let mut es_real = desborda;
        if self.mira() == Some(b'.') {
            es_real = true;
            self.pos += 1;
            let mut f = 0.1;
            while let Some(c) = self.mira() {
                if !c.is_ascii_digit() {
                    break;
                }
                hay = true;
                real += (c - b'0') as f64 * f;
                f *= 0.1;
                self.pos += 1;
            }
            // Basura numérica pegada (`1.2.3`, `5-3`): fuera.
            while let Some(c) = self.mira() {
                if c.is_ascii_digit() || c == b'.' || c == b'-' {
                    self.pos += 1;
                } else {
                    break;
                }
            }
        }
        if !hay {
            return Obj::Entero(0);
        }
        if es_real {
            Obj::Real(if neg { -real } else { real })
        } else {
            Obj::Entero(if neg { -ent } else { ent })
        }
    }

    /// Una cadena literal `( ... )` con sus escapes y paréntesis anidados (7.3.4.2).
    pub fn cadena(&mut self) -> Vec<u8> {
        self.pos += 1;
        let mut v = Vec::new();
        let mut nivel = 1usize;
        while let Some(c) = self.mira() {
            self.pos += 1;
            match c {
                b'(' => {
                    nivel += 1;
                    v.push(c);
                }
                b')' => {
                    nivel -= 1;
                    if nivel == 0 {
                        break;
                    }
                    v.push(c);
                }
                b'\r' => {
                    // Un fin de línea sin escapar es siempre `\n`.
                    if self.mira() == Some(b'\n') {
                        self.pos += 1;
                    }
                    v.push(b'\n');
                }
                b'\\' => {
                    let Some(e) = self.mira() else { break };
                    self.pos += 1;
                    match e {
                        b'n' => v.push(b'\n'),
                        b'r' => v.push(b'\r'),
                        b't' => v.push(b'\t'),
                        b'b' => v.push(8),
                        b'f' => v.push(12),
                        b'\r' => {
                            if self.mira() == Some(b'\n') {
                                self.pos += 1;
                            }
                        }
                        b'\n' => {}
                        b'0'..=b'7' => {
                            let mut x = (e - b'0') as u32;
                            for _ in 0..2 {
                                match self.mira() {
                                    Some(d @ b'0'..=b'7') => {
                                        x = x * 8 + (d - b'0') as u32;
                                        self.pos += 1;
                                    }
                                    _ => break,
                                }
                            }
                            v.push((x & 0xFF) as u8);
                        }
                        otro => v.push(otro),
                    }
                }
                _ => v.push(c),
            }
        }
        v
    }

    /// Una cadena hexadecimal `<...>`; si le falta una cifra, la última se completa con 0.
    pub fn hex(&mut self) -> Vec<u8> {
        self.pos += 1;
        let mut v = Vec::new();
        let mut alto: Option<u8> = None;
        while let Some(c) = self.mira() {
            self.pos += 1;
            if c == b'>' {
                break;
            }
            let d = match c {
                b'0'..=b'9' => c - b'0',
                b'a'..=b'f' => c - b'a' + 10,
                b'A'..=b'F' => c - b'A' + 10,
                _ => continue,
            };
            match alto.take() {
                Some(a) => v.push(a << 4 | d),
                None => alto = Some(d),
            }
        }
        if let Some(a) = alto {
            v.push(a << 4);
        }
        v
    }

    /// El siguiente trozo de un flujo de contenido (operando u operador). Lo que no se entiende (`]` suelto, `}`) se
    /// salta.
    pub fn token(&mut self) -> Option<Tok<'a>> {
        loop {
            self.saltar();
            let c = self.mira()?;
            if let Some(o) = self.objeto() {
                return Some(Tok::Obj(o));
            }
            if es_regular(c) {
                let p = self.palabra()?;
                return Some(Tok::Op(p));
            }
            self.pos += 1;
        }
    }
}

/// Busca `aguja` en `pajar` desde `desde`.
pub fn buscar(pajar: &[u8], aguja: &[u8], desde: usize) -> Option<usize> {
    if desde >= pajar.len() {
        return None;
    }
    memchr::memmem::find(&pajar[desde..], aguja).map(|p| p + desde)
}

/// Busca `aguja` hacia atrás en `pajar`, terminando antes de `hasta`.
pub fn buscar_atras(pajar: &[u8], aguja: &[u8], hasta: usize) -> Option<usize> {
    let hasta = hasta.min(pajar.len());
    memchr::memmem::rfind(&pajar[..hasta], aguja)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn uno(s: &str) -> Obj {
        Lexico::new(s.as_bytes(), 0).objeto().unwrap()
    }

    #[test]
    fn numeros() {
        assert_eq!(uno("42"), Obj::Entero(42));
        assert_eq!(uno("-3.5"), Obj::Real(-3.5));
        assert_eq!(uno("--2"), Obj::Entero(2));
        assert_eq!(uno(".5"), Obj::Real(0.5));
        assert_eq!(uno("4."), Obj::Real(4.0));
        assert_eq!(uno("12 0 R"), Obj::Ref(Ref { num: 12, gen: 0 }));
    }

    #[test]
    fn cadenas() {
        assert_eq!(uno("(a(b)c\\)\\101\\n)"), Obj::Cadena(b"a(b)c)A\n".to_vec()));
        assert_eq!(uno("<48 65 6c6>"), Obj::Cadena(vec![0x48, 0x65, 0x6c, 0x60]));
        assert_eq!(uno("(x\\\r\ny)"), Obj::Cadena(b"xy".to_vec()));
    }

    #[test]
    fn diccionarios_y_nombres() {
        let o = uno("<< /Type /Pag#65 /Kids [1 0 R 2 0 R] /N null /B true /S (x) >>");
        let d = o.como_dicc().unwrap();
        assert_eq!(d.nombre(b"Type"), Some(&b"Page"[..]));
        assert_eq!(d.get(b"Kids").unwrap().como_lista().unwrap().len(), 2);
        assert_eq!(d.get(b"B"), Some(&Obj::Bool(true)));
    }

    #[test]
    fn anidacion_acotada() {
        let s = "[".repeat(10_000) + &"]".repeat(10_000);
        let o = uno(&s);
        assert!(matches!(o, Obj::Lista(_)));
        let s = "<<".repeat(5_000);
        let _ = uno(&s);
    }

    #[test]
    fn tokens_de_contenido() {
        let mut l = Lexico::contenido(b"BT /F1 12 Tf 1 0 0 1 72 700 Tm [(Ho) -20 (la)] TJ ET");
        let mut ops = Vec::new();
        while let Some(t) = l.token() {
            if let Tok::Op(o) = t {
                ops.push(String::from_utf8_lossy(o).to_string());
            }
        }
        assert_eq!(ops, ["BT", "Tf", "Tm", "TJ", "ET"]);
    }
}
