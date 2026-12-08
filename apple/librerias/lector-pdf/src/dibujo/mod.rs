//! # El dibujo de las páginas (dic-2026)
//!
//! **El motor de dibujo propio de PinDesk**, escrito desde ISO 32000-1 (ver `PROCEDENCIA.md`): las páginas se pintan
//! **a la resolución que se pida** (vectorial: a cualquier aumento, nítidas), por teselas, en varios hilos a la vez.
//!
//! 1. [interprete]: el contenido de la página se interpreta **una vez** a una [lista::Lista] de dibujo (trayectos,
//!    glifos de la caché de cada fuente, imágenes, sombreados, recortes, grupos), en el espacio de la vista.
//! 2. [pintor]: cada tesela recorre la lista, salta lo que no cae en ella y rasteriza el resto con `tiny-skia`.
//!
//! Las listas se guardan por página en una caché LRU con tope de memoria ([Cache]), así que mover o ampliar no vuelve a
//! leer el PDF. Lo que no se sabe pintar (JPX o JBIG2 sin sus decodificadores, una fuente que falta, un límite) queda
//! en [lista::Lista::avisos] para que la app decida si usar la red de seguridad.

pub mod apariencias;
pub mod cff;
pub mod cobertura;
pub mod color;
pub mod fuentes;
pub mod funcion;
pub mod icc;
pub mod imagen;
pub mod interprete;
pub mod lista;
pub mod pintor;
pub mod rapido;
pub mod sombreado;
pub mod teselas;
pub mod tomar;
pub mod type1;

use crate::documento::Documento;
use crate::error::{Error, Resultado};
use lista::{Lista, M};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Lo que se guarda del dibujo de un documento: fuentes (con sus glifos), patrones y las listas de las páginas.
pub struct Cache {
    pub(crate) fuentes: Mutex<HashMap<u32, Arc<fuentes::FuenteDib>>>,
    pub(crate) patrones: Mutex<HashMap<(u32, [u64; 6]), lista::PatronUsado>>,
    listas: Mutex<Listas>,
    haciendo: Mutex<HashMap<usize, Arc<OnceLock<Result<Arc<Lista>, Error>>>>>,
    capas: OnceLock<interprete::Capas>,
    tope: AtomicUsize,
    /// Topes de una página al interpretarla: milisegundos y bytes de lista.
    tope_ms: std::sync::atomic::AtomicU64,
    tope_lista: AtomicUsize,
    /// Glifos ya rasterizados (por forma, escala, posición fraccionaria y color), con tope de memoria.
    pub(crate) glifos: Mutex<pintor::CacheGlifos>,
}

struct Listas {
    orden: Vec<usize>,
    mapa: HashMap<usize, Arc<Lista>>,
}

impl Default for Cache {
    fn default() -> Self {
        Cache {
            fuentes: Mutex::new(HashMap::new()),
            patrones: Mutex::new(HashMap::new()),
            listas: Mutex::new(Listas { orden: Vec::new(), mapa: HashMap::new() }),
            haciendo: Mutex::new(HashMap::new()),
            capas: OnceLock::new(),
            tope: AtomicUsize::new(48 << 20),
            tope_ms: std::sync::atomic::AtomicU64::new(30_000),
            tope_lista: AtomicUsize::new(256 << 20),
            glifos: Mutex::new(pintor::CacheGlifos::nueva(24 << 20)),
        }
    }
}

fn memoria_de(l: &Lista) -> usize {
    let mut m = l.memoria;
    for o in &l.ordenes {
        if let lista::Orden::Imagen { img, .. } = o {
            m += img.memoria();
        }
    }
    m
}

impl Cache {
    /// Cuánta memoria (aprox.) pueden ocupar las listas de las páginas guardadas.
    /// **Topes duros por página**: tiempo de interpretación y memoria de su lista de dibujo. Pasados, la página se queda
    /// con lo interpretado hasta ahí y avisa (`aviso::LIMITE`), y la app decide (el modo ligero, por ejemplo).
    pub fn poner_topes_de_pagina(&self, ms: u64, bytes: usize) {
        self.tope_ms.store(ms.max(100), Ordering::Relaxed);
        self.tope_lista.store(bytes.max(1 << 20), Ordering::Relaxed);
    }

    pub fn topes_de_pagina(&self) -> (u64, usize) {
        (self.tope_ms.load(Ordering::Relaxed), self.tope_lista.load(Ordering::Relaxed))
    }

    pub fn poner_tope(&self, bytes: usize) {
        self.tope.store(bytes.max(4 << 20), Ordering::Relaxed);
        // Una sola página no puede pedir más del doble de lo que se guarda de todas.
        self.tope_lista.store((bytes.max(4 << 20) * 2).max(32 << 20), Ordering::Relaxed);
        // Los glifos ya rasterizados: un cuarto del tope, entre 8 y 64 MB.
        self.glifos.lock().unwrap().tope = (bytes / 4).clamp(8 << 20, 64 << 20);
    }

    pub fn memoria(&self) -> usize {
        self.listas.lock().unwrap().mapa.values().map(|l| memoria_de(l)).sum::<usize>() + self.glifos.lock().unwrap().memoria()
    }

    pub fn vaciar(&self) {
        let mut l = self.listas.lock().unwrap();
        l.orden.clear();
        l.mapa.clear();
        self.patrones.lock().unwrap().clear();
        self.glifos.lock().unwrap().vaciar();
        self.fuentes.lock().unwrap().clear();
    }

    fn guardar(&self, i: usize, l: Arc<Lista>) {
        let mut g = self.listas.lock().unwrap();
        g.orden.retain(|&x| x != i);
        g.orden.push(i);
        g.mapa.insert(i, l);
        let tope = self.tope.load(Ordering::Relaxed);
        // Fuera las más viejas hasta caber (la última, la que se acaba de pedir, se queda siempre).
        loop {
            let total: usize = g.mapa.values().map(|l| memoria_de(l)).sum();
            if total <= tope || g.orden.len() <= 1 {
                break;
            }
            let v = g.orden.remove(0);
            g.mapa.remove(&v);
        }
    }

    fn tocar(&self, i: usize) -> Option<Arc<Lista>> {
        let mut g = self.listas.lock().unwrap();
        let l = g.mapa.get(&i).cloned()?;
        g.orden.retain(|&x| x != i);
        g.orden.push(i);
        Some(l)
    }
}

impl Documento {
    /// La lista de dibujo de la página `i` (de la caché, o interpretándola).
    pub fn lista_de_dibujo(&self, i: usize) -> Resultado<Arc<Lista>> {
        let c = &self.dibujo;
        if let Some(l) = c.tocar(i) {
            return Ok(l);
        }
        let celda = c.haciendo.lock().unwrap().entry(i).or_insert_with(|| Arc::new(OnceLock::new())).clone();
        let r = celda
            .get_or_init(|| {
                let p = self.pagina(i).ok_or(Error::Formato("no existe esa página".into()))?;
                if self.necesita_clave {
                    return Err(Error::Clave);
                }
                let capas = c.capas.get_or_init(|| interprete::Capas::leer(self));
                let mut it = interprete::Interprete::nuevo(self, c, capas);
                it.pagina(p, true)?;
                Ok(Arc::new(it.lista))
            })
            .clone();
        c.haciendo.lock().unwrap().remove(&i);
        let l = r?;
        if !self.cancelado() {
            c.guardar(i, l.clone());
        }
        Ok(l)
    }
}

impl Documento {
    /// La memoria que ocupa ahora lo guardado del dibujo (listas de páginas e imágenes ya decodificadas).
    pub fn dibujo_topes_de_pagina(&self, ms: u64, bytes: usize) {
        self.dibujo.poner_topes_de_pagina(ms, bytes);
    }

    pub fn dibujo_memoria(&self) -> usize {
        self.dibujo.memoria()
    }
}

/// Lo que sale de pintar.
#[derive(Debug, Default, Clone)]
pub struct Informe {
    pub avisos: u32,
    pub ordenes: usize,
    pub pintadas: usize,
    pub cancelado: bool,
}

/// Pinta la página `i` en `destino` (RGBA premultiplicado, `ancho`×`alto`, como el ARGB_8888 de Android).
/// `disp`: de la vista (puntos desde arriba a la izquierda de lo que se ve, ya girado) a los píxeles.
/// `fondo`: con qué se llena antes (blanco, como el papel), o `None` para dejar lo que haya.
pub fn dibujar(doc: &Documento, i: usize, disp: M, ancho: u32, alto: u32, destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>) -> Resultado<Informe> {
    dibujar_con(doc, i, disp, ancho, alto, destino, fondo, cancelar, true)
}

/// [dibujar] eligiendo las **letras finas** (`fino`: posición a 1/16 de píxel, para una hoja entera que luego se verá
/// ampliada) o las normales (las teselas: 1/8 de píxel, menos posiciones). La cobertura de los glifos es exacta en las dos
/// (ver [cobertura]).
#[allow(clippy::too_many_arguments)]
pub fn dibujar_con(doc: &Documento, i: usize, disp: M, ancho: u32, alto: u32, destino: &mut [u8], fondo: Option<[u8; 4]>, cancelar: Option<&AtomicBool>, fino: bool) -> Resultado<Informe> {
    if ancho == 0 || alto == 0 || destino.len() < ancho as usize * alto as usize * 4 {
        return Err(Error::Formato("tamaño de dibujo no válido".into()));
    }
    let lista = doc.lista_de_dibujo(i)?;
    let n = ancho as usize * alto as usize * 4;
    let dest = &mut destino[..n];
    // La página es un grupo de transparencia sobre el papel (11.4.7): se pinta sobre transparente y luego se pone
    // encima del fondo; si no, los modos de mezcla (Multiply, Difference...) mezclarían con el papel blanco.
    if fondo.is_some() {
        dest.fill(0);
    }
    let pintadas = {
        let mut pm = tiny_skia::PixmapMut::from_bytes(dest, ancho, alto).ok_or(Error::Formato("tamaño de dibujo no válido".into()))?;
        let mut l = pintor::Lienzo::nuevo(doc, disp, ancho, alto, cancelar);
        l.fino = fino;
        l.pintar(&lista, &mut pm);
        l.pintadas
    };
    if let Some(f) = fondo {
        poner_fondo(dest, f);
    }
    let mut avisos = lista.avisos;
    for &k in lista.imagenes() {
        if let Some(lista::Orden::Imagen { img, .. }) = lista.ordenes.get(k as usize) {
            avisos |= *img.avisos.lock().unwrap();
        }
    }
    let cancelado = cancelar.map(|c| c.load(Ordering::Relaxed)).unwrap_or(false) || doc.cancelado();
    Ok(Informe { avisos, ordenes: lista.ordenes.len(), pintadas, cancelado })
}

/// `x·k/255` redondeado (exacto para `x`, `k` ≤ 255) sin dividir.
#[inline(always)]
fn div255(v: u32) -> u32 {
    let v = v + 128;
    (v + (v >> 8)) >> 8
}

/// Pone el papel `f` (RGBA sin premultiplicar) **debajo** de lo pintado (premultiplicado): donde no hay tinta se copia
/// tal cual; donde la hay a medias, «destino sobre fondo». Era la quinta parte del tiempo de una tesela de un plano; desde
/// dic-2026 va sin saltos y vectorizado ([rapido::papel_debajo]), con el mismo resultado bit a bit.
fn poner_fondo(dest: &mut [u8], f: [u8; 4]) {
    let fa = f[3] as u32;
    let bg = [div255(f[0] as u32 * fa), div255(f[1] as u32 * fa), div255(f[2] as u32 * fa), fa];
    rapido::papel_debajo(dest, bg.map(|v| v as u8));
}

/// Una página entera a `escala` píxeles por punto (para pruebas, miniaturas y el banco).
pub fn dibujar_pagina(doc: &Documento, i: usize, escala: f64) -> Resultado<(u32, u32, Vec<u8>, Informe)> {
    let p = doc.pagina(i).ok_or(Error::Formato("no existe esa página".into()))?;
    let (w, h) = p.tamano();
    let ancho = ((w * escala).round() as u32).clamp(1, 20_000);
    let alto = ((h * escala).round() as u32).clamp(1, 20_000);
    let mut v = vec![0u8; ancho as usize * alto as usize * 4];
    let inf = dibujar(doc, i, [escala, 0.0, 0.0, escala, 0.0, 0.0], ancho, alto, &mut v, Some([255, 255, 255, 255]), None)?;
    Ok((ancho, alto, v, inf))
}
