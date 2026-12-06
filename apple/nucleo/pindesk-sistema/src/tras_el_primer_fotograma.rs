//! **Lo que puede esperar al primer fotograma** (3-dic-2026, Android
//! `TrasElPrimerFotograma`, `773b6f63`).
//!
//! Al arrancar, `main` hacia de seguido lo necesario para la primera
//! pantalla y lo que no: tocar el registro para «Abrir con» y el arranque con
//! Windows (en el hilo principal, antes de abrir el chat), y lanzar a la vez
//! media docena de hilos de disco (barrer las capturas caducadas, la lista
//! del icono de la barra de tareas, el marco de la tinta, Jev, el alta de las
//! notificaciones...) que competian con el chat por el disco y el procesador
//! justo cuando este leia su indice y pintaba por primera vez.
//!
//! Ahora eso se **apunta** aqui con su nombre ([`apuntar`]) y se suelta, en
//! orden y de uno en uno en un hilo de fondo (EcoQoS, por debajo de lo
//! normal), cuando la primera pantalla ya se presento ([`soltar`]: el chat
//! tras su primer `Present`) o, si no hay primera pantalla (arrancar en la
//! bandeja, abrir un fichero sin el chat), a los [`PLAZO`]. Quien necesite
//! algo antes lo fuerza con [`esperar`]: se hace en su hilo, ya.
//!
//! Lo que no se puede aplazar no se apunta (la limpieza de las copias en
//! claro con contrasena: borraria la recien descifrada).

use std::sync::Mutex;
use std::time::{Duration, Instant};

/// Sin primera pantalla, se suelta igual pasado esto.
pub const PLAZO: Duration = Duration::from_secs(5);

/// Un trabajo aplazado.
pub type Trabajo = Box<dyn FnOnce() + Send + 'static>;

/// **La lista** (lo puro, sin hilos): lo apuntado, en orden, y si ya se
/// solto.
#[derive(Default)]
pub struct Aplazados {
    pendientes: Vec<(&'static str, Trabajo)>,
    soltado: bool,
}

/// Lo que hacer con un trabajo al apuntarlo.
pub enum AlApuntar {
    /// Se queda en la lista hasta [`Aplazados::soltar`].
    Espera,
    /// Ya se solto: hay que hacerlo ya.
    Ya(Trabajo),
}

impl Aplazados {
    /// Apunta `trabajo` como `nombre`; si ya se solto la lista, lo devuelve
    /// para hacerlo ya.
    pub fn apuntar(&mut self, nombre: &'static str, trabajo: Trabajo) -> AlApuntar {
        if self.soltado {
            return AlApuntar::Ya(trabajo);
        }
        self.pendientes.push((nombre, trabajo));
        AlApuntar::Espera
    }

    /// **Suelta la lista**: lo apuntado, en orden. La segunda vez, nada.
    pub fn soltar(&mut self) -> Vec<(&'static str, Trabajo)> {
        if self.soltado {
            return Vec::new();
        }
        self.soltado = true;
        std::mem::take(&mut self.pendientes)
    }

    /// Saca `nombre` de la lista para hacerlo ya (no se hara al soltar).
    pub fn tomar(&mut self, nombre: &str) -> Option<Trabajo> {
        let i = self.pendientes.iter().position(|(n, _)| *n == nombre)?;
        Some(self.pendientes.remove(i).1)
    }

    pub fn soltada(&self) -> bool {
        self.soltado
    }

    /// Los nombres que esperan, en orden.
    pub fn nombres(&self) -> Vec<&'static str> {
        self.pendientes.iter().map(|(n, _)| *n).collect()
    }
}

static LISTA: Mutex<Option<Aplazados>> = Mutex::new(None);

fn con<R>(f: impl FnOnce(&mut Aplazados) -> R) -> R {
    let mut g = LISTA.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Aplazados::default))
}

/// **Apunta algo para despues del primer fotograma.** Si ya paso, se hace
/// ya en un hilo de fondo.
pub fn apuntar(nombre: &'static str, trabajo: impl FnOnce() + Send + 'static) {
    if let AlApuntar::Ya(t) = con(|a| a.apuntar(nombre, Box::new(trabajo))) {
        lanzar(vec![(nombre, t)], "tarde");
    }
}

/// **La primera pantalla ya se presento** (`por`: quien lo dice, para el
/// registro): suelta lo apuntado. Solo cuenta la primera vez; llamarlo
/// despues no cuesta nada.
pub fn soltar(por: &'static str) {
    let lista = con(Aplazados::soltar);
    if !lista.is_empty() {
        lanzar(lista, por);
    }
}

/// Si ya se solto.
pub fn soltada() -> bool {
    con(|a| a.soltada())
}

/// **Lo necesito ya**: si `nombre` sigue esperando, se hace en este hilo y
/// devuelve `true`; si ya se hizo (o se esta haciendo), `false`.
pub fn esperar(nombre: &str) -> bool {
    match con(|a| a.tomar(nombre)) {
        Some(t) => {
            t();
            true
        }
        None => false,
    }
}

/// **Sin primera pantalla, a los [`PLAZO`]**: lo llama `main` al arrancar.
pub fn soltar_con_plazo() {
    let _ = std::thread::Builder::new()
        .name("tras-el-primer-fotograma-plazo".into())
        .spawn(|| {
            std::thread::sleep(PLAZO);
            soltar("plazo");
        });
}

/// Lo que se cuenta de cada trabajo hecho, para el registro de la app (este
/// crate no escribe en el registro).
#[derive(Debug, Clone, Copy)]
pub struct Informe {
    /// El trabajo, o «todo» al acabar la lista.
    pub nombre: &'static str,
    /// Quien solto la lista («chat», «plazo», «tarde»).
    pub por: &'static str,
    pub tardo: Duration,
    /// `false` si entro en panico.
    pub bien: bool,
}

static INFORMAR: std::sync::OnceLock<fn(Informe)> = std::sync::OnceLock::new();

/// **Quien escribe en el registro** lo que tarda cada trabajo (lo pone
/// `main` una vez).
pub fn informar_con(f: fn(Informe)) {
    let _ = INFORMAR.set(f);
}

fn informar(i: Informe) {
    if let Some(f) = INFORMAR.get() {
        f(i);
    }
}

/// Hace `lista` en orden, de uno en uno, en un hilo de fondo.
fn lanzar(lista: Vec<(&'static str, Trabajo)>, por: &'static str) {
    let _ = std::thread::Builder::new()
        .name("tras-el-primer-fotograma".into())
        .spawn(move || {
            crate::hilo::hilo_de_fondo();
            let t0 = Instant::now();
            for (nombre, trabajo) in lista {
                let t = Instant::now();
                let bien = std::panic::catch_unwind(std::panic::AssertUnwindSafe(trabajo)).is_ok();
                informar(Informe {
                    nombre,
                    por,
                    tardo: t.elapsed(),
                    bien,
                });
            }
            informar(Informe {
                nombre: "todo",
                por,
                tardo: t0.elapsed(),
                bien: true,
            });
        });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    fn contador(n: &Arc<AtomicUsize>, cuanto: usize) -> Trabajo {
        let n = n.clone();
        Box::new(move || {
            n.fetch_add(cuanto, Ordering::Relaxed);
        })
    }

    #[test]
    fn se_sueltan_en_orden_y_una_sola_vez() {
        let mut a = Aplazados::default();
        let n = Arc::new(AtomicUsize::new(0));
        assert!(matches!(
            a.apuntar("uno", contador(&n, 1)),
            AlApuntar::Espera
        ));
        assert!(matches!(
            a.apuntar("dos", contador(&n, 10)),
            AlApuntar::Espera
        ));
        assert_eq!(a.nombres(), vec!["uno", "dos"]);
        assert_eq!(n.load(Ordering::Relaxed), 0, "nada antes de soltar");
        let lista = a.soltar();
        assert_eq!(
            lista.iter().map(|(n, _)| *n).collect::<Vec<_>>(),
            vec!["uno", "dos"]
        );
        for (_, t) in lista {
            t();
        }
        assert_eq!(n.load(Ordering::Relaxed), 11);
        assert!(a.soltar().is_empty(), "la segunda vez, nada");
        assert!(a.soltada());
    }

    #[test]
    fn lo_apuntado_tarde_se_hace_ya() {
        let mut a = Aplazados::default();
        a.soltar();
        let n = Arc::new(AtomicUsize::new(0));
        match a.apuntar("tarde", contador(&n, 1)) {
            AlApuntar::Ya(t) => t(),
            AlApuntar::Espera => panic!("ya se habia soltado"),
        }
        assert_eq!(n.load(Ordering::Relaxed), 1);
        assert!(a.nombres().is_empty());
    }

    #[test]
    fn esperar_saca_uno_y_no_se_repite_al_soltar() {
        let mut a = Aplazados::default();
        let n = Arc::new(AtomicUsize::new(0));
        a.apuntar("uno", contador(&n, 1));
        a.apuntar("dos", contador(&n, 10));
        (a.tomar("dos").expect("estaba"))();
        assert!(a.tomar("dos").is_none(), "ya no esta");
        assert!(a.tomar("otro").is_none());
        for (_, t) in a.soltar() {
            t();
        }
        assert_eq!(n.load(Ordering::Relaxed), 11, "cada uno una vez");
    }
}
