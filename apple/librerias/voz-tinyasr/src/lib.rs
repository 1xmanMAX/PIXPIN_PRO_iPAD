//! **TinyASR en PinDesk** (31-dic-2026): lo que la app necesita del motor de voz `tinyasr/` (Apache-2.0, sin tocar).
//!
//! - [`Voz`]: un modelo abierto; pasa a texto una **frase entera** ([`Voz::frase`]) o un archivo a trozos ([`Archivo`]),
//!   con el tiempo de cada palabra.
//! - [`Cortador`]: del micrófono a frases enteras: Silero VAD dice cuándo se habla y la pausa cierra la frase.
//! - El puente de la app es `nucleo/pixpin-nucleo/src/oido.rs` (en Android, JNI).

pub mod cortador;
pub mod dos;

pub use cortador::{Cortador, Frase};
use std::sync::Arc;
pub use tinyasr::{Word, lid};
use tinyasr::{Models, Transcription};

pub const HERCIOS: usize = 16_000;

/// Un modelo de voz abierto.
pub struct Voz(Arc<Models>);

impl Voz {
    /// [`hilos`]: los núcleos rápidos del aparato.
    pub fn abrir(modelo: &str, vad: &str, hilos: usize) -> Result<Voz, String> {
        let mut m = Models::load_file(modelo, vad).map_err(str::to_string)?;
        m.set_threads(hilos.clamp(1, 4));
        Ok(Voz(Arc::new(m)))
    }

    pub fn idiomas(&self) -> Vec<String> {
        self.0.langs().iter().map(|l| l.to_string()).collect()
    }

    /// **Una frase entera** (ya acabada): se oye toda antes de escribir. `pista`: palabras que pueden salir, por líneas.
    pub fn frase(&self, pcm: &[f32], idioma: &str, haz: usize, pista: &str) -> Result<Vec<Word>, String> {
        let mut t = Transcription::new(&self.0, idioma, haz)?;
        poner_pista(&mut t, pista);
        t.push(pcm);
        t.finish();
        Ok(t.flatten().collect())
    }

    /// **Un archivo a trozos**: memoria fija dure lo que dure.
    pub fn archivo(&self, idioma: &str, haz: usize, pista: &str) -> Result<Archivo, String> {
        let modelos = self.0.clone();
        // SAFETY: `t` presta de lo que guarda `_modelos` (un Arc, que no se mueve) y se suelta antes: los campos se
        // sueltan en el orden en que están escritos. No sale de aquí.
        let prestado: &'static Models = unsafe { &*Arc::as_ptr(&modelos) };
        let mut t = Transcription::new(prestado, idioma, haz)?;
        poner_pista(&mut t, pista);
        Ok(Archivo { t, _modelos: modelos })
    }
}

fn poner_pista(t: &mut Transcription, pista: &str) {
    let v: Vec<&str> = pista.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    if !v.is_empty() {
        t.set_context_phrases(&v, 0.0);
    }
}

/// Ver [`Voz::archivo`]. El orden de los campos importa.
pub struct Archivo {
    t: Transcription<'static>,
    _modelos: Arc<Models>,
}

impl Archivo {
    /// Más audio; devuelve las palabras que ya estén.
    pub fn dar(&mut self, pcm: &[f32]) -> Vec<Word> {
        self.t.push(pcm);
        self.sacar()
    }

    /// Se acabó el audio: lo que falte.
    pub fn acabar(&mut self) -> Vec<Word> {
        self.t.finish();
        self.sacar()
    }

    fn sacar(&mut self) -> Vec<Word> {
        let mut v = Vec::new();
        while let Some(p) = self.t.next() {
            v.extend(p);
        }
        v
    }
}

/// **Las palabras, por líneas**: `desdeMs \t hastaMs \t 0|1 (pegada a la anterior) \t texto`.
pub fn lineas(p: &[Word]) -> String {
    let ms = |s: f32| (s.max(0.0) * 1000.0).round() as i64;
    p.iter()
        .map(|w| format!("{}\t{}\t{}\t{}\n", ms(w.start), ms(w.end), w.join as u8, w.text.replace(['\t', '\n', '\r'], " ")))
        .collect()
}

pub fn a_f32(pcm: &[i16]) -> Vec<f32> {
    pcm.iter().map(|&x| x as f32 / 32_768.0).collect()
}
