//! **La bandeja temporal de PinDesk** (12-dic-2026), lo puro.
//!
//! El dueno: «una barra temporal donde pueda guardar archivos o
//! mantenerlos ahi (capturas de planos, textos...), con todo el historial;
//! llego a un lugar, jalo, arrastro, suelto y se guarda automaticamente».
//! Es la «bandeja» del movil (la del PDF y la del lienzo) hecha estante de
//! todo PinDesk en Windows, sin los paneles de IAs al lado (el dueno los
//! quito del PC): lo que se guarda aqui se lleva al chat de PinDesk, al
//! asistente o a cualquier aplicacion.
//!
//! - [`modelo`]: cada [`Elemento`] (de donde vino, cuando, cuanto pesa, si
//!   esta fijado), el [`Historial`] y el orden en que se ve.
//! - [`limites`]: lo mas que se guarda (cuantos, cuanto pesan, cuantos
//!   dias) y que se va al limpiar; lo fijado no se va nunca.
//! - [`almacen`]: la carpeta en disco (`bandeja.json` y una carpeta por
//!   elemento, para que al sacarlo conserve su nombre) con solo `std`.
//! - [`miniatura`]: reducir una imagen para su miniatura.
//! - [`marcos`]: los marcos de los visores en la bandeja (que documentos los
//!   tienen y la cache de sus recortes), sin guardarlos otra vez.
//!
//! Nada de ventanas ni de reloj: la hora la da quien llama, en milisegundos
//! desde 1970.

pub mod almacen;
pub mod limites;
pub mod marcos;
pub mod miniatura;
pub mod modelo;

pub use almacen::{Almacen, Preparado};
pub use limites::Limites;
pub use modelo::{Cuando, Elemento, Historial, Origen, Tipo};
