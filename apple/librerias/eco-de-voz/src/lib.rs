//! # eco-de-voz
//!
//! **El cancelador de eco acústico propio de PinDesk** (nov-2026), para el modo de voz del agente: quita del micrófono
//! la voz que la propia app está poniendo por el altavoz, con **esa voz como referencia** (la app sabe exactamente qué
//! PCM sale), para que el micrófono pueda seguir abierto mientras el agente habla y el usuario le interrumpa de forma
//! natural, como en el modo de voz de ChatGPT o de Claude. Lo mismo en Android (por JNI, dentro de `libpixpincad.so`)
//! que en el PC con Windows (WASAPI, con la misma referencia).
//!
//! La cadena, por bloques de [BLOQUE] muestras (8 ms a 16 kHz):
//!
//! 1. **El retardo** ([retardo]): lo que tarda la referencia en llegar al micrófono, por correlación cruzada de las
//!    envolventes por bandas; la referencia se retrasa eso (menos un margen) antes del filtro.
//! 2. **El filtro adaptativo** ([filtro]): PBFDAF de solapar y guardar, con 16 particiones (128 ms de cola), paso
//!    variable por casilla según la fuga estimada (el paso óptimo en habla doble de Valin, 2007: con el usuario
//!    hablando encima, el paso se encoge solo y el filtro no se estropea), y **dos filtros** (Ochiai, 1977): el de
//!    fondo aprende; el de delante, el que se usa, solo copia al de fondo cuando este cancela claramente mejor. Si el
//!    de fondo diverge, vuelve a partir del de delante.
//! 3. **El supresor** ([supresor]): el eco residual (lineal y no lineal) y el ruido, con un suelo suave.
//! 4. **El AGC** ([agc]), opcional.
//!
//! ```
//! use eco_de_voz::{Cancelador, Config};
//! let mut c = Cancelador::nuevo(Config::default()).unwrap();
//! let mic = vec![0i16; 1600];          // 100 ms del micrófono
//! let referencia = vec![0i16; 1600];   // lo que sonaba por el altavoz en esos mismos 100 ms
//! let mut limpio = vec![0i16; 1600];
//! c.procesar(&mic, Some(&referencia), &mut limpio);
//! let e = c.estadisticas();            // ERLE, retardo, habla doble, voz cercana…
//! assert!(e.erle_db >= 0.0);
//! ```
//!
//! Escrito desde cero a partir de la teoría publicada (ver `PROCEDENCIA.md`); sin dependencias.

// El código de señal se lee mejor con índices (como las fórmulas).
#![allow(clippy::needless_range_loop)]

pub mod agc;
pub mod fft;
pub mod filtro;
pub mod retardo;
pub mod supresor;

#[cfg(feature = "jni")]
pub mod jni;

use fft::{Complejo, Fft};
use filtro::Filtro;
use retardo::EstimadorDeRetardo;
pub use supresor::Supresion;

/// Las muestras de cada bloque (a 16 kHz, 8 ms).
pub const BLOQUE: usize = 128;
/// La única frecuencia de muestreo: lo demás se remuestrea antes (el PC, de 48 kHz).
pub const HERCIOS: u32 = 16_000;
/// Los bloques de margen que se dejan antes del retardo medido (el comienzo del eco cae en la partición 3: la medida puede salir algo tarde).
const MARGEN_DE_RETARDO: usize = 3;
/// El paso del filtro de fondo mientras aprende, y los límites del paso variable.
const PASO_FIJO: f32 = 0.35;
const PASO_MINIMO: f32 = 0.005;
const PASO_MAXIMO: f32 = 0.7;
/// Particiones a las que se impone la restricción del gradiente en cada bloque (por turnos).
const RESTRINGIDAS_POR_BLOQUE: usize = 4;
/// Con más que esto de [Estadisticas::voz_cercana], habla el usuario (con el eco sonando: habla doble).
pub const UMBRAL_VOZ_CERCANA: f32 = 0.5;
/// Por debajo de esta potencia por muestra (−70 dBFS) la referencia no suena.
const REFERENCIA_ACTIVA: f32 = 1e-7;

/// Cómo se configura.
#[derive(Clone, Debug)]
pub struct Config {
    /// Solo [HERCIOS].
    pub hercios: u32,
    /// Lo largo de la cola del eco que modela el filtro (ms; se redondea a bloques). 128 ms por defecto.
    pub cola_ms: u32,
    /// El retardo con que se empieza (ms), hasta que se mida.
    pub retardo_inicial_ms: u32,
    /// Si se mide el retardo (y se reajusta solo).
    pub retardo_automatico: bool,
    pub supresion: Supresion,
    /// La supresión de ruido.
    pub ruido: bool,
    /// El control automático de ganancia (y cuánto puede subir, en dB).
    pub agc: bool,
    pub agc_max_db: f32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            hercios: HERCIOS,
            cola_ms: 128,
            retardo_inicial_ms: 0,
            retardo_automatico: true,
            supresion: Supresion::Suave,
            ruido: true,
            agc: false,
            agc_max_db: 12.0,
        }
    }
}

/// Lo que se puede preguntar en cada momento (para decidir la interrupción y para el diagnóstico).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Estadisticas {
    /// La atenuación del eco del filtro lineal (dB), en los bloques con eco y sin voz encima. 0 sin medir.
    pub erle_db: f32,
    /// La atenuación total (filtro y supresor), igual.
    pub erle_total_db: f32,
    /// El retardo que se usa (ms) y si ya está medido.
    pub retardo_ms: f32,
    pub retardo_medido: bool,
    /// La fuga estimada (la parte del eco que deja el filtro): 0,001 ≈ 30 dB.
    pub fuga: f32,
    /// Si la referencia suena (o su cola sigue en el filtro).
    pub eco_activo: bool,
    /// Si ahora hay habla doble (los dos a la vez).
    pub doble_habla: bool,
    /// La parte de la señal limpia que parece voz cercana (0 a 1): la media de los bloques de la última llamada a
    /// `procesar` (un pico suelto de un bloque no cuenta como el usuario hablando).
    pub voz_cercana: f32,
    /// El eco residual estimado, el ruido y la salida (dBFS, en la banda de la voz).
    pub eco_residual_dbfs: f32,
    pub ruido_dbfs: f32,
    pub salida_dbfs: f32,
    /// El micrófono, antes de nada (dBFS).
    pub microfono_dbfs: f32,
    /// Bloques procesados, veces que se copió el filtro de fondo, y que se reinició (por divergencia o retardo).
    pub bloques: u64,
    pub copias: u32,
    pub reinicios: u32,
}

/// Un error de configuración.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    Hercios(u32),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Hercios(h) => write!(f, "el cancelador de eco va a {HERCIOS} Hz (pedido: {h} Hz); remuestrea antes"),
        }
    }
}

impl std::error::Error for Error {}

fn dbfs(p: f32) -> f32 {
    10.0 * (p.max(1e-12)).log10()
}

/// **El cancelador**: se le da el micrófono y lo que sonaba por el altavoz en el mismo rato (alineado por la hora de
/// la salida: lo que se escribió al reproductor, cuando de verdad sonó), y devuelve el micrófono limpio con
/// [Cancelador::latencia_muestras] de retraso.
pub struct Cancelador {
    cfg: Config,
    fft: Fft,
    p: usize,
    // ---- la entrada a trozos de cualquier tamaño, por bloques
    mic_pendiente: Vec<f32>,
    ref_pendiente: Vec<f32>,
    salida: std::collections::VecDeque<f32>,
    // ---- la referencia
    historia: Vec<f32>,
    escrito: usize,
    retardo: usize,
    estimador: EstimadorDeRetardo,
    x: Vec<Vec<Complejo>>,
    cabeza: usize,
    pot_x: Vec<f32>,
    ref_cruda_previa: Vec<f32>,
    mic_previo: Vec<f32>,
    // ---- los filtros
    delante: Filtro,
    fondo: Filtro,
    s_delante: f32,
    s_fondo: f32,
    s_mic: f32,
    mejor_seguidos: u32,
    calentando: u32,
    // ---- la fuga (covarianzas de las potencias del error y del eco estimado)
    see: Vec<f32>,
    syy: Vec<f32>,
    rey: Vec<f32>,
    ryy: Vec<f32>,
    fuga: f32,
    fuga_directa: f32,
    voz_suma: f32,
    /// Bloques desde que el filtro cancelaba bien (más de 10 dB) por última vez.
    bien_hace: u32,
    voz_bloques: u32,
    dobles: u32,
    parece_doble: u32,
    fe_casilla: Vec<f32>,
    fy_casilla: Vec<f32>,
    fuga_casilla: Vec<f32>,
    fuga_usada: Vec<f32>,
    // ---- el resto
    supresor: supresor::Supresor,
    agc: Option<agc::Agc>,
    // ---- para medir
    erle_d: f32,
    erle_e: f32,
    erle_o: f32,
    d_previo: f32,
    est: Estadisticas,
    // ---- de trabajo
    t_real: Vec<f32>,
    t_esp: Vec<Complejo>,
    t_y: Vec<Complejo>,
    t_e: Vec<Complejo>,
    paso: Vec<f32>,
    pe_fon: Vec<f32>,
    py_fon: Vec<f32>,
    y_del: Vec<f32>,
    e_del: Vec<f32>,
    e_fon: Vec<f32>,
    limpio: Vec<f32>,
}

impl Cancelador {
    pub fn nuevo(cfg: Config) -> Result<Self, Error> {
        if cfg.hercios != HERCIOS {
            return Err(Error::Hercios(cfg.hercios));
        }
        let b = BLOQUE;
        let n = 2 * b;
        let casillas = b + 1;
        let p = ((cfg.cola_ms as usize * cfg.hercios as usize / 1000).div_ceil(b)).clamp(2, 64);
        let largo_historia = (retardo::MAX_RETARDO + 4) * b;
        let retardo_inicial = (cfg.retardo_inicial_ms as usize * cfg.hercios as usize / 1000).min((retardo::MAX_RETARDO - 1) * b);
        let mut salida = std::collections::VecDeque::with_capacity(8 * b);
        // Un bloque de ceros delante: así siempre hay tantas muestras limpias como se dan (ver latencia_muestras).
        salida.extend(std::iter::repeat_n(0.0, b));
        Ok(Cancelador {
            fft: Fft::nueva(n),
            p,
            mic_pendiente: Vec::with_capacity(b),
            ref_pendiente: Vec::with_capacity(b),
            salida,
            historia: vec![0.0; largo_historia],
            escrito: 0,
            retardo: retardo_inicial,
            estimador: EstimadorDeRetardo::nuevo(n, cfg.hercios),
            x: vec![vec![Complejo::CERO; casillas]; p],
            cabeza: 0,
            pot_x: vec![0.0; casillas],
            ref_cruda_previa: vec![0.0; b],
            mic_previo: vec![0.0; b],
            delante: Filtro::nuevo(p, casillas),
            fondo: Filtro::nuevo(p, casillas),
            s_delante: 0.0,
            s_fondo: 0.0,
            s_mic: 0.0,
            mejor_seguidos: 0,
            calentando: 0,
            see: vec![0.0; casillas],
            syy: vec![0.0; casillas],
            rey: vec![0.0; casillas],
            ryy: vec![0.0; casillas],
            fuga: 0.5,
            fuga_directa: 0.5,
            voz_suma: 0.0,
            bien_hace: u32::MAX,
            voz_bloques: 0,
            dobles: 0,
            parece_doble: 0,
            fe_casilla: vec![0.0; casillas],
            fy_casilla: vec![0.0; casillas],
            fuga_casilla: vec![0.5; casillas],
            fuga_usada: vec![0.0; casillas],
            supresor: supresor::Supresor::nuevo(b, cfg.hercios, cfg.supresion, cfg.ruido),
            agc: if cfg.agc { Some(agc::Agc::nuevo(cfg.agc_max_db)) } else { None },
            erle_d: 0.0,
            erle_e: 0.0,
            erle_o: 0.0,
            d_previo: 0.0,
            est: Estadisticas::default(),
            t_real: vec![0.0; n],
            t_esp: vec![Complejo::CERO; n],
            t_y: vec![Complejo::CERO; n],
            t_e: vec![Complejo::CERO; n],
            paso: vec![0.0; casillas],
            pe_fon: vec![0.0; casillas],
            py_fon: vec![0.0; casillas],
            y_del: vec![0.0; b],
            e_del: vec![0.0; b],
            e_fon: vec![0.0; b],
            limpio: vec![0.0; b],
            cfg,
        })
    }

    /// Lo que la salida va por detrás de la entrada (en muestras): dos bloques (16 ms).
    pub fn latencia_muestras(&self) -> usize {
        2 * BLOQUE
    }

    /// El retardo que se usa ahora (en muestras).
    pub fn retardo_muestras(&self) -> usize {
        self.retardo
    }

    /// Fija el retardo a mano (en muestras; p. ej. el que se midió en una sesión anterior) y reinicia el filtro.
    pub fn fijar_retardo(&mut self, muestras: usize) {
        self.retardo = muestras.min((retardo::MAX_RETARDO - 1) * BLOQUE);
        self.reiniciar_filtros();
    }

    pub fn estadisticas(&self) -> Estadisticas {
        self.est
    }

    /// Cambia cuánto suprime (p. ej. con cascos, [Supresion::Ninguna]).
    pub fn poner_supresion(&mut self, s: Supresion) {
        self.supresor.supresion = s;
        self.cfg.supresion = s;
    }

    /// Olvida lo aprendido (otro altavoz, otra sala): el filtro, la fuga y el retardo medido.
    pub fn reiniciar(&mut self) {
        self.reiniciar_filtros();
        self.estimador.reiniciar();
        self.retardo = (self.cfg.retardo_inicial_ms as usize * self.cfg.hercios as usize / 1000).min((retardo::MAX_RETARDO - 1) * BLOQUE);
        self.est = Estadisticas::default();
    }

    fn reiniciar_filtros(&mut self) {
        self.delante.poner_a_cero();
        self.fondo.poner_a_cero();
        self.x.iter_mut().for_each(|v| v.iter_mut().for_each(|c| *c = Complejo::CERO));
        self.s_delante = 0.0;
        self.s_fondo = 0.0;
        self.s_mic = 0.0;
        self.mejor_seguidos = 0;
        self.calentando = 0;
        self.fuga = 0.5;
        self.fuga_directa = 0.5;
        self.parece_doble = 0;
        self.fe_casilla.iter_mut().for_each(|v| *v = 0.0);
        self.fy_casilla.iter_mut().for_each(|v| *v = 0.0);
        self.fuga_casilla.iter_mut().for_each(|v| *v = 0.5);
        self.see.iter_mut().for_each(|v| *v = 0.0);
        self.syy.iter_mut().for_each(|v| *v = 0.0);
        self.rey.iter_mut().for_each(|v| *v = 0.0);
        self.ryy.iter_mut().for_each(|v| *v = 0.0);
        self.erle_d = 0.0;
        self.erle_e = 0.0;
        self.erle_o = 0.0;
        self.supresor.reiniciar_eco();
        self.est.reinicios += 1;
        // Lo medido era del filtro de antes: hasta volver a aprender, no es de fiar.
        self.est.erle_db = 0.0;
        self.est.erle_total_db = 0.0;
    }

    /// **Limpia** `mic` (16 bits) con `referencia` (lo que sonaba en ese mismo rato; `None`: nada sonaba) y deja en
    /// `salida` tantas muestras como se dieron, con [Cancelador::latencia_muestras] de retraso. Los tres, del mismo
    /// largo (cualquiera).
    pub fn procesar(&mut self, mic: &[i16], referencia: Option<&[i16]>, salida: &mut [i16]) {
        let n = mic.len().min(salida.len());
        self.voz_suma = 0.0;
        self.voz_bloques = 0;
        self.dobles = 0;
        for i in 0..n {
            self.mic_pendiente.push(mic[i] as f32 / 32768.0);
            self.ref_pendiente.push(referencia.and_then(|r| r.get(i)).map(|&v| v as f32 / 32768.0).unwrap_or(0.0));
            if self.mic_pendiente.len() == BLOQUE {
                self.bloque_entero();
            }
        }
        if self.voz_bloques > 0 {
            self.est.voz_cercana = self.voz_suma / self.voz_bloques as f32;
            self.est.doble_habla = self.dobles * 2 > self.voz_bloques;
        }
        for s in salida.iter_mut().take(n) {
            let v = self.salida.pop_front().unwrap_or(0.0);
            *s = (v * 32768.0).round().clamp(-32768.0, 32767.0) as i16;
        }
    }

    /// Lo mismo en coma flotante (−1..1).
    pub fn procesar_f32(&mut self, mic: &[f32], referencia: Option<&[f32]>, salida: &mut [f32]) {
        let n = mic.len().min(salida.len());
        self.voz_suma = 0.0;
        self.voz_bloques = 0;
        self.dobles = 0;
        for i in 0..n {
            self.mic_pendiente.push(mic[i]);
            self.ref_pendiente.push(referencia.and_then(|r| r.get(i)).copied().unwrap_or(0.0));
            if self.mic_pendiente.len() == BLOQUE {
                self.bloque_entero();
            }
        }
        if self.voz_bloques > 0 {
            self.est.voz_cercana = self.voz_suma / self.voz_bloques as f32;
            self.est.doble_habla = self.dobles * 2 > self.voz_bloques;
        }
        for s in salida.iter_mut().take(n) {
            *s = self.salida.pop_front().unwrap_or(0.0);
        }
    }

    fn bloque_entero(&mut self) {
        let mic: Vec<f32> = std::mem::take(&mut self.mic_pendiente);
        let referencia: Vec<f32> = std::mem::take(&mut self.ref_pendiente);
        self.bloque(&mic, &referencia);
        self.mic_pendiente = mic;
        self.mic_pendiente.clear();
        self.ref_pendiente = referencia;
        self.ref_pendiente.clear();
    }

    /// El espectro de `x` (B muestras) con B ceros delante: el del error y el del eco estimado, comparables.
    fn espectro_de_bloque(&self, x: &[f32], esp: &mut [Complejo]) {
        let b = BLOQUE;
        let mut t = [0.0f32; 2 * BLOQUE];
        t[b..].copy_from_slice(x);
        self.fft.de_real(&t, esp);
    }

    /// Un bloque de [BLOQUE] muestras.
    fn bloque(&mut self, d: &[f32], r: &[f32]) {
        let b = BLOQUE;
        let n = 2 * b;
        let casillas = b + 1;
        self.est.bloques += 1;
        self.bien_hace = self.bien_hace.saturating_add(1);
        // ---- la referencia, a la historia
        let h = self.historia.len();
        for &v in r {
            self.historia[self.escrito % h] = v;
            self.escrito += 1;
        }
        // ---- el retardo (con la referencia sin retrasar)
        let pot_d: f32 = d.iter().map(|v| v * v).sum::<f32>() / b as f32;
        let pot_r: f32 = r.iter().map(|v| v * v).sum::<f32>() / b as f32;
        if self.cfg.retardo_automatico {
            self.t_real[..b].copy_from_slice(&self.ref_cruda_previa);
            self.t_real[b..].copy_from_slice(r);
            self.fft.de_real(&self.t_real, &mut self.t_esp);
            let pr: Vec<f32> = self.t_esp[..casillas].iter().map(|c| c.norma2()).collect();
            self.t_real[..b].copy_from_slice(&self.mic_previo);
            self.t_real[b..].copy_from_slice(d);
            self.fft.de_real(&self.t_real, &mut self.t_esp);
            let pm: Vec<f32> = self.t_esp[..casillas].iter().map(|c| c.norma2()).collect();
            if self.estimador.bloque(&pr, &pm, pot_r > REFERENCIA_ACTIVA) {
                if let Some(l) = self.estimador.retardo {
                    // Solo si el eco se sale de lo que cubre bien el filtro: antes de la referencia retrasada (no
                    // causal) o pasado el primer cuarto del filtro (le faltaría cola). Dentro, el filtro ya lo sigue: reiniciarlo sería peor.
                    let llega = l * b;
                    let nuevo = l.saturating_sub(MARGEN_DE_RETARDO) * b;
                    // Y nunca si el filtro ya cancela bien (más de 10 dB): el retardo que usa vale, aunque la medida
                    // baile un bloque o dos.
                    let cancela_bien = self.s_mic > 0.0 && self.s_delante < 0.1 * self.s_mic;
                    // Con el filtro bien hace poco (menos de 5 s), solo un desajuste grande (la mitad del filtro): lo pequeño
                    // suele ser la voz del usuario encima, que ensucia la medida. Si nunca fue bien, ya con un cuarto.
                    let tope = if self.bien_hace < 625 { self.p * b / 2 } else { self.p * b / 4 };
                    if !cancela_bien && (llega < self.retardo + 2 * b || llega > self.retardo + tope) {
                        self.retardo = nuevo;
                        self.reiniciar_filtros();
                    }
                }
            }
        }
        self.ref_cruda_previa.copy_from_slice(r);
        self.mic_previo.copy_from_slice(d);

        // ---- el espectro de la referencia retrasada: [bloque anterior, este bloque], acabando `retardo` antes
        let fin = self.escrito.saturating_sub(self.retardo);
        for i in 0..n {
            let t = fin as isize - n as isize + i as isize;
            self.t_real[i] = if t < 0 || (self.escrito - t as usize) > h { 0.0 } else { self.historia[t as usize % h] };
        }
        self.cabeza = (self.cabeza + 1) % self.p;
        self.fft.de_real(&self.t_real, &mut self.t_esp);
        self.x[self.cabeza].copy_from_slice(&self.t_esp[..casillas]);
        let mut pot_total = 0.0f32;
        for k in 0..casillas {
            let mut s = 0.0;
            for xp in &self.x {
                s += xp[k].norma2();
            }
            self.pot_x[k] = s;
            pot_total += s;
        }
        // La referencia (o su cola) está en el filtro: potencia por muestra aproximada.
        let eco_activo = pot_total / (n as f32 * b as f32 * self.p as f32) > REFERENCIA_ACTIVA;
        self.est.eco_activo = eco_activo;

        // ---- los dos filtros
        self.delante.estimar(&self.x, self.cabeza, &mut self.t_y);
        self.fft.a_real(&mut self.t_y, &mut self.t_real);
        for i in 0..b {
            self.y_del[i] = self.t_real[b + i];
            self.e_del[i] = d[i] - self.y_del[i];
        }
        self.fondo.estimar(&self.x, self.cabeza, &mut self.t_y);
        self.fft.a_real(&mut self.t_y, &mut self.t_real);
        for i in 0..b {
            self.e_fon[i] = d[i] - self.t_real[b + i];
        }
        let ed: f32 = d.iter().map(|v| v * v).sum();
        let ef: f32 = self.e_del.iter().map(|v| v * v).sum();
        let eb: f32 = self.e_fon.iter().map(|v| v * v).sum();

        // ---- el error y el eco estimado (la parte válida, con B ceros delante), en frecuencia: del de delante para la
        // fuga, del de fondo para su paso
        let mut ee_del = std::mem::take(&mut self.t_e);
        let mut yy_del = std::mem::take(&mut self.t_y);
        self.espectro_de_bloque(&self.e_del.clone(), &mut ee_del);
        self.espectro_de_bloque(&self.y_del.clone(), &mut yy_del);
        if eco_activo {
            // La fuga: la covarianza de |E|² y |Y|² sobre la varianza de |Y|² (la voz cercana no está correlada con Y,
            // así que la habla doble no la infla).
            let mut num = 0.0f32;
            let mut den = 0.0f32;
            for k in 1..casillas {
                let pe = ee_del[k].norma2();
                let py = yy_del[k].norma2();
                self.see[k] += 0.02 * (pe - self.see[k]);
                self.syy[k] += 0.02 * (py - self.syy[k]);
                let de = pe - self.see[k];
                let dy = py - self.syy[k];
                self.rey[k] += 0.02 * (de * dy - self.rey[k]);
                self.ryy[k] += 0.02 * (dy * dy - self.ryy[k]);
                num += self.rey[k];
                den += self.ryy[k];
            }
            if den > 1e-12 && self.calentando > 60 {
                let f = (num / den).clamp(1e-4, 1.0);
                self.fuga += 0.1 * (f - self.fuga);
            }
            // La fuga medida directamente (|E|²/|Y|² en la banda), solo cuando el error no es mucho más de lo que
            // se espera del eco que queda (si lo es, habla el usuario); si eso dura más de 2 s seguidos, es que el
            // eco cambió y se vuelve a medir igual.
            let (mut pe, mut py) = (0.0f32, 0.0f32);
            for k in 2..casillas.min(110) {
                pe += ee_del[k].norma2();
                py += yy_del[k].norma2();
            }
            if py > 1e-7 * (n * b) as f32 {
                let r = (pe / py).clamp(1e-4, 1.0);
                if r < 4.0 * self.fuga_directa || self.parece_doble > 250 {
                    self.fuga_directa = (self.fuga_directa.ln() + 0.05 * (r.ln() - self.fuga_directa.ln())).exp();
                    self.parece_doble = 0;
                    // Y casilla a casilla (la fuga no es igual en todas: donde el filtro modela peor queda más eco).
                    for k in 0..casillas {
                        self.fe_casilla[k] = 0.9 * self.fe_casilla[k] + 0.1 * ee_del[k].norma2();
                        self.fy_casilla[k] = 0.9 * self.fy_casilla[k] + 0.1 * yy_del[k].norma2();
                        self.fuga_casilla[k] = if self.fy_casilla[k] > 1e-9 { (self.fe_casilla[k] / self.fy_casilla[k]).clamp(1e-4, 1.0) } else { self.fuga_directa };
                    }
                } else {
                    self.parece_doble += 1;
                }
            }
        }
        let y_fon: Vec<f32> = (0..b).map(|i| d[i] - self.e_fon[i]).collect();
        let mut ee_fon = vec![Complejo::CERO; n];
        let mut yy_fon = vec![Complejo::CERO; n];
        self.espectro_de_bloque(&self.e_fon.clone(), &mut ee_fon);
        self.espectro_de_bloque(&y_fon, &mut yy_fon);
        self.t_e = ee_del;
        self.t_y = yy_del;

        if eco_activo {
            self.calentando = self.calentando.saturating_add(1);
            // Mientras cancela poco (menos de 6 dB), paso fijo; luego, el paso óptimo por casilla según la fuga (en
            // habla doble |E|² crece con la voz del usuario y el paso se encoge solo).
            let cancela = self.s_mic > 0.0 && self.s_fondo < 0.25 * self.s_mic;
            for k in 0..casillas {
                let norma = self.pot_x[k] + 1e-6 * (self.p * n) as f32;
                self.pe_fon[k] = 0.5 * self.pe_fon[k] + 0.5 * ee_fon[k].norma2();
                self.py_fon[k] = 0.5 * self.py_fon[k] + 0.5 * yy_fon[k].norma2();
                let mu = if !cancela || self.calentando < 40 {
                    PASO_FIJO
                } else {
                    (self.fuga.max(self.fuga_directa) * self.py_fon[k] / (self.pe_fon[k] + 1e-12)).clamp(PASO_MINIMO, PASO_MAXIMO)
                };
                self.paso[k] = mu / norma;
            }
            self.fondo.adaptar(&self.x, self.cabeza, &ee_fon, &self.paso);
            self.fondo.restringir(&self.fft, RESTRINGIDAS_POR_BLOQUE, &mut self.t_esp, &mut self.t_real);

            // ---- dos filtros: ¿copiar el de fondo, o volver a partir del de delante?
            self.s_mic = 0.6 * self.s_mic + 0.4 * ed;
            self.s_delante = 0.6 * self.s_delante + 0.4 * ef;
            self.s_fondo = 0.6 * self.s_fondo + 0.4 * eb;
            if self.s_delante < 0.1 * self.s_mic {
                self.bien_hace = 0;
            }
            if self.s_fondo < 0.7 * self.s_delante && self.s_fondo < self.s_mic {
                self.mejor_seguidos += 1;
                if self.mejor_seguidos >= 3 {
                    self.delante.copiar_de(&self.fondo);
                    self.s_delante = self.s_fondo;
                    self.mejor_seguidos = 0;
                    self.est.copias += 1;
                }
            } else {
                self.mejor_seguidos = 0;
            }
            if self.s_fondo > 4.0 * self.s_delante && self.s_fondo > 2.0 * self.s_mic {
                self.fondo.copiar_de(&self.delante);
                self.s_fondo = self.s_delante;
            }
            // Un filtro con energía absurda se descarta.
            if !self.delante.energia().is_finite() || !self.fondo.energia().is_finite() {
                self.reiniciar_filtros();
            }
        }

        // ---- el supresor y el AGC
        let mut limpio = std::mem::take(&mut self.limpio);
        let activo = eco_activo || self.supresor.eco_residual > 0.0;
        for k in 0..casillas {
            self.fuga_usada[k] = if activo { self.fuga_directa.max(self.fuga_casilla[k]) } else { 0.0 };
        }
        self.supresor.trama(&self.fft, &self.e_del, &self.y_del, &self.fuga_usada, &mut limpio);
        let voz = self.supresor.voz_cercana > UMBRAL_VOZ_CERCANA && self.supresor.potencia_salida > 1e-7;
        if let Some(a) = self.agc.as_mut() {
            a.bloque(&mut limpio, voz);
        }
        let po: f32 = limpio.iter().map(|v| v * v).sum();
        self.salida.extend(limpio.iter().copied());
        self.limpio = limpio;

        // ---- para medir
        let doble = eco_activo && self.supresor.voz_cercana > UMBRAL_VOZ_CERCANA;
        if eco_activo && !doble && self.calentando > 10 {
            self.erle_d = 0.9 * self.erle_d + 0.1 * ed;
            self.erle_e = 0.9 * self.erle_e + 0.1 * ef;
            // La salida va un bloque por detrás.
            self.erle_o = 0.9 * self.erle_o + 0.1 * po;
        }
        let e = &mut self.est;
        if self.erle_d > 0.0 {
            e.erle_db = 10.0 * (self.erle_d / self.erle_e.max(1e-12)).log10();
            e.erle_total_db = 10.0 * (self.erle_d / self.erle_o.max(1e-12)).log10();
        }
        e.retardo_ms = self.retardo as f32 * 1000.0 / self.cfg.hercios as f32;
        e.retardo_medido = self.estimador.retardo.is_some();
        e.fuga = self.fuga_directa;
        self.voz_suma += self.supresor.voz_cercana;
        self.voz_bloques += 1;
        if doble {
            self.dobles += 1;
        }
        e.eco_residual_dbfs = dbfs(self.supresor.eco_residual);
        e.ruido_dbfs = dbfs(self.supresor.potencia_ruido);
        e.salida_dbfs = dbfs(self.supresor.potencia_salida);
        e.microfono_dbfs = dbfs(pot_d);
        self.d_previo = ed;
    }
}
