//! **Decodificadores de imagen propios** (fase 2, dic-2026), en sala limpia desde las recomendaciones:
//!
//! - [ccitt]: G3 y G4 (ITU-T T.4 y T.6).
//! - [mq]: el decodificador aritmético MQ (T.88 anexo E, el mismo de JPEG 2000).
//! - [jpx]: JPEG 2000 parte 1, JP2 y J2K (ITU-T T.800), también a resolución reducida.
//! - [jbig2]: JBIG2 genérico, refinamiento, símbolos, texto, patrones y medios tonos (ITU-T T.88).
//!
//! No dependen de nada de Android ni del resto del lector: sirven igual en el PC.

pub mod ccitt;
pub mod jbig2;
pub mod jpx;
pub mod mq;
