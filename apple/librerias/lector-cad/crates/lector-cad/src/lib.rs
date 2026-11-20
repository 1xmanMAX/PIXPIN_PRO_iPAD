//! **lector-cad**: planos DWG (R13/R14, 2000, 2004, 2007, 2010, 2013 y
//! 2018+) y DXF (ASCII y binario, R12 a 2018+) leidos sin dependencias y
//! sin `unsafe`.
//!
//! ```no_run
//! let datos = std::fs::read("plano.dwg").unwrap();
//! let dibujo = lector_cad::leer(&datos, &lector_cad::Opciones::default()).unwrap();
//! for e in dibujo.modelo() {
//!     println!("{} en la capa {}", e.tipo(), dibujo.capa_de(e).nombre);
//! }
//! // Para pintar: polilineas ya troceadas, con niveles de detalle.
//! let t = lector_cad::teselar::teselar(&dibujo, &Default::default());
//! println!("{} trazos", t.trazos.len());
//! ```
//!
//! Todo fichero se trata como no confiable: cada lectura comprueba sus
//! limites, los tamanos que declara el fichero se acotan con [`Limites`] y
//! un plano roto da un [`Error`], nunca un panico.
#![forbid(unsafe_code)]
#![deny(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]
// `!(x > 0.0)` es a proposito: un NaN (un plano roto) tambien se rechaza.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

pub mod acis;
mod armar;
pub mod caja;
pub mod color;
mod dwg;
mod dxf;
pub mod error;
pub mod escribir;
pub mod geom;
pub(crate) mod hash;
pub mod modelo;
pub mod mtext;
pub mod teselar;
pub mod texto;
pub mod tres_d;

pub use color::Color;
pub use error::{Error, Resultado};
pub use geom::Caja;
pub use modelo::*;

/// Los topes para un fichero no confiable.
#[derive(Debug, Clone)]
pub struct Limites {
    /// Tamano maximo del fichero.
    pub max_bytes: usize,
    /// Lo maximo que puede ocupar una seccion descomprimida de un DWG.
    pub max_descomprimido: usize,
    /// Objetos (DWG) o entidades (DXF) como mucho.
    pub max_objetos: usize,
    /// Vertices, nudos o puntos de una sola entidad.
    pub max_vertices: usize,
    /// Profundidad de bloques anidados al desplegar (cajas, teselado).
    pub max_profundidad: u8,
}

impl Default for Limites {
    fn default() -> Self {
        Limites {
            max_bytes: 2 << 30,
            max_descomprimido: 1 << 30,
            max_objetos: 20_000_000,
            max_vertices: 10_000_000,
            max_profundidad: 32,
        }
    }
}

/// Como leer.
#[derive(Debug, Clone, Default)]
pub struct Opciones {
    pub limites: Limites,
    /// Calcular la caja de cada entidad (`Entidad::caja`). Por defecto no:
    /// el teselado (su tolerancia automatica) y [`escribir`] se la calculan
    /// si les falta. La piden quien la ensena (la API en C, el JSON).
    pub cajas: bool,
    /// Solo la cabecera, las tablas y las presentaciones, sin entidades
    /// (para una ficha rapida del plano).
    pub sin_entidades: bool,
    /// Hilos para leer los objetos de un DWG: 0 = los de la maquina (hasta
    /// 8), 1 = sin hilos. Sale lo mismo con cualquiera; en Wasm, uno.
    pub hilos: usize,
}

/// Que parece ser un fichero, por sus primeros bytes.
pub fn detectar(datos: &[u8]) -> Option<Formato> {
    if datos.starts_with(b"AC10") || datos.starts_with(b"AC1.") || datos.starts_with(b"AC2") {
        return Some(Formato::Dwg);
    }
    if datos.starts_with(dxf::CENTINELA_BINARIO) {
        return Some(Formato::DxfBinario);
    }
    if dxf::parece_ascii(datos) {
        return Some(Formato::DxfAscii);
    }
    None
}

/// Para investigar un DWG: una linea por objeto con su tipo y lo leido (o
/// el error). No es parte estable de la API.
#[doc(hidden)]
pub fn diagnostico_dwg(datos: &[u8]) -> Resultado<Vec<String>> {
    dwg::diagnostico(datos)
}

/// Para investigar: la seccion AcDs de un DWG 2013+ (los SAB). No es parte
/// estable de la API.
#[doc(hidden)]
pub fn diagnostico_acds(datos: &[u8]) -> Resultado<Option<Vec<u8>>> {
    dwg::seccion_acds(datos)
}

/// Para investigar: la seccion de objetos de un DWG (descomprimida) y su
/// mapa (handle, byte). No es parte estable de la API.
#[doc(hidden)]
pub fn diagnostico_objetos_dwg(datos: &[u8]) -> Resultado<dwg::SeccionObjetos> {
    dwg::seccion_objetos(datos)
}

/// Lee un plano de memoria.
pub fn leer(datos: &[u8], opciones: &Opciones) -> Resultado<Dibujo> {
    if datos.len() > opciones.limites.max_bytes {
        return Err(Error::Limite("tamano del fichero"));
    }
    let mut d = match detectar(datos) {
        Some(Formato::Dwg) => dwg::leer(datos, opciones)?,
        Some(Formato::DxfBinario) => dxf::leer(datos, true, opciones)?,
        Some(Formato::DxfAscii) => dxf::leer(datos, false, opciones)?,
        None => return Err(Error::FormatoDesconocido),
    };
    terminar(&mut d, opciones);
    Ok(d)
}

/// Lee un plano de un fichero.
#[cfg(not(target_family = "wasm"))]
pub fn leer_archivo(ruta: &std::path::Path, opciones: &Opciones) -> Resultado<Dibujo> {
    let tam = std::fs::metadata(ruta).map_err(|e| Error::Io(e.to_string()))?;
    if tam.len() > opciones.limites.max_bytes as u64 {
        return Err(Error::Limite("tamano del fichero"));
    }
    let datos = std::fs::read(ruta).map_err(|e| Error::Io(e.to_string()))?;
    leer(&datos, opciones)
}

/// Lo comun al terminar: la capa 0 y el espacio modelo siempre existen, y
/// las cajas.
fn terminar(d: &mut Dibujo, opciones: &Opciones) {
    if d.indice_modelo().is_none() {
        d.bloques.insert(
            0,
            Bloque {
                nombre: "*Model_Space".into(),
                ..Default::default()
            },
        );
    }
    if d.capas.is_empty() {
        d.capas.push(Capa::cero());
    }
    if opciones.cajas {
        caja::calcular(d, opciones.limites.max_profundidad);
    }
}
