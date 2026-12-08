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

#[derive(Clone, PartialEq)]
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
    /// Un sombreado y la matriz de su espacio a la vista; el alfa aparte. La matriz va en una caja (es rara): así
    /// `Pintura` mide la mitad y cada orden de la lista 32 bytes menos.
    Sombreado(Arc<Sombreado>, Box<M>, f32),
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

/// **De qué letra salió una orden** (dic-2026, para «Tomar del PDF»: ver [super::tomar]): las órdenes `[desde, hasta)`
/// son el dibujo de un glifo (su relleno, su trazo o lo que pinte su procedimiento Type 3), con su fuente, su código,
/// su texto (Unicode, si la fuente lo dice) y dónde y a qué tamaño va en la vista.
#[derive(Clone, Debug)]
pub struct InfoGlifo {
    pub desde: u32,
    pub hasta: u32,
    /// El `/BaseFont` (o el nombre que tenga) de la fuente.
    pub fuente: Arc<str>,
    pub codigo: u32,
    pub texto: Option<Box<str>>,
    /// El cuerpo de la letra en la vista (puntos).
    pub tam: f32,
    /// El origen del glifo (sobre la línea base) en la vista.
    pub origen: [f32; 2],
    /// Dónde acaba su avance (el origen del siguiente) en la vista.
    pub fin: [f32; 2],
}

#[derive(Default)]
pub struct Lista {
    pub ordenes: Vec<Orden>,
    /// Los glifos, en el orden de sus órdenes (ver [InfoGlifo]).
    pub glifos: Vec<InfoGlifo>,
    pub recortes: Vec<Recorte>,
    /// Lo que ocupa (aprox., para la caché).
    pub memoria: usize,
    pub avisos: u32,
    /// Lo interpretado (operadores), para el banco.
    pub operaciones: usize,
    /// Los índices espaciales de sus tramos largos (el de arriba del todo y el de dentro de cada grupo grande), por el
    /// índice de su primera orden. Se hacen la primera vez que se pinta una tesela y se comparten entre hilos.
    indices: std::sync::Mutex<std::collections::HashMap<usize, Arc<std::sync::OnceLock<Option<Indice>>>>>,
    /// Dónde están sus imágenes (para juntar sus avisos sin recorrer toda la lista en cada tesela).
    imagenes: std::sync::OnceLock<Vec<u32>>,
}

/// Desde cuántas órdenes un tramo se pinta con índice espacial (con menos, recorrerlo entero es más barato).
pub const MIN_INDICE: usize = 512;

impl Lista {
    /// Los índices de sus órdenes `Imagen`.
    pub fn imagenes(&self) -> &[u32] {
        self.imagenes.get_or_init(|| {
            self.ordenes.iter().enumerate().filter(|(_, o)| matches!(o, Orden::Imagen { .. })).map(|(i, _)| i as u32).collect()
        })
    }

    /// El índice espacial del tramo `[ini, fin)` (hecho una vez y guardado), o `None` si no compensa.
    pub fn indice(&self, ini: usize, fin: usize) -> Option<Arc<std::sync::OnceLock<Option<Indice>>>> {
        if fin.saturating_sub(ini) < MIN_INDICE {
            return None;
        }
        let celda = self.indices.lock().unwrap().entry(ini).or_insert_with(|| Arc::new(std::sync::OnceLock::new())).clone();
        celda.get_or_init(|| Indice::nuevo(&self.ordenes, ini, fin));
        Some(celda)
    }
}

/// **El índice espacial de un tramo de la lista** (dic-2026): una rejilla sobre la caja de todo lo del tramo en la
/// que cada celda sabe qué órdenes la tocan (en formato comprimido por filas: un `Vec` de comienzos y otro de índices).
/// Así una tesela ampliada de un plano de 150 000 trazos mira unos cientos, no todos.
///
/// Solo entran las órdenes **de este nivel**: un grupo con capa (`Abrir` no directo) es una sola entrada con su caja
/// (lo de dentro se pinta al pintarlo, con su propio índice si es grande); lo de dentro de un grupo directo entra
/// suelto (se pinta como si no hubiera grupo). Lo que toca casi toda la rejilla (un fondo, un recorte de página) va
/// en `siempre`. El orden de pintado se respeta: la consulta devuelve los índices ordenados.
pub struct Indice {
    caja: [f64; 4],
    nx: usize,
    ny: usize,
    cw: f64,
    ch: f64,
    inicio: Vec<u32>,
    datos: Vec<u32>,
    siempre: Vec<u32>,
    /// Cuántas entradas tiene el tramo (si la consulta pasaría de la mitad, mejor recorrerlo entero).
    pub entradas: usize,
}

impl Indice {
    fn nuevo(ordenes: &[Orden], ini: usize, fin: usize) -> Option<Indice> {
        let fin = fin.min(ordenes.len());
        // Las entradas de este nivel, con su caja.
        let mut items: Vec<(u32, [f64; 4])> = Vec::new();
        let mut i = ini;
        while i < fin {
            let o = &ordenes[i];
            match o {
                Orden::Abrir { modo: modo_grupo::DIRECTO, .. } | Orden::Cerrar => i += 1,
                Orden::Abrir { fin: f, caja, .. } => {
                    items.push((i as u32, *caja));
                    i = (*f + 1).max(i + 1);
                }
                _ => {
                    if let Some(c) = o.caja() {
                        items.push((i as u32, *c));
                    }
                    i += 1;
                }
            }
        }
        if items.len() < MIN_INDICE / 2 || ordenes.len() > u32::MAX as usize {
            return None;
        }
        let mut caja = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for (_, c) in &items {
            if c.iter().all(|v| v.is_finite()) && c[2] >= c[0] && c[3] >= c[1] && c.iter().all(|v| v.abs() < 1.0e7) {
                caja = [caja[0].min(c[0]), caja[1].min(c[1]), caja[2].max(c[2]), caja[3].max(c[3])];
            }
        }
        if !(caja[2] > caja[0] && caja[3] > caja[1]) {
            return None;
        }
        // Unas √n celdas, con la forma de la caja, entre 4 y 256 por lado.
        let (bw, bh) = (caja[2] - caja[0], caja[3] - caja[1]);
        let objetivo = (items.len() as f64).sqrt().clamp(16.0, 16_384.0);
        let lado = (bw * bh / objetivo).sqrt().max(1e-9);
        let nx = ((bw / lado).ceil() as usize).clamp(4, 256);
        let ny = ((bh / lado).ceil() as usize).clamp(4, 256);
        let (cw, ch) = (bw / nx as f64, bh / ny as f64);
        let celdas_max = (nx * ny / 4).max(16);
        let rango = |c: &[f64; 4]| -> Option<(usize, usize, usize, usize)> {
            if !(c.iter().all(|v| v.is_finite()) && c[2] >= c[0] && c[3] >= c[1]) {
                return None;
            }
            let x0 = (((c[0] - caja[0]) / cw).floor().max(0.0) as usize).min(nx - 1);
            let y0 = (((c[1] - caja[1]) / ch).floor().max(0.0) as usize).min(ny - 1);
            let x1 = (((c[2] - caja[0]) / cw).floor().max(0.0) as usize).min(nx - 1);
            let y1 = (((c[3] - caja[1]) / ch).floor().max(0.0) as usize).min(ny - 1);
            Some((x0, y0, x1, y1))
        };
        // Dos pasadas: contar por celda y luego repartir.
        let mut cuenta = vec![0u32; nx * ny + 1];
        let mut siempre = Vec::new();
        let mut donde: Vec<Option<(usize, usize, usize, usize)>> = Vec::with_capacity(items.len());
        for (k, c) in &items {
            let r = rango(c);
            match r {
                // Una caja rota (NaN): `toca` nunca la dejaría pintar; fuera.
                None => donde.push(None),
                Some((x0, y0, x1, y1)) if (x1 - x0 + 1) * (y1 - y0 + 1) > celdas_max => {
                    siempre.push(*k);
                    donde.push(None);
                }
                Some((x0, y0, x1, y1)) => {
                    for y in y0..=y1 {
                        for x in x0..=x1 {
                            cuenta[y * nx + x + 1] += 1;
                        }
                    }
                    donde.push(r);
                }
            }
        }
        for j in 1..cuenta.len() {
            cuenta[j] += cuenta[j - 1];
        }
        let inicio = cuenta.clone();
        let mut datos = vec![0u32; *cuenta.last().unwrap() as usize];
        let mut pos = cuenta;
        for ((k, _), r) in items.iter().zip(&donde) {
            if let Some((x0, y0, x1, y1)) = r {
                for y in *y0..=*y1 {
                    for x in *x0..=*x1 {
                        let c = y * nx + x;
                        datos[pos[c] as usize] = *k;
                        pos[c] += 1;
                    }
                }
            }
        }
        Some(Indice { caja, nx, ny, cw, ch, inicio, datos, siempre, entradas: items.len() })
    }

    /// Lo que ocupa.
    pub fn memoria(&self) -> usize {
        (self.inicio.len() + self.datos.len() + self.siempre.len()) * 4 + 96
    }

    /// Deja en `fuera` las órdenes de este nivel cuya celda toca `q` (en la vista), en orden de pintado y sin repetir.
    /// `false`: la consulta cubre casi todo (mejor recorrer el tramo entero).
    pub fn consultar(&self, q: &[f64; 4], fuera: &mut Vec<u32>) -> bool {
        fuera.clear();
        if !(q[2] >= self.caja[0] && q[0] <= self.caja[2] && q[3] >= self.caja[1] && q[1] <= self.caja[3]) {
            fuera.extend_from_slice(&self.siempre);
            return true;
        }
        let x0 = (((q[0] - self.caja[0]) / self.cw).floor().max(0.0) as usize).min(self.nx - 1);
        let y0 = (((q[1] - self.caja[1]) / self.ch).floor().max(0.0) as usize).min(self.ny - 1);
        let x1 = (((q[2] - self.caja[0]) / self.cw).floor().max(0.0) as usize).min(self.nx - 1);
        let y1 = (((q[3] - self.caja[1]) / self.ch).floor().max(0.0) as usize).min(self.ny - 1);
        let mut total = self.siempre.len();
        for y in y0..=y1 {
            total += (self.inicio[y * self.nx + x1 + 1] - self.inicio[y * self.nx + x0]) as usize;
        }
        // Con repeticiones, más de la mitad de las entradas: no compensa ordenar.
        if total > self.entradas / 2 {
            return false;
        }
        fuera.reserve(total);
        fuera.extend_from_slice(&self.siempre);
        for y in y0..=y1 {
            let a = self.inicio[y * self.nx + x0] as usize;
            let b = self.inicio[y * self.nx + x1 + 1] as usize;
            fuera.extend_from_slice(&self.datos[a..b]);
        }
        fuera.sort_unstable();
        fuera.dedup();
        true
    }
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
