// Copyright 2026 Max Anthony Mamani Maquera (PinDesk).
// Partes derivadas de rvt-rs (https://github.com/DrunkOnJava/rvt-rs,
// src/formats.rs, `schema_classes`), Copyright 2026 Griffin Long, bajo la
// Apache License, Version 2.0 (ver librerias/lector-rvt/NOTICE y
// LICENSE-APACHE). Cambios: reescrito en espanol, sin recursion sin tope,
// con un solo recorrido y guardando los campos con su tipo.
//
// Licensed under the Apache License, Version 2.0 (the "License"); you may
// not use this file except in compliance with the License. You may obtain a
// copy of the License at http://www.apache.org/licenses/LICENSE-2.0
// Unless required by applicable law or agreed to in writing, software
// distributed under the License is distributed on an "AS IS" BASIS, WITHOUT
// WARRANTIES OR CONDITIONS OF ANY KIND, either express or implied.

//! `Formats/Latest`: el esquema del archivo, las clases C++ con las que
//! Revit guarda sus objetos (`Wall`, `Level`, `Plane`…).
//!
//! La gramatica (medida por STE1200 en la discusion #112 de rvt-rs y
//! escrita alli): los registros se separan con un `u16` cero; una clase es
//! un nombre con largo `u16`, una referencia a su base (`u16`; con el bit 15
//! la base se define ahi mismo tras un `u16` cero), un `u32` de version, un
//! `u32` con el numero de campos, los campos (nombre con largo `u32` y un
//! tipo) y una lista de GUID de 16 bytes con su `u32` delante. Un tipo es una
//! palabra `u32` (clase, modificador): el nibble alto `0x10` agrega un `u32`
//! de tamano; la clase `0x0d` agrega `01 00 00 00 20`, un tipo interior y una
//! referencia si ese interior la tiene; la `0x0e` por valor agrega una
//! referencia. La etiqueta de cada clase no se guarda: es su numero de orden
//! de definicion, desde 12. Las referencias en linea repiten su etiqueta en
//! los 15 bits bajos, lo que permite comprobar que no se perdio el paso.
//!
//! Cambio propio sobre rvt-rs: aqui se guardan tambien los campos de cada
//! clase (nombre y tipo), que es lo que usa `grafo::objeto` para leer los
//! registros de las particiones.

/// Una clase del esquema.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Clase {
    /// La etiqueta con la que los registros nombran su clase.
    pub etiqueta: u16,
    pub nombre: String,
    /// La etiqueta de la clase base, si tiene.
    pub base: Option<u16>,
    pub version: u32,
    /// Numero de campos declarados.
    pub campos: u32,
    /// Los campos, en orden de declaracion.
    pub definicion: Vec<Campo>,
}

/// Un campo de una clase.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Campo {
    pub nombre: String,
    pub tipo: Tipo,
}

/// El tipo de un campo, tal como lo escribe el esquema: una palabra `u32`
/// (`clase`, `modificador`) y lo que la sigue.
///
/// Clases vistas (de la tabla de rvt-rs, `formats.rs`): `0x01` bool, `0x02`
/// u16, `0x03`/`0x04`/`0x05` u32, `0x06` f32, `0x07` f64, `0x08` cadena
/// UTF-16, `0x09` GUID, `0x0b` u64, `0x0d` contenedor de un tipo interior,
/// `0x0e` referencia u objeto de otra clase. Modificador: nibble alto `0x10`
/// arreglo (con `cuenta`), `0x50` mapa o conjunto, `0x60` cadena.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tipo {
    pub clase: u8,
    pub modificador: u8,
    /// Los dos bytes altos de la palabra.
    pub extra: u16,
    /// El `u32` de los arreglos (nibble alto del modificador `0x10`).
    pub cuenta: Option<u32>,
    /// El tipo interior de un contenedor (`0x0d`).
    pub interior: Option<Box<Tipo>>,
    /// La clase a la que se refiere (`0x0e`), por etiqueta.
    pub referencia: Option<u16>,
}

impl Tipo {
    /// Bytes fijos de un escalar, si lo es.
    pub fn escalar(&self) -> Option<usize> {
        if self.modificador != 0 {
            return None;
        }
        match self.clase {
            0x01 => Some(1),
            0x02 => Some(2),
            0x03..=0x06 => Some(4),
            0x07 | 0x0b => Some(8),
            0x09 => Some(16),
            _ => None,
        }
    }
    /// Un nombre corto, para volcados (`f64`, `ref<Plane>`, `vec<u32>`…).
    pub fn describir(&self, esquema: &Esquema) -> String {
        let base = match self.clase {
            0x01 => "bool".to_string(),
            0x02 => "u16".to_string(),
            0x03..=0x05 => "u32".to_string(),
            0x06 => "f32".to_string(),
            0x07 => "f64".to_string(),
            0x08 => "cadena".to_string(),
            0x09 => "guid".to_string(),
            0x0b => "u64".to_string(),
            0x0d => format!(
                "cont<{}>",
                self.interior
                    .as_ref()
                    .map(|t| t.describir(esquema))
                    .unwrap_or_default()
            ),
            0x0e => match self.referencia.and_then(|r| esquema.por_etiqueta(r)) {
                Some(c) => format!("ref<{}>", c.nombre),
                None => format!("ref<{:?}>", self.referencia),
            },
            c => format!("t{c:02x}"),
        };
        match self.modificador & 0xF0 {
            0x10 => format!("vec<{base}>"),
            0x50 => format!("map<{base}>"),
            0x60 if self.clase != 0x08 => format!("{base}*"),
            _ => base,
        }
    }
}

/// El esquema leido.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Esquema {
    /// Ordenadas por etiqueta.
    pub clases: Vec<Clase>,
    /// Bytes leidos.
    pub leidos: usize,
    /// Por que se paro antes del final (`None` si llego al final).
    pub parada: Option<String>,
}

impl Esquema {
    pub fn por_etiqueta(&self, etiqueta: u16) -> Option<&Clase> {
        let primera = self.clases.first()?.etiqueta;
        let c = self
            .clases
            .get(usize::from(etiqueta.checked_sub(primera)?))?;
        (c.etiqueta == etiqueta).then_some(c)
    }
    pub fn por_nombre(&self, nombre: &str) -> Option<&Clase> {
        self.clases.iter().find(|c| c.nombre == nombre)
    }
}

const PRIMERA_ETIQUETA: u16 = 12;
const MAX_ANIDADO: usize = 64;

struct Lector<'a> {
    d: &'a [u8],
    siguiente: u16,
    clases: Vec<Clase>,
}

type R<T> = Result<T, String>;

impl Lector<'_> {
    fn u16(&self, p: usize) -> R<u16> {
        self.d
            .get(p..p + 2)
            .map(|b| u16::from_le_bytes([b[0], b[1]]))
            .ok_or_else(|| format!("fin del flujo en {p:#x}"))
    }
    fn u32(&self, p: usize) -> R<u32> {
        self.d
            .get(p..p + 4)
            .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
            .ok_or_else(|| format!("fin del flujo en {p:#x}"))
    }

    /// Un nombre ASCII con largo de `ancho` bytes delante.
    fn nombre(&self, p: usize, ancho: usize) -> R<(String, usize)> {
        let n = if ancho == 2 {
            usize::from(self.u16(p)?)
        } else {
            self.u32(p)? as usize
        };
        let ini = p + ancho;
        let crudo = (1..=250)
            .contains(&n)
            .then(|| self.d.get(ini..ini + n))
            .flatten()
            .ok_or_else(|| format!("largo de nombre {n} en {p:#x}"))?;
        if !crudo.iter().all(|b| (0x20..0x7f).contains(b)) {
            return Err(format!("nombre no ASCII en {p:#x}"));
        }
        Ok((String::from_utf8_lossy(crudo).into_owned(), ini + n))
    }

    fn en_linea(&mut self, p: usize, referencia: u16, prof: usize) -> R<(u16, usize)> {
        if self.u16(p)? != 0 {
            return Err(format!("relleno en linea no es 0 en {p:#x}"));
        }
        let (etiqueta, sig) = self.clase(p + 2, prof + 1)?;
        if etiqueta != referencia & 0x7FFF {
            return Err(format!(
                "etiqueta en linea {etiqueta} no coincide en {p:#x}"
            ));
        }
        Ok((etiqueta, sig))
    }

    /// Una referencia a una clase: su etiqueta y donde sigue.
    fn referencia(&mut self, p: usize, prof: usize) -> R<(u16, usize)> {
        let r = self.u16(p)?;
        if r & 0x8000 == 0 {
            return Ok((r, p + 2));
        }
        self.en_linea(p + 2, r, prof)
    }

    /// El tipo de un campo, si lleva referencia a una clase, y donde sigue.
    fn tipo(&mut self, p: usize, prof: usize) -> R<(Tipo, bool, usize)> {
        if prof > MAX_ANIDADO {
            return Err(format!("tipos demasiado anidados en {p:#x}"));
        }
        let palabra = self.u32(p)?;
        let mut p = p + 4;
        let (clase, modif) = ((palabra & 0xFF) as u8, ((palabra >> 8) & 0xFF) as u8);
        if !matches!(modif & 0xF0, 0x00 | 0x10 | 0x50 | 0x60) {
            return Err(format!("modificador {modif:#04x} en {:#x}", p - 4));
        }
        let mut t = Tipo {
            clase,
            modificador: modif,
            extra: (palabra >> 16) as u16,
            cuenta: None,
            interior: None,
            referencia: None,
        };
        if modif & 0xF0 == 0x10 {
            let n = self.u32(p)?;
            if n > 65_536 {
                return Err(format!("tamano de arreglo en {p:#x}"));
            }
            t.cuenta = Some(n);
            p += 4;
        }
        if clase == 0x0D {
            if self.d.get(p..p + 5) != Some(&[1, 0, 0, 0, 0x20][..]) {
                return Err(format!("relleno de contenedor en {p:#x}"));
            }
            let (interior, con_ref, sig) = self.tipo(p + 5, prof + 1)?;
            t.interior = Some(Box::new(interior));
            return if con_ref {
                let (r, sig) = self.referencia(sig, prof)?;
                t.referencia = Some(r);
                Ok((t, true, sig))
            } else {
                Ok((t, false, sig))
            };
        }
        if clase == 0x0E && modif & 0x0F == 0 {
            let (r, sig) = self.referencia(p, prof)?;
            t.referencia = Some(r);
            return Ok((t, true, sig));
        }
        Ok((t, false, p))
    }

    fn clase(&mut self, p: usize, prof: usize) -> R<(u16, usize)> {
        if prof > MAX_ANIDADO {
            return Err(format!("clases demasiado anidadas en {p:#x}"));
        }
        let (nombre, mut p) = self.nombre(p, 2)?;
        let etiqueta = self.siguiente;
        self.siguiente = etiqueta
            .checked_add(1)
            .filter(|s| *s < 0x8000)
            .ok_or_else(|| "demasiadas clases".to_string())?;
        let r = self.u16(p)?;
        p += 2;
        let base = if r & 0x8000 != 0 {
            let (b, sig) = self.en_linea(p, r, prof)?;
            p = sig;
            Some(b)
        } else {
            (r != 0).then_some(r)
        };
        let version = self.u32(p)?;
        let campos = self.u32(p + 4)?;
        p += 8;
        if campos > 2_000 {
            return Err(format!("{campos} campos en {:#x}", p - 4));
        }
        let mut definicion = Vec::with_capacity(campos as usize);
        for _ in 0..campos {
            let (nombre, sig) = self.nombre(p, 4)?;
            let (tipo, _, sig) = self.tipo(sig, prof)?;
            p = sig;
            definicion.push(Campo { nombre, tipo });
        }
        let guids = self.u32(p)? as usize;
        p += 4;
        p = guids
            .checked_mul(16)
            .and_then(|l| p.checked_add(l))
            .filter(|fin| *fin <= self.d.len() && guids <= 60_000)
            .ok_or_else(|| format!("{guids} GUID en {:#x}", p - 4))?;
        self.clases.push(Clase {
            etiqueta,
            nombre,
            base,
            version,
            campos,
            definicion,
        });
        Ok((etiqueta, p))
    }
}

/// Lee las clases de `Formats/Latest` ya descomprimido (sin colas de pagina).
pub fn leer(d: &[u8]) -> Esquema {
    let mut l = Lector {
        d,
        siguiente: PRIMERA_ETIQUETA,
        clases: Vec::new(),
    };
    let mut p = 0usize;
    let parada = loop {
        if p + 2 > d.len() {
            break None;
        }
        if l.u16(p).ok() != Some(0) {
            break Some(format!("separador distinto de 0 en {p:#x}"));
        }
        p += 2;
        if p >= d.len() || d[p..].iter().all(|&b| b == 0) {
            p = d.len();
            break None;
        }
        let (sig, n) = (l.siguiente, l.clases.len());
        match l.clase(p, 0) {
            Ok((_, fin)) => p = fin,
            Err(e) => {
                l.clases.truncate(n);
                l.siguiente = sig;
                break Some(e);
            }
        }
    };
    l.clases.sort_by_key(|c| c.etiqueta);
    Esquema {
        clases: l.clases,
        leidos: p,
        parada,
    }
}
