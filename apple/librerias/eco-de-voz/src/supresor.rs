//! **Lo que el filtro lineal no quita**: el supresor de eco residual y el de ruido, en el mismo análisis por tramas
//! (ventana raíz de Hann de `2B`, salto `B`, solape y suma: reconstrucción perfecta con ganancia 1).
//!
//! - **Eco residual**: el filtro deja pasar una parte del eco (la fuga `η`, que estima el cancelador: la parte de la
//!   potencia del eco estimado `|Y|²` que sigue en el error) y la no lineal del altavoz. Su potencia por casilla es
//!   `R = η·|Y|²`, con una cola que decae como la reverberación ([COLA]); la ganancia es la de una resta espectral
//!   sobrestimada: `G = max(g_min, 1 − β·R/|E|²)`. Con la voz del usuario encima `|E|² ≫ R` y `G ≈ 1`: no se la come.
//! - **Ruido**: la potencia del ruido se sigue por **estadística de mínimos** (Martin, 2001: el mínimo de la potencia
//!   suavizada en ventanas de ~1,5 s, con su corrección de sesgo) y la ganancia es la de Wiener con la SNR a priori
//!   «decidida a partir de lo anterior» (Ephraim y Malah, 1984), con un suelo suave (no estropea el reconocedor).
//! - **Presencia de voz cercana** ([Supresor::voz_cercana]): la parte de la potencia de 300 Hz a 3,4 kHz que no es ni
//!   eco residual ni ruido. Es lo que dice si el usuario habla aunque suene el agente.
//!
//! Escrito a partir de la teoría publicada; no copia código de ninguna implementación.

use crate::fft::{Complejo, Fft};

/// La cola del eco residual: lo que queda de un bloque al siguiente (en potencia; ≈ 300 ms de reverberación a 8 ms).
pub const COLA: f32 = 0.63;

/// Cuánto quitar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Supresion {
    /// Sin supresor de eco residual (solo el filtro lineal).
    Ninguna,
    /// Suave: deja algo más de eco residual pero nunca toca la voz encima (para el reconocedor y la interrupción).
    Suave,
    /// Fuerte: para cuando se oye sin cascos en una sala con mucho eco.
    Fuerte,
}

impl Supresion {
    fn parametros(self) -> (f32, f32) {
        // (sobrestimación β, ganancia mínima en potencia de amplitud)
        match self {
            Supresion::Ninguna => (0.0, 1.0),
            Supresion::Suave => (2.0, 0.03),
            Supresion::Fuerte => (4.0, 0.01),
        }
    }
}

pub struct Supresor {
    b: usize,
    ventana: Vec<f32>,
    e_previo: Vec<f32>,
    y_previo: Vec<f32>,
    solape: Vec<f32>,
    marco: Vec<f32>,
    esp_e: Vec<Complejo>,
    esp_y: Vec<Complejo>,
    residual: Vec<f32>,
    ganancia_eco: Vec<f32>,
    // ---- el ruido
    pub ruido_activo: bool,
    suave: Vec<f32>,
    minimo_ahora: Vec<f32>,
    minimos: Vec<Vec<f32>>,
    bloques_en_sub: usize,
    ruido: Vec<f32>,
    ganancia_previa: Vec<f32>,
    pot_previa: Vec<f32>,
    suelo_ruido: f32,
    pub supresion: Supresion,
    arrancado: usize,
    /// Lo de la última trama (para las estadísticas).
    pub voz_cercana: f32,
    pub eco_residual: f32,
    pub potencia_salida: f32,
    pub potencia_ruido: f32,
    casilla_300: usize,
    casilla_3400: usize,
}

/// Para la voz cercana: cuántas veces el eco residual estimado y el ruido tiene que superar la potencia.
const MARGEN_ECO: f32 = 24.0;
const MARGEN_RUIDO: f32 = 3.0;

/// Subventanas de la estadística de mínimos y bloques en cada una (4 × 48 × 8 ms ≈ 1,5 s).
const SUBVENTANAS: usize = 4;
const BLOQUES_POR_SUB: usize = 48;
/// La corrección de sesgo del mínimo (el mínimo de una potencia suavizada queda por debajo de la media).
const SESGO: f32 = 1.8;

impl Supresor {
    pub fn nuevo(b: usize, hercios: u32, supresion: Supresion, ruido: bool) -> Self {
        let n = 2 * b;
        let casillas = b + 1;
        // Raíz de Hann periódica: su cuadrado suma 1 con salto n/2.
        let ventana = (0..n)
            .map(|i| (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n as f64).cos()).sqrt() as f32)
            .collect();
        let hz = hercios as f32 / n as f32;
        Supresor {
            b,
            ventana,
            e_previo: vec![0.0; b],
            y_previo: vec![0.0; b],
            solape: vec![0.0; b],
            marco: vec![0.0; n],
            esp_e: vec![Complejo::CERO; n],
            esp_y: vec![Complejo::CERO; n],
            residual: vec![0.0; casillas],
            ganancia_eco: vec![1.0; casillas],
            ruido_activo: ruido,
            suave: vec![0.0; casillas],
            minimo_ahora: vec![f32::MAX; casillas],
            minimos: vec![vec![f32::MAX; casillas]; SUBVENTANAS],
            bloques_en_sub: 0,
            ruido: vec![0.0; casillas],
            ganancia_previa: vec![1.0; casillas],
            pot_previa: vec![0.0; casillas],
            suelo_ruido: 0.25,
            supresion,
            arrancado: 0,
            voz_cercana: 0.0,
            eco_residual: 0.0,
            potencia_salida: 0.0,
            potencia_ruido: 0.0,
            casilla_300: (300.0 / hz).round() as usize,
            casilla_3400: ((3400.0 / hz).round() as usize).min(b),
        }
    }

    pub fn reiniciar_eco(&mut self) {
        self.residual.iter_mut().for_each(|v| *v = 0.0);
        self.ganancia_eco.iter_mut().for_each(|v| *v = 1.0);
    }

    /// Una trama: el error del filtro `e` y su eco estimado `y` (B muestras cada uno) y la fuga `η` de cada casilla (0:
    /// la referencia no suena). Deja en `salida` las B muestras limpias de la trama anterior (un bloque de retraso).
    pub fn trama(&mut self, fft: &Fft, e: &[f32], y: &[f32], fuga: &[f32], salida: &mut [f32]) {
        let b = self.b;
        let n = 2 * b;
        let casillas = b + 1;
        // El espectro del error.
        for i in 0..b {
            self.marco[i] = self.e_previo[i] * self.ventana[i];
            self.marco[b + i] = e[i] * self.ventana[b + i];
        }
        fft.de_real(&self.marco, &mut self.esp_e);
        // El del eco estimado.
        for i in 0..b {
            self.marco[i] = self.y_previo[i] * self.ventana[i];
            self.marco[b + i] = y[i] * self.ventana[b + i];
        }
        fft.de_real(&self.marco, &mut self.esp_y);
        self.e_previo.copy_from_slice(e);
        self.y_previo.copy_from_slice(y);

        let (beta, gmin) = self.supresion.parametros();
        self.arrancado += 1;
        // ---- el ruido, por estadística de mínimos
        for k in 0..casillas {
            let p = self.esp_e[k].norma2();
            self.suave[k] = if self.arrancado == 1 { p } else { 0.85 * self.suave[k] + 0.15 * p };
            if self.suave[k] < self.minimo_ahora[k] {
                self.minimo_ahora[k] = self.suave[k];
            }
        }
        self.bloques_en_sub += 1;
        if self.bloques_en_sub >= BLOQUES_POR_SUB {
            self.bloques_en_sub = 0;
            self.minimos.rotate_left(1);
            let ultimo = SUBVENTANAS - 1;
            self.minimos[ultimo].copy_from_slice(&self.minimo_ahora);
            self.minimo_ahora.iter_mut().for_each(|v| *v = f32::MAX);
        }
        for k in 0..casillas {
            let mut m = self.minimo_ahora[k];
            for s in &self.minimos {
                m = m.min(s[k]);
            }
            if m == f32::MAX {
                m = self.suave[k];
            }
            self.ruido[k] = SESGO * m;
        }

        // ---- las ganancias
        let mut voz = 0.0f32;
        let mut total = 0.0f32;
        let mut residual_total = 0.0f32;
        let mut ruido_total = 0.0f32;
        let mut salida_total = 0.0f32;
        for k in 0..casillas {
            let pe = self.esp_e[k].norma2() + 1e-9;
            // Eco residual con su cola.
            let r = (fuga[k] * self.esp_y[k].norma2()).max(COLA * self.residual[k]);
            self.residual[k] = r;
            let ge = if beta > 0.0 {
                (1.0 - beta * r / pe).max(gmin).min(1.0)
            } else {
                1.0
            };
            // Baja enseguida, sube algo más despacio (no deja escapar la cola del eco entre tramas).
            let ge = if ge < self.ganancia_eco[k] { ge } else { 0.5 * self.ganancia_eco[k] + 0.5 * ge };
            self.ganancia_eco[k] = ge;
            // Wiener con la SNR a priori decidida a partir de lo anterior.
            let gn = if self.ruido_activo {
                let nk = self.ruido[k] + 1e-9;
                let post = pe / nk;
                let previa = self.ganancia_previa[k] * self.ganancia_previa[k] * self.pot_previa[k] / nk;
                let xi = (0.96 * previa + 0.04 * (post - 1.0).max(0.0)).max(1e-3);
                (xi / (1.0 + xi)).max(self.suelo_ruido)
            } else {
                1.0
            };
            let g = ge * gn;
            self.ganancia_previa[k] = gn;
            self.pot_previa[k] = pe * ge * ge;
            if k >= self.casilla_300 && k <= self.casilla_3400 {
                total += pe;
                // Con mucho margen sobre el eco residual estimado (la fuga es una media: en algunas casillas queda
                // más) y sobre el ruido: lo que sobra es voz cercana de verdad.
                voz += (pe - MARGEN_ECO * r - MARGEN_RUIDO * self.ruido[k]).max(0.0);
                residual_total += r;
                ruido_total += self.ruido[k];
                salida_total += pe * g * g;
            }
            self.esp_e[k] = self.esp_e[k].escalar(g);
        }
        self.voz_cercana = if total > 0.0 { voz / total } else { 0.0 };
        // En potencia por muestra (la FFT de 2B con ventana de Hann raíz: ‖·‖² ≈ B·potencia).
        let escala = 1.0 / (b as f32 * n as f32 / 2.0);
        self.eco_residual = residual_total * escala;
        self.potencia_ruido = ruido_total * escala;
        self.potencia_salida = salida_total * escala;

        // ---- de vuelta al tiempo, con solape y suma
        fft.a_real(&mut self.esp_e, &mut self.marco);
        for i in 0..b {
            salida[i] = self.solape[i] + self.marco[i] * self.ventana[i];
            self.solape[i] = self.marco[b + i] * self.ventana[b + i];
        }
    }
}
