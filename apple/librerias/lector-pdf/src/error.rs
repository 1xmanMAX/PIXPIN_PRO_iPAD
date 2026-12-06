//! Los fallos del lector, en español (llegan así a la app).

use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// No se pudo leer el archivo del disco.
    Io(String),
    /// El archivo no es un PDF o está roto de una forma que no se puede arreglar.
    Formato(String),
    /// Está cifrado y la contraseña (o la vacía) no vale.
    Clave,
    /// Cifrado con un gestor que no es el estándar, o con un algoritmo desconocido.
    CifradoNoSoportado(String),
    /// Se pasó un límite contra archivos maliciosos (tamaño descomprimido, profundidad, bucles).
    Limite(&'static str),
    /// Quien llamó pidió parar.
    Cancelado,
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => write!(f, "no se pudo leer el archivo: {e}"),
            Error::Formato(e) => write!(f, "el PDF no se entiende: {e}"),
            Error::Clave => write!(f, "el PDF tiene contraseña"),
            Error::CifradoNoSoportado(e) => write!(f, "cifrado no soportado: {e}"),
            Error::Limite(e) => write!(f, "el PDF pasa un límite de seguridad: {e}"),
            Error::Cancelado => write!(f, "cancelado"),
        }
    }
}

impl std::error::Error for Error {}

pub type Resultado<T> = Result<T, Error>;

pub(crate) fn formato<T>(e: impl Into<String>) -> Resultado<T> {
    Err(Error::Formato(e.into()))
}
