//! **lector-ifc** — lector de IFC (BIM) propio de PinDesk.
//!
//! Lee IFC2x3, IFC4 e IFC4.3 en STEP (ISO 10303-21, `.ifc`) y `.ifczip`, sin
//! dependencias ni `unsafe`, en Windows, Android, macOS, iOS y Wasm.
//!
//! ```no_run
//! let bytes = std::fs::read("obra.ifc").unwrap();
//! let m = lector_ifc::Modelo::abrir_archivo(&bytes).unwrap();
//! // La estructura espacial y las plantas.
//! let est = m.estructura();
//! for p in &est.plantas {
//!     println!("{} a {:.2} m", p.nombre, p.cota);
//! }
//! // Las propiedades de un elemento.
//! for c in m.propiedades(1234) {
//!     println!("{}: {} valores", c.nombre, c.propiedades.len());
//! }
//! // Las mallas, elemento a elemento, planta por planta.
//! let resumen = m.geometria(&lector_ifc::Opciones::default(), |g| {
//!     println!("{} {}: {} triangulos", g.tipo, g.nombre, g.triangulos);
//! });
//! println!("sin soporte: {:?}", resumen.sin_soporte);
//! ```
//!
//! Como esta hecho:
//! - [`step`]: un indice de 12 bytes por entidad (id, tipo, posicion) en una
//!   pasada (en varios hilos si el archivo es grande); los atributos se leen
//!   solo al pedirlos, apuntando al texto original.
//! - [`Modelo::estructura`]: proyecto → sitio → edificio → plantas →
//!   espacios, y la planta de cada elemento.
//! - [`Modelo::propiedades`], [`Modelo::material`]: psets, cantidades,
//!   tipos, materiales y colores.
//! - [`Modelo::geometria`]: extrusiones con todos los perfiles comunes,
//!   revoluciones, b-reps, caras teseladas, formas mapeadas como instancias,
//!   booleanas y recortes por semiespacios, tubos y primitivas CSG.
//!
//! Un archivo es un dato no confiable: nada entra en panico, la recursion
//! esta acotada y hay topes de tamano (ver [`Limites`], [`Opciones`]).

#![forbid(unsafe_code)]
// `!(x > 0.0)` es a proposito: un NaN no cumple la comparacion y se rechaza
// con ella. Y en la geometria los bucles por indice son mas claros.
#![allow(clippy::neg_cmp_op_on_partial_ord, clippy::needless_range_loop)]

mod error;
mod espacial;
pub mod esquema;
mod geom;
mod materiales;
mod modelo;
mod propiedades;
mod relaciones;
pub mod step;
mod unidades;
#[cfg(feature = "ifczip")]
mod zip;

pub use error::Error;
pub use espacial::{Estructura, NodoEspacial, Planta};
pub use esquema::Esquema;
pub use geom::{
    GeometriaElemento, Instancia, Malla, MallaMundo, Opciones, Resumen, Trabajo, color_por_tipo,
};
pub use materiales::{Material, ParteMaterial};
pub use modelo::{Entidad, Modelo, Unidades};
pub use propiedades::{ClaseConjunto, Conjunto, Propiedad, ValorPropiedad};
pub use step::{Cabecera, Limites, Valor};

/// La version de la libreria.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
