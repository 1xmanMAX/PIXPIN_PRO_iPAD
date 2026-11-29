//! **Quitar del microfono la voz de la IA, con lo que de verdad esta
//! sonando** (Android `45d9962e`, `asistente/CanceladorDeEco.kt`; el dueno:
//! «el agente a veces oye su propia voz por el altavoz y se contesta a si
//! mismo»).
//!
//! Tres capas, de abajo arriba, como en Android:
//!
//! 1. **La del sistema**: en el PC, la voz va por la salida de las
//!    comunicaciones (`pindesk_audio::Rol::Comunicaciones`), que es la que
//!    Windows y el driver tratan como llamada.
//! 2. **Esta** ([`EcoEnElMicro`]): el cancelador en el propio oido, a
//!    16 kHz, con el audio que suena de verdad (el PCM de la frase que se esta
//!    reproduciendo, [`super::interrumpir::ReferenciaDeLaVoz::con_pcm`],
//!    reanclado a la posicion del reproductor). Desde Android `63e74e77`, **el
//!    propio de `librerias/eco-de-voz`** (filtro por bloques en frecuencia,
//!    el retardo medido solo, supresor del eco residual y la voz cercana para
//!    la interrupcion, [`super::voz_tras_el_eco`]); de reserva, el NLMS de
//!    antes ([`CanceladorDeEco`], con su retraso medido, [`RetrasoDelEco`]).
//!    Lo que suena se resta antes de que lo oigan el detector de la
//!    interrupcion, Silero y el reconocedor; con la voz del usuario a la vez
//!    (habla doble) el filtro no se estropea: no se come su voz.
//! 3. **Las de siempre**: el detector de la interrupcion
//!    ([`super::interrumpir`]) y, al final, el texto ([`super::filtro_de_eco`]).
//!
//! **Por que no el AEC de WASAPI.** Windows tiene un cancelador (el «Voice
//! Capture DSP», `CLSID_CWMAudioAEC`, y el efecto AEC de Windows 11 en la
//! categoria de comunicaciones), pero el DSP quiere ser el que abre a la vez
//! la captura y la reproduccion (con su propio formato y su bucle COM), y el
//! efecto depende del driver: en muchos portatiles no esta y no hay forma de
//! saberlo desde la app. La voz de la llamada ya sale como un fichero por
//! `pindesk_audio::Salida` y el microfono entra por `pindesk_audio::Grabadora`:
//! se tiene el PCM exacto de lo que suena, que es justo lo que un NLMS
//! necesita, y asi se prueba en Linux con senales de mentira (las pruebas de
//! Android, `CanceladorDeEcoTest`).

use std::sync::Arc;

use super::interrumpir::ReferenciaDeLaVoz;

/// **El filtro adaptativo** (NLMS normalizado por la energia de la
/// referencia, con el detector de habla doble de Geigel).
pub struct CanceladorDeEco {
    largo: usize,
    paso: f32,
    w: Vec<f32>,
    /// Lo ultimo de la referencia (anillo duplicado: se lee seguido).
    x: Vec<f32>,
    p: usize,
    /// La energia de lo que hay en `x` (para normalizar sin recorrerlo).
    energia: f64,
    /// Lo mas fuerte de la referencia en los ultimos bloques.
    picos: std::collections::VecDeque<f32>,
    parada: u32,
    entra: f64,
    sale: f64,
    /// Bloques con su voz en que se aprendio: hasta [`Self::APRENDIENDO`],
    /// el acople visto aun no vale.
    aprendidos: u32,
    doble: bool,
}

impl Default for CanceladorDeEco {
    fn default() -> Self {
        Self::nuevo(Self::LARGO, Self::PASO)
    }
}

impl CanceladorDeEco {
    /// 512 muestras a 16 kHz: 32 ms de cola de eco tras el retraso, que se
    /// mide aparte.
    pub const LARGO: usize = 512;
    /// El paso del NLMS (0–1): mas, aprende antes y se mueve mas.
    pub const PASO: f32 = 0.4;
    const DELTA: f64 = 1e-4;
    const ENERGIA_MINIMA: f64 = 1e-5;
    /// Geigel: el microfono mas de esto sobre lo que sonaba (por el acople
    /// visto) es habla doble.
    const GEIGEL: f32 = 2.0;
    const PICOS: usize = 4;
    const APRENDIENDO: u32 = 15;
    /// Bloques (de 100 ms) que se deja de aprender tras ver habla doble.
    const PARADA_BLOQUES: u32 = 3;
    /// Por debajo de esto (muestras de 16 bits) no se mira la habla doble.
    const SUELO: f32 = 300.0;

    pub fn nuevo(largo: usize, paso: f32) -> CanceladorDeEco {
        let largo = largo.max(1);
        CanceladorDeEco {
            largo,
            paso,
            w: vec![0.0; largo],
            x: vec![0.0; largo * 2],
            p: 0,
            energia: 0.0,
            picos: Default::default(),
            parada: 0,
            entra: 0.0,
            sale: 0.0,
            aprendidos: 0,
            doble: false,
        }
    }

    /// Si en el ultimo bloque se dejo de aprender por habla doble.
    pub fn doble_habla(&self) -> bool {
        self.doble
    }

    /// Cuanto eco se quito (dB), de lo ultimo; 0 sin medir.
    pub fn atenuacion_db(&self) -> f64 {
        if self.sale <= 0.0 || self.entra <= 0.0 {
            0.0
        } else {
            10.0 * (self.entra / self.sale).log10()
        }
    }

    /// **Limpia** `mic` con la referencia `referencia` (las mismas muestras,
    /// ya alineadas). Devuelve otro vector del largo de `mic`.
    pub fn limpiar(&mut self, mic: &[i16], referencia: &[i16]) -> Vec<i16> {
        let n = mic.len().min(referencia.len());
        let mut salida = mic.to_vec();
        // Geigel: el microfono mucho mas fuerte que lo que sonaba es el
        // usuario hablando encima.
        let mut pico_ref = 0f32;
        let mut pico_mic = 0f32;
        for k in 0..n {
            pico_ref = pico_ref.max(f32::from(referencia[k]).abs());
            pico_mic = pico_mic.max(f32::from(mic[k]).abs());
        }
        self.picos.push_back(pico_ref);
        while self.picos.len() > Self::PICOS {
            self.picos.pop_front();
        }
        let ref_max = self.picos.iter().copied().fold(0f32, f32::max);
        if pico_mic > Self::GEIGEL * ref_max * self.acople_visto() && pico_mic > Self::SUELO {
            self.parada = Self::PARADA_BLOQUES;
        }
        self.doble = self.parada > 0;
        self.parada = self.parada.saturating_sub(1);
        let (mut e1, mut e2) = (0f64, 0f64);
        let largo = self.largo;
        for k in 0..n {
            let r = f32::from(referencia[k]) / 32_768.0;
            // Entra la muestra nueva de la referencia.
            let vieja = self.x[self.p];
            self.energia += f64::from(r * r - vieja * vieja);
            if self.energia < 0.0 {
                self.energia = 0.0;
            }
            self.x[self.p] = r;
            self.x[self.p + largo] = r;
            // y = w · x (de la mas nueva a la mas vieja).
            let base = self.p + largo;
            let ventana = &self.x[base + 1 - largo..=base];
            let y: f32 = self
                .w
                .iter()
                .zip(ventana.iter().rev())
                .map(|(a, b)| a * b)
                .sum();
            let d = f32::from(mic[k]) / 32_768.0;
            let e = d - y;
            if !self.doble && self.energia > Self::ENERGIA_MINIMA {
                let g = (f64::from(self.paso * e) / (self.energia + Self::DELTA)) as f32;
                for (wi, xi) in self.w.iter_mut().zip(ventana.iter().rev()) {
                    *wi += g * xi;
                }
            }
            self.p = (self.p + 1) % largo;
            e1 += f64::from(d * d);
            e2 += f64::from(e * e);
            salida[k] = (e * 32_768.0).clamp(-32_768.0, 32_767.0) as i16;
        }
        if !self.doble && pico_ref > Self::SUELO {
            self.entra = self.entra * 0.9 + e1;
            self.sale = self.sale * 0.9 + e2;
            self.aprendidos += 1;
        }
        salida
    }

    /// Lo que se ve que pasa de la referencia al microfono (de lo aprendido):
    /// para el detector de habla doble.
    fn acople_visto(&self) -> f32 {
        let s: f64 = self.w.iter().map(|v| f64::from(v * v)).sum();
        // Mientras aprende, se supone un acople alto: mejor no ver habla
        // doble en su propio eco que dejar de aprender.
        let minimo = if self.aprendidos < Self::APRENDIENDO {
            0.5
        } else {
            0.1
        };
        (s.sqrt() as f32).clamp(minimo, 2.0)
    }

    /// Olvida lo aprendido (otro altavoz, otro sitio).
    pub fn reiniciar(&mut self) {
        *self = Self::nuevo(self.largo, self.paso);
    }
}

/// **El retraso del eco**: cuanto tarda lo que suena en llegar al microfono
/// (la salida, el aire, la entrada), por la correlacion de las energias de
/// 10 ms de lo que suena y de lo que oye el microfono en las ultimas
/// [`RetrasoDelEco::VENTANA`] tramas. `None` hasta que hay bastante.
pub struct RetrasoDelEco {
    max_tramas: usize,
    referencia: Vec<f32>,
    micro: Vec<f32>,
    n: usize,
    cuenta: usize,
    retraso_ms: Option<i64>,
}

impl Default for RetrasoDelEco {
    fn default() -> Self {
        Self::nuevo(Self::MAXIMO_MS)
    }
}

impl RetrasoDelEco {
    pub const TRAMA_MS: i64 = 10;
    pub const MAXIMO_MS: i64 = 400;
    /// Las tramas con que se compara (2 s).
    pub const VENTANA: usize = 200;
    const CADA: usize = 50;
    const CORRELACION_MINIMA: f64 = 0.5;

    pub fn nuevo(maximo_ms: i64) -> RetrasoDelEco {
        let max_tramas = (maximo_ms / Self::TRAMA_MS).max(0) as usize;
        RetrasoDelEco {
            max_tramas,
            referencia: vec![0.0; Self::VENTANA + max_tramas],
            micro: vec![0.0; Self::VENTANA + max_tramas],
            n: 0,
            cuenta: 0,
            retraso_ms: None,
        }
    }

    /// El retraso medido, o `None`.
    pub fn retraso_ms(&self) -> Option<i64> {
        self.retraso_ms
    }

    /// Una trama de 10 ms: lo que sonaba (`energia_ref`) y lo que oyo el
    /// microfono (`energia_mic`) a la vez.
    pub fn trama(&mut self, energia_ref: f32, energia_mic: f32) {
        let total = self.referencia.len();
        let i = self.n % total;
        self.referencia[i] = energia_ref;
        self.micro[i] = energia_mic;
        self.n += 1;
        self.cuenta += 1;
        if self.cuenta >= Self::CADA && self.n >= total {
            self.cuenta = 0;
            self.estimar();
        }
    }

    fn estimar(&mut self) {
        let total = self.referencia.len();
        let mut mejor = -1.0f64;
        let mut cual: Option<usize> = None;
        for d in 0..=self.max_tramas {
            let (mut s, mut sr, mut sm) = (0f64, 0f64, 0f64);
            for k in 0..Self::VENTANA {
                let im = (self.n + total * 4 - 1 - k) % total;
                let ir = (self.n + total * 4 - 1 - k - d) % total;
                let (r, m) = (f64::from(self.referencia[ir]), f64::from(self.micro[im]));
                s += r * m;
                sr += r * r;
                sm += m * m;
            }
            if sr <= 0.0 || sm <= 0.0 {
                continue;
            }
            let c = s / (sr * sm).sqrt();
            if c > mejor {
                mejor = c;
                cual = Some(d);
            }
        }
        if let Some(d) = cual
            && mejor >= Self::CORRELACION_MINIMA
        {
            self.retraso_ms = Some(d as i64 * Self::TRAMA_MS);
        }
    }
}

/// **Como va el cancelador propio**: lo que dicen sus
/// [`eco_de_voz::Estadisticas`], con lo que hace falta para decidir.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EstadoDelEco(pub eco_de_voz::Estadisticas);

impl EstadoDelEco {
    /// La atenuacion total (dB) con la que uno ya se fia.
    pub const ERLE_DE_FIAR: f32 = 18.0;
    /// Y el filtro lineal solo, al menos esto: si no, el supresor tapa un
    /// filtro que no modela el eco (y la voz cercana engana).
    pub const ERLE_LINEAL_DE_FIAR: f32 = 12.0;

    /// **Si ya se puede uno fiar de el**: el eco bajando al menos
    /// [`Self::ERLE_DE_FIAR`] dB (y el lineal [`Self::ERLE_LINEAL_DE_FIAR`]),
    /// tras un segundo de audio. Hasta entonces, la interrupcion sigue con lo
    /// de siempre (mas prudente).
    pub fn de_fiar(&self) -> bool {
        let e = &self.0;
        e.erle_total_db >= Self::ERLE_DE_FIAR
            && e.erle_db >= Self::ERLE_LINEAL_DE_FIAR
            && e.bloques > 125
    }

    /// «ERLE 31 dB (lineal 27) · retardo 88 ms · fuga 0.0010 · voz 0.02 ·
    /// residual −62 dBFS · ruido −70 dBFS», para el registro.
    pub fn texto(&self) -> String {
        let e = &self.0;
        format!(
            "ERLE {:.0} dB (lineal {:.0}) · retardo {:.0} ms{} · fuga {:.4} · voz {:.2}{} · residual {:.0} dBFS · ruido {:.0} dBFS",
            e.erle_total_db,
            e.erle_db,
            e.retardo_ms,
            if e.retardo_medido { "" } else { " (sin medir)" },
            e.fuga,
            e.voz_cercana,
            if e.doble_habla { " (los dos)" } else { "" },
            e.eco_residual_dbfs,
            e.ruido_dbfs
        )
    }
}

/// **El ultimo retardo medido** (ms) por salida (altavoz o cascos), para que
/// la siguiente sesion empiece con el: el del aparato no cambia de una
/// conversacion a otra, y medirlo de nuevo cuesta un segundo de eco.
static RETARDOS: std::sync::Mutex<[Option<u32>; 2]> = std::sync::Mutex::new([None, None]);

fn retardo_recordado(cascos: bool) -> Option<u32> {
    RETARDOS.lock().ok().and_then(|r| r[usize::from(cascos)])
}

fn recordar_retardo(cascos: bool, ms: u32) {
    if let Ok(mut r) = RETARDOS.lock() {
        r[usize::from(cascos)] = Some(ms);
    }
}

/// **El cancelador puesto en el oido** (lo usa la oreja antes de todo lo
/// demas, [`super::oido::Oreja::con_eco`]), con la referencia de lo que
/// suena:
///
/// - **Con el cancelador propio** (Android `63e74e77`, `librerias/eco-de-voz`:
///   filtro por bloques en frecuencia, retardo medido solo, supresor del eco
///   residual): cada trozo del microfono va con lo que sonaba en ese mismo
///   rato, adelantado [`Self::ADELANTO_MS`] para que el eco nunca llegue antes
///   que su referencia; el retardo que falta (la salida, el aire, la
///   entrada) lo mide el. Sin nada sonando se le da silencio (la cola del
///   eco sigue en su filtro). Como va queda en [`Self::estado`].
/// - **Sin el** ([`Self::nuevo_nlms`]): como antes, mide el retraso
///   ([`RetrasoDelEco`]) y resta con el NLMS ([`CanceladorDeEco`]). Sin PCM
///   de lo que suena o sin nada sonando, el audio pasa tal cual.
pub struct EcoEnElMicro {
    referencia: Arc<ReferenciaDeLaVoz>,
    hz: u32,
    retraso: RetrasoDelEco,
    cancelador: CanceladorDeEco,
    propio: Option<eco_de_voz::Cancelador>,
    cascos: bool,
    estado: Option<EstadoDelEco>,
    desde_estado: i64,
    /// Cuando sono por ultima vez algo sin su PCM (no se pudo cancelar).
    sin_pcm_en: i64,
}

impl EcoEnElMicro {
    /// Lo que se adelanta la referencia sobre la hora del trozo: el trozo
    /// del microfono se lee algo despues de grabarse (y la hora de lo que
    /// suena puede ir algo desviada); asi el eco siempre llega despues de su
    /// referencia (lo causal), y el cancelador mide el resto.
    pub const ADELANTO_MS: i64 = 60;
    /// Cada cuanto se le pregunta como va.
    pub const ESTADO_CADA_MS: i64 = 100;
    /// Lo que deja de ser de fiar tras sonar algo sin su PCM.
    pub const SIN_PCM_MS: i64 = 1_500;
    /// El retardo con que se empieza si no hay uno recordado: lo que suele
    /// tardar la entrada del microfono.
    pub const RETARDO_INICIAL_MS: u32 = 40;

    /// **Con el cancelador propio** (por el altavoz). Si no se puede abrir
    /// (otra frecuencia que 16 kHz), el NLMS de antes.
    pub fn nuevo(referencia: Arc<ReferenciaDeLaVoz>, hz: u32) -> EcoEnElMicro {
        Self::con_salida(referencia, hz, false)
    }

    /// Igual, sabiendo si la voz sale por cascos: sin supresor del residual
    /// (apenas hay eco, y asi nunca toca la voz) y con el retardo recordado
    /// de esa salida.
    pub fn con_salida(referencia: Arc<ReferenciaDeLaVoz>, hz: u32, cascos: bool) -> EcoEnElMicro {
        let mut e = Self::nuevo_nlms(referencia, hz);
        e.cascos = cascos;
        e.propio = eco_de_voz::Cancelador::nuevo(eco_de_voz::Config {
            hercios: hz,
            retardo_inicial_ms: retardo_recordado(cascos).unwrap_or(Self::RETARDO_INICIAL_MS),
            supresion: if cascos {
                eco_de_voz::Supresion::Ninguna
            } else {
                eco_de_voz::Supresion::Suave
            },
            // **Sin quitar el ruido** de lo que va al reconocedor: el filtro
            // de Wiener cambia el timbre y los reconocedores estan entrenados
            // con ruido de verdad. Se sigue midiendo (para la voz cercana).
            ruido: false,
            agc: false,
            ..eco_de_voz::Config::default()
        })
        .map_err(|e| tracing::info!(%e, "eco: sin el cancelador propio, el NLMS"))
        .ok();
        e
    }

    /// **Con el NLMS de antes** (sin el cancelador propio).
    pub fn nuevo_nlms(referencia: Arc<ReferenciaDeLaVoz>, hz: u32) -> EcoEnElMicro {
        EcoEnElMicro {
            referencia,
            hz: hz.max(1),
            retraso: RetrasoDelEco::default(),
            cancelador: CanceladorDeEco::default(),
            propio: None,
            cascos: false,
            estado: None,
            desde_estado: i64::MIN / 2,
            sin_pcm_en: i64::MIN / 2,
        }
    }

    /// Si limpia con el cancelador propio.
    pub fn con_propio(&self) -> bool {
        self.propio.is_some()
    }

    /// **Como va el cancelador propio** (lo ultimo medido; `None` sin el).
    pub fn estado(&self) -> Option<EstadoDelEco> {
        self.estado
    }

    /// **Si uno se puede fiar de lo limpio para decidir la interrupcion**:
    /// con el cancelador propio ya aprendido ([`EstadoDelEco::de_fiar`]) y
    /// con todo lo que sono en los ultimos [`Self::SIN_PCM_MS`] con su PCM.
    pub fn de_fiar(&self, ahora: i64) -> bool {
        self.estado.is_some_and(|e| e.de_fiar()) && ahora - self.sin_pcm_en > Self::SIN_PCM_MS
    }

    /// El retraso medido (para el registro), o `None`.
    pub fn retraso_ms(&self) -> Option<i64> {
        match &self.estado {
            Some(e) if e.0.retardo_medido => Some(e.0.retardo_ms.round() as i64),
            _ => self.retraso.retraso_ms(),
        }
    }

    /// Cuanto eco se quita (dB).
    pub fn atenuacion_db(&self) -> f64 {
        match &self.estado {
            Some(e) => f64::from(e.0.erle_total_db),
            None => self.cancelador.atenuacion_db(),
        }
    }

    /// Las muestras del microfono que acaban en `ahora_ms` (el reloj de la
    /// referencia). Devuelve las limpias, o `None` si pasan tal cual.
    pub fn limpiar(&mut self, pcm: &[i16], ahora_ms: i64) -> Option<Vec<i16>> {
        let n = pcm.len();
        if n == 0 {
            return None;
        }
        let dur = n as i64 * 1000 / i64::from(self.hz);
        if let Some(c) = &mut self.propio {
            let r = self
                .referencia
                .muestras(ahora_ms - dur + Self::ADELANTO_MS, n, self.hz);
            if r.is_none() && self.referencia.sin_pcm(ahora_ms - dur, ahora_ms) {
                self.sin_pcm_en = ahora_ms;
            }
            let mut limpio = vec![0i16; n];
            c.procesar(pcm, r.as_deref(), &mut limpio);
            if ahora_ms - self.desde_estado >= Self::ESTADO_CADA_MS {
                self.desde_estado = ahora_ms;
                let e = EstadoDelEco(c.estadisticas());
                self.estado = Some(e);
                if e.0.retardo_medido {
                    recordar_retardo(self.cascos, e.0.retardo_ms.max(0.0).round() as u32);
                }
            }
            if self.de_fiar(ahora_ms) {
                self.referencia.eco_de_fiar(ahora_ms);
            }
            return Some(limpio);
        }
        // Lo que sonaba a la vez (para medir el retraso) y lo que sonaba
        // `retraso` antes (para restarlo).
        let a_la_vez = self.referencia.muestras(ahora_ms - dur, n, self.hz)?;
        let por_trama = (i64::from(self.hz) * RetrasoDelEco::TRAMA_MS / 1000).max(1) as usize;
        let mut k = 0;
        while k + por_trama <= n {
            self.retraso.trama(
                super::micro::rms(&a_la_vez[k..k + por_trama]) as f32,
                super::micro::rms(&pcm[k..k + por_trama]) as f32,
            );
            k += por_trama;
        }
        let d = self.retraso.retraso_ms()?;
        let r = self.referencia.muestras(ahora_ms - dur - d, n, self.hz)?;
        Some(self.cancelador.limpiar(pcm, &r))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un azar de mentira con su gaussiana (Box-Muller), siempre igual.
    struct Azar(u64);
    impl Azar {
        fn siguiente(&mut self) -> f64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 11) as f64 / (1u64 << 53) as f64
        }
        fn gauss(&mut self) -> f64 {
            let u = self.siguiente().max(1e-12);
            let v = self.siguiente();
            (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
        }
    }

    /// Voz de mentira: ruido con envolvente de silabas (como la voz de la
    /// IA, que es de banda ancha).
    fn voz(azar: &mut Azar, n: usize, amplitud: f64) -> Vec<i16> {
        (0..n)
            .map(|i| {
                let env = 0.3 + 0.7 * (std::f64::consts::PI * i as f64 / 3_200.0).sin().abs();
                (azar.gauss() * amplitud * env).clamp(-32_000.0, 32_000.0) as i16
            })
            .collect()
    }

    /// El eco: lo que suena, por un camino de `retraso` muestras con dos
    /// reflejos, mas bajo.
    fn eco(r: &[i16], retraso: usize, g: f64) -> Vec<i16> {
        let at = |k: isize| {
            if k >= 0 && (k as usize) < r.len() {
                f64::from(r[k as usize])
            } else {
                0.0
            }
        };
        (0..r.len() as isize)
            .map(|i| {
                let d = retraso as isize;
                (g * at(i - d) + 0.4 * g * at(i - d - 37) - 0.2 * g * at(i - d - 120)) as i16
            })
            .collect()
    }

    fn rms(a: &[i16]) -> f64 {
        let s: f64 = a.iter().map(|&x| f64::from(x) * f64::from(x)).sum();
        (s / a.len().max(1) as f64).sqrt()
    }

    #[test]
    fn quita_el_eco_una_vez_aprendido() {
        let mut azar = Azar(7);
        let mut c = CanceladorDeEco::default();
        let r = voz(&mut azar, 16_000 * 4, 4_000.0);
        let mic = eco(&r, 0, 0.3);
        let mut limpio = Vec::with_capacity(mic.len());
        for (m, x) in mic.chunks(1_600).zip(r.chunks(1_600)) {
            limpio.extend(c.limpiar(m, x));
        }
        // El ultimo segundo: el eco, al menos 15 dB mas bajo.
        let desde = mic.len() - 16_000;
        let erle = 20.0 * (rms(&mic[desde..]) / rms(&limpio[desde..]).max(1.0)).log10();
        assert!(erle > 15.0, "quito solo {erle} dB");
        assert!(c.atenuacion_db() > 10.0);
    }

    #[test]
    fn con_el_usuario_hablando_encima_no_se_come_su_voz() {
        let mut azar = Azar(7);
        let mut c = CanceladorDeEco::default();
        let r = voz(&mut azar, 16_000 * 5, 4_000.0);
        let e = eco(&r, 0, 0.3);
        // Los 3 primeros segundos, solo eco; luego el usuario, fuerte, a la vez.
        let usuario: Vec<i16> = (0..r.len())
            .map(|i| {
                if i >= 48_000 {
                    (9_000.0 * (2.0 * std::f64::consts::PI * 180.0 * i as f64 / 16_000.0).sin())
                        as i16
                } else {
                    0
                }
            })
            .collect();
        let mic: Vec<i16> = e
            .iter()
            .zip(&usuario)
            .map(|(a, b)| (i32::from(*a) + i32::from(*b)).clamp(-32_768, 32_767) as i16)
            .collect();
        let mut limpio = Vec::with_capacity(mic.len());
        let mut doble = 0;
        for (k, (m, x)) in mic.chunks(1_600).zip(r.chunks(1_600)).enumerate() {
            limpio.extend(c.limpiar(m, x));
            if k * 1_600 >= 48_000 && c.doble_habla() {
                doble += 1;
            }
        }
        assert!(doble > 5, "vio la habla doble");
        // Lo que queda del usuario: casi entero (dentro de 3 dB).
        let perdida =
            20.0 * (rms(&usuario[64_000..80_000]) / rms(&limpio[64_000..80_000]).max(1.0)).log10();
        assert!(perdida < 3.0, "se comio {perdida} dB de su voz");
    }

    #[test]
    fn mide_el_retraso_del_eco() {
        let mut azar = Azar(7);
        let mut r = RetrasoDelEco::default();
        let referencia: Vec<f32> = (0..400)
            .map(|i| (0.2 + (i as f64 / 7.0).sin().abs() + azar.siguiente() * 0.3) as f32)
            .collect();
        // El microfono oye lo de hace 12 tramas (120 ms), mas bajo y con ruido.
        for i in 0..referencia.len() {
            let antes = if i >= 12 { referencia[i - 12] } else { 0.0 };
            r.trama(referencia[i], 0.3 * antes + 0.01 * azar.siguiente() as f32);
        }
        assert_eq!(r.retraso_ms(), Some(120));
    }

    #[test]
    fn la_referencia_da_lo_que_sonaba_muestra_a_muestra() {
        let r = ReferenciaDeLaVoz::default();
        assert!(r.muestras(0, 160, 16_000).is_none());
        let id = r.sonando(1_000, None, 20);
        // Sin su PCM, no se sabe que sonaba.
        assert!(r.muestras(1_000, 160, 16_000).is_none());
        r.con_pcm(
            id,
            Arc::new((0..16_000).map(|i| (i % 100) as i16).collect()),
            16_000,
        );
        let m = r.muestras(1_010, 160, 16_000).unwrap();
        assert_eq!(m[0], 60);
        // Antes de empezar a sonar, silencio.
        let antes = r.muestras(990, 320, 16_000).unwrap();
        assert_eq!(antes[0], 0);
        assert_eq!(antes[159], 0);
        assert_eq!(antes[160], 0);
        assert_eq!(antes[161], 1);
        // Con otra frecuencia no se sabe.
        assert!(r.muestras(1_010, 160, 24_000).is_none());
    }

    #[test]
    fn en_el_oido_resta_el_eco_de_lo_que_suena_con_su_retraso() {
        let mut azar = Azar(7);
        let referencia = Arc::new(ReferenciaDeLaVoz::default());
        let sonido = voz(&mut azar, 16_000 * 6, 4_000.0);
        let id = referencia.sonando(0, None, 20);
        referencia.con_pcm(id, Arc::new(sonido.clone()), 16_000);
        let retraso = 1_600; // 100 ms
        let mic = eco(&sonido, retraso, 0.3);
        let mut e = EcoEnElMicro::nuevo_nlms(Arc::clone(&referencia), 16_000);
        let mut limpio = Vec::with_capacity(mic.len());
        for (k, m) in mic.chunks_exact(1_600).enumerate() {
            let fin = ((k + 1) * 1_600) as i64 * 1000 / 16_000;
            limpio.extend(e.limpiar(m, fin).unwrap_or_else(|| m.to_vec()));
        }
        assert_eq!(e.retraso_ms(), Some(100));
        let desde = mic.len() - 16_000;
        let erle = 20.0 * (rms(&mic[desde..]) / rms(&limpio[desde..]).max(1.0)).log10();
        assert!(erle > 12.0, "quito solo {erle} dB");
    }

    /// **El cancelador propio en el oido** (Android `63e74e77`): con la
    /// referencia de lo que suena, sin saber el retraso, lo mide solo, quita
    /// el eco y pasa a ser de fiar; lo dice tambien la referencia.
    #[test]
    fn el_cancelador_propio_en_el_oido_aprende_y_es_de_fiar() {
        let mut azar = Azar(11);
        let referencia = Arc::new(ReferenciaDeLaVoz::default());
        let sonido = voz(&mut azar, 16_000 * 8, 4_000.0);
        let id = referencia.sonando(0, None, 20);
        referencia.con_pcm(id, Arc::new(sonido.clone()), 16_000);
        let mic = eco(&sonido, 1_600, 0.3);
        let mut e = EcoEnElMicro::nuevo(Arc::clone(&referencia), 16_000);
        assert!(e.con_propio());
        assert!(!e.de_fiar(0));
        let mut limpio = Vec::with_capacity(mic.len());
        for (k, m) in mic.chunks_exact(1_600).enumerate() {
            let fin = ((k + 1) * 1_600) as i64 * 1000 / 16_000;
            limpio.extend(e.limpiar(m, fin).expect("el propio siempre limpia"));
        }
        let desde = mic.len() - 16_000;
        let erle = 20.0 * (rms(&mic[desde..]) / rms(&limpio[desde..]).max(1.0)).log10();
        assert!(erle > 18.0, "quito solo {erle} dB");
        let fin = (mic.len() as i64) * 1000 / 16_000;
        assert!(e.de_fiar(fin), "{:?}", e.estado().map(|x| x.texto()));
        assert!(referencia.eco_de_fiar_hace(fin, 2_000));
        // Lo que sono sin su PCM deja de ser de fiar un rato.
        let r = ReferenciaDeLaVoz::default();
        r.sonando(10_000, None, 20);
        assert!(r.sin_pcm(10_000, 10_100));
        assert!(!r.eco_de_fiar_hace(10_000, 2_000));
    }

    #[test]
    fn se_reancla_por_lo_que_dice_el_reproductor() {
        let r = ReferenciaDeLaVoz::default();
        let id = r.sonando(1_000, None, 20);
        r.con_pcm(
            id,
            Arc::new((0..16_000).map(|i| (i % 100) as i16).collect()),
            16_000,
        );
        // Aun sin sonar (posicion 0), nada; el reproductor arranco 120 ms tarde.
        assert!(!r.reanclar_por_posicion(id, 1_050, 0));
        assert!(r.reanclar_por_posicion(id, 1_200, 80));
        // El temblor del reloj no la mueve.
        assert!(!r.reanclar_por_posicion(id, 1_310, 185));
        let m = r.muestras(1_100, 480, 16_000).unwrap();
        assert_eq!((m[0], m[319], m[321]), (0, 0, 1));
    }
}
