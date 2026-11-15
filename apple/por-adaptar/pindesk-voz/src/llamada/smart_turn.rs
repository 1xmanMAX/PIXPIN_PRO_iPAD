//! **¿Ha acabado de hablar, por como suena?** (`SmartTurn.kt`, Android
//! `d7011b37`). Smart Turn v3.2 (`pipecat-ai/smart-turn-v3`, BSD-2-Clause:
//! el encoder de Whisper Tiny con una capa encima, 8 MB en int8) recibe los
//! ultimos 8 s de lo que dijo el usuario y da la probabilidad de que **haya
//! acabado su turno**, por la entonacion y el ritmo.
//!
//! - [`caracteristicas`]: la entrada `input_features` [1, 80, 800]: la onda a
//!   media 0 y varianza 1 y el log-mel de Whisper (el de
//!   `crate::whisper::mel`, con 8 s en vez de 30).
//! - [`DecisionDeTurno`]: que silencio cierra la frase con lo que dice.
//! - [`SmartTurnOnnx`]: el modelo, con el ONNX Runtime del sistema (como
//!   Silero: [`super::silero`]).

use crate::whisper::mel;

pub const HERCIOS: usize = 16_000;
/// 8 s a 16 kHz.
pub const MUESTRAS: usize = HERCIOS * 8;
pub const TRAMAS: usize = MUESTRAS / mel::SALTO;

/// Los ultimos 8 s de `pcm` (16 kHz) de -1 a 1, con ceros **delante** si es
/// mas corto (como Pipecat).
pub fn ultimos_8s(pcm: &[i16]) -> Vec<f32> {
    let mut x = vec![0f32; MUESTRAS];
    let n = pcm.len().min(MUESTRAS);
    let ini = pcm.len() - n;
    for i in 0..n {
        x[MUESTRAS - n + i] = f32::from(pcm[ini + i]) / 32768.0;
    }
    x
}

/// **Las caracteristicas** de `audio` (exactamente [`MUESTRAS`]): la onda a
/// media 0 y varianza 1 (`do_normalize`) y su log-mel, banda a banda.
pub fn caracteristicas(audio: &[f32]) -> Vec<f32> {
    let n = MUESTRAS;
    let muestra = |i: usize| f64::from(audio.get(i).copied().unwrap_or(0.0));
    let media = (0..n).map(muestra).sum::<f64>() / n as f64;
    let var = (0..n).map(|i| (muestra(i) - media).powi(2)).sum::<f64>() / n as f64;
    let escala = 1.0 / (var + 1e-7).sqrt();
    let normal: Vec<f32> = (0..n)
        .map(|i| ((muestra(i) - media) * escala) as f32)
        .collect();
    mel::log_mel_de(&normal, MUESTRAS)
}

/// **El modelo**: la probabilidad (0 a 1) de que el turno haya acabado.
pub trait ModeloDeTurno: Send {
    fn probabilidad(&mut self, caracteristicas: &[f32]) -> Result<f32, String>;
}

/// **Que hacer con lo que dice Smart Turn** (lo puro).
pub struct DecisionDeTurno;

/// Lo que dice el texto a medias sobre si acabo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Texto {
    /// Acaba en «y», «pero», un numero a medias: seguro que sigue.
    Sigue,
    /// No hay texto: no se sabe.
    NoSeSabe,
    /// Hay texto y nada dice que siga.
    PareceAcabado,
}

impl DecisionDeTurno {
    /// p > esto: el turno esta acabado.
    pub const UMBRAL: f32 = 0.5;
    /// Se le pregunta a los 200 ms de silencio.
    pub const DISPARO_MS: i64 = 200;
    /// Si dice que no ha acabado, lo mas que se espera callado.
    pub const MAXIMO_MS: i64 = super::turnos::FinDeTurno::MAXIMO_MS;
    /// Con un juez rapido, lo que se le espera si aun no ha contestado.
    pub const ESPERARLE_MS: i64 = 550;
    /// Mas que esto (la mediana) y solo se le pregunta sin texto.
    pub const LENTO_MS: i64 = 250;

    pub fn texto(parcial: Option<&str>) -> Texto {
        match parcial.map(str::trim) {
            None | Some("") => Texto::NoSeSabe,
            Some(p) if super::turnos::FinDeTurno::pide_mas(p) => Texto::Sigue,
            Some(_) => Texto::PareceAcabado,
        }
    }

    /// Si se le pregunta: nunca si el texto dice que sigue; con un juez
    /// lento, solo cuando el texto no dice nada.
    pub fn preguntar(texto: Texto, lento: bool) -> bool {
        match texto {
            Texto::Sigue => false,
            Texto::NoSeSabe => true,
            Texto::PareceAcabado => !lento,
        }
    }

    /// **El silencio que cierra la frase**: `base` el de siempre; `p` lo
    /// que dijo para este silencio; `esperando` si aun piensa.
    pub fn espera(base: i64, p: Option<f32>, esperando: bool, lento: bool) -> i64 {
        match p {
            Some(p) if p > Self::UMBRAL => base.min(super::turnos::FinDeTurno::MINIMO_MS),
            Some(_) => base.max(Self::MAXIMO_MS),
            None if esperando && !lento => base.max(Self::ESPERARLE_MS),
            None => base,
        }
    }
}

/// **Smart Turn con el ONNX Runtime del sistema**: `input_features`
/// [1, 80, 800] y una salida con la probabilidad.
pub struct SmartTurnOnnx {
    sesion: crate::ort::Sesion<'static>,
    rt: &'static crate::ort::Runtime,
}

// SAFETY: una llamada a la vez (`&mut self`); la sesion vale en cualquier
// hilo.
unsafe impl Send for SmartTurnOnnx {}

impl SmartTurnOnnx {
    pub fn abrir(
        rt: &'static crate::ort::Runtime,
        modelo: &std::path::Path,
    ) -> Result<SmartTurnOnnx, crate::ErrorVoz> {
        // Un hilo: no le quita la CPU al microfono ni a la voz.
        let sesion = rt.abrir_con(modelo, 1, false)?;
        Ok(SmartTurnOnnx { sesion, rt })
    }
}

impl ModeloDeTurno for SmartTurnOnnx {
    fn probabilidad(&mut self, c: &[f32]) -> Result<f32, String> {
        let x = self
            .rt
            .tensor_f32(c.to_vec(), &[1, mel::BANDAS as i64, TRAMAS as i64])
            .map_err(|e| e.to_string())?;
        let salidas = self.sesion.correr(&[&x]).map_err(|e| e.to_string())?;
        let p = salidas
            .first()
            .and_then(|v| v.como_f32().ok())
            .and_then(|v| v.first().copied())
            .ok_or("sin salida")?;
        // Si el modelo diera logits, a probabilidad.
        Ok(if (0.0..=1.0).contains(&p) {
            p
        } else {
            1.0 / (1.0 + (-p).exp())
        })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_ultimos_8_segundos_con_ceros_delante() {
        let x = ultimos_8s(&[16_384; 10]);
        assert_eq!(x.len(), MUESTRAS);
        assert_eq!(x[MUESTRAS - 11], 0.0);
        assert_eq!(x[MUESTRAS - 10], 0.5);
        let largo: Vec<i16> = (0..MUESTRAS + 5).map(|i| (i % 100) as i16).collect();
        let x = ultimos_8s(&largo);
        assert!((x[MUESTRAS - 1] - f32::from(largo[MUESTRAS + 4]) / 32768.0).abs() < 1e-9);
    }

    #[test]
    fn las_caracteristicas_tienen_la_forma_del_modelo() {
        let pitido: Vec<f32> = (0..HERCIOS)
            .map(|i| 0.3 * (2.0 * std::f32::consts::PI * 440.0 * i as f32 / HERCIOS as f32).sin())
            .collect();
        let mut audio = vec![0f32; MUESTRAS - pitido.len()];
        audio.extend(pitido);
        let c = caracteristicas(&audio);
        assert_eq!(c.len(), mel::BANDAS * TRAMAS);
        assert!(c.iter().all(|x| x.is_finite()));
        // El recorte a max - 8 decadas: nada por debajo de (tope - 8 + 4) / 4.
        let tope = c.iter().cloned().fold(f32::MIN, f32::max);
        assert!(c.iter().all(|&x| x >= tope - 2.0 - 1e-5));
        // El pitido (al final) suena mas que el principio en su banda.
        let banda = 11; // ~440 Hz
        assert!(c[banda * TRAMAS + TRAMAS - 20] > c[banda * TRAMAS + 20]);
    }

    #[test]
    fn la_decision() {
        use super::super::turnos::FinDeTurno;
        assert_eq!(DecisionDeTurno::texto(None), Texto::NoSeSabe);
        assert_eq!(
            DecisionDeTurno::texto(Some("apúntame para el")),
            Texto::Sigue
        );
        assert_eq!(
            DecisionDeTurno::texto(Some("añade leche")),
            Texto::PareceAcabado
        );
        assert!(!DecisionDeTurno::preguntar(Texto::Sigue, false));
        assert!(DecisionDeTurno::preguntar(Texto::NoSeSabe, true));
        assert!(!DecisionDeTurno::preguntar(Texto::PareceAcabado, true));
        // Acabado: se cierra ya; sin acabar: hasta 2,5 s.
        assert_eq!(
            DecisionDeTurno::espera(700, Some(0.9), false, false),
            FinDeTurno::MINIMO_MS
        );
        assert_eq!(DecisionDeTurno::espera(700, Some(0.1), false, false), 2_500);
        assert_eq!(DecisionDeTurno::espera(300, None, true, false), 550);
        assert_eq!(DecisionDeTurno::espera(300, None, true, true), 300);
    }
}
