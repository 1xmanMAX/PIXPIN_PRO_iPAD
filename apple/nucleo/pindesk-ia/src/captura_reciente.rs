//! **La captura, rapida y pequeña** (Android `0ed8ffc8`, `CapturaReciente`,
//! 15-nov-2026, el dueño: «que las capturas vayan rapidas, que la
//! conversacion sea fluida»). Lo puro de lo que mira la pildora del agente
//! (`agente_global::ver`), sin Windows:
//!
//! - [`medidas`]: la captura va reducida a [`LADO`] de lado mayor (nunca se
//!   agranda). Una pantalla de 1920×1080 da 1024×576: ~0,6 Mpx, por debajo
//!   de lo que guarda DeepSeek (reduce a ~1300×1300 y cobra 1024 tokens como
//!   mucho por imagen) y por encima de los ~544×544 que agranda.
//! - **Con precision** (Android `f581008e`, 17-nov-2026): lo que mira el
//!   modelo para acercar y marcar por coordenadas ya no va a [`LADO`] sino a
//!   lo que aprovecha cada modelo (DeepSeek ~1300×1300 de pixeles, Claude
//!   ~1080p): `pindesk_agente::vista_precisa::Presupuesto`. [`LADO`] queda
//!   para la foto ligera de respaldo y para el OCR sin vision.
//! - [`CALIDAD`]: JPEG a 60 (unas decenas de KB para una ventana tipica;
//!   [`TOPE_BYTES`] es lo que comprueban las pruebas).
//! - **La de hace un momento vale** ([`CapturaReciente::tomar`],
//!   [`VALE_MS`]): mirar dos veces seguidas la misma ventana no vuelve a
//!   capturar. Cualquier accion que cambie algo la olvida
//!   ([`CapturaReciente::olvidar`]).

use std::sync::Mutex;

/// El lado mayor de la captura (Android `AccionesGlobales.LADO_DE_LA_CAPTURA`).
pub const LADO: u32 = 1024;

/// La calidad del JPEG de la captura.
pub const CALIDAD: u8 = 60;

/// El tope de bytes de una captura tipica (lo comprueban las pruebas).
pub const TOPE_BYTES: usize = 120 * 1024;

/// Cuanto vale una captura para la misma ventana.
pub const VALE_MS: u64 = 1_500;

/// **Las medidas de la captura** de una ventana de `ancho` × `alto` con
/// `lado` de lado mayor como mucho (nunca se agranda) y la escala que se
/// uso. Como en Android: se trunca, y nunca baja de 1.
pub fn medidas(ancho: u32, alto: u32, lado: u32) -> (u32, u32, f32) {
    let escala = (lado as f32 / ancho.max(alto).max(1) as f32).min(1.0);
    (
        ((ancho as f32 * escala) as u32).max(1),
        ((alto as f32 * escala) as u32).max(1),
        escala,
    )
}

struct Guardada<K, T> {
    clave: K,
    cuando_ms: u64,
    hecho: T,
}

/// **La ultima captura**, con la clave de lo que se miraba (la ventana, su
/// marco, si el modelo ve) y cuando.
pub struct CapturaReciente<K, T> {
    guardada: Mutex<Option<Guardada<K, T>>>,
}

impl<K: PartialEq, T: Clone> Default for CapturaReciente<K, T> {
    fn default() -> Self {
        CapturaReciente::nueva()
    }
}

impl<K: PartialEq, T: Clone> CapturaReciente<K, T> {
    pub const fn nueva() -> Self {
        CapturaReciente {
            guardada: Mutex::new(None),
        }
    }

    /// La captura guardada para `clave`, si es de hace menos de [`VALE_MS`].
    pub fn tomar(&self, clave: &K, ahora_ms: u64) -> Option<T> {
        let g = self.guardada.lock().unwrap_or_else(|e| e.into_inner());
        let g = g.as_ref()?;
        let edad = ahora_ms.checked_sub(g.cuando_ms)?;
        (g.clave == *clave && edad < VALE_MS).then(|| g.hecho.clone())
    }

    pub fn guardar(&self, clave: K, ahora_ms: u64, hecho: T) {
        *self.guardada.lock().unwrap_or_else(|e| e.into_inner()) = Some(Guardada {
            clave,
            cuando_ms: ahora_ms,
            hecho,
        });
    }

    /// Algo cambio (una accion, otra ventana): la proxima vez se captura de
    /// nuevo.
    pub fn olvidar(&self) {
        *self.guardada.lock().unwrap_or_else(|e| e.into_inner()) = None;
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `CapturaRecienteTest` de Android (lo puro; el peso del JPEG,
    //! con el codec de Windows, en `agente_global::ver`).

    use super::*;

    #[test]
    fn las_medidas_de_un_telefono_de_un_monitor_y_de_una_ventana_pequena() {
        assert_eq!(medidas(1080, 2400, LADO), (460, 1024, 1024.0 / 2400.0));
        assert_eq!(medidas(2560, 1600, 1024).0, 1024);
        assert_eq!(medidas(2560, 1600, 1024).1, 640);
        assert_eq!(medidas(1920, 1080, LADO).1, 576);
        // Nunca se agranda.
        assert_eq!(medidas(800, 600, 1024), (800, 600, 1.0));
        // Ni se queda en cero.
        assert_eq!(medidas(5000, 1, 1024).1, 1);
        assert_eq!(medidas(0, 0, 1024), (1, 1, 1.0));
    }

    #[test]
    fn la_de_hace_un_momento_vale_para_la_misma_ventana() {
        let c: CapturaReciente<(String, u32, bool), &str> = CapturaReciente::nueva();
        let clave = ("Plano.dwg".to_string(), 3, true);
        let mut ahora = 10_000;
        c.guardar(clave.clone(), ahora, "Captura.");
        ahora += 900;
        assert_eq!(c.tomar(&clave, ahora), Some("Captura."));
        // Otra ventana (u otro marco), no.
        assert_eq!(c.tomar(&("Plano.dwg".to_string(), 4, true), ahora), None);
        // Si el modelo ya no ve (la de texto no vale por una foto), no.
        assert_eq!(c.tomar(&("Plano.dwg".to_string(), 3, false), ahora), None);
        // Pasado el tiempo, no.
        ahora += VALE_MS;
        assert_eq!(c.tomar(&clave, ahora), None);
        // Un reloj que va hacia atras, tampoco.
        assert_eq!(c.tomar(&clave, 0), None);
        // Tras una accion que cambia algo, no.
        c.guardar(clave.clone(), ahora, "Otra.");
        c.olvidar();
        assert_eq!(c.tomar(&clave, ahora), None);
    }
}
