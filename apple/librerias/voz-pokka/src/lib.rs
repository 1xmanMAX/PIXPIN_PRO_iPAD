//! **La voz de PinDesk: Pokka Mini** (Apache-2.0, `pokka-core/`): texto a voz en
//! el aparato, frase a frase y sin esperar a tenerla entera, con la palabra que
//! suena en cada momento, y copiar una voz con unos segundos de grabacion.

pub mod texto;

use std::path::{Path, PathBuf};
use std::time::Instant;

use pokka_core::align::{AttentionCapture, LiveWordStream};
use pokka_core::mimi::MimiEncoder;
use pokka_core::{GenParams, PokkaFrontend, PokkaModel, StreamSilenceTrimmer, audio, chunking, filter_silence_stop, pool};

pub const HERCIOS: usize = 24_000;
/// Lo que mide una voz: 32 numeros cada 80 ms.
pub const ANCHO: usize = 32;

/// Las voces que trae: su nombre, su idioma y si es de mujer (`voces/CREDITOS.md`).
pub const VOCES: [(&str, &str, bool, &[u8]); 10] = [
    ("es", "es", true, include_bytes!("../voces/es.safetensors")),
    ("es-m", "es", false, include_bytes!("../voces/es-m.safetensors")),
    ("en-us-f", "en", true, include_bytes!("../voces/en-us-f.safetensors")),
    ("en-us-m", "en", false, include_bytes!("../voces/en-us-m.safetensors")),
    ("en-gb-f", "en", true, include_bytes!("../voces/en-gb-f.safetensors")),
    ("en-gb-m", "en", false, include_bytes!("../voces/en-gb-m.safetensors")),
    ("pt", "pt", false, include_bytes!("../voces/pt.safetensors")),
    ("fr", "fr", true, include_bytes!("../voces/fr.safetensors")),
    ("it", "it", true, include_bytes!("../voces/it.safetensors")),
    ("de", "de", false, include_bytes!("../voces/de.safetensors")),
];

/// Una de las voces que trae, por su nombre («es», «es-m», «en-us-f»…).
pub fn voz(nombre: &str) -> Result<Vec<f32>, String> {
    let v = VOCES.iter().find(|v| v.0 == nombre).ok_or_else(|| format!("no hay voz «{nombre}»"))?;
    pokka_core::safetensors::SafeTensors::parse(v.3)?.load_f32("voice_latents").map(|(_, d)| d)
}

/// Una palabra que suena: cuando (en muestras desde el principio) y donde esta
/// en el texto (en bytes).
#[derive(Debug, Clone, PartialEq)]
pub struct Palabra {
    pub muestra: usize,
    pub ini: usize,
    pub fin: usize,
}

/// El modelo abierto.
pub struct Habla {
    modelo: PokkaModel,
    frente: PokkaFrontend,
    carpeta: PathBuf,
}

/// Cuantas fichas (trozos de palabra) lleva lo que se dice de una vez: mas
/// largo suena mas seguido; mas corto empieza y se corta antes.
const TOPE: usize = 130;
const MINIMO: usize = 12;

impl Habla {
    pub fn abrir(carpeta: &str) -> Result<Self, String> {
        let dir = Path::new(carpeta);
        Ok(Habla { modelo: PokkaModel::from_dir(dir, false)?, frente: PokkaFrontend::from_bundle_dir(dir)?, carpeta: dir.into() })
    }

    /// **Dice `escrito`** en `idioma` con `voz`: da el audio segun sale (24 kHz,
    /// un canal) con las palabras que ya se sabe donde caen. Si `dar` devuelve
    /// `false`, se calla.
    pub fn decir(&self, escrito: &str, idioma: &str, voz: &[f32], mut dar: impl FnMut(&[f32], Vec<Palabra>) -> bool) -> Result<(), String> {
        if voz.is_empty() || !voz.len().is_multiple_of(ANCHO) {
            return Err("esa voz no vale".into());
        }
        let listo = texto::preparar(escrito, idioma);
        let contar = |s: &str| Ok::<usize, String>(self.frente.encode(idioma, s, None).len());
        let trozos = chunking::split_chunks(&listo.texto, TOPE, true, MINIMO, true, contar)?;
        let n = trozos.len();
        let mut dichas = 0;
        for (k, t) in trozos.iter().enumerate() {
            let (fichas, palabras) = self.frente.encode_with_spans(idioma, &t.text, None);
            let palabras = t.words_in_source(&listo.texto, &palabras);
            let arq = &self.modelo.config.arch;
            let (mut mira, viva) =
                AttentionCapture::for_live_words(voz.len() / ANCHO, fichas.len(), arq.num_layers, arq.num_heads, palabras, 0);
            let p = GenParams { max_steps: pokka_core::default_chunk_max_steps(fichas.len()), seed: 470 + k as u64, ..Default::default() };
            let mut silencio = pokka_core::short_chunk_silence_samples(&t.text, fichas.len()).map(pokka_core::SilenceStopMonitor::new);
            let mut recorte = StreamSilenceTrimmer::new(audio::DEFAULT_FADE_SAMPLES);
            let (mut crudo, mut seguir, inicio) = (0, true, dichas);
            let donde = |viva: &LiveWordStream, recorte: &StreamSilenceTrimmer| {
                let m = recorte.trim_map();
                viva.drain()
                    .into_iter()
                    .filter_map(|w| {
                        let (ini, fin) = listo.origen(w.char_start, w.char_end)?;
                        let fin = ini + escrito.get(ini..fin)?.trim_end_matches(|c: char| c.is_whitespace() || ",.;:)".contains(c)).len();
                        Some(Palabra { muestra: inicio + (m.map_raw_seconds(w.start_s).max(0.0) * HERCIOS as f64) as usize, ini, fin })
                    })
                    .collect::<Vec<_>>()
            };
            self.modelo.stream_until_with_attn(&fichas, voz, voz.len() / ANCHO, &p, None, Some(&mut mira), |pcm| {
                let (vale, sigue) = filter_silence_stop(&mut silencio, pcm);
                crudo += vale.len();
                let limpio = recorte.push(vale).unwrap_or_default();
                let w = donde(&viva, &recorte);
                dichas += limpio.len();
                if (!limpio.is_empty() || !w.is_empty()) && !dar(&limpio, w) {
                    seguir = false;
                }
                seguir && sigue
            });
            if !seguir {
                return Ok(());
            }
            viva.finish(crudo);
            let w = donde(&viva, &recorte);
            let mut cola = recorte.finish().unwrap_or_default();
            if k + 1 < n {
                let pausa = if t.paragraph_end { audio::DEFAULT_PARAGRAPH_PAUSE_SAMPLES } else { audio::DEFAULT_SENTENCE_PAUSE_SAMPLES };
                cola.resize(cola.len() + pausa, 0.0);
            }
            dichas += cola.len();
            if (!cola.is_empty() || !w.is_empty()) && !dar(&cola, w) {
                return Ok(());
            }
        }
        Ok(())
    }

    /// **Copia una voz** de una grabacion (24 kHz, un canal): bastan de 5 a 10
    /// segundos hablando. Lo que devuelve es todo lo que hace falta guardar.
    pub fn copiar(&self, pcm: &[f32]) -> Result<Vec<f32>, String> {
        let limpio = pokka_core::vad_pack_voice(pcm, 10 * HERCIOS);
        // Ni muy floja ni saturada: la voz nueva saldria igual.
        let pico = limpio.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        if limpio.len() < 3 * HERCIOS || pico < 0.01 {
            return Err("hacen falta al menos 5 segundos hablando".into());
        }
        let k = 0.7 / pico;
        let limpio: Vec<f32> = limpio.iter().map(|x| x * k).collect();
        MimiEncoder::from_file(self.carpeta.join("model.safetensors"))?.encode(&limpio)
    }

    /// **Con cuantos nucleos va mas deprisa en este aparato**: se prueba con una
    /// frase. Un iPhone tiene dos grandes y cuatro pequenos, y meter los pequenos
    /// puede ayudar o estorbar. Entre dos parecidos, el que menos gasta.
    /// Devuelve los nucleos y cuantas veces mas deprisa que el habla.
    pub fn afinar(&self, idioma: &str, voz: &[f32]) -> Result<(usize, f64), String> {
        let mut mejor = (1, 0.0f64);
        for n in 1..=pool::possible() {
            pool::set_limit(n);
            let va = self.medir(idioma, voz)?;
            if va > mejor.1 * 1.08 {
                mejor = (n, va);
            }
        }
        pool::set_limit(mejor.0);
        Ok(mejor)
    }

    /// Cuantas veces mas deprisa que el habla va ahora.
    pub fn medir(&self, idioma: &str, voz: &[f32]) -> Result<f64, String> {
        let frase = if idioma == "en" { "This is how I sound when I read." } else { "Así suena mi voz cuando te leo algo." };
        let mut va = 0.0f64;
        // La primera calienta.
        for v in 0..3 {
            let (t, mut m) = (Instant::now(), 0);
            self.decir(frase, idioma, voz, |x, _| {
                m += x.len();
                true
            })?;
            if v > 0 {
                va = va.max(m as f64 / HERCIOS as f64 / t.elapsed().as_secs_f64());
            }
        }
        Ok(va)
    }
}

/// Con cuantos nucleos trabajar (lo que dijo [`Habla::afinar`]).
pub fn nucleos(n: usize) {
    pool::set_limit(n);
}
