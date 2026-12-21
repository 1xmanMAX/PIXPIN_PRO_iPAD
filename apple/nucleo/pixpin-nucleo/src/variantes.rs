//! **Quien hace la version de pantalla de una foto** para `variante1`
//! (`pindesk_sincro::variantes`; Android `ImagenesEnLaSincro`): un JPEG de
//! 1.280 px de lado largo, calidad 82, con el giro del EXIF ya aplicado. No
//! se hace si no es una foto, si ya es asi de pequena o si pesaria mas de lo
//! que se sirve.

use std::path::Path;

use pindesk_codec::imagen;
use pindesk_sincro::variantes::{CALIDAD, LADO, MAXIMO};

/// Lo pone el nucleo al abrir (`Nucleo::abrir`), como `main.rs` de Windows.
pub(crate) fn poner() {
    pindesk_sincro::variantes::poner_hacer(hacer);
}

fn hacer(ruta: &Path) -> Option<Vec<u8>> {
    let ext = ruta.extension()?.to_str()?;
    imagen::FormatoImagen::por_extension(ext)?;
    let (ancho, alto) = imagen::medidas(ruta).ok()?;
    let (ancho, alto) = medidas_de_la_variante(ancho, alto)?;
    let img = imagen::cargar(ruta).ok()?;
    let img = imagen::redimensionar(img, ancho, alto).ok()?;
    imagen::codificar_jpg(&img, CALIDAD)
        .ok()
        .filter(|b| b.len() <= MAXIMO)
}

/// El tamano de la variante, o `None` si la foto ya cabe en [`LADO`].
fn medidas_de_la_variante(ancho: u32, alto: u32) -> Option<(u32, u32)> {
    let largo = ancho.max(alto);
    if largo <= LADO || ancho == 0 || alto == 0 {
        return None;
    }
    let f = f64::from(LADO) / f64::from(largo);
    let a = ((f64::from(ancho) * f).round() as u32).max(1);
    let h = ((f64::from(alto) * f).round() as u32).max(1);
    Some((a, h))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lado_largo_de_1280_y_nada_si_ya_es_pequena() {
        assert_eq!(medidas_de_la_variante(4000, 3000), Some((1280, 960)));
        assert_eq!(medidas_de_la_variante(3000, 4000), Some((960, 1280)));
        assert_eq!(medidas_de_la_variante(1280, 900), None);
        assert_eq!(medidas_de_la_variante(0, 9000), None);
    }
}
