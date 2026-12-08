//! # lector-pdf
//!
//! **El lector de PDF propio de PinDesk** (nov-2026), escrito desde cero a partir de ISO 32000 (ver PROCEDENCIA.md):
//!
//! - **Apertura perezosa** con el archivo mapeado en memoria: se lee el final, el índice (`xref` clásica, flujos de
//!   referencias, híbridos, `/Prev`) y nada más. Si el índice no vale, se reconstruye recorriendo el archivo.
//! - Objetos sueltos y en paquetes (`/ObjStm`), con una **caché LRU con tope de memoria**.
//! - Filtros Flate, LZW, ASCIIHex, ASCII85 y RunLength con predictores PNG/TIFF; los de imagen, en crudo.
//! - **Cifrado** del gestor estándar: RC4 de 40 a 128 bits y AES de 128 y 256 (revisiones 2 a 6).
//! - **Páginas** con su herencia, tamaños y giro, sin leer contenidos; etiquetas de página.
//! - **Índice** (marcadores), destinos con nombre, enlaces, anotaciones y metadatos.
//! - **Texto con posiciones**: glifos, palabras y renglones con su caja, en orden de lectura (columnas), con los
//!   guiones de partición unidos y los espacios que no están deducidos de los huecos.
//! - **Búsqueda** sin mayúsculas ni tildes con un **índice en disco** por documento (la segunda vez es inmediata).
//!
//! Contra archivos malos: profundidad acotada, tope de bytes descomprimidos, bucles de `/Prev`, del árbol de páginas,
//! de formularios y del índice cortados, y **ningún pánico llega a la JVM** (ver `jni`).

pub mod banco;
pub mod buscar;
pub mod cache;
pub mod cifrado;
pub mod codecs;
pub mod dibujo;
pub mod documento;
pub mod error;
pub mod filtros;
pub mod json;
pub mod lexico;
pub mod navegacion;
pub mod objeto;
pub mod ocr;
pub mod paginas;
pub mod procesador;
pub mod texto;
pub mod xref;

#[cfg(feature = "c")]
pub mod capi;
#[cfg(any(feature = "gpu", feature = "vello-cpu"))]
pub mod gpu;
#[cfg(feature = "jni")]
pub mod jni;
#[cfg(feature = "jni")]
pub mod jni_dibujo;
#[cfg(feature = "jni")]
pub mod jni_procesador;
#[cfg(feature = "jni")]
pub mod jni_tomar;

pub use buscar::{Acierto, Indice};
pub use documento::{Documento, Fuente, Opciones};
pub use error::{Error, Resultado};
pub use navegacion::{Anotacion, Elemento, Enlace};
pub use objeto::{Dicc, Obj, Ref};
pub use paginas::Pagina;
pub use texto::{Linea, Palabra, TextoDePagina};
