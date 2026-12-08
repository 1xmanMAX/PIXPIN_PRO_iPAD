//! **Lo rapido de un PDF largo, con el lector propio** (Android `f5ab4412`,
//! `pdf/nativo/PdfRapido.kt`): cuantas hojas tiene y cuanto mide cada una,
//! su indice (marcadores), el texto de cada hoja con la caja de cada palabra
//! y buscar en todo el documento, **sin leer el archivo entero** y sin
//! abrirlo con `Windows.Data.Pdf`. El lector es `librerias/lector-pdf`, el
//! mismo de Android (ver `librerias/SINCRONIA.md`).
//!
//! **Todo devuelve `None` si no se puede** (el archivo no se entiende, tiene
//! contrasena, se apago el lector con [`desactivar`]...): quien llama sigue
//! entonces por el camino de siempre (`pindesk_pdf::texto`, `vistazo`,
//! Windows).
//!
//! **Dibujar las hojas** (Android `44f5afd6`, [`dibujo`]): con el motor
//! propio, nitido a cualquier aumento; Windows queda como «dibujo ligero» y
//! como red si el motor no puede. **Los escaneados** (Android `17fd5876`,
//! [`ocr`]): lo que lee el OCR se guarda en el lector y la hoja tiene texto.
//! **Uno con solo contrasena de propietario** (Android `4bb94442`) abre con
//! la vacia y se lee como uno plano ([`Documento::se_lee`]). **Tomar del
//! PDF** (Android `94caf066`, [`tomar`]): elegir una formula, una grafica o
//! una imagen y llevarsela en SVG, PDF, PNG, la original o el texto.
//!
//! **Los abiertos se guardan** (los ultimos [`ABIERTOS`], por ruta, tamano y
//! fecha): abrir es leer el final del archivo y su indice, pero el indice de
//! busqueda y lo leido viven en el documento abierto. Un archivo grande se
//! proyecta en memoria, y en Windows un archivo proyectado no se puede
//! recortar ni sustituir: por eso los proyectados se sueltan solos tras
//! [`SUELTA`] sin usarse, y [`soltar`] los suelta ya (antes de escribir
//! encima). Y nunca se escribe encima de un PDF que se pueda estar leyendo:
//! [`sustituir`] y [`escribir_encima`] apartan el de antes (Android
//! `57584116`). Donde no conviene proyectar (una unidad de red), la regla de
//! [`proyectar_si`] dice que se lea entero.
//!
//! **Buscar** arma el indice de todas las hojas una vez (en paralelo, con
//! [`hilos_para`] hilos) y lo guarda comprimido en la carpeta que se le da
//! (uno por documento, por su huella): la segunda busqueda, tambien tras
//! reiniciar, es inmediata.

#![forbid(unsafe_code)]

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{Duration, Instant, SystemTime};

use pixpinpdf::Documento as Lector;

pub mod dibujo;
pub mod niveles;
pub mod ocr;
pub mod sustituir;
pub mod teselas;
pub mod tomar;

pub use sustituir::{barrer_apartados, escribir_encima, sustituir};

/// Cuantos documentos se tienen abiertos a la vez (como Android).
pub const ABIERTOS: usize = 3;

/// Tras cuanto sin usarse se suelta un documento proyectado.
pub const SUELTA: Duration = Duration::from_secs(20);

/// DIP (1/96 de pulgada, lo que mide `PdfPage.Size`) por punto del PDF.
const DIP_POR_PUNTO: f64 = 96.0 / 72.0;

/// Lo mas que se busca de una vez si no se dice.
pub const MAX_ACIERTOS: usize = 2_000;

/// Lo que se marca con una caja `[x0, y0, x1, y1]` en fracciones de lo que se
/// ve de la hoja (0..1 desde arriba a la izquierda, ya girada).
pub type Caja = [f32; 4];

/// Una hoja: lo que se ve (la `CropBox` cortada con la `MediaBox`), en
/// puntos y ya girado, y su giro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Geometria {
    pub ancho: f64,
    pub alto: f64,
    pub crop: [f64; 4],
    pub media: [f64; 4],
    pub giro: i32,
    /// El `/UserUnit` (1 casi siempre).
    pub unidad: f64,
}

/// Un renglon, con su caja y las de sus palabras.
#[derive(Debug, Clone, PartialEq)]
pub struct Renglon {
    pub texto: String,
    pub caja: Caja,
    /// El tamano de su letra, en fracciones del alto de la hoja.
    pub letra: f64,
    pub negrita: bool,
    pub palabras: Vec<(String, Caja)>,
    /// El parrafo al que pertenece (en orden de lectura).
    pub parrafo: usize,
}

/// El texto de una hoja en orden de lectura: lo que mide (puntos) y sus
/// renglones.
#[derive(Debug, Clone, PartialEq)]
pub struct Hoja {
    pub ancho: f64,
    pub alto: f64,
    pub renglones: Vec<Renglon>,
}

/// Un acierto: la hoja (desde 0), el renglon donde empieza y lo que hay que
/// resaltar (una caja por renglon que toque).
#[derive(Debug, Clone, PartialEq)]
pub struct Acierto {
    pub pagina: usize,
    pub renglon: String,
    pub cajas: Vec<Caja>,
}

/// Un marcador del indice del PDF: su titulo, la hoja (desde 0) y a que
/// altura, de 0 (arriba) a 1.
#[derive(Debug, Clone, PartialEq)]
pub struct Marcador {
    pub titulo: String,
    pub pagina: usize,
    pub alto: f64,
}

/// Un fallo del lector (incluso un panico, en las pruebas y en `dev`) da
/// `None`: se sigue por lo de siempre.
fn seguro<T>(f: impl FnOnce() -> Option<T>) -> Option<T> {
    catch_unwind(AssertUnwindSafe(f)).ok().flatten()
}

// ---------------------------------------------------------------------------
// Un documento abierto

/// **Un PDF abierto con el lector propio.** Se comparte (`Arc`) entre hilos.
pub struct Documento {
    d: Lector,
    proyectado: bool,
    /// Lo pintado y lo que no se pudo pintar ([`dibujo`]).
    dibujo: dibujo::Estado,
    /// La ultima hoja preparada para tomar de ella ([`tomar`]).
    tomar: tomar::Ultima,
}

impl Documento {
    /// Abre `ruta` (la que hay que leer de verdad: con contrasena, su copia en
    /// claro). Hasta `pixpinpdf::documento::LEER_ENTERO` se lee entero; mas
    /// grande se proyecta si `proyectar` lo deja y si no se lee entero.
    pub fn abrir(ruta: &Path, proyectar: bool) -> Option<Documento> {
        seguro(|| {
            let largo = std::fs::metadata(ruta).ok()?.len();
            if largo < 8 {
                return None;
            }
            let grande = largo > pixpinpdf::documento::LEER_ENTERO;
            let (d, proyectado) = if grande && proyectar {
                (Lector::abrir(ruta.to_str()?, None).ok()?, true)
            } else {
                (
                    Lector::desde_bytes(std::fs::read(ruta).ok()?, None).ok()?,
                    false,
                )
            };
            // Los topes duros de una hoja (tiempo y lista), los del PC.
            d.dibujo_topes_de_pagina(dibujo::TOPE_MS, dibujo::TOPE_LISTA);
            (d.num_paginas() > 0).then_some(Documento {
                d,
                proyectado,
                dibujo: dibujo::Estado::default(),
                tomar: tomar::Ultima::default(),
            })
        })
    }

    pub fn paginas(&self) -> usize {
        self.d.num_paginas()
    }

    /// Si el indice del archivo no valia y se reconstruyo recorriendolo
    /// (entonces se prefiere lo de siempre para contar y medir).
    pub fn reparado(&self) -> bool {
        self.d.reconstruido()
    }

    pub fn cifrado(&self) -> bool {
        self.d.cifrado
    }

    /// Cifrado con una contrasena que no se tiene: se cuentan las hojas, pero
    /// no se lee el texto.
    pub fn necesita_clave(&self) -> bool {
        self.d.necesita_clave
    }

    /// **Cifrado, pero abierto con la contrasena vacia** (solo tiene la de
    /// propietario: «no imprimir», «no copiar»…). Android `4bb94442`: se lee,
    /// se busca y va a la nube como uno plano. Un `/Encrypt` roto cuenta
    /// como [`Documento::necesita_clave`] en el lector, asi que es de fiar.
    pub fn abre_sin_clave(&self) -> bool {
        self.cifrado() && !self.necesita_clave()
    }

    /// Si su texto se puede leer: sin cifrar o [`Documento::abre_sin_clave`].
    pub fn se_lee(&self) -> bool {
        !self.necesita_clave()
    }

    /// Si esta proyectado en memoria (y no leido entero).
    pub fn proyectado(&self) -> bool {
        self.proyectado
    }

    /// Lo que mide cada hoja.
    pub fn geometria(&self) -> Vec<Geometria> {
        self.d
            .paginas()
            .iter()
            .map(|p| {
                let (ancho, alto) = p.tamano();
                Geometria {
                    ancho,
                    alto,
                    crop: p.crop,
                    media: p.media,
                    giro: p.rotacion,
                    unidad: p.unidad,
                }
            })
            .collect()
    }

    /// **Las medidas como las da Windows** (`PdfPage.Size`, en DIP: lo que
    /// se ve, girado). `None` si alguna lleva un `/UserUnit` (Windows no se
    /// sabe si lo aplica) o el indice se reconstruyo: entonces, Windows.
    pub fn medidas_dip(&self) -> Option<Vec<(f32, f32)>> {
        if self.reparado() {
            return None;
        }
        self.geometria()
            .into_iter()
            .map(|g| {
                let (w, h) = (g.ancho * DIP_POR_PUNTO, g.alto * DIP_POR_PUNTO);
                ((g.unidad - 1.0).abs() < 1e-9
                    && w > 0.0
                    && h > 0.0
                    && w.is_finite()
                    && h.is_finite())
                .then_some((w as f32, h as f32))
            })
            .collect()
    }

    /// **El texto de la hoja `i`** en renglones con sus palabras y cajas, en
    /// orden de lectura (del indice de busqueda si ya esta hecho).
    pub fn hoja(&self, i: usize) -> Option<Hoja> {
        if i >= self.paginas() || self.necesita_clave() {
            return None;
        }
        seguro(|| {
            let t = self.d.texto_de_pagina(i).ok()?;
            Some(hoja_de(&t))
        })
    }

    /// El texto seguido de la hoja `i`: los renglones de un parrafo con un
    /// salto, los parrafos con una linea en blanco y las palabras partidas
    /// con guion, unidas.
    pub fn texto(&self, i: usize) -> Option<String> {
        if i >= self.paginas() || self.necesita_clave() {
            return None;
        }
        seguro(|| Some(self.d.texto_de_pagina(i).ok()?.texto_corrido()))
    }

    /// **Prepara la busqueda** (o lee su indice de `dir`): las hojas
    /// indexadas, o `None` si no se pudo (o se cancelo).
    pub fn indexar(&self, dir: Option<&Path>, hilos: usize) -> Option<usize> {
        if self.necesita_clave() {
            return None;
        }
        seguro(|| {
            self.d.seguir();
            let ix = self.d.indexar(dir, hilos.max(1)).ok()?;
            Some(ix.num_paginas())
        })
    }

    /// **Busca** `q` en todo el documento (sin mayusculas ni tildes),
    /// indexandolo si hace falta. Como mucho `max` aciertos.
    pub fn buscar(
        &self,
        q: &str,
        dir: Option<&Path>,
        hilos: usize,
        max: usize,
    ) -> Option<Vec<Acierto>> {
        self.indexar(dir, hilos)?;
        seguro(|| {
            let v = self.d.buscar(q, dir, hilos.max(1), max.max(1)).ok()?;
            Some(
                v.into_iter()
                    .map(|a| Acierto {
                        pagina: a.pagina,
                        renglon: a.renglon,
                        cajas: a.cajas,
                    })
                    .collect(),
            )
        })
    }

    /// Las palabras del documento entero (indexandolo si hace falta): cero es
    /// un escaneo sin capa de texto.
    pub fn palabras(&self, dir: Option<&Path>, hilos: usize) -> Option<usize> {
        if self.necesita_clave() {
            return None;
        }
        seguro(|| {
            self.d.seguir();
            Some(self.d.indexar(dir, hilos.max(1)).ok()?.palabras())
        })
    }

    /// Por que hoja va el indice que se esta armando.
    pub fn progreso(&self) -> usize {
        self.d.progreso()
    }

    /// Para el indice que se esta armando (si lo paran).
    pub fn cancelar(&self) {
        self.d.cancelar();
    }

    /// **Los marcadores del indice** que apuntan a una hoja, en orden de
    /// lectura, como mucho `tope`.
    pub fn marcadores(&self, tope: usize) -> Option<Vec<Marcador>> {
        seguro(|| {
            Some(
                self.d
                    .indice_documento()
                    .into_iter()
                    .filter_map(|e| {
                        Some(Marcador {
                            titulo: e.titulo.trim().to_string(),
                            pagina: e.pagina?,
                            alto: e.alto.unwrap_or(0.0).clamp(0.0, 1.0),
                        })
                    })
                    .take(tope)
                    .collect(),
            )
        })
    }
}

/// Un texto de hoja del lector, en fracciones de lo que se ve.
fn hoja_de(t: &pixpinpdf::TextoDePagina) -> Hoja {
    let (w, h) = (t.ancho.max(1e-9), t.alto.max(1e-9));
    let fr = |c: &[f64; 4]| -> Caja {
        [
            (c[0] / w) as f32,
            (c[1] / h) as f32,
            (c[2] / w) as f32,
            (c[3] / h) as f32,
        ]
    };
    Hoja {
        ancho: t.ancho,
        alto: t.alto,
        renglones: t
            .lineas
            .iter()
            .map(|l| Renglon {
                texto: l.texto.clone(),
                caja: fr(&l.caja),
                letra: l.tam / h,
                negrita: l.negrita,
                palabras: l
                    .palabras
                    .iter()
                    .map(|p| (p.texto.clone(), fr(&p.caja)))
                    .collect(),
                parrafo: l.bloque,
            })
            .collect(),
    }
}

impl Hoja {
    /// **La hoja como texto con la caja de cada letra** (lo que usan buscar,
    /// marcar y el agente en el PC, `pindesk_pdf::texto::PaginaDeTexto`): los
    /// renglones con un salto, las palabras con un blanco (sin caja) y cada
    /// letra con su parte de la caja de su palabra, a partes iguales.
    pub fn letras(&self) -> (String, Vec<Option<Caja>>) {
        let mut texto = String::new();
        let mut cajas = Vec::new();
        for (k, r) in self.renglones.iter().enumerate() {
            if k > 0 {
                texto.push('\n');
                cajas.push(None);
            }
            for (j, (p, c)) in r.palabras.iter().enumerate() {
                if j > 0 {
                    texto.push(' ');
                    cajas.push(None);
                }
                let n = p.chars().count().max(1) as f32;
                let paso = (c[2] - c[0]) / n;
                for (i, letra) in p.chars().enumerate() {
                    let x0 = c[0] + paso * i as f32;
                    texto.push(letra);
                    cajas.push(Some([x0, c[1], x0 + paso, c[3]]));
                }
            }
        }
        (texto, cajas)
    }
}

// ---------------------------------------------------------------------------
// Los abiertos

struct Abierto {
    ruta: PathBuf,
    clave: (u64, Option<SystemTime>),
    doc: Option<Arc<Documento>>,
    uso: Instant,
}

static ABIERTOS_AHORA: Mutex<Vec<Abierto>> = Mutex::new(Vec::new());
static APAGADO: AtomicBool = AtomicBool::new(false);
static VIGIA: AtomicBool = AtomicBool::new(false);
static PROYECTAR: RwLock<fn(&Path) -> bool> = RwLock::new(siempre);

fn siempre(_: &Path) -> bool {
    true
}

fn abiertos() -> std::sync::MutexGuard<'static, Vec<Abierto>> {
    ABIERTOS_AHORA.lock().unwrap_or_else(|e| e.into_inner())
}

/// **La regla para proyectar** un archivo grande en vez de leerlo entero (en
/// Windows, solo si esta en un disco del equipo: ver `pindesk_pdf::vistazo`).
pub fn proyectar_si(regla: fn(&Path) -> bool) {
    *PROYECTAR.write().unwrap_or_else(|e| e.into_inner()) = regla;
}

/// Si el lector propio se usa (no si se apago con [`desactivar`] o con la
/// variable `PINDESK_SIN_LECTOR_PDF`, para volver a lo de siempre).
pub fn disponible() -> bool {
    !APAGADO.load(Ordering::Relaxed) && std::env::var_os("PINDESK_SIN_LECTOR_PDF").is_none()
}

/// Apaga (o enciende) el lector propio: todo da `None` y se sigue por lo de
/// siempre. Cierra los abiertos.
pub fn desactivar(apagado: bool) {
    APAGADO.store(apagado, Ordering::Relaxed);
    cerrar_todos();
}

fn clave_de(ruta: &Path) -> Option<(u64, Option<SystemTime>)> {
    let m = std::fs::metadata(ruta).ok()?;
    m.is_file().then(|| (m.len(), m.modified().ok()))
}

/// **El documento de `ruta`**, abierto (o el que ya estaba), o `None` si no
/// se puede. Un fallo se recuerda (hasta que el archivo cambie).
pub fn abierto(ruta: &Path) -> Option<Arc<Documento>> {
    if !disponible() {
        return None;
    }
    let clave = clave_de(ruta)?;
    let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    {
        let mut v = abiertos();
        if let Some(i) = v.iter().position(|a| a.ruta == ruta && a.clave == clave) {
            let mut a = v.remove(i);
            a.uso = Instant::now();
            let doc = a.doc.clone();
            v.push(a);
            return doc;
        }
    }
    let proyectar = *PROYECTAR.read().unwrap_or_else(|e| e.into_inner());
    let doc = Documento::abrir(&ruta, proyectar(&ruta)).map(Arc::new);
    let proyectado = doc.as_ref().is_some_and(|d| d.proyectado());
    let mut v = abiertos();
    if let Some(ya) = v.iter().find(|a| a.ruta == ruta && a.clave == clave) {
        return ya.doc.clone();
    }
    // Lo de antes del mismo archivo (cambio), fuera.
    v.retain(|a| a.ruta != ruta);
    v.push(Abierto {
        ruta,
        clave,
        doc: doc.clone(),
        uso: Instant::now(),
    });
    while v.len() > ABIERTOS {
        v.remove(0);
    }
    drop(v);
    if proyectado {
        vigilar();
    }
    doc
}

/// El hilo que suelta los proyectados que no se usan; se va solo cuando no
/// queda ninguno.
fn vigilar() {
    if VIGIA.swap(true, Ordering::AcqRel) {
        return;
    }
    let lanzado = std::thread::Builder::new()
        .name("pdf-rapido-suelta".into())
        .spawn(|| {
            loop {
                std::thread::sleep(Duration::from_secs(5));
                let mut v = abiertos();
                v.retain(|a| {
                    !(a.doc.as_ref().is_some_and(|d| d.proyectado()) && a.uso.elapsed() >= SUELTA)
                });
                let queda = v
                    .iter()
                    .any(|a| a.doc.as_ref().is_some_and(|d| d.proyectado()));
                drop(v);
                // Lo apartado por `sustituir` que ya no esta proyectado.
                barrer_apartados();
                if !queda {
                    VIGIA.store(false, Ordering::Release);
                    return;
                }
            }
        });
    if lanzado.is_err() {
        VIGIA.store(false, Ordering::Release);
    }
}

/// **Suelta** lo abierto de `ruta` (antes de escribir encima: en Windows un
/// archivo proyectado no se deja sustituir).
pub fn soltar(ruta: &Path) {
    let ruta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    abiertos().retain(|a| a.ruta != ruta);
    barrer_apartados();
}

/// Cierra todos los abiertos (al bajar la memoria, en las pruebas).
pub fn cerrar_todos() {
    abiertos().clear();
    barrer_apartados();
}

// ---------------------------------------------------------------------------
// Atajos para la app

/// **Cuantas hojas** tiene, sin abrir ninguna. `None` si no se sabe o si hubo
/// que reconstruir su indice (que lo cuente lo de siempre).
pub fn paginas(ruta: &Path) -> Option<usize> {
    abierto(ruta).filter(|d| !d.reparado()).map(|d| d.paginas())
}

/// **Las medidas de todas las hojas como las daria Windows** (DIP), sin
/// abrir ninguna.
pub fn medidas(ruta: &Path) -> Option<Vec<(f32, f32)>> {
    abierto(ruta)?.medidas_dip()
}

/// Los marcadores del indice del PDF, o `None` si no se puede.
pub fn marcadores(ruta: &Path, tope: usize) -> Option<Vec<Marcador>> {
    let d = abierto(ruta)?;
    if d.necesita_clave() {
        return None;
    }
    d.marcadores(tope)
}

/// **El texto de las primeras `hasta` hojas**, cada una en orden de lectura
/// y con las palabras partidas con guion unidas. `None` si no se puede o si
/// pide contrasena (que decida lo de siempre: el texto de un documento con
/// contrasena no sale del visor). Uno con solo contrasena de propietario si
/// se lee ([`Documento::abre_sin_clave`], Android `4bb94442`).
pub fn textos(ruta: &Path, hasta: usize) -> Option<Vec<String>> {
    let d = abierto(ruta).filter(|d| d.se_lee())?;
    (0..hasta.min(d.paginas())).map(|i| d.texto(i)).collect()
}

/// Las palabras del documento entero (la velocidad de la lectura
/// automatica), o `None`.
pub fn palabras(ruta: &Path, hilos: usize) -> Option<usize> {
    abierto(ruta)?.palabras(None, hilos).filter(|n| *n > 0)
}

/// **Cuantos hilos** para sacar el texto de todas las hojas a la vez, con la
/// memoria del equipo en MB (0 si no se sabe): uno con poca memoria, dos con
/// menos de 6 GB y hasta cuatro con mas (cada hilo tiene una hoja
/// descomprimida en la mano). La misma regla que Android.
pub fn hilos_para(memoria_mb: u64, poca_memoria: bool, nucleos: usize) -> usize {
    let nucleos = nucleos.max(1);
    if poca_memoria || (1..3_000).contains(&memoria_mb) {
        1
    } else if memoria_mb < 6_000 {
        nucleos.min(2)
    } else {
        nucleos.min(4)
    }
}

/// [`hilos_para`] con los nucleos de este equipo.
pub fn hilos_del_equipo(memoria_mb: u64) -> usize {
    let nucleos = std::thread::available_parallelism().map_or(1, |n| n.get());
    hilos_para(memoria_mb, false, nucleos)
}

/// **Si manda la busqueda rapida** (Android `LecturaDeHojas.buscar`): sus
/// aciertos valen si los hay, o si el documento tiene texto (no esta, de
/// verdad); en un escaneo sin capa de texto se sigue con el OCR hoja a hoja.
pub fn manda_la_rapida(aciertos: Option<&[Acierto]>, hay_texto: bool) -> bool {
    aciertos.is_some_and(|a| !a.is_empty() || hay_texto)
}

#[cfg(test)]
mod pruebas;
