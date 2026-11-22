//! **La app para el agente** (Android 0.225–0.228): las filas de las
//! herramientas que leen y manejan PinDesk, como las del navegador
//! ([`crate::navegar`]). Las hace la app (`apps/pindesk/src/asistente/la_app.rs`).
//!
//! - **La app legible** (Android `a1642fd5`): `arbol_de_la_pantalla` (lo que
//!   hay abierto de PinDesk, sin capturas), `pulsar_elemento` (hacer lo de un
//!   nodo del arbol), `mapa_de_la_app` (los sitios y como se llega),
//!   `ir_en_la_app` (ir de una vez, con Jev eligiendo el sitio) y
//!   `buscar_en_otros_documentos` (lo que no esta en el documento de
//!   delante, en los otros de su chat).
//!
//! - **Todo lo de la app** (Android `9407ed83`, `AccionesDeLaApp`): crear,
//!   renombrar, borrar y compartir chats; escribir, reenviar, mover, fijar,
//!   copiar y borrar mensajes; tarjetas de Anki; el horario (consultar,
//!   añadir, cambiar y quitar clases) y el estado de la cuenta. Lo demas que
//!   hace un boton ya tenia su herramienta (grabar, pasar a texto, aligerar
//!   un PDF, sincronizar, capturar…).
//!
//! - **El agente de la pantalla y el del chat** (Android `d4e17f85`):
//!   `traducir_pagina` (lo que se ve, al rapido), `delegar_al_chat` (lo
//!   largo, al chat «Asistente» en segundo plano) y `abrir_documento` («ábrelo»,
//!   «el segundo», «ese PDF» de lo que se acaba de encontrar).
//!
//! Solo para la nube ([`crate::acciones::es_solo_nube`]); el arbol, pulsar e
//! ir, solo con «Dejar que el agente maneje la app» (lo filtra la app). Lo
//! que borra, manda o comparte pregunta antes, en la app.

use crate::acciones::{Accion, Categoria, Param, Tipo};

/// La `accion` de estas filas: las hace la app.
pub const LA_APP: &str = "(la app)";

pub const ARBOL: &str = "arbol_de_la_pantalla";
pub const PULSAR: &str = "pulsar_elemento";
pub const MAPA: &str = "mapa_de_la_app";
pub const IR: &str = "ir_en_la_app";
pub const OTROS: &str = "buscar_en_otros_documentos";
/// El agente de la pantalla y el del chat (Android `d4e17f85`).
pub const TRADUCIR: &str = "traducir_pagina";
pub const DELEGAR: &str = "delegar_al_chat";
pub const ABRIR_DOCUMENTO: &str = "abrir_documento";

pub const CREAR_CHAT: &str = "crear_chat";
pub const RENOMBRAR_CHAT: &str = "renombrar_chat";
pub const BORRAR_CHAT: &str = "borrar_chat";
pub const COMPARTIR_CHAT: &str = "compartir_chat";
pub const NOTA_EN_CHAT: &str = "nota_en_chat";
pub const REENVIAR: &str = "reenviar_mensaje";
pub const MOVER: &str = "mover_mensaje";
pub const FIJAR: &str = "fijar_mensaje";
pub const COPIAR: &str = "copiar_mensaje";
pub const BORRAR_MENSAJE: &str = "borrar_mensaje";
pub const ANKI: &str = "tarjetas_anki";
pub const CONSULTAR_HORARIO: &str = "consultar_horario";
pub const ANADIR_CLASE: &str = "anadir_clase";
pub const CAMBIAR_CLASE: &str = "cambiar_clase";
pub const QUITAR_CLASE: &str = "quitar_clase";
pub const ESTADO_CUENTA: &str = "estado_de_la_cuenta";

/// Las de los chats y sus mensajes (la funcion «chats» del catalogo).
pub const DE_LOS_CHATS: &[&str] = &[
    CREAR_CHAT,
    RENOMBRAR_CHAT,
    BORRAR_CHAT,
    COMPARTIR_CHAT,
    NOTA_EN_CHAT,
    REENVIAR,
    MOVER,
    FIJAR,
    COPIAR,
    BORRAR_MENSAJE,
];
/// Las del horario (la funcion «horario»).
pub const DEL_HORARIO: &[&str] = &[CONSULTAR_HORARIO, ANADIR_CLASE, CAMBIAR_CLASE, QUITAR_CLASE];

/// Las que manejan la app (con «Dejar que el agente maneje la app»).
pub const DE_MANEJAR: &[&str] = &[ARBOL, PULSAR, IR];

const fn p(
    nombre: &'static str,
    tipo: Tipo,
    obligatorio: bool,
    descripcion: &'static str,
) -> Param {
    Param {
        nombre,
        destino: "",
        tipo,
        obligatorio,
        descripcion,
        defecto: None,
        largo: None,
    }
}

const fn fila(
    herramienta: &'static str,
    categoria: Categoria,
    descripcion: &'static str,
    params: &'static [Param],
) -> Accion {
    Accion {
        herramienta,
        accion: LA_APP,
        descripcion,
        categoria,
        claves: &[],
        fijos: "{}",
        params,
        confirmar: None,
        hecho: "Hecho.",
    }
}

/// **La tabla de la app.**
pub const ACCIONES_LA_APP: &[Accion] = &[
    fila(
        ARBOL,
        Categoria::Abrir,
        "Lee lo que hay abierto de PinDesk ahora, sin capturas: sus ventanas de delante a atrás, cuál tiene el foco y lo que se ve en cada una (la lista de chats o el chat abierto con sus últimos mensajes, el documento del lector, la sección de Ajustes, las listas de Tareas), cada cosa con su id [n3]. Lo marcado con → se puede pulsar con pulsar_elemento. Solo lee.",
        &[],
    ),
    fila(
        PULSAR,
        Categoria::Abrir,
        "Hace lo de un elemento del árbol de la pantalla (arbol_de_la_pantalla): abrir ese chat, mensaje, documento o sección de Ajustes, o traer delante esa ventana. Por su id («n3») o por su nombre tal como sale.",
        &[p(
            "elemento",
            Tipo::Texto,
            true,
            "el id del árbol («n3») o el nombre tal como sale",
        )],
    ),
    fila(
        MAPA,
        Categoria::Abrir,
        "El mapa de PinDesk: todas las pantallas (para qué sirven, qué tienen dentro y cómo se llega), las secciones de Ajustes y lo que hay dentro (chats por nombre, documentos por nombre, tipo, chat y fecha, listas de tareas). Úsalo para planear a dónde ir en un paso. Solo lee.",
        &[
            p(
                "consulta",
                Tipo::Texto,
                false,
                "qué se busca («voz», «planos de la obra», «tareas de la compra»); vacío: las pantallas",
            ),
            p(
                "tipo",
                Tipo::Opciones(&["pantallas", "ajustes", "chats", "documentos", "listas"]),
                false,
                "qué tipo de destino",
            ),
        ],
    ),
    fila(
        IR,
        Categoria::Abrir,
        "Va rápido a un sitio de PinDesk («abre Ajustes › Voz», «llévame al chat de la obra», «enséñame el horario», «abre los planos de Juliaca»): busca el sitio en el mapa (con Jev, en un momento) y lo abre. Úsala cuando no haya una herramienta directa para abrirlo.",
        &[p(
            "objetivo",
            Tipo::Texto,
            true,
            "lo que quiere el usuario, entero, con los nombres que dijo",
        )],
    ),
    fila(
        OTROS,
        Categoria::Abrir,
        "Cuando lo que pregunta de un plano, un modelo o un documento NO está en él, lo busca en los otros documentos del mismo chat (especificaciones, memorias, otros planos, en PDF, Word o texto): lee primero unos pocos y pregunta antes de mirar muchos. Da los trozos con su documento y página para citarlos.",
        &[
            p(
                "pregunta",
                Tipo::Texto,
                true,
                "lo que hay que encontrar, con sus palabras clave («resistencia del hormigón de la losa»)",
            ),
            p(
                "documento",
                Tipo::Texto,
                false,
                "el documento de delante, si no es el de la ventana",
            ),
            p(
                "chat",
                Tipo::Texto,
                false,
                "el chat donde mirar, si se sabe",
            ),
        ],
    ),
    fila(
        TRADUCIR,
        Categoria::Abrir,
        "Traduce lo que se ve ahora en la ventana de delante (la hoja del PDF, el documento, la página web o lo de la pantalla, aunque sea escaneado) a otro idioma, entero. Úsala para «tradúceme esta página», «translate this page». Solo una sección, un párrafo o lo que empieza a media página, no: eso es texto_acotado. Contesta con la traducción tal cual, sin repetirla ni resumirla.",
        &[p(
            "idioma",
            Tipo::Texto,
            false,
            "el idioma al que traducir («español», «inglés»); si no lo dice, el de su pedido",
        )],
    ),
    fila(
        DELEGAR,
        Categoria::Notas,
        "Pasa una tarea larga o compleja (un informe, comparar o revisar varios documentos, investigar, crear un documento) al asistente del chat «Asistente», que la hace en segundo plano con el modelo de Ajustes; su aviso dice cuándo acaba. Tú eres el compañero rápido: lo que tarda, delégalo y di que se está haciendo.",
        &[p(
            "tarea",
            Tipo::Texto,
            true,
            "lo que pidió el usuario, entero y con sus nombres",
        )],
    ),
    fila(
        ABRIR_DOCUMENTO,
        Categoria::Abrir,
        "Abre en su visor uno de los documentos que se acaban de encontrar (con mapa_de_la_app, buscar_en_otros_documentos o filtrar_contenido): «ábrelo», «el segundo», «ese PDF», «el último» o su nombre. Para uno que no se ha buscado, usa abrir_por_nombre.",
        &[p(
            "cual",
            Tipo::Texto,
            true,
            "cuál, como lo dijo el usuario («el segundo», «ese PDF», «ábrelo», su nombre)",
        )],
    ),
];

const CHAT_ABIERTO: &str = "el chat: su nombre; vacío o «este»: el abierto en la ventana del chat";
const MENSAJE: &str = "cuál: un trozo de su texto o su nombre; vacío o «el último»: el último";

/// **Lo de la app** (Android `9407ed83`).
pub const ACCIONES_DE_LA_APP: &[Accion] = &[
    fila(
        CREAR_CHAT,
        Categoria::Notas,
        "Crea un chat (proyecto) nuevo con ese nombre y lo abre. compartido=true: además compartido con otras personas (se abren sus personas para invitar; se pregunta antes).",
        &[
            p(
                "nombre",
                Tipo::Texto,
                true,
                "cómo se llama, tal cual lo dijo",
            ),
            p(
                "compartido",
                Tipo::SiNo,
                false,
                "compartido con otras personas",
            ),
            p(
                "abrir",
                Tipo::SiNo,
                false,
                "abrirlo al crearlo (sí de serie)",
            ),
        ],
    ),
    fila(
        RENOMBRAR_CHAT,
        Categoria::Notas,
        "Cambia el nombre de un chat (sin chat: el abierto).",
        &[
            p("chat", Tipo::Texto, false, CHAT_ABIERTO),
            p("nombre", Tipo::Texto, true, "el nombre nuevo"),
        ],
    ),
    fila(
        BORRAR_CHAT,
        Categoria::Notas,
        "Borra un chat entero con sus mensajes (va a la papelera, de donde se recupera en Sincronizar › Copias). Se pregunta antes.",
        &[p("chat", Tipo::Texto, false, CHAT_ABIERTO)],
    ),
    fila(
        COMPARTIR_CHAT,
        Categoria::Notas,
        "Comparte un chat con otras personas: abre sus personas en Sincronizar (el código y el QR para invitar). Se pregunta antes.",
        &[p("chat", Tipo::Texto, false, CHAT_ABIERTO)],
    ),
    fila(
        NOTA_EN_CHAT,
        Categoria::Notas,
        "Escribe una nota (o un enlace) en un chat, como si la escribiera el usuario. Sin chat: el abierto (o «Mensajes guardados»).",
        &[
            p("texto", Tipo::Texto, true, "lo que se escribe, tal cual"),
            p("chat", Tipo::Texto, false, CHAT_ABIERTO),
        ],
    ),
    fila(
        REENVIAR,
        Categoria::Notas,
        "Reenvía (copia) un mensaje, archivo, foto o lienzo de un chat a otro. Sin mensaje: el último. Si el destino es un chat compartido, se pregunta antes.",
        &[
            p("mensaje", Tipo::Texto, false, MENSAJE),
            p("desde", Tipo::Texto, false, CHAT_ABIERTO),
            p("destino", Tipo::Texto, true, "el chat al que va"),
        ],
    ),
    fila(
        MOVER,
        Categoria::Notas,
        "Mueve un mensaje a otro chat (lo copia allí y lo quita de aquí). Se pregunta antes.",
        &[
            p("mensaje", Tipo::Texto, false, MENSAJE),
            p("desde", Tipo::Texto, false, CHAT_ABIERTO),
            p("destino", Tipo::Texto, true, "el chat al que va"),
        ],
    ),
    fila(
        FIJAR,
        Categoria::Notas,
        "Fija un mensaje en su chat (sale en «Fijados»), o lo suelta con fijar=false.",
        &[
            p("mensaje", Tipo::Texto, false, MENSAJE),
            p("chat", Tipo::Texto, false, CHAT_ABIERTO),
            p(
                "fijar",
                Tipo::SiNo,
                false,
                "true fijar (de serie), false soltar",
            ),
        ],
    ),
    fila(
        COPIAR,
        Categoria::Notas,
        "Copia el texto de un mensaje (o lo pasado a texto de una nota de voz) al portapapeles.",
        &[
            p("mensaje", Tipo::Texto, false, MENSAJE),
            p("chat", Tipo::Texto, false, CHAT_ABIERTO),
        ],
    ),
    fila(
        BORRAR_MENSAJE,
        Categoria::Notas,
        "Borra un mensaje (o archivo, foto o nota de voz) de un chat. Se pregunta antes.",
        &[
            p("mensaje", Tipo::Texto, false, MENSAJE),
            p("chat", Tipo::Texto, false, CHAT_ABIERTO),
        ],
    ),
    fila(
        ANKI,
        Categoria::Lecciones,
        "Manda tarjetas a Anki (con Anki abierto y AnkiConnect, directas; si no, un fichero para «Archivo › Importar»): con «tarjetas» (una por línea, «pregunta :: respuesta»; prepáralas tú del texto o del documento) se guardan además como nota en el chat; con «mensaje», las de una nota que ya está.",
        &[
            p(
                "tarjetas",
                Tipo::Texto,
                false,
                "una por línea: «pregunta :: respuesta»",
            ),
            p("titulo", Tipo::Texto, false, "de qué son"),
            p("mensaje", Tipo::Texto, false, "o: la nota de la que salen"),
            p("chat", Tipo::Texto, false, CHAT_ABIERTO),
        ],
    ),
    fila(
        CONSULTAR_HORARIO,
        Categoria::Tareas,
        "Lee el horario de clases: la semana o un día («lunes», «hoy», «mañana»). Solo lee.",
        &[p("dia", Tipo::Texto, false, "el día; vacío: la semana")],
    ),
    fila(
        ANADIR_CLASE,
        Categoria::Tareas,
        "Añade una clase al horario (avisa como una llamada antes de empezar, como las demás).",
        &[
            p("asignatura", Tipo::Texto, true, "la asignatura"),
            p(
                "dias",
                Tipo::Texto,
                true,
                "qué días («lunes y miércoles», «de lunes a viernes»)",
            ),
            p(
                "inicio",
                Tipo::Texto,
                true,
                "hora de empezar («8:00», «14:30»)",
            ),
            p(
                "fin",
                Tipo::Texto,
                false,
                "hora de acabar (vacío: una hora después)",
            ),
            p("aula", Tipo::Texto, false, "el aula, si se dice"),
        ],
    ),
    fila(
        CAMBIAR_CLASE,
        Categoria::Tareas,
        "Cambia una clase del horario: a otros días, a otra hora o de aula (lo que no se dice se queda). Con dia, solo la de ese día.",
        &[
            p("asignatura", Tipo::Texto, true, "la asignatura"),
            p(
                "dia",
                Tipo::Texto,
                false,
                "solo la de este día; vacío: todas las suyas",
            ),
            p("nuevos_dias", Tipo::Texto, false, "los días nuevos"),
            p("inicio", Tipo::Texto, false, "hora nueva de empezar"),
            p("fin", Tipo::Texto, false, "hora nueva de acabar"),
            p("aula", Tipo::Texto, false, "aula nueva"),
        ],
    ),
    fila(
        QUITAR_CLASE,
        Categoria::Tareas,
        "Quita una clase del horario (solo la de un día, o todas las de esa asignatura). Se pregunta antes.",
        &[
            p("asignatura", Tipo::Texto, true, "la asignatura"),
            p(
                "dia",
                Tipo::Texto,
                false,
                "solo la de este día; vacío: todos",
            ),
        ],
    ),
    fila(
        ESTADO_CUENTA,
        Categoria::Movil,
        "Dice cómo está la cuenta de PinDesk: con quién entró, el plan y el cupo del asistente de hoy. Solo lee (nada secreto).",
        &[],
    ),
];

/// Si la herramienta es de esta tabla.
pub fn es_de_la_app(herramienta: &str) -> bool {
    ACCIONES_LA_APP
        .iter()
        .chain(ACCIONES_DE_LA_APP)
        .any(|a| a.herramienta == herramienta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_fila_es_de_la_app_solo_nube_y_con_nombre_unico() {
        let mut nombres: Vec<&str> = ACCIONES_LA_APP
            .iter()
            .chain(ACCIONES_DE_LA_APP)
            .map(|a| a.herramienta)
            .collect();
        nombres.sort();
        let n = nombres.len();
        nombres.dedup();
        assert_eq!(n, nombres.len());
        for a in ACCIONES_LA_APP.iter().chain(ACCIONES_DE_LA_APP) {
            assert_eq!(a.accion, LA_APP);
            assert!(
                crate::acciones::es_solo_nube(a.herramienta),
                "{}",
                a.herramienta
            );
            assert!(
                crate::acciones::por_nombre(a.herramienta).is_some(),
                "{}",
                a.herramienta
            );
            assert!(crate::manual::sitio_de(a.herramienta).is_some());
        }
        for m in DE_MANEJAR.iter().chain(DE_LOS_CHATS).chain(DEL_HORARIO) {
            assert!(es_de_la_app(m));
        }
        // Caso negativo: las del navegador no son de esta tabla.
        assert!(!es_de_la_app(crate::navegar::PULSAR));
    }
}
