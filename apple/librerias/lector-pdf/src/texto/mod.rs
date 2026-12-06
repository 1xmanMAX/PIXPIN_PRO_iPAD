//! El texto de las páginas: fuentes, intérprete del contenido y composición en renglones y párrafos.

pub mod codificaciones;
pub mod diseno;
pub mod fuentes;
pub mod interprete;
pub mod tablas;

use crate::documento::Documento;
use crate::error::{Error, Resultado};
pub use diseno::{Linea, Palabra, TextoDePagina};

impl Documento {
    /// **El texto de la página `i`**, en renglones con sus palabras y cajas, en orden de lectura. Si el documento ya
    /// está indexado, sale del índice (sin volver a leer la página).
    pub fn texto_de_pagina(&self, i: usize) -> Resultado<TextoDePagina> {
        if let Some(ix) = self.indice.read().unwrap().as_ref() {
            if let Some(t) = ix.pagina(i) {
                if !sin_texto(&t) {
                    return Ok(t);
                }
                // Un escaneado: puede que el OCR la haya leído después de hacer el índice.
                return Ok(self.ocr_de(i).unwrap_or(t));
            }
        }
        self.extraer_pagina(i)
    }

    /// Lee y compone la página `i` (sin mirar el índice); si no tiene capa de texto pero el OCR la leyó, lo del OCR.
    pub fn extraer_pagina(&self, i: usize) -> Resultado<TextoDePagina> {
        let t = self.extraer_propia(i)?;
        if sin_texto(&t) {
            if let Some(o) = self.ocr_de(i) {
                return Ok(o);
            }
        }
        Ok(t)
    }

    /// Solo la capa de texto del propio PDF.
    pub fn extraer_propia(&self, i: usize) -> Resultado<TextoDePagina> {
        let p = self.pagina(i).ok_or_else(|| Error::Formato(format!("no hay página {}", i + 1)))?;
        if self.necesita_clave {
            return Err(Error::Clave);
        }
        if !self.sigue_igual() {
            return Err(Error::Io("el archivo cambió mientras estaba abierto".into()));
        }
        let g = interprete::glifos_de_pagina(self, p)?;
        let (w, h) = p.tamano();
        Ok(diseno::componer(&g, w, h))
    }
}

/// Si una página no trae texto (menos de 3 letras o cifras): un escaneado.
pub fn sin_texto(t: &TextoDePagina) -> bool {
    t.lineas.iter().map(|l| l.texto.chars().filter(|c| c.is_alphanumeric()).count()).sum::<usize>() < 3
}
