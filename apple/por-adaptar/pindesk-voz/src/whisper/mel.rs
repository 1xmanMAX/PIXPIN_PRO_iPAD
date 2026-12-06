//! **El espectrograma log-mel de Whisper**, igual que `whisper/audio.py`.
//!
//! Whisper no oye muestras: oye 80 bandas mel cada 10 ms, 3000 marcos (30
//! segundos). El encoder se entreno con estos numeros exactos, asi que cada
//! paso se copia de `log_mel_spectrogram` de OpenAI:
//!
//! 1. El audio se rellena con ceros hasta 30 s (`pad_or_trim`).
//! 2. STFT con ventana de Hann periodica de 400 muestras (25 ms), salto de
//!    160 (10 ms), centrada con relleno reflejado (`torch.stft(center=True)`),
//!    y se tira el ultimo marco (`stft[..., :-1]`): 3000 marcos justos.
//! 3. Potencia `|X|^2` de los 201 cubos de frecuencia.
//! 4. 80 filtros mel de `librosa.filters.mel(sr=16000, n_fft=400,
//!    n_mels=80)`: escala de Slaney (lineal hasta 1 kHz, logaritmica
//!    despues) y normalizados por area (`norm="slaney"`).
//! 5. `log10(max(x, 1e-10))`, recorte a `max - 8` y `(x + 4) / 4`.
//!
//! Aritmetica pura: se prueba entero sin modelo.

use std::sync::OnceLock;

use super::fft::{self, Fft400};

/// Muestras por segundo que espera Whisper (las mismas de todo el crate).
pub const HERCIOS: usize = 16_000;
pub const N_FFT: usize = fft::N_FFT;
pub const SALTO: usize = 160;
pub const BANDAS: usize = 80;
/// Cubos de frecuencia de una FFT real de 400: 0..=200.
pub const CUBOS: usize = fft::CUBOS;
/// 30 segundos: lo que oye Whisper de una vez.
pub const MUESTRAS_30S: usize = 30 * HERCIOS;
pub const MARCOS: usize = MUESTRAS_30S / SALTO;

/// De hercios a la escala mel de Slaney (`librosa.hz_to_mel(htk=False)`):
/// lineal por debajo de 1 kHz y logaritmica por encima.
pub fn hz_a_mel(f: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let paso_log = (6.4f64).ln() / 27.0;
    if f >= min_log_hz {
        min_log_mel + (f / min_log_hz).ln() / paso_log
    } else {
        f / f_sp
    }
}

/// La vuelta de [`hz_a_mel`].
pub fn mel_a_hz(m: f64) -> f64 {
    let f_sp = 200.0 / 3.0;
    let min_log_hz = 1000.0;
    let min_log_mel = min_log_hz / f_sp;
    let paso_log = (6.4f64).ln() / 27.0;
    if m >= min_log_mel {
        min_log_hz * (paso_log * (m - min_log_mel)).exp()
    } else {
        f_sp * m
    }
}

/// **Los 80 filtros mel**, `BANDAS x CUBOS`, fila a fila.
///
/// Es `librosa.filters.mel` paso a paso: 82 puntos equiespaciados en mel
/// entre 0 y 8 kHz, un triangulo por banda entre sus vecinos, y cada
/// triangulo escalado por `2 / (ancho en Hz)` para que todas las bandas
/// tengan la misma area. Se calcula en `f64` y se guarda en `f32`, como el
/// `mel_filters.npz` de OpenAI.
pub fn filtros() -> &'static [f32] {
    static FILTROS: OnceLock<Vec<f32>> = OnceLock::new();
    FILTROS.get_or_init(|| {
        let tope = hz_a_mel(HERCIOS as f64 / 2.0);
        let puntos: Vec<f64> = (0..BANDAS + 2)
            .map(|i| mel_a_hz(tope * i as f64 / (BANDAS + 1) as f64))
            .collect();
        let frecuencia = |k: usize| k as f64 * HERCIOS as f64 / N_FFT as f64;
        let mut w = vec![0f32; BANDAS * CUBOS];
        for b in 0..BANDAS {
            let (izq, centro, der) = (puntos[b], puntos[b + 1], puntos[b + 2]);
            let norma = 2.0 / (der - izq);
            for k in 0..CUBOS {
                let f = frecuencia(k);
                let sube = (f - izq) / (centro - izq);
                let baja = (der - f) / (der - centro);
                w[b * CUBOS + k] = (sube.min(baja).max(0.0) * norma) as f32;
            }
        }
        w
    })
}

/// Los tramos no nulos de [`filtros`] (ver `fft::tramos`).
fn tramos() -> &'static [(usize, usize)] {
    static TRAMOS: OnceLock<Vec<(usize, usize)>> = OnceLock::new();
    TRAMOS.get_or_init(|| fft::tramos(filtros(), BANDAS))
}

/// **El log-mel de hasta 30 s de audio**, `BANDAS x MARCOS`, banda a banda
/// (la forma `[1, 80, 3000]` que espera el encoder).
///
/// `audio` son muestras de -1 a 1 a 16 kHz; lo que pase de 30 s se ignora
/// (quien llama trocea antes: ver `cortes`).
pub fn log_mel(audio: &[f32]) -> Vec<f32> {
    log_mel_de(audio, MUESTRAS_30S)
}

/// **El log-mel de una ventana de `total` muestras** (`total / SALTO`
/// marcos), con el mismo relleno y el mismo recorte que [`log_mel`]: es lo
/// que pide Smart Turn con sus 8 s (`[1, 80, 800]`, `llamada::smart_turn`).
pub fn log_mel_de(audio: &[f32], total: usize) -> Vec<f32> {
    let mut fft = Fft400::new();
    pinta(&rellena(audio, total), total / SALTO, tramos(), |t, p| {
        fft.potencia(t, p)
    })
}

/// El audio hasta `total` muestras, con ceros detras y el reflejo de
/// `center=True` a cada lado.
fn rellena(audio: &[f32], total: usize) -> Vec<f32> {
    let n = audio.len().min(total);
    // Relleno a 30 s y, alrededor, el reflejo de `center=True`: 200
    // muestras a cada lado, `x[-k] = x[k]` sin repetir el borde.
    let mitad = N_FFT / 2;
    let mut senal = vec![0f32; total + 2 * mitad];
    senal[mitad..mitad + n].copy_from_slice(&audio[..n]);
    for i in 0..mitad {
        senal[mitad - 1 - i] = senal[mitad + i + 1];
        senal[mitad + total + i] = senal[mitad + total - 2 - i];
    }
    senal
}

/// La STFT, los filtros y el recorte sobre la senal ya rellenada, con la
/// potencia de cada marco de `potencia_de` (la FFT; en las pruebas, la DFT
/// de antes) y los filtros sumados solo en `tramos`.
fn pinta(
    senal: &[f32],
    marcos: usize,
    tramos: &[(usize, usize)],
    mut potencia_de: impl FnMut(&[f32], &mut [f32; CUBOS]),
) -> Vec<f32> {
    let w = filtros();
    let mut mel = vec![0f32; BANDAS * marcos];
    let mut potencia = [0f32; CUBOS];
    for m in 0..marcos {
        let trozo = &senal[m * SALTO..m * SALTO + N_FFT];
        // Un marco de puro relleno da potencia cero en todos los cubos: no
        // hace falta la FFT. Con una tanda de 5 s son 5 de cada 6 marcos.
        if trozo.iter().all(|&x| x == 0.0) {
            potencia.fill(0.0);
        } else {
            potencia_de(trozo, &mut potencia);
        }
        for (b, &(desde, hasta)) in tramos.iter().enumerate() {
            let fila = &w[b * CUBOS + desde..b * CUBOS + hasta];
            let e: f32 = fila
                .iter()
                .zip(&potencia[desde..hasta])
                .map(|(a, p)| a * p)
                .sum();
            mel[b * marcos + m] = e.max(1e-10).log10();
        }
    }

    let tope = mel.iter().cloned().fold(f32::MIN, f32::max);
    for x in &mut mel {
        *x = (x.max(tope - 8.0) + 4.0) / 4.0;
    }
    mel
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_escala_mel_de_slaney_es_lineal_hasta_mil_hercios_y_va_y_vuelve() {
        assert!((hz_a_mel(1000.0) - 15.0).abs() < 1e-9);
        assert!((hz_a_mel(200.0) - 3.0).abs() < 1e-9);
        for f in [0.0, 37.0, 999.0, 1000.0, 4321.0, 8000.0] {
            assert!((mel_a_hz(hz_a_mel(f)) - f).abs() < 1e-6, "{f}");
        }
    }

    #[test]
    fn el_primer_filtro_vale_lo_mismo_que_en_el_npz_de_openai() {
        // `mel_filters.npz["mel_80"][0][1]` = 0.02486259; el resto de la
        // primera fila, cero pasado el segundo cubo.
        let w = filtros();
        assert!((w[1] - 0.024_862_59).abs() < 1e-7, "{}", w[1]);
        assert_eq!(w[0], 0.0, "el cubo de 0 Hz cae en el borde del triangulo");
        assert!(w[3..CUBOS].iter().all(|&x| x == 0.0));
    }

    #[test]
    fn ningun_filtro_es_negativo_y_todos_tocan_algun_cubo() {
        let w = filtros();
        assert!(w.iter().all(|&x| x >= 0.0));
        for b in 0..BANDAS {
            let fila = &w[b * CUBOS..(b + 1) * CUBOS];
            assert!(fila.iter().any(|&x| x > 0.0), "la banda {b} esta vacia");
        }
    }

    #[test]
    fn el_silencio_da_menos_uno_y_medio_en_todo_el_espectrograma() {
        // log10(1e-10) = -10, recortado a -10 y (-10 + 4) / 4 = -1.5: el
        // valor que Whisper conoce como «nada».
        let mel = log_mel(&[]);
        assert_eq!(mel.len(), BANDAS * MARCOS);
        assert!(mel.iter().all(|&x| (x + 1.5).abs() < 1e-6));
    }

    #[test]
    fn un_pitido_de_mil_hercios_cae_en_la_banda_de_mil_hercios() {
        let audio: Vec<f32> = (0..HERCIOS)
            .map(|i| 0.5 * (2.0 * std::f32::consts::PI * 1000.0 * i as f32 / HERCIOS as f32).sin())
            .collect();
        let mel = log_mel(&audio);
        // Un marco de en medio del pitido.
        let m = 50;
        let banda = (0..BANDAS)
            .max_by(|&a, &b| mel[a * MARCOS + m].total_cmp(&mel[b * MARCOS + m]))
            .unwrap();
        // 1 kHz son 15 mel; los centros estan cada 45,25/81 mel: la banda
        // 26 (centro en el punto 27).
        assert!((25..=27).contains(&banda), "salio la banda {banda}");
        // Pasado el segundo de audio, el relleno queda por debajo del pitido
        // y no mas de 8 decadas por debajo del maximo.
        let tope = mel.iter().cloned().fold(f32::MIN, f32::max);
        let despues = mel[banda * MARCOS + 500];
        assert!(despues < tope);
        assert!((despues - (tope - 2.0)).abs() < 1e-5, "recorte a max - 8");
    }

    #[test]
    fn la_fft_da_lo_mismo_que_la_dft_de_antes() {
        // Optimizacion (como Android 0.261): la FFT de 400 en `f64` y los
        // filtros por tramos frente a la DFT a mano en `f32` con la fila
        // entera. Voz sintetica de 5 s con silencio y relleno a 30 s.
        let audio: Vec<f32> = (0..5 * HERCIOS)
            .map(|i| {
                let t = i as f64 / HERCIOS as f64;
                let envolvente = if (1.0..1.5).contains(&t) { 0.0 } else { 1.0 };
                (envolvente
                    * (0.3 * (2.0 * std::f64::consts::PI * 220.0 * t).sin()
                        + 0.1 * (2.0 * std::f64::consts::PI * (300.0 + 900.0 * t) * t).sin()
                        + 0.01 * ((i * 7919 % 1000) as f64 / 500.0 - 1.0))) as f32
            })
            .collect();
        let senal = rellena(&audio, MUESTRAS_30S);
        let t0 = std::time::Instant::now();
        let antes = pinta(
            &senal,
            MARCOS,
            &[(0, CUBOS); BANDAS],
            fft::potencia_dft_anterior,
        );
        let t_antes = t0.elapsed();
        let t0 = std::time::Instant::now();
        let ahora = log_mel(&audio);
        let t_ahora = t0.elapsed();
        eprintln!("whisper log-mel de 5 s: antes {t_antes:?}, ahora {t_ahora:?}");
        let peor = antes
            .iter()
            .zip(&ahora)
            .map(|(a, b)| (a - b).abs())
            .fold(0f32, f32::max);
        assert!(peor < 1e-4, "la mayor diferencia es {peor}");
    }

    #[test]
    fn los_filtros_por_tramos_suman_exactamente_lo_mismo() {
        let senal = rellena(&[0.25; 8_000], 16_000);
        let potencia = |t: &[f32], p: &mut [f32; CUBOS]| Fft400::new().potencia(t, p);
        let entera = pinta(&senal, 100, &[(0, CUBOS); BANDAS], potencia);
        assert_eq!(pinta(&senal, 100, tramos(), potencia), entera);
    }

    #[test]
    fn lo_que_pasa_de_treinta_segundos_no_desborda() {
        let largo = vec![0.1f32; MUESTRAS_30S + 5_000];
        assert_eq!(log_mel(&largo).len(), BANDAS * MARCOS);
    }
}
