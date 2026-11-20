//! **El vigia de cuelgues** (15-nov-2026): cuando el hilo de la interfaz
//! deja de atender mensajes, que quede escrito.
//!
//! El informe de fallos ([`crate::informe_de_fallo`]) cubria los panicos y,
//! al arrancar otra vez, «se cerro sin dejar traza». Un cuelgue que el
//! usuario mata desde el Administrador de tareas caia en lo segundo, sin
//! saber que estaba haciendo la app ni donde se quedo. Ahora un hilo aparte
//! le pregunta a la ventana principal cada segundo (`WM_NULL` con tope, en
//! `pindesk_shell::vigia`) y este modulo decide, sin Windows:
//!
//! - **informar** una vez por cuelgue, a los [`AVISO_MS`] sin respuesta: el
//!   informe con el rastro paso a paso y un volcado de memoria;
//! - **rendirse** si el cuelgue sigue a los [`RENDIRSE_MS`] con la captura a
//!   la vista: un overlay a pantalla completa encima de todo y sordo deja el
//!   PC inservible, y salir (con el informe ya escrito) es lo unico que
//!   devuelve la pantalla al usuario;
//! - y apuntar que **se recupero**, si vuelve a contestar.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

/// Sin contestar este rato, es un cuelgue (lo que Windows llama «no
/// responde» son 5 s).
pub const AVISO_MS: u64 = 5_000;
/// Con la captura a la vista, cuanto se aguanta colgado antes de salir.
pub const RENDIRSE_MS: u64 = 20_000;

static CAPTURA_A_LA_VISTA: AtomicBool = AtomicBool::new(false);

/// El overlay de captura se ensena (`true`) o se esconde (`false`).
pub fn captura_a_la_vista(si: bool) {
    CAPTURA_A_LA_VISTA.store(si, Ordering::SeqCst);
}

/// Si el overlay de captura esta a la vista ahora.
pub fn hay_captura_a_la_vista() -> bool {
    CAPTURA_A_LA_VISTA.load(Ordering::SeqCst)
}

static ADREDE: AtomicUsize = AtomicUsize::new(0);

/// **Una espera larga a sabiendas** en el hilo de la interfaz (la captura con
/// scroll, terminar una grabacion al salir): mientras viva el guardia, no
/// contestar no es un cuelgue. Se suelta solo al salir de su ambito.
#[must_use = "la espera dura lo que viva el guardia"]
pub struct Adrede(());

/// Empieza una espera larga a sabiendas (ver [`Adrede`]).
pub fn adrede() -> Adrede {
    ADREDE.fetch_add(1, Ordering::SeqCst);
    Adrede(())
}

impl Drop for Adrede {
    fn drop(&mut self) {
        ADREDE.fetch_sub(1, Ordering::SeqCst);
    }
}

/// Si hay alguna espera larga a sabiendas en marcha.
pub fn hay_espera_adrede() -> bool {
    ADREDE.load(Ordering::SeqCst) > 0
}

/// Lo que toca hacer tras mirar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    Nada,
    /// Escribir el informe: lleva `ms` sin contestar.
    Informar {
        ms: u64,
    },
    /// Volvio a contestar tras `ms` colgado (y ya se habia informado).
    Recuperado {
        ms: u64,
    },
    /// Salir: colgado `ms` con la captura encima de todo.
    Rendirse {
        ms: u64,
    },
}

/// **El estado del vigia.** El reloj lo pone quien llama.
#[derive(Debug, Default, Clone, Copy)]
pub struct Vigia {
    /// Desde cuando no contesta (ms del reloj de quien llama).
    sin_contestar_desde: Option<u64>,
    informado: bool,
}

impl Vigia {
    /// **Una pregunta**: si contesto, y a que hora se pregunto (`desde_ms`)
    /// y se supo la respuesta (`ahora_ms`). Una pregunta que no contesta
    /// cuenta desde que se hizo.
    pub fn mirar(&mut self, desde_ms: u64, ahora_ms: u64, contesto: bool, captura: bool) -> Que {
        if contesto {
            let antes = self.sin_contestar_desde.take();
            let informado = std::mem::take(&mut self.informado);
            return match antes {
                Some(d) if informado => Que::Recuperado {
                    ms: ahora_ms.saturating_sub(d),
                },
                _ => Que::Nada,
            };
        }
        let desde = *self.sin_contestar_desde.get_or_insert(desde_ms);
        let ms = ahora_ms.saturating_sub(desde);
        if captura && ms >= RENDIRSE_MS {
            return Que::Rendirse { ms };
        }
        if !self.informado && ms >= AVISO_MS {
            self.informado = true;
            return Que::Informar { ms };
        }
        Que::Nada
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn contestando_no_pasa_nada() {
        let mut v = Vigia::default();
        for t in 0..100 {
            assert_eq!(v.mirar(t * 1000, t * 1000 + 3, true, true), Que::Nada);
        }
    }

    #[test]
    fn un_cuelgue_se_informa_una_sola_vez_y_su_vuelta_tambien() {
        let mut v = Vigia::default();
        // La primera pregunta sin respuesta: 5 s esperando.
        assert_eq!(
            v.mirar(0, AVISO_MS, false, false),
            Que::Informar { ms: AVISO_MS }
        );
        // Sigue colgado: no se repite.
        assert_eq!(v.mirar(AVISO_MS, 2 * AVISO_MS, false, false), Que::Nada);
        assert_eq!(v.mirar(2 * AVISO_MS, 60_000, false, false), Que::Nada);
        // Vuelve.
        assert_eq!(
            v.mirar(60_000, 60_001, true, false),
            Que::Recuperado { ms: 60_001 }
        );
        // Y otro cuelgue despues es otro informe.
        assert_eq!(
            v.mirar(70_000, 75_000, false, false),
            Que::Informar { ms: 5_000 }
        );
    }

    #[test]
    fn caso_negativo_un_tropiezo_corto_no_es_un_cuelgue() {
        let mut v = Vigia::default();
        assert_eq!(v.mirar(0, 4_000, false, true), Que::Nada);
        // Contesta: ni informe ni «recuperado» (nunca se informo).
        assert_eq!(v.mirar(4_000, 4_010, true, true), Que::Nada);
    }

    #[test]
    fn colgado_con_la_captura_encima_se_rinde() {
        let mut v = Vigia::default();
        assert!(matches!(
            v.mirar(0, 5_000, false, true),
            Que::Informar { .. }
        ));
        assert_eq!(v.mirar(5_000, 10_000, false, true), Que::Nada);
        assert_eq!(
            v.mirar(15_000, RENDIRSE_MS, false, true),
            Que::Rendirse { ms: RENDIRSE_MS }
        );
    }

    #[test]
    fn caso_negativo_sin_captura_no_se_rinde_nunca() {
        let mut v = Vigia::default();
        let mut t = 0;
        while t < 10 * RENDIRSE_MS {
            assert!(!matches!(
                v.mirar(t, t + 5_000, false, false),
                Que::Rendirse { .. }
            ));
            t += 5_000;
        }
    }

    #[test]
    fn la_espera_adrede_dura_lo_que_su_guardia() {
        assert!(!hay_espera_adrede());
        {
            let _a = adrede();
            let _b = adrede();
            assert!(hay_espera_adrede());
        }
        assert!(!hay_espera_adrede());
    }

    #[test]
    fn la_marca_de_la_captura_se_pone_y_se_quita() {
        captura_a_la_vista(true);
        assert!(hay_captura_a_la_vista());
        captura_a_la_vista(false);
        assert!(!hay_captura_a_la_vista());
    }
}
