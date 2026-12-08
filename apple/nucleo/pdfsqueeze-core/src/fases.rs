//! Contadores de tiempo por fase, para el banco y para perfilar.
//!
//! Cada fase suma el tiempo de pared de sus llamadas en **todos** los hilos
//! (con dos hilos ocupados, un segundo de reloj puede sumar dos). Cuesta una
//! lectura del reloj y dos sumas atomicas por llamada, nada frente a lo que
//! se mide (un JPEG, un SSIM, un flujo Flate). Las fases pueden anidarse: el
//! MRC incluye los JPEG, el Flate y el JBIG2 de sus capas.
//!
//! Cambio propio de PixPin (dic-2026), ver PROCEDENCIA.md.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fase {
    /// Decodificar la imagen original del PDF (DCT, Flate, predictores...).
    Decodificar,
    /// Codificar un JPEG candidato.
    JpegCodificar,
    /// Decodificar el JPEG candidato para compararlo.
    JpegDecodificar,
    /// SSIM de un candidato contra la referencia (con su remuestreo).
    Ssim,
    Jbig2,
    Ccitt,
    /// Construir las capas MRC (inclusivo).
    Mrc,
    /// Comprimir con zlib (imagenes, flujos y escritura).
    Flate,
    /// Descomprimir zlib propio.
    Inflate,
    /// Reducir la resolucion de una imagen.
    Remuestreo,
    /// Estadisticas para clasificar una imagen (gris, paleta, bitonal...).
    Clasificar,
    /// Pasar a luma.
    Luma,
    /// MRC: separar la tinta del papel.
    Segmentar,
    /// MRC: medias por bloques de las capas.
    Capas,
}

const TODAS: [Fase; 14] = [
    Fase::Decodificar,
    Fase::JpegCodificar,
    Fase::JpegDecodificar,
    Fase::Ssim,
    Fase::Jbig2,
    Fase::Ccitt,
    Fase::Mrc,
    Fase::Flate,
    Fase::Inflate,
    Fase::Remuestreo,
    Fase::Clasificar,
    Fase::Luma,
    Fase::Segmentar,
    Fase::Capas,
];

static NS: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];
static VECES: [AtomicU64; 14] = [const { AtomicU64::new(0) }; 14];

impl Fase {
    pub fn nombre(self) -> &'static str {
        match self {
            Fase::Decodificar => "decodificar",
            Fase::JpegCodificar => "jpeg-cod",
            Fase::JpegDecodificar => "jpeg-dec",
            Fase::Ssim => "ssim",
            Fase::Jbig2 => "jbig2",
            Fase::Ccitt => "ccitt",
            Fase::Mrc => "mrc",
            Fase::Flate => "flate",
            Fase::Inflate => "inflate",
            Fase::Remuestreo => "remuestreo",
            Fase::Clasificar => "clasificar",
            Fase::Luma => "luma",
            Fase::Segmentar => "segmentar",
            Fase::Capas => "capas",
        }
    }
}

/// Mide desde que se crea hasta que se suelta.
pub struct Medida(Fase, Instant);

impl Drop for Medida {
    fn drop(&mut self) {
        let i = self.0 as usize;
        NS[i].fetch_add(self.1.elapsed().as_nanos() as u64, Ordering::Relaxed);
        VECES[i].fetch_add(1, Ordering::Relaxed);
    }
}

#[inline]
pub fn medir(f: Fase) -> Medida {
    Medida(f, Instant::now())
}

/// Pone los contadores a cero (el banco lo hace antes de cada PDF).
pub fn reiniciar() {
    for i in 0..TODAS.len() {
        NS[i].store(0, Ordering::Relaxed);
        VECES[i].store(0, Ordering::Relaxed);
    }
}

/// (fase, milisegundos sumados, llamadas), en el orden de [`Fase`].
pub fn leer() -> Vec<(&'static str, f64, u64)> {
    TODAS
        .iter()
        .map(|&f| {
            let i = f as usize;
            (
                f.nombre(),
                NS[i].load(Ordering::Relaxed) as f64 / 1e6,
                VECES[i].load(Ordering::Relaxed),
            )
        })
        .collect()
}
