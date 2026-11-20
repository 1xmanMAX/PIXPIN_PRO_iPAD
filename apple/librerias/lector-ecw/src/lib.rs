//! # lector-ecw
//!
//! **Un lector propio del formato ráster ECW (versión 2, y la 1)**, escrito en «sala limpia» a partir de una
//! especificación redactada aparte (fuentes: documentación pública, la patente caducada US 6,442,298 y el análisis de
//! archivos). Sin dependencias: sirve igual en Android (dentro de `libpixpincad.so`, por JNI; feature `jni`) y en el
//! PC con Windows.
//!
//! ```no_run
//! let mut e = lector_ecw::Ecw::abrir("orto.ecw")?;
//! let info = e.info();
//! // La resolución más pequeña cuyo lado mayor llega a 2048 (o la completa) y una ventana de ella, en RGBA.
//! let r = e.resolucion_para(2048, 2048);
//! let (w, h) = info.tam_resolucion(r);
//! let rgba = e.leer_rgba(r, 0, 0, w.min(512), h.min(512), &lector_ecw::Opciones::default())?;
//! # Ok::<(), lector_ecw::Error>(())
//! ```
//!
//! Lee del archivo solo la cabecera y, al pedir una ventana, los bloques que la cubren (con `seek`); lo decodificado
//! se guarda en una caché acotada. Una ventana se reconstruye por teselas de [`TESELA`] píxeles, así que la memoria
//! no crece con el tamaño de la imagen. Cualquier dato del archivo se trata como no confiable: errores, nunca
//! pánicos ni bucles sin fin. La versión 3 da [`Error::VersionNoSoportada`].

mod cabecera;
mod error;
mod huffman;
#[cfg(feature = "jni")]
pub mod jni;
mod ondicula;
mod rango;
mod subbanda;

pub use cabecera::{FormatoColor, Georreferencia, Info, Nivel, Unidades};
pub use error::{Error, Resultado};
pub use subbanda::Tipo;

use cabecera::{u32_be, u64_le};
use error::corrupto;
use ondicula::Ventana;
use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::Arc;

/// El lado de las teselas en que se reconstruye una ventana (en píxeles de la resolución pedida).
pub const TESELA: u32 = 512;
/// Tope de píxeles de una ventana devuelta entera ([`Ecw::leer_rgba`]): 64 M (256 MB en RGBA).
pub const MAX_PIXELES_VENTANA: u64 = 1 << 26;
/// Lo que puede ocupar la caché de bloques decodificados.
pub const CACHE_POR_DEFECTO: usize = 24 << 20;
/// Tope de bloques para cargar en memoria una tabla de desplazamientos comprimida (32 MB).
const MAX_TABLA_COMPRIMIDA: u64 = 4 << 20;

/// Cómo convertir a RGBA.
#[derive(Clone, Debug, Default)]
pub struct Opciones {
    /// Si se da, los píxeles exactamente de este color (el fondo de fuera de la ortofoto) salen transparentes.
    pub fondo_transparente: Option<[u8; 3]>,
}

/// Lo que se puede hacer con los bytes de una subbanda suelta (para pruebas y herramientas).
pub fn decodificar_subbanda(b: &[u8], n: usize) -> Resultado<Vec<i16>> {
    let mut v = vec![0i16; n];
    subbanda::decodificar(b, &mut v)?;
    Ok(v)
}

/// La síntesis 1D de la especificación (§8.1) sobre secuencias enteras, para las pruebas.
pub fn sintesis_1d(l: &[f32], h: &[f32]) -> Vec<f32> {
    ondicula::sintesis_1d(l, h)
}

/// Piezas internas que usan las pruebas (el codificador de pruebas comparte el modelo del codificador de rango).
#[doc(hidden)]
pub mod pruebas {
    pub use crate::rango::Modelo;
}

/// Dónde están los desplazamientos de los bloques.
enum Tabla {
    /// En el archivo, sin comprimir: `T+1` u64 LE desde `pos`. Se leen de 16 en 16 bytes, bajo demanda.
    Raw { pos: u64 },
    /// Comprimida: ya decodificada entera.
    Cargada(Vec<u64>),
}

/// Un bloque decodificado: los coeficientes cuantizados de las bandas que se muestran, por banda y subbanda.
struct Bloque {
    ancho: usize,
    alto: usize,
    /// `[banda de la vista][subbanda]`.
    sub: Vec<Vec<Vec<i16>>>,
}

impl Bloque {
    fn bytes(&self) -> usize {
        self.sub
            .iter()
            .flatten()
            .map(|v| v.len() * 2)
            .sum::<usize>()
            + 64
    }
}

/// Un ECW abierto, sobre cualquier fuente con `Read + Seek` (un archivo, o bytes en memoria).
pub struct Ecw<R> {
    fuente: R,
    info: Info,
    tam_archivo: u64,
    tabla: Tabla,
    inicio_datos: u64,
    /// Las bandas que se decodifican (las que hacen falta para la imagen): 1 o 3.
    bandas_vista: Vec<usize>,
    cache: HashMap<u64, (Arc<Bloque>, u64)>,
    cache_bytes: usize,
    cache_max: usize,
    reloj: u64,
    /// Bloques leídos del archivo (para medir).
    pub bloques_leidos: u64,
}

impl Ecw<std::io::BufReader<std::fs::File>> {
    /// Abre un archivo (solo lee la cabecera).
    pub fn abrir(ruta: impl AsRef<Path>) -> Resultado<Self> {
        let f = std::fs::File::open(ruta)?;
        Ecw::desde(std::io::BufReader::with_capacity(16 << 10, f))
    }
}

impl<R: Read + Seek> Ecw<R> {
    /// Abre un ECW de `fuente`: lee la cabecera, la tabla de niveles y comprueba la tabla de bloques.
    pub fn desde(mut fuente: R) -> Resultado<Self> {
        let tam_archivo = fuente.seek(SeekFrom::End(0))?;
        fuente.seek(SeekFrom::Start(0))?;
        let mut b = vec![0u8; 2];
        leer_hasta(&mut fuente, &mut b)?;
        let v = cabecera::version(&b)?;
        let fijo = cabecera::largo_fijo(v);
        b.resize(fijo, 0);
        fuente.seek(SeekFrom::Start(0))?;
        leer_exacto(&mut fuente, &mut b, "la cabecera está cortada")?;
        let mut info = cabecera::fija(&b)?;
        let n = b[4];
        let mut niv = vec![0u8; cabecera::largo_niveles(n, info.bandas)];
        leer_exacto(&mut fuente, &mut niv, "la tabla de niveles está cortada")?;
        cabecera::niveles(&mut info, n, &niv)?;
        let pos_l = (fijo + niv.len()) as u64;
        let mut l5 = [0u8; 5];
        leer_exacto(&mut fuente, &mut l5, "falta la tabla de bloques")?;
        let largo = u32_be(&l5, 0) as u64;
        let inicio_datos = pos_l + 4 + largo;
        if largo == 0 || inicio_datos > tam_archivo {
            return corrupto("la tabla de bloques se sale del archivo");
        }
        let t = info.bloques;
        let tabla = if l5[4] == Tipo::Raw as u8 {
            let esperado = (t as u128 + 1) * 8 + 1;
            if largo as u128 != esperado {
                return corrupto(format!(
                    "la tabla de bloques mide {largo} y deberían ser {esperado}"
                ));
            }
            Tabla::Raw { pos: pos_l + 5 }
        } else {
            if t + 1 > MAX_TABLA_COMPRIMIDA {
                return Err(Error::Limite(format!(
                    "{t} bloques con la tabla comprimida"
                )));
            }
            let mut datos = vec![0u8; largo as usize];
            datos[0] = l5[4];
            leer_exacto(
                &mut fuente,
                &mut datos[1..],
                "la tabla de bloques está cortada",
            )?;
            let coef = subbanda_a_bytes(&datos, ((t + 1) * 4) as usize)?;
            Tabla::Cargada((0..=t as usize).map(|i| u64_le(&coef, 8 * i)).collect())
        };
        let bandas_vista = match (info.color, info.bandas) {
            (FormatoColor::Yuv, _) => vec![0, 1, 2],
            (FormatoColor::Gris, _) => vec![0],
            (_, nb) if nb >= 3 => vec![0, 1, 2],
            _ => vec![0],
        };
        let mut e = Ecw {
            fuente,
            info,
            tam_archivo,
            tabla,
            inicio_datos,
            bandas_vista,
            cache: HashMap::new(),
            cache_bytes: 0,
            cache_max: CACHE_POR_DEFECTO,
            reloj: 0,
            bloques_leidos: 0,
        };
        // El final del último bloque tiene que caer dentro del archivo.
        let fin = e.desplazamiento(t)?;
        if e.inicio_datos
            .checked_add(fin)
            .is_none_or(|f| f > e.tam_archivo)
        {
            return corrupto("el último bloque se sale del archivo");
        }
        Ok(e)
    }

    /// Lo que dice la cabecera.
    pub fn info(&self) -> &Info {
        &self.info
    }

    /// Lo que puede ocupar la caché de bloques (por defecto [`CACHE_POR_DEFECTO`]).
    pub fn con_cache(mut self, bytes: usize) -> Self {
        self.cache_max = bytes;
        self
    }

    /// Vacía la caché de bloques.
    pub fn vaciar_cache(&mut self) {
        self.cache.clear();
        self.cache_bytes = 0;
    }

    /// La resolución más pequeña que mide al menos `ancho × alto` (la completa si ninguna llega).
    pub fn resolucion_para(&self, ancho: u32, alto: u32) -> usize {
        let n = self.info.niveles.len();
        (0..=n)
            .find(|&r| {
                let (w, h) = self.info.tam_resolucion(r);
                w >= ancho && h >= alto
            })
            .unwrap_or(n)
    }

    /// La resolución más grande cuyo lado mayor no pasa de `lado` (la 0 si ni esa cabe).
    pub fn resolucion_hasta(&self, lado: u32) -> usize {
        let n = self.info.niveles.len();
        (0..=n)
            .rev()
            .find(|&r| {
                let (w, h) = self.info.tam_resolucion(r);
                w.max(h) <= lado
            })
            .unwrap_or(0)
    }

    fn desplazamiento(&mut self, i: u64) -> Resultado<u64> {
        match &self.tabla {
            Tabla::Cargada(v) => v
                .get(i as usize)
                .copied()
                .ok_or_else(|| Error::Corrupto("bloque fuera de la tabla".into())),
            Tabla::Raw { pos } => {
                let p = pos + 8 * i;
                self.fuente.seek(SeekFrom::Start(p))?;
                let mut b = [0u8; 8];
                leer_exacto(&mut self.fuente, &mut b, "la tabla de bloques está cortada")?;
                Ok(u64::from_le_bytes(b))
            }
        }
    }

    /// Los bytes del bloque `(bx, by)` del nivel `k`.
    fn bytes_del_bloque(&mut self, i: u64, maximo: u64) -> Resultado<Vec<u8>> {
        let (d0, d1) = match &self.tabla {
            Tabla::Cargada(_) => (self.desplazamiento(i)?, self.desplazamiento(i + 1)?),
            Tabla::Raw { pos } => {
                self.fuente.seek(SeekFrom::Start(pos + 8 * i))?;
                let mut b = [0u8; 16];
                leer_exacto(&mut self.fuente, &mut b, "la tabla de bloques está cortada")?;
                (u64_le(&b, 0), u64_le(&b, 8))
            }
        };
        if d1 < d0 {
            return corrupto(format!("el bloque {i} acaba antes de empezar"));
        }
        let largo = d1 - d0;
        if largo > maximo {
            return corrupto(format!("el bloque {i} mide {largo} bytes"));
        }
        let ini = self
            .inicio_datos
            .checked_add(d0)
            .ok_or_else(|| Error::Corrupto("desplazamiento imposible".into()))?;
        if ini.checked_add(largo).is_none_or(|f| f > self.tam_archivo) {
            return corrupto(format!("el bloque {i} se sale del archivo"));
        }
        self.fuente.seek(SeekFrom::Start(ini))?;
        let mut v = vec![0u8; largo as usize];
        leer_exacto(&mut self.fuente, &mut v, "un bloque está cortado")?;
        self.bloques_leidos += 1;
        Ok(v)
    }

    /// El bloque `(bx, by)` del nivel `k`, decodificado (de la caché si ya estaba).
    fn bloque(&mut self, k: usize, bx: u32, by: u32) -> Resultado<Arc<Bloque>> {
        let nv = &self.info.niveles[k];
        let i = nv.primer_bloque + by as u64 * nv.bloques_x as u64 + bx as u64;
        self.reloj += 1;
        if let Some((b, t)) = self.cache.get_mut(&i) {
            *t = self.reloj;
            return Ok(b.clone());
        }
        let (bxs, bys) = (self.info.bloque_ancho as u32, self.info.bloque_alto as u32);
        let ancho = bxs.min(nv.ancho - bx * bxs) as usize;
        let alto = bys.min(nv.alto - by * bys) as usize;
        let ns = self.info.subbandas(k);
        let nb = self.info.bandas as usize;
        let m = nb * ns;
        let n = ancho * alto;
        // El peor caso razonable: todo RAW (más el margen de un codificador de rango que no comprime).
        let maximo = (m as u64) * (2 * (2 * n as u64) + 64) + 4 * m as u64 + 4096;
        let datos = self.bytes_del_bloque(i, maximo)?;
        let lista = 4 * (m - 1);
        if datos.len() < lista {
            return corrupto("bloque sin su lista de subbandas");
        }
        let inicio = |j: usize| -> u64 {
            if j == 0 {
                lista as u64
            } else {
                lista as u64 + u32_be(&datos, 4 * (j - 1)) as u64
            }
        };
        let mut sub = Vec::with_capacity(self.bandas_vista.len());
        for &banda in &self.bandas_vista {
            let mut por_sub = Vec::with_capacity(ns);
            for s in 0..ns {
                let j = banda * ns + s;
                let a = inicio(j);
                let z = if j + 1 < m {
                    inicio(j + 1)
                } else {
                    datos.len() as u64
                };
                if a >= z || z > datos.len() as u64 {
                    return corrupto(format!("la subbanda {j} del bloque {i} se sale del bloque"));
                }
                let mut v = vec![0i16; n];
                subbanda::decodificar(&datos[a as usize..z as usize], &mut v)?;
                por_sub.push(v);
            }
            sub.push(por_sub);
        }
        let b = Arc::new(Bloque { ancho, alto, sub });
        self.cache_bytes += b.bytes();
        self.cache.insert(i, (b.clone(), self.reloj));
        while self.cache_bytes > self.cache_max && self.cache.len() > 1 {
            let (&viejo, _) = self
                .cache
                .iter()
                .min_by_key(|(_, (_, t))| *t)
                .expect("caché no vacía");
            if let Some((b, _)) = self.cache.remove(&viejo) {
                self.cache_bytes -= b.bytes();
            }
        }
        Ok(b)
    }

    /// Las subbandas `cuales` (índices dentro del bloque) del nivel `k` sobre la ventana `[x0, x0+w) × [y0, y0+h)`,
    /// ya descuantizadas: `[banda de la vista][cual]`.
    fn subbandas(
        &mut self,
        k: usize,
        x0: i64,
        y0: i64,
        w: usize,
        h: usize,
        cuales: &[usize],
    ) -> Resultado<Vec<Vec<Vec<f32>>>> {
        let nbv = self.bandas_vista.len();
        let mut r = vec![vec![vec![0f32; w * h]; cuales.len()]; nbv];
        let (bxs, bys) = (self.info.bloque_ancho as i64, self.info.bloque_alto as i64);
        let escala = self.info.escala as f32;
        let pasos: Vec<f32> = self
            .bandas_vista
            .iter()
            .map(|&b| self.info.niveles[k].pasos[b] as f32)
            .collect();
        let (x1, y1) = (x0 + w as i64, y0 + h as i64);
        for by in (y0 / bys)..=((y1 - 1) / bys) {
            for bx in (x0 / bxs)..=((x1 - 1) / bxs) {
                let b = self.bloque(k, bx as u32, by as u32)?;
                // La parte del bloque dentro de la ventana.
                let (ax, ay) = (bx * bxs, by * bys);
                let (cx0, cy0) = (x0.max(ax), y0.max(ay));
                let (cx1, cy1) = (x1.min(ax + b.ancho as i64), y1.min(ay + b.alto as i64));
                for (vb, por_banda) in r.iter_mut().enumerate() {
                    let paso = pasos[vb];
                    for (ci, &s) in cuales.iter().enumerate() {
                        let src = &b.sub[vb][s];
                        let dst = &mut por_banda[ci];
                        for y in cy0..cy1 {
                            let fs = ((y - ay) as usize) * b.ancho;
                            let fd = ((y - y0) as usize) * w;
                            for x in cx0..cx1 {
                                let q = src[fs + (x - ax) as usize] as f32;
                                let v = q * paso;
                                dst[fd + (x - x0) as usize] =
                                    if escala == 1.0 { v } else { v / escala };
                            }
                        }
                    }
                }
            }
        }
        Ok(r)
    }

    /// La salida del nivel `k` (la resolución `k+1`) en la ventana dada: una `Vec<f32>` por banda de la vista.
    fn reconstruir(
        &mut self,
        k: usize,
        ox0: i64,
        oy0: i64,
        ow: usize,
        oh: usize,
    ) -> Resultado<Vec<Vec<f32>>> {
        let (wk, hk) = (
            self.info.niveles[k].ancho as i64,
            self.info.niveles[k].alto as i64,
        );
        let (ix0, iw) = ondicula::dependencias(ox0, ow as i64, wk);
        let (iy0, ih) = ondicula::dependencias(oy0, oh as i64, hk);
        let (iw, ih) = (iw as usize, ih as usize);
        let (ll, det) = if k == 0 {
            let mut s = self.subbandas(0, ix0, iy0, iw, ih, &[0, 1, 2, 3])?;
            let ll: Vec<Vec<f32>> = s.iter_mut().map(|b| std::mem::take(&mut b[0])).collect();
            let det: Vec<Vec<Vec<f32>>> = s
                .into_iter()
                .map(|b| b.into_iter().skip(1).collect())
                .collect();
            (ll, det)
        } else {
            let ll = self.reconstruir(k - 1, ix0, iy0, iw, ih)?;
            let det = self.subbandas(k, ix0, iy0, iw, ih, &[0, 1, 2])?;
            (ll, det)
        };
        let mut salida = Vec::with_capacity(ll.len());
        for (l, d) in ll.iter().zip(&det) {
            let v = Ventana {
                datos: l,
                x0: ix0,
                y0: iy0,
                ancho: iw,
                alto: ih,
            };
            // d = [LH, HL, HH]
            salida.push(ondicula::sintetizar(
                &v, &d[0], &d[1], &d[2], ox0, oy0, ow, oh,
            ));
        }
        Ok(salida)
    }

    fn comprobar(&self, r: usize, x0: u32, y0: u32, w: u32, h: u32) -> Resultado<()> {
        if r > self.info.niveles.len() {
            return Err(Error::Peticion(format!("no hay resolución {r}")));
        }
        let (rw, rh) = self.info.tam_resolucion(r);
        if w == 0 || h == 0 || x0 as u64 + w as u64 > rw as u64 || y0 as u64 + h as u64 > rh as u64
        {
            return Err(Error::Peticion(format!(
                "ventana {x0},{y0} {w}×{h} fuera de {rw}×{rh}"
            )));
        }
        Ok(())
    }

    /// Los valores reales (antes de redondear y de convertir el color) de las bandas de la vista en una ventana de
    /// la resolución `r` (sin teselas: para ventanas pequeñas y pruebas).
    pub fn leer_bandas(
        &mut self,
        r: usize,
        x0: u32,
        y0: u32,
        w: u32,
        h: u32,
    ) -> Resultado<Vec<Vec<f32>>> {
        self.comprobar(r, x0, y0, w, h)?;
        if w as u64 * h as u64 > MAX_PIXELES_VENTANA {
            return Err(Error::Limite(format!("ventana de {w}×{h}")));
        }
        self.bandas_sin_comprobar(r, x0, y0, w, h)
    }

    fn bandas_sin_comprobar(
        &mut self,
        r: usize,
        x0: u32,
        y0: u32,
        w: u32,
        h: u32,
    ) -> Resultado<Vec<Vec<f32>>> {
        if r == 0 {
            let s = self.subbandas(0, x0 as i64, y0 as i64, w as usize, h as usize, &[0])?;
            Ok(s.into_iter().map(|mut b| b.swap_remove(0)).collect())
        } else {
            self.reconstruir(r - 1, x0 as i64, y0 as i64, w as usize, h as usize)
        }
    }

    /// Una ventana de la resolución `r` en RGBA (8 bits por canal, `w·h·4` bytes), por teselas: `f` recibe cada una
    /// con su posición dentro de la ventana (`x`, `y`), su tamaño y sus píxeles.
    #[allow(clippy::too_many_arguments)]
    pub fn leer_por_teselas(
        &mut self,
        r: usize,
        x0: u32,
        y0: u32,
        w: u32,
        h: u32,
        op: &Opciones,
        mut f: impl FnMut(u32, u32, u32, u32, &[u8]) -> Resultado<()>,
    ) -> Resultado<()> {
        self.comprobar(r, x0, y0, w, h)?;
        let mut rgba = Vec::new();
        for ty in (0..h).step_by(TESELA as usize) {
            for tx in (0..w).step_by(TESELA as usize) {
                let (tw, th) = (TESELA.min(w - tx), TESELA.min(h - ty));
                let bandas = self.bandas_sin_comprobar(r, x0 + tx, y0 + ty, tw, th)?;
                rgba.clear();
                rgba.resize((tw * th * 4) as usize, 0);
                a_rgba(self.info.color, &bandas, &mut rgba, op);
                f(tx, ty, tw, th, &rgba)?;
            }
        }
        Ok(())
    }

    /// Una ventana de la resolución `r` en RGBA, entera (`w·h·4` bytes, filas de arriba abajo).
    pub fn leer_rgba(
        &mut self,
        r: usize,
        x0: u32,
        y0: u32,
        w: u32,
        h: u32,
        op: &Opciones,
    ) -> Resultado<Vec<u8>> {
        self.comprobar(r, x0, y0, w, h)?;
        if w as u64 * h as u64 > MAX_PIXELES_VENTANA {
            return Err(Error::Limite(format!("ventana de {w}×{h}")));
        }
        let mut salida = vec![0u8; w as usize * h as usize * 4];
        let ancho = w as usize;
        self.leer_por_teselas(r, x0, y0, w, h, op, |tx, ty, tw, th, px| {
            for y in 0..th as usize {
                let d = ((ty as usize + y) * ancho + tx as usize) * 4;
                salida[d..d + tw as usize * 4]
                    .copy_from_slice(&px[y * tw as usize * 4..(y + 1) * tw as usize * 4]);
            }
            Ok(())
        })?;
        Ok(salida)
    }

    /// El color de fondo de fuera de la ortofoto, si se nota: blanco o negro exactos en al menos dos esquinas de una
    /// vista reducida (especificación §10). ECW no guarda máscara ni «sin datos».
    pub fn fondo_probable(&mut self) -> Resultado<Option<[u8; 3]>> {
        let r = self.resolucion_hasta(256);
        let (w, h) = self.info.tam_resolucion(r);
        let px = self.leer_rgba(r, 0, 0, w, h, &Opciones::default())?;
        let esquina = |x: u32, y: u32| {
            let i = ((y * w + x) * 4) as usize;
            [px[i], px[i + 1], px[i + 2]]
        };
        let e = [
            esquina(0, 0),
            esquina(w - 1, 0),
            esquina(0, h - 1),
            esquina(w - 1, h - 1),
        ];
        for c in [[255u8; 3], [0u8; 3]] {
            if e.iter().filter(|&&x| x == c).count() >= 2 {
                return Ok(Some(c));
            }
        }
        Ok(None)
    }
}

/// Redondeo al entero más próximo con empates a par y saturación a 0…255 (especificación §9.2).
#[inline]
fn a_u8(v: f32) -> u8 {
    v.round_ties_even().clamp(0.0, 255.0) as u8
}

/// Las bandas de la vista a RGBA (especificación §9).
fn a_rgba(color: FormatoColor, bandas: &[Vec<f32>], rgba: &mut [u8], op: &Opciones) {
    let n = rgba.len() / 4;
    if bandas.len() >= 3 {
        let (b0, b1, b2) = (&bandas[0][..n], &bandas[1][..n], &bandas[2][..n]);
        for (i, p) in rgba.chunks_exact_mut(4).enumerate() {
            let (r, g, b) = if color == FormatoColor::Yuv {
                let (y, u, v) = (b0[i], b1[i], b2[i]);
                (y + 1.402 * v, y - 0.34414 * u - 0.71414 * v, y + 1.772 * u)
            } else {
                (b0[i], b1[i], b2[i])
            };
            p[0] = a_u8(r);
            p[1] = a_u8(g);
            p[2] = a_u8(b);
            p[3] = 255;
        }
    } else {
        for (p, &v) in rgba.chunks_exact_mut(4).zip(&bandas[0][..n]) {
            let g = a_u8(v);
            p[0] = g;
            p[1] = g;
            p[2] = g;
            p[3] = 255;
        }
    }
    if let Some(f) = op.fondo_transparente {
        for p in rgba.chunks_exact_mut(4) {
            if p[0] == f[0] && p[1] == f[1] && p[2] == f[2] {
                p.copy_from_slice(&[0, 0, 0, 0]);
            }
        }
    }
}

/// Una tabla de bloques comprimida: el códec de una subbanda con `n` coeficientes, leídos como bytes (LE).
fn subbanda_a_bytes(datos: &[u8], n: usize) -> Resultado<Vec<u8>> {
    let mut v = vec![0i16; n];
    subbanda::decodificar(datos, &mut v)?;
    Ok(v.iter().flat_map(|c| c.to_le_bytes()).collect())
}

fn leer_exacto(r: &mut impl Read, b: &mut [u8], que: &str) -> Resultado<()> {
    r.read_exact(b).map_err(|e| {
        if e.kind() == std::io::ErrorKind::UnexpectedEof {
            Error::Corrupto(que.into())
        } else {
            Error::Io(e)
        }
    })
}

/// Lee lo que haya (para la firma: un archivo de un byte no es un error de E/S, es «no es ECW»).
fn leer_hasta(r: &mut impl Read, b: &mut [u8]) -> Resultado<()> {
    let mut n = 0;
    while n < b.len() {
        match r.read(&mut b[n..]) {
            Ok(0) => return Err(Error::NoEsEcw),
            Ok(k) => n += k,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(e) => return Err(Error::Io(e)),
        }
    }
    Ok(())
}
