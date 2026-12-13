//! **El armazon de interfaz de las colecciones** (PT5): lo que la pantalla
//! necesita y se puede probar sin pintar. El estado de una coleccion
//! ([`estado::EstadoDeBase`]), las ediciones del constructor de filtros
//! ([`arbol_de_filtro`]) y lo puro de la hoja «Ver» y del editor de
//! propiedad ([`vistas`]). El pintado vive en la aplicacion.

pub mod arbol_de_filtro;
pub mod estado;
pub mod vistas;

pub use estado::{Accion, EstadoDeBase, Hecho, RepoCompartido};
