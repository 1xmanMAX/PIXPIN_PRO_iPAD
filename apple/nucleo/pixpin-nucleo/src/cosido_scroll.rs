//! **El cosido de la captura larga** para Swift (Windows 0.25.10,
//! `pindesk_codec::cosido` reescrito el 7-dic-2026): el mismo cosedor que
//! Windows y Android, para que los tres cosan igual. Swift le pasa cada
//! fotograma de la zona en BGRA (el orden de los mapas de bits del Mac) y
//! pide la vista previa de lo cosido y, al terminar, la imagen entera.

use std::sync::Mutex;

use pindesk_codec::ImagenRgba;
use pindesk_codec::cosido::{Cosedor, Resultado};

/// Lo que paso con un fotograma.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum ResultadoCosido {
    /// El primero: la base.
    Primero,
    /// Trajo filas nuevas.
    Anadido,
    /// La pagina no se movio.
    SinMovimiento,
    /// No encaja con confianza (se desplazo demasiado rapido): se espera.
    Incierto,
    /// Llego al alto maximo.
    Lleno,
}

impl From<Resultado> for ResultadoCosido {
    fn from(r: Resultado) -> Self {
        match r {
            Resultado::Primero => ResultadoCosido::Primero,
            Resultado::Anadido => ResultadoCosido::Anadido,
            Resultado::SinMovimiento => ResultadoCosido::SinMovimiento,
            Resultado::Incierto => ResultadoCosido::Incierto,
            Resultado::Lleno => ResultadoCosido::Lleno,
        }
    }
}

/// Una imagen cosida, en RGBA sin premultiplicar (4 bytes por pixel).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ImagenCosida {
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}

impl From<ImagenRgba> for ImagenCosida {
    fn from(i: ImagenRgba) -> Self {
        ImagenCosida {
            ancho: i.ancho,
            alto: i.alto,
            rgba: i.pixeles,
        }
    }
}

/// Un cosido en marcha (uno por captura larga).
#[derive(Debug, uniffi::Object)]
pub struct CosedorScroll {
    cosedor: Mutex<Option<Cosedor>>,
}

/// De BGRA con `bytes_por_fila` (puede llevar relleno) a RGBA justo.
fn a_rgba(bgra: &[u8], ancho: u32, alto: u32, bytes_por_fila: u32) -> Option<ImagenRgba> {
    let (w, h, bpf) = (ancho as usize, alto as usize, bytes_por_fila as usize);
    if w == 0 || h == 0 || bpf < w * 4 || bgra.len() < bpf * (h - 1) + w * 4 {
        return None;
    }
    let mut pixeles = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        let fila = &bgra[y * bpf..y * bpf + w * 4];
        for p in fila.chunks_exact(4) {
            pixeles.extend_from_slice(&[p[2], p[1], p[0], 255]);
        }
    }
    Some(ImagenRgba {
        ancho,
        alto,
        pixeles,
    })
}

#[uniffi::export]
impl CosedorScroll {
    /// Para fotogramas de `ancho` pixeles y como mucho `alto_maximo` de alto
    /// cosido (el `limite_scroll_px` de los ajustes).
    #[uniffi::constructor]
    pub fn nuevo(ancho: u32, alto_maximo: u32) -> std::sync::Arc<CosedorScroll> {
        std::sync::Arc::new(CosedorScroll {
            cosedor: Mutex::new(Some(Cosedor::nuevo(ancho, alto_maximo as usize))),
        })
    }

    /// Cose un fotograma de la zona (BGRA, `bytes_por_fila` por fila).
    pub fn anadir(&self, bgra: Vec<u8>, ancho: u32, alto: u32, bytes_por_fila: u32) -> ResultadoCosido {
        let Some(marco) = a_rgba(&bgra, ancho, alto, bytes_por_fila) else {
            return ResultadoCosido::Incierto;
        };
        let mut c = self.cosedor.lock().unwrap_or_else(|e| e.into_inner());
        match c.as_mut() {
            Some(c) => c.anadir(&marco).into(),
            None => ResultadoCosido::Lleno,
        }
    }

    /// El alto que tendra la imagen, pie incluido.
    pub fn alto(&self) -> u32 {
        let c = self.cosedor.lock().unwrap_or_else(|e| e.into_inner());
        c.as_ref().map_or(0, |c| c.alto_final() as u32)
    }

    /// Lo cosido hasta ahora en pequeño, para el panel de al lado.
    pub fn vista_previa(&self, ancho_max: u32, alto_max: u32) -> Option<ImagenCosida> {
        let c = self.cosedor.lock().unwrap_or_else(|e| e.into_inner());
        c.as_ref()?.vista_previa(ancho_max, alto_max).map(Into::into)
    }

    /// La imagen entera; despues el cosido queda vacio.
    pub fn terminar(&self) -> Option<ImagenCosida> {
        let mut c = self.cosedor.lock().unwrap_or_else(|e| e.into_inner());
        c.take()?.terminar().map(Into::into)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Una pagina con textura de 200 filas; cada fotograma ve 120 filas.
    fn pagina(ancho: u32) -> Vec<u8> {
        let mut v = Vec::new();
        let mut s: u32 = 7;
        for _ in 0..200 {
            for _ in 0..ancho {
                s = s.wrapping_mul(48271) % 0x7fff_ffff;
                let g = (s % 251) as u8;
                v.extend_from_slice(&[g, g.wrapping_mul(3), g.wrapping_mul(7), 255]);
            }
        }
        v
    }

    #[test]
    fn cose_bgra_con_relleno_y_termina() {
        let ancho = 40u32;
        let p = pagina(ancho);
        let fila = ancho as usize * 4;
        let bpf = fila + 16;
        let marco = |desde: usize| {
            let mut m = Vec::new();
            for y in desde..desde + 120 {
                m.extend_from_slice(&p[y * fila..(y + 1) * fila]);
                m.extend_from_slice(&[0; 16]);
            }
            m
        };
        let c = CosedorScroll::nuevo(ancho, 10_000);
        assert_eq!(c.anadir(marco(0), ancho, 120, bpf as u32), ResultadoCosido::Primero);
        assert_eq!(c.anadir(marco(0), ancho, 120, bpf as u32), ResultadoCosido::SinMovimiento);
        assert_eq!(c.anadir(marco(30), ancho, 120, bpf as u32), ResultadoCosido::Anadido);
        assert_eq!(c.alto(), 150);
        let v = c.vista_previa(20, 1000).expect("vista");
        assert_eq!(v.ancho, 20);
        let i = c.terminar().expect("imagen");
        assert_eq!((i.ancho, i.alto), (40, 150));
        // BGRA -> RGBA: el primer pixel, al reves.
        assert_eq!(&i.rgba[..3], &[p[2], p[1], p[0]]);
        assert!(c.terminar().is_none());
        // Un marco mal medido no se cose.
        assert_eq!(c.anadir(vec![0; 10], ancho, 120, bpf as u32), ResultadoCosido::Incierto);
    }
}
