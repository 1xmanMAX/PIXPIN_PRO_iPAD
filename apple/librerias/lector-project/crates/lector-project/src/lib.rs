//! Lector de cronogramas: `.mpp`/`.mpt` de Microsoft Project (98 a 2024), MSPDI (XML), MPX y
//! Primavera XER, desde los bytes del archivo.
//!
//! Escrito desde cero a partir de la especificacion de `docs/formato-project` y de documentacion
//! publica; ver PROCEDENCIA.md. Sin `unsafe` y sin dependencias. Un archivo malo da un
//! [`ErrorLectura`], nunca un panico.
//!
//! ```no_run
//! let bytes = std::fs::read("obra.mpp").unwrap();
//! let proyecto = lector_project::leer(&bytes, Some("obra.mpp")).unwrap();
//! for t in proyecto.tareas.iter().filter(|t| !t.nula) {
//!     println!("{} {}", t.id, t.nombre);
//! }
//! ```
#![forbid(unsafe_code)]

mod bytes;
pub mod calculo;
pub mod calendario;
mod cfb;
pub mod cronograma;
pub mod error;
pub mod json;
pub mod modelo;
mod mpp;
mod mpx;
mod mpx_idiomas;
mod mspdi;
mod oleps;
mod paginas;
pub mod rtf;
pub mod texto;
pub mod tiempo;
mod xer;
mod xml;

pub use error::{ErrorLectura, Resultado};
pub use modelo::*;
pub use tiempo::{Fecha, FechaHora};

/// Los formatos que se reconocen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    /// Archivo compuesto: `.mpp` / `.mpt`.
    Mpp,
    Mspdi,
    Mpx,
    Xer,
}

/// Reconoce el formato por los primeros bytes y, si no bastan, por la extension del nombre.
pub fn detectar(datos: &[u8], nombre: Option<&str>) -> Option<Formato> {
    if datos.starts_with(&cfb::FIRMA) {
        return Some(Formato::Mpp);
    }
    // Tras una posible marca BOM y espacios.
    let sin_bom = datos.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(datos);
    let ini = sin_bom
        .iter()
        .position(|b| !b.is_ascii_whitespace())
        .unwrap_or(sin_bom.len());
    let cuerpo = &sin_bom[ini..];
    if cuerpo.starts_with(b"MPX") {
        return Some(Formato::Mpx);
    }
    if cuerpo.starts_with(b"ERMHDR") {
        return Some(Formato::Xer);
    }
    let utf16 = datos.starts_with(&[0xFF, 0xFE]) || datos.starts_with(&[0xFE, 0xFF]);
    if cuerpo.first() == Some(&b'<') || utf16 {
        let cabeza: Vec<u8> = datos
            .iter()
            .take(8192)
            .copied()
            .filter(|&b| b != 0)
            .collect();
        let hay = |aguja: &[u8]| cabeza.windows(aguja.len()).any(|v| v == aguja);
        if hay(b"schemas.microsoft.com/project") || hay(b"<Project") {
            return Some(Formato::Mspdi);
        }
    }
    let ext = nombre
        .and_then(|n| n.rsplit_once('.'))
        .map(|(_, e)| e.to_ascii_lowercase());
    match ext.as_deref() {
        Some("mpp") | Some("mpt") => Some(Formato::Mpp),
        Some("mpx") => Some(Formato::Mpx),
        Some("xml") => Some(Formato::Mspdi),
        Some("xer") => Some(Formato::Xer),
        _ => None,
    }
}

/// Lee un proyecto. `nombre` (el del archivo) solo se usa para reconocer el formato si los bytes
/// no bastan.
pub fn leer(datos: &[u8], nombre: Option<&str>) -> Resultado<Proyecto> {
    match detectar(datos, nombre) {
        Some(Formato::Mpp) => mpp::leer(datos),
        Some(Formato::Mspdi) => mspdi::leer(datos),
        Some(Formato::Mpx) => mpx::leer(datos),
        Some(Formato::Xer) => xer::leer(datos),
        None => Err(ErrorLectura::FormatoDesconocido),
    }
}
