//! **El replanteo y el levantamiento en campo** (Android 0.238,
//! `planos/replanteo/`; el usuario, topografo: «ver las coordenadas de
//! replanteo que se pasan a traves de Civil 3D, ir marcando los que ya hice
//! y los que faltan; y seguir ingresando los puntos que tome en campo, como
//! un levantamiento funcional»).
//!
//! Solo cuentas y texto, igual en todos los aparatos:
//!
//! - [`puntos`]: leer los ficheros de puntos (PNEZD, PENZD, NEZ, ENZ...,
//!   con o sin cabecera, comas, punto y coma, tabuladores o espacios) y
//!   decir si un `.csv` o un `.txt` es de puntos.
//! - [`cuentas`]: azimut, angulo horizontal con el punto atras, distancia,
//!   desnivel, grados sexagesimales, la malla.
//! - [`papel`]: la estacion y el punto atras por la descripcion.
//! - [`levantamiento`]: los puntos tomados (tambien desde la estacion), las
//!   lineas, el largo y el area, la union por codigo, diseño contra
//!   levantado.
//! - [`avance`]: el `anot-<uid>.replanteo.json` que viaja (byte a byte como
//!   el del movil), juntar lo de dos aparatos, y exportar en CSV, PNEZD y
//!   DXF R12.
//! - [`perfil`]: el perfil en elevacion de una linea o de unos puntos, con
//!   la pendiente en % de cada tramo (Android 0.239).
//! - [`estado`] y [`formulario`]: la ventana sin la ventana.
//! - [`campo`]: una linea de texto que se edita.
//! - [`nuevo`]: un levantamiento nuevo desde «Adjuntar» del chat.
//!
//! El formato: `docs/replanteo-que-viaja.md` (el de Android).

#![forbid(unsafe_code)]

pub mod avance;
pub mod campo;
pub mod cuentas;
pub mod estado;
pub mod formulario;
pub mod json;
pub mod levantamiento;
pub mod nuevo;
pub mod papel;
pub mod perfil;
pub mod puntos;
pub mod texto;
