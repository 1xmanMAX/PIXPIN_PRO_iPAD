//! **`AlmacenSqlite`** (S2; `AlmacenSqlite.kt`, `AperturaSqlite.kt` y
//! `docs/almacen/sqlite.md` de Android), en sala limpia: solo lo publico de
//! la arquitectura de los clientes de mensajeria grandes, sin codigo GPL.
//!
//! - **Un escritor serie que agrupa**: un hilo con su propia conexion recibe
//!   los lotes y los aplica juntos en una transaccion (`BEGIN IMMEDIATE`):
//!   espera [`VENTANA_DE_DURABILIDAD_MS`] si hay alguno duradero o solo
//!   altas, hasta [`VENTANA_MS`] si son ediciones agrupadas, y nunca mas de
//!   [`TOPE_DE_LOTE`] lotes. La interfaz nunca espera al disco con
//!   [`Espera::Agrupada`].
//! - **WAL + `synchronous=FULL`**: lo confirmado sobrevive a un corte.
//! - **Caches**: lo de cada chat cargado se sirve de memoria, con lo
//!   pendiente ya puesto (la transaccion ve lo ultimo). Si un lote no llega
//!   al disco, sus chats se sueltan de la cache (la memoria vuelve a ser el
//!   disco), quien esperaba recibe el error y se avisa del cambio.
//! - Columnas para consultar sin descifrar (`uid`, `chat`, `cuando`,
//!   `numero`, `clase`, `doc`, `sha`), FTS4 sobre el texto normalizado,
//!   `valores` de las colecciones, `chats` y `diario` en la misma
//!   transaccion.
//! - Una base que no se deja abrir (danada) se **aparta** (nunca se borra)
//!   y se crea otra: la migracion la vuelve a llenar desde el JSONL.
//!
//! Diferencia con Android: las lineas ilegibles de cada chat se guardan en
//! `ajustes` (`ilegibles.<chat>`, con la clave del mensaje que tenian
//! delante) y no en la tabla `ilegibles`, que en Android ancla al unico
//! `guardados.jsonl`; aqui hay uno por chat.

pub mod esquema;
pub mod firma;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, TransactionBehavior, params};

use crate::codec;
use crate::contrato::*;
use crate::jsonl::Contenido;
use crate::resumen::{Resumidor, VERSION_DEL_RESUMEN};

/// Un mensaje con la linea que se guarda de el.
pub type ConLinea = (Mensaje, Arc<str>);

/// Un ajuste que se cambia en la misma transaccion que un lote. Con
/// `esperado`, solo si el ajuste valia eso; si no, se borra (la cadena de
/// generaciones de la migracion).
#[derive(Debug, Clone)]
pub struct Ajuste {
    pub clave: String,
    pub valor: Option<String>,
    pub esperado: Option<Option<String>>,
}

#[derive(Debug, Clone)]
// Vive solo hasta que el escritor la aplica: no merece la caja.
#[allow(clippy::large_enum_variant)]
enum OpSql {
    Anadir(Vec<ConLinea>),
    Poner(ConLinea),
    Quitar(BTreeSet<String>),
    Reemplazar(Vec<ConLinea>, Option<Vec<(Option<String>, String)>>),
}

struct Lote {
    chat: String,
    ops: Vec<OpSql>,
    ajustes: Vec<Ajuste>,
    espera: Espera,
    responder: Option<Sender<R<()>>>,
}

enum Trabajo {
    Lote(Lote),
    Vaciar(Sender<R<()>>),
    Parar,
}

#[derive(Default)]
struct Estado {
    cache: Mutex<HashMap<String, Contenido>>,
    pendientes: Mutex<HashMap<String, usize>>,
    avisos: Avisos,
    fallos: AtomicU64,
}

fn bloquear<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

/// El almacen SQLite de una raiz (`<raiz>/pindesk.db`).
pub struct AlmacenSqlite {
    ruta: PathBuf,
    lector: Mutex<Connection>,
    cola: Mutex<Sender<Trabajo>>,
    hilo: Mutex<Option<JoinHandle<()>>>,
    estado: Arc<Estado>,
    llave: Mutex<()>,
    /// Si al abrir se creo de cero (nueva, o la de antes estaba danada).
    pub recreada: bool,
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// `secure_delete`: el pragma devuelve una fila con lo que quedo.
fn borrar_de_verdad(db: &Connection, como: &str) -> rusqlite::Result<()> {
    db.pragma_update_and_check(None, "secure_delete", como, |_| Ok(()))
}

fn configurar(db: &Connection) -> rusqlite::Result<()> {
    db.busy_timeout(Duration::from_secs(10))?;
    db.pragma_update(None, "journal_mode", "WAL")?;
    db.pragma_update(None, "synchronous", "FULL")?;
    db.pragma_update(None, "foreign_keys", false)?;
    // Lo borrado se sobrescribe con ceros si no cuesta escrituras de mas
    // (paso 8, §2.6); al quitar mensajes, siempre ([borrar_de_verdad]).
    borrar_de_verdad(db, "FAST")?;
    Ok(())
}

/// Abre (o crea) la base y deja el esquema al dia. `Ok(false)` si ya
/// existia con datos.
fn abrir_esquema(ruta: &Path) -> rusqlite::Result<(Connection, bool)> {
    let db = Connection::open(ruta)?;
    configurar(&db)?;
    let v: i64 = db.pragma_query_value(None, "user_version", |r| r.get(0))?;
    // Lee algo de verdad: una base danada falla aqui y no a mitad de uso.
    let _: i64 = db.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))?;
    if v == 0 {
        esquema::crear(&db)?;
        return Ok((db, true));
    }
    if v > esquema::VERSION {
        return Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
            Some(format!("pindesk.db es de una version mas nueva ({v})")),
        ));
    }
    if v < esquema::VERSION {
        esquema::migrar(&db, v)?;
    }
    Ok((db, false))
}

/// **El indice de la busqueda por subcadena, apagado** (lo de fabrica en
/// Android, `indiceDeBusqueda = false`, a27b52af): nada en `firmas` y el
/// indice «sin construir», para que al encenderlo se haga entero desde cero.
/// Primero se marca y luego se vacia, en una transaccion: un corte en medio
/// nunca deja un indice «listo» sin sus firmas. Aqui no se porta aun el
/// encendido (firmas al escribir, construccion de fondo y busqueda desde la
/// base); la busqueda sale siempre del JSONL, como en Android de fabrica.
fn apagar_indice_de_busqueda(db: &Connection) -> rusqlite::Result<()> {
    let e: Option<(i64, i64)> = db
        .query_row(
            "SELECT hasta, listo FROM indices WHERE nombre = ?1",
            [firma::NOMBRE],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?;
    let hay_firmas: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM firmas)", [], |r| r.get(0))?;
    let hace_falta = match e {
        None => true,
        Some((hasta, listo)) => hay_firmas || listo != 0 || hasta != 0,
    };
    if !hace_falta {
        return Ok(());
    }
    let tx = db.unchecked_transaction()?;
    if e.is_none() {
        tx.execute(
            "INSERT INTO indices(nombre, version, entorno, hasta, listo) VALUES(?1, ?2, '', 0, 0)",
            params![firma::NOMBRE, firma::VERSION],
        )?;
    } else {
        tx.execute(
            "UPDATE indices SET hasta=0, listo=0 WHERE nombre=?1",
            [firma::NOMBRE],
        )?;
    }
    if hay_firmas {
        tx.execute_batch("DELETE FROM firmas")?;
    }
    tx.commit()
}

fn es_danada(e: &rusqlite::Error) -> bool {
    matches!(
        e.sqlite_error_code(),
        Some(rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase)
    )
}

/// Aparta una base danada (y su WAL) como `pindesk.db.danada-<ms>`.
fn apartar(ruta: &Path) -> std::io::Result<()> {
    let sufijo = format!(".danada-{}", ahora_ms());
    for ext in ["", "-wal", "-shm"] {
        let o = PathBuf::from(format!("{}{ext}", ruta.display()));
        if o.exists() {
            std::fs::rename(&o, format!("{}{ext}{sufijo}", ruta.display()))?;
        }
    }
    Ok(())
}

impl AlmacenSqlite {
    /// Abre `<raiz>/pindesk.db` (la crea si no esta; si esta danada, la
    /// aparta y crea otra).
    pub fn abrir(raiz: &Path, resumidor: Resumidor) -> R<AlmacenSqlite> {
        std::fs::create_dir_all(raiz)?;
        AlmacenSqlite::abrir_en(&raiz.join(esquema::ARCHIVO), resumidor)
    }

    pub fn abrir_en(ruta: &Path, resumidor: Resumidor) -> R<AlmacenSqlite> {
        let (lector, recreada) = match abrir_esquema(ruta) {
            Ok(x) => x,
            Err(e) if es_danada(&e) => {
                apartar(ruta)?;
                abrir_esquema(ruta)?
            }
            Err(e) => return Err(e.into()),
        };
        apagar_indice_de_busqueda(&lector)?;
        let escritor = Connection::open(ruta)?;
        configurar(&escritor)?;
        let estado = Arc::new(Estado::default());
        let (tx, rx) = mpsc::channel::<Trabajo>();
        let e2 = estado.clone();
        let hilo = std::thread::Builder::new()
            .name("pindesk-almacen".into())
            .spawn(move || escritor_en_marcha(escritor, rx, e2, resumidor))?;
        Ok(AlmacenSqlite {
            ruta: ruta.to_path_buf(),
            lector: Mutex::new(lector),
            cola: Mutex::new(tx),
            hilo: Mutex::new(Some(hilo)),
            estado,
            llave: Mutex::new(()),
            recreada,
        })
    }

    pub fn ruta(&self) -> &Path {
        &self.ruta
    }

    /// Cuantas escrituras no llegaron al disco desde que se abrio.
    pub fn escrituras_fallidas(&self) -> u64 {
        self.estado.fallos.load(Ordering::SeqCst)
    }

    fn mandar(&self, t: Trabajo) -> R<()> {
        bloquear(&self.cola)
            .send(t)
            .map_err(|_| ErrorDeAlmacen("el escritor del almacen se paro".into()))
    }

    fn encolar(&self, lote: Lote) -> R<()> {
        let duradera = lote.espera == Espera::Duradera;
        let chat = lote.chat.clone();
        *bloquear(&self.estado.pendientes).entry(chat).or_default() += 1;
        if !duradera {
            return self.mandar(Trabajo::Lote(lote));
        }
        let (tx, rx) = mpsc::channel();
        self.mandar(Trabajo::Lote(Lote {
            responder: Some(tx),
            ..lote
        }))?;
        rx.recv()
            .map_err(|_| ErrorDeAlmacen("el escritor del almacen se paro".into()))?
    }

    fn cargar(&self, chat: &str) -> R<Contenido> {
        if let Some(c) = bloquear(&self.estado.cache).get(chat) {
            return Ok(c.clone());
        }
        let l = {
            let db = bloquear(&self.lector);
            let mut st = db.prepare_cached(
                "SELECT json FROM mensajes WHERE chat = ?1 AND borrado = 0 ORDER BY orden, id",
            )?;
            let filas = st.query_map([chat], |r| r.get::<_, String>(0))?;
            let (mut mensajes, mut lineas) = (Vec::new(), Vec::new());
            for f in filas {
                let linea = f?;
                if let Some(m) = codec::mensaje_de(&linea) {
                    mensajes.push(m);
                    lineas.push(linea.into());
                }
            }
            Contenido::nuevo(mensajes, lineas, Vec::new())
        };
        bloquear(&self.estado.cache).insert(chat.to_string(), l.clone());
        Ok(l)
    }

    /// El valor de un ajuste (lo confirmado en disco).
    pub fn ajuste(&self, clave: &str) -> R<Option<String>> {
        let db = bloquear(&self.lector);
        Ok(db
            .query_row("SELECT valor FROM ajustes WHERE clave = ?1", [clave], |r| {
                r.get::<_, Option<String>>(0)
            })
            .optional()?
            .flatten())
    }

    /// Los ajustes que empiezan por `prefijo`.
    pub fn ajustes_con_prefijo(&self, prefijo: &str) -> R<BTreeMap<String, String>> {
        let db = bloquear(&self.lector);
        let mut st =
            db.prepare("SELECT clave, valor FROM ajustes WHERE substr(clave, 1, ?2) = ?1")?;
        let filas = st.query_map(params![prefijo, prefijo.chars().count() as i64], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?))
        })?;
        let mut salida = BTreeMap::new();
        for f in filas {
            let (k, v) = f?;
            if let Some(v) = v {
                salida.insert(k, v);
            }
        }
        Ok(salida)
    }

    /// Cambia ajustes en una transaccion duradera.
    pub fn poner_ajustes(&self, ajustes: Vec<Ajuste>) -> R<()> {
        self.encolar(Lote {
            chat: String::new(),
            ops: Vec::new(),
            ajustes,
            espera: Espera::Duradera,
            responder: None,
        })
    }

    /// **Importa un chat entero** (lo de su `guardados.jsonl`, con las
    /// lineas tal cual y las ilegibles) en una transaccion duradera, con los
    /// `ajustes` (el progreso) en la misma transaccion.
    pub fn importar(&self, chat: &str, c: &Contenido, ajustes: Vec<Ajuste>) -> R<()> {
        let _llave = bloquear(&self.llave);
        let l: Vec<ConLinea> = c
            .mensajes
            .iter()
            .cloned()
            .zip(c.lineas.iter().cloned())
            .collect();
        bloquear(&self.estado.cache).remove(chat);
        self.encolar(Lote {
            chat: chat.to_string(),
            ops: vec![OpSql::Reemplazar(l, Some((*c.ilegibles).clone()))],
            ajustes,
            espera: Espera::Duradera,
            responder: None,
        })
    }

    /// Una transaccion como [`AlmacenDeMensajes::transaccion_dyn`] con
    /// ajustes en la misma transaccion SQL (lo usa el reflejo).
    pub fn transaccion_con(
        &self,
        chat: &str,
        espera: Espera,
        ajustes: Vec<Ajuste>,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<()> {
        let _llave = bloquear(&self.llave);
        let antes = self.cargar(chat)?;
        let mut t = Transaccion::con_indice(chat, antes.mensajes.clone(), antes.indice.clone());
        bloque(&mut t)?;
        if t.ops().is_empty() && ajustes.is_empty() {
            return Ok(());
        }
        let uids = t.uids_tocados();
        let (mensajes, ops, en_su_sitio) = t.en_partes();
        // La memoria ya tiene lo nuevo (con la linea guardada si no cambio).
        let nuevo = antes.con(mensajes, en_su_sitio);
        let linea = |m: &Mensaje| -> Arc<str> {
            nuevo
                .por_uid(&m.codigo_unico())
                .map_or_else(|| codec::linea_de(m).into(), |(_, l)| l.clone())
        };
        let ops_sql = ops
            .into_iter()
            .map(|o| match o {
                Op::Anadir(l) => OpSql::Anadir(
                    l.into_iter()
                        .map(|m| {
                            let l = codec::linea_de(&m).into();
                            (m, l)
                        })
                        .collect(),
                ),
                Op::Poner(m) => {
                    let l = linea(&m);
                    OpSql::Poner((m, l))
                }
                Op::Quitar(u) => OpSql::Quitar(u),
                Op::ReemplazarTodo(l) => OpSql::Reemplazar(
                    l.into_iter()
                        .map(|m| {
                            let l = linea(&m);
                            (m, l)
                        })
                        .collect(),
                    None,
                ),
            })
            .collect();
        bloquear(&self.estado.cache).insert(chat.to_string(), nuevo);
        self.estado.avisos.avisar([chat.to_string()].into(), uids);
        self.encolar(Lote {
            chat: chat.to_string(),
            ops: ops_sql,
            ajustes,
            espera,
            responder: None,
        })
    }

    /// Los chats que hay en la base.
    pub fn chats_guardados(&self) -> R<Vec<String>> {
        self.vaciar()?;
        let db = bloquear(&self.lector);
        let mut st = db.prepare("SELECT chat FROM chats ORDER BY primero")?;
        let l = st
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(l)
    }

    /// S4: codigo unico → (huella de la linea guardada, resumen SHA) de la
    /// columna `sha`; de un codigo repetido, el primero (como `apuntes`).
    pub fn resumenes_con_huella(&self, chat: &str) -> R<HashMap<String, (u64, String)>> {
        self.vaciar()?;
        let db = bloquear(&self.lector);
        let mut st = db.prepare_cached(
            "SELECT uid, json, sha FROM mensajes WHERE chat = ?1 AND borrado = 0 AND sha IS NOT NULL ORDER BY orden, id",
        )?;
        let mut salida = HashMap::new();
        let filas = st.query_map([chat], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        for f in filas {
            let (uid, json, sha) = f?;
            salida
                .entry(uid)
                .or_insert_with(|| (pindesk_proyecto::vista::huella_de_linea(&json), sha));
        }
        Ok(salida)
    }

    /// Codigo unico → resumen SHA, en el orden del almacen (con repetidos),
    /// de la columna `sha`.
    pub fn resumenes_en_orden(&self, chat: &str) -> R<Vec<(String, String)>> {
        self.vaciar()?;
        let db = bloquear(&self.lector);
        let mut st = db.prepare_cached(
            "SELECT uid, sha FROM mensajes WHERE chat = ?1 AND borrado = 0 ORDER BY orden, id",
        )?;
        let l = st
            .query_map([chat], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                ))
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(l)
    }

    /// `PRAGMA quick_check`: si la base esta sana.
    pub fn quick_check(&self) -> R<bool> {
        let db = bloquear(&self.lector);
        let r: String = db.query_row("PRAGMA quick_check", [], |r| r.get(0))?;
        Ok(r == "ok")
    }

    /// Para el escritor tras vaciar lo pendiente.
    pub fn cerrar(&self) {
        let _ = self.vaciar();
        let _ = self.mandar(Trabajo::Parar);
        if let Some(h) = bloquear(&self.hilo).take() {
            let _ = h.join();
        }
        // Suelta tambien el archivo (en Windows no se puede borrar abierto):
        // lo que aun lea de aqui ya no ve la base, y nadie la sirve.
        if let Ok(vacia) = Connection::open_in_memory() {
            *bloquear(&self.lector) = vacia;
        }
    }

    fn ilegibles(&self, chat: &str) -> R<Vec<(Option<String>, String)>> {
        Ok(self
            .ajuste(&clave_ilegibles(chat))?
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default())
    }
}

impl Drop for AlmacenSqlite {
    fn drop(&mut self) {
        self.cerrar();
    }
}

fn clave_ilegibles(chat: &str) -> String {
    format!("ilegibles.{chat}")
}

impl AlmacenDeMensajes for AlmacenSqlite {
    fn chats(&self) -> R<Vec<ResumenDeChat>> {
        self.vaciar()?;
        let db = bloquear(&self.lector);
        let mut st =
            db.prepare("SELECT chat, cuantos, ultimo, mayor FROM chats ORDER BY primero")?;
        let l = st
            .query_map([], |r| {
                Ok(ResumenDeChat {
                    chat: r.get(0)?,
                    mensajes: r.get::<_, i64>(1)? as usize,
                    ultimo: r.get(2)?,
                    mayor_numero: r.get(3)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        Ok(l)
    }

    fn del_chat(&self, chat: &str) -> R<Arc<Vec<Mensaje>>> {
        Ok(self.cargar(chat)?.mensajes)
    }

    fn final_del_chat(&self, chat: &str, cuantos: usize) -> R<Vec<Mensaje>> {
        if let Some(c) = bloquear(&self.estado.cache).get(chat) {
            let l = &c.mensajes;
            return Ok(l[l.len().saturating_sub(cuantos)..].to_vec());
        }
        let db = bloquear(&self.lector);
        let mut st = db.prepare_cached(
            "SELECT json FROM mensajes WHERE chat = ?1 AND borrado = 0 ORDER BY orden DESC, id DESC LIMIT ?2",
        )?;
        let mut l: Vec<Mensaje> = st
            .query_map(params![chat, cuantos as i64], |r| r.get::<_, String>(0))?
            .filter_map(|f| f.ok().and_then(|t| codec::mensaje_de(&t)))
            .collect();
        l.reverse();
        Ok(l)
    }

    fn por_uid(&self, chat: &str, uid: &str) -> R<Option<Mensaje>> {
        if let Some(c) = bloquear(&self.estado.cache).get(chat) {
            return Ok(c.por_uid(uid).map(|(m, _)| m.clone()));
        }
        let db = bloquear(&self.lector);
        Ok(db
            .query_row(
                "SELECT json FROM mensajes WHERE chat = ?1 AND uid = ?2 AND borrado = 0 ORDER BY orden, id LIMIT 1",
                params![chat, uid],
                |r| r.get::<_, String>(0),
            )
            .optional()?
            .and_then(|t| codec::mensaje_de(&t)))
    }

    fn buscar(
        &self,
        consulta: &str,
        chat: Option<&str>,
        limite: usize,
    ) -> R<Vec<(String, Mensaje)>> {
        let Some(q) = codec::consulta_fts(consulta) else {
            return Ok(Vec::new());
        };
        self.vaciar()?;
        let db = bloquear(&self.lector);
        let mut st = db.prepare_cached(
            "SELECT m.chat, m.json FROM busqueda b JOIN mensajes m ON m.id = b.docid
             WHERE busqueda MATCH ?1 AND (?2 IS NULL OR m.chat = ?2) AND m.borrado = 0
             ORDER BY m.cuando DESC, m.orden DESC LIMIT ?3",
        )?;
        let l = st
            .query_map(params![q, chat, limite as i64], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })?
            .filter_map(|f| f.ok())
            .filter_map(|(c, t)| codec::mensaje_de(&t).map(|m| (c, m)))
            .collect();
        Ok(l)
    }

    fn resumenes(&self, chat: &str) -> R<BTreeMap<String, String>> {
        let mut r = BTreeMap::new();
        for (k, s) in self.resumenes_en_orden(chat)? {
            r.entry(k).or_insert(s);
        }
        Ok(r)
    }

    fn transaccion_dyn(
        &self,
        chat: &str,
        espera: Espera,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<()> {
        self.transaccion_con(chat, espera, Vec::new(), bloque)
    }

    fn exportar_jsonl(&self, chat: &str, salida: &mut dyn Write) -> R<usize> {
        self.vaciar()?;
        let c = Contenido {
            ilegibles: Arc::new(self.ilegibles(chat)?),
            ..self.cargar(chat)?
        };
        salida.write_all(c.a_texto().as_bytes())?;
        Ok(c.mensajes.len())
    }

    fn vaciar(&self) -> R<()> {
        let (tx, rx) = mpsc::channel();
        self.mandar(Trabajo::Vaciar(tx))?;
        rx.recv()
            .map_err(|_| ErrorDeAlmacen("el escritor del almacen se paro".into()))?
    }

    fn version(&self) -> u64 {
        self.estado.avisos.version()
    }

    fn cambios_desde(&self, version: u64) -> Vec<CambioEnChats> {
        self.estado.avisos.desde(version)
    }

    fn firma(&self, chat: &str) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        if let Ok(l) = self.cargar(chat) {
            for linea in l.lineas.iter() {
                linea.hash(&mut h);
            }
        }
        h.finish()
    }

    fn soltar_cache(&self) {
        let pendientes = bloquear(&self.estado.pendientes);
        bloquear(&self.estado.cache).retain(|c, _| pendientes.get(c).copied().unwrap_or(0) > 0);
    }
}

// ───────────────────────────── el escritor ─────────────────────────────

fn escritor_en_marcha(
    mut db: Connection,
    rx: mpsc::Receiver<Trabajo>,
    estado: Arc<Estado>,
    resumidor: Resumidor,
) {
    loop {
        let Ok(primero) = rx.recv() else { return };
        let mut lotes: Vec<Lote> = Vec::new();
        let mut vaciados: Vec<Sender<R<()>>> = Vec::new();
        let mut parar = false;
        let mut fin: Option<Instant> = None;
        let meter = |t: Trabajo,
                     lotes: &mut Vec<Lote>,
                     vaciados: &mut Vec<Sender<R<()>>>,
                     parar: &mut bool,
                     fin: &mut Option<Instant>| match t {
            Trabajo::Lote(l) => {
                let barato = l.espera == Espera::Duradera
                    || l.ops.iter().all(|o| matches!(o, OpSql::Anadir(_)));
                let ventana = if barato {
                    VENTANA_DE_DURABILIDAD_MS
                } else {
                    VENTANA_MS
                };
                let hasta = Instant::now() + Duration::from_millis(ventana);
                *fin = Some(fin.map_or(hasta, |f| f.min(hasta)));
                lotes.push(l);
            }
            Trabajo::Vaciar(tx) => vaciados.push(tx),
            Trabajo::Parar => *parar = true,
        };
        meter(primero, &mut lotes, &mut vaciados, &mut parar, &mut fin);
        while vaciados.is_empty() && !parar && lotes.len() < TOPE_DE_LOTE {
            let Some(f) = fin else { break };
            let quedan = f.saturating_duration_since(Instant::now());
            match rx.recv_timeout(quedan) {
                Ok(t) => meter(t, &mut lotes, &mut vaciados, &mut parar, &mut fin),
                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => break,
            }
        }
        // Lo que ya esperaba en la cola entra tambien (un vaciar lo espera).
        if !vaciados.is_empty() {
            while let Ok(t) = rx.try_recv() {
                meter(t, &mut lotes, &mut vaciados, &mut parar, &mut fin);
            }
        }
        let r = if lotes.is_empty() {
            Ok(())
        } else {
            aplicar(&mut db, &lotes, &resumidor)
        };
        let chats: BTreeSet<String> = lotes
            .iter()
            .map(|l| l.chat.clone())
            .filter(|c| !c.is_empty())
            .collect();
        {
            let mut p = bloquear(&estado.pendientes);
            for l in &lotes {
                if let Some(n) = p.get_mut(&l.chat) {
                    *n = n.saturating_sub(1);
                    if *n == 0 {
                        p.remove(&l.chat);
                    }
                }
            }
        }
        if let Err(e) = &r {
            // La memoria vuelve a ser lo que hay en disco.
            estado.fallos.fetch_add(1, Ordering::SeqCst);
            let mut c = bloquear(&estado.cache);
            for ch in &chats {
                c.remove(ch);
            }
            drop(c);
            estado.avisos.avisar(chats.clone(), None);
            let _ = e;
        }
        for l in lotes {
            if let Some(tx) = l.responder {
                let _ = tx.send(r.clone());
            }
        }
        for tx in vaciados {
            let _ = tx.send(r.clone());
        }
        if parar {
            return;
        }
    }
}

fn aplicar(db: &mut Connection, lotes: &[Lote], resumidor: &Resumidor) -> R<()> {
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let ahora = ahora_ms();
    // Aqui no hay papelera (la de siempre son archivos aparte): lo que se
    // quita de la sombra no puede quedar legible en una pagina libre.
    let quita = lotes
        .iter()
        .flat_map(|l| &l.ops)
        .any(|o| matches!(o, OpSql::Quitar(_) | OpSql::Reemplazar(..)));
    borrar_de_verdad(&tx, if quita { "ON" } else { "FAST" })?;
    for l in lotes {
        let mut tocados = false;
        for o in &l.ops {
            tocados = true;
            match o {
                OpSql::Anadir(v) => {
                    for (m, linea) in v {
                        insertar(&tx, &l.chat, m, linea, resumidor, ahora, esquema::D_ALTA)?;
                    }
                }
                OpSql::Poner((m, linea)) => {
                    let ids = ids_de(&tx, &l.chat, &m.codigo_unico())?;
                    if ids.is_empty() {
                        insertar(&tx, &l.chat, m, linea, resumidor, ahora, esquema::D_ALTA)?;
                    } else {
                        for id in ids {
                            actualizar(&tx, id, &l.chat, m, linea, resumidor, ahora)?;
                        }
                    }
                }
                OpSql::Quitar(uids) => {
                    for u in uids {
                        for id in ids_de(&tx, &l.chat, u)? {
                            borrar_fila(&tx, id)?;
                        }
                        diario(&tx, &l.chat, u, esquema::D_BAJA, ahora)?;
                    }
                }
                OpSql::Reemplazar(v, ilegibles) => {
                    let ids: Vec<i64> = {
                        let mut st =
                            tx.prepare_cached("SELECT id FROM mensajes WHERE chat = ?1")?;
                        st.query_map([&l.chat], |r| r.get(0))?
                            .collect::<Result<_, _>>()?
                    };
                    for id in ids {
                        borrar_fila(&tx, id)?;
                    }
                    for (m, linea) in v {
                        insertar(&tx, &l.chat, m, linea, resumidor, ahora, esquema::D_CAMBIO)?;
                    }
                    if let Some(il) = ilegibles {
                        let clave = clave_ilegibles(&l.chat);
                        if il.is_empty() {
                            tx.execute("DELETE FROM ajustes WHERE clave = ?1", [&clave])?;
                        } else {
                            tx.execute(
                                "INSERT OR REPLACE INTO ajustes(clave, valor) VALUES(?1, ?2)",
                                params![clave, serde_json::to_string(il).unwrap_or_default()],
                            )?;
                        }
                    }
                }
            }
        }
        if tocados {
            refrescar_chat(&tx, &l.chat)?;
        }
        for a in &l.ajustes {
            poner_ajuste(&tx, a)?;
        }
    }
    tx.commit()?;
    Ok(())
}

fn poner_ajuste(tx: &rusqlite::Transaction<'_>, a: &Ajuste) -> rusqlite::Result<()> {
    let valor = match &a.esperado {
        None => a.valor.clone(),
        Some(esperado) => {
            let hay: Option<String> = tx
                .query_row(
                    "SELECT valor FROM ajustes WHERE clave = ?1",
                    [&a.clave],
                    |r| r.get(0),
                )
                .optional()?
                .flatten();
            if &hay == esperado {
                a.valor.clone()
            } else {
                None
            }
        }
    };
    match valor {
        Some(v) => tx.execute(
            "INSERT OR REPLACE INTO ajustes(clave, valor) VALUES(?1, ?2)",
            params![a.clave, v],
        )?,
        None => tx.execute("DELETE FROM ajustes WHERE clave = ?1", [&a.clave])?,
    };
    Ok(())
}

fn ids_de(tx: &rusqlite::Transaction<'_>, chat: &str, uid: &str) -> rusqlite::Result<Vec<i64>> {
    let mut st = tx.prepare_cached(
        "SELECT id FROM mensajes WHERE uid = ?1 AND chat = ?2 ORDER BY orden, id",
    )?;
    st.query_map(params![uid, chat], |r| r.get(0))?.collect()
}

fn clase_de(m: &Mensaje) -> String {
    m.clase
        .as_ref()
        .and_then(|c| serde_json::to_value(c).ok())
        .and_then(|v| v.as_str().map(str::to_string))
        .unwrap_or_else(|| "NOTA".into())
}

fn diario(
    tx: &rusqlite::Transaction<'_>,
    chat: &str,
    uid: &str,
    que: i64,
    ahora: i64,
) -> rusqlite::Result<()> {
    tx.prepare_cached("INSERT INTO diario(chat, uid, que, cuando) VALUES(?1, ?2, ?3, ?4)")?
        .execute(params![chat, uid, que, ahora])?;
    Ok(())
}

fn indices_de_la_fila(
    tx: &rusqlite::Transaction<'_>,
    id: i64,
    m: &Mensaje,
) -> rusqlite::Result<()> {
    tx.prepare_cached("INSERT INTO busqueda(docid, texto) VALUES(?1, ?2)")?
        .execute(params![id, codec::texto_buscable(m)])?;
    if let Some((coleccion, celdas)) = codec::celdas(m) {
        let mut st = tx.prepare_cached(
            "INSERT OR REPLACE INTO valores(coleccion, fila, propiedad, n, tipo, num, txt, aux) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
        )?;
        for c in celdas {
            st.execute(params![
                coleccion,
                id,
                c.propiedad,
                c.n,
                c.tipo,
                c.num,
                c.txt,
                c.aux
            ])?;
        }
    }
    Ok(())
}

fn insertar(
    tx: &rusqlite::Transaction<'_>,
    chat: &str,
    m: &Mensaje,
    linea: &str,
    resumidor: &Resumidor,
    ahora: i64,
    que: i64,
) -> rusqlite::Result<i64> {
    let uid = m.codigo_unico();
    tx.prepare_cached(
        "INSERT INTO mensajes(uid, mid, chat, cuando, numero, clase, doc, sha, sha_v, json, borrado, extra, orden)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 0, ?11, 0)",
    )?
    .execute(params![
        uid,
        m.id,
        chat,
        m.cuando,
        m.numero,
        clase_de(m),
        codec::doc(m),
        resumidor(chat, linea),
        VERSION_DEL_RESUMEN,
        linea,
        i64::from(!m.resto.is_empty()),
    ])?;
    let id = tx.last_insert_rowid();
    tx.prepare_cached("UPDATE mensajes SET orden = id WHERE id = ?1")?
        .execute([id])?;
    indices_de_la_fila(tx, id, m)?;
    diario(tx, chat, &uid, que, ahora)?;
    Ok(id)
}

fn actualizar(
    tx: &rusqlite::Transaction<'_>,
    id: i64,
    chat: &str,
    m: &Mensaje,
    linea: &str,
    resumidor: &Resumidor,
    ahora: i64,
) -> rusqlite::Result<()> {
    let uid = m.codigo_unico();
    tx.prepare_cached(
        "UPDATE mensajes SET uid = ?2, mid = ?3, cuando = ?4, numero = ?5, clase = ?6, doc = ?7, sha = ?8, sha_v = ?9, json = ?10, extra = ?11 WHERE id = ?1",
    )?
    .execute(params![
        id,
        uid,
        m.id,
        m.cuando,
        m.numero,
        clase_de(m),
        codec::doc(m),
        resumidor(chat, linea),
        VERSION_DEL_RESUMEN,
        linea,
        i64::from(!m.resto.is_empty()),
    ])?;
    tx.prepare_cached("DELETE FROM busqueda WHERE docid = ?1")?
        .execute([id])?;
    tx.prepare_cached("DELETE FROM valores WHERE fila = ?1")?
        .execute([id])?;
    indices_de_la_fila(tx, id, m)?;
    diario(tx, chat, &uid, esquema::D_CAMBIO, ahora)
}

fn borrar_fila(tx: &rusqlite::Transaction<'_>, id: i64) -> rusqlite::Result<()> {
    tx.prepare_cached("DELETE FROM busqueda WHERE docid = ?1")?
        .execute([id])?;
    tx.prepare_cached("DELETE FROM valores WHERE fila = ?1")?
        .execute([id])?;
    tx.prepare_cached("DELETE FROM mensajes WHERE id = ?1")?
        .execute([id])?;
    Ok(())
}

/// El resumen del chat en `chats`, en la misma transaccion.
fn refrescar_chat(tx: &rusqlite::Transaction<'_>, chat: &str) -> rusqlite::Result<()> {
    let (cuantos, ultimo, mayor, primero): (i64, i64, i64, i64) = tx.query_row(
        "SELECT count(*), COALESCE(max(cuando), 0), COALESCE(max(numero), 0), COALESCE(min(orden), 0)
         FROM mensajes WHERE chat = ?1 AND borrado = 0",
        [chat],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;
    if cuantos == 0 {
        tx.execute("DELETE FROM chats WHERE chat = ?1", [chat])?;
        return Ok(());
    }
    let (uid, json): (String, String) = tx.query_row(
        "SELECT uid, json FROM mensajes WHERE chat = ?1 AND borrado = 0 ORDER BY orden DESC, id DESC LIMIT 1",
        [chat],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    let vista = codec::mensaje_de(&json).map(|m| codec::vista_previa(&m));
    let cambio: i64 = tx.query_row(
        "SELECT COALESCE(max(n), 0) FROM diario WHERE chat = ?1",
        [chat],
        |r| r.get(0),
    )?;
    tx.execute(
        "INSERT OR REPLACE INTO chats(chat, cuantos, ultimo, mayor, primero, ultimo_uid, vista, cambio, ultimo_json)
         VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![chat, cuantos, ultimo, mayor, primero, uid, vista, cambio, json],
    )?;
    Ok(())
}
