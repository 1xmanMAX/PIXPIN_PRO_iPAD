//! **Descompresion** de los DWG 2004+ (dos variantes de LZ77: la de 2004,
//! que usan tambien 2010, 2013 y 2018, y la de 2007). Escritas a partir de
//! los capitulos 4.7 y 5.10 de la Open Design Specification. Cada lectura y
//! cada copia se comprueban: un fichero roto da un error, nunca un panico ni
//! una salida mayor que la declarada.

use crate::error::{Error, Resultado};

const ROTO: Error = Error::Truncado("datos comprimidos");

struct Fuente<'a> {
    d: &'a [u8],
    i: usize,
}

impl Fuente<'_> {
    fn byte(&mut self) -> Resultado<u8> {
        let b = *self.d.get(self.i).ok_or(ROTO)?;
        self.i += 1;
        Ok(b)
    }
    fn mirar(&self) -> Option<u8> {
        self.d.get(self.i).copied()
    }
}

/// Copia `n` bytes ya escritos, desde `atras` bytes antes del final. Si se
/// solapa, lo copiado se repite cada `atras` bytes: se copia por trozos que
/// se van doblando (siempre multiplos de `atras`, para no desfasar), no
/// byte a byte.
fn repetir(s: &mut Vec<u8>, atras: usize, n: usize, max: usize) -> Resultado<()> {
    if atras == 0 || atras > s.len() {
        return Err(Error::Corrupto(
            "referencia hacia atras fuera de lo escrito".into(),
        ));
    }
    if s.len().saturating_add(n) > max {
        return Err(Error::Corrupto("se descomprime mas de lo declarado".into()));
    }
    let ini = s.len() - atras;
    if n <= atras {
        // Sin solape: de una vez.
        s.extend_from_within(ini..ini + n);
    } else {
        s.reserve(n);
        let mut falta = n;
        while falta > 0 {
            let k = falta.min(s.len() - ini);
            s.extend_from_within(ini..ini + k);
            falta -= k;
        }
    }
    Ok(())
}

fn literales(s: &mut Vec<u8>, f: &mut Fuente, n: usize, max: usize) -> Resultado<()> {
    let fin = f.i.checked_add(n).ok_or(ROTO)?;
    let b = f.d.get(f.i..fin).ok_or(ROTO)?;
    if s.len().saturating_add(n) > max {
        return Err(Error::Corrupto("se descomprime mas de lo declarado".into()));
    }
    s.extend_from_slice(b);
    f.i = fin;
    Ok(())
}

// ----------------------------------------------------------------- 2004

/// Largo de literales (4.7, «Literal Length»): `None` si el byte es ya el
/// siguiente codigo.
fn largo_literal(f: &mut Fuente) -> Resultado<usize> {
    let Some(b) = f.mirar() else {
        return Ok(0);
    };
    if b & 0xF0 != 0 {
        return Ok(0);
    }
    f.byte()?;
    if b != 0 {
        return Ok(b as usize + 3);
    }
    let mut total = 0x0Fusize;
    loop {
        let b = f.byte()?;
        if b == 0 {
            total = total.saturating_add(0xFF);
        } else {
            total = total.saturating_add(b as usize);
            break;
        }
    }
    Ok(total + 3)
}

/// «Long Compression Offset».
fn largo_largo(f: &mut Fuente) -> Resultado<usize> {
    let b = f.byte()?;
    if b != 0 {
        return Ok(b as usize);
    }
    let mut total = 0xFFusize;
    loop {
        let b = f.byte()?;
        if b == 0 {
            total = total.saturating_add(0xFF);
        } else {
            return Ok(total.saturating_add(b as usize));
        }
    }
}

/// «Two Byte Offset»: (desplazamiento, literales 0-3).
fn dos_bytes(f: &mut Fuente) -> Resultado<(usize, usize)> {
    let a = f.byte()? as usize;
    let b = f.byte()? as usize;
    Ok(((a >> 2) | (b << 6), a & 3))
}

/// Descomprime un trozo de 2004 sabiendo su tamano final.
pub fn r18(src: &[u8], tam: usize) -> Resultado<Vec<u8>> {
    let mut s = Vec::with_capacity(tam);
    let mut f = Fuente { d: src, i: 0 };
    let n = largo_literal(&mut f)?;
    literales(&mut s, &mut f, n, tam)?;
    while let Ok(op1) = f.byte() {
        let (comprimidos, desplazamiento, lit) = match op1 {
            0x10 => {
                let c = largo_largo(&mut f)? + 9;
                let (o, l) = dos_bytes(&mut f)?;
                (c, o + 0x3FFF, l)
            }
            0x11 => break,
            0x12..=0x1F => {
                let c = (op1 & 0x0F) as usize + 2;
                let (o, l) = dos_bytes(&mut f)?;
                (c, o + 0x3FFF, l)
            }
            0x20 => {
                let c = largo_largo(&mut f)? + 0x21;
                let (o, l) = dos_bytes(&mut f)?;
                (c, o, l)
            }
            0x21..=0x3F => {
                let c = op1 as usize - 0x1E;
                let (o, l) = dos_bytes(&mut f)?;
                (c, o, l)
            }
            0x40..=0xFF => {
                let c = ((op1 & 0xF0) >> 4) as usize - 1;
                let op2 = f.byte()? as usize;
                let o = (op2 << 2) | ((op1 & 0x0C) >> 2) as usize;
                (c, o, (op1 & 0x03) as usize)
            }
            _ => return Err(Error::Corrupto(format!("codigo de compresion {op1:#x}"))),
        };
        // El desplazamiento cuenta desde el ultimo byte escrito.
        repetir(&mut s, desplazamiento + 1, comprimidos, tam)?;
        let lit = if lit == 0 {
            largo_literal(&mut f)?
        } else {
            lit
        };
        literales(&mut s, &mut f, lit, tam)?;
        if s.len() >= tam && f.mirar() != Some(0x11) && f.mirar().is_none() {
            break;
        }
    }
    s.resize(tam, 0);
    Ok(s)
}

// ----------------------------------------------------------------- 2007

/// Como copia los literales la compresion de 2007 (tabla de 5.10.1): para
/// `n` bytes, los trozos (bytes, desde donde) en el orden en que se
/// escriben. Cada trozo de mas de un byte se copia a su vez con la fila de
/// su tamano (un trozo de 16 cambia sus dos mitades de 8, uno de 3 va al
/// reves...): asi salen bien las secciones de los ficheros reales.
const ORDEN: [&[(u8, u8)]; 33] = [
    &[],
    &[(1, 0)],
    &[(1, 1), (1, 0)],
    &[(1, 2), (1, 1), (1, 0)],
    &[(1, 0), (1, 1), (1, 2), (1, 3)],
    &[(1, 4), (4, 0)],
    &[(1, 5), (4, 1), (1, 0)],
    &[(2, 5), (4, 1), (1, 0)],
    &[(4, 0), (4, 4)],
    &[(1, 8), (8, 0)],
    &[(1, 9), (8, 1), (1, 0)],
    &[(2, 9), (8, 1), (1, 0)],
    &[(4, 8), (8, 0)],
    &[(1, 12), (4, 8), (8, 0)],
    &[(1, 13), (4, 9), (8, 1), (1, 0)],
    &[(2, 13), (4, 9), (8, 1), (1, 0)],
    &[(8, 8), (8, 0)],
    &[(8, 9), (1, 8), (8, 0)],
    &[(1, 17), (16, 1), (1, 0)],
    &[(3, 16), (16, 0)],
    &[(4, 16), (16, 0)],
    &[(1, 20), (4, 16), (16, 0)],
    &[(2, 20), (4, 16), (16, 0)],
    &[(3, 20), (4, 16), (16, 0)],
    &[(8, 16), (16, 0)],
    &[(8, 17), (1, 16), (16, 0)],
    &[(1, 25), (8, 17), (1, 16), (16, 0)],
    &[(2, 25), (8, 17), (1, 16), (16, 0)],
    &[(4, 24), (8, 16), (16, 0)],
    &[(1, 28), (4, 24), (8, 16), (16, 0)],
    &[(2, 28), (4, 24), (8, 16), (16, 0)],
    &[(1, 30), (4, 26), (8, 18), (16, 2), (2, 0)],
    &[(16, 16), (16, 0)],
];

/// Copia un trozo de hasta 32 bytes con su orden (recursivo: cada trozo
/// es menor que el anterior, asi que la profundidad es pequena).
fn copiar_r21(s: &mut Vec<u8>, b: &[u8]) -> Resultado<()> {
    let n = b.len();
    if n == 1 {
        s.extend_from_slice(b);
        return Ok(());
    }
    for &(cuantos, desde) in ORDEN.get(n).copied().unwrap_or(&[]) {
        let (a, c) = (desde as usize, cuantos as usize);
        let t = b.get(a..a + c).ok_or(ROTO)?;
        if c == 1 || c >= n {
            s.extend_from_slice(t);
        } else {
            copiar_r21(s, t)?;
        }
    }
    Ok(())
}

fn literales_r21(s: &mut Vec<u8>, f: &mut Fuente, n: usize, max: usize) -> Resultado<()> {
    let fin = f.i.checked_add(n).ok_or(ROTO)?;
    let b = f.d.get(f.i..fin).ok_or(ROTO)?;
    if s.len().saturating_add(n) > max {
        return Err(Error::Corrupto("se descomprime mas de lo declarado".into()));
    }
    let mut trozos = b.chunks_exact(32);
    for t in &mut trozos {
        // Un bloque de 32 sale con sus cuatro octetos al reves (lo mismo
        // que `copiar_r21`, sin recursion).
        if let (Some(a), Some(b2), Some(c), Some(d)) =
            (t.get(24..32), t.get(16..24), t.get(8..16), t.get(0..8))
        {
            s.extend_from_slice(a);
            s.extend_from_slice(b2);
            s.extend_from_slice(c);
            s.extend_from_slice(d);
        }
    }
    copiar_r21(s, trozos.remainder())?;
    f.i = fin;
    Ok(())
}

/// Largo de literales de 2007 (5.10.1) a partir del codigo.
fn largo_literal_r21(op: u8, f: &mut Fuente) -> Resultado<usize> {
    let mut largo = op as usize + 8;
    if largo == 0x17 {
        let n = f.byte()? as usize;
        largo += n;
        if n == 0xff {
            loop {
                let n = f.byte()? as usize | (f.byte()? as usize) << 8;
                largo = largo.saturating_add(n);
                if n != 0xffff {
                    break;
                }
            }
        }
    }
    Ok(largo)
}

/// Lee una instruccion de copia (5.10.2): (desplazamiento, largo) y deja en
/// `op` el codigo siguiente.
fn instruccion(op: &mut u8, f: &mut Fuente) -> Resultado<(usize, usize)> {
    let o = *op as usize;
    Ok(match o >> 4 {
        0 => {
            let mut largo = (o & 0xf) + 0x13;
            let d = f.byte()? as usize;
            *op = f.byte()?;
            let p = *op as usize;
            largo += (p >> 3) & 0x10;
            (((p & 0x78) << 5) + 1 + d, largo)
        }
        1 => {
            let largo = (o & 0xf) + 3;
            let d = f.byte()? as usize;
            *op = f.byte()?;
            let p = *op as usize;
            (((p & 0xf8) << 5) + 1 + d, largo)
        }
        2 => {
            let mut d = f.byte()? as usize;
            d |= (f.byte()? as usize) << 8;
            let mut largo = o & 7;
            if o & 8 == 0 {
                *op = f.byte()?;
                largo += *op as usize & 0xf8;
            } else {
                d += 1;
                largo += (f.byte()? as usize) << 3;
                *op = f.byte()?;
                largo += ((*op as usize & 0xf8) << 8) + 0x100;
            }
            (d, largo)
        }
        _ => {
            let largo = o >> 4;
            let d = o & 15;
            *op = f.byte()?;
            ((((*op as usize) & 0xf8) << 1) + d + 1, largo)
        }
    })
}

/// Descomprime un trozo de 2007 sabiendo su tamano final.
pub fn r21(src: &[u8], tam: usize) -> Resultado<Vec<u8>> {
    let mut s = Vec::with_capacity(tam);
    let mut f = Fuente { d: src, i: 0 };
    let mut op = f.byte()?;
    let mut largo = 0usize;
    if op >> 4 == 2 {
        // Tras el codigo se avanzan 2 bytes y el siguiente da el largo.
        f.i = 4;
        largo = (*src.get(3).ok_or(ROTO)? & 7) as usize;
    }
    while f.i < src.len() {
        if largo == 0 {
            largo = largo_literal_r21(op, &mut f)?;
        }
        literales_r21(&mut s, &mut f, largo, tam)?;
        if f.i >= src.len() {
            break;
        }
        // Las copias de lo ya escrito.
        op = f.byte()?;
        let (mut d, mut n) = instruccion(&mut op, &mut f)?;
        loop {
            repetir(&mut s, d, n, tam)?;
            largo = (op & 7) as usize;
            if largo != 0 || f.i >= src.len() {
                break;
            }
            op = f.byte()?;
            if op >> 4 == 0 {
                break;
            }
            if op >> 4 == 15 {
                op &= 15;
            }
            (d, n) = instruccion(&mut op, &mut f)?;
        }
    }
    s.resize(tam, 0);
    Ok(s)
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod pruebas_repetir {
    use super::repetir;

    #[test]
    fn repetir_solapado_es_como_byte_a_byte() {
        for atras in 1..9usize {
            for n in 0..40usize {
                let mut a: Vec<u8> = (1..=10).collect();
                let mut b = a.clone();
                repetir(&mut a, atras, n, 1000).unwrap();
                let ini = b.len() - atras;
                for k in 0..n {
                    let x = b[ini + k];
                    b.push(x);
                }
                assert_eq!(a, b, "{atras} {n}");
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing, clippy::unwrap_used)]
mod pruebas {
    use super::*;

    #[test]
    fn r18_literales_y_repeticion() {
        // 4 literales «abcd» (0x01 = 4), copia de 4 bytes desde 4 atras
        // (0x50: c = 4, op2 = 0 -> desplazamiento 0+... ) y fin.
        // 0x41 0x00: c = 3, o = (0<<2)|0 = 0 -> desde 1 atras, lit = 1.
        let src = [0x01, b'a', b'b', b'c', b'd', 0x41, 0x00, b'e', 0x11];
        let s = r18(&src, 9).unwrap();
        assert_eq!(&s, b"abcdddde\0");
    }

    #[test]
    fn rotos_no_revientan() {
        for n in 0..64u8 {
            let src: Vec<u8> = (0..40).map(|i| i ^ n.wrapping_mul(37)).collect();
            let _ = r18(&src, 100);
            let _ = r21(&src, 100);
        }
    }
}
