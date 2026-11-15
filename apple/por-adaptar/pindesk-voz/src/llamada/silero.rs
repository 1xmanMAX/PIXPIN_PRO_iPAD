//! **La segunda puerta de la voz: Silero VAD v5** (`PuertaDeSilero.kt`,
//! Android `d7011b37`). Lo que suena ([`super::micro::VadDeEnergia`]) es la
//! primera puerta, la barata; mucho de lo que suena fuerte no es voz (un
//! golpe, la vajilla, un ventilador). Silero (`snakers4/silero-vad` v5, MIT,
//! 2,3 MB) dice cada 32 ms la probabilidad de que sea voz humana.
//!
//! En Android lo corre sherpa-onnx. **En Windows, el ONNX Runtime que ya
//! trae el sistema** (`System32\onnxruntime.dll`, el mismo de Whisper,
//! [`crate::ort`]): ni un crate ni un byte mas en el ejecutable, y nada nuevo
//! para `deny.toml`. El modelo no va en el instalador: se baja la primera vez
//! ([`super::modelos`]), como el de Whisper.
//!
//! Como LiveKit Agents (Apache-2.0) y Pipecat (BSD-2), reescrito aqui:
//! empieza con [`EMPEZAR`] durante [`MIN_VOZ_MS`], sigue mientras no baje de
//! [`SEGUIR`], acaba tras [`MIN_SILENCIO_MS`]. **Si el modelo falla, la
//! puerta se abre sola** ([`PuertaDeSilero::sana`] = false): se oye solo con
//! lo que suena, como antes. Nunca deja sin oir.

pub const HERCIOS: i64 = 16_000;
/// Silero v5 a 16 kHz: 512 muestras nuevas (32 ms) con las 64 ultimas de la
/// anterior delante.
pub const VENTANA: usize = 512;
pub const CONTEXTO: usize = 64;
pub const MS_POR_VENTANA: i64 = VENTANA as i64 * 1000 / HERCIOS;
pub const EMPEZAR: f32 = 0.5;
pub const SEGUIR: f32 = 0.35;
pub const MIN_VOZ_MS: i64 = 50;
pub const MIN_SILENCIO_MS: i64 = 550;
/// Lo de antes de empezar que es de la frase.
pub const PREFIJO_MS: i64 = 500;
/// Las ventanas que se recuerdan (unos 3 s).
const HISTORIA: usize = 96;

/// **El modelo**: la probabilidad (0 a 1) de que `ventana` (CONTEXTO +
/// VENTANA muestras de -1 a 1 a 16 kHz) sea voz. Negativa, NaN o `Err`:
/// fallo.
pub trait ProbabilidadDeVoz: Send {
    fn probabilidad(&mut self, ventana: &[f32]) -> Result<f32, String>;
}

/// La puerta: se le da el audio de 16 kHz a trozos y se le pregunta.
pub struct PuertaDeSilero {
    modelo: Box<dyn ProbabilidadDeVoz>,
    ventana: Vec<f32>,
    llenas: usize,
    probabilidades: [f32; HISTORIA],
    finales: [i64; HISTORIA],
    puestas: usize,
    donde: usize,
    /// Muestras que se le han dado desde que se creo.
    pub muestras: i64,
    /// La probabilidad de la ultima ventana (-1: aun ninguna).
    pub ultima: f32,
    sana: bool,
    pub por_que_no: Option<String>,
    hablando: bool,
    seguidas_de_voz: i64,
    seguidas_de_silencio: i64,
    pub arranques: u32,
    pub ventanas: u32,
}

impl PuertaDeSilero {
    pub fn nueva(modelo: Box<dyn ProbabilidadDeVoz>) -> PuertaDeSilero {
        PuertaDeSilero {
            modelo,
            ventana: vec![0.0; CONTEXTO + VENTANA],
            llenas: 0,
            probabilidades: [0.0; HISTORIA],
            finales: [0; HISTORIA],
            puestas: 0,
            donde: 0,
            muestras: 0,
            ultima: -1.0,
            sana: true,
            por_que_no: None,
            hablando: false,
            seguidas_de_voz: 0,
            seguidas_de_silencio: 0,
            arranques: 0,
            ventanas: 0,
        }
    }

    /// Si el modelo va bien (al primer fallo se aparta).
    pub fn sana(&self) -> bool {
        self.sana
    }

    pub fn hablando(&self) -> bool {
        self.hablando
    }

    /// **Audio nuevo** (16 kHz). Corre el modelo por cada ventana completa.
    pub fn alimentar(&mut self, pcm: &[i16]) {
        let mut i = 0;
        while i < pcm.len() {
            let cabe = (VENTANA - self.llenas).min(pcm.len() - i);
            for k in 0..cabe {
                self.ventana[CONTEXTO + self.llenas + k] = f32::from(pcm[i + k]) / 32768.0;
            }
            self.llenas += cabe;
            i += cabe;
            self.muestras += cabe as i64;
            if self.llenas == VENTANA {
                if self.sana {
                    self.correr();
                }
                // El final de esta es el contexto de la siguiente.
                self.ventana.copy_within(VENTANA..VENTANA + CONTEXTO, 0);
                self.llenas = 0;
            }
        }
    }

    fn correr(&mut self) {
        let p = match self.modelo.probabilidad(&self.ventana) {
            Ok(p) => p,
            Err(e) => {
                self.por_que_no = Some(e);
                f32::NAN
            }
        };
        if p.is_nan() || !(0.0..=1.0001).contains(&p) {
            self.sana = false;
            if self.por_que_no.is_none() {
                self.por_que_no = Some(format!("el modelo dio {p}"));
            }
            self.hablando = false;
            return;
        }
        self.ventanas += 1;
        self.ultima = p;
        self.probabilidades[self.donde] = p;
        self.finales[self.donde] = self.muestras;
        self.donde = (self.donde + 1) % HISTORIA;
        if self.puestas < HISTORIA {
            self.puestas += 1;
        }
        if !self.hablando {
            self.seguidas_de_voz = if p >= EMPEZAR {
                self.seguidas_de_voz + 1
            } else {
                0
            };
            if self.seguidas_de_voz * MS_POR_VENTANA >= MIN_VOZ_MS {
                self.hablando = true;
                self.arranques += 1;
                self.seguidas_de_silencio = 0;
            }
        } else {
            self.seguidas_de_silencio = if p < SEGUIR {
                self.seguidas_de_silencio + 1
            } else {
                0
            };
            if self.seguidas_de_silencio * MS_POR_VENTANA >= MIN_SILENCIO_MS {
                self.hablando = false;
                self.seguidas_de_voz = 0;
            }
        }
    }

    /// **La probabilidad de la ventana que cubre** la muestra `muestra`, o
    /// la mas cercana anterior. `None`: sin modelo (que decida lo que suena).
    pub fn en(&self, muestra: i64) -> Option<f32> {
        if !self.sana || self.puestas == 0 {
            return None;
        }
        let mut j = 0;
        for k in 0..self.puestas {
            j = (self.donde + HISTORIA - 1 - k) % HISTORIA;
            if self.finales[j] - VENTANA as i64 <= muestra {
                return Some(self.probabilidades[j]);
            }
        }
        Some(self.probabilidades[j])
    }

    /// Lo mas alto que dio en las ventanas de los ultimos `ms`.
    pub fn maximo_en_los_ultimos(&self, ms: i64) -> Option<f32> {
        if !self.sana || self.puestas == 0 {
            return None;
        }
        let desde = self.muestras - ms * HERCIOS / 1000;
        let mut m = 0f32;
        for k in 0..self.puestas {
            let j = (self.donde + HISTORIA - 1 - k) % HISTORIA;
            if self.finales[j] <= desde {
                break;
            }
            m = m.max(self.probabilidades[j]);
        }
        Some(m)
    }

    /// **Fuera** lo que queda de llamada: se oye solo con lo que suena.
    pub fn apagar(&mut self, motivo: &str) {
        if !self.sana {
            return;
        }
        self.sana = false;
        self.por_que_no = Some(motivo.to_string());
        self.hablando = false;
    }

    /// «Silero: 412 ventanas, 3 arranques de voz»
    pub fn texto(&self) -> String {
        if self.sana {
            format!(
                "Silero: {} ventanas, {} arranques de voz",
                self.ventanas, self.arranques
            )
        } else {
            format!(
                "Silero: fuera ({}); solo lo que suena",
                self.por_que_no.as_deref().unwrap_or("?")
            )
        }
    }
}

/// **Silero con el ONNX Runtime del sistema.** Entradas `input` [1, 576],
/// `state` [2, 1, 128] y `sr` (escalar i64); salidas `output` [1, 1] y
/// `stateN` [2, 1, 128], que se guarda para la ventana siguiente.
pub struct SileroOnnx {
    sesion: crate::ort::Sesion<'static>,
    rt: &'static crate::ort::Runtime,
    estado: Vec<f32>,
}

// SAFETY: la sesion de ONNX Runtime se puede usar desde cualquier hilo (una
// sola llamada a la vez, que es lo que garantiza `&mut self`).
unsafe impl Send for SileroOnnx {}

impl SileroOnnx {
    /// Abre `modelo` con el runtime del proceso, en un hilo.
    pub fn abrir(
        rt: &'static crate::ort::Runtime,
        modelo: &std::path::Path,
    ) -> Result<SileroOnnx, crate::ErrorVoz> {
        let sesion = rt.abrir_con(modelo, 1, false)?;
        Ok(SileroOnnx {
            sesion,
            rt,
            estado: vec![0.0; 2 * 128],
        })
    }
}

impl ProbabilidadDeVoz for SileroOnnx {
    fn probabilidad(&mut self, ventana: &[f32]) -> Result<f32, String> {
        let entrada = self
            .rt
            .tensor_f32(ventana.to_vec(), &[1, ventana.len() as i64])
            .map_err(|e| e.to_string())?;
        let estado = self
            .rt
            .tensor_f32(self.estado.clone(), &[2, 1, 128])
            .map_err(|e| e.to_string())?;
        let sr = self
            .rt
            .tensor_i64(vec![HERCIOS], &[])
            .map_err(|e| e.to_string())?;
        // Las entradas, en el orden del modelo (por su nombre).
        let mut entradas = Vec::with_capacity(3);
        for n in &self.sesion.entradas {
            entradas.push(match n.to_bytes() {
                b"input" => &entrada,
                b"state" => &estado,
                b"sr" => &sr,
                otra => return Err(format!("entrada desconocida {otra:?}")),
            });
        }
        let salidas = self.sesion.correr(&entradas).map_err(|e| e.to_string())?;
        let mut p = None;
        for (n, v) in self.sesion.salidas.iter().zip(&salidas) {
            match n.to_bytes() {
                b"output" => p = v.como_f32().ok().and_then(|x| x.first().copied()),
                b"stateN" => {
                    if let Ok(s) = v.como_f32()
                        && s.len() == self.estado.len()
                    {
                        self.estado.copy_from_slice(s);
                    }
                }
                _ => {}
            }
        }
        p.ok_or_else(|| "sin salida".to_string())
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `PuertaDeSileroTest.kt`, con probabilidades de mentira.
    use super::*;

    /// Un modelo que da lo que se le diga por la energia de la ventana.
    type Funcion = Box<dyn FnMut(&[f32]) -> Result<f32, String> + Send>;
    struct DeMentira(Funcion);
    impl ProbabilidadDeVoz for DeMentira {
        fn probabilidad(&mut self, v: &[f32]) -> Result<f32, String> {
            (self.0)(v)
        }
    }

    fn por_energia() -> Box<dyn ProbabilidadDeVoz> {
        Box::new(DeMentira(Box::new(|v| {
            let nuevo = &v[CONTEXTO..];
            let e = nuevo.iter().map(|x| x.abs()).sum::<f32>() / nuevo.len() as f32;
            Ok(if e > 0.05 { 0.9 } else { 0.05 })
        })))
    }

    #[test]
    fn empieza_con_voz_y_acaba_tras_el_silencio_con_histeresis() {
        let mut p = PuertaDeSilero::nueva(por_energia());
        p.alimentar(&vec![0i16; 16_000]);
        assert!(!p.hablando());
        p.alimentar(&vec![8_000i16; 3_200]);
        assert!(p.hablando());
        assert_eq!(p.arranques, 1);
        // 300 ms de silencio no bastan; 600 si.
        p.alimentar(&vec![0i16; 4_800]);
        assert!(p.hablando());
        p.alimentar(&vec![0i16; 6_400]);
        assert!(!p.hablando());
        assert!(p.en(p.muestras).unwrap() < 0.1);
        assert!(p.maximo_en_los_ultimos(2_000).unwrap() > 0.5);
    }

    #[test]
    fn la_ventana_lleva_el_contexto_de_la_anterior() {
        let vistas = std::sync::Arc::new(std::sync::Mutex::new(Vec::<f32>::new()));
        let v2 = vistas.clone();
        let mut p = PuertaDeSilero::nueva(Box::new(DeMentira(Box::new(move |v| {
            assert_eq!(v.len(), CONTEXTO + VENTANA);
            v2.lock().unwrap().push(v[0]);
            Ok(0.0)
        }))));
        let pcm: Vec<i16> = (0..1_024).map(|i| i as i16).collect();
        p.alimentar(&pcm);
        let v = vistas.lock().unwrap();
        assert_eq!(v.len(), 2);
        // La segunda empieza con las 64 ultimas de la primera (448..512).
        assert!((v[1] - 448.0 / 32768.0).abs() < 1e-6);
    }

    #[test]
    fn si_el_modelo_falla_la_puerta_se_abre_sola() {
        let mut p = PuertaDeSilero::nueva(Box::new(DeMentira(Box::new(|_| Err("roto".into())))));
        p.alimentar(&vec![0i16; 2_000]);
        assert!(!p.sana());
        assert_eq!(p.en(0), None);
        assert!(p.texto().contains("roto"));
        let mut p = PuertaDeSilero::nueva(Box::new(DeMentira(Box::new(|_| Ok(f32::NAN)))));
        p.alimentar(&vec![0i16; 600]);
        assert!(!p.sana());
    }

    #[test]
    fn apagarla_a_mano() {
        let mut p = PuertaDeSilero::nueva(por_energia());
        p.alimentar(&vec![0i16; 600]);
        assert!(p.en(0).is_some());
        p.apagar("no oye nada con este micro");
        assert_eq!(p.en(0), None);
        assert!(p.texto().contains("no oye nada"));
    }
}
