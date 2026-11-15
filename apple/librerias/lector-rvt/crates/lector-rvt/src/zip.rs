//! La primera entrada de un ZIP (el flujo `ProjectInformation` de los
//! proyectos es un ZIP con un solo `…project.xml`). Solo lo necesario de la
//! especificacion APPNOTE de PKWARE: la cabecera local, guardado o DEFLATE.
//! El nombre de la entrada (una ruta temporal de quien guardo) no se expone.

use crate::error::{Error, Resultado};
use crate::inflar;

fn u16_en(b: &[u8], i: usize) -> Option<u16> {
    Some(u16::from_le_bytes([*b.get(i)?, *b.get(i + 1)?]))
}
fn u32_en(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}

/// El contenido de la primera entrada, con tope.
pub fn primera_entrada(b: &[u8], tope: usize) -> Resultado<Vec<u8>> {
    const MAL: Error = Error::Formato("ZIP de ProjectInformation");
    if u32_en(b, 0) != Some(0x0403_4B50) {
        return Err(MAL);
    }
    let banderas = u16_en(b, 6).ok_or(MAL)?;
    if banderas & 1 != 0 {
        return Err(Error::Formato("ZIP cifrado"));
    }
    let metodo = u16_en(b, 8).ok_or(MAL)?;
    let comprimido = u32_en(b, 18).ok_or(MAL)? as usize;
    let largo_nombre = usize::from(u16_en(b, 26).ok_or(MAL)?);
    let largo_extra = usize::from(u16_en(b, 28).ok_or(MAL)?);
    let datos = b.get(30 + largo_nombre + largo_extra..).ok_or(MAL)?;
    match metodo {
        0 => {
            // Guardado: si el largo viene en 0 (descriptor al final) se toma todo.
            let n = if comprimido == 0 {
                datos.len()
            } else {
                comprimido
            };
            let d = datos.get(..n).ok_or(MAL)?;
            if d.len() > tope {
                return Err(Error::Limite("entrada del ZIP"));
            }
            Ok(d.to_vec())
        }
        8 => {
            // DEFLATE se termina solo: no hace falta el largo comprimido.
            let (d, _, _) = inflar::inflar_crudo(datos, tope)?;
            Ok(d)
        }
        _ => Err(Error::Formato("metodo de compresion del ZIP")),
    }
}
