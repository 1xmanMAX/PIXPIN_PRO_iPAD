//! **La capa de texto de los escaneados** (fase 2, dic-2026): lo que lee el OCR de quien use la librería (en la app,
//! el motor del teléfono) se guarda por página, con la caja de cada renglón y de cada palabra, en un archivo por
//! documento (`<huella>.pxocr`, comprimido) junto a los índices de búsqueda. Desde ese momento la página «tiene
//! texto» como cualquier otra: [Documento::texto_de_pagina], la selección, el índice y la búsqueda la usan igual.
//!
//! El archivo se identifica por la huella del PDF (no por su ruta): si el PDF se copia o se mueve, el OCR sigue
//! valiendo; si cambia, no se usa. Varios `Documento` abiertos del mismo archivo lo ven en cuanto se escribe.

use crate::documento::Documento;
use crate::error::{Error, Resultado};
use crate::texto::{Linea, Palabra, TextoDePagina};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::SystemTime;

const MAGIA: &[u8; 8] = b"PXOCR\x01\0\0";

/// Dónde se guardan las capas de OCR (la app lo dice una vez: la misma carpeta que los índices).
fn carpeta_global() -> &'static Mutex<Option<PathBuf>> {
    static C: OnceLock<Mutex<Option<PathBuf>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

/// Dice en qué carpeta se guardan y buscan las capas de OCR (`None`: en ninguna, solo en memoria).
pub fn poner_carpeta(dir: Option<&Path>) {
    *carpeta_global().lock().unwrap() = dir.map(|d| d.to_path_buf());
}

pub fn carpeta() -> Option<PathBuf> {
    carpeta_global().lock().unwrap().clone()
}

/// Lo leído por OCR de un documento: por página, sus renglones.
#[derive(Default)]
pub struct CapaOcr {
    pub(crate) paginas: HashMap<usize, TextoDePagina>,
    /// Fecha del archivo cuando se leyó (para volver a leerlo si otro lo cambió).
    leido: Option<SystemTime>,
}

/// Un renglón tal como lo da un OCR: su texto y la caja de cada palabra en **fracciones** de lo que se ve de la
/// página (0–1, desde arriba a la izquierda, ya girada, como las cajas del texto del PDF).
#[derive(Clone, Debug)]
pub struct RenglonOcr {
    pub palabras: Vec<(String, [f32; 4])>,
}

fn ruta_de(dir: &Path, huella: &[u8; 32]) -> PathBuf {
    let nombre: String = huella[..16].iter().map(|b| format!("{b:02x}")).collect();
    dir.join(format!("{nombre}.pxocr"))
}

fn poner_txt(v: &mut Vec<u8>, s: &str) {
    v.extend_from_slice(&(s.len() as u32).to_le_bytes());
    v.extend_from_slice(s.as_bytes());
}

fn poner_caja(v: &mut Vec<u8>, c: &[f64; 4]) {
    for x in c {
        v.extend_from_slice(&(*x as f32).to_le_bytes());
    }
}

struct Lector<'a> {
    d: &'a [u8],
    i: usize,
}

impl Lector<'_> {
    fn u32(&mut self) -> Option<u32> {
        let v = u32::from_le_bytes(self.d.get(self.i..self.i + 4)?.try_into().ok()?);
        self.i += 4;
        Some(v)
    }
    fn f32(&mut self) -> Option<f64> {
        Some(f32::from_bits(self.u32()?) as f64)
    }
    fn txt(&mut self) -> Option<String> {
        let n = self.u32()? as usize;
        let s = String::from_utf8(self.d.get(self.i..self.i + n)?.to_vec()).ok()?;
        self.i += n;
        Some(s)
    }
    fn caja(&mut self) -> Option<[f64; 4]> {
        Some([self.f32()?, self.f32()?, self.f32()?, self.f32()?])
    }
}

fn escribir(ruta: &Path, huella: &[u8; 32], capa: &CapaOcr) -> std::io::Result<()> {
    let mut c = Vec::new();
    let mut pags: Vec<_> = capa.paginas.iter().collect();
    pags.sort_by_key(|x| x.0);
    c.extend_from_slice(&(pags.len() as u32).to_le_bytes());
    for (i, t) in pags {
        c.extend_from_slice(&(*i as u32).to_le_bytes());
        c.extend_from_slice(&(t.ancho as f32).to_le_bytes());
        c.extend_from_slice(&(t.alto as f32).to_le_bytes());
        c.extend_from_slice(&(t.lineas.len() as u32).to_le_bytes());
        for l in &t.lineas {
            poner_txt(&mut c, &l.texto);
            poner_caja(&mut c, &l.caja);
            c.extend_from_slice(&(l.tam as f32).to_le_bytes());
            c.extend_from_slice(&(l.bloque as u32).to_le_bytes());
            c.extend_from_slice(&(l.palabras.len() as u32).to_le_bytes());
            for p in &l.palabras {
                poner_txt(&mut c, &p.texto);
                poner_caja(&mut c, &p.caja);
            }
        }
    }
    let z = miniz_oxide::deflate::compress_to_vec(&c, 6);
    let mut v = Vec::with_capacity(z.len() + 48);
    v.extend_from_slice(MAGIA);
    v.extend_from_slice(huella);
    v.extend_from_slice(&(c.len() as u64).to_le_bytes());
    v.extend_from_slice(&z);
    // Primero a un temporal y luego se cambia el nombre: nadie lee uno a medias.
    let tmp = ruta.with_extension("pxocr.tmp");
    std::fs::write(&tmp, &v)?;
    std::fs::rename(&tmp, ruta)
}

fn leer(ruta: &Path, huella: &[u8; 32]) -> Option<HashMap<usize, TextoDePagina>> {
    let b = std::fs::read(ruta).ok()?;
    if b.len() < 48 || &b[..8] != MAGIA || &b[8..40] != huella {
        return None;
    }
    let largo = u64::from_le_bytes(b[40..48].try_into().ok()?) as usize;
    if largo > 256 << 20 {
        return None;
    }
    let c = miniz_oxide::inflate::decompress_to_vec_with_limit(&b[48..], largo).ok()?;
    let mut l = Lector { d: &c, i: 0 };
    let mut m = HashMap::new();
    let n = l.u32()?;
    for _ in 0..n {
        let i = l.u32()? as usize;
        let ancho = l.f32()?;
        let alto = l.f32()?;
        let nl = l.u32()?;
        let mut lineas = Vec::with_capacity(nl.min(4096) as usize);
        for _ in 0..nl {
            let texto = l.txt()?;
            let caja = l.caja()?;
            let tam = l.f32()?;
            let bloque = l.u32()? as usize;
            let np = l.u32()?;
            let mut palabras = Vec::with_capacity(np.min(4096) as usize);
            for _ in 0..np {
                palabras.push(Palabra { texto: l.txt()?, caja: l.caja()? });
            }
            lineas.push(Linea { texto, caja, tam, negrita: false, palabras, bloque, guion: false });
        }
        m.insert(i, TextoDePagina { ancho, alto, lineas });
    }
    Some(m)
}

impl Documento {
    fn ruta_ocr(&self) -> Option<PathBuf> {
        carpeta().map(|d| ruta_de(&d, &self.huella()))
    }

    /// Relee del disco la capa de OCR si cambió desde la última vez (otro `Documento` del mismo archivo la escribió).
    fn refrescar_ocr(&self) {
        let Some(r) = self.ruta_ocr() else { return };
        let fecha = std::fs::metadata(&r).and_then(|m| m.modified()).ok();
        let mut g = self.ocr.lock().unwrap();
        if fecha.is_none() || g.leido == fecha {
            return;
        }
        if let Some(m) = leer(&r, &self.huella()) {
            g.paginas = m;
        }
        g.leido = fecha;
    }

    /// El texto leído por OCR de la página `i`, si lo hay.
    pub fn ocr_de(&self, i: usize) -> Option<TextoDePagina> {
        self.refrescar_ocr();
        self.ocr.lock().unwrap().paginas.get(&i).cloned()
    }

    /// Las páginas que tienen OCR guardado.
    pub fn paginas_con_ocr(&self) -> Vec<usize> {
        self.refrescar_ocr();
        let mut v: Vec<usize> = self.ocr.lock().unwrap().paginas.keys().copied().collect();
        v.sort_unstable();
        v
    }

    /// **Las páginas sin capa de texto** (ni propia ni de OCR): las que hay que pasar por el OCR para poder buscar
    /// en ellas. Usa el índice si ya está hecho.
    pub fn paginas_sin_texto(&self) -> Vec<usize> {
        let con_ocr: std::collections::HashSet<usize> = self.paginas_con_ocr().into_iter().collect();
        (0..self.num_paginas())
            .filter(|i| !con_ocr.contains(i))
            .filter(|&i| self.extraer_propia(i).map(|t| crate::texto::sin_texto(&t)).unwrap_or(false))
            .collect()
    }

    /// **Guarda lo que leyó un OCR de la página `i`**: renglones con la caja de cada palabra en fracciones de lo que
    /// se ve. Rehace el índice de búsqueda (el de memoria y el del disco) para que la página cuente.
    pub fn poner_ocr(&self, i: usize, renglones: &[RenglonOcr]) -> Resultado<()> {
        let p = self.pagina(i).ok_or_else(|| Error::Formato(format!("no hay página {}", i + 1)))?;
        let (w, h) = p.tamano();
        let mut lineas = Vec::new();
        for (k, r) in renglones.iter().enumerate() {
            let palabras: Vec<Palabra> = r
                .palabras
                .iter()
                .filter(|(t, _)| !t.trim().is_empty())
                .map(|(t, c)| Palabra { texto: t.trim().to_string(), caja: [c[0] as f64 * w, c[1] as f64 * h, c[2] as f64 * w, c[3] as f64 * h] })
                .collect();
            if palabras.is_empty() {
                continue;
            }
            let mut caja = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
            for pa in &palabras {
                caja[0] = caja[0].min(pa.caja[0]);
                caja[1] = caja[1].min(pa.caja[1]);
                caja[2] = caja[2].max(pa.caja[2]);
                caja[3] = caja[3].max(pa.caja[3]);
            }
            let texto = palabras.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" ");
            lineas.push(Linea { texto, caja, tam: (caja[3] - caja[1]).max(1.0), negrita: false, palabras, bloque: k, guion: false });
        }
        // Orden de lectura sencillo: de arriba abajo, y en el mismo renglón de izquierda a derecha.
        lineas.sort_by(|a, b| {
            let mismo = (a.caja[1] - b.caja[1]).abs() < 0.5 * a.tam.min(b.tam);
            if mismo {
                a.caja[0].partial_cmp(&b.caja[0]).unwrap_or(std::cmp::Ordering::Equal)
            } else {
                a.caja[1].partial_cmp(&b.caja[1]).unwrap_or(std::cmp::Ordering::Equal)
            }
        });
        self.refrescar_ocr();
        {
            let mut g = self.ocr.lock().unwrap();
            g.paginas.insert(i, TextoDePagina { ancho: w, alto: h, lineas });
            if let Some(r) = self.ruta_ocr() {
                if let Some(d) = r.parent() {
                    let _ = std::fs::create_dir_all(d);
                }
                if escribir(&r, &self.huella(), &g).is_ok() {
                    g.leido = std::fs::metadata(&r).and_then(|m| m.modified()).ok();
                }
            }
        }
        self.olvidar_indice();
        Ok(())
    }
}
