//! **Los objetos de un PDF** (ISO 32000-1, 7.3): nulo, booleano, entero, real, cadena, nombre, lista, diccionario,
//! flujo y referencia indirecta.
//!
//! Un flujo no lleva sus datos: lleva **dónde están** en el archivo (desplazamiento y largo) y de qué objeto es (para
//! descifrarlo). Los datos se leen y se decodifican solo cuando alguien los pide.

use std::sync::Arc;

/// Referencia indirecta `n g R`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Ref {
    pub num: u32,
    pub gen: u16,
}

/// Un nombre (`/Type`), ya sin los `#xx`.
pub type Nombre = Box<[u8]>;

#[derive(Clone, Debug, PartialEq)]
pub enum Obj {
    Nulo,
    Bool(bool),
    Entero(i64),
    Real(f64),
    Cadena(Vec<u8>),
    Nombre(Nombre),
    Lista(Vec<Obj>),
    Dicc(Dicc),
    Flujo(Flujo),
    Ref(Ref),
}

/// Un diccionario: casi siempre tiene pocas claves, así que una lista recorrida a mano gana a un mapa.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Dicc(pub Vec<(Nombre, Obj)>);

/// Un flujo: su diccionario y dónde están sus bytes (crudos, sin decodificar ni descifrar).
#[derive(Clone, Debug, PartialEq)]
pub struct Flujo {
    pub dicc: Dicc,
    pub datos: Datos,
    /// El objeto al que pertenece (para la clave de descifrado); None si no se cifra (p. ej. el de la xref).
    pub de: Option<Ref>,
}

/// Dónde están los bytes de un flujo.
#[derive(Clone, Debug, PartialEq)]
pub enum Datos {
    /// En el archivo, desde `ini`, `largo` bytes.
    Archivo { ini: usize, largo: usize },
    /// En memoria (p. ej. un flujo armado en las pruebas).
    Propios(Arc<[u8]>),
}

impl Dicc {
    pub fn get(&self, clave: &[u8]) -> Option<&Obj> {
        self.0.iter().find(|(k, _)| &**k == clave).map(|(_, v)| v)
    }
    pub fn contiene(&self, clave: &[u8]) -> bool {
        self.get(clave).is_some()
    }
    pub fn nombre(&self, clave: &[u8]) -> Option<&[u8]> {
        self.get(clave).and_then(Obj::como_nombre)
    }
    pub fn poner(&mut self, clave: &[u8], v: Obj) {
        if let Some(p) = self.0.iter_mut().find(|(k, _)| &**k == clave) {
            p.1 = v;
        } else {
            self.0.push((clave.into(), v));
        }
    }
    pub fn tamano_aprox(&self) -> usize {
        self.0.iter().map(|(k, v)| k.len() + 16 + v.tamano_aprox()).sum::<usize>() + 24
    }
}

impl Obj {
    pub fn como_dicc(&self) -> Option<&Dicc> {
        match self {
            Obj::Dicc(d) => Some(d),
            Obj::Flujo(f) => Some(&f.dicc),
            _ => None,
        }
    }
    pub fn como_flujo(&self) -> Option<&Flujo> {
        match self {
            Obj::Flujo(f) => Some(f),
            _ => None,
        }
    }
    pub fn como_lista(&self) -> Option<&[Obj]> {
        match self {
            Obj::Lista(l) => Some(l),
            _ => None,
        }
    }
    pub fn como_nombre(&self) -> Option<&[u8]> {
        match self {
            Obj::Nombre(n) => Some(n),
            _ => None,
        }
    }
    pub fn como_cadena(&self) -> Option<&[u8]> {
        match self {
            Obj::Cadena(s) => Some(s),
            _ => None,
        }
    }
    pub fn como_ref(&self) -> Option<Ref> {
        match self {
            Obj::Ref(r) => Some(*r),
            _ => None,
        }
    }
    pub fn como_entero(&self) -> Option<i64> {
        match self {
            Obj::Entero(i) => Some(*i),
            Obj::Real(r) if r.is_finite() && r.fract() == 0.0 && r.abs() < 9.0e15 => Some(*r as i64),
            _ => None,
        }
    }
    pub fn como_num(&self) -> Option<f64> {
        match self {
            Obj::Entero(i) => Some(*i as f64),
            Obj::Real(r) if r.is_finite() => Some(*r),
            _ => None,
        }
    }
    pub fn como_bool(&self) -> Option<bool> {
        match self {
            Obj::Bool(b) => Some(*b),
            _ => None,
        }
    }
    pub fn es_nulo(&self) -> bool {
        matches!(self, Obj::Nulo)
    }
    /// Cuánta memoria ocupa, más o menos (para la caché acotada).
    pub fn tamano_aprox(&self) -> usize {
        match self {
            Obj::Cadena(s) => 32 + s.len(),
            Obj::Nombre(n) => 32 + n.len(),
            Obj::Lista(l) => 32 + l.iter().map(Obj::tamano_aprox).sum::<usize>(),
            Obj::Dicc(d) => d.tamano_aprox(),
            Obj::Flujo(f) => {
                f.dicc.tamano_aprox()
                    + 48
                    + match &f.datos {
                        Datos::Propios(p) => p.len(),
                        Datos::Archivo { .. } => 0,
                    }
            }
            _ => 32,
        }
    }
}

/// Un rectángulo PDF normalizado: `[x0, y0, x1, y1]` con `x0 <= x1` e `y0 <= y1`.
pub fn rectangulo(o: &Obj) -> Option<[f64; 4]> {
    let l = o.como_lista()?;
    if l.len() < 4 {
        return None;
    }
    let mut v = [0.0; 4];
    for (i, x) in l.iter().take(4).enumerate() {
        v[i] = x.como_num()?;
    }
    Some([v[0].min(v[2]), v[1].min(v[3]), v[0].max(v[2]), v[1].max(v[3])])
}
