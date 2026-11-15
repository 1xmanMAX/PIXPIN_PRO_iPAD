//! Los errores de la lectura: todos con un mensaje en espanol para el usuario.
use std::fmt;

/// Por que no se pudo leer un plano.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// No es un DWG ni un DXF.
    FormatoDesconocido,
    /// Un DWG de una version que no se lee (anterior a R13, o futura).
    VersionNoSoportada(String),
    /// El fichero esta protegido con contrasena o cifrado.
    Cifrado,
    /// Se acaba antes de lo que dicen sus propias cuentas.
    Truncado(&'static str),
    /// Datos que no cuadran con el formato.
    Corrupto(String),
    /// Pasa de los limites de [`crate::Limites`] (tamano, objetos...).
    Limite(&'static str),
    /// No se pudo abrir o leer el fichero.
    Io(String),
}

impl Error {
    /// Codigo numerico estable para la API en C (`LC_ERR_*`).
    pub fn codigo(&self) -> i32 {
        match self {
            Error::FormatoDesconocido => 1,
            Error::Truncado(_) => 2,
            Error::Corrupto(_) => 3,
            Error::VersionNoSoportada(_) => 4,
            Error::Cifrado => 5,
            Error::Limite(_) => 6,
            Error::Io(_) => 7,
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::FormatoDesconocido => write!(f, "No es un plano DWG ni DXF"),
            Error::VersionNoSoportada(v) => write!(f, "Version de DWG no soportada: {v}"),
            Error::Cifrado => write!(
                f,
                "El plano esta protegido con contrasena; guardalo sin contrasena para abrirlo"
            ),
            Error::Truncado(donde) => write!(f, "El plano esta incompleto ({donde})"),
            Error::Corrupto(m) => write!(f, "El plano esta danado: {m}"),
            Error::Limite(que) => write!(f, "El plano pasa del limite permitido: {que}"),
            Error::Io(m) => write!(f, "No se puede leer el archivo: {m}"),
        }
    }
}

impl std::error::Error for Error {}

/// Resultado de la libreria.
pub type Resultado<T> = Result<T, Error>;
