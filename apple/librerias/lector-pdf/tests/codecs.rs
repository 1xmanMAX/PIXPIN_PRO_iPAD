//! **Los decodificadores de imagen propios** (`codecs`): CCITT G3/G4, el MQ y JBIG2, con codificadores mínimos
//! escritos aquí desde las mismas recomendaciones (T.4/T.6 y T.88 anexo E) para generar casos de ida y vuelta, el
//! ejemplo del anexo H.1 de T.88 y mutaciones (ningún pánico, tiempo acotado).
//!
//! Con `CODECS_CORPUS=carpeta` las pruebas dejan además los casos generados (.bin/.json/.ref, .jb2/.ref) para la
//! prueba diferencial frente a los decodificadores de terceros (`examples/diferencial.rs`).

mod comun;
use comun::Azar;
use pixpinpdf::codecs::{ccitt, jbig2};
use std::time::{Duration, Instant};

// ---------- Mapas de bits de prueba ----------

/// Un mapa de bits (1 = negro), filas empaquetadas.
#[derive(Clone)]
struct Bm {
    w: usize,
    h: usize,
    d: Vec<u8>,
}

impl Bm {
    fn nuevo(w: usize, h: usize) -> Bm {
        Bm { w, h, d: vec![0; w.div_ceil(8) * h] }
    }
    fn fila(&self) -> usize {
        self.w.div_ceil(8)
    }
    fn px(&self, x: i64, y: i64) -> u32 {
        if x < 0 || y < 0 || x >= self.w as i64 || y >= self.h as i64 {
            return 0;
        }
        ((self.d[y as usize * self.fila() + x as usize / 8] >> (7 - x % 8)) & 1) as u32
    }
    fn poner(&mut self, x: usize, y: usize) {
        let f = self.fila();
        self.d[y * f + x / 8] |= 0x80 >> (x % 8);
    }
}

/// Imágenes variadas: texto falso (manchas), ruido, rayas, todo negro, todo blanco, líneas repetidas.
fn imagen(tipo: usize, w: usize, h: usize, az: &mut Azar) -> Bm {
    let mut b = Bm::nuevo(w, h);
    match tipo % 6 {
        0 => {
            for _ in 0..(w * h / 200).max(1) {
                let (x0, y0) = (az.hasta(w), az.hasta(h));
                let (ww, hh) = (1 + az.hasta(9), 1 + az.hasta(14));
                for y in y0..(y0 + hh).min(h) {
                    for x in x0..(x0 + ww).min(w) {
                        if az.hasta(5) != 0 {
                            b.poner(x, y);
                        }
                    }
                }
            }
        }
        1 => {
            let p = [2, 30, 50, 90][az.hasta(4)];
            for y in 0..h {
                for x in 0..w {
                    if az.hasta(100) < p {
                        b.poner(x, y);
                    }
                }
            }
        }
        2 => {
            let paso = 2 + az.hasta(8);
            for y in 0..h {
                for x in 0..w {
                    if (x + y) % paso < paso / 2 || (y / 7) % 3 == 0 && x % 11 < 3 {
                        b.poner(x, y);
                    }
                }
            }
        }
        3 => b.d.iter_mut().for_each(|v| *v = 0xFF),
        4 => {}
        _ => {
            // Filas repetidas (para TPGD) con cambios cada tanto.
            let mut patron: Vec<bool> = (0..w).map(|_| az.hasta(3) == 0).collect();
            for y in 0..h {
                if az.hasta(6) == 0 {
                    patron = (0..w).map(|_| az.hasta(3) == 0).collect();
                }
                for (x, &p) in patron.iter().enumerate() {
                    if p {
                        b.poner(x, y);
                    }
                }
            }
        }
    }
    // Los bits de relleno del final de cada fila, a 0.
    if w % 8 != 0 {
        let f = b.fila();
        let m = !(0xFFu8 >> (w % 8));
        for y in 0..h {
            b.d[y * f + f - 1] &= m;
        }
    }
    b
}

// ---------- Codificador CCITT (T.4 4.1/4.2, T.6) ----------

struct EscBits {
    v: Vec<u8>,
    n: usize,
}

impl EscBits {
    fn nuevo() -> EscBits {
        EscBits { v: Vec::new(), n: 0 }
    }
    fn poner(&mut self, codigo: u32, largo: u32) {
        for i in (0..largo).rev() {
            if self.n % 8 == 0 {
                self.v.push(0);
            }
            if (codigo >> i) & 1 == 1 {
                let l = self.v.len() - 1;
                self.v[l] |= 0x80 >> (self.n % 8);
            }
            self.n += 1;
        }
    }
    fn alinear(&mut self) {
        self.n = self.n.div_ceil(8) * 8;
    }
}

/// Las tablas 2 y 3 de T.4 (las mismas del decodificador, leídas de su texto con herramientas/tablas-t4.py).
fn tabla_t4(negro: bool) -> Vec<(u32, u32, u32)> {
    let src = include_str!("../src/codecs/ccitt.rs");
    let nombre = if negro { "const NEGROS" } else { "const BLANCOS" };
    let ini = src.find(nombre).unwrap();
    let fin = ini + src[ini..].find("];").unwrap();
    src[ini..fin]
        .lines()
        .filter_map(|l| {
            let l = l.trim().trim_start_matches('(').trim_end_matches("),");
            let p: Vec<&str> = l.split(", ").collect();
            if p.len() != 3 || !p[0].starts_with("0b") {
                return None;
            }
            Some((u32::from_str_radix(&p[0][2..], 2).ok()?, p[1].parse().ok()?, p[2].parse().ok()?))
        })
        .collect()
}

fn corrida(e: &mut EscBits, mut r: u32, negro: bool, t: &[(u32, u32, u32)]) {
    let busca = |v: u32| t.iter().find(|x| x.2 == v).copied().unwrap();
    while r >= 2560 {
        let c = busca(2560);
        e.poner(c.0, c.1);
        r -= 2560;
    }
    if r >= 64 {
        let c = busca(r / 64 * 64);
        e.poner(c.0, c.1);
        r %= 64;
    }
    let c = busca(r);
    e.poner(c.0, c.1);
    let _ = negro;
}

fn cambios(b: &Bm, y: usize) -> Vec<u32> {
    let mut v = Vec::new();
    let mut c = 0;
    for x in 0..b.w {
        let p = b.px(x as i64, y as i64);
        if p != c {
            v.push(x as u32);
            c = p;
        }
    }
    v
}

fn linea_1d(e: &mut EscBits, b: &Bm, y: usize, tb: &[(u32, u32, u32)], tn: &[(u32, u32, u32)]) {
    let ch = cambios(b, y);
    let mut a = 0u32;
    let mut negro = false;
    let mut pos = ch.iter().copied().chain(std::iter::once(b.w as u32));
    loop {
        let z = pos.next().unwrap();
        corrida(e, z - a, negro, if negro { tn } else { tb });
        a = z;
        negro = !negro;
        if a >= b.w as u32 {
            break;
        }
    }
}

fn linea_2d(e: &mut EscBits, b: &Bm, y: usize, refe: &[u32], tb: &[(u32, u32, u32)], tn: &[(u32, u32, u32)]) {
    let col = b.w as u32;
    let cur = cambios(b, y);
    let busca = |v: &[u32], a0: i64, color: usize| -> u32 {
        // El primer cambio a la derecha de a0 cuyo color (el de después) sea el contrario de `color`.
        for (i, &x) in v.iter().enumerate() {
            if x as i64 > a0 && i % 2 == color {
                return x;
            }
        }
        col
    };
    let sig = |v: &[u32], desde: u32| -> u32 { v.iter().copied().find(|&x| x > desde).unwrap_or(col) };
    let mut a0: i64 = -1;
    let mut color = 0usize;
    while a0 < col as i64 {
        let a1 = busca(&cur, a0, color);
        let a2 = sig(&cur, a1);
        let b1 = busca(refe, a0, color);
        let b2 = sig(refe, b1);
        if b2 < a1 {
            e.poner(0b0001, 4);
            a0 = b2 as i64;
        } else if (a1 as i64 - b1 as i64).abs() <= 3 {
            let d = a1 as i64 - b1 as i64;
            let (c, l) = match d {
                0 => (1, 1),
                1 => (0b011, 3),
                2 => (0b000011, 6),
                3 => (0b0000011, 7),
                -1 => (0b010, 3),
                -2 => (0b000010, 6),
                _ => (0b0000010, 7),
            };
            e.poner(c, l);
            a0 = a1 as i64;
            color ^= 1;
        } else {
            e.poner(0b001, 3);
            let ini = a0.max(0) as u32;
            corrida(e, a1 - ini, color == 1, if color == 1 { tn } else { tb });
            corrida(e, a2 - a1, color == 0, if color == 0 { tn } else { tb });
            a0 = a2 as i64;
        }
    }
}

/// Modo: 0 = G4; 1 = G3 1D con EOL; 2 = G3 mixto (K = 4) con EOL; 3 = MH alineado sin EOL; 4 = G4 alineado.
fn codificar_ccitt(b: &Bm, modo: u32, eofb: bool) -> Vec<u8> {
    let (tb, tn) = (tabla_t4(false), tabla_t4(true));
    let mut e = EscBits::nuevo();
    let mut refe: Vec<u32> = Vec::new();
    for y in 0..b.h {
        match modo {
            0 | 4 => {
                if modo == 4 {
                    e.alinear();
                }
                linea_2d(&mut e, b, y, &refe, &tb, &tn);
            }
            1 => {
                e.poner(1, 12);
                linea_1d(&mut e, b, y, &tb, &tn);
            }
            2 => {
                e.poner(1, 12);
                if y % 4 == 0 {
                    e.poner(1, 1);
                    linea_1d(&mut e, b, y, &tb, &tn);
                } else {
                    e.poner(0, 1);
                    linea_2d(&mut e, b, y, &refe, &tb, &tn);
                }
            }
            _ => {
                e.alinear();
                linea_1d(&mut e, b, y, &tb, &tn);
            }
        }
        refe = cambios(b, y);
    }
    if eofb && (modo == 0 || modo == 4) {
        e.poner(1, 12);
        e.poner(1, 12);
    }
    if modo == 1 || modo == 2 {
        for _ in 0..6 {
            e.poner(1, 12);
            if modo == 2 {
                e.poner(1, 1);
            }
        }
    }
    e.v
}

fn guardar(nombre: &str, cosas: &[(&str, &[u8])]) {
    if let Ok(dir) = std::env::var("CODECS_CORPUS") {
        std::fs::create_dir_all(&dir).unwrap();
        for (ext, d) in cosas {
            std::fs::write(format!("{dir}/{nombre}.{ext}"), d).unwrap();
        }
    }
}

#[test]
fn ccitt_ida_y_vuelta() {
    let mut az = Azar(0x1234_5678);
    let mut casos = 0;
    for tipo in 0..6 {
        for &(w, h) in &[(1usize, 3usize), (7, 5), (8, 8), (13, 40), (100, 50), (1728, 30), (2600, 12), (333, 120)] {
            let b = imagen(tipo, w, h, &mut az);
            for modo in 0..5u32 {
                let datos = codificar_ccitt(&b, modo, modo != 4);
                let p = ccitt::Parametros {
                    k: match modo {
                        0 | 4 => -1,
                        2 => 4,
                        _ => 0,
                    },
                    columnas: w as u32,
                    filas: h as u32,
                    alineado: modo >= 3,
                    fin_de_linea: modo == 1 || modo == 2,
                    fin_de_bloque: modo != 4,
                    negro_es_1: true,
                    ..Default::default()
                };
                let s = ccitt::decodificar(&datos, &p);
                assert_eq!(s.filas as usize, h, "tipo {tipo} {w}x{h} modo {modo}");
                assert!(s.datos == b.d, "tipo {tipo} {w}x{h} modo {modo}: no coincide");
                assert_eq!(s.errores, 0);
                let nombre = format!("propio-t{tipo}-{w}x{h}-m{modo}");
                let j = format!(
                    "{{\"K\":{},\"Columns\":{w},\"Rows\":{h},\"EncodedByteAlign\":{},\"EndOfLine\":{},\"EndOfBlock\":{}}}",
                    p.k, p.alineado, p.fin_de_linea, p.fin_de_bloque
                );
                guardar(&nombre, &[("bin", &datos), ("json", j.as_bytes()), ("ref", &b.d)]);
                casos += 1;
            }
        }
    }
    assert_eq!(casos, 6 * 8 * 5);
}

#[test]
fn ccitt_negro_es_cero_y_filas_que_faltan() {
    let mut az = Azar(99);
    let b = imagen(0, 64, 20, &mut az);
    let datos = codificar_ccitt(&b, 0, true);
    // BlackIs1 = false (lo normal en el PDF): el negro sale como 0.
    let p = ccitt::Parametros { k: -1, columnas: 64, filas: 20, ..Default::default() };
    let s = ccitt::decodificar(&datos, &p);
    assert!(s.datos.iter().zip(&b.d).all(|(x, y)| *x == !*y));
    // Con más filas de las que hay: las que faltan, en blanco.
    let p = ccitt::Parametros { k: -1, columnas: 64, filas: 25, ..Default::default() };
    let s = ccitt::decodificar(&datos, &p);
    assert_eq!(s.filas, 25);
    assert!(s.datos[20 * 8..].iter().all(|&v| v == 0xFF));
}

// ---------- Codificador MQ (T.88 E.2) ----------

const QE: [(u32, usize, usize, bool); 47] = {
    // La tabla E.1 (índice → Qe, NMPS, NLPS, SWITCH).
    [
        (0x5601, 1, 1, true),
        (0x3401, 2, 6, false),
        (0x1801, 3, 9, false),
        (0x0AC1, 4, 12, false),
        (0x0521, 5, 29, false),
        (0x0221, 38, 33, false),
        (0x5601, 7, 6, true),
        (0x5401, 8, 14, false),
        (0x4801, 9, 14, false),
        (0x3801, 10, 14, false),
        (0x3001, 11, 17, false),
        (0x2401, 12, 18, false),
        (0x1C01, 13, 20, false),
        (0x1601, 29, 21, false),
        (0x5601, 15, 14, true),
        (0x5401, 16, 14, false),
        (0x5101, 17, 15, false),
        (0x4801, 18, 16, false),
        (0x3801, 19, 17, false),
        (0x3401, 20, 18, false),
        (0x3001, 21, 19, false),
        (0x2801, 22, 19, false),
        (0x2401, 23, 20, false),
        (0x2201, 24, 21, false),
        (0x1C01, 25, 22, false),
        (0x1801, 26, 23, false),
        (0x1601, 27, 24, false),
        (0x1401, 28, 25, false),
        (0x1201, 29, 26, false),
        (0x1101, 30, 27, false),
        (0x0AC1, 31, 28, false),
        (0x09C1, 32, 29, false),
        (0x08A1, 33, 30, false),
        (0x0521, 34, 31, false),
        (0x0441, 35, 32, false),
        (0x02A1, 36, 33, false),
        (0x0221, 37, 34, false),
        (0x0141, 38, 35, false),
        (0x0111, 39, 36, false),
        (0x0085, 40, 37, false),
        (0x0049, 41, 38, false),
        (0x0025, 42, 39, false),
        (0x0015, 43, 40, false),
        (0x0009, 44, 41, false),
        (0x0005, 45, 42, false),
        (0x0001, 45, 43, false),
        (0x5601, 46, 46, false),
    ]
};

struct MqEnc {
    a: u32,
    c: u32,
    ct: u32,
    out: Vec<u8>,
}

impl MqEnc {
    fn nuevo() -> MqEnc {
        // INITENC: el byte de antes del primero (B) vale 0; se quita al final.
        MqEnc { a: 0x8000, c: 0, ct: 12, out: vec![0] }
    }
    fn b(&mut self) -> &mut u8 {
        self.out.last_mut().unwrap()
    }
    fn byte_out(&mut self) {
        if *self.b() == 0xFF {
            self.out.push((self.c >> 20) as u8);
            self.c &= 0xFFFFF;
            self.ct = 7;
        } else if self.c < 0x800_0000 {
            self.out.push((self.c >> 19) as u8);
            self.c &= 0x7FFFF;
            self.ct = 8;
        } else {
            *self.b() += 1;
            if *self.b() == 0xFF {
                self.c &= 0x7FF_FFFF;
                self.out.push((self.c >> 20) as u8);
                self.c &= 0xFFFFF;
                self.ct = 7;
            } else {
                self.out.push((self.c >> 19) as u8);
                self.c &= 0x7FFFF;
                self.ct = 8;
            }
        }
    }
    fn renorm(&mut self) {
        loop {
            self.a <<= 1;
            self.c <<= 1;
            self.ct -= 1;
            if self.ct == 0 {
                self.byte_out();
            }
            if self.a & 0x8000 != 0 {
                break;
            }
        }
    }
    /// `cx`: (índice, mps).
    fn bit(&mut self, cx: &mut (usize, u32), d: u32) {
        let (qe, nmps, nlps, sw) = QE[cx.0];
        if d == cx.1 {
            self.a -= qe;
            if self.a & 0x8000 == 0 {
                if self.a < qe {
                    self.a = qe;
                } else {
                    self.c += qe;
                }
                cx.0 = nmps;
                self.renorm();
            } else {
                self.c += qe;
            }
        } else {
            self.a -= qe;
            if self.a < qe {
                self.c += qe;
            } else {
                self.a = qe;
            }
            if sw {
                cx.1 = 1 - cx.1;
            }
            cx.0 = nlps;
            self.renorm();
        }
    }
    fn fin(mut self) -> Vec<u8> {
        // FLUSH (E.2.9): SETBITS y dos BYTEOUT; luego la marca 0xFF 0xAC.
        let t = self.c + self.a;
        self.c |= 0xFFFF;
        if self.c >= t {
            self.c -= 0x8000;
        }
        self.c <<= self.ct;
        self.byte_out();
        self.c <<= self.ct;
        self.byte_out();
        if *self.b() != 0xFF {
            self.out.push(0xFF);
        }
        self.out.push(0xAC);
        self.out.remove(0);
        self.out
    }
}

#[test]
fn mq_ida_y_vuelta() {
    let mut az = Azar(7);
    for ronda in 0..20 {
        let n = 1 + az.hasta(20000);
        let sesgo = az.hasta(100);
        let bits: Vec<(usize, u32)> = (0..n).map(|_| (az.hasta(4), (az.hasta(100) < sesgo) as u32)).collect();
        let mut e = MqEnc::nuevo();
        let mut cxe = [(0usize, 0u32); 4];
        for &(c, d) in &bits {
            e.bit(&mut cxe[c], d);
        }
        let datos = e.fin();
        let mut mq = pixpinpdf::codecs::mq::Mq::nuevo(&datos);
        let mut cxd = [0u8; 4];
        for (i, &(c, d)) in bits.iter().enumerate() {
            assert_eq!(mq.bit(&mut cxd[c]), d, "ronda {ronda}, decisión {i}");
        }
    }
}

// ---------- Codificador de regiones genéricas JBIG2 (6.2.5) ----------

const AT_NOM: [[(i64, i64); 4]; 4] = [[(3, -1), (-3, -1), (2, -2), (-2, -2)], [(3, -1), (0, 0), (0, 0), (0, 0)], [(2, -1), (0, 0), (0, 0), (0, 0)], [(2, -1), (0, 0), (0, 0), (0, 0)]];

/// El contexto en el mismo orden de bits que usa el decodificador (con los AT en sus huecos).
fn contexto(b: &Bm, t: usize, x: i64, y: i64, at: &[(i64, i64); 4]) -> usize {
    let p = |dx: i64, dy: i64| b.px(x + dx, y + dy);
    let a = |i: usize| b.px(x + at[i].0, y + at[i].1);
    (match t {
        0 => {
            (a(3) << 15)
                | (p(-1, -2) << 14)
                | (p(0, -2) << 13)
                | (p(1, -2) << 12)
                | (a(2) << 11)
                | (a(1) << 10)
                | (p(-2, -1) << 9)
                | (p(-1, -1) << 8)
                | (p(0, -1) << 7)
                | (p(1, -1) << 6)
                | (p(2, -1) << 5)
                | (a(0) << 4)
                | (p(-4, 0) << 3)
                | (p(-3, 0) << 2)
                | (p(-2, 0) << 1)
                | p(-1, 0)
        }
        1 => {
            let mut c = 0;
            for i in -1..=2 {
                c = (c << 1) | p(i, -2);
            }
            for i in -2..=2 {
                c = (c << 1) | p(i, -1);
            }
            c = (c << 1) | a(0);
            for i in -3..=-1 {
                c = (c << 1) | p(i, 0);
            }
            c
        }
        2 => {
            let mut c = 0;
            for i in -1..=1 {
                c = (c << 1) | p(i, -2);
            }
            for i in -2..=1 {
                c = (c << 1) | p(i, -1);
            }
            c = (c << 1) | a(0);
            for i in -2..=-1 {
                c = (c << 1) | p(i, 0);
            }
            c
        }
        _ => {
            let mut c = 0;
            for i in -3..=1 {
                c = (c << 1) | p(i, -1);
            }
            c = (c << 1) | a(0);
            for i in -4..=-1 {
                c = (c << 1) | p(i, 0);
            }
            c
        }
    }) as usize
}

fn codificar_generica(b: &Bm, t: usize, tpgd: bool, at: &[(i64, i64); 4]) -> Vec<u8> {
    let sltp = [0x9B25, 0x0795, 0x00E5, 0x0195][t];
    let mut e = MqEnc::nuevo();
    let mut cx = vec![(0usize, 0u32); 1 << 16];
    let mut ltp = 0;
    for y in 0..b.h as i64 {
        if tpgd {
            let tipica = (0..b.w as i64).all(|x| b.px(x, y) == b.px(x, y - 1));
            let nuevo = tipica as u32;
            e.bit(&mut cx[sltp], nuevo ^ ltp);
            ltp = nuevo;
            if tipica {
                continue;
            }
        }
        for x in 0..b.w as i64 {
            let c = contexto(b, t, x, y, at);
            e.bit(&mut cx[c], b.px(x, y));
        }
    }
    e.fin()
}

/// Un JBIG2 incrustado (como en un PDF): información de página, una región genérica inmediata y fin de página.
fn jbig2_generico(b: &Bm, t: usize, tpgd: bool, at: &[(i64, i64); 4], datos: &[u8]) -> Vec<u8> {
    let mut v = Vec::new();
    let seg = |v: &mut Vec<u8>, num: u32, tipo: u8, datos: &[u8]| {
        v.extend_from_slice(&num.to_be_bytes());
        v.push(tipo);
        v.push(0);
        v.push(1);
        v.extend_from_slice(&(datos.len() as u32).to_be_bytes());
        v.extend_from_slice(datos);
    };
    let mut pi = Vec::new();
    pi.extend_from_slice(&(b.w as u32).to_be_bytes());
    pi.extend_from_slice(&(b.h as u32).to_be_bytes());
    pi.extend_from_slice(&[0; 8]);
    pi.push(0);
    pi.extend_from_slice(&[0, 0]);
    seg(&mut v, 0, 48, &pi);
    let mut g = Vec::new();
    g.extend_from_slice(&(b.w as u32).to_be_bytes());
    g.extend_from_slice(&(b.h as u32).to_be_bytes());
    g.extend_from_slice(&[0; 8]);
    g.push(0);
    g.push(((t as u8) << 1) | if tpgd { 8 } else { 0 });
    for a in &at[..if t == 0 { 4 } else { 1 }] {
        g.push(a.0 as i8 as u8);
        g.push(a.1 as i8 as u8);
    }
    g.extend_from_slice(datos);
    seg(&mut v, 1, 38, &g);
    seg(&mut v, 2, 49, &[]);
    v
}

#[test]
fn jbig2_genericas_ida_y_vuelta() {
    let mut az = Azar(0xBEEF);
    for t in 0..4usize {
        for tipo in 0..6 {
            for &(w, h) in &[(1usize, 1usize), (9, 7), (64, 40), (333, 90), (1000, 20)] {
                for tpgd in [false, true] {
                    for at_raro in [false, true] {
                        let b = imagen(tipo, w, h, &mut az);
                        let mut at = AT_NOM[t];
                        if at_raro {
                            // Otros sitios válidos del campo de la figura 7.
                            at[0] = (-(az.hasta(5) as i64) - 1, 0);
                            if t == 0 {
                                at[1] = (az.hasta(9) as i64 - 4, -(az.hasta(3) as i64) - 1);
                                at[2] = (az.hasta(9) as i64 - 4, -2);
                                at[3] = (-7, -1);
                            }
                        }
                        let datos = codificar_generica(&b, t, tpgd, &at);
                        let j = jbig2_generico(&b, t, tpgd, &at, &datos);
                        let (m, err) = jbig2::decodificar_pdf(&j, None).expect("página");
                        assert_eq!(err, 0);
                        assert_eq!((m.w as usize, m.h as usize), (w, h));
                        assert!(m.d == b.d, "plantilla {t} tipo {tipo} {w}x{h} tpgd {tpgd} at {at:?}");
                        guardar(&format!("gen-t{t}-i{tipo}-{w}x{h}-{}-{}", tpgd as u8, at_raro as u8), &[("jb2", &j), ("ref", &b.d)]);
                    }
                }
            }
        }
    }
}

// ---------- T.88 anexo H.1 ----------

/// El flujo de ejemplo de H.1 (tres páginas: Huffman y MMR, aritmético, y refinamiento con agregación).
fn h1() -> Vec<u8> {
    let hex = include_str!("t88-h1.hex");
    hex.split_whitespace().map(|x| u8::from_str_radix(x, 16).unwrap()).collect()
}

fn huella(m: &jbig2::mapa::Mapa) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for &b in &m.d {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    h
}

#[test]
fn jbig2_ejemplo_h1() {
    let d = h1();
    assert_eq!(d.len(), 860);
    let (p1, e1) = jbig2::decodificar_archivo_pagina(&d, 1).unwrap();
    let (p2, e2) = jbig2::decodificar_archivo_pagina(&d, 2).unwrap();
    let (p3, e3) = jbig2::decodificar_archivo_pagina(&d, 3).unwrap();
    assert_eq!((e1, e2, e3), (0, 0, 0));
    assert_eq!((p1.w, p1.h), (64, 56));
    // La página 1 (Huffman y MMR) y la 2 (aritmética) codifican lo mismo.
    assert!(p1 == p2);
    assert_eq!((p3.w, p3.h), (37, 8));
    // El texto «capca» de la figura H.1 arriba a la izquierda (fila 1: la parte de arriba de las letras).
    let fila1: String = (0..41).map(|x| if p1.px(x, 1) == 1 { '#' } else { '.' }).collect();
    assert_eq!(fila1, ".....####....####...####....####....####.");
    // El marco de la región genérica.
    assert!((4..58).all(|x| p1.px(x, 11) == 1 && p1.px(x, 54) == 1));
    // La página 3 son las mismas letras, refinadas y agregadas.
    let fila0: String = (0..37).map(|x| if p3.px(x, 0) == 1 { '#' } else { '.' }).collect();
    assert_eq!(fila0, ".####....####...####....####....####.");
    assert_eq!(huella(&p1), huella(&p2));
}

// ---------- Mutaciones ----------

fn mutar(b: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut v = b.to_vec();
    for _ in 0..1 + az.hasta(5) {
        if v.is_empty() {
            break;
        }
        let p = az.hasta(v.len());
        match az.hasta(5) {
            0 => v[p] = az.sig() as u8,
            1 => v.truncate(p),
            2 => v[p] ^= 1 << az.hasta(8),
            3 => {
                let l = az.hasta(40).min(v.len() - p);
                v.drain(p..p + l);
            }
            _ => {
                let junk: Vec<u8> = (0..az.hasta(32)).map(|_| az.sig() as u8).collect();
                v.splice(p..p, junk);
            }
        }
    }
    v
}

#[test]
fn mutaciones_sin_panico() {
    let vueltas: usize = std::env::var("CODECS_FUZZ").ok().and_then(|x| x.parse().ok()).unwrap_or(3000);
    let mut az = Azar(0xC0DEC);
    let h1 = h1();
    let b = imagen(0, 200, 60, &mut az);
    let g4 = codificar_ccitt(&b, 0, true);
    let g3 = codificar_ccitt(&b, 2, true);
    let gen = jbig2_generico(&b, 0, true, &AT_NOM[0], &codificar_generica(&b, 0, true, &AT_NOM[0]));
    let mut peor = Duration::ZERO;
    for i in 0..vueltas {
        let t = Instant::now();
        let mut ultimo: Vec<u8> = Vec::new();
        match i % 4 {
            0 => {
                let m = mutar(&h1, &mut az);
                ultimo = m.clone();
                if let Ok(dir) = std::env::var("CODECS_ACTUAL") {
                    std::fs::write(format!("{dir}/actual.bin"), &m).unwrap();
                }
                for p in 1..=3 {
                    let _ = jbig2::decodificar_archivo_pagina(&m, p);
                }
            }
            1 => {
                let m = mutar(&gen, &mut az);
                ultimo = m.clone();
                if let Ok(dir) = std::env::var("CODECS_ACTUAL") {
                    std::fs::write(format!("{dir}/actual.bin"), &m).unwrap();
                }
                let _ = jbig2::decodificar_pdf(&m, None);
                // Los segmentos de H.1 sueltos, como si fueran los globales de un PDF.
                let _ = jbig2::decodificar_pdf(&m, Some(&h1[13..]));
            }
            2 => {
                let m = mutar(&g4, &mut az);
                let p = ccitt::Parametros { k: -1, columnas: 200, filas: if az.hasta(2) == 0 { 0 } else { 60 }, ..Default::default() };
                let _ = ccitt::decodificar(&m, &p);
            }
            _ => {
                let m = mutar(&g3, &mut az);
                let p = ccitt::Parametros { k: 4, columnas: 200, fin_de_linea: true, alineado: az.hasta(2) == 0, ..Default::default() };
                let _ = ccitt::decodificar(&m, &p);
            }
        }
        if t.elapsed() > Duration::from_secs(1) {
            if let Ok(dir) = std::env::var("CODECS_LENTO") {
                std::fs::write(format!("{dir}/lento-{i}.bin"), &ultimo).unwrap();
            }
            eprintln!("vuelta {i} (tipo {}): {:?}", i % 4, t.elapsed());
        }
        peor = peor.max(t.elapsed());
    }
    assert!(peor < Duration::from_secs(2), "la más lenta: {peor:?}");
}

// ---------- JPEG 2000 ----------

/// Casos pequeños codificados con OpenJPEG (vía Pillow) en `tests/jpx-casos.txt`: nombre, ancho, alto, con pérdida;
/// el JP2/J2K y las muestras que da OpenJPEG al decodificarlo (8 bits, entrelazadas, alfa al final).
fn casos_jpx() -> Vec<(String, u32, u32, bool, Vec<u8>, Vec<u8>)> {
    let t = include_str!("jpx-casos.txt");
    let l: Vec<&str> = t.lines().collect();
    let hex = |s: &str| (0..s.len() / 2).map(|i| u8::from_str_radix(&s[2 * i..2 * i + 2], 16).unwrap()).collect::<Vec<u8>>();
    l.chunks_exact(3)
        .map(|c| {
            let p: Vec<&str> = c[0].split(' ').collect();
            (p[0].to_string(), p[1].parse().unwrap(), p[2].parse().unwrap(), p[3] == "1", hex(c[1]), hex(c[2]))
        })
        .collect()
}

#[test]
fn jpx_casos_de_openjpeg() {
    use pixpinpdf::codecs::jpx;
    for (nombre, w, h, perdida, d, rf) in casos_jpx() {
        let im = jpx::decodificar(&d, &jpx::Opciones::default()).unwrap_or_else(|e| panic!("{nombre}: {e:?}"));
        assert_eq!((im.w, im.h), (w, h), "{nombre}");
        let n = im.n + im.alfa.is_some() as usize;
        let mut v = Vec::new();
        for i in 0..(w * h) as usize {
            v.extend_from_slice(&im.datos[i * im.n..(i + 1) * im.n]);
            if let Some(a) = &im.alfa {
                v.push(a[i]);
            }
        }
        assert_eq!(v.len(), rf.len(), "{nombre}: {n} canales");
        let max = v.iter().zip(&rf).map(|(a, b)| (*a as i32 - *b as i32).abs()).max().unwrap_or(0);
        // Sin pérdida: idéntico; con pérdida, el redondeo de los flotantes puede dar ±1.
        assert!(max <= perdida as i32, "{nombre}: diferencia máxima {max}");
    }
}

#[test]
fn jpx_a_menos_resolucion() {
    use pixpinpdf::codecs::jpx;
    let casos = casos_jpx();
    let (_, w, h, _, d, _) = casos.iter().find(|c| c.0 == "RGB-33x17-t0-o0").unwrap();
    let entera = jpx::decodificar(d, &jpx::Opciones::default()).unwrap();
    for r in 1..=3u32 {
        let im = jpx::decodificar(d, &jpx::Opciones { reducir: r, ..Default::default() }).unwrap();
        assert_eq!(im.reduccion, r);
        assert_eq!((im.w, im.h), (w.div_ceil(1 << r), h.div_ceil(1 << r)));
        // Cada píxel reducido se parece al de su zona en la entera (es el paso bajo de la ondícula).
        let mut dif = 0f64;
        for y in 0..im.h {
            for x in 0..im.w {
                let (sx, sy) = ((x << r).min(w - 1), (y << r).min(h - 1));
                let a = entera.datos[((sy * w + sx) * 3) as usize] as f64;
                let b = im.datos[((y * im.w + x) * 3) as usize] as f64;
                dif += (a - b).abs();
            }
        }
        assert!(dif / ((im.w * im.h) as f64) < 40.0, "reducción {r}: {}", dif / ((im.w * im.h) as f64));
    }
    // Con tope de píxeles, se reduce sola.
    let im = jpx::decodificar(d, &jpx::Opciones { max_pixeles: 100, ..Default::default() }).unwrap();
    assert!(im.w as u64 * im.h as u64 <= 100 && im.reduccion >= 2);
}

#[test]
fn jpx_mutaciones_sin_panico() {
    use pixpinpdf::codecs::jpx;
    let vueltas: usize = std::env::var("CODECS_FUZZ").ok().and_then(|x| x.parse().ok()).unwrap_or(3000);
    let casos = casos_jpx();
    let mut az = Azar(0x5EED_0F17);
    let mut peor = Duration::ZERO;
    for i in 0..vueltas {
        let base = &casos[i % casos.len()].4;
        let m = mutar(base, &mut az);
        let t = Instant::now();
        let _ = jpx::decodificar(&m, &jpx::Opciones { max_pixeles: 1 << 22, ..Default::default() });
        peor = peor.max(t.elapsed());
    }
    assert!(peor < Duration::from_secs(2), "la más lenta: {peor:?}");
}
