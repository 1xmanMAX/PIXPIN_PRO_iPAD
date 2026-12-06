//! **JBIG2** (`JBIG2Decode`, ISO 32000-1 7.4.7), propio, escrito desde ITU-T T.88 (02/2000) | ISO/IEC 14492:
//! segmentos (7.2), regiones genéricas aritméticas y MMR, de refinamiento, diccionarios de símbolos y regiones de
//! texto (aritméticos y Huffman, con agregación), diccionarios de patrones y medios tonos, tablas propias (anexo B),
//! franjas y la composición de la página (8.2). Sirve el modo incrustado del PDF (segmentos sueltos, con los globales
//! delante) y los archivos JBIG2 completos (secuenciales y de acceso aleatorio).
//!
//! Tolerante: un segmento que no se entiende o está roto se salta y la página se queda con lo demás.

pub mod generico;
pub mod huffman;
pub mod mapa;
pub mod medios;
pub mod simbolos;

use generico::{contextos_genericos, contextos_refinamiento, Generica, Refinamiento};
use huffman::{Bits, Tabla};
use mapa::{Mapa, Op};
use simbolos::{ContextosMapas, Diccionario, Enteros, Fuente, TablasDic, TablasTexto, Texto};
use std::collections::HashMap;
use std::sync::Arc;

use crate::codecs::mq::{EnteroId, Mq};

#[derive(Clone, Debug)]
struct Segmento {
    numero: u32,
    tipo: u8,
    refs: Vec<u32>,
    pagina: u32,
    datos: std::ops::Range<usize>,
    /// De qué búfer (0: globales, 1: la imagen, 2: un archivo entero).
    fuente: u8,
    /// Región genérica inmediata con el largo sin dar (0xFFFFFFFF): acaba en la marca y las filas de verdad.
    desconocido: bool,
}

fn u32be(d: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(d.get(i..i + 4)?.try_into().ok()?))
}

/// Lee las cabeceras de segmento (7.2) desde `i`. Con `datos_detras` (organización de acceso aleatorio) los datos no
/// van tras cada cabecera sino todos al final, en el mismo orden.
fn cabeceras(d: &[u8], mut i: usize, fuente: u8, datos_detras: bool) -> Vec<Segmento> {
    let mut v = Vec::new();
    while i + 11 <= d.len() && v.len() < 1 << 16 {
        let Some(numero) = u32be(d, i) else { break };
        let flags = d[i + 4];
        let tipo = flags & 63;
        let pag4 = flags & 0x40 != 0;
        let mut j = i + 5;
        let r = d[j];
        let cuenta = if r >> 5 == 7 {
            let Some(c) = u32be(d, j) else { break };
            let c = c & 0x1FFF_FFFF;
            j += 4 + ((c as usize + 1).div_ceil(8));
            c
        } else {
            j += 1;
            (r >> 5) as u32
        };
        if cuenta > 1 << 16 {
            break;
        }
        let tam_ref = if numero <= 256 {
            1
        } else if numero <= 65536 {
            2
        } else {
            4
        };
        let mut refs = Vec::with_capacity(cuenta as usize);
        for _ in 0..cuenta {
            let Some(b) = d.get(j..j + tam_ref) else { break };
            refs.push(b.iter().fold(0u32, |a, &x| (a << 8) | x as u32));
            j += tam_ref;
        }
        let pagina = if pag4 {
            let p = u32be(d, j).unwrap_or(0);
            j += 4;
            p
        } else {
            let p = *d.get(j).unwrap_or(&0) as u32;
            j += 1;
            p
        };
        let Some(largo) = u32be(d, j) else { break };
        j += 4;
        let ini = j;
        let fin = if largo == 0xFFFF_FFFF {
            // 7.2.7: solo en una región genérica inmediata; el final se busca (FF AC o 00 00 + 4 bytes de filas).
            if tipo != 38 && tipo != 39 {
                break;
            }
            largo_desconocido(d, ini).unwrap_or(d.len())
        } else {
            ini.saturating_add(largo as usize)
        };
        if datos_detras {
            v.push(Segmento { numero, tipo, refs, pagina, datos: 0..(fin - ini).min(d.len()), fuente, desconocido: largo == 0xFFFF_FFFF });
            i = j;
            if tipo == 51 {
                break;
            }
        } else {
            v.push(Segmento { numero, tipo, refs, pagina, datos: ini.min(d.len())..fin.min(d.len()), fuente, desconocido: largo == 0xFFFF_FFFF });
            i = fin;
            if tipo == 51 {
                break;
            }
        }
    }
    if datos_detras {
        // Los datos de cada segmento, uno tras otro, a partir del final de las cabeceras.
        let mut p = i;
        for s in &mut v {
            let n = s.datos.end;
            s.datos = p.min(d.len())..(p + n).min(d.len());
            p += n;
        }
    }
    v
}

fn largo_desconocido(d: &[u8], ini: usize) -> Option<usize> {
    let mmr = d.get(ini + 17)? & 1 != 0;
    let marca: [u8; 2] = if mmr { [0, 0] } else { [0xFF, 0xAC] };
    let mut k = ini + 18;
    while k + 6 <= d.len() {
        if d[k] == marca[0] && d[k + 1] == marca[1] {
            return Some(k + 6);
        }
        k += 1;
    }
    None
}

/// Lo que deja cada segmento para los que lo citan.
enum Hecho {
    Simbolos(Arc<Vec<Arc<Mapa>>>, Option<ContextosMapas>),
    Patrones(Arc<Vec<Mapa>>),
    Tabla(Arc<Tabla>),
    /// Región intermedia (su búfer auxiliar), con su posición y operador.
    Region(Mapa, i64, i64),
}

struct Info {
    w: u32,
    h: u32,
    x: i64,
    y: i64,
    op: Op,
}

fn info_region(d: &[u8]) -> Option<Info> {
    Some(Info { w: u32be(d, 0)?, h: u32be(d, 4)?, x: u32be(d, 8)? as i32 as i64, y: u32be(d, 12)? as i32 as i64, op: Op::de(*d.get(16)? & 7) })
}

fn at(d: &[u8], n: usize) -> Option<Vec<(i8, i8)>> {
    let b = d.get(..2 * n)?;
    Some(b.chunks_exact(2).map(|c| (c[0] as i8, c[1] as i8)).collect())
}

struct Pagina {
    m: Mapa,
    defecto: bool,
    alto_desconocido: bool,
    fin_franja: u32,
}

/// El resultado: el mapa de la primera página (1 = negro).
pub struct Decodificador<'a> {
    bufs: [&'a [u8]; 3],
    hechos: HashMap<u32, Hecho>,
    pagina: Option<Pagina>,
    pub errores: u32,
    /// Tope de píxeles de cualquier región o diccionario (la página por dos, como mucho): contra archivos malos
    /// que declaran regiones enormes fuera de la página.
    tope: u64,
}

/// Tope de píxeles mientras no se sepa el tamaño de la página (los diccionarios de los globales, por ejemplo).
const TOPE_SIN_PAGINA: u64 = 1 << 24;

/// Decodifica el JBIG2 incrustado de un PDF (`datos` y, si hay, `/JBIG2Globals`). `None` si no hay página.
pub fn decodificar_pdf(datos: &[u8], globales: Option<&[u8]>) -> Option<(Mapa, u32)> {
    decodificar_pdf_con(datos, globales, None)
}

/// Lo mismo, sabiendo el tamaño de la imagen (`/Width`, `/Height`): acota todo lo que se decodifica a eso.
pub fn decodificar_pdf_con(datos: &[u8], globales: Option<&[u8]>, tam: Option<(u32, u32)>) -> Option<(Mapa, u32)> {
    let tope = match tam {
        Some((w, h)) if w > 0 && h > 0 => (w as u64 * h as u64 * 2 + (1 << 20)).min(mapa::MAX_BITS),
        _ => TOPE_SIN_PAGINA,
    };
    let mut d = Decodificador { bufs: [globales.unwrap_or(&[]), datos, &[]], hechos: HashMap::new(), pagina: None, errores: 0, tope };
    let mut segs = Vec::new();
    if let Some(g) = globales {
        segs.extend(cabeceras(g, 0, 0, false));
    }
    segs.extend(cabeceras(datos, 0, 1, false));
    d.procesar(&segs);
    let e = d.errores;
    d.pagina.map(|p| (p.m, e))
}

/// Un archivo JBIG2 entero (anexo D): la primera página.
pub fn decodificar_archivo(datos: &[u8]) -> Option<(Mapa, u32)> {
    decodificar_archivo_pagina(datos, 1)
}

/// La página `n` (desde 1) de un archivo JBIG2 entero.
pub fn decodificar_archivo_pagina(datos: &[u8], n: u32) -> Option<(Mapa, u32)> {
    const ID: [u8; 8] = [0x97, 0x4A, 0x42, 0x32, 0x0D, 0x0A, 0x1A, 0x0A];
    if datos.get(..8)? != ID {
        return None;
    }
    let flags = *datos.get(8)?;
    let mut i = 9;
    if flags & 2 == 0 {
        i += 4;
    }
    let secuencial = flags & 1 != 0;
    let segs: Vec<Segmento> = cabeceras(datos, i, 2, !secuencial).into_iter().filter(|s| s.pagina == 0 || s.pagina == n).collect();
    let mut d = Decodificador { bufs: [&[], &[], datos], hechos: HashMap::new(), pagina: None, errores: 0, tope: TOPE_SIN_PAGINA };
    d.procesar(&segs);
    let e = d.errores;
    d.pagina.map(|p| (p.m, e))
}

impl<'a> Decodificador<'a> {
    fn procesar(&mut self, segs: &[Segmento]) {
        let mut pagina_actual: Option<u32> = None;
        for s in segs {
            // Solo la primera página (en un PDF, la de la imagen); los segmentos sin página valen para todas.
            if s.pagina != 0 {
                match pagina_actual {
                    None if s.tipo == 48 => pagina_actual = Some(s.pagina),
                    Some(p) if p != s.pagina => continue,
                    _ => {}
                }
            }
            if self.segmento(s).is_none() {
                self.errores += 1;
            }
            if s.tipo == 49 && pagina_actual == Some(s.pagina) {
                break;
            }
        }
        if let Some(p) = &mut self.pagina {
            if p.alto_desconocido && p.fin_franja > 0 && p.fin_franja < p.m.h {
                let fila = p.m.fila;
                p.m.d.truncate(fila * p.fin_franja as usize);
                p.m.h = p.fin_franja;
            }
        }
    }

    fn datos(&self, s: &Segmento) -> &'a [u8] {
        let b = self.bufs[s.fuente as usize];
        b.get(s.datos.clone()).unwrap_or(&[])
    }

    /// Las tablas de los segmentos citados, en orden.
    fn tablas_citadas(&self, s: &Segmento) -> Vec<Arc<Tabla>> {
        s.refs.iter().filter_map(|r| if let Some(Hecho::Tabla(t)) = self.hechos.get(r) { Some(t.clone()) } else { None }).collect()
    }

    fn simbolos_citados(&self, s: &Segmento) -> (Vec<Arc<Mapa>>, Option<ContextosMapas>) {
        let mut v = Vec::new();
        let mut ctx = None;
        for r in &s.refs {
            if let Some(Hecho::Simbolos(m, c)) = self.hechos.get(r) {
                v.extend(m.iter().cloned());
                ctx = c.clone();
            }
        }
        (v, ctx)
    }

    fn componer(&mut self, m: &Mapa, x: i64, y: i64, op: Op) {
        let Some(p) = &mut self.pagina else { return };
        if p.alto_desconocido && y + m.h as i64 > p.m.h as i64 {
            let nuevo = (y + m.h as i64).clamp(0, 1 << 20) as u32;
            if (p.m.w as u64) * (nuevo as u64) <= mapa::MAX_BITS {
                let fila = p.m.fila;
                p.m.d.resize(fila * nuevo as usize, if p.defecto { 0xFF } else { 0 });
                p.m.h = nuevo;
            }
        }
        p.m.combinar(m, x, y, op);
    }

    fn segmento(&mut self, s: &Segmento) -> Option<()> {
        let d = self.datos(s);
        match s.tipo {
            48 => {
                // Información de página (7.4.8).
                let w = u32be(d, 0)?;
                let h = u32be(d, 4)?;
                let flags = *d.get(16)?;
                let franjas = u16::from_be_bytes([*d.get(17)?, *d.get(18)?]);
                let defecto = flags & 4 != 0;
                let desconocido = h == 0xFFFF_FFFF;
                let alto = if desconocido { (franjas & 0x7FFF) as u32 } else { h };
                if w == 0 || w > 1 << 20 {
                    return None;
                }
                let alto = if (w as u64) * (alto as u64) > mapa::MAX_BITS { (mapa::MAX_BITS / w as u64) as u32 } else { alto };
                if self.pagina.is_none() {
                    self.tope = (w as u64 * alto.max(1) as u64 * 2 + (1 << 20)).min(mapa::MAX_BITS);
                    self.pagina = Some(Pagina { m: Mapa::nuevo(w, alto, defecto)?, defecto, alto_desconocido: desconocido, fin_franja: 0 });
                }
            }
            50 => {
                let fin = u32be(d, 0)?;
                if let Some(p) = &mut self.pagina {
                    p.fin_franja = p.fin_franja.max(fin.saturating_add(1));
                    if p.alto_desconocido && p.fin_franja > p.m.h && (p.m.w as u64) * (p.fin_franja as u64) <= mapa::MAX_BITS {
                        let fila = p.m.fila;
                        p.m.d.resize(fila * p.fin_franja as usize, if p.defecto { 0xFF } else { 0 });
                        p.m.h = p.fin_franja;
                    }
                }
            }
            49 | 51 | 52 | 62 => {}
            53 => {
                let t = Tabla::de_segmento(d)?;
                self.hechos.insert(s.numero, Hecho::Tabla(Arc::new(t)));
            }
            0 => self.dic_simbolos(s, d)?,
            4 | 6 | 7 => self.texto(s, d)?,
            16 => {
                let f = *d.first()?;
                let pw = *d.get(1)? as u32;
                let ph = *d.get(2)? as u32;
                let gmax = u32be(d, 3)?;
                if (gmax as u64 + 1) * pw as u64 * ph as u64 > self.tope {
                    return None;
                }
                let pats = medios::patrones(f & 1 != 0, (f >> 1) & 3, pw, ph, gmax, d.get(7..)?)?;
                self.hechos.insert(s.numero, Hecho::Patrones(Arc::new(pats)));
            }
            20 | 22 | 23 => {
                let inf = info_region(d)?;
        if inf.w as u64 * inf.h as u64 > self.tope {
            return None;
        }
                let f = *d.get(17)?;
                let gw = u32be(d, 18)?;
                let gh = u32be(d, 22)?;
                if gw as u64 * gh as u64 > self.tope {
                    return None;
                }
                let gx = u32be(d, 26)? as i32 as i64;
                let gy = u32be(d, 30)? as i32 as i64;
                let rx = u16::from_be_bytes([*d.get(34)?, *d.get(35)?]) as i64;
                let ry = u16::from_be_bytes([*d.get(36)?, *d.get(37)?]) as i64;
                let pats = s.refs.iter().find_map(|r| if let Some(Hecho::Patrones(p)) = self.hechos.get(r) { Some(p.clone()) } else { None })?;
                let p = medios::MediosTonos {
                    w: inf.w,
                    h: inf.h,
                    mmr: f & 1 != 0,
                    plantilla: (f >> 1) & 3,
                    saltar: f & 8 != 0,
                    op: Op::de((f >> 4) & 7),
                    defecto: f & 0x80 != 0,
                    gw,
                    gh,
                    gx,
                    gy,
                    rx,
                    ry,
                };
                let m = medios::medios_tonos(&p, &pats, d.get(38..)?)?;
                self.region(s, m, &inf);
            }
            36 | 38 | 39 => {
                let inf = info_region(d)?;
        if inf.w as u64 * inf.h as u64 > self.tope {
            return None;
        }
                let f = *d.get(17)?;
                let mmr = f & 1 != 0;
                let plantilla = (f >> 1) & 3;
                let tpgd = f & 8 != 0;
                let mut h = inf.h;
                // Largo desconocido: las filas de verdad, en los últimos 4 bytes.
                let mut datos = d;
                if s.desconocido && d.len() >= 24 {
                    let n = d.len();
                    let filas = u32be(d, n - 4)?;
                    if filas <= h {
                        h = filas;
                    }
                    datos = &d[..n - 6];
                }
                let m = if mmr {
                    generico::mmr(datos.get(18..)?, inf.w, h)?.0
                } else {
                    let n_at = if plantilla == 0 { 4 } else { 1 };
                    let a = at(datos.get(18..)?, n_at)?;
                    let mut ats = [(0i8, 0i8); 4];
                    ats[..n_at].copy_from_slice(&a);
                    let g = Generica { w: inf.w, h, plantilla, tpgd, at: ats };
                    let mut cx = vec![0u8; contextos_genericos(plantilla)];
                    let mut mq = Mq::nuevo(datos.get(18 + 2 * n_at..)?);
                    generico::generica(&mut mq, &g, &mut cx, None)?
                };
                let m = if h < inf.h {
                    let mut c = Mapa::nuevo(inf.w, inf.h, false)?;
                    c.combinar(&m, 0, 0, Op::Reemplazar);
                    c
                } else {
                    m
                };
                self.region(s, m, &inf);
            }
            40 | 42 | 43 => {
                let inf = info_region(d)?;
        if inf.w as u64 * inf.h as u64 > self.tope {
            return None;
        }
                let f = *d.get(17)?;
                let plantilla = f & 1;
                let tpgr = f & 2 != 0;
                let (rat, resto) = if plantilla == 0 {
                    let a = at(d.get(18..)?, 2)?;
                    ([a[0], a[1]], 22)
                } else {
                    ([(0, 0); 2], 18)
                };
                // 7.4.7.4: la referencia es la región intermedia citada, o la página bajo la región.
                let citada = s.refs.iter().find(|r| matches!(self.hechos.get(r), Some(Hecho::Region(..)))).copied();
                let mut sitio = (inf.x, inf.y);
                let refe = match citada {
                    Some(r) => match self.hechos.remove(&r) {
                        Some(Hecho::Region(m, x, y)) => {
                            sitio = (x, y);
                            m
                        }
                        _ => return None,
                    },
                    None => {
                        let p = self.pagina.as_ref()?;
                        let mut c = Mapa::nuevo(inf.w, inf.h, false)?;
                        // Copia de la página la zona de la región.
                        for y in 0..inf.h {
                            for x in 0..inf.w {
                                if p.m.px(inf.x + x as i64, inf.y + y as i64) == 1 {
                                    c.poner(x, y, 1);
                                }
                            }
                        }
                        c
                    }
                };
                let r = Refinamiento { w: inf.w, h: inf.h, plantilla, dx: 0, dy: 0, tpgr, at: rat };
                let mut cx = vec![0u8; contextos_refinamiento(plantilla)];
                let mut mq = Mq::nuevo(d.get(resto..)?);
                let m = generico::refinamiento(&mut mq, &r, &refe, &mut cx)?;
                if s.tipo == 40 {
                    self.hechos.insert(s.numero, Hecho::Region(m, inf.x, inf.y));
                } else if citada.is_none() {
                    // Sustituye esa parte de la página.
                    self.componer(&m, inf.x, inf.y, Op::Reemplazar);
                } else {
                    self.componer(&m, sitio.0, sitio.1, inf.op);
                }
            }
            _ => {}
        }
        Some(())
    }

    /// Una región directa: a la página (inmediata) o a su búfer auxiliar (intermedia).
    fn region(&mut self, s: &Segmento, m: Mapa, inf: &Info) {
        if s.tipo & 2 != 0 {
            self.componer(&m, inf.x, inf.y, inf.op);
        } else {
            self.hechos.insert(s.numero, Hecho::Region(m, inf.x, inf.y));
        }
    }

    fn dic_simbolos(&mut self, s: &Segmento, d: &'a [u8]) -> Option<()> {
        let fl = u16::from_be_bytes([*d.first()?, *d.get(1)?]);
        let huff = fl & 1 != 0;
        let refagg = fl & 2 != 0;
        let plantilla = ((fl >> 10) & 3) as u8;
        let rplantilla = ((fl >> 12) & 1) as u8;
        let usa_ctx = fl & 0x100 != 0;
        let guarda_ctx = fl & 0x200 != 0;
        let mut i = 2;
        let mut ats = [(0i8, 0i8); 4];
        if !huff {
            let n = if plantilla == 0 { 4 } else { 1 };
            let a = at(d.get(i..)?, n)?;
            ats[..n].copy_from_slice(&a);
            i += 2 * n;
        }
        let mut rat = [(0i8, 0i8); 2];
        if refagg && rplantilla == 0 {
            let a = at(d.get(i..)?, 2)?;
            rat = [a[0], a[1]];
            i += 4;
        }
        let exportados = u32be(d, i)?;
        let nuevos = u32be(d, i + 4)?;
        i += 8;
        let (entrada, ctx_previo) = self.simbolos_citados(s);
        // Tablas (7.4.2.1.6): las propias, en el orden DH, DW, BMSIZE, AGGINST.
        let propias = self.tablas_citadas(s);
        let mut k = 0;
        let mut sig = || -> Option<Arc<Tabla>> {
            let t = propias.get(k).cloned();
            k += 1;
            t
        };
        let est = |n: usize| Tabla::estandar(n).map(|t| Arc::new(t.clone()));
        let tablas = if huff {
            let dh = match (fl >> 2) & 3 {
                0 => est(4)?,
                1 => est(5)?,
                _ => sig()?,
            };
            let dw = match (fl >> 4) & 3 {
                0 => est(2)?,
                1 => est(3)?,
                _ => sig()?,
            };
            let bm = if fl & 0x40 != 0 { sig()? } else { est(1)? };
            let ag = if fl & 0x80 != 0 { sig()? } else { est(1)? };
            Some((dh, dw, bm, ag))
        } else {
            None
        };
        let td = tablas.as_ref().map(|(a, b, c, e)| TablasDic { dh: a, dw: b, bmsize: c, agginst: e });
        let p = Diccionario { huff, refagg, nuevos, exportados, plantilla, at: ats, rplantilla, rat, tope: self.tope };
        let mut ctx = match (usa_ctx, ctx_previo) {
            (true, Some(c)) => c,
            _ => ContextosMapas { gb: vec![0; contextos_genericos(plantilla)], gr: vec![0; contextos_refinamiento(rplantilla)] },
        };
        if ctx.gb.len() < contextos_genericos(plantilla) {
            ctx.gb.resize(contextos_genericos(plantilla), 0);
        }
        if ctx.gr.len() < contextos_refinamiento(rplantilla) {
            ctx.gr.resize(contextos_refinamiento(rplantilla), 0);
        }
        let exp = simbolos::diccionario(&p, &entrada, d.get(i..)?, td.as_ref(), &mut ctx)?;
        self.hechos.insert(s.numero, Hecho::Simbolos(Arc::new(exp), guarda_ctx.then_some(ctx)));
        Some(())
    }

    fn texto(&mut self, s: &Segmento, d: &'a [u8]) -> Option<()> {
        let inf = info_region(d)?;
        if inf.w as u64 * inf.h as u64 > self.tope {
            return None;
        }
        let mut i = 17;
        let fl = u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]);
        i += 2;
        let huff = fl & 1 != 0;
        let refinar = fl & 2 != 0;
        let log_tiras = (fl >> 2) & 3;
        let esquina = ((fl >> 4) & 3) as u8;
        let transpuesto = fl & 0x40 != 0;
        let op = Op::de(((fl >> 7) & 3) as u8);
        let defecto = fl & 0x200 != 0;
        let dso = ((fl >> 10) & 0x1F) as i64;
        let dsoffset = if dso >= 16 { dso - 32 } else { dso };
        let rplantilla = ((fl >> 15) & 1) as u8;
        let hfl = if huff {
            let v = u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]);
            i += 2;
            v
        } else {
            0
        };
        let mut rat = [(0i8, 0i8); 2];
        if refinar && rplantilla == 0 {
            let a = at(d.get(i..)?, 2)?;
            rat = [a[0], a[1]];
            i += 4;
        }
        let instancias = u32be(d, i)?;
        i += 4;
        let (simbolos, _) = self.simbolos_citados(s);
        let n = simbolos.len();
        let t = Texto {
            huff,
            refinar,
            w: inf.w,
            h: inf.h,
            instancias,
            tiras: 1 << log_tiras,
            largo_id: simbolos::log2_techo(n as u64),
            defecto,
            op,
            transpuesto,
            esquina,
            dsoffset,
            rplantilla,
            rat,
        };
        let mut gr = vec![0u8; contextos_refinamiento(rplantilla)];
        let m = if !huff {
            let mut mq = Mq::nuevo(d.get(i..)?);
            let mut ent = Enteros::default();
            let mut iaid = EnteroId::nuevo(t.largo_id);
            let mut f = Fuente::Arit { mq: &mut mq, ent: &mut ent, iaid: &mut iaid, gr: &mut gr };
            simbolos::region_de_texto(&t, &simbolos, &mut f)?
        } else {
            // 7.4.3.1.6: tablas propias en el orden FS, DS, DT, RDW, RDH, RDX, RDY, RSIZE.
            let propias = self.tablas_citadas(s);
            let mut k = 0;
            let mut sig = || -> Option<Arc<Tabla>> {
                let t = propias.get(k).cloned();
                k += 1;
                t
            };
            let est = |n: usize| Tabla::estandar(n).map(|t| Arc::new(t.clone()));
            let fs = match hfl & 3 {
                0 => est(6)?,
                1 => est(7)?,
                _ => sig()?,
            };
            let ds = match (hfl >> 2) & 3 {
                0 => est(8)?,
                1 => est(9)?,
                2 => est(10)?,
                _ => sig()?,
            };
            let dt = match (hfl >> 4) & 3 {
                0 => est(11)?,
                1 => est(12)?,
                2 => est(13)?,
                _ => sig()?,
            };
            let mut r = |sh: u16| -> Option<Arc<Tabla>> {
                match (hfl >> sh) & 3 {
                    0 => est(14),
                    1 => est(15),
                    _ => sig(),
                }
            };
            let rdw = r(6)?;
            let rdh = r(8)?;
            let rdx = r(10)?;
            let rdy = r(12)?;
            let rsize = if hfl & 0x4000 != 0 { sig()? } else { est(1)? };
            let mut b = Bits::nuevo(d.get(i..)?);
            let ids = simbolos::tabla_de_ids(&mut b, n)?;
            let tt = TablasTexto { fs: &fs, ds: &ds, dt: &dt, rdw: &rdw, rdh: &rdh, rdx: &rdx, rdy: &rdy, rsize: &rsize, ids: &ids };
            let mut f = Fuente::Huff { b: &mut b, t: &tt, gr: &mut gr };
            simbolos::region_de_texto(&t, &simbolos, &mut f)?
        };
        self.region(s, m, &inf);
        Some(())
    }
}
