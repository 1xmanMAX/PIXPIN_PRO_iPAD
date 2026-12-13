//! **Que documento de oficina es un archivo por lo que lleva dentro**
//! (Android `HuellaDeOffice.kt`), para lo que llega sin extension (un
//! adjunto guardado sin nombre, una descarga `archivo`): muchos `.doc` y
//! `.odt` que «no se abrian» llegaban asi. Devuelve la extension que le toca
//! (`doc`, `odt`, `xlsx`…) o `None` si no es un documento de oficina. Solo lee
//! lo justo: la cabecera, el directorio del ZIP o el del archivo compuesto.
//! Nunca falla.

use std::io::Read;
use std::path::Path;

use crate::zipeo::Zip;

fn de_odf(mime: &str) -> Option<&'static str> {
    Some(match mime {
        "application/vnd.oasis.opendocument.text" => "odt",
        "application/vnd.oasis.opendocument.text-template" => "ott",
        "application/vnd.oasis.opendocument.spreadsheet" => "ods",
        "application/vnd.oasis.opendocument.spreadsheet-template" => "ots",
        "application/vnd.oasis.opendocument.presentation" => "odp",
        "application/vnd.oasis.opendocument.presentation-template" => "otp",
        _ => return None,
    })
}

/// La extension que le toca a `ruta` por su contenido.
pub fn extension(ruta: &Path) -> Option<&'static str> {
    let meta = std::fs::metadata(ruta).ok()?;
    if !meta.is_file() || meta.len() < 8 {
        return None;
    }
    let mut cabeza = Vec::with_capacity(4096);
    std::fs::File::open(ruta)
        .ok()?
        .take(4096)
        .read_to_end(&mut cabeza)
        .ok()?;
    if cabeza.starts_with(b"{\\rtf") {
        return Some("rtf");
    }
    if cabeza.starts_with(b"PK") {
        return de_zip(ruta);
    }
    if pindesk_hojas::cfb::es_cfb(&cabeza) {
        return de_cfb(ruta, meta.len());
    }
    let texto = String::from_utf8_lossy(&cabeza);
    let sin_espacios = texto.trim_start_matches(['\u{feff}', '\u{fffd}', ' ', '\n', '\r', '\t']);
    if sin_espacios.starts_with("<?xml") || sin_espacios.starts_with("<office:document") {
        let i = texto.find("office:mimetype=\"")? + "office:mimetype=\"".len();
        let fin = texto[i..].find('"')?;
        let m = &texto[i..i + fin];
        return if m.ends_with("opendocument.text") {
            Some("fodt")
        } else if m.ends_with("opendocument.spreadsheet") {
            Some("fods")
        } else if m.ends_with("opendocument.presentation") {
            Some("fodp")
        } else {
            None
        };
    }
    None
}

fn de_zip(ruta: &Path) -> Option<&'static str> {
    let mut z = Zip::abrir(ruta).ok()?;
    if z.existe("word/document.xml") {
        return Some("docx");
    }
    if z.existe("ppt/presentation.xml") {
        return Some("pptx");
    }
    if z.existe("xl/workbook.xml") {
        return Some("xlsx");
    }
    if z.existe("xl/workbook.bin") {
        return Some("xlsb");
    }
    if z.tamano("mimetype")? > 200 {
        return None;
    }
    let m = z.parte("mimetype").ok()??;
    de_odf(String::from_utf8_lossy(&m).trim())
}

fn de_cfb(ruta: &Path, largo: u64) -> Option<&'static str> {
    // El directorio de un archivo compuesto puede ir al final: se lee
    // entero, pero solo si es razonable.
    if largo > 64 * 1024 * 1024 {
        return None;
    }
    let b = std::fs::read(ruta).ok()?;
    let cfb = pindesk_hojas::cfb::Cfb::abrir(&b).ok()?;
    if cfb.tiene_flujo("WordDocument") {
        Some("doc")
    } else if cfb.tiene_flujo("PowerPoint Document") {
        Some("ppt")
    } else if cfb.tiene_flujo("Workbook") || cfb.tiene_flujo("Book") {
        Some("xls")
    } else {
        None
    }
}
