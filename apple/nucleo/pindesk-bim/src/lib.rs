//! pindesk-bim — leer modelos BIM para verlos en PinDesk como un pin.
//!
//! - IFC ([`ifc`]) con `lector-ifc`, el lector propio (`librerias/lector-ifc`):
//!   de cada elemento, sus mallas con su color, su `GlobalId` y su planta.
//! - Revit, `.rvt` y familias `.rfa` ([`revit`]), con `lector-rvt`, el lector
//!   propio (`librerias/lector-rvt`): el modelo y su geometria van directos
//!   al [`Modelo3d`] (sin pasar por un IFC), y la ficha de un archivo
//!   (version, categoria, proyecto) se lee en milisegundos.
//! - Civil 3D ([`civil`]): LandXML y ficheros de puntos.
//!
//! El resultado es un [`pindesk_cad::modelo3d::Modelo3d`].

// `!(x > 0.0)` y parecidos son a proposito: un NaN no cumple la
// comparacion y se rechaza con ella (`partial_cmp` lo esconderia).
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod al_lado;
pub mod civil;
pub mod datos;
pub mod dibujo_vista;
pub mod estructural;
pub mod ifc;
pub mod niveles;
pub mod revit;
pub mod suplentes;
pub mod tablas;
pub mod vistas;

use std::path::Path;

pub use ifc::de_ifc;
use pindesk_cad::modelo3d::Modelo3d;

/// Las extensiones que se abren aqui siempre (BIM): IFC y Revit (proyectos y
/// familias) y, desde Android 0.240, los modelos de calculo de estructuras
/// por su nombre ([`estructural::por_su_nombre`]: SAP2000, ETABS, SAFE,
/// CSiBridge, STAAD.Pro y los binarios de CSI, Robot, CYPECAD y Tekla).
pub fn se_abre(extension: &str) -> bool {
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "ifc" | "rvt" | "rfa"
    ) || estructural::por_su_nombre(&format!("x.{extension}"))
}

/// Como [`se_abre`], mirando tambien dentro: un `.tcl` de OpenSees o un
/// `.str` de Robot (otros programas usan las mismas extensiones).
pub fn se_abre_fichero(ruta: &Path) -> bool {
    se_abre(&extension(ruta)) || estructural::es_estructural(ruta)
}

/// Lo que se abre aqui mirando el contenido: un LandXML o un fichero de
/// puntos (un .xml, .csv o .txt cualquiera no).
pub fn es_de_civil(ruta: &Path) -> bool {
    let ext = extension(ruta);
    (ext == "xml" && civil::es_landxml(ruta)) || civil::es_fichero_de_puntos(ruta)
}

fn extension(ruta: &Path) -> String {
    ruta.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

/// La pila del hilo de leer. lector-ifc y lector-rvt no recurren sin tope;
/// el plano DWG visto en 3D (`pindesk_cad::convertir3d`, bloques dentro de
/// bloques) si puede, y es reservar memoria virtual, no gastarla.
const PILA: usize = 256 * 1024 * 1024;

/// Lee un IFC, un Revit, un plano en 3D o unos puntos de Civil 3D. En otro
/// hilo (con pila grande, por los planos).
pub fn convertir_fichero(ruta: &Path) -> Result<Modelo3d, String> {
    convertir_fichero_con_datos(ruta).map(|(m, _)| m)
}

/// **Lo que va al lado de un modelo leido** (un Revit lo trae, como en
/// Android 0.209-0.216, y un modelo de calculo, Android 0.240): los datos del proyecto y de cada elemento
/// ([`datos`]), lo que cada vista y cada lamina dibuja ([`vistas`]) y las
/// tablas de planificacion ([`tablas`]). Es JSON, el mismo que escribe
/// Android.
#[derive(Debug, Clone, Default)]
pub struct AlLado {
    /// `<modelo>.px3d.datos.json`.
    pub datos: String,
    /// `<modelo>.px3d.vistas.jsonl`.
    pub vistas: String,
    /// `<modelo>.px3d.tablas.json`.
    pub tablas: String,
}

/// Como [`convertir_fichero`], y con lo que el archivo dice ademas de sus
/// formas ([`AlLado`]; un Revit o un modelo de calculo lo traen).
pub fn convertir_fichero_con_datos(ruta: &Path) -> Result<(Modelo3d, Option<AlLado>), String> {
    let ruta = ruta.to_path_buf();
    std::thread::Builder::new()
        .stack_size(PILA)
        .name("bim-leer".into())
        .spawn(move || {
            let ext = extension(&ruta);
            // Un plano DWG o DXF visto en 3D (el boton «3D» del visor de planos).
            if matches!(ext.as_str(), "dwg" | "dxf") {
                return pindesk_cad::convertir3d::convertir3d_fichero(&ruta).map(|m| (m, None));
            }
            if ext == "xml" {
                let t = std::fs::read(&ruta).map_err(|e| e.to_string())?;
                return civil::de_landxml(&String::from_utf8_lossy(&t)).map(|m| (m, None));
            }
            if revit::es_revit(&ruta) {
                return revit::de_revit_con_datos(&ruta).map(|(m, d)| (m, Some(d)));
            }
            // Un modelo de calculo (SAP2000, ETABS…): con su lector, y sus
            // datos y tablas al lado como los de un Revit.
            if estructural::es_estructural(&ruta) {
                return estructural::convertir(&ruta).map(|(m, d)| (m, Some(d)));
            }
            if ext != "ifc" {
                let t = std::fs::read(&ruta).map_err(|e| e.to_string())?;
                let nombre = ruta
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                return civil::de_puntos(&String::from_utf8_lossy(&t), &nombre).map(|m| (m, None));
            }
            let ifc = std::fs::read(&ruta).map_err(|e| e.to_string())?;
            de_ifc(&ifc).map(|m| (m, None))
        })
        .map_err(|e| e.to_string())?
        .join()
        .map_err(|_| "el modelo no se pudo leer".to_string())?
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_abren_los_ifc_los_proyectos_y_las_familias_de_revit() {
        for e in ["ifc", "IFC", "rvt", "RVT", "rfa", "Rfa"] {
            assert!(se_abre(e), "{e}");
        }
        // Y los modelos de calculo por su nombre (Android 0.240).
        for e in [
            "e2k", "S2K", "$2k", "$et", "f2k", "b2k", "$br", "std", "sdb", "edb",
            // Y desde el 29-nov-2026: la copia de SAFE, las copias de los
            // binarios de CSI, Robot, CYPECAD y Tekla.
            "$sf", "fdb", "bdb", "sbk", "ebk", "fbk", "bbk", "rtd", "c3e", "cyp", "db1",
        ] {
            assert!(se_abre(e), "{e}");
        }
        // Caso negativo: lo demas no (un DWG va al visor de planos; las
        // plantillas de Revit no se abren; un .tcl o un .str, solo mirando
        // dentro).
        for e in ["dwg", "dxf", "rte", "rft", "", "ifcx", "tcl", "str"] {
            assert!(!se_abre(e), "{e}");
        }
    }
}
