//! La miniatura de `RevitPreview4.0`: una cabecera propia de Revit y,
//! detras, un PNG normal. Se busca la firma PNG y se recorren sus trozos
//! hasta `IEND` (lo que sobra despues no se devuelve). Sin decodificar
//! pixeles: el PNG sale tal cual, listo para mostrarse.

/// La firma de un PNG.
pub const FIRMA_PNG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];

/// Una miniatura encontrada.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize))]
pub struct Miniatura {
    /// Donde empieza el PNG dentro del flujo.
    pub inicio: usize,
    /// Largo del PNG (hasta el final de `IEND`, o hasta el final del flujo si esta cortado).
    pub largo: usize,
    pub ancho: u32,
    pub alto: u32,
    /// `false` si el PNG no llega a su `IEND`.
    pub completo: bool,
}

fn u32_be(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// Busca el PNG dentro del flujo crudo.
pub fn buscar(flujo: &[u8]) -> Option<Miniatura> {
    let inicio = flujo.windows(8).position(|w| w == FIRMA_PNG)?;
    let png = &flujo[inicio..];
    let (mut ancho, mut alto) = (0, 0);
    let mut p = 8usize;
    let mut primero = true;
    while let (Some(n), Some(tipo)) = (u32_be(png, p), png.get(p + 4..p + 8)) {
        let n = n as usize;
        if n > 0x7FFF_FFFF || !tipo.iter().all(u8::is_ascii_alphabetic) {
            break;
        }
        if primero {
            if tipo != b"IHDR" || n < 8 {
                break;
            }
            ancho = u32_be(png, p + 8).unwrap_or(0);
            alto = u32_be(png, p + 12).unwrap_or(0);
            primero = false;
        }
        let Some(fin) = p.checked_add(12).and_then(|x| x.checked_add(n)) else {
            break;
        };
        if fin > png.len() {
            break;
        }
        if tipo == b"IEND" {
            return Some(Miniatura {
                inicio,
                largo: fin,
                ancho,
                alto,
                completo: true,
            });
        }
        p = fin;
    }
    Some(Miniatura {
        inicio,
        largo: png.len(),
        ancho,
        alto,
        completo: false,
    })
}
