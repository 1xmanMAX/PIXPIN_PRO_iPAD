//! **El microfono de la llamada con IA, lo puro** (`MicroDeLaLlamada.kt`,
//! Android `4a558148` y `c1002fb8`):
//!
//! - [`rms`], [`pico`], [`cruces`], [`db`], [`barra`]: cuanto suena cada trozo
//!   (lo que se ensena en Ajustes › Voz al probar el microfono).
//! - [`VigiaDelSilencio`]: si el microfono da ceros (o casi) cuando el
//!   usuario deberia estar hablando.
//! - [`VadDeEnergia`]: donde empieza y acaba una frase por lo que suena.
//!
//! La escalera de maneras de abrir el microfono de Android
//! (`EscaleraDelMicro`: el de llamadas con y sin cancelador, el de dictar…)
//! no tiene par en Windows: aqui se abre siempre el microfono por defecto con
//! WASAPI, sin efectos. Lo que si se trae es avisar si da silencio digital.

use super::silero;

/// La media cuadratica de muestras de 16 bits (0 a 32768).
pub fn rms(pcm: &[i16]) -> f64 {
    if pcm.is_empty() {
        return 0.0;
    }
    let s: f64 = pcm.iter().map(|&v| f64::from(v) * f64::from(v)).sum();
    (s / pcm.len() as f64).sqrt()
}

/// La muestra mas alta en valor absoluto. 0: silencio digital.
pub fn pico(pcm: &[i16]) -> i32 {
    pcm.iter().map(|&v| i32::from(v).abs()).max().unwrap_or(0)
}

/// **Los cruces por cero**: la parte de las muestras en que la senal cambia
/// de signo (0 a 1). La voz sonora cruza poco (menos de 0,15 a 16 kHz); un
/// soplido, una tos o un roce, mucho mas (0,3 a 0,5).
pub fn cruces(pcm: &[i16]) -> f64 {
    if pcm.len() <= 1 {
        return 0.0;
    }
    let mut c = 0usize;
    let mut antes = pcm[0] >= 0;
    for &v in &pcm[1..] {
        let ahora = v >= 0;
        if ahora != antes {
            c += 1;
        }
        antes = ahora;
    }
    c as f64 / (pcm.len() - 1) as f64
}

/// En decibelios respecto al maximo (0 dB: todo lo que cabe; -96: nada).
pub fn db(rms: f64) -> f64 {
    if rms.is_nan() || rms < 0.5 {
        return -96.0;
    }
    (20.0 * (rms / 32768.0).log10()).clamp(-96.0, 0.0)
}

/// Para la barra: de 0 (-60 dB o menos) a 1 (-6 dB o mas). Un NaN da 0.
pub fn barra(rms: f64) -> f32 {
    let b = ((db(rms) + 60.0) / 54.0).clamp(0.0, 1.0) as f32;
    if b.is_nan() { 0.0 } else { b }
}

/// «-23 dB»
pub fn texto_db(rms: f64) -> String {
    format!("{} dB", db(rms).round() as i64)
}

/// **La barra en letras** para una fila de Ajustes: `celdas` bloques llenos
/// o vacios y los dB («▮▮▮▮▯▯▯▯▯▯ −23 dB»).
pub fn barra_en_letras(rms: f64, celdas: usize) -> String {
    let llenas = (barra(rms) * celdas as f32).round() as usize;
    let mut s: String = (0..celdas)
        .map(|i| if i < llenas { '▮' } else { '▯' })
        .collect();
    s.push(' ');
    s.push_str(&texto_db(rms).replace('-', "−"));
    s
}

/// **Si el microfono esta mudo.** Ceros exactos durante `cero_ms` es que el
/// sistema no da el microfono; casi cero durante `casi_cero_ms` mientras el
/// usuario deberia estar hablando es que algo se come la senal.
#[derive(Debug, Clone)]
pub struct VigiaDelSilencio {
    cero_ms: i64,
    casi_cero_ms: i64,
    en_cero: i64,
    en_casi_cero: i64,
}

impl Default for VigiaDelSilencio {
    fn default() -> Self {
        VigiaDelSilencio::nuevo(VigiaDelSilencio::CERO_MS, VigiaDelSilencio::CASI_CERO_MS)
    }
}

impl VigiaDelSilencio {
    pub const CERO_MS: i64 = 800;
    pub const CASI_CERO_MS: i64 = 1_500;
    /// Por debajo de esto no hay ni el ruido de fondo de un microfono.
    pub const CASI_CERO: f64 = 2.0;

    pub fn nuevo(cero_ms: i64, casi_cero_ms: i64) -> VigiaDelSilencio {
        VigiaDelSilencio {
            cero_ms,
            casi_cero_ms,
            en_cero: 0,
            en_casi_cero: 0,
        }
    }

    pub fn reiniciar(&mut self) {
        self.en_cero = 0;
        self.en_casi_cero = 0;
    }

    /// Un trozo de `ms` con ese `pico` y ese `rms`. `true`: esta mudo (y se
    /// empieza a contar de nuevo).
    pub fn mirar(&mut self, pico: i32, rms: f64, ms: i64, debe_hablar: bool) -> bool {
        if pico == 0 {
            self.en_cero += ms;
        } else {
            self.en_cero = 0;
        }
        if rms >= Self::CASI_CERO {
            self.en_casi_cero = 0;
        } else if debe_hablar {
            self.en_casi_cero += ms;
        }
        if self.en_cero >= self.cero_ms || self.en_casi_cero >= self.casi_cero_ms {
            self.reiniciar();
            return true;
        }
        false
    }
}

/// Por que se dio una frase por acabada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cierre {
    Silencio,
    /// Lo que suena cayo de golpe (el ambiente subio a mitad de frase).
    Caida,
    /// Los 12 s: pase lo que pase, la frase se cierra y se manda.
    Tope,
    /// Seguia sonando algo, pero Silero dijo que no era voz.
    Silero,
}

impl Cierre {
    pub fn rotulo(self) -> &'static str {
        match self {
            Cierre::Silencio => "silencio",
            Cierre::Caida => "bajó de golpe",
            Cierre::Tope => "tope de tiempo",
            Cierre::Silero => "silencio para Silero",
        }
    }
}

/// Lo que dice el detector en cada trama.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventoVad {
    Empieza,
    /// Acabo una frase con `ms_de_voz` de voz y `ms` de largo, por `cierre`.
    Acaba {
        ms_de_voz: i64,
        ms: i64,
        cierre: Cierre,
    },
    /// Sono algo que no era una frase: demasiado corto o un ruido plano.
    Ruido,
}

/// **Donde empieza y acaba una frase, por lo que suena** (un detector de
/// voz por energia; el de Android tras el informe del Galaxy S24):
///
/// - **El suelo se mide siempre**: el percentil 10 de los ultimos 4 s.
/// - **Voz** pasa de [`EMPEZAR`](Self::EMPEZAR) veces el suelo (10 dB) para
///   empezar y de [`SEGUIR`](Self::SEGUIR) (6 dB) para seguir (histeresis).
/// - **Acaba** tras `callado_ms` sin voz, si cae a menos de
///   [`CAIDA`](Self::CAIDA) de lo que sonaba la voz (-18 dB), o a los 12 s.
/// - **Un sonido que no se mueve no es voz**: 2 s casi igual es ruido.
#[derive(Debug, Clone)]
pub struct VadDeEnergia {
    /// El silencio que cierra la frase; se cambia sobre la marcha
    /// (`turnos::FinDeTurno`, Smart Turn).
    pub callado_ms: i64,
    minimo_ms: i64,
    maximo_ms: i64,
    anillo: Vec<f64>,
    puestas: usize,
    donde: usize,
    desde_medir: usize,
    medido: f64,
    orden: Vec<f64>,
    suelo_al_empezar: f64,
    nivel_de_voz: f64,
    candidato: i64,
    voz: i64,
    largo: i64,
    silencio: i64,
    sonaba_algo: bool,
    vetado_en_silencio: bool,
    /// Lo que sono fuerte sin que Silero lo tomara por voz (ms) y lo mas
    /// alto que dio en eso.
    pub vetadas_ms: i64,
    pub maxima_vetada: f32,
    hablando: bool,
}

impl Default for VadDeEnergia {
    fn default() -> Self {
        VadDeEnergia::nuevo(Self::CALLADO_MS, Self::MINIMO_DE_VOZ_MS, Self::MAXIMO_MS)
    }
}

impl VadDeEnergia {
    pub const TRAMA_MS: i64 = 20;
    pub const ARRANQUE_MS: i64 = 60;
    pub const CALLADO_MS: i64 = 700;
    pub const MINIMO_DE_VOZ_MS: i64 = 200;
    /// Lo mas que dura una frase: a los 12 s se cierra y se manda.
    pub const MAXIMO_MS: i64 = 12_000;
    pub const MINIMO: f64 = 150.0;
    pub const EMPEZAR: f64 = 3.2;
    pub const SEGUIR: f64 = 2.0;
    pub const CAIDA: f64 = 0.125;
    pub const VENTANA_MS: i64 = 4_000;
    pub const PERCENTIL: f64 = 0.1;
    const MEDIR_CADA: usize = 5;
    pub const CALENTAR_MS: i64 = 1_000;
    pub const SUBE_HABLANDO: f64 = 2.0;
    pub const PLANO_MS: i64 = 2_000;
    pub const PLANO: f64 = 0.5;
    pub const SUELO_INICIAL: f64 = 50.0;
    pub const SUELO_MINIMO: f64 = 5.0;
    pub const SUELO_MAXIMO: f64 = 4_000.0;

    pub fn nuevo(callado_ms: i64, minimo_ms: i64, maximo_ms: i64) -> VadDeEnergia {
        let n = (Self::VENTANA_MS / Self::TRAMA_MS) as usize;
        VadDeEnergia {
            callado_ms,
            minimo_ms,
            maximo_ms,
            anillo: vec![0.0; n],
            puestas: 0,
            donde: 0,
            desde_medir: 0,
            medido: Self::SUELO_INICIAL,
            orden: vec![0.0; n],
            suelo_al_empezar: Self::SUELO_INICIAL,
            nivel_de_voz: 0.0,
            candidato: 0,
            voz: 0,
            largo: 0,
            silencio: 0,
            sonaba_algo: false,
            vetado_en_silencio: false,
            vetadas_ms: 0,
            maxima_vetada: 0.0,
            hablando: false,
        }
    }

    pub fn hablando(&self) -> bool {
        self.hablando
    }

    /// El silencio que lleva la frase de ahora (0 si no se habla).
    pub fn silencio_ms(&self) -> i64 {
        if self.hablando { self.silencio } else { 0 }
    }

    /// La voz que lleva la frase de ahora (ms).
    pub fn voz_ms(&self) -> i64 {
        self.voz
    }

    /// Lo que lleva la frase de ahora, desde que empezo (ms).
    pub fn largo_ms(&self) -> i64 {
        self.largo
    }

    /// El ruido de fondo de ahora.
    pub fn ruido(&self) -> f64 {
        if self.hablando {
            self.medido.min(self.suelo_al_empezar * Self::SUBE_HABLANDO)
        } else {
            self.medido
        }
    }

    /// A partir de cuanto se empieza a considerar voz ahora mismo.
    pub fn umbral(&self) -> f64 {
        Self::MINIMO.max(self.ruido() * Self::EMPEZAR)
    }

    fn umbral_de_seguir(&self) -> f64 {
        (Self::MINIMO * Self::SEGUIR / Self::EMPEZAR).max(self.ruido() * Self::SEGUIR)
    }

    /// **Una vuelta nueva**: la frase a medias se tira; el suelo se queda.
    pub fn reiniciar(&mut self) {
        self.hablando = false;
        self.candidato = 0;
        self.voz = 0;
        self.largo = 0;
        self.silencio = 0;
        self.nivel_de_voz = 0.0;
        self.sonaba_algo = false;
        self.vetado_en_silencio = false;
    }

    /// **La frase ya empezo** (la vio empezar el detector de interrupcion
    /// mientras hablaba la IA), con `ms_de_voz` oidos a `nivel`.
    pub fn forzar_inicio(&mut self, ms_de_voz: i64, nivel: f64) {
        self.reiniciar();
        self.suelo_al_empezar = self.medido;
        self.hablando = true;
        self.voz = (ms_de_voz / Self::TRAMA_MS * Self::TRAMA_MS).max(Self::ARRANQUE_MS);
        self.largo = self.voz;
        self.nivel_de_voz = nivel;
    }

    fn percentil(&mut self, p: f64, cuantas: usize) -> f64 {
        let n = cuantas.min(self.puestas);
        if n == 0 {
            return Self::SUELO_INICIAL;
        }
        let len = self.anillo.len();
        for k in 0..n {
            self.orden[k] = self.anillo[(self.donde + 2 * len - 1 - k) % len];
        }
        self.orden[..n].sort_by(f64::total_cmp);
        self.orden[((n - 1) as f64 * p) as usize]
    }

    fn apuntar(&mut self, rms: f64) {
        let len = self.anillo.len();
        self.anillo[self.donde] = rms;
        self.donde = (self.donde + 1) % len;
        if self.puestas < len {
            self.puestas += 1;
        }
        self.desde_medir += 1;
        if self.desde_medir >= Self::MEDIR_CADA || self.puestas <= Self::MEDIR_CADA {
            self.desde_medir = 0;
            if self.puestas as i64 * Self::TRAMA_MS >= Self::CALENTAR_MS / 2 {
                self.medido = self
                    .percentil(Self::PERCENTIL, len)
                    .clamp(Self::SUELO_MINIMO, Self::SUELO_MAXIMO);
            }
        }
    }

    /// **Solo para el suelo** (mientras habla la IA y no se escucha).
    pub fn solo_suelo(&mut self, rms: f64) {
        self.apuntar(rms);
    }

    /// Una trama de `ms` que suena `rms`. `silero`: la probabilidad de voz
    /// de Silero en esta trama (`None`: decide solo lo que suena).
    pub fn meter(&mut self, rms: f64, ms: i64, silero: Option<f32>) -> Option<EventoVad> {
        self.apuntar(rms);
        if !self.hablando {
            if (self.puestas as i64) * Self::TRAMA_MS < Self::CALENTAR_MS {
                return None;
            }
            let es_voz = silero.is_none_or(|p| p >= silero::EMPEZAR);
            let umbral = self.umbral();
            if rms >= umbral && !es_voz {
                self.vetadas_ms += ms;
                if let Some(p) = silero
                    && p > self.maxima_vetada
                {
                    self.maxima_vetada = p;
                }
            }
            if rms >= umbral && es_voz {
                self.candidato += ms;
                if self.candidato >= Self::ARRANQUE_MS {
                    self.suelo_al_empezar = self.medido;
                    self.hablando = true;
                    self.voz = self.candidato;
                    self.largo = self.candidato;
                    self.silencio = 0;
                    self.candidato = 0;
                    self.nivel_de_voz = rms;
                    self.sonaba_algo = false;
                    self.vetado_en_silencio = false;
                    if silero.is_some() {
                        self.vetadas_ms = 0;
                        self.maxima_vetada = 0.0;
                    }
                    return Some(EventoVad::Empieza);
                }
            } else {
                self.candidato = 0;
            }
            return None;
        }
        self.largo += ms;
        self.nivel_de_voz = (self.nivel_de_voz * 0.995).max(rms);
        let sobre_el_suelo = rms >= self.umbral_de_seguir();
        let es_voz = silero.is_none_or(|p| p >= silero::SEGUIR);
        if sobre_el_suelo && rms >= self.nivel_de_voz * Self::CAIDA && es_voz {
            self.voz += ms;
            self.silencio = 0;
            self.sonaba_algo = false;
            self.vetado_en_silencio = false;
        } else {
            self.silencio += ms;
            if sobre_el_suelo {
                if es_voz {
                    self.sonaba_algo = true;
                } else {
                    self.vetado_en_silencio = true;
                }
            }
        }
        // Un sonido que no se mueve no es voz: es el ambiente, que ha subido.
        if self.largo >= Self::PLANO_MS
            && self.largo % (Self::MEDIR_CADA as i64 * Self::TRAMA_MS) == 0
        {
            let tramas = (Self::PLANO_MS / Self::TRAMA_MS) as usize;
            // Solo si eso plano suena: 2 s de silencio tambien son planos.
            let bajo = self.percentil(0.1, tramas);
            let alto = self.percentil(0.9, tramas);
            if bajo >= self.umbral_de_seguir() && bajo >= Self::PLANO * alto {
                self.medido = self
                    .percentil(Self::PERCENTIL, tramas)
                    .clamp(Self::SUELO_MINIMO, Self::SUELO_MAXIMO);
                self.reiniciar();
                return Some(EventoVad::Ruido);
            }
        }
        let tope = self.largo >= self.maximo_ms;
        if self.silencio >= self.callado_ms || tope {
            let cierre = if self.silencio < self.callado_ms {
                Cierre::Tope
            } else if self.sonaba_algo {
                Cierre::Caida
            } else if self.vetado_en_silencio {
                Cierre::Silero
            } else {
                Cierre::Silencio
            };
            let e = if self.voz >= self.minimo_ms {
                EventoVad::Acaba {
                    ms_de_voz: self.voz,
                    ms: self.largo,
                    cierre,
                }
            } else {
                EventoVad::Ruido
            };
            self.reiniciar();
            return Some(e);
        }
        None
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `MicroDeLaLlamadaTest.kt`.
    use super::*;

    #[test]
    fn el_nivel() {
        assert_eq!(rms(&[0; 160]), 0.0);
        assert_eq!(pico(&[0; 160]), 0);
        let cuadrada: Vec<i16> = (0..160)
            .map(|i| if i % 2 == 0 { 1000 } else { -1000 })
            .collect();
        assert!((rms(&cuadrada) - 1000.0).abs() < 0.001);
        assert_eq!(pico(&cuadrada), 1000);
        assert_eq!(db(0.0), -96.0);
        assert!(db(32768.0).abs() < 0.001);
        assert!((db(1000.0) + 30.3).abs() < 0.1);
        assert_eq!(barra(0.0), 0.0);
        assert_eq!(barra(30_000.0), 1.0);
        assert!((0.5..=0.6).contains(&barra(1000.0)));
        assert_eq!(texto_db(1000.0), "-30 dB");
        // Un NaN no tumba la barra (Android 050af268).
        assert_eq!(barra(f64::NAN), 0.0);
        assert_eq!(barra_en_letras(1000.0, 10), "▮▮▮▮▮▯▯▯▯▯ −30 dB");
    }

    #[test]
    fn ceros_exactos_es_que_no_nos_dan_el_microfono() {
        let mut v = VigiaDelSilencio::default();
        for _ in 0..7 {
            assert!(!v.mirar(0, 0.0, 100, false));
        }
        assert!(v.mirar(0, 0.0, 100, false));
        assert!(!v.mirar(0, 0.0, 100, false));
    }

    #[test]
    fn casi_cero_solo_cuenta_mientras_el_usuario_deberia_hablar() {
        let mut v = VigiaDelSilencio::default();
        for _ in 0..50 {
            assert!(!v.mirar(2, 1.0, 100, false));
        }
        for _ in 0..14 {
            assert!(!v.mirar(2, 1.0, 100, true));
        }
        assert!(v.mirar(2, 1.0, 100, true));
    }

    #[test]
    fn una_habitacion_callada_no_es_un_microfono_mudo() {
        let mut v = VigiaDelSilencio::default();
        for _ in 0..600 {
            assert!(!v.mirar(30, 12.0, 100, true));
        }
        for _ in 0..10 {
            v.mirar(1, 0.5, 100, true);
        }
        assert!(!v.mirar(400, 150.0, 100, true));
        for _ in 0..14 {
            assert!(!v.mirar(1, 0.5, 100, true));
        }
        assert!(v.mirar(1, 0.5, 100, true));
    }

    /// Audio de mentira, siempre el mismo (las pruebas no dependen de la
    /// suerte): ambiente que cambia de trama a trama y voz con silabas.
    pub(crate) struct Azar(u64);

    impl Azar {
        pub(crate) fn nuevo() -> Azar {
            Azar(12345)
        }
        pub(crate) fn suerte(&mut self) -> f64 {
            self.0 = self
                .0
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((self.0 >> 33) % 10_000) as f64 / 10_000.0
        }
    }

    fn ambiente(v: &mut VadDeEnergia, a: &mut Azar, r: (f64, f64), ms: i64) -> Vec<EventoVad> {
        (0..ms / VadDeEnergia::TRAMA_MS)
            .filter_map(|_| {
                let x = r.0 + (r.1 - r.0) * a.suerte();
                v.meter(x, VadDeEnergia::TRAMA_MS, None)
            })
            .collect()
    }

    fn habla(
        v: &mut VadDeEnergia,
        a: &mut Azar,
        r: (f64, f64),
        pico: f64,
        ms: i64,
    ) -> Vec<EventoVad> {
        (0..ms / VadDeEnergia::TRAMA_MS)
            .filter_map(|k| {
                let t = k * 20;
                let fondo = r.0 + (r.1 - r.0) * a.suerte();
                let hueco = t % 1_000 >= 860;
                let x = if hueco {
                    fondo
                } else {
                    fondo
                        + pico
                            * (0.15 + 0.85 * (std::f64::consts::PI * t as f64 / 160.0).sin().abs())
                            * (0.8 + 0.2 * a.suerte())
                };
                v.meter(x, VadDeEnergia::TRAMA_MS, None)
            })
            .collect()
    }

    fn acabadas(e: &[EventoVad]) -> Vec<(i64, i64, Cierre)> {
        e.iter()
            .filter_map(|x| match *x {
                EventoVad::Acaba {
                    ms_de_voz,
                    ms,
                    cierre,
                } => Some((ms_de_voz, ms, cierre)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn en_una_habitacion_callada_una_frase_empieza_con_la_voz_y_acaba_tras_el_silencio() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        let callada = (15.0, 40.0);
        assert!(ambiente(&mut v, &mut a, callada, 2_000).is_empty());
        assert!(!v.hablando());
        assert_eq!(
            habla(&mut v, &mut a, callada, 2_000.0, 2_500),
            [EventoVad::Empieza]
        );
        assert!(v.hablando());
        assert!(ambiente(&mut v, &mut a, callada, 400).is_empty());
        assert!(habla(&mut v, &mut a, callada, 2_000.0, 800).is_empty());
        let fin = acabadas(&ambiente(&mut v, &mut a, callada, 800));
        assert_eq!(fin.len(), 1);
        let (voz, largo, cierre) = fin[0];
        assert_eq!(cierre, Cierre::Silencio);
        assert!((2_600..=3_400).contains(&voz), "voz {voz}");
        assert!((4_300..=4_500).contains(&largo), "largo {largo}");
        assert!(!v.hablando());
        assert!(v.ruido() < 60.0, "suelo {}", v.ruido());
    }

    #[test]
    fn el_informe_del_galaxy_s24_con_el_ambiente_alto_la_frase_se_cierra() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        let amb = (220.0, 360.0);
        for _ in 0..600 {
            let x = 220.0 + 140.0 * a.suerte();
            v.solo_suelo(x);
        }
        assert!((200.0..=300.0).contains(&v.ruido()), "suelo {}", v.ruido());
        assert!(v.umbral() > 600.0);
        assert!(ambiente(&mut v, &mut a, amb, 3_000).is_empty());
        let mut e = habla(&mut v, &mut a, amb, 1_800.0, 4_000);
        e.extend(ambiente(&mut v, &mut a, amb, 1_000));
        assert_eq!(e[0], EventoVad::Empieza);
        let fin = acabadas(&e);
        assert_eq!(fin.len(), 1);
        assert_eq!(fin[0].2, Cierre::Silencio);
        assert!((2_800..=4_200).contains(&fin[0].0), "voz {}", fin[0].0);
        assert!(acabadas(&ambiente(&mut v, &mut a, amb, 20_000)).is_empty());
    }

    #[test]
    fn si_el_microfono_se_abre_ya_con_ruido_el_suelo_se_mide_antes() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        let e = ambiente(&mut v, &mut a, (250.0, 400.0), 6_000);
        assert!(acabadas(&e).is_empty(), "{e:?}");
        assert!(!v.hablando());
        assert!(v.ruido() > 200.0);
    }

    #[test]
    fn en_la_calle_con_ruido_que_sube_y_baja_se_sigue_distinguiendo_la_frase() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        let calle = (250.0, 700.0);
        ambiente(&mut v, &mut a, calle, 5_000);
        let mut e = habla(&mut v, &mut a, calle, 5_000.0, 3_000);
        e.extend(ambiente(&mut v, &mut a, calle, 1_200));
        let fin = acabadas(&e);
        assert_eq!(fin.len(), 1);
        assert!((2_000..=3_300).contains(&fin[0].0), "voz {}", fin[0].0);
        let luego = ambiente(&mut v, &mut a, calle, 60_000);
        assert!(acabadas(&luego).iter().all(|x| x.0 < 1_000));
    }

    #[test]
    fn la_voz_floja_lejos_del_microfono_tambien_cuenta() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        let sala = (30.0, 70.0);
        ambiente(&mut v, &mut a, sala, 3_000);
        let mut e = habla(&mut v, &mut a, sala, 600.0, 2_500);
        e.extend(ambiente(&mut v, &mut a, sala, 1_000));
        let lejos = acabadas(&e);
        assert_eq!(lejos.len(), 1);
        assert!((1_500..=2_700).contains(&lejos[0].0), "voz {}", lejos[0].0);
        let mut e = habla(&mut v, &mut a, sala, 6_000.0, 2_500);
        e.extend(ambiente(&mut v, &mut a, sala, 1_000));
        let cerca = acabadas(&e);
        assert_eq!(cerca.len(), 1);
        assert!((1_800..=2_700).contains(&cerca[0].0), "voz {}", cerca[0].0);
    }

    #[test]
    fn quien_no_para_de_hablar_se_corta_a_los_12_segundos() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        let sala = (20.0, 50.0);
        ambiente(&mut v, &mut a, sala, 2_000);
        let e = habla(&mut v, &mut a, sala, 3_000.0, 30_000);
        let cierres = acabadas(&e);
        assert_eq!(
            cierres.iter().map(|c| c.2).collect::<Vec<_>>(),
            [Cierre::Tope, Cierre::Tope]
        );
        assert!(cierres.iter().all(|c| c.1 == VadDeEnergia::MAXIMO_MS));
        assert_eq!(VadDeEnergia::MAXIMO_MS, 12_000);
        assert!(v.hablando());
    }

    #[test]
    fn si_el_ambiente_sube_a_mitad_de_frase_la_cierra_la_caida() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        ambiente(&mut v, &mut a, (20.0, 40.0), 2_000);
        let mut e = habla(&mut v, &mut a, (20.0, 40.0), 8_000.0, 2_000);
        e.extend(ambiente(&mut v, &mut a, (150.0, 600.0), 900));
        let fin = acabadas(&e);
        assert_eq!(fin.len(), 1);
        assert_eq!(fin[0].2, Cierre::Caida);
        assert!((1_500..=2_200).contains(&fin[0].0), "voz {}", fin[0].0);
    }

    #[test]
    fn un_ruido_que_no_se_mueve_no_es_una_frase() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        ambiente(&mut v, &mut a, (20.0, 40.0), 3_000);
        let e = ambiente(&mut v, &mut a, (900.0, 1_100.0), 6_000);
        assert_eq!(&e[..2], [EventoVad::Empieza, EventoVad::Ruido]);
        assert!(acabadas(&e).is_empty());
        assert!(!v.hablando());
        assert!(v.ruido() > 800.0, "suelo {}", v.ruido());
        let mut e = habla(&mut v, &mut a, (900.0, 1_100.0), 9_000.0, 2_000);
        e.extend(ambiente(&mut v, &mut a, (900.0, 1_100.0), 1_000));
        let fin = acabadas(&e);
        assert_eq!(fin.len(), 1);
        assert!(fin[0].0 >= 1_200);
    }

    #[test]
    fn un_golpe_no_es_una_frase() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        ambiente(&mut v, &mut a, (20.0, 40.0), 2_000);
        let mut e = ambiente(&mut v, &mut a, (5_000.0, 5_200.0), 100);
        e.extend(ambiente(&mut v, &mut a, (20.0, 40.0), 800));
        assert_eq!(e, [EventoVad::Empieza, EventoVad::Ruido]);
        assert_eq!(v.meter(5_000.0, 20, None), None);
        assert_eq!(v.meter(30.0, 20, None), None);
        assert!(!v.hablando());
    }

    #[test]
    fn una_vuelta_nueva_tira_la_frase_a_medias_pero_no_el_ambiente() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        ambiente(&mut v, &mut a, (250.0, 350.0), 4_000);
        let suelo = v.ruido();
        habla(&mut v, &mut a, (250.0, 350.0), 3_000.0, 500);
        assert!(v.hablando());
        v.reiniciar();
        assert!(!v.hablando());
        assert!(v.ruido() > suelo * 0.7);
        assert!(v.umbral() > 600.0);
    }

    #[test]
    fn con_silero_un_golpe_fuerte_que_no_es_voz_no_empieza_frase() {
        let (mut v, mut a) = (VadDeEnergia::default(), Azar::nuevo());
        ambiente(&mut v, &mut a, (20.0, 40.0), 2_000);
        for _ in 0..20 {
            assert_eq!(v.meter(5_000.0, 20, Some(0.1)), None);
        }
        assert!(!v.hablando());
        assert_eq!(v.vetadas_ms, 400);
        // Con voz para Silero, si.
        let mut empezo = false;
        for _ in 0..5 {
            empezo |= v.meter(5_000.0, 20, Some(0.9)) == Some(EventoVad::Empieza);
        }
        assert!(empezo);
    }
}
