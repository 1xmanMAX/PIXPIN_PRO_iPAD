//! **Lo que entra** (`DatosDelSistema.kt`): chats, mensajes y tareas tal
//! como los ve la app, sin nada de la interfaz. El adaptador de la app los
//! rellena con su almacen de mensajes; asi todo lo demas se prueba aqui.

use crate::fecha::{Dia, Instante};
use crate::modelo::IdBase;

use super::clasificador::TipoDelInbox;

/// Las colecciones del sistema y su id (`sistema:<nombre>`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum BaseDelSistema {
    Chats,
    Mensajes,
    Tareas,
    Archivos,
    Fotos,
    Lienzos,
    Grabaciones,
    /// El Inbox de la Mesa v3: lo de los chats con archivo o enlace.
    Inbox,
}

impl BaseDelSistema {
    pub const TODAS: [BaseDelSistema; 8] = [
        BaseDelSistema::Chats,
        BaseDelSistema::Mensajes,
        BaseDelSistema::Tareas,
        BaseDelSistema::Archivos,
        BaseDelSistema::Fotos,
        BaseDelSistema::Lienzos,
        BaseDelSistema::Grabaciones,
        BaseDelSistema::Inbox,
    ];

    pub fn nombre(self) -> &'static str {
        match self {
            BaseDelSistema::Chats => "chats",
            BaseDelSistema::Mensajes => "mensajes",
            BaseDelSistema::Tareas => "tareas",
            BaseDelSistema::Archivos => "archivos",
            BaseDelSistema::Fotos => "fotos",
            BaseDelSistema::Lienzos => "lienzos",
            BaseDelSistema::Grabaciones => "grabaciones",
            BaseDelSistema::Inbox => "inbox",
        }
    }

    pub fn icono(self) -> &'static str {
        match self {
            BaseDelSistema::Chats => "chat",
            BaseDelSistema::Mensajes => "message",
            BaseDelSistema::Tareas => "task",
            BaseDelSistema::Archivos => "folder",
            BaseDelSistema::Fotos => "photo",
            BaseDelSistema::Lienzos => "draw",
            BaseDelSistema::Grabaciones => "mic",
            BaseDelSistema::Inbox => "inbox",
        }
    }

    pub fn id(self) -> IdBase {
        IdBase::new(format!("{}{}", IdBase::PREFIJO_SISTEMA, self.nombre()))
    }

    pub fn de(id: &IdBase) -> Option<BaseDelSistema> {
        let n = id.as_str().strip_prefix(IdBase::PREFIJO_SISTEMA)?;
        Self::TODAS.into_iter().find(|b| b.nombre() == n)
    }
}

/// Un chat (o «Mensajes guardados», con `id` = [`ChatDelSistema::GENERAL`]).
/// Los tiempos, en milisegundos desde 1970.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChatDelSistema {
    pub id: String,
    pub nombre: String,
    pub creado: i64,
    pub tocado: i64,
    pub archivado: bool,
    pub compartido: bool,
    pub aparato: Option<String>,
}

impl ChatDelSistema {
    pub const GENERAL: &'static str = "guardados";

    pub fn nuevo(id: &str, nombre: &str, creado: i64, tocado: i64) -> ChatDelSistema {
        ChatDelSistema {
            id: id.into(),
            nombre: nombre.into(),
            creado,
            tocado,
            archivado: false,
            compartido: false,
            aparato: None,
        }
    }
}

/// Lo que importa de un mensaje. `chat`: el id del chat
/// ([`ChatDelSistema::GENERAL`] para la general).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct MensajeDelSistema {
    pub id: String,
    pub uid: Option<String>,
    pub chat: String,
    /// La clase en minusculas: `nota`, `imagen`, `archivo`, `voz`, `dibujo`,
    /// `pagina`, `proyecto`, `miniapp`, `tabla`, `croquis`.
    pub clase: String,
    pub texto: String,
    pub nombre: String,
    pub cuando: i64,
    pub editado: Option<i64>,
    pub aparato: Option<String>,
    pub bytes: i64,
    pub emoji: Option<String>,
    pub fijado: bool,
    pub duracion_ms: i64,
    pub transcrito: bool,
    pub pagina: Option<i64>,
    /// A que colecciones del sistema va, ademas de Mensajes.
    pub en: Vec<BaseDelSistema>,
    /// El primer enlace de su texto, con protocolo (solo las notas).
    pub enlace: Option<String>,
    /// Si su archivo es un video (por la extension).
    pub es_video: bool,
}

impl MensajeDelSistema {
    pub fn nuevo(id: &str, uid: Option<&str>, chat: &str, clase: &str, texto: &str) -> Self {
        MensajeDelSistema {
            id: id.into(),
            uid: uid.map(str::to_string),
            chat: chat.into(),
            clase: clase.into(),
            texto: texto.into(),
            ..Default::default()
        }
    }

    /// El id de su fila: `msg:<uid>` (o su id local si aun no tiene uid).
    pub fn fila(&self) -> String {
        format!("msg:{}", self.uid.as_deref().unwrap_or(&self.id))
    }
}

/// Una tarea (una linea de casilla de una lista de tareas).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct TareaDelSistema {
    /// uid (o id) del mensaje de la lista.
    pub lista: String,
    pub chat: String,
    pub nombre_lista: String,
    pub indice: usize,
    /// El marcador `🔗xxxx` de la linea, si lo tiene.
    pub marca: Option<String>,
    pub texto: String,
    pub hecha: bool,
    pub creada: Option<Dia>,
    pub hora: Option<Instante>,
    /// `alta`, `media`, `baja` o nada.
    pub prioridad: Option<String>,
    pub etiquetas: Vec<String>,
    pub cuando: i64,
}

impl TareaDelSistema {
    /// `tarea:<lista>#<marca>`; sin marcador, por su posicion (`#i3`).
    pub fn fila(&self) -> String {
        match &self.marca {
            Some(m) => format!("tarea:{}#{}", self.lista, m),
            None => format!("tarea:{}#i{}", self.lista, self.indice),
        }
    }
}

/// Todo lo que se ve en un momento dado.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct FotoDelSistema {
    pub chats: Vec<ChatDelSistema>,
    pub mensajes: Vec<MensajeDelSistema>,
    pub tareas: Vec<TareaDelSistema>,
    /// Lo que hay en los chats de las bases (`col…`): solo lo mira el Inbox,
    /// que ensena lo subido a una base con el nombre de esa base.
    pub de_bases: Vec<MensajeDelSistema>,
}

/// Los textos que se ven (nombres de colecciones, propiedades y opciones):
/// la interfaz da los de los catalogos Fluent.
pub trait TextosDelSistema {
    fn base(&self, b: BaseDelSistema) -> String;
    fn propiedad(&self, id: &str) -> String;
    fn clase(&self, clase: &str) -> String;
    fn prioridad(&self, p: &str) -> String;
    fn vista_todos(&self) -> String;
    /// El nombre de un tipo del Inbox (Foto, Video, Documento…).
    fn tipo_del_inbox(&self, t: TipoDelInbox) -> String;
}

/// Los de serie, en espanol (pruebas y respaldo).
pub struct TextosDelSistemaEs;

impl TextosDelSistema for TextosDelSistemaEs {
    fn base(&self, b: BaseDelSistema) -> String {
        match b {
            BaseDelSistema::Chats => "Chats",
            BaseDelSistema::Mensajes => "Mensajes",
            BaseDelSistema::Tareas => "Tareas",
            BaseDelSistema::Archivos => "Archivos",
            BaseDelSistema::Fotos => "Fotos",
            BaseDelSistema::Lienzos => "Lienzos",
            BaseDelSistema::Grabaciones => "Grabaciones",
            BaseDelSistema::Inbox => "Inbox",
        }
        .into()
    }

    fn propiedad(&self, id: &str) -> String {
        use super::proveedor::PropsDelSistema as P;
        match id {
            P::TITULO => "Nombre",
            P::TIPO => "Tipo",
            P::CHAT => "Chat",
            P::CREADO => "Creado",
            P::EDITADO => "Editado",
            P::AUTOR => "Aparato",
            P::ETIQUETA => "Etiqueta",
            P::FIJADO => "Fijado",
            P::BYTES => "Tamaño",
            P::EXTENSION => "Extensión",
            P::DURACION => "Duración",
            P::TRANSCRITO => "Transcrito",
            P::PAGINA => "Página",
            P::TOCADO => "Último mensaje",
            P::N_MENSAJES => "Mensajes",
            P::ARCHIVADO => "Archivado",
            P::COMPARTIDO => "Compartido",
            P::HECHA => "Hecha",
            P::LISTA => "Lista",
            P::CREADA => "Creada",
            P::HORA => "Hora",
            P::PRIORIDAD => "Prioridad",
            P::ETIQUETAS => "Etiquetas",
            P::TIPO_INBOX => "Tipo",
            P::ADJUNTO => "Archivo",
            P::URL => "Enlace",
            otro => otro,
        }
        .into()
    }

    fn clase(&self, clase: &str) -> String {
        match clase {
            "nota" => "Nota",
            "imagen" => "Foto",
            "archivo" => "Archivo",
            "voz" => "Voz",
            "dibujo" => "Lienzo",
            "pagina" => "Página de PDF",
            "proyecto" => "Proyecto",
            "miniapp" => "Mini-app",
            "tabla" => "Tabla",
            "croquis" => "Croquis",
            otro => otro,
        }
        .into()
    }

    fn prioridad(&self, p: &str) -> String {
        match p {
            "alta" => "Alta",
            "media" => "Media",
            "baja" => "Baja",
            otro => otro,
        }
        .into()
    }

    fn vista_todos(&self) -> String {
        "Todos".into()
    }

    fn tipo_del_inbox(&self, t: TipoDelInbox) -> String {
        match t {
            TipoDelInbox::Foto => "Foto",
            TipoDelInbox::Video => "Vídeo",
            TipoDelInbox::Documento => "Documento",
            TipoDelInbox::Audio => "Audio",
            TipoDelInbox::Enlace => "Enlace",
        }
        .into()
    }
}

/// Los textos sacados de un catalogo por su clave (`col-sis-*` y
/// `col-vista-todos`, copiadas de `strings_col_conectores.xml` de Android en
/// los catorce idiomas). La app da la funcion que traduce una clave.
pub struct TextosDelSistemaPorClaves {
    traducir: Box<dyn Fn(&str) -> String>,
}

impl TextosDelSistemaPorClaves {
    pub fn new(traducir: Box<dyn Fn(&str) -> String>) -> Self {
        TextosDelSistemaPorClaves { traducir }
    }

    pub fn clave_de_base(b: BaseDelSistema) -> &'static str {
        match b {
            BaseDelSistema::Chats => "col-sis-chats",
            BaseDelSistema::Mensajes => "col-sis-mensajes",
            BaseDelSistema::Tareas => "col-sis-tareas",
            BaseDelSistema::Archivos => "col-sis-archivos",
            BaseDelSistema::Fotos => "col-sis-fotos",
            BaseDelSistema::Lienzos => "col-sis-lienzos",
            BaseDelSistema::Grabaciones => "col-sis-grabaciones",
            BaseDelSistema::Inbox => "mesa-inbox",
        }
    }

    pub fn clave_de_propiedad(id: &str) -> Option<&'static str> {
        use super::proveedor::PropsDelSistema as P;
        Some(match id {
            P::TITULO => "col-sis-p-nombre",
            P::TIPO => "col-sis-p-tipo",
            P::CHAT => "col-sis-p-chat",
            P::CREADO => "col-sis-p-creado",
            P::EDITADO => "col-sis-p-editado",
            P::AUTOR => "col-sis-p-aparato",
            P::ETIQUETA => "col-sis-p-etiqueta",
            P::FIJADO => "col-sis-p-fijado",
            P::BYTES => "col-sis-p-tamano",
            P::EXTENSION => "col-sis-p-extension",
            P::DURACION => "col-sis-p-duracion",
            P::TRANSCRITO => "col-sis-p-transcrito",
            P::PAGINA => "col-sis-p-pagina",
            P::TOCADO => "col-sis-p-ultimo",
            P::N_MENSAJES => "col-sis-p-mensajes",
            P::ARCHIVADO => "col-sis-p-archivado",
            P::COMPARTIDO => "col-sis-p-compartido",
            P::HECHA => "col-sis-p-hecha",
            P::LISTA => "col-sis-p-lista",
            P::CREADA => "col-sis-p-creada",
            P::HORA => "col-sis-p-hora",
            P::PRIORIDAD => "col-sis-p-prioridad",
            P::ETIQUETAS => "col-sis-p-etiquetas",
            P::TIPO_INBOX => "col-sis-p-tipo",
            P::ADJUNTO => "mesa-inbox-p-archivo",
            P::URL => "mesa-inbox-p-enlace",
            _ => return None,
        })
    }

    pub fn clave_de_clase(clase: &str) -> Option<&'static str> {
        Some(match clase {
            "nota" => "col-sis-c-nota",
            "imagen" => "col-sis-c-imagen",
            "archivo" => "col-sis-c-archivo",
            "voz" => "col-sis-c-voz",
            "dibujo" => "col-sis-c-dibujo",
            "pagina" => "col-sis-c-pagina",
            "proyecto" => "col-sis-c-proyecto",
            "miniapp" => "col-sis-c-miniapp",
            "tabla" => "col-sis-c-tabla",
            "croquis" => "col-sis-c-croquis",
            _ => return None,
        })
    }

    pub fn clave_de_tipo_del_inbox(t: TipoDelInbox) -> &'static str {
        match t {
            TipoDelInbox::Foto => "mesa-inbox-tipo-foto",
            TipoDelInbox::Video => "mesa-inbox-tipo-video",
            TipoDelInbox::Documento => "mesa-inbox-tipo-documento",
            TipoDelInbox::Audio => "mesa-inbox-tipo-audio",
            TipoDelInbox::Enlace => "mesa-inbox-tipo-enlace",
        }
    }

    pub fn clave_de_prioridad(p: &str) -> Option<&'static str> {
        Some(match p {
            "alta" => "col-sis-prio-alta",
            "media" => "col-sis-prio-media",
            "baja" => "col-sis-prio-baja",
            _ => return None,
        })
    }
}

impl TextosDelSistema for TextosDelSistemaPorClaves {
    fn base(&self, b: BaseDelSistema) -> String {
        (self.traducir)(Self::clave_de_base(b))
    }
    fn propiedad(&self, id: &str) -> String {
        Self::clave_de_propiedad(id).map_or_else(|| id.to_string(), |k| (self.traducir)(k))
    }
    fn clase(&self, clase: &str) -> String {
        Self::clave_de_clase(clase).map_or_else(|| clase.to_string(), |k| (self.traducir)(k))
    }
    fn prioridad(&self, p: &str) -> String {
        Self::clave_de_prioridad(p).map_or_else(|| p.to_string(), |k| (self.traducir)(k))
    }
    fn vista_todos(&self) -> String {
        (self.traducir)("col-vista-todos")
    }
    fn tipo_del_inbox(&self, t: TipoDelInbox) -> String {
        (self.traducir)(Self::clave_de_tipo_del_inbox(t))
    }
}
