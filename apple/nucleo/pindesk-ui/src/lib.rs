//! pindesk-ui — la interaccion como logica pura.
//!
//! Nada de este crate llama a Win32. Dibuja a traves de `pindesk-render` y
//! recibe eventos ya traducidos, de modo que el comportamiento del overlay
//! completo se prueba en milisegundos y sin escritorio. Si algun dia este
//! crate necesitase Win32, la frontera se ha roto: arreglar el diseno, no
//! relajar la regla.
#![forbid(unsafe_code)]

/// El ahorro de energia de la interfaz: que adornos se quitan y cuando.
pub mod ahorro;
pub mod ajustes;
/// El estilo de color «Aurora» (Android 0.220): sus colores de dia y de noche, y si esta puesto.
pub mod aurora;
pub mod barra;
/// La barra lateral de soltar que sale del borde mientras se arrastra algo
/// del chat: su lado, sus filas, el desplazamiento solo y su entrada.
pub mod barra_de_soltar;
pub mod barra_marcar;
/// Las barras se apartan mientras se mueve la vista, mirando (Android `aLaVista`).
pub mod barras_al_mover;
/// El buscador de los ajustes: sin tildes, en plural, con erratas y sinonimos (Android 0.215).
pub mod buscador_ajustes;
/// Buscar dentro de todos los chats desde el buscador de la lista.
pub mod buscar_en_chats;
pub mod caja_herramientas;
pub mod chat;
/// Un color por tipo de archivo (`ColorDeExtension` del movil, v0.98.4).
pub mod color_de_extension;
pub mod confirmar;
/// Un chat compartido como conversacion: de quien es cada mensaje.
pub mod conversacion;
/// Un cupo de memoria por bytes que suelta lo menos usado (LRU).
pub mod cupo;
/// La cruz de mover pintada en la capa de lo que se arrastra.
pub mod cursor_dibujado;
/// El historial sin saltos: la rueda animada, el ancla y la precarga.
pub mod desliz;
/// Deslizar con dos dedos en el panel tactil, como Telegram: responder y volver (21-nov-2026).
pub mod deslizar;
/// El boton ☀/☾ redondo de las cabeceras, como el del movil.
pub mod dia_noche;
/// El lenguaje de los dialogos pintados: medidas, colores y estados de los botones.
pub mod dialogo;
/// Donde se dejo cada chat y lo que queda sin ver debajo (el «↓»).
pub mod donde_se_dejo;
/// Acercar y mover una imagen en su caja, como en un lienzo.
pub mod encuadre;
/// La ventana de entrar y la hoja «Función Pro»: medidas, colores, botones,
/// los seis cuadros del codigo y el circulo de espera.
pub mod entrar;
/// Los puntitos del estado de Claude, DeepSeek y Jev junto a sincronizar.
pub mod estado_ia;
pub mod evento_anotador;
/// La hoja de elegir dia y hora: atajos, calendario, ruedas y resumen (Android 0.242).
pub mod fecha_y_hora;
/// El fondo de cada chat: el degradado de cuatro colores y sus dibujos.
pub mod fondo_del_chat;
/// La foto del chat: los fondos, los emojis y el recorte de una imagen.
pub mod foto_del_chat;
/// La pantalla de Funciones del chat: la rejilla de mosaicos.
pub mod funciones;
/// Las paginas que llevan sus gestos (un plano o un lienzo exportados): el
/// visor no las amplia como una foto.
pub mod gestos_de_la_pagina;
/// El video como TikTok: clic, salto relativo, brillo y volumen (Android 0.211).
pub mod gestos_del_video;
/// El giro del boton de sincronizar mientras hay una vuelta en marcha.
pub mod giro;
pub mod historial;
pub mod hoja_compartir;
pub mod hojita;
pub mod info;
/// El interruptor Chat · Funciones de la barra del chat.
pub mod interruptor;
/// La pildora del agente se aparta de lo que se toca debajo (Android 0.249).
pub mod lo_que_hay_debajo;
/// El logo del tipo de un archivo: la «R» de Revit, la «A» de AutoCAD... (15-nov-2026).
pub mod logo_de_tipo;
pub mod lupa;
/// Las hojas de Office pintadas una vez a un mapa: claves, validez y cache.
pub mod mapas_de_hojas;
/// Medir el historial poco a poco: lo cercano ya, lo lejano estimado.
pub mod medida_progresiva;
pub mod menu;
pub mod mini;
/// Lo abierto de fuera: que hacer con un archivo tocado y que opciones salen
/// al compartirlo a PinDesk (Android 0.254).
pub mod modo_de_paso;
/// La nota del chat como un Markdown pequeno: bloques y album de fotos.
pub mod nota_rica;
pub mod overlay;
pub mod panel;
/// El panel lateral del chat: chats, cuadernos, clases y reuniones, y que hace soltar en cada uno.
pub mod panel_del_chat;
pub mod panel_lateral;
/// Lo que mueve cada giro de la rueda: muescas animadas, panel tactil al pixel y Ctrl rapido.
pub mod paso_de_rueda;
/// Lo puro del dialogo de la contrasena de un archivo: el campo, el foco y donde va cada cosa.
pub mod pedir_clave;
/// Las pegatinas de comentario en la pantalla (3-nov-2026).
pub mod pegatinas;
/// Hasta cuando puede dormir un bucle: el primero de sus plazos.
pub mod plazos;
pub mod propiedades;
/// El punto del estilo del lienzo y su abanico de colores (Android 0.241).
pub mod punto_de_estilo;
/// Recolocar el historial midiendo solo lo que cambio.
pub mod recolocar;
pub mod rendimiento;
pub mod reproductor;
pub mod resaltado;
pub mod riel_a_la_vista;
pub mod riel_marcas;
/// Las cuentas del selector de color: HSV, codigos, contraste y recientes.
pub mod selector_color;
/// Donde cae lo que se arrastra a un cuaderno del chat (el hueco o un
/// subcuaderno) y su raya de insercion.
pub mod soltar_en_cuaderno;
pub mod tabla;
/// Lo que no se mueve bajo el raton en Tareas: lo recien tachado y el orden.
pub mod tareas_quietas;
/// Una lista de tareas en la burbuja del chat, como en el movil: sus tareas con casilla.
pub mod tarjeta_de_tareas;
/// Un tema entero de un color: el «¿Qué color de tema quieres?» (Android 0.242).
pub mod tema_de_semilla;
/// Que la captura nunca deje la app parada: el presupuesto para congelar y el
/// vigia del overlay.
pub mod vigia_captura;
pub mod vista_del_lienzo;
/// La figura en grande en la ventana de las figuras: el reparto, la rueda y el aumento.
pub mod vista_figura;
/// Las vistas de la ventana de Tareas: Tarjetas, Kanban y Horario.
pub mod vista_tareas;
/// Lo que se lee de cada burbuja del chat, cuando se va a ver.
pub mod vistas_perezosas;
/// Los widgets del movil en el PC: «Lista de un grupo», «Hoy» y «Próxima clase» (Android 0.242).
pub mod widgets;

pub use barra::{AccionBarra, Barra};
pub use caja_herramientas::{
    BARRA_AGRUPADA, BOTONES, BOTONES_EDITOR, BotonCaja, CajaHerramientas, DestinoClic, GrupoBarra,
    MenuGrupo, agrupar, cara_del_grupo, grupo as grupo_boton, grupo_de_boton,
};
pub use evento_anotador::{EventoAnotador, Herramienta, TeclaAnotador};
pub use lupa::{FormatoColorLupa, Lupa, texto_color};
pub use overlay::{Efecto, EstadoOverlay, EventoEntrada, Fase, FormaCursor, TeclaOverlay};
pub use panel::PanelTodo;
