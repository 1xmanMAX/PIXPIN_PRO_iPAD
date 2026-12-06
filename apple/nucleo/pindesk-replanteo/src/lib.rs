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
//! - El visor de puntos v2 (Android 0.255 y 0.256): [`conjunto`] (el
//!   encuadre sin los puntos sueltos lejos), [`etiquetas`] (sin pisarse),
//!   [`leyenda`] y [`reglas`] (que es cada codigo), [`vereda`] (la revision
//!   de un levantamiento de veredas) con [`tin`] (el terreno), [`medida`]
//!   (medir entre puntos), [`seccion`] (el perfil por una seccion) y
//!   [`tres_d`] (la camara del 3D y la rampa de cotas).
//! - Los puntos de la estacion total (Android 0.257): [`estacion_total`]
//!   (leer GSI, SDR33, Nikon RAW, JobXML, DXF de puntos y CSV, y exportar
//!   en PNEZD y PDENZ) y [`radiacion`] (`g.mmss`, gon y la radiacion desde
//!   la estacion).
//! - El filtro por categoria del visor de puntos (Android 0.260):
//!   [`filtro`] (que se ve, alternar, «solo esta» y como se recuerda).
//! - [`zona`]: la zona UTM sin preguntar (la del archivo, o la de donde
//!   esta el PC, si los puntos caen cerca).
//!
//! El formato: `docs/replanteo-que-viaja.md` (el de Android).

#![forbid(unsafe_code)]

pub mod avance;
pub mod campo;
pub mod conjunto;
pub mod cuentas;
pub mod estacion_total;
pub mod estado;
pub mod etiquetas;
pub mod filtro;
pub mod formulario;
pub mod json;
pub mod levantamiento;
pub mod leyenda;
pub mod medida;
pub mod nuevo;
pub mod papel;
pub mod perfil;
pub mod puntos;
pub mod radiacion;
pub mod reglas;
pub mod seccion;
pub mod texto;
pub mod tin;
pub mod tres_d;
pub mod vereda;
pub mod zona;

#[cfg(test)]
mod rendimiento;
