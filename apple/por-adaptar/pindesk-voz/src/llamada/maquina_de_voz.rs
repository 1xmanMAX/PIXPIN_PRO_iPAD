//! **La maquina de estados de la conversacion por voz** (Android
//! `agente/MaquinaDeVoz.kt`, `63e74e77`; el dueno: «acaba dejando de
//! responder»): por donde va el agente, explicito, con **un tiempo maximo en
//! cada estado**. Lo que pasaba: un aviso que no llegaba (la voz que nunca
//! dice «termine», un turno del modelo que no vuelve, el cortafuegos del eco
//! que silenciaba el microfono hasta que se tocara) y el agente se quedaba
//! quieto para siempre, sin decir por que.
//!
//! - [`Fase::Escuchando`]: el microfono abierto, esperando al usuario (sin
//!   tope: es lo normal entre turnos).
//! - [`Fase::Pensando`]: pidiendo la respuesta o haciendo algo; como mucho
//!   [`Maximos::pensando_ms`].
//! - [`Fase::Hablando`]: su voz suena; como mucho [`Maximos::hablando_ms`],
//!   y si ya **no suena nada** durante [`Maximos::hablando_sin_voz_ms`] (el
//!   «termine» se perdio), esta atascado.
//! - [`Fase::Interrumpido`]: le hablaron encima; calla y vuelve a escuchar,
//!   como mucho en [`Maximos::interrumpido_ms`].
//! - [`Fase::Apagada`]: sin voz (el agente apagado o el microfono silenciado).
//!
//! [`MaquinaDeVoz::vigilar`] (cada [`VIGILAR_CADA_MS`], con el agente
//! encendido) dice si esta atascado y en que ([`Atasco`]); quien la usa sale
//! de ahi (calla, cancela lo que pensaba y vuelve a escuchar). Pura, con el
//! reloj (ms) que le den.

/// Cada cuanto se vigila.
pub const VIGILAR_CADA_MS: i64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    Apagada,
    Escuchando,
    Pensando,
    Hablando,
    Interrumpido,
}

impl Fase {
    /// Para el registro.
    pub fn nombre(self) -> &'static str {
        match self {
            Fase::Apagada => "apagada",
            Fase::Escuchando => "escuchando",
            Fase::Pensando => "pensando",
            Fase::Hablando => "hablando",
            Fase::Interrumpido => "interrumpido",
        }
    }
}

/// Lo mas que puede durar cada fase (ms).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Maximos {
    pub pensando_ms: i64,
    pub hablando_ms: i64,
    pub hablando_sin_voz_ms: i64,
    pub interrumpido_ms: i64,
}

impl Default for Maximos {
    fn default() -> Self {
        Maximos {
            pensando_ms: 90_000,
            hablando_ms: 120_000,
            hablando_sin_voz_ms: 5_000,
            interrumpido_ms: 3_000,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Atasco {
    PensandoDemasiado,
    HablandoDemasiado,
    HablandoSinVoz,
    InterrumpidoDemasiado,
}

impl Atasco {
    /// Para el registro.
    pub fn texto(self) -> &'static str {
        match self {
            Atasco::PensandoDemasiado => "pensando demasiado",
            Atasco::HablandoDemasiado => "hablando demasiado",
            Atasco::HablandoSinVoz => "hablando sin que suene nada (no llego el «termine»)",
            Atasco::InterrumpidoDemasiado => "interrumpido sin volver a escuchar",
        }
    }
}

/// **A donde se va tras parar un turno** (Android 0.252, `f3d5331b`): la
/// vigilancia de un turno que no volvia, el «para», Esc o mantener el de
/// arriba. Con el agente encendido y el microfono abierto, **se vuelve a
/// escuchar** (antes, en Android, quedaba quieta al volver el turno); si no,
/// sin voz.
pub fn tras_parar(encendido: bool, silenciado: bool) -> Fase {
    if encendido && !silenciado {
        Fase::Escuchando
    } else {
        Fase::Apagada
    }
}

/// **La maquina.**
#[derive(Debug, Clone)]
pub struct MaquinaDeVoz {
    maximos: Maximos,
    fase: Fase,
    desde: i64,
    /// Desde cuando no suena su voz estando en [`Fase::Hablando`].
    callada_desde: Option<i64>,
    /// Las veces que se salio de un atasco.
    pub atascos: u32,
}

impl MaquinaDeVoz {
    pub fn nueva(ahora: i64, maximos: Maximos) -> MaquinaDeVoz {
        MaquinaDeVoz {
            maximos,
            fase: Fase::Apagada,
            desde: ahora,
            callada_desde: None,
            atascos: 0,
        }
    }

    pub fn fase(&self) -> Fase {
        self.fase
    }

    /// **Pasa a `nueva`** en `ahora` (si ya estaba, nada). `true` si cambio.
    pub fn ir(&mut self, nueva: Fase, ahora: i64) -> bool {
        if nueva == self.fase {
            return false;
        }
        self.fase = nueva;
        self.desde = ahora;
        self.callada_desde = None;
        true
    }

    /// Cuanto lleva en la fase de ahora.
    pub fn en_esta_fase(&self, ahora: i64) -> i64 {
        ahora - self.desde
    }

    /// **¿Atascado?** `suena`: si su voz suena (o tiene algo por decir) ahora.
    pub fn vigilar(&mut self, suena: bool, ahora: i64) -> Option<Atasco> {
        let dura = ahora - self.desde;
        let m = self.maximos;
        let a = match self.fase {
            Fase::Pensando => (dura > m.pensando_ms).then_some(Atasco::PensandoDemasiado),
            Fase::Hablando => {
                if suena {
                    self.callada_desde = None;
                } else if self.callada_desde.is_none() {
                    self.callada_desde = Some(ahora);
                }
                let sin = self.callada_desde.map_or(0, |c| ahora - c);
                if sin > m.hablando_sin_voz_ms {
                    Some(Atasco::HablandoSinVoz)
                } else if dura > m.hablando_ms {
                    Some(Atasco::HablandoDemasiado)
                } else {
                    None
                }
            }
            Fase::Interrumpido => {
                (dura > m.interrumpido_ms).then_some(Atasco::InterrumpidoDemasiado)
            }
            Fase::Escuchando | Fase::Apagada => None,
        };
        if a.is_some() {
            self.atascos += 1;
        }
        a
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `MaquinaDeVozTest.kt`, con un reloj de mentira.
    use super::*;

    fn maquina() -> MaquinaDeVoz {
        MaquinaDeVoz::nueva(
            0,
            Maximos {
                pensando_ms: 30_000,
                hablando_ms: 60_000,
                hablando_sin_voz_ms: 4_000,
                interrumpido_ms: 2_000,
            },
        )
    }

    #[test]
    fn escuchando_no_caduca_nunca() {
        let mut m = maquina();
        m.ir(Fase::Escuchando, 0);
        assert_eq!(m.vigilar(false, 3_600_000), None);
    }

    #[test]
    fn pensando_demasiado() {
        let mut m = maquina();
        m.ir(Fase::Pensando, 0);
        assert_eq!(m.vigilar(false, 29_000), None);
        assert_eq!(m.vigilar(false, 31_000), Some(Atasco::PensandoDemasiado));
        assert_eq!(m.atascos, 1);
    }

    #[test]
    fn hablando_sin_que_suene_nada_es_un_atasco_y_sonando_no() {
        let mut m = maquina();
        m.ir(Fase::Hablando, 0);
        let mut t = 0;
        // Suena 50 s seguidos: bien.
        for _ in 0..50 {
            t += 1_000;
            assert_eq!(m.vigilar(true, t), None);
        }
        // Calla: hasta 4 s de margen…
        t += 1_000;
        assert_eq!(m.vigilar(false, t), None);
        t += 3_000;
        assert_eq!(m.vigilar(false, t), None);
        // …vuelve a sonar: se cuenta de cero.
        t += 1_000;
        assert_eq!(m.vigilar(true, t), None);
        t += 3_500;
        assert_eq!(m.vigilar(false, t), None);
        t += 1_000;
        assert_eq!(m.vigilar(false, t), None);
        t += 3_500;
        assert_eq!(m.vigilar(false, t), Some(Atasco::HablandoSinVoz));
    }

    #[test]
    fn hablando_demasiado_aunque_suene() {
        let mut m = maquina();
        m.ir(Fase::Hablando, 0);
        assert_eq!(m.vigilar(true, 61_000), Some(Atasco::HablandoDemasiado));
    }

    #[test]
    fn interrumpido_vuelve_a_escuchar_enseguida_o_es_un_atasco() {
        let mut m = maquina();
        m.ir(Fase::Interrumpido, 0);
        assert_eq!(m.vigilar(false, 1_000), None);
        assert_eq!(m.vigilar(false, 2_500), Some(Atasco::InterrumpidoDemasiado));
    }

    #[test]
    fn un_turno_que_no_vuelve_se_para_a_su_hora_y_se_vuelve_a_escuchar() {
        // `AtascosDeLaVozTest.kt` (determinista, Android `f3d5331b`): el
        // reloj de mentira avanza un segundo por vuelta, como la vigilancia,
        // sin esperas reales. Se para a los 91 s de pensar, no antes ni mucho
        // despues, y vuelve a escuchar.
        let mut m = MaquinaDeVoz::nueva(0, Maximos::default());
        m.ir(Fase::Pensando, 0);
        let mut segundos = 0;
        let atasco = loop {
            segundos += 1;
            assert!(segundos <= 600, "no se paro el turno");
            if let Some(a) = m.vigilar(false, segundos * VIGILAR_CADA_MS) {
                break a;
            }
        };
        assert_eq!(atasco, Atasco::PensandoDemasiado);
        assert!((91..=93).contains(&segundos), "se paro a los {segundos} s");
        assert!(m.atascos >= 1);
        assert!(m.ir(tras_parar(true, false), segundos * VIGILAR_CADA_MS));
        assert_eq!(m.fase(), Fase::Escuchando);
        // Y se le puede hablar: el turno siguiente cuenta de cero.
        m.ir(Fase::Pensando, 100_000);
        assert_eq!(m.vigilar(false, 101_000), None);
    }

    #[test]
    fn tras_parar_escucha_si_esta_encendido_y_con_el_microfono_abierto() {
        assert_eq!(tras_parar(true, false), Fase::Escuchando);
        assert_eq!(tras_parar(true, true), Fase::Apagada);
        assert_eq!(tras_parar(false, false), Fase::Apagada);
    }

    #[test]
    fn cada_paso_cuenta_desde_que_cambia() {
        let mut m = maquina();
        assert!(m.ir(Fase::Escuchando, 0));
        assert!(!m.ir(Fase::Escuchando, 500));
        assert!(m.ir(Fase::Pensando, 1_000));
        assert_eq!(m.en_esta_fase(2_000), 1_000);
        assert_eq!(m.fase().nombre(), "pensando");
    }
}
