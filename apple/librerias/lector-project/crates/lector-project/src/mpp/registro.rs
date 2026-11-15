//! Lectura de los campos de un registro (tarea, recurso o asignacion) segun el mapa de campos.

use std::borrow::Cow;

use crate::bytes::{f64_en, i32_en, trozo, u16_en};
use crate::modelo::{Conversion, Duracion, Unidad};
use crate::texto;
use crate::tiempo::FechaHora;

use super::bloques::Variables;
use super::campos::{Mapa, Ubic};
use super::tipos;

/// Lo que hace falta saber del archivo para interpretar sus registros.
#[derive(Debug, Clone)]
pub struct Contexto {
    /// Version del archivo: 9, 12 o 14.
    pub ver: u8,
    /// Version de la aplicacion que lo guardo.
    pub app: u32,
    pub conv: Conversion,
    /// Unidad de duracion por defecto del proyecto.
    pub unidad: Unidad,
    /// Pagina de codigos de los textos de 8 bits que no la declaran.
    pub pagina: u32,
}

impl Contexto {
    /// Project 2013 y posteriores cambiaron de sitio varios datos de MPP14.
    pub fn v2013(&self) -> bool {
        self.ver == 14 && self.app >= 15
    }

    /// Columna de ubicaciones por defecto de esta version.
    pub fn columna(&self) -> usize {
        match self.ver {
            9 => 0,
            12 => 1,
            _ => 2,
        }
    }
}

pub struct Registro<'a> {
    pub f0: Cow<'a, [u8]>,
    pub f1: &'a [u8],
    pub uid: i32,
    pub var: &'a Variables,
    pub mapa: &'a Mapa,
    pub ctx: &'a Contexto,
}

/// Un dato localizado: en un bloque fijo (desde su offset hasta el final del registro) o variable.
pub enum Dato<'r> {
    Fijo(&'r [u8]),
    Var(&'r [u8]),
}

impl<'a> Registro<'a> {
    pub fn dato(&self, id: u16) -> Option<Dato<'_>> {
        match self.mapa.de(id) {
            Ubic::F0(o) => {
                ((o as usize) < self.f0.len()).then(|| Dato::Fijo(&self.f0[o as usize..]))
            }
            Ubic::F1(o) => {
                ((o as usize) < self.f1.len()).then(|| Dato::Fijo(&self.f1[o as usize..]))
            }
            Ubic::V(k) => self.var.bloque(self.uid, k).map(Dato::Var),
            Ubic::X => None,
        }
    }

    /// El bloque variable de un campo, tal cual.
    pub fn bytes(&self, id: u16) -> Option<&[u8]> {
        match self.dato(id)? {
            Dato::Var(b) => Some(b),
            Dato::Fijo(_) => None,
        }
    }

    pub fn fecha(&self, id: u16) -> Option<FechaHora> {
        match self.dato(id)? {
            Dato::Fijo(b) => tipos::fecha_hora(trozo(b, 0, 4)),
            Dato::Var(b) if b.len() >= 4 && b.len() != 512 => tipos::fecha_hora(&b[..4]),
            Dato::Var(_) => None,
        }
    }

    pub fn i32(&self, id: u16) -> Option<i32> {
        match self.dato(id)? {
            Dato::Fijo(b) => i32_en(b, 0),
            Dato::Var(b) => Some(i32_en(b, 0).unwrap_or(0)),
        }
    }

    pub fn u16(&self, id: u16) -> Option<u16> {
        match self.dato(id)? {
            Dato::Fijo(b) | Dato::Var(b) => u16_en(b, 0),
        }
    }

    pub fn f64(&self, id: u16) -> Option<f64> {
        match self.dato(id)? {
            Dato::Fijo(b) | Dato::Var(b) => f64_en(b, 0),
        }
    }

    /// Importe: centesimas -> unidades de moneda.
    pub fn moneda(&self, id: u16) -> Option<f64> {
        let v = self.f64(id)?;
        Some(if v.abs() < 0.1 { 0.0 } else { v / 100.0 })
    }

    /// Trabajo: milesimas de minuto -> horas.
    pub fn horas(&self, id: u16) -> Option<f64> {
        let v = self.f64(id)?;
        Some(if v.abs() < 1000.0 { 0.0 } else { v / 60_000.0 })
    }

    /// Porcentaje de 0 a 100; otro valor en un bloque fijo es «sin valor».
    pub fn porcentaje(&self, id: u16) -> Option<f64> {
        match self.dato(id)? {
            Dato::Fijo(b) => u16_en(b, 0).filter(|v| *v <= 100).map(f64::from),
            Dato::Var(b) => u16_en(b, 0).map(f64::from),
        }
    }

    pub fn texto(&self, id: u16) -> Option<String> {
        texto::no_vacio(texto::utf16(self.bytes(id)?))
    }

    /// La unidad guardada en un campo de unidad de tiempo: (unidad o «la del proyecto», estimada).
    fn unidad_de(&self, id_unidad: u16) -> Option<(Unidad, bool)> {
        if id_unidad == 0 {
            return None;
        }
        let (u, est) = tipos::unidad(self.u16(id_unidad)?);
        Some((u.unwrap_or(self.ctx.unidad), est))
    }

    /// Una duracion con la unidad de su campo acompanante. Sin unidad: la del proyecto si la
    /// duracion esta en un bloque fijo, horas si esta en datos variables.
    pub fn duracion(&self, id: u16, id_unidad: u16) -> Option<Duracion> {
        let (decimas, fijo) = match self.dato(id)? {
            Dato::Fijo(b) => (i32_en(b, 0)?, true),
            Dato::Var(b) if b.len() >= 4 && b.len() != 512 => (i32_en(b, 0)?, false),
            Dato::Var(_) => return None,
        };
        let (u, estimada) = self
            .unidad_de(id_unidad)
            .unwrap_or((if fijo { self.ctx.unidad } else { Unidad::Horas }, false));
        let mut d = tipos::duracion(decimas, u, &self.ctx.conv)?;
        d.estimada = estimada;
        Some(d)
    }
}

/// Un bit de un elemento meta.
pub fn bit(elemento: &[u8], byte: usize, mascara: u8) -> bool {
    elemento.get(byte).is_some_and(|b| b & mascara != 0)
}

/// Un bit (por numero) de la palabra de 32 bits que empieza en `off`.
pub fn bit_de_palabra(elemento: &[u8], off: usize, n: u32) -> bool {
    n < 32 && crate::bytes::u32_en(elemento, off).is_some_and(|p| p & (1 << n) != 0)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::modelo::Entidad;

    /// Una entrada del mapa de campos: offset fijo e identificador completo.
    fn entrada(off: u16, id: u32) -> Vec<u8> {
        let mut e = vec![0u8; 28];
        e[4..6].copy_from_slice(&off.to_le_bytes());
        e[12..16].copy_from_slice(&id.to_le_bytes());
        e
    }

    #[test]
    fn valores_de_un_registro() {
        // Trabajo (0) en 0, costo (5) en 8, duracion (29) en 16, su unidad (181) en 20, comienzo (35) en 22.
        let mut mapa = entrada(0, 0x0B40_0000);
        mapa.extend(entrada(8, 0x0B40_0005));
        mapa.extend(entrada(16, 0x0B40_001D));
        mapa.extend(entrada(20, 0x0B40_00B5));
        mapa.extend(entrada(22, 0x0B40_0023));
        let mapa = Mapa::leer(Entidad::Tarea, &mapa, false, None);
        let mut f0 = Vec::new();
        f0.extend(4_800_000f64.to_le_bytes());
        f0.extend(400_000f64.to_le_bytes());
        f0.extend(4800i32.to_le_bytes());
        f0.extend(7u16.to_le_bytes());
        f0.extend([0xC0, 0x12, 0x51, 0x20]);
        let ctx = Contexto {
            ver: 12,
            app: 12,
            conv: Conversion::default(),
            unidad: Unidad::Horas,
            pagina: 1252,
        };
        let var = Variables::default();
        let r = Registro {
            f0: Cow::Borrowed(&f0),
            f1: &[],
            uid: 1,
            var: &var,
            mapa: &mapa,
            ctx: &ctx,
        };
        assert_eq!(r.horas(0), Some(80.0));
        assert_eq!(r.moneda(5), Some(4000.0));
        let d = r.duracion(29, 181).unwrap();
        assert_eq!((d.valor, d.unidad), (1.0, Unidad::Dias));
        assert_eq!(r.fecha(35).unwrap().to_string(), "2006-08-25T08:00");
        // Un campo sin ubicacion, y otro que cae fuera del registro.
        assert_eq!(r.fecha(36), None);
        let corto = Registro {
            f0: Cow::Borrowed(&f0[..10]),
            f1: &[],
            uid: 1,
            var: &var,
            mapa: &mapa,
            ctx: &ctx,
        };
        assert_eq!(corto.duracion(29, 181), None);
        assert_eq!(corto.moneda(5), None);
    }
}
