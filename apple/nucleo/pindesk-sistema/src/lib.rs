//! pindesk-sistema — lo poco que los crates de logica tienen que preguntarle
//! al sistema operativo, en cualquier sistema operativo.
//!
//! Antes vivia en `pindesk-shell`, y por eso `pindesk-store` y
//! `pindesk-proyecto` arrastraban Win32 entero (y no compilaban fuera de
//! Windows) solo por saber la hora local, la carpeta de datos o crear una
//! union de directorio. Aqui cada funcion tiene su version de Windows, que
//! es la de siempre, y una portable para Mac, iPhone/iPad y el Linux de la
//! CI. Ver `docs/investigacion/2026-10-15-mac-ipad-iphone.md`, fase 0.
//!
//! `pindesk-shell` reexporta estos modulos con el mismo nombre
//! (`pindesk_shell::entorno`, `pindesk_shell::union`, `pindesk_shell::Atajo`),
//! asi que quien ya los usaba no cambia.
//!
//! Capa 0: no depende de ningun crate de PinDesk.

/// Lo abierto y lo pintado de un archivo, al dia con el archivo (fecha y peso).
pub mod al_dia;
pub mod archivos;
/// `Ctrl` + arrastrar el fichero original fuera de un visor: la parte pura.
pub mod arrastre_saliente;
pub mod atajo;
pub mod campana;
/// El vigia de cuelgues: cuando la interfaz deja de responder.
pub mod cuelgue;
/// Los dedos en el panel tactil: si siguen puestos o se levantaron.
pub mod dedos;
/// Guardar sin perder nada en un apagon: temporal bajado, renombrar escrito
/// de verdad y lineas anadidas bajadas agrupando.
pub mod duradero;
pub mod entorno;
/// El grupo de hilos de fondo: leer del disco fuera del hilo de la ventana.
pub mod fondo;
/// Los hilos de fondo, en los nucleos eficientes (EcoQoS).
pub mod hilo;
/// El informe de fallos: el panico, el rastro paso a paso y lo pendiente de ver.
pub mod informe_de_fallo;
/// Donde esta el equipo: su ubicacion, su pais y su zona horaria.
pub mod lugar;
pub mod mp4;
pub mod nombre;
/// Por que se cerro PinDesk de golpe: el informe propio y los eventos de Windows.
pub mod por_que_se_cerro;
/// «¿Abrir todos tus archivos con PinDesk?»: la pagina de Configuracion y
/// cuando preguntar.
pub mod predeterminada;
/// Si hay alguien delante: la sesion bloqueada estira lo de fondo.
pub mod presencia;
/// El reloj comun de las animaciones decorativas: todas al mismo paso.
pub mod reloj_decorativo;
/// El ritmo de las animaciones: despertar en el refresco del monitor.
pub mod ritmo;
/// El tipo MIME de lo que sale de PinDesk, por su extension (Android 0.255).
pub mod tipos_mime;
/// Lo que puede esperar al primer fotograma del arranque (Android 773b6f63).
pub mod tras_el_primer_fotograma;
pub mod union;

pub use atajo::{Atajo, ErrorAtajo, Modificadores, Tecla};
pub use hilo::hilo_de_fondo;
