//! Los tipos RANGO y RANGO8 (especificación §6.5 y §6.6): un decodificador de rango sobre bytes con un modelo
//! adaptativo «cuasiestático» de 257 símbolos (los 256 bytes y el fin), con un total de frecuencias de 2^12.
//!
//! Toda la aritmética del estado es de 32 bits sin signo, módulo 2^32 (se usa `wrapping_*`): con datos rotos sale
//! basura, pero nunca un pánico ni un bucle sin fin (cada símbolo cuesta un número acotado de pasos).

use crate::error::{corrupto, Resultado};

const SIMBOLOS: usize = 257;
const FIN: usize = 256;
const BITS_TOTAL: u32 = 12;
const TOTAL: u32 = 1 << BITS_TOTAL;
const INTERVALO_MAX: i32 = 2000;
const EXTRA: u32 = 7;
const FONDO: u32 = 1 << 23;

/// El modelo de frecuencias. Las acumuladas que se usan para decodificar solo cambian al reescalar.
pub struct Modelo {
    acum: [u32; SIMBOLOS + 1],
    nueva: [u32; SIMBOLOS],
    intervalo: i32,
    incr: u32,
    quedan: i32,
    pendientes: i32,
}

impl Modelo {
    pub fn nuevo() -> Self {
        let mut m = Modelo {
            acum: [0; SIMBOLOS + 1],
            nueva: [0; SIMBOLOS],
            intervalo: ((SIMBOLOS >> 4) | 2) as i32,
            incr: 0,
            quedan: 0,
            pendientes: 0,
        };
        m.acum[SIMBOLOS] = TOTAL;
        let base = TOTAL / SIMBOLOS as u32;
        let resto = (TOTAL % SIMBOLOS as u32) as usize;
        for (i, f) in m.nueva.iter_mut().enumerate() {
            *f = base + u32::from(i < resto);
        }
        m.reescalar();
        m
    }

    fn reescalar(&mut self) {
        if self.pendientes != 0 {
            self.incr = self.incr.wrapping_add(1);
            self.quedan = self.pendientes;
            self.pendientes = 0;
            return;
        }
        if self.intervalo < INTERVALO_MAX {
            self.intervalo = (self.intervalo * 2).min(INTERVALO_MAX);
        }
        let mut c = self.acum[SIMBOLOS];
        let mut faltan = self.acum[SIMBOLOS];
        for i in (1..SIMBOLOS).rev() {
            c = c.wrapping_sub(self.nueva[i]);
            self.acum[i] = c;
            self.nueva[i] = (self.nueva[i] >> 1) | 1;
            faltan = faltan.wrapping_sub(self.nueva[i]);
        }
        self.nueva[0] = (self.nueva[0] >> 1) | 1;
        faltan = faltan.wrapping_sub(self.nueva[0]);
        let iv = self.intervalo as u32;
        self.incr = faltan / iv;
        self.pendientes = (faltan % iv) as i32;
        self.quedan = self.intervalo - self.pendientes;
    }

    /// El símbolo cuya franja de acumuladas contiene `t` (`acum[s] ≤ t < acum[s+1]`), con su frecuencia y su
    /// acumulada.
    pub(crate) fn buscar(&self, t: u32) -> (usize, u32, u32) {
        // Búsqueda binaria: el mayor s con acum[s] ≤ t (las acumuladas son estrictamente crecientes).
        let (mut lo, mut hi) = (0usize, SIMBOLOS);
        while hi - lo > 1 {
            let m = (lo + hi) / 2;
            if self.acum[m] <= t {
                lo = m;
            } else {
                hi = m;
            }
        }
        let a = self.acum[lo];
        (lo, self.acum[lo + 1].wrapping_sub(a), a)
    }

    /// La frecuencia y la acumulada de `s` (para el codificador de las pruebas).
    pub fn frecuencia(&self, s: usize) -> (u32, u32) {
        (self.acum[s + 1] - self.acum[s], self.acum[s])
    }

    pub fn actualizar(&mut self, s: usize) {
        if self.quedan <= 0 {
            self.reescalar();
        }
        self.quedan -= 1;
        self.nueva[s] = self.nueva[s].wrapping_add(self.incr);
    }
}

/// El decodificador de rango sobre los bytes de `datos` (los que siguen al byte de tipo).
pub(crate) struct Decodificador<'a> {
    datos: &'a [u8],
    pos: usize,
    bajo: u32,
    rango: u32,
    buf: u32,
    modelo: Modelo,
}

impl<'a> Decodificador<'a> {
    pub(crate) fn nuevo(datos: &'a [u8]) -> Self {
        let mut d = Decodificador {
            datos,
            pos: 1,
            bajo: 0,
            rango: 1 << EXTRA,
            buf: 0,
            modelo: Modelo::nuevo(),
        };
        // El primer byte es la cabecera del codificador (se descarta).
        d.buf = d.siguiente();
        d.bajo = d.buf >> (8 - EXTRA);
        d
    }

    fn siguiente(&mut self) -> u32 {
        let b = self.datos.get(self.pos).copied().unwrap_or(0);
        self.pos = self.pos.saturating_add(1);
        b as u32
    }

    fn normalizar(&mut self) {
        // Cada vuelta multiplica el rango por 256: como mucho 4 vueltas (el rango nunca es 0, ver `simbolo`).
        while self.rango <= FONDO {
            self.bajo = (self.bajo << 8) | ((self.buf << EXTRA) & 0xff);
            self.buf = self.siguiente();
            self.bajo |= self.buf >> (8 - EXTRA);
            self.rango <<= 8;
        }
    }

    /// Un byte decodificado; error si sale el símbolo de fin.
    pub(crate) fn byte(&mut self) -> Resultado<u8> {
        self.normalizar();
        let ayuda = self.rango >> BITS_TOTAL;
        // Tras normalizar, rango > 2^23, así que ayuda ≥ 2^11.
        let t = (self.bajo / ayuda.max(1)).min(TOTAL - 1);
        let (s, f, a) = self.modelo.buscar(t);
        let tmp = ayuda.wrapping_mul(a);
        self.bajo = self.bajo.wrapping_sub(tmp);
        if a + f < TOTAL {
            self.rango = ayuda.wrapping_mul(f);
        } else {
            self.rango = self.rango.wrapping_sub(tmp);
        }
        if self.rango == 0 {
            // No pasa con un modelo bien formado (f ≥ 1); por si acaso, que no se quede dando vueltas.
            return corrupto("codificador de rango sin rango");
        }
        self.modelo.actualizar(s);
        if s == FIN {
            return corrupto("fin prematuro en el codificador de rango");
        }
        Ok(s as u8)
    }
}

/// RANGO (tipo 3): `2·n` bytes, cada par (bajo, alto) un i16 en complemento a dos.
pub(crate) fn rango(datos: &[u8], salida: &mut [i16]) -> Resultado<()> {
    let mut d = Decodificador::nuevo(datos);
    for v in salida.iter_mut() {
        let bajo = d.byte()?;
        let alto = d.byte()?;
        *v = i16::from_le_bytes([bajo, alto]);
    }
    Ok(())
}

/// RANGO8 (tipo 4): un valor base de 16 bits (primero el byte alto) y una diferencia con signo de 8 bits por
/// coeficiente.
pub(crate) fn rango8(datos: &[u8], salida: &mut [i16]) -> Resultado<()> {
    let mut d = Decodificador::nuevo(datos);
    let alto = d.byte()?;
    let bajo = d.byte()?;
    let mut previo = i16::from_be_bytes([alto, bajo]);
    for v in salida.iter_mut() {
        let dif = d.byte()? as i8;
        previo = previo.wrapping_add(dif as i16);
        *v = previo;
    }
    Ok(())
}
