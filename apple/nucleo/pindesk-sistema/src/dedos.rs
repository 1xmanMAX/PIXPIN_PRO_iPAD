//! **Los dedos en el panel tactil: si siguen puestos o ya se levantaron**
//! (22-nov-2026, el dueño con la v0.24.8 en la mano: en Telegram no se hace
//! nada mientras los dedos siguen en el panel; lo hace el instante de
//! levantarlos).
//!
//! La rueda que manda un panel tactil de precision (`WM_MOUSEWHEEL` y
//! `WM_MOUSEHWHEEL`) no dice cuando se levantan los dedos, y al levantarlos
//! Windows sigue mandando rueda (la inercia). Lo que si lo dice es el propio
//! panel: con la entrada cruda (`RegisterRawInputDevices` sobre el
//! digitalizador, pagina 0x0D, uso 0x05) llega cada informe del aparato con
//! cuantos contactos lleva (uso 0x54) y, por dedo, si toca (la punta, uso
//! 0x42). Leerlo es cosa de `pindesk_shell::panel_tactil`; aqui solo la
//! cuenta, pura y probada sin Windows:
//!
//! - **Las tramas.** Un panel «hibrido» parte cada fotograma en varios
//!   informes con pocos huecos de dedo cada uno: el primero trae la cuenta de
//!   contactos del fotograma y los siguientes, cuenta 0. Los dedos de un
//!   fotograma son la suma de las puntas de sus informes, y el fotograma se
//!   da por completo cuando los huecos leidos cubren la cuenta. Un panel
//!   «en paralelo» lo manda todo en uno.
//! - **Puestos** son al menos [`DEDOS_DEL_GESTO`] dedos tocando en el ultimo
//!   fotograma completo: con uno solo Windows ya no desliza (mueve el
//!   puntero), y asi un pulgar apoyado no impide soltar.
//! - **Sin informes** durante [`SILENCIO_CON_CUENTA_MS`] (o
//!   [`SILENCIO_SIN_CUENTA_MS`] si el aparato no deja leer las puntas, que
//!   entonces cualquier informe es «algo toca»), se dan por levantados: un
//!   panel de precision informa a su ritmo (125 por segundo o mas) mientras
//!   hay dedos, aunque esten quietos.
//! - **Sin panel** ([`Dedos::SinPanel`]): nunca llego un informe (un raton,
//!   un panel que no es de precision). Quien desliza vuelve entonces a lo de
//!   antes: dar el gesto por acabado cuando la rueda para.

/// Los dedos que hacen falta para que el gesto de dos dedos siga.
pub const DEDOS_DEL_GESTO: u32 = 2;

/// Sin informes durante esto, con las puntas leidas, se dan por levantados
/// (un informe de soltar perdido; lo normal es que lo diga el informe).
pub const SILENCIO_CON_CUENTA_MS: u64 = 300;

/// Lo mismo cuando no se pueden leer las puntas: el silencio es lo unico que
/// dice que se levantaron.
pub const SILENCIO_SIN_CUENTA_MS: u64 = 60;

/// Un informe del panel, ya leido.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Informe {
    /// La cuenta de contactos del fotograma (uso 0x54). En un panel hibrido
    /// es 0 en los informes que siguen al primero. `None`: no la trae.
    pub contactos: Option<u32>,
    /// Los dedos con la punta tocando en este informe. `None`: no se pudo
    /// leer.
    pub puntas: Option<u32>,
    /// Los huecos de dedo de cada informe (las colecciones de dedo del
    /// descriptor), al menos 1.
    pub huecos: u32,
}

/// Lo que se sabe de los dedos ahora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dedos {
    /// Nunca llego un informe del panel: no se sabe nada.
    SinPanel,
    /// Dos dedos (o mas) en el panel.
    Puestos,
    /// Se levantaron (o queda uno solo).
    Levantados,
}

impl Dedos {
    pub fn puestos(self) -> bool {
        self == Dedos::Puestos
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Trama {
    puntas: u32,
    /// Los contactos del fotograma que aun no han llegado.
    faltan: u32,
}

/// **La cuenta de los dedos**, informe a informe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Contacto {
    ultimo_ms: Option<u64>,
    trama: Option<Trama>,
    puestos: bool,
    /// Las puntas se leen: el silencio largo.
    con_puntas: bool,
}

impl Contacto {
    pub const fn nuevo() -> Self {
        Self {
            ultimo_ms: None,
            trama: None,
            puestos: false,
            con_puntas: false,
        }
    }

    /// **Un informe** llegado en el instante `ms`.
    pub fn informe(&mut self, ms: u64, i: Informe) {
        self.ultimo_ms = Some(ms);
        let huecos = i.huecos.max(1);
        let Some(p) = i.puntas else {
            // Sin puntas: cualquier informe es que algo toca.
            self.trama = None;
            self.con_puntas = false;
            self.puestos = true;
            return;
        };
        self.con_puntas = true;
        let t = match (i.contactos, self.trama) {
            // La continuacion de un fotograma hibrido.
            (Some(0), Some(t)) => Trama {
                puntas: t.puntas + p,
                faltan: t.faltan.saturating_sub(huecos),
            },
            // Uno de cuenta 0 sin fotograma abierto: solo puede decir que
            // hay dedos, nunca que se fueron (si no, un panel hibrido mal
            // contado se soltaria solo).
            (Some(0), None) => {
                if p >= DEDOS_DEL_GESTO {
                    self.puestos = true;
                }
                return;
            }
            (Some(c), _) => Trama {
                puntas: p,
                faltan: c.saturating_sub(huecos),
            },
            (None, _) => Trama {
                puntas: p,
                faltan: 0,
            },
        };
        if t.faltan == 0 {
            self.trama = None;
            self.puestos = t.puntas >= DEDOS_DEL_GESTO;
        } else {
            self.trama = Some(t);
            // A medias ya basta para decir que siguen; para decir que se
            // fueron hay que esperar al fotograma entero.
            if t.puntas >= DEDOS_DEL_GESTO {
                self.puestos = true;
            }
        }
    }

    /// **Los dedos en el instante `ms`.**
    pub fn dedos(&self, ms: u64) -> Dedos {
        let Some(u) = self.ultimo_ms else {
            return Dedos::SinPanel;
        };
        let silencio = if self.con_puntas {
            SILENCIO_CON_CUENTA_MS
        } else {
            SILENCIO_SIN_CUENTA_MS
        };
        if self.puestos && ms.saturating_sub(u) < silencio {
            Dedos::Puestos
        } else {
            Dedos::Levantados
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn paralelo(contactos: u32, puntas: u32) -> Informe {
        Informe {
            contactos: Some(contactos),
            puntas: Some(puntas),
            huecos: 5,
        }
    }

    #[test]
    fn sin_informes_no_hay_panel() {
        let c = Contacto::nuevo();
        assert_eq!(c.dedos(0), Dedos::SinPanel);
        assert!(!c.dedos(0).puestos());
    }

    #[test]
    fn dos_dedos_puestos_y_luego_levantados() {
        let mut c = Contacto::nuevo();
        c.informe(0, paralelo(2, 2));
        assert_eq!(c.dedos(5), Dedos::Puestos);
        c.informe(8, paralelo(2, 2));
        // Quietos pero informando: siguen puestos.
        assert_eq!(c.dedos(200), Dedos::Puestos);
        // El informe de soltar: los dos contactos, sin punta.
        c.informe(16, paralelo(2, 0));
        assert_eq!(c.dedos(16), Dedos::Levantados);
    }

    #[test]
    fn con_un_dedo_no_es_el_gesto() {
        let mut c = Contacto::nuevo();
        c.informe(0, paralelo(1, 1));
        assert_eq!(c.dedos(1), Dedos::Levantados);
        // Se levanta uno de los dos: ya no desliza.
        c.informe(8, paralelo(2, 2));
        assert_eq!(c.dedos(9), Dedos::Puestos);
        c.informe(16, paralelo(2, 1));
        assert_eq!(c.dedos(17), Dedos::Levantados);
    }

    #[test]
    fn un_pulgar_apoyado_no_impide_soltar() {
        let mut c = Contacto::nuevo();
        c.informe(0, paralelo(3, 3));
        assert!(c.dedos(1).puestos());
        // Los dos dedos se van; el pulgar sigue.
        c.informe(8, paralelo(3, 1));
        assert_eq!(c.dedos(9), Dedos::Levantados);
    }

    #[test]
    fn un_panel_hibrido_cuenta_el_fotograma_entero() {
        // Un hueco por informe: dos dedos son dos informes.
        let uno = |contactos, puntas| Informe {
            contactos: Some(contactos),
            puntas: Some(puntas),
            huecos: 1,
        };
        let mut c = Contacto::nuevo();
        c.informe(0, uno(2, 1));
        c.informe(1, uno(0, 1));
        assert_eq!(c.dedos(2), Dedos::Puestos);
        // El fotograma siguiente: el primer informe con un dedo solo no
        // dice aun que se fueron.
        c.informe(8, uno(2, 1));
        assert_eq!(c.dedos(8), Dedos::Puestos);
        c.informe(9, uno(0, 1));
        assert_eq!(c.dedos(9), Dedos::Puestos);
        // Soltar: los dos sin punta.
        c.informe(16, uno(2, 0));
        assert_eq!(c.dedos(16), Dedos::Puestos);
        c.informe(17, uno(0, 0));
        assert_eq!(c.dedos(17), Dedos::Levantados);
        // Una continuacion suelta no suelta nada.
        c.informe(20, uno(2, 1));
        c.informe(21, uno(0, 1));
        c.informe(22, uno(0, 0));
        assert_eq!(c.dedos(22), Dedos::Puestos);
    }

    #[test]
    fn el_silencio_tambien_es_soltar() {
        let mut c = Contacto::nuevo();
        c.informe(0, paralelo(2, 2));
        assert!(c.dedos(SILENCIO_CON_CUENTA_MS - 1).puestos());
        assert_eq!(c.dedos(SILENCIO_CON_CUENTA_MS), Dedos::Levantados);
        // Sin poder leer las puntas, el silencio es mas corto.
        let mut c = Contacto::nuevo();
        c.informe(
            0,
            Informe {
                contactos: None,
                puntas: None,
                huecos: 1,
            },
        );
        assert!(c.dedos(SILENCIO_SIN_CUENTA_MS - 1).puestos());
        assert_eq!(c.dedos(SILENCIO_SIN_CUENTA_MS), Dedos::Levantados);
    }

    #[test]
    fn sin_cuenta_cada_informe_es_su_fotograma() {
        let mut c = Contacto::nuevo();
        let i = |puntas| Informe {
            contactos: None,
            puntas: Some(puntas),
            huecos: 5,
        };
        c.informe(0, i(2));
        assert!(c.dedos(1).puestos());
        c.informe(8, i(0));
        assert_eq!(c.dedos(9), Dedos::Levantados);
    }
}
