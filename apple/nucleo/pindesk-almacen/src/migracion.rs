//! **Migracion segura de los `guardados.jsonl` a SQLite** (S3;
//! `almacen/migracion/*.kt` y `docs/almacen/migracion.md` de Android),
//! adaptada a un cuaderno por chat.
//!
//! - [`AlmacenDoble`]: el almacen que usa la app. **El JSONL sigue siendo el
//!   principal y se sigue escribiendo siempre** (vuelta atras = apagar el
//!   interruptor: el JSONL esta completo). Cada transaccion se **refleja**
//!   en la sombra SQLite desde un hilo propio (nunca frena a quien escribe:
//!   encolar es O(1)).
//! - **Generaciones por chat** (R2 de Android): la generacion de un chat en
//!   el JSONL es la firma de su cuaderno (largo, fecha y los ultimos 4 KB);
//!   la sombra apunta la que ha aplicado (`migracion.gen.<chat>`) en la
//!   misma transaccion SQL que el cambio, y solo si la cadena sigue (su
//!   generacion era la de justo antes; si no, la borra). **Un chat se sirve
//!   de SQLite solo si las dos coinciden**. En el PC importa mas que en el
//!   movil: muchos sitios aun escriben el cuaderno a mano, y cualquier
//!   escritura asi cambia la firma y el chat vuelve a leerse del JSONL hasta
//!   que el vigia lo pone al dia.
//! - [`Migracion`]: de fondo y con pausas (descansa lo mismo que tardo, tope
//!   100 ms): mira el espacio, abre la base, **importa** cada chat (una
//!   transaccion por chat con su generacion: reanudable), **verifica** chat
//!   a chat (recuento, claves en orden y resumenes SHA) y reimporta lo que
//!   no cuadre, apuntandolo en un registro local sin datos personales;
//!   verificacion completa semanal; exportacion periodica a JSONL (con su
//!   interruptor, apagada como en Android hasta el paso 8).
//! - [`Interruptor`]: archivos de texto en `<raiz>/almacen/` (`lecturas`,
//!   `sombra`, `copia`), con los **valores por omision de Android**: sombra
//!   encendida y lecturas `todo` (que solo sirven un chat cuyas dos
//!   generaciones cuadran).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{Duration, Instant};

use crate::contrato::*;
use crate::jsonl::{AlmacenJsonl, firma_de};
use crate::resumen::Resumidor;
use crate::sqlite::{Ajuste, AlmacenSqlite};

fn bloquear<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

/// Cada cuanto mira el vigia si alguien escribio.
const VIGIA: Duration = Duration::from_secs(20);

/// La clave de la generacion de un chat en la sombra.
pub fn clave_gen(chat: &str) -> String {
    format!("migracion.gen.{chat}")
}

/// Cuando se hizo la ultima verificacion completa (ms).
pub const CLAVE_VERIFICADA: &str = "migracion.verificada";
/// Cuando se hizo la ultima exportacion de seguridad (ms).
pub const CLAVE_COPIA: &str = "migracion.copia";
/// Cada cuanto la verificacion completa.
pub const SEMANA_MS: i64 = 7 * 24 * 3_600_000;
/// Cada cuanto la exportacion (si esta encendida).
pub const DIA_MS: i64 = 24 * 3_600_000;
/// Lo minimo libre en el disco para crear o llenar la base.
pub const ESPACIO_MINIMO: u64 = 200 * 1024 * 1024;
/// Con tantas tareas en cola el reflejo se desconecta (no da abasto).
pub const COLA_MAXIMA: usize = 20_000;

// ───────────────────────────── interruptor ─────────────────────────────

/// Que se lee de SQLite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lecturas {
    /// Todo lo que cuadre (por omision, como Android).
    Todo,
    /// Solo los chats de coleccion (`col…`).
    Colecciones,
    /// Nada: la vuelta atras.
    Apagado,
}

impl Lecturas {
    fn de(t: Option<&str>) -> Lecturas {
        match t.map(str::trim) {
            None | Some("") | Some("todo") => Lecturas::Todo,
            Some("colecciones") => Lecturas::Colecciones,
            _ => Lecturas::Apagado,
        }
    }

    fn texto(self) -> &'static str {
        match self {
            Lecturas::Todo => "todo",
            Lecturas::Colecciones => "colecciones",
            Lecturas::Apagado => "apagado",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct EstadoInterruptor {
    lecturas: Lecturas,
    sombra: bool,
    copia: bool,
}

/// **Los interruptores** (`Interruptor.kt`): leerlos nunca toca el disco
/// (copia en memoria que relee la migracion en cada vuelta).
pub struct Interruptor {
    dir: PathBuf,
    estado: Mutex<EstadoInterruptor>,
}

impl Interruptor {
    pub fn de(raiz: &Path) -> Interruptor {
        let i = Interruptor {
            dir: raiz.join("almacen"),
            estado: Mutex::new(EstadoInterruptor {
                lecturas: Lecturas::Todo,
                sombra: true,
                copia: false,
            }),
        };
        i.releer();
        i
    }

    fn leer(&self, nombre: &str) -> Option<String> {
        std::fs::read_to_string(self.dir.join(nombre)).ok()
    }

    /// Vuelve a leer los archivos.
    pub fn releer(&self) {
        let e = EstadoInterruptor {
            lecturas: Lecturas::de(self.leer("lecturas").as_deref()),
            sombra: self.leer("sombra").is_none_or(|t| t.trim() != "apagada"),
            copia: self.leer("copia").is_some_and(|t| t.trim() == "encendida"),
        };
        *bloquear(&self.estado) = e;
    }

    pub fn lecturas(&self) -> Lecturas {
        bloquear(&self.estado).lecturas
    }

    pub fn sombra(&self) -> bool {
        bloquear(&self.estado).sombra
    }

    pub fn copia(&self) -> bool {
        bloquear(&self.estado).copia
    }

    fn escribir(&self, nombre: &str, texto: &str) -> std::io::Result<()> {
        std::fs::create_dir_all(&self.dir)?;
        pindesk_sistema::duradero::escribir(&self.dir.join(nombre), texto.as_bytes())
    }

    /// Que leer de SQLite (vale en el acto).
    pub fn pedir(&self, l: Lecturas) -> std::io::Result<()> {
        self.escribir("lecturas", l.texto())?;
        bloquear(&self.estado).lecturas = l;
        Ok(())
    }

    /// Enciende o apaga la sombra (apagada: ni base, ni reflejo, ni vigia).
    pub fn permitir_sombra(&self, si: bool) -> std::io::Result<()> {
        self.escribir("sombra", if si { "encendida" } else { "apagada" })?;
        bloquear(&self.estado).sombra = si;
        Ok(())
    }

    /// La exportacion periodica a JSONL.
    pub fn permitir_copia(&self, si: bool) -> std::io::Result<()> {
        self.escribir("copia", if si { "encendida" } else { "apagada" })?;
        bloquear(&self.estado).copia = si;
        Ok(())
    }

    /// **«Volver al almacen anterior»**: todo del JSONL y sin sombra.
    pub fn volver_al_anterior(&self) -> std::io::Result<()> {
        self.pedir(Lecturas::Apagado)?;
        self.permitir_sombra(false)
    }
}

/// Si `chat` es el de una coleccion (el unico predicado, en `pindesk-proyecto`).
pub use pindesk_proyecto::almacen::es_chat_de_coleccion;

// ───────────────────────────── registro ─────────────────────────────

/// **El registro local sin datos personales** (`RegistroDeDiagnostico.kt`):
/// `<raiz>/almacen/registro.txt`, una linea por evento, con el chat
/// resumido (nunca nombres ni textos). Se recorta a las ultimas 500 lineas.
pub fn registrar(raiz: &Path, evento: &str, chat: Option<&str>, n: usize) {
    let dir = raiz.join("almacen");
    if std::fs::create_dir_all(&dir).is_err() {
        return;
    }
    let ruta = dir.join("registro.txt");
    let chat = chat
        .map(|c| pindesk_sincro::canonico::sha256_hex(c.as_bytes())[..8].to_string())
        .unwrap_or_else(|| "-".into());
    let linea = format!("{} {evento} {chat} {n}\n", ahora_ms());
    let mut texto = std::fs::read_to_string(&ruta).unwrap_or_default();
    texto.push_str(&linea);
    let lineas: Vec<&str> = texto.lines().collect();
    let desde = lineas.len().saturating_sub(500);
    let mut salida = lineas[desde..].join("\n");
    salida.push('\n');
    let _ = std::fs::write(&ruta, salida);
}

// ───────────────────────────── el almacen doble ─────────────────────────────

struct Tarea {
    chat: String,
    antes: u64,
    despues: u64,
    ops: Vec<Op>,
}

#[derive(Default)]
struct Reflejo {
    cola: Option<Sender<Tarea>>,
    /// Tareas encoladas por chat y en total.
    pendientes: HashMap<String, usize>,
    total: usize,
}

// ───────────────────────────── el estado ─────────────────────────────

/// **En que punto esta la migracion** (`EstadoDeMigracion` de Android), para
/// Ajustes › Rendimiento › «Base de datos rapida», las pruebas y el registro.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EstadoDeMigracion {
    /// Aun no ha empezado en este arranque.
    Esperando,
    /// La sombra apagada (`<raiz>/almacen/sombra` dice `apagada`).
    Apagada,
    /// No hay sitio: no se empieza y el JSONL sigue igual.
    SinEspacio,
    /// Poniendo los chats en la base: `hechos` de `total`, desde `desde` (ms).
    Importando {
        hechos: usize,
        total: usize,
        desde: i64,
    },
    /// Todos los chats cuadran: se sirven de SQLite.
    Verde { chats: usize },
    /// Algun chat no se pudo poner al dia en esta vuelta (se reintenta).
    ConDiferencias { chats: usize },
    /// Algo fallo (la base, el disco): todo del JSONL hasta la proxima vuelta.
    Suspendida(String),
}

/// **Lo que ensena Ajustes** (`EstadoVisible` de `TarjetaDelAlmacen.kt`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EstadoVisible {
    Activa,
    Migrando(u32),
    EnEspera(Motivo),
}

/// Por que esta en espera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    Apagada,
    SinEspacio,
    Comprobando,
    Reintento,
}

impl EstadoVisible {
    /// La regla de Android: «migrando» solo si pasa de 1 s y nunca 100 %.
    pub fn de(e: &EstadoDeMigracion, encendida: bool, ahora: i64) -> EstadoVisible {
        use EstadoDeMigracion as E;
        if !encendida {
            return EstadoVisible::EnEspera(Motivo::Apagada);
        }
        match e {
            E::Verde { .. } => EstadoVisible::Activa,
            E::Importando { desde, .. } if *desde > 0 && ahora - desde < 1_000 => {
                EstadoVisible::EnEspera(Motivo::Comprobando)
            }
            E::Importando { hechos, total, .. } => EstadoVisible::Migrando(if *total == 0 {
                0
            } else {
                ((*hechos as u64 * 100 / *total as u64) as u32).min(99)
            }),
            E::SinEspacio => EstadoVisible::EnEspera(Motivo::SinEspacio),
            E::Apagada => EstadoVisible::EnEspera(Motivo::Apagada),
            E::Suspendida(_) | E::ConDiferencias { .. } => {
                EstadoVisible::EnEspera(Motivo::Reintento)
            }
            E::Esperando => EstadoVisible::EnEspera(Motivo::Comprobando),
        }
    }
}

/// Lo que la migracion deja en disco (la base, su WAL y la copia), en bytes.
pub fn bytes_en_disco(raiz: &Path) -> u64 {
    let base = raiz.join(crate::sqlite::esquema::ARCHIVO);
    let mut n = 0;
    for ext in ["", "-wal", "-shm", "-journal"] {
        n += std::fs::metadata(format!("{}{ext}", base.display())).map_or(0, |m| m.len());
    }
    if let Ok(d) = std::fs::read_dir(raiz.join("almacen").join("copia")) {
        for e in d.flatten() {
            n += e
                .metadata()
                .map_or(0, |m| if m.is_file() { m.len() } else { 0 });
        }
    }
    n
}

/// Borra la base (y su WAL) y la copia de seguridad. Solo con la sombra ya
/// desconectada: el JSONL es la verdad y no se toca. Si algo no se deja
/// borrar (abierto por otro hilo), lo apunta en `<raiz>/almacen/borrar` y se
/// termina en el arranque siguiente ([`Migracion::arrancar`]).
fn borrar_la_base(raiz: &Path) -> bool {
    let base = raiz.join(crate::sqlite::esquema::ARCHIVO);
    let mut todo = true;
    for ext in ["", "-wal", "-shm", "-journal"] {
        let f = PathBuf::from(format!("{}{ext}", base.display()));
        if f.exists() && std::fs::remove_file(&f).is_err() {
            todo = false;
        }
    }
    let copia = raiz.join("almacen").join("copia");
    if copia.exists() && std::fs::remove_dir_all(&copia).is_err() {
        todo = false;
    }
    let marca = raiz.join("almacen").join(PENDIENTE_DE_BORRAR);
    if todo {
        let _ = std::fs::remove_file(&marca);
    } else {
        let _ = std::fs::create_dir_all(raiz.join("almacen"));
        let _ = std::fs::write(&marca, b"1");
    }
    todo
}

/// La marca de «la base queda por borrar» (ver [`borrar_la_base`]).
const PENDIENTE_DE_BORRAR: &str = "borrar";

/// **El almacen que usa la app** (`AlmacenDoble.kt`).
pub struct AlmacenDoble {
    jsonl: Arc<AlmacenJsonl>,
    sombra: RwLock<Option<Arc<AlmacenSqlite>>>,
    interruptor: Arc<Interruptor>,
    reflejo: Arc<Mutex<Reflejo>>,
    /// Los fallos de la base vistos al conectar: si suben, no se sirve nada.
    fallos_al_conectar: AtomicU64,
    /// En que punto esta la migracion.
    estado: Mutex<EstadoDeMigracion>,
    /// Se pidio una vuelta ya (encender desde Ajustes).
    despierta: AtomicBool,
}

impl AlmacenDoble {
    pub fn new(raiz: &Path, resumidor: Resumidor) -> AlmacenDoble {
        AlmacenDoble {
            jsonl: Arc::new(AlmacenJsonl::new(raiz, resumidor)),
            sombra: RwLock::new(None),
            interruptor: Arc::new(Interruptor::de(raiz)),
            reflejo: Arc::new(Mutex::new(Reflejo::default())),
            fallos_al_conectar: AtomicU64::new(0),
            estado: Mutex::new(EstadoDeMigracion::Esperando),
            despierta: AtomicBool::new(false),
        }
    }

    /// En que punto esta la migracion.
    pub fn estado(&self) -> EstadoDeMigracion {
        bloquear(&self.estado).clone()
    }

    fn fijar(&self, e: EstadoDeMigracion) {
        *bloquear(&self.estado) = e;
    }

    /// Lo que ensena Ajustes ahora.
    pub fn estado_visible(&self) -> EstadoVisible {
        EstadoVisible::de(&self.estado(), self.interruptor.sombra(), ahora_ms())
    }

    /// **«Volver al almacen anterior»** (`Migracion.apagar`): apaga la sombra
    /// en el acto (todo se lee y se escribe solo en el JSONL, como antes) y,
    /// con `liberar`, borra la base y la copia para devolver el espacio. No
    /// se pierde nada: el JSONL se ha escrito siempre.
    pub fn apagar(&self, liberar: bool) -> std::io::Result<()> {
        self.interruptor.permitir_sombra(false)?;
        self.desconectar();
        if liberar {
            let _ = borrar_la_base(self.jsonl.raiz());
            registrar(self.jsonl.raiz(), "espacio-liberado", None, 0);
        }
        self.fijar(EstadoDeMigracion::Apagada);
        Ok(())
    }

    /// **Vuelve a encender la base rapida** (`ArranqueDeLaMigracion.encender`):
    /// apunta el interruptor y pide a la migracion una vuelta ya.
    pub fn encender(&self) -> std::io::Result<()> {
        self.interruptor.permitir_sombra(true)?;
        self.fijar(EstadoDeMigracion::Esperando);
        self.despierta.store(true, Ordering::SeqCst);
        Ok(())
    }

    pub fn jsonl(&self) -> &Arc<AlmacenJsonl> {
        &self.jsonl
    }

    pub fn interruptor(&self) -> &Arc<Interruptor> {
        &self.interruptor
    }

    pub fn sombra(&self) -> Option<Arc<AlmacenSqlite>> {
        self.sombra
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Conecta la sombra y su reflejo.
    pub fn conectar(&self, s: Arc<AlmacenSqlite>) {
        let (tx, rx) = mpsc::channel::<Tarea>();
        let reflejo = self.reflejo.clone();
        let s2 = s.clone();
        let raiz = self.jsonl.raiz().to_path_buf();
        let _ = std::thread::Builder::new()
            .name("pindesk-reflejo".into())
            .spawn(move || {
                for t in rx {
                    let ajuste = Ajuste {
                        clave: clave_gen(&t.chat),
                        valor: Some(t.despues.to_string()),
                        esperado: Some(Some(t.antes.to_string())),
                    };
                    let mut ops = Some(t.ops);
                    let r =
                        s2.transaccion_con(&t.chat, Espera::Agrupada, vec![ajuste], &mut |tr| {
                            for o in ops.take().unwrap_or_default() {
                                match o {
                                    Op::Anadir(l) => tr.anadir(l),
                                    Op::Poner(m) => {
                                        tr.poner(m);
                                    }
                                    Op::Quitar(u) => {
                                        tr.quitar(&u);
                                    }
                                    Op::ReemplazarTodo(l) => tr.reemplazar_todo(l),
                                }
                            }
                            Ok(())
                        });
                    if r.is_err() {
                        // Un fallo de la sombra nunca hace fallar al JSONL:
                        // el chat deja de cuadrar y el vigia lo reimporta.
                        registrar(&raiz, "reflejo-fallo", Some(&t.chat), 0);
                    }
                    let mut g = bloquear(&reflejo);
                    g.total = g.total.saturating_sub(1);
                    if let Some(n) = g.pendientes.get_mut(&t.chat) {
                        *n = n.saturating_sub(1);
                        if *n == 0 {
                            g.pendientes.remove(&t.chat);
                        }
                    }
                }
            });
        self.fallos_al_conectar
            .store(s.escrituras_fallidas(), Ordering::SeqCst);
        bloquear(&self.reflejo).cola = Some(tx);
        *self.sombra.write().unwrap_or_else(|e| e.into_inner()) = Some(s);
    }

    /// Desconecta la sombra (interruptor apagado): todo vuelve al JSONL.
    pub fn desconectar(&self) {
        bloquear(&self.reflejo).cola = None;
        if let Some(s) = self
            .sombra
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .take()
        {
            s.cerrar();
        }
    }

    /// Si el reflejo tiene tareas pendientes de `chat` (o de alguno).
    pub fn reflejando(&self, chat: Option<&str>) -> bool {
        let g = bloquear(&self.reflejo);
        match chat {
            Some(c) => g.pendientes.contains_key(c),
            None => g.total > 0,
        }
    }

    /// **Si `chat` se sirve de SQLite**: interruptor, sombra sana, sin
    /// reflejo pendiente y las dos generaciones iguales.
    /// S4: los resumenes de la columna `sha` de un chat (ficha), solo si la
    /// sombra lo sirve ahora (generaciones iguales, nada pendiente).
    pub fn resumenes_guardados(&self, chat: &str) -> Option<HashMap<String, (u64, String)>> {
        self.sirve(chat)?.resumenes_con_huella(chat).ok()
    }

    pub fn sirve(&self, chat: &str) -> Option<Arc<AlmacenSqlite>> {
        match self.interruptor.lecturas() {
            Lecturas::Apagado => return None,
            Lecturas::Colecciones if !es_chat_de_coleccion(chat) => return None,
            _ => {}
        }
        let s = self.sombra()?;
        if s.escrituras_fallidas() != self.fallos_al_conectar.load(Ordering::SeqCst)
            || self.reflejando(Some(chat))
        {
            return None;
        }
        let generacion = s.ajuste(&clave_gen(chat)).ok()??;
        (generacion == firma_de(&self.jsonl.ruta(chat)).to_string()).then_some(s)
    }

    fn reflejar(&self, chat: &str, antes: u64, despues: u64, ops: Vec<Op>) {
        let mut g = bloquear(&self.reflejo);
        let Some(cola) = g.cola.clone() else { return };
        if g.total >= COLA_MAXIMA {
            // No da abasto: se desconecta el reflejo; la verificacion lo
            // pone al dia (los chats dejan de cuadrar solos).
            g.cola = None;
            registrar(self.jsonl.raiz(), "cola-llena", None, g.total);
            return;
        }
        if cola
            .send(Tarea {
                chat: chat.to_string(),
                antes,
                despues,
                ops,
            })
            .is_ok()
        {
            g.total += 1;
            *g.pendientes.entry(chat.to_string()).or_default() += 1;
        }
    }
}

impl AlmacenDeMensajes for AlmacenDoble {
    fn chats(&self) -> R<Vec<ResumenDeChat>> {
        self.jsonl.chats()
    }

    fn del_chat(&self, chat: &str) -> R<Arc<Vec<Mensaje>>> {
        if let Some(s) = self.sirve(chat)
            && let Ok(l) = s.del_chat(chat)
        {
            return Ok(l);
        }
        self.jsonl.del_chat(chat)
    }

    fn final_del_chat(&self, chat: &str, cuantos: usize) -> R<Vec<Mensaje>> {
        if let Some(s) = self.sirve(chat)
            && let Ok(l) = s.final_del_chat(chat, cuantos)
        {
            return Ok(l);
        }
        self.jsonl.final_del_chat(chat, cuantos)
    }

    fn buscar(
        &self,
        consulta: &str,
        chat: Option<&str>,
        limite: usize,
    ) -> R<Vec<(String, Mensaje)>> {
        let todos_cuadran = |s: &AlmacenSqlite| {
            let gens = s.ajustes_con_prefijo("migracion.gen.").unwrap_or_default();
            self.jsonl.fichas().iter().all(|c| {
                gens.get(&clave_gen(c)) == Some(&firma_de(&self.jsonl.ruta(c)).to_string())
            })
        };
        let servida = match chat {
            Some(c) => self.sirve(c),
            None if self.interruptor.lecturas() == Lecturas::Todo && !self.reflejando(None) => {
                self.sombra().filter(|s| todos_cuadran(s))
            }
            None => None,
        };
        if let Some(s) = servida
            && let Ok(r) = s.buscar(consulta, chat, limite)
        {
            return Ok(r);
        }
        self.jsonl.buscar(consulta, chat, limite)
    }

    fn resumenes(&self, chat: &str) -> R<BTreeMap<String, String>> {
        if let Some(s) = self.sirve(chat)
            && let Ok(r) = s.resumenes(chat)
        {
            return Ok(r);
        }
        self.jsonl.resumenes(chat)
    }

    fn transaccion_dyn(
        &self,
        chat: &str,
        espera: Espera,
        bloque: &mut dyn FnMut(&mut Transaccion) -> R<()>,
    ) -> R<()> {
        if let Some((antes, despues, ops)) =
            self.jsonl.transaccion_con_firmas(chat, espera, bloque)?
        {
            self.reflejar(chat, antes, despues, ops);
        }
        Ok(())
    }

    fn exportar_jsonl(&self, chat: &str, salida: &mut dyn Write) -> R<usize> {
        self.jsonl.exportar_jsonl(chat, salida)
    }

    fn vaciar(&self) -> R<()> {
        self.jsonl.vaciar()
    }

    fn version(&self) -> u64 {
        self.jsonl.version()
    }

    fn cambios_desde(&self, version: u64) -> Vec<CambioEnChats> {
        self.jsonl.cambios_desde(version)
    }

    fn firma(&self, chat: &str) -> u64 {
        self.jsonl.firma(chat)
    }

    fn soltar_cache(&self) {
        self.jsonl.soltar_cache();
        if let Some(s) = self.sombra() {
            s.soltar_cache();
        }
    }
}

// ───────────────────────────── la migracion ─────────────────────────────

/// Que paso con un chat al ponerlo al dia.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AlDia {
    /// Coincidia: solo se apunto su generacion.
    Cuadraba,
    /// No coincidia (o no estaba): se reimporto.
    Reimportado,
    /// El JSONL cambio mientras, o no se dejo leer: se deja para luego.
    Aplazado,
}

/// **La migracion de fondo** (`Migracion.kt`).
pub struct Migracion {
    doble: Arc<AlmacenDoble>,
    parar: Arc<AtomicBool>,
}

impl Migracion {
    pub fn new(doble: Arc<AlmacenDoble>) -> Migracion {
        Migracion {
            doble,
            parar: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn parar(&self) {
        self.parar.store(true, Ordering::SeqCst);
    }

    fn raiz(&self) -> &Path {
        self.doble.jsonl.raiz()
    }

    /// Si hay sitio para la base.
    fn hay_espacio(&self) -> bool {
        pindesk_sistema::archivos::espacio_libre(self.raiz()).is_none_or(|l| l >= ESPACIO_MINIMO)
    }

    /// Abre y conecta la sombra si toca y no esta. Devuelve si esta.
    pub fn asegurar_sombra(&self) -> bool {
        let i = &self.doble.interruptor;
        i.releer();
        if !i.sombra() {
            if self.doble.sombra().is_some() {
                self.doble.desconectar();
                registrar(self.raiz(), "sombra-apagada", None, 0);
            }
            self.doble.fijar(EstadoDeMigracion::Apagada);
            return false;
        }
        if self.doble.sombra().is_some() {
            return true;
        }
        if !self.hay_espacio() {
            registrar(self.raiz(), "sin-espacio", None, 0);
            self.doble.fijar(EstadoDeMigracion::SinEspacio);
            return false;
        }
        match AlmacenSqlite::abrir(self.raiz(), self.doble.jsonl.resumidor().clone()) {
            Ok(s) => {
                if s.recreada {
                    registrar(self.raiz(), "base-nueva", None, 0);
                }
                self.doble.conectar(Arc::new(s));
                true
            }
            Err(_) => {
                registrar(self.raiz(), "abrir-fallo", None, 0);
                self.doble
                    .fijar(EstadoDeMigracion::Suspendida("abrir".into()));
                false
            }
        }
    }

    /// **Pone al dia un chat**: si `completa` o su generacion no cuadra, lo
    /// compara (recuento, claves en orden y resumenes) y, si no coincide, lo
    /// reimporta, con la generacion en la misma transaccion.
    pub fn poner_al_dia(&self, chat: &str, completa: bool) -> R<AlDia> {
        let Some(s) = self.doble.sombra() else {
            return Ok(AlDia::Aplazado);
        };
        if self.doble.reflejando(Some(chat)) {
            return Ok(AlDia::Aplazado);
        }
        let ruta = self.doble.jsonl.ruta(chat);
        let firma = firma_de(&ruta);
        let generacion = s.ajuste(&clave_gen(chat))?;
        if !completa && generacion.as_deref() == Some(firma.to_string().as_str()) {
            return Ok(AlDia::Cuadraba);
        }
        // «No se pudo leer» nunca es «vacio»: se aplaza sin tocar nada.
        let Ok(c) = self.doble.jsonl.lineas_de(chat) else {
            return Ok(AlDia::Aplazado);
        };
        let resumidor = self.doble.jsonl.resumidor().clone();
        let de_aqui: Vec<(String, String)> = c
            .mensajes
            .iter()
            .zip(c.lineas.iter())
            .map(|(m, l)| (m.codigo_unico(), resumidor(chat, l)))
            .collect();
        let de_alli = s.resumenes_en_orden(chat)?;
        let sigue_igual = || firma_de(&ruta) == firma;
        if de_aqui == de_alli {
            if !sigue_igual() {
                return Ok(AlDia::Aplazado);
            }
            // V1: solo si la sombra sigue en lo que se comparo.
            s.poner_ajustes(vec![Ajuste {
                clave: clave_gen(chat),
                valor: Some(firma.to_string()),
                esperado: Some(generacion),
            }])?;
            return Ok(AlDia::Cuadraba);
        }
        s.importar(
            chat,
            &c,
            vec![Ajuste {
                clave: clave_gen(chat),
                valor: Some(firma.to_string()),
                esperado: None,
            }],
        )?;
        if !sigue_igual() {
            s.poner_ajustes(vec![Ajuste {
                clave: clave_gen(chat),
                valor: None,
                esperado: None,
            }])?;
        }
        registrar(self.raiz(), "reimportado", Some(chat), c.mensajes.len());
        Ok(AlDia::Reimportado)
    }

    /// Quita de la sombra los chats que ya no estan en la lista.
    fn quitar_los_que_no_estan(&self, s: &AlmacenSqlite) -> R<()> {
        let fichas: BTreeSet<String> = self.doble.jsonl.fichas().into_iter().collect();
        for chat in s.chats_guardados()? {
            if !fichas.contains(&chat) {
                s.importar(
                    &chat,
                    &Default::default(),
                    vec![Ajuste {
                        clave: clave_gen(&chat),
                        valor: None,
                        esperado: None,
                    }],
                )?;
            }
        }
        Ok(())
    }

    /// **Una vuelta**: sombra, poner al dia lo que no cuadra (o todo si toca
    /// la verificacion completa), y la exportacion si esta encendida.
    /// Devuelve cuantos chats se reimportaron.
    pub fn una_vuelta(&self) -> R<usize> {
        if !self.asegurar_sombra() {
            return Ok(0);
        }
        let Some(s) = self.doble.sombra() else {
            return Ok(0);
        };
        let ahora = ahora_ms();
        let ultima: i64 = s
            .ajuste(CLAVE_VERIFICADA)?
            .and_then(|t| t.parse().ok())
            .unwrap_or(0);
        let completa = ahora - ultima >= SEMANA_MS;
        let mut reimportados = 0;
        let mut todo_bien = true;
        let fichas = self.doble.jsonl.fichas();
        let total = fichas.len();
        // Ya activa, una vuelta de comprobacion no vuelve a decir «migrando».
        let ensenar = !matches!(self.doble.estado(), EstadoDeMigracion::Verde { .. });
        let desde = ahora_ms();
        let mut aplazados = Vec::new();
        let mut fallo = None;
        for (hechos, chat) in fichas.iter().enumerate() {
            if self.parar.load(Ordering::SeqCst) {
                return Ok(reimportados);
            }
            if ensenar {
                self.doble.fijar(EstadoDeMigracion::Importando {
                    hechos,
                    total,
                    desde,
                });
            }
            let t0 = Instant::now();
            match self.poner_al_dia(chat, completa) {
                Ok(AlDia::Reimportado) => reimportados += 1,
                Ok(AlDia::Cuadraba) => {}
                Ok(AlDia::Aplazado) => aplazados.push(chat.clone()),
                Err(e) => fallo = Some(e.to_string()),
            }
            // Baja prioridad: descansa lo mismo que tardo (tope 100 ms).
            std::thread::sleep(t0.elapsed().min(Duration::from_millis(100)));
        }
        // Lo aplazado (alguien escribia ese chat), otra vez tras un respiro.
        if !aplazados.is_empty() {
            std::thread::sleep(Duration::from_millis(500));
            aplazados.retain(|chat| match self.poner_al_dia(chat, completa) {
                Ok(AlDia::Reimportado) => {
                    reimportados += 1;
                    false
                }
                Ok(AlDia::Cuadraba) => false,
                _ => true,
            });
        }
        if fallo.is_some() || !aplazados.is_empty() {
            todo_bien = false;
        }
        self.quitar_los_que_no_estan(&s)?;
        self.doble.fijar(match fallo {
            _ if !self.doble.interruptor.sombra() => EstadoDeMigracion::Apagada,
            Some(m) => EstadoDeMigracion::Suspendida(m),
            None if !aplazados.is_empty() => EstadoDeMigracion::ConDiferencias {
                chats: aplazados.len(),
            },
            None => EstadoDeMigracion::Verde { chats: total },
        });
        if completa && todo_bien {
            s.poner_ajustes(vec![Ajuste {
                clave: CLAVE_VERIFICADA.into(),
                valor: Some(ahora.to_string()),
                esperado: None,
            }])?;
            registrar(self.raiz(), "verificada", None, reimportados);
        }
        if self.doble.interruptor.copia() {
            let ultima: i64 = s
                .ajuste(CLAVE_COPIA)?
                .and_then(|t| t.parse().ok())
                .unwrap_or(0);
            if ahora - ultima >= DIA_MS {
                let n = exportar_copia(&s, &self.raiz().join("almacen").join("copia"))?;
                s.poner_ajustes(vec![Ajuste {
                    clave: CLAVE_COPIA.into(),
                    valor: Some(ahora.to_string()),
                    esperado: None,
                }])?;
                registrar(self.raiz(), "copia", None, n);
            }
        }
        Ok(reimportados)
    }

    /// El ultimo numero del diario de la sincronizacion de la raiz.
    fn diario(&self) -> i64 {
        pindesk_sincro::diario::Diario::de(self.raiz()).ultimo()
    }

    /// **Una vuelta ligera**: pone al dia (sin la comparacion completa) los
    /// chats cuya generacion ya no cuadra; los demas solo cuestan mirar la
    /// firma de su cuaderno. Devuelve cuantos se reimportaron.
    pub fn vuelta_ligera(&self) -> usize {
        if self.doble.sombra().is_none() {
            return 0;
        }
        let mut n = 0;
        for chat in self.doble.jsonl.fichas() {
            if self.parar.load(Ordering::SeqCst) {
                break;
            }
            if let Ok(AlDia::Reimportado) = self.poner_al_dia(&chat, false) {
                n += 1;
            }
        }
        n
    }

    /// Arranca la migracion en un hilo de fondo: espera `retraso` (lo caro
    /// no compite con el arranque) y da una vuelta cada `cada`.
    pub fn arrancar(self: Arc<Self>, retraso: Duration, cada: Duration) -> std::io::Result<()> {
        std::thread::Builder::new()
            .name("pindesk-migracion".into())
            .spawn(move || {
                // Lo que «Volver al almacen anterior» no pudo borrar.
                let i = &self.doble.interruptor;
                i.releer();
                if !i.sombra()
                    && self
                        .raiz()
                        .join("almacen")
                        .join(PENDIENTE_DE_BORRAR)
                        .exists()
                {
                    borrar_la_base(self.raiz());
                }
                let mut esperado = Duration::ZERO;
                while esperado < retraso
                    && !self.parar.load(Ordering::SeqCst)
                    && !self.doble.despierta.swap(false, Ordering::SeqCst)
                {
                    std::thread::sleep(Duration::from_millis(250));
                    esperado += Duration::from_millis(250);
                }
                while !self.parar.load(Ordering::SeqCst) {
                    if let Err(e) = self.una_vuelta() {
                        registrar(self.raiz(), "vuelta-fallo", None, 0);
                        self.doble
                            .fijar(EstadoDeMigracion::Suspendida(e.to_string()));
                    }
                    let mut esperado = Duration::ZERO;
                    let mut visto = self.diario();
                    while esperado < cada && !self.parar.load(Ordering::SeqCst) {
                        // Encendida desde Ajustes: la vuelta, ya.
                        if self.doble.despierta.swap(false, Ordering::SeqCst) {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(250));
                        esperado += Duration::from_millis(250);
                        // El vigia: cada 20 s, si alguien escribio (cualquier
                        // escritura de un cuaderno pasa por el diario de la
                        // sincronizacion), pone al dia lo que cambio.
                        if esperado.as_millis() % VIGIA.as_millis() == 0 {
                            let ahora = self.diario();
                            if ahora != visto {
                                visto = ahora;
                                self.vuelta_ligera();
                            }
                        }
                    }
                }
                if let Some(s) = self.doble.sombra() {
                    let _ = s.vaciar();
                }
            })
            .map(|_| ())
    }
}

/// **La exportacion de seguridad**: cada chat de la sombra a
/// `<dir>/<chat>.jsonl` (formato `guardados.jsonl`, escritura atomica y
/// duradera). Devuelve cuantos chats.
pub fn exportar_copia(s: &AlmacenSqlite, dir: &Path) -> R<usize> {
    std::fs::create_dir_all(dir)?;
    let mut n = 0;
    for chat in s.chats_guardados()? {
        let mut b = Vec::new();
        s.exportar_jsonl(&chat, &mut b)?;
        let nombre = pindesk_proyecto::almacen::nombre_seguro(&chat);
        pindesk_sistema::duradero::escribir(&dir.join(format!("{nombre}.jsonl")), &b)?;
        n += 1;
    }
    Ok(n)
}
