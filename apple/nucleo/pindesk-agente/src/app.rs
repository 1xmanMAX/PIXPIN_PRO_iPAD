//! **El lado de la app**: lo que el agente lee de ella (archivos, chats,
//! ventanas, secciones de Ajustes, el catalogo) y lo que le pide que haga
//! ([`Peticion`]). En Windows lo pone `apps/pindesk/src/agente_global/app.rs`,
//! que lo hace todo por el canal de pedidos de siempre (en el hilo principal);
//! en las pruebas, una app de mentira.

use pindesk_frase::fechas::Momento;
use serde_json::Value;

/// Un archivo de los chats (un adjunto que esta en este equipo).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archivo {
    /// El nombre que se ve («Presupuesto obra.pdf»).
    pub nombre: String,
    /// La ruta de verdad en el disco.
    pub ruta: String,
    /// El chat donde esta: su id y su nombre.
    pub chat_id: String,
    pub chat: String,
    /// El mensaje que lo trae (para abrirlo como al tocar su burbuja).
    pub mensaje: String,
    /// Cuando llego (ms), para «el ultimo».
    pub cuando: i64,
}

impl Archivo {
    /// Su tipo en palabras de la gente: `pdf`, `excel`, `word`,
    /// `presentacion`, `plano`, `foto`, `audio`, `video` u `otro`.
    pub fn tipo(&self) -> &'static str {
        tipo_de(&self.nombre)
    }
}

/// El tipo de un nombre de fichero por su extension (ver [`Archivo::tipo`]).
pub fn tipo_de(nombre: &str) -> &'static str {
    match crate::texto::extension(nombre).as_str() {
        "pdf" => "pdf",
        "xlsx" | "xls" | "xlsm" | "csv" | "ods" => "excel",
        "docx" | "doc" | "odt" | "rtf" => "word",
        "pptx" | "ppt" | "odp" => "presentacion",
        "dwg" | "dxf" | "ifc" | "rvt" => "plano",
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "heic" => "foto",
        "m4a" | "mp3" | "wav" | "ogg" | "opus" => "audio",
        "mp4" | "mov" | "mkv" | "webm" => "video",
        "md" | "txt" => "nota",
        _ => "otro",
    }
}

/// Un chat (proyecto).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chat {
    pub id: String,
    pub nombre: String,
    /// La ultima vez que se movio (ms), para desempatar.
    pub cuando: i64,
}

/// Que es una ventana abierta de la app.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Clase {
    Chat,
    Lector,
    Lienzo,
    Nota,
    Ajustes,
    Otra,
}

/// Una ventana de la app abierta, de delante a atras.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ventana {
    pub id: i64,
    pub titulo: String,
    pub clase: Clase,
    /// El documento que ensena (un lector), su ruta.
    pub documento: Option<String>,
}

/// Una seccion de Ajustes: su nombre interno (`voz`) y su titulo en el
/// idioma de la app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seccion {
    pub id: String,
    pub titulo: String,
}

/// **Las pantallas que se abren por su nombre** (Android
/// `AccionesGlobales.ABRIR_PANTALLA`, con las del PC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pantalla {
    Chats,
    Guardados,
    Asistente,
    Tareas,
    Horario,
    Galeria,
    Lecciones,
    Timeline,
    Buscador,
    Sincronizar,
    Ajustes,
    /// «Grabar clase o reunión» (la grabadora del PC).
    Grabadora,
}

impl Pantalla {
    pub const TODAS: [Pantalla; 12] = [
        Pantalla::Chats,
        Pantalla::Guardados,
        Pantalla::Asistente,
        Pantalla::Tareas,
        Pantalla::Horario,
        Pantalla::Galeria,
        Pantalla::Lecciones,
        Pantalla::Timeline,
        Pantalla::Buscador,
        Pantalla::Sincronizar,
        Pantalla::Ajustes,
        Pantalla::Grabadora,
    ];

    /// Su nombre para el modelo (y en el esquema).
    pub fn nombre(self) -> &'static str {
        match self {
            Pantalla::Chats => "chats",
            Pantalla::Guardados => "guardados",
            Pantalla::Asistente => "asistente",
            Pantalla::Tareas => "tareas",
            Pantalla::Horario => "horario",
            Pantalla::Galeria => "galeria",
            Pantalla::Lecciones => "lecciones",
            Pantalla::Timeline => "timeline",
            Pantalla::Buscador => "buscador",
            Pantalla::Sincronizar => "sincronizar",
            Pantalla::Ajustes => "ajustes",
            Pantalla::Grabadora => "grabadora",
        }
    }

    pub fn de(nombre: &str) -> Option<Pantalla> {
        Pantalla::TODAS.into_iter().find(|p| p.nombre() == nombre)
    }

    /// La funcion del catalogo que la pide (sin ella no se abre).
    pub fn funcion(self) -> Option<&'static str> {
        use pindesk_licencia::funciones as f;
        match self {
            Pantalla::Chats | Pantalla::Guardados => Some(f::CHATS),
            Pantalla::Asistente => Some(f::ASISTENTE),
            Pantalla::Tareas => Some(f::TAREAS),
            Pantalla::Horario => Some(f::HORARIO),
            Pantalla::Galeria => Some(f::CAPTURAS),
            Pantalla::Lecciones => Some(f::LECCIONES),
            Pantalla::Sincronizar => Some(f::SINCRONIZAR),
            Pantalla::Grabadora => Some(f::GRABAR),
            Pantalla::Timeline | Pantalla::Buscador | Pantalla::Ajustes => None,
        }
    }

    /// **Como se dice** (llano, en español y en ingles).
    pub fn dichos(self) -> &'static [&'static str] {
        match self {
            Pantalla::Chats => &[
                "chats",
                "los chats",
                "lista de chats",
                "mis chats",
                "proyectos",
                "mis proyectos",
                "inicio",
                "chat list",
                "home",
                "projects",
            ],
            Pantalla::Guardados => &["guardados", "mensajes guardados", "saved messages", "saved"],
            Pantalla::Asistente => &[
                "asistente",
                "chat del asistente",
                "el asistente",
                "assistant",
                "the assistant",
            ],
            Pantalla::Tareas => &[
                "tareas",
                "mis tareas",
                "lista de tareas",
                "pendientes",
                "ventana de tareas",
                "tasks",
                "my tasks",
                "to do",
                "todo",
            ],
            Pantalla::Horario => &[
                "horario",
                "mi horario",
                "horario de clases",
                "agenda",
                "calendario",
                "schedule",
                "my schedule",
                "calendar",
                "timetable",
            ],
            Pantalla::Galeria => &[
                "galeria",
                "galeria de capturas",
                "capturas",
                "mis capturas",
                "gallery",
                "my gallery",
                "screenshots",
            ],
            Pantalla::Lecciones => &["lecciones", "mis lecciones", "lessons", "my lessons"],
            Pantalla::Timeline => &["timeline", "linea de tiempo", "mi timeline", "bitacora"],
            Pantalla::Buscador => &["buscador", "buscar", "busqueda", "search", "finder"],
            Pantalla::Sincronizar => &["sincronizar", "sincronizacion", "sync", "synchronization"],
            Pantalla::Ajustes => &[
                "ajustes",
                "configuracion",
                "preferencias",
                "opciones",
                "settings",
                "preferences",
                "options",
            ],
            Pantalla::Grabadora => &[
                "grabadora",
                "grabador",
                "grabar clase",
                "grabar reunion",
                "recorder",
            ],
        }
    }
}

/// **Lo que se le pide a la app.** Cada una lo hace la app de verdad (en
/// Windows, por el canal de pedidos, en su hilo principal) y contesta lo que
/// paso (`Ok`: la frase para el modelo; `Err`: el motivo, que se dice).
#[derive(Debug, Clone, PartialEq)]
pub enum Peticion {
    /// Abrir un archivo de un chat como al tocar su burbuja; con `pagina` o
    /// `buscar`, en el lector y alli.
    AbrirDocumento {
        archivo: Archivo,
        pagina: Option<u32>,
        buscar: Option<String>,
    },
    AbrirChat(Chat),
    AbrirPantalla(Pantalla),
    AbrirAjuste(Seccion),
    CerrarVentana(Ventana),
    TraerVentana(Ventana),
    /// **Abrir una web** en el navegador de PinDesk (o, sin el, en el de
    /// Windows): «abre ChatGPT» (Android `ee125307`). `nombre`: como se
    /// dice (el del asistente o el dominio).
    AbrirWeb {
        url: String,
        nombre: String,
    },
    /// **Una herramienta del asistente de siempre** por su nombre y sus
    /// argumentos (las tareas, las notas, los mensajes, las capturas…).
    /// `confirmado`: el agente ya pregunto y le dijeron que si.
    Herramienta {
        nombre: String,
        args: Value,
        confirmado: bool,
    },
}

/// **Lo que se ve delante**, para mirarlo con precision
/// ([`crate::vista_precisa`]): la foto de la ventana de delante ya reducida
/// al presupuesto del modelo (RGBA), lo que mide la ventana, donde caen en
/// ella las hojas del documento (si es un lector) y la clave con la que la
/// app guarda la foto entera para acercar de la pantalla.
#[derive(Debug, Clone, PartialEq)]
pub struct Mirada {
    pub rgba: Vec<u8>,
    pub ancho: u32,
    pub alto: u32,
    pub ventana: (u32, u32),
    pub titulo: String,
    pub encajes: Vec<crate::vista_precisa::Encaje>,
    pub clave: u64,
}

/// **Una zona que se quiere ver de cerca**: en pixeles de la ventana de la
/// captura `clave`, a `ancho` × `alto`; con `en_capa`, la hoja bajo ella y
/// la caja en sus unidades (para repintarla del documento).
#[derive(Debug, Clone, PartialEq)]
pub struct DeCerca {
    pub clave: u64,
    pub en_ventana: crate::vista_precisa::Caja,
    pub ancho: u32,
    pub alto: u32,
    pub en_capa: Option<(crate::vista_precisa::Encaje, crate::vista_precisa::Caja)>,
}

/// Una imagen hecha: sus bytes, su tipo, sus medidas y de donde salio.
#[derive(Debug, Clone, PartialEq)]
pub struct Imagen {
    pub bytes: Vec<u8>,
    pub mime: String,
    pub ancho: u32,
    pub alto: u32,
    /// «repintada del documento (página 3)», «de la pantalla»…
    pub fuente: String,
    /// La caja de la ventana que enseña de verdad (puede ser algo mas que
    /// la pedida, por los pixeles enteros).
    pub en_ventana: crate::vista_precisa::Caja,
}

/// **La app, vista por el agente.**
pub trait App {
    /// Si la funcion `f` del catalogo se puede usar ahora (en la completa,
    /// todas).
    fn ve(&self, f: &str) -> bool;
    /// «Dejar que el agente maneje la app» (`[agente] manejar`, de serie
    /// encendido).
    fn manejar(&self) -> bool;
    fn archivos(&self) -> Vec<Archivo>;
    fn chats(&self) -> Vec<Chat>;
    /// Las ventanas de la app de delante a atras (sin la pildora).
    fn ventanas(&self) -> Vec<Ventana>;
    fn secciones(&self) -> Vec<Seccion>;
    /// **El esquema de una herramienta del asistente** (sus parametros en
    /// JSON Schema), o `None` si en esta app no esta (o esta apagada).
    fn esquema(&self, herramienta: &str) -> Option<Value>;
    /// La hora local de ahora.
    fn ahora(&self) -> Momento;
    /// **Centra lo que señala el modelo en lo que hay dibujado**: `caja`, en
    /// pixeles de la foto `clave`; da la caja justa, sin girar, y lo que gira
    /// (radianes). `None`: como estaba.
    fn ajustar(&self, _clave: u64, _caja: crate::vista_precisa::Caja) -> Option<(crate::vista_precisa::Caja, f64)> {
        None
    }
    /// Como lo llama el usuario («Pepe»).
    fn nombre_del_agente(&self) -> Option<String> {
        None
    }
    /// **Lo que recuerda del usuario** de otras conversaciones, para las
    /// instrucciones. El mismo texto toda la conversacion.
    fn recuerdo(&self) -> String {
        String::new()
    }
    /// **Hace** lo pedido.
    fn hacer(&mut self, p: Peticion) -> Result<String, String>;
    /// **Fotografia la ventana de delante** reducida a lo que aprovecha el
    /// modelo (`p`). Una app sin pantalla no mira.
    fn mirar(&mut self, _p: crate::vista_precisa::Presupuesto) -> Result<Mirada, String> {
        Err("esta app no puede mirar la pantalla".into())
    }
    /// **Una zona de cerca**: repintada del documento si se puede, si no de
    /// la foto entera de la pantalla.
    fn de_cerca(&mut self, _z: &DeCerca) -> Result<Imagen, String> {
        Err("esta app no puede acercar".into())
    }
    /// **El texto de cada pagina** del documento `ruta` (para «búscame el
    /// ejercicio 3 del tema 4», Android `NavegacionDeEstudio`). Una app que
    /// no lee documentos, ninguno.
    fn paginas(&mut self, _ruta: &str) -> Result<Vec<String>, String> {
        Err("esta app no lee el texto de los documentos".into())
    }
    /// **Deja una imagen en un archivo temporal** para mandarla a un chat
    /// con lo guardado («guárdalo con la imagen», Android
    /// `AccionesDeEstudiar.escribir`): su ruta. Una app sin disco, ninguna.
    fn guardar_imagen(&mut self, _bytes: &[u8], _mime: &str) -> Result<String, String> {
        Err("esta app no guarda imagenes".into())
    }
    /// Una imagen RGBA en JPEG (sus bytes y su tipo).
    fn jpeg(&self, _rgba: &[u8], _ancho: u32, _alto: u32) -> Result<(Vec<u8>, String), String> {
        Err("esta app no codifica imagenes".into())
    }
    /// **Las herramientas de los conectores** (servidores MCP, Android
    /// `751dab1a`): las encendidas de cada uno, como acciones
    /// ([`crate::conectores::acciones::acciones`]). Una app sin conectores,
    /// ninguna.
    fn conectores(&self) -> Vec<crate::conectores::AccionDeConector> {
        Vec::new()
    }
    /// **Usa una herramienta de un conector** con su cliente MCP (y su
    /// credencial, que nunca pasa por aqui). El agente ya pregunto si hacia
    /// falta.
    fn usar_conector(
        &mut self,
        _a: &crate::conectores::AccionDeConector,
        _args: &Value,
    ) -> Result<crate::conectores::ResultadoMcp, crate::conectores::ErrorMcp> {
        Err(crate::conectores::ErrorMcp::m(
            "esta app no tiene conectores",
        ))
    }
}
