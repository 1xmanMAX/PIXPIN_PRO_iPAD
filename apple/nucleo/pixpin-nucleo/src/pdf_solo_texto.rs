//! **Solo el texto, como un libro** (Windows 4cfbc29a, `lector_pdf/solo_texto.rs`):
//! los parrafos de un PDF (con su nivel de titulo y su hoja) para que el
//! lector del Mac los ponga en una columna de leer. Los saca
//! `pindesk_pdf::texto::trozos_de_bytes` y los junta
//! `pindesk_docs::pdf_a_texto::parrafos_de_hojas`, como `visor::como_texto`.

use pindesk_docs::pdf_a_texto::{self, Trozo};
use pindesk_pdf::texto::SinTexto;

/// Un parrafo: `nivel` 0 es texto; 1, 2 o 3, titulo de ese nivel. `pagina`
/// cuenta desde 0.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ParrafoDelPdf {
    pub texto: String,
    pub nivel: u8,
    pub pagina: u32,
}

/// Los parrafos, o la clave del aviso (`lector-texto-no-se-lee`,
/// `lector-texto-cifrado`, `lector-texto-escaneo`) si no sale texto.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SoloTextoDelPdf {
    pub parrafos: Vec<ParrafoDelPdf>,
    pub aviso: String,
}

fn de_bytes(bytes: &[u8]) -> SoloTextoDelPdf {
    let mal = |aviso: &str| SoloTextoDelPdf { parrafos: Vec::new(), aviso: aviso.into() };
    let por_hoja: Vec<Vec<Trozo>> = match pindesk_pdf::texto::trozos_de_bytes(bytes) {
        Ok(h) => h
            .into_iter()
            .map(|h| {
                h.into_iter()
                    .map(|t| Trozo {
                        x: t.x as f64,
                        y: t.y as f64,
                        fin: t.fin as f64,
                        alto: t.alto as f64,
                        texto: t.texto,
                        negrita: t.negrita,
                        cursiva: t.cursiva,
                    })
                    .collect()
            })
            .collect(),
        Err(SinTexto::Cifrado) => return mal("lector-texto-cifrado"),
        Err(SinTexto::NoEsPdf) => return mal("lector-texto-no-se-lee"),
    };
    let parrafos: Vec<ParrafoDelPdf> = pdf_a_texto::parrafos_de_hojas(&por_hoja)
        .into_iter()
        .map(|p| ParrafoDelPdf { texto: p.texto, nivel: p.nivel, pagina: p.pagina as u32 })
        .collect();
    if parrafos.is_empty() {
        return mal("lector-texto-escaneo");
    }
    SoloTextoDelPdf { parrafos, aviso: String::new() }
}

/// **El texto de un PDF en parrafos** (bloquea: de un hilo de fondo).
#[uniffi::export]
pub fn pdf_solo_texto(ruta: String) -> SoloTextoDelPdf {
    match std::fs::read(&ruta) {
        Ok(b) => de_bytes(&b),
        Err(_) => SoloTextoDelPdf { parrafos: Vec::new(), aviso: "lector-texto-no-se-lee".into() },
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_que_no_es_pdf_se_avisa() {
        assert_eq!(de_bytes(b"hola").aviso, "lector-texto-no-se-lee");
        assert_eq!(pdf_solo_texto("/no/existe.pdf".into()).aviso, "lector-texto-no-se-lee");
    }

    #[test]
    fn las_muestras_de_conclave() {
        let m = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../pindesk-conclave/muestras");
        for n in ["pdf-aes-128.pdf", "pdf-solo-propietario.pdf"] {
            let r = pdf_solo_texto(m.join(n).to_string_lossy().into_owned());
            assert_eq!(r.aviso, "lector-texto-cifrado", "{n}");
        }
    }
}
