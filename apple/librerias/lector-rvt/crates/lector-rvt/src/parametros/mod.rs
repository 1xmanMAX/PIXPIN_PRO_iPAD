//! Los parametros: los valores de cada elemento y las definiciones de los
//! parametros de proyecto, compartidos y de familia.
//!
//! Donde estan (medido sobre las muestras; ver `docs/formato-rvt.md`):
//!
//! - **Valores de un elemento** (`Element`): cuatro punteros,
//!   `m_pParamValueSetDouble`, `…Int`, `…AString` y `…ElementId`, cada uno a
//!   un mapa `m_paramSet` de `ParamValue*` con `m_paramId` (el parametro) y
//!   `m_value`. Es lo que el usuario cambio del valor por defecto.
//! - **Valores de familia** (`FamilySymbol.m_pParams`,
//!   `FamilyInstance.m_pInstParams`): un `FamilyParams` con `m_params`, una
//!   lista de `NamedParam` (`m_paramId`, `m_value` real, `m_int`, `m_str`,
//!   `m_elemId`): los parametros de tipo y de instancia de la familia.
//! - **Definiciones**: los elementos `ParamElem*` (`ParamElemExternal` es un
//!   parametro compartido, con su GUID en `m_externalParamKey`;
//!   `ParamElemFamily` uno de familia; `ParamElem` uno de proyecto). Su
//!   `m_pParamDef` trae `m_caption` (el nombre), `m_specTypeId` (el tipo de
//!   dato, `autodesk.spec.aec:length-1.0.0`) y `m_groupTypeId` (el grupo).
//!   `ParamBinding` une un parametro de proyecto con una categoria.
//! - **Parametros integrados** (`BuiltInParameter`, ids negativos): el
//!   archivo no guarda sus nombres; [`integrado`] tiene los comprobados.

use crate::grafo::Acceso;
use crate::grafo::objeto::Valor as ValorGrafo;

/// Como se guarda un valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Almacenamiento {
    Real,
    Entero,
    Texto,
    Id,
}

/// Un valor de parametro.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
#[cfg_attr(feature = "serde", serde(untagged))]
pub enum ValorParametro {
    Real(f64),
    Entero(i64),
    Texto(String),
    /// Un ElementId (`-1` es ninguno).
    Id(i64),
}

impl ValorParametro {
    pub fn almacenamiento(&self) -> Almacenamiento {
        match self {
            ValorParametro::Real(_) => Almacenamiento::Real,
            ValorParametro::Entero(_) => Almacenamiento::Entero,
            ValorParametro::Texto(_) => Almacenamiento::Texto,
            ValorParametro::Id(_) => Almacenamiento::Id,
        }
    }
    pub fn como_texto(&self) -> String {
        match self {
            ValorParametro::Real(x) => format!("{x}"),
            ValorParametro::Entero(x) | ValorParametro::Id(x) => x.to_string(),
            ValorParametro::Texto(s) => s.clone(),
        }
    }
}

/// De donde salio un valor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum Origen {
    /// Los `m_pParamValueSet*` del elemento.
    Elemento,
    /// Los `NamedParam` de su familia (tipo o instancia).
    Familia,
}

/// Un parametro con su valor.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Parametro {
    /// El id del parametro: negativo, integrado; positivo, un `ParamElem*`.
    pub id: i64,
    /// El nombre, si se conoce (lo llena `Modelo`).
    pub nombre: Option<String>,
    pub almacenamiento: Almacenamiento,
    pub valor: ValorParametro,
    pub origen: Origen,
}

/// Que clase de definicion es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ClaseDefinicion {
    /// Parametro compartido (`ParamElemExternal`).
    Compartido,
    /// Parametro de familia (`ParamElemFamily`).
    Familia,
    /// Parametro de proyecto u otro (`ParamElem`…).
    Proyecto,
}

/// Una definicion de parametro (un elemento `ParamElem*`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Definicion {
    pub id: u32,
    pub nombre: String,
    pub clase: ClaseDefinicion,
    /// El GUID de un parametro compartido (texto, como lo escribe Revit).
    pub guid: Option<String>,
    /// El tipo de dato (`autodesk.spec.aec:length-1.0.0`).
    pub especie: Option<String>,
    /// El grupo (`autodesk.parameter.group:dimensions-1.0.0`).
    pub grupo: Option<String>,
    /// El ForgeTypeId del parametro.
    pub tipo_forge: Option<String>,
    /// Las categorias a las que esta ligado (parametros de proyecto).
    pub categorias: Vec<i64>,
    /// De instancia (`true`) o de tipo (`false`), si se sabe por su enlace.
    pub de_instancia: Option<bool>,
}

fn valor_de(v: &ValorGrafo) -> Option<ValorParametro> {
    Some(match v {
        ValorGrafo::Real(x) => ValorParametro::Real(*x),
        ValorGrafo::Entero(x) => ValorParametro::Entero(*x),
        ValorGrafo::Bool(b) => ValorParametro::Entero(i64::from(*b)),
        ValorGrafo::Cadena(s) => ValorParametro::Texto(s.to_string()),
        ValorGrafo::Id(i) => ValorParametro::Id(*i),
        _ => return None,
    })
}

/// Los valores de los `m_pParamValueSet*` de un objeto.
pub fn de_conjuntos(a: &Acceso<'_>, obj: u32, out: &mut Vec<Parametro>) {
    for campo in [
        "m_pParamValueSetDouble",
        "m_pParamValueSetInt",
        "m_pParamValueSetAString",
        "m_pParamValueSetElementId",
    ] {
        let Some(c) = a.sub(obj, campo) else { continue };
        for v in a.lista(c, "m_paramSet") {
            let ValorGrafo::Objeto(p) = v else { continue };
            let (Some(id), Some(valor)) = (
                a.id(*p, "m_paramId"),
                a.campo(*p, "m_value").and_then(valor_de),
            ) else {
                continue;
            };
            out.push(Parametro {
                id,
                nombre: None,
                almacenamiento: valor.almacenamiento(),
                valor,
                origen: Origen::Elemento,
            });
        }
    }
}

/// Los `NamedParam` de un `FamilyParams`.
pub fn de_familia(a: &Acceso<'_>, familia_params: u32, out: &mut Vec<Parametro>) {
    for v in a.lista(familia_params, "m_params") {
        let ValorGrafo::Objeto(p) = v else { continue };
        let Some(id) = a.id(*p, "m_paramId") else {
            continue;
        };
        // Un NamedParam guarda los cuatro; el que tiene contenido es el valor.
        let texto = a.cadena(*p, "m_str").filter(|s| !s.is_empty());
        let elem = a.id(*p, "m_elemId").filter(|x| *x != -1);
        let real = a.real(*p, "m_value");
        let entero = a.entero(*p, "m_int");
        let valor = if let Some(s) = texto {
            ValorParametro::Texto(s.to_string())
        } else if let Some(e) = elem {
            ValorParametro::Id(e)
        } else if let Some(x) = real.filter(|x| *x != 0.0) {
            ValorParametro::Real(x)
        } else if let Some(i) = entero.filter(|i| *i != 0) {
            ValorParametro::Entero(i)
        } else {
            ValorParametro::Real(real.unwrap_or(0.0))
        };
        out.push(Parametro {
            id,
            nombre: None,
            almacenamiento: valor.almacenamiento(),
            valor,
            origen: Origen::Familia,
        });
    }
}

fn forge(a: &Acceso<'_>, obj: u32, campo: &str) -> Option<String> {
    let f = a.sub(obj, campo)?;
    a.cadena(f, "m_typeId")
        .map(str::to_string)
        .filter(|s| !s.is_empty())
}

/// El GUID de 16 bytes como lo escribe Revit (`f50a900e-003c-4310-88c5-59bd60dc7345`).
pub fn guid_texto(g: &[u8; 16]) -> String {
    let d1 = u32::from_le_bytes([g[0], g[1], g[2], g[3]]);
    let d2 = u16::from_le_bytes([g[4], g[5]]);
    let d3 = u16::from_le_bytes([g[6], g[7]]);
    format!(
        "{d1:08x}-{d2:04x}-{d3:04x}-{:02x}{:02x}-{}",
        g[8],
        g[9],
        g[10..]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>()
    )
}

/// La definicion de un elemento `ParamElem*` (raiz `obj`, clase `clase`).
pub fn definicion(a: &Acceso<'_>, id: u32, clase: &str) -> Option<Definicion> {
    if !clase.starts_with("ParamElem") {
        return None;
    }
    let def = a.sub(0, "m_pParamDef")?;
    let nombre = a.cadena(def, "m_caption")?.to_string();
    let guid = a
        .sub(0, "m_externalParamKey")
        .and_then(|k| a.sub(k, "m_guidValue"))
        .and_then(|g| match a.campo(g, "m_guid") {
            Some(ValorGrafo::Guid(b)) => Some(guid_texto(b)),
            _ => None,
        });
    Some(Definicion {
        id,
        nombre,
        clase: match clase {
            "ParamElemExternal" => ClaseDefinicion::Compartido,
            "ParamElemFamily" => ClaseDefinicion::Familia,
            _ => ClaseDefinicion::Proyecto,
        },
        guid,
        especie: forge(a, def, "m_specTypeId"),
        grupo: forge(a, def, "m_groupTypeId"),
        tipo_forge: forge(a, def, "m_typeId"),
        categorias: Vec::new(),
        de_instancia: None,
    })
}

/// Un `ParamBinding`: (parametro, categoria, de instancia).
pub fn enlace(a: &Acceso<'_>) -> Option<(i64, i64, Option<bool>)> {
    let p = a.id(0, "m_paramId")?;
    let c = a.id(0, "m_categoryId")?;
    let inst = a.entero(0, "m_elemOrSymbol").map(|x| x == 1);
    Some((p, c, inst))
}

/// Parametros integrados comprobados: `(id, nombre BuiltInParameter, nombre visible)`.
///
/// Comprobados en las muestras por su valor (el ancho y el alto de un tipo
/// de puerta o ventana, el espesor; el nombre y el numero de los locales,
/// que son los de las fichas de los locales), y los que rvt-rs mide contra
/// las exportaciones de Revit (`partition_type_parameters.rs`, RE-45,
/// RE-93).
pub const INTEGRADOS: &[(i64, &str, &str)] = &[
    (-1001300, "FAMILY_HEIGHT_PARAM", "Height"),
    (-1001301, "FAMILY_WIDTH_PARAM", "Width"),
    (-1001302, "FAMILY_THICK_PARAM", "Thickness"),
    (-1001304, "FAMILY_ROUGH_HEIGHT_PARAM", "Rough Height"),
    (-1001305, "FAMILY_ROUGH_WIDTH_PARAM", "Rough Width"),
    (-1006900, "ROOM_NAME", "Name"),
    (-1006901, "ROOM_NUMBER", "Number"),
    // Los de identidad (comprobados con los valores de las muestras de
    // Autodesk de 2024: marcas de puerta, codigos Uniformat, notas clave…).
    (-1001203, "ALL_MODEL_MARK", "Mark"),
    (-1001405, "ALL_MODEL_TYPE_MARK", "Type Mark"),
    (-1010106, "ALL_MODEL_INSTANCE_COMMENTS", "Comments"),
    (-1010105, "ALL_MODEL_TYPE_COMMENTS", "Type Comments"),
    (-1010103, "ALL_MODEL_DESCRIPTION", "Description"),
    (-1010109, "ALL_MODEL_MODEL", "Model"),
    (-1010108, "ALL_MODEL_MANUFACTURER", "Manufacturer"),
    (-1010104, "ALL_MODEL_URL", "URL"),
    (-1002500, "UNIFORMAT_CODE", "Assembly Code"),
    (-1140422, "KEYNOTE_PARAM", "Keynote"),
    (-1001206, "FIRE_RATING", "Fire Rating"),
    (-1001210, "DOOR_FRAME_MATERIAL", "Frame Material"),
    (-1001208, "DOOR_FINISH", "Finish"),
    (
        -1005437,
        "ANALYTIC_CONSTRUCTION_LOOKUP_TABLE",
        "Analytic Construction",
    ),
    // Muros.
    (-1001105, "WALL_USER_HEIGHT_PARAM", "Unconnected Height"),
    (-1001108, "WALL_BASE_OFFSET", "Base Offset"),
    (-1001109, "WALL_TOP_OFFSET", "Top Offset"),
    // Habitaciones.
    (-1006903, "ROOM_FINISH_FLOOR", "Floor Finish"),
    (-1006904, "ROOM_FINISH_WALL", "Wall Finish"),
    (-1006905, "ROOM_FINISH_CEILING", "Ceiling Finish"),
    (-1006906, "ROOM_FINISH_BASE", "Base Finish"),
    // Informacion de proyecto.
    (-1006316, "PROJECT_NUMBER", "Project Number"),
    (-1006317, "PROJECT_NAME", "Project Name"),
    (-1006318, "PROJECT_ADDRESS", "Project Address"),
    (-1006319, "CLIENT_NAME", "Client Name"),
    (-1006320, "PROJECT_STATUS", "Project Status"),
    (-1006321, "PROJECT_ISSUE_DATE", "Project Issue Date"),
    (-1019005, "PROJECT_AUTHOR", "Author"),
    (-1019006, "PROJECT_BUILDING_NAME", "Building Name"),
    (
        -1019007,
        "PROJECT_ORGANIZATION_DESCRIPTION",
        "Organization Description",
    ),
    (-1019008, "PROJECT_ORGANIZATION_NAME", "Organization Name"),
];

/// Los parametros integrados que son **una longitud** (su valor va en pies).
pub fn es_longitud(id: i64) -> bool {
    matches!(
        id,
        -1001300 | -1001301 | -1001302 | -1001304 | -1001305 | -1001105 | -1001108 | -1001109
    )
}

/// El nombre visible de un parametro integrado, si se conoce.
pub fn integrado(id: i64) -> Option<&'static str> {
    INTEGRADOS.iter().find(|x| x.0 == id).map(|x| x.2)
}
