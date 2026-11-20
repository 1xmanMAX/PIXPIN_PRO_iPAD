//! El tipo HUFFMAN (especificación §6.3): un árbol en preorden y un flujo de bits leído desde el bit menos
//! significativo de cada byte. Se decodifica con una tabla de los siguientes `K` bits y, para los códigos más
//! largos, bit a bit desde el nodo al que llega la tabla.

use crate::error::{corrupto, Resultado};
use crate::subbanda::Emisor;

/// Bits de la tabla rápida (como mucho).
const K_MAX: u32 = 11;
/// Tope absoluto de nodos: no hay más de 2^16 símbolos distintos.
const NODOS_MAX: usize = 2 * 65536 - 1;

#[derive(Clone, Copy)]
enum Nodo {
    Interno([u32; 2]),
    Hoja(u16),
}

/// Una entrada de la tabla: una hoja (símbolo y largo del código) o el nodo interno al que se llega tras `K` bits.
#[derive(Clone, Copy)]
enum Entrada {
    Hoja(u16, u8),
    Nodo(u32),
}

/// Lee el árbol de `b` (desde el recuento de nodos). Devuelve los nodos (la raíz es el 0) y dónde empiezan los bits.
fn arbol(b: &[u8], n_coef: usize) -> Resultado<(Vec<Nodo>, usize)> {
    if b.len() < 2 {
        return corrupto("Huffman sin cabecera");
    }
    let declarados = u16::from_le_bytes([b[0], b[1]]) as usize;
    let tope = (2 * n_coef.max(16) + 1).min(NODOS_MAX);
    if declarados > tope {
        return corrupto(format!("árbol de Huffman con {declarados} nodos"));
    }
    let mut pos = 2usize;
    let mut nodos: Vec<Nodo> = Vec::with_capacity(declarados.clamp(1, tope));
    // Pila de huecos por llenar: (padre, hijo 0 o 1). El hijo 0 sale antes.
    let mut pila: Vec<(u32, u8)> = Vec::new();
    loop {
        if nodos.len() >= tope {
            return corrupto("árbol de Huffman demasiado grande");
        }
        let Some(&c) = b.get(pos) else {
            return corrupto("árbol de Huffman cortado");
        };
        pos += 1;
        let nodo = if c == 0 {
            Nodo::Interno([u32::MAX; 2])
        } else if c & 0x40 != 0 {
            Nodo::Hoja((((c as u16) & 0x30) << 10) | (c as u16 & 0x0f))
        } else {
            let (Some(&a), Some(&z)) = (b.get(pos), b.get(pos + 1)) else {
                return corrupto("árbol de Huffman cortado");
            };
            pos += 2;
            Nodo::Hoja(u16::from_le_bytes([a, z]))
        };
        let i = nodos.len() as u32;
        nodos.push(nodo);
        if let Some((padre, lado)) = pila.pop() {
            if let Nodo::Interno(h) = &mut nodos[padre as usize] {
                h[lado as usize] = i;
            }
        }
        if let Nodo::Interno(_) = nodo {
            pila.push((i, 1));
            pila.push((i, 0));
        }
        if pila.is_empty() {
            break;
        }
    }
    Ok((nodos, pos))
}

/// Construye la tabla de `k` bits. Devuelve la tabla.
fn tabla(nodos: &[Nodo], k: u32) -> Vec<Entrada> {
    let mut t = vec![Entrada::Nodo(0); 1 << k];
    // (nodo, código, profundidad); el bit de profundidad d va a la posición d.
    let mut pila: Vec<(u32, u32, u32)> = vec![(0, 0, 0)];
    while let Some((n, codigo, d)) = pila.pop() {
        match nodos[n as usize] {
            Nodo::Hoja(p) => {
                let paso = 1usize << d;
                let mut i = codigo as usize;
                while i < t.len() {
                    t[i] = Entrada::Hoja(p, d as u8);
                    i += paso;
                }
            }
            Nodo::Interno(h) => {
                if d == k {
                    t[codigo as usize] = Entrada::Nodo(n);
                } else {
                    pila.push((h[0], codigo, d + 1));
                    pila.push((h[1], codigo | (1 << d), d + 1));
                }
            }
        }
    }
    t
}

fn profundidad(nodos: &[Nodo], tope: u32) -> u32 {
    let mut max = 0;
    let mut pila: Vec<(u32, u32)> = vec![(0, 0)];
    while let Some((n, d)) = pila.pop() {
        max = max.max(d);
        if max >= tope {
            return tope;
        }
        if let Nodo::Interno(h) = nodos[n as usize] {
            pila.push((h[0], d + 1));
            pila.push((h[1], d + 1));
        }
    }
    max
}

/// Lector de bits del menos significativo al más significativo de cada byte.
struct Bits<'a> {
    b: &'a [u8],
    /// Siguiente byte por cargar.
    pos: usize,
    acum: u64,
    n: u32,
}

impl<'a> Bits<'a> {
    fn cargar(&mut self) {
        while self.n <= 56 && self.pos < self.b.len() {
            self.acum |= (self.b[self.pos] as u64) << self.n;
            self.pos += 1;
            self.n += 8;
        }
    }
    fn bit(&mut self) -> Option<u32> {
        if self.n == 0 {
            self.cargar();
            if self.n == 0 {
                return None;
            }
        }
        let v = (self.acum & 1) as u32;
        self.acum >>= 1;
        self.n -= 1;
        Some(v)
    }
}

/// Decodifica una subbanda HUFFMAN de `b` (lo que sigue al byte de tipo) en `salida`.
pub(crate) fn decodificar(b: &[u8], salida: &mut [i16]) -> Resultado<()> {
    let (nodos, inicio) = arbol(b, salida.len())?;
    let mut e = Emisor::nuevo(salida);
    if let Nodo::Hoja(p) = nodos[0] {
        // Árbol degenerado: cada símbolo ocupa 0 bits.
        while !e.lleno() {
            e.simbolo(p);
        }
        return Ok(());
    }
    let k = profundidad(&nodos, K_MAX).max(1);
    let t = tabla(&nodos, k);
    let mascara = (1u64 << k) - 1;
    let mut bits = Bits {
        b: &b[inicio..],
        pos: 0,
        acum: 0,
        n: 0,
    };
    while !e.lleno() {
        bits.cargar();
        let mut nodo = 0u32;
        if bits.n >= k {
            match t[(bits.acum & mascara) as usize] {
                Entrada::Hoja(p, largo) => {
                    bits.acum >>= largo;
                    bits.n -= largo as u32;
                    e.simbolo(p);
                    continue;
                }
                Entrada::Nodo(n) => {
                    bits.acum >>= k;
                    bits.n -= k;
                    nodo = n;
                }
            }
        }
        // Bit a bit, desde `nodo`, hasta una hoja.
        loop {
            match nodos[nodo as usize] {
                Nodo::Hoja(p) => {
                    e.simbolo(p);
                    break;
                }
                Nodo::Interno(h) => {
                    let Some(v) = bits.bit() else {
                        return corrupto("los bits de Huffman se acaban antes de tiempo");
                    };
                    nodo = h[v as usize];
                }
            }
        }
    }
    Ok(())
}
