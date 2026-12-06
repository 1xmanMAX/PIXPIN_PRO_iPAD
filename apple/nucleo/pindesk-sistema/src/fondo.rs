//! **El grupo de hilos de fondo** (rendimiento, P5, 9-nov-2026): leer del
//! disco, descomprimir y medir fuera del hilo de la ventana.
//!
//! Abrir un chat leia y parseaba su cuaderno, la cabecera de cada foto y las
//! etiquetas de cada cancion en el hilo que pinta: en un i3 de tercera
//! generacion con disco mecanico eran cientos de milisegundos sin moverse
//! nada. Aqui va un grupo pequeno de hilos para eso, con tres reglas:
//!
//! - **Pocos y sin prisa.** Tantos hilos como diga el presupuesto del equipo
//!   (`Presupuesto::hilos_trabajo`, los nucleos fisicos menos uno; lo fija
//!   `main` con [`fijar_hilos`] antes del primer encargo), con prioridad por
//!   debajo de la normal y marcados EcoQoS ([`crate::hilo::hilo_de_fondo`]):
//!   la interfaz y el audio siempre van antes.
//! - **Lo de ahora antes que lo de luego.** Cada encargo tiene su
//!   [`Prioridad`]; dentro de la misma, por orden de llegada.
//! - **Lo viejo no se ensena.** Cada encargo va con una *generacion* (un
//!   numero que sube cuando lo pedido deja de valer: se abrio otro chat, se
//!   cambio de ancho). Los de una generacion cancelada no se empiezan, y si
//!   ya acabaron su resultado se tira al recogerlo.
//!
//! # Como se usa
//!
//! Quien encarga tiene su [`Buzon`] (uno por ventana y por clase de
//! resultado), creado con la funcion que despierta a su hilo. En Windows es
//! `pindesk_shell::overlay::despertar(hwnd)`: a la ventana le llega
//! `EventoOverlay::Despierta` y en esa vuelta llama a [`Buzon::recoger`].
//!
//! ```
//! use pindesk_sistema::fondo::{Buzon, Prioridad};
//!
//! // `despertar` corre en el hilo del grupo: corta, solo avisar.
//! let buzon: Buzon<(String, usize)> = Buzon::nuevo(|| { /* despertar(hwnd) */ });
//! let generacion = 7; // p. ej. cuantos chats se han abierto
//! buzon.encargar(Prioridad::Visible, generacion, |sigue| {
//!     // Aqui se lee del disco. Uno largo mira de vez en cuando si sigue
//!     // valiendo y, si no, vuelve con lo que tenga.
//!     if !sigue.sigue() {
//!         return ("cancelado".to_string(), 0);
//!     }
//!     ("leido".to_string(), 42)
//! });
//! // En el hilo de la ventana, al despertar (y en cada vuelta, es barato):
//! # std::thread::sleep(std::time::Duration::from_millis(100));
//! for hecho in buzon.recoger() {
//!     match hecho.valor {
//!         Ok((_texto, _n)) => { /* ponerlo en su sitio y repintar */ }
//!         Err(_) => { /* el trabajo entro en panico: quitar su «EnCamino» */ }
//!     }
//! }
//! // Se abrio otro chat: lo de antes ya no interesa.
//! buzon.cancelar_generacion(generacion);
//! ```
//!
//! - [`Buzon::encargar`] devuelve un [`Encargo`] con el que cancelar ese
//!   solo. Cancelar no para un trabajo que ya corre (no se puede parar un
//!   hilo a la fuerza); lo que hace es que no empiece si aun esperaba, que
//!   [`Sigue::sigue`] diga que no, y que su resultado no se entregue.
//! - [`Buzon::cancelar_generacion`]`(g)` cancela `g` **y todas las
//!   anteriores**: las generaciones solo suben.
//! - [`Buzon::recoger`] entrega cada resultado una vez, con su
//!   [`Hecho::generacion`] y su [`Hecho::id`] (el del [`Encargo`]), para
//!   casarlo con lo pedido.
//! - Un trabajo que entra en panico no tumba el hilo ni el grupo: se
//!   entrega como `Err(`[`Panico`]`)`, para que quien lo pidio no se quede
//!   esperando.
//! - Soltar el [`Buzon`] cancela lo suyo que quede por empezar.
//!
//! El trabajo no puede tocar nada de Direct2D ni de la ventana (son del hilo
//! que los creo): lee, descomprime y calcula, y devuelve datos. Subir a la
//! GPU lo hace el hilo de la ventana al recoger.
//!
//! Portable: fuera de Windows no se cambia la prioridad y todo lo demas es
//! igual (las pruebas corren en Linux).

use std::collections::BinaryHeap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;

/// Lo que corre en un hilo del grupo.
type Trabajo = Box<dyn FnOnce() + Send + 'static>;

/// **Que va antes.** De mas a menos urgente.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Prioridad {
    /// Lo que se ve ahora y falta (la burbuja en pantalla sin su vista, el
    /// chat recien abierto).
    Visible = 2,
    /// Lo que se va a ver enseguida (lo de justo encima y debajo).
    Cerca = 1,
    /// Por si acaso (la precarga lejana): si hay otra cosa, despues.
    Luego = 0,
}

/// Un encargo en la cola: su prioridad, su turno y lo que hay que hacer.
struct EnCola {
    prioridad: Prioridad,
    /// Para que dentro de la misma prioridad vaya por orden de llegada.
    turno: u64,
    /// Si todavia vale la pena empezarlo (cancelado, generacion vieja,
    /// buzon soltado).
    vale: Arc<dyn Fn() -> bool + Send + Sync>,
    trabajo: Trabajo,
}

impl PartialEq for EnCola {
    fn eq(&self, otro: &Self) -> bool {
        self.prioridad == otro.prioridad && self.turno == otro.turno
    }
}
impl Eq for EnCola {}
impl PartialOrd for EnCola {
    fn partial_cmp(&self, otro: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(otro))
    }
}
impl Ord for EnCola {
    /// El monton saca el mayor: la prioridad mas alta y, con la misma, el
    /// turno MAS BAJO (el que llego antes).
    fn cmp(&self, otro: &Self) -> std::cmp::Ordering {
        self.prioridad
            .cmp(&otro.prioridad)
            .then_with(|| otro.turno.cmp(&self.turno))
    }
}

#[derive(Default)]
struct Cola {
    monton: BinaryHeap<EnCola>,
    apagando: bool,
}

struct Interno {
    cola: Mutex<Cola>,
    hay: Condvar,
    turno: AtomicU64,
}

/// **El grupo de hilos.** Casi siempre se usa el de todo el proceso
/// ([`global`]) a traves de un [`Buzon`]; uno propio solo en las pruebas.
pub struct Grupo {
    interno: Arc<Interno>,
    hilos: Mutex<Vec<JoinHandle<()>>>,
}

impl Grupo {
    /// Un grupo con `hilos` hilos (al menos uno), ya en marcha.
    pub fn nuevo(hilos: u32) -> Grupo {
        let interno = Arc::new(Interno {
            cola: Mutex::new(Cola::default()),
            hay: Condvar::new(),
            turno: AtomicU64::new(0),
        });
        let mut v = Vec::new();
        for i in 0..hilos.max(1) {
            let interno = interno.clone();
            if let Ok(h) = std::thread::Builder::new()
                .name(format!("fondo-{i}"))
                .spawn(move || trabajar(&interno))
            {
                v.push(h);
            }
        }
        Grupo {
            interno,
            hilos: Mutex::new(v),
        }
    }

    /// Cuantos hilos tiene vivos.
    pub fn hilos(&self) -> usize {
        self.hilos.lock().map(|h| h.len()).unwrap_or(0)
    }

    /// Cuantos encargos esperan a empezar (los que ya no valen cuentan hasta
    /// que un hilo los saca y los tira).
    pub fn en_cola(&self) -> usize {
        self.interno
            .cola
            .lock()
            .map(|c| c.monton.len())
            .unwrap_or(0)
    }

    fn poner(&self, prioridad: Prioridad, vale: Arc<dyn Fn() -> bool + Send + Sync>, t: Trabajo) {
        let turno = self.interno.turno.fetch_add(1, Ordering::Relaxed);
        let mut cola = self.interno.cola.lock().unwrap_or_else(|e| e.into_inner());
        if cola.apagando {
            return;
        }
        cola.monton.push(EnCola {
            prioridad,
            turno,
            vale,
            trabajo: t,
        });
        drop(cola);
        self.interno.hay.notify_one();
    }

    /// **Un trabajo suelto, sin buzon** (29-nov-2026): para lo que deja su
    /// resultado en su sitio y no tiene a quien despertar (contar los
    /// archivos de un ZIP del chat, que sale en el siguiente pintado). Antes
    /// era un hilo nuevo por cada uno: un chat con cien ZIP eran cien hilos a
    /// la vez leyendo del disco. Aqui van por la cola con todo lo demas, con
    /// los hilos que tenga el grupo. Un panico no se lleva el hilo.
    pub fn lanzar(&self, prioridad: Prioridad, trabajo: impl FnOnce() + Send + 'static) {
        let siempre: Arc<dyn Fn() -> bool + Send + Sync> = Arc::new(|| true);
        self.poner(
            prioridad,
            siempre,
            Box::new(move || {
                let _ = catch_unwind(AssertUnwindSafe(trabajo));
            }),
        );
    }

    /// **Apaga el grupo**: lo que esperaba se tira sin empezar, lo que corre
    /// acaba, y vuelve cuando todos los hilos han salido. Despues, encargar
    /// no hace nada. Soltar el grupo lo apaga tambien.
    pub fn apagar(&self) {
        {
            let mut cola = self.interno.cola.lock().unwrap_or_else(|e| e.into_inner());
            cola.apagando = true;
            cola.monton.clear();
        }
        self.interno.hay.notify_all();
        let hilos = std::mem::take(&mut *self.hilos.lock().unwrap_or_else(|e| e.into_inner()));
        for h in hilos {
            let _ = h.join();
        }
    }
}

impl Drop for Grupo {
    fn drop(&mut self) {
        self.apagar();
    }
}

/// El bucle de cada hilo: sacar el mas urgente, mirar si sigue valiendo y
/// hacerlo sin que un panico se lleve el hilo.
fn trabajar(interno: &Interno) {
    preparar_hilo();
    loop {
        let siguiente = {
            let mut cola = interno.cola.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if cola.apagando {
                    return;
                }
                if let Some(t) = cola.monton.pop() {
                    break t;
                }
                cola = interno.hay.wait(cola).unwrap_or_else(|e| e.into_inner());
            }
        };
        if (siguiente.vale)() {
            // El trabajo ya lleva dentro su propio `catch_unwind` (ver
            // `Buzon::encargar`); este es el seguro del hilo.
            let _ = catch_unwind(AssertUnwindSafe(siguiente.trabajo));
        }
    }
}

/// Prioridad por debajo de la normal y EcoQoS: lo de fondo no le quita el
/// procesador a la interfaz ni lo calienta.
fn preparar_hilo() {
    let _ = crate::hilo::hilo_de_fondo();
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{
            GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_BELOW_NORMAL,
        };
        // SAFETY: pseudo-handle del hilo actual, que no se cierra; si falla,
        // el hilo sigue con la prioridad normal.
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_BELOW_NORMAL);
        }
    }
}

/// Los hilos del grupo de todo el proceso; 0 = sin fijar.
static HILOS: AtomicU32 = AtomicU32::new(0);

/// **Cuantos hilos tendra el grupo del proceso**: lo llama `main` con
/// `Presupuesto::hilos_trabajo`, antes del primer encargo. Despues de nacer
/// el grupo no cambia nada (devuelve `false`).
pub fn fijar_hilos(hilos: u32) -> bool {
    HILOS.store(hilos.max(1), Ordering::Relaxed);
    GLOBAL.get().is_none()
}

/// Sin [`fijar_hilos`]: la mitad de los procesadores logicos menos uno (los
/// fisicos menos uno con hiperhilos), al menos uno.
fn hilos_por_defecto() -> u32 {
    let logicos = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(2);
    (logicos / 2).saturating_sub(1).max(1)
}

static GLOBAL: OnceLock<Grupo> = OnceLock::new();

/// **El grupo de todo el proceso**, que nace con el primer uso.
pub fn global() -> &'static Grupo {
    GLOBAL.get_or_init(|| {
        let n = match HILOS.load(Ordering::Relaxed) {
            0 => hilos_por_defecto(),
            n => n,
        };
        Grupo::nuevo(n)
    })
}

/// [`Grupo::lanzar`] en el grupo de todo el proceso.
pub fn lanzar(prioridad: Prioridad, trabajo: impl FnOnce() + Send + 'static) {
    global().lanzar(prioridad, trabajo);
}

/// Un trabajo entro en panico; lo que dijo, si era un texto.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Panico(pub String);

/// Un resultado ya hecho, con lo que lo identifica.
#[derive(Debug)]
pub struct Hecho<R> {
    /// El del [`Encargo`] que lo pidio.
    pub id: u64,
    /// La generacion con la que se pidio.
    pub generacion: u64,
    /// Lo que devolvio el trabajo, o su panico.
    pub valor: Result<R, Panico>,
}

/// Lo que un trabajo puede preguntar mientras corre.
#[derive(Clone)]
pub struct Sigue(Arc<dyn Fn() -> bool + Send + Sync>);

impl Sigue {
    /// Si lo que hace todavia sirve (ni cancelado, ni de una generacion
    /// vieja, ni con el buzon soltado). Uno largo lo mira de vez en cuando.
    pub fn sigue(&self) -> bool {
        (self.0)()
    }
}

/// **Un encargo hecho**: para cancelarlo solo a el.
#[derive(Debug, Clone)]
pub struct Encargo {
    id: u64,
    cancelado: Arc<AtomicBool>,
}

impl Encargo {
    /// Su numero (el mismo que lleva su [`Hecho`]).
    pub fn id(&self) -> u64 {
        self.id
    }

    /// Que no empiece si aun no empezo, y que no se entregue.
    pub fn cancelar(&self) {
        self.cancelado.store(true, Ordering::SeqCst);
    }

    /// Si se cancelo con [`Encargo::cancelar`].
    pub fn cancelado(&self) -> bool {
        self.cancelado.load(Ordering::SeqCst)
    }
}

/// Lo hecho que espera a recogerse, con su bandera para tirarlo si se
/// cancelo despues de acabar.
type Listo<R> = (Hecho<R>, Arc<AtomicBool>);

struct Estado<R> {
    listos: Mutex<Vec<Listo<R>>>,
    /// La primera generacion que vale: las de debajo estan canceladas.
    minima: AtomicU64,
    /// Si ya se le aviso de algo que aun no recogio (un aviso, no cien).
    avisado: AtomicBool,
    /// Si el buzon se solto: nada suyo vale ya.
    soltado: AtomicBool,
    despertar: Box<dyn Fn() + Send + Sync>,
}

impl<R> Estado<R> {
    fn vale(&self, generacion: u64, cancelado: &AtomicBool) -> bool {
        !self.soltado.load(Ordering::SeqCst)
            && !cancelado.load(Ordering::SeqCst)
            && generacion >= self.minima.load(Ordering::SeqCst)
    }
}

/// **Adonde llegan los resultados de una clase de trabajo** de una ventana.
/// Ver el modulo.
pub struct Buzon<R: Send + 'static> {
    estado: Arc<Estado<R>>,
    grupo: &'static Grupo,
    siguiente: AtomicU64,
}

impl<R: Send + 'static> Buzon<R> {
    /// Un buzon sobre el grupo del proceso. `despertar` se llama (en un hilo
    /// del grupo) cuando llega algo y no se habia avisado ya desde el
    /// ultimo [`Buzon::recoger`]: tiene que ser corta.
    pub fn nuevo(despertar: impl Fn() + Send + Sync + 'static) -> Self {
        Self::en(global(), despertar)
    }

    /// Lo mismo sobre otro grupo (las pruebas).
    pub fn en(grupo: &'static Grupo, despertar: impl Fn() + Send + Sync + 'static) -> Self {
        Buzon {
            estado: Arc::new(Estado {
                listos: Mutex::new(Vec::new()),
                minima: AtomicU64::new(0),
                avisado: AtomicBool::new(false),
                soltado: AtomicBool::new(false),
                despertar: Box::new(despertar),
            }),
            grupo,
            siguiente: AtomicU64::new(1),
        }
    }

    /// **Encarga** `trabajo` con `prioridad` para la `generacion` dada. El
    /// trabajo recibe un [`Sigue`] para mirar si todavia sirve. Una
    /// generacion ya cancelada no se encola siquiera.
    pub fn encargar(
        &self,
        prioridad: Prioridad,
        generacion: u64,
        trabajo: impl FnOnce(&Sigue) -> R + Send + 'static,
    ) -> Encargo {
        let id = self.siguiente.fetch_add(1, Ordering::Relaxed);
        let cancelado = Arc::new(AtomicBool::new(false));
        let encargo = Encargo {
            id,
            cancelado: cancelado.clone(),
        };
        if !self.estado.vale(generacion, &cancelado) {
            return encargo;
        }
        let vale: Arc<dyn Fn() -> bool + Send + Sync> = {
            // Con un `Weak`: lo que espera en la cola no mantiene vivo el
            // buzon de una ventana que ya se cerro.
            let estado = Arc::downgrade(&self.estado);
            let cancelado = cancelado.clone();
            Arc::new(move || {
                estado
                    .upgrade()
                    .is_some_and(|e| e.vale(generacion, &cancelado))
            })
        };
        let sigue = Sigue(vale.clone());
        let estado = Arc::downgrade(&self.estado);
        let t: Trabajo = Box::new(move || {
            let valor = catch_unwind(AssertUnwindSafe(|| trabajo(&sigue))).map_err(|p| {
                Panico(
                    p.downcast_ref::<&str>()
                        .map(|s| s.to_string())
                        .or_else(|| p.downcast_ref::<String>().cloned())
                        .unwrap_or_default(),
                )
            });
            let Some(estado) = estado.upgrade() else {
                return;
            };
            if !estado.vale(generacion, &cancelado) {
                return;
            }
            estado
                .listos
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((
                    Hecho {
                        id,
                        generacion,
                        valor,
                    },
                    cancelado,
                ));
            if !estado.avisado.swap(true, Ordering::SeqCst) {
                (estado.despertar)();
            }
        });
        self.grupo.poner(prioridad, vale, t);
        encargo
    }

    /// **Lo que ya acabo y sigue valiendo**, en el orden en que acabo. Lo de
    /// generaciones canceladas o encargos cancelados se tira aqui. Barato si
    /// no hay nada: se puede llamar en cada vuelta del bucle.
    pub fn recoger(&self) -> Vec<Hecho<R>> {
        // Primero se baja la bandera: lo que llegue mientras se recoge vuelve
        // a avisar, y no se pierde ningun aviso.
        self.estado.avisado.store(false, Ordering::SeqCst);
        let listos =
            std::mem::take(&mut *self.estado.listos.lock().unwrap_or_else(|e| e.into_inner()));
        listos
            .into_iter()
            .filter(|(h, c)| self.estado.vale(h.generacion, c))
            .map(|(h, _)| h)
            .collect()
    }

    /// **Cancela la generacion `g` y todas las anteriores**: lo que esperaba
    /// no empieza, lo que corre ve [`Sigue::sigue`] en `false` y lo acabado
    /// no se entrega.
    pub fn cancelar_generacion(&self, g: u64) {
        self.estado
            .minima
            .fetch_max(g.saturating_add(1), Ordering::SeqCst);
    }

    /// La primera generacion que todavia vale.
    pub fn generacion_minima(&self) -> u64 {
        self.estado.minima.load(Ordering::SeqCst)
    }
}

impl<R: Send + 'static> Drop for Buzon<R> {
    fn drop(&mut self) {
        self.estado.soltado.store(true, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    /// Un grupo propio para cada prueba, que vive lo que el proceso (el
    /// buzon pide `'static`).
    fn grupo(hilos: u32) -> &'static Grupo {
        Box::leak(Box::new(Grupo::nuevo(hilos)))
    }

    /// Espera a que el buzon tenga `n` resultados (o a un tope generoso).
    fn esperar<R: Send + 'static>(b: &Buzon<R>, n: usize) -> Vec<Hecho<R>> {
        let hasta = Instant::now() + Duration::from_secs(10);
        let mut v = Vec::new();
        while v.len() < n && Instant::now() < hasta {
            v.extend(b.recoger());
            std::thread::sleep(Duration::from_millis(2));
        }
        v
    }

    /// Ocupa el unico hilo de `g` hasta que se mande algo por lo devuelto.
    fn tapon(b: &Buzon<u32>) -> (mpsc::Sender<()>, mpsc::Receiver<()>) {
        let (soltar, espera) = mpsc::channel::<()>();
        let (empezo, ya) = mpsc::channel::<()>();
        b.encargar(Prioridad::Visible, 0, move |_| {
            let _ = empezo.send(());
            let _ = espera.recv();
            0
        });
        (soltar, ya)
    }

    #[test]
    fn lo_lanzado_suelto_se_hace_en_los_hilos_del_grupo_aunque_uno_reviente() {
        let g = grupo(2);
        let (tx, rx) = mpsc::channel::<u32>();
        // Caso negativo: un panico no se lleva el hilo ni lo que viene detras.
        g.lanzar(Prioridad::Luego, || panic!("a proposito"));
        for i in 0..20 {
            let tx = tx.clone();
            g.lanzar(Prioridad::Cerca, move || {
                let _ = tx.send(i);
            });
        }
        drop(tx);
        let mut hechos: Vec<u32> = rx.iter().take(20).collect();
        hechos.sort_unstable();
        assert_eq!(hechos, (0..20).collect::<Vec<_>>());
        assert_eq!(g.hilos(), 2, "veinte trabajos, los mismos dos hilos");
    }

    #[test]
    fn hace_el_trabajo_y_avisa_una_vez_hasta_recoger() {
        let avisos = Arc::new(AtomicU32::new(0));
        let a = avisos.clone();
        let b: Buzon<u32> = Buzon::en(grupo(1), move || {
            a.fetch_add(1, Ordering::SeqCst);
        });
        let (soltar, ya) = tapon(&b);
        ya.recv().unwrap();
        let e1 = b.encargar(Prioridad::Visible, 0, |_| 1);
        let e2 = b.encargar(Prioridad::Visible, 0, |_| 2);
        soltar.send(()).unwrap();
        let hechos = esperar(&b, 3);
        let ids: Vec<u64> = hechos.iter().map(|h| h.id).collect();
        assert_eq!(hechos.len(), 3);
        assert!(ids.contains(&e1.id()) && ids.contains(&e2.id()));
        // Tres resultados seguidos sin recoger: un solo aviso (o dos si el
        // primero se recogio a medias), nunca uno por resultado.
        assert!(avisos.load(Ordering::SeqCst) <= 2, "{avisos:?}");
        assert!(b.recoger().is_empty(), "cada resultado se entrega una vez");
    }

    #[test]
    fn dentro_de_la_misma_prioridad_por_orden_de_llegada() {
        let b: Buzon<u32> = Buzon::en(grupo(1), || {});
        let (soltar, ya) = tapon(&b);
        ya.recv().unwrap();
        for i in 1..=5 {
            b.encargar(Prioridad::Cerca, 0, move |_| i);
        }
        soltar.send(()).unwrap();
        let orden: Vec<u32> = esperar(&b, 6)
            .into_iter()
            .map(|h| h.valor.unwrap())
            .filter(|v| *v != 0)
            .collect();
        assert_eq!(orden, vec![1, 2, 3, 4, 5]);
    }

    #[test]
    fn lo_visible_va_antes_que_lo_de_luego() {
        let b: Buzon<u32> = Buzon::en(grupo(1), || {});
        let (soltar, ya) = tapon(&b);
        ya.recv().unwrap();
        b.encargar(Prioridad::Luego, 0, |_| 30);
        b.encargar(Prioridad::Cerca, 0, |_| 20);
        b.encargar(Prioridad::Visible, 0, |_| 10);
        b.encargar(Prioridad::Luego, 0, |_| 31);
        b.encargar(Prioridad::Visible, 0, |_| 11);
        soltar.send(()).unwrap();
        let orden: Vec<u32> = esperar(&b, 6)
            .into_iter()
            .map(|h| h.valor.unwrap())
            .filter(|v| *v != 0)
            .collect();
        assert_eq!(orden, vec![10, 11, 20, 30, 31]);
    }

    #[test]
    fn una_generacion_cancelada_no_empieza_ni_se_entrega() {
        let b: Buzon<u32> = Buzon::en(grupo(1), || {});
        let (soltar, ya) = tapon(&b);
        ya.recv().unwrap();
        let hechos = Arc::new(AtomicU32::new(0));
        for g in [1u64, 1, 2] {
            let h = hechos.clone();
            b.encargar(Prioridad::Visible, g, move |_| {
                h.fetch_add(1, Ordering::SeqCst);
                g as u32 * 100
            });
        }
        b.cancelar_generacion(1);
        assert_eq!(b.generacion_minima(), 2);
        soltar.send(()).unwrap();
        let vistos: Vec<u64> = esperar(&b, 1).into_iter().map(|h| h.generacion).collect();
        std::thread::sleep(Duration::from_millis(30));
        assert!(b.recoger().is_empty());
        // El tapon era de la generacion 0, tambien cancelada: solo la 2.
        assert_eq!(vistos, vec![2]);
        assert_eq!(hechos.load(Ordering::SeqCst), 1, "los de la 1 no empezaron");
        // Caso negativo: encargar para una generacion ya cancelada no hace nada.
        let h = hechos.clone();
        b.encargar(Prioridad::Visible, 1, move |_| {
            h.fetch_add(1, Ordering::SeqCst);
            0
        });
        std::thread::sleep(Duration::from_millis(30));
        assert!(b.recoger().is_empty());
        assert_eq!(hechos.load(Ordering::SeqCst), 1);
        // Las generaciones no bajan.
        b.cancelar_generacion(0);
        assert_eq!(b.generacion_minima(), 2);
    }

    #[test]
    fn cancelar_un_encargo_y_lo_que_corre_se_entera() {
        let b: Buzon<bool> = Buzon::en(grupo(1), || {});
        let (dentro, ya) = mpsc::channel::<()>();
        let (seguir, espera) = mpsc::channel::<()>();
        let (visto, leer) = mpsc::channel::<bool>();
        let largo = b.encargar(Prioridad::Visible, 5, move |s| {
            let _ = dentro.send(());
            let _ = espera.recv();
            let _ = visto.send(s.sigue());
            true
        });
        ya.recv().unwrap();
        let otro = b.encargar(Prioridad::Visible, 5, |_| false);
        otro.cancelar();
        assert!(otro.cancelado());
        largo.cancelar();
        seguir.send(()).unwrap();
        assert!(!leer.recv().unwrap(), "el que corre ve que ya no sirve");
        std::thread::sleep(Duration::from_millis(30));
        assert!(b.recoger().is_empty(), "ninguno de los dos se entrega");
    }

    #[test]
    fn un_panico_no_tumba_el_grupo_y_se_entrega_como_error() {
        let b: Buzon<u32> = Buzon::en(grupo(1), || {});
        // Sin el mensaje del panico en la salida de las pruebas.
        let antes = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let roto = b.encargar(Prioridad::Visible, 0, |_| panic!("roto"));
        let hechos = esperar(&b, 1);
        std::panic::set_hook(antes);
        assert_eq!(hechos.len(), 1);
        assert_eq!(hechos[0].id, roto.id());
        assert_eq!(hechos[0].valor, Err(Panico("roto".into())));
        // El mismo (unico) hilo sigue trabajando.
        b.encargar(Prioridad::Visible, 0, |_| 7);
        let hechos = esperar(&b, 1);
        assert_eq!(hechos.len(), 1);
        assert_eq!(hechos[0].valor, Ok(7));
    }

    #[test]
    fn apagar_tira_lo_que_espera_y_espera_a_los_hilos() {
        let g = grupo(2);
        assert_eq!(g.hilos(), 2);
        let b: Buzon<u32> = Buzon::en(g, || {});
        let (soltar, ya) = tapon(&b);
        ya.recv().unwrap();
        // El segundo hilo, ocupado tambien.
        let (soltar2, espera2) = mpsc::channel::<()>();
        let (empezo2, ya2) = mpsc::channel::<()>();
        b.encargar(Prioridad::Visible, 0, move |_| {
            let _ = empezo2.send(());
            let _ = espera2.recv();
            0
        });
        ya2.recv().unwrap();
        let corrio = Arc::new(AtomicBool::new(false));
        let c = corrio.clone();
        b.encargar(Prioridad::Luego, 0, move |_| {
            c.store(true, Ordering::SeqCst);
            1
        });
        assert_eq!(g.en_cola(), 1);
        let apagando = std::thread::spawn(move || g.apagar());
        std::thread::sleep(Duration::from_millis(30));
        assert!(!apagando.is_finished(), "espera a lo que corre");
        soltar.send(()).unwrap();
        soltar2.send(()).unwrap();
        apagando.join().unwrap();
        assert_eq!(g.hilos(), 0);
        assert_eq!(g.en_cola(), 0);
        assert!(!corrio.load(Ordering::SeqCst), "lo que esperaba no empezo");
        // Apagado, encargar no hace nada (ni revienta).
        b.encargar(Prioridad::Visible, 0, |_| 2);
        assert_eq!(g.en_cola(), 0);
    }

    #[test]
    fn soltar_el_buzon_cancela_lo_suyo() {
        let g = grupo(1);
        let b: Buzon<u32> = Buzon::en(g, || {});
        let (soltar, ya) = tapon(&b);
        ya.recv().unwrap();
        let corrio = Arc::new(AtomicBool::new(false));
        let c = corrio.clone();
        b.encargar(Prioridad::Visible, 0, move |_| {
            c.store(true, Ordering::SeqCst);
            1
        });
        drop(b);
        soltar.send(()).unwrap();
        let hasta = Instant::now() + Duration::from_secs(5);
        while g.en_cola() > 0 && Instant::now() < hasta {
            std::thread::sleep(Duration::from_millis(2));
        }
        std::thread::sleep(Duration::from_millis(20));
        assert!(!corrio.load(Ordering::SeqCst));
    }

    #[test]
    fn el_grupo_del_proceso_tiene_al_menos_un_hilo() {
        assert!(hilos_por_defecto() >= 1);
        assert!(global().hilos() >= 1);
        // Ya nacido, fijar los hilos no cambia nada.
        assert!(!fijar_hilos(3));
    }
}
