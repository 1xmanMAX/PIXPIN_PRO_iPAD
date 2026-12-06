//! **CCITT G3/G4** (`CCITTFaxDecode`, ISO 32000-1 7.4.6), propio, escrito desde ITU-T T.4 (07/2003) y T.6 (11/88):
//! codificación unidimensional (Huffman modificado, 4.1 de T.4), bidimensional (READ modificado, 4.2 de T.4 y 2.2 de
//! T.6, con los modos de paso, horizontal y vertical), el modo sin comprimir (tabla 5/T.4), los códigos de fin de
//! línea con relleno, la marca de 1D/2D de las líneas mixtas, el fin de bloque (EOFB) y el de la transmisión (RTC).
//!
//! Tolerante: una línea rota en G3 con EOL se salta hasta el siguiente EOL (como manda T.4 ante errores); en G4 se
//! para y lo que falta queda en blanco. Las tablas de códigos son las 2, 3a y 3b de T.4, copiadas del texto de la
//! recomendación por `herramientas/tablas-t4.py`.

/// Los parámetros de `/DecodeParms` (7.4.6, tabla 11).
#[derive(Debug, Clone)]
pub struct Parametros {
    /// < 0: G4 puro; 0: G3 unidimensional; > 0: G3 mixto (1D y 2D).
    pub k: i32,
    pub columnas: u32,
    /// 0: hasta que se acaben los datos o el fin de bloque.
    pub filas: u32,
    pub alineado: bool,
    pub fin_de_linea: bool,
    pub fin_de_bloque: bool,
    pub negro_es_1: bool,
    /// Tope de filas contra archivos malos (sin `/Rows` una fila en blanco cuesta un bit).
    pub max_filas: u32,
}

impl Default for Parametros {
    fn default() -> Self {
        Parametros { k: 0, columnas: 1728, filas: 0, alineado: false, fin_de_linea: false, fin_de_bloque: true, negro_es_1: false, max_filas: 1 << 15 }
    }
}

/// El resultado: filas de bits empaquetadas (cada una ocupa `columnas.div_ceil(8)` bytes) con la convención del
/// PDF: con `negro_es_1 = false`, el 0 es negro.
#[derive(Debug, Clone, Default)]
pub struct Salida {
    pub datos: Vec<u8>,
    pub filas: u32,
    /// Líneas que no se pudieron decodificar enteras.
    pub errores: u32,
    /// Bytes consumidos (con el EOFB, si venía).
    pub bytes_usados: usize,
}

struct Bits<'a> {
    d: &'a [u8],
    pos: usize,
}

impl<'a> Bits<'a> {
    #[inline]
    fn mirar(&self, n: u32) -> u32 {
        debug_assert!(n <= 24);
        let i = self.pos >> 3;
        let b = |k: usize| self.d.get(i + k).copied().unwrap_or(0) as u32;
        let v = (b(0) << 24) | (b(1) << 16) | (b(2) << 8) | b(3);
        (v << (self.pos & 7)) >> (32 - n)
    }
    #[inline]
    fn saltar(&mut self, n: u32) {
        self.pos += n as usize;
    }
    #[inline]
    fn bit(&mut self) -> u32 {
        let v = self.mirar(1);
        self.pos += 1;
        v
    }
    fn fin(&self) -> bool {
        self.pos >= self.d.len() * 8
    }
    fn alinear(&mut self) {
        self.pos = (self.pos + 7) & !7;
    }
    /// Si viene un EOL (once ceros o más y un uno), lo consume y dice que sí.
    fn eol(&mut self) -> bool {
        if self.mirar(11) != 0 || self.fin() {
            return false;
        }
        let ini = self.pos;
        // Ceros de relleno: cualquier cantidad (T.4 4.1.3), con un tope contra la basura.
        let mut ceros = 0;
        while self.mirar(1) == 0 && !self.fin() && ceros < 4096 {
            self.pos += 1;
            ceros += 1;
        }
        if self.fin() || self.mirar(1) == 0 {
            self.pos = ini;
            return false;
        }
        self.pos += 1;
        true
    }
    /// Busca el siguiente EOL (para recuperarse de una línea rota).
    fn buscar_eol(&mut self) -> bool {
        while !self.fin() {
            if self.mirar(12) == 1 {
                self.pos += 12;
                return true;
            }
            self.pos += 1;
        }
        false
    }
}

/// Tabla de consulta: con los próximos `ancho` bits, (largo del código, corrida); largo 0 = código no válido.
struct Tabla {
    ancho: u32,
    t: Vec<(u8, u16)>,
}

impl Tabla {
    fn nueva(ancho: u32, codigos: &[(u16, u8, u16)]) -> Tabla {
        let mut t = vec![(0u8, 0u16); 1 << ancho];
        for &(c, l, r) in codigos {
            let l = l as u32;
            let base = (c as usize) << (ancho - l);
            for s in 0..(1usize << (ancho - l)) {
                t[base | s] = (l as u8, r);
            }
        }
        Tabla { ancho, t }
    }
}

fn tablas() -> &'static (Tabla, Tabla) {
    static T: std::sync::OnceLock<(Tabla, Tabla)> = std::sync::OnceLock::new();
    T.get_or_init(|| (Tabla::nueva(12, &BLANCOS), Tabla::nueva(13, &NEGROS)))
}

/// Una corrida entera (códigos de complemento + el de terminación) del color dado.
#[inline]
fn corrida(b: &mut Bits, negro: bool) -> Option<u32> {
    let (tb, tn) = tablas();
    let t = if negro { tn } else { tb };
    let mut total = 0u32;
    loop {
        let (l, r) = t.t[b.mirar(t.ancho) as usize];
        if l == 0 {
            return None;
        }
        b.saltar(l as u32);
        total += r as u32;
        if r < 64 {
            return Some(total);
        }
        if total > 1 << 20 {
            return None;
        }
    }
}

/// Los cambios de color de una línea: posiciones donde empieza una corrida de color distinto al anterior (el primero,
/// a negro). Un cambio repetido en el mismo sitio se anula.
#[inline]
fn poner(c: &mut Vec<u32>, x: u32) {
    if c.last() == Some(&x) {
        c.pop();
    } else {
        c.push(x);
    }
}

enum Fin {
    Linea,
    /// EOFB o RTC: no hay más.
    Bloque,
}

/// Modo sin comprimir (tabla 5/T.4 y 4/T.6), desde `a0`: devuelve la nueva posición y el color de lo que sigue.
fn sin_comprimir(b: &mut Bits, cur: &mut Vec<u32>, mut a0: u32, col: u32) -> Option<(u32, u32)> {
    let color_en = |c: &Vec<u32>| (c.len() % 2) as u32;
    let pel = |cur: &mut Vec<u32>, a0: &mut u32, negro: u32| {
        if *a0 < col {
            if color_en(cur) != negro {
                poner(cur, *a0);
            }
            *a0 += 1;
        }
    };
    for _ in 0..(col as usize + 64) * 2 {
        let v = b.mirar(12);
        let ceros = v.leading_zeros() - 20;
        if ceros <= 4 {
            b.saltar(ceros + 1);
            for _ in 0..ceros {
                pel(cur, &mut a0, 0);
            }
            pel(cur, &mut a0, 1);
        } else if ceros == 5 {
            b.saltar(6);
            for _ in 0..5 {
                pel(cur, &mut a0, 0);
            }
        } else if ceros <= 10 {
            b.saltar(ceros + 1);
            for _ in 0..ceros - 6 {
                pel(cur, &mut a0, 0);
            }
            let t = b.bit();
            if color_en(cur) != t {
                poner(cur, a0.min(col));
            }
            return Some((a0, t));
        } else {
            return None;
        }
    }
    None
}

fn linea_1d(b: &mut Bits, cur: &mut Vec<u32>, col: u32) -> Option<()> {
    let mut a = 0u32;
    let mut negro = false;
    while a < col {
        if b.mirar(12) == 0x00F {
            // 000000001111: entrada al modo sin comprimir en una línea 1D.
            b.saltar(12);
            let (na, t) = sin_comprimir(b, cur, a, col)?;
            a = na;
            negro = t == 1;
            continue;
        }
        let r = corrida(b, negro)?;
        a = (a + r).min(col);
        poner(cur, a);
        negro = !negro;
    }
    Some(())
}

fn linea_2d(b: &mut Bits, refe: &[u32], cur: &mut Vec<u32>, col: u32) -> Result<Fin, ()> {
    let mut a0: i64 = -1;
    let mut color = 0usize; // 0 blanco, 1 negro
    let mut bi = 0usize;
    let n = refe.len();
    let mut vueltas = 0u32;
    while a0 < col as i64 {
        vueltas += 1;
        if vueltas > 4 * col + 64 {
            return Err(());
        }
        // b1: el primer cambio de la línea de referencia a la derecha de a0 y del color contrario al de a0.
        while bi > 0 && refe[bi - 1] as i64 > a0 {
            bi -= 1;
        }
        while bi + 1 < n && (refe[bi] as i64 <= a0 || bi % 2 != color) {
            bi += 1;
        }
        let b1 = refe[bi.min(n - 1)];
        let b2 = refe[(bi + 1).min(n - 1)];
        let v = b.mirar(7);
        let d: i64 = if v & 0x40 != 0 {
            b.saltar(1);
            0
        } else if v >> 4 == 0b011 {
            b.saltar(3);
            1
        } else if v >> 4 == 0b010 {
            b.saltar(3);
            -1
        } else if v >> 4 == 0b001 {
            // Horizontal: dos corridas, la del color de a0 y la contraria.
            b.saltar(3);
            let ini = a0.max(0) as u32;
            let r1 = corrida(b, color == 1).ok_or(())?;
            let r2 = corrida(b, color == 0).ok_or(())?;
            let a1 = (ini + r1).min(col);
            let a2 = (a1 + r2).min(col);
            poner(cur, a1);
            poner(cur, a2);
            a0 = a2 as i64;
            continue;
        } else if v >> 3 == 0b0001 {
            // Paso: a0 salta debajo de b2 sin cambiar de color.
            b.saltar(4);
            a0 = b2 as i64;
            continue;
        } else if v >> 1 == 0b000011 {
            b.saltar(6);
            2
        } else if v >> 1 == 0b000010 {
            b.saltar(6);
            -2
        } else if v == 0b0000011 {
            b.saltar(7);
            3
        } else if v == 0b0000010 {
            b.saltar(7);
            -3
        } else if v == 0b0000001 {
            // Extensión: 0000001xxx; 111 es el modo sin comprimir.
            if b.mirar(10) & 7 != 7 {
                return Err(());
            }
            b.saltar(10);
            let (na, t) = sin_comprimir(b, cur, a0.max(0) as u32, col).ok_or(())?;
            a0 = na as i64;
            color = t as usize;
            continue;
        } else {
            // 0000000...: un EOL a media línea (EOFB en G4, o datos rotos).
            if b.mirar(12) == 1 {
                return if a0 <= 0 && cur.is_empty() { Ok(Fin::Bloque) } else { Err(()) };
            }
            return Err(());
        };
        let a1 = b1 as i64 + d;
        if a1 < 0 || a1 > col as i64 || (a1 < a0) {
            return Err(());
        }
        poner(cur, a1 as u32);
        a0 = a1;
        color ^= 1;
    }
    Ok(Fin::Linea)
}

/// Pinta una fila de bits a partir de sus cambios. `negro` es el valor del bit de los píxeles negros.
fn pintar_fila(fila: &mut [u8], cambios: &[u32], col: u32, negro: bool) {
    let fondo = if negro { 0u8 } else { 0xFF };
    fila.fill(fondo);
    let mut i = 0;
    while i < cambios.len() {
        let a = cambios[i].min(col);
        let z = cambios.get(i + 1).copied().unwrap_or(col).min(col);
        if a < z {
            rellenar(fila, a as usize, z as usize, negro);
        }
        i += 2;
    }
}

#[inline]
fn rellenar(fila: &mut [u8], a: usize, z: usize, uno: bool) {
    let (ba, bz) = (a / 8, (z - 1) / 8);
    let ma = 0xFFu8 >> (a % 8);
    let mz = 0xFFu8 << (7 - (z - 1) % 8);
    let pon = |f: &mut [u8], i: usize, m: u8| {
        if uno {
            f[i] |= m
        } else {
            f[i] &= !m
        }
    };
    if ba == bz {
        pon(fila, ba, ma & mz);
    } else {
        pon(fila, ba, ma);
        fila[ba + 1..bz].fill(if uno { 0xFF } else { 0 });
        pon(fila, bz, mz);
    }
}

/// Decodifica un flujo CCITT entero.
pub fn decodificar(datos: &[u8], p: &Parametros) -> Salida {
    let col = p.columnas.clamp(1, 1 << 16);
    let bytes_fila = (col as usize).div_ceil(8);
    // Como mucho 64 MB de salida.
    let max_filas = if p.filas > 0 { p.filas.min(p.max_filas) } else { p.max_filas }.min(((1usize << 26) / bytes_fila).max(1) as u32);
    let mut b = Bits { d: datos, pos: 0 };
    let mut salida = Salida::default();
    let mut refe: Vec<u32> = vec![col, col, col];
    let mut cur: Vec<u32> = Vec::with_capacity(64);
    let mut fila = vec![0u8; bytes_fila];
    let negro = p.negro_es_1;
    while salida.filas < max_filas {
        if b.fin() {
            break;
        }
        // Alineado a byte: en G4 y en MH sin EOL, cada línea empieza en un byte; con EOL, los ceros de relleno van
        // delante del EOL (que acaba en el byte) y los consume el propio EOL: alinear antes podría partirlo.
        let mut hubo_eol = p.k >= 0 && (p.fin_de_linea || !p.alineado) && b.eol();
        if p.alineado && !hubo_eol {
            b.alinear();
            hubo_eol = b.eol();
        }
        if hubo_eol && p.k >= 0 {
            // EOL seguido de otro EOL (con su marca 1D si es mixto): RTC, fin de la transmisión.
            let guarda = b.pos;
            if p.k > 0 && b.mirar(13) == 0x1001 {
                break;
            }
            if b.eol() {
                break;
            }
            b.pos = guarda;
        }
        if b.fin() {
            break;
        }
        let dos_d = match p.k {
            k if k < 0 => true,
            0 => false,
            _ => b.bit() == 0,
        };
        cur.clear();
        let ok = if dos_d {
            match linea_2d(&mut b, &refe, &mut cur, col) {
                Ok(Fin::Linea) => true,
                Ok(Fin::Bloque) => break,
                Err(()) => false,
            }
        } else {
            linea_1d(&mut b, &mut cur, col).is_some()
        };
        if !ok {
            salida.errores += 1;
            // T.4: tras un error, al siguiente EOL. En G4 (sin EOL) no hay cómo seguir.
            if p.k < 0 || !b.buscar_eol() {
                if !cur.is_empty() {
                    pintar_fila(&mut fila, &cur, col, negro);
                    salida.datos.extend_from_slice(&fila);
                    salida.filas += 1;
                }
                break;
            }
            // Se vuelve a mirar el EOL encontrado como inicio de la línea siguiente.
            b.pos -= 12;
            // La fila rota: se repite la anterior (lo que hacen los faxes).
            cur.clear();
            cur.extend(refe.iter().copied().filter(|&x| x < col));
        }
        pintar_fila(&mut fila, &cur, col, negro);
        salida.datos.extend_from_slice(&fila);
        salida.filas += 1;
        refe.clear();
        refe.extend(cur.iter().copied().filter(|&x| x < col));
        refe.extend_from_slice(&[col, col, col]);
        if b.pos > datos.len() * 8 + 16 {
            break;
        }
    }
    // El EOFB tras la última fila (G4), si está, se consume.
    if p.k < 0 && b.mirar(24) == 0x001001 {
        b.saltar(24);
    }
    salida.bytes_usados = b.pos.div_ceil(8).min(datos.len());
    // Con /Rows, lo que falta va en blanco.
    if p.filas > 0 && salida.filas < max_filas {
        pintar_fila(&mut fila, &[], col, negro);
        while salida.filas < max_filas {
            salida.datos.extend_from_slice(&fila);
            salida.filas += 1;
        }
    }
    salida
}

// Tablas 2/T.4 (terminación), 3a/T.4 (complemento) y 3b/T.4 (complemento ampliado, igual en los dos colores):
// (código, largo en bits, corrida).
const BLANCOS: [(u16, u8, u16); 104] = [
    (0b00110101, 8, 0),
    (0b000111, 6, 1),
    (0b0111, 4, 2),
    (0b1000, 4, 3),
    (0b1011, 4, 4),
    (0b1100, 4, 5),
    (0b1110, 4, 6),
    (0b1111, 4, 7),
    (0b10011, 5, 8),
    (0b10100, 5, 9),
    (0b00111, 5, 10),
    (0b01000, 5, 11),
    (0b001000, 6, 12),
    (0b000011, 6, 13),
    (0b110100, 6, 14),
    (0b110101, 6, 15),
    (0b101010, 6, 16),
    (0b101011, 6, 17),
    (0b0100111, 7, 18),
    (0b0001100, 7, 19),
    (0b0001000, 7, 20),
    (0b0010111, 7, 21),
    (0b0000011, 7, 22),
    (0b0000100, 7, 23),
    (0b0101000, 7, 24),
    (0b0101011, 7, 25),
    (0b0010011, 7, 26),
    (0b0100100, 7, 27),
    (0b0011000, 7, 28),
    (0b00000010, 8, 29),
    (0b00000011, 8, 30),
    (0b00011010, 8, 31),
    (0b00011011, 8, 32),
    (0b00010010, 8, 33),
    (0b00010011, 8, 34),
    (0b00010100, 8, 35),
    (0b00010101, 8, 36),
    (0b00010110, 8, 37),
    (0b00010111, 8, 38),
    (0b00101000, 8, 39),
    (0b00101001, 8, 40),
    (0b00101010, 8, 41),
    (0b00101011, 8, 42),
    (0b00101100, 8, 43),
    (0b00101101, 8, 44),
    (0b00000100, 8, 45),
    (0b00000101, 8, 46),
    (0b00001010, 8, 47),
    (0b00001011, 8, 48),
    (0b01010010, 8, 49),
    (0b01010011, 8, 50),
    (0b01010100, 8, 51),
    (0b01010101, 8, 52),
    (0b00100100, 8, 53),
    (0b00100101, 8, 54),
    (0b01011000, 8, 55),
    (0b01011001, 8, 56),
    (0b01011010, 8, 57),
    (0b01011011, 8, 58),
    (0b01001010, 8, 59),
    (0b01001011, 8, 60),
    (0b00110010, 8, 61),
    (0b00110011, 8, 62),
    (0b00110100, 8, 63),
    (0b11011, 5, 64),
    (0b10010, 5, 128),
    (0b010111, 6, 192),
    (0b0110111, 7, 256),
    (0b00110110, 8, 320),
    (0b00110111, 8, 384),
    (0b01100100, 8, 448),
    (0b01100101, 8, 512),
    (0b01101000, 8, 576),
    (0b01100111, 8, 640),
    (0b011001100, 9, 704),
    (0b011001101, 9, 768),
    (0b011010010, 9, 832),
    (0b011010011, 9, 896),
    (0b011010100, 9, 960),
    (0b011010101, 9, 1024),
    (0b011010110, 9, 1088),
    (0b011010111, 9, 1152),
    (0b011011000, 9, 1216),
    (0b011011001, 9, 1280),
    (0b011011010, 9, 1344),
    (0b011011011, 9, 1408),
    (0b010011000, 9, 1472),
    (0b010011001, 9, 1536),
    (0b010011010, 9, 1600),
    (0b011000, 6, 1664),
    (0b010011011, 9, 1728),
    (0b00000001000, 11, 1792),
    (0b00000001100, 11, 1856),
    (0b00000001101, 11, 1920),
    (0b000000010010, 12, 1984),
    (0b000000010011, 12, 2048),
    (0b000000010100, 12, 2112),
    (0b000000010101, 12, 2176),
    (0b000000010110, 12, 2240),
    (0b000000010111, 12, 2304),
    (0b000000011100, 12, 2368),
    (0b000000011101, 12, 2432),
    (0b000000011110, 12, 2496),
    (0b000000011111, 12, 2560),
];
const NEGROS: [(u16, u8, u16); 104] = [
    (0b0000110111, 10, 0),
    (0b010, 3, 1),
    (0b11, 2, 2),
    (0b10, 2, 3),
    (0b011, 3, 4),
    (0b0011, 4, 5),
    (0b0010, 4, 6),
    (0b00011, 5, 7),
    (0b000101, 6, 8),
    (0b000100, 6, 9),
    (0b0000100, 7, 10),
    (0b0000101, 7, 11),
    (0b0000111, 7, 12),
    (0b00000100, 8, 13),
    (0b00000111, 8, 14),
    (0b000011000, 9, 15),
    (0b0000010111, 10, 16),
    (0b0000011000, 10, 17),
    (0b0000001000, 10, 18),
    (0b00001100111, 11, 19),
    (0b00001101000, 11, 20),
    (0b00001101100, 11, 21),
    (0b00000110111, 11, 22),
    (0b00000101000, 11, 23),
    (0b00000010111, 11, 24),
    (0b00000011000, 11, 25),
    (0b000011001010, 12, 26),
    (0b000011001011, 12, 27),
    (0b000011001100, 12, 28),
    (0b000011001101, 12, 29),
    (0b000001101000, 12, 30),
    (0b000001101001, 12, 31),
    (0b000001101010, 12, 32),
    (0b000001101011, 12, 33),
    (0b000011010010, 12, 34),
    (0b000011010011, 12, 35),
    (0b000011010100, 12, 36),
    (0b000011010101, 12, 37),
    (0b000011010110, 12, 38),
    (0b000011010111, 12, 39),
    (0b000001101100, 12, 40),
    (0b000001101101, 12, 41),
    (0b000011011010, 12, 42),
    (0b000011011011, 12, 43),
    (0b000001010100, 12, 44),
    (0b000001010101, 12, 45),
    (0b000001010110, 12, 46),
    (0b000001010111, 12, 47),
    (0b000001100100, 12, 48),
    (0b000001100101, 12, 49),
    (0b000001010010, 12, 50),
    (0b000001010011, 12, 51),
    (0b000000100100, 12, 52),
    (0b000000110111, 12, 53),
    (0b000000111000, 12, 54),
    (0b000000100111, 12, 55),
    (0b000000101000, 12, 56),
    (0b000001011000, 12, 57),
    (0b000001011001, 12, 58),
    (0b000000101011, 12, 59),
    (0b000000101100, 12, 60),
    (0b000001011010, 12, 61),
    (0b000001100110, 12, 62),
    (0b000001100111, 12, 63),
    (0b0000001111, 10, 64),
    (0b000011001000, 12, 128),
    (0b000011001001, 12, 192),
    (0b000001011011, 12, 256),
    (0b000000110011, 12, 320),
    (0b000000110100, 12, 384),
    (0b000000110101, 12, 448),
    (0b0000001101100, 13, 512),
    (0b0000001101101, 13, 576),
    (0b0000001001010, 13, 640),
    (0b0000001001011, 13, 704),
    (0b0000001001100, 13, 768),
    (0b0000001001101, 13, 832),
    (0b0000001110010, 13, 896),
    (0b0000001110011, 13, 960),
    (0b0000001110100, 13, 1024),
    (0b0000001110101, 13, 1088),
    (0b0000001110110, 13, 1152),
    (0b0000001110111, 13, 1216),
    (0b0000001010010, 13, 1280),
    (0b0000001010011, 13, 1344),
    (0b0000001010100, 13, 1408),
    (0b0000001010101, 13, 1472),
    (0b0000001011010, 13, 1536),
    (0b0000001011011, 13, 1600),
    (0b0000001100100, 13, 1664),
    (0b0000001100101, 13, 1728),
    (0b00000001000, 11, 1792),
    (0b00000001100, 11, 1856),
    (0b00000001101, 11, 1920),
    (0b000000010010, 12, 1984),
    (0b000000010011, 12, 2048),
    (0b000000010100, 12, 2112),
    (0b000000010101, 12, 2176),
    (0b000000010110, 12, 2240),
    (0b000000010111, 12, 2304),
    (0b000000011100, 12, 2368),
    (0b000000011101, 12, 2432),
    (0b000000011110, 12, 2496),
    (0b000000011111, 12, 2560),
];
