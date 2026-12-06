//! **Las imágenes** (ISO 32000-1, 8.9): de muestras crudas (1, 2, 4, 8 y 16 bits) o comprimidas con DCT (JPEG),
//! JPX (JPEG 2000), JBIG2 y CCITT, en cualquier espacio de color, con `/Decode`, máscaras de esténcil (`/ImageMask`),
//! explícitas (`/Mask` flujo), de color (`/Mask` lista) y suaves (`/SMask`, `/SMaskInData`).
//!
//! Se decodifican **la primera vez que una tesela las necesita** y se guardan con la lista de la página; para
//! pintarlas muy reducidas se hacen mitades (mipmaps) en vez de muestrear de lejos (que da granos).

use super::color::{a8, Espacio};
use super::lista::aviso;
use crate::documento::Documento;
use crate::objeto::{Dicc, Flujo, Obj};
use std::sync::{Arc, Mutex};
use tiny_skia::{IntSize, Pixmap};

/// Más de esto (píxeles) se decodifica saltando muestras: una foto de 200 MP no cabe en un teléfono.
const MAX_PIXELES: u64 = 24_000_000;
const MAX_LADO: u32 = 1 << 15;

pub struct ImagenPdf {
    pub flujo: Flujo,
    pub espacio: Option<Arc<Espacio>>,
    pub esténcil: bool,
    pub interpolar: bool,
    /// Lo decodificado y a cuántos niveles de menos (JPX y JPEG se pueden decodificar a 1/2^r del tamaño).
    decod: Mutex<Option<(u32, Option<Arc<Decodificada>>)>>,
    /// La última versión coloreada de un esténcil (color, píxeles).
    coloreada: Mutex<Option<([u8; 4], Arc<Pixmap>)>>,
    pub avisos: Mutex<u32>,
}

pub struct Decodificada {
    /// Premultiplicada. En un esténcil, blanco con el alfa de la máscara.
    pub niveles: Mutex<Vec<Arc<Pixmap>>>,
    pub opaca: bool,
}

impl ImagenPdf {
    pub fn nueva(flujo: Flujo, espacio: Option<Arc<Espacio>>, estencil: bool, interpolar: bool) -> ImagenPdf {
        ImagenPdf { flujo, espacio, esténcil: estencil, interpolar, decod: Mutex::new(None), coloreada: Mutex::new(None), avisos: Mutex::new(0) }
    }

    pub fn memoria(&self) -> usize {
        match &*self.decod.lock().unwrap() {
            Some((_, Some(d))) => d.niveles.lock().unwrap().iter().map(|p| p.data().len()).sum(),
            _ => 0,
        }
    }

    /// Lo decodificado con el detalle que pide `escala` (píxeles de pantalla por píxel de la imagen; `None`: el que
    /// haya). Si la imagen se puede decodificar más pequeña (JPX, JPEG) y se ve reducida, se decodifica así; si luego
    /// se amplía, se vuelve a decodificar con más detalle.
    fn decodificada(&self, doc: &Documento, escala: Option<f64>) -> Option<Arc<Decodificada>> {
        let quiere = match escala {
            Some(e) if e > 0.0 && e < 0.35 => ((0.7 / e).log2().floor() as u32).min(5),
            _ => 0,
        };
        let mut g = self.decod.lock().unwrap();
        let mut quiere = quiere;
        if let Some((r, d)) = &*g {
            if escala.is_none() || *r <= quiere || d.is_none() {
                return d.clone();
            }
            // Ya se decodificó reducida y ahora se amplía: entera de una vez (así, como mucho, dos decodificaciones
            // por imagen, y no una por cada nivel de aumento).
            quiere = 0;
        }
        let mut av = 0u32;
        let r = decodificar_reducida(doc, &self.flujo, self.espacio.as_deref(), self.esténcil, &mut av, quiere);
        *self.avisos.lock().unwrap() |= av;
        let (hecha, d) = match r {
            Some((p, red)) => {
                let opaca = !self.esténcil && p.pixels().iter().all(|c| c.alpha() == 255);
                (red, Some(Arc::new(Decodificada { niveles: Mutex::new(vec![Arc::new(p)]), opaca })))
            }
            None => (0, None),
        };
        *g = Some((hecha.min(quiere), d.clone()));
        d
    }

    /// Los píxeles a la resolución más cercana por encima de `escala` (píxeles de pantalla por píxel de la imagen).
    pub fn pixeles(&self, doc: &Documento, escala: f64) -> Option<(Arc<Pixmap>, f64)> {
        let d = self.decodificada(doc, Some(escala))?;
        // Si salió reducida, cada píxel suyo vale 2^r de la imagen.
        let red = self.decod.lock().unwrap().as_ref().map(|x| x.0).unwrap_or(0);
        let escala = escala * (1u64 << red) as f64;
        let mut niveles = d.niveles.lock().unwrap();
        let mut k = 0usize;
        let mut f = 1.0f64;
        while escala * f * 2.0 < 0.75 && k < 12 {
            if k + 1 >= niveles.len() {
                let ult = niveles[k].clone();
                if ult.width() < 4 || ult.height() < 4 {
                    break;
                }
                match mitad(&ult) {
                    Some(m) => niveles.push(Arc::new(m)),
                    None => break,
                }
            }
            k += 1;
            f *= 2.0;
        }
        let p = niveles[k].clone();
        let base = niveles[0].width() as f64 / p.width() as f64;
        Some((p, base))
    }

    pub fn opaca(&self, doc: &Documento) -> bool {
        self.decodificada(doc, None).map(|d| d.opaca).unwrap_or(false)
    }

    /// Un esténcil del color `c` (RGBA sin premultiplicar).
    pub fn coloreada(&self, doc: &Documento, c: [f32; 4], escala: f64) -> Option<(Arc<Pixmap>, f64)> {
        let (p, base) = self.pixeles(doc, escala)?;
        let clave = [a8(c[0]), a8(c[1]), a8(c[2]), a8(c[3])];
        {
            let g = self.coloreada.lock().unwrap();
            if let Some((k, q)) = &*g {
                if *k == clave && q.width() == p.width() {
                    return Some((q.clone(), base));
                }
            }
        }
        let mut q = (*p).clone();
        for px in q.data_mut().chunks_exact_mut(4) {
            let a = px[3] as u32 * clave[3] as u32 / 255;
            px[0] = (clave[0] as u32 * a / 255) as u8;
            px[1] = (clave[1] as u32 * a / 255) as u8;
            px[2] = (clave[2] as u32 * a / 255) as u8;
            px[3] = a as u8;
        }
        let q = Arc::new(q);
        *self.coloreada.lock().unwrap() = Some((clave, q.clone()));
        Some((q, base))
    }
}

/// La mitad de una imagen (cada píxel, la media de cuatro).
fn mitad(p: &Pixmap) -> Option<Pixmap> {
    let (w, h) = (p.width(), p.height());
    let (w2, h2) = ((w / 2).max(1), (h / 2).max(1));
    let mut q = Pixmap::new(w2, h2)?;
    let s = p.data();
    let d = q.data_mut();
    for y in 0..h2 as usize {
        for x in 0..w2 as usize {
            let mut acc = [0u32; 4];
            for (dy, dx) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
                let yy = (2 * y + dy).min(h as usize - 1);
                let xx = (2 * x + dx).min(w as usize - 1);
                let o = (yy * w as usize + xx) * 4;
                for k in 0..4 {
                    acc[k] += s[o + k] as u32;
                }
            }
            let o = (y * w2 as usize + x) * 4;
            for k in 0..4 {
                d[o + k] = ((acc[k] + 2) / 4) as u8;
            }
        }
    }
    Some(q)
}

fn entero(doc: &Documento, d: &Dicc, k: &[u8]) -> Option<i64> {
    doc.get(d, k).and_then(|o| o.como_entero())
}

/// Muestras ya separadas por componente a 8 bits o en crudo con su bpc.
struct Muestras {
    w: u32,
    h: u32,
    n: usize,
    bpc: u32,
    datos: Vec<u8>,
    /// Si las muestras ya vienen en 8 bits por componente (JPEG/JPX) aunque el diccionario diga otra cosa.
    ocho: bool,
    /// Alfa que trae el propio JPX (SMaskInData).
    alfa: Option<Vec<u8>>,
    /// El espacio que trae la imagen JPX si el PDF no da ninguno.
    espacio_propio: Option<Espacio>,
    /// Niveles de reducción con que se decodificó (JPX, JPEG).
    reduccion: u32,
}

fn datos_crudos(doc: &Documento, f: &Flujo, av: &mut u32) -> Option<(Vec<u8>, Option<String>, Option<Dicc>)> {
    let d = doc.datos_flujo(f).ok()?;
    let parm = match &d.crudo {
        Some(nombre) => {
            let resolver = |o: &Obj| doc.resolver(o).clone();
            let (fs, ps) = crate::xref::filtros_de(&f.dicc, &resolver);
            let i = fs.iter().position(|x| String::from_utf8_lossy(x) == *nombre || abreviado(x) == nombre.as_bytes());
            i.and_then(|i| ps.get(i).cloned().flatten())
        }
        None => None,
    };
    let _ = av;
    Some((d.datos, d.crudo, parm))
}

fn abreviado(x: &[u8]) -> &[u8] {
    match x {
        b"DCT" => b"DCTDecode",
        b"CCF" => b"CCITTFaxDecode",
        _ => x,
    }
}

fn leer_muestras(doc: &Documento, f: &Flujo, estencil: bool, av: &mut u32, reducir: u32) -> Option<Muestras> {
    let d = &f.dicc;
    let (datos, crudo, parm) = datos_crudos(doc, f, av)?;
    let mut w = entero(doc, d, b"Width").or_else(|| entero(doc, d, b"W")).unwrap_or(0).clamp(0, MAX_LADO as i64) as u32;
    let mut h = entero(doc, d, b"Height").or_else(|| entero(doc, d, b"H")).unwrap_or(0).clamp(0, MAX_LADO as i64) as u32;
    let bpc_dicc = entero(doc, d, b"BitsPerComponent").or_else(|| entero(doc, d, b"BPC"));
    let bpc = if estencil { 1 } else { bpc_dicc.unwrap_or(8).clamp(1, 16) as u32 };
    match crudo.as_deref() {
        Some("DCTDecode" | "DCT") => {
            let (jw, jh, n, px, red) = jpeg(&datos, reducir)?;
            Some(Muestras { w: jw, h: jh, n, bpc: 8, datos: px, ocho: true, alfa: None, espacio_propio: None, reduccion: red })
        }
        Some("JPXDecode") => {
            // SMaskInData (7.4.9): el alfa del propio JPX solo vale si es 1 o 2.
            let con_alfa = entero(doc, d, b"SMaskInData").unwrap_or(0) != 0;
            let r = jpx(&datos, con_alfa, reducir);
            if r.is_none() {
                *av |= aviso::JPX;
            }
            r
        }
        Some("JBIG2Decode") => {
            let globales = parm.as_ref().and_then(|p| doc.get(p, b"JBIG2Globals")).and_then(|g| g.como_flujo().and_then(|gf| doc.datos_flujo(gf).ok()).map(|x| x.datos));
            match jbig2(&datos, globales.as_deref(), (w, h)) {
                Some((jw, jh, px)) => Some(Muestras { w: jw, h: jh, n: 1, bpc: 1, datos: px, ocho: false, alfa: None, espacio_propio: None, reduccion: 0 }),
                None => {
                    *av |= aviso::JBIG2;
                    None
                }
            }
        }
        Some("CCITTFaxDecode" | "CCF") => {
            let p = parm.unwrap_or_default();
            let k = entero(doc, &p, b"K").unwrap_or(0);
            let col = entero(doc, &p, b"Columns").unwrap_or(1728).clamp(1, MAX_LADO as i64) as u32;
            let filas = entero(doc, &p, b"Rows").unwrap_or(h as i64).clamp(0, MAX_LADO as i64) as u32;
            let si = |k: &[u8], def: bool| doc.get(&p, k).and_then(|o| o.como_bool()).unwrap_or(def);
            let negro1 = si(b"BlackIs1", false);
            let px = ccitt(&datos, k, col, filas, si(b"EncodedByteAlign", false), si(b"EndOfBlock", true), si(b"EndOfLine", false), negro1)?;
            if w == 0 {
                w = col;
            }
            if h == 0 {
                h = filas;
            }
            Some(Muestras { w, h, n: 1, bpc: 1, datos: px, ocho: false, alfa: None, espacio_propio: None, reduccion: 0 })
        }
        Some(_) => {
            *av |= aviso::IMAGEN;
            None
        }
        None => Some(Muestras { w, h, n: 0, bpc, datos, ocho: false, alfa: None, espacio_propio: None, reduccion: 0 }),
    }
}

fn jpeg(datos: &[u8], reducir: u32) -> Option<(u32, u32, usize, Vec<u8>, u32)> {
    // jpeg-decoder (y no zune-jpeg: con un 4:2:0 de medidas impares perdía el color, el negro salía verde).
    let mut dec = jpeg_decoder::Decoder::new(datos);
    dec.set_max_decoding_buffer_size(MAX_PIXELES as usize * 4 * 4);
    // Reducida en la propia IDCT (1/2, 1/4, 1/8) si no hace falta más.
    let mut red = 0;
    if reducir > 0 {
        dec.read_info().ok()?;
        let i = dec.info()?;
        let r = reducir.min(3);
        let (rw, rh) = ((i.width as u32).div_ceil(1 << r).max(1) as u16, (i.height as u32).div_ceil(1 << r).max(1) as u16);
        if let Ok((sw, _)) = dec.scale(rw, rh) {
            let f = (i.width as f64 / sw.max(1) as f64).round().max(1.0) as u32;
            red = f.trailing_zeros();
        }
    }
    let px = dec.decode().ok()?;
    let info = dec.info()?;
    let n = match info.pixel_format {
        jpeg_decoder::PixelFormat::L8 => 1,
        jpeg_decoder::PixelFormat::L16 => 2,
        jpeg_decoder::PixelFormat::RGB24 => 3,
        jpeg_decoder::PixelFormat::CMYK32 => 4,
    };
    let (w, h) = (info.width as u32, info.height as u32);
    if px.len() < w as usize * h as usize * n {
        return None;
    }
    // L16: el byte alto de cada muestra.
    if n == 2 {
        return Some((w, h, 1, px.chunks_exact(2).map(|c| c[0]).collect(), red));
    }
    // Un JPEG CMYK de Adobe (APP14) guarda las tintas invertidas, pero en un PDF eso lo corrige el /Decode [1 0 ...]
    // del propio diccionario (es lo que escriben Acrobat y Photoshop). jpeg-decoder ya las invierte: se deshace, para
    // no invertirlas dos veces.
    let mut px = px;
    if n == 4 && adobe(datos) {
        px.iter_mut().for_each(|v| *v = 255 - *v);
    }
    Some((w, h, n, px, red))
}

/// Si el JPEG trae el marcador APP14 de Adobe.
fn adobe(d: &[u8]) -> bool {
    let mut i = 2;
    while i + 4 < d.len() && d[i] == 0xFF {
        let m = d[i + 1];
        if m == 0xDA {
            break;
        }
        let largo = u16::from_be_bytes([d[i + 2], d[i + 3]]) as usize;
        if m == 0xEE && d.get(i + 4..i + 9) == Some(b"Adobe") {
            return true;
        }
        i += 2 + largo;
    }
    false
}

/// JPEG 2000 con el decodificador propio (`codecs::jpx`). Si la imagen es enorme, se decodifica a la resolución
/// más alta que cabe en el tope (descartando niveles de ondículas), no saltando muestras.
fn jpx(datos: &[u8], con_alfa: bool, reducir: u32) -> Option<Muestras> {
    use crate::codecs::jpx as j;
    let op = j::Opciones { reducir, max_pixeles: MAX_PIXELES, cancelar: None };
    match j::decodificar(datos, &op) {
        Ok(im) if im.w > 0 && im.h > 0 => {
            let espacio = match (im.n, &im.espacio) {
                (1, _) | (_, j::Espacio::Gris) => Espacio::Gris,
                (4, _) | (_, j::Espacio::Cmyk) => Espacio::Cmyk,
                _ => Espacio::Rgb,
            };
            Some(Muestras { w: im.w, h: im.h, n: im.n, bpc: 8, datos: im.datos, ocho: true, alfa: if con_alfa { im.alfa } else { None }, espacio_propio: Some(espacio), reduccion: im.reduccion })
        }
        _ => {
            #[cfg(feature = "hayro")]
            {
                return jpx_hayro(datos);
            }
            #[allow(unreachable_code)]
            None
        }
    }
}

#[cfg(feature = "hayro")]
fn jpx_hayro(datos: &[u8]) -> Option<Muestras> {
    let ajustes = hayro_jpeg2000::DecodeSettings::default();
    let img = hayro_jpeg2000::Image::new(datos, &ajustes).ok()?;
    let (w, h) = (img.width(), img.height());
    if w == 0 || h == 0 || w > MAX_LADO || h > MAX_LADO || w as u64 * h as u64 > 4 * MAX_PIXELES {
        return None;
    }
    let tiene_alfa = img.has_alpha();
    let espacio = match img.color_space() {
        hayro_jpeg2000::ColorSpace::Gray => Espacio::Gris,
        hayro_jpeg2000::ColorSpace::CMYK => Espacio::Cmyk,
        hayro_jpeg2000::ColorSpace::Icc { num_channels: 1, .. } | hayro_jpeg2000::ColorSpace::Unknown { num_channels: 1 } => Espacio::Gris,
        hayro_jpeg2000::ColorSpace::Icc { num_channels: 4, .. } | hayro_jpeg2000::ColorSpace::Unknown { num_channels: 4 } => Espacio::Cmyk,
        _ => Espacio::Rgb,
    };
    let nc = img.color_space().num_channels() as usize;
    let mut ctx = hayro_jpeg2000::DecoderContext::default();
    let dec = img.decode(&mut ctx).ok()?;
    let todo = dec.data_u8();
    let total = nc + tiene_alfa as usize;
    let np = w as usize * h as usize;
    if todo.len() < np * total {
        return None;
    }
    let (datos, alfa) = if tiene_alfa {
        let mut c = Vec::with_capacity(np * nc);
        let mut a = Vec::with_capacity(np);
        for px in todo.chunks_exact(total).take(np) {
            c.extend_from_slice(&px[..nc]);
            a.push(px[nc]);
        }
        (c, Some(a))
    } else {
        (todo, None)
    };
    Some(Muestras { w, h, n: nc, bpc: 8, datos, ocho: true, alfa, espacio_propio: Some(espacio), reduccion: 0 })
}

/// JBIG2 con el decodificador propio (`codecs::jbig2`); en el PDF el 0 es negro, así que se invierte.
fn jbig2(datos: &[u8], globales: Option<&[u8]>, tam: (u32, u32)) -> Option<(u32, u32, Vec<u8>)> {
    if let Some((m, _)) = crate::codecs::jbig2::decodificar_pdf_con(datos, globales, Some(tam)) {
        if m.w > 0 && m.h > 0 && m.w <= MAX_LADO && m.h <= MAX_LADO {
            let mut d = m.d;
            d.iter_mut().for_each(|b| *b = !*b);
            return Some((m.w, m.h, d));
        }
    }
    #[cfg(feature = "hayro")]
    {
        return jbig2_hayro(datos, globales);
    }
    #[allow(unreachable_code)]
    None
}

#[cfg(feature = "hayro")]
fn jbig2_hayro(datos: &[u8], globales: Option<&[u8]>) -> Option<(u32, u32, Vec<u8>)> {
    struct Salida {
        w: u32,
        fila: Vec<u8>,
        x: u32,
        datos: Vec<u8>,
    }
    impl Salida {
        fn poner(&mut self, negro: bool) {
            if self.x < self.w && !negro {
                // En el PDF, 0 es negro: se guardan los blancos como 1.
                self.fila[(self.x / 8) as usize] |= 0x80 >> (self.x % 8);
            }
            self.x += 1;
        }
    }
    impl hayro_jbig2::Decoder for Salida {
        fn push_pixel(&mut self, black: bool) {
            self.poner(black);
        }
        fn push_pixel_chunk(&mut self, black: bool, chunk_count: u32) {
            for _ in 0..chunk_count * 8 {
                self.poner(black);
            }
        }
        fn next_line(&mut self) {
            self.datos.extend_from_slice(&self.fila);
            self.fila.iter_mut().for_each(|b| *b = 0);
            self.x = 0;
        }
    }
    let ajustes = hayro_jbig2::DecodeSettings::default();
    let g = match globales {
        Some(g) => Some(hayro_jbig2::Globals::new(g, &ajustes).ok()?),
        None => None,
    };
    let pagina = hayro_jbig2::Page::new_embedded(datos, g.as_ref(), &ajustes).ok()?;
    let (w, h) = (pagina.width(), pagina.height());
    if w == 0 || h == 0 || w > MAX_LADO || h > MAX_LADO {
        return None;
    }
    let fila = (w as usize).div_ceil(8);
    let mut s = Salida { w, fila: vec![0; fila], x: 0, datos: Vec::with_capacity(fila * h as usize) };
    pagina.decode(&mut s).ok()?;
    s.datos.resize(fila * h as usize, 0xFF);
    Some((w, h, s.datos))
}

#[allow(clippy::too_many_arguments)]
fn ccitt(datos: &[u8], k: i64, col: u32, filas: u32, alineado: bool, fin_bloque: bool, fin_linea: bool, negro1: bool) -> Option<Vec<u8>> {
    use crate::codecs::ccitt;
    let p = ccitt::Parametros {
        k: k.clamp(-1, 1 << 20) as i32,
        columnas: col,
        filas,
        alineado,
        fin_de_linea: fin_linea,
        fin_de_bloque: fin_bloque,
        negro_es_1: negro1,
        max_filas: MAX_LADO,
    };
    let s = ccitt::decodificar(datos, &p);
    #[cfg(feature = "hayro")]
    if s.filas == 0 {
        return ccitt_hayro(datos, k, col, filas, alineado, fin_bloque, fin_linea, negro1);
    }
    (s.filas > 0).then_some(s.datos)
}

#[cfg(feature = "hayro")]
#[allow(clippy::too_many_arguments)]
fn ccitt_hayro(datos: &[u8], k: i64, col: u32, filas: u32, alineado: bool, fin_bloque: bool, fin_linea: bool, negro1: bool) -> Option<Vec<u8>> {
    struct Salida {
        col: u32,
        datos: Vec<u8>,
        negro1: bool,
        filas: u32,
    }
    impl hayro_ccitt::Decoder for Salida {
        fn push_row(&mut self, cambios: &[u32]) {
            let ancho = (self.col as usize).div_ceil(8);
            let base = self.datos.len();
            // Blanco = 1 en la salida (0 = negro, como pide el PDF con BlackIs1 = false).
            let (blanco, negro) = if self.negro1 { (0u8, 1u8) } else { (1u8, 0u8) };
            self.datos.resize(base + ancho, if blanco == 1 { 0xFF } else { 0 });
            let mut negro_desde: Option<u32> = None;
            let pintar = |a: u32, b: u32, d: &mut Vec<u8>| {
                for x in a..b.min(self.col) {
                    let byte = &mut d[base + (x / 8) as usize];
                    let bit = 0x80u8 >> (x % 8);
                    if negro == 1 {
                        *byte |= bit;
                    } else {
                        *byte &= !bit;
                    }
                }
            };
            for (i, &c) in cambios.iter().enumerate() {
                if i % 2 == 0 {
                    negro_desde = Some(c);
                } else if let Some(a) = negro_desde.take() {
                    pintar(a, c, &mut self.datos);
                }
            }
            if let Some(a) = negro_desde {
                pintar(a, self.col, &mut self.datos);
            }
            self.filas += 1;
        }
    }
    let modo = if k < 0 {
        hayro_ccitt::EncodingMode::Group4
    } else if k == 0 {
        hayro_ccitt::EncodingMode::Group3_1D
    } else {
        hayro_ccitt::EncodingMode::Group3_2D
    };
    let ajustes = hayro_ccitt::DecodeSettings {
        columns: col,
        rows: filas,
        end_of_block: fin_bloque,
        end_of_line: fin_linea,
        rows_are_byte_aligned: alineado,
        encoding: modo,
        strict: false,
    };
    let mut ctx = hayro_ccitt::DecoderContext::new(ajustes);
    let mut s = Salida { col, datos: Vec::new(), negro1, filas: 0 };
    let _ = hayro_ccitt::decode(datos, &mut s, &mut ctx);
    if s.filas == 0 {
        return None;
    }
    Some(s.datos)
}

/// Lee un componente de `bpc` bits.
#[inline]
fn muestra(fila: &[u8], i: usize, bpc: u32) -> u32 {
    match bpc {
        8 => fila.get(i).copied().unwrap_or(0) as u32,
        16 => {
            let a = fila.get(2 * i).copied().unwrap_or(0) as u32;
            let b = fila.get(2 * i + 1).copied().unwrap_or(0) as u32;
            (a << 8) | b
        }
        1 | 2 | 4 => {
            let bit = i * bpc as usize;
            let byte = fila.get(bit / 8).copied().unwrap_or(0) as u32;
            (byte >> (8 - bpc - (bit % 8) as u32)) & ((1 << bpc) - 1)
        }
        _ => {
            let bit = i * bpc as usize;
            let mut v = 0u32;
            for k in 0..bpc as usize {
                let b = bit + k;
                let byte = fila.get(b / 8).copied().unwrap_or(0) as u32;
                v = (v << 1) | ((byte >> (7 - b % 8)) & 1);
            }
            v
        }
    }
}

fn decode_de(doc: &Documento, d: &Dicc, n: usize) -> Option<Vec<[f32; 2]>> {
    let l = doc.get(d, b"Decode").or_else(|| doc.get(d, b"D"))?;
    let v: Vec<f32> = l.como_lista()?.iter().map(|x| doc.resolver(x).como_num().unwrap_or(0.0) as f32).collect();
    if v.len() < 2 * n {
        return None;
    }
    Some((0..n).map(|i| [v[2 * i], v[2 * i + 1]]).collect())
}

/// Decodifica una imagen a píxeles premultiplicados (o, si es esténcil, blanco con alfa).
pub fn decodificar(doc: &Documento, f: &Flujo, espacio: Option<&Espacio>, estencil: bool, av: &mut u32) -> Option<Pixmap> {
    decodificar_reducida(doc, f, espacio, estencil, av, 0).map(|x| x.0)
}

/// Igual, pero pudiendo salir 2^`reducir` veces más pequeña si el formato lo permite; devuelve la reducción hecha.
pub fn decodificar_reducida(doc: &Documento, f: &Flujo, espacio: Option<&Espacio>, estencil: bool, av: &mut u32, reducir: u32) -> Option<(Pixmap, u32)> {
    let d = &f.dicc;
    let m = leer_muestras(doc, f, estencil, av, reducir)?;
    let red = m.reduccion;
    let (w, h) = (m.w, m.h);
    if w == 0 || h == 0 {
        return None;
    }
    // Si es enorme, se salta: cada `paso` muestras en cada eje.
    let total = w as u64 * h as u64;
    let paso = if total > MAX_PIXELES { ((total as f64 / MAX_PIXELES as f64).sqrt().ceil() as u32).max(1) } else { 1 };
    let (wo, ho) = (w.div_ceil(paso), h.div_ceil(paso));
    let mut salida = vec![0u8; wo as usize * ho as usize * 4];

    if estencil {
        // 0 pinta, salvo que /Decode sea [1 0].
        let inv = decode_de(doc, d, 1).map(|v| v[0][0] > v[0][1]).unwrap_or(false);
        let fila = (w as usize).div_ceil(8);
        for y in 0..ho as usize {
            let fy = y * paso as usize;
            let s = m.datos.get(fy * fila..(fy * fila + fila).min(m.datos.len())).unwrap_or(&[]);
            for x in 0..wo as usize {
                let v = muestra(s, x * paso as usize, 1);
                let pinta = (v == 0) != inv;
                if pinta {
                    let o = (y * wo as usize + x) * 4;
                    salida[o..o + 4].copy_from_slice(&[255, 255, 255, 255]);
                }
            }
        }
        return Some((Pixmap::from_vec(salida, IntSize::from_wh(wo, ho)?)?, red));
    }

    let propio;
    let esp: &Espacio = match (espacio, &m.espacio_propio) {
        (Some(e), _) => e,
        (None, Some(e)) => e,
        (None, None) => {
            propio = match if m.ocho { m.n } else { 1 } {
                4 => Espacio::Cmyk,
                3 => Espacio::Rgb,
                _ => Espacio::Gris,
            };
            &propio
        }
    };
    let n = if m.ocho { m.n.max(1) } else { esp.componentes().max(1) };
    let bpc = if m.ocho { 8 } else { m.bpc };
    let maxv = ((1u64 << bpc) - 1) as f32;
    // En JPX, el /Decode no se aplica (salvo con Indexed): las muestras ya son colores.
    let mut decode = if m.ocho && !matches!(esp, Espacio::Indexado { .. }) && m.espacio_propio.is_some() {
        esp.decode_defecto(8)
    } else {
        decode_de(doc, d, n).unwrap_or_else(|| esp.decode_defecto(bpc))
    };
    decode.resize(n, [0.0, 1.0]);
    let fila = (w as usize * n * bpc as usize).div_ceil(8);
    let datos = &m.datos;

    // Máscara de color (/Mask [min max ...]), en muestras crudas.
    let clave: Option<Vec<[u32; 2]>> = doc.get(d, b"Mask").and_then(|o| {
        let l = o.como_lista()?;
        let v: Vec<u32> = l.iter().map(|x| doc.resolver(x).como_entero().unwrap_or(0).max(0) as u32).collect();
        (v.len() >= 2 * n).then(|| (0..n).map(|i| [v[2 * i], v[2 * i + 1]]).collect())
    });

    let tabla = if n == 1 { esp.tabla_de_uno(decode[0], bpc.min(8)) } else { None };
    let mut cache: std::collections::HashMap<u64, [u8; 3]> = std::collections::HashMap::new();
    let rapido = bpc == 8 && decode.iter().all(|r| r[0] == 0.0 && r[1] == 1.0);
    let mut valores = vec![0f32; n];
    let mut crudos = vec![0u32; n];
    for y in 0..ho as usize {
        let fy = y * paso as usize;
        let ini = fy * fila;
        let s: &[u8] = if ini < datos.len() { &datos[ini..(ini + fila).min(datos.len())] } else { &[] };
        for x in 0..wo as usize {
            let fx = x * paso as usize;
            let o = (y * wo as usize + x) * 4;
            for k in 0..n {
                crudos[k] = muestra(s, fx * n + k, bpc);
            }
            if let Some(cl) = &clave {
                if crudos.iter().zip(cl).all(|(v, r)| *v >= r[0] && *v <= r[1]) {
                    continue; // transparente
                }
            }
            let rgb: [u8; 3] = if let Some(t) = &tabla {
                let v = if bpc == 16 { crudos[0] >> 8 } else { crudos[0] };
                t.get(v as usize).copied().unwrap_or([0; 3])
            } else if rapido && matches!(esp, Espacio::Rgb) {
                [crudos[0] as u8, crudos[1] as u8, crudos[2] as u8]
            } else if rapido && matches!(esp, Espacio::Cmyk) {
                let c = super::color::cmyk(crudos[0] as f32 / 255.0, crudos[1] as f32 / 255.0, crudos[2] as f32 / 255.0, crudos[3] as f32 / 255.0);
                [a8(c[0]), a8(c[1]), a8(c[2])]
            } else {
                let mut llave = 0u64;
                for &c in &crudos {
                    llave = llave.wrapping_mul(65599).wrapping_add(c as u64);
                }
                let usar_cache = matches!(esp, Espacio::Tinte { .. } | Espacio::Lab { .. } | Espacio::Icc { .. });
                if let Some(c) = usar_cache.then(|| cache.get(&llave)).flatten() {
                    *c
                } else {
                    for k in 0..n {
                        valores[k] = decode[k][0] + crudos[k] as f32 * (decode[k][1] - decode[k][0]) / maxv;
                    }
                    let c = esp.a_rgb(&valores).unwrap_or([1.0; 3]);
                    let c = [a8(c[0]), a8(c[1]), a8(c[2])];
                    if usar_cache && cache.len() < 65536 {
                        cache.insert(llave, c);
                    }
                    c
                }
            };
            salida[o] = rgb[0];
            salida[o + 1] = rgb[1];
            salida[o + 2] = rgb[2];
            salida[o + 3] = 255;
        }
    }

    // Alfa: /SMask (o el que trae el JPX), o /Mask como esténcil.
    let mut alfa: Option<(Vec<u8>, u32, u32)> = m.alfa.as_ref().map(|a| (a.clone(), w, h));
    if let Some(sm) = doc.get(d, b"SMask").and_then(|o| o.como_flujo().cloned()) {
        if let Some(p) = decodificar(doc, &sm, Some(&Espacio::Gris), false, av) {
            let mut a: Vec<u8> = p.pixels().iter().map(|c| c.red()).collect();
            // /Matte: la imagen viene premezclada con ese color; aquí se ignora (el resultado se aclara un poco).
            if let Some(dec) = decode_de(doc, &sm.dicc, 1) {
                if dec[0][0] > dec[0][1] {
                    a.iter_mut().for_each(|v| *v = 255 - *v);
                }
            }
            alfa = Some((a, p.width(), p.height()));
        }
    } else if let Some(mk) = doc.get(d, b"Mask").and_then(|o| o.como_flujo().cloned()) {
        if let Some(p) = decodificar(doc, &mk, None, true, av) {
            alfa = Some((p.pixels().iter().map(|c| c.alpha()).collect(), p.width(), p.height()));
        }
    }
    if let Some((a, aw, ah)) = alfa {
        let (aw, ah) = (aw.max(1) as usize, ah.max(1) as usize);
        for y in 0..ho as usize {
            let ay = (y * ah / ho as usize).min(ah - 1);
            for x in 0..wo as usize {
                let ax = (x * aw / wo as usize).min(aw - 1);
                let v = a.get(ay * aw + ax).copied().unwrap_or(255);
                let o = (y * wo as usize + x) * 4;
                salida[o + 3] = ((salida[o + 3] as u32 * v as u32 + 127) / 255) as u8;
            }
        }
    }
    // Premultiplicar.
    for px in salida.chunks_exact_mut(4) {
        let a = px[3] as u32;
        if a < 255 {
            px[0] = ((px[0] as u32 * a + 127) / 255) as u8;
            px[1] = ((px[1] as u32 * a + 127) / 255) as u8;
            px[2] = ((px[2] as u32 * a + 127) / 255) as u8;
        }
    }
    Some((Pixmap::from_vec(salida, IntSize::from_wh(wo, ho)?)?, red))
}
