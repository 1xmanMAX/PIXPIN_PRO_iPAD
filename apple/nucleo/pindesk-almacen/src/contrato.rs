//! **El contrato del almacen de mensajes** (S1; `AlmacenDeMensajes.kt` y
//! `docs/almacen/contrato.md` de Android).
//!
//! Es la puerta a los mensajes de los chats de una raiz de PinDesk. Lo que
//! viaja (el JSON portatil y su resumen SHA canonico) no depende de que haya
//! debajo: hoy `guardados.jsonl` ([`crate::jsonl::AlmacenJsonl`]); en sombra,
//! SQLite ([`crate::sqlite::AlmacenSqlite`]); y los dos juntos en
//! [`crate::migracion::AlmacenDoble`].
//!
//! ## Diferencias con Android
//!
//! - **Un chat es una ficha** (`<raiz>/proyectos/<ficha>/guardados.jsonl`):
//!   en el PC cada chat tiene su propio cuaderno, y no hay un unico
//!   `guardados.jsonl` como en el movil. Por eso las transacciones son de un
//!   chat y las lecturas por clave piden el chat.
//! - Sin corrutinas: los avisos se recogen con
//!   [`AlmacenDeMensajes::cambios_desde`].
//!
//! ## Promesas (las mismas)
//!
//! - **«No se pudo leer» no es «vacio»** (revision S1, N1): un cuaderno que
//!   existe y no se deja leer da [`ErrorDeAlmacen`] en toda lectura y en toda
//!   transaccion, y no se escribe nada encima. Solo un cuaderno que no existe
//!   cuenta como vacio.
//! - Una transaccion se aplica entera o nada; si el bloque falla, no cambia
//!   nada. Ve siempre lo ultimo (tambien lo pendiente de bajar al disco).
//! - **Lo que no se entiende se conserva**: una linea ilegible se queda en
//!   su sitio; las claves desconocidas de un mensaje viajan con el
//!   (`Mensaje::resto`) y la linea original se guarda tal cual mientras el
//!   mensaje no cambie.

use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::io::Write;
use std::sync::{Arc, Mutex};

pub use pindesk_proyecto::cuaderno::Mensaje;

/// La ventana de fusion de [`Espera::Agrupada`] (lo mas que se puede perder).
pub const VENTANA_MS: u64 = 400;
/// La ventana de durabilidad cuando escribir es barato (altas, o un lote de
/// SQLite, que es una transaccion).
pub const VENTANA_DE_DURABILIDAD_MS: u64 = 40;
/// Con tantas transacciones en cola el escritor no espera mas.
pub const TOPE_DE_LOTE: usize = 50;
/// La primera pagina de un chat al abrirlo y las siguientes.
pub const PRIMERA_PAGINA: usize = 20;
pub const PAGINA: usize = 50;

/// Cuando vuelve quien escribe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Espera {
    /// Cuando el cambio esta en disco.
    Duradera,
    /// En seguida; el escritor lo lleva al disco en ≤ [`VENTANA_MS`].
    Agrupada,
}

/// El resumen de un chat para la lista de chats.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResumenDeChat {
    pub chat: String,
    pub mensajes: usize,
    /// El mayor `cuando`.
    pub ultimo: i64,
    /// El mayor `numero` (para numerar el siguiente).
    pub mayor_numero: i64,
}

/// Un cambio del almacen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CambioEnChats {
    pub version: u64,
    pub chats: BTreeSet<String>,
    /// Los codigos unicos tocados; `None` si no se sabe.
    pub uids: Option<BTreeSet<String>>,
}

/// El valor de una propiedad en una fila de coleccion.
#[derive(Debug, Clone, PartialEq)]
pub struct ValorDeFila {
    /// Codigo unico del mensaje de la fila.
    pub fila: String,
    /// El `v` del registro tal cual.
    pub valor: serde_json::Value,
    pub numero: Option<f64>,
    pub texto: Option<String>,
}

/// Una lectura o una escritura que no salio. Lo que habia sigue intacto.
#[derive(Debug, Clone, thiserror::Error)]
#[error("{0}")]
pub struct ErrorDeAlmacen(pub String);

impl From<std::io::Error> for ErrorDeAlmacen {
    fn from(e: std::io::Error) -> Self {
        ErrorDeAlmacen(e.to_string())
    }
}

impl From<rusqlite::Error> for ErrorDeAlmacen {
    fn from(e: rusqlite::Error) -> Self {
        ErrorDeAlmacen(format!("sqlite: {e}"))
    }
}

pub type R<T> = Result<T, ErrorDeAlmacen>;

/// Lo que hizo una transaccion, en orden (lo que reproduce SQLite).
#[derive(Debug, Clone)]
// Una transaccion lleva pocas operaciones y vive poco: no merece la caja.
#[allow(clippy::large_enum_variant)]
pub enum Op {
    Anadir(Vec<Mensaje>),
    Poner(Mensaje),
    Quitar(BTreeSet<String>),
    ReemplazarTodo(Vec<Mensaje>),
}

/// Con tantas altas encima del indice se aplana (`AlmacenJsonl.Indice`).
const ALTAS_ENCIMA: usize = 24;

/// **Donde esta cada codigo unico en la lista de un chat** (paso 8, fase A).
/// Un cambio en su sitio comparte el indice, las altas se apuntan encima y
/// lo demas lo rehace.
#[derive(Debug, Clone, Default)]
pub struct IndicePorUid {
    base: Arc<HashMap<String, usize>>,
    altas: Vec<(String, usize)>,
    repetidos: bool,
}

impl IndicePorUid {
    pub fn de(mensajes: &[Mensaje]) -> IndicePorUid {
        let mut base = HashMap::with_capacity(mensajes.len());
        let mut repetidos = false;
        for (i, m) in mensajes.iter().enumerate() {
            match base.entry(m.codigo_unico()) {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert(i);
                }
                // Manda el primero, como en las lecturas por clave.
                std::collections::hash_map::Entry::Occupied(_) => repetidos = true,
            }
        }
        IndicePorUid {
            base: Arc::new(base),
            altas: Vec::new(),
            repetidos,
        }
    }

    /// El primero con ese codigo.
    pub fn donde(&self, uid: &str) -> Option<usize> {
        self.base
            .get(uid)
            .copied()
            .or_else(|| self.altas.iter().find(|(u, _)| u == uid).map(|(_, i)| *i))
    }

    /// Si algun codigo esta en mas de un mensaje (datos antiguos).
    pub fn repetidos(&self) -> bool {
        self.repetidos
    }

    fn alta(&mut self, uid: String, i: usize) {
        if self.donde(&uid).is_some() {
            self.repetidos = true;
            return;
        }
        self.altas.push((uid, i));
        if self.altas.len() >= ALTAS_ENCIMA {
            Arc::make_mut(&mut self.base).extend(self.altas.drain(..));
        }
    }
}

/// Lo de una transaccion que solo cambio mensajes en su sitio y anadio
/// nuevos, sin repetidos.
#[derive(Debug, Clone)]
pub struct EnSuSitio {
    /// Las posiciones cambiadas de las que ya habia.
    pub cambiadas: BTreeSet<usize>,
    /// Desde aqui, lo anadido.
    pub desde: usize,
    pub indice: IndicePorUid,
}

/// **Lo que se hace dentro de una transaccion** de un chat. Cada operacion
/// se aplica ya a [`Transaccion::mensajes`] (el bloque ve como va quedando)
/// y se apunta para quien la lleve al disco.
#[derive(Debug, Clone)]
pub struct Transaccion {
    chat: String,
    mensajes: Arc<Vec<Mensaje>>,
    ops: Vec<Op>,
    /// `None`: hubo que mover o quitar algo, o hay repetidos.
    en_su_sitio: Option<EnSuSitio>,
}

impl Transaccion {
    pub fn nueva(chat: &str, mensajes: Vec<Mensaje>) -> Transaccion {
        let indice = IndicePorUid::de(&mensajes);
        Transaccion::con_indice(chat, Arc::new(mensajes), indice)
    }

    /// Con el indice de `mensajes` ya hecho. No se copia nada hasta que se
    /// cambia algo.
    pub fn con_indice(
        chat: &str,
        mensajes: Arc<Vec<Mensaje>>,
        indice: IndicePorUid,
    ) -> Transaccion {
        let en_su_sitio = (!indice.repetidos()).then(|| EnSuSitio {
            cambiadas: BTreeSet::new(),
            desde: mensajes.len(),
            indice,
        });
        Transaccion {
            chat: chat.to_string(),
            mensajes,
            ops: Vec::new(),
            en_su_sitio,
        }
    }

    /// Una alta al final, apuntada en el indice.
    fn al_final(&mut self, m: Mensaje) {
        if let Some(e) = &mut self.en_su_sitio {
            e.indice.alta(m.codigo_unico(), self.mensajes.len());
            if e.indice.repetidos() {
                self.en_su_sitio = None;
            }
        }
        Arc::make_mut(&mut self.mensajes).push(m);
    }

    pub fn chat(&self) -> &str {
        &self.chat
    }

    /// El contenido tal como va quedando.
    pub fn mensajes(&self) -> &[Mensaje] {
        &self.mensajes
    }

    /// Lo mismo, para quedarselo mientras se cambia.
    pub fn instantanea(&self) -> Arc<Vec<Mensaje>> {
        self.mensajes.clone()
    }

    /// Anade al final, en su orden.
    pub fn anadir(&mut self, nuevos: Vec<Mensaje>) {
        if nuevos.is_empty() {
            return;
        }
        for m in &nuevos {
            self.al_final(m.clone());
        }
        self.ops.push(Op::Anadir(nuevos));
    }

    /// Sustituye en su sitio los que tienen la clave de `m`; si no habia
    /// ninguno, lo anade al final. Devuelve si estaba.
    pub fn poner(&mut self, m: Mensaje) -> bool {
        let clave = m.codigo_unico();
        let mut estaba = false;
        if let Some(e) = &mut self.en_su_sitio {
            if let Some(i) = e.indice.donde(&clave) {
                Arc::make_mut(&mut self.mensajes)[i] = m.clone();
                if i < e.desde {
                    e.cambiadas.insert(i);
                }
                estaba = true;
            }
        } else {
            for x in Arc::make_mut(&mut self.mensajes) {
                if x.codigo_unico() == clave {
                    *x = m.clone();
                    estaba = true;
                }
            }
        }
        if !estaba {
            self.al_final(m.clone());
        }
        self.ops.push(Op::Poner(m));
        estaba
    }

    /// Quita los que tienen esas claves. Devuelve cuantos quito.
    pub fn quitar(&mut self, uids: &BTreeSet<String>) -> usize {
        let antes = self.mensajes.len();
        Arc::make_mut(&mut self.mensajes).retain(|m| !uids.contains(&m.codigo_unico()));
        let n = antes - self.mensajes.len();
        if n > 0 {
            self.en_su_sitio = None;
            self.ops.push(Op::Quitar(uids.clone()));
        }
        n
    }

    /// Deja `lista` como contenido entero.
    pub fn reemplazar_todo(&mut self, lista: Vec<Mensaje>) {
        self.mensajes = Arc::new(lista.clone());
        self.en_su_sitio = None;
        self.ops.push(Op::ReemplazarTodo(lista));
    }

    pub fn ops(&self) -> &[Op] {
        &self.ops
    }

    /// Si solo anadio (lo barato: una linea al final).
    pub fn solo_altas(&self) -> bool {
        self.ops.iter().all(|o| matches!(o, Op::Anadir(_)))
    }

    /// Los codigos unicos que toco (`None` con un reemplazo entero).
    pub fn uids_tocados(&self) -> Option<BTreeSet<String>> {
        let mut s = BTreeSet::new();
        for o in &self.ops {
            match o {
                Op::Anadir(l) => s.extend(l.iter().map(Mensaje::codigo_unico)),
                Op::Poner(m) => {
                    s.insert(m.codigo_unico());
                }
                Op::Quitar(u) => s.extend(u.iter().cloned()),
                Op::ReemplazarTodo(_) => return None,
            }
        }
        Some(s)
    }

    /// Lo que quedo, lo que se hizo y, si todo fue en su sitio, donde.
    pub fn en_partes(self) -> (Arc<Vec<Mensaje>>, Vec<Op>, Option<EnSuSitio>) {
        (self.mensajes, self.ops, self.en_su_sitio)
    }
}

/// **El contrato.** Seguro desde cualquier hilo. Las lecturas pueden tocar
/// el disco: no desde el hilo de la ventana con un chat grande.
pub trait AlmacenDeMensajes: Send + Sync {
    /// Los chats con su resumen, en el orden de la lista de fichas.
    fn chats(&self) -> R<Vec<ResumenDeChat>>;

    /// Los mensajes de `chat`, en el orden del almacen. Instantanea inmutable.
    fn del_chat(&self, chat: &str) -> R<Arc<Vec<Mensaje>>>;

    /// Los ultimos `cuantos` de `chat`.
    fn final_del_chat(&self, chat: &str, cuantos: usize) -> R<Vec<Mensaje>> {
        let l = self.del_chat(chat)?;
        Ok(l[l.len().saturating_sub(cuantos)..].to_vec())
    }

    /// El primero de `chat` con ese codigo unico.
    fn por_uid(&self, chat: &str, uid: &str) -> R<Option<Mensaje>> {
        Ok(self
            .del_chat(chat)?
            .iter()
            .find(|m| m.codigo_unico() == uid)
            .cloned())
    }

    /// **Busqueda de texto** sin mayusculas ni tildes en `texto`, `nombre` y
    /// `transcripcion`; todas las palabras (como principio de palabra). Lo
    /// mas nuevo primero, como mucho `limite`. Devuelve `(chat, mensaje)`.
    fn buscar(
        &self,
        consulta: &str,
        chat: Option<&str>,
        limite: usize,
    ) -> R<Vec<(String, Mensaje)>>;

    /// Codigo unico → resumen SHA de cada mensaje de `chat` (el primero si
    /// la clave se repite): el que usa la sincronizacion.
    fn resumenes(&self, chat: &str) -> R<BTreeMap<String, String>>;

    /// Las filas de coleccion de `chat` (texto con un documento `fila`).
    fn filas_de_coleccion(&self, chat: &str) -> R<Vec<Mensaje>> {
        Ok(self
            .del_chat(chat)?
            .iter()
            .filter(|m| crate::codec::doc(m).as_deref() == Some("fila"))
            .cloned()
            .collect())
    }

    /// Los valores de una propiedad en las filas de `chat`.
    fn valores(&self, chat: &str, propiedad: &str) -> R<Vec<ValorDeFila>> {
        Ok(crate::codec::valores_de(
            &self.filas_de_coleccion(chat)?,
            propiedad,
        ))
    }

    /// **La unica forma de cambiar un chat.** `bloque` ve lo ultimo; si
    /// devuelve error, no cambia nada. Ver [`transaccion`] para el atajo con
    /// valor de vuelta.
    fn transaccion_dyn(
        &self,
        chat: &str,
        espera: Espera,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<()>;

    /// Escribe en `salida` el chat en el formato `guardados.jsonl` de
    /// siempre (lineas ilegibles incluidas). Devuelve cuantos mensajes.
    fn exportar_jsonl(&self, chat: &str, salida: &mut dyn Write) -> R<usize>;

    /// Espera a que todo lo pendiente este en disco.
    fn vaciar(&self) -> R<()>;

    /// Sube con cada cambio en memoria.
    fn version(&self) -> u64;

    /// Los cambios con version mayor que `version` (los ultimos que se
    /// recuerdan; si faltan, uno con `uids: None` por los chats perdidos).
    fn cambios_desde(&self, version: u64) -> Vec<CambioEnChats>;

    /// Un numero que cambia cuando cambia el contenido de `chat` (tambien si
    /// lo cambio otro) y se queda igual si no.
    fn firma(&self, chat: &str) -> u64;

    /// Suelta las caches de lectura.
    fn soltar_cache(&self);
}

/// Atajo de [`AlmacenDeMensajes::transaccion_dyn`] con valor de vuelta.
pub fn transaccion<T>(
    a: &dyn AlmacenDeMensajes,
    chat: &str,
    espera: Espera,
    bloque: impl FnOnce(&mut Transaccion) -> R<T>,
) -> R<T> {
    let mut bloque = Some(bloque);
    let mut salida = None;
    a.transaccion_dyn(chat, espera, &mut |t| {
        let b = bloque
            .take()
            .ok_or_else(|| ErrorDeAlmacen("transaccion repetida".into()))?;
        salida = Some(b(t)?);
        Ok(())
    })?;
    salida.ok_or_else(|| ErrorDeAlmacen("transaccion sin hacer".into()))
}

/// **Cambia un mensaje de `chat` por su `id`** (`MensajesStore.cambiarUno`,
/// paso 8, fase A): lo mismo que recorrer la lista cambiando los que lo
/// llevan, pero en su sitio. Si el `id` o su codigo unico se repiten, o el
/// cambio le da otro codigo, se va por la lista entera. Si no hay ninguno con
/// ese `id` no se escribe nada y da `false`.
pub fn cambiar_uno(
    a: &dyn AlmacenDeMensajes,
    chat: &str,
    id: &str,
    espera: Espera,
    cambio: &dyn Fn(&Mensaje) -> Mensaje,
) -> R<bool> {
    transaccion(a, chat, espera, |t| {
        let mut suyos = t.mensajes().iter().filter(|m| m.id == id);
        let Some(m) = suyos.next() else {
            return Ok(false);
        };
        let uid = m.codigo_unico();
        let nuevo = cambio(m);
        let unico = suyos.next().is_none()
            && nuevo.codigo_unico() == uid
            && t.mensajes()
                .iter()
                .filter(|m| m.codigo_unico() == uid)
                .nth(1)
                .is_none();
        if unico {
            t.poner(nuevo);
        } else {
            let lista = t.mensajes().iter();
            let lista = lista.map(|m| if m.id == id { cambio(m) } else { m.clone() });
            t.reemplazar_todo(lista.collect());
        }
        Ok(true)
    })
}

/// Los avisos de cambio de un almacen: una cola corta y la version.
#[derive(Default)]
pub struct Avisos {
    estado: Mutex<(u64, VecDeque<CambioEnChats>)>,
}

/// Cuantos cambios se recuerdan.
const RECORDADOS: usize = 512;

impl Avisos {
    pub fn version(&self) -> u64 {
        self.estado.lock().unwrap_or_else(|e| e.into_inner()).0
    }

    /// Apunta un cambio y devuelve su version.
    pub fn avisar(&self, chats: BTreeSet<String>, uids: Option<BTreeSet<String>>) -> u64 {
        let mut g = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        g.0 += 1;
        let version = g.0;
        g.1.push_back(CambioEnChats {
            version,
            chats,
            uids,
        });
        while g.1.len() > RECORDADOS {
            g.1.pop_front();
        }
        version
    }

    pub fn desde(&self, version: u64) -> Vec<CambioEnChats> {
        let g = self.estado.lock().unwrap_or_else(|e| e.into_inner());
        let primero = g.1.front().map_or(g.0 + 1, |c| c.version);
        let mut salida = Vec::new();
        if version + 1 < primero && version < g.0 {
            // Se perdieron cambios: se dice «no se sabe que» por todos.
            salida.push(CambioEnChats {
                version: primero.saturating_sub(1),
                chats: g.1.iter().flat_map(|c| c.chats.iter().cloned()).collect(),
                uids: None,
            });
        }
        salida.extend(g.1.iter().filter(|c| c.version > version).cloned());
        salida
    }
}
