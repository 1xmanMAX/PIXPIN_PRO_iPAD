//! **Las acciones del agente** (Android `RegistroDeAcciones`, `AccionesGlobales`,
//! `AccionesDeLaApp`, `AccionesDelLector`…): UNA tabla con cada cosa que la
//! pildora sabe hacer, su esquema para el modelo, si pregunta antes, de que
//! funcion del catalogo depende y si hace falta «Dejar que el agente maneje
//! la app».
//!
//! Hay dos clases de filas:
//!
//! - **Las propias** ([`Accion::nativa`]): abrir un documento, un chat, una
//!   pantalla o una seccion de Ajustes, buscar, cerrar, ir a una pagina… El
//!   agente resuelve los nombres ([`crate::nombres`]) y le pide a la app una
//!   [`Peticion`](crate::app::Peticion) concreta.
//! - **Las del asistente de siempre**: las tareas, las notas, los chats y sus
//!   mensajes, el horario, Anki, las capturas, los pines, la voz, los PDF…
//!   Su esquema es el de la app ([`App::esquema`]) y las hace el mismo codigo
//!   que en el chat; aqui solo se dice cuando se ofrecen y que se pregunta.
//!
//! **Pocas por vuelta** (Android `herramientasDeLaVuelta`): las de
//! [`Accion::siempre`], las que vienen a cuento por sus [`Accion::claves`] y
//! `mas_acciones`, que trae las demas si el modelo las pide.

use pindesk_licencia::funciones as f;
use serde_json::{Value, json};

use crate::app::App;
use crate::texto::llano;

/// Una accion de la tabla.
#[derive(Debug, Clone, Copy)]
pub struct Accion {
    pub nombre: &'static str,
    /// Lo que se le dice al modelo (las del asistente traen el suyo).
    pub descripcion: &'static str,
    /// Su JSON Schema (las del asistente: vacio, el de la app).
    pub parametros: &'static str,
    pub funcion: Option<&'static str>,
    /// Si pide «Dejar que el agente maneje la app».
    pub manejar: bool,
    /// **Si pregunta antes**: la clave del texto de la pregunta.
    pub confirmar: Option<&'static str>,
    /// Si va en todas las vueltas.
    pub siempre: bool,
    /// Lo que la trae a la vuelta (raices llanas de lo pedido).
    pub claves: &'static [&'static str],
    pub nativa: bool,
}

const fn propia(
    nombre: &'static str,
    descripcion: &'static str,
    parametros: &'static str,
    funcion: Option<&'static str>,
) -> Accion {
    Accion {
        nombre,
        descripcion,
        parametros,
        funcion,
        manejar: false,
        confirmar: None,
        siempre: true,
        claves: &[],
        nativa: true,
    }
}

const fn del_asistente(
    nombre: &'static str,
    funcion: Option<&'static str>,
    claves: &'static [&'static str],
) -> Accion {
    Accion {
        nombre,
        descripcion: "",
        parametros: "",
        funcion,
        manejar: false,
        confirmar: None,
        siempre: false,
        claves,
        nativa: false,
    }
}

const fn siempre(mut a: Accion) -> Accion {
    a.siempre = true;
    a
}

const fn preguntando(clave: &'static str, mut a: Accion) -> Accion {
    a.confirmar = Some(clave);
    a
}

const fn manejando(mut a: Accion) -> Accion {
    a.manejar = true;
    a
}

/// Dibujar encima de lo que hay delante o en el lienzo.
pub const DIBUJAR: &str = "dibujar";
/// La memoria de largo plazo (`pindesk_ia::memoria`).
pub const MEMORIA: &str = "memoria";
// Los nombres de las propias.
pub const ABRIR_DOCUMENTO: &str = "abrir_documento";
pub const ABRIR_CHAT: &str = "abrir_chat";
pub const ABRIR_PANTALLA: &str = "abrir_pantalla";
pub const ABRIR_AJUSTE: &str = "abrir_ajuste";
pub const BUSCAR: &str = "buscar";
pub const ABRIR_ENCONTRADO: &str = "abrir_encontrado";
pub const CERRAR: &str = "cerrar_ventana";
pub const VENTANAS: &str = "ventanas_abiertas";
pub const IR_A_PAGINA: &str = "ir_a_pagina";
pub const TEMPORIZADOR: &str = "poner_temporizador";
/// «Abre ChatGPT»: un asistente web (o una direccion) en el navegador.
pub const ABRIR_WEB: &str = "abrir_web";
/// La que trae todas las demas a la vuelta siguiente.
pub const MAS_ACCIONES: &str = "mas_acciones";
/// «¿Ya lo hiciste?», «¿qué hiciste?» (Android `BitacoraDelAgente.LO_HECHO`).
pub const LO_HECHO: &str = "lo_que_hice";

/// **Las que solo leen**: si salen bien no cambian nada (no van a la
/// bitácora).
pub const SOLO_LEEN: &[&str] = &[
    BUSCAR,
    VENTANAS,
    VER_PANTALLA,
    ACERCAR,
    CUADRANTES,
    LO_HECHO,
    MAS_ACCIONES,
    "consultar_tareas",
    "consultar_horario",
    "leer_documento",
    "buscar_en_documento",
    "localizar_en_documento",
    "texto_acotado",
    "texto_con_estructura",
    "buscar_en_mis_cosas",
    "buscar_en_otros_documentos",
    "buscar_lecciones",
    "mapa_de_la_app",
    "arbol_de_la_pantalla",
    "estado_de_la_cuenta",
    "leer_excel",
    MEMORIA,
];

/// **Lo que no se ve en pantalla** (o cuyo resultado es lo que se queria
/// saber): tras ellas la respuesta del modelo se deja como esta (Android
/// `Planificador.NO_SE_VEN`, [`crate::respuesta_corta`]).
pub fn no_se_ve(accion: &str) -> bool {
    // Lo de los conectores: su resultado es lo que se queria saber (Android
    // `Planificador.noSeVe`).
    crate::conectores::es_de_conector(accion)
        || SOLO_LEEN.contains(&accion)
        || [
            TEMPORIZADOR,
            "delegar_al_chat",
            "traducir_pagina",
            "navegar_web",
            "transcribir_audio",
        ]
        .contains(&accion)
}
// Mirar con precision (Android `f581008e`, [`crate::vista_precisa`]).
pub const VER_PANTALLA: &str = "ver_pantalla";
pub const ACERCAR: &str = "acercar";
pub const CUADRANTES: &str = "acercar_cuadrantes";
pub const MARCAR: &str = "marcar_en_imagen";
/// Las de mirar: solo con un modelo que ve imagenes.
pub const DE_LA_VISTA: &[&str] = &[VER_PANTALLA, ACERCAR, CUADRANTES, MARCAR];

/// De que imagen son los pixeles (para el esquema).
macro_rules! desde {
    () => {
        r#""desde":{"type":"string","description":"de qué imagen son los píxeles: «captura» (la última de ver_pantalla, de serie) o «zona:Z1» (una de acercar)"}"#
    };
}
/// Donde (para el esquema): pixeles, circulo o celda.
macro_rules! donde {
    () => {
        r#""x":{"type":"number","description":"izquierda, en px de esa imagen"},"y":{"type":"number","description":"arriba, en px"},"ancho":{"type":"number","description":"ancho en px"},"alto":{"type":"number","description":"alto en px"},"cx":{"type":"number","description":"centro x, en px"},"cy":{"type":"number","description":"centro y, en px"},"radio":{"type":"number","description":"radio en px"},"celda":{"type":"string","description":"una celda o un rango de la rejilla: «C7», «B2:D4»"}"#
    };
}

#[cfg(test)]
const PANTALLAS: &str = r#"["chats","guardados","asistente","tareas","horario","galeria","lecciones","timeline","buscador","sincronizar","ajustes","grabadora"]"#;

/// **La tabla.**
pub const ACCIONES: &[Accion] = &[
    // --- Mirar con precision (Android `f581008e`): solo si el modelo ve.
    propia(
        VER_PANTALLA,
        "Mira la ventana que el usuario tiene delante: te llega su captura a la medida de lo que ves, con su sistema de coordenadas (píxeles, 0,0 arriba a la izquierda) y, en un PDF, dónde cae cada página. Con rejilla=true lleva encima columnas con letras y filas con números para decir «C7».",
        r#"{"type":"object","properties":{"rejilla":{"type":"boolean","description":"pintar la rejilla de letras y números encima"}}}"#,
        None,
    ),
    propia(
        ACERCAR,
        "Mira de cerca, a alta resolución, una zona de la captura de ver_pantalla (o de una zona ya acercada): algo pequeño (una pegatina, una etiqueta, un símbolo, un texto diminuto, un detalle de una foto). Dila con píxeles de esa imagen (x, y, ancho, alto; o cx, cy, radio), con una celda de la rejilla (C7, B2:D4) o con un punto y un aumento (2, 3 o 4). En un PDF se repinta de la hoja. Da su id (Z1…) para acercar más o marcar.",
        concat!(
            r#"{"type":"object","properties":{"#,
            desde!(),
            ",",
            donde!(),
            r#","aumento":{"type":"number","description":"con solo un punto: cuánto acercar (2, 3 o 4)"}}}"#
        ),
        None,
    ),
    propia(
        CUADRANTES,
        "Mira de cerca los cuatro cuartos de la captura (o de una zona) a la vez, a alta resolución: para buscar algo pequeño que no se distingue antes de decir que no está. Da cuatro zonas (Z…) para acercar más o marcar.",
        concat!(r#"{"type":"object","properties":{"#, desde!(), "}}"),
        None,
    ),
    propia(
        MARCAR,
        "Marca en la capa de anotaciones del documento algo que ves en la captura de ver_pantalla o en una zona de acercar, por sus píxeles en esa imagen: un círculo, un recuadro, un resaltado, una flecha o una nota. Para lo visual (una foto, una pegatina, un símbolo, un dibujo); para un texto, mejor localizar_en_documento y anotar_documento. Queda guardado con lo anotado.",
        concat!(
            r#"{"type":"object","properties":{"forma":{"type":"string","enum":["circulo","rectangulo","resaltar","flecha","nota"],"description":"qué dibujar"},"#,
            desde!(),
            ",",
            donde!(),
            r##","x2":{"type":"number","description":"flecha: x de la punta, en px"},"y2":{"type":"number","description":"flecha: y de la punta, en px"},"texto":{"type":"string","description":"un rótulo corto (en una nota, lo que dice)"},"color":{"type":"string","description":"#rrggbb (opcional)"}},"required":["forma"]}"##
        ),
        Some(f::VISORES),
    ),
    // --- Abrir, buscar y cerrar (Android `AccionesGlobales`).
    propia(
        ABRIR_DOCUMENTO,
        "Abre un archivo de los chats (PDF, Word, Excel, plano, foto…) por su nombre tal como lo dice el usuario, sin la ruta: «el PDF Presupuesto», «el plano del primer piso». Con pagina o buscar, lo abre en esa página o buscando ese texto. Si hay varios que encajan te dice cuáles: pregúntale cuál.",
        r#"{"type":"object","properties":{"nombre":{"type":"string","description":"el nombre o lo que trata, como lo dijo"},"tipo":{"type":"string","enum":["pdf","excel","word","presentacion","plano","foto","audio","video"],"description":"si dice el tipo"},"pagina":{"type":"integer","description":"página, desde 1"},"buscar":{"type":"string","description":"texto que buscar dentro"}},"required":["nombre"]}"#,
        // Abrir un documento es de los visores (Android `Disponible.VISORES`).
        Some(f::VISORES),
    ),
    propia(
        ABRIR_CHAT,
        "Abre un chat (proyecto) por su nombre, o «Mensajes guardados».",
        r#"{"type":"object","properties":{"nombre":{"type":"string","description":"el nombre del chat, como lo dijo"}},"required":["nombre"]}"#,
        Some(f::CHATS),
    ),
    propia(
        ABRIR_PANTALLA,
        "Abre una pantalla de PinDesk: la lista de chats, Mensajes guardados, el chat del asistente, Tareas, el horario, la galería de capturas, las lecciones, el timeline, el buscador, Sincronizar, Ajustes o la grabadora de clases.",
        concat!(
            r#"{"type":"object","properties":{"pantalla":{"type":"string","enum":"#,
            r#"["chats","guardados","asistente","tareas","horario","galeria","lecciones","timeline","buscador","sincronizar","ajustes","grabadora"]"#,
            r#"}},"required":["pantalla"]}"#
        ),
        None,
    ),
    propia(
        ABRIR_AJUSTE,
        "Abre Ajustes en una sección: general, cuenta, captura, pinear, tareas, lienzo, voz, asistente, atajos, sincro, apps, integraciones, apariencia o avanzado.",
        r#"{"type":"object","properties":{"seccion":{"type":"string","description":"la sección, como la dijo («voz», «la cuenta»)"}},"required":["seccion"]}"#,
        None,
    ),
    propia(
        BUSCAR,
        "Busca por su nombre en los archivos y los chats del usuario y da la lista numerada (luego «el segundo» se abre con abrir_encontrado). Para buscar dentro del texto de sus documentos usa buscar_en_mis_cosas.",
        r#"{"type":"object","properties":{"consulta":{"type":"string","description":"lo que buscar"},"tipo":{"type":"string","enum":["pdf","excel","word","presentacion","plano","foto","audio","video"]}},"required":["consulta"]}"#,
        Some(f::CHATS),
    ),
    propia(
        ABRIR_ENCONTRADO,
        "Abre uno de lo último encontrado (buscar): «el segundo», «ese», «el último» o su nombre.",
        r#"{"type":"object","properties":{"cual":{"type":"string","description":"cuál, como lo dijo"}},"required":["cual"]}"#,
        None,
    ),
    propia(
        CERRAR,
        "Cierra una ventana de PinDesk: la de delante, o la que diga (el lector, Ajustes, el chat, el nombre del documento).",
        r#"{"type":"object","properties":{"cual":{"type":"string","description":"cuál; vacío: la de delante"}}}"#,
        None,
    ),
    propia(
        VENTANAS,
        "Dice qué ventanas de PinDesk hay abiertas, de delante a atrás, y qué documento enseña cada lector. Solo lee.",
        r#"{"type":"object","properties":{}}"#,
        None,
    ),
    propia(
        IR_A_PAGINA,
        "Lleva el documento abierto delante (o el que diga) a una página o a un texto.",
        r#"{"type":"object","properties":{"pagina":{"type":"integer","description":"página, desde 1"},"buscar":{"type":"string","description":"texto que buscar"},"documento":{"type":"string","description":"cuál, si no es el de delante"}}}"#,
        Some(f::VISORES),
    ),
    propia(
        LO_HECHO,
        "Dice la verdad de lo que hiciste en esta sesión (qué pidió, qué se hizo, si salió bien, cuándo y dónde): para «¿ya lo hiciste?», «¿lo pusiste?», «¿qué hiciste?». Solo lee.",
        r#"{"type":"object","properties":{"que":{"type":"string","enum":["ultimo","todo"],"description":"ultimo: lo del último pedido; todo: lo último hecho"},"idioma":{"type":"string","enum":["es","en"],"description":"el del usuario"}}}"#,
        None,
    ),
    propia(
        TEMPORIZADOR,
        "Pone un aviso dentro de un rato («un temporizador de 10 minutos»): una tarea con su hora, que avisa.",
        r#"{"type":"object","properties":{"minutos":{"type":"integer"},"motivo":{"type":"string","description":"de qué es, si lo dice"}},"required":["minutos"]}"#,
        Some(f::TAREAS),
    ),
    // --- Los asistentes web (Android `ee125307`): «abre ChatGPT».
    Accion {
        siempre: false,
        claves: &[
            "web",
            "navegador",
            "pagina",
            "chatgpt",
            "chat gpt",
            "deepseek",
            "qwen",
            "claude",
            "gemini",
            "perplexity",
            "copilot",
            "grok",
            "mistral",
            "le chat",
            "http",
            "www",
            ".com",
        ],
        ..propia(
            ABRIR_WEB,
            "Abre una web en el navegador de PinDesk: un asistente web por su nombre (ChatGPT, DeepSeek, Qwen, Claude, Gemini, Perplexity, Copilot, Grok, Le Chat) o una dirección. Para «abre ChatGPT», «entra en DeepSeek», «abre la web de Qwen».",
            r#"{"type":"object","properties":{"sitio":{"type":"string","description":"el nombre del asistente (ChatGPT…) o la dirección (ejemplo.com)"}},"required":["sitio"]}"#,
            None,
        )
    },
    // --- Para estudiar (Android `AccionesDeEstudiar`, `NavegacionDeEstudio`,
    // 0.280-0.282): siempre a mano.
    propia(
        crate::estudio::navegacion::IR,
        "Lleva a un sitio del documento abierto delante dicho como lo dice un estudiante: «el ejercicio 3 del tema 4», «el problema 2.5», «el capítulo 3» o «donde habla de momentos flectores». Busca en el documento y salta a esa página.",
        r#"{"type":"object","properties":{"que":{"type":"string","description":"lo que busca, tal como lo dijo (p. ej. «ejercicio 3 del tema 4» o «momentos flectores»)"}},"required":["que"]}"#,
        Some(f::VISORES),
    ),
    propia(
        crate::estudio::intenciones::GUARDAR,
        "Guarda algo en «Mensajes guardados» o en un chat, o se lo manda a un chat («guárdalo», «guárdalo en el chat de Física», «mándale esto a Ana»). Sin texto guarda tu última respuesta tal cual. Si es algo nuevo que te pide hacer y guardar a la vez (la explicación, unas preguntas de repaso), escríbelo entero en texto. con_imagen guarda también la página o la zona que se miró (a un chat compartido se pregunta antes).",
        r#"{"type":"object","properties":{"texto":{"type":"string","description":"lo que se guarda, entero y bien escrito (vacío: tu última respuesta)"},"chat":{"type":"string","description":"dónde: vacío o «guardados» = Mensajes guardados; «este» = el chat abierto; si no, el nombre del chat como lo dijo"},"titulo":{"type":"string","description":"un título corto (el tema), si ayuda"},"con_imagen":{"type":"boolean","description":"guardar también la imagen o la zona que se miró (de serie, sí si era una zona marcada)"}}}"#,
        Some(f::CHATS),
    ),
    propia(
        crate::estudio::intenciones::APUNTAR,
        "Apunta algo en las notas de una asignatura o curso («apunta esto en mis notas de Cálculo»): va a su chat, o al chat «Asignaturas» con su nombre delante. Sin texto, tu última respuesta.",
        r#"{"type":"object","properties":{"asignatura":{"type":"string","description":"la asignatura o el curso, como lo dijo"},"texto":{"type":"string","description":"lo que se apunta (vacío: tu última respuesta)"},"con_imagen":{"type":"boolean","description":"también la imagen o la zona que se miró"}},"required":["asignatura"]}"#,
        Some(f::CHATS),
    ),
    // --- Tareas, notas y lienzos (las del asistente del chat).
    siempre(del_asistente("anadir_tarea", Some(f::TAREAS), &[])),
    del_asistente("anadir_tareas", Some(f::TAREAS), &["tareas", "lista"]),
    siempre(del_asistente("marcar_tarea", Some(f::TAREAS), &[])),
    del_asistente(
        "editar_tarea",
        Some(f::TAREAS),
        &["tarea", "cambia", "edita"],
    ),
    del_asistente("mover_tarea", Some(f::TAREAS), &["tarea", "mueve", "pasa"]),
    del_asistente("lista_nueva", Some(f::TAREAS), &["lista"]),
    siempre(del_asistente("consultar_tareas", Some(f::TAREAS), &[])),
    preguntando(
        "agente-preg-quitar-tarea",
        del_asistente(
            "quitar_tarea",
            Some(f::TAREAS),
            &["quita", "borra", "elimina", "tarea"],
        ),
    ),
    preguntando(
        "agente-preg-borrar-lista",
        del_asistente(
            "borrar_lista",
            Some(f::TAREAS),
            &["borra", "elimina", "lista"],
        ),
    ),
    siempre(del_asistente("nota_nueva", Some(f::CHATS), &[])),
    del_asistente(
        "lienzo_nuevo",
        Some(f::LIENZO),
        &["lienzo", "pizarra", "canvas"],
    ),
    del_asistente(
        "escribir_en_chat",
        Some(f::CHATS),
        &["guarda", "escribe", "apunta"],
    ),
    // --- Los chats y sus mensajes (Android `AccionesDeLaApp`).
    del_asistente("crear_chat", Some(f::CHATS), &["chat", "proyecto"]),
    del_asistente(
        "renombrar_chat",
        Some(f::CHATS),
        &["renombr", "nombre", "rename"],
    ),
    preguntando(
        "agente-preg-borrar-chat",
        del_asistente(
            "borrar_chat",
            Some(f::CHATS),
            &["borra", "elimina", "delete", "chat"],
        ),
    ),
    preguntando(
        "agente-preg-compartir-chat",
        del_asistente(
            "compartir_chat",
            Some(f::CHATS),
            &["compart", "invita", "share"],
        ),
    ),
    del_asistente(
        "nota_en_chat",
        Some(f::CHATS),
        &["escribe", "manda", "envia", "mensaje", "send"],
    ),
    preguntando(
        "agente-preg-reenviar",
        del_asistente(
            "reenviar_mensaje",
            Some(f::CHATS),
            &["reenvi", "forward", "manda"],
        ),
    ),
    preguntando(
        "agente-preg-mover-mensaje",
        del_asistente(
            "mover_mensaje",
            Some(f::CHATS),
            &["mueve", "mover", "pasa", "move"],
        ),
    ),
    del_asistente("fijar_mensaje", Some(f::CHATS), &["fija", "ancla", "pin"]),
    del_asistente("copiar_mensaje", Some(f::CHATS), &["copia", "copy"]),
    preguntando(
        "agente-preg-borrar-mensaje",
        del_asistente(
            "borrar_mensaje",
            Some(f::CHATS),
            &["borra", "elimina", "delete", "mensaje"],
        ),
    ),
    del_asistente(
        "filtrar_contenido",
        Some(f::CHATS),
        &["filtra", "solo los", "solo las", "ensename", "muestrame"],
    ),
    del_asistente(
        "buscar_en_mis_cosas",
        Some(f::CHATS),
        &[
            "que dice", "dice", "segun", "donde", "busca", "mande", "envie",
        ],
    ),
    del_asistente(
        "tarjetas_anki",
        Some(f::ANKI),
        &["anki", "tarjeta", "flashcard"],
    ),
    // --- El horario (Android `HorarioDelAgente`).
    del_asistente(
        "consultar_horario",
        Some(f::HORARIO),
        &["horario", "clase", "clases", "schedule"],
    ),
    del_asistente("anadir_clase", Some(f::HORARIO), &["clase", "horario"]),
    del_asistente("cambiar_clase", Some(f::HORARIO), &["clase", "horario"]),
    preguntando(
        "agente-preg-quitar-clase",
        del_asistente("quitar_clase", Some(f::HORARIO), &["clase", "horario"]),
    ),
    // --- Capturas, pines y grabar.
    del_asistente(
        "capturar_pantalla",
        Some(f::CAPTURAS),
        &["captura", "pantallazo", "screenshot"],
    ),
    del_asistente(
        "capturar_con_modo",
        Some(f::CAPTURAS),
        &["captura", "texto", "scroll", "larga"],
    ),
    preguntando(
        "agente-preg-borrar-captura",
        del_asistente(
            "borrar_captura",
            Some(f::CAPTURAS),
            &["borra", "captura", "papelera"],
        ),
    ),
    del_asistente(
        "conservar_captura",
        Some(f::CAPTURAS),
        &["conserva", "guarda", "captura"],
    ),
    del_asistente(
        "pinear_ultima_captura",
        Some(f::PINES),
        &["pin", "pinea", "fija"],
    ),
    del_asistente("pinear_fichero", Some(f::PINES), &["pin", "pinea"]),
    del_asistente(
        "manejar_pines",
        Some(f::PINES),
        &["pines", "oculta", "esconde", "devuelve"],
    ),
    preguntando(
        "agente-preg-cerrar-pines",
        del_asistente(
            "cerrar_pines",
            Some(f::PINES),
            &["pines", "cierra", "quita"],
        ),
    ),
    del_asistente(
        "copiar_imagen",
        Some(f::CHATS),
        &["copia", "imagen", "foto"],
    ),
    del_asistente(
        "grabar_pantalla",
        Some(f::GRABAR),
        &["graba", "gif", "video"],
    ),
    del_asistente(
        "grabar_voz",
        Some(f::GRABAR),
        &["graba", "nota de voz", "audio", "microfono", "record"],
    ),
    del_asistente(
        "transcribir_audio",
        Some(f::GRABAR),
        &["transcrib", "pasa a texto", "texto"],
    ),
    del_asistente(
        "reproducir_audio",
        Some(f::CHATS),
        &["reproduc", "escucha", "suena", "play"],
    ),
    del_asistente(
        "leer_en_voz_alta",
        None,
        &["voz alta", "leeme", "lee", "read"],
    ),
    del_asistente("parar_lectura", None, &["para", "calla", "deja de", "stop"]),
    // --- Lecciones, timeline, movil y cuenta.
    del_asistente("leccion_nueva", Some(f::LECCIONES), &["leccion", "lesson"]),
    del_asistente(
        "buscar_lecciones",
        Some(f::LECCIONES),
        &["leccion", "lesson"],
    ),
    del_asistente("apuntar_en_timeline", None, &["timeline", "bitacora"]),
    del_asistente(
        "sincronizar_movil",
        Some(f::SINCRONIZAR),
        &["sincroniz", "sync", "movil", "celular"],
    ),
    preguntando(
        "agente-preg-enviar-movil",
        del_asistente(
            "enviar_al_movil",
            Some(f::SINCRONIZAR),
            &["movil", "celular", "telefono", "phone"],
        ),
    ),
    del_asistente(
        "estado_de_la_cuenta",
        Some(f::CUENTA),
        &["cuenta", "plan", "cupo", "account", "licencia"],
    ),
    // --- Los documentos y el lector (Android `AccionesDelLector`,
    // `AccionesDeLocalizar`, `AccionesDeLaCapa`).
    del_asistente(
        "leer_documento",
        Some(f::VISORES),
        &["lee", "resume", "dice", "read", "summar"],
    ),
    del_asistente("leer_excel", Some(f::VISORES), &["excel", "hoja", "tabla"]),
    del_asistente(
        "buscar_en_documento",
        Some(f::VISORES),
        &["busca", "donde", "find"],
    ),
    del_asistente(
        "localizar_en_documento",
        Some(f::VISORES),
        &["donde", "localiza", "senala", "marca"],
    ),
    // Solo un trozo (Android 0.241, `AccionesDeSecciones`): una seccion, lo
    // que empieza a media pagina, el parrafo N.
    del_asistente(
        "texto_acotado",
        Some(f::VISORES),
        &[
            "seccion",
            "apartado",
            "capitulo",
            "parrafo",
            "mitad",
            "section",
            "paragraph",
            "chapter",
            "half",
        ],
    ),
    del_asistente(
        "texto_con_estructura",
        Some(f::VISORES),
        &["estructura", "titulos", "indice", "seccion", "section"],
    ),
    del_asistente(
        "anotar_documento",
        Some(f::VISORES),
        &[
            "anota",
            "subraya",
            "resalta",
            "marca",
            "encierra",
            "highlight",
        ],
    ),
    del_asistente(
        "exportar_documento",
        Some(f::EXPORTAR),
        &["exporta", "convierte", "export"],
    ),
    del_asistente(
        "comprimir_pdf",
        Some(f::VISORES),
        &["comprim", "aligera", "reduce", "compress"],
    ),
    del_asistente(
        "buscar_en_otros_documentos",
        Some(f::VISORES),
        &["otros documentos", "otro documento"],
    ),
    siempre(del_asistente(DIBUJAR, Some(f::ASISTENTE), &[])),
    siempre(del_asistente(MEMORIA, Some(f::ASISTENTE), &[])),
    // --- Moverse por lo que hay delante (iPhone y iPad): pasar pagina, subir,
    // acercar, atras, dia y noche.
    manejando(del_asistente(
        "manejar_app",
        None,
        &[
            "pagina", "siguiente", "anterior", "atras", "vuelve", "sube", "baja", "acerca", "aleja", "zoom", "oscuro", "claro",
            "noche", "dia", "next", "previous", "back", "scroll", "dark", "light",
        ],
    )),
    // --- La app legible y manejable (Android `legible/`).
    manejando(del_asistente(
        "arbol_de_la_pantalla",
        None,
        &["pantalla", "que hay", "ves", "abierto"],
    )),
    manejando(del_asistente(
        "pulsar_elemento",
        None,
        &["pulsa", "toca", "haz clic", "click"],
    )),
    manejando(del_asistente(
        "ir_en_la_app",
        None,
        &["donde esta", "llevame", "ve a", "go to"],
    )),
    del_asistente("mapa_de_la_app", None, &["donde", "mapa", "que hay"]),
    // --- Traducir, delegar al chat y navegar.
    del_asistente(
        "traducir_pagina",
        Some(f::ASISTENTE),
        &["traduc", "translate"],
    ),
    siempre(del_asistente("delegar_al_chat", Some(f::ASISTENTE), &[])),
    del_asistente(
        "navegar_web",
        None,
        &[
            "internet",
            "web",
            "navega",
            "pagina",
            "busca en google",
            "online",
        ],
    ),
];

/// La fila de `nombre`.
pub fn por_nombre(nombre: &str) -> Option<&'static Accion> {
    ACCIONES.iter().find(|a| a.nombre == nombre)
}

/// **Por que no se puede ahora.**
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bloqueo {
    /// La funcion del catalogo no esta en esta edicion (o es de Pro).
    Funcion(&'static str),
    /// «Dejar que el agente maneje la app» esta apagado.
    Manejar,
    /// La app no tiene esa herramienta (apagada en Ajustes: el navegador).
    SinHerramienta,
}

/// Si `a` se puede hacer ahora en `app`.
pub fn disponible(a: &Accion, app: &dyn App) -> Result<(), Bloqueo> {
    if let Some(fun) = a.funcion
        && !app.ve(fun)
    {
        return Err(Bloqueo::Funcion(fun));
    }
    if a.manejar && !app.manejar() {
        return Err(Bloqueo::Manejar);
    }
    if !a.nativa && app.esquema(a.nombre).is_none() {
        return Err(Bloqueo::SinHerramienta);
    }
    Ok(())
}

/// Una herramienta para el modelo.
#[derive(Debug, Clone, PartialEq)]
pub struct Herramienta {
    pub nombre: String,
    pub descripcion: String,
    pub parametros: Value,
}

/// La herramienta de una fila (`None` si no se puede ahora).
pub fn herramienta(a: &Accion, app: &dyn App) -> Option<Herramienta> {
    disponible(a, app).ok()?;
    if a.nativa {
        let mut parametros: Value =
            serde_json::from_str(a.parametros).unwrap_or_else(|_| json!({"type": "object"}));
        // Las pantallas, solo las de esta edicion.
        if a.nombre == ABRIR_PANTALLA {
            let visibles: Vec<&str> = crate::app::Pantalla::TODAS
                .into_iter()
                .filter(|p| p.funcion().is_none_or(|f| app.ve(f)))
                .map(crate::app::Pantalla::nombre)
                .collect();
            parametros["properties"]["pantalla"]["enum"] = json!(visibles);
        }
        return Some(Herramienta {
            nombre: a.nombre.into(),
            descripcion: a.descripcion.into(),
            parametros,
        });
    }
    let e = app.esquema(a.nombre)?;
    // La app da {descripcion, parametros}; o solo el esquema.
    let (descripcion, parametros) = match (e.get("descripcion"), e.get("parametros")) {
        (Some(d), Some(p)) => (d.as_str().unwrap_or_default().to_string(), p.clone()),
        _ => (String::new(), e),
    };
    Some(Herramienta {
        nombre: a.nombre.into(),
        descripcion,
        parametros,
    })
}

/// Las que van siempre al hablar, ademas de las de [`Accion::siempre`].
const AL_HABLAR: &[&str] = &[
    "manejar_app",
    "leer_documento",
    "texto_acotado",
    "buscar_en_documento",
    "buscar_en_mis_cosas",
    "consultar_horario",
    "editar_tarea",
    "quitar_tarea",
    "nota_en_chat",
    "anotar_documento",
    "leer_en_voz_alta",
];

/// **Las de un turno hablado**: las mismas diga lo que diga (si cambiaran, la
/// nube tendria que volver a leer las instrucciones enteras y tardaria mas).
pub fn hablando(app: &dyn App, todas: bool) -> Vec<Herramienta> {
    if todas {
        return de_la_vuelta(app, "", true);
    }
    de_la_vuelta_con(app, |a| a.siempre || AL_HABLAR.contains(&a.nombre), false)
}

/// **Las de esta vuelta** para `pedido`: las de siempre, las que vienen a
/// cuento y, si quedan fuera, `mas_acciones`. Con `todas`, todas.
pub fn de_la_vuelta(app: &dyn App, pedido: &str, todas: bool) -> Vec<Herramienta> {
    let q = llano(pedido);
    let viene = |a: &Accion| {
        a.siempre
            || todas
            || a.claves.iter().any(|c| {
                if c.contains(' ') {
                    q.contains(c)
                } else {
                    q.split(' ').any(|w| w.starts_with(c))
                }
            })
    };
    de_la_vuelta_con(app, viene, todas)
}

fn de_la_vuelta_con(app: &dyn App, viene: impl Fn(&Accion) -> bool, todas: bool) -> Vec<Herramienta> {
    let mut v = Vec::new();
    let mut fuera = Vec::new();
    for a in ACCIONES {
        let Some(h) = herramienta(a, app) else {
            continue;
        };
        if viene(a) {
            v.push(h);
        } else {
            fuera.push(a.nombre);
        }
    }
    // **Los conectores** (Android `751dab1a`): sus herramientas encendidas;
    // con mas de `MAX_A_LA_VISTA`, detras de «mas_acciones».
    let mut fuera: Vec<String> = fuera.into_iter().map(str::to_string).collect();
    if app.ve(crate::conectores::acciones::FUNCION) {
        let de_conectores = app.conectores();
        if !todas && de_conectores.len() > crate::conectores::acciones::MAX_A_LA_VISTA {
            let mut nombres: Vec<String> =
                de_conectores.iter().map(|a| a.conector.clone()).collect();
            nombres.dedup();
            fuera.push(format!(
                "las {} de los conectores (mcp_…: {})",
                de_conectores.len(),
                nombres.join(", ")
            ));
        } else {
            v.extend(de_conectores.iter().map(|a| a.para_el_modelo()));
        }
    }
    if !fuera.is_empty() {
        v.push(Herramienta {
            nombre: MAS_ACCIONES.into(),
            descripcion: format!(
                "Hay más acciones que no te di para ir más rápido: {}. Si te hace falta alguna, llama a esta (sin nada) y en la vuelta siguiente las tendrás todas.",
                fuera.join(", ")
            ),
            parametros: json!({"type": "object", "properties": {}}),
        });
    }
    v
}

/// **Lo que esta apagado y por que**, para el modelo: que no lo intente y
/// diga que encender.
pub fn apagadas(app: &dyn App) -> Vec<(&'static str, Bloqueo)> {
    ACCIONES
        .iter()
        .filter_map(|a| match disponible(a, app) {
            Err(b @ (Bloqueo::Funcion(_) | Bloqueo::Manejar)) => Some((a.nombre, b)),
            _ => None,
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_nombres_no_se_repiten_y_los_esquemas_se_leen() {
        let mut vistos = std::collections::HashSet::new();
        for a in ACCIONES {
            assert!(vistos.insert(a.nombre), "repetida: {}", a.nombre);
            if a.nativa {
                let v: Value = serde_json::from_str(a.parametros)
                    .unwrap_or_else(|e| panic!("{}: {e}", a.nombre));
                assert_eq!(v["type"], "object", "{}", a.nombre);
            }
        }
        let v: Value = serde_json::from_str(PANTALLAS).unwrap();
        assert_eq!(
            v.as_array().unwrap().len(),
            crate::app::Pantalla::TODAS.len()
        );
    }

    #[test]
    fn lo_que_borra_manda_o_comparte_pregunta() {
        for n in [
            "borrar_chat",
            "borrar_mensaje",
            "compartir_chat",
            "reenviar_mensaje",
            "mover_mensaje",
            "quitar_tarea",
            "borrar_lista",
            "quitar_clase",
            "cerrar_pines",
            "enviar_al_movil",
            "borrar_captura",
        ] {
            assert!(por_nombre(n).unwrap().confirmar.is_some(), "{n}");
        }
        assert!(por_nombre(ABRIR_DOCUMENTO).unwrap().confirmar.is_none());
    }
}
