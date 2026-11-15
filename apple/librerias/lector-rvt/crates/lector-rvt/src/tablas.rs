//! **Las tablas de planificacion** (`DBViewSchedule`): que cuenta cada una
//! (su categoria y sus campos, con el parametro de cada columna), como se
//! ordena y agrupa, y la tabla tal como Revit la dejo guardada.
//!
//! Medido el 12-nov-2026 en las muestras de Autodesk de Revit 2024 (ver
//! `docs/formato-rvt.md`, «Tablas»):
//!
//! - `m_pSchema` (`ScheduleSchema`): `m_categoryId`, `m_pFields`
//!   (`ScheduleField`: `m_columnHeading`, `m_paramElemId`, `m_hidden`,
//!   `m_sourceType`) con sus ids en `m_fieldIds` (en el mismo orden),
//!   `m_sortFieldArr` (`m_fieldId.m_id`, `m_sortOrder`), `m_filterArr` y
//!   `m_bInstanceSchedule` (una fila por ejemplar, o una por grupo).
//! - `m_pData` (`ScheduleData`): `m_SectionData`, la cabecera (el titulo) y
//!   el cuerpo; cada seccion con sus filas de `TableCellData`: `m_text`,
//!   `m_paramId`, `m_cellType`. **Las celdas de parametro van vacias**:
//!   Revit las rellena al abrir; solo las calculadas (el recuento) y los
//!   encabezados traen su texto. Las filas y su orden si estan.

use crate::grafo::Acceso;
use crate::grafo::objeto::Valor;

/// Una columna de una tabla.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Campo {
    pub id: i64,
    /// El parametro que escribe (negativo: integrado).
    pub parametro: i64,
    pub cabecera: String,
    pub oculto: bool,
    /// `m_sourceType`: 0 del tipo o del ejemplar, 1 del ejemplar, 2 el
    /// recuento, 3 una formula…
    pub fuente: i64,
}

/// Una celda guardada.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Celda {
    pub texto: String,
    pub parametro: i64,
    /// `m_cellType`: 0 texto, 2 parametro, 3 vacia o heredada, 6 calculada.
    pub tipo: i64,
}

/// Una tabla de planificacion.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Tabla {
    pub id: u32,
    pub nombre: String,
    pub categoria: Option<i64>,
    pub campos: Vec<Campo>,
    /// Por que campos se ordena: su id y si es descendente.
    pub orden: Vec<(i64, bool)>,
    /// Una fila por ejemplar (`m_bInstanceSchedule`); si no, una por grupo.
    pub por_ejemplar: bool,
    pub es_plantilla: bool,
    pub cuantos_filtros: usize,
    /// El cuerpo guardado: sus filas (la primera suele ser la de los
    /// encabezados).
    pub filas: Vec<Vec<Celda>>,
}

/// La tabla de un cuerpo `DBViewSchedule`.
pub fn de_elemento(a: &Acceso<'_>, id: u32) -> Option<Tabla> {
    let esquema = a.sub(0, "m_pSchema")?;
    let ids: Vec<i64> = a
        .lista(esquema, "m_fieldIds")
        .iter()
        .filter_map(|v| match v {
            Valor::Objeto(o) => a.entero(*o, "m_id"),
            _ => None,
        })
        .collect();
    let campos: Vec<Campo> = a
        .lista(esquema, "m_pFields")
        .iter()
        .enumerate()
        .filter_map(|(k, v)| match v {
            Valor::Objeto(f) => Some(Campo {
                id: ids.get(k).copied().unwrap_or(k as i64),
                parametro: a.id(*f, "m_paramElemId").unwrap_or(-1),
                cabecera: a
                    .cadena(*f, "m_columnHeading")
                    .unwrap_or_default()
                    .to_string(),
                oculto: a.entero(*f, "m_hidden").unwrap_or(0) != 0,
                fuente: a.entero(*f, "m_sourceType").unwrap_or(0),
            }),
            _ => None,
        })
        .collect();
    let orden = a
        .lista(esquema, "m_sortFieldArr")
        .iter()
        .filter_map(|v| match v {
            Valor::Objeto(s) => Some((
                a.sub(*s, "m_fieldId").and_then(|f| a.entero(f, "m_id"))?,
                a.entero(*s, "m_sortOrder").unwrap_or(0) != 0,
            )),
            _ => None,
        })
        .collect();
    // El cuerpo: la ultima seccion con filas.
    let mut filas: Vec<Vec<Celda>> = Vec::new();
    if let Some(datos) = a.sub(0, "m_pData") {
        for s in a.lista(datos, "m_SectionData").iter().rev() {
            let Valor::Objeto(s) = s else { continue };
            let f: Vec<Vec<Celda>> = a
                .lista(*s, "m_tableCells")
                .iter()
                .filter_map(|v| match v {
                    Valor::Objeto(r) => Some(
                        a.lista(*r, "m_arrCells")
                            .iter()
                            .filter_map(|c| match c {
                                Valor::Objeto(c) => Some(Celda {
                                    texto: a.cadena(*c, "m_text").unwrap_or_default().to_string(),
                                    parametro: a.id(*c, "m_paramId").unwrap_or(-1),
                                    tipo: a.entero(*c, "m_cellType").unwrap_or(0),
                                }),
                                _ => None,
                            })
                            .collect(),
                    ),
                    _ => None,
                })
                .collect();
            if !f.is_empty() {
                filas = f;
                break;
            }
        }
    }
    Some(Tabla {
        id,
        nombre: a.cadena(0, "m_viewName").unwrap_or_default().to_string(),
        categoria: a.id(esquema, "m_categoryId").filter(|c| *c != -1),
        campos,
        orden,
        por_ejemplar: a.entero(esquema, "m_bInstanceSchedule").unwrap_or(1) != 0,
        es_plantilla: a.entero(0, "m_isTemplate").unwrap_or(0) != 0,
        cuantos_filtros: a.lista(esquema, "m_filterArr").len(),
        filas,
    })
}
