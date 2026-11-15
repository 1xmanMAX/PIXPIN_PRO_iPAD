//! Las vistas, las hojas y sus ventanas (viewports).
//!
//! Medido (ver `docs/formato-rvt.md`, «Vistas y hojas»):
//!
//! - El recorte esta en el `Viewer` de la vista (`m_viewerId`): su
//!   `m_boundedSpace` (`BoundedSpace`) trae el origen, tres ejes, los
//!   desplazamientos de cada lado por eje (el par va alto, bajo) y si esta
//!   activo (`m_isOn`).
//! - Toda vista deriva de `DBView`: `m_viewName`, `m_scale` (una fraccion:
//!   0.01 es 1:100), `m_origin`, `m_viewDir`, `m_horzDir`,
//!   `m_vertDir`, `m_isTemplate`, `m_viewTemplateId`, `m_dbViewTypeId` (el
//!   tipo de vista), `m_viewerId` (el `Viewer`: la camara y el recorte),
//!   `m_extentElemId` y `m_dbDrawingId` (su dibujo).
//! - La clase dice que es: `DBViewPlan` (planta, de techo, de area),
//!   `DBViewSection` (seccion y alzado), `DBView3d`, `DBViewSchedule`,
//!   `DBViewDrafting`, `DBViewLegend`, `DBViewRendering`…
//! - Una hoja es una `DBViewDrafting` de categoria `OST_Sheets` (-2003100)
//!   con su numero en `m_sheetNumber`. Un `Viewport` (`m_dbViewId`,
//!   `m_dbDrawingId`, `m_offset`) pone una vista en el `DBDrawing` de la
//!   hoja (`m_viewports`).

use crate::grafo::Acceso;

/// Que vista es.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub enum ClaseVista {
    Planta,
    Seccion,
    Vista3d,
    Tabla,
    Dibujo,
    Leyenda,
    Render,
    Hoja,
    Otra,
}

impl ClaseVista {
    pub fn de_clase(c: &str) -> Self {
        match c {
            "DBViewPlan" => ClaseVista::Planta,
            "DBViewSection" => ClaseVista::Seccion,
            "DBView3d" => ClaseVista::Vista3d,
            "DBViewSchedule" | "DBViewGraphSchedColumn" => ClaseVista::Tabla,
            "DBViewDrafting" | "DBViewAnonDrafting" => ClaseVista::Dibujo,
            "DBViewLegend" => ClaseVista::Leyenda,
            "DBViewRendering" => ClaseVista::Render,
            _ => ClaseVista::Otra,
        }
    }
}

/// Una vista.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Vista {
    pub id: u32,
    pub nombre: String,
    pub clase: ClaseVista,
    /// El nombre de la clase del esquema (`DBViewPlan`…).
    pub clase_revit: String,
    pub es_plantilla: bool,
    /// La escala como fraccion (`m_scale`: 0.01 es 1:100).
    pub escala: Option<f64>,
    pub origen: Option<[f64; 3]>,
    pub direccion: Option<[f64; 3]>,
    pub derecha: Option<[f64; 3]>,
    pub arriba: Option<[f64; 3]>,
    pub tipo: Option<u32>,
    pub plantilla: Option<u32>,
    pub nivel: Option<u32>,
    /// El `Viewer` (camara y recorte).
    pub visor: Option<u32>,
    pub dibujo: Option<u32>,
    /// La caja de recorte (pies) del `Viewer` de la vista.
    pub recorte: Option<Recorte>,
    /// Plantas: la cota del plano de corte (pies, absoluta: la de su nivel
    /// mas la altura de corte; las de techo y las que no cortan traen un
    /// centinela de ±1e9).
    pub cota_corte: Option<f64>,
    /// Los elementos escondidos a mano en esta vista
    /// (`m_oHiddenElementsViewSettings.m_hiddenElements`).
    pub ocultos: Vec<u32>,
    /// Plantas: `m_planViewType` (1 de suelo, 2 de techo, 3 de area…).
    pub clase_de_planta: Option<i64>,
    /// Plantas: hasta donde se ve hacia abajo y hacia arriba (pies,
    /// absolutas; centinelas de ±1e9 si no hay tope).
    pub cota_fondo: Option<f64>,
    pub cota_techo: Option<f64>,
    /// Hojas: su numero (`m_sheetNumber`).
    pub numero_hoja: Option<String>,
    /// Hojas: lo de su cajetin (quien la dibujo, sus fechas, sus revisiones).
    pub cajetin: Option<Cajetin>,
}

/// **Lo que dice el cajetin de una hoja** (los campos de la `DBViewDrafting`
/// que es la hoja; medido en las muestras de Autodesk de 2024): quien la
/// dibujo, la comprobo, la diseno y la aprobo, sus fechas tal como estan
/// escritas (texto libre: «08/28/22», «6/1/2023») y las revisiones que
/// lleva. Lo vacio queda en `None`.
#[derive(Debug, Clone, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Cajetin {
    /// `m_drawnBy`.
    pub dibujado_por: Option<String>,
    /// `m_checkedBy`.
    pub comprobado_por: Option<String>,
    /// `m_designedBy`.
    pub disenado_por: Option<String>,
    /// `m_approvedBy`.
    pub aprobado_por: Option<String>,
    /// `m_issueDate`: la fecha de emision de la hoja.
    pub fecha_emision: Option<String>,
    /// `m_date`: la fecha de la hoja.
    pub fecha: Option<String>,
    /// `m_explicitlyPresentRevisionIds`: las revisiones (`ProjectRevision`)
    /// puestas a mano en la hoja.
    pub revisiones: Vec<u32>,
}

/// El cajetin de un cuerpo de hoja (una vista con `m_sheetNumber`).
fn cajetin(a: &Acceso<'_>) -> Cajetin {
    let texto = |campo: &str| {
        a.cadena(0, campo)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
    };
    Cajetin {
        dibujado_por: texto("m_drawnBy"),
        comprobado_por: texto("m_checkedBy"),
        disenado_por: texto("m_designedBy"),
        aprobado_por: texto("m_approvedBy"),
        fecha_emision: texto("m_issueDate"),
        fecha: texto("m_date"),
        revisiones: a
            .lista(0, "m_explicitlyPresentRevisionIds")
            .iter()
            .filter_map(|v| id_pos(v.como_id()))
            .collect(),
    }
}

/// La caja de recorte de una vista: el `BoundedSpace` de su `Viewer`.
/// Un punto de la caja es `origen + Σ ejes[i] · t_i` con `t_i` entre
/// `min[i]` y `max[i]`.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Recorte {
    pub origen: [f64; 3],
    pub ejes: [[f64; 3]; 3],
    pub min: [f64; 3],
    pub max: [f64; 3],
    /// Si el recorte esta activo (`m_isOn`).
    pub activo: bool,
    /// Por eje, si corta por cada lado (`m_boundActive`, en el orden
    /// guardado: alto, bajo). En una seccion, el tercer eje es el fondo.
    pub activos: [[bool; 2]; 3],
}

/// El recorte de un cuerpo `Viewer` (o derivado).
pub fn recorte(a: &Acceso<'_>) -> Option<Recorte> {
    use crate::grafo::objeto::Valor;
    let b = a.sub(0, "m_boundedSpace")?;
    let origen = tres(a.reales(b, "m_orig"))?;
    let filas = a.lista(b, "m_basis");
    let off = a.lista(b, "m_boundOffset");
    if filas.len() != 3 || off.len() != 3 {
        return None;
    }
    let mut ejes = [[0.0; 3]; 3];
    let (mut min, mut max) = ([0.0; 3], [0.0; 3]);
    for i in 0..3 {
        let f: Vec<f64> = filas[i]
            .como_lista()
            .iter()
            .filter_map(Valor::como_real)
            .collect();
        ejes[i] = tres(f)?;
        let o: Vec<f64> = off[i]
            .como_lista()
            .iter()
            .filter_map(Valor::como_real)
            .collect();
        if o.len() != 2 {
            return None;
        }
        // Medido: el par va (alto, bajo).
        min[i] = o[0].min(o[1]);
        max[i] = o[0].max(o[1]);
    }
    let mut activos = [[true; 2]; 3];
    for (i, par) in a.lista(b, "m_boundActive").iter().enumerate().take(3) {
        for (j, v) in par.como_lista().iter().enumerate().take(2) {
            activos[i][j] = v.como_entero().unwrap_or(1) != 0;
        }
    }
    Some(Recorte {
        origen,
        ejes,
        min,
        max,
        activos,
        activo: a.entero(b, "m_isOn").unwrap_or(0) != 0,
    })
}

/// Una ventana: una vista puesta en una hoja.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Ventana {
    pub id: u32,
    pub vista: Option<u32>,
    pub dibujo: Option<u32>,
    pub tipo: Option<u32>,
    pub desplazamiento: Option<[f64; 3]>,
    pub numero_detalle: Option<String>,
    /// `m_scale`: la escala con que pone la vista (0.01 es 1:100).
    pub escala: Option<f64>,
    /// Donde va el rotulo de la vista en la hoja (`m_labelOrigin`) y cuanto
    /// mide su linea (`m_labelLength`), en pies de papel.
    pub rotulo: Option<[f64; 3]>,
    pub largo_del_rotulo: Option<f64>,
    /// `m_viewportOrientation`: 0 sin girar, 1 y 2 girada 90°.
    pub giro: i64,
}

/// Una hoja con sus ventanas.
#[derive(Debug, Clone, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Hoja {
    /// La vista que es la hoja.
    pub id: u32,
    pub nombre: String,
    pub numero: Option<String>,
    pub ventanas: Vec<Ventana>,
    /// Lo de su cajetin.
    pub cajetin: Cajetin,
}

pub(crate) fn tres(v: Vec<f64>) -> Option<[f64; 3]> {
    (v.len() == 3).then(|| [v[0], v[1], v[2]])
}

fn id_pos(v: Option<i64>) -> Option<u32> {
    v.filter(|x| *x > 0).and_then(|x| u32::try_from(x).ok())
}

/// La vista de un cuerpo que deriva de `DBView`.
pub fn de_elemento(a: &Acceso<'_>, id: u32, clase: &str) -> Option<Vista> {
    let nombre = a.cadena(0, "m_viewName")?.to_string();
    Some(Vista {
        id,
        nombre,
        clase: ClaseVista::de_clase(clase),
        clase_revit: clase.to_string(),
        es_plantilla: a.entero(0, "m_isTemplate").unwrap_or(0) != 0,
        escala: a.real(0, "m_scale").filter(|x| *x > 0.0),
        origen: tres(a.reales(0, "m_origin")),
        direccion: tres(a.reales(0, "m_viewDir")),
        derecha: tres(a.reales(0, "m_horzDir")),
        arriba: tres(a.reales(0, "m_vertDir")),
        tipo: id_pos(a.id(0, "m_dbViewTypeId")),
        plantilla: id_pos(a.id(0, "m_viewTemplateId")),
        // Una planta guarda su nivel en `m_genElemId` (el elemento que la
        // genera); `m_assocLevelId` va vacio en ellas.
        nivel: id_pos(a.id(0, "m_assocLevelId")).or_else(|| {
            (clase == "DBViewPlan")
                .then(|| id_pos(a.id(0, "m_genElemId")))
                .flatten()
        }),
        visor: id_pos(a.id(0, "m_viewerId")),
        dibujo: id_pos(a.id(0, "m_dbDrawingId")),
        recorte: None,
        cota_corte: a.real(0, "m_cutPlaneElev"),
        ocultos: a
            .sub(0, "m_oHiddenElementsViewSettings")
            .map(|h| {
                a.lista(h, "m_hiddenElements")
                    .iter()
                    .filter_map(|v| id_pos(v.como_id()))
                    .collect()
            })
            .unwrap_or_default(),
        clase_de_planta: a.entero(0, "m_planViewType"),
        cota_fondo: a.real(0, "m_bottomClipElev"),
        cota_techo: a.real(0, "m_topClipElev"),
        numero_hoja: a
            .cadena(0, "m_sheetNumber")
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        cajetin: a.campo(0, "m_sheetNumber").map(|_| cajetin(a)),
    })
}

/// La ventana de un `Viewport`.
pub fn ventana(a: &Acceso<'_>, id: u32) -> Ventana {
    Ventana {
        id,
        vista: id_pos(a.id(0, "m_dbViewId")),
        dibujo: id_pos(a.id(0, "m_dbDrawingId")),
        tipo: id_pos(a.id(0, "m_attrId")),
        desplazamiento: tres(a.reales(0, "m_offset")),
        numero_detalle: a
            .cadena(0, "m_detailNumber")
            .filter(|s| !s.is_empty())
            .map(str::to_string),
        escala: a.real(0, "m_scale").filter(|x| *x > 0.0),
        rotulo: tres(a.reales(0, "m_labelOrigin")),
        largo_del_rotulo: a.real(0, "m_labelLength"),
        giro: a.entero(0, "m_viewportOrientation").unwrap_or(0),
    }
}
