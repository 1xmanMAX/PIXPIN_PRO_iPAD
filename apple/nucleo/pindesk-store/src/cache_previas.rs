//! **Las vistas previas de las fotos, guardadas en disco** (9-nov-2026, P6
//! de `docs/investigacion/2026-11-09-telegram-tecnicas.md`).
//!
//! Abrir un chat con fotos descomprimia cada JPEG otra vez (decenas de
//! milisegundos cada una en un i3) aunque ya se hubiera visto ayer, y cada
//! burbuja salia como un recuadro hasta tenerla. Telegram guarda cada
//! miniatura a su tamano y, mientras llega, ensena un borroso diminuto que
//! viaja con sus medidas. Aqui igual:
//!
//! - `<raiz>/.cache/previas/<huella>.bin`, con la huella de la ruta, su
//!   fecha, su tamano y el lado de la previa: si la foto cambia, su previa
//!   vieja ya no se encuentra (y la poda la acaba tirando).
//! - Dentro ([`codificar`]): una cabecera con las medidas de la foto entera
//!   y las de la previa, la ruta (para confirmar), un borroso de 16 de lado
//!   como mucho y los pixeles RGBA de la previa, tal cual (leerlos es copiar;
//!   comprimirlos costaria lo que se quiere ahorrar). Una suma al final de la
//!   cabecera descubre un fichero estropeado.
//! - Se escribe en un temporal y se renombra: nunca hay uno a medias.
//! - **La poda** ([`CachePrevias::podar`]) tira lo que hace mas que no se lee
//!   (cada lectura le pone la fecha de ahora) hasta quedar por debajo del
//!   tope, en un hilo aparte ([`CachePrevias::podar_en_segundo_plano`]).
//! - **Las medidas y el borroso de cada foto** en un indice pequeno
//!   (`medidas.idx`), por ruta: [`medidas`] da el tamano de una foto sin
//!   abrirla (para colocar lo dibujado encima al abrir un chat) y
//!   [`CachePrevias::borroso`] lo que se ensena mientras llega la previa.
//!
//! - **La escalera de tamanos** (10-dic-2026, Android 0.282
//!   `EscaleraDeTamanos`, la de Telegram): cada vista pide el lado que
//!   ocupa y se le da el peldano mas pequeno que llega ([`PELDANOS`],
//!   [`peldano_para`]). Asi el panel, la galeria, las tareas y las burbujas
//!   comparten pocas previas por foto en vez de una por cada tamano.
//! - **La limpieza diaria** ([`CachePrevias::limpieza_diaria`], Android
//!   `CacheEnDisco.limpiezaDiaria`): una vez al dia como mucho, fuera lo que
//!   no se ha leido en un mes, y luego la poda por tamano.
//!
//! `.cache` no viaja: sincronizar solo mueve sus carpetas
//! (`pindesk_sincro::disco::CARPETAS`: `guardados/`, `proyectos/`...), y
//! `guardados.jsonl` no cambia (lo comparte el movil).

use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Donde vive, dentro de la raiz de datos.
pub const CARPETA: [&str; 2] = [".cache", "previas"];
/// El lado mayor del borroso.
pub const LADO_BORROSO: u32 = 16;
/// Lo que empieza cada fichero de previa.
const MAGIA: &[u8; 4] = b"PDPV";
/// Lo que empieza el indice.
const MAGIA_INDICE: &[u8; 4] = b"PDPI";
const VERSION: u8 = 1;
/// Lo que mide la cabecera, sin la ruta.
const CABECERA: usize = 64;
/// El nombre del indice de medidas.
const INDICE: &str = "medidas.idx";
/// Cuantas fotos recuerda el indice como mucho (unos 1,1 KB cada una).
const MAX_EN_EL_INDICE: usize = 8192;
/// Cada cuantas previas escritas se poda.
const PODAR_CADA: u32 = 64;

/// **Los peldanos de la escalera**: los lados mayores que se guardan, de
/// menor a mayor. Los de Android (160, 480, 1280) a la medida del PC: 164
/// es la celda del panel al 200 %, 320 la de las tareas, la galeria y las
/// carpetas, 520 la burbuja del chat (260 al 200 %) y 1280 lo grande.
pub const PELDANOS: [u32; 4] = [164, 320, 520, 1280];

/// **El peldano para una vista de `lado` pixeles** de lado mayor: el mas
/// pequeno que llega. `None` si ninguno llega (se lee a la medida pedida;
/// la vista a pantalla completa se lee del original).
pub fn peldano_para(lado: u32) -> Option<u32> {
    PELDANOS.iter().copied().find(|p| *p >= lado.max(1))
}

/// Lo que no se ha leido en este tiempo se tira en la limpieza diaria (se
/// vuelve a hacer si se mira).
pub const EDAD_MAXIMA: std::time::Duration = std::time::Duration::from_secs(30 * 24 * 3600);
/// Cada cuanto se hace la limpieza diaria, como mucho.
pub const UN_DIA: std::time::Duration = std::time::Duration::from_secs(24 * 3600);
/// La marca de la ultima limpieza diaria (su fecha es la de la limpieza).
const MARCA_LIMPIEZA: &str = ".ultima-limpieza";

/// La carpeta de las previas en la raiz de datos `raiz`.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join(CARPETA[0]).join(CARPETA[1])
}

/// **La version de un fichero**: su fecha y su tamano. Si cambia cualquiera
/// de los dos, lo guardado de el ya no vale.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Firma {
    /// Nanosegundos desde 1970 de su ultima escritura.
    pub fecha: u64,
    pub tamano: u64,
}

impl Firma {
    /// La firma de `ruta` en disco. `None` si no esta o no es un fichero.
    pub fn de(ruta: &Path) -> Option<Firma> {
        let m = fs::metadata(ruta).ok().filter(|m| m.is_file())?;
        let fecha = m
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_nanos() as u64);
        Some(Firma {
            fecha,
            tamano: m.len(),
        })
    }
}

/// El borroso de una foto: unos pocos pixeles RGBA que se estiran y se
/// suavizan mientras llega la previa.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Borroso {
    pub ancho: u32,
    pub alto: u32,
    pub rgba: Vec<u8>,
}

impl Borroso {
    /// El borroso de una imagen RGBA de `ancho` x `alto`: la media de cada
    /// trozo, con [`LADO_BORROSO`] de lado mayor como mucho y su misma
    /// proporcion. `None` si la imagen no tiene pixeles o no cuadra.
    pub fn de(rgba: &[u8], ancho: u32, alto: u32) -> Option<Borroso> {
        if ancho == 0 || alto == 0 || rgba.len() != ancho as usize * alto as usize * 4 {
            return None;
        }
        let mayor = ancho.max(alto);
        let (bw, bh) = if mayor <= LADO_BORROSO {
            (ancho, alto)
        } else {
            (
                ((ancho as u64 * LADO_BORROSO as u64 + mayor as u64 / 2) / mayor as u64).max(1)
                    as u32,
                ((alto as u64 * LADO_BORROSO as u64 + mayor as u64 / 2) / mayor as u64).max(1)
                    as u32,
            )
        };
        let mut v = Vec::with_capacity((bw * bh * 4) as usize);
        for by in 0..bh {
            let (y0, y1) = (
                by * alto / bh,
                ((by + 1) * alto / bh).max(by * alto / bh + 1),
            );
            for bx in 0..bw {
                let (x0, x1) = (
                    bx * ancho / bw,
                    ((bx + 1) * ancho / bw).max(bx * ancho / bw + 1),
                );
                let mut suma = [0u64; 4];
                for y in y0..y1.min(alto) {
                    let fila = (y * ancho) as usize * 4;
                    for x in x0..x1.min(ancho) {
                        let i = fila + x as usize * 4;
                        for (s, c) in suma.iter_mut().zip(&rgba[i..i + 4]) {
                            *s += *c as u64;
                        }
                    }
                }
                let n = ((y1.min(alto) - y0) * (x1.min(ancho) - x0)).max(1) as u64;
                v.extend(suma.iter().map(|s| ((s + n / 2) / n) as u8));
            }
        }
        Some(Borroso {
            ancho: bw,
            alto: bh,
            rgba: v,
        })
    }

    /// **El borroso listo para ensenar**: ampliado `veces` con interpolacion
    /// lineal y pasado dos veces por una caja, para que estirado en pantalla
    /// sea una mancha suave y no unos cuadros.
    pub fn suavizado(&self, veces: u32) -> Borroso {
        let veces = veces.max(1);
        let (w, h) = (self.ancho * veces, self.alto * veces);
        let mut v = vec![0u8; (w * h * 4) as usize];
        let muestra = |x: i64, y: i64, c: usize| -> f32 {
            let x = x.clamp(0, self.ancho as i64 - 1) as usize;
            let y = y.clamp(0, self.alto as i64 - 1) as usize;
            self.rgba[(y * self.ancho as usize + x) * 4 + c] as f32
        };
        for y in 0..h {
            let fy = (y as f32 + 0.5) / veces as f32 - 0.5;
            let (y0, ty) = (fy.floor() as i64, fy - fy.floor());
            for x in 0..w {
                let fx = (x as f32 + 0.5) / veces as f32 - 0.5;
                let (x0, tx) = (fx.floor() as i64, fx - fx.floor());
                for c in 0..4 {
                    let arriba = muestra(x0, y0, c) * (1.0 - tx) + muestra(x0 + 1, y0, c) * tx;
                    let abajo =
                        muestra(x0, y0 + 1, c) * (1.0 - tx) + muestra(x0 + 1, y0 + 1, c) * tx;
                    v[((y * w + x) * 4) as usize + c] =
                        (arriba * (1.0 - ty) + abajo * ty).round() as u8;
                }
            }
        }
        let radio = (veces / 2).max(1) as i64;
        for _ in 0..2 {
            v = caja(&v, w, h, radio, true);
            v = caja(&v, w, h, radio, false);
        }
        Borroso {
            ancho: w,
            alto: h,
            rgba: v,
        }
    }
}

/// Una pasada de media en caja de `radio`, en horizontal o en vertical.
fn caja(v: &[u8], w: u32, h: u32, radio: i64, horizontal: bool) -> Vec<u8> {
    let mut salida = vec![0u8; v.len()];
    let (w, h) = (w as i64, h as i64);
    for y in 0..h {
        for x in 0..w {
            let mut suma = [0u32; 4];
            for d in -radio..=radio {
                let (sx, sy) = if horizontal {
                    ((x + d).clamp(0, w - 1), y)
                } else {
                    (x, (y + d).clamp(0, h - 1))
                };
                let i = ((sy * w + sx) * 4) as usize;
                for c in 0..4 {
                    suma[c] += v[i + c] as u32;
                }
            }
            let n = (2 * radio + 1) as u32;
            let i = ((y * w + x) * 4) as usize;
            for c in 0..4 {
                salida[i + c] = ((suma[c] + n / 2) / n) as u8;
            }
        }
    }
    salida
}

/// Una vista previa: la de leer del disco o la de guardar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Previa {
    /// Lo que mide la foto entera (ya girada segun su EXIF).
    pub original: (u32, u32),
    pub ancho: u32,
    pub alto: u32,
    /// RGBA sin premultiplicar, fila tras fila.
    pub pixeles: Vec<u8>,
    pub borroso: Borroso,
}

/// FNV-1a de 64 bits: estable entre versiones de Rust (el `DefaultHasher`
/// no lo promete), que estos nombres viven en disco.
fn fnv(partes: &[&[u8]]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for p in partes {
        for b in *p {
            h ^= *b as u64;
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        // Separador: ("ab", "c") no es ("a", "bc").
        h ^= 0xff;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h
}

/// La suma de comprobacion de unos bytes, palabra a palabra (rapida: se
/// hace con todos los pixeles en cada lectura).
fn suma(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0x9e37_79b9_7f4a_7c15 ^ bytes.len() as u64;
    let mut trozos = bytes.chunks_exact(8);
    for t in &mut trozos {
        let n = u64::from_le_bytes(t.try_into().unwrap_or([0; 8]));
        h = (h.rotate_left(23) ^ n).wrapping_mul(0x2545_f491_4f6c_dd1d);
    }
    for b in trozos.remainder() {
        h = (h.rotate_left(23) ^ *b as u64).wrapping_mul(0x2545_f491_4f6c_dd1d);
    }
    h
}

/// La ruta como texto, para la huella y para confirmarla.
fn texto_de(ruta: &Path) -> String {
    ruta.to_string_lossy().into_owned()
}

/// La huella de la previa de `ruta` en su version `firma` a `lado`.
pub fn huella(ruta: &Path, firma: Firma, lado: u32) -> u64 {
    fnv(&[
        texto_de(ruta).as_bytes(),
        &firma.fecha.to_le_bytes(),
        &firma.tamano.to_le_bytes(),
        &lado.to_le_bytes(),
    ])
}

/// El nombre de su fichero.
pub fn nombre(ruta: &Path, firma: Firma, lado: u32) -> String {
    format!("{:016x}.bin", huella(ruta, firma, lado))
}

/// Lee un `u32`/`u64` en `b[i..]`.
fn u32_en(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn u64_en(b: &[u8], i: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(i..i + 8)?.try_into().ok()?))
}

/// **El fichero de una previa** (ver el modulo):
///
/// ```text
///  0  "PDPV", version, 3 de relleno
///  8  huella (ruta, fecha, tamano, lado)       u64
/// 16  fecha, tamano                             u64, u64
/// 32  lado, ancho y alto de la foto             u32 x 3
/// 44  ancho y alto de la previa                 u32 x 2
/// 52  ancho y alto del borroso, largo de la ruta u8, u8, u16
/// 56  suma de lo que sigue                      u64
/// 64  la ruta, el borroso RGBA, la previa RGBA
/// ```
pub fn codificar(ruta: &Path, firma: Firma, lado: u32, p: &Previa) -> Vec<u8> {
    codificar_partes(
        ruta,
        firma,
        lado,
        p.original,
        (p.ancho, p.alto),
        &p.pixeles,
        &p.borroso,
    )
}

/// [`codificar`] con los pixeles prestados: quien los va a soltar (o a
/// entregar a otro hilo) no tiene que copiarlos a una [`Previa`] antes.
pub fn codificar_partes(
    ruta: &Path,
    firma: Firma,
    lado: u32,
    original: (u32, u32),
    (ancho, alto): (u32, u32),
    pixeles: &[u8],
    borroso: &Borroso,
) -> Vec<u8> {
    let texto = texto_de(ruta);
    let texto = &texto.as_bytes()[..texto.len().min(u16::MAX as usize)];
    let mut v = Vec::with_capacity(CABECERA + texto.len() + borroso.rgba.len() + pixeles.len());
    v.extend_from_slice(MAGIA);
    v.extend_from_slice(&[VERSION, 0, 0, 0]);
    v.extend_from_slice(&huella(ruta, firma, lado).to_le_bytes());
    v.extend_from_slice(&firma.fecha.to_le_bytes());
    v.extend_from_slice(&firma.tamano.to_le_bytes());
    for n in [lado, original.0, original.1, ancho, alto] {
        v.extend_from_slice(&n.to_le_bytes());
    }
    v.push(borroso.ancho as u8);
    v.push(borroso.alto as u8);
    v.extend_from_slice(&(texto.len() as u16).to_le_bytes());
    v.extend_from_slice(&[0; 8]);
    v.extend_from_slice(texto);
    v.extend_from_slice(&borroso.rgba);
    v.extend_from_slice(pixeles);
    let s = suma(&v[CABECERA..]);
    v[56..64].copy_from_slice(&s.to_le_bytes());
    v
}

/// Lo contrario de [`codificar`], confirmando que es la previa de `ruta` en
/// su version `firma` a `lado`. `None` si no lo es, o si el fichero esta
/// cortado o estropeado.
pub fn decodificar(b: &[u8], ruta: &Path, firma: Firma, lado: u32) -> Option<Previa> {
    if b.len() < CABECERA || &b[0..4] != MAGIA || b[4] != VERSION {
        return None;
    }
    if u64_en(b, 8)? != huella(ruta, firma, lado)
        || u64_en(b, 16)? != firma.fecha
        || u64_en(b, 24)? != firma.tamano
        || u32_en(b, 32)? != lado
    {
        return None;
    }
    let original = (u32_en(b, 36)?, u32_en(b, 40)?);
    let (ancho, alto) = (u32_en(b, 44)?, u32_en(b, 48)?);
    let (bw, bh) = (b[52] as u32, b[53] as u32);
    let largo_ruta = u16::from_le_bytes([b[54], b[55]]) as usize;
    let n_borroso = bw as usize * bh as usize * 4;
    let n_previa = (ancho as usize)
        .checked_mul(alto as usize)?
        .checked_mul(4)?;
    if ancho == 0 || alto == 0 || b.len() != CABECERA + largo_ruta + n_borroso + n_previa {
        return None;
    }
    if u64_en(b, 56)? != suma(&b[CABECERA..]) {
        return None;
    }
    let mut i = CABECERA;
    let texto = texto_de(ruta);
    let esperada = &texto.as_bytes()[..texto.len().min(u16::MAX as usize)];
    if &b[i..i + largo_ruta] != esperada {
        return None;
    }
    i += largo_ruta;
    let borroso = Borroso {
        ancho: bw,
        alto: bh,
        rgba: b[i..i + n_borroso].to_vec(),
    };
    i += n_borroso;
    Some(Previa {
        original,
        ancho,
        alto,
        pixeles: b[i..].to_vec(),
        borroso,
    })
}

/// Escribe `bytes` en `destino` sin dejarlo nunca a medias: en un temporal
/// de al lado y renombrandolo.
fn escribir_entero(destino: &Path, bytes: &[u8]) -> io::Result<()> {
    static N: AtomicU32 = AtomicU32::new(0);
    let temporal = destino.with_extension(format!(
        "tmp-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::Relaxed)
    ));
    let hecho = (|| {
        let mut f = fs::File::create(&temporal)?;
        f.write_all(bytes)?;
        f.flush()?;
        drop(f);
        fs::rename(&temporal, destino)
    })();
    if hecho.is_err() {
        let _ = fs::remove_file(&temporal);
    }
    hecho
}

/// Lo que el indice sabe de una foto.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Registro {
    firma: Firma,
    original: (u32, u32),
    borroso: Borroso,
}

/// El indice de medidas y borrosos, por huella de la ruta.
#[derive(Debug, Default)]
struct Indice {
    carpeta: PathBuf,
    por_ruta: HashMap<u64, Registro>,
    /// Los registros que hay en el fichero (con los repetidos): si pasa de
    /// dos veces los vivos, se reescribe.
    en_el_fichero: usize,
}

impl Indice {
    fn leer(carpeta: &Path) -> Indice {
        let mut i = Indice {
            carpeta: carpeta.to_path_buf(),
            ..Default::default()
        };
        let Ok(b) = fs::read(carpeta.join(INDICE)) else {
            return i;
        };
        if b.len() < 8 || &b[0..4] != MAGIA_INDICE || b[4] != VERSION {
            return i;
        }
        let mut p = 8;
        // Lo que este cortado al final (se escribia al apagarse) se ignora.
        while let Some((clave, r, largo)) = registro_en(&b[p..]) {
            i.por_ruta.insert(clave, r);
            i.en_el_fichero += 1;
            p += largo;
        }
        i
    }

    /// Apunta una foto y lo anade al fichero.
    fn apuntar(&mut self, clave: u64, r: Registro) {
        if self.por_ruta.get(&clave) == Some(&r) {
            return;
        }
        let bytes = registro(clave, &r);
        self.por_ruta.insert(clave, r);
        self.en_el_fichero += 1;
        if self.por_ruta.len() > MAX_EN_EL_INDICE || self.en_el_fichero > 2 * self.por_ruta.len() {
            self.reescribir();
            return;
        }
        let ruta = self.carpeta.join(INDICE);
        let nuevo = !ruta.exists();
        let hecho = fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&ruta)
            .and_then(|mut f| {
                if nuevo {
                    f.write_all(MAGIA_INDICE)?;
                    f.write_all(&[VERSION, 0, 0, 0])?;
                }
                f.write_all(&bytes)
            });
        if hecho.is_err() {
            self.en_el_fichero -= 1;
        }
    }

    /// Reescribe el fichero con lo vivo (y, si son demasiados, sin los
    /// mas viejos, que son los primeros que se apuntaron: aqui no se sabe
    /// cuales, asi que se sueltan al azar del mapa).
    fn reescribir(&mut self) {
        while self.por_ruta.len() > MAX_EN_EL_INDICE {
            let Some(&k) = self.por_ruta.keys().next() else {
                break;
            };
            self.por_ruta.remove(&k);
        }
        let mut v = Vec::new();
        v.extend_from_slice(MAGIA_INDICE);
        v.extend_from_slice(&[VERSION, 0, 0, 0]);
        for (k, r) in &self.por_ruta {
            v.extend_from_slice(&registro(*k, r));
        }
        if escribir_entero(&self.carpeta.join(INDICE), &v).is_ok() {
            self.en_el_fichero = self.por_ruta.len();
        }
    }
}

/// Un registro del indice: huella de la ruta, firma, medidas de la foto y
/// el borroso.
fn registro(clave: u64, r: &Registro) -> Vec<u8> {
    let mut v = Vec::with_capacity(36 + r.borroso.rgba.len());
    v.extend_from_slice(&clave.to_le_bytes());
    v.extend_from_slice(&r.firma.fecha.to_le_bytes());
    v.extend_from_slice(&r.firma.tamano.to_le_bytes());
    v.extend_from_slice(&r.original.0.to_le_bytes());
    v.extend_from_slice(&r.original.1.to_le_bytes());
    v.push(r.borroso.ancho as u8);
    v.push(r.borroso.alto as u8);
    v.extend_from_slice(&[0, 0]);
    v.extend_from_slice(&r.borroso.rgba);
    v
}

/// El registro al principio de `b`, y cuanto ocupa.
fn registro_en(b: &[u8]) -> Option<(u64, Registro, usize)> {
    let clave = u64_en(b, 0)?;
    let firma = Firma {
        fecha: u64_en(b, 8)?,
        tamano: u64_en(b, 16)?,
    };
    let original = (u32_en(b, 24)?, u32_en(b, 28)?);
    let (bw, bh) = (*b.get(32)? as u32, *b.get(33)? as u32);
    let n = bw as usize * bh as usize * 4;
    let rgba = b.get(36..36 + n)?.to_vec();
    Some((
        clave,
        Registro {
            firma,
            original,
            borroso: Borroso {
                ancho: bw,
                alto: bh,
                rgba,
            },
        },
        36 + n,
    ))
}

/// El indice del proceso, de la carpeta que se fijo primero.
fn indice() -> &'static Mutex<Option<Indice>> {
    static INDICE_DEL_PROCESO: OnceLock<Mutex<Option<Indice>>> = OnceLock::new();
    INDICE_DEL_PROCESO.get_or_init(|| Mutex::new(None))
}

/// La carpeta de las previas del proceso (ver [`fijar_raiz`]).
static CARPETA_DEL_PROCESO: OnceLock<PathBuf> = OnceLock::new();

/// **La raiz de datos de este proceso**, una vez: con ella [`medidas`] sabe
/// donde mirar. Lo fija quien abre la primera cache ([`CachePrevias::en`]).
pub fn fijar_raiz(raiz: &Path) {
    let _ = CARPETA_DEL_PROCESO.set(carpeta(raiz));
}

/// Con el indice de `carpeta` (leido la primera vez).
fn con_indice<T>(carpeta: &Path, f: impl FnOnce(&mut Indice) -> T) -> Option<T> {
    let mut g = indice().lock().ok()?;
    if g.as_ref().is_none_or(|i| i.carpeta != carpeta) {
        *g = Some(Indice::leer(carpeta));
    }
    g.as_mut().map(f)
}

/// **Lo que mide la foto de `ruta`** (ya girada segun su EXIF), si alguna
/// vez se hizo su previa y no ha cambiado desde entonces. Sin abrirla: lo
/// unico que toca el disco es la fecha y el tamano del fichero. Para quien
/// tiene que colocar lo dibujado encima al abrir un chat.
pub fn medidas(ruta: &Path) -> Option<(u32, u32)> {
    let carpeta = CARPETA_DEL_PROCESO.get()?;
    let firma = Firma::de(ruta)?;
    let clave = fnv(&[texto_de(ruta).as_bytes()]);
    con_indice(carpeta, |i| {
        i.por_ruta
            .get(&clave)
            .filter(|r| r.firma == firma)
            .map(|r| r.original)
    })?
}

/// Ya hay una poda en marcha en el proceso.
static PODANDO: AtomicBool = AtomicBool::new(false);
/// Previas escritas desde la ultima poda.
static ESCRITAS: AtomicU32 = AtomicU32::new(0);

/// La cache de previas de una raiz de datos.
#[derive(Debug, Clone)]
pub struct CachePrevias {
    carpeta: PathBuf,
    /// Lo que puede ocupar en disco; pasado, se poda.
    tope: u64,
}

impl CachePrevias {
    /// La cache de la raiz de datos `raiz`, con `tope` bytes en disco. No
    /// toca el disco hasta guardar algo.
    pub fn en(raiz: &Path, tope: u64) -> Self {
        fijar_raiz(raiz);
        Self::en_carpeta(carpeta(raiz), tope)
    }

    /// En una carpeta cualquiera (las pruebas).
    pub fn en_carpeta(carpeta: PathBuf, tope: u64) -> Self {
        Self { carpeta, tope }
    }

    pub fn carpeta(&self) -> &Path {
        &self.carpeta
    }

    /// **La previa de `ruta` a `lado`**, si esta guardada y la foto no ha
    /// cambiado. Leerla la marca como usada ahora (la poda empieza por las
    /// que hace mas que no se leen).
    pub fn leer(&self, ruta: &Path, lado: u32) -> Option<Previa> {
        let firma = Firma::de(ruta)?;
        let fichero = self.carpeta.join(nombre(ruta, firma, lado));
        let bytes = fs::read(&fichero).ok()?;
        let Some(previa) = decodificar(&bytes, ruta, firma, lado) else {
            // Estropeada (o de otra foto con la misma huella): fuera.
            let _ = fs::remove_file(&fichero);
            return None;
        };
        if let Ok(f) = fs::File::options().write(true).open(&fichero) {
            let _ = f.set_modified(SystemTime::now());
        }
        Some(previa)
    }

    /// **Lo que ensenar mientras llega la previa de `ruta`**: su borroso y
    /// lo que mide la foto, del indice. Solo si la foto no ha cambiado.
    pub fn borroso(&self, ruta: &Path) -> Option<(Borroso, (u32, u32))> {
        let firma = Firma::de(ruta)?;
        let clave = fnv(&[texto_de(ruta).as_bytes()]);
        con_indice(&self.carpeta, |i| {
            i.por_ruta
                .get(&clave)
                .filter(|r| r.firma == firma)
                .map(|r| (r.borroso.clone(), r.original))
        })?
    }

    /// Apunta en el indice las medidas y el borroso de `ruta` (sin guardar
    /// la previa: la de una foto pequena se lee enseguida).
    pub fn apuntar(&self, ruta: &Path, firma: Firma, original: (u32, u32), borroso: &Borroso) {
        if fs::create_dir_all(&self.carpeta).is_err() {
            return;
        }
        let clave = fnv(&[texto_de(ruta).as_bytes()]);
        con_indice(&self.carpeta, |i| {
            i.apuntar(
                clave,
                Registro {
                    firma,
                    original,
                    borroso: borroso.clone(),
                },
            )
        });
    }

    /// **Guarda la previa de `ruta` a `lado`** (ya codificada con la firma
    /// `firma`, la que tenia la foto al leerla) y la apunta en el indice.
    /// Cada tantas, poda en otro hilo.
    pub fn guardar(&self, ruta: &Path, firma: Firma, lado: u32, previa: &Previa) -> io::Result<()> {
        self.guardar_codificada(ruta, firma, lado, &codificar(ruta, firma, lado, previa))?;
        self.apuntar(ruta, firma, previa.original, &previa.borroso);
        Ok(())
    }

    /// Como [`Self::guardar`] con los bytes ya hechos (con [`codificar`]):
    /// quien los hizo antes de soltar los pixeles no tiene que copiarlos dos
    /// veces. No apunta en el indice.
    pub fn guardar_codificada(
        &self,
        ruta: &Path,
        firma: Firma,
        lado: u32,
        bytes: &[u8],
    ) -> io::Result<()> {
        fs::create_dir_all(&self.carpeta)?;
        escribir_entero(&self.carpeta.join(nombre(ruta, firma, lado)), bytes)?;
        // La de al abrir la pide quien abre la cache; luego, cada tantas.
        if ESCRITAS.fetch_add(1, Ordering::Relaxed) % PODAR_CADA == PODAR_CADA - 1 {
            self.podar_en_segundo_plano();
        }
        Ok(())
    }

    /// **Tira las previas que hace mas que no se leen** hasta que todas
    /// ocupen menos de nueve decimos del tope (y los temporales que dejo un
    /// proceso que se cerro escribiendo). Devuelve cuantas tiro.
    pub fn podar(&self) -> io::Result<usize> {
        let mut previas: Vec<(SystemTime, u64, PathBuf)> = Vec::new();
        let mut total = 0u64;
        let mut tiradas = 0;
        let hace_una_hora = SystemTime::now() - std::time::Duration::from_secs(3600);
        for e in fs::read_dir(&self.carpeta)?.flatten() {
            let ruta = e.path();
            let Ok(m) = e.metadata() else { continue };
            let nombre = e.file_name().to_string_lossy().into_owned();
            let fecha = m.modified().unwrap_or(UNIX_EPOCH);
            if nombre.contains(".tmp-") {
                if fecha < hace_una_hora && fs::remove_file(&ruta).is_ok() {
                    tiradas += 1;
                }
                continue;
            }
            if !nombre.ends_with(".bin") {
                continue;
            }
            total += m.len();
            previas.push((fecha, m.len(), ruta));
        }
        let objetivo = self.tope / 10 * 9;
        if total <= self.tope {
            return Ok(tiradas);
        }
        previas.sort_by_key(|(fecha, _, _)| *fecha);
        for (_, largo, ruta) in previas {
            if total <= objetivo {
                break;
            }
            if fs::remove_file(&ruta).is_ok() {
                total -= largo;
                tiradas += 1;
            }
        }
        Ok(tiradas)
    }

    /// **La limpieza diaria**: como mucho una vez cada `cada` (lo apunta un
    /// fichero de marca en la carpeta), tira las previas que no se han leido
    /// en `edad` (la fecha de cada fichero es su ultima lectura, ver
    /// [`Self::leer`]) y despues poda por tamano ([`Self::podar`]). `ahora`
    /// es el reloj (las pruebas ponen el suyo). Devuelve cuantas tiro, o
    /// `None` si aun no tocaba.
    pub fn limpieza_diaria(
        &self,
        ahora: SystemTime,
        edad: std::time::Duration,
        cada: std::time::Duration,
    ) -> io::Result<Option<usize>> {
        let marca = self.carpeta.join(MARCA_LIMPIEZA);
        if let Ok(ultima) = fs::metadata(&marca).and_then(|m| m.modified())
            && ahora.duration_since(ultima).is_ok_and(|d| d < cada)
        {
            return Ok(None);
        }
        if !self.carpeta.is_dir() {
            return Ok(None);
        }
        let mut tiradas = 0;
        for e in fs::read_dir(&self.carpeta)?.flatten() {
            let nombre = e.file_name().to_string_lossy().into_owned();
            if !nombre.ends_with(".bin") {
                continue;
            }
            let usada = e.metadata().and_then(|m| m.modified()).unwrap_or(ahora);
            if ahora.duration_since(usada).is_ok_and(|d| d > edad)
                && fs::remove_file(e.path()).is_ok()
            {
                tiradas += 1;
            }
        }
        tiradas += self.podar()?;
        fs::write(&marca, b"")?;
        if let Ok(f) = fs::File::options().write(true).open(&marca) {
            let _ = f.set_modified(ahora);
        }
        Ok(Some(tiradas))
    }

    /// [`Self::podar`] en un hilo propio, a prioridad baja de hecho (solo
    /// lista y borra), y uno solo a la vez en el proceso. Si toca, antes la
    /// limpieza diaria ([`Self::limpieza_diaria`]), que ya poda.
    pub fn podar_en_segundo_plano(&self) {
        if PODANDO.swap(true, Ordering::AcqRel) {
            return;
        }
        let yo = self.clone();
        let lanzado = std::thread::Builder::new()
            .name("podar-previas".into())
            .spawn(move || {
                let hecho = match yo.limpieza_diaria(SystemTime::now(), EDAD_MAXIMA, UN_DIA) {
                    Ok(Some(n)) => {
                        tracing::debug!(n, "limpieza diaria de las previas");
                        Ok(n)
                    }
                    Ok(None) => yo.podar(),
                    Err(e) => Err(e),
                };
                if let Err(e) = hecho {
                    tracing::debug!(?e, "no se pudieron podar las previas");
                }
                PODANDO.store(false, Ordering::Release);
            });
        if lanzado.is_err() {
            PODANDO.store(false, Ordering::Release);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn temporal(etiqueta: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("pindesk-previas-{etiqueta}"));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    /// Una foto de mentira (el contenido da igual: solo cuentan su fecha y
    /// su tamano) y su previa.
    fn foto(dir: &Path, nombre: &str, contenido: &[u8]) -> PathBuf {
        let r = dir.join(nombre);
        fs::write(&r, contenido).unwrap();
        r
    }

    fn previa(ancho: u32, alto: u32) -> Previa {
        let pixeles: Vec<u8> = (0..ancho * alto * 4).map(|i| (i * 7 % 251) as u8).collect();
        let borroso = Borroso::de(&pixeles, ancho, alto).unwrap();
        Previa {
            original: (ancho * 10, alto * 10),
            ancho,
            alto,
            pixeles,
            borroso,
        }
    }

    #[test]
    fn la_escalera_da_el_peldano_mas_pequeno_que_llega() {
        assert_eq!(peldano_para(1), Some(164));
        assert_eq!(peldano_para(164), Some(164));
        assert_eq!(peldano_para(165), Some(320));
        // La celda de las carpetas (316) y la de las tareas (320) comparten.
        assert_eq!(peldano_para(316), Some(320));
        assert_eq!(peldano_para(320), Some(320));
        assert_eq!(peldano_para(520), Some(520));
        assert_eq!(peldano_para(1280), Some(1280));
        // Caso negativo: mas que el peldano mas alto no se redondea hacia
        // abajo (se veria pastoso): se lee a su medida.
        assert_eq!(peldano_para(1281), None);
        assert_eq!(peldano_para(0), Some(164));
        assert!(PELDANOS.windows(2).all(|w| w[0] < w[1]));
    }

    #[test]
    fn la_limpieza_diaria_tira_lo_viejo_una_vez_al_dia() {
        let dir = temporal("diaria");
        let cache = CachePrevias::en_carpeta(dir.clone(), u64::MAX);
        let ahora = SystemTime::now();
        let poner = |nombre: &str, hace_dias: u64| {
            let f = dir.join(nombre);
            fs::write(&f, b"x").unwrap();
            let t = ahora - std::time::Duration::from_secs(hace_dias * 86_400);
            fs::File::options()
                .write(true)
                .open(&f)
                .unwrap()
                .set_modified(t)
                .unwrap();
        };
        poner("vieja.bin", 40);
        poner("reciente.bin", 3);
        poner("otra-cosa.idx", 90);
        assert_eq!(
            cache.limpieza_diaria(ahora, EDAD_MAXIMA, UN_DIA).unwrap(),
            Some(1)
        );
        assert!(!dir.join("vieja.bin").exists());
        assert!(dir.join("reciente.bin").exists());
        // Caso negativo: lo que no es una previa (el indice) no se toca.
        assert!(dir.join("otra-cosa.idx").exists());
        // El mismo dia no vuelve a pasar, aunque haya otra vieja.
        poner("vieja2.bin", 40);
        let en_una_hora = ahora + std::time::Duration::from_secs(3600);
        assert_eq!(
            cache
                .limpieza_diaria(en_una_hora, EDAD_MAXIMA, UN_DIA)
                .unwrap(),
            None
        );
        assert!(dir.join("vieja2.bin").exists());
        // Al dia siguiente, si.
        let manana = ahora + UN_DIA + std::time::Duration::from_secs(60);
        assert_eq!(
            cache.limpieza_diaria(manana, EDAD_MAXIMA, UN_DIA).unwrap(),
            Some(1)
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn la_limpieza_diaria_tambien_poda_por_tamano() {
        let dir = temporal("diaria-tope");
        // Tope de 10 bytes: cuatro de 4 bytes son 16; se queda en 9.
        let cache = CachePrevias::en_carpeta(dir.clone(), 10);
        let ahora = SystemTime::now();
        for (k, n) in ["a.bin", "b.bin", "c.bin", "d.bin"].iter().enumerate() {
            let f = dir.join(n);
            fs::write(&f, b"1234").unwrap();
            fs::File::options()
                .write(true)
                .open(&f)
                .unwrap()
                .set_modified(ahora - std::time::Duration::from_secs(100 - k as u64))
                .unwrap();
        }
        assert_eq!(
            cache.limpieza_diaria(ahora, EDAD_MAXIMA, UN_DIA).unwrap(),
            Some(2)
        );
        // Fuera las dos que hace mas que no se leen.
        assert!(!dir.join("a.bin").exists() && !dir.join("b.bin").exists());
        assert!(dir.join("c.bin").exists() && dir.join("d.bin").exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn el_fichero_va_y_vuelve_igual() {
        let ruta = Path::new("C:/fotos/obra/01.jpg");
        let firma = Firma {
            fecha: 1_700_000_000_123,
            tamano: 4_123_456,
        };
        let p = previa(52, 39);
        let b = codificar(ruta, firma, 520, &p);
        assert_eq!(decodificar(&b, ruta, firma, 520), Some(p));
    }

    #[test]
    fn un_fichero_cortado_o_estropeado_no_se_lee() {
        let ruta = Path::new("foto.png");
        let firma = Firma {
            fecha: 5,
            tamano: 9,
        };
        let b = codificar(ruta, firma, 164, &previa(8, 6));
        // Cortado al final (se apago escribiendo, sin el renombrado).
        assert!(decodificar(&b[..b.len() - 1], ruta, firma, 164).is_none());
        assert!(decodificar(&b[..10], ruta, firma, 164).is_none());
        assert!(decodificar(&[], ruta, firma, 164).is_none());
        // Un pixel cambiado: la suma no cuadra.
        let mut malo = b.clone();
        let ultimo = malo.len() - 1;
        malo[ultimo] ^= 0x40;
        assert!(decodificar(&malo, ruta, firma, 164).is_none());
        // Otra magia u otra version.
        let mut malo = b.clone();
        malo[0] = b'X';
        assert!(decodificar(&malo, ruta, firma, 164).is_none());
        let mut malo = b.clone();
        malo[4] = VERSION + 1;
        assert!(decodificar(&malo, ruta, firma, 164).is_none());
        // Unas medidas que mienten sobre el largo.
        let mut malo = b;
        malo[44] = malo[44].wrapping_add(1);
        assert!(decodificar(&malo, ruta, firma, 164).is_none());
    }

    #[test]
    fn otra_version_de_la_foto_u_otro_lado_no_valen() {
        let ruta = Path::new("foto.jpg");
        let firma = Firma {
            fecha: 100,
            tamano: 2000,
        };
        let b = codificar(ruta, firma, 520, &previa(4, 4));
        let tocada = Firma {
            fecha: 101,
            ..firma
        };
        assert!(decodificar(&b, ruta, tocada, 520).is_none(), "fecha nueva");
        let crecida = Firma {
            tamano: 2001,
            ..firma
        };
        assert!(decodificar(&b, ruta, crecida, 520).is_none(), "otro tamano");
        assert!(decodificar(&b, ruta, firma, 164).is_none(), "otro lado");
        assert!(decodificar(&b, Path::new("otra.jpg"), firma, 520).is_none());
        // Y el nombre cambia con cada una: la vieja no se encuentra.
        let n = nombre(ruta, firma, 520);
        assert_ne!(n, nombre(ruta, tocada, 520));
        assert_ne!(n, nombre(ruta, firma, 164));
        assert!(n.ends_with(".bin") && n.len() == 20);
    }

    #[test]
    fn guardar_y_leer_de_disco_y_una_foto_cambiada_no_se_lee() {
        let dir = temporal("disco");
        let ruta = foto(&dir, "a.jpg", b"jpeg de mentira");
        let cache = CachePrevias::en_carpeta(dir.join("cache"), u64::MAX);
        let firma = Firma::de(&ruta).unwrap();
        let p = previa(10, 5);
        cache.guardar(&ruta, firma, 520, &p).unwrap();
        assert_eq!(cache.leer(&ruta, 520), Some(p.clone()));
        assert!(cache.leer(&ruta, 164).is_none(), "a otro lado no esta");
        let (b, original) = cache.borroso(&ruta).expect("en el indice");
        assert_eq!((b, original), (p.borroso.clone(), p.original));
        // Sin temporales sueltos: se renombro.
        let restos: Vec<_> = fs::read_dir(dir.join("cache"))
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().contains(".tmp-"))
            .collect();
        assert!(restos.is_empty());
        // La foto cambia (otro tamano): ni previa ni borroso.
        fs::write(&ruta, b"jpeg de mentira, editado").unwrap();
        assert!(cache.leer(&ruta, 520).is_none());
        assert!(cache.borroso(&ruta).is_none());
    }

    #[test]
    fn una_previa_estropeada_en_disco_se_tira() {
        let dir = temporal("estropeada");
        let ruta = foto(&dir, "b.png", b"png");
        let cache = CachePrevias::en_carpeta(dir.join("cache"), u64::MAX);
        let firma = Firma::de(&ruta).unwrap();
        cache.guardar(&ruta, firma, 164, &previa(6, 6)).unwrap();
        let fichero = cache.carpeta().join(nombre(&ruta, firma, 164));
        let mut b = fs::read(&fichero).unwrap();
        b.truncate(b.len() / 2);
        fs::write(&fichero, &b).unwrap();
        assert!(cache.leer(&ruta, 164).is_none());
        assert!(!fichero.exists(), "no se vuelve a intentar");
    }

    #[test]
    fn la_poda_tira_lo_que_hace_mas_que_no_se_lee() {
        let dir = temporal("poda");
        let p = previa(16, 16);
        let peso = codificar(
            Path::new("x"),
            Firma {
                fecha: 0,
                tamano: 0,
            },
            1,
            &p,
        )
        .len() as u64;
        // Cabe algo mas de dos.
        let cache = CachePrevias::en_carpeta(dir.join("cache"), peso * 5 / 2);
        let rutas: Vec<PathBuf> = (0..4)
            .map(|i| foto(&dir, &format!("{i}.jpg"), format!("{i}").as_bytes()))
            .collect();
        let hace = |s: u64| SystemTime::now() - std::time::Duration::from_secs(s);
        for (i, r) in rutas.iter().enumerate() {
            let firma = Firma::de(r).unwrap();
            cache.guardar(r, firma, 1, &p).unwrap();
            // La 0 es la mas vieja; la 3, la mas nueva.
            let f = fs::File::options()
                .write(true)
                .open(cache.carpeta().join(nombre(r, firma, 1)))
                .unwrap();
            f.set_modified(hace(1000 - i as u64 * 100)).unwrap();
        }
        // Leer la 0 la hace la mas reciente.
        assert!(cache.leer(&rutas[0], 1).is_some());
        // Un temporal viejo de un proceso que se cerro.
        let resto = cache.carpeta().join("abc.tmp-1-1");
        fs::write(&resto, b"a medias").unwrap();
        fs::File::options()
            .write(true)
            .open(&resto)
            .unwrap()
            .set_modified(hace(7200))
            .unwrap();
        let tiradas = cache.podar().unwrap();
        assert!(!resto.exists());
        let quedan: Vec<bool> = rutas.iter().map(|r| cache.leer(r, 1).is_some()).collect();
        assert_eq!(quedan, vec![true, false, false, true], "fuera la 1 y la 2");
        assert_eq!(tiradas, 3);
    }

    #[test]
    fn el_indice_sobrevive_a_releerlo_y_a_un_final_cortado() {
        let dir = temporal("indice");
        let carpeta = dir.join("cache");
        let ruta = foto(&dir, "c.jpg", b"c");
        let cache = CachePrevias::en_carpeta(carpeta.clone(), u64::MAX);
        let firma = Firma::de(&ruta).unwrap();
        let b = Borroso::de(&[200; 4 * 4 * 4], 4, 4).unwrap();
        cache.apuntar(&ruta, firma, (4000, 3000), &b);
        // Leido otra vez de disco, con basura cortada al final.
        let mut fichero = fs::OpenOptions::new()
            .append(true)
            .open(carpeta.join(INDICE))
            .unwrap();
        fichero.write_all(&[1, 2, 3]).unwrap();
        drop(fichero);
        let i = Indice::leer(&carpeta);
        let clave = fnv(&[texto_de(&ruta).as_bytes()]);
        let r = i.por_ruta.get(&clave).expect("registro");
        assert_eq!(r.original, (4000, 3000));
        assert_eq!(r.borroso, b);
    }

    #[test]
    fn el_borroso_guarda_la_proporcion_y_el_color() {
        // Una foto de 400x300 toda de un color.
        let rgba: Vec<u8> = [10u8, 120, 230, 255].repeat(400 * 300);
        let b = Borroso::de(&rgba, 400, 300).unwrap();
        assert_eq!((b.ancho, b.alto), (16, 12));
        assert!(b.rgba.chunks(4).all(|p| p == [10, 120, 230, 255]));
        // Suavizado no cambia un color liso, y crece lo pedido.
        let s = b.suavizado(4);
        assert_eq!((s.ancho, s.alto), (64, 48));
        assert!(s.rgba.chunks(4).all(|p| p == [10, 120, 230, 255]));
        // Una muy alargada no se queda sin alto; una pequena no crece.
        let b = Borroso::de(&[0; 1000 * 4], 1000, 1).unwrap();
        assert_eq!((b.ancho, b.alto), (16, 1));
        let b = Borroso::de(&[0; 3 * 2 * 4], 3, 2).unwrap();
        assert_eq!((b.ancho, b.alto), (3, 2));
        assert!(Borroso::de(&[0; 7], 3, 2).is_none(), "no cuadra");
    }

    #[test]
    fn las_medidas_salen_del_indice_sin_abrir_la_foto() {
        // `fijar_raiz` es una vez por proceso: solo esta prueba la fija.
        let raiz = temporal("medidas");
        let ruta = foto(&raiz, "d.jpg", b"d");
        assert!(medidas(&ruta).is_none(), "sin previa todavia");
        let cache = CachePrevias::en(&raiz, u64::MAX);
        assert_eq!(cache.carpeta(), carpeta(&raiz));
        assert!(carpeta(&raiz).ends_with(Path::new(".cache").join("previas")));
        let firma = Firma::de(&ruta).unwrap();
        cache.guardar(&ruta, firma, 520, &previa(8, 6)).unwrap();
        assert_eq!(medidas(&ruta), Some((80, 60)));
        // La foto cambio: ya no se sabe.
        fs::write(&ruta, b"dd").unwrap();
        assert!(medidas(&ruta).is_none());
        assert!(medidas(&raiz.join("no-esta.jpg")).is_none());
    }
}
