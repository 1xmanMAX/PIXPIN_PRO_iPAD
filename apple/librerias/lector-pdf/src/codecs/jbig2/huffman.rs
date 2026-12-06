//! Tablas de Huffman de JBIG2 (anexo B): las 15 estándar (B.5), las de los segmentos de tablas (B.2), la asignación
//! de códigos (B.3) y la lectura (B.4); y el lector de bits MSB primero de las variantes Huffman/MMR.

/// Un lector de bits (MSB primero) sobre los datos de un segmento.
pub struct Bits<'a> {
    pub d: &'a [u8],
    pub pos: usize,
}

impl<'a> Bits<'a> {
    pub fn nuevo(d: &'a [u8]) -> Bits<'a> {
        Bits { d, pos: 0 }
    }
    #[inline]
    pub fn bit(&mut self) -> Option<u32> {
        let i = self.pos >> 3;
        let b = *self.d.get(i)?;
        let v = (b >> (7 - (self.pos & 7))) & 1;
        self.pos += 1;
        Some(v as u32)
    }
    pub fn bits(&mut self, n: u32) -> Option<u64> {
        let mut v = 0u64;
        for _ in 0..n {
            v = (v << 1) | self.bit()? as u64;
        }
        Some(v)
    }
    pub fn alinear(&mut self) {
        self.pos = (self.pos + 7) & !7;
    }
    pub fn byte(&self) -> usize {
        self.pos.div_ceil(8)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Tipo {
    Normal,
    Bajo,
    Oob,
}

#[derive(Clone, Debug)]
struct Linea {
    preflen: u32,
    rangelen: u32,
    rangelow: i64,
    tipo: Tipo,
}

/// Una tabla ya con sus códigos asignados (decodificación canónica por largos).
#[derive(Clone, Debug)]
pub struct Tabla {
    lineas: Vec<Linea>,
    /// Por largo: (primer código, índices de líneas con ese largo en orden).
    por_largo: Vec<(u32, Vec<usize>)>,
}

/// Resultado de leer: un valor o el fuera de banda.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Valor {
    V(i64),
    Oob,
}

impl Tabla {
    fn de_lineas(lineas: Vec<Linea>) -> Option<Tabla> {
        // B.3.
        let max = lineas.iter().map(|l| l.preflen).max().unwrap_or(0);
        if max > 32 {
            return None;
        }
        let mut cuenta = vec![0u32; max as usize + 2];
        for l in &lineas {
            cuenta[l.preflen as usize] += 1;
        }
        cuenta[0] = 0;
        let mut por_largo = vec![(0u32, Vec::new()); max as usize + 1];
        let mut primero = 0u32;
        for largo in 1..=max as usize {
            primero = (primero + cuenta[largo - 1]) << 1;
            let mut v = Vec::new();
            for (i, l) in lineas.iter().enumerate() {
                if l.preflen as usize == largo {
                    v.push(i);
                }
            }
            por_largo[largo] = (primero, v);
        }
        Some(Tabla { lineas, por_largo })
    }

    pub fn leer(&self, b: &mut Bits) -> Option<Valor> {
        let mut codigo = 0u32;
        for largo in 1..self.por_largo.len() {
            codigo = (codigo << 1) | b.bit()?;
            let (primero, ref v) = self.por_largo[largo];
            if codigo >= primero && ((codigo - primero) as usize) < v.len() {
                let l = &self.lineas[v[(codigo - primero) as usize]];
                return match l.tipo {
                    Tipo::Oob => Some(Valor::Oob),
                    Tipo::Bajo => Some(Valor::V(l.rangelow - b.bits(l.rangelen)? as i64)),
                    Tipo::Normal => Some(Valor::V(l.rangelow + b.bits(l.rangelen)? as i64)),
                };
            }
        }
        None
    }

    /// Un valor que no puede ser OOB.
    pub fn valor(&self, b: &mut Bits) -> Option<i64> {
        match self.leer(b)? {
            Valor::V(v) => Some(v),
            Valor::Oob => None,
        }
    }

    /// Una tabla con códigos de largo fijo `n` para los valores 0..cuantos (los ID de símbolo de 6.5.8.2.3).
    pub fn fija(n: u32, cuantos: usize) -> Option<Tabla> {
        let lineas = (0..cuantos).map(|i| Linea { preflen: n, rangelen: 0, rangelow: i as i64, tipo: Tipo::Normal }).collect();
        Tabla::de_lineas(lineas)
    }

    /// Una tabla de los largos de prefijo de cada valor 0..n (la de ID de símbolos, 7.4.3.1.7).
    pub fn de_largos(largos: &[u32]) -> Option<Tabla> {
        let lineas = largos.iter().enumerate().map(|(i, &l)| Linea { preflen: l, rangelen: 0, rangelow: i as i64, tipo: Tipo::Normal }).collect();
        Tabla::de_lineas(lineas)
    }

    /// Una tabla de un segmento de tablas (B.2).
    pub fn de_segmento(d: &[u8]) -> Option<Tabla> {
        if d.len() < 9 {
            return None;
        }
        let f = d[0];
        let oob = f & 1 != 0;
        let htps = ((f >> 1) & 7) as u32 + 1;
        let htrs = ((f >> 4) & 7) as u32 + 1;
        let low = i32::from_be_bytes([d[1], d[2], d[3], d[4]]) as i64;
        let high = i32::from_be_bytes([d[5], d[6], d[7], d[8]]) as i64;
        let mut b = Bits::nuevo(&d[9..]);
        let mut lineas = Vec::new();
        let mut cur = low;
        while cur < high {
            let preflen = b.bits(htps)? as u32;
            let rangelen = b.bits(htrs)? as u32;
            if rangelen > 32 || lineas.len() > 65536 {
                return None;
            }
            lineas.push(Linea { preflen, rangelen, rangelow: cur, tipo: Tipo::Normal });
            cur += 1i64 << rangelen;
        }
        let p = b.bits(htps)? as u32;
        lineas.push(Linea { preflen: p, rangelen: 32, rangelow: low - 1, tipo: Tipo::Bajo });
        let p = b.bits(htps)? as u32;
        lineas.push(Linea { preflen: p, rangelen: 32, rangelow: high, tipo: Tipo::Normal });
        if oob {
            let p = b.bits(htps)? as u32;
            lineas.push(Linea { preflen: p, rangelen: 0, rangelow: 0, tipo: Tipo::Oob });
        }
        Tabla::de_lineas(lineas)
    }

    /// Las tablas estándar B.1 a B.15 (`n` de 1 a 15).
    pub fn estandar(n: usize) -> Option<&'static Tabla> {
        static T: std::sync::OnceLock<Vec<Tabla>> = std::sync::OnceLock::new();
        T.get_or_init(|| ESTANDAR.iter().map(|t| construir(t)).collect()).get(n.checked_sub(1)?)
    }
}

/// (preflen, rangelen, rangelow) de cada línea, en el orden de la tabla; rangelen 32 con `B` = línea baja,
/// `O` = la de fuera de banda.
type Lin = (u32, u32, i64, char);

fn construir(t: &[Lin]) -> Tabla {
    let lineas = t
        .iter()
        .map(|&(p, r, low, k)| Linea { preflen: p, rangelen: r, rangelow: low, tipo: if k == 'B' { Tipo::Bajo } else if k == 'O' { Tipo::Oob } else { Tipo::Normal } })
        .collect();
    Tabla::de_lineas(lineas).expect("tabla estándar")
}

const N: char = 'N';
const B: char = 'B';
const O: char = 'O';

// Tablas B.1–B.15 de T.88 (2000), tal cual: largo del prefijo, bits del rango y el valor más bajo de cada línea.
static ESTANDAR: [&[Lin]; 15] = [
    // B.1
    &[(1, 4, 0, N), (2, 8, 16, N), (3, 16, 272, N), (3, 32, 65808, N)],
    // B.2
    &[(1, 0, 0, N), (2, 0, 1, N), (3, 0, 2, N), (4, 3, 3, N), (5, 6, 11, N), (6, 32, 75, N), (6, 0, 0, O)],
    // B.3
    &[(8, 8, -256, N), (1, 0, 0, N), (2, 0, 1, N), (3, 0, 2, N), (4, 3, 3, N), (5, 6, 11, N), (8, 32, -257, B), (7, 32, 75, N), (6, 0, 0, O)],
    // B.4
    &[(1, 0, 1, N), (2, 0, 2, N), (3, 0, 3, N), (4, 3, 4, N), (5, 6, 12, N), (5, 32, 76, N)],
    // B.5
    &[(7, 8, -255, N), (1, 0, 1, N), (2, 0, 2, N), (3, 0, 3, N), (4, 3, 4, N), (5, 6, 12, N), (7, 32, -256, B), (6, 32, 76, N)],
    // B.6
    &[
        (5, 10, -2048, N),
        (4, 9, -1024, N),
        (4, 8, -512, N),
        (4, 7, -256, N),
        (5, 6, -128, N),
        (5, 5, -64, N),
        (4, 5, -32, N),
        (2, 7, 0, N),
        (3, 7, 128, N),
        (3, 8, 256, N),
        (4, 9, 512, N),
        (4, 10, 1024, N),
        (6, 32, -2049, B),
        (6, 32, 2048, N),
    ],
    // B.7
    &[
        (4, 9, -1024, N),
        (3, 8, -512, N),
        (4, 7, -256, N),
        (5, 6, -128, N),
        (5, 5, -64, N),
        (4, 5, -32, N),
        (4, 5, 0, N),
        (5, 5, 32, N),
        (5, 6, 64, N),
        (4, 7, 128, N),
        (3, 8, 256, N),
        (3, 9, 512, N),
        (3, 10, 1024, N),
        (5, 32, -1025, B),
        (5, 32, 2048, N),
    ],
    // B.8
    &[
        (8, 3, -15, N),
        (9, 1, -7, N),
        (8, 1, -5, N),
        (9, 0, -3, N),
        (7, 0, -2, N),
        (4, 0, -1, N),
        (2, 1, 0, N),
        (5, 0, 2, N),
        (6, 0, 3, N),
        (3, 4, 4, N),
        (6, 1, 20, N),
        (4, 4, 22, N),
        (4, 5, 38, N),
        (5, 6, 70, N),
        (5, 7, 134, N),
        (6, 7, 262, N),
        (7, 8, 390, N),
        (6, 10, 646, N),
        (9, 32, -16, B),
        (9, 32, 1670, N),
        (2, 0, 0, O),
    ],
    // B.9
    &[
        (8, 4, -31, N),
        (9, 2, -15, N),
        (8, 2, -11, N),
        (9, 1, -7, N),
        (7, 1, -5, N),
        (4, 1, -3, N),
        (3, 1, -1, N),
        (3, 1, 1, N),
        (5, 1, 3, N),
        (6, 1, 5, N),
        (3, 5, 7, N),
        (6, 2, 39, N),
        (4, 5, 43, N),
        (4, 6, 75, N),
        (5, 7, 139, N),
        (5, 8, 267, N),
        (6, 8, 523, N),
        (7, 9, 779, N),
        (6, 11, 1291, N),
        (9, 32, -32, B),
        (9, 32, 3339, N),
        (2, 0, 0, O),
    ],
    // B.10
    &[
        (7, 4, -21, N),
        (8, 0, -5, N),
        (7, 0, -4, N),
        (5, 0, -3, N),
        (2, 2, -2, N),
        (5, 0, 2, N),
        (6, 0, 3, N),
        (7, 0, 4, N),
        (8, 0, 5, N),
        (2, 6, 6, N),
        (5, 5, 70, N),
        (6, 5, 102, N),
        (6, 6, 134, N),
        (6, 7, 198, N),
        (6, 8, 326, N),
        (6, 9, 582, N),
        (6, 10, 1094, N),
        (7, 11, 2118, N),
        (8, 32, -22, B),
        (8, 32, 4166, N),
        (2, 0, 0, O),
    ],
    // B.11
    &[(1, 0, 1, N), (2, 1, 2, N), (4, 0, 4, N), (4, 1, 5, N), (5, 1, 7, N), (5, 2, 9, N), (6, 2, 13, N), (7, 2, 17, N), (7, 3, 21, N), (7, 4, 29, N), (7, 5, 45, N), (7, 6, 77, N), (7, 32, 141, N)],
    // B.12
    &[(1, 0, 1, N), (2, 0, 2, N), (3, 1, 3, N), (5, 0, 5, N), (5, 1, 6, N), (6, 1, 8, N), (7, 0, 10, N), (7, 1, 11, N), (7, 2, 13, N), (7, 3, 17, N), (7, 4, 25, N), (8, 5, 41, N), (8, 32, 73, N)],
    // B.13
    &[(1, 0, 1, N), (3, 0, 2, N), (4, 0, 3, N), (5, 0, 4, N), (4, 1, 5, N), (3, 3, 7, N), (6, 1, 15, N), (6, 2, 17, N), (6, 3, 21, N), (6, 4, 29, N), (6, 5, 45, N), (7, 6, 77, N), (7, 32, 141, N)],
    // B.14
    &[(3, 0, -2, N), (3, 0, -1, N), (1, 0, 0, N), (3, 0, 1, N), (3, 0, 2, N)],
    // B.15
    &[
        (7, 4, -24, N),
        (6, 2, -8, N),
        (5, 1, -4, N),
        (4, 0, -2, N),
        (3, 0, -1, N),
        (1, 0, 0, N),
        (3, 0, 1, N),
        (4, 0, 2, N),
        (5, 1, 3, N),
        (6, 2, 5, N),
        (7, 4, 9, N),
        (7, 32, -25, B),
        (7, 32, 25, N),
    ],
];

#[cfg(test)]
mod pruebas {
    use super::*;

    fn codigos(t: &Tabla) -> Vec<(usize, u32, u32)> {
        let mut v = Vec::new();
        for (largo, (primero, ls)) in t.por_largo.iter().enumerate() {
            for (k, &i) in ls.iter().enumerate() {
                v.push((i, largo as u32, primero + k as u32));
            }
        }
        v.sort();
        v
    }

    /// Los códigos que asigna B.3 coinciden con las columnas «Encoding» de las tablas de B.5.
    #[test]
    fn codigos_de_las_estandar() {
        let c = codigos(Tabla::estandar(3).unwrap());
        assert_eq!(c[0], (0, 8, 0b11111110));
        assert_eq!(c[6], (6, 8, 0b11111111));
        assert_eq!(c[7], (7, 7, 0b1111110));
        assert_eq!(c[8], (8, 6, 0b111110));
        let c = codigos(Tabla::estandar(8).unwrap());
        assert_eq!(c[0], (0, 8, 0b11111100));
        assert_eq!(c[3], (3, 9, 0b111111101));
        assert_eq!(c[20], (20, 2, 0b01));
        assert_eq!(c[17], (17, 6, 0b111101));
        let c = codigos(Tabla::estandar(10).unwrap());
        assert_eq!(c[1], (1, 8, 0b11111100));
        assert_eq!(c[9], (9, 2, 0b01));
        assert_eq!(c[17], (17, 7, 0b1111101));
        let c = codigos(Tabla::estandar(15).unwrap());
        assert_eq!(c[0], (0, 7, 0b1111100));
        assert_eq!(c[12], (12, 7, 0b1111111));
        let c = codigos(Tabla::estandar(7).unwrap());
        assert_eq!(c[1], (1, 3, 0b000));
        assert_eq!(c[14], (14, 5, 0b11111));
    }

    /// El ejemplo de B.4: la tabla B.1 transmitida como segmento.
    #[test]
    fn tabla_de_segmento() {
        let d = [0x42, 0, 0, 0, 0, 0, 0x01, 0x01, 0x10, 0x49, 0x23, 0x81, 0x80];
        let t = Tabla::de_segmento(&d).unwrap();
        let c = codigos(&t);
        assert_eq!(c, vec![(0, 1, 0), (1, 2, 0b10), (2, 3, 0b110), (4, 3, 0b111)]);
        // 10 + 8 bits (VAL - 16): 10 00000101 → 21.
        let datos = [0b1000_0001, 0b0100_0000];
        assert_eq!(t.valor(&mut Bits::nuevo(&datos)), Some(21));
    }

    /// El ejemplo 1 de 7.4.3.1.7: los largos de los RUNCODE.
    #[test]
    fn runcodes_del_ejemplo() {
        let largos = [5, 0, 0, 3, 3, 5, 3, 2, 5, 3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 3, 5, 0];
        let t = Tabla::de_largos(&largos).unwrap();
        let c = codigos(&t);
        let busca = |i: usize| c.iter().find(|x| x.0 == i).map(|x| (x.1, x.2)).unwrap();
        assert_eq!(busca(0), (5, 0b11100));
        assert_eq!(busca(7), (2, 0b00));
        assert_eq!(busca(32), (3, 0b110));
        assert_eq!(busca(33), (5, 0b11111));
    }
}
