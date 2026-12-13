//! **Guardar la pagina en HTML y los PDF de la web al lector** (Windows
//! 8e846557, Android afbfee67). El navegador del Mac corre [`pagina_guion`]
//! (la copia de la pagina sin guiones), baja con su sesion los estilos y las
//! imagenes que pide y los pasa a [`pagina_incrustar`], que los mete dentro
//! con los topes de `pindesk_navegar::guardar_pagina`: un solo `.html` que se
//! abre sin red. Para los PDF, [`pdf_de_la_web`] dice si una respuesta es un
//! PDF (tipo, disposicion o direccion) y con que nombre se guarda, y
//! [`parece_un_pdf`] mira lo bajado antes de abrirlo en el lector.

use std::collections::HashMap;

use pindesk_navegar::guardar_pagina::{self, Bajado};
use pindesk_navegar::pdfs;

/// Lo que la pagina copiada pide de fuera.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PideLaPagina {
    pub estilos: Vec<String>,
    pub imagenes: Vec<String>,
}

/// Algo bajado por el navegador para meterlo en la pagina.
#[derive(Debug, Clone, uniffi::Record)]
pub struct BajadoDeLaPagina {
    pub direccion: String,
    pub bytes: Vec<u8>,
    pub tipo: String,
}

/// Un PDF de la web: si lo es y su nombre.
#[derive(Debug, Clone, uniffi::Record)]
pub struct PdfDeLaWeb {
    pub es_pdf: bool,
    pub nombre: String,
}

/// El guion que copia la pagina (devuelve un JSON o `null`).
#[uniffi::export]
pub fn pagina_guion() -> String {
    guardar_pagina::GUION.to_string()
}

/// Lo que hay que bajar para la copia `crudo` (lo que devolvio el guion).
#[uniffi::export]
pub fn pagina_pide(crudo: String) -> Option<PideLaPagina> {
    let c = guardar_pagina::leer_copia(&crudo)?;
    Some(PideLaPagina { estilos: c.estilos, imagenes: c.imagenes })
}

/// Lo mas que se baja de un estilo o una imagen.
#[uniffi::export]
pub fn pagina_tope_por_archivo() -> u64 {
    guardar_pagina::MAX_BYTES_IMAGEN as u64
}

/// **El HTML de un solo archivo**: la copia con lo bajado dentro; lo que no
/// se bajo queda con su direccion. `None` si la copia no se lee.
#[uniffi::export]
pub fn pagina_incrustar(crudo: String, bajados: Vec<BajadoDeLaPagina>) -> Option<String> {
    let c = guardar_pagina::leer_copia(&crudo)?;
    let mut mapa: HashMap<String, Bajado> = bajados
        .into_iter()
        .map(|b| (b.direccion, Bajado { bytes: b.bytes, tipo: b.tipo }))
        .collect();
    let mut bajar = |url: &str, tope: usize| -> Option<Bajado> {
        mapa.remove(url).filter(|b| b.bytes.len() <= tope)
    };
    Some(guardar_pagina::incrustar(&c, &mut bajar, &|_| false))
}

/// El nombre del archivo de la pagina (`extension` sin punto).
#[uniffi::export]
pub fn pagina_nombre(titulo: String, direccion: String, extension: String) -> String {
    guardar_pagina::nombre(&titulo, &direccion, &extension)
}

/// Si la respuesta (`tipo` y `disposicion` de sus cabeceras) es un PDF.
#[uniffi::export]
pub fn pdf_de_la_web(direccion: String, tipo: String, disposicion: String) -> PdfDeLaWeb {
    PdfDeLaWeb {
        es_pdf: pdfs::es_pdf(&direccion, &tipo, &disposicion),
        nombre: pdfs::nombre(&direccion, &disposicion),
    }
}

/// Si lo bajado empieza como un PDF.
#[uniffi::export]
pub fn parece_un_pdf(cabeza: Vec<u8>) -> bool {
    pdfs::parece_un_pdf(&cabeza)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn incrusta_lo_bajado_y_deja_lo_demas() {
        let crudo = r#"{"html":"<html><head><link data-pd-estilo=\"0\"></head><body><img src=\"pd-img:0\"><img src=\"pd-img:1\"></body></html>","estilos":["https://a.example/e.css"],"imagenes":["https://a.example/1.png","https://a.example/2.png"]}"#;
        let pide = pagina_pide(crudo.into()).unwrap();
        assert_eq!(pide.estilos.len(), 1);
        assert_eq!(pide.imagenes.len(), 2);
        let html = pagina_incrustar(
            crudo.into(),
            vec![
                BajadoDeLaPagina { direccion: "https://a.example/e.css".into(), bytes: b"body{color:red}".to_vec(), tipo: "text/css".into() },
                BajadoDeLaPagina { direccion: "https://a.example/1.png".into(), bytes: vec![1, 2, 3], tipo: "image/png".into() },
            ],
        )
        .unwrap();
        assert!(html.contains("<style>body{color:red}</style>"), "{html}");
        assert!(html.contains("data:image/png;base64,"), "{html}");
        assert!(html.contains("https://a.example/2.png"), "{html}");
        assert!(pagina_incrustar("no".into(), vec![]).is_none());
    }

    #[test]
    fn pdfs_de_la_web() {
        let p = pdf_de_la_web("https://x.example/doc".into(), "application/pdf".into(), "".into());
        assert!(p.es_pdf);
        assert!(p.nombre.ends_with(".pdf"));
        assert!(!pdf_de_la_web("https://x.example/".into(), "text/html".into(), "".into()).es_pdf);
        assert!(parece_un_pdf(b"%PDF-1.7".to_vec()));
        assert!(!parece_un_pdf(b"<html>".to_vec()));
        assert_eq!(pagina_nombre("Hola: mundo".into(), "https://x.example".into(), "html".into()), "Hola mundo.html");
    }
}
