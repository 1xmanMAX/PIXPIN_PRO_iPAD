//! Los tres flujos de un objeto (o de la cabecera): los datos, las cadenas
//! (2007+, en UTF-16 al final de los datos) y los handles (desde el «endbit»
//! hasta el final). Antes de 2007 las cadenas van entre los datos; antes de
//! 2007 en la cabecera, tambien los handles.

use super::bits::{leer_tv, Bits};
use crate::color::Color;
use crate::error::Resultado;
use crate::modelo::{Version, P2, P3};

pub struct Flujos<'a> {
    pub d: Bits<'a>,
    pub s: Option<Bits<'a>>,
    /// `None`: los handles van en `d`.
    pub h: Option<Bits<'a>>,
    pub v: Version,
}

impl<'a> Flujos<'a> {
    pub fn tv(&mut self) -> Resultado<String> {
        leer_tv(&mut self.d, &mut self.s)
    }
    /// Un handle (codigo, valor) del flujo de handles.
    pub fn h(&mut self) -> Resultado<(u8, u64)> {
        match &mut self.h {
            Some(h) => h.h(),
            None => self.d.h(),
        }
    }
    /// Un handle resuelto respecto a `base`.
    pub fn ha(&mut self, base: u64) -> Resultado<u64> {
        match &mut self.h {
            Some(h) => h.h_abs(base),
            None => self.d.h_abs(base),
        }
    }
    pub fn cmc(&mut self) -> Resultado<Color> {
        self.d.cmc(&mut self.s)
    }
    // Atajos a los datos.
    pub fn b(&mut self) -> Resultado<bool> {
        self.d.b()
    }
    pub fn bs(&mut self) -> Resultado<i16> {
        self.d.bs()
    }
    pub fn bl(&mut self) -> Resultado<i32> {
        self.d.bl()
    }
    pub fn bd(&mut self) -> Resultado<f64> {
        self.d.bd()
    }
    pub fn bd2(&mut self) -> Resultado<P2> {
        self.d.bd2()
    }
    pub fn bd3(&mut self) -> Resultado<P3> {
        self.d.bd3()
    }
    pub fn rd(&mut self) -> Resultado<f64> {
        self.d.rd()
    }
    pub fn rd2(&mut self) -> Resultado<P2> {
        self.d.rd2()
    }
    pub fn rc(&mut self) -> Resultado<u8> {
        self.d.rc()
    }
    pub fn rl(&mut self) -> Resultado<u32> {
        self.d.rl()
    }
    pub fn bb(&mut self) -> Resultado<u8> {
        self.d.bb()
    }
    pub fn bt(&mut self) -> Resultado<f64> {
        self.d.bt()
    }
    pub fn be(&mut self) -> Resultado<P3> {
        self.d.be()
    }
    pub fn dd(&mut self, def: f64) -> Resultado<f64> {
        self.d.dd(def)
    }
    pub fn cuenta(&mut self, max: usize) -> Resultado<usize> {
        self.d.cuenta(max)
    }
    /// Una cuenta de handles: se comprueba contra lo que queda en el flujo
    /// de handles (cada uno ocupa al menos un byte), no en los datos.
    pub fn cuenta_h(&mut self, max: usize) -> Resultado<usize> {
        let n = self.d.bl()?;
        let quedan = match &self.h {
            Some(h) => h.quedan(),
            None => self.d.quedan(),
        };
        if n < 0 || n as usize > max || (n as usize).saturating_mul(8) > quedan {
            return Err(crate::error::Error::Corrupto(format!(
                "cuenta de handles imposible: {n}"
            )));
        }
        Ok(n as usize)
    }
}
