//! **Los formatos de oficina antiguos y alternativos** (Android
//! `office/antiguos/`, cc31babd..c19b0eb7, 13-dic-2026; el usuario: «ampliar
//! el soporte a formatos de oficina antiguos y alternativos que se siguen
//! usando»).
//!
//! Word 97-2003 y 6/95 (`.doc`, `.dot`), OpenDocument texto (`.odt`, `.ott`,
//! `.fodt`), RTF, PowerPoint 97-2003 (`.ppt`, `.pps`, `.pot`), OpenDocument
//! presentacion (`.odp`, `.otp`, `.fodp`) y las hojas alternativas (`.ods`,
//! `.ots`, `.fods`, `.xlsb`) se leen con lectores propios y acotados, sin
//! Office ni codigo de terceros, y se escriben como **copia** `.docx`,
//! `.pptx` o `.xlsx`. El visor de siempre la ensena sin saber de donde viene;
//! quien llama sigue ensenando el nombre y la ruta del original.
//!
//! Que es cada archivo lo dicen **sus primeros bytes**, no la extension: un
//! `.doc` que en realidad es un RTF (muy comun), un `.doc` que es un `.docx`
//! renombrado o un `.odt` sin extension ([`huella`]) se leen igual. Un
//! archivo con contrasena, danado, de una version demasiado vieja o enorme da
//! un [`Motivo`] claro, nunca un cuelgue: todo el codigo lee con topes y sin
//! salirse de los bytes (en la version publicada un `panic` cierra el
//! programa).

mod bytes;
mod doc;
mod escritor_docx;
mod escritor_pptx;
pub mod hojas;
pub mod huella;
mod imagenes;
pub mod modelo;
mod odf;
mod ppt;
mod rtf;
mod zipeo;

#[cfg(test)]
mod pruebas;

use std::io::Read;
use std::path::{Path, PathBuf};

use modelo::{Documento, Parrafo, Presentacion, Tramo};

/// Por que no se pudo leer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motivo {
    /// Con contrasena: se dice sin intentar leerlo.
    Cifrado,
    /// Danado o no es un documento.
    Danado,
    /// Una version del formato demasiado vieja (Word 1/2).
    Version,
    /// Demasiado grande para leerlo entero.
    Grande,
}

impl Motivo {
    /// La clave de Fluent del aviso para el usuario.
    pub fn clave(self) -> &'static str {
        match self {
            Motivo::Cifrado => "antiguo-con-clave",
            Motivo::Danado => "antiguo-danado",
            Motivo::Version => "antiguo-version",
            Motivo::Grande => "antiguo-grande",
        }
    }
}

impl std::fmt::Display for Motivo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.clave())
    }
}

impl std::error::Error for Motivo {}

/// Los que se ven como un Word.
pub const DE_TEXTO: &[&str] = &["doc", "dot", "odt", "ott", "fodt", "rtf"];

/// Los que se ven como un PowerPoint.
pub const DE_PRESENTACION: &[&str] = &["ppt", "pps", "pot", "odp", "otp", "fodp"];

/// El tope de lo que se lee entero en memoria.
const TOPE: u64 = 256 * 1024 * 1024;

/// La extension en minusculas de un nombre o ruta.
pub fn extension(nombre: &str) -> String {
    Path::new(nombre)
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default()
}

/// La extension de la copia que le toca a una extension que se lee aqui:
/// `docx`, `pptx` o `xlsx`.
pub fn destino(ext: &str) -> Option<&'static str> {
    let ext = ext.to_ascii_lowercase();
    if DE_TEXTO.contains(&ext.as_str()) {
        Some("docx")
    } else if DE_PRESENTACION.contains(&ext.as_str()) {
        Some("pptx")
    } else if hojas::EXTENSIONES.contains(&ext.as_str()) {
        Some("xlsx")
    } else {
        None
    }
}

/// Lo que hay dentro de un documento o presentacion, leido por sus primeros
/// bytes.
pub enum Leido {
    DeTexto(Documento),
    DePresentacion(Presentacion),
    /// Ya es un Office moderno (un `.docx`/`.pptx` con otra extension): se
    /// usa tal cual.
    YaModerno(&'static str),
}

/// Los primeros `n` bytes (menos si no hay tantos; nada si no se puede leer).
pub(crate) fn cabeza(ruta: &Path, n: u64) -> Vec<u8> {
    let mut b = Vec::new();
    if let Ok(f) = std::fs::File::open(ruta) {
        let _ = f.take(n).read_to_end(&mut b);
    }
    b
}

pub(crate) fn contiene(b: &[u8], aguja: &[u8]) -> bool {
    !aguja.is_empty() && b.windows(aguja.len()).any(|w| w == aguja)
}

/// Lee un documento o presentacion (Word, RTF, OpenDocument, PowerPoint).
pub fn leer(archivo: &Path) -> Result<Leido, Motivo> {
    let meta = std::fs::metadata(archivo).map_err(|_| Motivo::Danado)?;
    if !meta.is_file() {
        return Err(Motivo::Danado);
    }
    if meta.len() > TOPE {
        return Err(Motivo::Grande);
    }
    let cabeza = cabeza(archivo, 16);
    if pindesk_hojas::cfb::es_cfb(&cabeza) {
        let b = std::fs::read(archivo).map_err(|_| Motivo::Danado)?;
        let cfb = pindesk_hojas::cfb::Cfb::abrir(&b).map_err(|_| Motivo::Danado)?;
        return de_cfb(&cfb);
    }
    if cabeza.len() >= 4 && cabeza.starts_with(b"PK") {
        let mut z = zipeo::Zip::abrir(archivo)?;
        if z.existe("word/document.xml") {
            return Ok(Leido::YaModerno("docx"));
        }
        if z.existe("ppt/presentation.xml") {
            return Ok(Leido::YaModerno("pptx"));
        }
        if z.existe("content.xml") {
            return odf::de_zip(&mut z);
        }
        return Err(Motivo::Danado);
    }
    if cabeza.is_empty() {
        return Ok(Leido::DeTexto(Documento::default()));
    }
    let b = std::fs::read(archivo).map_err(|_| Motivo::Danado)?;
    if cabeza.starts_with(b"{\\rtf") {
        return rtf::leer(&b).map(Leido::DeTexto);
    }
    if parece_xml(&cabeza) {
        return odf::plano(&b);
    }
    como_texto_llano(&b).map(Leido::DeTexto)
}

fn de_cfb(cfb: &pindesk_hojas::cfb::Cfb) -> Result<Leido, Motivo> {
    // Un Office moderno con contrasena tambien es un archivo compuesto.
    if cfb.tiene_flujo("EncryptionInfo") || cfb.tiene_flujo("EncryptedPackage") {
        return Err(Motivo::Cifrado);
    }
    if cfb.tiene_flujo("WordDocument") {
        return doc::leer(cfb).map(Leido::DeTexto);
    }
    if cfb.tiene_flujo("PowerPoint Document") {
        return ppt::leer(cfb).map(Leido::DePresentacion);
    }
    Err(Motivo::Danado)
}

fn parece_xml(b: &[u8]) -> bool {
    let s = String::from_utf8_lossy(b);
    let s = s.trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t']);
    s.starts_with("<?xml") || s.starts_with("<office:")
}

/// Un archivo que no es nada de lo anterior pero es texto (un `.doc` que es
/// un `.txt` renombrado).
fn como_texto_llano(b: &[u8]) -> Result<Documento, Motivo> {
    let muestra = &b[..b.len().min(4096)];
    let raros = muestra
        .iter()
        .filter(|&&v| v < 0x09 || (0x0E..=0x1F).contains(&v))
        .count();
    if raros > muestra.len() / 20 {
        return Err(Motivo::Danado);
    }
    let texto = match std::str::from_utf8(b) {
        Ok(t) => t.to_string(),
        Err(_) => encoding_rs::WINDOWS_1252.decode(b).0.into_owned(),
    };
    Ok(Documento {
        bloques: texto
            .lines()
            .map(|l| {
                modelo::Bloque::Parrafo(Parrafo::de(vec![Tramo::texto(
                    l,
                    modelo::Estilo::default(),
                )]))
            })
            .collect(),
    })
}

/// Escribe en `carpeta/base.ext` con un `.parcial` que se renombra al
/// final: una copia a medias (sin disco, un corte) nunca se toma por buena.
pub(crate) fn escribir_copia(
    carpeta: &Path,
    base: &str,
    ext: &str,
    escribir: impl FnOnce(&mut std::fs::File) -> std::io::Result<()>,
) -> Result<PathBuf, Motivo> {
    std::fs::create_dir_all(carpeta).map_err(|_| Motivo::Danado)?;
    let destino = carpeta.join(format!("{base}.{ext}"));
    let temporal = carpeta.join(format!("{base}.{ext}.parcial"));
    let hecho = std::fs::File::create(&temporal).and_then(|mut f| {
        escribir(&mut f)?;
        f.sync_all()
    });
    if hecho.is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Err(Motivo::Danado);
    }
    let _ = std::fs::remove_file(&destino);
    if std::fs::rename(&temporal, &destino).is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Err(Motivo::Danado);
    }
    Ok(destino)
}

/// **Escribe un documento o presentacion como `.docx` o `.pptx`** en
/// `carpeta` y devuelve la copia (su extension dice cual es). `base`: el
/// nombre de la copia sin extension.
pub fn convertir_documento(archivo: &Path, carpeta: &Path, base: &str) -> Result<PathBuf, Motivo> {
    match leer(archivo)? {
        Leido::DeTexto(d) => escribir_copia(carpeta, base, "docx", |f| {
            escritor_docx::escribir(&d, std::io::BufWriter::new(f))
                .and_then(|w| w.into_inner().map_err(|e| e.into_error()))
                .map(|_| ())
        }),
        Leido::DePresentacion(p) => escribir_copia(carpeta, base, "pptx", |f| {
            escritor_pptx::escribir(&p, std::io::BufWriter::new(f))
                .and_then(|w| w.into_inner().map_err(|e| e.into_error()))
                .map(|_| ())
        }),
        Leido::YaModerno(ext) => escribir_copia(carpeta, base, ext, |f| {
            let mut o = std::fs::File::open(archivo)?;
            std::io::copy(&mut o, f).map(|_| ())
        }),
    }
}

/// Lo que le toca a `archivo`: por su extension o, si no la tiene (o no es
/// de oficina), por su contenido ([`huella`]). `None`: no es de los que se
/// leen aqui.
pub fn que_es(archivo: &Path) -> Option<&'static str> {
    let ext = extension(&archivo.to_string_lossy());
    if let Some(d) = destino(&ext) {
        return Some(d);
    }
    if ext.is_empty() {
        return huella::extension(archivo).and_then(destino);
    }
    None
}

/// **La copia moderna de `archivo`** en `carpeta` (`base.docx`, `.pptx`,
/// `.xlsx`, o tal cual si ya era un Office moderno con otro nombre): por su
/// extension o, sin ella, por su contenido.
pub fn convertir(archivo: &Path, carpeta: &Path, base: &str) -> Result<PathBuf, Motivo> {
    match que_es(archivo) {
        Some("xlsx") => hojas::convertir(archivo, carpeta, base),
        Some(_) => convertir_documento(archivo, carpeta, base),
        None => Err(Motivo::Danado),
    }
}

/// El texto llano de `archivo` (para el indice del asistente y la busqueda),
/// o `None` si no se pudo leer.
pub fn texto(archivo: &Path) -> Option<String> {
    if que_es(archivo) == Some("xlsx") {
        return hojas::texto(archivo);
    }
    match leer(archivo).ok()? {
        Leido::DeTexto(d) => Some(d.texto_llano()),
        Leido::DePresentacion(p) => Some(p.texto_llano()),
        Leido::YaModerno(_) => None,
    }
}
