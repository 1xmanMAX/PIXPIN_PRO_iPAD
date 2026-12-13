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

/// Acercar el plano sin vaiven: la rueda, el pellizco y la camara suave.
pub mod acercar;
pub mod anotado;
/// Cuanto se pinta mientras se mueve el plano (como Android).
pub mod calidad;
/// Lo de Civil 3D al lado del plano leido: el sistema de coordenadas, los
/// puntos COGO y las IMAGE (Android 0.236).
pub mod civil;
pub mod convertir;
pub mod convertir3d;
pub mod croquis;
/// Lo que pasa al pintar un visor (fps, dibujos, lo quitado), al registro.
pub mod diagnostico;
/// Las ortofotos ECW, con el lector propio (Android 0.237).
pub mod ecw;
pub mod enganche;
#[cfg(windows)]
pub mod gpu;
#[cfg(windows)]
pub mod gpu3d;
/// La ortofoto de un plano de Civil 3D, debajo del plano (Android 0.236).
#[cfg(windows)]
pub mod gpu_orto;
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
/// La ortofoto del plano: buscarla, leerla reducida y colocarla.
pub mod ortofoto;
/// Las otras vistas y laminas del mismo modelo (un Revit) desde el visor de
/// planos.
pub mod otras_vistas;
/// Las presentaciones del plano (espacio papel con sus ventanas graficas),
/// Android 0.237.
pub mod presentaciones;
pub mod proxy;
/// Pintar un plano en la CPU: para las pruebas y, desde el 12-nov-2026,
/// para el asistente (`mirar_zona`: la zona de un plano en una imagen).
/// Guardarlo a PNG, solo con el rasgo `pintar-png` (las pruebas de la app).
pub mod pruebas_png;
/// El raton de juego del paseo (capturado, se mira sin clic ni arrastrar).
#[cfg(windows)]
mod raton_de_juego;
/// El recorte de una ventana grafica (para las presentaciones).
pub mod recorte;
pub mod regla;
pub mod relleno;
/// El fondo de satelite bajo el plano, apagable (Android 0.256+). Pinta en
/// la ventana de Windows.
#[cfg(windows)]
pub mod satelite;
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
/// Las coordenadas de un plano de Civil 3D en el visor (Android 0.236).
#[cfg(windows)]
pub mod ventana_civil;
pub mod web;
