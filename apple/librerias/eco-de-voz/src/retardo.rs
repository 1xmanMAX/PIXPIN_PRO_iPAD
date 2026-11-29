//! **El retardo del eco**: cuántos bloques tarda lo que se mandó al altavoz en llegar al micrófono (la cola de salida
//! del aparato, el aire, la de entrada). Se mide por **correlación cruzada de las envolventes por bandas**:
//!
//! - De cada bloque (8 ms) de la referencia y del micrófono se saca la energía de [BANDAS] bandas entre 250 Hz y
//!   4 kHz, en logaritmo, y su **cambio** desde el bloque anterior (la huella: arranques y caídas de cada banda).
//!   Así no importa ni el volumen del altavoz ni la ecualización de la sala, y como la derivada blanquea la envolvente
//!   de las sílabas, el pico de la correlación sale estrecho.
//! - Cada [CADA] bloques se correla la huella del micrófono de los últimos [VENTANA] bloques con la de la referencia
//!   desplazada 0, 1, … [MAX_RETARDO] bloques; el desplazamiento con la correlación más alta (normalizada) es el
//!   retardo, si destaca de los demás ([DESTACA] veces la mejor lejana) y sale dos veces seguidas igual (±1 bloque).
//! - Solo cuentan los bloques con referencia sonando; la voz del usuario, que no está en la referencia, solo baja la
//!   correlación (no la desplaza).
//!
//! Escrito a partir de la teoría (correlación cruzada generalizada, envolventes espectrales); no copia código de
//! ninguna implementación.

/// Bandas de la huella.
pub const BANDAS: usize = 16;
/// Bloques de historia con que se compara (2 s a 8 ms).
pub const VENTANA: usize = 250;
/// Con menos historia que esta (0,8 s) aún no se estima.
pub const VENTANA_MINIMA: usize = 100;
/// El retardo más largo que se busca, en bloques (1 s a 8 ms).
pub const MAX_RETARDO: usize = 125;
/// Cada cuántos bloques se vuelve a estimar.
pub const CADA: usize = 16;
/// Cuántas veces tiene que ser la mejor correlación la mejor lejana (a más de tres bloques) para creérsela.
pub const DESTACA: f32 = 1.4;
/// La correlación mínima (normalizada, de las huellas).
pub const MINIMA: f32 = 0.10;
/// Bloques con referencia sonando que hacen falta en la ventana.
pub const ACTIVOS_MINIMOS: usize = 60;

pub struct EstimadorDeRetardo {
    /// Las huellas, en anillos: la de la referencia guarda [VENTANA] + [MAX_RETARDO] bloques.
    refs: Vec<[f32; BANDAS]>,
    mics: Vec<[f32; BANDAS]>,
    activo: Vec<bool>,
    pos: usize,
    llenos: usize,
    /// La energía (log) de cada banda en el bloque anterior.
    media_ref: [f32; BANDAS],
    media_mic: [f32; BANDAS],
    medias_puestas: bool,
    cuenta: usize,
    candidato: Option<usize>,
    /// El retardo creído, en bloques.
    pub retardo: Option<usize>,
    /// La correlación de la última estimación (para el diagnóstico).
    pub calidad: f32,
    /// Los bordes de las bandas, en casillas de la FFT.
    bordes: [usize; BANDAS + 1],
}

impl EstimadorDeRetardo {
    /// Para una FFT de `n` puntos a `hercios`.
    pub fn nuevo(n: usize, hercios: u32) -> Self {
        let largo = VENTANA + MAX_RETARDO;
        let hz_por_casilla = hercios as f32 / n as f32;
        let mut bordes = [0usize; BANDAS + 1];
        // Bandas repartidas en escala logarítmica de 250 Hz a 4 kHz.
        for (i, b) in bordes.iter_mut().enumerate() {
            let f = 250.0 * (4000.0f32 / 250.0).powf(i as f32 / BANDAS as f32);
            *b = ((f / hz_por_casilla).round() as usize).clamp(1, n / 2);
        }
        for i in 1..=BANDAS {
            if bordes[i] <= bordes[i - 1] {
                bordes[i] = bordes[i - 1] + 1;
            }
        }
        EstimadorDeRetardo {
            refs: vec![[0.0; BANDAS]; largo],
            mics: vec![[0.0; BANDAS]; largo],
            activo: vec![false; largo],
            pos: 0,
            llenos: 0,
            media_ref: [0.0; BANDAS],
            media_mic: [0.0; BANDAS],
            medias_puestas: false,
            cuenta: 0,
            candidato: None,
            retardo: None,
            calidad: 0.0,
            bordes,
        }
    }

    /// Lo olvida todo (otro aparato, otra sala).
    pub fn reiniciar(&mut self) {
        let n = self.refs.len();
        self.refs.iter_mut().for_each(|r| *r = [0.0; BANDAS]);
        self.mics.iter_mut().for_each(|r| *r = [0.0; BANDAS]);
        self.activo = vec![false; n];
        self.pos = 0;
        self.llenos = 0;
        self.medias_puestas = false;
        self.cuenta = 0;
        self.candidato = None;
        self.retardo = None;
        self.calidad = 0.0;
    }

    /// La huella de un bloque: lo que **cambió** la energía de cada banda desde el bloque anterior (en logaritmo). La
    /// derivada blanquea la envolvente (las sílabas duran cientos de ms; sus arranques y caídas, uno o dos bloques):
    /// el pico de la correlación sale estrecho.
    fn huella(&self, potencia: &[f32], previa: &mut [f32; BANDAS], puestas: bool) -> [f32; BANDAS] {
        let mut h = [0.0f32; BANDAS];
        for b in 0..BANDAS {
            let mut s = 0.0f32;
            for k in self.bordes[b]..self.bordes[b + 1] {
                s += potencia[k];
            }
            // Con un suelo (−80 dBFS): el ruido de fondo no hace huella.
            let l = (s / (self.bordes[b + 1] - self.bordes[b]) as f32 + 1e-4).ln();
            h[b] = if puestas { (l - previa[b]).clamp(-3.0, 3.0) } else { 0.0 };
            previa[b] = l;
        }
        h
    }

    /// Un bloque: la potencia por casilla (`0..=n/2`) de la referencia sin retrasar y del micrófono, y si la
    /// referencia sonaba. Da `true` si el retardo creído cambió.
    pub fn bloque(&mut self, pot_ref: &[f32], pot_mic: &[f32], ref_activa: bool) -> bool {
        let mut pr = self.media_ref;
        let mut pm = self.media_mic;
        let puestas = self.medias_puestas;
        let hr = self.huella(pot_ref, &mut pr, puestas);
        let hm = self.huella(pot_mic, &mut pm, puestas);
        self.media_ref = pr;
        self.media_mic = pm;
        self.medias_puestas = true;
        let hr = if ref_activa { hr } else { [0.0; BANDAS] };
        let n = self.refs.len();
        self.refs[self.pos] = hr;
        self.mics[self.pos] = hm;
        self.activo[self.pos] = ref_activa;
        self.pos = (self.pos + 1) % n;
        if self.llenos < n {
            self.llenos += 1;
        }
        self.cuenta += 1;
        if self.cuenta < CADA || self.llenos < VENTANA_MINIMA {
            return false;
        }
        self.cuenta = 0;
        self.estimar()
    }

    fn estimar(&mut self) -> bool {
        let n = self.refs.len();
        // La ventana: la de siempre o, al principio, la que haya (dejando sitio para los retardos).
        let ventana = VENTANA.min(self.llenos.saturating_sub(MAX_RETARDO.min(self.llenos / 2))).max(1);
        let max_l = MAX_RETARDO.min(self.llenos.saturating_sub(ventana));
        // Los bloques del micrófono de la ventana (del más nuevo al más viejo).
        let idx = |atras: usize| (self.pos + n - 1 - atras) % n;
        let mut energia_mic = 0.0f32;
        for t in 0..ventana {
            let m = &self.mics[idx(t)];
            energia_mic += m.iter().map(|v| v * v).sum::<f32>();
        }
        if energia_mic <= 1e-6 {
            return false;
        }
        let mut correlaciones = vec![f32::MIN; max_l + 1];
        for l in 0..=max_l {
            let mut s = 0.0f32;
            let mut er = 0.0f32;
            let mut activos = 0usize;
            for t in 0..ventana {
                let ir = idx(t + l);
                if !self.activo[ir] {
                    continue;
                }
                activos += 1;
                let r = &self.refs[ir];
                let m = &self.mics[idx(t)];
                for b in 0..BANDAS {
                    s += r[b] * m[b];
                    er += r[b] * r[b];
                }
            }
            if activos >= ACTIVOS_MINIMOS && er > 1e-6 {
                correlaciones[l] = s / (er * energia_mic).sqrt();
            }
        }
        let (mejor, cmejor) = correlaciones
            .iter()
            .enumerate()
            .fold((0usize, f32::MIN), |a, (i, &c)| if c > a.1 { (i, c) } else { a });
        if cmejor < MINIMA {
            self.candidato = None;
            return false;
        }
        // La mejor lejos (a más de 3 bloques) de la mejor.
        let segunda = correlaciones
            .iter()
            .enumerate()
            .filter(|(i, _)| (*i as i64 - mejor as i64).abs() > 3)
            .map(|(_, &c)| c)
            .fold(f32::MIN, f32::max);
        if cmejor < DESTACA * segunda.max(0.0) {
            self.candidato = None;
            return false;
        }
        self.calidad = cmejor;
        let repetido = self.candidato.map(|c| (c as i64 - mejor as i64).abs() <= 1).unwrap_or(false);
        self.candidato = Some(mejor);
        if !repetido {
            return false;
        }
        match self.retardo {
            Some(r) if (r as i64 - mejor as i64).abs() <= 1 => false,
            _ => {
                self.retardo = Some(mejor);
                true
            }
        }
    }
}
