//! **El dibujo de las hojas con el motor propio** (Android `44f5afd6`,
//! `pdf/nativo/PdfDibujo.kt`; el usuario: «que los PDFs se muestren ya no
//! como imagenes sino como normalmente se ven los PDFs, como letra,
//! lineas…»).
//!
//! El motor (`librerias/lector-pdf/src/dibujo`) interpreta cada hoja **una
//! vez** a una lista de dibujo y la pinta **a la resolucion que se pida**:
//! una hoja entera o un trozo a cualquier aumento, siempre nitido (las letras
//! y las lineas se vuelven a trazar, no se estira una foto). Lo usa
//! `pindesk_pdf::Documento::renderizar` y `renderizar_trozo`, y por ellos el
//! lector, las miniaturas, lo anotado y el asistente.
//!
//! **Dos modos** (Ajustes → General → Rendimiento → «PDF: dibujo ligero»,
//! la regla de [`fijar_politica`]):
//! - **Nitido** (el de fabrica): el motor propio.
//! - **Ligero**: lo de siempre, `Windows.Data.Pdf` (una imagen por hoja). En
//!   automatico se pone solo en la gama baja; y en las demas, **solo para
//!   una hoja** que pase su presupuesto de ordenes ([`presupuesto`]).
//!
//! El texto, la busqueda y la seleccion son del lector propio en los dos
//! modos: solo cambia quien pinta. **Todo lo que no sale** (la hoja falla,
//! tiene imagenes o fuentes que el motor no cubre, pasa los topes, es
//! demasiado grande) da un [`NoDibuja`] y quien llama sigue con Windows: la
//! red de seguridad. Lo que una hoja no pudo se recuerda en el documento
//! (que se reabre si el archivo cambia) para no volver a probar.
//!
//! **Lo pintado se guarda** por (hoja, tamano, trozo) dentro de
//! [`MEMORIA_DE_IMAGENES`]: volver a una hoja o a un aumento ya visto no
//! vuelve a rasterizar.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, RwLock};

use pixpinpdf::dibujo::lista::aviso;

use crate::{Documento, seguro};

/// Tope duro de una hoja al interpretarla (milisegundos y bytes de su lista
/// de dibujo): los de `docs/integracion.md` de la libreria para el PC.
/// Pasados, la hoja avisa `LIMITE` y se pinta con Windows.
pub const TOPE_MS: u64 = 30_000;
pub const TOPE_LISTA: usize = 512 << 20;

/// Lo mas grande que se pinta con el motor propio de una vez (en pixeles):
/// mas, con Windows (que ademas tiene su propio tope de 16384 de lado).
pub const MAX_PIXELES: u64 = 64 << 20;

/// Lo que se guarda de lo ya pintado de un documento (bytes RGBA).
pub const MEMORIA_DE_IMAGENES: usize = 48 << 20;

/// Los avisos con los que una hoja va mejor con Windows: una imagen que no
/// se sabe decodificar, una fuente sin incrustar que las sustitutas no
/// cubren (CJK) o el tope de la hoja. Como Android (mas el tope: en el PC no
/// hay presupuesto por memoria del telefono).
pub const AVISOS_PARA_WINDOWS: u32 =
    aviso::JPX | aviso::JBIG2 | aviso::IMAGEN | aviso::FUENTE | aviso::LIMITE;

// ---------------------------------------------------------------------------
// La politica: ligero o nitido

/// La gama del equipo (la de `pindesk_ui::rendimiento`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gama {
    Alta,
    Media,
    Baja,
}

/// **Las ordenes de dibujo que una hoja puede tener** para pintarla con el
/// motor propio en automatico, segun la gama (Android
/// `PdfDibujo.presupuesto`, medido: 287 000 ordenes son ~31 MB de lista y
/// ~0,8 s en una pasada a 1x en un x86 de escritorio; 35 000, un plano
/// corriente, 3,8 MB y ~0,08 s).
pub fn presupuesto(g: Gama) -> usize {
    match g {
        Gama::Alta => 1_500_000,
        Gama::Media => 400_000,
        Gama::Baja => 120_000,
    }
}

/// Lo que se decide en cada hoja.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Politica {
    /// «PDF: dibujo ligero» puesto (a mano o en automatico): todo con
    /// Windows.
    pub ligero: bool,
    /// Desactivada a mano: ninguna hoja pasa a ligera por pesada (solo si
    /// falla).
    pub nitido_elegido: bool,
    pub gama: Gama,
}

impl Default for Politica {
    fn default() -> Self {
        Politica {
            ligero: false,
            nitido_elegido: false,
            gama: Gama::Media,
        }
    }
}

impl Politica {
    /// Si una hoja de `ordenes` ordenes pasa a ligera por pesada.
    pub fn pesada(&self, ordenes: usize) -> bool {
        !self.nitido_elegido && ordenes > presupuesto(self.gama)
    }
}

fn de_fabrica() -> Politica {
    Politica::default()
}

static POLITICA: RwLock<fn() -> Politica> = RwLock::new(de_fabrica);

/// **La regla de la app** para el modo (la lee en cada hoja, asi que cambiar
/// el ajuste vale al momento). Sin fijar (las pruebas): nitido, gama media.
pub fn fijar_politica(regla: fn() -> Politica) {
    *POLITICA.write().unwrap_or_else(|e| e.into_inner()) = regla;
}

/// La politica de ahora.
pub fn politica() -> Politica {
    let regla = *POLITICA.read().unwrap_or_else(|e| e.into_inner());
    regla()
}

/// Si se pinta con Windows (el modo ligero elegido, o automatico en la gama
/// baja).
pub fn ligero() -> bool {
    politica().ligero
}

// ---------------------------------------------------------------------------
// Lo que sale

/// Una hoja o un trozo pintado: RGBA sin premultiplicar (el papel es blanco
/// y opaco, asi que da lo mismo), `ancho` x `alto`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imagen {
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}

/// Por que no se pinto con el motor propio (y entonces, Windows).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoDibuja {
    /// El modo ligero esta puesto, o el lector propio apagado.
    Ligero,
    /// La hoja pasa el presupuesto de su gama (con sus ordenes).
    Pesada(usize),
    /// Tiene lo que el motor no cubre (los avisos).
    NoCubre(u32),
    /// Pide una contrasena que no se tiene.
    Clave,
    /// Un tamano que no vale o demasiado grande.
    Tamano,
    /// La pararon.
    Cancelado,
    /// Fallo el motor (o un panico, en las pruebas y en `dev`).
    Fallo,
}

// ---------------------------------------------------------------------------
// Lo pintado, guardado

/// La clave de un dibujo: la hoja, el tamano en pixeles y el trozo en
/// millonesimas de la hoja (la hoja entera: `[0, 0, 1e6, 1e6]`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Clave {
    pub hoja: usize,
    pub ancho: u32,
    pub alto: u32,
    pub trozo: [u32; 4],
}

impl Clave {
    pub fn de(hoja: usize, ancho: u32, alto: u32, trozo: [f32; 4]) -> Clave {
        let q = |f: f32| (f.clamp(0.0, 1.0) * 1_000_000.0).round() as u32;
        Clave {
            hoja,
            ancho,
            alto,
            trozo: [q(trozo[0]), q(trozo[1]), q(trozo[2]), q(trozo[3])],
        }
    }
}

/// **Lo ya pintado**, por [`Clave`], con tope de bytes: fuera lo menos usado.
#[derive(Debug)]
pub struct Guardadas {
    tope: usize,
    bytes: usize,
    orden: VecDeque<Clave>,
    mapa: HashMap<Clave, Arc<Imagen>>,
}

impl Guardadas {
    pub fn nueva(tope: usize) -> Guardadas {
        Guardadas {
            tope,
            bytes: 0,
            orden: VecDeque::new(),
            mapa: HashMap::new(),
        }
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn len(&self) -> usize {
        self.mapa.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mapa.is_empty()
    }

    pub fn tomar(&mut self, k: &Clave) -> Option<Arc<Imagen>> {
        let img = self.mapa.get(k)?.clone();
        if let Some(i) = self.orden.iter().position(|x| x == k) {
            self.orden.remove(i);
        }
        self.orden.push_back(*k);
        Some(img)
    }

    /// Guarda `img` (una mas grande que todo el tope no se guarda).
    pub fn poner(&mut self, k: Clave, img: Arc<Imagen>) {
        let n = img.rgba.len();
        if n > self.tope {
            return;
        }
        if let Some(vieja) = self.mapa.insert(k, img) {
            self.bytes -= vieja.rgba.len();
            if let Some(i) = self.orden.iter().position(|x| *x == k) {
                self.orden.remove(i);
            }
        }
        self.bytes += n;
        self.orden.push_back(k);
        while self.bytes > self.tope {
            let Some(v) = self.orden.pop_front() else {
                break;
            };
            if let Some(i) = self.mapa.remove(&v) {
                self.bytes -= i.rgba.len();
            }
        }
    }

    pub fn vaciar(&mut self) {
        self.orden.clear();
        self.mapa.clear();
        self.bytes = 0;
    }
}

/// Lo del dibujo que guarda cada documento: lo pintado, las hojas que no se
/// pueden y las ordenes de las ya interpretadas.
pub(crate) struct Estado {
    guardadas: Mutex<Guardadas>,
    no_puede: Mutex<HashSet<usize>>,
    ordenes: Mutex<HashMap<usize, (usize, u32)>>,
}

impl Default for Estado {
    fn default() -> Self {
        Estado {
            guardadas: Mutex::new(Guardadas::nueva(MEMORIA_DE_IMAGENES)),
            no_puede: Mutex::new(HashSet::new()),
            ordenes: Mutex::new(HashMap::new()),
        }
    }
}

pub(crate) fn candado<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

// ---------------------------------------------------------------------------
// Pintar

/// El tamano en pixeles de la hoja entera a `ancho`: el alto, de su
/// proporcion (lo que se ve, ya girado), redondeado y nunca cero.
pub fn alto_para(ancho: u32, ancho_pt: f64, alto_pt: f64) -> Option<u32> {
    (ancho_pt > 0.0 && alto_pt > 0.0 && ancho > 0).then(|| {
        let h = (ancho as f64 * alto_pt / ancho_pt).round();
        (h.clamp(1.0, u32::MAX as f64)) as u32
    })
}

/// La transformacion de la vista (puntos desde arriba a la izquierda de lo
/// que se ve) a los pixeles de un trozo: el trozo `f` (fracciones de la
/// hoja `ancho_pt` x `alto_pt`) cubre `w` x `h` pixeles.
pub fn transformacion(f: [f32; 4], ancho_pt: f64, alto_pt: f64, w: u32, h: u32) -> [f64; 6] {
    let (x0, y0) = (f[0] as f64 * ancho_pt, f[1] as f64 * alto_pt);
    let (tw, th) = (f[2] as f64 * ancho_pt, f[3] as f64 * alto_pt);
    let kx = w as f64 / tw.max(1e-9);
    let ky = h as f64 / th.max(1e-9);
    [kx, 0.0, 0.0, ky, -x0 * kx, -y0 * ky]
}

/// Cuantas franjas para un trozo de `alto` pixeles en `hilos` hilos (Android
/// `regionEnParalelo`: una si es bajito, si no dos por hilo).
pub fn franjas(alto: u32, hilos: usize) -> usize {
    let n = hilos.clamp(1, 4);
    if alto < 256 || n == 1 { 1 } else { n * 2 }
}

impl Documento {
    /// Lo que mide la hoja `i` en puntos (lo que se ve, ya girada).
    pub fn tamano_pt(&self, i: usize) -> Option<(f64, f64)> {
        self.d.pagina(i).map(|p| p.tamano())
    }

    /// **Cuantas ordenes de dibujo** tiene la hoja `i` (interpretandola si no
    /// lo estaba: lo mismo que hara falta para pintarla), o `None`.
    pub fn ordenes(&self, i: usize) -> Option<usize> {
        self.interpretada(i).map(|(n, _)| n)
    }

    /// Las ordenes y los avisos de la lista de la hoja `i` (los de sus
    /// imagenes se saben al pintarlas).
    fn interpretada(&self, i: usize) -> Option<(usize, u32)> {
        if let Some(n) = candado(&self.dibujo.ordenes).get(&i) {
            return Some(*n);
        }
        if self.necesita_clave() || i >= self.paginas() {
            return None;
        }
        let n = seguro(|| {
            self.d
                .lista_de_dibujo(i)
                .ok()
                .map(|l| (l.ordenes.len(), l.avisos))
        })?;
        let mut m = candado(&self.dibujo.ordenes);
        if m.len() > 4096 {
            m.clear();
        }
        m.insert(i, n);
        Some(n)
    }

    /// Si la hoja `i` se pinta con el motor propio (no ligero, no pesada, no
    /// fallo antes). Interpreta la hoja la primera vez.
    pub fn usar_propio(&self, i: usize) -> Result<(), NoDibuja> {
        let p = politica();
        if p.ligero || !crate::disponible() {
            return Err(NoDibuja::Ligero);
        }
        if self.necesita_clave() {
            return Err(NoDibuja::Clave);
        }
        if candado(&self.dibujo.no_puede).contains(&i) {
            return Err(NoDibuja::NoCubre(0));
        }
        let Some((n, avisos)) = self.interpretada(i) else {
            // No se interpreta: no se vuelve a probar (podria costar los
            // segundos del tope cada vez).
            if i < self.paginas() {
                self.no_puede(i);
            }
            return Err(NoDibuja::Fallo);
        };
        // Paso el tope al interpretarla (o una fuente que no se cubre): sin
        // pintarla, ya se sabe.
        if avisos & AVISOS_PARA_WINDOWS != 0 {
            self.no_puede(i);
            return Err(NoDibuja::NoCubre(avisos));
        }
        if p.pesada(n) {
            return Err(NoDibuja::Pesada(n));
        }
        Ok(())
    }

    /// Un fallo del motor en la hoja `i` se recuerda (cancelar, no).
    pub(crate) fn si_falla(&self, i: usize, e: NoDibuja) {
        if e == NoDibuja::Fallo {
            self.no_puede(i);
        }
    }

    pub(crate) fn no_puede(&self, i: usize) {
        let mut s = candado(&self.dibujo.no_puede);
        if s.len() > 4096 {
            s.clear();
        }
        s.insert(i);
    }

    /// **Pinta la hoja `i` en `destino`** (RGBA, `w` x `h`, papel blanco)
    /// con la transformacion `disp` de la vista a los pixeles. Devuelve los
    /// avisos. Sin mirar la politica (eso, [`Documento::usar_propio`]).
    pub fn pintar(
        &self,
        i: usize,
        disp: [f64; 6],
        w: u32,
        h: u32,
        destino: &mut [u8],
        cancelar: Option<&AtomicBool>,
    ) -> Result<u32, NoDibuja> {
        if w == 0 || h == 0 || destino.len() < w as usize * h as usize * 4 {
            return Err(NoDibuja::Tamano);
        }
        if self.necesita_clave() {
            return Err(NoDibuja::Clave);
        }
        let r = seguro(|| {
            Some(pixpinpdf::dibujo::dibujar(
                &self.d,
                i,
                disp,
                w,
                h,
                destino,
                Some([255, 255, 255, 255]),
                cancelar,
            ))
        })
        .ok_or(NoDibuja::Fallo)?;
        match r {
            Ok(inf) if inf.cancelado => Err(NoDibuja::Cancelado),
            Ok(inf) => Ok(inf.avisos),
            Err(pixpinpdf::Error::Cancelado) => Err(NoDibuja::Cancelado),
            Err(pixpinpdf::Error::Clave) => Err(NoDibuja::Clave),
            Err(_) => Err(NoDibuja::Fallo),
        }
    }

    /// **La hoja `i` entera a `ancho` pixeles** (el alto, de su proporcion),
    /// o por que no (y entonces, Windows).
    pub fn dibujar_hoja(&self, i: usize, ancho: u32) -> Result<Arc<Imagen>, NoDibuja> {
        let (pw, ph) = self.tamano_pt(i).ok_or(NoDibuja::Fallo)?;
        let alto = alto_para(ancho, pw, ph).ok_or(NoDibuja::Tamano)?;
        self.dibujar_trozo(i, [0.0, 0.0, 1.0, 1.0], ancho, alto, 1)
    }

    /// **Un trozo de la hoja `i`** (`f`: x, y, ancho y alto en fracciones de
    /// lo que se ve) a `ancho` x `alto` pixeles, nitido a cualquier aumento:
    /// por franjas en `hilos` hilos a la vez si es alto (la lista de la hoja
    /// se comparte; cada franja solo rasteriza lo suyo). Lo ya pintado sale
    /// de lo guardado.
    pub fn dibujar_trozo(
        &self,
        i: usize,
        f: [f32; 4],
        ancho: u32,
        alto: u32,
        hilos: usize,
    ) -> Result<Arc<Imagen>, NoDibuja> {
        if ancho == 0
            || alto == 0
            || ancho as u64 * alto as u64 > MAX_PIXELES
            || !(f[2] > 0.0 && f[3] > 0.0)
            || f.iter().any(|x| !x.is_finite())
        {
            return Err(NoDibuja::Tamano);
        }
        self.usar_propio(i)?;
        let clave = Clave::de(i, ancho, alto, f);
        if let Some(img) = candado(&self.dibujo.guardadas).tomar(&clave) {
            return Ok(img);
        }
        let (pw, ph) = self.tamano_pt(i).ok_or(NoDibuja::Fallo)?;
        let disp = transformacion(f, pw, ph, ancho, alto);
        let fila = ancho as usize * 4;
        let mut rgba = Vec::new();
        rgba.try_reserve_exact(fila * alto as usize)
            .map_err(|_| NoDibuja::Tamano)?;
        rgba.resize(fila * alto as usize, 0);
        let n = franjas(alto, hilos);
        let avisos = if n == 1 {
            self.pintar(i, disp, ancho, alto, &mut rgba, None)
                .inspect_err(|e| self.si_falla(i, *e))?
        } else {
            // Cada franja, en su trozo del bufer: la misma transformacion,
            // corrida hacia arriba lo que empieza la franja.
            let mut partes = Vec::with_capacity(n);
            let mut resto: &mut [u8] = &mut rgba;
            for k in 0..n {
                let r0 = alto as usize * k / n;
                let r1 = alto as usize * (k + 1) / n;
                let (esta, sigue) = resto.split_at_mut((r1 - r0) * fila);
                partes.push((r0, r1 - r0, esta));
                resto = sigue;
            }
            let cancelar = AtomicBool::new(false);
            let hechos: Vec<Result<u32, NoDibuja>> = std::thread::scope(|s| {
                let cancelar = &cancelar;
                let tareas: Vec<_> = partes
                    .into_iter()
                    .filter(|(_, filas, _)| *filas > 0)
                    .map(|(r0, filas, buf)| {
                        let mut d = disp;
                        d[5] -= r0 as f64;
                        s.spawn(move || {
                            let r = self.pintar(i, d, ancho, filas as u32, buf, Some(cancelar));
                            if r.is_err() {
                                cancelar.store(true, std::sync::atomic::Ordering::Relaxed);
                            }
                            r
                        })
                    })
                    .collect();
                tareas
                    .into_iter()
                    .map(|t| t.join().unwrap_or(Err(NoDibuja::Fallo)))
                    .collect()
            });
            let mut avisos = 0;
            for h in hechos {
                avisos |= h.inspect_err(|e| self.si_falla(i, *e))?;
            }
            avisos
        };
        if avisos & AVISOS_PARA_WINDOWS != 0 {
            self.no_puede(i);
            return Err(NoDibuja::NoCubre(avisos));
        }
        let img = Arc::new(Imagen { ancho, alto, rgba });
        candado(&self.dibujo.guardadas).poner(clave, img.clone());
        Ok(img)
    }

    /// Suelta lo pintado guardado (con poca memoria).
    pub fn soltar_dibujos(&self) {
        candado(&self.dibujo.guardadas).vaciar();
    }

    /// Los bytes de lo pintado guardado.
    pub fn memoria_de_dibujos(&self) -> usize {
        candado(&self.dibujo.guardadas).bytes()
    }
}
