//! El grafo de objetos de las particiones: los registros de cada elemento,
//! leidos con el esquema de `Formats/Latest`.
//!
//! - [`cadena`]: encuentra los registros (cabecera, cuerpo y grafico de cada
//!   elemento) en una particion descomprimida.
//! - [`objeto`]: lee un objeto cualquiera con el esquema, sin saber nada de
//!   su clase: campos, punteros, mapas, cadenas.
//! - [`texto`]: un objeto leido como arbol de texto.
//!
//! Que un objeto se lea y termine justo en el eco de su registro es la
//! prueba de que se leyo bien: un campo mal medido corre todo lo que sigue.
//! Ver `docs/formato-rvt.md`, «El grafo de objetos».

pub mod cadena;
pub mod documento;
pub mod objeto;
pub mod texto;

use crate::esquema::Esquema;
use cadena::{Reglas, Sobre, Tramo};
use objeto::{Fallo, Lector, Lectura, Planos, Valor};

/// Las reglas de los registros de un archivo: el sobre de su version y las
/// etiquetas de su esquema.
/// Las reglas de un archivo abierto. Si su esquema no las da (no tiene
/// `ElementHeader`), el error dice por que: una version anterior a las que
/// se leen, o un esquema que no se entiende.
pub(crate) fn reglas_de(r: &crate::Revit, e: &Esquema) -> crate::Resultado<Reglas> {
    let v = r.info().version;
    reglas(e, v).ok_or({
        if v != 0 && v < *crate::VERSIONES_SOPORTADAS.start() {
            crate::Error::VersionNoSoportada(v)
        } else {
            crate::Error::Formato("el esquema no tiene ElementHeader")
        }
    })
}

pub fn reglas(e: &Esquema, version: u32) -> Option<Reglas> {
    Some(Reglas {
        sobre: Sobre::de_version(version),
        cabecera: e.por_nombre("ElementHeader")?.etiqueta,
        max_etiqueta: e.clases.last()?.etiqueta,
    })
}

/// Lee el objeto de un registro y comprueba que termina en su eco.
pub fn leer_tramo(d: &[u8], t: &Tramo, e: &Esquema, planos: &mut Planos) -> Result<Lectura, Fallo> {
    match leer_tramo_parcial(d, t, e, planos) {
        (l, None) => Ok(l),
        (_, Some(f)) => Err(f),
    }
}

/// Como [`leer_tramo`], pero si falla devuelve tambien lo leido (ver
/// [`objeto::Lector::leer_parcial`]).
pub fn leer_tramo_parcial(
    d: &[u8],
    t: &Tramo,
    e: &Esquema,
    planos: &mut Planos,
) -> (Lectura, Option<Fallo>) {
    let cuerpo = d.get(..t.fin).unwrap_or(d);
    let mut l = Lector::nuevo(cuerpo, t.objeto + 2, e, planos);
    let (lec, fallo) = l.leer_parcial(t.etiqueta);
    if fallo.is_none() && lec.fin != t.fin {
        let f = Fallo {
            en: lec.fin,
            que: format!(
                "termino {} bytes antes del eco",
                t.fin.saturating_sub(lec.fin)
            ),
        };
        return (lec, Some(f));
    }
    (lec, fallo)
}

/// Las clases de `clase` hacia arriba (la propia primero), con tope.
fn cadena_de_clases(e: &Esquema, clase: u16, out: &mut [u16; 32]) -> usize {
    let mut n = 0;
    let mut c = e.por_etiqueta(clase);
    while let Some(k) = c {
        if n == out.len() || out[..n].contains(&k.etiqueta) {
            break;
        }
        out[n] = k.etiqueta;
        n += 1;
        c = k.base.and_then(|b| e.por_etiqueta(b));
    }
    n
}

/// Los nombres de los campos de una clase y sus bases, en el orden en que
/// se leen (de la base a la clase).
pub fn nombres_de_campos(e: &Esquema, clase: u16) -> Vec<String> {
    let mut cad = [0u16; 32];
    let n = cadena_de_clases(e, clase, &mut cad);
    cad[..n]
        .iter()
        .rev()
        .filter_map(|t| e.por_etiqueta(*t))
        .flat_map(|k| k.definicion.iter().map(|f| f.nombre.clone()))
        .collect()
}

/// Si `clase` es `nombre` o deriva de ella.
pub fn es_de(e: &Esquema, clase: u16, nombre: &str) -> bool {
    let mut cad = [0u16; 32];
    let n = cadena_de_clases(e, clase, &mut cad);
    cad[..n]
        .iter()
        .any(|t| e.por_etiqueta(*t).is_some_and(|k| k.nombre == nombre))
}

/// Acceso por nombre a los campos de una lectura.
#[derive(Clone, Copy)]
pub struct Acceso<'a> {
    pub l: &'a Lectura,
    pub e: &'a Esquema,
}

impl<'a> Acceso<'a> {
    pub fn nuevo(l: &'a Lectura, e: &'a Esquema) -> Self {
        Self { l, e }
    }

    /// El nombre de la clase de un objeto.
    pub fn clase(&self, obj: u32) -> Option<&'a str> {
        let o = self.l.objeto(obj)?;
        self.e.por_etiqueta(o.clase).map(|c| c.nombre.as_str())
    }

    /// El campo `nombre` del objeto `obj` (el primero con ese nombre,
    /// buscando desde la base).
    pub fn campo(&self, obj: u32, nombre: &str) -> Option<&'a Valor> {
        let o = self.l.objeto(obj)?;
        let mut cad = [0u16; 32];
        let n = cadena_de_clases(self.e, o.clase, &mut cad);
        let mut k = 0usize;
        for t in cad[..n].iter().rev() {
            let c = self.e.por_etiqueta(*t)?;
            for f in &c.definicion {
                if f.nombre == nombre {
                    return o.campos.get(k);
                }
                k += 1;
            }
        }
        None
    }

    /// El objeto al que apunta (o que es, por valor) el campo.
    pub fn sub(&self, obj: u32, nombre: &str) -> Option<u32> {
        match self.campo(obj, nombre)? {
            Valor::Objeto(i) => Some(*i),
            _ => None,
        }
    }

    pub fn id(&self, obj: u32, nombre: &str) -> Option<i64> {
        self.campo(obj, nombre)?.como_id()
    }
    pub fn real(&self, obj: u32, nombre: &str) -> Option<f64> {
        self.campo(obj, nombre)?.como_real()
    }
    pub fn entero(&self, obj: u32, nombre: &str) -> Option<i64> {
        self.campo(obj, nombre)?.como_entero()
    }
    pub fn cadena(&self, obj: u32, nombre: &str) -> Option<&'a str> {
        match self.campo(obj, nombre)? {
            Valor::Cadena(s) => Some(&**s),
            _ => None,
        }
    }
    pub fn lista(&self, obj: u32, nombre: &str) -> &'a [Valor] {
        self.campo(obj, nombre).map_or(&[], |v| v.como_lista())
    }
    /// Un arreglo de reales (`[f64; n]`).
    pub fn reales(&self, obj: u32, nombre: &str) -> Vec<f64> {
        self.lista(obj, nombre)
            .iter()
            .filter_map(Valor::como_real)
            .collect()
    }
}

/// Un objeto con los nombres de sus campos (para JSON y volcados).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ObjetoNombrado {
    /// Su indice en la lectura (lo que nombran los `Valor::Objeto`).
    pub indice: u32,
    pub clase: String,
    pub campos: Vec<(String, objeto::Valor)>,
}

/// Un registro de un elemento, leido con los nombres de los campos.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct RegistroNombrado {
    pub particion: String,
    /// `cabecera`, `cuerpo` o `grafico`.
    pub registro: &'static str,
    pub documento: u16,
    /// Si se leyo entero (hasta su eco).
    pub completo: bool,
    pub objetos: Vec<ObjetoNombrado>,
}

/// Una lectura con los nombres de los campos.
pub fn nombrar(l: &Lectura, e: &Esquema) -> Vec<ObjetoNombrado> {
    l.objetos
        .iter()
        .enumerate()
        .map(|(i, o)| ObjetoNombrado {
            indice: i as u32,
            clase: e
                .por_etiqueta(o.clase)
                .map(|c| c.nombre.clone())
                .unwrap_or_default(),
            campos: nombres_de_campos(e, o.clase)
                .into_iter()
                .zip(o.campos.iter().cloned())
                .collect(),
        })
        .collect()
}

/// Todos los registros de un elemento (de todas las particiones), leidos
/// con el esquema. Recorre las particiones de a una.
pub fn registros_de(r: &crate::Revit, id: u32) -> crate::Resultado<Vec<RegistroNombrado>> {
    let e = r.esquema_compartido()?;
    let reglas = reglas_de(r, &e)?;
    let mut out = Vec::new();
    for p in r.particiones() {
        let d = r.inflar_flujo(&p.ruta)?;
        let tramos = cadena::recorrer(&d.datos, &reglas, r.limites().max_elementos);
        let mut planos = Planos::para(&e);
        for ((doc, i), t) in documento::agrupar(&tramos, &e) {
            if i != u64::from(id) || doc != 0 {
                continue;
            }
            for (nombre, x) in [
                ("cabecera", t.cabecera),
                ("cuerpo", t.cuerpo),
                ("grafico", t.grafico),
            ] {
                let Some(x) = x else { continue };
                let (l, f) = leer_tramo_parcial(&d.datos, &x, &e, &mut planos);
                out.push(RegistroNombrado {
                    particion: p.ruta.clone(),
                    registro: nombre,
                    documento: doc,
                    completo: f.is_none(),
                    objetos: nombrar(&l, &e),
                });
            }
        }
    }
    Ok(out)
}
