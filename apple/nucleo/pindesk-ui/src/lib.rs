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
/// Los ajustes dentro de la ventana del chat, como Telegram: sus entradas, el buscador y donde cae todo (8-dic-2026).
pub mod ajustes_en_el_chat;
/// Atenuar un pin: los escalones del menu, Mayus + rueda y el titulo con cuanto (6-dic-2026).
pub mod atenuar_pin;
/// El estilo de color «Aurora» (Android 0.220): sus colores de dia y de noche, y si esta puesto.
pub mod aurora;
/// Guardar lo anotado con espera y el aviso corto de donde quedo, con su «Ver» (Android 246201d8).
pub mod aviso_de_guardado;
pub mod barra;
/// Donde cae la barra inferior de la lista de chats (Android 0.284).
pub mod barra_inferior;
pub mod barra_marcar;
/// Las barras se apartan mientras se mueve la vista, mirando (Android `aLaVista`).
pub mod barras_al_mover;
/// Las burbujas del chat del estilo de siempre (el de Telegram), de dia y de
/// noche: fondo, tinta y hora, con su contraste vigilado.
pub mod burbujas_del_chat;
/// El buscador de los ajustes: sin tildes, en plural, con erratas y sinonimos (Android 0.215).
pub mod buscador_ajustes;
/// Buscar en las capturas de la galeria: OCR con sus fallos, erratas, filtros y el trozo resaltado.
pub mod buscar_capturas;
/// Buscar dentro de todos los chats desde el buscador de la lista.
pub mod buscar_en_chats;
/// Lo ya analizado del Markdown del chat, por mensaje y texto (LRU por peso).
pub mod cache_de_markdown;
pub mod caja_herramientas;
/// El panel lateral del chat, dentro de su ventana: su marco, su entrada y sus clics.
pub mod cajon_lateral;
pub mod chat;
/// Un color por tipo de archivo (`ColorDeExtension` del movil, v0.98.4).
pub mod color_de_extension;
pub mod confirmar;
/// Un chat compartido como conversacion: de quien es cada mensaje.
pub mod conversacion;
/// El velo translucido de la barra de lo que suena y del menu, leible con lo peor detras.
pub mod cristal;
/// «Iniciar sesión» o la cuenta en la barra de titulo del chat: cuando se ve y donde va.
pub mod cuenta_en_la_barra;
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
/// Los dibujos del boton «Tomar» de los visores: el ladron, el cirujano o el estudiante.
pub mod dibujos_de_tomar;
/// Donde se dejo cada chat y lo que queda sin ver debajo (el «↓»).
pub mod donde_se_dejo;
/// El selector del papel del cuaderno: las 28 pautas, el tamano, la orientacion y el color.
pub mod elegir_papel;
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
pub mod funciones;
/// La pantalla de Funciones del chat: la rejilla de mosaicos.
/// El fundido de claro a oscuro: los colores pasan de un juego al otro en 300 ms.
pub mod fundido_del_tema;
/// Las paginas que llevan sus gestos (un plano o un lienzo exportados): el
/// visor no las amplia como una foto.
pub mod gestos_de_la_pagina;
/// El video como TikTok: clic, salto relativo, brillo y volumen (Android 0.211).
pub mod gestos_del_video;
/// Leer un GIF animado fotograma a fotograma, compuesto y con topes (Android 0.282).
pub mod gif_animado;
/// El giro del boton de sincronizar mientras hay una vuelta en marcha.
pub mod giro;
pub mod historial;
pub mod hoja_compartir;
pub mod hojita;
/// Un `.ico` de Windows con varias medidas (los iconos de los formatos).
pub mod icono_ico;
pub mod info;
/// La interfaz unificada de los visores: las barras de abajo encima y la
/// rueda en el modo marcos (Android e91d9387).
pub mod interfaz_de_los_visores;
/// El interruptor Chat · Funciones de la barra del chat.
pub mod interruptor;
/// «Canciones» de la barra inferior: filas con portada y «Cantar» (Android e809a2d6).
pub mod lista_de_canciones;
/// La ventanita de los marcos: ir, quitar con «Deshacer» y ordenar arrastrando (Android 95fa49ba).
pub mod lista_de_la_bandeja;
pub mod lista_de_marcos;
/// La lista del panel lateral del chat (el cajon): sus filas, que hay bajo
/// el raton, la rueda y su entrada.
pub mod lista_lateral;
/// El ojito de las listas de los visores, recordado en toda la app (Android e91d9387).
pub mod listas_del_visor;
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
/// La paleta de las ventanas de las funciones: dia o noche y el color del tema, como el chat.
pub mod paleta_ventanas;
pub mod panel;
/// La barra lateral de los marcos: sus miniaturas, ir, ordenar arrastrando
/// y sacarlas a otra aplicacion (12-dic-2026).
pub mod panel_de_marcos;
/// El panel lateral del chat: sus cuadernos, clases y reuniones, y el buscador.
pub mod panel_del_chat;
/// Donde van el punto del estilo, su panel y la barra junto a un pin que
/// se anota (12-dic-2026).
pub mod panel_del_pin;
pub mod panel_lateral;
/// Lo que mueve cada giro de la rueda: muescas animadas, panel tactil al pixel y Ctrl rapido.
pub mod paso_de_rueda;
/// Lo puro del dialogo de la contrasena de un archivo: el campo, el foco y donde va cada cosa.
pub mod pedir_clave;
/// Las pegatinas de comentario en la pantalla (3-nov-2026).
pub mod pegatinas;
pub mod pestana_de_la_bandeja;
/// Las tarjetas de los recordatorios, apiladas en el borde de la pantalla.
pub mod pila_de_avisos;
/// Hasta cuando puede dormir un bucle: el primero de sus plazos.
pub mod plazos;
pub mod propiedades;
/// El punto del estilo del lienzo y su abanico de colores (Android 0.241).
pub mod punto_de_estilo;
/// La raya del progreso de un audio: pinchar, arrastrar, la rueda de lado y las flechas.
pub mod raya_de_audio;
/// Recolocar el historial midiendo solo lo que cambio.
pub mod recolocar;
pub mod rendimiento;
pub mod reproductor;
pub mod resaltado;
pub mod riel_a_la_vista;
pub mod riel_marcas;
/// Lo que hace la rueda en los visores de planos y de puntos: mover con dos dedos, acercar con
/// el pellizco y la muesca.
pub mod rueda_del_visor;
/// Una rueda de valores que gira como un tambor (la hora de una tarea).
pub mod rueda_giratoria;
/// Las cuentas del selector de color: HSV, codigos, contraste y recientes.
pub mod selector_color;
/// El selector de fecha y hora de ruedas: el dia, la hora y los minutos,
/// la repeticion y el boton que nunca acepta el pasado.
pub mod selector_de_fecha;
/// Donde cae lo que se arrastra a un cuaderno del chat (el hueco o un
/// subcuaderno) y su raya de insercion.
pub mod soltar_en_cuaderno;
pub mod tabla;
/// La tarea del menu rapido: su nivel y, si llama, el dia y la hora con ruedas.
pub mod tarea_rapida;
/// La tarea elegida como padre en Tareas y las guias de la sangria de las subtareas.
pub mod tareas_padre;
/// Lo que no se mueve bajo el raton en Tareas: lo recien tachado y el orden.
pub mod tareas_quietas;
/// Una lista de tareas en la burbuja del chat, como en el movil: sus tareas con casilla.
pub mod tarjeta_de_tareas;
/// La tarjeta de una tarea en el tablero de Tareas, como la de Android: piezas, menu y columnas.
pub mod tarjeta_kanban;
/// Un tema entero de un color: el «¿Qué color de tema quieres?» (Android 0.242).
pub mod tema_de_semilla;
/// La tinta del lector ya pintada en una imagen, para moverla sin re-trazar.
pub mod tinta_en_imagen;
/// Que la captura nunca deje la app parada: el presupuesto para congelar y el
/// vigia del overlay.
pub mod vigia_captura;
/// Las cuentas del visor de fotos a pantalla completa: rueda, doble clic, arrastre y flechas.
pub mod visor_de_fotos;
pub mod vista_del_lienzo;
/// La figura en grande en la ventana de las figuras: el reparto, la rueda y el aumento.
pub mod vista_figura;
/// Las vistas de la ventana de Tareas: Tarjetas, Kanban y Horario.
pub mod vista_tareas;
/// Lo que se lee de cada burbuja del chat, cuando se va a ver.
pub mod vistas_perezosas;
/// Las ventanitas de voz hechas para escritorio: sitio, teclas, posponer.
pub mod voz_de_escritorio;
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
