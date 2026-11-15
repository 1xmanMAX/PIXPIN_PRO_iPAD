//! Los motivos por los que un archivo no se lee, con el mensaje que ve el usuario.

use std::fmt;

/// Por que no se pudo leer. El texto de `Display` va en espanol y se muestra tal cual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorLectura {
    /// No es ninguno de los formatos admitidos.
    FormatoDesconocido,
    /// Faltan datos imprescindibles (archivo truncado).
    Cortado(String),
    /// Una estructura no cuadra; se dice cual.
    Danado(String),
    /// Project 4.x/95 u otro formato de Project no previsto.
    VersionNoSoportada(String),
    /// El .mpp tiene contrasena de lectura.
    ConContrasena,
    /// XML mal formado, con DTD o con otra raiz.
    Xml(String),
    /// El archivo se entiende pero no hay nada que leer (XER sin proyecto).
    SinTareas,
}

impl fmt::Display for ErrorLectura {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::FormatoDesconocido => write!(
                f,
                "El archivo no es de Project ni de Primavera (formato desconocido)"
            ),
            Self::Cortado(q) => write!(f, "El archivo está cortado ({q})"),
            Self::Danado(q) => write!(f, "El archivo está dañado ({q})"),
            Self::VersionNoSoportada(q) => write!(f, "Versión de Project no soportada ({q})"),
            Self::ConContrasena => write!(f, "El archivo de Project tiene contraseña"),
            Self::Xml(q) => write!(f, "El XML no se puede leer ({q})"),
            Self::SinTareas => write!(f, "El archivo no trae tareas"),
        }
    }
}

impl std::error::Error for ErrorLectura {}

pub type Resultado<T> = Result<T, ErrorLectura>;
