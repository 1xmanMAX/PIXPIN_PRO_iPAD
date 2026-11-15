//! pindesk-cad — ver planos DWG y DXF en una ventana como un pin, fluido
//! aunque el plano sea grande y el equipo modesto.
//!
//! - [`leer`]: abrir el fichero con `lector-cad` (la libreria propia).
//! - [`convertir`]: del plano a rayas y triangulos ([`modelo::Modelo`]).
//! - [`modelo`]: lo que va a la tarjeta grafica, ordenado para dibujar solo
//!   lo que se ve, y su cache en disco.
//!
//! **Fuera de Windows** (Mac, iPad e iPhone) compila todo menos lo que
//! pinta: `gpu` y `gpu3d` (D3D11 + HLSL) y las ventanas (`ventana`,
//! `ventana3d`, Win32) van solo con `cfg(windows)`. Lo demas es Rust puro:
//! leer, convertir, medir, anotar, la pagina web y los bufferes que van a la
//! tarjeta ([`modelo::Modelo`] y [`modelo3d::Modelo3d`], planos y
//! `#[repr(C)]`), que en Apple dibuja Metal desde Swift sin copiarlos. La
//! camara 3D esta en [`orbita`] y el enganche de las cotas en [`enganche`].
// `!(x > 0.0)` va a proposito en todo el crate: tambien descarta NaN. Lo
// avisa un Clippy nuevo; el codigo es el de Windows, tal cual.
#![allow(clippy::neg_cmp_op_on_partial_ord)]
pub mod anotado;
/// Cuanto se pinta mientras se mueve el plano (como Android).
pub mod calidad;
pub mod convertir;
pub mod convertir3d;
pub mod croquis;
pub mod enganche;
/// Lo que pasa al pintar un visor (fps, dibujos, lo quitado), al registro.
pub mod diagnostico;
#[cfg(windows)]
pub mod gpu;
#[cfg(windows)]
pub mod gpu3d;
#[cfg(windows)]
pub mod iconos;
/// El plano sigue un poco al soltarlo (como Android).
pub mod inercia;
/// Lo que dice un plano (capas, bloques, textos, cotas, areas), para
/// preguntarle desde el asistente (PXINFO, como Android).
pub mod info;
pub mod leer;
pub mod letras;
pub mod marcadores;
pub mod modelo;
pub mod modelo3d;
pub mod orbita;
pub mod proxy;
/// Pintar un plano en la CPU: para las pruebas y, desde el 12-nov-2026,
/// para el asistente (`mirar_zona`: la zona de un plano en una imagen).
/// Guardarlo a PNG, solo con el rasgo `pintar-png` (las pruebas de la app).
pub mod pruebas_png;
pub mod regla;
pub mod relleno;
pub mod shx;
pub mod teselar;
pub mod texto;
#[cfg(windows)]
mod trayecto_svg;
/// El modelo 3D en trozos con su caja: solo se pinta lo que cae en la
/// pantalla (como Android).
pub mod trozos3d;
#[cfg(windows)]
pub mod ventana;
#[cfg(windows)]
pub mod ventana3d;
pub mod web;
