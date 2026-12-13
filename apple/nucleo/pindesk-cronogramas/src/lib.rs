//! **Cronogramas y presupuestos de obra, leidos y pasados a pagina.**
//!
//! Puerto de Android v0.181.0 (d891e2ca: `motor/CronogramaDeObra.kt`,
//! `motor/Presupuesto.kt`, `motor/ObraAPagina.kt` y `ObraTest.kt`), con lo
//! de v0.183.0 (3a4d5fcf: la Gantt con una barra al final y el BC3 segun la
//! norma FIEBDC-3/2024, `Bc3NormaTest.kt`):
//!
//! - [`cronograma`]: Primavera P6 (`.xer`) y MS Project en XML (MSPDI), con
//!   su EDT, fechas, duraciones, avance, predecesoras, holgura, costo, hitos
//!   y ruta critica.
//! - [`presupuesto`]: FIEBDC-3 (`.bc3`) en 850, 437, ANSI o UTF-8, con su
//!   arbol de capitulos, partidas y recursos, metrados, mediciones, precios y
//!   textos; las certificaciones como valorizacion.
//! - [`pagina`]: la pagina HTML de cada uno (la Gantt con la EDT; el arbol
//!   de capitulos con sus totales), para el visor de paginas; el unico guion
//!   acerca el plan del cronograma y la pasa a anotada.
//! - [`vista`]: las cuentas de Ctrl+rueda y del pellizco del panel tactil
//!   con que se acerca el plan del cronograma dentro de su pagina.
//!
//! Crate puro: no sabe de Windows. La app lo abre en el visor de paginas
//! (`apps/pindesk/src/visor_obra.rs`).
//!
//! Los originales de MS Project (`.mpp`, `.mpt`, `.mpx`) los lee
//! [`lector_project`], con `lector-project`, la libreria propia (la misma de
//! Android, enlazada; `docs/lector-project.md`). [`leer`] los deja a ese
//! modulo ([`NoSeLee::Mpp`]).

pub mod cronograma;
pub mod fecha;
pub mod juego;
pub mod lector_project;
pub mod pagina;
pub mod presupuesto;
pub mod vista;

pub use cronograma::Proyecto;
pub use pagina::Textos;
pub use presupuesto::Presupuesto;

/// Por que no se pudo leer (cada uno con su texto en los catalogos).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoSeLee {
    /// Un `.xer` sin la tabla `TASK`.
    XerSinTareas,
    /// Un XML roto.
    XmlIlegible,
    /// Un XML de Project sin tareas.
    XmlSinTareas,
    /// Un original de MS Project (`.mpp`, `.mpt`, `.mpx`): no lo lee
    /// [`leer`] sino [`lector_project::leer`].
    Mpp,
    /// Un BC3 sin raiz (un codigo que acabe en `##`).
    Bc3SinRaiz,
    /// No es un cronograma ni un presupuesto.
    NoEsDeObra,
}

impl NoSeLee {
    /// La clave de su texto en los catalogos de idioma.
    pub fn clave(self) -> &'static str {
        match self {
            NoSeLee::XerSinTareas => "obra-error-xer-sin-tareas",
            NoSeLee::XmlIlegible => "obra-error-xml-ilegible",
            NoSeLee::XmlSinTareas => "obra-error-xml-sin-tareas",
            NoSeLee::Mpp => "obra-error-mpp",
            NoSeLee::Bc3SinRaiz => "obra-error-bc3-sin-raiz",
            NoSeLee::NoEsDeObra => "obra-error-leer",
        }
    }
}

/// Un cronograma o un presupuesto.
#[derive(Debug, Clone, PartialEq)]
pub enum Obra {
    Cronograma(Proyecto),
    /// En caja: con el numero de certificacion y el total del archivo es
    /// mucho mas grande que un cronograma.
    Presupuesto(Box<Presupuesto>),
}

/// La extension en minusculas, sin el punto (vacia si no hay).
pub fn extension(nombre: &str) -> String {
    let base = nombre.rsplit(['/', '\\']).next().unwrap_or(nombre);
    base.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Si es un cronograma por su extension (`esCronograma`: tambien los
/// originales de MS Project, `.mpp`, `.mpt` y `.mpx`, que lee
/// [`lector_project`]).
pub fn es_cronograma(nombre: &str) -> bool {
    matches!(extension(nombre).as_str(), "xer" | "mpp" | "mpt" | "mpx")
}

/// Si es un presupuesto BC3.
pub fn es_bc3(nombre: &str) -> bool {
    extension(nombre) == "bc3"
}

/// **Lo que se lee de verdad por su nombre**: el `.xer` y el `.bc3`. Un
/// `.xml` hay que mirarlo por dentro ([`es_xml_de_project`]).
pub fn se_lee(nombre: &str) -> bool {
    matches!(extension(nombre).as_str(), "xer" | "bc3")
}

/// Si el principio de un `.xml` es de MS Project.
pub fn es_xml_de_project(cabeza: &[u8]) -> bool {
    cronograma::es_xml_de_project(cabeza)
}

/// **Lee** un cronograma o un presupuesto por su nombre.
pub fn leer(bytes: &[u8], nombre: &str) -> Result<Obra, NoSeLee> {
    match extension(nombre).as_str() {
        "bc3" => presupuesto::leer(bytes).map(|p| Obra::Presupuesto(Box::new(p))),
        "xer" => cronograma::xer_de_bytes(bytes, nombre).map(Obra::Cronograma),
        "xml" => cronograma::mspdi(bytes, nombre).map(Obra::Cronograma),
        "mpp" | "mpt" | "mpx" => Err(NoSeLee::Mpp),
        _ => Err(NoSeLee::NoEsDeObra),
    }
}

/// **La pagina** de lo leido.
pub fn pagina(obra: &Obra, t: &dyn Textos) -> String {
    match obra {
        Obra::Cronograma(p) => pagina::cronograma(p, t),
        Obra::Presupuesto(p) => pagina::presupuesto(p, t),
    }
}

#[cfg(test)]
mod pruebas;
