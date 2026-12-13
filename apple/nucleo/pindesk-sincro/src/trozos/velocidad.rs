//! **A que velocidad van los trozos** (Android `VelocidadDeTrozos.kt`,
//! §8.1): se mide con trozos seguidos y se suaviza (70 % lo de antes, 30 %
//! lo nuevo), para que la barra y el «quedan 3 min» no bailen.
//!
//! - Una muestra vale si junta **al menos 2 trozos, 128 KB y 500 ms**.
//! - Una pausa de **mas de 2 s** entre trozos empieza la muestra de nuevo:
//!   no cuenta como lentitud.
//! - Una muestra de **mas de 60 s** se tira.
//!
//! Lo puro, con la hora de fuera.

use std::sync::atomic::{AtomicU64, Ordering};

pub const PAUSA: i64 = 2_000;
pub const MINIMO_DE_TIEMPO: i64 = 500;
pub const MINIMO_DE_BYTES: i64 = 128 * 1024;
pub const MUESTRA_MAXIMA: i64 = 60_000;

#[derive(Debug, Clone)]
pub struct Velocidad {
    desde: i64,
    ultimo: i64,
    bytes: i64,
    trozos: u32,
    /// Bytes por segundo, suavizado; 0 hasta la primera muestra buena.
    pub bytes_por_segundo: f64,
}

impl Default for Velocidad {
    fn default() -> Self {
        Velocidad {
            desde: -1,
            ultimo: -1,
            bytes: 0,
            trozos: 0,
            bytes_por_segundo: 0.0,
        }
    }
}

impl Velocidad {
    /// Llego (o salio) un trozo de `n` bytes a la hora `ahora` (ms).
    pub fn apuntar(&mut self, ahora: i64, n: i64) {
        if self.desde < 0 || ahora - self.ultimo > PAUSA {
            self.empezar(ahora);
            self.ultimo = ahora;
            return;
        }
        self.ultimo = ahora;
        self.bytes += n;
        self.trozos += 1;
        let dt = ahora - self.desde;
        if dt > MUESTRA_MAXIMA {
            self.empezar(ahora);
            return;
        }
        if self.trozos >= 2 && self.bytes >= MINIMO_DE_BYTES && dt >= MINIMO_DE_TIEMPO {
            let nueva = self.bytes as f64 * 1000.0 / dt as f64;
            self.bytes_por_segundo = if self.bytes_por_segundo == 0.0 {
                nueva
            } else {
                self.bytes_por_segundo * 0.7 + nueva * 0.3
            };
            self.empezar(ahora);
        }
    }

    /// Lo que falta para `restante` bytes a esta velocidad, en ms.
    pub fn quedan(&self, restante: i64) -> Option<i64> {
        (self.bytes_por_segundo > 0.0)
            .then(|| (restante.max(0) as f64 * 1000.0 / self.bytes_por_segundo) as i64)
    }

    /// El primer trozo de una muestra solo marca la hora.
    fn empezar(&mut self, ahora: i64) {
        self.desde = ahora;
        self.bytes = 0;
        self.trozos = 0;
    }
}

static AHORA: AtomicU64 = AtomicU64::new(0);

/// La velocidad de la ultima vuelta por trozos (bytes/s), para la barra.
pub fn ahora() -> f64 {
    f64::from_bits(AHORA.load(Ordering::Relaxed))
}

pub fn publicar(v: f64) {
    AHORA.store(v.to_bits(), Ordering::Relaxed);
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: f64, b: f64, margen: f64) {
        assert!((a - b).abs() <= margen, "{a} no es {b}");
    }

    #[test]
    fn se_suaviza_70_30_y_una_pausa_no_cuenta_como_lentitud() {
        let mut v = Velocidad::default();
        let k = 64 * 1024;
        v.apuntar(0, k);
        for i in 1..=8 {
            v.apuntar(i * 64, k);
        }
        cerca(v.bytes_por_segundo, 1_024_000.0, 1.0);
        for i in 1..=16 {
            v.apuntar(512 + i * 32, k);
        }
        cerca(v.bytes_por_segundo, 1_331_200.0, 1.0);
        let vuelta = 1024 + 5_000;
        v.apuntar(vuelta, k);
        for i in 1..=8 {
            v.apuntar(vuelta + i * 64, k);
        }
        cerca(
            v.bytes_por_segundo,
            1_331_200.0 * 0.7 + 1_024_000.0 * 0.3,
            1.0,
        );
        cerca(
            v.quedan((v.bytes_por_segundo * 2.0) as i64).unwrap() as f64,
            2_000.0,
            2.0,
        );
        let mut nueva = Velocidad::default();
        nueva.apuntar(0, k);
        nueva.apuntar(100, k);
        assert_eq!(nueva.bytes_por_segundo, 0.0);
        assert!(nueva.quedan(1000).is_none());
    }
}
