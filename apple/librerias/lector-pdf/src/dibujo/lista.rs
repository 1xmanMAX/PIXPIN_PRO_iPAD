//! **La lista de dibujo de una página**: lo que sale de interpretar su contenido una vez, ya sin sintaxis — trayectos,
//! glifos (como trayectos de la caché de la fuente), imágenes, sombreados, recortes y grupos —, todo en el espacio de
//! la **vista** (puntos desde arriba a la izquierda de lo que se ve, ya girado) y cada orden con su caja.
//!
//! Así una página se interpreta una vez y se pinta muchas: cada tesela, a cada aumento, recorre la lista y **salta lo
//! que no cae en ella antes de rasterizar** (lo que en un plano de miles de trayectos es casi todo).

use super::color::Espacio;
use super::imagen::ImagenPdf;
use super::sombreado::Sombreado;
use std::sync::Arc;
use tiny_skia::{BlendMode, Path};

pub type M = [f64; 6];
pub const ID: M = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

#[inline]
pub fn mul(a: &M, b: &M) -> M {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

#[inline]
pub fn aplicar(m: &M, x: f64, y: f64) -> (f64, f64) {
    (x * m[0] + y * m[2] + m[4], x * m[1] + y * m[3] + m[5])
}

pub fn inversa(m: &M) -> Option<M> {
    let det = m[0] * m[3] - m[1] * m[2];
    if det.abs() < 1e-300 || !det.is_finite() {
        return None;
    }
    let a = m[3] / det;
    let b = -m[1] / det;
    let c = -m[2] / det;
    let d = m[0] / det;
    Some([a, b, c, d, -(m[4] * a + m[5] * c), -(m[4] * b + m[5] * d)])
}

/// La caja `[x0, y0, x1, y1]` de un rectángulo transformado.
pub fn caja_de(r: [f64; 4], m: &M) -> [f64; 4] {
    let mut c = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in [(r[0], r[1]), (r[2], r[1]), (r[0], r[3]), (r[2], r[3])] {
        let (a, b) = aplicar(m, x, y);
        c[0] = c[0].min(a);
        c[1] = c[1].min(b);
        c[2] = c[2].max(a);
        c[3] = c[3].max(b);
    }
    c
}

pub fn cortar(a: [f64; 4], b: [f64; 4]) -> [f64; 4] {
    [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])]
}

pub fn vacia(c: &[f64; 4]) -> bool {
    !(c[2] > c[0] && c[3] > c[1])
}

pub fn escala_de(m: &M) -> f64 {
    (m[0] * m[3] - m[1] * m[2]).abs().sqrt()
}

pub fn ts(m: &M) -> tiny_skia::Transform {
    tiny_skia::Transform::from_row(m[0] as f32, m[1] as f32, m[2] as f32, m[3] as f32, m[4] as f32, m[5] as f32)
}

/// Un recorte: su trayecto (en el espacio de `ctm`) y el recorte en el que va dentro.
pub struct Recorte {
    pub padre: Option<u32>,
    pub forma: Arc<Path>,
    pub ctm: M,
    pub par_impar: bool,
    /// La caja del recorte (ya cortada con la del padre), en la vista.
    pub caja: [f64; 4],
}

#[derive(Clone)]
pub struct Trazo {
    pub ancho: f32,
    pub cap: tiny_skia::LineCap,
    pub join: tiny_skia::LineJoin,
    pub inglete: f32,
    pub guiones: Option<(Vec<f32>, f32)>,
}

/// Una máscara suave (11.6.5): su grupo, ya en la vista, y cómo se saca de él.
pub struct MascaraSuave {
    pub lista: Arc<Lista>,
    pub luminosidad: bool,
    /// El fondo (`/BC`) ya en RGB.
    pub fondo: [f32; 3],
    pub transferencia: Option<Arc<super::funcion::Funcion>>,
}

/// Un patrón de mosaico (8.7.3): la celda en el espacio del patrón y cómo se lleva a la vista.
pub struct Mosaico {
    pub lista: Arc<Lista>,
    pub caja: [f64; 4],
    pub paso: [f64; 2],
    /// Del espacio del patrón a la vista.
    pub matriz: M,
    /// PaintType 2: la celda no trae color (se pinta con el que acompaña al patrón).
    pub sin_color: bool,
}

#[derive(Clone)]
pub enum Pintura {
    /// RGBA, sin premultiplicar (0–1).
    Solido([f32; 4]),
    /// Un sombreado y la matriz de su espacio a la vista; el alfa aparte.
    Sombreado(Arc<Sombreado>, M, f32),
    Mosaico(Arc<Mosaico>, Option<[f32; 3]>, f32),
}

#[derive(Clone)]
pub struct Comun {
    pub recorte: Option<u32>,
    pub mezcla: BlendMode,
    pub mascara: Option<Arc<MascaraSuave>>,
}

pub enum Orden {
    /// `glifo`: la forma es un glifo de la caché de su fuente (se puede guardar ya rasterizado).
    Rellenar { forma: Arc<Path>, ctm: M, par_impar: bool, pintura: Pintura, c: Comun, caja: [f64; 4], glifo: bool },
    Trazar { forma: Arc<Path>, ctm: M, trazo: Arc<Trazo>, pintura: Pintura, c: Comun, caja: [f64; 4] },
    /// Una imagen: el cuadrado unidad en `ctm`. `color`: una máscara de esténcil (ImageMask) pintada de este color.
    Imagen { img: Arc<ImagenPdf>, ctm: M, alfa: f32, color: Option<Pintura>, c: Comun, caja: [f64; 4] },
    /// `sh`: el sombreado que llena el recorte. `matriz`: de su espacio a la vista.
    Sombra { sh: Arc<Sombreado>, matriz: M, alfa: f32, c: Comun, caja: [f64; 4] },
    /// Un grupo de transparencia: lo de dentro se pinta aparte y se compone con este alfa, mezcla y máscara.
    /// `fin`: el índice de su `Cerrar`. `modo`: ver [modo_grupo].
    Abrir { alfa: f32, c: Comun, caja: [f64; 4], fin: usize, modo: u8 },
    Cerrar,
}

impl Orden {
    pub fn caja(&self) -> Option<&[f64; 4]> {
        match self {
            Orden::Rellenar { caja, .. }
            | Orden::Trazar { caja, .. }
            | Orden::Imagen { caja, .. }
            | Orden::Sombra { caja, .. }
            | Orden::Abrir { caja, .. } => Some(caja),
            Orden::Cerrar => None,
        }
    }
}

/// Cómo se compone un grupo (11.4.7 y 11.6.6).
pub mod modo_grupo {
    /// Aislado: lo de dentro sobre transparente, y luego el resultado con su alfa, mezcla y máscara.
    pub const AISLADO: u8 = 0;
    /// Sin capa aparte (no hace falta: alfa 1, mezcla normal, sin máscara y nada dentro que mezcle).
    pub const DIRECTO: u8 = 1;
    /// No aislado: lo de dentro se mezcla con lo de debajo (copia del fondo) y el resultado se lleva al fondo con el
    /// alfa (y la máscara) del grupo.
    pub const NO_AISLADO: u8 = 2;
}

/// Lo que no se pudo dibujar (bits de [Lista::avisos]): la app puede preferir la red de seguridad para esa página.
pub mod aviso {
    pub const JPX: u32 = 1;
    pub const JBIG2: u32 = 2;
    pub const IMAGEN: u32 = 4;
    pub const FUENTE: u32 = 8;
    pub const LIMITE: u32 = 16;
    pub const SOMBREADO: u32 = 32;
}

#[derive(Default)]
pub struct Lista {
    pub ordenes: Vec<Orden>,
    pub recortes: Vec<Recorte>,
    /// Lo que ocupa (aprox., para la caché).
    pub memoria: usize,
    pub avisos: u32,
    /// Lo interpretado (operadores), para el banco.
    pub operaciones: usize,
}

/// Lo que trae un color de relleno o de trazo mientras se interpreta.
#[derive(Clone)]
pub struct ColorActual {
    pub espacio: Arc<Espacio>,
    pub valores: Vec<f32>,
    pub patron: Option<PatronUsado>,
}

#[derive(Clone)]
pub enum PatronUsado {
    Mosaico(Arc<Mosaico>),
    Sombreado(Arc<Sombreado>, M),
}
