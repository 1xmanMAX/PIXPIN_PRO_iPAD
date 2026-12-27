//! **LAZ**: los LAS comprimidos de LASzip. Cada trozo (unos 50 000 puntos) se
//! descomprime por su cuenta, asi que van todos los nucleos a la vez.
//!
//! El algoritmo es el de LASzip (Martin Isenburg, Apache 2.0): un
//! descodificador aritmetico con modelos que se adaptan y, por punto, lo que
//! cambia respecto al anterior. Escrito aqui para lo que hace falta al ver la
//! nube: posicion, intensidad, clase y color. En los formatos nuevos cada dato
//! va en su capa y las que no hacen falta (la hora, el angulo) ni se tocan; en
//! los viejos van trenzados y hay que pasar por todos.
//!
//! Lo que no se lee: la version 1 de la compresion (anterior a 2011).

use rayon::prelude::*;

use crate::bytes::{i32_en, u16_en, u32_en, u64_en};
use crate::las::{Escala, Formato};
use crate::recoger::{Recoger, Trozo};

type R<T> = Result<T, String>;

// ------------------------------------------------- el descodificador

const CORTO: u32 = 1 << 24;

struct Desc<'a> {
    b: &'a [u8],
    i: usize,
    valor: u32,
    largo: u32,
}

/// La probabilidad de un bit.
#[derive(Clone)]
struct Bit {
    ceros: u32,
    todos: u32,
    p: u32,
    quedan: u32,
    ciclo: u32,
}

impl Bit {
    fn nuevo() -> Self {
        Bit { ceros: 1, todos: 2, p: 1 << 12, quedan: 4, ciclo: 4 }
    }

    fn al_dia(&mut self) {
        self.todos += self.ciclo;
        if self.todos > 1 << 13 {
            self.todos = (self.todos + 1) >> 1;
            self.ceros = (self.ceros + 1) >> 1;
            if self.ceros == self.todos {
                self.todos += 1;
            }
        }
        let k = 0x8000_0000 / self.todos;
        self.p = self.ceros.wrapping_mul(k) >> (31 - 13);
        self.ciclo = ((5 * self.ciclo) >> 2).min(64);
        self.quedan = self.ciclo;
    }
}

/// Las probabilidades de `n` simbolos.
#[derive(Clone)]
struct Modelo {
    dist: Vec<u32>,
    cuenta: Vec<u32>,
    tabla: Vec<u32>,
    corre: u32,
    total: u32,
    ciclo: u32,
    quedan: u32,
}

impl Modelo {
    fn nuevo(n: usize) -> Self {
        let (mut tabla, mut corre) = (Vec::new(), 0);
        if n > 16 {
            let mut bits = 3;
            while n > 1 << (bits + 2) {
                bits += 1;
            }
            tabla = vec![0; (1 << bits) + 2];
            corre = 15 - bits as u32;
        }
        let mut m = Modelo { dist: vec![0; n], cuenta: vec![1; n], tabla, corre, total: 0, ciclo: n as u32, quedan: 0 };
        m.al_dia();
        m.ciclo = (n as u32 + 6) >> 1;
        m.quedan = m.ciclo;
        m
    }

    fn al_dia(&mut self) {
        let n = self.dist.len();
        self.total += self.ciclo;
        if self.total > 1 << 15 {
            self.total = 0;
            for c in &mut self.cuenta {
                *c = (*c + 1) >> 1;
                self.total += *c;
            }
        }
        let k = 0x8000_0000 / self.total;
        let mut suma = 0u32;
        if self.tabla.is_empty() {
            for (d, c) in self.dist.iter_mut().zip(&self.cuenta) {
                *d = k.wrapping_mul(suma) >> 16;
                suma += c;
            }
        } else {
            let mut s = 0;
            for i in 0..n {
                self.dist[i] = k.wrapping_mul(suma) >> 16;
                suma += self.cuenta[i];
                let w = (self.dist[i] >> self.corre) as usize;
                while s < w {
                    s += 1;
                    self.tabla[s] = i as u32 - 1;
                }
            }
            self.tabla[0] = 0;
            while s < self.tabla.len() - 1 {
                s += 1;
                self.tabla[s] = n as u32 - 1;
            }
        }
        self.ciclo = ((5 * self.ciclo) >> 2).min((n as u32 + 6) << 3);
        self.quedan = self.ciclo;
    }
}

impl<'a> Desc<'a> {
    fn nuevo(b: &'a [u8]) -> Self {
        let mut d = Desc { b, i: 0, valor: 0, largo: u32::MAX };
        for _ in 0..4 {
            d.valor = d.valor << 8 | d.byte();
        }
        d
    }

    fn byte(&mut self) -> u32 {
        let c = self.b.get(self.i).copied().unwrap_or(0);
        self.i += 1;
        u32::from(c)
    }

    /// Si se paso del final: el trozo esta roto.
    fn roto(&self) -> bool {
        self.i > self.b.len() + 8
    }

    #[inline]
    fn normal(&mut self) {
        while self.largo < CORTO {
            self.valor = self.valor << 8 | self.byte();
            self.largo <<= 8;
            if self.largo == 0 {
                self.largo = u32::MAX;
            }
        }
    }

    fn bit(&mut self, m: &mut Bit) -> u32 {
        let x = m.p * (self.largo >> 13);
        let s = u32::from(self.valor >= x);
        if s == 0 {
            self.largo = x;
            m.ceros += 1;
        } else {
            self.valor -= x;
            self.largo -= x;
        }
        self.normal();
        m.quedan -= 1;
        if m.quedan == 0 {
            m.al_dia();
        }
        s
    }

    #[inline]
    fn simbolo(&mut self, m: &mut Modelo) -> u32 {
        let n = m.dist.len();
        let mut y = self.largo;
        self.largo >>= 15;
        let (mut s, x);
        if m.tabla.is_empty() {
            s = 0;
            let (mut bajo, mut hasta) = (0, n);
            let mut k = n >> 1;
            while k != s {
                let z = self.largo.wrapping_mul(m.dist[k]);
                if z > self.valor {
                    hasta = k;
                    y = z;
                } else {
                    s = k;
                    bajo = z;
                }
                k = (s + hasta) >> 1;
            }
            x = bajo;
        } else {
            let dv = self.valor / self.largo;
            let t = ((dv >> m.corre) as usize).min(m.tabla.len() - 2);
            s = m.tabla[t] as usize;
            let mut hasta = m.tabla[t + 1] as usize + 1;
            while hasta > s + 1 {
                let k = (s + hasta) >> 1;
                if m.dist[k] > dv { hasta = k } else { s = k }
            }
            x = m.dist[s].wrapping_mul(self.largo);
            if s != n - 1 {
                y = m.dist[s + 1].wrapping_mul(self.largo);
            }
        }
        self.valor = self.valor.wrapping_sub(x);
        self.largo = y.wrapping_sub(x);
        self.normal();
        m.cuenta[s] += 1;
        m.quedan -= 1;
        if m.quedan == 0 {
            m.al_dia();
        }
        s as u32
    }

    fn bits(&mut self, n: u32) -> u32 {
        if n > 19 {
            let bajo = self.corto();
            return self.bits(n - 16) << 16 | bajo;
        }
        self.largo >>= n;
        let s = self.valor / self.largo.max(1);
        self.valor = self.valor.wrapping_sub(self.largo.wrapping_mul(s));
        self.normal();
        s
    }

    fn corto(&mut self) -> u32 {
        self.largo >>= 16;
        let s = self.valor / self.largo.max(1);
        self.valor = self.valor.wrapping_sub(self.largo.wrapping_mul(s));
        self.normal();
        s & 0xFFFF
    }

    fn entero(&mut self) -> u32 {
        let bajo = self.corto();
        self.corto() << 16 | bajo
    }
}

/// Un entero que se dice por lo que se aparta de uno previsto.
struct Entero {
    bits: u32,
    k: u32,
    cuantos: Vec<Modelo>,
    cero: Bit,
    corr: Vec<Modelo>,
}

impl Entero {
    fn nuevo(bits: u32, contextos: usize) -> Self {
        Entero {
            bits,
            k: 0,
            cuantos: vec![Modelo::nuevo(bits as usize + 1); contextos],
            cero: Bit::nuevo(),
            corr: (1..=bits).map(|i| Modelo::nuevo(1 << i.min(8))).collect(),
        }
    }

    #[inline]
    fn leer(&mut self, d: &mut Desc, previsto: i32, contexto: usize) -> i32 {
        self.k = d.simbolo(&mut self.cuantos[contexto]);
        let k = self.k;
        let c = if k == 0 {
            d.bit(&mut self.cero) as i32
        } else if k < 32 {
            let m = &mut self.corr[k as usize - 1];
            let mut c = d.simbolo(m);
            if k > 8 {
                c = c << (k - 8) | d.bits(k - 8);
            }
            if c >= 1 << (k - 1) { c as i32 + 1 } else { c as i32 - ((1i64 << k) - 1) as i32 }
        } else {
            i32::MIN
        };
        let v = previsto.wrapping_add(c);
        if self.bits == 32 {
            return v;
        }
        let vuelta = 1i32 << self.bits;
        if v < 0 {
            v + vuelta
        } else if v >= vuelta {
            v - vuelta
        } else {
            v
        }
    }
}

/// La mediana de lo ultimo, llevada al vuelo.
#[derive(Clone, Copy)]
struct Mediana {
    v: [i32; 5],
    alta: bool,
}

impl Mediana {
    const NUEVA: Mediana = Mediana { v: [0; 5], alta: true };

    fn poner(&mut self, x: i32) {
        let v = &mut self.v;
        if self.alta {
            if x < v[2] {
                v[4] = v[3];
                v[3] = v[2];
                if x < v[0] {
                    v[2] = v[1];
                    v[1] = v[0];
                    v[0] = x;
                } else if x < v[1] {
                    v[2] = v[1];
                    v[1] = x;
                } else {
                    v[2] = x;
                }
            } else {
                if x < v[3] {
                    v[4] = v[3];
                    v[3] = x;
                } else {
                    v[4] = x;
                }
                self.alta = false;
            }
        } else if v[2] < x {
            v[0] = v[1];
            v[1] = v[2];
            if v[4] < x {
                v[2] = v[3];
                v[3] = v[4];
                v[4] = x;
            } else if v[3] < x {
                v[2] = v[3];
                v[3] = x;
            } else {
                v[2] = x;
            }
        } else {
            if v[1] < x {
                v[0] = v[1];
                v[1] = x;
            } else {
                v[0] = x;
            }
            self.alta = true;
        }
    }
}

// ------------------------------------------- los datos de cada punto

/// Que contexto toca segun que retorno es (`r`) de cuantos (`n`).
const RETORNO: [[u8; 8]; 8] = [
    [15, 14, 13, 12, 11, 10, 9, 8],
    [14, 0, 1, 3, 6, 10, 10, 9],
    [13, 1, 2, 4, 7, 11, 11, 10],
    [12, 3, 4, 5, 8, 12, 12, 11],
    [11, 6, 7, 8, 9, 13, 13, 12],
    [10, 10, 11, 12, 13, 14, 14, 13],
    [9, 10, 11, 12, 13, 14, 15, 14],
    [8, 9, 10, 11, 12, 13, 14, 15],
];

const RETORNO_14: [[u8; 16]; 16] = [
    [0, 1, 2, 3, 4, 5, 3, 4, 4, 5, 5, 5, 5, 5, 5, 5],
    [1, 0, 1, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3, 3],
    [2, 1, 2, 4, 4, 4, 4, 4, 4, 4, 4, 3, 3, 3, 3, 3],
    [3, 3, 4, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4],
    [4, 3, 4, 4, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4],
    [5, 3, 4, 4, 4, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4],
    [3, 3, 4, 4, 4, 4, 5, 4, 4, 4, 4, 4, 4, 4, 4, 4],
    [4, 3, 4, 4, 4, 4, 4, 5, 4, 4, 4, 4, 4, 4, 4, 4],
    [4, 3, 4, 4, 4, 4, 4, 4, 5, 4, 4, 4, 4, 4, 4, 4],
    [5, 3, 4, 4, 4, 4, 4, 4, 4, 5, 4, 4, 4, 4, 4, 4],
    [5, 3, 4, 4, 4, 4, 4, 4, 4, 4, 5, 4, 4, 4, 4, 4],
    [5, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 4, 4, 4],
    [5, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5, 4, 4],
    [5, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5, 4],
    [5, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5, 5],
    [5, 3, 3, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 4, 5, 5],
];

/// El contexto de la Y y la Z segun lo que costo la X.
fn por_bits(k: u32, tope: u32, solo: bool) -> usize {
    (u32::from(solo) + if k < tope { k & !1 } else { tope }) as usize
}

fn modelos(n: usize) -> Vec<Modelo> {
    vec![Modelo::nuevo(256); n]
}

/// El punto de los formatos 0 a 5, version 2.
struct Punto10 {
    r: [u8; 20],
    intensidades: [u16; 16],
    mx: [Mediana; 16],
    my: [Mediana; 16],
    alturas: [i32; 8],
    cambia: Modelo,
    angulo: Vec<Modelo>,
    banderas: Vec<Option<Modelo>>,
    clase: Vec<Option<Modelo>>,
    datos: Vec<Option<Modelo>>,
    i_int: Entero,
    i_fuente: Entero,
    dx: Entero,
    dy: Entero,
    z: Entero,
}

fn de256(v: &mut [Option<Modelo>], i: usize) -> &mut Modelo {
    v[i].get_or_insert_with(|| Modelo::nuevo(256))
}

impl Punto10 {
    fn nuevo(r: &[u8]) -> Self {
        let mut p = Punto10 {
            r: r.try_into().unwrap(),
            intensidades: [0; 16],
            mx: [Mediana::NUEVA; 16],
            my: [Mediana::NUEVA; 16],
            alturas: [0; 8],
            cambia: Modelo::nuevo(64),
            angulo: modelos(2),
            banderas: vec![None; 256],
            clase: vec![None; 256],
            datos: vec![None; 256],
            i_int: Entero::nuevo(16, 4),
            i_fuente: Entero::nuevo(16, 1),
            dx: Entero::nuevo(32, 2),
            dy: Entero::nuevo(32, 22),
            z: Entero::nuevo(32, 20),
        };
        p.r[12..14].fill(0);
        p
    }

    fn sigue(&mut self, d: &mut Desc) {
        let c = d.simbolo(&mut self.cambia);
        if c & 32 != 0 {
            self.r[14] = d.simbolo(de256(&mut self.banderas, usize::from(self.r[14]))) as u8;
        }
        let (r, n) = (usize::from(self.r[14] & 7), usize::from(self.r[14] >> 3 & 7));
        let (m, l) = (usize::from(RETORNO[n][r]), n.abs_diff(r));
        if c & 16 != 0 {
            let v = self.i_int.leer(d, i32::from(self.intensidades[m]), m.min(3));
            self.intensidades[m] = v as u16;
        }
        if c != 0 {
            self.r[12..14].copy_from_slice(&self.intensidades[m].to_le_bytes());
        }
        if c & 8 != 0 {
            self.r[15] = d.simbolo(de256(&mut self.clase, usize::from(self.r[15]))) as u8;
        }
        if c & 4 != 0 {
            let v = d.simbolo(&mut self.angulo[usize::from(self.r[14] >> 6 & 1)]) as u8;
            self.r[16] = self.r[16].wrapping_add(v);
        }
        if c & 2 != 0 {
            self.r[17] = d.simbolo(de256(&mut self.datos, usize::from(self.r[17]))) as u8;
        }
        if c & 1 != 0 {
            let v = self.i_fuente.leer(d, i32::from(u16_en(&self.r, 18)), 0);
            self.r[18..20].copy_from_slice(&(v as u16).to_le_bytes());
        }
        let solo = n == 1;
        let dx = self.dx.leer(d, self.mx[m].v[2], usize::from(solo));
        self.mx[m].poner(dx);
        self.mas(0, dx);
        let dy = self.dy.leer(d, self.my[m].v[2], por_bits(self.dx.k, 20, solo));
        self.my[m].poner(dy);
        self.mas(4, dy);
        let z = self.z.leer(d, self.alturas[l], por_bits((self.dx.k + self.dy.k) / 2, 18, solo));
        self.alturas[l] = z;
        self.r[8..12].copy_from_slice(&z.to_le_bytes());
    }

    fn mas(&mut self, i: usize, d: i32) {
        let v = i32_en(&self.r, i).wrapping_add(d);
        self.r[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }
}

const MULTI: i32 = 500;
const MULTI_MENOS: i32 = -10;
const MULTI_IGUAL: i32 = MULTI - MULTI_MENOS + 1;
const MULTI_ENTERO: i32 = MULTI - MULTI_MENOS + 2;

/// La hora, version 2: no se usa, pero hay que pasar por ella.
struct Hora {
    cual: usize,
    otra: usize,
    horas: [i64; 4],
    pasos: [i32; 4],
    raros: [i32; 4],
    multi: Modelo,
    sin_paso: Modelo,
    i: Entero,
}

impl Hora {
    fn nueva(r: &[u8]) -> Self {
        Hora {
            cual: 0,
            otra: 0,
            horas: [u64_en(r, 0) as i64, 0, 0, 0],
            pasos: [0; 4],
            raros: [0; 4],
            multi: Modelo::nuevo((MULTI - MULTI_MENOS + 6) as usize),
            sin_paso: Modelo::nuevo(6),
            i: Entero::nuevo(32, 9),
        }
    }

    fn entera(&mut self, d: &mut Desc) {
        self.otra = (self.otra + 1) & 3;
        let alto = self.i.leer(d, (self.horas[self.cual] >> 32) as i32, 8);
        self.horas[self.otra] = i64::from(alto) << 32 | i64::from(d.entero());
        self.cual = self.otra;
        self.pasos[self.cual] = 0;
        self.raros[self.cual] = 0;
    }

    fn sigue(&mut self, d: &mut Desc) {
        // Cambiar de serie y volver a mirar, como mucho unas pocas veces.
        for _ in 0..8 {
            let c = self.cual;
            if self.pasos[c] == 0 {
                match d.simbolo(&mut self.sin_paso) {
                    0 => {}
                    1 => {
                        self.pasos[c] = self.i.leer(d, 0, 0);
                        self.horas[c] = self.horas[c].wrapping_add(i64::from(self.pasos[c]));
                        self.raros[c] = 0;
                    }
                    2 => self.entera(d),
                    m => {
                        self.cual = (c + m as usize - 2) & 3;
                        continue;
                    }
                }
                return;
            }
            let m = d.simbolo(&mut self.multi) as i32;
            let paso = self.pasos[c];
            if m == 1 {
                let v = self.i.leer(d, paso, 1);
                self.horas[c] = self.horas[c].wrapping_add(i64::from(v));
                self.raros[c] = 0;
            } else if m < MULTI_IGUAL {
                let (previsto, contexto, raro) = if m == 0 {
                    (0, 7, true)
                } else if m < MULTI {
                    (m.wrapping_mul(paso), if m < 10 { 2 } else { 3 }, false)
                } else if m == MULTI {
                    (m.wrapping_mul(paso), 4, true)
                } else if MULTI - m > MULTI_MENOS {
                    ((MULTI - m).wrapping_mul(paso), 5, false)
                } else {
                    (MULTI_MENOS.wrapping_mul(paso), 6, true)
                };
                let v = self.i.leer(d, previsto, contexto);
                if raro {
                    self.raros[c] += 1;
                    if self.raros[c] > 3 {
                        self.pasos[c] = v;
                        self.raros[c] = 0;
                    }
                }
                self.horas[c] = self.horas[c].wrapping_add(i64::from(v));
            } else if m == MULTI_ENTERO {
                self.entera(d);
            } else if m > MULTI_ENTERO {
                self.cual = (c + (m - MULTI_ENTERO) as usize) & 3;
                continue;
            }
            return;
        }
    }
}

/// El color (lo mismo en la version 2 y en las capas de la 3).
struct ModelosColor {
    usa: Modelo,
    b: Vec<Modelo>,
}

impl ModelosColor {
    fn nuevos() -> Self {
        ModelosColor { usa: Modelo::nuevo(128), b: modelos(6) }
    }

    fn leer(&mut self, d: &mut Desc, u: [u16; 3]) -> [u16; 3] {
        let s = d.simbolo(&mut self.usa);
        let bajo = |v: u16| i32::from(v & 255);
        let alto = |v: u16| i32::from(v >> 8);
        let mut uno = |cual: usize, previsto: i32, de_antes: i32| -> i32 {
            if s >> cual & 1 == 0 {
                return de_antes;
            }
            i32::from((d.simbolo(&mut self.b[cual]) as u8).wrapping_add(previsto.clamp(0, 255) as u8))
        };
        let rb = uno(0, bajo(u[0]), bajo(u[0]));
        let ra = uno(1, alto(u[0]), alto(u[0]));
        let r = (rb | ra << 8) as u16;
        if s & 64 == 0 {
            return [r; 3];
        }
        let p = rb - bajo(u[0]);
        let gb = uno(2, p + bajo(u[1]), bajo(u[1]));
        let bb = uno(4, (p + gb - bajo(u[1])) / 2 + bajo(u[2]), bajo(u[2]));
        let p = ra - alto(u[0]);
        let ga = uno(3, p + alto(u[1]), alto(u[1]));
        let ba = uno(5, (p + ga - alto(u[1])) / 2 + alto(u[2]), alto(u[2]));
        [r, (gb | ga << 8) as u16, (bb | ba << 8) as u16]
    }
}

/// Los bytes de mas, version 2: tampoco se usan.
struct Bytes {
    antes: Vec<u8>,
    m: Vec<Modelo>,
}

// ------------------------------------------------ los formatos nuevos

/// Lo que se lleva de cada canal del escaner.
struct Canal {
    r: [u8; 30],
    cambio_la_hora: bool,
    intensidades: [u16; 8],
    mx: [Mediana; 12],
    my: [Mediana; 12],
    zs: [i32; 8],
    cambia: Vec<Modelo>,
    canal: Modelo,
    cuantos: Vec<Option<Modelo>>,
    cual: Vec<Option<Modelo>>,
    cual_igual: Modelo,
    clase: Vec<Option<Modelo>>,
    dx: Entero,
    dy: Entero,
    z: Entero,
    i: Entero,
}

impl Canal {
    fn nuevo(r: &[u8; 30]) -> Self {
        Canal {
            r: *r,
            cambio_la_hora: false,
            intensidades: [u16_en(r, 12); 8],
            mx: [Mediana::NUEVA; 12],
            my: [Mediana::NUEVA; 12],
            zs: [i32_en(r, 8); 8],
            cambia: vec![Modelo::nuevo(128); 8],
            canal: Modelo::nuevo(3),
            cuantos: vec![None; 16],
            cual: vec![None; 16],
            cual_igual: Modelo::nuevo(13),
            clase: vec![None; 64],
            dx: Entero::nuevo(32, 2),
            dy: Entero::nuevo(32, 22),
            z: Entero::nuevo(32, 20),
            i: Entero::nuevo(16, 4),
        }
    }
}

struct Capas<'a> {
    xy: Desc<'a>,
    z: Option<Desc<'a>>,
    clase: Option<Desc<'a>>,
    intensidad: Option<Desc<'a>>,
    color: Option<Desc<'a>>,
}

struct Punto14 {
    canal: usize,
    siempre: bool,
    canales: [Option<Box<Canal>>; 4],
}

impl Punto14 {
    /// El siguiente punto, y el contexto en que va su color.
    fn sigue(&mut self, c: &mut Capas) -> usize {
        let actual = self.canales[self.canal].as_mut().unwrap();
        let de16 = || Modelo::nuevo(16);
        let (rn, nn) = (actual.r[14] & 15, actual.r[14] >> 4);
        let contexto = usize::from(rn == 1)
            + if rn >= nn { 2 } else { 0 }
            + if actual.cambio_la_hora { 4 } else { 0 };
        let s = c.xy.simbolo(&mut actual.cambia[contexto]);
        if s & 64 != 0 {
            let otro = (self.canal + c.xy.simbolo(&mut actual.canal) as usize + 1) % 4;
            if self.canales[otro].is_none() {
                self.canales[otro] = Some(Box::new(Canal::nuevo(&self.canales[self.canal].as_ref().unwrap().r)));
            }
            self.canal = otro;
        }
        let a = self.canales[self.canal].as_mut().unwrap();
        let hora = s & 16 != 0;
        let (r0, n0) = (u32::from(a.r[14] & 15), u32::from(a.r[14] >> 4));
        let n = if s & 4 != 0 { c.xy.simbolo(a.cuantos[n0 as usize].get_or_insert_with(de16)) } else { n0 };
        let r = match s & 3 {
            0 => r0,
            1 => (r0 + 1) % 16,
            2 => (r0 + 15) % 16,
            _ if hora => c.xy.simbolo(a.cual[r0 as usize].get_or_insert_with(de16)),
            _ => (r0 + c.xy.simbolo(&mut a.cual_igual) + 2) % 16,
        };
        a.r[14] = (n << 4 | r) as u8;
        let m = usize::from(RETORNO_14[n as usize][r as usize]) << 1 | usize::from(hora);
        let l = (n.abs_diff(r) as usize).min(7);
        let vuelta = usize::from(r == 1) * 2 + usize::from(r >= n);
        let solo = n == 1;
        let dx = a.dx.leer(&mut c.xy, a.mx[m].v[2], usize::from(solo));
        a.mx[m].poner(dx);
        let x = i32_en(&a.r, 0).wrapping_add(dx);
        a.r[0..4].copy_from_slice(&x.to_le_bytes());
        let dy = a.dy.leer(&mut c.xy, a.my[m].v[2], por_bits(a.dx.k, 20, solo));
        a.my[m].poner(dy);
        let y = i32_en(&a.r, 4).wrapping_add(dy);
        a.r[4..8].copy_from_slice(&y.to_le_bytes());
        if let Some(d) = &mut c.z {
            let z = a.z.leer(d, a.zs[l], por_bits((a.dx.k + a.dy.k) / 2, 18, solo));
            a.zs[l] = z;
            a.r[8..12].copy_from_slice(&z.to_le_bytes());
        }
        if let Some(d) = &mut c.clase {
            let k = usize::from(a.r[16] & 31) << 1 | usize::from(vuelta == 3);
            a.r[16] = d.simbolo(de256(&mut a.clase, k)) as u8;
        }
        if let Some(d) = &mut c.intensidad {
            let k = vuelta << 1 | usize::from(hora);
            let v = a.i.leer(d, i32::from(a.intensidades[k]), vuelta) as u16;
            a.intensidades[k] = v;
            a.r[12..14].copy_from_slice(&v.to_le_bytes());
        }
        a.cambio_la_hora = hora;
        // Rarezas de LASzip, que hay que repetir: lo demas del punto solo se
        // entera del canal cuando cambia; si no, va con el primero.
        // (La version 4 ya lo arregla.)
        if s & 64 != 0 || self.siempre { self.canal } else { 0 }
    }
}

// ------------------------------------------------------- los trozos

struct Pieza {
    que: u16,
    ancho: usize,
    version: u16,
}

struct Ficha {
    compresor: u16,
    por_trozo: u32,
    piezas: Vec<Pieza>,
}

impl Ficha {
    fn leer(b: &[u8]) -> R<Ficha> {
        let cuantas = usize::from(u16_en(b, 32));
        let f = Ficha {
            compresor: u16_en(b, 0),
            por_trozo: u32_en(b, 12),
            piezas: (0..cuantas)
                .map(|i| 34 + i * 6)
                .map(|i| Pieza { que: u16_en(b, i), ancho: usize::from(u16_en(b, i + 2)), version: u16_en(b, i + 4) })
                .collect(),
        };
        if !(1..=3).contains(&f.compresor) || f.piezas.is_empty() {
            return Err("compresion de LAZ desconocida".into());
        }
        let vieja = f.piezas.iter().any(|p| match p.que {
            6 | 7 | 8 | 9 | 0 => p.version != 2 && !(p.que == 9 && p.version == 1),
            _ => p.version < 3,
        });
        if vieja {
            return Err("este LAZ usa una compresion antigua que no se lee".into());
        }
        Ok(f)
    }
}

/// Un trozo: donde empieza, cuantos bytes y que puntos.
struct Tramo {
    desde: usize,
    hasta: usize,
    primero: u64,
    puntos: u64,
}

fn tramos(b: &[u8], datos: usize, f: &Ficha, total: u64) -> R<Vec<Tramo>> {
    if f.compresor == 1 {
        return Ok(vec![Tramo { desde: datos, hasta: b.len(), primero: 0, puntos: total }]);
    }
    let desde = datos + 8;
    let mut tabla = u64_en(b, datos) as usize;
    if tabla <= datos || tabla >= b.len() {
        // Quien lo escribio no pudo volver atras: lo dejo al final.
        tabla = u64_en(b, b.len().saturating_sub(8)) as usize;
    }
    if tabla < desde || tabla + 8 > b.len() {
        return Err("al LAZ le falta la tabla de sus trozos".into());
    }
    let cuantos = u32_en(b, tabla + 4) as usize;
    let variable = f.por_trozo == u32::MAX;
    let mut d = Desc::nuevo(&b[tabla + 8..]);
    let mut e = Entero::nuevo(32, 2);
    let (mut v, mut en, mut primero) = (Vec::new(), desde, 0u64);
    let (mut puntos, mut bytes) = (0i32, 0i32);
    for _ in 0..cuantos {
        if variable {
            puntos = e.leer(&mut d, puntos, 0);
        }
        bytes = e.leer(&mut d, bytes, 1);
        let hasta = en + bytes as u32 as usize;
        if d.roto() || hasta > tabla {
            break;
        }
        let n = if variable { u64::from(puntos as u32) } else { u64::from(f.por_trozo) }.min(total - primero);
        v.push(Tramo { desde: en, hasta, primero, puntos: n });
        primero += n;
        en = hasta;
    }
    if v.is_empty() && total > 0 {
        return Err("la tabla de trozos del LAZ esta rota".into());
    }
    Ok(v)
}

pub fn leer(b: &[u8], datos: usize, ficha: &[u8], total: u64, e: Escala, f: Formato, r: &mut Recoger) -> R<()> {
    let ficha = Ficha::leer(ficha)?;
    let capas = ficha.piezas[0].que == 10;
    if capas != f.nuevo || (!capas && ficha.piezas[0].que != 6) {
        return Err("la ficha del LAZ no es la de su formato".into());
    }
    let tramos = tramos(b, datos, &ficha, total)?;
    let reparto = r.reparto(total);
    let hechos: Vec<Trozo> = tramos
        .par_iter()
        .map(|t| {
            let mut sale = Trozo::default();
            let trozo = &b[t.desde..t.hasta];
            let mut i = t.primero;
            let mut uno = |r: &[u8]| {
                if reparto.se_queda(i) {
                    sale.poner(e.punto(r, f));
                }
                i += 1;
            };
            if capas { trozo14(trozo, &ficha, t.puntos, f, &mut uno) } else { trozo10(trozo, &ficha, t.puntos, f, &mut uno) }
            sale
        })
        .collect();
    hechos.into_iter().for_each(|t| r.junta(t));
    Ok(())
}

fn trozo10(b: &[u8], ficha: &Ficha, puntos: u64, f: Formato, uno: &mut impl FnMut(&[u8])) {
    let largo: usize = ficha.piezas.iter().map(|p| p.ancho).sum();
    let Some(primero) = b.get(..largo).filter(|_| puntos > 0) else { return };
    enum Parte {
        Punto(Box<Punto10>),
        Hora(Box<Hora>),
        Color(Box<ModelosColor>, [u16; 3]),
        Bytes(Bytes),
    }
    let (mut partes, mut i) = (Vec::new(), 0);
    for p in &ficha.piezas {
        let r = &primero[i..i + p.ancho];
        partes.push(match p.que {
            6 if p.ancho == 20 => Parte::Punto(Box::new(Punto10::nuevo(r))),
            7 if p.ancho == 8 => Parte::Hora(Box::new(Hora::nueva(r))),
            8 => Parte::Color(Box::new(ModelosColor::nuevos()), [u16_en(r, 0), u16_en(r, 2), u16_en(r, 4)]),
            0 => Parte::Bytes(Bytes { antes: r.to_vec(), m: modelos(p.ancho) }),
            // Las formas de onda van las ultimas: hasta aqui se lee.
            _ => return,
        });
        i += p.ancho;
    }
    let mut r = primero.to_vec();
    uno(&r);
    let mut d = Desc::nuevo(&b[largo..]);
    for _ in 1..puntos {
        for p in &mut partes {
            match p {
                Parte::Punto(p) => {
                    p.sigue(&mut d);
                    r[..20].copy_from_slice(&p.r);
                }
                Parte::Hora(h) => h.sigue(&mut d),
                Parte::Color(m, u) => {
                    *u = m.leer(&mut d, *u);
                    if let Some(c) = f.color {
                        for (k, v) in u.iter().enumerate() {
                            r[c + k * 2..c + k * 2 + 2].copy_from_slice(&v.to_le_bytes());
                        }
                    }
                }
                Parte::Bytes(x) => {
                    for (a, m) in x.antes.iter_mut().zip(&mut x.m) {
                        *a = a.wrapping_add(d.simbolo(m) as u8);
                    }
                }
            }
        }
        if d.roto() {
            return;
        }
        uno(&r);
    }
}

fn trozo14(b: &[u8], ficha: &Ficha, puntos: u64, f: Formato, uno: &mut impl FnMut(&[u8])) {
    let largo: usize = ficha.piezas.iter().map(|p| p.ancho).sum();
    if puntos == 0 || b.len() < largo + 4 || largo < 30 {
        return;
    }
    let mut r = b[..largo].to_vec();
    uno(&r);
    // Detras del primero, cuantos son y lo que mide cada capa: las nueve del
    // punto, la del color y las que traiga cada pieza de mas.
    let mut i = largo + 4;
    let mut miden = Vec::new();
    for p in &ficha.piezas {
        let n = match p.que {
            10 => 9,
            12 => 2,
            14 => p.ancho,
            _ => 1,
        };
        for _ in 0..n {
            miden.push((p.que, u32_en(b, i) as usize));
            i += 4;
        }
    }
    let mut capas = Vec::new();
    for (que, n) in miden {
        let c = b.get(i..i + n).unwrap_or(&[]);
        i += n;
        capas.push((que, (!c.is_empty()).then(|| Desc::nuevo(c))));
    }
    let color = capas.iter().position(|(q, _)| matches!(q, 11 | 12)).and_then(|k| capas[k].1.take());
    let Some(xy) = capas[0].1.take() else {
        // Ni una coordenada cambia: todos en el mismo sitio.
        (1..puntos).for_each(|_| uno(&r));
        return;
    };
    let mut c = Capas { xy, z: capas[1].1.take(), clase: capas[2].1.take(), intensidad: capas[4].1.take(), color };
    let primero: [u8; 30] = r[..30].try_into().unwrap();
    let canal = usize::from(primero[15] >> 4 & 3);
    let mut p = Punto14 { canal, siempre: ficha.piezas[0].version >= 4, canales: [None, None, None, None] };
    p.canales[canal] = Some(Box::new(Canal::nuevo(&primero)));
    let mut modelos: [Option<Box<ModelosColor>>; 4] = [None, None, None, None];
    modelos[canal] = Some(Box::new(ModelosColor::nuevos()));
    let u = f.color.map_or([0; 3], |k| [u16_en(&r, k), u16_en(&r, k + 2), u16_en(&r, k + 4)]);
    let mut ultimos = [u; 4];
    let mut de_antes = canal;
    for _ in 1..puntos {
        let contexto = p.sigue(&mut c);
        r[..30].copy_from_slice(&p.canales[p.canal].as_ref().unwrap().r);
        if let (Some(d), Some(k)) = (&mut c.color, f.color) {
            // Al volver a un canal ya usado se compara con el del anterior: asi
            // lo hace LASzip.
            let mut con = de_antes;
            if de_antes != contexto {
                if modelos[contexto].is_none() {
                    ultimos[contexto] = ultimos[de_antes];
                    con = contexto;
                }
                de_antes = contexto;
            }
            let m = modelos[contexto].get_or_insert_with(|| Box::new(ModelosColor::nuevos()));
            ultimos[con] = m.leer(d, ultimos[con]);
            for (j, v) in ultimos[con].iter().enumerate() {
                r[k + j * 2..k + j * 2 + 2].copy_from_slice(&v.to_le_bytes());
            }
        }
        if c.xy.roto() {
            return;
        }
        uno(&r);
    }
}
