//! El almacen del PC visto como la carpeta `files` de PinDesk Android.
//!
//! Es el `Disco` de sincronizar para este equipo. El movil guarda todos los
//! chats en un `guardados.jsonl`, los proyectos en `proyectos/proyectos.json`
//! y los lienzos en `pins/draw/`; el PC guarda un chat por proyecto, cada uno
//! en su carpeta. Aqui se traduce entre las dos cosas **sin cambiar como
//! guarda el PC**: el chat del PC sigue leyendo lo mismo de los mismos
//! ficheros, y el movil ve lo que esperaria ver de otro movil. El diseno,
//! con cada regla y su por que, esta en
//! `docs/superpowers/specs/2026-09-19-sincronizar-chats-design.md`.
//!
//! Las reglas, en corto:
//!
//! - **Chat ↔ ficha.** «Mensajes guardados» es la conversacion general del
//!   movil (`general`). Cada otra ficha es el chat de su proyecto, con el id
//!   de `resto["chat"]`, o el de su `proyecto.json` (lo que trajo un
//!   `.pindesk` del movil), o el suyo.
//! - **Rutas.** `pins/draw/<d>.excalidraw.gz` es `lienzos/<d>.excalidraw` de
//!   su carpeta; lo nacido aqui sale como `guardados/pc/<chat>/<ruta>`; lo
//!   demas del movil se guarda en `android/<ruta>` de la carpeta del chat.
//! - **Texto.** Lo que llega se guarda tal cual, con `pixpin:files/` dentro:
//!   asi sale igual que entro y su resumen no cambia. Al salir solo se
//!   reescribe lo nacido aqui con ruta relativa.

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use pindesk_sincro::canonico::Json;
use pindesk_sincro::diario::{self, Diario};
use pindesk_sincro::disco::{
    self, Cambio, Disco, GENERAL, Identidad, NOMBRE_GENERAL, PORTATIL, escribir_atomico, limpio,
};
use pindesk_sincro::enlazados::es_chat_de_base;
use pindesk_sincro::kotlin;
use pindesk_sincro::mensajes::{Aparato, Chat};

use crate::almacen::{self, Ficha, Indice};

/// La marca de una ficha que ya se sincroniza: `completar_hojas` no le
/// inventa mensajes, que el movil no tiene y tomaria por nuevos.
pub const MARCA_SINCRO: &str = "sincro";
/// Donde se guarda el id de chat de una ficha cuando no es el suyo.
pub const MARCA_CHAT: &str = "chat";
/// **Archivado, en la ficha de un proyecto nacido aqui**, el que no tiene
/// `proyecto.json` donde apuntarlo (la pantalla de Proyectos lo escribe con
/// este nombre). Sale al movil como el `archivado` de su `Proyecto`; en
/// cuanto el proyecto tiene `proyecto.json`, la verdad es ese.
pub const MARCA_ARCHIVADO: &str = "archivado";

/// Si la ficha lleva la marca de archivado.
fn archivado_en_ficha(f: &Ficha) -> bool {
    f.resto.get(MARCA_ARCHIVADO).and_then(|v| v.as_bool()) == Some(true)
}

#[path = "vista/asistente_unico.rs"]
mod asistente_unico;

/// El `Disco` de este equipo.
pub struct DiscoPc {
    raiz: PathBuf,
    avisos: Option<Box<dyn Fn(Cambio) + Send + Sync>>,
    /// El mapa de chats, por la firma del indice (tamano y fecha): cada ruta
    /// de archivo lo necesita, y rehacerlo es leer el indice y el
    /// `proyecto.json` de cada ficha.
    mapa: std::sync::Mutex<Option<(Firma, Vec<Sello>, Leido)>>,
    /// Los resumenes que ya tiene el almacen (S4), si se le dieron.
    resumenes: Option<ResumenesGuardados>,
}

/// **Los resumenes SHA que ya tiene el almacen de una ficha** (S4, la
/// columna `sha` de la sombra SQLite): codigo unico → (huella de la linea
/// cruda, resumen). `None` si el almacen no sirve esa ficha ahora. Lo pone
/// la app (`pindesk_almacen`), que este crate no conoce.
pub type ResumenesGuardados =
    std::sync::Arc<dyn Fn(&str) -> Option<HashMap<String, (u64, String)>> + Send + Sync>;

/// La huella de una linea cruda de `guardados.jsonl` (FNV-1a de 64 bits):
/// un resumen guardado solo vale para la linea exacta de la que salio.
pub fn huella_de_linea(linea: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in linea.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

type Firma = (u64, Option<std::time::SystemTime>);
/// Una ficha dudosa y como estaba su `proyecto.json`.
type Sello = (String, Option<Firma>, bool);
/// Cada chat con su ficha.
type Mapa = Vec<(String, Ficha)>;

impl DiscoPc {
    pub fn nuevo(raiz: &Path) -> DiscoPc {
        DiscoPc {
            raiz: raiz.to_path_buf(),
            avisos: None,
            mapa: std::sync::Mutex::new(None),
            resumenes: None,
        }
    }

    /// Con los resumenes que ya guarda el almacen (S4): `apuntes` no
    /// recalcula el SHA de una linea que no cambio desde que se guardo.
    pub fn con_resumenes(mut self, f: ResumenesGuardados) -> DiscoPc {
        self.resumenes = Some(f);
        self
    }

    /// Con quien avisar de lo que se escribe (para recargar la pantalla).
    pub fn con_avisos(mut self, f: impl Fn(Cambio) + Send + Sync + 'static) -> DiscoPc {
        self.avisos = Some(Box::new(f));
        self
    }

    /// Cada chat con su ficha, en el orden del indice. El primero que pide un
    /// id de chat se lo queda; uno repetido (el mismo `.pindesk` importado
    /// dos veces) se queda con el id de su ficha.
    ///
    /// Es para ensenar: con el indice ilegible da la lista vacia (y no la
    /// recuerda). Quien vaya a borrar o a escribir, [`Self::leer_mapa`].
    pub fn mapa(&self) -> Vec<(String, Ficha)> {
        self.leer_mapa()
            .unwrap_or_else(|_| mapa_de(&self.raiz, &Indice::leer(&self.raiz)))
    }

    /// [`Self::mapa`], y un indice que esta pero no se puede leer es un
    /// error: «no hay bases» y «no se si las hay» no son lo mismo para quien
    /// va a destruir un archivo.
    ///
    /// Un `proyecto.json` danado no lo es: ese chat sale con el id de su
    /// ficha ([`Leido::dudosas`]) y los demas siguen.
    pub fn leer_mapa(&self) -> io::Result<Vec<(String, Ficha)>> {
        Ok(self.leido()?.mapa)
    }

    fn leido(&self) -> io::Result<Leido> {
        let firma = match std::fs::metadata(almacen::ruta(&self.raiz)) {
            Ok(m) => (m.len(), m.modified().ok()),
            Err(e) if e.kind() == io::ErrorKind::NotFound => (0, None),
            Err(e) => return Err(e),
        };
        if let Ok(g) = self.mapa.lock()
            && let Some((f, sellos, m)) = g.as_ref()
            && *f == firma
            && sellos.iter().all(|s| sello_de(&self.raiz, &s.0) == *s)
        {
            return Ok(m.clone());
        }
        let m = mapa_seguro(&self.raiz)?;
        if let Ok(mut g) = self.mapa.lock() {
            let sellos = m.dudosas.keys().map(|f| sello_de(&self.raiz, f));
            *g = Some((firma, sellos.collect(), m.clone()));
        }
        Ok(m)
    }

    /// Despues de escribir el indice o un `proyecto.json`: la firma podria no
    /// cambiar si dos escrituras caen en el mismo instante con el mismo largo.
    fn olvidar_mapa(&self) {
        if let Ok(mut g) = self.mapa.lock() {
            *g = None;
        }
    }

    pub fn ficha_de(&self, chat: &str) -> Option<Ficha> {
        self.mapa()
            .into_iter()
            .find(|(c, _)| c == chat)
            .map(|(_, f)| f)
    }

    /// [`Self::ficha_de`], con [`Self::leer_mapa`]. Falla si no esta y podria
    /// ser uno de los que no se sabe cual son.
    pub fn leer_ficha_de(&self, chat: &str) -> io::Result<Option<Ficha>> {
        let l = self.leido()?;
        if l.puede_ser(&self.raiz, chat) {
            return Err(no_se_sabe_cual());
        }
        Ok(l.mapa.into_iter().find(|(c, _)| c == chat).map(|(_, f)| f))
    }

    /// Si hay chats que podrian ser una base y no se sabe.
    fn hay_bases_sin_leer(&self) -> io::Result<bool> {
        Ok(self.leido()?.alguna_sin_fiar())
    }

    fn carpeta_de(&self, chat: &str) -> PathBuf {
        match self.ficha_de(chat) {
            Some(f) => almacen::carpeta(&self.raiz, &f.id),
            // Todavia sin ficha: donde la creara `asegurar_ficha` si puede.
            None => almacen::carpeta(&self.raiz, &limpio(chat)),
        }
    }

    /// La ficha de un chat, creandola si no esta. «Mensajes guardados» se
    /// crea como siempre; otra, con el id del chat si es un nombre de
    /// carpeta valido y libre, para que su carpeta se reconozca a simple
    /// vista.
    fn asegurar_ficha(&self, chat: &str, nombre: &str) -> io::Result<Ficha> {
        if let Some(f) = self.leer_ficha_de(chat)? {
            return Ok(f);
        }
        let aparato = self.identidad()?.yo;
        let aparato = crate::codigos::de_aparato(&aparato.id);
        if chat == GENERAL {
            let f = almacen::asegurar_guardados(&self.raiz, ahora(), &aparato);
            self.olvidar_mapa();
            return f;
        }
        let ficha = Indice::cambiar(&self.raiz, |indice| {
            // Otro hilo pudo crearla mientras.
            let ya = mapa_de(&self.raiz, indice);
            if let Some((_, f)) = ya.into_iter().find(|(c, _)| c == chat) {
                return Ok(f);
            }
            let valido = !chat.is_empty()
                && chat.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
                && indice.buscar(chat).is_none()
                && !almacen::carpeta(&self.raiz, chat).exists();
            let mut ficha = Ficha {
                id: if valido {
                    chat.to_string()
                } else {
                    crate::codigos::nuevo()
                },
                nombre: nombre.to_string(),
                ..Default::default()
            };
            if !valido {
                ficha
                    .resto
                    .insert(MARCA_CHAT.into(), serde_json::Value::String(chat.into()));
            }
            ficha
                .resto
                .insert(MARCA_SINCRO.into(), serde_json::Value::Bool(true));
            indice.proyectos.push(ficha.clone());
            Ok(ficha)
        })?;
        self.olvidar_mapa();
        Ok(ficha)
    }

    /// Las lineas de un chat: las que se entienden como objeto JSON (con el
    /// `proyecto` del chat puesto, que es por lo que se reconocen) y las que
    /// no, tal cual, para no perderlas al reescribir.
    ///
    /// **Un fallo de lectura no es «no hay mensajes»**: lo que se lee aqui se
    /// vuelve a escribir entero unas lineas mas abajo, asi que un error
    /// pasajero —el fichero abierto por otro, el disco ocupado— se convertiria
    /// en borrar la conversacion. Solo un fichero que de verdad NO EXISTE
    /// (un chat recien creado) cuenta como vacio; cualquier otro error sube y
    /// quien iba a escribir se para.
    fn lineas(&self, chat: &str) -> io::Result<(Vec<Json>, Vec<String>)> {
        LECTURAS_DE_CUADERNOS.fetch_add(1, Ordering::SeqCst);
        let texto = match std::fs::read_to_string(self.carpeta_de(chat).join("guardados.jsonl")) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let mut buenas = Vec::new();
        let mut crudas = Vec::new();
        for l in texto.lines().filter(|l| !l.trim().is_empty()) {
            match Json::analizar(l) {
                Ok(mut j @ Json::Objeto(_)) => {
                    kotlin::poner(&mut j, "proyecto", proyecto_de(chat));
                    buenas.push(j)
                }
                _ => crudas.push(l.to_string()),
            }
        }
        Ok((buenas, crudas))
    }

    fn escribir_lineas(&self, chat: &str, buenas: &[Json], crudas: &[String]) -> io::Result<()> {
        let mut texto = String::new();
        for j in buenas {
            texto.push_str(&j.a_texto());
            texto.push('\n');
        }
        for l in crudas {
            texto.push_str(l);
            texto.push('\n');
        }
        escribir_atomico(
            &self.carpeta_de(chat).join("guardados.jsonl"),
            texto.as_bytes(),
        )?;
        self.apuntar(chat, diario::CAMBIO);
        Ok(())
    }

    /// **Apunta en el diario de cambios que `chat` cambio** (27-oct-2026),
    /// despues de escribir, con la huella de lo suyo que se acaba de tocar:
    /// su cuaderno, su `proyecto.json` y su ficha del indice. Asi el barrido
    /// de la vuelta siguiente no lo toma por escrito sin avisar.
    fn apuntar(&self, chat: &str, accion: &str) {
        let d = self.diario();
        let virtual_ = format!("{VIRTUAL}{chat}");
        let mut v = Vec::new();
        // Sin saber si sigue en la lista no se apunta nada: el barrido de la
        // vuelta siguiente lo encontrara.
        let Ok(ficha) = self.leer_ficha_de(chat) else {
            return;
        };
        match ficha {
            // Con un id que no es de fiar, lo dira el barrido.
            Some(f) if self.leido().is_ok_and(|l| l.sin_fiar(&f.id)) => return,
            Some(f) => {
                for (nombre, k) in [
                    ("guardados.jsonl", diario::MENSAJE),
                    ("proyecto.json", diario::PROYECTO),
                ] {
                    let rel = format!("proyectos/{}/{nombre}", f.id);
                    let h = d.huella(&rel);
                    v.push(
                        diario::Apunte::nuevo(k, Some(chat), "", diario::CAMBIO)
                            .con_huella(&rel, h),
                    );
                }
                v.push(
                    diario::Apunte::nuevo(diario::PROYECTO, Some(chat), chat, accion)
                        .con_huella(&virtual_, Diario::huella_virtual(&huella_de_ficha(&f))),
                );
            }
            None => v.push(
                diario::Apunte::nuevo(diario::PROYECTO, Some(chat), chat, diario::BAJA)
                    .con_huella(&virtual_, diario::NO_ESTA.into()),
            ),
        }
        d.apuntar(v);
    }

    /// Lo que se sabe de un cuaderno sin leerlo otra vez: cuantos mensajes,
    /// el ultimo `cuando` y si tiene listas de tareas. Por su tamano y su
    /// fecha (ver [RESUMENES]); leerlo, solo si cambio.
    fn resumen_de_cuaderno(&self, chat: &str) -> io::Result<ResumenDeCuaderno> {
        let fichero = self.carpeta_de(chat).join("guardados.jsonl");
        let firma = std::fs::metadata(&fichero)
            .ok()
            .map(|m| (m.len(), m.modified().ok()));
        if let Some(f) = &firma
            && let Ok(g) = RESUMENES.lock()
            && let Some((x, r)) = g.get(&fichero)
            && x == f
        {
            return Ok(r.clone());
        }
        let (l, _) = self.lineas(chat)?;
        let r = ResumenDeCuaderno {
            mensajes: l.len() as u32,
            ultimo: l
                .iter()
                .filter_map(|m| kotlin::numero(m, "cuando"))
                .max()
                .unwrap_or(0)
                .max(0),
            tareas: l
                .iter()
                .filter_map(|m| self.portatil_de(chat, m))
                .any(|m| pindesk_sincro::prioridad::es_de_tareas(&m)),
        };
        if let Some(f) = firma
            && let Ok(mut g) = RESUMENES.lock()
        {
            g.insert(fichero, (f, r.clone()));
        }
        Ok(r)
    }

    /// Un mensaje guardado aqui, a como viaja.
    fn portatil_de(&self, chat: &str, m: &Json) -> Option<Json> {
        portatil_de_json(chat, m)
    }

    /// El proyecto de una ficha tal como lo tiene aqui, antes de hacerlo
    /// portatil.
    fn proyecto_local(&self, chat: &str, f: &Ficha) -> Json {
        let dir = almacen::carpeta(&self.raiz, &f.id);
        let mut p = std::fs::read_to_string(dir.join("proyecto.json"))
            .ok()
            .and_then(|t| Json::analizar(&t).ok())
            .filter(|j| j.como_objeto().is_some())
            .unwrap_or_else(|| {
                // Nacido aqui: se le hace uno con lo que dice la ficha. Con la
                // fecha de creacion de tocado, que no se mueve con cada
                // mensaje: si no, cada nota escrita aqui haria viajar el
                // proyecto entero.
                Json::de_valor(&serde_json::json!({"tocado": f.creado.max(0)}))
            });
        // El documento del proyecto se apunta aqui RELATIVO a su carpeta
        // (`archivos/doc-<t>.pdf`), que sobrevive a mover la carpeta. Al
        // movil le llega como ruta portatil, que es lo que su
        // `pdfOrigen` sabe traducir; y asi `alcance` lo encuentra y el PDF
        // viaja con el proyecto.
        for campo in ["pdfOrigen", "pdfLimpio"] {
            if let Some(r) = kotlin::cadena(&p, campo)
                .filter(|r| es_relativa(r))
                .map(str::to_string)
            {
                let v = format!("{PORTATIL}{}", virtual_de(chat, &r));
                kotlin::poner(&mut p, campo, Json::cadena(v));
            }
        }
        // Archivado en el PC un proyecto sin `proyecto.json`: lo dice la
        // marca de su ficha. Sin esto el movil no se enteraba (12-oct-2026).
        if archivado_en_ficha(f) {
            kotlin::poner(&mut p, "archivado", Json::booleano(true));
        }
        kotlin::poner(&mut p, "id", Json::cadena(chat));
        kotlin::poner(&mut p, "nombre", Json::cadena(f.nombre.clone()));
        if let Some(u) = &f.uid {
            kotlin::poner(&mut p, "uid", Json::cadena(u.clone()));
        }
        if f.creado > 0 {
            kotlin::poner(&mut p, "creado", Json::numero(f.creado));
        }
        if let Some(a) = &f.aparato {
            kotlin::poner(&mut p, "aparato", Json::cadena(a.clone()));
        }
        // El chat del asistente lo dice como el movil (`Proyecto.asistente`):
        // sin esto el otro aparato creaba el suyo (22-oct-2026).
        if f.es_asistente() {
            kotlin::poner(&mut p, "asistente", Json::booleano(true));
        }
        // Y el de las asignaturas (6-nov-2026), igual: el otro aparato lo
        // reconoce sin mirar el nombre (ver `asignatura`).
        if f.es_asignaturas() {
            kotlin::poner(&mut p, crate::asignatura::MARCA_CHAT, Json::booleano(true));
        }
        // La foto del chat (`avatar`, 25-oct-2026): la verdad es la ficha,
        // tambien con `proyecto.json`. Su imagen nacida aqui sale con ruta
        // portatil, y asi `alcance` la lleva con el proyecto.
        match self.avatar_al_cable(chat, f) {
            Some(a) => kotlin::poner(&mut p, crate::avatar::CLAVE, a),
            None => {
                if let Json::Objeto(o) = &mut p {
                    o.quitar(crate::avatar::CLAVE);
                }
            }
        }
        // El fondo del chat (`fondo`, 22-nov-2026), igual: la verdad es la
        // ficha, y viaja crudo (no lleva rutas).
        match crate::fondo::valor_de(f) {
            Some(v) => kotlin::poner(&mut p, crate::fondo::CLAVE, Json::de_valor(v)),
            None => {
                if let Json::Objeto(o) = &mut p {
                    o.quitar(crate::fondo::CLAVE);
                }
            }
        }
        p
    }

    /// La foto de una ficha como sale por la red: su JSON crudo (o el
    /// `logo.png` de antes) con la ruta de su imagen hecha portatil si nacio
    /// aqui.
    fn avatar_al_cable(&self, chat: &str, f: &Ficha) -> Option<Json> {
        let valor = match crate::avatar::valor_de(f) {
            Some(v) => v.clone(),
            None => crate::avatar::de_ficha_o_logo(&self.raiz, f)?.a_valor(),
        };
        let mut a = Json::de_valor(&valor);
        if let Some(r) = kotlin::cadena(&a, "ruta")
            .filter(|r| es_relativa(r))
            .map(str::to_string)
        {
            let v = format!("{PORTATIL}{}", virtual_de(chat, &r));
            kotlin::poner(&mut a, "ruta", Json::cadena(v));
        }
        Some(a)
    }
}

/// **Cuantas veces se ha leido un cuaderno entero** (`guardados.jsonl`) en
/// este proceso. Para medir lo que ahorra el diario: una vuelta sin cambios
/// con quien tambien lo lleva no lee ninguno.
static LECTURAS_DE_CUADERNOS: AtomicUsize = AtomicUsize::new(0);

/// Las lecturas de cuadernos hasta ahora (ver [LECTURAS_DE_CUADERNOS]).
pub fn lecturas_de_cuadernos() -> usize {
    LECTURAS_DE_CUADERNOS.load(Ordering::SeqCst)
}

/// Lo que se recuerda de cada cuaderno (ver [DiscoPc::resumen_de_cuaderno]).
#[derive(Debug, Clone, Default)]
struct ResumenDeCuaderno {
    mensajes: u32,
    ultimo: i64,
    tareas: bool,
}

type FirmaDeCuaderno = (u64, Option<std::time::SystemTime>);

/// Los resumenes de los cuadernos, por fichero y con la firma (tamano y
/// fecha) con que se leyeron. Del proceso: cada vuelta hace su `DiscoPc`.
static RESUMENES: std::sync::LazyLock<
    std::sync::Mutex<HashMap<PathBuf, (FirmaDeCuaderno, ResumenDeCuaderno)>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

type AdjuntosPorUid = std::sync::Arc<HashMap<String, Option<String>>>;

/// Lo de `Disco::adjuntos_por_uid` de cada cuaderno, con su firma.
static ADJUNTOS: std::sync::LazyLock<
    std::sync::Mutex<HashMap<PathBuf, (FirmaDeCuaderno, AdjuntosPorUid)>>,
> = std::sync::LazyLock::new(|| std::sync::Mutex::new(HashMap::new()));

/// Si un mensaje puede importar a los enlaces de la Mesa: lleva un archivo o
/// es un documento de registros.
fn con_enlaces(m: &Json) -> bool {
    kotlin::cadena(m, "ruta").is_some()
        || kotlin::cadena(m, "texto")
            .is_some_and(|t| pindesk_sincro::registros::es_documento(Some(t)))
}

/// Como se llama en el diario la ficha de un chat en el indice: no es un
/// archivo, pero cambia como uno (su nombre, su foto, archivado…).
const VIRTUAL: &str = "@chat/";

/// La huella de lo que una ficha del indice dice del proyecto que viaja: sin
/// lo que cambia con cada mensaje (`tocado`, `resumen`) ni lo que solo es de
/// este equipo.
fn huella_de_ficha(f: &Ficha) -> String {
    let mut v = serde_json::to_value(f).unwrap_or_default();
    if let Some(o) = v.as_object_mut() {
        for k in [
            "tocado",
            "resumen",
            "hojas",
            "sin_leer",
            "sinLeer",
            "paquete",
            "ubicacion",
            MARCA_SINCRO,
        ] {
            o.remove(k);
        }
    }
    let texto = serde_json::to_string(&v).unwrap_or_default();
    pindesk_sincro::canonico::sha256_hex(texto.as_bytes())[..16].to_string()
}

/// **Un mensaje guardado aqui, a como viaja** (el `portatil` de la
/// sincronizacion), sin la vista: lo usa tambien el almacen
/// (`pindesk-almacen`) para la columna `sha` de cada mensaje.
pub fn portatil_de_json(chat: &str, m: &Json) -> Option<Json> {
    let mut o = m.clone();
    kotlin::poner(&mut o, "proyecto", proyecto_de(chat));
    // El `Mensaje` del PC puede no llevar clase: una nota, para el movil.
    if kotlin::cadena(&o, "clase").is_none() {
        kotlin::poner(&mut o, "clase", Json::cadena("NOTA"));
    }
    if let Some(r) = kotlin::cadena(&o, "ruta").filter(|r| es_relativa(r)) {
        let v = format!("{PORTATIL}{}", virtual_de(chat, r));
        kotlin::poner(&mut o, "ruta", Json::cadena(v));
    }
    kotlin::normalizar_mensaje(&o)
}

/// El `proyecto` de un mensaje de ese chat: nulo en la general.
fn proyecto_de(chat: &str) -> Json {
    if chat == GENERAL {
        Json::Nulo
    } else {
        Json::cadena(chat)
    }
}

/// `rel` (como viaja) dentro de la carpeta de un chat.
fn en_carpeta(p: &Path, rel: &str) -> PathBuf {
    if let Some(d) = rel
        .strip_prefix("pins/draw/")
        .and_then(|x| x.strip_suffix(".excalidraw.gz"))
        .filter(|d| !d.contains('/'))
    {
        return p.join("lienzos").join(format!("{d}.excalidraw"));
    }
    if let Some(d) = rel
        .strip_prefix("pins/draw/")
        .and_then(|x| x.strip_suffix(pindesk_sincro::formato_lienzo::ALMACEN_NUEVO))
        .filter(|d| !d.contains('/'))
    {
        return p
            .join("lienzos")
            .join(format!("{d}{}", pindesk_sincro::formato_lienzo::EXTENSION));
    }
    p.join("android").join(rel)
}

/// Lo que puede enlazar una fila de la Mesa y por tanto ser de dos chats: un
/// adjunto o lo anotado sobre el. Las letras de los planos no.
fn compartible(rel: &str) -> bool {
    (rel.starts_with("guardados/") && !rel.starts_with(LETRAS_PORTATIL))
        || (rel.starts_with("pins/draw/")
            && pindesk_sincro::anotado::uid_del_nombre(rel.rsplit('/').next().unwrap_or_default())
                .is_some())
}

/// Una ruta relativa de este equipo (`archivos/x.png`), no una del movil ni
/// una absoluta.
pub(crate) fn es_relativa(r: &str) -> bool {
    !r.is_empty()
        && !r.starts_with(PORTATIL)
        && !r.starts_with('/')
        && !r.contains(':')
        && !r.contains('\\')
}

/// La ruta con que viaja un fichero nacido aqui, relativo a su carpeta.
pub fn virtual_de(chat: &str, local: &str) -> String {
    if let Some(d) = local
        .strip_prefix("lienzos/")
        .and_then(|x| x.strip_suffix(".excalidraw"))
        .filter(|d| !d.contains('/'))
    {
        return format!("pins/draw/{d}.excalidraw.gz");
    }
    // El nombre nuevo (Android 0.243, `FormatoLienzo`): `lienzos/<d>.pindesk`
    // viaja como `pins/draw/<d>.pindesk.gz`, su pareja, y nunca como el de
    // siempre (serian dos ficheros con una ruta).
    if let Some(d) = local
        .strip_prefix("lienzos/")
        .and_then(|x| x.strip_suffix(pindesk_sincro::formato_lienzo::EXTENSION))
        .filter(|d| !d.contains('/'))
    {
        return format!(
            "pins/draw/{d}{}",
            pindesk_sincro::formato_lienzo::ALMACEN_NUEVO
        );
    }
    if let Some(x) = local.strip_prefix("android/") {
        return x.to_string();
    }
    format!("guardados/pc/{}/{local}", limpio(chat))
}

fn mapa_de(raiz: &Path, indice: &Indice) -> Vec<(String, Ficha)> {
    mapa_con(raiz, indice).mapa
}

/// El mapa de lo que hay en el disco, o el fallo de leer la lista.
fn mapa_seguro(raiz: &Path) -> io::Result<Leido> {
    Ok(mapa_con(raiz, &Indice::leer_si_esta(raiz)?))
}

/// El mapa, y las fichas de las que no se sabe todo.
#[derive(Clone, Default)]
struct Leido {
    mapa: Mapa,
    /// Id de ficha → si el id de chat con que sale es de fiar. Son las que
    /// tienen un `proyecto.json` que esta y no se entiende (danado, sin
    /// permiso): salen en la lista y los demas chats siguen como si nada,
    /// pero no se sincronizan ni se borran hasta que se arregle.
    dudosas: HashMap<String, bool>,
}

impl Leido {
    fn sin_fiar(&self, ficha: &str) -> bool {
        self.dudosas.get(ficha) == Some(&false)
    }

    fn alguna_sin_fiar(&self) -> bool {
        self.dudosas.values().any(|fiable| !fiable)
    }

    /// Si `chat`, que no esta en el mapa, puede ser uno de los que salen con
    /// un id que no es de fiar: esta acordado con otro aparato, o es el que
    /// dicen sus mensajes. Tomarlo por borrado o por nuevo seria perderlo o
    /// tenerlo dos veces.
    fn puede_ser(&self, raiz: &Path, chat: &str) -> bool {
        if chat == GENERAL || !self.alguna_sin_fiar() || self.mapa.iter().any(|(c, _)| c == chat) {
            return false;
        }
        let marca = format!("\"proyecto\":{}", serde_json::json!(chat));
        acordado(raiz, chat)
            || self
                .dudosas
                .iter()
                .filter(|(_, fiable)| !**fiable)
                .any(|(id, _)| {
                    let f = almacen::carpeta(raiz, id).join("guardados.jsonl");
                    std::fs::read(f).is_ok_and(|b| {
                        String::from_utf8_lossy(&b)
                            .replace("\": \"", "\":\"")
                            .contains(&marca)
                    })
                })
    }
}

/// Las carpetas de lo acordado con cada aparato (`sincro/base/<aparato>`).
fn acuerdos(raiz: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(raiz.join("sincro").join("base"))
        .map(|l| l.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn acordado(raiz: &Path, chat: &str) -> bool {
    let nombre = format!("{}.json", limpio(chat));
    acuerdos(raiz).iter().any(|a| a.join(&nombre).is_file())
}

/// Que chat dice ser un `proyecto.json`.
enum IdDeProyecto {
    /// No hay fichero, o no lo dice: es el de su ficha.
    ElDeSuFicha,
    Este(String),
    /// Esta y no se entiende. Con el id, si aun asi se saco.
    Danado(Option<String>),
}

fn id_de_proyecto(carpeta: &Path) -> IdDeProyecto {
    let id = |t: &str| {
        let v = serde_json::from_str::<serde_json::Value>(t).ok()?;
        v.is_object()
            .then(|| v.get("id").and_then(|i| i.as_str()).map(str::to_string))
            .map(|i| i.filter(|s| !s.is_empty()))
    };
    let bytes = match std::fs::read(carpeta.join("proyecto.json")) {
        Ok(b) => b,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return IdDeProyecto::ElDeSuFicha,
        // Un proyecto en un disco desenchufado: solo se sabe su ficha.
        Err(_) if !carpeta.is_dir() => return IdDeProyecto::ElDeSuFicha,
        Err(_) => return IdDeProyecto::Danado(None),
    };
    match std::str::from_utf8(&bytes).ok().and_then(id) {
        Some(Some(i)) => IdDeProyecto::Este(i),
        Some(None) => IdDeProyecto::ElDeSuFicha,
        // Un byte estropeado en un nombre no se lleva el id.
        None => IdDeProyecto::Danado(
            id(&String::from_utf8_lossy(&bytes))
                .flatten()
                .filter(|i| !i.contains('\u{fffd}')),
        ),
    }
}

fn mapa_con(raiz: &Path, indice: &Indice) -> Leido {
    let mut leido = Leido::default();
    let mut usados = HashSet::new();
    for f in &indice.proyectos {
        let pedido = if f.es_guardados() {
            GENERAL.to_string()
        } else if let Some(c) = f.resto.get(MARCA_CHAT).and_then(|v| v.as_str()) {
            // Se sabe cual es, pero danado tampoco viaja.
            if let IdDeProyecto::Danado(_) = id_de_proyecto(&almacen::carpeta(raiz, &f.id)) {
                leido.dudosas.insert(f.id.clone(), true);
            }
            c.to_string()
        } else {
            match id_de_proyecto(&almacen::carpeta(raiz, &f.id)) {
                IdDeProyecto::ElDeSuFicha => f.id.clone(),
                IdDeProyecto::Este(i) => i,
                IdDeProyecto::Danado(Some(i)) => {
                    leido.dudosas.insert(f.id.clone(), true);
                    i
                }
                IdDeProyecto::Danado(None) => {
                    // El de una base es siempre el de su ficha; el que ya se
                    // acordo con otro aparato, tambien.
                    let fiable = es_chat_de_base(&f.id) || acordado(raiz, &f.id);
                    leido.dudosas.insert(f.id.clone(), fiable);
                    f.id.clone()
                }
            }
        };
        let chat = if usados.contains(&pedido) {
            f.id.clone()
        } else {
            pedido
        };
        if usados.insert(chat.clone()) {
            leido.mapa.push((chat, f.clone()));
        }
    }
    leido
}

/// Las fichas con su `proyecto.json` danado: ese chat no viaja.
pub fn fichas_danadas(raiz: &Path) -> Vec<String> {
    let mut v: Vec<String> = mapa_seguro(raiz)
        .map(|l| l.dudosas.into_keys().collect())
        .unwrap_or_default();
    v.sort();
    v
}

/// Como esta ahora el `proyecto.json` de una ficha dudosa: si cambia, el
/// mapa se vuelve a leer.
fn sello_de(raiz: &Path, ficha: &str) -> Sello {
    let f = almacen::carpeta(raiz, ficha).join("proyecto.json");
    let m = std::fs::metadata(&f).ok();
    (
        ficha.to_string(),
        m.map(|m| (m.len(), m.modified().ok())),
        std::fs::File::open(&f).is_ok(),
    )
}

fn no_se_sabe_cual() -> io::Error {
    io::Error::other("hay un chat con su proyecto.json danado y no se sabe cual es")
}

/// Lo escrito en un fichero, o `None` si no existe.
fn texto_si_esta(f: &Path) -> io::Result<Option<String>> {
    match std::fs::read_to_string(f) {
        Ok(t) => Ok(Some(t)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

/// **El resumen SHA con que viaja una linea de `guardados.jsonl`** del chat
/// `chat` (el de la sincronizacion, no la ficha): el mismo que calcula
/// `Disco::apuntes` aqui y `Disco.resumenDe` en Android. `None` si la
/// linea no es un objeto JSON.
pub fn resumen_de_linea(chat: &str, linea: &str) -> Option<String> {
    let mut j = Json::analizar(linea).ok()?;
    j.como_objeto()?;
    kotlin::poner(&mut j, "proyecto", proyecto_de(chat));
    portatil_de_json(chat, &j).map(|p| kotlin::resumen_de(&p))
}

/// **El chat de la sincronizacion de cada ficha** (`ficha → chat`), como lo
/// reparte la vista: «Mensajes guardados» es [`GENERAL`].
pub fn chats_por_ficha(raiz: &Path) -> HashMap<String, String> {
    mapa_de(raiz, &Indice::leer(raiz))
        .into_iter()
        .map(|(chat, f)| (f.id, chat))
        .collect()
}

/// Los chats que hay ahora en la lista. La papelera lo mira para no
/// recuperar un proyecto que ya volvio por otro lado (llego otra vez del
/// movil): seria tenerlo dos veces.
pub fn chats_vivos(raiz: &Path) -> HashSet<String> {
    mapa_de(raiz, &Indice::leer(raiz))
        .into_iter()
        .map(|(c, _)| c)
        .collect()
}

/// El id de chat de una ficha, para quien borra o marca desde fuera.
pub fn chat_de_ficha(raiz: &Path, ficha_id: &str) -> Option<String> {
    mapa_de(raiz, &Indice::leer(raiz))
        .into_iter()
        .find(|(_, f)| f.id == ficha_id)
        .map(|(c, _)| c)
}

/// [`chat_de_ficha`] para quien va a borrar o a mover archivos: no poder leer
/// la lista es un error, no «esa ficha no tiene chat», y tampoco se borra
/// nada de una de la que no se sabe que chat es.
pub fn leer_chat_de_ficha(raiz: &Path, ficha_id: &str) -> io::Result<Option<String>> {
    let l = mapa_seguro(raiz)?;
    if l.sin_fiar(ficha_id) {
        return Err(no_se_sabe_cual());
    }
    Ok(l.mapa
        .into_iter()
        .find(|(_, f)| f.id == ficha_id)
        .map(|(c, _)| c))
}

/// **Si el lienzo `dibujo` que falta en la ficha `ficha_id` va a llegar**
/// (29-nov-2026): por lo acordado de su chat con cada aparato. `unico` es el
/// codigo unico del mensaje que lo ensena. Ver `pindesk_sincro::paradero`.
pub fn paradero_del_lienzo(
    raiz: &Path,
    ficha_id: &str,
    unico: &str,
    dibujo: &str,
) -> pindesk_sincro::paradero::Paradero {
    match chat_de_ficha(raiz, ficha_id) {
        Some(chat) => {
            pindesk_sincro::paradero::paradero(&DiscoPc::nuevo(raiz).sincro(), &chat, unico, dibujo)
        }
        None => pindesk_sincro::paradero::Paradero::Pendiente,
    }
}

/// Donde esta en este equipo lo que un mensaje o un lienzo de `ficha_id`
/// senala: una ruta relativa a su carpeta, o una `pixpin:files/…` que llego
/// del movil. None si es de otro aparato (absoluta).
pub fn ruta_real(raiz: &Path, ficha_id: &str, ruta: &str) -> Option<PathBuf> {
    ruta_real_con(raiz, ficha_id, ruta, || chat_de_ficha(raiz, ficha_id))
}

/// Como [`ruta_real`], pero el chat de la ficha lo da `chat` (solo se pide
/// para una ruta `pixpin:files/…`). [`chat_de_ficha`] lee y desmenuza el
/// indice entero (y el `proyecto.json` de las fichas sin marca): quien
/// pinta lo pregunta por cada foto en cada fotograma y se lo guarda.
pub fn ruta_real_con(
    raiz: &Path,
    ficha_id: &str,
    ruta: &str,
    chat: impl FnOnce() -> Option<String>,
) -> Option<PathBuf> {
    if ruta.is_empty() {
        return None;
    }
    if let Some(rel) = ruta.strip_prefix(PORTATIL) {
        if !disco::permitida(rel) {
            return None;
        }
        let chat = chat().unwrap_or_else(|| ficha_id.to_string());
        return Some(DiscoPc::nuevo(raiz).ruta(&chat, rel));
    }
    if Path::new(ruta).is_absolute() || ruta.starts_with('/') || ruta.contains(':') {
        return None;
    }
    Some(almacen::carpeta(raiz, ficha_id).join(ruta))
}

/// **Las letras de los planos que viajan** (14-oct-2026): la ruta portatil
/// de una letra es `pixpin:files/guardados/fuentes-shx/<nombre>`, senalada
/// por un mensaje ARCHIVO del chat «Asistente» (solo aparatos propios). En
/// `guardados/` porque es donde los dos aparatos dejan viajar un fichero y
/// donde borrar el mensaje borra tambien el fichero (`adjuntosFuera`).
pub const LETRAS_PORTATIL: &str = "guardados/fuentes-shx/";
/// La carpeta de letras del usuario en la raiz del PC (`pindesk_cad::letras::CARPETA`).
pub const CARPETA_DE_LETRAS: &str = "fuentes-shx";

/// La clase de un mensaje con una tabla del movil (`Clase.TABLA`).
pub const CLASE_TABLA: &str = "TABLA";

/// **El fichero de una tabla hecha en el movil** (`Clase.TABLA` con su
/// `referencia`): `tablas/<referencia>.json` alli (`TablasEnDisco.archivo`),
/// que la sincronizacion trae a `android/tablas/` de la carpeta del chat.
/// Es la verdad de la tabla: se lee y se guarda AHI, con el mismo JSON
/// (`TablaDeCalculo`), y viaja como cualquier tabla del movil, celda a
/// celda. `None` si el mensaje no es una tabla del movil.
pub fn tabla_del_movil(
    raiz: &Path,
    ficha_id: &str,
    m: &crate::cuaderno::Mensaje,
) -> Option<PathBuf> {
    if m.clase != Some(crate::cuaderno::Clase::Otra(CLASE_TABLA.into())) {
        return None;
    }
    let referencia = m.referencia.as_deref().filter(|r| !r.trim().is_empty())?;
    let rel = format!("tablas/{}.json", limpio(referencia));
    let chat = chat_de_ficha(raiz, ficha_id).unwrap_or_else(|| ficha_id.to_string());
    Some(DiscoPc::nuevo(raiz).ruta(&chat, &rel))
}

/// **Las hojas de un Excel que el movil editaba antes del 13-oct-2026**:
/// entonces las guardaba solo en `tablas/libro-<mensaje>-<hoja>.json`
/// (`LibroDelChat`), y la sincronizacion las sigue trayendo a
/// `android/tablas/`. Hoy las hojas editadas son mensajes `tabla` del chat
/// con esa referencia (el formato unico); estos ficheros solo se LEEN, para
/// no perder lo que se edito alli, y al guardar en el PC pasan a mensajes
/// (`hoja_pin::Editable::guardar`). No se escriben ni se borran nunca.
/// En orden de hoja, hasta el primero que falte (como el movil).
pub fn tablas_viejas_del_libro(raiz: &Path, ficha_id: &str, libro_id: &str) -> Vec<PathBuf> {
    if libro_id.trim().is_empty() {
        return Vec::new();
    }
    let chat = chat_de_ficha(raiz, ficha_id).unwrap_or_else(|| ficha_id.to_string());
    let disco = DiscoPc::nuevo(raiz);
    (0..10_000)
        .map(|i| {
            disco.ruta(
                &chat,
                &format!("tablas/{}.json", limpio(&format!("libro-{libro_id}-{i}"))),
            )
        })
        .take_while(|r| r.is_file())
        .collect()
}

/// Guarda una tabla del movil en su fichero ([tabla_del_movil]), por un
/// temporal: a medias no queda nada que la sincronizacion pueda mandar.
pub fn guardar_tabla_del_movil(archivo: &Path, texto: &str) -> io::Result<()> {
    escribir_atomico(archivo, texto.as_bytes())
}

/// Al reves que [ruta_real]: la ruta portatil (`pixpin:files/…`) de un
/// fichero de este equipo que esta dentro de la carpeta de algun chat, como
/// la veria el movil. `None` si esta fuera de todas (un PDF abierto desde el
/// Explorador): no hay forma de que el movil lo encuentre.
pub fn portatil_de_ruta(raiz: &Path, fichero: &Path) -> Option<String> {
    let fichero = std::fs::canonicalize(fichero).unwrap_or_else(|_| fichero.to_path_buf());
    for (chat, f) in mapa_de(raiz, &Indice::leer(raiz)) {
        let carpeta = almacen::carpeta(raiz, &f.id);
        let carpeta = std::fs::canonicalize(&carpeta).unwrap_or(carpeta);
        let Ok(rel) = fichero.strip_prefix(&carpeta) else {
            continue;
        };
        let rel: Vec<String> = rel
            .components()
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .collect();
        let rel = rel.join("/");
        if rel.is_empty() {
            continue;
        }
        let v = virtual_de(&chat, &rel);
        return disco::permitida(&v).then(|| format!("{PORTATIL}{v}"));
    }
    None
}

/// **El PDF del proyecto en este equipo**: el que dice su `pdfOrigen`
/// (`archivos/doc-<t>.pdf` si se unio aqui, `pixpin:files/…` si llego del
/// movil) o, en un proyecto que entro por un `.pindesk`, su `documento.pdf`.
/// `None` si no tiene documento o si su fichero no esta aqui.
pub fn documento_del_proyecto(raiz: &Path, ficha_id: &str) -> Option<PathBuf> {
    let carpeta = almacen::carpeta(raiz, ficha_id);
    let origen = std::fs::read_to_string(carpeta.join("proyecto.json"))
        .ok()
        .and_then(|t| serde_json::from_str::<crate::Proyecto>(&t).ok())
        .and_then(|p| p.pdf_origen);
    if let Some(r) = origen.and_then(|o| ruta_real(raiz, ficha_id, &o))
        && r.is_file()
    {
        return Some(r);
    }
    Some(carpeta.join("documento.pdf")).filter(|r| r.is_file())
}

/// **¿Enlaza una fila de la Mesa el archivo de `m`?** Quien borra un mensaje
/// y su adjunto lo pregunta antes de tocar el fichero: lo enlazado se queda
/// en su sitio. Ante la duda, si.
pub fn enlazado(raiz: &Path, ficha_id: &str, m: &crate::cuaderno::Mensaje) -> bool {
    let Ok(leido) = mapa_seguro(raiz) else {
        return true;
    };
    if leido.sin_fiar(ficha_id) {
        return true;
    }
    let mapa = &leido.mapa;
    let Some((chat, _)) = mapa.iter().find(|(_, f)| f.id == ficha_id) else {
        // Un chat que no esta en la lista: sin bases, nadie lo enlaza.
        return leido.alguna_sin_fiar() || mapa.iter().any(|(c, _)| es_chat_de_base(c));
    };
    let Some(p) = serde_json::to_value(m)
        .ok()
        .and_then(|v| portatil_de_json(chat, &Json::de_valor(&v)))
    else {
        return true;
    };
    !pindesk_sincro::enlazados::protegidas(&DiscoPc::nuevo(raiz), chat, &[&p]).is_empty()
}

/// Unos mensajes de `ficha_id` que se acaban de escribir, antes y despues:
/// los archivos siguen a las filas que los enlazan
/// ([`pindesk_sincro::enlazados::tras_escribir`]). Sin el cerrojo del
/// cuaderno.
pub fn tras_escribir(
    raiz: &Path,
    ficha_id: &str,
    cambios: &[(
        Option<crate::cuaderno::Mensaje>,
        Option<crate::cuaderno::Mensaje>,
    )],
) {
    let chat = match leer_chat_de_ficha(raiz, ficha_id) {
        Ok(Some(c)) => c,
        Ok(None) => return,
        Err(_) => {
            // No se sabe de que chat es: que se repase despues.
            pindesk_sincro::borrados::apuntar_pendiente(&DiscoPc::nuevo(raiz));
            return;
        }
    };
    let portatil = |m: &Option<crate::cuaderno::Mensaje>| {
        let v = serde_json::to_value(m.as_ref()?).ok()?;
        portatil_de_json(&chat, &Json::de_valor(&v))
    };
    let cambios: Vec<_> = cambios
        .iter()
        .map(|(a, d)| pindesk_sincro::enlazados::Cambiado {
            antes: portatil(a),
            despues: portatil(d),
        })
        .collect();
    pindesk_sincro::enlazados::tras_escribir(&DiscoPc::nuevo(raiz), &cambios, true, ahora());
}

/// Los ficheros de `carpeta`, relativos a ella.
fn ficheros_de(carpeta: &Path) -> io::Result<Vec<String>> {
    let mut salida = Vec::new();
    let mut quedan = vec![String::new()];
    while let Some(d) = quedan.pop() {
        let l = match std::fs::read_dir(carpeta.join(&d)) {
            Ok(l) => l,
            Err(e) if e.kind() == io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        for e in l {
            let e = e?;
            let rel = format!("{d}{}", e.file_name().to_string_lossy());
            let t = e.file_type()?;
            if t.is_dir() {
                quedan.push(format!("{rel}/"));
            } else if t.is_file() {
                salida.push(rel);
            }
        }
    }
    Ok(salida)
}

/// **Antes de que las carpetas de unos chats se vayan a la papelera**: aqui
/// un archivo compartido vive en la carpeta de uno de los chats que lo usan,
/// y con ella se iria. Se copia a la de quien lo sigue usando: lo que enlaza
/// una fila de otra base, y lo que ensena otro chat y habia llegado con una
/// base que se va. (Copia, no mueve: la carpeta va entera a la papelera y
/// tiene que poder volver entera.) Si algo no se puede leer o copiar, falla
/// y no se borra nada. Devuelve cuantos copio: copiar tarda, y con alguno
/// hay que volver a mirar.
pub fn dejar_lo_que_usan_otros(d: &DiscoPc, chats: &[String]) -> io::Result<usize> {
    let vienen: Vec<(String, PathBuf)> = d
        .leer_mapa()?
        .into_iter()
        .filter(|(c, _)| chats.contains(c))
        .map(|(c, f)| (c, almacen::carpeta(&d.raiz, &f.id)))
        .collect();
    dejar_lo_de(d, &vienen)
}

/// [`dejar_lo_que_usan_otros`] hasta que no quede nada: copiar tarda, y entre
/// tanto se pudo enlazar algo mas. O desenlazar: un archivo que se fue a
/// medio copiar no es un fallo, es que hay que volver a mirar.
pub fn dejar_todo_lo_que_usan_otros(d: &DiscoPc, chats: &[String]) -> io::Result<()> {
    for vuelta in 0.. {
        match dejar_lo_que_usan_otros(d, chats) {
            Ok(0) => break,
            Ok(_) if vuelta >= 5 => break,
            Err(e) if vuelta >= 5 || e.kind() != io::ErrorKind::NotFound => return Err(e),
            _ => {}
        }
    }
    Ok(())
}

/// [`dejar_lo_que_usan_otros`] desde la carpeta donde esta cada chat, aunque
/// ya no este en la lista (o este en la papelera): lo que se enlazo mientras
/// se copiaba.
pub fn dejar_lo_de(d: &DiscoPc, vienen: &[(String, PathBuf)]) -> io::Result<usize> {
    let mapa = d.leer_mapa()?;
    let se_va = |c: &str| vienen.iter().any(|(x, _)| x == c);
    let quedan_bases =
        d.hay_bases_sin_leer()? || mapa.iter().any(|(c, _)| es_chat_de_base(c) && !se_va(c));
    let se_van_bases = vienen.iter().any(|(c, _)| es_chat_de_base(c));
    if !quedan_bases && !se_van_bases {
        return Ok(0);
    }
    // De lo que se va: cada ruta como viaja, con su fichero.
    let mut hay: Vec<(String, PathBuf)> = Vec::new();
    let mut sin = HashSet::new();
    let mut por_uid: HashMap<String, String> = HashMap::new();
    for (c, carpeta) in vienen {
        for l in ficheros_de(carpeta)? {
            let rel = virtual_de(c, &l);
            if compartible(&rel) {
                hay.push((rel, carpeta.join(l)));
            }
        }
        let suyos: Vec<Json> = texto_si_esta(&carpeta.join("guardados.jsonl"))?
            .unwrap_or_default()
            .lines()
            .filter_map(|l| Json::analizar(l).ok())
            .filter(|j| j.como_objeto().is_some())
            .filter_map(|mut j| {
                kotlin::poner(&mut j, "proyecto", proyecto_de(c));
                portatil_de_json(c, &j)
            })
            .collect();
        for (u, r) in disco::adjuntos_por_uid_de(&suyos) {
            if let Some(r) = r {
                por_uid.insert(u.clone(), r);
            }
            sin.insert(u);
        }
    }
    if hay.is_empty() {
        return Ok(0);
    }
    let uid_de = |rel: &str| {
        pindesk_sincro::anotado::uid_del_nombre(rel.rsplit('/').next().unwrap_or_default())
            .map(str::to_string)
    };
    // A que chats hay que dejarle cada ruta.
    let mut para: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    if quedan_bases {
        let uids = hay
            .iter()
            .filter_map(|(r, _)| uid_de(r))
            .chain(por_uid.keys().cloned())
            .collect();
        let rutas = hay.iter().map(|(r, _)| r.clone()).collect();
        let v = pindesk_sincro::enlazados::vivos(d, &uids, &rutas, &sin)
            .ok_or_else(|| io::Error::other("no se pudo leer lo que enlaza la Mesa"))?;
        for (r, _) in &hay {
            if let Some(c) = v.chat_de(uid_de(r).as_deref(), Some(r)) {
                para.entry(r.clone()).or_default().insert(c.to_string());
            }
        }
        for (u, c) in &v.uids {
            if let Some(r) = por_uid.get(u) {
                para.entry(r.clone()).or_default().insert(c.clone());
            }
        }
    }
    if se_van_bases {
        for (c, _) in mapa.iter().filter(|(c, _)| !se_va(c)) {
            let suyos = d.adjuntos_por_uid(c)?;
            let rutas: HashSet<&String> = suyos.values().flatten().collect();
            for (r, _) in &hay {
                if rutas.contains(r) || uid_de(r).is_some_and(|u| suyos.contains_key(&u)) {
                    para.entry(r.clone()).or_default().insert(c.clone());
                }
            }
        }
    }
    let mut copiados = 0;
    for (rel, origen) in &hay {
        // Una vez basta: los demas lo ven alli si es de una base.
        for c in para.get(rel).into_iter().flatten() {
            let Some((_, f)) = mapa.iter().find(|(x, _)| x == c) else {
                continue;
            };
            let destino = en_carpeta(&almacen::carpeta(&d.raiz, &f.id), rel);
            let suya = d.ruta_propia(c, rel);
            if (suya.is_file() && suya != *origen) || destino.exists() {
                continue;
            }
            pindesk_sincro::borrados::copiar_entero(origen, &destino)?;
            copiados += 1;
            if let Some(l) = d.local_de(c, rel) {
                d.diario().archivo(&l);
            }
        }
    }
    Ok(copiados)
}

/// **Lo que [`dejar_lo_que_usan_otros`] dejo con las bases sobra cuando el
/// chat vuelve**: se quita de sus carpetas lo que es identico, byte a byte, a
/// lo que `chat` tiene ya en la suya (las filas lo ven ahi, `dueno`). Lo que
/// cambio entretanto se queda: es lo que ve la fila.
pub fn quitar_copias_repetidas(d: &DiscoPc, chat: &str) -> io::Result<()> {
    let mapa = d.leer_mapa()?;
    let Some((_, f)) = mapa.iter().find(|(c, _)| c == chat) else {
        return Ok(());
    };
    let carpeta = almacen::carpeta(&d.raiz, &f.id);
    for l in ficheros_de(&carpeta)? {
        let rel = virtual_de(chat, &l);
        if !compartible(&rel) {
            continue;
        }
        let suya = carpeta.join(l);
        for (_, b) in mapa.iter().filter(|(c, _)| c != chat && es_chat_de_base(c)) {
            let copia = en_carpeta(&almacen::carpeta(&d.raiz, &b.id), &rel);
            if copia.is_file() && pindesk_sincro::borrados::iguales(&suya, &copia)? {
                std::fs::remove_file(&copia)?;
            }
        }
    }
    Ok(())
}

/// Deja marca de unos mensajes que se quitaron del chat de `ficha_id`: sin
/// ella, la vuelta siguiente los traeria otra vez del otro aparato.
pub fn anotar_borrados(
    raiz: &Path,
    ficha_id: &str,
    quitados: &[crate::cuaderno::Mensaje],
    cuando: i64,
) -> io::Result<()> {
    let Some(chat) = leer_chat_de_ficha(raiz, ficha_id)? else {
        return Ok(());
    };
    let d = DiscoPc::nuevo(raiz);
    let portatiles: Vec<Json> = quitados
        .iter()
        .filter_map(|m| serde_json::to_value(m).ok())
        .filter_map(|v| d.portatil_de(&chat, &Json::de_valor(&v)))
        .collect();
    // Lo que se fue con su contenedor (una clase, un cuaderno) va junto a la
    // papelera, en una sola entrada (Android 0.246); y lo de una clase que se
    // va despues que ella, con la entrada de su clase (Android 29-nov-2026).
    let grupos = grupos_con_restos(&d, &chat, quitados);
    anotar_borrados_en_grupo(&d, &chat, &portatiles, cuando, &grupos)
}

/// [grupos_de] y, de lo que es de una clase y no va con un contenedor del
/// lote, la entrada de su clase en la papelera de `chat`
/// ([`crate::contenedores::grupos_de_restos`]).
fn grupos_con_restos(
    d: &DiscoPc,
    chat: &str,
    idos: &[crate::cuaderno::Mensaje],
) -> HashMap<String, String> {
    let grupos = grupos_de(idos);
    // La papelera solo se lee si hay restos de una clase de por medio.
    if !idos
        .iter()
        .any(|m| crate::contenedores::clave_de_clase(m).is_some() || m.responde_a.is_some())
    {
        return grupos;
    }
    let fuera: HashSet<String> = idos.iter().map(|m| m.codigo_unico()).collect();
    crate::contenedores::grupos_de_restos(idos, grupos, &clases_en_la_papelera(d, chat, &fuera))
}

/// **Las clases que hay en la papelera de `chat`**
/// ([`crate::contenedores::ClasesEnLaPapelera`]); lo de `fuera` (codigos
/// unicos) no cuenta.
pub fn clases_en_la_papelera(
    d: &DiscoPc,
    chat: &str,
    fuera: &HashSet<String>,
) -> crate::contenedores::ClasesEnLaPapelera {
    let tirados: Vec<(crate::cuaderno::Mensaje, String, Option<String>)> =
        pindesk_sincro::borrados::papelera(d)
            .into_iter()
            .filter(|t| t.chat == chat)
            .filter_map(|t| Some((serde_json::from_str(&t.mensaje).ok()?, t.uid, t.grupo)))
            .collect();
    crate::contenedores::ClasesEnLaPapelera::de(
        tirados
            .iter()
            .map(|(m, u, g)| (m, u.as_str(), g.as_deref())),
        fuera,
    )
}

/// **Que restos de clases se pueden recoger sin dudar** en `mensajes` (el
/// chat `chat`), con lo que dice el disco (`LoDelChat.restosDeClasesBorradas`,
/// Android 29-nov-2026): la clase se borro si su carpeta de grabacion esta
/// en la papelera, o (si su nota ya no esta en el chat) si la nota dejo su
/// marca de borrado o esta en la papelera. Lo que lleva un aviso de
/// «borrado en otro aparato» o se devolvio a proposito, no se toca. Ver
/// [`crate::contenedores::restos_de_clases_borradas`].
pub fn restos_de_clases_borradas(
    d: &DiscoPc,
    chat: &str,
    mensajes: &[crate::cuaderno::Mensaje],
) -> Vec<crate::cuaderno::Mensaje> {
    if !mensajes
        .iter()
        .any(|m| crate::contenedores::clave_de_clase(m).is_some())
    {
        return Vec::new();
    }
    let avisos: HashSet<String> = pindesk_sincro::borrados::avisos(d)
        .into_iter()
        .filter(|a| a.chat == chat)
        .filter_map(|a| a.uid)
        .collect();
    let marcas: HashSet<String> = d
        .marcas()
        .into_iter()
        .filter(|mk| mk.chat == chat)
        .filter_map(|mk| mk.uid)
        .collect();
    let papelera = clases_en_la_papelera(d, chat, &HashSet::new());
    let vivos: HashSet<&str> = mensajes.iter().map(|m| m.id.as_str()).collect();
    crate::contenedores::restos_de_clases_borradas(
        mensajes,
        |m| {
            m.resto
                .get(pindesk_sincro::borrados::DEVUELTO)
                .is_some_and(|v| !v.is_null())
                || avisos.contains(&m.codigo_unico())
        },
        |voz, viva| {
            papelera.carpeta_tirada(voz)
                || (!viva
                    && !vivos.contains(voz)
                    && (marcas.contains(&kotlin::codigo_de(&format!("m:{voz}")))
                        || papelera.nota_tirada(voz)))
        },
    )
}

/// **Recoge lo que dejaron sueltas las clases borradas** en el chat de
/// `ficha_id` (`LoDelChat.recogerRestosDeClases`, Android 29-nov-2026): al
/// abrir el chat, las piezas de una clase **que se sabe borrada**
/// ([restos_de_clases_borradas]) se van tambien, a la papelera con la
/// entrada de su clase (restaurarla las devuelve con ella), y su borrado
/// viaja a los demas aparatos como cualquier otro. Lo dudoso se queda.
/// Devuelve lo que se recogio.
pub fn recoger_restos_de_clases(
    raiz: &Path,
    ficha_id: &str,
    ahora: i64,
) -> io::Result<Vec<crate::cuaderno::Mensaje>> {
    let Some(chat) = leer_chat_de_ficha(raiz, ficha_id)? else {
        return Ok(Vec::new());
    };
    let carpeta = almacen::carpeta(raiz, ficha_id);
    let cuaderno = match crate::cuaderno::Cuaderno::leer_de(&carpeta) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let d = DiscoPc::nuevo(raiz);
    let restos = restos_de_clases_borradas(&d, &chat, &cuaderno.mensajes);
    if restos.is_empty() {
        return Ok(Vec::new());
    }
    let ids: BTreeSet<String> = restos.iter().map(|m| m.id.clone()).collect();
    // `quitar` vuelve a leer con el cerrojo: solo se van los que siguen.
    let quitados = crate::cuaderno::quitar(&carpeta, &ids)?;
    if !quitados.is_empty() {
        anotar_borrados(raiz, ficha_id, &quitados, ahora)?;
    }
    Ok(quitados)
}

/// **«Deshacer» un borrado del chat** (`LoDelChat.deshacer`, Android
/// 29-nov-2026): todo lo de `van` vuelve de la papelera de una vez (una
/// clase con su nota, su video, sus fotos, sus clips y sus comentarios, con
/// sus archivos y sus `id` de siempre, asi que vuelve agrupada). `sueltas`:
/// las fotos que se conservaron en el chat («Conservar las fotos en el
/// chat») tal como eran: vuelven a su clase. Devuelve si volvio algo.
pub fn deshacer_borrado(
    raiz: &Path,
    ficha_id: &str,
    van: &[crate::cuaderno::Mensaje],
    sueltas: &[crate::cuaderno::Mensaje],
    ahora: i64,
) -> io::Result<bool> {
    let mut algo = false;
    if let Some(chat) = chat_de_ficha(raiz, ficha_id)
        && se_puede_deshacer(&chat)
        && !van.is_empty()
    {
        let d = DiscoPc::nuevo(raiz);
        let claves: HashSet<String> = van.iter().map(|m| m.codigo_unico()).collect();
        algo = pindesk_sincro::borrados::devolver_varios(&d, &chat, &claves, ahora)?;
    }
    let carpeta = almacen::carpeta(raiz, ficha_id);
    for f in sueltas {
        let de_antes = |clave: &str| f.resto.get(clave).cloned();
        let cambiado = crate::cuaderno::cambiar(&carpeta, &f.id, |m| {
            let mut tocado = false;
            for clave in [
                crate::contenedores::EN_GRABACION,
                crate::contenedores::PARA_GRABACION,
            ] {
                if let Some(v) = de_antes(clave)
                    && m.resto.get(clave) != Some(&v)
                {
                    m.resto.insert(clave.to_string(), v);
                    tocado = true;
                }
            }
            tocado
        })?;
        algo |= cambiado.is_some();
    }
    Ok(algo)
}

/// Si lo borrado en `chat` se puede deshacer: todo lo que no es de
/// «Enviados», que no tiene papelera (`LoDelChat.sePuedeDeshacer`).
pub fn se_puede_deshacer(chat: &str) -> bool {
    !pindesk_sincro::turno::es_local(Some(chat))
}

/// De cada `id` de `idos` al codigo unico del contenedor con que se fue
/// (`Disco.gruposDeUids`): lo que la papelera enseña junto.
pub fn grupos_de(idos: &[crate::cuaderno::Mensaje]) -> HashMap<String, String> {
    let por_id: HashMap<&str, &crate::cuaderno::Mensaje> =
        idos.iter().map(|m| (m.id.as_str(), m)).collect();
    crate::contenedores::grupos_para_la_papelera(idos, idos)
        .into_iter()
        .filter_map(|(id, de)| por_id.get(de.as_str()).map(|c| (id, c.codigo_unico())))
        .collect()
}

/// **Mover de chat no es borrar** (Android 0.245): deja marca en el chat de
/// antes (para que el otro aparato lo quite de alli) pero no pasa por la
/// papelera. El fichero adjunto ya viaja con la copia del chat nuevo.
pub fn anotar_movidos(
    raiz: &Path,
    ficha_id: &str,
    quitados: &[crate::cuaderno::Mensaje],
    cuando: i64,
) -> io::Result<()> {
    let Some(chat) = leer_chat_de_ficha(raiz, ficha_id)? else {
        return Ok(());
    };
    let d = DiscoPc::nuevo(raiz);
    let portatiles: Vec<Json> = quitados
        .iter()
        .filter_map(|m| serde_json::to_value(m).ok())
        .filter_map(|v| d.portatil_de(&chat, &Json::de_valor(&v)))
        .collect();
    let enlazadas =
        pindesk_sincro::enlazados::protegidas(&d, &chat, &portatiles.iter().collect::<Vec<_>>());
    for m in portatiles
        .iter()
        .filter(|m| pindesk_sincro::anotado::lleva_anotado(m))
    {
        d.borrar_anotado_salvo(&chat, &kotlin::unico(m), &enlazadas);
    }
    let yo = d.identidad().ok().map(|i| i.yo);
    disco::anotar_marcas_en(
        &d.sincro(),
        &disco::marcas_de_quien(&chat, &portatiles, cuando, yo.as_ref()),
    )
}

/// Lo de [anotar_borrados] con los mensajes ya portatiles y, de cada `id`,
/// el codigo unico del contenedor con que se fue (van juntos a la papelera).
pub fn anotar_borrados_en_grupo(
    d: &DiscoPc,
    chat: &str,
    portatiles: &[Json],
    cuando: i64,
    grupos: &HashMap<String, String>,
) -> io::Result<()> {
    let yo = d.identidad().ok().map(|i| i.yo);
    // **A la papelera** (Android 0.245, `Disco.aLaPapelera`): el mensaje con
    // su adjunto y lo anotado encima, movidos, 30 dias. Lo que otro mensaje
    // que se queda sigue nombrando no se mueve.
    let en_papelera = !pindesk_sincro::turno::es_local(Some(chat));
    let idos: Vec<&Json> = portatiles.iter().collect();
    let enlazadas = pindesk_sincro::enlazados::protegidas(d, chat, &idos);
    // Si no se puede leer lo que queda, puede que lo nombre: no se mueve.
    let leidos = if en_papelera {
        d.mensajes(chat).ok()
    } else {
        Some(Vec::new())
    };
    let mut quedan: HashSet<String> = if en_papelera {
        leidos
            .as_deref()
            .unwrap_or(portatiles)
            .iter()
            .filter_map(|m| kotlin::cadena(m, "ruta"))
            .filter_map(|r| r.strip_prefix(PORTATIL))
            .map(str::to_string)
            .collect()
    } else {
        HashSet::new()
    };
    // Ni lo que enlaza una fila de la Mesa (v3, decision 4).
    quedan.extend(enlazadas.iter().cloned());
    for m in portatiles {
        let metido = en_papelera
            && pindesk_sincro::borrados::meter(
                d,
                chat,
                m,
                cuando,
                yo.as_ref().map(|y| y.id.as_str()),
                yo.as_ref().map(|y| y.nombre.as_str()),
                &quedan,
                cuando,
                kotlin::cadena(m, "id")
                    .and_then(|id| grupos.get(id))
                    .map(String::as_str),
            )
            .is_ok();
        // Lo anotado sobre ellos se va con ellos (`MensajesStore.borrarAdjunto(m)`, v0.96).
        // De una nota, sus comentarios (30-sep).
        if !metido && pindesk_sincro::anotado::lleva_anotado(m) {
            d.borrar_anotado_salvo(chat, &kotlin::unico(m), &enlazadas);
        }
    }
    // La marca lleva su testigo y quien borro (Android 0.245): con ella el
    // otro aparato sabe si lo que tiene es lo que se borro, y dice
    // «Borrado en ‹este PC›».
    disco::anotar_marcas_en(
        &d.sincro(),
        &disco::marcas_de_quien(chat, portatiles, cuando, yo.as_ref()),
    )
}

/// **Limpia el buzon del chat de `ficha_id`**: quita lo que ya caduco
/// (`cuaderno::caducados`), con su marca de borrado y su adjunto, como hace
/// el movil al abrir el chat (`MensajesActivity.cargar`). Devuelve lo que
/// quito.
///
/// La marca es lo que hace que no vuelva: sin ella, la siguiente vuelta lo
/// traeria otra vez de un aparato que aun no lo hubiera limpiado. El
/// adjunto se va solo si es de `guardados/` y ningun mensaje que se queda lo
/// sigue senalando (lo mismo que al aplicar un borrado que llega).
///
/// Es lo que deja limpio el disco de un PC que nunca quitaba nada del buzon
/// (21-nov-2026): los APK y los zip del dueno se quedaban con su «llego →
/// se va» mucho despues de irse del movil.
pub fn limpiar_el_buzon(
    raiz: &Path,
    ficha_id: &str,
    ahora: i64,
) -> io::Result<Vec<crate::cuaderno::Mensaje>> {
    let carpeta = almacen::carpeta(raiz, ficha_id);
    let cuaderno = match crate::cuaderno::Cuaderno::leer_de(&carpeta) {
        Ok(c) => c,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let ids: BTreeSet<String> = crate::cuaderno::caducados(&cuaderno.mensajes, ahora)
        .into_iter()
        .map(|m| m.id.clone())
        .filter(|id| !id.is_empty())
        .collect();
    if ids.is_empty() {
        return Ok(Vec::new());
    }
    // Antes de quitar nada: sin saber de que chat es no habria marca.
    let chat = leer_chat_de_ficha(raiz, ficha_id)?;
    // `quitar` vuelve a leer con el cerrojo: si algo cambio entre medias,
    // solo se van los que siguen alli.
    let quitados = crate::cuaderno::quitar(&carpeta, &ids)?;
    if quitados.is_empty() {
        return Ok(quitados);
    }
    anotar_borrados(raiz, ficha_id, &quitados, ahora)?;
    if let Some(chat) = chat {
        let d = DiscoPc::nuevo(raiz);
        let portatil = |m: &crate::cuaderno::Mensaje| {
            serde_json::to_value(m)
                .ok()
                .and_then(|v| d.portatil_de(&chat, &Json::de_valor(&v)))
        };
        let idos: Vec<Json> = quitados.iter().filter_map(portatil).collect();
        let quedan: Vec<Json> = cuaderno
            .mensajes
            .iter()
            .filter(|m| !ids.contains(&m.id))
            .filter_map(portatil)
            .collect();
        let enlazadas =
            pindesk_sincro::enlazados::protegidas(&d, &chat, &idos.iter().collect::<Vec<_>>());
        d.borrar_adjuntos(&chat, &idos, &quedan, &enlazadas);
    }
    Ok(quitados)
}

/// **Limpia el buzon de todos los chats** ([limpiar_el_buzon] en cada
/// ficha del indice) y devuelve cuantos se fueron.
///
/// El movil limpia el buzon entero al entrar (`MensajesActivity.cargar`:
/// `almacen.leer()` son todos los chats, y lo quitado deja marca y va a la
/// papelera por `MensajesStore.reescribir`); el PC solo limpiaba el chat que
/// se abria, asi que lo de los chats que no se abrian seguia aqui con su
/// «llego → se va» (29-nov-2026, el dueno: «varios mensajes que debieron
/// desaparecer y nada hasta ahora»). Un chat que falla no para a los demas.
pub fn limpiar_los_buzones(raiz: &Path, ahora: i64) -> io::Result<usize> {
    let indice = almacen::Indice::leer_si_esta(raiz)?;
    let mut idos = 0;
    let mut fallo = None;
    for f in &indice.proyectos {
        match limpiar_el_buzon(raiz, &f.id, ahora) {
            Ok(v) => idos += v.len(),
            Err(e) => fallo = Some(e),
        }
    }
    match fallo {
        Some(e) if idos == 0 => Err(e),
        _ => Ok(idos),
    }
}

/// La huella de un cuaderno: cuando se toco y cuanto pesa.
type Huella = (std::time::SystemTime, u64);

/// Los cuadernos que quedaron sellados, con el aparato con que se sellaron y
/// su huella de entonces. Del proceso y no de un `DiscoPc` (cada vuelta hace
/// el suyo).
static SELLADOS: std::sync::Mutex<Vec<(PathBuf, String, Huella)>> =
    std::sync::Mutex::new(Vec::new());

fn huella_de(fichero: &Path) -> Option<Huella> {
    let m = std::fs::metadata(fichero).ok()?;
    Some((m.modified().ok()?, m.len()))
}

/// Si `fichero` sigue como quedo al sellarlo con `aparato`.
fn ya_sellado(fichero: &Path, aparato: &str) -> bool {
    let Some(h) = huella_de(fichero) else {
        return false;
    };
    SELLADOS
        .lock()
        .map(|v| {
            v.iter()
                .any(|(f, a, x)| f == fichero && a == aparato && *x == h)
        })
        .unwrap_or(false)
}

/// Apunta que `fichero` queda sellado con `aparato`, con su huella de ahora.
fn apuntar_sellado(fichero: &Path, aparato: &str) {
    let Some(h) = huella_de(fichero) else {
        return;
    };
    if let Ok(mut v) = SELLADOS.lock() {
        v.retain(|(f, _, _)| f != fichero);
        v.push((fichero.to_path_buf(), aparato.to_string(), h));
    }
}

fn ahora() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn nombre_del_equipo() -> String {
    std::env::var("COMPUTERNAME").unwrap_or_else(|_| "PinDesk".into())
}

/// La ficha guardada, al cable: con su tipo y lo que no se conoce (el
/// `resto`), que viaja tal cual.
fn al_cable(a: &crate::identidad::Aparato) -> Aparato {
    Aparato {
        id: a.id.clone(),
        nombre: a.nombre.clone(),
        letra: a.letra.clone(),
        desde: a.desde,
        tipo: a.tipo.clone(),
        resto: a.resto.clone(),
    }
}

impl Disco for DiscoPc {
    fn raiz(&self) -> PathBuf {
        self.raiz.clone()
    }

    /// Lo que escribe la app en un chat apunta su cuaderno como un archivo
    /// (`cuaderno::apuntar_en_el_diario`): se escribio, sin decir que.
    fn cambiados_en_el_diario(&self, chat: &str, desde: i64) -> Option<diario::CambiadosDesde> {
        let mut c = self.diario().cambiados_desde(chat, desde)?;
        if let Some(f) = self.ficha_de(chat) {
            let rel = format!("proyectos/{}/guardados.jsonl", f.id);
            c.sin_decir_cual |= self.diario().archivo_tocado_desde(&rel, desde);
        }
        Some(c)
    }

    fn identidad(&self) -> io::Result<Identidad> {
        let i = crate::identidad::Identidad::leer_o_crear(&self.raiz, &nombre_del_equipo())?;
        Ok(Identidad {
            yo: al_cable(&i.yo),
            codigo: i.codigo.clone(),
            miembros: i.miembros.iter().map(al_cable).collect(),
            bajas: i.bajas.clone(),
        })
    }

    /// Lo que no conoce el cable (el `resto` de la identidad y de este
    /// aparato) se conserva.
    fn guardar_identidad(&self, i: &Identidad) -> io::Result<()> {
        let actual = crate::identidad::Identidad::leer_o_crear(&self.raiz, &nombre_del_equipo())?;
        // Lo guardado que no se conoce, mas lo que trae la ficha del cable
        // (que manda: es lo de ahora).
        let del_cable = |a: &Aparato, mut resto: serde_json::Map<String, serde_json::Value>| {
            resto.extend(a.resto.clone());
            crate::identidad::Aparato {
                id: a.id.clone(),
                nombre: a.nombre.clone(),
                letra: a.letra.clone(),
                desde: a.desde,
                tipo: a.tipo.clone(),
                resto,
            }
        };
        crate::identidad::Identidad {
            yo: del_cable(&i.yo, actual.yo.resto.clone()),
            codigo: i.codigo.clone(),
            miembros: i
                .miembros
                .iter()
                .map(|m| {
                    let resto = actual
                        .miembros
                        .iter()
                        .find(|x| x.id == m.id)
                        .map(|x| x.resto.clone())
                        .unwrap_or_default();
                    del_cable(m, resto)
                })
                .collect(),
            bajas: i.bajas.clone(),
            resto: actual.resto,
        }
        .guardar(&self.raiz)
    }

    fn avisar(&self, c: Cambio) {
        if let Some(f) = &self.avisos {
            f(c);
        }
    }

    fn chats_del_asistente(&self) -> std::collections::BTreeSet<String> {
        self.mapa()
            .into_iter()
            .filter(|(_, f)| f.es_asistente())
            .map(|(c, _)| c)
            .collect()
    }

    /// Los archivados y, mientras haya un `proyecto.json` danado, ese chat:
    /// no viaja, ni con el id de su ficha ni con el suyo, y los demas si. Asi
    /// el otro aparato no lo toma por nuevo ni por borrado.
    fn archivados(&self) -> BTreeSet<String> {
        let mut salida = pindesk_sincro::archivados::ids(&self.raiz);
        let Ok(leido) = self.leido() else {
            return salida;
        };
        let dudoso = |f: &Ficha| leido.dudosas.contains_key(&f.id);
        salida.extend(
            leido
                .mapa
                .iter()
                .filter(|(c, f)| c != GENERAL && dudoso(f))
                .map(|(c, _)| c.clone()),
        );
        if leido.alguna_sin_fiar() {
            // Lo acordado que ya no se encuentra: uno de ellos es el suyo.
            let estan: HashSet<String> = leido.mapa.iter().map(|(c, _)| limpio(c)).collect();
            for f in acuerdos(&self.raiz)
                .iter()
                .filter_map(|a| std::fs::read_dir(a).ok())
                .flat_map(|l| l.flatten())
            {
                let nombre = f.file_name().to_string_lossy().to_string();
                if let Some(c) = nombre.strip_suffix(".json")
                    && c != GENERAL
                    && !estan.contains(c)
                {
                    salida.insert(c.to_string());
                }
            }
        }
        salida
    }

    fn archivado(&self, chat: &str) -> bool {
        self.archivados().contains(chat)
            || self.leido().is_ok_and(|l| l.puede_ser(&self.raiz, chat))
    }

    fn nombre_de_chat(&self, chat: &str) -> String {
        if chat == GENERAL {
            return NOMBRE_GENERAL.into();
        }
        self.ficha_de(chat)
            .map_or_else(|| chat.to_string(), |f| f.nombre.clone())
    }

    fn chats(&self) -> io::Result<Vec<Chat>> {
        let mapa = self.leer_mapa()?;
        // Sin leer los cuadernos que no han cambiado (27-oct-2026): el
        // catalogo se pide en cada vuelta, y con cien chats quietos eran cien
        // lecturas para no mover nada.
        let resumen = |chat: &str| -> io::Result<(u32, i64)> {
            let r = self.resumen_de_cuaderno(chat)?;
            Ok((r.mensajes, r.ultimo))
        };
        let (n, ultimo) = if mapa.iter().any(|(c, _)| c == GENERAL) {
            resumen(GENERAL)?
        } else {
            (0, 0)
        };
        let mut v = vec![Chat {
            id: GENERAL.into(),
            nombre: NOMBRE_GENERAL.into(),
            mensajes: n,
            tocado: ultimo,
        }];
        for (chat, f) in mapa.iter().filter(|(c, _)| c != GENERAL) {
            let (n, ultimo) = resumen(chat)?;
            v.push(Chat {
                id: chat.clone(),
                nombre: f.nombre.clone(),
                mensajes: n,
                tocado: f.tocado.max(ultimo),
            });
        }
        Ok(v)
    }

    fn mensajes(&self, chat: &str) -> io::Result<Vec<Json>> {
        if self.leer_ficha_de(chat)?.is_none() {
            return Ok(Vec::new());
        }
        let (l, _) = self.lineas(chat)?;
        Ok(l.iter().filter_map(|m| self.portatil_de(chat, m)).collect())
    }

    /// S4: el resumen de la columna `sha` para cada linea que sigue siendo
    /// exactamente la que se guardo (misma huella). Se comprueba uno
    /// calculandolo: si el chat de la ficha hubiera cambiado (otro
    /// `proyecto` en el portatil), no se usa ninguno.
    fn mensajes_con_resumen(&self, chat: &str) -> io::Result<Vec<(Json, Option<String>)>> {
        let Some(f) = self.leer_ficha_de(chat)? else {
            return Ok(Vec::new());
        };
        let Some(guardados) = self.resumenes.as_ref().and_then(|r| r(&f.id)) else {
            return Ok(self
                .mensajes(chat)?
                .into_iter()
                .map(|m| (m, None))
                .collect());
        };
        LECTURAS_DE_CUADERNOS.fetch_add(1, Ordering::SeqCst);
        let texto = match std::fs::read_to_string(self.carpeta_de(chat).join("guardados.jsonl")) {
            Ok(t) => t,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => return Err(e),
        };
        let mut salida = Vec::new();
        let mut comprobado = false;
        for l in texto.lines().filter(|l| !l.trim().is_empty()) {
            let Ok(mut j @ Json::Objeto(_)) = Json::analizar(l) else {
                continue;
            };
            kotlin::poner(&mut j, "proyecto", proyecto_de(chat));
            let Some(p) = self.portatil_de(chat, &j) else {
                continue;
            };
            let resumen = guardados
                .get(&kotlin::unico(&p))
                .filter(|(h, _)| *h == huella_de_linea(l))
                .map(|(_, r)| r.clone());
            if let Some(r) = &resumen
                && !comprobado
            {
                comprobado = true;
                if *r != kotlin::resumen_de(&p) {
                    return Ok(self
                        .mensajes(chat)?
                        .into_iter()
                        .map(|m| (m, None))
                        .collect());
                }
            }
            salida.push((p, resumen));
        }
        Ok(salida)
    }

    /// `Disco.alcance` y, ademas, la `ruta` EXACTA de cada mensaje y el
    /// documento del proyecto.
    ///
    /// `en_texto` (como `Rutas.enTexto` del movil) corta una ruta en `)`
    /// para no comerse el cierre de un enlace de Markdown, y aqui los
    /// adjuntos guardan su nombre de siempre: «… asesoria (1).md» se quedaba
    /// en «… asesoria (1», que no es un fichero, y el adjunto no viajaba. El
    /// movil recibia el mensaje y, al pulsarlo, «este archivo ya no esta»
    /// (1-oct-2026). El propio `guardar_adjunto` pone « (1)» al repetir
    /// nombre, asi que pasa con cualquier fichero soltado dos veces.
    fn alcance(&self, chat: &str) -> io::Result<Vec<(String, String)>> {
        let mut salida = disco::alcance_de(self, chat)?;
        let mut poner = |rel: &str, etiqueta: String| {
            if disco::permitida(rel)
                && !salida.iter().any(|(r, _)| r == rel)
                && self.ruta(chat, rel).is_file()
            {
                salida.push((rel.to_string(), etiqueta));
            }
        };
        for m in self.mensajes(chat)? {
            if let Some(rel) = kotlin::cadena(&m, "ruta").and_then(|r| r.strip_prefix(PORTATIL)) {
                poner(rel, disco::etiqueta_de(&m));
            }
        }
        if let Some(p) = self.proyecto_portatil(chat)? {
            let nombre = kotlin::cadena(&p, "nombre").unwrap_or_default().to_string();
            for campo in ["pdfOrigen", "pdfLimpio"] {
                if let Some(rel) = kotlin::cadena(&p, campo).and_then(|r| r.strip_prefix(PORTATIL))
                {
                    poner(rel, nombre.clone());
                }
            }
        }
        Ok(salida)
    }

    fn aplicar_mensajes(
        &self,
        chat: &str,
        poner: &[String],
        borrar: &[String],
        ahora: i64,
    ) -> io::Result<()> {
        if poner.is_empty() && borrar.is_empty() {
            return Ok(());
        }
        let quitar: HashSet<String> = borrar.iter().cloned().collect();
        // Lo que llega se guarda tal cual viene: con `pixpin:files/` dentro,
        // que es lo que hace que salga igual y su resumen no cambie.
        let mut llegan: Vec<Json> = poner
            .iter()
            .filter_map(|t| kotlin::mensaje_de_texto(t))
            .filter(|m| kotlin::chat_de(m) == chat)
            .collect();
        let ficha = self.asegurar_ficha(chat, chat)?;
        leer_chat_de_ficha(&self.raiz, &ficha.id)?;
        // El cerrojo solo mientras se lee y se reescribe: lo de despues avisa
        // a otros, y uno que anadiera un mensaje en este hilo se quedaria
        // esperando para siempre.
        let (salida, quitados, habia) = {
            let _cerrojo = crate::cuaderno::cerrojo();
            let (buenas, crudas) = self.lineas(chat)?;
            pindesk_sincro::enlazados::sin_perder_datos(self, &buenas, &mut llegan);
            let habia: Vec<Json> = buenas
                .iter()
                .filter(|m| con_enlaces(m))
                .filter_map(|m| self.portatil_de(chat, m))
                .collect();
            let (salida, quitados) = disco::aplicar_en_lista(buenas, chat, &llegan, &quitar);
            self.escribir_lineas(chat, &salida, &crudas)?;
            (salida, quitados, habia)
        };
        self.marcas_tras_aplicar(chat, &llegan, borrar, &quitados, ahora)?;
        let idos: Vec<Json> = quitados
            .iter()
            .filter_map(|m| self.portatil_de(chat, m))
            .collect();
        let enlazadas =
            pindesk_sincro::enlazados::protegidas(self, chat, &idos.iter().collect::<Vec<_>>());
        // Lo anotado sobre lo que se fue, con el (`Disco.aplicarMensajes`, v0.96).
        for m in quitados
            .iter()
            .filter(|m| pindesk_sincro::anotado::lleva_anotado(m))
        {
            self.borrar_anotado_salvo(chat, &kotlin::unico(m), &enlazadas);
        }
        // Y su adjunto, como el movil (`adjuntosFuera`) y como borra el chat
        // de aqui: sin esto, lo borrado en el telefono se quedaba en el disco
        // del PC (una leccion seguia en su carpeta).
        self.borrar_adjuntos(chat, &quitados, &salida, &enlazadas);
        pindesk_sincro::enlazados::tras_escribir(
            self,
            &pindesk_sincro::enlazados::cambiados(&habia, &llegan, &idos),
            true,
            ahora,
        );
        // La ficha, al dia: la lista del chat ensena lo ultimo.
        let ultimo = salida
            .iter()
            .filter_map(|m| {
                let c = kotlin::numero(m, "cuando")?;
                let v = serde_json::from_str::<crate::cuaderno::Mensaje>(&m.a_texto()).ok()?;
                // Una letra o las figuras que llegan no son «lo ultimo».
                (!crate::cuaderno::es_de_sistema(&v)).then(|| (c, v.resumen()))
            })
            .max_by_key(|(c, _)| *c);
        Indice::cambiar_ficha(&self.raiz, &ficha.id, |f| {
            if let Some((c, r)) = ultimo {
                f.tocado = f.tocado.max(c);
                f.resumen = r;
            }
            f.resto
                .insert(MARCA_SINCRO.into(), serde_json::Value::Bool(true));
        })?;
        self.olvidar_mapa();
        // El indice se toco despues del cuaderno: su huella tambien.
        self.apuntar(chat, diario::CAMBIO);
        self.avisar(Cambio::Mensajes);
        Ok(())
    }

    fn sellar(&self) -> io::Result<()> {
        // Antes de mirar que hay: si llego otro chat del asistente, se junta
        // con el de aqui y el que sobra se va como un chat borrado.
        self.unificar_asistentes()?;
        let aparato = crate::codigos::de_aparato(&self.identidad()?.yo.id);
        let leido = self.leido()?;
        for (chat, f) in &leido.mapa {
            // Sellarlo pondria a sus mensajes un chat que no es el suyo.
            if leido.sin_fiar(&f.id) {
                continue;
            }
            let _cerrojo = crate::cuaderno::cerrojo();
            // **Lo ya sellado no se vuelve a leer** (10-oct-2026): se sella en
            // cada `inventario`, dos veces por chat y por lado en cada vuelta,
            // y recorrer TODOS los cuadernos cada vez era lo que mas tardaba
            // en la vuelta de un solo chat de las tareas al instante. Un
            // cuaderno que no se ha tocado desde que quedo sellado (misma
            // fecha y tamano, mismo aparato) sigue sellado.
            let fichero = self.carpeta_de(chat).join("guardados.jsonl");
            if ya_sellado(&fichero, &aparato) {
                continue;
            }
            let (mut buenas, crudas) = self.lineas(chat)?;
            if !disco::sellar_chat(&mut buenas, &aparato).is_empty() {
                self.escribir_lineas(chat, &buenas, &crudas)?;
            }
            apuntar_sellado(&fichero, &aparato);
        }
        Ok(())
    }

    fn borrar_chat(&self, chat: &str, motivo: &str, cuando: i64, aparato: &str) -> io::Result<()> {
        // La conversacion general no es un proyecto: no se borra entera.
        if chat == GENERAL {
            return Ok(());
        }
        let Some(f) = self.leer_ficha_de(chat)? else {
            return self.anotar_lapida(chat, cuando, aparato);
        };
        leer_chat_de_ficha(&self.raiz, &f.id)?;
        // El testigo, antes de tocar nada: como era el proyecto que se borra
        // (Android 0.245, `docs/sincro-borrados.md` §2.6).
        let lapida = pindesk_sincro::borrados::lapida_al_borrar(self, chat, cuando, aparato, None);
        self.hacer_copia(chat, motivo, cuando)?;
        // Marca de cada mensaje, como `aplicarMensajes`: sin ellas volverian
        // solos en la vuelta siguiente. El cuaderno no se vacia: va entero a
        // la papelera con su carpeta, por si hay que volver.
        let todos: Vec<(String, Json)> = self.mensajes_por_clave(chat)?;
        let claves: Vec<String> = todos.iter().map(|(k, _)| k.clone()).collect();
        let mensajes: Vec<Json> = todos.into_iter().map(|(_, m)| m).collect();
        self.marcas_tras_aplicar(chat, &[], &claves, &mensajes, cuando)?;
        pindesk_sincro::borrados::marcas_del_chat_borrado(self, chat, &claves, &lapida)?;
        almacen::borrar_proyectos(&self.raiz, std::slice::from_ref(&f.id), cuando)?;
        self.olvidar_mapa();
        self.apuntar(chat, diario::BAJA);
        // `borrar_proyectos` ya dejo lapida; esta dice ademas quien lo borro,
        // con su testigo.
        disco::anotar_lapida_entera_en(&self.sincro(), &lapida)?;
        pindesk_sincro::borrados::salir_del_compartido(self, chat, cuando);
        self.avisar(Cambio::Proyectos);
        Ok(())
    }

    fn proyecto_portatil(&self, chat: &str) -> io::Result<Option<Json>> {
        if chat == GENERAL {
            return Ok(None);
        }
        let Some(f) = self.leer_ficha_de(chat)? else {
            return Ok(None);
        };
        // Si esta y no se deja leer, no es un proyecto sin documento.
        texto_si_esta(&almacen::carpeta(&self.raiz, &f.id).join("proyecto.json"))?;
        if self.leido()?.dudosas.contains_key(&f.id) {
            return Err(io::Error::other("su proyecto.json esta danado"));
        }
        let mut p = self.proyecto_local(chat, &f);
        disco::sellar_proyecto(&mut p);
        Ok(kotlin::normalizar_proyecto(&p))
    }

    fn guardar_proyecto(&self, p: &Json) -> io::Result<()> {
        let Some(nuevo) = kotlin::normalizar_proyecto(p) else {
            return Ok(());
        };
        let chat = kotlin::cadena(&nuevo, "id").unwrap_or_default().to_string();
        if chat.is_empty() || chat == GENERAL {
            return Ok(());
        }
        let nombre = kotlin::cadena(&nuevo, "nombre")
            .unwrap_or_default()
            .to_string();
        let ficha = self.asegurar_ficha(&chat, &nombre)?;
        let antes = self.proyecto_portatil(&chat)?;
        let puesto = disco::actualizado(antes.as_ref(), &nuevo);
        let dir = almacen::carpeta(&self.raiz, &ficha.id);
        escribir_atomico(&dir.join("proyecto.json"), puesto.a_texto().as_bytes())?;
        // Una hoja que ya no esta se lleva sus comentarios (30-sep).
        for uid in pindesk_sincro::anotado::hojas_quitadas(antes.as_ref(), &puesto) {
            self.borrar_anotado(&chat, &uid);
        }
        self.olvidar_mapa();
        let mut foto_cambiada = false;
        let quedo = Indice::cambiar_ficha(&self.raiz, &ficha.id, |f| {
            f.nombre = nombre;
            f.uid = kotlin::cadena(&puesto, "uid").map(str::to_string);
            f.creado = kotlin::numero(&puesto, "creado").unwrap_or(0);
            f.aparato = kotlin::cadena(&puesto, "aparato").map(str::to_string);
            f.tocado = f.tocado.max(kotlin::numero(&puesto, "tocado").unwrap_or(0));
            f.hojas = puesto
                .como_objeto()
                .and_then(|o| o.obtener("hojas"))
                .and_then(Json::como_lista)
                .map_or(0, |l| l.len() as u32);
            f.resto
                .insert(MARCA_SINCRO.into(), serde_json::Value::Bool(true));
            // Ya tiene `proyecto.json`, que dice si esta archivado: la marca
            // de la ficha diria lo contrario si el movil lo desarchivo.
            f.resto.remove(MARCA_ARCHIVADO);
            // La foto del chat que llega pasa a la ficha, que es su verdad.
            let avatar = puesto
                .como_objeto()
                .and_then(|o| o.obtener(crate::avatar::CLAVE))
                .map(Json::a_valor);
            foto_cambiada = crate::avatar::al_llegar(f, avatar.as_ref());
            // Y el fondo del chat.
            let fondo = puesto
                .como_objeto()
                .and_then(|o| o.obtener(crate::fondo::CLAVE))
                .map(Json::a_valor);
            crate::fondo::al_llegar(f, fondo.as_ref());
        })?;
        if let Some(f) = quedo.filter(|_| foto_cambiada) {
            crate::avatar::limpiar_tras_llegar(&self.raiz, &f);
        }
        self.olvidar_mapa();
        self.apuntar(&chat, diario::CAMBIO);
        self.avisar(Cambio::Proyectos);
        Ok(())
    }

    /// Donde esta `rel` para `chat`: en su carpeta o, si es un archivo que
    /// enlaza la Mesa y ya lo tiene otro chat, en la de ese ([`Self::dueno`]).
    fn ruta(&self, chat: &str, rel: &str) -> PathBuf {
        self.dueno(chat, rel).1
    }

    /// Lo que llega se guarda tal cual: `pixpin:files/` se queda dentro y
    /// quien lo lee aqui lo resuelve con [ruta_real].
    fn a_local(&self, _chat: &str, texto: String) -> String {
        texto
    }

    /// Lo que viaja en el PC: la carpeta de cada chat (`proyectos/<ficha>`)
    /// y las letras de los planos del chat «Asistente».
    fn carpetas_que_viajan(&self) -> Vec<String> {
        vec!["proyectos/".into(), format!("{CARPETA_DE_LETRAS}/")]
    }

    /// **El barrido del PC** (27-oct-2026). Aqui cada chat tiene su
    /// carpeta, asi que lo escrito sin apuntar casi siempre dice de que chat
    /// es: su cuaderno es un mensaje de ese chat, su `proyecto.json` su
    /// proyecto, y la ficha de cada chat en el indice (nombre, foto,
    /// archivado…) se mira como una cosa aparte (`@chat/<chat>`), sin lo que
    /// cambia con cada mensaje. Lo demas de una carpeta es un archivo, que el
    /// indice del diario (o la carpeta) dice de quien es. Solo las marcas de
    /// borrado y las lapidas, que son de muchos chats, son «todo».
    fn barrer(&self) -> usize {
        // Con la lista ilegible todos los chats parecerian borrados.
        let Ok(leido) = self.leido() else {
            return 0;
        };
        let mapa = &leido.mapa;
        let por_ficha: HashMap<String, String> = mapa
            .iter()
            .map(|(c, f)| (f.id.clone(), c.clone()))
            .collect();
        // De los que no se sabe cual son no se dice nada: ni que es nuevo el
        // de su ficha ni que se borro el suyo.
        let virtuales: Vec<(String, String)> = mapa
            .iter()
            .filter(|(_, f)| !leido.sin_fiar(&f.id))
            .map(|(c, f)| (format!("{VIRTUAL}{c}"), huella_de_ficha(f)))
            .collect();
        let detectado = |rel: &str, a: &str| -> Vec<diario::Apunte> {
            let de = |k: &str, c: &str| vec![diario::Apunte::nuevo(k, Some(c), "", a)];
            if let Some(c) = rel.strip_prefix(VIRTUAL) {
                if a == diario::BAJA && leido.puede_ser(&self.raiz, c) {
                    return Vec::new();
                }
                return vec![diario::Apunte::nuevo(diario::PROYECTO, Some(c), c, a)];
            }
            if rel == "proyectos/indice.json" {
                // Lo dicen las fichas, una por una.
                return Vec::new();
            }
            if rel == diario::RUTA_DE_MARCAS || rel == diario::RUTA_DE_LAPIDAS {
                return vec![diario::Apunte::nuevo(diario::TODO, None, rel, a)];
            }
            if let Some((id, dentro)) = rel
                .strip_prefix("proyectos/")
                .and_then(|r| r.split_once('/'))
                && let Some(c) = por_ficha.get(id)
            {
                match dentro {
                    "guardados.jsonl" | "proyecto.json" if leido.sin_fiar(id) => {
                        return vec![diario::Apunte::nuevo(diario::TODO, None, rel, a)];
                    }
                    "guardados.jsonl" => return de(diario::MENSAJE, c),
                    "proyecto.json" => return de(diario::PROYECTO, c),
                    _ => {}
                }
            }
            vec![diario::Apunte::nuevo(diario::ARCHIVO, None, rel, a)]
        };
        self.diario().barrer(&diario::Barrido {
            carpetas: self.carpetas_que_viajan(),
            sueltos: vec![
                diario::RUTA_DE_MARCAS.into(),
                diario::RUTA_DE_LAPIDAS.into(),
            ],
            virtuales,
            detectado: &detectado,
        })
    }

    /// De que chat es un archivo que el indice del diario no conoce: el de
    /// la carpeta donde esta (y las letras, del «Asistente»). Sin leer nada.
    fn chats_que_nombran(
        &self,
        rels: &BTreeSet<String>,
    ) -> Option<HashMap<String, BTreeSet<String>>> {
        let mapa = self.leer_mapa().ok()?;
        let asistente = mapa
            .iter()
            .find(|(_, f)| f.es_asistente())
            .map(|(c, _)| c.clone());
        let mut salida: HashMap<String, BTreeSet<String>> = HashMap::new();
        let mut filas: Option<Vec<pindesk_sincro::enlazados::FilaDeMesa>> = None;
        for rel in rels {
            let chat = if let Some((id, _)) = rel
                .strip_prefix("proyectos/")
                .and_then(|r| r.split_once('/'))
            {
                mapa.iter()
                    .find(|(_, f)| f.id == id)
                    .map(|(c, _)| c.clone())
            } else if rel.starts_with(&format!("{CARPETA_DE_LETRAS}/")) {
                asistente.clone()
            } else {
                None
            };
            if let Some(c) = chat {
                // (Mesa v3) Y las bases con una fila que lo enlaza.
                if let Some((_, dentro)) = rel
                    .strip_prefix("proyectos/")
                    .and_then(|r| r.split_once('/'))
                {
                    let portatil = virtual_de(&c, dentro);
                    if compartible(&portatil) {
                        let filas = match &filas {
                            Some(f) => f,
                            None => filas.insert(self.filas_de_mesa().ok()?),
                        };
                        let uid = pindesk_sincro::anotado::uid_del_nombre(
                            portatil.rsplit('/').next().unwrap_or_default(),
                        );
                        let suyos: Vec<String> = filas
                            .iter()
                            .filter(|f| {
                                f.texto.contains(&portatil)
                                    || uid.is_some_and(|u| f.texto.contains(u))
                            })
                            .map(|f| f.chat.clone())
                            .collect();
                        salida.entry(rel.clone()).or_default().extend(suyos);
                    }
                }
                salida.entry(rel.clone()).or_default().insert(c);
            }
        }
        Some(salida)
    }

    /// Los chats con listas de tareas, sin leer los cuadernos que no han
    /// cambiado ([DiscoPc::resumen_de_cuaderno]).
    fn chats_con_tareas(&self) -> BTreeSet<String> {
        self.mapa()
            .into_iter()
            .filter(|(c, _)| self.resumen_de_cuaderno(c).is_ok_and(|r| r.tareas))
            .map(|(c, _)| c)
            .collect()
    }

    /// Lo anotado de este chat, tambien lo que esta en la carpeta de una base
    /// que lo enlaza y llego antes (ver [`Self::dueno`]).
    fn anotado(&self, chat: &str) -> Vec<String> {
        let mut salida = self.anotado_en(chat);
        if !es_chat_de_base(chat) {
            for (c, _) in self.mapa().iter().filter(|(c, _)| es_chat_de_base(c)) {
                salida.extend(self.anotado_en(c));
            }
            salida.sort();
            salida.dedup();
        }
        salida
    }

    fn anotado_por_uid(&self, chat: &str) -> HashMap<String, Vec<(String, String)>> {
        let mut salida = HashMap::new();
        disco::juntar_anotado(&mut salida, chat, self.anotado_en(chat));
        for (c, _) in self.mapa().iter().filter(|(c, _)| c != chat) {
            disco::juntar_anotado(&mut salida, c, self.anotado_en(c));
        }
        salida
    }

    /// Las filas de todas las bases, con las lineas que no se entienden. La
    /// carpeta de una base que esta en un disco desenchufado no es «no hay
    /// filas»: es un fallo.
    fn filas_de_mesa(&self) -> io::Result<Vec<pindesk_sincro::enlazados::FilaDeMesa>> {
        let mut salida = Vec::new();
        let leido = self.leido()?;
        for (chat, f) in leido.mapa.clone() {
            // El que no se sabe cual es podria ser una base: lo que parezca
            // una fila cita todo lo que nombra.
            if leido.sin_fiar(&f.id) {
                let (buenas, crudas) = self.lineas(&chat)?;
                let filas = buenas
                    .iter()
                    .filter_map(|m| pindesk_sincro::enlazados::fila_de(&chat, m))
                    .map(|f| pindesk_sincro::enlazados::FilaDeMesa {
                        ilegible: true,
                        ..f
                    });
                salida.extend(filas);
                salida.extend(crudas.into_iter().map(|texto| {
                    pindesk_sincro::enlazados::FilaDeMesa {
                        chat: chat.clone(),
                        uid: String::new(),
                        texto,
                        ilegible: true,
                    }
                }));
                continue;
            }
            if !es_chat_de_base(&chat) {
                continue;
            }
            let carpeta = almacen::carpeta(&self.raiz, &f.id);
            if !carpeta.is_dir() && pindesk_sistema::union::es_union(&carpeta) {
                return Err(io::Error::other("la carpeta de una base no esta"));
            }
            let (buenas, crudas) = self.lineas(&chat)?;
            salida.extend(
                buenas
                    .iter()
                    .filter_map(|m| pindesk_sincro::enlazados::fila_de(&chat, m)),
            );
            salida.extend(
                crudas
                    .into_iter()
                    .map(|texto| pindesk_sincro::enlazados::FilaDeMesa {
                        chat: chat.clone(),
                        uid: String::new(),
                        texto,
                        ilegible: true,
                    }),
            );
        }
        Ok(salida)
    }

    /// Sin leer los cuadernos que no han cambiado (como
    /// [`DiscoPc::resumen_de_cuaderno`]).
    fn adjuntos_por_uid(
        &self,
        chat: &str,
    ) -> io::Result<std::sync::Arc<HashMap<String, Option<String>>>> {
        let fichero = self.carpeta_de(chat).join("guardados.jsonl");
        let firma = std::fs::metadata(&fichero)
            .ok()
            .map(|m| (m.len(), m.modified().ok()));
        if let Some(f) = &firma
            && let Ok(g) = ADJUNTOS.lock()
            && let Some((x, r)) = g.get(&fichero)
            && x == f
        {
            return Ok(r.clone());
        }
        let r = std::sync::Arc::new(disco::adjuntos_por_uid_de(&self.mensajes(chat)?));
        if let Some(f) = firma
            && let Ok(mut g) = ADJUNTOS.lock()
        {
            g.insert(fichero, (f, r.clone()));
        }
        Ok(r)
    }

    /// Un lienzo nacido aqui lleva sus fotos como `imagenes/<id>`, relativas
    /// a su carpeta: al salir se ponen como las veria el movil. Lo que ya
    /// venia del movil no se toca, ni se reescribe el texto si no hace falta.
    ///
    /// Y sale **en la forma que lee el `Scene` del movil**
    /// ([`crate::para_el_movil`]): un lienzo nacido aqui lleva los puntos
    /// como `[x, y]`, y alli eso tiraba la escena entera. Lo que ya se lee
    /// alli sale tal cual.
    /// Lo que se va junto a la papelera al aplicar un borrado que llega
    /// (Android 0.246): de cada `id`, el codigo unico de su contenedor.
    fn grupos_para_la_papelera(&self, idos: &[Json]) -> HashMap<String, String> {
        let ms: Vec<crate::cuaderno::Mensaje> = idos
            .iter()
            .filter_map(|m| serde_json::from_str(&m.a_texto()).ok())
            .collect();
        grupos_de(&ms)
    }

    fn a_portatil(&self, chat: &str, rel: &str, texto: String) -> String {
        if !pindesk_sincro::formato_lienzo::es_del_almacen(rel) {
            return texto;
        }
        let texto = self.fotos_a_portatil(&self.dueno(chat, rel).0, texto);
        crate::para_el_movil::lienzo_legible(&texto).unwrap_or(texto)
    }
}

impl DiscoPc {
    /// **En que chat esta `rel` y donde** (Mesa v3). En el movil todos los
    /// chats comparten una carpeta; aqui cada uno tiene la suya, y un archivo
    /// que enlaza una base es de dos chats: el suyo y el de la base. Se
    /// guarda **una sola vez**: si `chat` no lo tiene y otro si, es el de
    /// ese. Entre dos chats que no son de una base no se comparte nada, como
    /// siempre.
    fn dueno(&self, chat: &str, rel: &str) -> (String, PathBuf) {
        let suya = self.ruta_propia(chat, rel);
        if !compartible(rel) || suya.is_file() {
            return (chat.to_string(), suya);
        }
        let mapa = self.mapa();
        let de_base = es_chat_de_base(chat);
        for (c, f) in &mapa {
            // En la suya tambien: lo nacido en otro chat de este PC tiene
            // ahi su copia si aquel se archivo o se borro.
            if c != chat && !de_base && !es_chat_de_base(c) {
                continue;
            }
            let r = en_carpeta(&almacen::carpeta(&self.raiz, &f.id), rel);
            if r.is_file() {
                return (c.clone(), r);
            }
        }
        (chat.to_string(), suya)
    }

    /// Lo anotado que hay en la carpeta de este chat: la tinta en `lienzos/anot-…excalidraw`
    /// (`pins/draw/anot-….excalidraw.gz`, como cualquier dibujo) y el resto
    /// en `android/pins/draw/`, donde [Disco::ruta] pone lo del movil.
    fn anotado_en(&self, chat: &str) -> Vec<String> {
        let carpeta = self.carpeta_de(chat);
        let mut salida = Vec::new();
        let nombres = |dir: PathBuf| -> Vec<String> {
            std::fs::read_dir(dir)
                .map(|l| {
                    l.flatten()
                        .filter(|e| e.path().is_file())
                        .map(|e| e.file_name().to_string_lossy().to_string())
                        .collect()
                })
                .unwrap_or_default()
        };
        for n in nombres(carpeta.join("lienzos")) {
            if let Some(d) = n.strip_suffix(".excalidraw") {
                let rel = pindesk_sincro::anotado::rel(d, ".excalidraw.gz");
                if pindesk_sincro::anotado::uid_del_nombre(&format!("{d}.excalidraw.gz")).is_some()
                {
                    salida.push(rel);
                }
            }
        }
        for n in nombres(
            carpeta
                .join("android")
                .join(pindesk_sincro::anotado::CARPETA),
        ) {
            if !n.ends_with(".excalidraw.gz")
                && pindesk_sincro::anotado::uid_del_nombre(&n).is_some()
            {
                salida.push(format!("{}/{n}", pindesk_sincro::anotado::CARPETA));
            }
        }
        salida.sort();
        salida
    }

    /// `rel` en la carpeta de `chat` (y lo nacido en otro chat de este PC, en
    /// la de ese).
    fn ruta_propia(&self, chat: &str, rel: &str) -> PathBuf {
        let p = self.carpeta_de(chat);
        if let Some((c, resto)) = rel
            .strip_prefix("guardados/pc/")
            .and_then(|x| x.split_once('/'))
            && let Some((_, f)) = self.mapa().into_iter().find(|(ch, _)| limpio(ch) == c)
        {
            return almacen::carpeta(&self.raiz, &f.id).join(resto);
        }
        // Las letras de los planos del chat «Asistente» son la carpeta de
        // letras del usuario (`<raiz>/fuentes-shx`, el boton «Aa»): asi lo
        // que llega de otro aparato propio se usa al momento, y lo que se
        // borra alli se borra aqui. De otro chat, a su carpeta: inerte.
        if let Some(nombre) = rel
            .strip_prefix(LETRAS_PORTATIL)
            .filter(|n| !n.is_empty() && !n.contains('/'))
            && self.ficha_de(chat).is_some_and(|f| f.es_asistente())
        {
            return self.raiz.join(CARPETA_DE_LETRAS).join(nombre);
        }
        en_carpeta(&p, rel)
    }

    /// **El fichero adjunto de unos mensajes borrados en el otro aparato**
    /// (`Disco.aplicarMensajes`: `adjuntosFuera`, solo lo de `guardados/`).
    ///
    /// Mas prudente que el movil en dos cosas, porque aqui un mismo fichero
    /// puede tener dos usos: solo los adjuntos de verdad (archivo, imagen,
    /// voz; un lienzo o una pagina son hojas del proyecto, como dice el
    /// borrar del chat), y nunca uno que otro mensaje que se queda, o el
    /// documento del proyecto, siguen senalando.
    fn borrar_adjuntos(
        &self,
        chat: &str,
        quitados: &[Json],
        quedan: &[Json],
        enlazadas: &HashSet<String>,
    ) {
        let rel_de = |m: &Json| -> Option<String> {
            let r = kotlin::cadena(m, "ruta")?;
            match r.strip_prefix(PORTATIL) {
                Some(rel) => Some(rel.to_string()),
                None if es_relativa(r) => Some(virtual_de(chat, r)),
                None => None,
            }
        };
        let mut en_uso: HashSet<String> = quedan.iter().filter_map(rel_de).collect();
        en_uso.extend(enlazadas.iter().cloned());
        let Ok(proyecto) = self.proyecto_portatil(chat) else {
            // Sin saber cual es el documento del proyecto, no se borra nada.
            return;
        };
        if let Some(p) = proyecto {
            for campo in ["pdfOrigen", "pdfLimpio"] {
                if let Some(rel) = kotlin::cadena(&p, campo).and_then(|r| r.strip_prefix(PORTATIL))
                {
                    en_uso.insert(rel.to_string());
                }
            }
        }
        for m in quitados {
            let adjunto = matches!(
                kotlin::cadena(m, "clase"),
                Some("ARCHIVO" | "IMAGEN" | "VOZ")
            );
            let Some(rel) = rel_de(m).filter(|_| adjunto) else {
                continue;
            };
            if !rel.starts_with("guardados/") || !disco::permitida(&rel) || en_uso.contains(&rel) {
                continue;
            }
            // Como el movil (`File.delete()`): si no se deja, se queda; el
            // mensaje ya se fue y nada lo vuelve a mandar.
            if std::fs::remove_file(self.ruta(chat, &rel)).is_ok()
                && let Some(l) = self.local_de(chat, &rel)
            {
                self.diario().archivo(&l);
            }
        }
    }

    /// Las fotos de un lienzo nacido aqui (`imagenes/<id>`), como las veria
    /// el movil.
    fn fotos_a_portatil(&self, chat: &str, texto: String) -> String {
        if !texto.contains("\"imagenes/") {
            return texto;
        }
        let Ok(mut j) = Json::analizar(&texto) else {
            return texto;
        };
        let Some(Json::Objeto(files)) = j.como_objeto().and_then(|o| o.obtener("files")).cloned()
        else {
            return texto;
        };
        let mut nuevos = files.clone();
        let mut cambio = false;
        for (k, v) in files.iter() {
            if let Some(ruta) = kotlin::cadena(v, "path").filter(|r| r.starts_with("imagenes/")) {
                let mut v = v.clone();
                let portatil = format!("{PORTATIL}{}", virtual_de(chat, ruta));
                kotlin::poner(&mut v, "path", Json::cadena(portatil));
                nuevos.poner(k, v);
                cambio = true;
            }
        }
        if !cambio {
            return texto;
        }
        kotlin::poner(&mut j, "files", Json::Objeto(nuevos));
        j.a_texto()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El caso del dueno en el disco: el APK y el zip del buzon que ya se
    /// fueron del movil se van tambien del PC, con su marca y su fichero; lo
    /// demas se queda.
    #[test]
    fn limpiar_el_buzon_quita_lo_caducado_con_su_marca_y_su_fichero() {
        const DIA: i64 = 86_400_000;
        let raiz = std::env::temp_dir().join(format!("pixpin-vista-buzon-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let ficha = almacen::asegurar_guardados(&raiz, 1, "PC01").unwrap();
        let chat = chat_de_ficha(&raiz, &ficha.id).unwrap();
        let carpeta = almacen::carpeta(&raiz, &ficha.id);
        let d = DiscoPc::nuevo(&raiz);
        let ahora = 100 * DIA;
        let fichero = |rel: &str| {
            let f = d.ruta(&chat, rel);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(&f, b"PK").unwrap();
            f
        };
        let apk = fichero("guardados/app.apk");
        let zip = fichero("guardados/fotos.zip");
        let compartido = fichero("guardados/plano.pdf");
        let linea = |id: &str, cuando: i64, ruta: &str, buzon: bool, fijado: bool| {
            serde_json::json!({
                "id": id, "cuando": cuando, "clase": "ARCHIVO", "nombre": id,
                "ruta": format!("{PORTATIL}{ruta}"), "enBuzon": buzon, "fijado": fijado,
                "uid": format!("U{id}"), "numero": 1, "letra": "a",
            })
            .to_string()
        };
        let lineas = [
            linea("apk", ahora - 4 * DIA, "guardados/app.apk", true, false),
            linea("zip", ahora - 30 * DIA, "guardados/fotos.zip", true, false),
            // Caducado, pero su fichero lo sigue usando otro que se queda.
            linea(
                "pdf-buzon",
                ahora - 9 * DIA,
                "guardados/plano.pdf",
                true,
                false,
            ),
            linea("pdf", ahora - 9 * DIA, "guardados/plano.pdf", false, false),
            // Casos negativos: lo reciente y lo fijado del buzon se quedan.
            linea("nuevo", ahora - DIA, "guardados/nuevo.apk", true, false),
            linea(
                "fijado",
                ahora - 50 * DIA,
                "guardados/fijado.apk",
                true,
                true,
            ),
        ];
        std::fs::write(carpeta.join("guardados.jsonl"), lineas.join("\n") + "\n").unwrap();

        let mut idos: Vec<String> = limpiar_el_buzon(&raiz, &ficha.id, ahora)
            .unwrap()
            .into_iter()
            .map(|m| m.id)
            .collect();
        idos.sort();
        assert_eq!(idos, ["apk", "pdf-buzon", "zip"]);
        let quedan: Vec<String> = crate::cuaderno::Cuaderno::leer_de(&carpeta)
            .unwrap()
            .mensajes
            .into_iter()
            .map(|m| m.id)
            .collect();
        assert_eq!(quedan, ["pdf", "nuevo", "fijado"]);
        assert!(!apk.exists() && !zip.exists(), "sus ficheros se van");
        assert!(compartido.exists(), "el que otro sigue usando, no");
        // Con su marca: la vuelta siguiente no los trae del otro aparato.
        let marcas: BTreeSet<String> = d
            .marcas()
            .into_iter()
            .filter(|m| m.chat == chat)
            .filter_map(|m| m.uid)
            .collect();
        for uid in ["Uapk", "Uzip", "Updf-buzon"] {
            assert!(marcas.contains(uid), "{uid}: {marcas:?}");
        }
        assert!(!marcas.contains("Unuevo") && !marcas.contains("Updf"));
        // Otra vez no hace nada.
        assert!(
            limpiar_el_buzon(&raiz, &ficha.id, ahora)
                .unwrap()
                .is_empty()
        );
        // Un chat sin cuaderno tampoco falla.
        assert!(
            limpiar_el_buzon(&raiz, "no-esta", ahora)
                .unwrap()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }

    /// **Todos los chats, no solo el que se abre** (29-nov-2026): lo
    /// caducado de un chat que no se abrio tambien se va, con su marca; lo
    /// fijado del buzon se queda, como en el movil.
    #[test]
    fn limpiar_los_buzones_limpia_cada_chat_y_deja_lo_fijado() {
        const DIA: i64 = 86_400_000;
        let raiz =
            std::env::temp_dir().join(format!("pixpin-vista-buzones-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let guardados = almacen::asegurar_guardados(&raiz, 1, "PC01").unwrap();
        let otra = Ficha::nueva("Tesis", 2, "PC01");
        let mut indice = almacen::Indice::leer(&raiz);
        indice.proyectos.push(otra.clone());
        indice.guardar(&raiz).unwrap();
        let ahora = 100 * DIA;
        let linea = |id: &str, cuando: i64, fijado: bool| {
            serde_json::json!({
                "id": id, "cuando": cuando, "clase": "NOTA", "texto": id,
                "enBuzon": true, "fijado": fijado, "uid": format!("U{id}"),
            })
            .to_string()
        };
        for (f, lineas) in [
            (&guardados.id, vec![linea("a", ahora - 5 * DIA, false)]),
            (
                &otra.id,
                vec![
                    linea("b", ahora - 70 * DIA, false),
                    linea("tesis", ahora - 70 * DIA, true),
                    linea("tareas", ahora - 2 * DIA, false),
                ],
            ),
        ] {
            let carpeta = almacen::carpeta(&raiz, f);
            std::fs::create_dir_all(&carpeta).unwrap();
            std::fs::write(carpeta.join("guardados.jsonl"), lineas.join("\n") + "\n").unwrap();
        }
        assert_eq!(limpiar_los_buzones(&raiz, ahora).unwrap(), 2);
        let ids = |f: &str| -> Vec<String> {
            crate::cuaderno::Cuaderno::leer_de(&almacen::carpeta(&raiz, f))
                .unwrap()
                .mensajes
                .into_iter()
                .map(|m| m.id)
                .collect()
        };
        assert!(ids(&guardados.id).is_empty());
        assert_eq!(ids(&otra.id), ["tesis", "tareas"]);
        // Lo que quedo no lleva fecha de irse que ya paso: el pie y la
        // limpieza dicen lo mismo.
        for m in crate::cuaderno::Cuaderno::leer_de(&almacen::carpeta(&raiz, &otra.id))
            .unwrap()
            .mensajes
        {
            assert!(crate::cuaderno::se_va_del_buzon(&m).is_none_or(|t| t >= ahora));
        }
        // Otra vez, nada; y sin indice tampoco falla.
        assert_eq!(limpiar_los_buzones(&raiz, ahora).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&raiz);
        assert_eq!(limpiar_los_buzones(&raiz, ahora).unwrap(), 0);
    }

    #[test]
    fn un_lienzo_que_falta_no_llego_si_su_chat_ya_se_acordo_sin_el() {
        use pindesk_sincro::paradero::Paradero;
        let raiz =
            std::env::temp_dir().join(format!("pixpin-vista-paradero-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let ficha = Ficha::nueva("Obra", 5, "PC01");
        let mut indice = Indice::default();
        indice.proyectos.push(ficha.clone());
        indice.guardar(&raiz).unwrap();
        let chat = chat_de_ficha(&raiz, &ficha.id).unwrap();
        let d = DiscoPc::nuevo(&raiz);
        // Nunca se sincronizo: llegara.
        assert_eq!(
            paradero_del_lienzo(&raiz, &ficha.id, "U1", "dib-1"),
            Paradero::Pendiente
        );
        // Se acordo el mensaje con el movil y su lienzo no estaba.
        let mut base = pindesk_sincro::base::Base::default();
        base.mensajes.poner("U1", "r");
        d.guardar_base("movil-1", &chat, &base).unwrap();
        assert_eq!(
            paradero_del_lienzo(&raiz, &ficha.id, "U1", "dib-1"),
            Paradero::NoLlego
        );
        // Casos negativos: otra ficha, u otro mensaje que aun no se acordo.
        assert_eq!(
            paradero_del_lienzo(&raiz, "otra", "U1", "dib-1"),
            Paradero::Pendiente
        );
        assert_eq!(
            paradero_del_lienzo(&raiz, &ficha.id, "U2", "dib-2"),
            Paradero::Pendiente
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn el_pdf_unido_aqui_viaja_al_movil_con_el_nombre_de_campo_y_la_ruta_que_entiende() {
        let raiz = std::env::temp_dir().join(format!("pixpin-vista-doc-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let ficha = Ficha::nueva("Obra", 5, "PC01");
        let mut indice = Indice::default();
        indice.proyectos.push(ficha.clone());
        indice.guardar(&raiz).unwrap();
        let carpeta = almacen::carpeta(&raiz, &ficha.id);
        std::fs::create_dir_all(carpeta.join("archivos")).unwrap();
        std::fs::write(carpeta.join("archivos/doc-7.pdf"), b"%PDF-1.4\n").unwrap();
        std::fs::write(
            carpeta.join("proyecto.json"),
            r#"{"id":"x","nombre":"Obra","hojas":[{"id":"h-7-0","nombre":"","pagina":0,"deMensaje":"m1"}],"pdfOrigen":"archivos/doc-7.pdf"}"#,
        )
        .unwrap();
        let d = DiscoPc::nuevo(&raiz);
        let chat = chat_de_ficha(&raiz, &ficha.id).unwrap();
        let p = d.proyecto_portatil(&chat).unwrap().unwrap();
        let origen = kotlin::cadena(&p, "pdfOrigen").unwrap().to_string();
        assert_eq!(
            origen,
            format!(
                "{PORTATIL}guardados/pc/{}/archivos/doc-7.pdf",
                limpio(&chat)
            )
        );
        // Y el fichero entra en lo que se manda con el chat.
        let alcance = d.alcance(&chat).unwrap();
        assert!(
            alcance
                .iter()
                .any(|(r, _)| r.ends_with("archivos/doc-7.pdf"))
        );
        // La hoja conserva su pagina y su mensaje, con los nombres del movil.
        let texto = p.a_texto();
        assert!(texto.contains("\"pagina\":0") && texto.contains("\"deMensaje\":\"m1\""));
        // Aqui se encuentra por la ruta relativa, y tambien por la portatil.
        assert_eq!(
            documento_del_proyecto(&raiz, &ficha.id),
            Some(carpeta.join("archivos/doc-7.pdf"))
        );
        assert!(ruta_real(&raiz, &ficha.id, &origen).is_some_and(|r| r.is_file()));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn las_fotos_de_una_nota_rica_viajan_con_ella() {
        // La nota rica del chat (25-oct-2026): una NOTA cuyo Markdown nombra
        // sus fotos de `notas/`. Si no viajaran, en el movil la burbuja
        // saldria con los recuadros vacios.
        let raiz = std::env::temp_dir().join(format!("pixpin-vista-nota-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let ficha = Ficha::nueva("Obra", 5, "PC01");
        let mut indice = Indice::default();
        indice.proyectos.push(ficha.clone());
        indice.guardar(&raiz).unwrap();
        let carpeta = almacen::carpeta(&raiz, &ficha.id);
        std::fs::create_dir_all(carpeta.join("notas")).unwrap();
        std::fs::write(carpeta.join("notas/1-a.png"), b"png").unwrap();
        std::fs::write(carpeta.join("notas/2-b.png"), b"png").unwrap();
        let notas = portatil_de_ruta(&raiz, &carpeta.join("notas")).unwrap();
        let chat = chat_de_ficha(&raiz, &ficha.id).unwrap();
        assert_eq!(
            notas,
            format!("{PORTATIL}guardados/pc/{}/notas", limpio(&chat))
        );
        let texto =
            format!("hola\n![]({notas}/1-a.png)\n![b]({notas}/2-b.png)\n![](notas/no-esta.png)");
        let m = crate::cuaderno::Mensaje::nota(
            &texto,
            &crate::cuaderno::Sello {
                cuando: 1_760_000_000_000,
                numero: 1,
                aparato: "PC01".into(),
                proyecto: ficha.id.clone(),
            },
        );
        crate::cuaderno::anadir(&carpeta, &m).unwrap();
        let d = DiscoPc::nuevo(&raiz);
        let alcance = d.alcance(&chat).unwrap();
        for f in ["notas/1-a.png", "notas/2-b.png"] {
            let rel = format!("guardados/pc/{}/{f}", limpio(&chat));
            assert!(
                alcance.iter().any(|(r, _)| *r == rel),
                "{rel} no viaja: {alcance:?}"
            );
            // Y lo que llega del otro aparato cae en el mismo sitio.
            assert_eq!(d.ruta(&chat, &rel), carpeta.join(f));
        }
        // Caso negativo: lo que no se nombra con `pixpin:files/` no viaja.
        assert!(!alcance.iter().any(|(r, _)| r.ends_with("no-esta.png")));
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_proyecto_sin_documento_no_se_inventa_uno() {
        // Caso negativo: sin `pdfOrigen` ni `documento.pdf` no hay documento,
        // y una ruta absoluta de otro aparato tampoco cuenta.
        let raiz = std::env::temp_dir().join(format!("pixpin-vista-sin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let carpeta = almacen::carpeta(&raiz, "p1");
        std::fs::create_dir_all(&carpeta).unwrap();
        assert_eq!(documento_del_proyecto(&raiz, "p1"), None);
        std::fs::write(
            carpeta.join("proyecto.json"),
            r#"{"id":"p1","nombre":"","pdfOrigen":"/data/user/0/com.forge.pixpin/files/proyectos/doc-1.pdf"}"#,
        )
        .unwrap();
        assert_eq!(documento_del_proyecto(&raiz, "p1"), None);
        // El de un `.pixpin` viejo si vale.
        std::fs::write(carpeta.join("documento.pdf"), b"%PDF-1.4\n").unwrap();
        assert_eq!(
            documento_del_proyecto(&raiz, "p1"),
            Some(carpeta.join("documento.pdf"))
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn un_lienzo_nacido_aqui_sale_hacia_el_movil_con_los_puntos_que_su_scene_lee() {
        // El trazo del PC lleva los puntos como `[x, y]`: tal cual, el movil
        // tiraba la escena entera y el lienzo se abria en blanco alli.
        let d = DiscoPc::nuevo(Path::new("C:/no-hace-falta"));
        let del_pc = r#"{"type":"excalidraw","elements":[{"id":"t","type":"freedraw","x":0,"y":0,"width":2,"height":2,"seed":3,"points":[[0,0],[2,2]]}]}"#;
        let sale = d.a_portatil("pr-1", "pins/draw/d1.excalidraw.gz", del_pc.to_string());
        let v: serde_json::Value = serde_json::from_str(&sale).unwrap();
        assert_eq!(
            v["elements"][0]["points"][1],
            serde_json::json!({"x": 2, "y": 2})
        );
        // Lo que no es un lienzo no se toca aunque lo parezca.
        let tabla = r#"{"elements":[{"id":"t","type":"x","points":[[0,0]]}]}"#;
        assert_eq!(
            d.a_portatil("pr-1", "tablas/t.json", tabla.to_string()),
            tabla
        );
    }

    #[test]
    fn un_lienzo_del_movil_vuelve_a_salir_byte_a_byte() {
        // Caso negativo: lo que ya lee el movil sale igual que entro, o su
        // resumen cambiaria y se mandaria en cada vuelta.
        let d = DiscoPc::nuevo(Path::new("C:/no-hace-falta"));
        let del_movil = r#"{"elements":[{"id":"t","type":"freedraw","x":1.10,"y":0,"width":2,"height":2,"seed":3,"points":[{"x":0.0,"y":0.0}]}],"files":{"f":{"id":"f","mimeType":"image/png","path":"pixpin:files/pins/draw/files/f"}}}"#;
        assert_eq!(
            d.a_portatil("pr-1", "pins/draw/d1.excalidraw.gz", del_movil.to_string()),
            del_movil
        );
    }

    #[test]
    fn las_rutas_nacidas_aqui_llevan_su_chat_y_los_lienzos_su_sitio_del_movil() {
        assert_eq!(
            virtual_de("pr-1", "lienzos/d9.excalidraw"),
            "pins/draw/d9.excalidraw.gz"
        );
        assert_eq!(
            virtual_de("pr-1", "archivos/captura.png"),
            "guardados/pc/pr-1/archivos/captura.png"
        );
        assert_eq!(
            virtual_de("general", "android/guardados/x.pdf"),
            "guardados/x.pdf"
        );
        // Y lo que no es relativo de aqui no se toca.
        assert!(!es_relativa("pixpin:files/guardados/x.pdf"));
        assert!(!es_relativa("/storage/emulated/0/x.pdf"));
        assert!(!es_relativa(r"C:\Users\x.pdf"));
        assert!(es_relativa("archivos/x.pdf"));
    }
}

/// **El fichero de un mensaje con la extension de su nombre** (8-oct-2026).
///
/// Algunos ficheros llegan del movil guardados como `.bin` aunque el mensaje
/// diga `informe.pdf` (el usuario: «me dice que no se puede abrir porque es
/// un archivo .bin a pesar de que en su formato diga PDF»). El PC decide por
/// la extension del disco como se abre, asi que un PDF de verdad acababa en
/// el «¿Con que aplicacion?» de Windows.
///
/// Si `fichero` es `.bin` y `nombre` tiene otra extension, se devuelve un
/// enlace (o una copia, si el enlace no se puede) con la extension buena en
/// `<raiz>/cache/con-extension/`. Fuera de la carpeta sincronizada a
/// proposito: un fichero de mas ahi viajaria al movil. En cualquier otro
/// caso, el mismo `fichero`.
pub fn con_la_extension_del_nombre(raiz: &Path, fichero: PathBuf, nombre: &str) -> PathBuf {
    let es_bin = fichero
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("bin"));
    let buena = Path::new(nombre)
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .filter(|e| !e.is_empty() && e != "bin" && e.chars().all(|c| c.is_ascii_alphanumeric()));
    let (true, Some(ext), Some(tallo)) = (es_bin, buena, fichero.file_stem()) else {
        return fichero;
    };
    let Ok(meta) = std::fs::metadata(&fichero) else {
        return fichero;
    };
    let carpeta = raiz.join("cache").join("con-extension");
    let destino = carpeta.join(format!("{}.{ext}", tallo.to_string_lossy()));
    if std::fs::metadata(&destino).is_ok_and(|d| d.len() == meta.len()) {
        return destino;
    }
    let _ = std::fs::remove_file(&destino);
    let hecho = std::fs::create_dir_all(&carpeta).and_then(|()| {
        std::fs::hard_link(&fichero, &destino)
            .or_else(|_| std::fs::copy(&fichero, &destino).map(|_| ()))
    });
    // Si no se pudo, el de siempre: peor abrirlo como .bin que no ofrecerlo.
    if hecho.is_ok() { destino } else { fichero }
}

#[cfg(test)]
mod pruebas_con_extension {
    use super::*;

    #[test]
    fn un_pdf_guardado_como_bin_se_abre_como_pdf_y_lo_demas_no_se_toca() {
        let raiz = std::env::temp_dir().join(format!("pp-bin-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let bin = raiz.join("123_abc.bin");
        std::fs::write(&bin, b"%PDF-1.3").unwrap();
        let bueno = con_la_extension_del_nombre(&raiz, bin.clone(), "manual.pdf");
        assert_eq!(bueno.extension().unwrap(), "pdf");
        assert_eq!(std::fs::read(&bueno).unwrap(), b"%PDF-1.3");
        // Fuera de la carpeta del chat, en la cache.
        assert!(bueno.starts_with(raiz.join("cache")));
        // Una segunda vez, el mismo.
        assert_eq!(
            con_la_extension_del_nombre(&raiz, bin.clone(), "manual.pdf"),
            bueno
        );
        // Casos negativos: con su extension ya buena, o sin nombre que diga
        // otra cosa, el fichero tal cual.
        let png = raiz.join("foto.png");
        std::fs::write(&png, b"x").unwrap();
        assert_eq!(
            con_la_extension_del_nombre(&raiz, png.clone(), "foto.pdf"),
            png
        );
        assert_eq!(
            con_la_extension_del_nombre(&raiz, bin.clone(), "sin extension"),
            bin
        );
        assert_eq!(
            con_la_extension_del_nombre(&raiz, bin.clone(), "otro.bin"),
            bin
        );
        let _ = std::fs::remove_dir_all(&raiz);
    }
}

#[cfg(test)]
mod pruebas_de_sellar {
    use super::*;

    fn uids(carpeta: &Path) -> Vec<bool> {
        std::fs::read_to_string(carpeta.join("guardados.jsonl"))
            .unwrap()
            .lines()
            .map(|l| l.contains("\"uid\""))
            .collect()
    }

    #[test]
    fn lo_sellado_no_se_relee_pero_lo_escrito_despues_si_se_sella() {
        let raiz = std::env::temp_dir().join(format!("pixpin-vista-sellar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let ficha = Ficha::nueva("Obra", 5, "PC01");
        let mut indice = Indice::default();
        indice.proyectos.push(ficha.clone());
        indice.guardar(&raiz).unwrap();
        let d = DiscoPc::nuevo(&raiz);
        d.guardar_identidad(&pindesk_sincro::disco::Identidad {
            yo: Aparato {
                id: "id-pc".into(),
                nombre: "PC".into(),
                ..Default::default()
            },
            ..Default::default()
        })
        .unwrap();
        let carpeta = almacen::carpeta(&raiz, &ficha.id);
        std::fs::create_dir_all(&carpeta).unwrap();
        let linea = |id: &str, cuando: i64| {
            format!(
                "{{\"id\":\"{id}\",\"cuando\":{cuando},\"clase\":\"NOTA\",\"texto\":\"x\",\"numero\":{cuando}}}\n"
            )
        };
        std::fs::write(carpeta.join("guardados.jsonl"), linea("a", 1)).unwrap();
        d.sellar().unwrap();
        assert_eq!(uids(&carpeta), [true]);
        let sellado = std::fs::read(carpeta.join("guardados.jsonl")).unwrap();
        // Sin tocar: la segunda no reescribe nada.
        d.sellar().unwrap();
        assert_eq!(
            std::fs::read(carpeta.join("guardados.jsonl")).unwrap(),
            sellado
        );
        // Caso negativo: lo anadido despues (otro tamano) se sella igual.
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(carpeta.join("guardados.jsonl"))
            .unwrap();
        std::io::Write::write_all(&mut f, linea("b", 2).as_bytes()).unwrap();
        drop(f);
        d.sellar().unwrap();
        assert_eq!(uids(&carpeta), [true, true]);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
