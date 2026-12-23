//! **El armazon de interfaz de las colecciones** (PT5): lo que la pantalla
//! necesita y se puede probar sin pintar. El estado de una coleccion
//! ([`estado::EstadoDeBase`]), las ediciones del constructor de filtros
//! ([`arbol_de_filtro`]) y lo puro de la hoja «Ver» y del editor de
//! propiedad ([`vistas`]). El pintado vive en la aplicacion.

pub mod arbol_de_filtro;
pub mod calendario;
pub mod colocar;
pub mod copia;
pub mod cronograma;
pub mod cuerpo;
pub mod editor_de_boton;
pub mod editor_de_relaciones;
pub mod enlaces;
pub mod enlazada;
pub mod esquemas;
pub mod estado;
pub mod ficha;
pub mod galeria;
pub mod grafico;
pub mod grupos;
pub mod inbox;
pub mod nucleo;
pub mod relacionadas;
pub mod selector_de_tipo;
pub mod tabla;
pub mod valores;
pub mod vistas;

pub use estado::{Accion, EstadoDeBase, Hecho, Pulsado, RepoCompartido};
