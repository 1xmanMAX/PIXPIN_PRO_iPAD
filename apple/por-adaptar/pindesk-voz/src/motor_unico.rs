//! **Un solo motor de voz para toda la app** (Android `45d9962e`,
//! `guardados/MotorDeVoz.kt`; el dueno: «quiero un unico sistema de voz en
//! todas partes, y en Ajustes solo dos motores: uno de gama alta y otro de
//! gama baja»).
//!
//! Antes cada sitio del PC tenia el suyo: la llamada y el agente (`[llamada]
//! oido`: Whisper, Vosk, el de Windows o el servidor), las notas (`[voz]
//! motor`: Whisper o Qwen3-ASR) y la reunion en vivo (`[voz] en_vivo`: el de
//! Windows o Vosk). Ahora todos preguntan aqui, y **lo que se oye sale igual
//! en todos**:
//!
//! - **Gama alta** ([`Gama::Alta`]): Vosk da lo que se va oyendo y cuando
//!   acaba la frase; cada frase cerrada se vuelve a pasar con **Qwen3-ASR en
//!   el PC** con el vocabulario de la pantalla (la pista de voz) y se corrige
//!   con [`crate::terminos`]. Las notas y grabaciones: Qwen3-ASR entero.
//! - **Gama baja** ([`Gama::Baja`]): Vosk y los terminos; si el servidor de
//!   PinDesk confirma la voz en la nube, cada frase cerrada se afina alli.
//!   Las notas: Whisper *base*. Qwen3-ASR ni se baja ni se carga.
//!
//! **Cual**: la recomendada por el equipo ([`recomendada`]: la gama de
//! `pindesk_nivel` y la memoria) salvo que el usuario elija la otra en
//! Ajustes › Voz. La alta solo se puede elegir donde Qwen3-ASR cabe
//! ([`alta_posible`]).
//!
//! Aqui lo puro (que gama, con que se afina, cuanto se espera), que se
//! prueba sin Windows (las pruebas de Android `MotorDeVozPorDefectoTest` y
//! `AfinadoDeGamaAltaTest`, traidas al PC).

/// Los dos motores que se ofrecen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gama {
    Alta,
    Baja,
}

impl Gama {
    /// Como se guarda (`[voz] gama`).
    pub fn clave(self) -> &'static str {
        match self {
            Gama::Alta => "alta",
            Gama::Baja => "baja",
        }
    }

    /// Lo guardado (vacio o desconocido: sin elegir).
    pub fn de(clave: &str) -> Option<Gama> {
        match clave.trim() {
            "alta" => Some(Gama::Alta),
            "baja" => Some(Gama::Baja),
            _ => None,
        }
    }
}

/// La gama del equipo como la cuenta `pindesk_nivel::gama` (por su
/// procesador, su grafica y el nivel).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GamaDelEquipo {
    Alta,
    #[default]
    Media,
    Baja,
}

/// Lo que se mira del equipo para recomendar uno.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Equipo {
    /// La memoria fisica en MB (0: no se sabe).
    pub memoria_mb: u64,
    pub gama: GamaDelEquipo,
}

/// **Desde aqui se recomienda la gama alta** en un equipo de gama alta: los
/// «8 GB» (Windows declara ~7,6–7,9 GB).
pub const RAM_ALTA_MB: u64 = 7_600;
/// Y en uno de gama media (el procesador bueno con una grafica integrada),
/// con mucha memoria: Qwen3-ASR va por la CPU, no por la grafica.
pub const RAM_ALTA_EN_MEDIA_MB: u64 = 15_000;

/// Si la gama alta se puede elegir en este equipo: donde Qwen3-ASR se ofrece
/// (~3,5 GB, [`crate::qwen3::se_ofrece`]). Sin saber la memoria, si.
pub fn alta_posible(e: Equipo) -> bool {
    e.memoria_mb == 0 || crate::qwen3::se_ofrece(e.memoria_mb)
}

/// **La que le va a este equipo.**
pub fn recomendada(e: Equipo) -> Gama {
    let alta = match e.gama {
        GamaDelEquipo::Alta => e.memoria_mb >= RAM_ALTA_MB,
        GamaDelEquipo::Media => e.memoria_mb >= RAM_ALTA_EN_MEDIA_MB,
        GamaDelEquipo::Baja => false,
    };
    if alta { Gama::Alta } else { Gama::Baja }
}

/// **La que vale**: la elegida si se puede; si no (o sin elegir), la
/// recomendada.
pub fn efectiva(elegida: Option<Gama>, e: Equipo) -> Gama {
    match elegida {
        Some(Gama::Alta) if !alta_posible(e) => Gama::Baja,
        Some(g) => g,
        None => recomendada(e),
    }
}

/// **Lo de antes, a una de las dos** (se hace una vez, sin decir nada):
/// quien eligio Qwen3-ASR para las notas (`[voz] motor = "qwen3"`), gama
/// alta (si cabe). Lo demas ya no existe como eleccion: sin elegir, y vale la
/// recomendada.
pub fn de_lo_de_antes(motor_era_qwen3: bool, e: Equipo) -> Option<Gama> {
    (motor_era_qwen3 && alta_posible(e)).then_some(Gama::Alta)
}

// ---------------------------------------------------------------- en vivo

/// **Con que se afina cada frase cerrada** en vivo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Afinado {
    Qwen3,
    Nube,
    Nada,
}

/// **Con que se afina**: en gama alta, Qwen3-ASR si esta bajado y cabe; si
/// no (aun bajandose), la nube si la hay, para no quedarse peor que en gama
/// baja. En gama baja, la nube si la hay. Sin nada, el texto de Vosk.
pub fn afinado_en_vivo(gama: Gama, qwen3: bool, nube: bool) -> Afinado {
    match (gama, qwen3, nube) {
        (Gama::Alta, true, _) => Afinado::Qwen3,
        (_, _, true) => Afinado::Nube,
        _ => Afinado::Nada,
    }
}

/// **Lo que se espera a Qwen3-ASR en una conversacion**, desde que se cierra
/// la frase (Android: ~350 ms fijos mas ~220 ms por segundo de audio; una
/// frase de 4–5 s pide 1,2–1,7 s). Lo que no va a llegar ni se empieza (lo
/// dice [`RitmoDelOidoFino`]).
pub const ESPERA_QWEN3_MS: i64 = 2_600;
/// Lo que se espera a la nube con el texto de Vosk ya hecho.
pub const ESPERA_NUBE_MS: i64 = crate::llamada::oido::ESPERA_NUBE_MS;
/// En los subtitulos nadie espera: la frase de Vosk sale ya y se cambia en
/// su sitio al llegar.
pub const ESPERA_SUBTITULOS_MS: i64 = 8_000;

/// **El plazo de la frase** segun con que se afina.
pub fn espera_en_vivo(a: Afinado) -> i64 {
    if a == Afinado::Qwen3 {
        ESPERA_QWEN3_MS
    } else {
        ESPERA_NUBE_MS
    }
}

/// **Con que se oye la llamada y el agente**: lo elegido a mano en el
/// avanzado (`[llamada] oido`) manda; en automatico, Vosk si esta (es la
/// base del motor unico, la misma de los subtitulos y la reunion en vivo) y
/// si no, el orden de siempre.
pub fn eleccion_del_oido(
    guardada: crate::llamada::oido::EleccionDelOido,
    vosk: bool,
) -> crate::llamada::oido::EleccionDelOido {
    use crate::llamada::oido::{EleccionDelOido, Reconocedor};
    match guardada {
        EleccionDelOido::Automatico if vosk => EleccionDelOido::Solo(Reconocedor::Vosk),
        otra => otra,
    }
}

// ---------------------------------------------------------------- archivos

/// **Con que se pasan las notas y grabaciones**: gama alta, Qwen3-ASR (sin
/// bajar, o si falla, Whisper: lo hace `transcribir_con`); gama baja,
/// Whisper.
pub fn para_notas(gama: Gama) -> crate::MotorDeNotas {
    match gama {
        Gama::Alta => crate::MotorDeNotas::Qwen3,
        Gama::Baja => crate::MotorDeNotas::Whisper,
    }
}

/// Lo mas largo que se pasa por Vosk para poner tiempo a cada palabra de una
/// nota (Android: 20 minutos).
pub const VOSK_PARA_PALABRAS_MAX_MS: i64 = 20 * 60_000;

// ---------------------------------------------------------------- lo que se baja

/// **Lo que falta bajar** para la gama de ahora.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Falta {
    /// Los idiomas a los que les falta Vosk.
    pub vosk: Vec<String>,
    pub qwen3: bool,
}

impl Falta {
    pub fn nada(&self) -> bool {
        self.vosk.is_empty() && !self.qwen3
    }
}

/// **Lo que falta**: Vosk de cada idioma que tenga modelo, y Qwen3-ASR en
/// gama alta (si cabe).
pub fn que_falta(
    gama: Gama,
    idiomas: &[&str],
    vosk_posible: &dyn Fn(&str) -> bool,
    vosk_listo: &dyn Fn(&str) -> bool,
    alta_posible: bool,
    qwen3_listo: bool,
) -> Falta {
    Falta {
        vosk: idiomas
            .iter()
            .filter(|i| vosk_posible(i) && !vosk_listo(i))
            .map(|i| i.to_string())
            .collect(),
        qwen3: gama == Gama::Alta && alta_posible && !qwen3_listo,
    }
}

// ---------------------------------------------------------------- el ritmo de Qwen3-ASR

/// **Lo que tarda Qwen3-ASR en este equipo** (Android `RitmoDelOidoFino`):
/// aprende cuanto le lleva cada segundo de audio y dice si una frase le da
/// tiempo ([`RitmoDelOidoFino::cabe`]); tras [`RitmoDelOidoFino::TARDES`]
/// plazos pasados seguidos es lento y queda fuera (mejor Vosk a tiempo que
/// Qwen3-ASR tarde).
#[derive(Debug, Clone, PartialEq)]
pub struct RitmoDelOidoFino {
    fijo_ms: f64,
    por_segundo: f64,
    medidas: u32,
    tardes: u32,
    lento: bool,
}

impl Default for RitmoDelOidoFino {
    fn default() -> Self {
        RitmoDelOidoFino {
            fijo_ms: Self::FIJO_MS,
            por_segundo: Self::POR_SEGUNDO_MS,
            medidas: 0,
            tardes: 0,
            lento: false,
        }
    }
}

impl RitmoDelOidoFino {
    /// Lo fijo: el frente, el guion y el primer paso del decoder.
    pub const FIJO_MS: f64 = 350.0;
    /// Lo de cada segundo de audio.
    pub const POR_SEGUNDO_MS: f64 = 220.0;
    pub const HOLGURA: f64 = 1.15;
    pub const TARDES: u32 = 3;

    pub fn lento(&self) -> bool {
        self.lento
    }

    /// Lo que se espera que tarde con `segundos` de audio.
    pub fn estima(&self, segundos: f64) -> f64 {
        self.fijo_ms + self.por_segundo * segundos.max(0.5)
    }

    /// Si con `segundos` de audio llega en `plazo_ms`.
    pub fn cabe(&self, segundos: f64, plazo_ms: i64) -> bool {
        !self.lento && self.estima(segundos) <= plazo_ms as f64 * Self::HOLGURA
    }

    /// Tardo `ms` con `segundos` de audio: se aprende.
    pub fn medir(&mut self, ms: i64, segundos: f64) {
        self.tardes = 0;
        let s = segundos.max(0.5);
        let visto = ((ms as f64 - self.fijo_ms) / s).max(20.0);
        self.por_segundo = if self.medidas == 0 {
            visto
        } else {
            self.por_segundo * 0.7 + visto * 0.3
        };
        self.medidas += 1;
    }

    /// No llego a tiempo: se aprende que es mas lento; tras
    /// [`Self::TARDES`] seguidas, lento.
    pub fn tarde(&mut self, plazo_ms: i64, segundos: f64) {
        self.tardes += 1;
        let s = segundos.max(0.5);
        self.por_segundo = self
            .por_segundo
            .max((plazo_ms as f64 - self.fijo_ms) / s * 1.1);
        if self.tardes >= Self::TARDES {
            self.lento = true;
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::llamada::oido::{EleccionDelOido, Reconocedor};

    fn eq(memoria_mb: u64, gama: GamaDelEquipo) -> Equipo {
        Equipo { memoria_mb, gama }
    }

    #[test]
    fn la_recomendada_por_el_equipo() {
        assert_eq!(recomendada(eq(7_800, GamaDelEquipo::Alta)), Gama::Alta);
        assert_eq!(recomendada(eq(16_000, GamaDelEquipo::Alta)), Gama::Alta);
        // Un equipo bueno con poca memoria, una media con 8 GB y la maquina
        // suelo (4 GB, nivel Ligero): baja.
        assert_eq!(recomendada(eq(4_000, GamaDelEquipo::Alta)), Gama::Baja);
        assert_eq!(recomendada(eq(7_800, GamaDelEquipo::Media)), Gama::Baja);
        assert_eq!(recomendada(eq(16_000, GamaDelEquipo::Media)), Gama::Alta);
        assert_eq!(recomendada(eq(32_000, GamaDelEquipo::Baja)), Gama::Baja);
        assert_eq!(recomendada(Equipo::default()), Gama::Baja);
    }

    #[test]
    fn la_elegida_manda_si_se_puede() {
        let floja = eq(3_000, GamaDelEquipo::Baja);
        let buena = eq(16_000, GamaDelEquipo::Alta);
        assert!(!alta_posible(floja));
        assert!(alta_posible(buena));
        assert!(alta_posible(Equipo::default()), "sin saber la memoria, si");
        assert_eq!(efectiva(Some(Gama::Alta), floja), Gama::Baja);
        assert_eq!(efectiva(Some(Gama::Baja), buena), Gama::Baja);
        assert_eq!(efectiva(None, buena), Gama::Alta);
        assert_eq!(
            efectiva(Some(Gama::Alta), eq(6_000, GamaDelEquipo::Media)),
            Gama::Alta
        );
        assert_eq!(Gama::de(Gama::Alta.clave()), Some(Gama::Alta));
        assert_eq!(Gama::de(Gama::Baja.clave()), Some(Gama::Baja));
        assert_eq!(Gama::de(""), None);
        assert_eq!(Gama::de("media"), None);
    }

    #[test]
    fn lo_de_antes_qwen3_pasa_a_la_alta_si_cabe() {
        let buena = eq(8_000, GamaDelEquipo::Media);
        assert_eq!(de_lo_de_antes(true, buena), Some(Gama::Alta));
        assert_eq!(de_lo_de_antes(false, buena), None);
        assert_eq!(de_lo_de_antes(true, eq(2_000, GamaDelEquipo::Baja)), None);
    }

    #[test]
    fn con_que_se_afina_y_cuanto_se_espera() {
        assert_eq!(afinado_en_vivo(Gama::Alta, true, true), Afinado::Qwen3);
        // Aun bajandose: la nube, para no quedarse peor que en gama baja.
        assert_eq!(afinado_en_vivo(Gama::Alta, false, true), Afinado::Nube);
        assert_eq!(afinado_en_vivo(Gama::Baja, true, true), Afinado::Nube);
        assert_eq!(afinado_en_vivo(Gama::Baja, true, false), Afinado::Nada);
        assert_eq!(afinado_en_vivo(Gama::Alta, false, false), Afinado::Nada);
        assert_eq!(espera_en_vivo(Afinado::Qwen3), ESPERA_QWEN3_MS);
        assert_eq!(espera_en_vivo(Afinado::Nube), ESPERA_NUBE_MS);
        const { assert!(ESPERA_QWEN3_MS > ESPERA_NUBE_MS) };
    }

    #[test]
    fn todo_oye_con_vosk_si_esta_salvo_lo_elegido_a_mano() {
        assert_eq!(
            eleccion_del_oido(EleccionDelOido::Automatico, true),
            EleccionDelOido::Solo(Reconocedor::Vosk)
        );
        assert_eq!(
            eleccion_del_oido(EleccionDelOido::Automatico, false),
            EleccionDelOido::Automatico
        );
        let whisper = EleccionDelOido::Solo(Reconocedor::Whisper);
        assert_eq!(eleccion_del_oido(whisper, true), whisper);
        assert_eq!(para_notas(Gama::Alta), crate::MotorDeNotas::Qwen3);
        assert_eq!(para_notas(Gama::Baja), crate::MotorDeNotas::Whisper);
    }

    #[test]
    fn lo_que_falta_por_gama() {
        let posible = |i: &str| i == "es" || i == "en";
        let listo = |i: &str| i == "es";
        let f = que_falta(
            Gama::Alta,
            &["es", "en", "eu"],
            &posible,
            &listo,
            true,
            false,
        );
        assert_eq!(f.vosk, ["en"]);
        assert!(f.qwen3);
        let f = que_falta(Gama::Baja, &["es"], &posible, &listo, true, false);
        assert!(f.nada(), "en gama baja Qwen3-ASR no se baja");
        assert!(!que_falta(Gama::Alta, &["es"], &posible, &listo, false, false).qwen3);
    }

    #[test]
    fn el_ritmo_aprende_y_deja_fuera_lo_lento() {
        let mut r = RitmoDelOidoFino::default();
        assert!(r.cabe(4.0, ESPERA_QWEN3_MS));
        // Una frase de 4 s que tardo 2,4 s: cada segundo, ~510 ms.
        r.medir(2_400, 4.0);
        assert!((r.estima(4.0) - 2_400.0).abs() < 1.0);
        assert!(!r.cabe(8.0, ESPERA_QWEN3_MS), "una de 8 s ya no le da");
        for _ in 0..RitmoDelOidoFino::TARDES {
            r.tarde(ESPERA_QWEN3_MS, 3.0);
        }
        assert!(r.lento());
        assert!(!r.cabe(1.0, 10_000));
    }
}
