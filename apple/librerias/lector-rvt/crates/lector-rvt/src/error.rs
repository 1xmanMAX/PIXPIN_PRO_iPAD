//! Los errores del lector. Mensajes en espanol, sin rutas ni datos del archivo.

use std::fmt;

/// Lo que puede salir mal al leer un Revit.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// No empieza con la firma de un archivo compuesto (OLE2 / CFB).
    NoEsCfb,
    /// El contenedor CFB esta roto (cabecera, FAT, directorio o cadenas).
    CfbRoto(&'static str),
    /// Es un CFB pero no tiene los flujos de un Revit (`BasicFileInfo`).
    NoEsRevit,
    /// Falta un flujo pedido.
    SinFlujo(String),
    /// Un flujo comprimido no se pudo descomprimir.
    Descompresion(&'static str),
    /// Se paso un limite de tamano (bomba de descompresion, archivo enorme).
    Limite(&'static str),
    /// Un formato interno (XML, ZIP, tabla) no se entiende.
    Formato(&'static str),
    /// Error de lectura del disco.
    Io(String),
    /// El archivo es de un Revit cuyo modelo no se sabe leer (anterior a
    /// 2016: sus registros se guardan de otra forma). Lo de nivel 1 (la
    /// version, el proyecto, la familia y la miniatura) si se lee.
    VersionNoSoportada(u32),
}

impl Error {
    /// Codigo estable para la API en C (`LRVT_ERR_*`).
    pub fn codigo(&self) -> i32 {
        match self {
            Error::NoEsCfb => 1,
            Error::CfbRoto(_) => 2,
            Error::NoEsRevit => 3,
            Error::SinFlujo(_) => 4,
            Error::Descompresion(_) => 5,
            Error::Limite(_) => 6,
            Error::Formato(_) => 7,
            Error::Io(_) => 8,
            Error::VersionNoSoportada(_) => 11,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::NoEsCfb => write!(f, "no es un archivo de Revit (falta la firma OLE2/CFB)"),
            Error::CfbRoto(q) => write!(f, "el contenedor del archivo esta roto: {q}"),
            Error::NoEsRevit => write!(f, "es un archivo compuesto pero no de Revit"),
            Error::SinFlujo(n) => write!(f, "el archivo no tiene el flujo «{n}»"),
            Error::Descompresion(q) => write!(f, "no se pudo descomprimir: {q}"),
            Error::Limite(q) => write!(f, "se paso un limite de tamano: {q}"),
            Error::Formato(q) => write!(f, "formato no reconocido: {q}"),
            Error::Io(e) => write!(f, "error de lectura: {e}"),
            Error::VersionNoSoportada(v) => write!(
                f,
                "es de Revit {v}: el modelo de las versiones anteriores a {} no se lee (la version, \
                 los datos del proyecto y la miniatura, si)",
                crate::VERSIONES_SOPORTADAS.start()
            ),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::Io(e.kind().to_string())
    }
}

pub type Resultado<T> = Result<T, Error>;
