//! **Las figuras propias** («Mias» en el panel de las piezas, Android
//! 4 y 5-dic-2026): lo que no pinta ni decodifica, para probarlo sin
//! escritorio.
//!
//! - [`recortes`]: el taller sin aprendizaje automatico (recortar, quitar el
//!   fondo, solo las lineas, rodear y retocar).
//! - [`libreria`]: los PNG de la carpeta `figuras-propias`, sin duplicar.
//! - [`foto`]: una foto sobre la pagina, derecha segun su EXIF.
//! - [`emoji`]: el emoji, texto nitido en pantalla y grande en el PDF.

pub mod emoji;
pub mod foto;
pub mod libreria;
pub mod recortes;

#[cfg(test)]
mod pruebas;
