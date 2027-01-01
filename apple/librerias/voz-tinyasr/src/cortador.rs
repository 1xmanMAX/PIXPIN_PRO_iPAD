//! **Del micrófono a frases enteras**: se habla, se hace una pausa y sale la frase (su audio), lista para pasarla a texto.
//!
//! Silero VAD mira cada 32 ms. La voz empieza por encima de [`VOZ`] y acaba tras [`Cortador::nuevo`]`(pausa_ms)` por
//! debajo de [`CALLADO`]; se guarda un poco de antes y de después para no comerse la primera ni la última sílaba. Una
//! frase muy larga se cierra en la primera pausa corta o, si no la hay, en [`MAXIMO_S`]. Lo que dura menos de
//! [`MINIMO_MS`] de voz (un golpe, una tecla) no es una frase.

use tinyasr::{Vad, VadState};

pub const TROZO: usize = 512;
const MS_TROZO: usize = 32;
pub const VOZ: f32 = 0.5;
pub const CALLADO: f32 = 0.35;
const ANTES: usize = 10; // trozos (320 ms)
const DESPUES: usize = 7; // trozos (224 ms)
const MINIMO_MS: usize = 160;
const LARGA_S: usize = 12;
const PAUSA_CORTA_MS: usize = 260;
const MAXIMO_S: usize = 19;

/// Una frase cerrada: su audio y dónde empieza (muestras desde que se creó el cortador).
pub struct Frase {
    pub desde: u64,
    pub audio: Vec<f32>,
}

pub struct Cortador {
    vad: Vad,
    estado: VadState,
    pausa: usize, // trozos
    resto: Vec<f32>,
    /// Lo que se guarda: la frase a medias o, sin ella, los últimos [`ANTES`] trozos.
    audio: Vec<f32>,
    desde: u64,
    hablando: bool,
    con_voz: usize,
    callados: usize,
}

impl Cortador {
    pub fn nuevo(silero: &[u8], pausa_ms: usize) -> Result<Cortador, String> {
        let vad = Vad::from_onnx(silero).map_err(str::to_string)?;
        Ok(Cortador { vad, estado: VadState::new(), pausa: pausa_ms.div_ceil(MS_TROZO).max(4), resto: vec![], audio: vec![], desde: 0, hablando: false, con_voz: 0, callados: 0 })
    }

    /// Si ahora mismo se está hablando.
    pub fn hablando(&self) -> bool {
        self.hablando
    }

    pub fn dar(&mut self, pcm: &[f32]) -> Vec<Frase> {
        self.resto.extend_from_slice(pcm);
        let resto = std::mem::take(&mut self.resto);
        let mut v = Vec::new();
        let mut c = resto.chunks_exact(TROZO);
        for t in &mut c {
            v.extend(self.trozo(t));
        }
        self.resto = c.remainder().to_vec();
        v
    }

    /// Lo que quede a medias (al parar).
    pub fn acabar(&mut self) -> Option<Frase> {
        let r = std::mem::take(&mut self.resto);
        self.audio.extend(r);
        if self.hablando { self.cerrar() } else { None }
    }

    /// Lo que se lleva dicho de la frase que aún no acabó (solo en el iPad).
    pub fn a_medias(&self) -> Option<Frase> {
        self.hablando.then(|| Frase { desde: self.desde, audio: self.audio.clone() })
    }

    fn trozo(&mut self, t: &[f32]) -> Option<Frase> {
        let p = self.vad.chunk(&mut self.estado, t);
        self.audio.extend_from_slice(t);
        if !self.hablando {
            if p < VOZ {
                let sobra = self.audio.len().saturating_sub(ANTES * TROZO);
                self.audio.drain(..sobra);
                self.desde += sobra as u64;
                return None;
            }
            (self.hablando, self.con_voz, self.callados) = (true, 1, 0);
            return None;
        }
        if p >= VOZ || (p >= CALLADO && self.callados == 0) {
            self.con_voz += 1;
            self.callados = 0;
        } else {
            self.callados += 1;
        }
        let segundos = self.audio.len() / crate::HERCIOS;
        let larga = segundos >= LARGA_S && self.callados * MS_TROZO >= PAUSA_CORTA_MS;
        if self.callados >= self.pausa || larga || segundos >= MAXIMO_S { self.cerrar() } else { None }
    }

    fn cerrar(&mut self) -> Option<Frase> {
        let sobra = self.callados.saturating_sub(DESPUES) * TROZO;
        let fin = self.audio.len() - sobra.min(self.audio.len());
        let resto = self.audio.split_off(fin);
        let f = Frase { desde: self.desde, audio: std::mem::replace(&mut self.audio, resto) };
        self.desde += fin as u64;
        let vale = self.con_voz * MS_TROZO >= MINIMO_MS;
        (self.hablando, self.con_voz, self.callados) = (false, 0, 0);
        vale.then_some(f)
    }
}
