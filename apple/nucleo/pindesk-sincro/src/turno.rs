//! **Quien va primero: enviar, lo pulsado a mano y lo automatico**
//! (18-nov-2026, puerto de `sincro/EnvioPrioritario.kt`, `SincroManual.kt` y
//! `Enviados.kt` de Android 0.236, commit `544acceb`; la guia para Windows,
//! §9).
//!
//! El usuario (en el movil): «si se esta sincronizando dice que se esta
//! sincronizando y que no se puede enviar… la prioridad sea el envio de
//! archivos» y «si yo le doy al boton, si yo hago la accion, significa que
//! eso es mas importante». El orden es **envio > manual > automatica**
//! ([`Turno`]):
//!
//! - **Un envio** (un archivo a otro aparato mio, por el `suelto` o por el
//!   codigo/QR) nunca espera a una sincronizacion: no ocupa el cerrojo de la
//!   vuelta, quien recibe lo atiende aunque este sincronizando (va a algo que
//!   ninguna vuelta toca) y, mientras dura, la automatica de aqui no arranca
//!   y la que va **cede** en su siguiente punto seguro. Si el otro dice
//!   «ocupado» igual (un aparato sin actualizar), se reintenta cada
//!   [`Espera::CADA`] hasta [`Espera::TOPE`] en vez de fallar.
//! - **Una manual** (el boton de sincronizar, «Sincronizar con todos», lo
//!   que pide Flow) **espera su turno** en vez de negarse: la automatica de
//!   aqui cede en su punto seguro y a la del otro que se esta atendiendo se
//!   le contesta «ocupado» en su siguiente peticion sin datos detras
//!   ([`Atendida`]). En el `hola` va `manual: true`: quien lo entiende cede
//!   lo suyo ([`pedida_de_fuera`]). La manual no cede ante nada.
//! - **La automatica** (la de fondo y la de las tareas al instante) no
//!   arranca con un envio o una manual en marcha y, si ya iba, cede entre
//!   chat y chat o entre archivo y archivo con [`CEDIDO`], que no es un fallo:
//!   se repite como un «ocupado».
//!
//! **«Enviados»** ([`ENVIADOS`]): el chat de solo este aparato donde Android
//! deja lo que le llega de otro aparato propio. No viaja por ningun camino:
//! el PC no lo ofrece en su `catalogo`, no lo mete en una vuelta, no manda sus
//! lapidas y contesta [`NO_VIAJA`] a cualquier peticion sobre el.
//!
//! Lo puro ([`Cola`], [`Espera`], [`EsperaManual`], [`Atendida`]) se prueba
//! sin red ni hilos; el estado del proceso (cuantos envios y manuales hay) va
//! en atomicos, con guardas que cuentan mientras viven ([`Envio`],
//! [`Manual`]).

use std::sync::Mutex;
use std::sync::atomic::{AtomicI64, AtomicU32, Ordering};

/// El motivo con que se corta una vuelta automatica que cede el paso (a un
/// envio o a una manual): no es un fallo y se repite enseguida. El mismo
/// texto que Android (`EnvioPrioritario.CEDIDO`).
pub const CEDIDO: &str = "La sincronización automática cedió el paso";

/// El id fijo del chat «Enviados» de cada aparato (`Enviados.ID`).
pub const ENVIADOS: &str = "enviados-solo-aqui";

/// Lo que se contesta a quien pide algo de «Enviados» (`Enviados.NO_VIAJA`).
pub const NO_VIAJA: &str = "«Enviados» es solo de este aparato: no se sincroniza";

/// Una manual que espera el cerrojo, cada cuanto se reintenta y hasta cuando
/// (`SincroManual.CADA`, `SincroManual.PLAZO`).
pub const CADA_MANUAL: i64 = 1_500;
pub const PLAZO_MANUAL: i64 = 2 * 60_000;

/// Cuanto vale el «paso, por favor» de otro aparato que sincroniza a mano
/// (`SincroManual.PEDIDA_DE_FUERA`).
pub const PEDIDA_DE_FUERA: i64 = 30_000;

/// Cuanto puede llevar quien atiende sin recibir nada, con una manual
/// esperando, antes de cerrarle (`SincroManual.QUIETA_MAX`): esta muerto o
/// pensando, y el cerrojo lo necesita la manual.
pub const QUIETA_MAX: i64 = 20_000;

/// Cuanto se calla la automatica tras «Detener»
/// (`SincroManual.PAUSA_AL_DETENER`).
pub const PAUSA_AL_DETENER: i64 = 10 * 60_000;

/// El motivo con que se corta una vuelta que el usuario detuvo: no es un
/// fallo (`SincroManual.DETENIDA`).
pub const DETENIDA: &str = "Sincronización detenida";

/// **Cuanto espera quien atiende la siguiente peticion**
/// (`Red.ESPERA_DE_QUIEN_ATIENDE` de Android 0.236): 5 minutos, no 30. Un
/// aparato que se iba de la Wi-Fi a mitad dejaba el cerrojo puesto media hora
/// y el boton girando.
pub const ESPERA_DE_QUIEN_ATIENDE: i64 = 5 * 60_000;

/// Peticiones que traen un archivo detras: se atienden enteras y se corta en
/// la siguiente (`SincroManual.CON_DATOS_DETRAS`).
pub const CON_DATOS_DETRAS: [&str; 5] = [
    "pon",
    "poncaptura",
    "suelto",
    crate::camara::PETICION,
    crate::trozos::VAN,
];

/// Si `chat` es «Enviados» (`Enviados.esLocal`).
pub fn es_local(chat: Option<&str>) -> bool {
    chat == Some(ENVIADOS)
}

/// Los que si pueden viajar: todos menos «Enviados» (`Enviados.sinLocales`).
pub fn sin_locales<'a, I>(chats: I) -> Vec<String>
where
    I: IntoIterator<Item = &'a String>,
{
    chats
        .into_iter()
        .filter(|c| !es_local(Some(c.as_str())))
        .cloned()
        .collect()
}

/// El nombre con que nace «Enviados» (lo que se ve lo pone el idioma).
pub const NOMBRE_ENVIADOS: &str = "Enviados";

const DIA: i64 = 24 * 60 * 60 * 1000;

/// **Cuanto dura lo de «Enviados»** (`Enviados.Caducidad`): 3 o 7 dias, o
/// se mantiene (nunca se borra solo). Se guarda por su nombre.
///
/// Eran 1, 7 o 30 dias o nunca, como Android; el dueno las quiso asi
/// (21-nov-2026: dos botones grandes, «Borrar en 3 días» y «Borrar en 7
/// días», y «Mantener»). Es de este aparato solo (`sincro/enviados.json`,
/// no viaja), asi que no tiene que coincidir con el movil. Lo guardado con
/// los nombres de antes se lee sin perder nada ([`Caducidad::de`]): «1 dia»
/// pasa a 3 (lo mas corto que hay) y «30 dias» a mantener (pasarlo a 7
/// borraria de golpe lo de entre 7 y 30 dias que el usuario queria guardar).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Caducidad {
    TresDias,
    #[default]
    SieteDias,
    Nunca,
}

impl Caducidad {
    pub const TODAS: [Caducidad; 3] = [Caducidad::TresDias, Caducidad::SieteDias, Caducidad::Nunca];

    pub fn dias(self) -> Option<i64> {
        match self {
            Caducidad::TresDias => Some(3),
            Caducidad::SieteDias => Some(7),
            Caducidad::Nunca => None,
        }
    }

    /// El nombre guardado (`TRES_DIAS`, `SIETE_DIAS`, `NUNCA`).
    pub fn nombre(self) -> &'static str {
        match self {
            Caducidad::TresDias => "TRES_DIAS",
            Caducidad::SieteDias => "SIETE_DIAS",
            Caducidad::Nunca => "NUNCA",
        }
    }

    /// Lo que no se conozca (o nada), la de por omision: 7 dias. Los nombres
    /// de antes: `UN_DIA`, 3 dias; `TREINTA_DIAS`, mantener.
    pub fn de(nombre: Option<&str>) -> Caducidad {
        match nombre {
            Some("UN_DIA") => Caducidad::TresDias,
            Some("TREINTA_DIAS") => Caducidad::Nunca,
            _ => Caducidad::TODAS
                .into_iter()
                .find(|c| Some(c.nombre()) == nombre)
                .unwrap_or_default(),
        }
    }

    /// **Cuando se borra** un mensaje de `chat` escrito en `cuando`, o `None`
    /// si no caduca: de otro chat, fijado, o [`Caducidad::Nunca`]
    /// (`Enviados.caduca`).
    pub fn caduca(self, chat: Option<&str>, fijado: bool, cuando: i64) -> Option<i64> {
        let dias = self.dias()?;
        if !es_local(chat) || fijado {
            return None;
        }
        Some(cuando.saturating_add(dias * DIA))
    }

    /// Si ya tocaba borrarlo (`Enviados.caducados`).
    pub fn caducado(self, chat: Option<&str>, fijado: bool, cuando: i64, ahora: i64) -> bool {
        self.caduca(chat, fijado, cuando)
            .is_some_and(|t| t <= ahora)
    }

    /// Si se borra en menos de un dia (`Enviados.porCaducar`): el aviso de
    /// arriba del chat los cuenta.
    pub fn por_caducar(self, chat: Option<&str>, fijado: bool, cuando: i64, ahora: i64) -> bool {
        self.caduca(chat, fijado, cuando)
            .is_some_and(|t| t > ahora && t <= ahora + DIA)
    }
}

// ------------------------------------------------------------ el orden

/// **Quien pide la red**, de lo mas importante a lo menos: el orden de la
/// enumeracion es el de la cola (`Ord`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Turno {
    /// Mandar un archivo a otro aparato mio.
    Envio,
    /// Lo pulsado por el usuario.
    Manual,
    /// La sincronizacion de fondo (y la de las tareas al instante).
    Automatica,
}

/// **Lo que hay en marcha o esperando** en este aparato: cuantos envios,
/// cuantas manuales, y hasta cuando vale el «paso» que pidio una manual de
/// otro aparato. Lo puro de la cola: [`ahora`] da la del proceso.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cola {
    pub envios: u32,
    pub manuales: u32,
    /// Hasta cuando (ms) cuenta como manual la de otro aparato que llego con
    /// `manual: true` estando este ocupado.
    pub de_fuera_hasta: i64,
}

impl Cola {
    /// Hay un envio en marcha (o esperando a que el otro deje de estar
    /// ocupado).
    pub fn hay_envio(&self) -> bool {
        self.envios > 0
    }

    /// Hay una manual en marcha o esperando su turno, aqui o pedida por otro
    /// aparato (`SincroManual.hay`).
    pub fn hay_manual(&self, ahora: i64) -> bool {
        self.manuales > 0 || ahora < self.de_fuera_hasta
    }

    /// **Si `t` puede empezar ya**: el envio y la manual siempre (la manual,
    /// esperando el cerrojo si hace falta); la automatica, solo sin nada mas
    /// importante delante.
    pub fn puede_empezar(&self, t: Turno, ahora: i64) -> bool {
        match t {
            Turno::Envio | Turno::Manual => true,
            Turno::Automatica => !self.hay_envio() && !self.hay_manual(ahora),
        }
    }

    /// **Si `t`, ya en marcha, tiene que ceder en su siguiente punto
    /// seguro** (`Sesion.cederSiToca`): solo la automatica, ante un envio o
    /// una manual. La manual no se corta por un envio.
    pub fn debe_ceder(&self, t: Turno, ahora: i64) -> bool {
        t == Turno::Automatica && !self.puede_empezar(t, ahora)
    }

    /// **El siguiente de la cola**: de lo que espera, lo mas importante que
    /// puede empezar ya. Un envio va antes que una manual y esta antes que la
    /// automatica; la automatica no sale mientras haya algo de lo otro.
    pub fn siguiente(&self, esperando: &[Turno], ahora: i64) -> Option<Turno> {
        esperando
            .iter()
            .copied()
            .filter(|t| self.puede_empezar(*t, ahora))
            .min()
    }
}

// ------------------------------------------------------------ el proceso

static ENVIOS: AtomicU32 = AtomicU32::new(0);
static MANUALES: AtomicU32 = AtomicU32::new(0);
static DE_FUERA_HASTA: AtomicI64 = AtomicI64::new(0);

/// A quien se avisa cuando acaba el ultimo envio o la ultima manual: la
/// sincronizacion automatica, que retoma lo que cedio.
type AlQuedarLibre = Box<dyn Fn() + Send + Sync>;
static AL_QUEDAR_LIBRE: Mutex<Option<AlQuedarLibre>> = Mutex::new(None);

/// La cola de este proceso ahora mismo.
pub fn ahora() -> Cola {
    Cola {
        envios: ENVIOS.load(Ordering::SeqCst),
        manuales: MANUALES.load(Ordering::SeqCst),
        de_fuera_hasta: DE_FUERA_HASTA.load(Ordering::SeqCst),
    }
}

/// Lo que se llama al acabar el ultimo envio o la ultima manual (lo pone la
/// sincronizacion automatica para despertarse).
pub fn al_quedar_libre(f: impl Fn() + Send + Sync + 'static) {
    if let Ok(mut g) = AL_QUEDAR_LIBRE.lock() {
        *g = Some(Box::new(f));
    }
}

fn avisar_si_libre() {
    if ENVIOS.load(Ordering::SeqCst) == 0
        && MANUALES.load(Ordering::SeqCst) == 0
        && let Ok(g) = AL_QUEDAR_LIBRE.lock()
        && let Some(f) = g.as_ref()
    {
        f();
    }
}

fn bajar(c: &AtomicU32) {
    let _ = c.fetch_update(Ordering::SeqCst, Ordering::SeqCst, |n| {
        Some(n.saturating_sub(1))
    });
}

/// **Un envio en marcha mientras viva** (`EnvioPrioritario.empezar` /
/// `acabar`): desde que nace, la automatica cede el paso.
#[must_use = "el envio cuenta mientras viva la guarda"]
pub struct Envio(());

impl Envio {
    pub fn empezar() -> Envio {
        ENVIOS.fetch_add(1, Ordering::SeqCst);
        Envio(())
    }
}

impl Drop for Envio {
    fn drop(&mut self) {
        bajar(&ENVIOS);
        avisar_si_libre();
    }
}

/// **Una manual en marcha o esperando su turno mientras viva**
/// (`SincroManual.empezar` / `acabar`).
#[must_use = "la manual cuenta mientras viva la guarda"]
pub struct Manual(());

impl Manual {
    pub fn empezar() -> Manual {
        MANUALES.fetch_add(1, Ordering::SeqCst);
        // Una manual nueva quita la pausa de «Detener»: el usuario quiere
        // sincronizar. Y a la automatica del otro que se atiende quieta, se
        // le cierra ya (`SincroManual.empezar`).
        con_reloj(&PAUSADA_HASTA, |a| a.store(0, Ordering::SeqCst));
        cortar_las_quietas(reloj(), false);
        Manual(())
    }
}

impl Drop for Manual {
    fn drop(&mut self) {
        bajar(&MANUALES);
        avisar_si_libre();
    }
}

/// **Otro aparato llego con `manual: true`** y este estaba ocupado: que lo de
/// aqui ceda, durante [`PEDIDA_DE_FUERA`] (`SincroManual.pedidaDeFuera`).
pub fn pedida_de_fuera(ahora: i64) {
    DE_FUERA_HASTA.fetch_max(ahora + PEDIDA_DE_FUERA, Ordering::SeqCst);
    cortar_las_quietas(ahora, false);
}

fn reloj() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

// ------------------------------------------------------------ «Detener»

// En las pruebas, «Detener» es del hilo que lo pulsa: las demas pruebas, que
// sincronizan a la vez en el mismo proceso, no se paran.
#[cfg(not(test))]
static PAUSADA_HASTA: AtomicI64 = AtomicI64::new(0);
#[cfg(not(test))]
static DETENER_DESDE: AtomicI64 = AtomicI64::new(0);
#[cfg(test)]
thread_local! {
    static PAUSADA_HASTA: AtomicI64 = const { AtomicI64::new(0) };
    static DETENER_DESDE: AtomicI64 = const { AtomicI64::new(0) };
}

#[cfg(not(test))]
fn con_reloj<R>(c: &'static AtomicI64, f: impl FnOnce(&AtomicI64) -> R) -> R {
    f(c)
}
#[cfg(test)]
fn con_reloj<R>(
    c: &'static std::thread::LocalKey<AtomicI64>,
    f: impl FnOnce(&AtomicI64) -> R,
) -> R {
    c.with(|a| f(a))
}

/// **«Detener»** (`SincroManual.detener`): lo que este en marcha se para en
/// su siguiente punto seguro (no cuenta como fallo) y la automatica no
/// vuelve a empezar hasta pasados [`PAUSA_AL_DETENER`] o hasta la proxima
/// manual. A quien se atiende se le contesta «ocupado» en su siguiente
/// peticion: cerrarle sin mas lo daria por fallo al otro.
pub fn detener(ahora: i64) {
    con_reloj(&DETENER_DESDE, |a| a.store(ahora, Ordering::SeqCst));
    con_reloj(&PAUSADA_HASTA, |a| {
        a.store(ahora + PAUSA_AL_DETENER, Ordering::SeqCst)
    });
    if let Ok(mut a) = ATENDIDAS.lock() {
        for r in a.values_mut() {
            #[cfg(test)]
            if r.hilo != std::thread::current().id() {
                continue;
            }
            r.detener = true;
        }
    }
    cortar_las_quietas(ahora, false);
}

/// Si una vuelta que empezo en `desde` tiene que pararse por «Detener»
/// (`SincroManual.detenida`).
pub fn detenida(desde: i64) -> bool {
    let d = con_reloj(&DETENER_DESDE, |a| a.load(Ordering::SeqCst));
    d != 0 && d >= desde
}

/// La automatica, ¿callada por «Detener»? (`SincroManual.automaticaEnPausa`)
pub fn automatica_en_pausa(ahora: i64) -> bool {
    ahora < con_reloj(&PAUSADA_HASTA, |a| a.load(Ordering::SeqCst))
}

// ------------------------------------------------------------ las atendidas

/// Como cerrar una conversacion que se atiende: cerrar el socket despierta
/// la lectura que la espera.
pub type Cerrar = Box<dyn Fn() + Send + Sync>;

thread_local! {
    static CIERRE: std::cell::RefCell<Option<std::sync::Arc<dyn Fn() + Send + Sync>>> =
        const { std::cell::RefCell::new(None) };
}

/// **Atiende con `cerrar` a mano** (`Atendida(cerrar = …)`): lo que el
/// `Respondedor` atienda dentro de `f`, en este hilo, se puede cerrar desde
/// fuera si se queda quieto ([`cortar_las_quietas`]). Va aparte y no como un
/// campo del `Respondedor` para no romper a quien ya lo construye.
pub fn con_cierre<R>(cerrar: impl Fn() + Send + Sync + 'static, f: impl FnOnce() -> R) -> R {
    let antes = CIERRE.with(|c| c.replace(Some(std::sync::Arc::new(cerrar))));
    let r = f();
    CIERRE.with(|c| *c.borrow_mut() = antes);
    r
}

/// El cierre que puso [`con_cierre`] en este hilo, si lo hay.
pub fn cierre() -> Option<Cerrar> {
    CIERRE
        .with(|c| c.borrow().clone())
        .map(|f| Box::new(move || f()) as Cerrar)
}

struct Registro {
    manual: bool,
    ultima: i64,
    esperando: bool,
    detener: bool,
    cerrar: Option<Cerrar>,
    #[cfg(test)]
    hilo: std::thread::ThreadId,
}

static ATENDIDAS: Mutex<std::collections::BTreeMap<u64, Registro>> =
    Mutex::new(std::collections::BTreeMap::new());
static SIGUIENTE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

/// **Si a quien se atiende se le cierra ya** (`Atendida.cerrarSiQuieta`):
/// solo si esta esperando su siguiente peticion (nunca a mitad de una) y es
/// la automatica del otro quieta [`QUIETA_MAX`] (o `todas`), o se pulso
/// «Detener».
pub fn cerrar_si_quieta(
    esperando: bool,
    manual: bool,
    detener: bool,
    ultima: i64,
    ahora: i64,
    todas: bool,
) -> bool {
    esperando && (detener || (!manual && (todas || ahora - ultima >= QUIETA_MAX)))
}

/// **Una conversacion que se esta atendiendo**, apuntada mientras viva
/// (`SincroManual.atender` / `soltar`). El bucle de peticiones marca
/// [`Atendiendo::antes_de_pedir`] y [`Atendiendo::al_pedir`]: entre una y
/// otra es un punto seguro, y si es la automatica del otro y lleva
/// [`QUIETA_MAX`] sin pedir nada con una manual esperando aqui, se le cierra
/// ([`cortar_las_quietas`]).
#[must_use = "cuenta como atendida mientras viva la guarda"]
pub struct Atendiendo(u64);

impl Atendiendo {
    pub fn empezar(manual: bool, cerrar: Option<Cerrar>, ahora: i64) -> Atendiendo {
        // **La que pidio paso ya esta dentro** (27-dic-2026): lo que se le
        // guardaba ([`PEDIDA_DE_FUERA`]) sobra. Sin quitarlo, al acabar este
        // aparato seguia medio minuto diciendo «ocupado» a las automaticas,
        // y una tarea recien tachada no llegaba.
        if manual {
            DE_FUERA_HASTA.store(0, Ordering::SeqCst);
        }
        let id = SIGUIENTE.fetch_add(1, Ordering::SeqCst);
        if let Ok(mut a) = ATENDIDAS.lock() {
            a.insert(
                id,
                Registro {
                    manual,
                    ultima: ahora,
                    esperando: false,
                    detener: false,
                    cerrar,
                    #[cfg(test)]
                    hilo: std::thread::current().id(),
                },
            );
        }
        Atendiendo(id)
    }

    fn con(&self, f: impl FnOnce(&mut Registro)) {
        if let Ok(mut a) = ATENDIDAS.lock()
            && let Some(r) = a.get_mut(&self.0)
        {
            f(r);
        }
    }

    pub fn antes_de_pedir(&self, ahora: i64) {
        self.con(|r| {
            r.esperando = true;
            r.ultima = ahora;
        });
    }

    pub fn al_pedir(&self, ahora: i64) {
        self.con(|r| {
            r.esperando = false;
            r.ultima = ahora;
        });
    }

    /// Si se pulso «Detener» mientras se atendia.
    pub fn detener(&self) -> bool {
        ATENDIDAS
            .lock()
            .ok()
            .and_then(|a| a.get(&self.0).map(|r| r.detener))
            .unwrap_or(false)
    }
}

impl Drop for Atendiendo {
    fn drop(&mut self) {
        if let Ok(mut a) = ATENDIDAS.lock() {
            a.remove(&self.0);
        }
    }
}

/// **Cierra a quien atiende una automatica quieta** (`cortarLasQuietas`):
/// la que lleva [`QUIETA_MAX`] sin pedir nada (con `todas`, todas las
/// automaticas que esperan su siguiente peticion). Solo si hay una manual en
/// marcha o esperando aqui, o se pulso «Detener».
pub fn cortar_las_quietas(ahora: i64, todas: bool) {
    let hay = ahora_cola().hay_manual(ahora);
    let Ok(a) = ATENDIDAS.lock() else {
        return;
    };
    for r in a.values() {
        let toca = cerrar_si_quieta(
            r.esperando,
            r.manual || !hay,
            r.detener,
            r.ultima,
            ahora,
            todas,
        );
        if toca && let Some(c) = &r.cerrar {
            c();
        }
    }
}

/// Cuantas conversaciones se atienden ahora (para la pantalla y las
/// pruebas).
pub fn atendidas() -> usize {
    ATENDIDAS.lock().map_or(0, |a| a.len())
}

fn ahora_cola() -> Cola {
    ahora()
}

/// Solo para las pruebas: como recien arrancado.
#[cfg(test)]
pub(crate) fn reiniciar() {
    ENVIOS.store(0, Ordering::SeqCst);
    MANUALES.store(0, Ordering::SeqCst);
    DE_FUERA_HASTA.store(0, Ordering::SeqCst);
    con_reloj(&PAUSADA_HASTA, |a| a.store(0, Ordering::SeqCst));
    con_reloj(&DETENER_DESDE, |a| a.store(0, Ordering::SeqCst));
    if let Ok(mut g) = AL_QUEDAR_LIBRE.lock() {
        *g = None;
    }
}

// ------------------------------------------------------------ esperar

/// **Un envio que espera a que el otro deje de estar ocupado**, sin rendirse
/// a la primera (`EnvioPrioritario.Espera`): [`Espera::siguiente`] da cuanto
/// esperar antes de reintentar, o `None` si ya no se reintenta (otro fallo, o
/// el tope).
#[derive(Debug, Clone)]
pub struct Espera {
    desde: i64,
    tope: i64,
    cada: i64,
    pub intentos: u32,
}

impl Espera {
    pub const CADA: i64 = 1_500;
    pub const TOPE: i64 = 15 * 60_000;

    pub fn nueva(desde: i64) -> Espera {
        Espera::con(desde, Espera::TOPE, Espera::CADA)
    }

    pub fn con(desde: i64, tope: i64, cada: i64) -> Espera {
        Espera {
            desde,
            tope,
            cada,
            intentos: 0,
        }
    }

    pub fn siguiente(&mut self, ahora: i64, ocupado: bool) -> Option<i64> {
        if !ocupado || ahora - self.desde >= self.tope {
            return None;
        }
        self.intentos += 1;
        Some(self.cada)
    }
}

/// **Hace `hacer` mientras el otro conteste «ocupado»**, esperando lo que
/// diga `espera` entre intento e intento (`AlGrupo.mandarA` de Android):
/// `al_esperar` recibe cuantos intentos van, para decirlo en pantalla. Da el
/// ultimo resultado: el bueno, otro fallo, o el «ocupado» del tope.
pub fn mientras_ocupado<R>(
    espera: &mut Espera,
    ahora: &dyn Fn() -> i64,
    dormir: &dyn Fn(i64),
    es_ocupado: impl Fn(&R) -> bool,
    al_esperar: &mut dyn FnMut(u32),
    mut hacer: impl FnMut() -> R,
) -> R {
    loop {
        let r = hacer();
        let ocupado = es_ocupado(&r);
        match espera.siguiente(ahora(), ocupado) {
            None => return r,
            Some(ms) => {
                al_esperar(espera.intentos);
                dormir(ms);
            }
        }
    }
}

/// **Una manual que espera su turno** tras un «ocupado» del otro
/// (`SincroManual.Espera`): [`EsperaManual::otra_vez`] dice si se reintenta
/// (hasta [`PLAZO_MANUAL`]) y cuenta los intentos.
#[derive(Debug, Clone)]
pub struct EsperaManual {
    desde: i64,
    plazo: i64,
    pub intentos: u32,
}

impl EsperaManual {
    pub fn nueva(desde: i64) -> EsperaManual {
        EsperaManual::con(desde, PLAZO_MANUAL)
    }

    pub fn con(desde: i64, plazo: i64) -> EsperaManual {
        EsperaManual {
            desde,
            plazo,
            intentos: 0,
        }
    }

    pub fn otra_vez(&mut self, ahora: i64) -> bool {
        if ahora - self.desde >= self.plazo {
            return false;
        }
        self.intentos += 1;
        true
    }
}

// ------------------------------------------------------------ quien atiende

/// **Una conversacion que este aparato atiende** (la vuelta que dirige el
/// otro, `SincroManual.Atendida`): si la pidio el otro a mano (entonces no se
/// corta).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atendida {
    pub manual: bool,
}

impl Atendida {
    /// **Si a la peticion `t` que acaba de llegar se le contesta «ocupado» y
    /// se acaba aqui**: entre una peticion y otra es un punto seguro, salvo
    /// que traiga datos detras (se atiende entera y se corta en la
    /// siguiente) o sea el `adios`. Solo la automatica del otro, y solo con
    /// una manual de aqui en marcha o esperando.
    pub fn cortar_antes_de(&self, t: &str, cola: &Cola, ahora: i64) -> bool {
        !CON_DATOS_DETRAS.contains(&t) && t != "adios" && !self.manual && cola.hay_manual(ahora)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cola(envios: u32, manuales: u32) -> Cola {
        Cola {
            envios,
            manuales,
            de_fuera_hasta: 0,
        }
    }

    #[test]
    fn el_orden_de_la_cola_es_envio_manual_automatica() {
        let todos = [Turno::Automatica, Turno::Manual, Turno::Envio];
        let libre = cola(0, 0);
        assert_eq!(libre.siguiente(&todos, 0), Some(Turno::Envio));
        assert_eq!(
            libre.siguiente(&[Turno::Automatica, Turno::Manual], 0),
            Some(Turno::Manual)
        );
        assert_eq!(
            libre.siguiente(&[Turno::Automatica], 0),
            Some(Turno::Automatica)
        );
        assert_eq!(libre.siguiente(&[], 0), None);
        let mut ordenados = todos.to_vec();
        ordenados.sort();
        assert_eq!(
            ordenados,
            vec![Turno::Envio, Turno::Manual, Turno::Automatica]
        );
    }

    #[test]
    fn caso_negativo_la_automatica_no_sale_con_un_envio_o_una_manual_delante() {
        for c in [cola(1, 0), cola(0, 1), cola(2, 3)] {
            assert!(!c.puede_empezar(Turno::Automatica, 0), "{c:?}");
            assert_eq!(c.siguiente(&[Turno::Automatica], 0), None, "{c:?}");
            // Lo de delante si sale.
            assert!(c.puede_empezar(Turno::Envio, 0));
            assert!(c.puede_empezar(Turno::Manual, 0));
        }
    }

    #[test]
    fn solo_la_automatica_cede_y_la_manual_no_se_corta_por_un_envio() {
        let con_envio = cola(1, 0);
        assert!(con_envio.debe_ceder(Turno::Automatica, 0));
        assert!(!con_envio.debe_ceder(Turno::Manual, 0));
        assert!(!con_envio.debe_ceder(Turno::Envio, 0));
        let con_manual = cola(0, 1);
        assert!(con_manual.debe_ceder(Turno::Automatica, 0));
        assert!(!con_manual.debe_ceder(Turno::Manual, 0));
        assert!(!cola(0, 0).debe_ceder(Turno::Automatica, 0));
    }

    #[test]
    fn la_manual_de_otro_aparato_cuenta_treinta_segundos() {
        let c = Cola {
            de_fuera_hasta: 1_000 + PEDIDA_DE_FUERA,
            ..Default::default()
        };
        assert!(c.hay_manual(1_000));
        assert!(c.debe_ceder(Turno::Automatica, 1_000 + PEDIDA_DE_FUERA - 1));
        assert!(!c.hay_manual(1_000 + PEDIDA_DE_FUERA));
        assert!(c.puede_empezar(Turno::Automatica, 1_000 + PEDIDA_DE_FUERA));
    }

    #[test]
    fn las_guardas_cuentan_mientras_viven_y_avisan_al_quedar_libre() {
        reiniciar();
        let avisos = std::sync::Arc::new(AtomicU32::new(0));
        let a = avisos.clone();
        al_quedar_libre(move || {
            a.fetch_add(1, Ordering::SeqCst);
        });
        let e = Envio::empezar();
        let m = Manual::empezar();
        assert_eq!(ahora(), cola(1, 1));
        assert!(ahora().debe_ceder(Turno::Automatica, 0));
        drop(e);
        // Queda la manual: todavia no hay que despertar a nadie.
        assert_eq!(avisos.load(Ordering::SeqCst), 0);
        drop(m);
        assert_eq!(avisos.load(Ordering::SeqCst), 1);
        assert_eq!(ahora(), cola(0, 0));
        assert!(ahora().puede_empezar(Turno::Automatica, 0));
        pedida_de_fuera(10);
        assert!(ahora().hay_manual(10 + PEDIDA_DE_FUERA - 1));
        // En cuanto entra la que pidio paso, ya no se le guarda.
        drop(Atendiendo::empezar(true, None, 10));
        assert!(!ahora().hay_manual(11));
        reiniciar();
    }

    #[test]
    fn un_envio_espera_al_ocupado_cada_segundo_y_medio_hasta_quince_minutos() {
        let mut e = Espera::nueva(0);
        assert_eq!(e.siguiente(0, true), Some(Espera::CADA));
        assert_eq!(e.siguiente(Espera::TOPE - 1, true), Some(1_500));
        assert_eq!(e.intentos, 2);
        assert_eq!(e.siguiente(Espera::TOPE, true), None, "el tope");
        // Otro fallo no se reintenta.
        assert_eq!(Espera::nueva(0).siguiente(10, false), None);
    }

    #[test]
    fn un_envio_ocupado_se_reintenta_hasta_que_entra_y_otro_fallo_no() {
        use std::cell::Cell;
        let reloj = Cell::new(0i64);
        let intentos = Cell::new(0u32);
        let mut esperas = Vec::new();
        let r: Result<&str, &str> = mientras_ocupado(
            &mut Espera::nueva(0),
            &|| reloj.get(),
            &|ms| reloj.set(reloj.get() + ms),
            |r| *r == Err("ocupado"),
            &mut |n| esperas.push(n),
            || {
                intentos.set(intentos.get() + 1);
                if intentos.get() < 4 {
                    Err("ocupado")
                } else {
                    Ok("llego")
                }
            },
        );
        assert_eq!(r, Ok("llego"));
        assert_eq!(esperas, vec![1, 2, 3]);
        assert_eq!(reloj.get(), 3 * Espera::CADA);
        // Otro fallo sale a la primera.
        let mut n = 0;
        let r: Result<(), &str> = mientras_ocupado(
            &mut Espera::nueva(0),
            &|| 0,
            &|_| panic!("no se espera"),
            |r| *r == Err("ocupado"),
            &mut |_| {},
            || {
                n += 1;
                Err("roto")
            },
        );
        assert_eq!((r, n), (Err("roto"), 1));
        // Y el tope: ocupado siempre, al final se rinde con el «ocupado».
        let reloj = Cell::new(0i64);
        let r: Result<(), &str> = mientras_ocupado(
            &mut Espera::nueva(0),
            &|| reloj.get(),
            &|ms| reloj.set(reloj.get() + ms),
            |r| *r == Err("ocupado"),
            &mut |_| {},
            || Err("ocupado"),
        );
        assert_eq!(r, Err("ocupado"));
        assert!(reloj.get() >= Espera::TOPE);
    }

    #[test]
    fn una_manual_reintenta_dos_minutos() {
        let mut e = EsperaManual::nueva(0);
        assert!(e.otra_vez(0));
        assert!(e.otra_vez(PLAZO_MANUAL - 1));
        assert!(!e.otra_vez(PLAZO_MANUAL));
        assert_eq!(e.intentos, 2);
    }

    #[test]
    fn quien_atiende_corta_la_automatica_del_otro_solo_en_un_punto_seguro() {
        let manual_aqui = cola(0, 1);
        let auto = Atendida { manual: false };
        assert!(auto.cortar_antes_de("inventario", &manual_aqui, 0));
        assert!(auto.cortar_antes_de("catalogo", &manual_aqui, 0));
        // Nunca a mitad de un archivo, ni el adios.
        for t in ["pon", "poncaptura", "suelto", "adios"] {
            assert!(!auto.cortar_antes_de(t, &manual_aqui, 0), "{t}");
        }
        // La manual del otro no se corta, ni nada sin una manual aqui (un
        // envio de aqui no necesita el cerrojo).
        assert!(!Atendida { manual: true }.cortar_antes_de("inventario", &manual_aqui, 0));
        assert!(!auto.cortar_antes_de("inventario", &cola(1, 0), 0));
    }

    #[test]
    fn lo_de_enviados_caduca_a_los_siete_dias_y_lo_fijado_o_de_otro_chat_no() {
        // Los vectores de `EnviadosTest` de Android.
        let c = Caducidad::de(None);
        assert_eq!(c, Caducidad::SieteDias, "por defecto");
        assert_eq!(Caducidad::de(Some("raro")), Caducidad::SieteDias);
        for x in Caducidad::TODAS {
            assert_eq!(Caducidad::de(Some(x.nombre())), x);
        }
        let e = Some(ENVIADOS);
        assert_eq!(c.caduca(e, false, 1_000), Some(1_000 + 7 * DIA));
        assert!(!c.caducado(e, false, 0, 7 * DIA - 1));
        assert!(c.caducado(e, false, 0, 7 * DIA));
        assert!(c.por_caducar(e, false, 0, 6 * DIA + 1));
        assert!(!c.por_caducar(e, false, 0, 5 * DIA));
        // Fijado, de otro chat o «nunca»: no se va.
        assert_eq!(c.caduca(e, true, 0), None);
        assert_eq!(c.caduca(Some("general"), false, 0), None);
        assert_eq!(c.caduca(None, false, 0), None);
        assert_eq!(Caducidad::Nunca.caduca(e, false, 0), None);
        assert_eq!(Caducidad::TresDias.caduca(e, false, 0), Some(3 * DIA));
    }

    /// Las de antes (1, 7 y 30 dias) se leen sin perder nada (21-nov-2026):
    /// 1 dia pasa a 3, 30 a mantener; 7 sigue siendo 7.
    #[test]
    fn las_caducidades_de_antes_se_leen_sin_borrar_de_mas() {
        assert_eq!(Caducidad::de(Some("UN_DIA")), Caducidad::TresDias);
        assert_eq!(Caducidad::de(Some("SIETE_DIAS")), Caducidad::SieteDias);
        assert_eq!(Caducidad::de(Some("TREINTA_DIAS")), Caducidad::Nunca);
        assert_eq!(Caducidad::de(Some("TRES_DIAS")), Caducidad::TresDias);
        // Caso negativo: lo de 30 dias no se borra a los 8.
        let e = Some(ENVIADOS);
        assert!(!Caducidad::de(Some("TREINTA_DIAS")).caducado(e, false, 0, 8 * DIA));
        assert_eq!(Caducidad::TODAS.len(), 3);
    }

    #[test]
    fn una_atendida_quieta_se_cierra_solo_entre_peticiones() {
        // Esperando y automatica: a los 20 s, o ya con `todas`.
        assert!(!cerrar_si_quieta(
            true,
            false,
            false,
            0,
            QUIETA_MAX - 1,
            false
        ));
        assert!(cerrar_si_quieta(true, false, false, 0, QUIETA_MAX, false));
        assert!(cerrar_si_quieta(true, false, false, 0, 1, true));
        // A mitad de una peticion, nunca.
        assert!(!cerrar_si_quieta(
            false,
            false,
            true,
            0,
            QUIETA_MAX * 9,
            true
        ));
        // La manual del otro no se cierra; con «Detener», si.
        assert!(!cerrar_si_quieta(
            true,
            true,
            false,
            0,
            QUIETA_MAX * 9,
            true
        ));
        assert!(cerrar_si_quieta(true, true, true, 0, 0, false));
    }

    #[test]
    fn la_automatica_del_otro_quieta_se_cierra_al_empezar_una_manual_y_detener_la_calla() {
        reiniciar();
        let cerradas = std::sync::Arc::new(AtomicU32::new(0));
        let c = cerradas.clone();
        let vieja = reloj() - QUIETA_MAX - 1;
        let auto = Atendiendo::empezar(
            false,
            Some(Box::new(move || {
                c.fetch_add(1, Ordering::SeqCst);
            })),
            vieja,
        );
        let c2 = cerradas.clone();
        let manual = Atendiendo::empezar(
            true,
            Some(Box::new(move || {
                c2.fetch_add(100, Ordering::SeqCst);
            })),
            vieja,
        );
        auto.antes_de_pedir(vieja);
        manual.antes_de_pedir(vieja);
        // Sin manual aqui no se cierra nada.
        cortar_las_quietas(reloj(), false);
        assert_eq!(cerradas.load(Ordering::SeqCst), 0);
        let m = Manual::empezar();
        assert_eq!(cerradas.load(Ordering::SeqCst), 1, "solo la automatica");
        drop(m);
        // «Detener»: la vuelta que va se para, la automatica se calla diez
        // minutos y lo atendido oye «ocupado» en su siguiente peticion.
        let t = reloj();
        assert!(!detenida(t + 1));
        detener(t);
        assert!(detenida(t - 5), "la que empezo antes se para");
        assert!(!detenida(t + 1), "la que empieza despues, no");
        assert!(automatica_en_pausa(t + PAUSA_AL_DETENER - 1));
        assert!(!automatica_en_pausa(t + PAUSA_AL_DETENER));
        assert!(auto.detener() && manual.detener());
        // Una manual nueva quita la pausa.
        drop(Manual::empezar());
        assert!(!automatica_en_pausa(t + 1));
        assert_eq!(atendidas(), 2);
        drop(auto);
        drop(manual);
        assert_eq!(atendidas(), 0);
        reiniciar();
    }

    #[test]
    fn enviados_nunca_viaja() {
        assert!(es_local(Some(ENVIADOS)));
        assert!(!es_local(Some("general")));
        assert!(!es_local(None));
        let chats = vec![
            "general".to_string(),
            ENVIADOS.to_string(),
            "obra".to_string(),
        ];
        assert_eq!(sin_locales(&chats), vec!["general", "obra"]);
    }
}
