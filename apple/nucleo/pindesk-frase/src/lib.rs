//! **Lo que se entiende de una frase escrita**, sin ventanas, disco ni reloj.
//!
//! - [`fechas`]: las fechas dichas en español («mañana a las 10», «18/10
//!   17:00»), las de las tareas del asistente y las de la app.
//! - [`calendario`]: las fechas y horas de una frase cualquiera, tambien en
//!   ingles y con la hora ambigua («a las 5:40»), las del navegador del
//!   agente (Android 0.222); las fechas con numeros del agente las reusan.
//! - [`tarea`]: lo que se reconoce al apuntar una tarea (#etiquetas en
//!   cualquier sitio, urgencia normal / urgente / muy urgente y la hora de
//!   recordar).
//!
//! Un solo parser para la ventana de Tareas, el pin de una tarea, el pedido
//! `anadir_tarea` y el plugin de Flow Launcher (18-oct-2026): por eso vive
//! aqui, sin dependencias, y no dentro de la app.

#![forbid(unsafe_code)]

pub mod calendario;
pub mod fechas;
pub mod tarea;
