//! **Descompresión DEFLATE y gzip propia** (RFC 1951 y RFC 1952, públicas), sin dependencias, **por trozos**: lo
//! descomprimido se entrega a quien lo pide en trozos de unos MB y nunca está entero en memoria (un `.edb` de 19 MB
//! son 225 MB descomprimidos). Solo guarda los últimos 32 KB, que es lo que DEFLATE puede mirar hacia atrás.
//!
//! Un archivo roto, cortado o malicioso da un [`Error`], nunca un pánico ni un bucle sin fin: cada bloque consume
//! entrada o termina, y lo descomprimido tiene un tope que pone quien llama.

/// Por qué no se descomprimió.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// La entrada se acaba antes de tiempo.
    Cortado,
    /// Algo que DEFLATE no permite (un código, una distancia o un bloque imposibles).
    Roto(&'static str),
    /// Más grande que el tope pedido.
    Tope,
    /// Quien recibe los trozos pidió parar.
    Parado,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Cortado => write!(f, "los datos comprimidos están cortados"),
            Error::Roto(q) => write!(f, "los datos comprimidos están rotos ({q})"),
            Error::Tope => write!(f, "descomprimido es más grande de lo que se lee"),
            Error::Parado => write!(f, "parado"),
        }
    }
}

/// Lo que se mira hacia atrás (32 KB) y lo que se junta antes de entregar un trozo.
const VENTANA: usize = 32 * 1024;
const TROZO: usize = 4 * 1024 * 1024;

/// Lee bits de la entrada, de menos a más significativo.
struct Bits<'a> {
    d: &'a [u8],
    p: usize,
    buf: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    fn nuevo(d: &'a [u8]) -> Self {
        Bits {
            d,
            p: 0,
            buf: 0,
            n: 0,
        }
    }
    #[inline]
    fn llenar(&mut self) {
        while self.n <= 56 {
            let b = if self.p < self.d.len() {
                self.d[self.p]
            } else if self.p < self.d.len() + 8 {
                // Unos ceros de más al final: se nota en [`Bits::pasado`].
                0
            } else {
                return;
            };
            self.p += 1;
            self.buf |= (b as u64) << self.n;
            self.n += 8;
        }
    }
    #[inline]
    fn mirar(&mut self, k: u32) -> u32 {
        if self.n < k {
            self.llenar();
        }
        (self.buf & ((1u64 << k) - 1)) as u32
    }
    #[inline]
    fn tirar(&mut self, k: u32) {
        self.buf >>= k;
        self.n = self.n.saturating_sub(k);
    }
    #[inline]
    fn leer(&mut self, k: u32) -> u32 {
        if k == 0 {
            return 0;
        }
        let v = self.mirar(k);
        self.tirar(k);
        v
    }
    /// Si ya se leyó más de lo que había (los ceros de relleno).
    fn pasado(&self) -> bool {
        self.p.saturating_sub(self.n as usize / 8) > self.d.len()
    }
    /// Al siguiente byte entero.
    fn alinear(&mut self) {
        let r = self.n % 8;
        self.tirar(r);
    }
    /// Los bytes ya consumidos de la entrada.
    fn consumidos(&self) -> usize {
        self.p.saturating_sub(self.n as usize / 8).min(self.d.len())
    }
}

/// Un código de Huffman canónico: una tabla rápida de 10 bits y, para los códigos más largos, la cuenta por largo.
struct Huffman {
    /// Para cada valor de 10 bits: (símbolo << 4) | largo, o 0 si el código es más largo.
    rapida: Vec<u16>,
    cuenta: [u16; 16],
    simbolos: Vec<u16>,
}

const RAPIDA: u32 = 10;

impl Huffman {
    fn de_largos(largos: &[u8]) -> Result<Huffman, Error> {
        let mut cuenta = [0u16; 16];
        for &l in largos {
            cuenta[l as usize] += 1;
        }
        cuenta[0] = 0;
        // Que no sobren códigos (uno incompleto se permite: el de una sola distancia).
        let mut sobra: i32 = 1;
        for &c in cuenta.iter().skip(1) {
            sobra = (sobra << 1) - c as i32;
            if sobra < 0 {
                return Err(Error::Roto("código de Huffman con códigos de más"));
            }
        }
        let mut simbolos = vec![0u16; largos.len()];
        // Los símbolos ordenados por largo (los de largo 0 no cuentan).
        let mut base = [0u16; 16];
        let mut acum = 0u16;
        for l in 1..16 {
            base[l] = acum;
            acum += cuenta[l];
        }
        let mut puesto = base;
        for (s, &l) in largos.iter().enumerate() {
            if l > 0 {
                simbolos[puesto[l as usize] as usize] = s as u16;
                puesto[l as usize] += 1;
            }
        }
        simbolos.truncate(acum as usize);
        // La tabla rápida: cada código de hasta 10 bits, con sus bits invertidos (DEFLATE los guarda al revés).
        let mut rapida = vec![0u16; 1 << RAPIDA];
        let mut codigo: u32 = 0;
        let mut k = 0usize;
        for l in 1..=15u32 {
            for _ in 0..cuenta[l as usize] {
                if l <= RAPIDA {
                    let rev = invertir(codigo, l);
                    let s = simbolos[k];
                    let mut i = rev;
                    while i < (1 << RAPIDA) {
                        rapida[i as usize] = (s << 4) | l as u16;
                        i += 1 << l;
                    }
                }
                codigo += 1;
                k += 1;
            }
            codigo <<= 1;
        }
        Ok(Huffman {
            rapida,
            cuenta,
            simbolos,
        })
    }

    #[inline]
    fn simbolo(&self, b: &mut Bits) -> Result<u16, Error> {
        let v = b.mirar(15);
        let e = self.rapida[(v & ((1 << RAPIDA) - 1)) as usize];
        if e != 0 {
            b.tirar((e & 15) as u32);
            return Ok(e >> 4);
        }
        // El camino largo (puff): bit a bit, de más corto a más largo.
        let mut codigo: i32 = 0;
        let mut primero: i32 = 0;
        let mut indice: i32 = 0;
        for l in 1..16 {
            codigo |= ((v >> (l - 1)) & 1) as i32;
            let c = self.cuenta[l] as i32;
            if codigo - c < primero {
                b.tirar(l as u32);
                return self
                    .simbolos
                    .get((indice + (codigo - primero)) as usize)
                    .copied()
                    .ok_or(Error::Roto("símbolo"));
            }
            indice += c;
            primero += c;
            primero <<= 1;
            codigo <<= 1;
        }
        Err(Error::Roto("código de Huffman que no existe"))
    }
}

fn invertir(mut c: u32, l: u32) -> u32 {
    let mut r = 0;
    for _ in 0..l {
        r = (r << 1) | (c & 1);
        c >>= 1;
    }
    r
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

/// Lo descomprimido: se junta y se entrega en trozos, guardando la ventana.
struct Salida<'f> {
    buf: Vec<u8>,
    /// Lo que ya se entregó (está en `buf` solo lo de la ventana).
    entregado: u64,
    tope: u64,
    recibir: &'f mut dyn FnMut(&[u8]) -> bool,
}

impl Salida<'_> {
    #[inline]
    fn total(&self) -> u64 {
        self.entregado + self.buf.len() as u64
    }
    fn vaciar(&mut self, todo: bool) -> Result<(), Error> {
        let guardar = if todo { 0 } else { VENTANA };
        if self.buf.len() > guardar {
            let n = self.buf.len() - guardar;
            // Se entrega lo que no se ha entregado aún: lo que hay en buf menos la ventana ya entregada.
            if !(self.recibir)(&self.buf[..n]) {
                return Err(Error::Parado);
            }
            self.entregado += n as u64;
            self.buf.drain(..n);
        }
        Ok(())
    }
    #[inline]
    fn comprobar(&mut self) -> Result<(), Error> {
        if self.total() > self.tope {
            return Err(Error::Tope);
        }
        if self.buf.len() >= TROZO + VENTANA {
            self.vaciar(false)?;
        }
        Ok(())
    }
}

/// Descomprime los bloques de `datos` en `s`; devuelve los bytes de la entrada que usó.
fn inflar_en(datos: &[u8], s: &mut Salida) -> Result<usize, Error> {
    let mut b = Bits::nuevo(datos);
    loop {
        let ultimo = b.leer(1);
        let tipo = b.leer(2);
        match tipo {
            0 => {
                b.alinear();
                let len = b.leer(16);
                let nlen = b.leer(16);
                if len != !nlen & 0xFFFF {
                    return Err(Error::Roto("bloque guardado con largo roto"));
                }
                // Lo que quede en el acumulador de bits, byte a byte.
                for _ in 0..len {
                    if b.pasado() {
                        return Err(Error::Cortado);
                    }
                    let x = b.leer(8) as u8;
                    s.buf.push(x);
                }
                s.comprobar()?;
            }
            1 | 2 => {
                let (lit, dist) = if tipo == 1 {
                    let mut l = [0u8; 288];
                    l[..144].fill(8);
                    l[144..256].fill(9);
                    l[256..280].fill(7);
                    l[280..].fill(8);
                    (Huffman::de_largos(&l)?, Huffman::de_largos(&[5u8; 30])?)
                } else {
                    dinamico(&mut b)?
                };
                loop {
                    let sym = lit.simbolo(&mut b)?;
                    if b.pasado() {
                        return Err(Error::Cortado);
                    }
                    if sym < 256 {
                        s.buf.push(sym as u8);
                        if s.buf.len() >= TROZO + VENTANA {
                            s.comprobar()?;
                        }
                        continue;
                    }
                    if sym == 256 {
                        break;
                    }
                    let k = (sym - 257) as usize;
                    if k >= 29 {
                        return Err(Error::Roto("largo"));
                    }
                    let largo = BASE_LARGO[k] as usize + b.leer(EXTRA_LARGO[k] as u32) as usize;
                    let ds = dist.simbolo(&mut b)? as usize;
                    if ds >= 30 {
                        return Err(Error::Roto("distancia"));
                    }
                    let d = BASE_DIST[ds] as usize + b.leer(EXTRA_DIST[ds] as u32) as usize;
                    if d > s.buf.len() {
                        return Err(Error::Roto("distancia antes del principio"));
                    }
                    let desde = s.buf.len() - d;
                    if d >= largo {
                        s.buf.extend_from_within(desde..desde + largo);
                    } else {
                        for i in 0..largo {
                            let x = s.buf[desde + i];
                            s.buf.push(x);
                        }
                    }
                    if s.buf.len() >= TROZO + VENTANA {
                        s.comprobar()?;
                    }
                }
                s.comprobar()?;
            }
            _ => return Err(Error::Roto("tipo de bloque")),
        }
        if b.pasado() {
            return Err(Error::Cortado);
        }
        if ultimo == 1 {
            break;
        }
    }
    b.alinear();
    Ok(b.consumidos())
}

fn dinamico(b: &mut Bits) -> Result<(Huffman, Huffman), Error> {
    let hlit = b.leer(5) as usize + 257;
    let hdist = b.leer(5) as usize + 1;
    let hclen = b.leer(4) as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(Error::Roto("demasiados códigos"));
    }
    const ORDEN: [usize; 19] = [
        16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15,
    ];
    let mut lc = [0u8; 19];
    for &o in ORDEN.iter().take(hclen) {
        lc[o] = b.leer(3) as u8;
    }
    let h = Huffman::de_largos(&lc)?;
    let mut largos = vec![0u8; hlit + hdist];
    let mut i = 0;
    while i < hlit + hdist {
        let s = h.simbolo(b)?;
        if b.pasado() {
            return Err(Error::Cortado);
        }
        match s {
            0..=15 => {
                largos[i] = s as u8;
                i += 1;
            }
            16 => {
                if i == 0 {
                    return Err(Error::Roto("repetición sin anterior"));
                }
                let p = largos[i - 1];
                let r = 3 + b.leer(2) as usize;
                if i + r > largos.len() {
                    return Err(Error::Roto("repetición de más"));
                }
                largos[i..i + r].fill(p);
                i += r;
            }
            17 | 18 => {
                let r = if s == 17 {
                    3 + b.leer(3) as usize
                } else {
                    11 + b.leer(7) as usize
                };
                if i + r > largos.len() {
                    return Err(Error::Roto("repetición de más"));
                }
                i += r;
            }
            _ => return Err(Error::Roto("código de largos")),
        }
    }
    if largos[256] == 0 {
        return Err(Error::Roto("sin fin de bloque"));
    }
    Ok((
        Huffman::de_largos(&largos[..hlit])?,
        Huffman::de_largos(&largos[hlit..])?,
    ))
}

/// **Descomprime DEFLATE crudo**, entregando lo descomprimido en trozos a `recibir` (que devuelve `false` para
/// parar). Devuelve cuántos bytes de la entrada usó y cuántos dio.
pub fn inflar(
    datos: &[u8],
    tope: u64,
    recibir: &mut dyn FnMut(&[u8]) -> bool,
) -> Result<(usize, u64), Error> {
    let mut s = Salida {
        buf: Vec::with_capacity(TROZO + VENTANA + 300),
        entregado: 0,
        tope,
        recibir,
    };
    let usados = inflar_en(datos, &mut s)?;
    s.vaciar(true)?;
    Ok((usados, s.entregado))
}

/// **Descomprime un gzip** (todos sus miembros seguidos), en trozos. Devuelve cuántos bytes dio.
pub fn gzip(datos: &[u8], tope: u64, recibir: &mut dyn FnMut(&[u8]) -> bool) -> Result<u64, Error> {
    let mut p = 0;
    let mut total = 0u64;
    let mut miembros = 0;
    while p + 18 <= datos.len() && datos[p] == 0x1F && datos[p + 1] == 0x8B {
        if datos[p + 2] != 8 {
            return Err(Error::Roto("gzip que no es DEFLATE"));
        }
        let flg = datos[p + 3];
        let mut q = p + 10;
        let necesita = |q: usize, n: usize| {
            if q + n <= datos.len() {
                Ok(())
            } else {
                Err(Error::Cortado)
            }
        };
        if flg & 4 != 0 {
            necesita(q, 2)?;
            let xlen = u16::from_le_bytes([datos[q], datos[q + 1]]) as usize;
            q += 2 + xlen;
        }
        for bit in [8u8, 16] {
            if flg & bit != 0 {
                while q < datos.len() && datos[q] != 0 {
                    q += 1;
                }
                q += 1;
            }
        }
        if flg & 2 != 0 {
            q += 2;
        }
        necesita(q, 0)?;
        let resta = tope.saturating_sub(total);
        let (usados, dados) = inflar(&datos[q..], resta, recibir)?;
        total += dados;
        p = q + usados + 8;
        miembros += 1;
        if miembros > 64 {
            break;
        }
    }
    if miembros == 0 {
        return Err(Error::Roto("no es un gzip"));
    }
    Ok(total)
}

/// Descomprime un gzip entero en memoria (para lo pequeño y las pruebas).
pub fn gzip_entero(datos: &[u8], tope: u64) -> Result<Vec<u8>, Error> {
    let mut v = Vec::new();
    gzip(datos, tope, &mut |t| {
        v.extend_from_slice(t);
        true
    })?;
    Ok(v)
}

/// **Comprime sin comprimir** (bloques guardados) en un gzip: para las pruebas y los modelos sintéticos.
pub fn gzip_guardado(datos: &[u8]) -> Vec<u8> {
    let mut v = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0xFF];
    let trozos: Vec<&[u8]> = if datos.is_empty() {
        vec![&[][..]]
    } else {
        datos.chunks(65535).collect()
    };
    for (k, t) in trozos.iter().enumerate() {
        v.push(if k + 1 == trozos.len() { 1 } else { 0 });
        let n = t.len() as u16;
        v.extend(n.to_le_bytes());
        v.extend((!n).to_le_bytes());
        v.extend_from_slice(t);
    }
    v.extend(crc32(datos).to_le_bytes());
    v.extend((datos.len() as u32).to_le_bytes());
    v
}

/// El CRC-32 de gzip (solo para escribir los sintéticos: al leer no se comprueba, se sigue con lo que haya).
pub fn crc32(d: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in d {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xEDB8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn guardado_ida_y_vuelta() {
        let d: Vec<u8> = (0..200_000u32).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(gzip_entero(&gzip_guardado(&d), u64::MAX).unwrap(), d);
        assert_eq!(
            gzip_entero(&gzip_guardado(&[]), u64::MAX).unwrap(),
            Vec::<u8>::new()
        );
    }

    #[test]
    fn un_bloque_fijo_hecho_a_mano() {
        // «abcabcabc» con códigos fijos: literales a, b, c y una copia de largo 6 a distancia 3.
        let mut bits: Vec<(u32, u32)> = vec![(1, 1), (1, 2)];
        let lit = |c: u32| -> (u32, u32) { (invertir(0x30 + c, 8), 8) };
        bits.push(lit(b'a' as u32));
        bits.push(lit(b'b' as u32));
        bits.push(lit(b'c' as u32));
        // largo 6 → símbolo 260 (código de 7 bits 0000100), sin extra; distancia 3 → símbolo 2 (5 bits 00010).
        bits.push((invertir(260 - 256, 7), 7));
        bits.push((invertir(2, 5), 5));
        bits.push((0, 7)); // fin de bloque (256 → 0000000)
        let mut v = Vec::new();
        let (mut acc, mut n) = (0u64, 0u32);
        for (x, k) in bits {
            acc |= (x as u64) << n;
            n += k;
            while n >= 8 {
                v.push(acc as u8);
                acc >>= 8;
                n -= 8;
            }
        }
        if n > 0 {
            v.push(acc as u8);
        }
        let mut sal = Vec::new();
        inflar(&v, 1000, &mut |t| {
            sal.extend_from_slice(t);
            true
        })
        .unwrap();
        assert_eq!(sal, b"abcabcabc");
    }

    #[test]
    fn lo_roto_no_cae() {
        let d: Vec<u8> = (0..5000u32).map(|i| (i % 13) as u8).collect();
        let g = gzip_guardado(&d);
        for corte in [0, 5, 11, 12, 20, g.len() - 9] {
            let _ = gzip_entero(&g[..corte], u64::MAX);
        }
        let mut basura = 0x1234_5678u32;
        for _ in 0..300 {
            let mut v = vec![0x1F, 0x8B, 8, 0, 0, 0, 0, 0, 0, 0];
            for _ in 0..200 {
                basura ^= basura << 13;
                basura ^= basura >> 17;
                basura ^= basura << 5;
                v.push(basura as u8);
            }
            let _ = gzip_entero(&v, 10_000_000);
        }
        // El tope se respeta.
        assert_eq!(gzip_entero(&gzip_guardado(&d), 100), Err(Error::Tope));
    }
}
