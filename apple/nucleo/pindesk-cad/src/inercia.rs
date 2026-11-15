//! **El plano sigue un poco al soltarlo** (como `GestoFluido.kt` de Android,
//! 7f0c167e y 130d4532): al arrastrar con el raton, se apunta por donde va
//! ([`Velocidad`]); al soltar con rumbo y prisa, el plano sale con esa
//! velocidad y se va frenando solo ([`Inercia`]), como cualquier mapa. Se
//! para al bajar de [`MINIMA`] pixeles por segundo, o al volver a tocar.
//!
//! Se apaga en Ajustes → General → Rendimiento («Inercia al mover los
//! planos», `[rendimiento] inercia_planos`): la app lo dice con [`fijar`].
//! Portable: las pruebas de aqui.

use std::sync::atomic::{AtomicBool, Ordering};

/// Cae a 1/e cada `TAU` segundos; en total recorre `velocidad × TAU`.
pub const TAU: f64 = 0.3;
/// Por debajo de esto (pixeles por segundo) se acaba.
pub const MINIMA: f32 = 30.0;
/// Desde que velocidad al soltar hay inercia, en pixeles logicos por segundo
/// (menos es un raton que se suelta despacio, que quiere dejarlo ahi).
pub const PARA_EMPEZAR: f32 = 220.0;
/// Lo mas rapido que sale, en pixeles logicos por segundo.
pub const MAXIMA: f32 = 6000.0;
/// Los ultimos milisegundos que cuentan para la velocidad.
pub const VENTANA_MS: f32 = 90.0;
/// Con el raton parado mas que esto antes de soltar, no hay inercia.
pub const PARADO_MS: f32 = 45.0;
const N: usize = 16;

static ACTIVA: AtomicBool = AtomicBool::new(true);

/// Si los planos siguen al soltarlos (de fabrica, si). La pone la app con el
/// ajuste; vale para el proximo arrastre.
pub fn fijar(si: bool) {
    ACTIVA.store(si, Ordering::Relaxed);
}

pub fn activa() -> bool {
    ACTIVA.load(Ordering::Relaxed)
}

/// **La velocidad del arrastre**: lo que se corrio el raton en cada aviso y
/// cuando, y su velocidad de los ultimos [`VENTANA_MS`].
#[derive(Debug, Clone, Default)]
pub struct Velocidad {
    ts: [f32; N],
    xs: [f32; N],
    ys: [f32; N],
    cuantos: usize,
    ultimo: usize,
    x: f32,
    y: f32,
}

impl Velocidad {
    pub fn empezar(&mut self) {
        *self = Velocidad::default();
    }

    /// El raton se corrio (`dx`, `dy`) pixeles a los `ms` (un reloj
    /// cualquiera que no vuelva atras).
    pub fn mover(&mut self, dx: f32, dy: f32, ms: f32) {
        self.x += dx;
        self.y += dy;
        self.ultimo = if self.cuantos == 0 {
            0
        } else {
            (self.ultimo + 1) % N
        };
        self.ts[self.ultimo] = ms;
        self.xs[self.ultimo] = self.x;
        self.ys[self.ultimo] = self.y;
        self.cuantos = (self.cuantos + 1).min(N);
    }

    fn indice(&self, atras: usize) -> usize {
        (self.ultimo + N - atras % N) % N
    }

    /// La velocidad (pixeles por segundo) a los `ahora_ms`: cero si no hay
    /// dos avisos o el raton lleva [`PARADO_MS`] quieto.
    pub fn calcular(&self, ahora_ms: f32) -> (f32, f32) {
        if self.cuantos < 2 || ahora_ms - self.ts[self.ultimo] > PARADO_MS {
            return (0.0, 0.0);
        }
        // El mas viejo dentro de la ventana.
        let mut k = 1;
        while k < self.cuantos - 1
            && self.ts[self.ultimo] - self.ts[self.indice(k + 1)] <= VENTANA_MS
        {
            k += 1;
        }
        let viejo = self.indice(k);
        let dt = self.ts[self.ultimo] - self.ts[viejo];
        if dt < 4.0 {
            return (0.0, 0.0);
        }
        (
            (self.xs[self.ultimo] - self.xs[viejo]) / dt * 1000.0,
            (self.ys[self.ultimo] - self.ys[viejo]) / dt * 1000.0,
        )
    }
}

/// **El plano siguiendo tras soltarlo**.
#[derive(Debug, Clone, PartialEq)]
pub struct Inercia {
    vx0: f32,
    vy0: f32,
    hecho_x: f64,
    hecho_y: f64,
    t: f64,
    acabada: bool,
}

impl Inercia {
    /// Con la velocidad del raton al soltar (`vx`, `vy`, pixeles por segundo)
    /// y la escala de la pantalla (`escala`: 1 a 96 ppp). `None` si va
    /// demasiado despacio para seguir ([`PARA_EMPEZAR`]).
    pub fn al_soltar(vx: f32, vy: f32, escala: f32) -> Option<Inercia> {
        let e = escala.max(0.5);
        let v = vx.hypot(vy);
        if !(v >= PARA_EMPEZAR * e) || !v.is_finite() {
            return None;
        }
        let k = (MAXIMA * e / v).min(1.0);
        Some(Inercia {
            vx0: vx * k,
            vy0: vy * k,
            hecho_x: 0.0,
            hecho_y: 0.0,
            t: 0.0,
            acabada: false,
        })
    }

    /// Avanza `ms` milisegundos: lo que hay que correr la vista en este paso,
    /// en pixeles. Tras el ultimo, [`Inercia::acabada`].
    pub fn paso(&mut self, ms: f32) -> (f32, f32) {
        if self.acabada {
            return (0.0, 0.0);
        }
        self.t += ms.clamp(0.0, 100.0) as f64 / 1000.0;
        let f = 1.0 - (-self.t / TAU).exp();
        let (x, y) = (self.vx0 as f64 * TAU * f, self.vy0 as f64 * TAU * f);
        let d = ((x - self.hecho_x) as f32, (y - self.hecho_y) as f32);
        (self.hecho_x, self.hecho_y) = (x, y);
        if (self.vx0.hypot(self.vy0) as f64) * (-self.t / TAU).exp() < MINIMA as f64 {
            self.acabada = true;
        }
        d
    }

    pub fn acabada(&self) -> bool {
        self.acabada
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_velocidad_es_la_de_los_ultimos_avisos() {
        let mut v = Velocidad::default();
        v.empezar();
        // 10 px cada 10 ms: 1000 px/s en x.
        for k in 0..20 {
            v.mover(10.0, -5.0, k as f32 * 10.0);
        }
        let (vx, vy) = v.calcular(190.0);
        assert!(
            (vx - 1000.0).abs() < 1.0 && (vy + 500.0).abs() < 1.0,
            "{vx} {vy}"
        );
        // Parado antes de soltar: sin velocidad.
        assert_eq!(v.calcular(190.0 + PARADO_MS + 1.0), (0.0, 0.0));
        // Caso negativo: un solo aviso no tiene velocidad.
        let mut uno = Velocidad::default();
        uno.mover(50.0, 0.0, 0.0);
        assert_eq!(uno.calcular(1.0), (0.0, 0.0));
    }

    #[test]
    fn la_inercia_frena_sola_y_recorre_velocidad_por_tau() {
        let mut i = Inercia::al_soltar(2000.0, 0.0, 1.0).unwrap();
        let mut x = 0.0f32;
        let mut pasos = 0;
        while !i.acabada() && pasos < 1000 {
            let (dx, dy) = i.paso(16.0);
            assert!(dx >= 0.0 && dy == 0.0);
            x += dx;
            pasos += 1;
        }
        assert!(i.acabada());
        // Casi todo velocidad × TAU (600 px), y en menos de dos segundos.
        assert!((x - 600.0).abs() < 600.0 * 0.03, "{x}");
        assert!(pasos < 120, "{pasos}");
        assert_eq!(i.paso(16.0), (0.0, 0.0));
        // Despacio no sale; muy rapido, con su tope.
        assert!(Inercia::al_soltar(100.0, 50.0, 1.0).is_none());
        assert!(Inercia::al_soltar(f32::NAN, 0.0, 1.0).is_none());
        let r = Inercia::al_soltar(60_000.0, 0.0, 1.5).unwrap();
        assert!((r.vx0 - MAXIMA * 1.5).abs() < 1e-3);
    }

    #[test]
    fn se_puede_apagar() {
        assert!(activa());
        fijar(false);
        assert!(!activa());
        fijar(true);
        assert!(activa());
    }
}
