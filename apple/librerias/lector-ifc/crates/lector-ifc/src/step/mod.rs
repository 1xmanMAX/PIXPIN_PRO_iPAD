//! STEP, el formato de archivo de IFC (ISO 10303-21): la cabecera, el indice
//! de entidades y la lectura perezosa de sus atributos.

pub mod indice;
pub mod texto;
pub mod valor;

pub use indice::{Cabecera, Indice, Limites, Registro};
pub use valor::{ErrorValor, Valor};
