//! **Tomar del PDF** (Android `94caf066`, `pdf/TomarDelPdf.kt`; el usuario:
//! «todo elemento de un PDF lo dibujamos segun su posicion y formulas; ¿no
//! podriamos seleccionarlos y extraer formulas matematicas, graficas de
//! funciones o imagenes?»).
//!
//! El motor propio (`librerias/lector-pdf`, `dibujo::tomar`, ver su
//! `docs/tomar.md`) ya interpreta cada hoja en una lista de dibujo: aqui se
//! le pregunta que hay bajo el raton (y su grupo: la formula, la grafica, la
//! imagen), que hay dentro de un rectangulo o de un lazo, y se exporta lo
//! elegido: el SVG propio (la figura vectorial de «Mias»), un PDF de una
//! hoja, un PNG a cualquier escala con fondo transparente, la imagen
//! original y el texto en orden de lectura.
//!
//! Las coordenadas que entran y salen son **fracciones de la hoja** (0–1,
//! desde arriba a la izquierda de lo que se ve), como en Android: asi vale
//! igual para un PDF que para un Word o un PowerPoint (que se toma de su PDF
//! en vectores, con las mismas hojas). Aqui se usa la API de Rust de la
//! libreria directamente (no la de JNI ni la de C).

use std::sync::Arc;

use pixpinpdf::dibujo::tomar::{self as motor, Clase};

pub use pixpinpdf::dibujo::tomar::Tipo;

use crate::dibujo::candado;
use crate::{Documento, seguro};

/// Un elemento elegido, para resaltar su contorno: su caja en fracciones de
/// la hoja y que es (`t` trazado, `g` glifo, `i` imagen, `s` sombreado).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pieza {
    pub caja: [f64; 4],
    pub clase: char,
}

/// **Lo elegido de una hoja**: las ordenes de su lista de dibujo (lo que se
/// pasa para exportar), su caja y la de cada pieza (fracciones), el nivel de
/// agrupado, si la hoja es un escaneado y, si se eligio con un lazo en un
/// escaneado, el lazo (en puntos) con el que se recorta.
#[derive(Debug, Clone, PartialEq)]
pub struct Seleccion {
    pub pagina: usize,
    pub tipo: Tipo,
    /// El nivel con el que se hizo al tocar (0–3), o -1 (rectangulo, lazo).
    pub nivel: i32,
    pub escaneada: bool,
    pub ancho_pt: f64,
    pub alto_pt: f64,
    pub caja: [f64; 4],
    pub ordenes: Vec<u32>,
    pub piezas: Vec<Pieza>,
    /// La orden de la imagen, si lo elegido es una sola imagen, y su
    /// resolucion original.
    pub imagen: Option<u32>,
    pub imagen_medida: (u32, u32),
    pub recorte: Option<Vec<[f64; 2]>>,
}

impl Seleccion {
    pub fn vacia(&self) -> bool {
        self.ordenes.is_empty()
    }

    /// La caja en puntos.
    pub fn caja_pt(&self) -> [f64; 4] {
        [
            self.caja[0] * self.ancho_pt,
            self.caja[1] * self.alto_pt,
            self.caja[2] * self.ancho_pt,
            self.caja[3] * self.alto_pt,
        ]
    }
}

/// Lo que se cambia al exportar. `grosor_min` en puntos.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Opciones {
    /// Todo de este color (RGB 0–1); `None`, los de siempre.
    pub color: Option<[f32; 3]>,
    pub sin_blanco: bool,
    pub grosor_min: f64,
    pub texto: bool,
}

impl Opciones {
    /// El grosor minimo de «Lineas visibles» (Android: 0,6 pt).
    pub const LINEAS_VISIBLES: f64 = 0.6;

    fn del_motor(&self) -> motor::Opciones {
        motor::Opciones {
            color: self.color,
            sin_blanco: self.sin_blanco,
            grosor_min: self.grosor_min,
            texto: self.texto,
        }
    }
}

/// Los formatos a los que se exporta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Formato {
    Svg,
    Pdf,
    Png,
}

impl Formato {
    pub const TODOS: [Formato; 3] = [Formato::Svg, Formato::Pdf, Formato::Png];

    pub fn extension(self) -> &'static str {
        match self {
            Formato::Svg => "svg",
            Formato::Pdf => "pdf",
            Formato::Png => "png",
        }
    }

    /// Lo que se ve en su boton (el nombre del formato, igual en todos los
    /// idiomas).
    pub fn rotulo(self) -> &'static str {
        match self {
            Formato::Svg => "SVG",
            Formato::Pdf => "PDF",
            Formato::Png => "PNG",
        }
    }
}

/// **Lo que se guarda en «Mias»** (`guardarEnMias` de Android): una imagen
/// sola, su original (como las fotos de siempre); un escaneado, su recorte en
/// PNG; lo demas, el SVG propio (vectorial).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QueGuardar {
    Original,
    PngRecortado,
    Svg,
}

pub fn que_guardar(s: &Seleccion, op: &Opciones) -> QueGuardar {
    if s.imagen.is_some() && s.recorte.is_none() && op.color.is_none() && !op.sin_blanco {
        QueGuardar::Original
    } else if s.escaneada {
        QueGuardar::PngRecortado
    } else {
        QueGuardar::Svg
    }
}

/// Pixeles por punto del PNG: 4 (nitido en una pantalla densa), sin pasar
/// de 4096 px de lado.
pub fn escala_png(s: &Seleccion) -> f64 {
    let c = s.caja_pt();
    let lado = (c[2] - c[0]).max(c[3] - c[1]).max(1.0);
    (4096.0 / lado).clamp(0.25, 4.0)
}

/// Un rectangulo de esquinas (fracciones) como lazo.
pub fn rectangulo(a: (f64, f64), b: (f64, f64)) -> Vec<(f64, f64)> {
    let (x0, x1) = (a.0.min(b.0), a.0.max(b.0));
    let (y0, y1) = (a.1.min(b.1), a.1.max(b.1));
    vec![(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
}

/// El nombre de un fichero exportado: el del documento (sin extension, solo
/// letras, cifras, guiones y espacios, 40 como mucho) y un sello.
pub fn nombre_de_fichero(documento: &str, sello: u64, ext: &str) -> String {
    let base = documento
        .rsplit_once('.')
        .map_or(documento, |(b, _)| b)
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | ' '))
        .take(40)
        .collect::<String>();
    let base = base.trim();
    let base = if base.is_empty() { "PinDesk" } else { base };
    format!("{base}-{}.{ext}", sello % 100_000)
}

/// Si lo que se dio es un JPEG (por su firma).
pub fn es_jpeg(b: &[u8]) -> bool {
    b.len() > 4 && b[0] == 0xFF && b[1] == 0xD8
}

/// La hoja ya preparada para tomar, guardada (la ultima): cambiar el nivel o
/// tocar otra vez la misma hoja no la vuelve a mirar entera.
#[derive(Default)]
pub(crate) struct Ultima(pub(crate) std::sync::Mutex<Option<(usize, Arc<motor::Pagina>)>>);

fn seleccion_de(p: &motor::Pagina, s: &motor::Seleccion) -> Seleccion {
    let (w, h) = (p.ancho.max(1e-9), p.alto.max(1e-9));
    let fr = |c: [f64; 4]| [c[0] / w, c[1] / h, c[2] / w, c[3] / h];
    let piezas = s
        .ordenes
        .iter()
        .take(4000)
        .filter_map(|k| p.elemento_de_orden(*k))
        .map(|e| Pieza {
            caja: fr(e.caja),
            clase: e.clase.letra(),
        })
        .collect();
    let imagenes: Vec<&motor::Elemento> = s
        .ordenes
        .iter()
        .filter_map(|k| p.elemento_de_orden(*k))
        .filter(|e| e.clase == Clase::Imagen)
        .collect();
    let (imagen, imagen_medida) = match imagenes.as_slice() {
        [e] => (Some(e.orden), e.muestras.unwrap_or((0, 0))),
        _ => (None, (0, 0)),
    };
    Seleccion {
        pagina: s.pagina,
        tipo: s.tipo,
        nivel: s.nivel,
        escaneada: s.escaneada,
        ancho_pt: p.ancho,
        alto_pt: p.alto,
        caja: fr(s.caja),
        ordenes: s.ordenes.clone(),
        piezas,
        imagen,
        imagen_medida,
        recorte: s.recorte.clone(),
    }
}

impl Documento {
    /// La hoja `i` preparada para tomar (sus elementos), guardada.
    fn para_tomar(&self, i: usize) -> Option<Arc<motor::Pagina>> {
        if self.necesita_clave() || i >= self.paginas() {
            return None;
        }
        if let Some((j, p)) = candado(&self.tomar.0).as_ref()
            && *j == i
        {
            return Some(p.clone());
        }
        let p = Arc::new(seguro(|| motor::elementos(&self.d, i).ok())?);
        *candado(&self.tomar.0) = Some((i, p.clone()));
        Some(p)
    }

    /// Lo que mide la hoja `i` para tomar (lo que se ve, en puntos).
    pub fn tomar_medida(&self, i: usize) -> Option<(f64, f64)> {
        self.para_tomar(i).map(|p| (p.ancho, p.alto))
    }

    /// **Tocar** la hoja `i` en (`fx`, `fy`) (fracciones) con `tol_pt`
    /// puntos de holgura: el grupo al `nivel` pedido (0 el elemento, 1 el
    /// grupo, 2 mas amplio, 3 el bloque). `None` si no hay nada cerca.
    pub fn tomar_tocar(
        &self,
        i: usize,
        fx: f64,
        fy: f64,
        tol_pt: f64,
        nivel: i32,
    ) -> Option<Seleccion> {
        let p = self.para_tomar(i)?;
        seguro(|| {
            let s = motor::agrupar(
                &p,
                i,
                fx * p.ancho,
                fy * p.alto,
                tol_pt.max(0.0),
                nivel.clamp(0, 3),
            )?;
            Some(seleccion_de(&p, &s))
        })
        .filter(|s| !s.vacia())
    }

    /// **Un rectangulo o un lazo** en la hoja `i` (al menos 3 puntos, en
    /// fracciones).
    pub fn tomar_region(&self, i: usize, fracciones: &[(f64, f64)]) -> Option<Seleccion> {
        if fracciones.len() < 3 {
            return None;
        }
        let p = self.para_tomar(i)?;
        let pts: Vec<[f64; 2]> = fracciones
            .iter()
            .map(|(x, y)| [x * p.ancho, y * p.alto])
            .collect();
        seguro(|| Some(seleccion_de(&p, &motor::en_region(&p, i, &pts)))).filter(|s| !s.vacia())
    }

    /// **Exporta** lo elegido. El PNG, a `escala` pixeles por punto.
    pub fn tomar_exportar(
        &self,
        s: &Seleccion,
        formato: Formato,
        op: &Opciones,
        escala: f64,
    ) -> Option<Vec<u8>> {
        if self.necesita_clave() {
            return None;
        }
        let r = s.recorte.as_deref();
        let o = op.del_motor();
        seguro(|| match formato {
            Formato::Svg => motor::svg(&self.d, s.pagina, &s.ordenes, r, &o)
                .ok()
                .map(String::into_bytes),
            Formato::Pdf => motor::pdf(&self.d, s.pagina, &s.ordenes, r, &o).ok(),
            Formato::Png => motor::png(&self.d, s.pagina, &s.ordenes, r, escala, &o)
                .ok()
                .map(|(_, _, b)| b),
        })
        .filter(|b| !b.is_empty())
    }

    /// Lo elegido en pixeles, RGBA **sin premultiplicar** (para el
    /// portapapeles): `(ancho, alto, pixeles)`.
    pub fn tomar_rgba(
        &self,
        s: &Seleccion,
        op: &Opciones,
        escala: f64,
    ) -> Option<(u32, u32, Vec<u8>)> {
        if self.necesita_clave() {
            return None;
        }
        let (w, h, mut px) = seguro(|| {
            motor::rgba(
                &self.d,
                s.pagina,
                &s.ordenes,
                s.recorte.as_deref(),
                escala,
                &op.del_motor(),
            )
            .ok()
        })?;
        for q in px.chunks_exact_mut(4) {
            let a = q[3] as u32;
            if a > 0 && a < 255 {
                for c in &mut q[..3] {
                    *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
                }
            }
        }
        Some((w, h, px))
    }

    /// **La imagen original** de lo elegido (si es una imagen): el JPEG tal
    /// cual o un PNG, con su extension.
    pub fn tomar_original(&self, s: &Seleccion) -> Option<(Vec<u8>, &'static str)> {
        let k = s.imagen?;
        if self.necesita_clave() {
            return None;
        }
        let b = seguro(|| motor::original(&self.d, s.pagina, k).ok().map(|(b, ..)| b))?;
        (b.len() > 4).then(|| {
            let ext = if es_jpeg(&b) { "jpg" } else { "png" };
            (b, ext)
        })
    }

    /// **El texto** de lo elegido, en orden de lectura.
    pub fn tomar_texto(&self, s: &Seleccion) -> Option<String> {
        if self.necesita_clave() {
            return None;
        }
        seguro(|| motor::texto(&self.d, s.pagina, &s.ordenes, s.recorte.as_deref()).ok())
    }
}

#[cfg(test)]
mod pruebas;
