//! `Global/ElemTable`: el indice de elementos (cada ElementId del archivo y
//! el elemento al que pertenece).
//!
//! Disposicion (medida por la comunidad y documentada por rvt-rs,
//! Apache-2.0; ver `docs/formato-rvt.md`): tras descomprimir, un `u16` (la
//! etiqueta de la clase `ElemTable` en el esquema del archivo) y un `u32` con
//! el numero de registros en `0x02`; los registros empiezan en `0x06`:
//!
//! | Versiones        | Registro | Campos                                         |
//! |------------------|----------|------------------------------------------------|
//! | Revit ≤ 2023     | 28 B     | `u32 id`, `u32 id`, 16 B, `u32 dueno`          |
//! | Revit 2024 y mas | 40 B     | `u64 id`, 12 B, `u64 id`, `u64 dueno`, `u32`   |
//!
//! El dueno sin valor es todo `0xFF` (proyectos) o `0` (familias). Los ids
//! suben estrictamente; eso es lo que aqui se usa para elegir la disposicion.
//! El codigo es propio.

use crate::error::{Error, Resultado};

/// Un registro del indice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Elemento {
    /// El ElementId.
    pub id: u32,
    /// El segundo id del registro: igual a `id` casi siempre; cuando difiere
    /// (2024+), es el id con el que el elemento aparece en su particion.
    pub id_declarado: u32,
    /// El elemento al que pertenece, si tiene.
    pub dueno: Option<u32>,
}

/// El indice entero.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct TablaElementos {
    /// Etiqueta de la clase `ElemTable` en el esquema (igual en todos los archivos de una version).
    pub etiqueta: u16,
    /// Bytes de cada registro (28 o 40).
    pub registro: usize,
    pub elementos: Vec<Elemento>,
}

impl TablaElementos {
    /// Busqueda binaria por id (los ids suben).
    pub fn buscar(&self, id: u32) -> Option<&Elemento> {
        self.elementos
            .binary_search_by_key(&id, |e| e.id)
            .ok()
            .map(|i| &self.elementos[i])
    }
}

fn u32_en(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn u64_en(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

fn leer_con(d: &[u8], n: usize, registro: usize) -> Option<Vec<Elemento>> {
    let fin = 6usize.checked_add(n.checked_mul(registro)?)?;
    if fin > d.len() {
        return None;
    }
    let mut v = Vec::with_capacity(n);
    let mut anterior: Option<u32> = None;
    for k in 0..n {
        let r = &d[6 + k * registro..6 + (k + 1) * registro];
        let (id, id2, dueno_crudo, todo_ff) = if registro == 28 {
            let o = u32_en(r, 24)?;
            (u32_en(r, 0)?, u32_en(r, 4)?, u64::from(o), o == u32::MAX)
        } else {
            let id = u64_en(r, 0)?;
            let id2 = u64_en(r, 20)?;
            let o = u64_en(r, 28)?;
            if id > u64::from(u32::MAX) {
                return None;
            }
            (id as u32, id2 as u32, o, o == u64::MAX)
        };
        if anterior.is_some_and(|a| id <= a) {
            return None;
        }
        anterior = Some(id);
        let dueno = (!todo_ff && dueno_crudo != 0)
            .then(|| u32::try_from(dueno_crudo).ok())
            .flatten();
        v.push(Elemento {
            id,
            id_declarado: id2,
            dueno,
        });
    }
    Some(v)
}

/// Lee el indice ya descomprimido. `version` (el ano) solo decide que
/// disposicion probar primero.
pub fn leer(d: &[u8], version: u32, max_registros: usize) -> Resultado<TablaElementos> {
    let etiqueta = d
        .get(..2)
        .map(|x| u16::from_le_bytes([x[0], x[1]]))
        .ok_or(Error::Formato("ElemTable corta"))?;
    let n = u32_en(d, 2).ok_or(Error::Formato("ElemTable corta"))? as usize;
    if n > max_registros {
        return Err(Error::Limite("demasiados elementos"));
    }
    let orden: [usize; 2] = if version >= 2024 || version == 0 {
        [40, 28]
    } else {
        [28, 40]
    };
    for registro in orden {
        if let Some(elementos) = leer_con(d, n, registro) {
            return Ok(TablaElementos {
                etiqueta,
                registro,
                elementos,
            });
        }
    }
    Err(Error::Formato("ElemTable con una disposicion desconocida"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn registros_de_28_y_40() {
        let mut d = vec![0x96, 0x04, 2, 0, 0, 0];
        for (id, dueno) in [(0u32, 17u32), (3, 0)] {
            d.extend(id.to_le_bytes());
            d.extend(id.to_le_bytes());
            d.extend([0u8; 16]);
            d.extend(dueno.to_le_bytes());
        }
        let t = leer(&d, 2016, 1000).unwrap();
        assert_eq!(t.registro, 28);
        assert_eq!(t.elementos[0].dueno, Some(17));
        assert_eq!(t.elementos[1].dueno, None);

        let mut d = vec![0x83, 0x05, 2, 0, 0, 0];
        for id in [5u64, 9] {
            d.extend(id.to_le_bytes());
            d.extend([0u8; 12]);
            d.extend(id.to_le_bytes());
            d.extend(u64::MAX.to_le_bytes());
            d.extend([0u8; 4]);
        }
        let t = leer(&d, 2024, 1000).unwrap();
        assert_eq!(t.registro, 40);
        assert_eq!(t.buscar(9).unwrap().dueno, None);
    }
}
