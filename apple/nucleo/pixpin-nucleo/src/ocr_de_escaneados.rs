//! **La capa de texto de los PDF escaneados** (`ocr_de_escaneados.rs` de
//! Windows, Android `17fd5876`): las hojas sin texto se pasan por el OCR del
//! equipo (en el Mac, Vision, desde Swift) y lo leido —cada palabra con su
//! caja— se guarda en `<datos>/pdf-ocr`, un archivo por documento. Desde
//! entonces la hoja tiene texto: el indice de busqueda de los documentos y la
//! lectura del asistente lo usan sin volver a leerla. Se hace una vez por
//! documento: otro dia ya esta.
//!
//! Windows lo guarda en su lector propio (pdfium); el Mac pinta con PDFKit,
//! asi que el almacen es este, con la misma regla: **un PDF con contrasena
//! no se guarda** (su texto no va al disco en claro).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

use crate::asistente::turno::PalabraLeida;
use crate::Nucleo;

static RAIZ: Mutex<Option<PathBuf>> = Mutex::new(None);

/// Donde se guardan las capas: en los datos y no en la cache (leer un
/// escaneado cuesta minutos).
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("pdf-ocr")
}

/// La carpeta de datos, una vez (al abrir el nucleo).
pub(crate) fn preparar(raiz: &Path) {
    let mut g = RAIZ.lock().unwrap_or_else(|e| e.into_inner());
    if g.is_none() {
        *g = Some(raiz.to_path_buf());
    }
}

fn raiz() -> Option<PathBuf> {
    RAIZ.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Si lo leido de `ruta` puede guardarse (no si pide contrasena, ni abierto
/// en PinDesk con ella).
pub fn guardable(ruta: &Path) -> bool {
    !pindesk_conclave::archivos::tiene_clave(ruta) && !pindesk_conclave::archivos::esta(ruta)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Palabra {
    t: String,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    r: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Hoja {
    ancho: u32,
    alto: u32,
    palabras: Vec<Palabra>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
struct Capa {
    hojas: BTreeMap<u32, Hoja>,
}

/// El archivo de la capa de `ruta`: por su ruta, su tamano y su fecha (si el
/// documento cambia, se vuelve a leer).
fn archivo(raiz: &Path, ruta: &Path) -> Option<PathBuf> {
    use std::hash::{Hash, Hasher};
    let m = std::fs::metadata(ruta).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    ruta.hash(&mut h);
    m.len().hash(&mut h);
    m.modified().ok().hash(&mut h);
    Some(carpeta(raiz).join(format!("{:016x}.json", h.finish())))
}

fn leer(raiz: &Path, ruta: &Path) -> Capa {
    archivo(raiz, ruta)
        .and_then(|a| std::fs::read_to_string(a).ok())
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// **Lo ya leido** de la hoja `i` de `ruta`: sus palabras y lo que media la
/// imagen. `None` si no se leyo aun.
pub(crate) fn ya_leida_en(raiz: &Path, ruta: &Path, i: u32) -> Option<(Vec<PalabraLeida>, u32, u32)> {
    let h = leer(raiz, ruta).hojas.remove(&i)?;
    let palabras = h
        .palabras
        .into_iter()
        .map(|p| PalabraLeida { texto: p.t, x: p.x, y: p.y, ancho: p.w, alto: p.h, renglon: p.r })
        .collect();
    Some((palabras, h.ancho, h.alto))
}

/// **Guarda lo leido** de la hoja `i` (de una imagen de `ancho` x `alto`),
/// si se puede. Una hoja en blanco se guarda igual, para no volver a leerla.
pub(crate) fn guardar_en(raiz: &Path, ruta: &Path, i: u32, palabras: &[PalabraLeida], ancho: u32, alto: u32) -> bool {
    if !guardable(ruta) {
        return false;
    }
    let Some(a) = archivo(raiz, ruta) else { return false };
    let mut capa = leer(raiz, ruta);
    capa.hojas.insert(
        i,
        Hoja {
            ancho,
            alto,
            palabras: palabras
                .iter()
                .map(|p| Palabra { t: p.texto.clone(), x: p.x, y: p.y, w: p.ancho, h: p.alto, r: p.renglon })
                .collect(),
        },
    );
    let Ok(texto) = serde_json::to_string(&capa) else { return false };
    let temporal = a.with_extension("json.tmp");
    std::fs::create_dir_all(carpeta(raiz)).is_ok()
        && std::fs::write(&temporal, texto).and_then(|_| std::fs::rename(&temporal, &a)).is_ok()
}

/// Lo ya leido, con la carpeta de datos del nucleo abierto (para el
/// asistente, que no la lleva).
pub(crate) fn ya_leida(ruta: &Path, i: u32) -> Option<(Vec<PalabraLeida>, u32, u32)> {
    ya_leida_en(&raiz()?, ruta, i)
}

pub(crate) fn guardar(ruta: &Path, i: u32, palabras: &[PalabraLeida], ancho: u32, alto: u32) -> bool {
    raiz().is_some_and(|r| guardar_en(&r, ruta, i, palabras, ancho, alto))
}

/// El texto de unas palabras, renglon a renglon.
fn texto_de(palabras: &[PalabraLeida]) -> String {
    let mut s = String::new();
    let mut renglon = palabras.first().map(|p| p.renglon);
    for p in palabras {
        if Some(p.renglon) != renglon {
            renglon = Some(p.renglon);
            s.push('\n');
        } else if !s.is_empty() {
            s.push(' ');
        }
        s.push_str(&p.texto);
    }
    s
}

#[uniffi::export]
impl Nucleo {
    /// **El texto ya leido por el OCR** de la hoja `pagina` de un PDF (para
    /// el indice de busqueda). `None` si aun no se leyo.
    pub fn texto_ocr_de_hoja(&self, ruta: String, pagina: u32) -> Option<String> {
        ya_leida_en(self.ruta(), Path::new(&ruta), pagina).map(|(p, _, _)| texto_de(&p))
    }

    /// **Guarda lo que leyo Vision** de la hoja `pagina` (de una imagen de
    /// `ancho` x `alto` px). Devuelve si quedo guardado (no si el PDF lleva
    /// contrasena).
    pub fn guardar_ocr_de_hoja(&self, ruta: String, pagina: u32, palabras: Vec<PalabraLeida>, ancho: u32, alto: u32) -> bool {
        guardar_en(self.ruta(), Path::new(&ruta), pagina, &palabras, ancho, alto)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(t: &str, r: u32) -> PalabraLeida {
        PalabraLeida { texto: t.into(), x: 1.0, y: 2.0, ancho: 30.0, alto: 10.0, renglon: r }
    }

    #[test]
    fn lo_leido_de_un_escaneado_se_guarda_una_vez_y_vale_hasta_que_cambia_el_documento() {
        let d = std::env::temp_dir().join(format!("pixpin-ocr-escaneados-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let doc = d.join("escaneado.pdf");
        std::fs::write(&doc, b"%PDF-1.4 escaneado").unwrap();
        assert_eq!(ya_leida_en(&d, &doc, 0), None);
        assert!(guardar_en(&d, &doc, 0, &[p("Memoria", 0), p("descriptiva", 0), p("Planta", 1)], 1700, 2200));
        assert!(guardar_en(&d, &doc, 3, &[], 1700, 2200), "una hoja en blanco tambien");
        let (palabras, w, h) = ya_leida_en(&d, &doc, 0).unwrap();
        assert_eq!((palabras.len(), w, h), (3, 1700, 2200));
        assert_eq!(texto_de(&palabras), "Memoria descriptiva\nPlanta");
        assert_eq!(ya_leida_en(&d, &doc, 3).map(|x| x.0.len()), Some(0));
        // Caso negativo: si el documento cambia, lo de antes no vale.
        std::fs::write(&doc, b"%PDF-1.4 otro escaneado, mas largo").unwrap();
        assert_eq!(ya_leida_en(&d, &doc, 0), None);
        let _ = std::fs::remove_dir_all(&d);
    }
}
