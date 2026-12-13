//! **Office antiguos y alternativos sin Office** (Windows 7d6be6e2,
//! `office_convertido.rs`; Android cc31babd..c19b0eb7): un `.doc`, `.rtf`,
//! `.odt`, `.ppt`, `.odp`, `.ods`, `.xlsb`... se lee con los lectores propios
//! de `pindesk-office-antiguos` y se abre su copia `.docx`/`.pptx`/`.xlsx` en
//! los visores de siempre. La copia va a `cache/office/<clave>/` y cambia si
//! cambia el original (ruta, tamano o fecha); lo anotado se lee en nombre del
//! original (`anotado::suplir`).

use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use sha2::{Digest, Sha256};

use crate::Nucleo;

/// Lo que sale de convertir: la copia, o la clave de Fluent del aviso.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CopiaDeOffice {
    /// La copia moderna (vacia si no se pudo).
    pub copia: String,
    /// `antiguo-con-clave`, `antiguo-danado`, `antiguo-version` o
    /// `antiguo-grande` si no se pudo; vacia si salio.
    pub aviso: String,
}

/// La clave de la cache: ruta, tamano y fecha del original.
fn clave(original: &Path) -> Option<String> {
    let m = std::fs::metadata(original).ok()?;
    let fecha = m
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let mut h = Sha256::new();
    h.update(original.to_string_lossy().as_bytes());
    h.update(m.len().to_le_bytes());
    h.update(fecha.to_le_bytes());
    let d = h.finalize();
    Some(d[..8].iter().map(|b| format!("{b:02x}")).collect())
}

/// A que se convierte `ruta` (`docx`, `pptx`, `xlsx`), por su extension o,
/// sin ella, por su contenido. `None`: no es de los antiguos.
pub fn se_convierte(ruta: &Path) -> Option<&'static str> {
    let ext = pindesk_office_antiguos::extension(&ruta.to_string_lossy());
    if ext.is_empty() {
        pindesk_office_antiguos::que_es(ruta)
    } else {
        pindesk_office_antiguos::destino(&ext)
    }
}

/// Donde va la copia de `original` en la cache.
pub fn copia_de(raiz: &Path, original: &Path) -> Option<PathBuf> {
    let a = se_convierte(original)?;
    let clave = clave(original)?;
    let nombre = original.file_stem()?.to_string_lossy().into_owned();
    Some(raiz.join("cache").join("office").join(clave).join(format!("{nombre}.{a}")))
}

/// Convierte `original` (o devuelve la copia que ya estaba).
pub fn convertir(raiz: &Path, original: &Path) -> Result<PathBuf, pindesk_office_antiguos::Motivo> {
    use pindesk_office_antiguos::Motivo;
    let copia = copia_de(raiz, original).ok_or(Motivo::Danado)?;
    if !copia.is_file() {
        let carpeta = copia.parent().ok_or(Motivo::Danado)?;
        std::fs::create_dir_all(carpeta).map_err(|_| Motivo::Danado)?;
        let tronco = copia.file_stem().ok_or(Motivo::Danado)?.to_string_lossy().into_owned();
        let hecha = pindesk_office_antiguos::convertir(original, carpeta, &tronco)?;
        // Un `.doc` que era un `.docx` renombrado sale tal cual: con el
        // nombre que se busca la proxima vez.
        if hecha != copia {
            std::fs::rename(&hecha, &copia).map_err(|_| Motivo::Danado)?;
        }
    }
    pindesk_proyecto::anotado::suplir(&copia, original);
    Ok(copia)
}

#[uniffi::export]
impl Nucleo {
    /// `docx`, `pptx` o `xlsx` si `ruta` es un Office antiguo o alternativo
    /// que se abre por su copia; vacia si no.
    pub fn office_antiguo_destino(&self, ruta: String) -> String {
        se_convierte(Path::new(&ruta)).unwrap_or_default().to_string()
    }

    /// **La copia moderna** de un Office antiguo, sin Office (bloquea un
    /// momento: de un hilo de fondo si es grande).
    pub fn convertir_office_antiguo(&self, ruta: String) -> CopiaDeOffice {
        match convertir(self.ruta(), Path::new(&ruta)) {
            Ok(c) => CopiaDeOffice { copia: c.to_string_lossy().into_owned(), aviso: String::new() },
            Err(m) => CopiaDeOffice { copia: String::new(), aviso: m.clave().to_string() },
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn muestras() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../pindesk-office-antiguos/pruebas/antiguos")
    }

    #[test]
    fn se_convierten_las_muestras_y_lo_cifrado_se_avisa() {
        let raiz = std::env::temp_dir().join(format!("pixpin-office-antiguo-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let n = Nucleo::abrir(raiz.to_string_lossy().into_owned(), "Mac de prueba".into()).unwrap();
        for (nombre, ext) in [
            ("documento.doc", "docx"),
            ("documento.odt", "docx"),
            ("documento.rtf", "docx"),
            ("presentacion.ppt", "pptx"),
            ("presentacion.odp", "pptx"),
            ("libro.ods", "xlsx"),
        ] {
            let r = muestras().join(nombre).to_string_lossy().into_owned();
            assert_eq!(n.office_antiguo_destino(r.clone()), ext, "{nombre}");
            let c = n.convertir_office_antiguo(r.clone());
            assert!(c.aviso.is_empty(), "{nombre}: {}", c.aviso);
            assert!(c.copia.ends_with(&format!(".{ext}")) && Path::new(&c.copia).is_file(), "{nombre}");
            // La segunda vez, la misma copia de la cache.
            assert_eq!(n.convertir_office_antiguo(r).copia, c.copia);
        }
        let c = n.convertir_office_antiguo(muestras().join("cifrado.doc").to_string_lossy().into_owned());
        assert_eq!(c.aviso, "antiguo-con-clave");
        assert!(n.office_antiguo_destino("/x/informe.docx".into()).is_empty());
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
