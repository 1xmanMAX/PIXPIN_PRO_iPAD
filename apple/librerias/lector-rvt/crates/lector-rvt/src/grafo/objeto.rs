//! Lectura generica de objetos con el esquema de `Formats/Latest`.
//!
//! Revit guarda cada objeto como los campos de su clase, en el orden del
//! esquema, sin nombres ni etiquetas de campo. Lo que se midio aqui (codigo
//! y medidas propias, sobre las muestras de 2016 a 2027; ver
//! `docs/formato-rvt.md`, «El grafo de objetos»):
//!
//! - **Escalares** (clases de tipo `0x01` bool, `0x02` u8, `0x03` u16, `0x04`/`0x05`
//!   u32, `0x06` f32, `0x07` f64, `0x0b` u64, `0x09` GUID): little-endian, sin
//!   relleno. `0x02` ocupa 1 byte y `0x03` 2 (ver [`Formato`]).
//! - **Cadenas** (`0x08` con modificador `0x60`): `u32` con el largo en
//!   unidades UTF-16 y el texto.
//! - **Objetos por valor** (`0x0e` con modificador `0x00`): los campos de la
//!   clase referida, en linea, sin etiqueta. `ElementId` es un `Identifier`:
//!   `u32` hasta 2023, `u64` desde 2024 (lo dice el propio esquema).
//! - **Punteros** (`0x0e` con modificador `0x01`-`0x04`): un `u32` con la
//!   identidad del objeto. `0` es nulo; `1` es el documento y `2` el objeto
//!   raiz del registro ([`Valor::Referencia`]); `0xFFFFFFFF` es un objeto
//!   nuevo sin compartir y cualquier otro numero no visto, un objeto nuevo
//!   compartido: los dos llevan detras la etiqueta `u16` de su clase. Un
//!   numero ya visto es ese mismo objeto. Con el modificador `0x03` (o `0x13`
//!   en arreglos) el puntero es una referencia debil: solo el numero, que
//!   puede nombrar un objeto definido mas adelante. **El cuerpo del objeto apuntado no
//!   va ahi**: los objetos nuevos se leen en cola (primero en anchura),
//!   despues de todos los campos del objeto raiz.
//! - **Arreglos fijos** (modificador `0x10` con su `cuenta`): `cuenta`
//!   elementos seguidos, sin largo.
//! - **Mapas y conjuntos** (modificador `0x50`-`0x54`): `u32` con el numero
//!   de entradas y las entradas.
//! - `0x0a`: la etiqueta `u16` de una clase.
//! - `0x0d` (contenedor): su tipo interior.
//!
//! La entrada es hostil: todo tiene tope (profundidad, objetos, entradas,
//! bytes) y cualquier fallo devuelve un error con la posicion, sin panico.

use crate::dispersion::{self, Mapa};
use crate::esquema::{Campo, Clase, Esquema, Tipo};
use std::rc::Rc;

/// Un valor leido.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Valor {
    Nulo,
    Bool(bool),
    Entero(i64),
    Real(f64),
    Cadena(Box<str>),
    Guid([u8; 16]),
    /// Un ElementId (`-1` si es «ninguno»).
    Id(i64),
    /// La etiqueta de una clase (`ClassDefinitionRef`).
    Clase(u16),
    /// Un objeto: indice en [`Lectura::objetos`].
    Objeto(u32),
    /// Un puntero a un objeto ya leido (no visto en las muestras).
    Referencia(u32),
    Lista(Box<[Valor]>),
    /// Un bloque grande de bytes (una imagen incrustada, una tabla): los
    /// mismos bytes que serian una [`Valor::Lista`] de enteros, que con un
    /// `Valor` por byte ocupaba treinta y dos veces mas (una imagen de 2 MB,
    /// 60 MB mientras se leia su elemento). Solo desde [`BLOQUE`] bytes; las
    /// listas cortas de bytes siguen siendo listas.
    Bytes(Vec<u8>),
}

/// Desde cuantos bytes un arreglo de bytes se guarda como [`Valor::Bytes`].
pub const BLOQUE: usize = 4096;

impl Valor {
    pub fn como_id(&self) -> Option<i64> {
        match self {
            Valor::Id(i) => Some(*i),
            _ => None,
        }
    }
    pub fn como_real(&self) -> Option<f64> {
        match self {
            Valor::Real(x) => Some(*x),
            _ => None,
        }
    }
    pub fn como_entero(&self) -> Option<i64> {
        match self {
            Valor::Entero(x) => Some(*x),
            Valor::Bool(b) => Some(i64::from(*b)),
            _ => None,
        }
    }
    /// Los bytes de un bloque ([`Valor::Bytes`]).
    pub fn como_bytes(&self) -> Option<&[u8]> {
        match self {
            Valor::Bytes(b) => Some(b),
            _ => None,
        }
    }
    pub fn como_lista(&self) -> &[Valor] {
        match self {
            Valor::Lista(v) => v,
            _ => &[],
        }
    }
}

/// Un objeto leido: su clase y sus campos, en el orden de
/// [`super::nombres_de_campos`] (de la base a la clase derivada).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Objeto {
    pub clase: u16,
    /// Del tamano justo (un `Valor` son 24 bytes y un objeto 32: el grafo
    /// de un elemento grande son cientos de miles de objetos, y con `Vec` y
    /// `String` dentro eran 32 y 40).
    pub campos: Box<[Valor]>,
    /// Donde empieza su cuerpo.
    pub inicio: usize,
}

/// Los topes de una lectura.
#[derive(Debug, Clone, Copy)]
pub struct Topes {
    pub profundidad: usize,
    pub objetos: usize,
    pub entradas: usize,
    pub valores: usize,
}

impl Default for Topes {
    fn default() -> Self {
        Self {
            profundidad: 48,
            objetos: 2_000_000,
            entradas: 8_000_000,
            valores: 40_000_000,
        }
    }
}

/// Detalles del formato que pueden cambiar con la version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Formato {
    /// Bytes de la clase de tipo `0x02`.
    pub ancho_02: usize,
    /// Bytes de la clase de tipo `0x03`.
    pub ancho_03: usize,
    /// No leer los campos con `Tipo::extra` distinto de cero.
    pub saltar_extra: bool,
}

impl Default for Formato {
    fn default() -> Self {
        let v = |n: &str, d: usize| {
            std::env::var(n)
                .ok()
                .and_then(|x| x.parse().ok())
                .unwrap_or(d)
        };
        Self {
            ancho_02: v("LRVT_A02", 1),
            ancho_03: v("LRVT_A03", 2),
            saltar_extra: v("LRVT_EXTRA", 1) == 1,
        }
    }
}

/// Indice de campos aplanados por clase (base primero). Se arma una vez por
/// esquema.
#[derive(Debug)]
pub struct Planos {
    /// Por clase, sus campos (compartidos: un objeto no copia la lista).
    por_clase: Mapa<u16, Rc<[(u16, u16)]>>,
    formato: Formato,
    etiqueta_id: Option<u16>,
    ancho_id: usize,
}

impl Planos {
    /// Para un esquema: el ancho de los ElementId sale de su `Identifier`.
    pub fn para(e: &Esquema) -> Self {
        let ancho_id = e
            .por_nombre("Identifier")
            .and_then(|c| c.definicion.first())
            .map(|f| if f.tipo.clase == 0x0b { 8 } else { 4 })
            .unwrap_or(8);
        Self {
            por_clase: dispersion::mapa(64),
            formato: Formato::default(),
            etiqueta_id: e.por_nombre("ElementId").map(|c| c.etiqueta),
            ancho_id,
        }
    }

    /// Los campos de `clase` y de sus bases: `(clase duena, indice)`.
    pub fn de(&mut self, e: &Esquema, clase: u16) -> Rc<[(u16, u16)]> {
        if let Some(v) = self.por_clase.get(&clase) {
            return v.clone();
        }
        let mut cadena = Vec::new();
        let mut c = e.por_etiqueta(clase);
        while let Some(k) = c {
            if cadena.len() > 64 || cadena.contains(&k.etiqueta) {
                break;
            }
            cadena.push(k.etiqueta);
            c = k.base.and_then(|b| e.por_etiqueta(b));
        }
        let mut v = Vec::new();
        for t in cadena.iter().rev() {
            if let Some(k) = e.por_etiqueta(*t) {
                for i in 0..k.definicion.len() {
                    v.push((*t, i as u16));
                }
            }
        }
        let v: Rc<[(u16, u16)]> = v.into();
        self.por_clase.insert(clase, v.clone());
        v
    }
}

/// El resultado de leer un objeto raiz y lo que cuelga de el.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Lectura {
    /// `objetos[0]` es la raiz.
    pub objetos: Vec<Objeto>,
    /// Donde termino.
    pub fin: usize,
}

impl Lectura {
    pub fn raiz(&self) -> Option<&Objeto> {
        self.objetos.first()
    }
    pub fn objeto(&self, i: u32) -> Option<&Objeto> {
        self.objetos.get(i as usize)
    }
}

/// Un error con la posicion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallo {
    pub en: usize,
    pub que: String,
}

type R<T> = Result<T, Fallo>;

fn resolver(v: &mut Valor, mapa: &Mapa<u32, u32>) {
    match v {
        Valor::Referencia(r) => {
            if let Some(i) = mapa.get(r) {
                *v = Valor::Objeto(*i);
            }
        }
        Valor::Lista(l) => {
            for x in l {
                resolver(x, mapa);
            }
        }
        _ => {}
    }
}

/// El lector.
pub struct Lector<'a> {
    d: &'a [u8],
    p: usize,
    e: &'a Esquema,
    planos: &'a mut Planos,
    topes: Topes,
    formato: Formato,
    valores: usize,
    entradas: usize,
    etiqueta_id: Option<u16>,
    ancho_id: usize,
    objetos: Vec<Objeto>,
    /// Los objetos compartidos ya vistos: su numero en el flujo y su indice.
    compartidos: Mapa<u32, u32>,
    /// Si se pide, cada campo leido con su posicion.
    pub traza: Option<Vec<String>>,
}

impl<'a> Lector<'a> {
    pub fn nuevo(d: &'a [u8], p: usize, e: &'a Esquema, planos: &'a mut Planos) -> Self {
        let (formato, etiqueta_id, ancho_id) =
            (planos.formato, planos.etiqueta_id, planos.ancho_id);
        Self {
            d,
            p,
            e,
            planos,
            topes: Topes::default(),
            formato,
            valores: 0,
            entradas: 0,
            etiqueta_id,
            ancho_id,
            objetos: Vec::new(),
            compartidos: dispersion::mapa(0),
            traza: None,
        }
    }

    pub fn con_topes(mut self, t: Topes) -> Self {
        self.topes = t;
        self
    }
    pub fn con_formato(mut self, f: Formato) -> Self {
        self.formato = f;
        self
    }
    pub fn posicion(&self) -> usize {
        self.p
    }

    fn fallo<T>(&self, que: impl Into<String>) -> R<T> {
        Err(Fallo {
            en: self.p,
            que: que.into(),
        })
    }

    fn tomar(&mut self, n: usize) -> R<&'a [u8]> {
        let Some(b) = self.p.checked_add(n).and_then(|f| self.d.get(self.p..f)) else {
            return self.fallo(format!("fin de datos ({n} bytes)"));
        };
        self.p += n;
        Ok(b)
    }
    pub fn u8(&mut self) -> R<u8> {
        Ok(self.tomar(1)?[0])
    }
    pub fn u16(&mut self) -> R<u16> {
        let b = self.tomar(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }
    pub fn u32(&mut self) -> R<u32> {
        let b = self.tomar(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }
    pub fn u64(&mut self) -> R<u64> {
        let b = self.tomar(8)?;
        let mut a = [0u8; 8];
        a.copy_from_slice(b);
        Ok(u64::from_le_bytes(a))
    }

    fn anotar(&mut self, en: usize, nombre: &str, t: &Tipo, v: &Valor, prof: usize) {
        if let Some(tr) = self.traza.as_mut()
            && tr.len() < 20_000
        {
            let mut s = format!("{en:#08x} {:w$}{nombre}: ", "", w = prof * 2);
            s.push_str(&t.describir(self.e));
            s.push_str(" = ");
            let txt = format!("{v:?}");
            s.push_str(&txt[..txt.len().min(120)]);
            tr.push(s);
        }
    }

    fn contar(&mut self) -> R<()> {
        self.valores += 1;
        if self.valores > self.topes.valores {
            return self.fallo("demasiados valores");
        }
        Ok(())
    }

    fn escalar(&mut self, clase: u8) -> R<Valor> {
        Ok(match clase {
            0x01 => Valor::Bool(self.u8()? != 0),
            0x02 | 0x03 => {
                let w = if clase == 0x02 {
                    self.formato.ancho_02
                } else {
                    self.formato.ancho_03
                };
                match w {
                    1 => Valor::Entero(i64::from(self.u8()?)),
                    2 => Valor::Entero(i64::from(self.u16()?)),
                    _ => Valor::Entero(i64::from(self.u32()? as i32)),
                }
            }
            0x04 | 0x05 => Valor::Entero(i64::from(self.u32()? as i32)),
            0x06 => Valor::Real(f64::from(f32::from_bits(self.u32()?))),
            0x07 => Valor::Real(f64::from_bits(self.u64()?)),
            0x0b => Valor::Entero(self.u64()? as i64),
            0x09 => {
                let mut g = [0u8; 16];
                g.copy_from_slice(self.tomar(16)?);
                Valor::Guid(g)
            }
            0x08 => {
                let n = self.u32()? as usize;
                if n > 1_000_000 {
                    return self.fallo("cadena demasiado larga");
                }
                let b = self.tomar(n * 2)?;
                let u: Vec<u16> = b
                    .chunks_exact(2)
                    .map(|c| u16::from_le_bytes([c[0], c[1]]))
                    .collect();
                Valor::Cadena(String::from_utf16_lossy(&u).into_boxed_str())
            }
            0x0a => Valor::Clase(self.u16()?),
            c => return self.fallo(format!("clase de tipo {c:#04x} desconocida")),
        })
    }

    /// Lee un valor de tipo `t`. Los objetos apuntados se agregan a
    /// `pendientes` (se leen despues de los campos del objeto dueno).
    fn valor(&mut self, t: &Tipo, pendientes: &mut Vec<u32>, prof: usize) -> R<Valor> {
        self.valor_con(t, t.modificador, t.cuenta, pendientes, prof)
    }

    /// [`Lector::valor`] de `t` con otro modificador y otra cuenta: cada
    /// elemento de un arreglo o de un mapa es el mismo tipo con el
    /// modificador bajo y sin cuenta (antes, una copia del tipo por arreglo).
    fn valor_con(
        &mut self,
        t: &Tipo,
        modificador: u8,
        cuenta: Option<u32>,
        pendientes: &mut Vec<u32>,
        prof: usize,
    ) -> R<Valor> {
        if prof > self.topes.profundidad {
            return self.fallo("demasiada profundidad");
        }
        self.contar()?;
        let grupo = modificador & 0xF0;
        let bajo = modificador & 0x0F;
        if grupo == 0x10 {
            let n = cuenta.unwrap_or(0) as usize;
            if let Some(b) = self.bloque(t, bajo, n, prof) {
                return Ok(b);
            }
            let mut v = Vec::with_capacity(n.min(64));
            for _ in 0..n {
                v.push(self.valor_con(t, bajo, None, pendientes, prof + 1)?);
            }
            return Ok(Valor::Lista(v.into_boxed_slice()));
        }
        if grupo == 0x50 {
            let n = self.u32()? as usize;
            self.entradas = self.entradas.saturating_add(n);
            if n > self.topes.entradas || self.entradas > self.topes.entradas {
                return self.fallo(format!("mapa de {n} entradas"));
            }
            // Cada entrada ocupa al menos un byte: un largo imposible corta ya.
            if n > self.d.len().saturating_sub(self.p) {
                return self.fallo(format!("mapa de {n} entradas pasa el final"));
            }
            if let Some(b) = self.bloque(t, bajo, n, prof) {
                return Ok(b);
            }
            let mut v = Vec::with_capacity(n.min(1024));
            for _ in 0..n {
                v.push(self.valor_con(t, bajo, None, pendientes, prof + 1)?);
            }
            return Ok(Valor::Lista(v.into_boxed_slice()));
        }
        match t.clase {
            0x0d => match &t.interior {
                Some(i) => self.valor(i, pendientes, prof + 1),
                None => self.fallo("contenedor sin tipo interior"),
            },
            0x0e if bajo == 0 => {
                let Some(r) = t.referencia else {
                    return self.fallo("objeto por valor sin clase");
                };
                if Some(r) == self.etiqueta_id {
                    // ElementId: un Identifier de 32 o 64 bits.
                    return Ok(Valor::Id(if self.ancho_id == 8 {
                        self.u64()? as i64
                    } else {
                        i64::from(self.u32()? as i32)
                    }));
                }
                let i = self.nuevo_objeto(r)?;
                self.campos(i, pendientes, prof + 1)?;
                Ok(Valor::Objeto(i))
            }
            0x0e => {
                let marca = self.u32()?;
                if marca == 0 {
                    return Ok(Valor::Nulo);
                }
                // Modificador 3: referencia debil, solo el numero (puede
                // nombrar un objeto que se define mas adelante).
                if bajo == 3 && marca != u32::MAX {
                    return Ok(match self.compartidos.get(&marca) {
                        Some(i) => Valor::Objeto(*i),
                        None => Valor::Referencia(marca),
                    });
                }
                // 1 es el documento y 2 el objeto raiz del registro; un
                // numero ya visto es el mismo objeto otra vez.
                if marca != u32::MAX {
                    if marca <= 2 {
                        return Ok(Valor::Referencia(marca));
                    }
                    if let Some(i) = self.compartidos.get(&marca) {
                        return Ok(Valor::Objeto(*i));
                    }
                }
                let clase = self.u16()?;
                if self.e.por_etiqueta(clase).is_none() {
                    self.p -= 2;
                    return self.fallo(format!("puntero a la clase {clase} que no existe"));
                }
                let i = self.nuevo_objeto(clase)?;
                if marca != u32::MAX {
                    self.compartidos.insert(marca, i);
                }
                pendientes.push(i);
                Ok(Valor::Objeto(i))
            }
            c => self.escalar(c),
        }
    }

    /// Un arreglo de `n` bytes sueltos, de una vez, si es grande
    /// ([`BLOQUE`]) y se puede leer entero. Cuenta para los topes lo mismo
    /// que leyendolo byte a byte; si algo no da (el tope, el final de los
    /// datos), `None` y se lee como siempre, con el mismo fallo de siempre.
    fn bloque(&mut self, t: &Tipo, bajo: u8, n: usize, prof: usize) -> Option<Valor> {
        let de_un_byte = match t.clase {
            0x02 => self.formato.ancho_02 == 1,
            0x03 => self.formato.ancho_03 == 1,
            _ => false,
        };
        if !de_un_byte
            || bajo != 0
            || n < BLOQUE
            || prof + 1 > self.topes.profundidad
            || self.valores.saturating_add(n) > self.topes.valores
        {
            return None;
        }
        let b = self.d.get(self.p..self.p.checked_add(n)?)?;
        self.valores += n;
        self.p += n;
        Some(Valor::Bytes(b.to_vec()))
    }

    fn nuevo_objeto(&mut self, clase: u16) -> R<u32> {
        if self.objetos.len() >= self.topes.objetos {
            return self.fallo("demasiados objetos");
        }
        self.objetos.push(Objeto {
            clase,
            campos: Box::default(),
            inicio: self.p,
        });
        Ok((self.objetos.len() - 1) as u32)
    }

    /// Lee los campos del objeto `i` (clase ya fijada) en linea. Sus
    /// punteros quedan en `pendientes`.
    fn campos(&mut self, i: u32, pendientes: &mut Vec<u32>, prof: usize) -> R<()> {
        let clase = self.objetos[i as usize].clase;
        self.objetos[i as usize].inicio = self.p;
        let plano = self.planos.de(self.e, clase);
        let mut vals = Vec::with_capacity(plano.len());
        for &(duena, k) in plano.iter() {
            let Some(campo): Option<&Campo> = self
                .e
                .por_etiqueta(duena)
                .and_then(|c: &Clase| c.definicion.get(usize::from(k)))
            else {
                return self.fallo("campo perdido");
            };
            let en = self.p;
            // Un campo con los bytes altos de su palabra de tipo puestos no
            // se guarda (visto en 2027: `GeomTable.m_cacheIsCurrent`, 0x22).
            if campo.tipo.extra & 0x2 != 0 && self.formato.saltar_extra {
                vals.push(Valor::Nulo);
                continue;
            }
            let v = match self.valor(&campo.tipo, pendientes, prof) {
                Ok(v) => v,
                Err(f) => {
                    // Lo leido hasta aqui queda (lectura parcial).
                    self.objetos[i as usize].campos = vals.into_boxed_slice();
                    return Err(f);
                }
            };
            if self.traza.is_some() {
                let (n, t) = (campo.nombre.clone(), campo.tipo.clone());
                self.anotar(en, &n, &t, &v, prof);
            }
            vals.push(v);
        }
        self.objetos[i as usize].campos = vals.into_boxed_slice();
        Ok(())
    }

    /// Lee un objeto completo: sus campos y luego, en cola (primero en
    /// anchura), los objetos apuntados y lo que apuntan ellos.
    fn completo(&mut self, i: u32) -> R<()> {
        let mut cola = std::collections::VecDeque::new();
        let mut pend = Vec::new();
        self.campos(i, &mut pend, 0)?;
        cola.extend(pend.drain(..));
        while let Some(h) = cola.pop_front() {
            if self.traza.is_some() {
                let c = self.objetos[h as usize].clase;
                let n = self.e.por_etiqueta(c).map(|x| x.nombre.clone());
                let en = self.p;
                if let Some(tr) = self.traza.as_mut() {
                    tr.push(format!("{en:#08x} -> {h} {n:?}"));
                }
            }
            self.campos(h, &mut pend, 1)?;
            cola.extend(pend.drain(..));
        }
        Ok(())
    }

    /// Lee un objeto de `clase` desde la posicion actual.
    pub fn leer(&mut self, clase: u16) -> R<Lectura> {
        let (l, f) = self.leer_parcial(clase);
        match f {
            Some(f) => Err(f),
            None => Ok(l),
        }
    }

    /// Como [`Lector::leer`], pero si falla devuelve tambien lo que alcanzo a
    /// leer: los campos del objeto raiz van primero (los objetos apuntados
    /// se leen despues), asi que un fallo en un objeto apuntado deja la raiz
    /// entera, y uno en la raiz deja sus campos hasta el que fallo.
    pub fn leer_parcial(&mut self, clase: u16) -> (Lectura, Option<Fallo>) {
        self.objetos.clear();
        self.compartidos.clear();
        let fallo = match self.nuevo_objeto(clase) {
            Ok(i) => self.completo(i).err(),
            Err(f) => Some(f),
        };
        // Las referencias debiles hacia adelante, ya con su objeto.
        if !self.compartidos.is_empty() {
            let mapa = std::mem::take(&mut self.compartidos);
            for o in &mut self.objetos {
                for v in &mut o.campos {
                    resolver(v, &mapa);
                }
            }
        }
        (
            Lectura {
                objetos: std::mem::take(&mut self.objetos),
                fin: self.p,
            },
            fallo,
        )
    }
}
