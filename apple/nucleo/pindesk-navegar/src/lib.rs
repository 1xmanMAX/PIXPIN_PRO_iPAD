//! **«Navegar»: el navegador del agente, sin ventanas** (Android 0.221-0.222:
//! `agente/web/*`, 14-nov-2026; el dueño: «le digo "busca una gráfica en tal
//! tienda" y Jev y Claude abren el navegador y empiezan a entrar en páginas
//! y buscar rápido; Jev busca rápido, Claude rellena lo que haya que
//! rellenar»).
//!
//! - [`instantanea`] y [`guion`]: la foto de la página (un renglón por
//!   elemento, con su número) y los guiones que la sacan y actúan.
//! - [`seguridad`]: nunca contraseñas ni pagos; preguntar antes de comprar,
//!   entrar, mandar, descargar o enviar datos, diciendo qué se manda; un
//!   captcha, al usuario.
//! - [`acciones`]: abrir, leer, pulsar, escribir, elegir, desplazar, volver,
//!   enviar, marcar y mirar, con esas reglas, sobre una [`acciones::Fachada`].
//! - [`encargo`], [`jev`], [`via_rapida`] y [`navegante`]: Claude da la
//!   orden una vez y Jev hace los pasos (una petición por página).
//! - [`noche`]: día y noche por dominio. [`escritorio`]: el agente de
//!   usuario, siempre de PC. [`consultas`] y [`extraer`]: la
//!   búsqueda de lo dicho, precios y horas en código.
//!
//! La ventana (WebView2) es de la app (`apps/pindesk/src/navegar.rs`).
//! Portable: se prueba en Linux con un navegador y un Jev de mentira.

#![forbid(unsafe_code)]

pub mod acciones;
/// El bloqueador de anuncios y el login de Google (Android 0.282).
pub mod anuncios;
pub mod consultas;
pub mod encargo;
/// El sitio de escritorio: que la web no se presente como un movil (Android 61be6565).
pub mod escritorio;
pub mod extraer;
pub mod guardar_pagina;
pub mod guion;
pub mod instantanea;
pub mod jev;
pub mod navegante;
pub mod noche;
pub mod pdfs;
pub mod permisos;
pub mod seguridad;
pub mod texto;
pub mod via_rapida;

#[cfg(test)]
pub(crate) mod pruebas;
