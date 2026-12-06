//! **La capa de texto de los PDF escaneados** (Android `17fd5876`,
//! `PdfRapido.ponerOcr` / `sinTexto` / `aPalabras`): lo que lee el OCR del
//! equipo (`pindesk_ocr`, en la app) se guarda en el lector propio, por hoja,
//! con la caja de cada renglon y de cada palabra, en un archivo por documento
//! (`<huella>.pxocr`, comprimido) en la carpeta de [`poner_carpeta`]. Desde
//! ese momento la hoja tiene texto como la de cualquier PDF: buscar (con su
//! indice), elegir y copiar, y la lectura del agente van igual, tambien otro
//! dia. El archivo va por la huella del PDF: si se copia o se mueve, sigue
//! valiendo; si cambia, no.
//!
//! Sin Windows: lo que da el OCR llega aqui como [`LineaLeida`] (pixeles de
//! la imagen de la hoja entera).

use std::path::Path;

use crate::{Documento, seguro};

/// Una palabra leida: su caja en pixeles de la imagen y su texto.
#[derive(Debug, Clone, PartialEq)]
pub struct PalabraLeida {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    pub texto: String,
}

/// Un renglon leido (como `pindesk_ocr::Linea`): su caja, su texto y sus
/// palabras.
#[derive(Debug, Clone, PartialEq)]
pub struct LineaLeida {
    pub x: f32,
    pub y: f32,
    pub ancho: f32,
    pub alto: f32,
    pub texto: String,
    pub palabras: Vec<PalabraLeida>,
}

/// **Las lineas del OCR a renglones de palabras** con su caja en
/// fracciones de la imagen `w` x `h` (Android `aPalabras`): si una linea no
/// trae palabras, la linea entera es una, con su caja; lo vacio, fuera.
pub fn a_renglones(lineas: &[LineaLeida], w: u32, h: u32) -> Vec<pixpinpdf::ocr::RenglonOcr> {
    let (w, h) = (w.max(1) as f32, h.max(1) as f32);
    let caja = |x: f32, y: f32, a: f32, b: f32| [x / w, y / h, (x + a) / w, (y + b) / h];
    lineas
        .iter()
        .filter_map(|l| {
            let mut ps: Vec<(String, [f32; 4])> = l
                .palabras
                .iter()
                .filter(|p| !p.texto.trim().is_empty())
                .map(|p| (p.texto.trim().to_string(), caja(p.x, p.y, p.ancho, p.alto)))
                .collect();
            if ps.is_empty() && !l.texto.trim().is_empty() {
                ps.push((l.texto.trim().to_string(), caja(l.x, l.y, l.ancho, l.alto)));
            }
            (!ps.is_empty()).then_some(pixpinpdf::ocr::RenglonOcr { palabras: ps })
        })
        .collect()
}

/// **Donde se guardan las capas de OCR** (en el PC, `<datos>\pdf-ocr`: no en
/// la cache, que leer un escaneado cuesta minutos). `None`: solo en memoria.
/// Vale para todos los documentos (ver [`Documento::poner_ocr`]).
pub fn poner_carpeta(dir: Option<&Path>) {
    pixpinpdf::ocr::poner_carpeta(dir);
}

/// La carpeta puesta.
pub fn carpeta() -> Option<std::path::PathBuf> {
    pixpinpdf::ocr::carpeta()
}

impl Documento {
    /// **Las hojas sin capa de texto** (escaneadas, ni con OCR guardado): las
    /// que hay que pasar por el OCR. `None` si no se sabe o pide contrasena.
    /// Arma el indice de busqueda (o lo lee de `dir`) y mira en el: sin el,
    /// saber si una hoja tiene texto es leerlas todas otra vez cada vez.
    pub fn sin_texto(&self, dir: Option<&Path>, hilos: usize) -> Option<Vec<usize>> {
        self.indexar(dir, hilos)?;
        seguro(|| {
            Some(
                (0..self.paginas())
                    .filter(|&i| {
                        self.d
                            .texto_de_pagina(i)
                            .is_ok_and(|t| pixpinpdf::texto::sin_texto(&t))
                    })
                    .collect(),
            )
        })
    }

    /// Las hojas que ya tienen OCR guardado.
    pub fn con_ocr(&self) -> Vec<usize> {
        if self.necesita_clave() {
            return Vec::new();
        }
        seguro(|| Some(self.d.paginas_con_ocr())).unwrap_or_default()
    }

    /// **Guarda lo que leyo el OCR de la hoja `i`** (de una imagen de la hoja
    /// entera de `ancho_img` x `alto_img` pixeles): a partir de aqui tiene
    /// texto para buscar, elegir y leer. Una hoja en blanco se guarda igual
    /// (vacia): asi no se vuelve a leer. Va a la carpeta de
    /// [`poner_carpeta`], asi que **no se pide para uno con contrasena** (su
    /// texto no se escribe en claro): quien llama mira antes
    /// `pindesk_pdf::rapido::carpeta_de_indices`.
    pub fn poner_ocr(
        &self,
        i: usize,
        lineas: &[LineaLeida],
        ancho_img: u32,
        alto_img: u32,
    ) -> bool {
        if i >= self.paginas() || self.necesita_clave() || ancho_img == 0 || alto_img == 0 {
            return false;
        }
        let renglones = a_renglones(lineas, ancho_img, alto_img);
        seguro(|| Some(self.d.poner_ocr(i, &renglones).is_ok())).unwrap_or(false)
    }
}
