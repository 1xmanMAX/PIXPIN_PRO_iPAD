//! **El diagnostico de un visor** (como `rendimiento/Diagnostico.kt` de
//! Android, 7f0c167e y 788f4b94): lo que de verdad pasa al pintar en el
//! equipo del usuario, para leerlo en el registro y mandarnoslo.
//!
//! Quien pinta apunta cada fotograma ([`Diagnostico::fotograma`]): cuanto paso
//! desde el anterior (solo los seguidos: un hueco de mas de [`HUECO_MS`] es
//! que no habia nada que pintar, no un tiron), cuanto tardo en mandarlo todo
//! a la tarjeta y cuantos dibujos e indices fueron (y, en el 3D, cuantos
//! trozos se quitaron por caer fuera de la pantalla). De ahi salen los
//! fotogramas por segundo y lo que tarda el del medio (p50) y el de los
//! peores (p95).
//!
//! Cada [`CADA`] de pintar seguido, y al cerrar, el visor lo apunta en el
//! registro con [`Diagnostico::apuntar`] (`tracing::info!`, objetivo
//! `pindesk_cad::diagnostico`): asi se ve en el `pindesk.log` del usuario sin
//! ninguna pantalla nueva. Portable: las pruebas de aqui.

use std::time::{Duration, Instant};

/// Los fotogramas que se guardan para el resumen.
pub const N: usize = 240;
/// Mas separados que esto no son seguidos.
pub const HUECO_MS: f32 = 250.0;
/// Cada cuanto se apunta en el registro mientras se pinta.
pub const CADA: Duration = Duration::from_secs(10);

/// Lo de los ultimos [`N`] fotogramas seguidos.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Resumen {
    /// Los seguidos desde el ultimo [`Diagnostico::vaciar`].
    pub fotogramas: u32,
    pub fps: f32,
    /// El intervalo entre fotogramas: el del medio, el de los peores y el
    /// peor, en ms.
    pub p50: f32,
    pub p95: f32,
    pub peor: f32,
    /// Lo que tarda mandarlo todo (la CPU), en ms.
    pub cpu_p50: f32,
    pub cpu_p95: f32,
    /// Los del ultimo fotograma y los picos.
    pub dibujos: u32,
    pub indices: u64,
    pub max_dibujos: u32,
    pub max_indices: u64,
    /// Los que tardaron mas de 1,6 refrescos.
    pub lentos: u32,
    /// Lo que se quito en el ultimo fotograma (trozos del 3D o teselas del
    /// plano fuera de la pantalla) de lo que habia.
    pub quitados: u32,
    pub de: u32,
}

/// El diagnostico de un visor (uno por ventana, en su hilo).
#[derive(Debug, Clone)]
pub struct Diagnostico {
    intervalos: Vec<f32>,
    cpus: Vec<f32>,
    siguiente: usize,
    total: u32,
    dibujos: u32,
    indices: u64,
    max_dibujos: u32,
    max_indices: u64,
    quitados: u32,
    de: u32,
    anterior: Option<Instant>,
    apuntado: Option<Instant>,
    /// Desde cuanto un intervalo no es seguido ([`HUECO_MS`]; el 3D, que ya
    /// quita las pausas del raton, pasa mas: [`Diagnostico::con_hueco`]).
    hueco_ms: f32,
}

impl Default for Diagnostico {
    fn default() -> Self {
        Diagnostico {
            intervalos: Vec::with_capacity(N),
            cpus: Vec::with_capacity(N),
            siguiente: 0,
            total: 0,
            dibujos: 0,
            indices: 0,
            max_dibujos: 0,
            max_indices: 0,
            quitados: 0,
            de: 0,
            anterior: None,
            apuntado: None,
            hueco_ms: HUECO_MS,
        }
    }
}

/// El valor por debajo del cual queda la `parte` (0..1) de una lista
/// ordenada.
pub fn percentil(ordenada: &[f32], parte: f32) -> f32 {
    if ordenada.is_empty() {
        return 0.0;
    }
    let ultimo = (ordenada.len() - 1) as f32;
    let i = (parte * ultimo).clamp(0.0, ultimo);
    let a = i as usize;
    let b = (a + 1).min(ordenada.len() - 1);
    ordenada[a] + (ordenada[b] - ordenada[a]) * (i - a as f32)
}

impl Diagnostico {
    /// Con otro hueco: el 3D (Android 0.217, `Diagnostico(huecoMs =
    /// RitmoEnMarcha.HUECO_MS)`) le pasa el intervalo del gesto
    /// ([`Diagnostico::fotograma_con`]), ya sin las pausas del raton: un
    /// fotograma de medio segundo moviendo un modelo grande es ir lento y
    /// tiene que verse en el registro.
    pub fn con_hueco(hueco_ms: f32) -> Self {
        Diagnostico {
            hueco_ms,
            ..Default::default()
        }
    }

    /// Como [`Diagnostico::fotograma`], con el intervalo que dice quien
    /// pinta (`None`: no fue seguido).
    pub fn fotograma_con(
        &mut self,
        intervalo_ms: Option<f32>,
        cpu: Duration,
        dibujos: u32,
        indices: u64,
        quitados: u32,
        de: u32,
    ) {
        self.anterior = Some(Instant::now());
        self.anotar(intervalo_ms, cpu.as_secs_f32() * 1000.0, dibujos, indices);
        (self.quitados, self.de) = (quitados, de);
    }

    /// Un fotograma pintado ahora: lo que tardo en mandarse (`cpu`) y lo que
    /// se mando; `quitados` de `de`: lo que no se pinto por no verse.
    pub fn fotograma(&mut self, cpu: Duration, dibujos: u32, indices: u64, quitados: u32, de: u32) {
        let ahora = Instant::now();
        let intervalo = self
            .anterior
            .map(|a| ahora.duration_since(a).as_secs_f32() * 1000.0);
        self.anterior = Some(ahora);
        self.anotar(intervalo, cpu.as_secs_f32() * 1000.0, dibujos, indices);
        (self.quitados, self.de) = (quitados, de);
    }

    /// [`Diagnostico::fotograma`] con el intervalo dado (las pruebas).
    pub fn anotar(&mut self, intervalo_ms: Option<f32>, cpu_ms: f32, dibujos: u32, indices: u64) {
        self.dibujos = dibujos;
        self.indices = indices;
        self.max_dibujos = self.max_dibujos.max(dibujos);
        self.max_indices = self.max_indices.max(indices);
        let Some(i) = intervalo_ms.filter(|i| *i > 0.0 && *i <= self.hueco_ms) else {
            return;
        };
        if self.intervalos.len() < N {
            self.intervalos.push(i);
            self.cpus.push(cpu_ms);
        } else {
            self.intervalos[self.siguiente] = i;
            self.cpus[self.siguiente] = cpu_ms;
        }
        self.siguiente = (self.siguiente + 1) % N;
        self.total += 1;
    }

    pub fn vaciar(&mut self) {
        *self = Diagnostico {
            apuntado: self.apuntado,
            hueco_ms: self.hueco_ms,
            ..Default::default()
        };
    }

    /// Lo de los ultimos fotogramas seguidos; `ideal_ms`: lo que dura un
    /// refresco de la pantalla.
    pub fn resumen(&self, ideal_ms: f32) -> Resumen {
        let mut r = Resumen {
            fotogramas: self.total,
            dibujos: self.dibujos,
            indices: self.indices,
            max_dibujos: self.max_dibujos,
            max_indices: self.max_indices,
            quitados: self.quitados,
            de: self.de,
            ..Default::default()
        };
        if self.intervalos.is_empty() {
            return r;
        }
        let mut a = self.intervalos.clone();
        let mut b = self.cpus.clone();
        let media = a.iter().sum::<f32>() / a.len() as f32;
        r.lentos = a.iter().filter(|&&i| i > ideal_ms * 1.6).count() as u32;
        a.sort_by(f32::total_cmp);
        b.sort_by(f32::total_cmp);
        r.fps = 1000.0 / media;
        r.p50 = percentil(&a, 0.5);
        r.p95 = percentil(&a, 0.95);
        r.peor = *a.last().unwrap_or(&0.0);
        r.cpu_p50 = percentil(&b, 0.5);
        r.cpu_p95 = percentil(&b, 0.95);
        r
    }

    /// Si toca apuntarlo en el registro (cada [`CADA`] con fotogramas nuevos).
    pub fn toca_apuntar(&self) -> bool {
        self.total > 0 && self.apuntado.is_none_or(|a| a.elapsed() >= CADA)
    }

    /// **Lo apunta en el registro** (`visor`: «plano», «3d») y empieza otra
    /// tanda. Sin fotogramas seguidos no apunta nada.
    pub fn apuntar(&mut self, visor: &str, motor: &str) {
        if self.total == 0 {
            return;
        }
        let r = self.resumen(1000.0 / 60.0);
        tracing::info!(
            target: "pindesk_cad::diagnostico",
            visor,
            motor,
            fotogramas = r.fotogramas,
            fps = format!("{:.1}", r.fps),
            p50_ms = format!("{:.1}", r.p50),
            p95_ms = format!("{:.1}", r.p95),
            peor_ms = format!("{:.1}", r.peor),
            cpu_p50_ms = format!("{:.1}", r.cpu_p50),
            cpu_p95_ms = format!("{:.1}", r.cpu_p95),
            lentos = r.lentos,
            dibujos = r.dibujos,
            max_dibujos = r.max_dibujos,
            indices = r.indices,
            max_indices = r.max_indices,
            quitados = r.quitados,
            de = r.de,
            "diagnostico del visor"
        );
        self.vaciar();
        self.apuntado = Some(Instant::now());
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_ritmo_sale_de_los_seguidos() {
        let mut d = Diagnostico::default();
        for k in 0..100 {
            // Uno de cada diez, un tiron de 50 ms.
            let i = if k % 10 == 9 { 50.0 } else { 16.0 };
            d.anotar(Some(i), 4.0, 12, 30_000);
        }
        // Un hueco largo no cuenta (no habia nada que pintar).
        d.anotar(Some(5_000.0), 4.0, 3, 10);
        d.anotar(None, 4.0, 3, 10);
        let r = d.resumen(1000.0 / 60.0);
        assert_eq!(r.fotogramas, 100);
        assert!((r.p50 - 16.0).abs() < 1e-3, "{r:?}");
        assert!(r.p95 > 40.0 && r.peor == 50.0, "{r:?}");
        assert_eq!(r.lentos, 10);
        assert!((r.fps - 1000.0 / 19.4).abs() < 0.1, "{r:?}");
        assert_eq!((r.dibujos, r.max_dibujos, r.max_indices), (3, 12, 30_000));
        assert!(d.toca_apuntar());
        d.apuntar("plano", "prueba");
        assert!(!d.toca_apuntar());
        assert_eq!(d.resumen(16.7).fotogramas, 0);
    }

    #[test]
    fn con_hueco_largo_lo_muy_lento_cuenta_y_se_queda_al_vaciar() {
        let mut d = Diagnostico::con_hueco(2_000.0);
        for _ in 0..10 {
            d.anotar(Some(400.0), 380.0, 9, 9);
        }
        d.anotar(Some(2_500.0), 1.0, 1, 1);
        let r = d.resumen(1000.0 / 60.0);
        assert_eq!((r.fotogramas, r.lentos), (10, 10));
        assert!((r.p50 - 400.0).abs() < 1e-3, "{r:?}");
        d.vaciar();
        d.anotar(Some(400.0), 1.0, 1, 1);
        assert_eq!(d.resumen(16.7).fotogramas, 1);
        // El de siempre, como antes: 400 ms es un hueco.
        let mut p = Diagnostico::default();
        p.anotar(Some(400.0), 1.0, 1, 1);
        assert_eq!(p.resumen(16.7).fotogramas, 0);
    }

    #[test]
    fn se_guardan_los_ultimos_y_sin_nada_no_hay_ritmo() {
        let d = Diagnostico::default();
        assert_eq!(d.resumen(16.7).fps, 0.0);
        assert!(!d.toca_apuntar());
        let mut d = Diagnostico::default();
        for k in 0..(N + 50) {
            d.anotar(Some(if k < 50 { 100.0 } else { 10.0 }), 1.0, 1, 1);
        }
        // Los 50 primeros (lentos) ya salieron.
        let r = d.resumen(16.7);
        assert_eq!(r.fotogramas as usize, N + 50);
        assert!((r.peor - 10.0).abs() < 1e-3, "{r:?}");
        assert_eq!(percentil(&[1.0, 2.0, 3.0], 0.5), 2.0);
        assert_eq!(percentil(&[], 0.5), 0.0);
    }
}
