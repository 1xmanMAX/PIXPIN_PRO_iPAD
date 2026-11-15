//! **Una campana para todo el proceso**: un numero que sube cada vez que
//! cambia algo (un fichero que se guardo, una lista que se rehizo) y quien
//! quiera enterarse sin preguntar cada medio segundo.
//!
//! Dos formas de enterarse:
//!
//! - **Mirar el numero** ([`Campana::version`]) cuando a uno le viene bien:
//!   si no cambio, lo leido sigue valiendo y no hay que volver al disco.
//! - **Que le avisen** ([`Campana::oir`]): una funcion que corre en el hilo
//!   que toca la campana, justo despues de subir el numero. Tiene que ser
//!   corta (mandar por un canal, despertar un `Condvar`): quien guarda no
//!   puede quedarse esperando a quien escucha.
//!
//! O **esperar a que suene** ([`Campana::esperar`]) con un tope, para un
//! hilo que no tiene otra cosa que hacer.
//!
//! Solo cuenta lo de este proceso: lo que escriba otro programa no la toca,
//! asi que quien la usa para no releer necesita tambien un respaldo lento.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

/// Quien escucha: una funcion corta, con su numero para poder soltarla.
type Oyente = (u64, Box<dyn Fn() + Send>);

/// Ver el modulo.
pub struct Campana {
    version: AtomicU64,
    oyentes: Mutex<Vec<Oyente>>,
    siguiente: AtomicU64,
    /// Para [`Campana::esperar`]: el numero visto por ultima vez.
    espera: (Mutex<u64>, Condvar),
}

impl Default for Campana {
    fn default() -> Self {
        Campana::nueva()
    }
}

impl Campana {
    /// Para un `static`.
    pub const fn nueva() -> Campana {
        Campana {
            version: AtomicU64::new(0),
            oyentes: Mutex::new(Vec::new()),
            siguiente: AtomicU64::new(1),
            espera: (Mutex::new(0), Condvar::new()),
        }
    }

    /// El numero de ahora: cambia cada vez que suena.
    pub fn version(&self) -> u64 {
        self.version.load(Ordering::SeqCst)
    }

    /// Suena: sube el numero, despierta a quien espera y avisa a quien
    /// escucha (en este hilo).
    pub fn tocar(&self) {
        let v = self.version.fetch_add(1, Ordering::SeqCst) + 1;
        {
            let mut g = self.espera.0.lock().unwrap_or_else(|e| e.into_inner());
            *g = v;
        }
        self.espera.1.notify_all();
        let oyentes = self.oyentes.lock().unwrap_or_else(|e| e.into_inner());
        for (_, f) in oyentes.iter() {
            f();
        }
    }

    /// Que avise a `f` cada vez que suene. Devuelve su numero, para
    /// [`Campana::dejar`]. `f` no puede apuntarse ni soltarse de esta misma
    /// campana desde dentro (se llama con la lista cogida).
    pub fn oir(&self, f: impl Fn() + Send + 'static) -> u64 {
        let id = self.siguiente.fetch_add(1, Ordering::SeqCst);
        self.oyentes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((id, Box::new(f)));
        id
    }

    /// Ya no avisa a quien se apunto con `id`.
    pub fn dejar(&self, id: u64) {
        self.oyentes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .retain(|(i, _)| *i != id);
    }

    /// Espera hasta que el numero deje de ser `desde` o pase `tope`. Devuelve
    /// el numero de ahora (igual a `desde` si no sono).
    pub fn esperar(&self, desde: u64, tope: Duration) -> u64 {
        let hasta = Instant::now() + tope;
        let mut g = self.espera.0.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            let v = self.version();
            if v != desde {
                return v;
            }
            let Some(falta) = hasta.checked_duration_since(Instant::now()) else {
                return v;
            };
            if falta.is_zero() {
                return v;
            }
            g = self
                .espera
                .1
                .wait_timeout(g, falta)
                .unwrap_or_else(|e| e.into_inner())
                .0;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn sube_al_tocarla_y_no_antes() {
        let c = Campana::nueva();
        let v = c.version();
        assert_eq!(c.version(), v, "caso negativo: sin tocar no cambia");
        c.tocar();
        assert_ne!(c.version(), v);
    }

    #[test]
    fn avisa_a_quien_oye_hasta_que_lo_deja() {
        let c = Campana::nueva();
        let n = Arc::new(AtomicUsize::new(0));
        let m = n.clone();
        let id = c.oir(move || {
            m.fetch_add(1, Ordering::SeqCst);
        });
        c.tocar();
        c.tocar();
        assert_eq!(n.load(Ordering::SeqCst), 2);
        c.dejar(id);
        c.tocar();
        assert_eq!(n.load(Ordering::SeqCst), 2, "ya no oye");
    }

    #[test]
    fn esperar_vuelve_al_sonar_o_al_tope() {
        let c = Arc::new(Campana::nueva());
        let v = c.version();
        // Caso negativo: sin sonar, vuelve con el mismo numero al tope.
        assert_eq!(c.esperar(v, Duration::from_millis(20)), v);
        let d = c.clone();
        let hilo = std::thread::spawn(move || d.esperar(v, Duration::from_secs(10)));
        std::thread::sleep(Duration::from_millis(30));
        c.tocar();
        let visto = hilo.join().unwrap();
        assert_ne!(visto, v);
        // Y si ya habia sonado antes de esperar, no espera.
        let t = Instant::now();
        assert_ne!(c.esperar(v, Duration::from_secs(10)), v);
        assert!(t.elapsed() < Duration::from_secs(5));
    }
}
