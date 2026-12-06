//! **La búsqueda**: el texto de todas las páginas se saca una vez (en paralelo, con los hilos que diga quien llama) y
//! se guarda en un **índice por documento** en el disco, con la huella del archivo; la segunda vez (y las búsquedas
//! siguientes) no se vuelve a leer ninguna página.
//!
//! Se busca **sin mayúsculas ni tildes** (ver [plegar](crate::texto::codificaciones::plegar)), con las palabras
//! partidas por un guion al final del renglón ya unidas, y cada acierto da su página y los rectángulos de lo que hay
//! que resaltar (uno por renglón que toque, en fracciones de lo que se ve de la hoja).

use crate::documento::Documento;
use crate::error::{Error, Resultado};
use crate::texto::codificaciones::plegar;
use crate::texto::{Linea, Palabra, TextoDePagina};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::Arc;

const MAGIA: &[u8; 8] = b"PXPDFIX1";
const VERSION: u32 = 2;

#[derive(Clone, Debug)]
struct LineaIx {
    desde: u32,
    hasta: u32,
    caja: [f32; 4],
    tam: f32,
    negrita: bool,
    guion: bool,
    bloque: u32,
}

/// Una palabra: dónde está su texto en `letras` y su caja (en 16 bits: ver [a_u16]). Dieciséis bytes por palabra,
/// para que un documento de un millón de palabras quepa en un teléfono.
#[derive(Clone, Debug)]
struct PalabraIx {
    ini: u32,
    fin: u32,
    caja: [u16; 4],
}

/// Una página en el índice: sus palabras y renglones (cajas en fracciones de la vista) y su texto plegado.
#[derive(Clone, Debug, Default)]
pub struct PaginaIx {
    ancho: f32,
    alto: f32,
    /// El texto de todas las palabras, seguido.
    letras: String,
    palabras: Vec<PalabraIx>,
    lineas: Vec<LineaIx>,
    plegado: String,
    /// Por cada palabra: dónde empieza su texto plegado en `plegado` y cuánto mide.
    sitios: Vec<(u32, u32)>,
}

pub struct Indice {
    paginas: Vec<Option<PaginaIx>>,
    pub desde_disco: bool,
}

/// Un acierto: la página (desde 0), el renglón donde empieza y las cajas que resaltar (fracciones de la vista).
#[derive(Clone, Debug)]
pub struct Acierto {
    pub pagina: usize,
    pub renglon: String,
    pub cajas: Vec<[f32; 4]>,
}

/// Una coordenada en fracción de la hoja, ya con la precisión del disco (así el índice en memoria y el guardado dan
/// exactamente lo mismo).
fn f(x: f64, d: f64) -> f32 {
    if d > 0.0 {
        de_u16(a_u16((x / d) as f32))
    } else {
        0.0
    }
}

impl PaginaIx {
    fn de(t: &TextoDePagina) -> PaginaIx {
        let (w, h) = (t.ancho, t.alto);
        let mut p = PaginaIx { ancho: w as f32, alto: h as f32, ..Default::default() };
        let q = |x: f64, d: f64| a_u16(if d > 0.0 { (x / d) as f32 } else { 0.0 });
        for l in &t.lineas {
            let desde = p.palabras.len() as u32;
            for pa in &l.palabras {
                let ini = p.letras.len() as u32;
                p.letras.push_str(&pa.texto);
                p.palabras.push(PalabraIx {
                    ini,
                    fin: p.letras.len() as u32,
                    caja: [q(pa.caja[0], w), q(pa.caja[1], h), q(pa.caja[2], w), q(pa.caja[3], h)],
                });
            }
            p.lineas.push(LineaIx {
                desde,
                hasta: p.palabras.len() as u32,
                caja: [f(l.caja[0], w), f(l.caja[1], h), f(l.caja[2], w), f(l.caja[3], h)],
                tam: f(l.tam, h),
                negrita: l.negrita,
                guion: l.guion,
                bloque: l.bloque as u32,
            });
        }
        p.plegar();
        p
    }

    /// Arma el texto plegado de la página y dónde cae cada palabra.
    fn plegar(&mut self) {
        let mut s = String::new();
        let mut sitios = vec![(0u32, 0u32); self.palabras.len()];
        let mut pegar = false;
        for l in self.lineas.iter() {
            for k in l.desde..l.hasta {
                let k = k as usize;
                if k >= self.palabras.len() {
                    break;
                }
                if !s.is_empty() && !pegar {
                    s.push(' ');
                }
                pegar = false;
                let ini = s.len();
                for c in self.palabra(k).chars() {
                    plegar(c, &mut s);
                }
                if l.guion && k + 1 == l.hasta as usize {
                    // «presu-» + «puesto»: sin el guion y sin espacio.
                    if s.ends_with('-') {
                        s.pop();
                    }
                    pegar = true;
                }
                sitios[k] = (ini as u32, (s.len() - ini) as u32);
            }
        }
        self.plegado = s;
        self.sitios = sitios;
    }

    fn palabra(&self, k: usize) -> &str {
        let p = &self.palabras[k];
        self.letras.get(p.ini as usize..p.fin as usize).unwrap_or("")
    }

    fn caja(&self, k: usize) -> [f32; 4] {
        self.palabras[k].caja.map(de_u16)
    }

    fn linea_de(&self, k: usize) -> usize {
        self.lineas.partition_point(|l| l.hasta as usize <= k)
    }

    fn texto(&self) -> TextoDePagina {
        let (w, h) = (self.ancho as f64, self.alto as f64);
        let caja = |c: &[f32; 4]| [c[0] as f64 * w, c[1] as f64 * h, c[2] as f64 * w, c[3] as f64 * h];
        let lineas = self
            .lineas
            .iter()
            .map(|l| {
                let palabras: Vec<Palabra> = (l.desde as usize..(l.hasta as usize).min(self.palabras.len()))
                    .map(|k| Palabra { texto: self.palabra(k).to_string(), caja: caja(&self.caja(k)) })
                    .collect();
                Linea {
                    texto: palabras.iter().map(|p| p.texto.as_str()).collect::<Vec<_>>().join(" "),
                    caja: caja(&l.caja),
                    tam: l.tam as f64 * h,
                    negrita: l.negrita,
                    palabras,
                    bloque: l.bloque as usize,
                    guion: l.guion,
                }
            })
            .collect();
        TextoDePagina { ancho: w, alto: h, lineas }
    }

    fn texto_de_linea(&self, li: usize) -> String {
        let l = &self.lineas[li];
        (l.desde as usize..(l.hasta as usize).min(self.palabras.len())).map(|k| self.palabra(k)).collect::<Vec<_>>().join(" ")
    }

    fn buscar(&self, aguja: &[u8], pagina: usize, out: &mut Vec<Acierto>, max: usize) {
        let pajar = self.plegado.as_bytes();
        for ini in memchr::memmem::find_iter(pajar, aguja) {
            if out.len() >= max {
                return;
            }
            let fin = ini + aguja.len();
            // Las palabras que toca.
            let primera = self.sitios.partition_point(|&(s, l)| (s + l) as usize <= ini);
            let mut por_linea: Vec<(u32, [f32; 4])> = Vec::new();
            let mut k = primera;
            while k < self.sitios.len() {
                let (s, l) = self.sitios[k];
                let (s, l) = (s as usize, l as usize);
                if s >= fin {
                    break;
                }
                let a = ini.max(s);
                let b = fin.min(s + l);
                if b > a && l > 0 {
                    let c = self.caja(k);
                    let (fa, fb) = ((a - s) as f32 / l as f32, (b - s) as f32 / l as f32);
                    let r = [c[0] + (c[2] - c[0]) * fa, c[1], c[0] + (c[2] - c[0]) * fb, c[3]];
                    let li = self.linea_de(k) as u32;
                    match por_linea.iter_mut().find(|(x, _)| *x == li) {
                        Some((_, u)) => {
                            u[0] = u[0].min(r[0]);
                            u[1] = u[1].min(r[1]);
                            u[2] = u[2].max(r[2]);
                            u[3] = u[3].max(r[3]);
                        }
                        None => por_linea.push((li, r)),
                    }
                }
                k += 1;
            }
            if por_linea.is_empty() {
                continue;
            }
            let renglon = self.texto_de_linea(por_linea[0].0 as usize);
            out.push(Acierto { pagina, renglon, cajas: por_linea.into_iter().map(|x| x.1).collect() });
        }
    }
}

/// Lo que se busca, plegado como el índice y con los blancos en uno.
pub fn aguja(q: &str) -> String {
    let mut s = String::new();
    for c in q.chars() {
        plegar(c, &mut s);
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

impl Indice {
    pub fn pagina(&self, i: usize) -> Option<TextoDePagina> {
        self.paginas.get(i)?.as_ref().map(PaginaIx::texto)
    }

    pub fn num_paginas(&self) -> usize {
        self.paginas.len()
    }

    pub fn buscar(&self, q: &str, max: usize) -> Vec<Acierto> {
        let a = aguja(q);
        let mut out = Vec::new();
        if a.is_empty() {
            return out;
        }
        for (i, p) in self.paginas.iter().enumerate() {
            if let Some(p) = p {
                p.buscar(a.as_bytes(), i, &mut out, max);
            }
            if out.len() >= max {
                break;
            }
        }
        out
    }

    /// Cuántas palabras tiene el documento.
    pub fn palabras(&self) -> usize {
        self.paginas.iter().flatten().map(|p| p.palabras.len()).sum()
    }

    // ------------------------------------------------------------------ en el disco

    fn escribir(&self, ruta: &Path, huella: &[u8; 32]) -> std::io::Result<()> {
        // El cuerpo, compacto (cajas en u16, largos en varint) y luego comprimido: el texto se reduce a un cuarto.
        let mut c: Vec<u8> = Vec::new();
        var(&mut c, self.paginas.len() as u64);
        for p in &self.paginas {
            let Some(p) = p else {
                c.push(1);
                continue;
            };
            c.push(0);
            c.extend_from_slice(&p.ancho.to_le_bytes());
            c.extend_from_slice(&p.alto.to_le_bytes());
            var(&mut c, p.palabras.len() as u64);
            var(&mut c, p.lineas.len() as u64);
            for k in 0..p.palabras.len() {
                let t = p.palabra(k);
                var(&mut c, t.len() as u64);
                c.extend_from_slice(t.as_bytes());
                for v in p.palabras[k].caja {
                    c.extend_from_slice(&v.to_le_bytes());
                }
            }
            for l in &p.lineas {
                var(&mut c, (l.hasta - l.desde) as u64);
                for v in l.caja {
                    c.extend_from_slice(&a_u16(v).to_le_bytes());
                }
                c.extend_from_slice(&a_u16(l.tam).to_le_bytes());
                c.push((l.negrita as u8) | (l.guion as u8) << 1);
                var(&mut c, l.bloque as u64);
            }
        }
        let z = miniz_oxide::deflate::compress_to_vec(&c, 1);
        let tmp = ruta.with_extension("tmp");
        {
            let mut w = std::io::BufWriter::new(std::fs::File::create(&tmp)?);
            w.write_all(MAGIA)?;
            w.write_all(&VERSION.to_le_bytes())?;
            w.write_all(huella)?;
            w.write_all(&(c.len() as u64).to_le_bytes())?;
            w.write_all(&z)?;
            w.flush()?;
        }
        std::fs::rename(&tmp, ruta)
    }

    fn leer(ruta: &Path, huella: &[u8; 32], paginas: usize) -> Option<Indice> {
        let mut f = std::fs::File::open(ruta).ok()?;
        let mut cab = [0u8; 8 + 4 + 32 + 8];
        f.read_exact(&mut cab).ok()?;
        if &cab[..8] != MAGIA || u32::from_le_bytes(cab[8..12].try_into().ok()?) != VERSION || cab[12..44] != huella[..] {
            return None;
        }
        let largo = u64::from_le_bytes(cab[44..52].try_into().ok()?) as usize;
        if largo > 1 << 30 {
            return None;
        }
        let mut z = Vec::new();
        f.read_to_end(&mut z).ok()?;
        let b = miniz_oxide::inflate::decompress_to_vec_with_limit(&z, largo).ok()?;
        if b.len() != largo {
            return None;
        }
        let mut p = 0usize;
        let mut tomar = |n: usize| -> Option<&[u8]> {
            let s = b.get(p..p.checked_add(n)?)?;
            p += n;
            Some(s)
        };
        fn leer_var(tomar: &mut dyn FnMut(usize) -> Option<u8>) -> Option<u64> {
            let mut v = 0u64;
            for k in 0..10 {
                let c = tomar(1)?;
                v |= ((c & 0x7F) as u64) << (7 * k);
                if c & 0x80 == 0 {
                    return Some(v);
                }
            }
            None
        }
        let u16_ = |s: &[u8]| de_u16(u16::from_le_bytes(s.try_into().unwrap()));
        let f32_ = |s: &[u8]| f32::from_le_bytes(s.try_into().unwrap());
        macro_rules! var_ {
            () => {
                leer_var(&mut |n| tomar(n).map(|s| s[0]))?
            };
        }
        let n = var_!() as usize;
        if n != paginas {
            return None;
        }
        let mut out = Vec::with_capacity(n);
        for _ in 0..n {
            if tomar(1)?[0] != 0 {
                out.push(None);
                continue;
            }
            let ancho = f32_(tomar(4)?);
            let alto = f32_(tomar(4)?);
            let np = var_!() as usize;
            let nl = var_!() as usize;
            if np > 10_000_000 || nl > 10_000_000 {
                return None;
            }
            let mut pg = PaginaIx { ancho, alto, ..Default::default() };
            pg.palabras.reserve(np);
            for _ in 0..np {
                let l = var_!() as usize;
                let texto = std::str::from_utf8(tomar(l)?).ok()?;
                let ini = pg.letras.len() as u32;
                pg.letras.push_str(texto);
                let mut caja = [0u16; 4];
                for c in caja.iter_mut() {
                    *c = u16::from_le_bytes(tomar(2)?.try_into().ok()?);
                }
                pg.palabras.push(PalabraIx { ini, fin: pg.letras.len() as u32, caja });
            }
            let mut desde = 0u32;
            for _ in 0..nl {
                let cuantas = var_!() as u32;
                let hasta = desde.checked_add(cuantas)?;
                let mut caja = [0f32; 4];
                for c in caja.iter_mut() {
                    *c = u16_(tomar(2)?);
                }
                let tam = u16_(tomar(2)?);
                let fl = tomar(1)?[0];
                let bloque = var_!() as u32;
                if hasta as usize > np {
                    return None;
                }
                pg.lineas.push(LineaIx { desde, hasta, caja, tam, negrita: fl & 1 != 0, guion: fl & 2 != 0, bloque });
                desde = hasta;
            }
            pg.plegar();
            out.push(Some(pg));
        }
        Some(Indice { paginas: out, desde_disco: true })
    }
}

fn var(o: &mut Vec<u8>, mut v: u64) {
    loop {
        let c = (v & 0x7F) as u8;
        v >>= 7;
        if v == 0 {
            o.push(c);
            return;
        }
        o.push(c | 0x80);
    }
}

/// Una fracción de la hoja (de -0.25 a 1.25, lo que se sale un poco también) en 16 bits: una cincuentésima de punto
/// en un A0.
fn a_u16(x: f32) -> u16 {
    (((x + 0.25) / 1.5).clamp(0.0, 1.0) * 65535.0).round() as u16
}

fn de_u16(v: u16) -> f32 {
    v as f32 / 65535.0 * 1.5 - 0.25
}

/// Los índices guardados como mucho (los más viejos se borran).
const MAX_INDICES: usize = 48;
const MAX_BYTES_INDICES: u64 = 256 << 20;

fn podar(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut v: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
        .flatten()
        .filter(|e| e.path().extension().is_some_and(|x| x == "pxix"))
        .filter_map(|e| {
            let m = e.metadata().ok()?;
            Some((m.modified().ok()?, m.len(), e.path()))
        })
        .collect();
    v.sort_by(|a, b| b.0.cmp(&a.0));
    let mut total = 0u64;
    for (k, (_, l, p)) in v.iter().enumerate() {
        total += l;
        if k >= MAX_INDICES || total > MAX_BYTES_INDICES {
            let _ = std::fs::remove_file(p);
        }
    }
}

impl Documento {
    /// **La huella del archivo**: SHA-256 del tamaño y de trozos del principio, el medio y el final (no hace falta
    /// leerlo entero para saber si es el mismo).
    pub fn huella(&self) -> [u8; 32] {
        *self.huella_c.get_or_init(|| self.calcular_huella())
    }

    fn calcular_huella(&self) -> [u8; 32] {
        let b = self.bytes();
        let mut h = Sha256::new();
        h.update((b.len() as u64).to_le_bytes());
        let t = 256 * 1024;
        h.update(&b[..b.len().min(t)]);
        let m = b.len() / 2;
        h.update(&b[m.saturating_sub(32 * 1024)..(m + 32 * 1024).min(b.len())]);
        h.update(&b[b.len().saturating_sub(t)..]);
        h.finalize().into()
    }

    /// El índice en disco; con páginas leídas por OCR, otro (con cuántas en el nombre): así, en cuanto el OCR lee
    /// una página más, el índice viejo deja de valer en todos los `Documento` abiertos del archivo.
    fn ruta_indice(&self, dir: &Path, huella: &[u8; 32]) -> PathBuf {
        let nombre: String = huella[..16].iter().map(|b| format!("{b:02x}")).collect();
        let ocr = self.paginas_con_ocr().len();
        if ocr > 0 {
            dir.join(format!("{nombre}-o{ocr}.pxix"))
        } else {
            dir.join(format!("{nombre}.pxix"))
        }
    }

    /// Olvida el índice de memoria (el del disco cambia de nombre solo, ver [Documento::ruta_indice]).
    pub(crate) fn olvidar_indice(&self) {
        *self.indice.write().unwrap() = None;
    }

    /// Cuántas páginas lleva el índice que se está armando (para enseñar el progreso).
    pub fn progreso(&self) -> usize {
        self.progreso.load(Ordering::Relaxed)
    }

    pub fn indexado(&self) -> bool {
        self.indice.read().unwrap().is_some()
    }

    /// **Prepara la búsqueda**: el índice de memoria, o el del disco (`dir`), o lo arma leyendo las páginas con
    /// `hilos` hilos y lo guarda en `dir`. Devuelve el índice.
    pub fn indexar(&self, dir: Option<&Path>, hilos: usize) -> Resultado<Arc<Indice>> {
        if let Some(ix) = self.indice.read().unwrap().as_ref() {
            return Ok(ix.clone());
        }
        if self.necesita_clave {
            return Err(Error::Clave);
        }
        let n = self.num_paginas();
        let huella = self.huella();
        if let Some(d) = dir {
            let r = self.ruta_indice(d, &huella);
            if let Some(ix) = Indice::leer(&r, &huella, n) {
                // Que cuente como usado (para la poda).
                if let Ok(f) = std::fs::OpenOptions::new().append(true).open(&r) {
                    let _ = f.set_modified(std::time::SystemTime::now());
                }
                let ix = Arc::new(ix);
                *self.indice.write().unwrap() = Some(ix.clone());
                return Ok(ix);
            }
        }
        self.progreso.store(0, Ordering::Relaxed);
        let paginas = self.extraer_todas(hilos);
        if self.cancelado() {
            return Err(Error::Cancelado);
        }
        let ix = Arc::new(Indice { paginas, desde_disco: false });
        if let Some(d) = dir {
            if std::fs::create_dir_all(d).is_ok() {
                let _ = ix.escribir(&self.ruta_indice(d, &huella), &huella);
                podar(d);
            }
        }
        *self.indice.write().unwrap() = Some(ix.clone());
        Ok(ix)
    }

    fn extraer_todas(&self, hilos: usize) -> Vec<Option<PaginaIx>> {
        let n = self.num_paginas();
        let una = |i: usize| -> Option<PaginaIx> {
            if self.cancelado() {
                return None;
            }
            let r = self.extraer_pagina(i).ok().map(|t| PaginaIx::de(&t));
            self.progreso.fetch_add(1, Ordering::Relaxed);
            r
        };
        #[cfg(feature = "paralelo")]
        {
            let hilos = hilos.clamp(1, 8);
            if hilos > 1 && n > 1 {
                if let Ok(pool) = rayon::ThreadPoolBuilder::new().num_threads(hilos).build() {
                    use rayon::prelude::*;
                    return pool.install(|| (0..n).into_par_iter().map(una).collect());
                }
            }
        }
        let _ = hilos;
        (0..n).map(una).collect()
    }

    /// **Busca** `q` en todo el documento (armando el índice si hace falta). Como mucho `max` aciertos.
    pub fn buscar(&self, q: &str, dir: Option<&Path>, hilos: usize, max: usize) -> Resultado<Vec<Acierto>> {
        let ix = self.indexar(dir, hilos)?;
        Ok(ix.buscar(q, max))
    }
}
