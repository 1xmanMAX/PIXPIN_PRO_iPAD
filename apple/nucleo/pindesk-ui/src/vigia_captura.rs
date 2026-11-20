//! **Que la captura nunca deje la app parada** (15-nov-2026, el usuario:
//! «al tomar captura de pantalla la app solo se para y deja de funcionar»).
//!
//! Dos decisiones puras, sin Windows, para poder probarlas:
//!
//! - [`espera_wgc`]: congelar la pantalla va por el duplicador (ms), y si no
//!   da fotograma por Windows.Graphics.Capture, que puede tardar o no
//!   contestar; todo eso con el hilo de la interfaz sin bombear. Hay un
//!   presupuesto para TODOS los monitores: lo que quede decide cuanto se
//!   espera a WGC, o si se salta directo a GDI (que no espera a nadie).
//! - [`VigiaOverlay`]: el overlay a pantalla completa no tiene mas salida que
//!   la que le de el usuario. Si no le llega nada durante mucho rato (no es
//!   la ventana de delante y nadie lo toca, o nadie lo toca en dos minutos),
//!   se cierra solo: un overlay sordo encima de todo es, para el usuario,
//!   el PC colgado.

use std::time::Duration;

/// Lo que se puede tardar en congelar todos los monitores, como mucho, antes
/// de dejar de esperar a WGC.
pub const PRESUPUESTO_CONGELAR: Duration = Duration::from_millis(1500);
/// Lo que se espera a WGC en un monitor, como mucho.
pub const TOPE_WGC: Duration = Duration::from_millis(800);
/// Por debajo de esto no merece la pena preguntar a WGC: su primer
/// fotograma no llega tan deprisa.
pub const MINIMO_WGC: Duration = Duration::from_millis(120);

/// **Cuanto esperar a WGC** con `gastado` ya del presupuesto, o `None` para
/// ir directo a GDI.
pub fn espera_wgc(
    gastado: Duration,
    presupuesto: Duration,
    tope: Duration,
    minimo: Duration,
) -> Option<Duration> {
    let queda = presupuesto.checked_sub(gastado)?;
    let espera = queda.min(tope);
    (espera >= minimo).then_some(espera)
}

/// Sin tocar el overlay ni ser la ventana de delante, cuanto se aguanta.
pub const FUERA_SIN_ENTRADA_MS: u64 = 15_000;
/// Sin tocar el overlay, aunque sea la de delante, cuanto se aguanta.
pub const SIN_ENTRADA_MS: u64 = 120_000;
/// Cada cuanto mira el overlay si sigue vivo.
pub const LATIDO_MS: u32 = 500;

/// Por que se cerro solo el overlay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CierreSolo {
    /// No era la ventana de delante y nadie lo toco en
    /// [`FUERA_SIN_ENTRADA_MS`]: el teclado iba a otra parte.
    SinFoco,
    /// Nadie lo toco en [`SIN_ENTRADA_MS`].
    Abandonado,
}

/// **El vigia del overlay.** El reloj lo pone quien llama (`ahora_ms`), para
/// que las pruebas no esperen.
#[derive(Debug, Clone, Copy)]
pub struct VigiaOverlay {
    ultima_entrada_ms: u64,
}

impl VigiaOverlay {
    /// Al abrirse el overlay: abrirlo cuenta como lo ultimo que hizo el
    /// usuario.
    pub fn nuevo(ahora_ms: u64) -> Self {
        Self {
            ultima_entrada_ms: ahora_ms,
        }
    }

    /// El usuario hizo algo (raton, teclado, rueda).
    pub fn entrada(&mut self, ahora_ms: u64) {
        self.ultima_entrada_ms = self.ultima_entrada_ms.max(ahora_ms);
    }

    /// **Si hay que cerrarlo ya**, mirando si es la ventana de delante.
    pub fn mirar(&self, ahora_ms: u64, delante: bool) -> Option<CierreSolo> {
        let quieto = ahora_ms.saturating_sub(self.ultima_entrada_ms);
        if quieto >= SIN_ENTRADA_MS {
            Some(CierreSolo::Abandonado)
        } else if !delante && quieto >= FUERA_SIN_ENTRADA_MS {
            Some(CierreSolo::SinFoco)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn con_presupuesto_de_sobra_se_espera_el_tope_de_wgc() {
        assert_eq!(
            espera_wgc(MS(10), PRESUPUESTO_CONGELAR, TOPE_WGC, MINIMO_WGC),
            Some(TOPE_WGC)
        );
    }

    #[test]
    fn con_poco_presupuesto_se_espera_solo_lo_que_queda() {
        assert_eq!(
            espera_wgc(MS(1200), PRESUPUESTO_CONGELAR, TOPE_WGC, MINIMO_WGC),
            Some(MS(300))
        );
    }

    #[test]
    fn caso_negativo_sin_presupuesto_se_va_directo_a_gdi() {
        // Gastado de mas (el primer monitor ya espero a WGC).
        assert_eq!(
            espera_wgc(MS(1600), PRESUPUESTO_CONGELAR, TOPE_WGC, MINIMO_WGC),
            None
        );
        // Justo en el borde: lo que queda no da para un fotograma de WGC.
        assert_eq!(
            espera_wgc(MS(1400), PRESUPUESTO_CONGELAR, TOPE_WGC, MINIMO_WGC),
            None
        );
    }

    #[test]
    fn dos_monitores_sin_duplicador_no_pasan_del_presupuesto() {
        // Cada uno espera a WGC lo que le toque y no llega nada: el total
        // esperado no pasa del presupuesto.
        let mut gastado = Duration::ZERO;
        for _ in 0..4 {
            if let Some(e) = espera_wgc(gastado, PRESUPUESTO_CONGELAR, TOPE_WGC, MINIMO_WGC) {
                gastado += e;
            }
        }
        assert!(gastado <= PRESUPUESTO_CONGELAR, "{gastado:?}");
    }

    #[test]
    fn el_overlay_tocado_o_delante_no_se_cierra() {
        let mut v = VigiaOverlay::nuevo(1_000);
        assert_eq!(v.mirar(1_000 + FUERA_SIN_ENTRADA_MS - 1, false), None);
        // Delante, aunque nadie lo toque un rato: es lo normal (mirar antes
        // de elegir).
        assert_eq!(v.mirar(1_000 + 60_000, true), None);
        // Tocarlo vuelve a contar desde ahi.
        v.entrada(1_000 + 100_000);
        assert_eq!(v.mirar(1_000 + 100_000 + SIN_ENTRADA_MS - 1, true), None);
    }

    #[test]
    fn caso_negativo_sordo_y_sin_foco_se_cierra_solo() {
        let v = VigiaOverlay::nuevo(0);
        assert_eq!(
            v.mirar(FUERA_SIN_ENTRADA_MS, false),
            Some(CierreSolo::SinFoco)
        );
    }

    #[test]
    fn caso_negativo_abandonado_se_cierra_aunque_este_delante() {
        let v = VigiaOverlay::nuevo(0);
        assert_eq!(v.mirar(SIN_ENTRADA_MS, true), Some(CierreSolo::Abandonado));
    }

    #[test]
    fn un_reloj_que_va_hacia_atras_no_cierra_nada() {
        let mut v = VigiaOverlay::nuevo(50_000);
        v.entrada(10);
        assert_eq!(v.mirar(0, false), None);
    }
}
