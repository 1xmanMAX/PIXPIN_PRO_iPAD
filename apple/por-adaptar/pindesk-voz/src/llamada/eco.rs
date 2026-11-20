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
//! 2. **Esta** ([`EcoEnElMicro`]): un cancelador NLMS en el propio oido, a
//!    16 kHz, con el audio que suena de verdad (el PCM de la frase que se esta
//!    reproduciendo, [`super::interrumpir::ReferenciaDeLaVoz::con_pcm`])
//!    alineado con su retraso medido ([`RetrasoDelEco`]). Lo que suena se
//!    resta antes de que lo oigan el detector de la interrupcion, Silero y el
//!    reconocedor. Con la voz del usuario a la vez (habla doble,
//!    [`CanceladorDeEco::doble_habla`]) el filtro no aprende: no se come su voz.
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

/// **El cancelador puesto en el oido** (lo usa la oreja antes de todo lo
/// demas, [`super::oido::Oreja::con_eco`]): con la referencia de lo que
/// suena, mide el retraso del eco ([`RetrasoDelEco`]) y, en cuanto lo sabe,
/// resta su eco ([`CanceladorDeEco`]). Sin PCM de lo que suena o sin nada
/// sonando, el audio pasa tal cual.
pub struct EcoEnElMicro {
    referencia: Arc<ReferenciaDeLaVoz>,
    hz: u32,
    retraso: RetrasoDelEco,
    cancelador: CanceladorDeEco,
}

impl EcoEnElMicro {
    pub fn nuevo(referencia: Arc<ReferenciaDeLaVoz>, hz: u32) -> EcoEnElMicro {
        EcoEnElMicro {
            referencia,
            hz: hz.max(1),
            retraso: RetrasoDelEco::default(),
            cancelador: CanceladorDeEco::default(),
        }
    }

    /// El retraso medido (para el registro), o `None`.
    pub fn retraso_ms(&self) -> Option<i64> {
        self.retraso.retraso_ms()
    }

    /// Cuanto eco se quita (dB).
    pub fn atenuacion_db(&self) -> f64 {
        self.cancelador.atenuacion_db()
    }

    /// Las muestras del microfono que acaban en `ahora_ms` (el reloj de la
    /// referencia). Devuelve las limpias, o `None` si pasan tal cual.
    pub fn limpiar(&mut self, pcm: &[i16], ahora_ms: i64) -> Option<Vec<i16>> {
        let n = pcm.len();
        if n == 0 {
            return None;
        }
        let dur = n as i64 * 1000 / i64::from(self.hz);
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
        let mut e = EcoEnElMicro::nuevo(Arc::clone(&referencia), 16_000);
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
}
