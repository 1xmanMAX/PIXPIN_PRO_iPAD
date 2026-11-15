//! **Hilos de fondo en los nucleos eficientes** (EcoQoS, rendimiento fase
//! 2, 8-nov-2026).
//!
//! `SetThreadInformation(ThreadPowerThrottling)` con
//! `THREAD_POWER_THROTTLING_EXECUTION_SPEED` le dice a Windows 11 que el
//! hilo no tiene prisa: lo pone en los nucleos eficientes y a menos
//! frecuencia, y gasta menos bateria y menos calor que robarle a la
//! interfaz. Windows 10 (desde 1709) lo admite sin nucleos distintos, y uno
//! mas viejo contesta que no: entonces no pasa nada.
//!
//! Solo para lo largo y sin nadie esperando: la sincronizacion, la nube, las
//! vigias de carpetas, los recordatorios, el indice de documentos. **Nunca**
//! en el hilo de una ventana ni en el del audio o la grabacion.
//!
//! Fuera de Windows no hace nada.

/// **Marca el hilo de ahora como de fondo.** Se llama al principio del hilo.
/// Devuelve si Windows lo admitio (sin admitirlo, el hilo sigue igual).
pub fn hilo_de_fondo() -> bool {
    poner(true)
}

/// **Lo de fondo solo mientras viva lo devuelto**: para un trabajo de fondo
/// en un hilo que no lo es (compactar el monton al acabar un trabajo gordo).
/// Al soltarlo, el hilo vuelve a lo que decida Windows.
pub fn de_fondo_mientras() -> DeFondo {
    DeFondo(poner(true))
}

/// Ver [`de_fondo_mientras`].
#[must_use = "al soltarlo, el hilo deja de ser de fondo"]
pub struct DeFondo(bool);

impl Drop for DeFondo {
    fn drop(&mut self) {
        if self.0 {
            poner(false);
        }
    }
}

/// Lo que se le pasa a Windows: `(version, mascara, estado)`. Con la mascara
/// puesta y el estado tambien, de fondo; con el estado a cero, que vuelva a
/// decidir Windows.
pub fn estado_de(de_fondo: bool) -> (u32, u32, u32) {
    /// `THREAD_POWER_THROTTLING_CURRENT_VERSION`.
    const VERSION: u32 = 1;
    /// `THREAD_POWER_THROTTLING_EXECUTION_SPEED`.
    const VELOCIDAD: u32 = 1;
    (VERSION, VELOCIDAD, if de_fondo { VELOCIDAD } else { 0 })
}

#[cfg(windows)]
fn poner(de_fondo: bool) -> bool {
    use windows::Win32::System::Threading::{
        GetCurrentThread, SetThreadInformation, THREAD_POWER_THROTTLING_STATE,
        ThreadPowerThrottling,
    };
    let (version, mascara, estado) = estado_de(de_fondo);
    let e = THREAD_POWER_THROTTLING_STATE {
        Version: version,
        ControlMask: mascara,
        StateMask: estado,
    };
    // SAFETY: `GetCurrentThread` es un pseudo-handle que no hace falta
    // cerrar; `e` vive durante la llamada y su tamano es el que se pasa. Un
    // Windows que no lo admite devuelve error y no toca nada.
    unsafe {
        SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            &e as *const THREAD_POWER_THROTTLING_STATE as *const std::ffi::c_void,
            size_of::<THREAD_POWER_THROTTLING_STATE>() as u32,
        )
    }
    .is_ok()
}

#[cfg(not(windows))]
fn poner(_de_fondo: bool) -> bool {
    false
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn de_fondo_pone_la_velocidad_y_volver_la_quita() {
        assert_eq!(estado_de(true), (1, 1, 1));
        // Caso negativo: al soltar, la mascara sigue y el estado no.
        assert_eq!(estado_de(false), (1, 1, 0));
    }

    #[test]
    fn marcar_el_hilo_no_revienta_en_ningun_sistema() {
        let h = std::thread::spawn(|| {
            let _ = hilo_de_fondo();
            let _g = de_fondo_mientras();
        });
        assert!(h.join().is_ok());
    }
}
