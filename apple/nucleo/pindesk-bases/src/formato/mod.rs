//! **El formato en disco** (§4.3): JSON por registros, una linea cada uno,
//! byte a byte como Android (`bases/formato`).

pub mod codecs;
pub mod codificacion;
pub mod documento;

pub use codecs::{Lectura, MotivoDeLectura, basedatos, fila, pagina, valores_en_disco};
pub use codificacion::Ilegible;
pub use documento::DocumentoDeRegistros;
