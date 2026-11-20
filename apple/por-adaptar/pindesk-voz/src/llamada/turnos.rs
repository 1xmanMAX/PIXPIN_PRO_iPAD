//! **Los turnos de la llamada** (`TurnosDeLaLlamada.kt`, Android
//! `17c5cf1b`): cuando ha acabado de hablar el usuario ([`FinDeTurno`], como
//! el `DynamicEndpointing` de LiveKit, Apache-2.0, reescrito), el
//! «¿sigues ahi?» ([`Inactividad`]) y lo que tarda cada turno
//! ([`LatenciaDelTurno`], para el registro).

use std::collections::BTreeMap;

/// Los tiempos de la llamada que no dependen de nada mas.
pub mod tiempos {
    /// Callado esto, la IA pregunta si sigue ahi (antes 20 s, y se notaba
    /// muerto).
    pub const SILENCIO_MS: i64 = 9_000;
    /// Y la segunda vez.
    pub const SILENCIO_OTRA_MS: i64 = 10_000;
    /// Tras ◐ (se corto a media frase), lo que se le deja antes de empujarle.
    pub const ESPERA_CORTADA_MS: i64 = 5_000;
    /// Tras ○ (pidio tiempo).
    pub const ESPERA_TIEMPO_MS: i64 = 10_000;
}

/// **Cuando ha acabado de hablar.** La espera es una media movil que empieza
/// en [`INICIAL_MS`](Self::INICIAL_MS) y queda entre el minimo y el maximo:
/// sube si se cerro antes de tiempo (siguio hablando, o corto a la IA nada
/// mas empezar ella) y baja poco a poco con cada turno que sale bien. Si lo
/// oido acaba en algo que pide mas («y», «para el», un numero a medias), se
/// espera lo mas.
#[derive(Debug, Clone)]
pub struct FinDeTurno {
    ema: f64,
}

impl Default for FinDeTurno {
    fn default() -> Self {
        FinDeTurno::nuevo(Self::INICIAL_MS)
    }
}

const CONECTORES: [&str; 49] = [
    "y", "e", "o", "u", "pero", "porque", "que", "de", "del", "el", "la", "los", "las", "un",
    "una", "unos", "unas", "en", "con", "para", "por", "si", "cuando", "entonces", "pues", "eh",
    "ehm", "em", "mmm", "mm", "al", "a", "mi", "tu", "su", "le", "les", "me", "te", "se", "como",
    "donde", "sin", "sobre", "hasta", "desde", "ni", "aunque", "and",
];

const NUMEROS: [&str; 28] = [
    "uno",
    "dos",
    "tres",
    "cuatro",
    "cinco",
    "seis",
    "siete",
    "ocho",
    "nueve",
    "diez",
    "once",
    "doce",
    "veinte",
    "treinta",
    "cuarenta",
    "cincuenta",
    "sesenta",
    "setenta",
    "ochenta",
    "noventa",
    "cien",
    "ciento",
    "mil",
    "doscientos",
    "trescientos",
    "quinientos",
    "veinti",
    "dieci",
];

impl FinDeTurno {
    pub const ALFA: f64 = 0.9;
    pub const INICIAL_MS: i64 = 500;
    pub const MINIMO_MS: i64 = 300;
    pub const MAXIMO_MS: i64 = 2_500;
    /// Sin texto a medias no se sabe si va a seguir: como antes.
    pub const SIN_TEXTO_MS: i64 = 700;
    pub const IGNORAR_MS: i64 = 250;
    pub const MARGEN_MS: i64 = 150;
    pub const BAJADA: f64 = 0.85;

    pub fn nuevo(inicial: i64) -> FinDeTurno {
        FinDeTurno {
            ema: inicial as f64,
        }
    }

    /// La espera aprendida (ms).
    pub fn ms(&self) -> i64 {
        (self.ema.round() as i64).clamp(Self::MINIMO_MS, Self::MAXIMO_MS)
    }

    /// **El silencio que cierra la frase** con lo que se va oyendo
    /// (`None` si no hay texto a medias).
    pub fn espera(&self, parcial: Option<&str>) -> i64 {
        match parcial {
            None => self.ms().max(Self::SIN_TEXTO_MS),
            Some(p) if Self::pide_mas(p) => Self::MAXIMO_MS,
            Some(_) => self.ms(),
        }
    }

    fn hacia(&mut self, x: f64) {
        self.ema = (Self::ALFA * self.ema + (1.0 - Self::ALFA) * x)
            .clamp(Self::MINIMO_MS as f64, Self::MAXIMO_MS as f64);
    }

    /// Siguio hablando `ms_de_pausa` despues de acabar su voz sin que la IA
    /// dijera nada: tendria que haberse esperado mas.
    pub fn pausa(&mut self, ms_de_pausa: i64) {
        if ms_de_pausa <= self.ms() || ms_de_pausa > Self::MAXIMO_MS * 2 {
            return;
        }
        self.hacia((ms_de_pausa + Self::MARGEN_MS) as f64);
    }

    /// Le hablo encima a la IA `ms_tras_empezar` despues de empezar ella,
    /// cuando su voz habia acabado `ms_de_pausa` antes: si fue enseguida, el
    /// turno no habia acabado. Un «vale» de asentir no cuenta.
    pub fn interrumpio_pronto(&mut self, ms_de_pausa: i64, ms_tras_empezar: i64, texto: &str) {
        if ms_tras_empezar < Self::IGNORAR_MS || ms_tras_empezar > self.ms() {
            return;
        }
        if !texto.trim().is_empty() && es_acuse(texto) {
            return;
        }
        self.hacia((ms_de_pausa + ms_tras_empezar + Self::MARGEN_MS) as f64);
    }

    /// Un turno que salio bien: un poco mas agil.
    pub fn turno_limpio(&mut self) {
        let x = (Self::MINIMO_MS as f64).max(self.ema * Self::BAJADA);
        self.hacia(x);
    }

    /// Si `t` acaba en algo que pide mas: un conector, «o sea», o un numero
    /// que puede seguir («las cinco y…» acaba en «y»; «a las 5»).
    pub fn pide_mas(t: &str) -> bool {
        let p = super::palabras(t);
        let Some(u) = p.last() else {
            return false;
        };
        if CONECTORES.contains(&u.as_str())
            || super::dichos_en_ingles::CONECTORES_DEL_TURNO.contains(&u.as_str())
        {
            return true;
        }
        if p.len() >= 2 && p[p.len() - 2] == "o" && u == "sea" {
            return true;
        }
        NUMEROS.contains(&u.as_str())
            || (u.chars().all(|c| c.is_ascii_digit())
                && p.len() >= 2
                && ["las", "a", "el", "de", "y"].contains(&p[p.len() - 2].as_str()))
    }
}

const ACUSES: [&str; 21] = [
    "si", "vale", "aja", "mhm", "mm", "mmm", "hm", "claro", "ok", "okay", "ya", "bueno", "eh",
    "ah", "uhum", "aha", "venga", "perfecto", "exacto", "entiendo", "yes",
];

/// **Si es solo asentir** («si», «vale», «aja»): mientras habla la IA no es
/// una interrupcion (lo que LiveKit llama *backchannel*).
pub fn es_acuse(t: &str) -> bool {
    let p = super::palabras(t);
    !p.is_empty() && p.len() <= 3 && p.iter().all(|w| ACUSES.contains(&w.as_str()))
}

/// **Callado mucho rato**: la primera vez la IA pregunta si sigue ahi; la
/// segunda, otra vez; la tercera se despide y cuelga.
pub struct Inactividad;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PasoDeInactividad {
    Preguntar,
    Despedirse,
}

/// Como acabo lo ultimo que dijo el usuario, segun la marca de la
/// respuesta: ● se contesta; ◐ y ○ no, y se le sigue escuchando.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Marca {
    Completa,
    Cortada,
    PideTiempo,
}

impl Marca {
    pub fn signo(self) -> char {
        match self {
            Marca::Completa => '●',
            Marca::Cortada => '◐',
            Marca::PideTiempo => '○',
        }
    }

    pub fn de_signo(c: char) -> Option<Marca> {
        [Marca::Completa, Marca::Cortada, Marca::PideTiempo]
            .into_iter()
            .find(|m| m.signo() == c)
    }
}

impl Inactividad {
    /// Lo que se espera callado antes de la vez `vez` (0, 1, 2…).
    pub fn espera(vez: u32) -> i64 {
        if vez == 0 {
            tiempos::SILENCIO_MS
        } else {
            tiempos::SILENCIO_OTRA_MS
        }
    }

    pub fn paso(vez: u32) -> PasoDeInactividad {
        if vez < 2 {
            PasoDeInactividad::Preguntar
        } else {
            PasoDeInactividad::Despedirse
        }
    }

    /// Tras una respuesta con `marca` (◐ u ○), lo que se le deja antes de
    /// empujarle; `None` con ●.
    pub fn tras_marca(marca: Marca) -> Option<i64> {
        match marca {
            Marca::Completa => None,
            Marca::Cortada => Some(tiempos::ESPERA_CORTADA_MS),
            Marca::PideTiempo => Some(tiempos::ESPERA_TIEMPO_MS),
        }
    }
}

/// Los hitos de un turno, en orden.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hito {
    Turno,
    PrimerTrozo,
    PrimerAudio,
    Suena,
}

impl Hito {
    fn rotulo(self) -> &'static str {
        match self {
            Hito::Turno => "turno",
            Hito::PrimerTrozo => "1.er trozo del modelo",
            Hito::PrimerAudio => "1.er audio de la voz",
            Hito::Suena => "suena",
        }
    }
}

/// **Lo que tarda cada turno**, desde que el usuario dejo de hablar.
#[derive(Debug, Clone)]
pub struct LatenciaDelTurno {
    fin_de_voz: i64,
    hitos: BTreeMap<Hito, i64>,
}

impl LatenciaDelTurno {
    pub fn nueva(fin_de_voz: i64) -> LatenciaDelTurno {
        LatenciaDelTurno {
            fin_de_voz,
            hitos: BTreeMap::new(),
        }
    }

    /// El `hito` en `cuando` (solo la primera vez).
    pub fn marcar(&mut self, hito: Hito, cuando: i64) {
        self.hitos.entry(hito).or_insert(cuando);
    }

    pub fn completa(&self) -> bool {
        self.hitos.contains_key(&Hito::Suena)
    }

    pub fn texto(&self) -> String {
        let partes: Vec<String> = self
            .hitos
            .iter()
            .map(|(h, t)| format!("{} +{} ms", h.rotulo(), t - self.fin_de_voz))
            .collect();
        format!("latencia (desde que calló): {}", partes.join(" · "))
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `TurnosDeLaLlamadaTest.kt` que no necesitan el modelo.
    use super::*;

    #[test]
    fn una_frase_que_acaba_en_un_conector_ingles_pide_mas() {
        // Android `49ee1085`: el dueno mezcla los dos idiomas.
        for si in [
            "send it to",
            "open the calendar and then",
            "book it for my",
            "uh",
        ] {
            assert!(FinDeTurno::pide_mas(si), "{si}");
        }
        // «in» y «on» acaban muchas frases en ingles.
        for no in ["log in", "turn it on", "open my tasks"] {
            assert!(!FinDeTurno::pide_mas(no), "{no}");
        }
    }

    #[test]
    fn el_fin_de_turno_empieza_agil_y_sube_si_se_le_corta() {
        let mut f = FinDeTurno::default();
        assert_eq!(f.espera(Some("añade leche")), 500);
        assert_eq!(f.espera(Some("apúntame para el")), FinDeTurno::MAXIMO_MS);
        assert_eq!(f.espera(Some("a las cinco y")), FinDeTurno::MAXIMO_MS);
        assert_eq!(f.espera(Some("es que o sea")), FinDeTurno::MAXIMO_MS);
        assert_eq!(f.espera(Some("a las 5")), FinDeTurno::MAXIMO_MS);
        assert_eq!(f.espera(None), 700);
        for _ in 0..10 {
            f.pausa(1_200);
        }
        assert!((900..=1_350).contains(&f.ms()), "{}", f.ms());
        let antes = f.ms();
        f.pausa(300);
        assert_eq!(antes, f.ms());
    }

    #[test]
    fn interrumpir_nada_mas_empezar_la_ia_es_que_se_cerro_pronto_pero_un_vale_no() {
        let mut f = FinDeTurno::default();
        f.interrumpio_pronto(900, 300, "");
        assert!(f.ms() > 500);
        let mut g = FinDeTurno::default();
        g.interrumpio_pronto(900, 100, "");
        g.interrumpio_pronto(900, 300, "vale");
        g.interrumpio_pronto(900, 5_000, "");
        assert_eq!(g.ms(), 500);
        for _ in 0..200 {
            f.turno_limpio();
        }
        assert_eq!(f.ms(), FinDeTurno::MINIMO_MS);
    }

    #[test]
    fn asentir_no_es_interrumpir() {
        assert!(es_acuse("sí"));
        assert!(es_acuse("vale, vale"));
        assert!(es_acuse("Ajá."));
        assert!(!es_acuse("vale pero no"));
        assert!(!es_acuse(""));
    }

    #[test]
    fn callado_pregunta_dos_veces_y_a_la_tercera_se_despide() {
        assert_eq!(Inactividad::espera(0), tiempos::SILENCIO_MS);
        assert_eq!(Inactividad::espera(1), tiempos::SILENCIO_OTRA_MS);
        assert!((8_000..=10_000).contains(&tiempos::SILENCIO_MS));
        assert_eq!(Inactividad::paso(0), PasoDeInactividad::Preguntar);
        assert_eq!(Inactividad::paso(1), PasoDeInactividad::Preguntar);
        assert_eq!(Inactividad::paso(2), PasoDeInactividad::Despedirse);
        assert_eq!(
            Inactividad::tras_marca(Marca::PideTiempo),
            Some(tiempos::ESPERA_TIEMPO_MS)
        );
        assert_eq!(
            Inactividad::tras_marca(Marca::Cortada),
            Some(tiempos::ESPERA_CORTADA_MS)
        );
        assert_eq!(Inactividad::tras_marca(Marca::Completa), None);
        assert_eq!(Marca::de_signo('◐'), Some(Marca::Cortada));
        assert_eq!(Marca::de_signo('x'), None);
    }

    #[test]
    fn la_latencia_del_turno_para_el_informe() {
        let mut l = LatenciaDelTurno::nueva(1_000);
        l.marcar(Hito::Turno, 1_500);
        l.marcar(Hito::PrimerTrozo, 2_100);
        l.marcar(Hito::PrimerTrozo, 2_900);
        assert!(!l.completa());
        l.marcar(Hito::PrimerAudio, 2_600);
        l.marcar(Hito::Suena, 2_700);
        assert!(l.completa());
        assert_eq!(
            l.texto(),
            "latencia (desde que calló): turno +500 ms · 1.er trozo del modelo +1100 ms · 1.er audio de la voz +1600 ms · suena +1700 ms"
        );
    }
}
