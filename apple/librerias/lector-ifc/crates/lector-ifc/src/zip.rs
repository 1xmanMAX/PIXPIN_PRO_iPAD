//! `.ifczip`: un zip con un `.ifc` dentro. Se lee el directorio central del
//! zip (APPNOTE de PKWARE) y se descomprime con un inflador propio de
//! DEFLATE (RFC 1951). Sin ZIP64 ni cifrado. La salida tiene tope: un zip
//! hostil no puede pedir mas memoria que la acordada.

use crate::error::Error;

fn u16le(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}

fn u32le(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes([
        *b.get(i)?,
        *b.get(i + 1)?,
        *b.get(i + 2)?,
        *b.get(i + 3)?,
    ]))
}

fn roto(m: &str) -> Error {
    Error::Zip(m.to_owned())
}

/// Los bytes del primer `.ifc` del zip.
pub(crate) fn ifc_de_zip(z: &[u8], tope: usize) -> Result<Vec<u8>, Error> {
    // El final del directorio central: en los ultimos 64 KB + 22 bytes.
    let desde = z.len().saturating_sub(65_557);
    let fin = (desde..z.len().saturating_sub(21))
        .rev()
        .find(|&i| u32le(z, i) == Some(0x0605_4b50))
        .ok_or_else(|| roto("no se encuentra el directorio central"))?;
    let n = u16le(z, fin + 10).ok_or_else(|| roto("directorio corto"))? as usize;
    let mut p = u32le(z, fin + 16).ok_or_else(|| roto("directorio corto"))? as usize;
    let mut elegida = None;
    for _ in 0..n {
        if u32le(z, p) != Some(0x0201_4b50) {
            return Err(roto("entrada del directorio rota"));
        }
        let leer = |k: usize| {
            u16le(z, p + k)
                .map(usize::from)
                .ok_or_else(|| roto("entrada corta"))
        };
        let (ln, le, lc) = (leer(28)?, leer(30)?, leer(32)?);
        let nombre = z
            .get(p + 46..p + 46 + ln)
            .ok_or_else(|| roto("nombre cortado"))?;
        let nombre = String::from_utf8_lossy(nombre).to_ascii_lowercase();
        if nombre.ends_with(".ifc") && elegida.is_none() {
            elegida = Some(p);
        }
        p += 46 + ln + le + lc;
    }
    let p = elegida.ok_or_else(|| roto("no lleva ningun .ifc"))?;
    let bandera = u16le(z, p + 8).ok_or_else(|| roto("entrada corta"))?;
    let metodo = u16le(z, p + 10).ok_or_else(|| roto("entrada corta"))?;
    let comprimido = u32le(z, p + 20).ok_or_else(|| roto("entrada corta"))?;
    let tamano = u32le(z, p + 24).ok_or_else(|| roto("entrada corta"))?;
    let local = u32le(z, p + 42).ok_or_else(|| roto("entrada corta"))? as usize;
    if bandera & 1 != 0 {
        return Err(roto("esta cifrado"));
    }
    if comprimido == u32::MAX || tamano == u32::MAX {
        return Err(roto("ZIP64 no se lee"));
    }
    if u32le(z, local) != Some(0x0403_4b50) {
        return Err(roto("cabecera local rota"));
    }
    let ln = u16le(z, local + 26).ok_or_else(|| roto("cabecera corta"))? as usize;
    let le = u16le(z, local + 28).ok_or_else(|| roto("cabecera corta"))? as usize;
    let ini = local + 30 + ln + le;
    let datos = z
        .get(ini..ini + comprimido as usize)
        .ok_or_else(|| roto("datos cortados"))?;
    match metodo {
        0 => Ok(datos.to_vec()),
        8 => inflar(datos, tope),
        _ => Err(roto("metodo de compresion desconocido")),
    }
}

struct Bits<'a> {
    b: &'a [u8],
    i: usize,
    buf: u64,
    n: u32,
}

impl Bits<'_> {
    fn llenar(&mut self) {
        while self.n <= 56 {
            let c = self.b.get(self.i).copied().unwrap_or(0);
            self.i += 1;
            self.buf |= u64::from(c) << self.n;
            self.n += 8;
        }
    }
    /// Se leyo mas alla del final (los ceros de relleno no cuentan).
    fn agotado(&self) -> bool {
        self.i.saturating_mul(8).saturating_sub(self.n as usize) > self.b.len() * 8 + 8
    }
    fn tomar(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        if self.n < k {
            self.llenar();
        }
        let v = (self.buf & ((1u64 << k) - 1)) as u32;
        self.buf >>= k;
        self.n -= k;
        v
    }
    fn alinear(&mut self) {
        let r = self.n % 8;
        self.tomar(r);
    }
}

const RAPIDO: u32 = 9;

/// Un codigo de Huffman canonico (RFC 1951, 3.2.2) con tabla rapida de 9 bits.
struct Huffman {
    cuenta: [u16; 16],
    simbolos: Vec<u16>,
    /// (simbolo, largo) por los 9 bits siguientes; largo 0 = camino lento.
    rapida: Vec<(u16, u8)>,
}

impl Huffman {
    fn nuevo(largos: &[u8]) -> Option<Huffman> {
        let mut cuenta = [0u16; 16];
        for &l in largos {
            cuenta[usize::from(l.min(15))] += 1;
        }
        cuenta[0] = 0;
        let mut desde = [0u16; 16];
        for l in 1..16 {
            desde[l] = desde[l - 1] + cuenta[l - 1];
        }
        let mut simbolos = vec![0u16; largos.len()];
        let mut d = desde;
        for (s, &l) in largos.iter().enumerate() {
            if l != 0 {
                let k = usize::from(d[usize::from(l)]);
                *simbolos.get_mut(k)? = s as u16;
                d[usize::from(l)] += 1;
            }
        }
        // La tabla rapida: los codigos de hasta 9 bits, invertidos.
        let mut rapida = vec![(0u16, 0u8); 1 << RAPIDO];
        let mut codigo: u32 = 0;
        let mut k = 0usize;
        for l in 1..=15u32 {
            for _ in 0..cuenta[l as usize] {
                if l <= RAPIDO {
                    let inv = codigo.reverse_bits() >> (32 - l);
                    let paso = 1u32 << l;
                    let mut x = inv;
                    while x < (1 << RAPIDO) {
                        rapida[x as usize] = (simbolos[k], l as u8);
                        x += paso;
                    }
                }
                codigo += 1;
                k += 1;
            }
            codigo <<= 1;
        }
        Some(Huffman {
            cuenta,
            simbolos,
            rapida,
        })
    }

    fn decodificar(&self, b: &mut Bits<'_>) -> Option<u16> {
        if b.n < 15 {
            b.llenar();
        }
        let (s, l) = self.rapida[(b.buf & ((1 << RAPIDO) - 1)) as usize];
        if l != 0 {
            b.tomar(u32::from(l));
            return Some(s);
        }
        // Camino lento, bit a bit.
        let (mut codigo, mut primero, mut indice) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            codigo |= b.tomar(1) as i32;
            let c = i32::from(self.cuenta[l]);
            if codigo - c < primero {
                return self
                    .simbolos
                    .get((indice + (codigo - primero)) as usize)
                    .copied();
            }
            indice += c;
            primero += c;
            primero <<= 1;
            codigo <<= 1;
        }
        None
    }
}

const BASE_LARGO: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const EXTRA_LARGO: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const BASE_DIST: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const EXTRA_DIST: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

/// DEFLATE sin envoltorio. `tope`: bytes de salida como mucho.
pub(crate) fn inflar(datos: &[u8], tope: usize) -> Result<Vec<u8>, Error> {
    let mut b = Bits {
        b: datos,
        i: 0,
        buf: 0,
        n: 0,
    };
    let mut out: Vec<u8> = Vec::with_capacity(datos.len().saturating_mul(4).min(tope));
    loop {
        if b.agotado() {
            return Err(roto("deflate cortado"));
        }
        let ultimo = b.tomar(1) == 1;
        match b.tomar(2) {
            0 => {
                b.alinear();
                let len = b.tomar(16) as usize;
                let nlen = b.tomar(16) as usize;
                if len != (!nlen & 0xFFFF) {
                    return Err(roto("bloque guardado roto"));
                }
                if out.len() + len > tope {
                    return Err(Error::Limite(
                        "el .ifczip descomprimido es demasiado grande".into(),
                    ));
                }
                for _ in 0..len {
                    out.push(b.tomar(8) as u8);
                }
            }
            1 => {
                let mut l = [0u8; 288];
                l[..144].fill(8);
                l[144..256].fill(9);
                l[256..280].fill(7);
                l[280..].fill(8);
                let lit = Huffman::nuevo(&l).ok_or_else(|| roto("tabla fija"))?;
                let dist = Huffman::nuevo(&[5u8; 30]).ok_or_else(|| roto("tabla fija"))?;
                bloque(&mut b, &mut out, &lit, &dist, tope)?;
            }
            2 => {
                let hlit = b.tomar(5) as usize + 257;
                let hdist = b.tomar(5) as usize + 1;
                let hclen = b.tomar(4) as usize + 4;
                const ORDEN: [usize; 19] = [
                    16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
                ];
                let mut lc = [0u8; 19];
                for &k in ORDEN.iter().take(hclen) {
                    lc[k] = b.tomar(3) as u8;
                }
                let hc = Huffman::nuevo(&lc).ok_or_else(|| roto("tabla de largos"))?;
                let mut largos = vec![0u8; hlit + hdist];
                let mut k = 0;
                while k < hlit + hdist {
                    let s = hc
                        .decodificar(&mut b)
                        .ok_or_else(|| roto("codigo de largo"))?;
                    let (v, rep) = match s {
                        0..=15 => (s as u8, 1),
                        16 => {
                            let prev = *largos
                                .get(k.wrapping_sub(1))
                                .ok_or_else(|| roto("repeticion sin anterior"))?;
                            (prev, 3 + b.tomar(2) as usize)
                        }
                        17 => (0, 3 + b.tomar(3) as usize),
                        18 => (0, 11 + b.tomar(7) as usize),
                        _ => return Err(roto("simbolo de largo")),
                    };
                    if k + rep > largos.len() {
                        return Err(roto("demasiados largos"));
                    }
                    largos[k..k + rep].fill(v);
                    k += rep;
                }
                let lit =
                    Huffman::nuevo(&largos[..hlit]).ok_or_else(|| roto("tabla de literales"))?;
                let dist =
                    Huffman::nuevo(&largos[hlit..]).ok_or_else(|| roto("tabla de distancias"))?;
                bloque(&mut b, &mut out, &lit, &dist, tope)?;
            }
            _ => return Err(roto("tipo de bloque 3")),
        }
        if ultimo {
            return Ok(out);
        }
    }
}

fn bloque(
    b: &mut Bits<'_>,
    out: &mut Vec<u8>,
    lit: &Huffman,
    dist: &Huffman,
    tope: usize,
) -> Result<(), Error> {
    loop {
        if b.agotado() {
            return Err(roto("deflate cortado"));
        }
        let s = lit
            .decodificar(b)
            .ok_or_else(|| roto("codigo de literal"))?;
        match s {
            0..=255 => {
                if out.len() >= tope {
                    return Err(Error::Limite(
                        "el .ifczip descomprimido es demasiado grande".into(),
                    ));
                }
                out.push(s as u8);
            }
            256 => return Ok(()),
            257..=285 => {
                let k = usize::from(s - 257);
                let largo =
                    usize::from(BASE_LARGO[k]) + b.tomar(u32::from(EXTRA_LARGO[k])) as usize;
                let d = usize::from(
                    dist.decodificar(b)
                        .ok_or_else(|| roto("codigo de distancia"))?,
                );
                if d >= 30 {
                    return Err(roto("distancia invalida"));
                }
                let distancia =
                    usize::from(BASE_DIST[d]) + b.tomar(u32::from(EXTRA_DIST[d])) as usize;
                if distancia > out.len() {
                    return Err(roto("distancia antes del principio"));
                }
                if out.len() + largo > tope {
                    return Err(Error::Limite(
                        "el .ifczip descomprimido es demasiado grande".into(),
                    ));
                }
                let ini = out.len() - distancia;
                for j in 0..largo {
                    let c = out[ini + j];
                    out.push(c);
                }
            }
            _ => return Err(roto("literal invalido")),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn inflar_bloque_fijo_y_guardado() {
        // «hola hola hola» comprimido con DEFLATE crudo (nivel 9).
        let d = [0xcb, 0xc8, 0xcf, 0x49, 0x54, 0xc8, 0x80, 0x11, 0x00];
        assert_eq!(inflar(&d, 1000).unwrap(), b"hola hola hola");
        // Un bloque guardado: 1, 00, alineado, LEN=3, NLEN=!3, «abc».
        let g = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
        assert_eq!(inflar(&g, 1000).unwrap(), b"abc");
        assert!(inflar(&d, 5).is_err(), "el tope corta");
    }

    #[test]
    fn basura_no_revienta() {
        for k in 0..300u32 {
            let v: Vec<u8> = (0..64)
                .map(|i| ((i * 31 + k * 17) ^ (k >> 2)) as u8)
                .collect();
            let _ = inflar(&v, 1 << 16);
            let _ = ifc_de_zip(&v, 1 << 16);
        }
    }
}
