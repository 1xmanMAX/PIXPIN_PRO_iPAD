//! Los errores del lector: nunca un pánico por un archivo raro, siempre uno de estos.

use std::fmt;

/// Lo que puede salir mal al abrir o decodificar un ECW.
#[derive(Debug)]
pub enum Error {
    /// El sistema de archivos (no se puede abrir, se cortó la lectura…).
    Io(std::io::Error),
    /// No empieza por la firma de un ECW.
    NoEsEcw,
    /// Es un ECW, pero de una versión que este lector no sabe leer (la 3, la del SDK 5 de 2012 en adelante).
    VersionNoSoportada(u8),
    /// Es un ECW con algo que este lector no sabe leer (otro formato de bloques, otro número de subbandas…).
    NoSoportado(String),
    /// El archivo está truncado o tiene datos incoherentes.
    Corrupto(String),
    /// Lo pedido (o lo que dice el archivo) pasa de los topes de memoria del lector.
    Limite(String),
    /// La petición no tiene sentido (resolución que no existe, ventana fuera de la imagen…).
    Peticion(String),
}

impl Error {
    /// Si es un archivo que no se puede leer por su versión o por lo que trae (no por estar roto).
    pub fn es_no_soportado(&self) -> bool {
        matches!(self, Error::VersionNoSoportada(_) | Error::NoSoportado(_))
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "no se pudo leer el archivo: {e}"),
            Error::NoEsEcw => write!(f, "no es un archivo ECW"),
            Error::VersionNoSoportada(v) => write!(
                f,
                "ECW versión {v}: no soportada (solo se leen las versiones 1 y 2)"
            ),
            Error::NoSoportado(m) => write!(f, "ECW no soportado: {m}"),
            Error::Corrupto(m) => write!(f, "ECW dañado: {m}"),
            Error::Limite(m) => write!(f, "ECW demasiado grande: {m}"),
            Error::Peticion(m) => write!(f, "petición no válida: {m}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            Error::Corrupto("el archivo se acaba antes de tiempo".into())
        } else {
            Error::Io(e)
        }
    }
}

pub type Resultado<T> = Result<T, Error>;

pub(crate) fn corrupto<T>(m: impl Into<String>) -> Resultado<T> {
    Err(Error::Corrupto(m.into()))
}
