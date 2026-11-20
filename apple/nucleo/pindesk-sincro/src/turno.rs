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

/// Peticiones que traen un archivo detras: se atienden enteras y se corta en
/// la siguiente (`SincroManual.CON_DATOS_DETRAS`).
pub const CON_DATOS_DETRAS: [&str; 4] = ["pon", "poncaptura", "suelto", crate::camara::PETICION];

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
}

/// Solo para las pruebas: como recien arrancado.
#[cfg(test)]
pub(crate) fn reiniciar() {
    ENVIOS.store(0, Ordering::SeqCst);
    MANUALES.store(0, Ordering::SeqCst);
    DE_FUERA_HASTA.store(0, Ordering::SeqCst);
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
