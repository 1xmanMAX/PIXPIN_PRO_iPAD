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
//! - [`mapa`], [`arbol`] y [`otros_documentos`]: la app legible para el
//!   agente (Android `a1642fd5`): el mapa de los sitios de PinDesk, el arbol
//!   de lo que hay abierto y buscar en los otros documentos de un chat.
//!
//! Un solo parser para la ventana de Tareas, el pin de una tarea, el pedido
//! `anadir_tarea` y el plugin de Flow Launcher (18-oct-2026): por eso vive
//! aqui, sin dependencias, y no dentro de la app.

#![forbid(unsafe_code)]

/// Lo que se entiende del agente de la pantalla y de lo que contesta.
pub mod agente;
pub mod arbol;
/// Los asistentes web (ChatGPT, DeepSeek…) y «abre ChatGPT» (Android `ee125307`).
pub mod asistentes_web;
/// Los niveles de aviso de las tareas con hora (Android `e1d5905a`).
pub mod avisos;
pub mod calendario;
/// El aspecto de la tarjeta de un recordatorio (Android `e1d5905a`).
pub mod estilo_de_tarjeta;
pub mod fechas;
/// Los dias y las horas de una clase como se dicen (el horario del agente).
pub mod horario_dicho;
/// Encontrar en un documento lo que se nombra, sin verlo (el agente).
pub mod localizar;
pub mod mapa;
/// El marcador `🔗xxxx` de una tarea, que nunca se ve (Android `MarcadorDeTarea`).
pub mod marcador;
pub mod otros_documentos;
/// Los bloques, titulos y secciones de un documento (solo un trozo, el agente).
pub mod secciones;
pub mod tarea;
/// La respuesta en trozos para la voz, segun llega (Android `1bd0915e`).
pub mod troceo;
