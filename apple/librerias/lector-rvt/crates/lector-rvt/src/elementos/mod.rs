//! Los elementos: el indice `Global/ElemTable` ([`tabla`]) y el modelo de
//! cada elemento sacado de su cabecera y su cuerpo ([`ElementoModelo`]).
//!
//! De la cabecera (`ElementHeader`, en todos los elementos): la categoria
//! (`m_categroryId`), la familia de una subcategoria (`m_familyId`), la
//! vista duena (`m_ownerViewId`), la opcion de diseno, el contenedor
//! (`m_unplacedOwnerId`: un grupo), la clase (`m_classDef`), la caja
//! (`m_pBBox`, un `Outline` en pies) y los padres (`m_parents`).
//!
//! Del cuerpo: el id, el nivel (`m_assocLevelId`, o `m_scheduleOnlyLevelId`
//! en los ejemplares de MEP), las fases
//! (`m_createdPhaseId`, `m_demolishedPhaseId`), los parametros, el nombre
//! (segun la clase: ver [`nombre`]), el tipo (ver [`tipo`]), el anfitrion
//! (`FamilyInstance.m_hostId`) y la colocacion de un ejemplar
//! (`m_pInstanceInfo`: un `Trf` con la matriz y el origen).

pub mod categorias;
pub mod tabla;

pub use tabla::{Elemento, TablaElementos, leer};

use crate::grafo::objeto::Valor;
use crate::grafo::{self, Acceso};
use crate::parametros::{self, Parametro};

/// Un elemento del modelo.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct ElementoModelo {
    pub id: u32,
    /// La clase del esquema (`FamilyInstance`, `SWall`, `Level`…).
    pub clase: String,
    /// La categoria: negativa, integrada (`BuiltInCategory`); positiva, una
    /// subcategoria (`CategoryElem`).
    pub categoria: Option<i64>,
    /// `OST_Walls`… (o el nombre de la subcategoria).
    pub categoria_nombre: Option<String>,
    pub nombre: Option<String>,
    /// Si es un tipo (deriva de `Symbol`).
    pub es_tipo: bool,
    /// El tipo de un ejemplar (`FamilySymbol`, `WallType`…).
    pub tipo: Option<u32>,
    /// La familia: de un tipo, la suya; de un ejemplar, la de su tipo.
    pub familia: Option<u32>,
    pub nivel: Option<u32>,
    /// Muros: el nivel superior.
    pub nivel_superior: Option<u32>,
    pub fase_creada: Option<u32>,
    pub fase_demolida: Option<u32>,
    pub opcion_diseno: Option<u32>,
    pub anfitrion: Option<u32>,
    /// La vista a la que pertenece (anotaciones).
    pub vista: Option<u32>,
    /// El grupo o conjunto que lo contiene.
    pub contenedor: Option<u32>,
    /// La caja en pies: `[xmin, ymin, zmin, xmax, ymax, zmax]`.
    pub caja: Option<[f64; 6]>,
    /// Ejemplares: la matriz 3x3 por filas y el origen (pies).
    pub transformacion: Option<[f64; 12]>,
    /// Ejemplares: el tipo (variante) cuya geometria se dibuja.
    pub simbolo_geometria: Option<u32>,
    pub parametros: Vec<Parametro>,
    /// La particion donde esta (`Partitions/NN`).
    pub particion: u32,
    /// El subproyecto (workset), si el archivo es de trabajo compartido.
    pub subproyecto: Option<u32>,
    /// Los materiales: los de sus parametros de material y, si no tiene,
    /// los de las capas de su tipo.
    pub materiales: Vec<u32>,
    /// Tipos de muro, suelo, cubierta y techo: sus capas
    /// (`HostObjAttr.m_pCompoundStructure`).
    pub capas: Vec<Capa>,
}

/// Una capa de un tipo compuesto (`CompoundStructureLayer`).
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Capa {
    pub material: Option<u32>,
    /// Espesor en pies.
    pub espesor: f64,
    /// `m_layerFunction` (el enum `MaterialFunctionAssignment` de la API:
    /// 0 estructura, 1 sustrato, 2 aislamiento, 3 acabado 1, 4 acabado 2,
    /// 5 membrana…; se guarda el numero).
    pub funcion: i64,
}

fn id_pos(v: Option<i64>) -> Option<u32> {
    v.filter(|x| *x > 0).and_then(|x| u32::try_from(x).ok())
}

/// El nombre propio de un elemento, segun su clase.
pub fn nombre(a: &Acceso<'_>, clase: &str) -> Option<String> {
    let e = a.e;
    let c = a.l.raiz()?.clase;
    let s = |x: Option<&str>| x.filter(|s| !s.is_empty()).map(str::to_string);
    if let Some(i) = a.sub(0, "m_symbolInfo") {
        return s(a.cadena(i, "m_name"));
    }
    if grafo::es_de(e, c, "DBView") {
        return s(a.cadena(0, "m_viewName"));
    }
    if grafo::es_de(e, c, "DatumPlane") {
        return s(a.cadena(0, "m_text"));
    }
    if let Some(m) = a.sub(0, "m_pMaterial") {
        return s(a.cadena(m, "m_name"));
    }
    if let Some(d) = a.sub(0, "m_pParamDef") {
        return s(a.cadena(d, "m_caption"));
    }
    if let Some(k) = a.sub(0, "m_pCategory") {
        return s(a.cadena(k, "m_name"));
    }
    let _ = clase;
    s(a.cadena(0, "m_name"))
}

/// El tipo de un ejemplar: el campo de la clase que lo nombra.
pub fn tipo(a: &Acceso<'_>) -> Option<u32> {
    for c in [
        "m_masterSymbolId",
        "m_WallAttributesId",
        "m_floorAttributesId",
        "m_roofAttributesId",
        "m_ceilingAttributesId",
        "m_attrId",
        "m_typeId",
        "m_idType",
    ] {
        if let Some(t) = id_pos(a.id(0, c)) {
            return Some(t);
        }
    }
    // Cualquier otro `m_…AttributesId` / `m_…AttrId` / `m_…TypeId` de la clase.
    let raiz = a.l.raiz()?;
    for (k, n) in grafo::nombres_de_campos(a.e, raiz.clase).iter().enumerate() {
        if (n.ends_with("AttributesId") || n.ends_with("AttrId") || n.ends_with("TypeId"))
            && let Some(Valor::Id(i)) = raiz.campos.get(k)
            && *i > 0
        {
            return u32::try_from(*i).ok();
        }
    }
    None
}

fn trf(a: &Acceso<'_>, t: u32) -> Option<[f64; 12]> {
    let filas = a.lista(t, "m_3x3");
    let or = a.reales(t, "m_or");
    if filas.len() != 3 || or.len() != 3 {
        return None;
    }
    let mut m = [0.0; 12];
    for (i, f) in filas.iter().enumerate() {
        let f: Vec<f64> = f.como_lista().iter().filter_map(Valor::como_real).collect();
        if f.len() != 3 {
            return None;
        }
        m[i * 3..i * 3 + 3].copy_from_slice(&f);
    }
    m[9..].copy_from_slice(&or);
    m.iter().all(|x| x.is_finite()).then_some(m)
}

/// La caja (`Outline.m_minmax`) de una cabecera.
pub fn caja(cab: &Acceso<'_>) -> Option<[f64; 6]> {
    let o = cab.sub(0, "m_pBBox")?;
    let mm = cab.lista(o, "m_minmax");
    if mm.len() != 2 {
        return None;
    }
    let mut c = [0.0; 6];
    for (i, p) in mm.iter().enumerate() {
        let p: Vec<f64> = p.como_lista().iter().filter_map(Valor::como_real).collect();
        if p.len() != 3 {
            return None;
        }
        c[i * 3..i * 3 + 3].copy_from_slice(&p);
    }
    c.iter().all(|x| x.is_finite()).then_some(c)
}

/// Arma el elemento con su cabecera y su cuerpo (los dos opcionales).
pub fn extraer(
    id: u32,
    particion: u32,
    cab: Option<&Acceso<'_>>,
    cue: Option<&Acceso<'_>>,
) -> ElementoModelo {
    let clase_cab = cab.and_then(|c| match c.campo(0, "m_classDef") {
        Some(Valor::Objeto(i)) => match c.campo(*i, "m_ref") {
            Some(Valor::Clase(k)) => c.e.por_etiqueta(*k).map(|x| x.nombre.clone()),
            _ => None,
        },
        _ => None,
    });
    let clase = cue
        .and_then(|c| c.clase(0).map(str::to_string))
        .or(clase_cab)
        .unwrap_or_default();
    let mut el = ElementoModelo {
        id,
        clase: clase.clone(),
        categoria: None,
        categoria_nombre: None,
        nombre: None,
        es_tipo: false,
        tipo: None,
        familia: None,
        nivel: None,
        nivel_superior: None,
        fase_creada: None,
        fase_demolida: None,
        opcion_diseno: None,
        anfitrion: None,
        vista: None,
        contenedor: None,
        caja: None,
        transformacion: None,
        simbolo_geometria: None,
        parametros: Vec::new(),
        particion,
        subproyecto: None,
        materiales: Vec::new(),
        capas: Vec::new(),
    };
    if let Some(c) = cab {
        el.categoria = c.id(0, "m_categroryId").filter(|x| *x != -1);
        el.vista = id_pos(c.id(0, "m_ownerViewId"));
        el.opcion_diseno = id_pos(c.id(0, "m_designOptionId"));
        el.contenedor = id_pos(c.id(0, "m_unplacedOwnerId"));
        el.caja = caja(c);
        if let Some(cat) = el.categoria.and_then(categorias::integrada) {
            el.categoria_nombre = Some(cat.1.to_string());
        }
    }
    let Some(a) = cue else { return el };
    let raiz = a.l.raiz().map(|o| o.clase).unwrap_or(0);
    el.es_tipo = grafo::es_de(a.e, raiz, "Symbol");
    el.nombre = nombre(a, &clase);
    el.nivel =
        id_pos(a.id(0, "m_assocLevelId")).or_else(|| id_pos(a.id(0, "m_scheduleOnlyLevelId")));
    el.nivel_superior = id_pos(a.id(0, "m_upToLevelId"));
    el.fase_creada = id_pos(a.id(0, "m_createdPhaseId"));
    el.fase_demolida = id_pos(a.id(0, "m_demolishedPhaseId"));
    if el.opcion_diseno.is_none() {
        el.opcion_diseno = id_pos(a.id(0, "m_designOptionId"));
    }
    if el.vista.is_none() {
        el.vista = id_pos(a.id(0, "m_ownerDBViewId"));
    }
    if el.es_tipo {
        el.familia = id_pos(a.id(0, "m_familyId"));
    } else {
        el.tipo = tipo(a);
    }
    el.anfitrion = id_pos(a.id(0, "m_hostId"));
    if let Some(info) = a.sub(0, "m_pInstanceInfo") {
        el.transformacion = a.sub(info, "m_Trf").and_then(|t| trf(a, t));
        el.simbolo_geometria = id_pos(a.id(info, "m_symbolId"));
    }
    if let Some(cs) = a.sub(0, "m_pCompoundStructure") {
        for v in a.lista(cs, "m_layers") {
            let Valor::Objeto(c) = v else { continue };
            el.capas.push(Capa {
                material: id_pos(a.id(*c, "m_materialId")),
                espesor: a.real(*c, "m_layerWidth").unwrap_or(0.0),
                funcion: a.entero(*c, "m_layerFunction").unwrap_or(-1),
            });
        }
    }
    parametros::de_conjuntos(a, 0, &mut el.parametros);
    for campo in ["m_pParams", "m_pInstParams"] {
        if let Some(fp) = a.sub(0, campo) {
            parametros::de_familia(a, fp, &mut el.parametros);
        }
    }
    // La marca de una puerta no va en sus parametros: va en
    // `m_oFamInstSpec` (`FamInstDoor.m_doorNumber`). Se da como su
    // parametro «Mark» (`ALL_MODEL_MARK`, -1001203), que es lo que escriben
    // su etiqueta y la tabla de puertas.
    const MARCA: i64 = -1_001_203;
    if let Some(n) = a
        .sub(0, "m_oFamInstSpec")
        .and_then(|s| a.cadena(s, "m_doorNumber"))
        .map(str::trim)
        .filter(|n| !n.is_empty())
        && !el.parametros.iter().any(|p| p.id == MARCA)
    {
        el.parametros.push(parametros::Parametro {
            id: MARCA,
            nombre: None,
            almacenamiento: parametros::Almacenamiento::Texto,
            valor: parametros::ValorParametro::Texto(n.to_string()),
            origen: parametros::Origen::Elemento,
        });
    }
    el
}
