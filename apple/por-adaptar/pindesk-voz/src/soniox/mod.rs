//! **La voz en la nube de alta precision: Soniox en tiempo real** (Android
//! `deccefb7` y `b975f747`, `asistente/ProtocoloSoniox.kt`,
//! `TranscriptorEnStreaming.kt` y `NubeEnStreaming.kt`; el dueno: «que
//! entienda con precision, como el modo de voz de Claude o ChatGPT»).
//!
//! - [`protocolo`]: lo que se habla con Soniox
//!   (`wss://stt-rt.soniox.com/transcribe-websocket`, la clave en
//!   `Authorization: Bearer`): la configuracion, el audio en marcos binarios
//!   (PCM 16 bits, 16 kHz, mono, a su ritmo), `{"type":"finalize"}`, y lo que
//!   contesta (trozos con sus tiempos, fin de frase, errores).
//! - [`EnStreaming`]: la nube de cada frase hecha con un transcriptor en
//!   streaming: el audio entra segun se oye ([`EnStreaming::pcm`], el punto
//!   de enganche del microfono ya limpio de eco) y, al cerrarse una frase,
//!   [`EnStreaming::pedir`] hace definitivo lo oido y da el texto de los
//!   trozos que caen en esa frase. Si no puede (sin red, sin clave, Soniox
//!   falla, o el audio no le llego entero), `None`: quien la usa sigue con lo
//!   de siempre (el reconocedor del PC o el servidor), sin que se note.
//! - `red` (solo en Windows): la sesion de verdad, un WebSocket de WinHTTP, y
//!   [`probar`] para la clave de Ajustes.
//!
//! **La clave es la del usuario** (Ajustes › Agente › «Clave de Soniox»): la
//! guarda la app cifrada, como las de Claude y DeepSeek, y aqui solo llega
//! como texto para la cabecera. **Nunca** va al registro: lo que se apunta
//! pasa por [`protocolo::tapar`] (aunque Soniox la repita en un error). La
//! via del servidor de PinDesk (una clave temporal) queda apagada, como en
//! Android.

pub mod protocolo;
#[cfg(windows)]
mod red;

#[cfg(windows)]
pub use red::{Prueba, Soniox, probar};

use protocolo::{Opciones, Trozo};

/// Lo que cuenta una sesion en streaming (desde su hilo de la red).
#[derive(Debug, Clone, PartialEq)]
pub enum Evento {
    /// Ya conecto: lo guardado se mando.
    Abierta,
    /// Trozos nuevos: los definitivos llegan una vez y no cambian.
    Trozos(Vec<Trozo>),
    /// El proveedor dio la frase por acabada.
    FinDeFrase,
    /// Acabo lo pedido con `finalizar`: lo oido hasta ahi ya es definitivo.
    Finalizado,
    /// **Fallo**: `motivo` corto (sin la clave); `definitivo`: sin clave buena
    /// o sin cupo, no merece la pena volver a probar en esta sesion.
    Fallo { motivo: String, definitivo: bool },
    /// Se cerro: para mandar mas audio hay que abrir otra.
    Cerrada,
}

/// **Una sesion abierta** de un transcriptor en streaming.
pub trait Sesion: Send {
    /// `pcm` a 16 kHz mono; nunca bloquea (lo de antes de conectar se
    /// guarda).
    fn pcm(&mut self, pcm: &[i16]);
    /// Que lo oido hasta ahora pase a definitivo ya.
    fn finalizar(&mut self);
    /// Cierra (lo que falte por llegar se pierde).
    fn cerrar(&mut self);
    /// Si sigue viva (conectando o conectada).
    fn viva(&self) -> bool;
    /// Los ms de audio mandados (o guardados para mandar) desde que se abrio.
    fn ms_de_audio(&self) -> i64;
    /// Lo que conto desde la ultima vez.
    fn eventos(&mut self) -> Vec<Evento>;
}

/// **Un transcriptor en streaming** (hoy Soniox; otro proveedor entraria con
/// otra implementacion, sin tocar [`EnStreaming`]).
pub trait Transcriptor: Send {
    /// Para el registro.
    fn nombre(&self) -> &str;
    /// Abre una sesion: conecta de fondo y acepta audio al momento.
    fn abrir(&self, opciones: &Opciones) -> Box<dyn Sesion>;
}

/// Lo que se espera a `<fin>` desde que se cierra la frase (Soniox suele
/// tardar 200–500 ms).
pub const PLAZO_MS: i64 = 1_200;
/// Lo que se toma de antes del audio de la frase (pudo empezar un poco antes
/// de lo medido).
pub const MARGEN_MS: i64 = 400;
/// Lo que se guardan los trozos definitivos aun sin dar.
pub const GUARDAR_MS: i64 = 60_000;
/// Tras un fallo de la red, lo que se espera para volver a abrir.
pub const REINTENTO_MS: i64 = 5_000;

/// La frase que se espera: de que rato del audio de la sesion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Espera {
    desde_ms: i64,
    hasta_ms: i64,
    hecha: bool,
}

/// Como va una [`Espera`].
#[derive(Debug, Clone, PartialEq)]
pub enum Resultado {
    /// Aun no.
    Esperando,
    /// El texto de la frase y lo seguro que estaba (la peor confianza).
    Texto(String, Option<f64>),
    /// No se pudo: la frase va a lo de siempre.
    Nada(String),
}

/// **La nube de alta precision en el oido de siempre** (lo puro de
/// `NubeEnStreaming.kt`): se usa desde dos hilos (el del microfono da el
/// audio, el que pasa a texto pide cada frase), detras de un `Mutex`.
pub struct EnStreaming {
    transcriptor: Box<dyn Transcriptor>,
    opciones: Opciones,
    sesion: Option<Box<dyn Sesion>>,
    /// Los trozos definitivos de la sesion de ahora, aun sin dar.
    definitivos: Vec<Trozo>,
    espera: Option<Espera>,
    finalizado: bool,
    fallo: Option<String>,
    /// Tras un fallo definitivo (sin clave, sin cupo), por que.
    fuera: Option<String>,
    no_antes_de: i64,
    /// Lo que se apunta (ya sin la clave).
    pub registro: Vec<String>,
}

impl EnStreaming {
    pub fn nueva(transcriptor: Box<dyn Transcriptor>, opciones: Opciones) -> EnStreaming {
        EnStreaming {
            transcriptor,
            opciones,
            sesion: None,
            definitivos: Vec::new(),
            espera: None,
            finalizado: false,
            fallo: None,
            fuera: None,
            no_antes_de: i64::MIN / 2,
            registro: Vec::new(),
        }
    }

    /// Si ya no se usa (un fallo definitivo): todo va a lo de siempre.
    pub fn fuera_porque(&self) -> Option<&str> {
        self.fuera.as_deref()
    }

    /// Lo que se le da al abrir la proxima sesion (el vocabulario, lo de
    /// alrededor).
    pub fn poner_opciones(&mut self, o: Opciones) {
        self.opciones = o;
    }

    fn apuntar(&mut self, linea: String) {
        tracing::info!("{linea}");
        self.registro.push(linea);
        if self.registro.len() > 50 {
            self.registro.remove(0);
        }
    }

    /// Lo que conto la sesion, a lo de aqui.
    fn atender(&mut self, ahora_ms: i64) {
        let Some(s) = &mut self.sesion else {
            return;
        };
        for e in s.eventos() {
            match e {
                Evento::Trozos(t) => {
                    self.definitivos
                        .extend(t.into_iter().filter(|t| t.definitivo));
                    // Lo muy viejo no se va a pedir nunca.
                    if let Some(ultimo) = self.definitivos.last().map(|t| t.hasta_ms) {
                        self.definitivos
                            .retain(|t| t.hasta_ms < 0 || t.hasta_ms >= ultimo - GUARDAR_MS);
                    }
                }
                Evento::Finalizado => self.finalizado = true,
                Evento::Fallo { motivo, definitivo } => {
                    self.no_antes_de = ahora_ms + REINTENTO_MS;
                    let nombre = self.transcriptor.nombre().to_string();
                    self.apuntar(format!(
                        "{nombre}: {motivo}{}",
                        if definitivo {
                            " (no se vuelve a probar en esta sesion)"
                        } else {
                            ""
                        }
                    ));
                    if definitivo {
                        self.fuera = Some(motivo.clone());
                    }
                    self.fallo = Some(motivo);
                }
                Evento::Abierta | Evento::FinDeFrase => {}
                Evento::Cerrada => {
                    if self.fallo.is_none() {
                        self.fallo = Some("se cerro antes de acabar".into());
                    }
                }
            }
        }
    }

    /// **El audio segun se oye** (16 kHz, mono; ya sin el eco), en `ahora_ms`
    /// (el reloj del que llama, para los reintentos). Abre la sesion con el
    /// primer audio, y otra si la de antes se cerro.
    pub fn pcm(&mut self, pcm: &[i16], ahora_ms: i64) {
        if pcm.is_empty() || self.fuera.is_some() {
            return;
        }
        self.atender(ahora_ms);
        let viva = self.sesion.as_ref().is_some_and(|s| s.viva());
        if !viva {
            if ahora_ms < self.no_antes_de || self.espera.is_some_and(|e| !e.hecha) {
                return;
            }
            self.definitivos.clear();
            self.fallo = None;
            self.finalizado = false;
            let s = self.transcriptor.abrir(&self.opciones);
            let n = self.opciones.terminos.len();
            let nombre = self.transcriptor.nombre().to_string();
            self.apuntar(format!(
                "{nombre}: sesion nueva ({n} terminos de vocabulario)"
            ));
            self.sesion = Some(s);
        }
        if let Some(s) = &mut self.sesion {
            s.pcm(pcm);
        }
    }

    /// **Se cerro una frase** de `ms_frase` de audio: se hace definitivo lo
    /// oido. `false` si el streaming no la tiene (no hay sesion, o el audio
    /// no le llego casi entero): va a lo de siempre.
    pub fn pedir(&mut self, ms_frase: i64, ahora_ms: i64) -> bool {
        self.atender(ahora_ms);
        let Some(s) = self.sesion.as_mut().filter(|s| s.viva()) else {
            return false;
        };
        if self.fuera.is_some() {
            return false;
        }
        let hasta = s.ms_de_audio();
        if hasta < ms_frase * 7 / 10 {
            return false;
        }
        self.espera = Some(Espera {
            desde_ms: (hasta - ms_frase - MARGEN_MS).max(0),
            hasta_ms: hasta,
            hecha: false,
        });
        self.finalizado = false;
        self.fallo = None;
        s.finalizar();
        true
    }

    /// **Como va la frase pedida**: el texto en cuanto llega `<fin>`; con
    /// `plazo_pasado`, lo que haya.
    pub fn resultado(&mut self, plazo_pasado: bool, ahora_ms: i64) -> Resultado {
        self.atender(ahora_ms);
        let Some(e) = self.espera.filter(|e| !e.hecha) else {
            return Resultado::Nada("no se pidio nada".into());
        };
        if !(self.finalizado || plazo_pasado || self.fallo.is_some()) {
            return Resultado::Esperando;
        }
        if let Some(x) = &mut self.espera {
            x.hecha = true;
        }
        match self.dar(e) {
            Some((t, c)) => {
                let nombre = self.transcriptor.nombre().to_string();
                self.apuntar(format!("{nombre}: frase de {} letras", t.chars().count()));
                Resultado::Texto(t, c)
            }
            None if self.finalizado && self.fallo.is_none() => {
                Resultado::Texto(String::new(), None)
            }
            None => Resultado::Nada(match &self.fallo {
                Some(f) => f.clone(),
                None => format!("no contesto en {PLAZO_MS} ms"),
            }),
        }
    }

    /// Los trozos de la frase de `e`; se quitan los ya dados.
    fn dar(&mut self, e: Espera) -> Option<(String, Option<f64>)> {
        let suyos: Vec<Trozo> = self
            .definitivos
            .iter()
            .filter(|t| t.hasta_ms < 0 || t.hasta_ms > e.desde_ms)
            .filter(|t| t.desde_ms < 0 || t.desde_ms <= e.hasta_ms)
            .cloned()
            .collect();
        // Lo de antes de la frase (su eco, lo ya dado) y lo de la frase,
        // fuera: lo que siga es de la siguiente.
        self.definitivos
            .retain(|t| !(t.hasta_ms < 0 || t.desde_ms <= e.hasta_ms));
        let texto = protocolo::texto(&suyos);
        if texto.is_empty() {
            return None;
        }
        let confianza = suyos
            .iter()
            .filter_map(|t| t.confianza)
            .min_by(|a, b| a.total_cmp(b));
        Some((texto, confianza))
    }

    /// **Cierra la sesion** (al soltar la sesion de voz).
    pub fn soltar(&mut self) {
        if let Some(mut s) = self.sesion.take() {
            s.cerrar();
        }
    }
}

impl Drop for EnStreaming {
    fn drop(&mut self) {
        self.soltar();
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `NubeEnStreamingTest.kt`, con un transcriptor de mentira.
    use super::*;
    use std::sync::{Arc, Mutex};

    #[derive(Default)]
    struct Mentira {
        muestras: i64,
        viva: bool,
        pendientes: Vec<Evento>,
        /// Lo que dice al finalizar (palabras en lo ultimo del audio).
        palabras: Vec<&'static str>,
        fallar: Option<(String, bool)>,
        mudo: bool,
    }

    struct SesionDeMentira(Arc<Mutex<Mentira>>);

    impl Sesion for SesionDeMentira {
        fn pcm(&mut self, pcm: &[i16]) {
            self.0.lock().unwrap().muestras += pcm.len() as i64;
        }
        fn finalizar(&mut self) {
            let mut m = self.0.lock().unwrap();
            if m.mudo {
                return;
            }
            let ms = m.muestras / 16;
            let n = m.palabras.len() as i64;
            let trozos: Vec<Trozo> = m
                .palabras
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let desde = (ms - 200 * (n - i as i64)).max(0);
                    Trozo {
                        texto: (*p).to_string(),
                        desde_ms: desde,
                        hasta_ms: desde + 180,
                        confianza: Some(if i == 1 { 0.71 } else { 0.97 }),
                        definitivo: true,
                        idioma: Some("es".into()),
                    }
                })
                .collect();
            m.pendientes.push(Evento::Trozos(trozos));
            m.pendientes.push(Evento::Finalizado);
        }
        fn cerrar(&mut self) {
            self.0.lock().unwrap().viva = false;
        }
        fn viva(&self) -> bool {
            self.0.lock().unwrap().viva
        }
        fn ms_de_audio(&self) -> i64 {
            self.0.lock().unwrap().muestras / 16
        }
        fn eventos(&mut self) -> Vec<Evento> {
            let mut m = self.0.lock().unwrap();
            if let Some((motivo, definitivo)) = m.fallar.take() {
                m.viva = false;
                m.pendientes.push(Evento::Fallo { motivo, definitivo });
                m.pendientes.push(Evento::Cerrada);
            }
            std::mem::take(&mut m.pendientes)
        }
    }

    struct TranscriptorDeMentira(Arc<Mutex<Mentira>>, Arc<Mutex<u32>>);

    impl Transcriptor for TranscriptorDeMentira {
        fn nombre(&self) -> &str {
            "Soniox"
        }
        fn abrir(&self, _: &Opciones) -> Box<dyn Sesion> {
            *self.1.lock().unwrap() += 1;
            let mut m = self.0.lock().unwrap();
            m.viva = true;
            m.muestras = 0;
            Box::new(SesionDeMentira(Arc::clone(&self.0)))
        }
    }

    fn nube(m: Mentira) -> (EnStreaming, Arc<Mutex<Mentira>>, Arc<Mutex<u32>>) {
        let m = Arc::new(Mutex::new(m));
        let aperturas = Arc::new(Mutex::new(0));
        let t = TranscriptorDeMentira(Arc::clone(&m), Arc::clone(&aperturas));
        (
            EnStreaming::nueva(Box::new(t), Opciones::default()),
            m,
            aperturas,
        )
    }

    fn hablar(n: &mut EnStreaming, trozos: usize) {
        for k in 0..trozos {
            n.pcm(&[100; 1_600], k as i64 * 100);
        }
    }

    #[test]
    fn la_frase_vuelve_con_su_texto_y_su_confianza() {
        let (mut n, _, aperturas) = nube(Mentira {
            palabras: vec!["Busca", " el", " paper", " de", " DeepSeek"],
            ..Default::default()
        });
        hablar(&mut n, 20);
        assert!(n.pedir(1_500, 2_000));
        assert_eq!(
            n.resultado(false, 2_100),
            Resultado::Texto("Busca el paper de DeepSeek".into(), Some(0.71))
        );
        assert_eq!(*aperturas.lock().unwrap(), 1);
    }

    #[test]
    fn sin_clave_queda_fuera_y_la_frase_va_a_lo_de_siempre() {
        let (mut n, m, aperturas) = nube(Mentira::default());
        m.lock().unwrap().fallar = Some(("Soniox: unauthenticated".into(), true));
        hablar(&mut n, 3);
        assert!(n.fuera_porque().is_some());
        assert!(!n.pedir(200, 300));
        // No se vuelve a abrir.
        hablar(&mut n, 20);
        assert_eq!(*aperturas.lock().unwrap(), 1);
    }

    #[test]
    fn sin_red_se_reintenta_despues_y_la_frase_no_espera() {
        let (mut n, m, aperturas) = nube(Mentira::default());
        hablar(&mut n, 2);
        m.lock().unwrap().fallar = Some(("Soniox: sin conexion".into(), false));
        n.pcm(&[0; 1_600], 300);
        assert!(n.fuera_porque().is_none());
        assert!(!n.pedir(200, 400));
        n.pcm(&[0; 1_600], 1_000);
        assert_eq!(*aperturas.lock().unwrap(), 1);
        n.pcm(&[0; 1_600], 300 + REINTENTO_MS);
        assert_eq!(*aperturas.lock().unwrap(), 2);
    }

    #[test]
    fn si_el_streaming_no_tiene_el_audio_de_la_frase_va_a_lo_de_siempre() {
        let (mut n, _, _) = nube(Mentira::default());
        hablar(&mut n, 2);
        assert!(!n.pedir(3_000, 300));
    }

    #[test]
    fn si_no_contesta_a_tiempo_lo_de_otra_frase_no_se_cuela() {
        let (mut n, m, _) = nube(Mentira {
            mudo: true,
            ..Default::default()
        });
        hablar(&mut n, 20);
        assert!(n.pedir(1_500, 2_000));
        assert_eq!(n.resultado(false, 2_500), Resultado::Esperando);
        assert!(matches!(n.resultado(true, 3_300), Resultado::Nada(_)));
        // La siguiente frase, ya con respuesta: solo lo suyo.
        {
            let mut x = m.lock().unwrap();
            x.mudo = false;
            x.palabras = vec!["abre", " el", " plano"];
        }
        hablar(&mut n, 10);
        assert!(n.pedir(600, 3_400));
        assert_eq!(
            n.resultado(false, 3_500),
            Resultado::Texto("abre el plano".into(), Some(0.71))
        );
    }
}
