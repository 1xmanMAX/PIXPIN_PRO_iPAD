//! **Interrumpir a la IA hablandole encima** (`InterrumpirAlHablar.kt`,
//! Android `17c5cf1b`; el dueno: «aunque este hablando, si hablo, que me oiga
//! y deje lo que estaba diciendo»). Con ideas de LiveKit Agents (Apache-2.0)
//! y Pipecat (BSD-2), reescritas aqui.
//!
//! El microfono sigue abierto mientras habla la IA y **lo que suena**
//! decide ([`DetectorDeInterrupcion`]): voz es lo que pasa a la vez del suelo
//! y de **su eco esperado** (lo que suena su voz en ese momento,
//! [`ReferenciaDeLaVoz`], por lo que se acopla en este PC), y que suena
//! **sonora** (pocos cruces por cero: una tos no). Con
//! [`Sensibilidad::bajar_ms`] de eso se **baja** su voz al 20 %; con
//! [`Sensibilidad::cortar_ms`] se la **calla**. Si era un golpe, vuelve.
//!
//! En el PC no hay cancelador de eco en el microfono (WASAPI sin efectos):
//! se pide siempre el margen de «sin cancelador».

use std::collections::VecDeque;
use std::sync::{Arc, Mutex};

use super::micro::VadDeEnergia;
use super::silero;

/// **Cuanto cuesta interrumpirla** (Ajustes › Voz).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sensibilidad {
    /// Veces sobre el suelo para que cuente como voz.
    pub sobre_suelo: f64,
    /// Veces sobre el eco esperado de su voz.
    pub sobre_eco: f64,
    /// Voz sonora para **bajar** su voz (al 20 %).
    pub bajar_ms: i64,
    /// Y para **callarla**.
    pub cortar_ms: i64,
}

impl Sensibilidad {
    /// Solo con voz clara y fuerte.
    pub const BAJA: Sensibilidad = Sensibilidad {
        sobre_suelo: 5.6,
        sobre_eco: 3.5,
        bajar_ms: 350,
        cortar_ms: 600,
    };
    /// De fabrica: 12 dB sobre el suelo, 8 dB sobre su eco.
    pub const NORMAL: Sensibilidad = Sensibilidad {
        sobre_suelo: 4.0,
        sobre_eco: 2.5,
        bajar_ms: 250,
        cortar_ms: 450,
    };
    /// Para cortarla con poco.
    pub const ALTA: Sensibilidad = Sensibilidad {
        sobre_suelo: 2.8,
        sobre_eco: 1.8,
        bajar_ms: 160,
        cortar_ms: 350,
    };

    /// **La de la pildora del agente** (Android `4ce6cbcb`, «sigue sin
    /// pararse cuando le hablo», por el altavoz): en la barra se baja su voz a
    /// los 120 ms y se la calla a los 250 ms de voz sobre su eco, sin esperar
    /// palabras (quien le habla encima quiere que pare ya), y basta sonar
    /// ×1,4 sobre su eco esperado (×1,96 por el altavoz; antes ×3,5): con su
    /// eco solo, ni con un acople fuerte, no salta.
    pub fn para_la_barra(self) -> Sensibilidad {
        Sensibilidad {
            sobre_eco: self.sobre_eco.min(1.4),
            bajar_ms: self.bajar_ms.min(120),
            cortar_ms: self.cortar_ms.min(250),
            ..self
        }
    }

    /// La guardada en Ajustes: 0 baja, 1 normal, 2 alta.
    pub fn de_indice(i: u8) -> Sensibilidad {
        match i {
            0 => Self::BAJA,
            2 => Self::ALTA,
            _ => Self::NORMAL,
        }
    }
}

/// **Cuanto se oye la voz de la IA en el microfono** de este PC: `acople`
/// (microfono ÷ su voz) y `techo` (lo mas que suena su eco, en veces sobre el
/// suelo). `None`: aun no se sabe.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct EcoDelPc {
    pub acople: Option<f64>,
    pub techo: Option<f64>,
}

impl EcoDelPc {
    /// Lo de antes con lo de ahora: 60 % lo de antes.
    pub fn con(self, ahora: EcoDelPc) -> EcoDelPc {
        EcoDelPc {
            acople: mezclar(self.acople, ahora.acople),
            techo: mezclar(self.techo, ahora.techo),
        }
    }
}

fn mezclar(antes: Option<f64>, ahora: Option<f64>) -> Option<f64> {
    match (antes.filter(|a| *a > 0.0), ahora.filter(|a| *a > 0.0)) {
        (a, None) => a,
        (None, b) => b,
        (Some(a), Some(b)) => Some((0.6 * a.ln() + 0.4 * b.ln()).exp()),
    }
}

/// **La envolvente** de un audio: lo que suena cada `trama_ms` (rms), para
/// la referencia de su voz. `pcm` mono a `hz`.
pub fn envolvente(pcm: &[i16], hz: u32, trama_ms: i64) -> Vec<f32> {
    let n = ((i64::from(hz) * trama_ms) / 1000).max(1) as usize;
    pcm.chunks(n).map(|c| super::micro::rms(c) as f32).collect()
}

struct Tramo {
    id: u32,
    desde: i64,
    sobre: Option<Vec<f32>>,
    trama_ms: i64,
    hasta: i64,
    /// Su audio muestra a muestra (mono, a `hz`), para restar su eco
    /// (`super::eco`); llega aparte, como la envolvente.
    pcm: Option<Arc<Vec<i16>>>,
    hz: u32,
}

impl Tramo {
    fn fin(&self) -> i64 {
        match &self.sobre {
            Some(s) => self.hasta.min(self.desde + s.len() as i64 * self.trama_ms),
            None => self.hasta,
        }
    }
}

#[derive(Default)]
struct Ref {
    tramos: VecDeque<Tramo>,
    volumenes: VecDeque<(i64, f64)>,
    ids: u32,
}

/// **Lo que esta sonando por el altavoz**, con la hora del reloj de la
/// llamada (ms): cada frase es un tramo con su envolvente. Seguro entre
/// hilos.
#[derive(Default)]
pub struct ReferenciaDeLaVoz {
    dentro: Mutex<Ref>,
    /// **Cuando estuvo de fiar el cancelador de eco** por ultima vez (ms
    /// del mismo reloj, mas uno; 0: nunca). Lo apunta el oido
    /// ([`super::eco::EcoEnElMicro`]) y lo mira la sesion para el margen tras
    /// callar ([`super::espera_del_micro::margen`], Android `63e74e77`).
    eco_de_fiar_en: std::sync::atomic::AtomicI64,
}

/// Lo que se puede desviar la hora de lo que suena de la que dice el
/// reproductor antes de reanclarla ([`ReferenciaDeLaVoz::reanclar_por_posicion`]):
/// menos, seria mover la referencia por el temblor del reloj (y el filtro
/// del eco tendria que volver a aprender).
pub const DESVIO_PARA_REANCLAR_MS: i64 = 25;

const CONSERVAR_MS: i64 = 15_000;

impl ReferenciaDeLaVoz {
    fn d(&self) -> std::sync::MutexGuard<'_, Ref> {
        self.dentro.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Si algo suena ahora.
    pub fn suena(&self) -> bool {
        self.d().tramos.back().is_some_and(|t| t.hasta == i64::MAX)
    }

    /// **Empieza a sonar** algo en `desde`, con su envolvente (o `None`).
    pub fn sonando(&self, desde: i64, sobre: Option<Vec<f32>>, trama_ms: i64) -> u32 {
        self.callada(desde);
        let mut d = self.d();
        d.ids += 1;
        let id = d.ids;
        d.tramos.push_back(Tramo {
            id,
            desde,
            sobre,
            trama_ms,
            hasta: i64::MAX,
            pcm: None,
            hz: 16_000,
        });
        while d.tramos.len() > 1 && d.tramos[0].fin() < desde - CONSERVAR_MS {
            d.tramos.pop_front();
        }
        while d.volumenes.len() > 1 && d.volumenes[1].0 < desde - CONSERVAR_MS {
            d.volumenes.pop_front();
        }
        id
    }

    /// La envolvente de `id` llego tarde (se calcula mientras ya suena).
    pub fn con_sobre(&self, id: u32, sobre: Vec<f32>) {
        if let Some(t) = self.d().tramos.iter_mut().rev().find(|t| t.id == id) {
            t.sobre = Some(sobre);
        }
    }

    /// **El audio de `id`, muestra a muestra** (mono, a `hz`; Android
    /// `45d9962e`): con el, el oido resta su eco ([`super::eco::EcoEnElMicro`]).
    pub fn con_pcm(&self, id: u32, pcm: Arc<Vec<i16>>, hz: u32) {
        if let Some(t) = self.d().tramos.iter_mut().rev().find(|t| t.id == id) {
            t.pcm = Some(pcm);
            t.hz = hz.max(1);
        }
    }

    /// **Lo que sono de `desde` en adelante**, `n` muestras a `hz` (con el
    /// volumen de entonces; silencio donde no sonaba nada). `None` si no
    /// sonaba nada en el rato, o si sonaba algo sin su PCM (no se sabe que).
    pub fn muestras(&self, desde: i64, n: usize, hz: u32) -> Option<Vec<i16>> {
        if n == 0 || hz == 0 {
            return None;
        }
        let hz64 = i64::from(hz);
        let hasta = desde + n as i64 * 1000 / hz64;
        let d = self.d();
        let v = d
            .volumenes
            .iter()
            .rev()
            .find(|(t, _)| *t <= desde)
            .map_or(1.0, |x| x.1);
        let mut salida = vec![0i16; n];
        let mut alguno = false;
        for t in &d.tramos {
            if t.desde >= hasta || t.fin() <= desde {
                continue;
            }
            let pcm = t.pcm.as_ref()?;
            if t.hz != hz {
                return None;
            }
            alguno = true;
            let fin = t.hasta.min(t.desde + pcm.len() as i64 * 1000 / hz64);
            for (k, s) in salida.iter_mut().enumerate() {
                let en_ms = desde + k as i64 * 1000 / hz64;
                if en_ms < t.desde || en_ms >= fin {
                    continue;
                }
                let i = desde * hz64 / 1000 + k as i64 - t.desde * hz64 / 1000;
                if let Some(m) = usize::try_from(i).ok().and_then(|i| pcm.get(i)) {
                    *s = (f64::from(*m) * v).clamp(-32_768.0, 32_767.0) as i16;
                }
            }
        }
        alguno.then_some(salida)
    }

    /// **Si sono algo sin su PCM** entre `desde` y `hasta` (Android
    /// `63e74e77`): su eco no se puede restar.
    pub fn sin_pcm(&self, desde: i64, hasta: i64) -> bool {
        self.d()
            .tramos
            .iter()
            .any(|t| t.desde < hasta && t.fin() > desde && t.pcm.is_none())
    }

    /// **El reproductor dice por donde va** (`posicion_ms` de lo que suena
    /// `id`, en `ahora`): si lo que suena se desvio mas de
    /// [`DESVIO_PARA_REANCLAR_MS`] de la hora apuntada (lo que tarda en
    /// arrancar el reproductor), se reancla. `true` si se movio.
    pub fn reanclar_por_posicion(&self, id: u32, ahora: i64, posicion_ms: i64) -> bool {
        if posicion_ms <= 0 {
            return false;
        }
        let desde = ahora - posicion_ms;
        let mut d = self.d();
        match d
            .tramos
            .iter_mut()
            .rev()
            .find(|t| t.id == id && t.hasta == i64::MAX)
        {
            Some(t) if (t.desde - desde).abs() > DESVIO_PARA_REANCLAR_MS => {
                t.desde = desde;
                true
            }
            _ => false,
        }
    }

    /// El cancelador de eco esta de fiar en `ahora`.
    pub fn eco_de_fiar(&self, ahora: i64) {
        self.eco_de_fiar_en.store(
            ahora.saturating_add(1),
            std::sync::atomic::Ordering::Relaxed,
        );
    }

    /// Si el cancelador de eco estuvo de fiar en los ultimos `ms` (a la hora
    /// `ahora` del mismo reloj).
    pub fn eco_de_fiar_hace(&self, ahora: i64, ms: i64) -> bool {
        let en = self
            .eco_de_fiar_en
            .load(std::sync::atomic::Ordering::Relaxed);
        en != 0 && ahora - (en - 1) <= ms
    }

    /// Lo que suena de verdad empezo en `desde` (el reproductor dice por
    /// donde va).
    pub fn reanclar(&self, id: u32, desde: i64) {
        if let Some(t) = self
            .d()
            .tramos
            .iter_mut()
            .rev()
            .find(|t| t.id == id && t.hasta == i64::MAX)
        {
            t.desde = desde;
        }
    }

    /// **Calla** en `ahora`.
    pub fn callada(&self, ahora: i64) {
        let mut d = self.d();
        if let Some(t) = d.tramos.back_mut()
            && t.hasta == i64::MAX
        {
            t.hasta = ahora.max(t.desde);
        }
    }

    /// El volumen pasa a `v` (1: normal) en `ahora`.
    pub fn volumen(&self, ahora: i64, v: f64) {
        self.d().volumenes.push_back((ahora, v));
    }

    /// **Lo mas que sono** entre `desde` y `hasta`: 0 si nada; `None` si
    /// sonaba algo sin envolvente.
    pub fn maximo(&self, desde: i64, hasta: i64) -> Option<f64> {
        let d = self.d();
        let mut m = 0f64;
        for t in &d.tramos {
            if t.desde >= hasta || t.fin() <= desde {
                continue;
            }
            let s = t.sobre.as_ref()?;
            if s.is_empty() {
                continue;
            }
            let a =
                (((desde.max(t.desde) - t.desde) / t.trama_ms).max(0) as usize).min(s.len() - 1);
            let b = (((hasta.min(t.fin()) - 1 - t.desde) / t.trama_ms).max(0) as usize)
                .min(s.len() - 1);
            for x in &s[a..=b.max(a)] {
                m = m.max(f64::from(*x));
            }
        }
        if m == 0.0 {
            return Some(0.0);
        }
        let mut v = d
            .volumenes
            .iter()
            .rev()
            .find(|(t, _)| *t <= desde)
            .map_or(1.0, |x| x.1);
        for (t, x) in &d.volumenes {
            if (desde..=hasta).contains(t) && *x > v {
                v = *x;
            }
        }
        Some(m * v)
    }
}

/// **Una interrupcion**: lo medido al confirmarla.
#[derive(Debug, Clone, PartialEq)]
pub struct Interrupcion {
    pub voz_ms: i64,
    /// Desde que empezo a sonar su voz hasta ahora.
    pub desde_ms: i64,
    pub mic: f64,
    pub suelo: f64,
    pub eco: f64,
    pub referencia: Option<f64>,
    pub rechazadas: u32,
}

/// Lo que dice el detector.
#[derive(Debug, Clone, PartialEq)]
pub enum EventoEncima {
    Bajar,
    Reanudar,
    Interrumpe(Interrupcion),
}

struct Anillo {
    v: Vec<f64>,
    puestas: usize,
    donde: usize,
    orden: Vec<f64>,
}

impl Anillo {
    fn nuevo(n: usize) -> Anillo {
        Anillo {
            v: vec![0.0; n],
            puestas: 0,
            donde: 0,
            orden: vec![0.0; n],
        }
    }
    fn poner(&mut self, x: f64) {
        self.v[self.donde] = x;
        self.donde = (self.donde + 1) % self.v.len();
        if self.puestas < self.v.len() {
            self.puestas += 1;
        }
    }
    fn percentil(&mut self, p: f64) -> f64 {
        if self.puestas == 0 {
            return 0.0;
        }
        self.orden[..self.puestas].copy_from_slice(&self.v[..self.puestas]);
        self.orden[..self.puestas].sort_by(f64::total_cmp);
        self.orden[((self.puestas - 1) as f64 * p) as usize]
    }
    fn vaciar(&mut self) {
        self.puestas = 0;
        self.donde = 0;
    }
}

/// **¿Le esta hablando encima?** Se le da, mientras habla la IA, lo que
/// suena el microfono cada [`VadDeEnergia::TRAMA_MS`] con lo que sonaba su
/// voz (`None` sin envolvente) y los cruces por cero.
pub struct DetectorDeInterrupcion {
    sensibilidad: Sensibilidad,
    pub sin_cancelador: bool,
    suelos: Anillo,
    acoples: Anillo,
    techos: Anillo,
    aprendido: EcoDelPc,
    altavoz: bool,
    desde_suelo: usize,
    suelo: f64,
    voz_ms: i64,
    desde_ms: i64,
    hueco_ms: i64,
    max_mic: f64,
    ultimo_eco: f64,
    ultima_ref: Option<f64>,
    bajada: bool,
    pub rechazadas: u32,
    pub tramas: u32,
    pub falsas: u32,
}

impl DetectorDeInterrupcion {
    pub const HUECO_MS: i64 = 150;
    pub const REANUDAR_MS: i64 = 500;
    pub const SIN_PALABRAS_MS: i64 = 2_000;
    /// A cuanto se baja su voz mientras se decide.
    pub const VOLUMEN_BAJADO: f64 = 0.2;
    pub const MAS_SIN_CANCELADOR: f64 = 1.6;
    pub const APRENDER_MS: i64 = 3_000;
    pub const PERCENTIL_ECO: f64 = 0.9;
    pub const CALENTAR: usize = 20;
    pub const APRENDIDO_MINIMO: usize = 50;
    pub const REF_MINIMO: f64 = 200.0;
    pub const CRUCES_MAXIMO: f64 = 0.3;
    pub const MAS_CON_ALTAVOZ: f64 = 1.4;
    pub const ACOPLE_AURICULAR: f64 = 0.2;
    pub const ACOPLE_ALTAVOZ: f64 = 1.5;
    pub const TECHO_AURICULAR: f64 = 6.0;
    pub const TECHO_ALTAVOZ: f64 = 20.0;
    pub const ACOPLE_MINIMO: f64 = 0.0005;
    pub const ACOPLE_MAXIMO: f64 = 8.0;
    /// La ventana de su voz que puede estar sonando en el microfono ahora.
    pub const ECO_ANTES_MS: i64 = 220;
    /// Lo que se aprende como eco no pasa de tanto sobre lo aprendido.
    pub const PARECIDO_AL_ECO: f64 = 1.3;
    pub const ECO_DESPUES_MS: i64 = 60;

    pub fn nuevo(
        sensibilidad: Sensibilidad,
        aprendido: EcoDelPc,
        altavoz: bool,
        sin_cancelador: bool,
    ) -> DetectorDeInterrupcion {
        let n = (Self::APRENDER_MS / VadDeEnergia::TRAMA_MS) as usize;
        DetectorDeInterrupcion {
            sensibilidad,
            sin_cancelador,
            suelos: Anillo::nuevo((VadDeEnergia::VENTANA_MS / VadDeEnergia::TRAMA_MS) as usize),
            acoples: Anillo::nuevo(n),
            techos: Anillo::nuevo(n),
            aprendido,
            altavoz,
            desde_suelo: 0,
            suelo: VadDeEnergia::SUELO_INICIAL,
            voz_ms: 0,
            desde_ms: 0,
            hueco_ms: 0,
            max_mic: 0.0,
            ultimo_eco: 0.0,
            ultima_ref: None,
            bajada: false,
            rechazadas: 0,
            tramas: 0,
            falsas: 0,
        }
    }

    /// Si ahora mismo suena algo que puede ser el usuario.
    pub fn candidato(&self) -> bool {
        self.voz_ms > 0
    }

    pub fn desde_el_candidato(&self) -> i64 {
        self.desde_ms
    }

    pub fn ruido(&self) -> f64 {
        self.suelo
    }

    /// **Un turno nuevo de la IA**: lo aprendido del eco se queda.
    pub fn reiniciar(&mut self) {
        self.candidato_fuera();
        self.rechazadas = 0;
        self.tramas = 0;
        self.falsas = 0;
    }

    /// **Cambio la salida** (auricular ↔ altavoz): se vuelve a aprender.
    pub fn ruta(&mut self, altavoz: bool, aprendido: EcoDelPc) {
        if altavoz == self.altavoz {
            return;
        }
        self.altavoz = altavoz;
        self.aprendido = aprendido;
        self.acoples.vaciar();
        self.techos.vaciar();
        self.candidato_fuera();
    }

    fn candidato_fuera(&mut self) {
        self.voz_ms = 0;
        self.desde_ms = 0;
        self.hueco_ms = 0;
        self.max_mic = 0.0;
        self.bajada = false;
    }

    fn margen_eco(&self) -> f64 {
        self.sensibilidad.sobre_eco
            * if self.altavoz {
                Self::MAS_CON_ALTAVOZ
            } else {
                1.0
            }
            * if self.sin_cancelador {
                Self::MAS_SIN_CANCELADOR
            } else {
                1.0
            }
    }

    fn acople(&mut self, incluir: f64) -> f64 {
        let calentando = self.acoples.puestas < Self::CALENTAR;
        if calentando {
            self.acoples.poner(incluir);
        }
        let medido = self.acoples.percentil(Self::PERCENTIL_ECO);
        if !calentando && self.acoples.puestas >= Self::CALENTAR {
            return medido;
        }
        let fabrica = if self.altavoz {
            Self::ACOPLE_ALTAVOZ
        } else {
            Self::ACOPLE_AURICULAR
        };
        medido.max(self.aprendido.acople.unwrap_or(fabrica))
    }

    fn techo(&mut self, incluir: f64) -> f64 {
        let calentando = self.techos.puestas < Self::CALENTAR;
        if calentando {
            self.techos.poner(incluir);
        }
        let medido = self.techos.percentil(Self::PERCENTIL_ECO);
        if !calentando && self.techos.puestas >= Self::CALENTAR {
            return medido;
        }
        let fabrica = if self.altavoz {
            Self::TECHO_ALTAVOZ
        } else {
            Self::TECHO_AURICULAR
        };
        medido.max(self.suelo * self.aprendido.techo.unwrap_or(fabrica))
    }

    /// **Una trama** de `ms` que suena `mic`; su voz sonaba `referencia`
    /// (0: nada; `None`: no se sabe); `cruces` por cero; `silero`, la
    /// probabilidad de voz (`None`: sin Silero).
    pub fn trama(
        &mut self,
        mic: f64,
        referencia: Option<f64>,
        cruces: Option<f64>,
        ms: i64,
        silero: Option<f32>,
    ) -> Option<EventoEncima> {
        self.tramas += 1;
        // **El suelo no cuenta lo que puede ser el usuario** (Android
        // `4ce6cbcb`): hablandole seguido, su voz llenaba los huecos y ya nada
        // era «fuerte». Lo que pasa del umbral de voz no entra.
        if mic < VadDeEnergia::MINIMO.max(self.suelo * self.sensibilidad.sobre_suelo) {
            self.suelos.poner(mic);
        }
        self.desde_suelo += 1;
        if self.desde_suelo >= 5 || self.suelos.puestas <= 5 {
            self.desde_suelo = 0;
            self.suelo = self
                .suelos
                .percentil(VadDeEnergia::PERCENTIL)
                .clamp(VadDeEnergia::SUELO_MINIMO, VadDeEnergia::SUELO_MAXIMO);
        }
        let con_voz = referencia.is_some_and(|r| r >= Self::REF_MINIMO);
        let eco = match referencia {
            None => self.techo(mic),
            Some(r) if con_voz => self.acople(mic / r) * r,
            Some(_) => 0.0,
        };
        let fuerte = mic >= VadDeEnergia::MINIMO.max(self.suelo * self.sensibilidad.sobre_suelo);
        let sobre_eco = mic >= eco * self.margen_eco();
        let sonora = cruces.is_none_or(|c| c <= Self::CRUCES_MAXIMO);
        let umbral_silero = if self.voz_ms > 0 {
            silero::SEGUIR
        } else {
            silero::EMPEZAR
        };
        let es_voz = silero.is_none_or(|p| p >= umbral_silero);
        let voz = fuerte && sobre_eco && sonora && es_voz;
        if fuerte && !sobre_eco {
            self.rechazadas += 1;
        }
        // Lo que no es el usuario ensena como suena su eco, **si se parece a
        // su eco** (Android `4ce6cbcb`): antes cada trama rechazada entraba,
        // y cuanto mas se le hablaba encima mas alto quedaba el «eco».
        if !voz && self.voz_ms == 0 {
            if con_voz
                && self.acoples.puestas >= Self::CALENTAR
                && let Some(r) = referencia
                && mic / r <= self.acoples.percentil(Self::PERCENTIL_ECO) * Self::PARECIDO_AL_ECO
            {
                self.acoples.poner(mic / r);
            }
            if referencia.is_none() && self.techos.puestas >= Self::CALENTAR {
                self.techos.poner(mic);
            }
        }
        if voz {
            self.voz_ms += ms;
            self.desde_ms += ms;
            self.hueco_ms = 0;
            self.max_mic = self.max_mic.max(mic);
            self.ultimo_eco = eco;
            self.ultima_ref = referencia;
            if self.voz_ms >= self.sensibilidad.cortar_ms {
                let d = Interrupcion {
                    voz_ms: self.voz_ms,
                    desde_ms: self.desde_ms,
                    mic: self.max_mic,
                    suelo: self.suelo,
                    eco: self.ultimo_eco,
                    referencia: self.ultima_ref,
                    rechazadas: self.rechazadas,
                };
                self.candidato_fuera();
                return Some(EventoEncima::Interrumpe(d));
            }
            if !self.bajada && self.voz_ms >= self.sensibilidad.bajar_ms {
                self.bajada = true;
                return Some(EventoEncima::Bajar);
            }
            return None;
        }
        if self.voz_ms > 0 {
            self.desde_ms += ms;
            self.hueco_ms += ms;
            if self.bajada
                && (self.hueco_ms >= Self::REANUDAR_MS || self.desde_ms >= Self::SIN_PALABRAS_MS)
            {
                self.candidato_fuera();
                self.falsas += 1;
                return Some(EventoEncima::Reanudar);
            }
            if !self.bajada && self.hueco_ms > Self::HUECO_MS {
                self.candidato_fuera();
            }
        }
        None
    }

    /// **Lo aprendido del eco** en esta llamada (para recordarlo).
    pub fn aprendido_ahora(&mut self) -> EcoDelPc {
        let acople = (self.acoples.puestas >= Self::APRENDIDO_MINIMO).then(|| {
            self.acoples
                .percentil(Self::PERCENTIL_ECO)
                .clamp(Self::ACOPLE_MINIMO, Self::ACOPLE_MAXIMO)
        });
        let suelo = self.suelo;
        let techo = (self.techos.puestas >= Self::APRENDIDO_MINIMO)
            .then(|| (self.techos.percentil(Self::PERCENTIL_ECO) / suelo).clamp(1.0, 1_000.0));
        EcoDelPc { acople, techo }
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `InterrumpirAlHablarTest.kt`, con el detector solo.
    use super::super::micro;
    use super::*;
    use std::f64::consts::PI;

    /// Su voz, muestra `j` desde que empezo: palabras de 450 ms con 150 ms
    /// de silencio.
    fn voz(j: i64) -> f64 {
        if j < 0 || j % 9_600 >= 7_200 {
            return 0.0;
        }
        6_000.0
            * (0.15 + 0.85 * (PI * j as f64 / 2_560.0).sin().abs())
            * (2.0 * PI * 180.0 * j as f64 / 16_000.0).sin()
    }

    fn usuario(t: i64) -> f64 {
        4_000.0
            * (0.3 + 0.7 * (PI * t as f64 / 2_240.0).sin().abs())
            * (2.0 * PI * 220.0 * t as f64 / 16_000.0).sin()
    }

    struct Banco {
        t: i64,
        d: DetectorDeInterrupcion,
        r: ReferenciaDeLaVoz,
        sobre: Vec<f32>,
        con_referencia: bool,
        eventos: Vec<EventoEncima>,
    }

    impl Banco {
        fn nuevo(con_referencia: bool, altavoz: bool) -> Banco {
            let pcm: Vec<i16> = (0..1_500 * 320).map(|j| voz(j) as i16).collect();
            Banco {
                t: 0,
                d: DetectorDeInterrupcion::nuevo(
                    Sensibilidad::NORMAL,
                    EcoDelPc::default(),
                    altavoz,
                    true,
                ),
                r: ReferenciaDeLaVoz::default(),
                sobre: envolvente(&pcm, 16_000, 20),
                con_referencia,
                eventos: Vec::new(),
            }
        }

        /// `ms` de microfono: ambiente, su eco (100 ms tarde) y el usuario si habla.
        fn suena(&mut self, ms: i64, su_voz: bool, habla: bool, acople: f64, tos: bool) {
            for _ in 0..ms / 20 {
                let ahora = self.t / 16;
                let pcm: Vec<i16> = (0..320)
                    .map(|i| {
                        let t = self.t + i;
                        let mut x = ((t * 7919) % 41 - 20) as f64;
                        if su_voz {
                            x += acople * voz(t - 1_600);
                        }
                        if habla {
                            x += usuario(t);
                        }
                        if tos {
                            // Ruido blanco de mentira: cruza mucho.
                            x += if (t * 2654435761) % 7 < 3 {
                                5_000.0
                            } else {
                                -5_000.0
                            };
                        }
                        x.clamp(-32_000.0, 32_000.0) as i16
                    })
                    .collect();
                self.t += 320;
                let referencia = if self.con_referencia {
                    self.r.maximo(
                        ahora - DetectorDeInterrupcion::ECO_ANTES_MS,
                        ahora + DetectorDeInterrupcion::ECO_DESPUES_MS,
                    )
                } else if self.r.suena() {
                    None
                } else {
                    Some(0.0)
                };
                if let Some(e) = self.d.trama(
                    micro::rms(&pcm),
                    referencia,
                    Some(micro::cruces(&pcm)),
                    20,
                    None,
                ) {
                    self.eventos.push(e);
                }
            }
        }

        fn empieza_su_voz(&mut self) {
            let sobre = self.con_referencia.then(|| self.sobre.clone());
            self.r.sonando(self.t / 16, sobre, 20);
        }

        fn cortes(&self) -> usize {
            self.eventos
                .iter()
                .filter(|e| matches!(e, EventoEncima::Interrumpe(_)))
                .count()
        }
    }

    #[test]
    fn su_eco_solo_no_la_corta_con_y_sin_envolvente() {
        for con in [true, false] {
            let mut b = Banco::nuevo(con, false);
            b.suena(1_500, false, false, 0.0, false);
            b.empieza_su_voz();
            b.suena(6_000, true, false, 0.08, false);
            assert_eq!(b.cortes(), 0, "con envolvente {con}");
            assert!(
                !b.eventos.contains(&EventoEncima::Bajar),
                "con envolvente {con}"
            );
            let eco = b.d.aprendido_ahora();
            if con {
                let a = eco.acople.unwrap();
                assert!((0.03..=0.12).contains(&a), "acople {a}");
            } else {
                assert!(eco.techo.is_some());
            }
        }
    }

    #[test]
    fn en_la_barra_la_corta_antes_y_sin_esperar_palabras() {
        let barra = Sensibilidad::NORMAL.para_la_barra();
        assert_eq!((barra.bajar_ms, barra.cortar_ms), (120, 250));
        // La baja ya era mas rapida: se queda.
        assert_eq!(
            Sensibilidad {
                cortar_ms: 200,
                ..Sensibilidad::ALTA
            }
            .para_la_barra()
            .cortar_ms,
            200
        );
        for acople in [0.08, 0.15, 0.3, 0.6] {
            let mut b = Banco::nuevo(true, true);
            b.d = DetectorDeInterrupcion::nuevo(barra, EcoDelPc::default(), true, false);
            b.suena(1_500, false, false, 0.0, false);
            b.empieza_su_voz();
            b.suena(6_000, true, false, acople, false);
            assert_eq!(b.cortes(), 0, "su eco solo la corto (acople {acople})");
            let mut ms = 0;
            while b.cortes() == 0 && ms < 1_000 {
                b.suena(20, true, true, acople, false);
                ms += 20;
            }
            // Con un acople de 0,6 el usuario apenas suena sobre su eco.
            if acople < 0.5 {
                assert_eq!(
                    b.cortes(),
                    1,
                    "no la corto por el altavoz (acople {acople})"
                );
                assert!(ms <= 600, "tardo {ms} ms (acople {acople})");
            }
        }
    }

    #[test]
    fn hablarle_encima_no_le_ensena_su_voz_como_eco() {
        let mut b = Banco::nuevo(true, false);
        b.suena(1_500, false, false, 0.0, false);
        b.empieza_su_voz();
        b.suena(4_000, true, false, 0.08, false);
        let antes = b.d.aprendido_ahora().acople.unwrap();
        // Le habla encima flojito (no la corta), un buen rato.
        for _ in 0..40 {
            b.suena(200, true, true, 0.08, false);
            b.suena(200, true, false, 0.08, false);
        }
        let despues = b.d.aprendido_ahora().acople.unwrap();
        assert!(
            despues <= antes * DetectorDeInterrupcion::PARECIDO_AL_ECO * 1.05,
            "el eco subio de {antes} a {despues}"
        );
    }

    #[test]
    fn con_mucho_eco_de_altavoz_tampoco() {
        let mut b = Banco::nuevo(true, true);
        b.suena(1_500, false, false, 0.0, false);
        b.empieza_su_voz();
        b.suena(5_000, true, false, 0.9, false);
        assert_eq!(b.cortes(), 0);
    }

    #[test]
    fn si_le_habla_encima_la_corta_enseguida() {
        for con in [true, false] {
            let mut b = Banco::nuevo(con, false);
            b.suena(1_500, false, false, 0.0, false);
            b.empieza_su_voz();
            b.suena(2_000, true, false, 0.08, false);
            let mut ms = 0;
            while b.cortes() == 0 && ms < 1_000 {
                b.suena(20, true, true, 0.08, false);
                ms += 20;
            }
            assert!(b.cortes() == 1, "con envolvente {con}: no la corto");
            assert!(ms <= 800, "tardo {ms} ms");
            let i = b
                .eventos
                .iter()
                .position(|e| *e == EventoEncima::Bajar)
                .unwrap();
            let j = b
                .eventos
                .iter()
                .position(|e| matches!(e, EventoEncima::Interrumpe(_)))
                .unwrap();
            assert!(i < j);
            if let EventoEncima::Interrumpe(d) = &b.eventos[j] {
                assert!(d.voz_ms >= Sensibilidad::NORMAL.cortar_ms);
                assert_eq!(d.referencia.is_some(), con);
            }
        }
    }

    #[test]
    fn una_tos_como_mucho_baja_la_voz_y_vuelve() {
        let mut b = Banco::nuevo(true, false);
        b.suena(1_500, false, false, 0.0, false);
        b.empieza_su_voz();
        b.suena(2_000, true, false, 0.08, false);
        b.suena(400, true, false, 0.08, true);
        b.suena(2_000, true, false, 0.08, false);
        assert_eq!(b.cortes(), 0);
    }

    #[test]
    fn la_referencia_dice_lo_que_sono_con_su_volumen() {
        let r = ReferenciaDeLaVoz::default();
        assert_eq!(r.maximo(0, 100), Some(0.0));
        r.sonando(1_000, Some(vec![10.0, 300.0, 50.0]), 20);
        assert!(r.suena());
        assert_eq!(r.maximo(1_000, 1_040), Some(300.0));
        assert_eq!(r.maximo(1_040, 1_060), Some(50.0));
        r.volumen(1_030, 0.2);
        assert_eq!(r.maximo(1_040, 1_060), Some(10.0));
        r.callada(1_060);
        assert!(!r.suena());
        r.sonando(2_000, None, 20);
        assert_eq!(r.maximo(2_000, 2_020), None);
    }

    #[test]
    fn el_eco_aprendido_se_mezcla_con_el_de_antes() {
        let a = EcoDelPc {
            acople: Some(0.1),
            techo: None,
        };
        let b = a.con(EcoDelPc {
            acople: Some(0.2),
            techo: Some(5.0),
        });
        assert!((b.acople.unwrap() - (0.6 * 0.1f64.ln() + 0.4 * 0.2f64.ln()).exp()).abs() < 1e-12);
        assert_eq!(b.techo, Some(5.0));
        assert_eq!(Sensibilidad::de_indice(9), Sensibilidad::NORMAL);
    }
}
