//! Los errores al abrir un archivo. Lo que falla dentro de un elemento (una
//! geometria rara, una referencia rota) no es un error: se anota en el
//! resumen y se sigue con el resto.

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No empieza por `ISO-10303-21;` (ni es un zip con un IFC dentro).
    FormatoDesconocido,
    /// Le falta la seccion `DATA;` o se corta antes de empezar.
    Truncado(String),
    /// La sintaxis STEP no se entiende (con la posicion en bytes).
    Sintaxis { posicion: usize, mensaje: String },
    /// Supera un limite (tamano, numero de entidades, profundidad...).
    Limite(String),
    /// El `.ifczip` esta roto o usa algo que no se lee.
    Zip(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::FormatoDesconocido => write!(f, "No es un archivo IFC (STEP ISO 10303-21)"),
            Error::Truncado(m) => write!(f, "El archivo esta incompleto: {m}"),
            Error::Sintaxis { posicion, mensaje } => {
                write!(f, "Error de sintaxis STEP en el byte {posicion}: {mensaje}")
            }
            Error::Limite(m) => write!(f, "Supera un limite del lector: {m}"),
            Error::Zip(m) => write!(f, "El .ifczip no se puede abrir: {m}"),
        }
    }
}

impl std::error::Error for Error {}
