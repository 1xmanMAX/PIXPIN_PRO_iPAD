//! **Una foto sobre la pagina** («Foto» junto a «Mias», Android 5-dic-2026,
//! el usuario: «que normalmente se puedan poner fotos sobre un PDF»): la foto
//! de un fichero, derecha segun su EXIF y reducida a [`LADO_DE_FOTO`], que se
//! pone como una imagen mas del dibujo.
//!
//! Derecha la deja `pindesk_codec::imagen::cargar`, que ya mira la
//! orientacion EXIF; aqui van las medidas.

/// El lado mayor de una foto puesta sobre un documento: nitida al imprimir
/// sin pesar de mas.
pub const LADO_DE_FOTO: usize = 2048;

/// Lo que mide de fabrica, en unidades del dibujo, el lado mayor de una foto
/// puesta sobre la pagina.
pub const ANCHO_DE_FOTO: f32 = 320.0;

/// Lo que mide de fabrica el lado mayor de una figura propia
/// (`FiguraEnLaMano.ANCHO_DE_FABRICA`).
pub const ANCHO_DE_FIGURA: f32 = 160.0;

/// Lo que mide en el dibujo una imagen de `ancho` x `alto` pixeles con su
/// lado mayor a `lado` ([`ANCHO_DE_FOTO`], [`ANCHO_DE_FIGURA`]).
pub fn medida_en_el_dibujo(ancho: usize, alto: usize, lado: f32) -> (f32, f32) {
    let (w, h) = (ancho.max(1) as f32, alto.max(1) as f32);
    if w >= h {
        (lado, lado * h / w)
    } else {
        (lado * w / h, lado)
    }
}
