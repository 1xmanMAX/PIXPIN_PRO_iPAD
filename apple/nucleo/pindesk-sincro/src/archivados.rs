//! **Chats archivados: el contenedor y lo que la sincronizacion sabe de el**
//! (12-dic-2026, puerto de `archivados/ChatsArchivados.kt` de Android 0.286,
//! commits `3c1e92fa` y `0dee6290`; el diseno, `docs/archivar-chats.md` del
//! movil).
//!
//! El usuario (en el movil): «que pueda archivar algunos chats y que estos se
//! compriman todos como en un solo archivo, de forma que ya no aparezcan en
//! la indexacion; que al buscar algun elemento no aparezcan alli ni nada de
//! eso».
//!
//! ## Un solo archivo, el mismo formato en los dos
//!
//! `<datos>/archivados/chats-archivados.zip` ([`CONTENEDOR`]):
//!
//! ```text
//! indice.json                              la lista (IndiceDeArchivados)
//! chats/<clave>/mensajes.jsonl             sus mensajes, uno por linea
//! chats/<clave>/proyecto.json              su proyecto
//! chats/<clave>/archivos/<ruta relativa>   sus archivos, byte a byte
//! ```
//!
//! `indice.json` lleva de cada chat lo mismo que en Android y con los mismos
//! nombres ([`ChatArchivado`]): id, nombre, cuando se archivo, cuantos
//! mensajes, la hora del ultimo, sus archivos con tamano y SHA-256, y lo que
//! la sincronizacion tiene que poder contestar sin abrirlo (los apuntes, el
//! inventario y el proyecto portatil de justo antes de archivarlo). Lo ya
//! comprimido (fotos, video, PDF, Office…) entra sin recomprimir.
//!
//! El contenedor **no viaja** (es de cada aparato). Las diferencias, que no
//! cambian como se lee:
//!
//! - En el movil `mensajes.jsonl` lleva las lineas de `guardados.jsonl` tal
//!   cual (con sus rutas del telefono); el PC escribe los mensajes en su forma
//!   portatil (`Disco::mensajes`), que es lo que contestaria a la
//!   sincronizacion. Los dos se leen con [`kotlin::mensaje_de_texto`].
//! - El PC guarda un chat por carpeta: sus `archivos/` son la carpeta entera
//!   del proyecto (`proyectos/<id>/…`, relativas a la carpeta de datos como
//!   las del movil lo son a `files`) y ademas lleva `chats/<clave>/ficha.json`
//!   (su fila de la lista). Android no lee lo que no conoce.
//!
//! ## En la sincronizacion: como «Enviados», solo de este aparato
//!
//! - **No sale en el `catalogo`** y el `catalogo` dice cuales hay en el campo
//!   opcional `archivados` (vacio no se manda; quien no lo conoce lo ignora).
//! - **Quien dirige no los pide**: ni los de aqui ni los que el otro dice
//!   tener archivados (`Sesion::archivados_del_otro`).
//! - **Si alguien los pide igual** (un PinDesk de antes) se le contesta lo
//!   mismo que justo antes de archivarlo ([`ChatArchivado::apuntes`],
//!   [`ChatArchivado::inventario`], los mensajes del contenedor) y `base` se
//!   da por buena sin guardar nada; lo que lo cambiaria se rechaza con
//!   [`NO_VIAJA`] sin tocar nada.
//! - **Ni lapidas ni copias** de un chat archivado.
//!
//! Lo de cada aparato (sacar el chat de sus almacenes y devolverlo) va fuera:
//! en el PC, `pindesk_proyecto::chats_archivados`.

use std::collections::{BTreeSet, HashMap};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::canonico::Json;
use crate::kotlin;
use crate::mensajes::{Apunte, ArchivoInfo};

/// La carpeta del contenedor dentro de la de datos (`ChatsArchivados.CARPETA`).
pub const CARPETA: &str = "archivados";
/// El contenedor (`ChatsArchivados.CONTENEDOR`).
pub const CONTENEDOR: &str = "chats-archivados.zip";
/// La operacion en marcha, para terminarla si se corta.
pub const OPERACION: &str = "operacion.json";
/// La lista, dentro del contenedor.
pub const INDICE: &str = "indice.json";
pub const MENSAJES: &str = "mensajes.jsonl";
pub const PROYECTO: &str = "proyecto.json";
pub const ARCHIVOS: &str = "archivos/";
/// Lo propio del PC dentro de cada chat: su fila de la lista.
pub const FICHA: &str = "ficha.json";

/// Lo que se contesta a quien pide algo que cambiaria un chat archivado
/// (`ChatsArchivados.NO_VIAJA`), byte a byte el de Android: quien dirige lo
/// reconoce y salta ese chat ([`es_no_viaja`]).
pub const NO_VIAJA: &str = "Ese chat está archivado en este aparato: no se sincroniza";

/// Si un error que contesto el otro es [`NO_VIAJA`]: ese chat esta archivado
/// alli y se salta, sin cortar la vuelta.
pub fn es_no_viaja(texto: &str) -> bool {
    texto.trim() == NO_VIAJA
}

fn uno() -> i32 {
    1
}

fn verdad() -> bool {
    true
}

/// Lo que hay en el contenedor (`IndiceDeArchivados`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndiceDeArchivados {
    #[serde(default = "uno")]
    pub version: i32,
    #[serde(default)]
    pub chats: Vec<ChatArchivado>,
}

impl Default for IndiceDeArchivados {
    fn default() -> Self {
        IndiceDeArchivados {
            version: 1,
            chats: Vec::new(),
        }
    }
}

impl IndiceDeArchivados {
    pub fn ids(&self) -> BTreeSet<String> {
        self.chats.iter().map(|c| c.id.clone()).collect()
    }
}

/// Un chat archivado tal como va en `indice.json` (`ChatArchivado`). Los
/// nombres de los campos son los de Kotlin, que los escribe todos.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ChatArchivado {
    /// Su id de chat, el que viaja.
    pub id: String,
    pub nombre: String,
    /// Cuando se archivo (ms UTC).
    pub archivado: i64,
    pub mensajes: i64,
    /// La hora de su ultimo mensaje.
    pub ultimo: i64,
    #[serde(rename = "conProyecto")]
    pub con_proyecto: bool,
    pub archivos: Vec<ArchivoGuardado>,
    /// **Para la sincronizacion**: lo que se habria contestado justo antes
    /// de archivarlo. Ver el modulo.
    pub apuntes: Vec<Apunte>,
    pub inventario: Vec<ArchivoInfo>,
    #[serde(rename = "proyectoPortatil")]
    pub proyecto_portatil: Option<String>,
    /// Su carpeta dentro del ZIP (`chats/<clave>/`).
    pub clave: String,
}

impl ChatArchivado {
    /// Lo que ocupan sus archivos.
    pub fn bytes(&self) -> i64 {
        self.archivos.iter().map(|a| a.bytes).sum()
    }

    /// La entrada `dentro` de este chat en el ZIP.
    pub fn entrada(&self, dentro: &str) -> String {
        format!("chats/{}/{dentro}", self.clave)
    }
}

/// Un archivo del chat guardado en el contenedor (`ArchivoGuardado`).
/// `propio`: no lo usa ningun otro chat (se quito de su sitio).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ArchivoGuardado {
    #[serde(default)]
    pub ruta: String,
    #[serde(default)]
    pub bytes: i64,
    #[serde(default)]
    pub sha256: String,
    #[serde(default = "verdad")]
    pub propio: bool,
}

/// La operacion en marcha (`Operacion`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Operacion {
    pub tipo: String,
    pub chats: Vec<String>,
}

impl Operacion {
    pub const ARCHIVAR: &'static str = "archivar";
    pub const DESARCHIVAR: &'static str = "desarchivar";
}

/// Donde puede fallar a proposito (las pruebas): para ver que nada se pierde
/// (`ChatsArchivados.Paso`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    AntesDeSustituir,
    TrasSustituir,
    AMedioBorrar,
    TrasDevolver,
}

/// El fallo de prueba en `p`, si toca.
pub fn falla(fallar_en: Option<Paso>, p: Paso) -> io::Result<()> {
    if fallar_en == Some(p) {
        return Err(io::Error::other(format!("Fallo simulado en {p:?}")));
    }
    Ok(())
}

pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join(CARPETA)
}

pub fn contenedor(raiz: &Path) -> PathBuf {
    carpeta(raiz).join(CONTENEDOR)
}

fn temporal(raiz: &Path) -> PathBuf {
    carpeta(raiz).join(format!("{CONTENEDOR}.tmp"))
}

const YA_COMPRIMIDOS: [&str; 27] = [
    "jpg", "jpeg", "png", "webp", "gif", "heic", "heif", "avif", "mp4", "m4a", "mp3", "aac", "ogg",
    "opus", "webm", "mkv", "mov", "3gp", "zip", "gz", "7z", "rar", "docx", "xlsx", "pptx", "pdf",
    "epub",
];

/// Lo que ya va comprimido entra tal cual (`sinComprimir`).
pub fn sin_comprimir(nombre: &str) -> bool {
    let ext = nombre
        .rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default();
    // Una ruta sin punto en el nombre (pero con uno en una carpeta) no tiene
    // extension.
    !ext.contains('/') && YA_COMPRIMIDOS.contains(&ext.as_str())
}

/// Una clave de carpeta para el chat dentro del ZIP: sin caracteres raros y
/// unica aunque se archive dos veces (`claveDe`; alli el resumen es SHA-1,
/// aqui SHA-256: solo tiene que ser unica, nadie la recalcula).
pub fn clave_de(chat: &str, ahora: i64) -> String {
    let limpio: String = chat
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' {
                c
            } else {
                '_'
            }
        })
        .take(40)
        .collect();
    let resumen =
        crate::disco::sha256_de(&mut format!("{chat}|{ahora}").as_bytes()).unwrap_or_default();
    format!("{limpio}-{}", &resumen[..10.min(resumen.len())])
}

// ------------------------------------------------------------------ leer

type Sello = (u64, Option<std::time::SystemTime>);

/// El indice de cada contenedor, de memoria mientras el archivo no cambie:
/// la sincronizacion pregunta por cada peticion.
static LEIDOS: Mutex<Option<HashMap<PathBuf, (Sello, IndiceDeArchivados)>>> = Mutex::new(None);

fn olvidar(raiz: &Path) {
    if let Ok(mut g) = LEIDOS.lock()
        && let Some(m) = g.as_mut()
    {
        m.remove(&contenedor(raiz));
    }
}

fn indice_de_zip(f: &Path) -> io::Result<IndiceDeArchivados> {
    let mut z = zip::ZipArchive::new(File::open(f)?).map_err(io::Error::other)?;
    let mut e = z
        .by_name(INDICE)
        .map_err(|_| io::Error::other("El archivo de chats archivados no tiene índice"))?;
    let mut t = String::new();
    e.read_to_string(&mut t)?;
    serde_json::from_str(&t).map_err(io::Error::other)
}

/// **Lo archivado en `raiz`**, perdonando: sin contenedor, o roto, vacio
/// (`leerIndice`). Para mirar; para reescribir, [`indice_seguro`].
pub fn leer_indice(raiz: &Path) -> IndiceDeArchivados {
    let f = contenedor(raiz);
    let Ok(meta) = std::fs::metadata(&f) else {
        olvidar(raiz);
        return IndiceDeArchivados::default();
    };
    let sello = (meta.len(), meta.modified().ok());
    if let Ok(g) = LEIDOS.lock()
        && let Some((s, i)) = g.as_ref().and_then(|m| m.get(&f))
        && *s == sello
    {
        return i.clone();
    }
    let i = indice_de_zip(&f).unwrap_or_default();
    if let Ok(mut g) = LEIDOS.lock() {
        g.get_or_insert_with(HashMap::new)
            .insert(f, (sello, i.clone()));
    }
    i
}

/// El indice sin perdonar nada: si el contenedor existe y no se lee, error.
/// Reescribir con el vacio de [`leer_indice`] tiraria lo ya archivado.
pub fn indice_seguro(raiz: &Path) -> io::Result<IndiceDeArchivados> {
    let f = contenedor(raiz);
    if !f.is_file() {
        return Ok(IndiceDeArchivados::default());
    }
    indice_de_zip(&f)
}

/// Los ids de los chats archivados en `raiz`.
pub fn ids(raiz: &Path) -> BTreeSet<String> {
    leer_indice(raiz).ids()
}

/// El chat archivado `chat` de `raiz`, si lo esta.
pub fn de(raiz: &Path, chat: &str) -> Option<ChatArchivado> {
    leer_indice(raiz).chats.into_iter().find(|c| c.id == chat)
}

/// Los bytes de la entrada `dentro` del chat `c`, si esta.
pub fn leer_entrada(raiz: &Path, c: &ChatArchivado, dentro: &str) -> io::Result<Option<Vec<u8>>> {
    let f = contenedor(raiz);
    if !f.is_file() {
        return Ok(None);
    }
    let mut z = zip::ZipArchive::new(File::open(&f)?).map_err(io::Error::other)?;
    let Ok(mut e) = z.by_name(&c.entrada(dentro)) else {
        return Ok(None);
    };
    let mut v = Vec::new();
    e.read_to_end(&mut v)?;
    Ok(Some(v))
}

/// **Los mensajes de un chat archivado**, para verlos en solo lectura y para
/// contestar `mensajes` a quien los pida. Vacio si no esta.
pub fn mensajes(raiz: &Path, chat: &str) -> Vec<Json> {
    let Some(c) = de(raiz, chat) else {
        return Vec::new();
    };
    mensajes_de(raiz, &c).unwrap_or_default()
}

/// Lo mismo de un [`ChatArchivado`] ya leido, con los errores.
pub fn mensajes_de(raiz: &Path, c: &ChatArchivado) -> io::Result<Vec<Json>> {
    let Some(b) = leer_entrada(raiz, c, MENSAJES)? else {
        return Ok(Vec::new());
    };
    Ok(String::from_utf8_lossy(&b)
        .lines()
        .filter(|l| !l.trim().is_empty())
        .filter_map(kotlin::mensaje_de_texto)
        .collect())
}

/// Los mensajes de un chat archivado por su codigo unico, listos para
/// viajar (`mensajesPorClave`): para contestar a un PinDesk de antes.
pub fn mensajes_por_clave(raiz: &Path, chat: &str) -> Vec<(String, Json)> {
    let mut vistos = std::collections::HashSet::new();
    mensajes(raiz, chat)
        .into_iter()
        .filter_map(|m| {
            let k = kotlin::unico(&m);
            vistos.insert(k.clone()).then_some((k, m))
        })
        .collect()
}

// --------------------------------------------------------------- escribir

/// Un chat que entra en el contenedor.
pub struct Nuevo {
    pub chat: ChatArchivado,
    /// Sus mensajes, como se escriben en `mensajes.jsonl`.
    pub mensajes: Vec<Json>,
    /// Su proyecto, si tiene.
    pub proyecto: Option<Json>,
    /// Otras entradas suyas (`ficha.json` del PC): nombre dentro de su
    /// carpeta y bytes.
    pub extras: Vec<(String, Vec<u8>)>,
    /// De donde se lee cada uno de `chat.archivos`, en el mismo orden.
    pub origen: Vec<PathBuf>,
}

fn opciones(nombre: &str, grande: bool) -> zip::write::SimpleFileOptions {
    let metodo = if sin_comprimir(nombre) {
        zip::CompressionMethod::Stored
    } else {
        zip::CompressionMethod::Deflated
    };
    zip::write::SimpleFileOptions::default()
        .compression_method(metodo)
        .large_file(grande)
}

/// **Escribe el contenedor con `nuevo`**: copia tal cual lo que ya habia de
/// los chats que siguen y anade `nuevos`. En un temporal, bajado al disco y
/// **releido entero** ([`comprobar`]); solo entonces sustituye al de antes.
/// Si algo no cuadra, el temporal se tira y el de antes sigue intacto.
pub fn escribir(
    raiz: &Path,
    nuevo: &IndiceDeArchivados,
    nuevos: &[Nuevo],
    fallar_en: Option<Paso>,
) -> io::Result<()> {
    std::fs::create_dir_all(carpeta(raiz))?;
    let tmp = temporal(raiz);
    let _ = std::fs::remove_file(&tmp);
    let hecho = (|| -> io::Result<()> {
        let siguen: BTreeSet<&str> = nuevo.chats.iter().map(|c| c.clave.as_str()).collect();
        let mut zip = zip::ZipWriter::new(File::create(&tmp)?);
        let viejo = contenedor(raiz);
        if viejo.is_file() {
            let mut z = zip::ZipArchive::new(File::open(&viejo)?).map_err(io::Error::other)?;
            for i in 0..z.len() {
                let e = z.by_index_raw(i).map_err(io::Error::other)?;
                if e.is_dir() || e.name() == INDICE {
                    continue;
                }
                let clave = e
                    .name()
                    .strip_prefix("chats/")
                    .and_then(|r| r.split('/').next())
                    .unwrap_or_default()
                    .to_string();
                if !siguen.contains(clave.as_str()) {
                    continue;
                }
                zip.raw_copy_file(e).map_err(io::Error::other)?;
            }
        }
        for n in nuevos {
            let c = &n.chat;
            zip.start_file(c.entrada(MENSAJES), opciones(MENSAJES, false))
                .map_err(io::Error::other)?;
            for m in &n.mensajes {
                zip.write_all(m.a_texto().as_bytes())?;
                zip.write_all(b"\n")?;
            }
            if let Some(p) = &n.proyecto {
                zip.start_file(c.entrada(PROYECTO), opciones(PROYECTO, false))
                    .map_err(io::Error::other)?;
                zip.write_all(p.a_texto().as_bytes())?;
            }
            for (nombre, bytes) in &n.extras {
                zip.start_file(c.entrada(nombre), opciones(nombre, false))
                    .map_err(io::Error::other)?;
                zip.write_all(bytes)?;
            }
            for (a, f) in c.archivos.iter().zip(&n.origen) {
                let grande = a.bytes >= u32::MAX as i64;
                zip.start_file(
                    c.entrada(&format!("{ARCHIVOS}{}", a.ruta)),
                    opciones(&a.ruta, grande),
                )
                .map_err(io::Error::other)?;
                io::copy(&mut File::open(f)?, &mut zip)?;
            }
        }
        zip.start_file(INDICE, opciones(INDICE, false))
            .map_err(io::Error::other)?;
        zip.write_all(&serde_json::to_vec(nuevo).map_err(io::Error::other)?)?;
        let f = zip.finish().map_err(io::Error::other)?;
        f.sync_all()?;
        drop(f);
        comprobar(&tmp, nuevo)?;
        falla(fallar_en, Paso::AntesDeSustituir)
    })();
    if let Err(e) = hecho {
        let _ = std::fs::remove_file(&tmp);
        return Err(e);
    }
    crate::disco::reemplazar(&tmp, &contenedor(raiz))?;
    olvidar(raiz);
    Ok(())
}

/// **Relee el contenedor entero** (`comprobar`): cada entrada hasta el final
/// (el lector comprueba su CRC), el indice igual al que se queria escribir,
/// cada archivo con el tamano y el SHA-256 apuntados y los mensajes de cada
/// chat. Error si algo no cuadra.
pub fn comprobar(f: &Path, esperado: &IndiceDeArchivados) -> io::Result<()> {
    let mut esperados: HashMap<String, &ArchivoGuardado> = HashMap::new();
    let mut con_mensajes = BTreeSet::new();
    for c in &esperado.chats {
        for a in &c.archivos {
            esperados.insert(c.entrada(&format!("{ARCHIVOS}{}", a.ruta)), a);
        }
        con_mensajes.insert(c.entrada(MENSAJES));
    }
    let mut vistos = BTreeSet::new();
    let mut indice = None;
    let mut z = zip::ZipArchive::new(File::open(f)?).map_err(io::Error::other)?;
    for i in 0..z.len() {
        let mut e = z.by_index(i).map_err(io::Error::other)?;
        let nombre = e.name().to_string();
        if nombre == INDICE {
            let mut t = String::new();
            e.read_to_string(&mut t)?;
            indice =
                Some(serde_json::from_str::<IndiceDeArchivados>(&t).map_err(io::Error::other)?);
        } else {
            let mut cuenta = Contar(0);
            let resumen = {
                let mut r = Tee(&mut e, &mut cuenta);
                crate::disco::sha256_de(&mut r)?
            };
            if let Some(a) = esperados.get(&nombre)
                && (a.bytes != cuenta.0 as i64 || a.sha256 != resumen)
            {
                return Err(io::Error::other(format!(
                    "El archivo archivado no cuadra: {}",
                    a.ruta
                )));
            }
        }
        vistos.insert(nombre);
    }
    if indice.as_ref() != Some(esperado) {
        return Err(io::Error::other("El índice del archivo no cuadra"));
    }
    let faltan: Vec<&String> = esperados
        .keys()
        .chain(con_mensajes.iter())
        .filter(|k| !vistos.contains(*k))
        .take(3)
        .collect();
    if !faltan.is_empty() {
        return Err(io::Error::other(format!(
            "Faltan en el archivo: {faltan:?}"
        )));
    }
    Ok(())
}

struct Contar(u64);

/// Lee de uno contando los bytes en otro.
struct Tee<'a, R: Read>(&'a mut R, &'a mut Contar);

impl<R: Read> Read for Tee<'_, R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1.0 += n as u64;
        Ok(n)
    }
}

/// **Saca del contenedor** los chats `ids` (`quitarDelContenedor`); sin
/// ninguno, el archivo se borra.
pub fn quitar(raiz: &Path, ids: &BTreeSet<String>) -> io::Result<()> {
    let quedan: Vec<ChatArchivado> = indice_seguro(raiz)?
        .chats
        .into_iter()
        .filter(|c| !ids.contains(&c.id))
        .collect();
    if quedan.is_empty() {
        let f = contenedor(raiz);
        if f.exists() {
            std::fs::remove_file(f)?;
        }
        olvidar(raiz);
        return Ok(());
    }
    escribir(
        raiz,
        &IndiceDeArchivados {
            version: 1,
            chats: quedan,
        },
        &[],
        None,
    )
}

/// **Saca un archivo del contenedor a `destino`**, comprobado: a un temporal
/// de al lado, su SHA-256 contra el apuntado y luego en su sitio. Lo que ya
/// esta no se toca (devuelve `false`).
pub fn devolver_archivo(
    raiz: &Path,
    c: &ChatArchivado,
    a: &ArchivoGuardado,
    destino: &Path,
) -> io::Result<bool> {
    if destino.exists() {
        return Ok(false);
    }
    let mut z = zip::ZipArchive::new(File::open(contenedor(raiz))?).map_err(io::Error::other)?;
    let mut e = z
        .by_name(&c.entrada(&format!("{ARCHIVOS}{}", a.ruta)))
        .map_err(|_| io::Error::other(format!("Falta en el archivo: {}", a.ruta)))?;
    if let Some(p) = destino.parent() {
        std::fs::create_dir_all(p)?;
    }
    let tmp = crate::disco::con_sufijo(destino, ".desarchivando");
    let resumen = {
        let mut out = crate::disco::Aguanta::nuevo(File::create(&tmp)?);
        let mut r = Copiar(&mut e, &mut out);
        let s = crate::disco::sha256_de(&mut r);
        out.cerrar_y_bajar()?;
        s?
    };
    if resumen != a.sha256 {
        let _ = std::fs::remove_file(&tmp);
        return Err(io::Error::other(format!(
            "El archivo archivado no cuadra: {}",
            a.ruta
        )));
    }
    crate::disco::reemplazar(&tmp, destino)?;
    Ok(true)
}

/// Lee de uno escribiendo lo leido en otro.
struct Copiar<'a, R: Read, W: Write>(&'a mut R, &'a mut W);

impl<R: Read, W: Write> Read for Copiar<'_, R, W> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.0.read(buf)?;
        self.1.write_all(&buf[..n])?;
        Ok(n)
    }
}

// -------------------------------------------------------------- operacion

pub fn apuntar_operacion(raiz: &Path, o: &Operacion) -> io::Result<()> {
    std::fs::create_dir_all(carpeta(raiz))?;
    crate::disco::escribir_atomico(
        &carpeta(raiz).join(OPERACION),
        &serde_json::to_vec(o).map_err(io::Error::other)?,
    )
}

pub fn leer_operacion(raiz: &Path) -> Option<Operacion> {
    let t = std::fs::read(carpeta(raiz).join(OPERACION)).ok()?;
    serde_json::from_slice(&t).ok()
}

pub fn borrar_operacion(raiz: &Path) {
    let _ = std::fs::remove_file(carpeta(raiz).join(OPERACION));
}

/// Tira el temporal de un contenedor a medias (al repasar).
pub fn tirar_temporal(raiz: &Path) {
    let _ = std::fs::remove_file(temporal(raiz));
}

// ------------------------------------------------ el movil de las pruebas

/// **Archivar en el «movil» de las pruebas** ([`crate::disco_android`]): lo
/// que hace `ChatsArchivados.archivar` de Android, sin la parte de no perder
/// nada (eso se prueba en el PC): el chat al contenedor, con sus apuntes, su
/// inventario y su proyecto de justo antes, y fuera de `guardados.jsonl` y de
/// `proyectos.json` sin lapida. Sus archivos se quedan donde estaban (en el
/// movil se van; para la sincronizacion da igual: no se miran).
#[cfg(any(test, feature = "simulador"))]
pub fn archivar_en_android(
    d: &crate::disco_android::DiscoAndroid,
    chat: &str,
    ahora: i64,
) -> io::Result<()> {
    use crate::disco::Disco;
    let raiz = d.raiz();
    let mensajes = d.mensajes(chat)?;
    let proyecto = d.proyecto_portatil(chat)?;
    let c = ChatArchivado {
        id: chat.to_string(),
        nombre: proyecto
            .as_ref()
            .and_then(|p| kotlin::cadena(p, "nombre"))
            .unwrap_or(chat)
            .to_string(),
        archivado: ahora,
        mensajes: mensajes.len() as i64,
        ultimo: mensajes
            .iter()
            .filter_map(|m| kotlin::numero(m, "cuando"))
            .max()
            .unwrap_or(0),
        con_proyecto: proyecto.is_some(),
        archivos: Vec::new(),
        apuntes: d.apuntes(chat)?,
        inventario: d.archivos(chat, &HashMap::new())?,
        proyecto_portatil: proyecto.as_ref().map(|p| p.a_texto()),
        clave: clave_de(chat, ahora),
    };
    let mut indice = indice_seguro(&raiz)?;
    indice.chats.push(c.clone());
    escribir(
        &raiz,
        &indice,
        &[Nuevo {
            chat: c,
            mensajes,
            proyecto,
            extras: Vec::new(),
            origen: Vec::new(),
        }],
        None,
    )?;
    let quedan: Vec<Json> = d
        .leer_mensajes()
        .into_iter()
        .filter(|m| kotlin::chat_de(m) != chat)
        .collect();
    d.escribir_mensajes(&quedan)?;
    let proyectos: Vec<Json> = d
        .leer_proyectos()
        .into_iter()
        .filter(|p| kotlin::cadena(p, "id") != Some(chat))
        .collect();
    d.escribir_proyectos(&proyectos)
}

/// **Desarchivar en el «movil» de las pruebas**: todo vuelve tal cual.
#[cfg(any(test, feature = "simulador"))]
pub fn desarchivar_en_android(
    d: &crate::disco_android::DiscoAndroid,
    chat: &str,
) -> io::Result<()> {
    use crate::disco::Disco;
    let raiz = d.raiz();
    let Some(c) = de(&raiz, chat) else {
        return Ok(());
    };
    let ms = mensajes_de(&raiz, &c)?;
    let mut todos = d.leer_mensajes();
    // De vuelta a su forma local (con las rutas del telefono).
    for m in ms {
        let local = Json::analizar(&d.a_local(chat, m.a_texto()))
            .ok()
            .and_then(|j| kotlin::normalizar_mensaje(&j))
            .unwrap_or(m);
        todos.push(local);
    }
    d.escribir_mensajes(&todos)?;
    if let Some(p) = c
        .proyecto_portatil
        .as_deref()
        .and_then(kotlin::proyecto_de_texto)
    {
        d.guardar_proyecto(&p)?;
    }
    quitar(&raiz, &BTreeSet::from([chat.to_string()]))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_indice_de_android_se_lee_tal_cual_y_vuelve_con_los_mismos_nombres() {
        // Como lo escribe kotlinx con `encodeDefaults = true`.
        let android = r#"{"version":1,"chats":[{"id":"p-obra","nombre":"Obra","archivado":1765500000000,"mensajes":2,"ultimo":1765400000000,"conProyecto":true,"archivos":[{"ruta":"guardados/foto.jpg","bytes":3,"sha256":"abc","propio":false}],"apuntes":[{"sena":"u1","creado":1,"tocado":1,"resumen":"r"}],"inventario":[{"ruta":"guardados/foto.jpg","resumen":"x","bytes":3,"tocado":5}],"proyectoPortatil":"{\"id\":\"p-obra\"}","clave":"p-obra-0123456789","cosaNueva":7}]}"#;
        let i: IndiceDeArchivados = serde_json::from_str(android).unwrap();
        let c = &i.chats[0];
        assert_eq!(c.id, "p-obra");
        assert!(c.con_proyecto);
        assert!(!c.archivos[0].propio);
        assert_eq!(c.apuntes[0].sena, "u1");
        assert_eq!(c.inventario[0].tocado, 5);
        assert_eq!(c.proyecto_portatil.as_deref(), Some(r#"{"id":"p-obra"}"#));
        assert_eq!(c.bytes(), 3);
        assert_eq!(
            c.entrada(MENSAJES),
            "chats/p-obra-0123456789/mensajes.jsonl"
        );
        let vuelta = serde_json::to_string(&i).unwrap();
        for campo in [
            "\"conProyecto\":true",
            "\"proyectoPortatil\":",
            "\"propio\":false",
            "\"version\":1",
            "\"clave\":",
        ] {
            assert!(vuelta.contains(campo), "{campo} en {vuelta}");
        }
        // Lo que falta toma lo de Kotlin: `propio` a verdad, version 1.
        let corto: IndiceDeArchivados =
            serde_json::from_str(r#"{"chats":[{"id":"a","archivos":[{"ruta":"x"}]}]}"#).unwrap();
        assert_eq!(corto.version, 1);
        assert!(corto.chats[0].archivos[0].propio);
    }

    #[test]
    fn lo_ya_comprimido_entra_sin_recomprimir() {
        for n in [
            "a/b/foto.JPG",
            "v.mp4",
            "doc.pdf",
            "x.docx",
            "pins/draw/d1.excalidraw.gz",
        ] {
            assert!(sin_comprimir(n), "{n}");
        }
        for n in [
            "mensajes.jsonl",
            "nota.md",
            "proyectos/a.b/sinextension",
            "tabla.json",
        ] {
            assert!(!sin_comprimir(n), "{n}");
        }
    }

    #[test]
    fn la_clave_es_limpia_y_distinta_cada_vez() {
        let a = clave_de("chat raro/ñ", 1);
        let b = clave_de("chat raro/ñ", 2);
        assert!(a.starts_with("chat_raro__-"), "{a}");
        assert_ne!(a, b);
        assert!(
            a.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        );
    }

    #[test]
    fn el_texto_de_no_viaja_es_el_de_android() {
        assert!(es_no_viaja(NO_VIAJA));
        assert!(!es_no_viaja(crate::turno::NO_VIAJA));
    }

    fn carpeta_de_prueba(n: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pindesk-archivados-{n}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn un_chat(raiz: &Path, id: &str, contenido: &[u8], ahora: i64) -> Nuevo {
        let f = raiz.join(format!("datos/{id}.txt"));
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, contenido).unwrap();
        let sha = crate::disco::sha256_de(&mut &contenido[..]).unwrap();
        let m = kotlin::mensaje_de_texto(&format!(
            r#"{{"id":"m-{id}","texto":"hola {id}","cuando":{ahora},"clase":"NOTA"}}"#
        ))
        .unwrap();
        Nuevo {
            chat: ChatArchivado {
                id: id.into(),
                nombre: id.to_uppercase(),
                archivado: ahora,
                mensajes: 1,
                archivos: vec![ArchivoGuardado {
                    ruta: format!("datos/{id}.txt"),
                    bytes: contenido.len() as i64,
                    sha256: sha,
                    propio: true,
                }],
                clave: clave_de(id, ahora),
                ..Default::default()
            },
            mensajes: vec![m],
            proyecto: None,
            extras: vec![(FICHA.into(), b"{}".to_vec())],
            origen: vec![f],
        }
    }

    #[test]
    fn anadir_mas_chats_los_junta_en_el_mismo_contenedor_y_quitar_los_saca() {
        let raiz = carpeta_de_prueba("juntar");
        let a = un_chat(&raiz, "a", b"aaa", 1);
        let i1 = IndiceDeArchivados {
            version: 1,
            chats: vec![a.chat.clone()],
        };
        escribir(&raiz, &i1, &[a], None).unwrap();
        assert_eq!(ids(&raiz), BTreeSet::from(["a".to_string()]));
        let b = un_chat(&raiz, "b", &[7u8; 5000], 2);
        let mut i2 = indice_seguro(&raiz).unwrap();
        i2.chats.push(b.chat.clone());
        escribir(&raiz, &i2, &[b], None).unwrap();
        assert_eq!(ids(&raiz).len(), 2);
        let ms = mensajes(&raiz, "a");
        assert_eq!(ms.len(), 1);
        assert_eq!(mensajes_por_clave(&raiz, "b").len(), 1);
        // Lo de «a» se copio entero, comprobado.
        let ca = de(&raiz, "a").unwrap();
        assert_eq!(leer_entrada(&raiz, &ca, FICHA).unwrap().unwrap(), b"{}");
        let destino = raiz.join("vuelta/a.txt");
        assert!(devolver_archivo(&raiz, &ca, &ca.archivos[0], &destino).unwrap());
        assert_eq!(std::fs::read(&destino).unwrap(), b"aaa");
        // Lo que ya esta no se pisa.
        assert!(!devolver_archivo(&raiz, &ca, &ca.archivos[0], &destino).unwrap());
        quitar(&raiz, &BTreeSet::from(["a".to_string()])).unwrap();
        assert_eq!(ids(&raiz), BTreeSet::from(["b".to_string()]));
        quitar(&raiz, &BTreeSet::from(["b".to_string()])).unwrap();
        assert!(!contenedor(&raiz).exists(), "sin ninguno, sin archivo");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_fallo_antes_de_sustituir_deja_el_de_antes_y_ningun_temporal() {
        let raiz = carpeta_de_prueba("fallo");
        let a = un_chat(&raiz, "a", b"aaa", 1);
        let i1 = IndiceDeArchivados {
            version: 1,
            chats: vec![a.chat.clone()],
        };
        escribir(&raiz, &i1, &[a], None).unwrap();
        let antes = std::fs::read(contenedor(&raiz)).unwrap();
        let b = un_chat(&raiz, "b", b"bbb", 2);
        let mut i2 = i1.clone();
        i2.chats.push(b.chat.clone());
        assert!(escribir(&raiz, &i2, &[b], Some(Paso::AntesDeSustituir)).is_err());
        assert_eq!(std::fs::read(contenedor(&raiz)).unwrap(), antes);
        assert!(!temporal(&raiz).exists());
        // Un archivo que cambia entre apuntarlo y meterlo: no cuadra, no se
        // sustituye.
        let mut c = un_chat(&raiz, "c", b"ccc", 3);
        std::fs::write(&c.origen[0], b"otra cosa").unwrap();
        c.chat.archivos[0].bytes = 3;
        let mut i3 = i1.clone();
        i3.chats.push(c.chat.clone());
        let e = escribir(&raiz, &i3, &[c], None).unwrap_err();
        assert!(e.to_string().contains("no cuadra"), "{e}");
        assert_eq!(std::fs::read(contenedor(&raiz)).unwrap(), antes);
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_contenedor_roto_no_se_reescribe() {
        let raiz = carpeta_de_prueba("roto");
        std::fs::create_dir_all(carpeta(&raiz)).unwrap();
        std::fs::write(contenedor(&raiz), b"no es un zip").unwrap();
        assert!(leer_indice(&raiz).chats.is_empty(), "para mirar, vacio");
        assert!(indice_seguro(&raiz).is_err(), "para reescribir, error");
        assert!(quitar(&raiz, &BTreeSet::new()).is_err());
        assert_eq!(std::fs::read(contenedor(&raiz)).unwrap(), b"no es un zip");
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
