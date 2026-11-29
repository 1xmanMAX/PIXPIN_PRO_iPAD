//! **El control automático de ganancia** (opcional): lleva la voz cercana hacia [OBJETIVO_DBFS] subiendo como mucho
//! `max_db`, solo con voz (no sube el ruido en los silencios), con cambios lentos y un limitador suave al final.

/// El nivel al que se lleva la voz (dBFS, en valor eficaz).
pub const OBJETIVO_DBFS: f32 = -22.0;

pub struct Agc {
    pub max_db: f32,
    nivel_db: f32,
    ganancia_db: f32,
}

impl Agc {
    pub fn nuevo(max_db: f32) -> Self {
        Agc { max_db, nivel_db: OBJETIVO_DBFS, ganancia_db: 0.0 }
    }

    pub fn ganancia_db(&self) -> f32 {
        self.ganancia_db
    }

    /// Un bloque (en −1..1, en el sitio). `voz`: si hay voz cercana en él.
    pub fn bloque(&mut self, x: &mut [f32], voz: bool) {
        if voz {
            let p = x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32;
            let db = 10.0 * (p + 1e-12).log10();
            // Sube deprisa, baja despacio: el nivel es el de las sílabas, no el de las pausas entre ellas.
            let a = if db > self.nivel_db { 0.3 } else { 0.03 };
            self.nivel_db += a * (db - self.nivel_db);
        }
        let deseada = (OBJETIVO_DBFS - self.nivel_db).clamp(0.0, self.max_db);
        // Medio dB por bloque como mucho.
        self.ganancia_db += (deseada - self.ganancia_db).clamp(-0.5, 0.5);
        let g = 10f32.powf(self.ganancia_db / 20.0);
        for v in x.iter_mut() {
            *v = limitar(*v * g);
        }
    }
}

/// Un limitador suave: lineal hasta 0,7 y luego se acerca a 1 sin pasarlo.
#[inline]
pub fn limitar(v: f32) -> f32 {
    let a = v.abs();
    if a <= 0.7 {
        v
    } else {
        let s = 0.7 + 0.3 * ((a - 0.7) / 0.3).tanh();
        s.copysign(v)
    }
}
