//! **La sincronizacion por trozos** (`trozos1`, Android 0.282, 10-dic-2026).
//!
//! Puerto de `Trozos.kt` de Android; la especificacion exacta es
//! `docs/sincro-por-trozos.md` del movil (§1–§8), y aqui cada numero, cada
//! campo y cada fichero en disco son los de alli, para que los dos aparatos
//! se entiendan byte a byte.
//!
//! Un archivo binario (foto, PDF, video, audio) se parte en trozos de
//! [Ajustes::trozo] bytes (512 KB por defecto, multiplo de 4 KB). Antes de
//! mover nada, quien tiene el archivo da su **manifiesto**: el largo, el
//! SHA-256 del archivo entero y el de **cada trozo**. Con eso:
//!
//! - **Se reanuda desde el ultimo trozo confirmado**: quien recibe guarda
//!   cada trozo bueno en su sitio de un `.parte` y lo apunta ([Parcial]).
//! - **Cada trozo se comprueba al llegar** y uno malo se vuelve a pedir
//!   (hasta [Ajustes::reintentos] veces). Al final se comprueba ademas el
//!   archivo entero; si no cuadra, solo se repiten los trozos malos.
//! - **Lo pequeno no espera a lo grande** ([cola::ColaDeTrozos]) y **la
//!   previa va antes que el original** ([previas]).
//!
//! Solo se usa si **los dos** dicen [CAPACIDAD] en el saludo: con un movil
//! de antes, todo va por `dame`/`pon` como siempre. Lo que habla por el
//! cable (el lado que dirige y el que responde) esta en
//! `protocolo::por_trozos`.

use std::collections::HashMap;
use std::fs::{File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub mod cola;
pub mod en_pantalla;
pub mod velocidad;

/// Lo que se dice en `Hola::capacidades`.
pub const CAPACIDAD: &str = "trozos1";

/// Las peticiones nuevas (campo `t`), §4 de la especificacion.
pub const DAME: &str = "trozos_dame";
pub const PIDE: &str = "trozos_pide";
pub const PON: &str = "trozos_pon";
pub const VAN: &str = "trozos_van";
pub const FIN: &str = "trozos_fin";

/// Si `t` es una de las peticiones de los trozos.
pub fn es_de_trozos(t: &str) -> bool {
    [DAME, PIDE, PON, VAN, FIN].contains(&t)
}

/// Alineacion de los trozos: 4 KB, como las paginas del disco.
pub const ALINEACION: u32 = 4 * 1024;
pub const TROZO_MINIMO: u32 = 64 * 1024;
/// Un trozo cabe siempre en un tramo del canal.
pub const TROZO_MAXIMO: u32 = crate::canal::TOPE_DE_TRAMO as u32;
pub const TROZO: u32 = 512 * 1024;

/// Mas indices que esto en una sola peticion se niegan (o cortan).
pub const INDICES_MAXIMOS: usize = 64;

/// Lo mas grande que se acepta como previa dentro de un manifiesto.
pub const PREVIA_MAXIMA: usize = 32 * 1024;

/// Lo llegado a medias que nadie retoma en estos dias se tira.
pub const DIAS_DE_PARCIAL: i64 = 7;

/// Carpeta propia en la raiz de datos, fuera de las que viajan: nada de
/// aqui sale en un inventario.
pub const CARPETA: &str = "sincro-trozos";

/// Los numeros que se pueden ajustar (las pruebas los encogen).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ajustes {
    pub trozo: u32,
    /// **Bytes en vuelo**, no numero de peticiones: cada `trozos_pide` /
    /// `trozos_van` lleva tantos trozos como quepan aqui (16 MB = 32 de
    /// 512 KB). Es el tope: se empieza por [VENTANA_DE_ENTRADA]
    /// ([Ajustes::tras_una_ventana]). Es tambien lo que se tiene en memoria
    /// a la vez, aqui y en el otro; todos aceptan [INDICES_MAXIMOS].
    pub bytes_en_vuelo: u32,
    /// Veces que se repite un mismo trozo malo (y comprobaciones enteras
    /// fallidas) antes de dejar el archivo para la vuelta siguiente.
    pub reintentos: u32,
    /// Desde aqui, un archivo va a la cola de los grandes (20 MB).
    pub grande_desde: i64,
    /// Cuantos archivos de cada cola se mueven a la vez (intercalados).
    pub pequenos_a_la_vez: usize,
    pub grandes_a_la_vez: usize,
    /// Ventanas seguidas de la cola pequena antes de dar una a la grande.
    pub rafaga_de_pequenos: u32,
}

impl Default for Ajustes {
    fn default() -> Self {
        Ajustes {
            trozo: TROZO,
            bytes_en_vuelo: 16 << 20,
            reintentos: 3,
            grande_desde: 20 << 20,
            pequenos_a_la_vez: 5,
            grandes_a_la_vez: 2,
            rafaga_de_pequenos: 4,
        }
    }
}

impl Ajustes {
    /// Trozos por ida: los que caben en [Ajustes::bytes_en_vuelo], entre 1 y
    /// [INDICES_MAXIMOS].
    pub fn ventana(&self) -> usize {
        ((self.bytes_en_vuelo / self.trozo.max(1)) as usize).clamp(1, INDICES_MAXIMOS)
    }
}

/// Lo que lleva la primera ventana de cada lote, y lo de siempre con una red
/// lenta.
const VENTANA_DE_ENTRADA: u32 = 2 << 20;
/// Una ventana que tarda menos dobla la siguiente…
const VENTANA_CORTA: Duration = Duration::from_millis(500);
/// … y la que tarda mas la parte por la mitad.
const VENTANA_LARGA: Duration = Duration::from_millis(1_500);

impl Ajustes {
    /// Con los que se empieza un lote.
    pub fn de_entrada(self) -> Ajustes {
        Ajustes {
            bytes_en_vuelo: self.bytes_en_vuelo.min(VENTANA_DE_ENTRADA),
            ..self
        }
    }

    /// **La ventana se acomoda a la red** (23-dic-2026): la grande quita
    /// esperas, pero entre ventana y ventana es donde se cede el paso a un
    /// envio, se atiende «Detener» y se confirma lo llegado. Con una red
    /// lenta, 16 MB serian muchos segundos sin nada de eso, y en un corte se
    /// perderian enteros. `tope`: los ajustes de verdad.
    pub fn tras_una_ventana(&mut self, tope: &Ajustes, tardo: Duration) {
        let menos = tope.bytes_en_vuelo.min(VENTANA_DE_ENTRADA);
        if tardo < VENTANA_CORTA {
            self.bytes_en_vuelo = self.bytes_en_vuelo.saturating_mul(2);
        } else if tardo > VENTANA_LARGA {
            self.bytes_en_vuelo /= 2;
        }
        self.bytes_en_vuelo = self.bytes_en_vuelo.clamp(menos, tope.bytes_en_vuelo);
    }
}

static AJUSTES: Mutex<Option<Ajustes>> = Mutex::new(None);

/// Los ajustes de ahora (los de siempre, salvo que una prueba los cambie).
pub fn ajustes() -> Ajustes {
    AJUSTES.lock().ok().and_then(|a| *a).unwrap_or_default()
}

/// Cambia los ajustes (solo para pruebas: trozos pequenos para no mover
/// megas). `None` vuelve a los de siempre.
pub fn poner_ajustes(a: Option<Ajustes>) {
    if let Ok(mut x) = AJUSTES.lock() {
        *x = a.filter(|a| trozo_valido(a.trozo));
    }
}

pub fn trozo_valido(trozo: u32) -> bool {
    (TROZO_MINIMO..=TROZO_MAXIMO).contains(&trozo) && trozo % ALINEACION == 0
}

/// **El manifiesto de un archivo**: su largo, el tamano de trozo, el
/// SHA-256 del archivo entero y el de cada trozo, en hexadecimal minusculo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifiesto {
    pub bytes: i64,
    pub trozo: u32,
    pub resumen: String,
    #[serde(default)]
    pub hashes: Vec<String>,
}

impl Manifiesto {
    pub fn cuantos(&self) -> u32 {
        self.hashes.len() as u32
    }

    pub fn desde(&self, i: u32) -> u64 {
        u64::from(i) * u64::from(self.trozo)
    }

    pub fn largo_de(&self, i: u32) -> usize {
        let desde = self.desde(i);
        let total = self.bytes.max(0) as u64;
        total
            .min(desde + u64::from(self.trozo))
            .saturating_sub(desde) as usize
    }

    /// **Si es coherente** (no se confia en nada de fuera): trozo valido,
    /// largo no negativo, tantos resumenes como trozos y todo en hex.
    pub fn valido(&self) -> bool {
        trozo_valido(self.trozo)
            && self.bytes >= 0
            && hex64(&self.resumen)
            && cuantos(self.bytes, self.trozo) == self.hashes.len() as u64
            && self.hashes.iter().all(|h| hex64(h))
    }
}

/// Cuantos trozos tiene un archivo de `bytes` bytes.
pub fn cuantos(bytes: i64, trozo: u32) -> u64 {
    if bytes <= 0 || trozo == 0 {
        0
    } else {
        (bytes as u64).div_ceil(u64::from(trozo))
    }
}

fn hex64(s: &str) -> bool {
    s.len() == 64
        && s.bytes()
            .all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(&c))
}

/// El SHA-256 de `datos` en hexadecimal minusculo.
pub fn sha(datos: &[u8]) -> String {
    crate::hex::hex(&Sha256::digest(datos))
}

/// **El manifiesto de `archivo`**, de una sola pasada. Si cambio mientras
/// se leia (el largo no cuadra), falla: mejor repetir que mentir.
pub fn manifiesto(archivo: &Path, trozo: u32) -> io::Result<Manifiesto> {
    if !trozo_valido(trozo) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("Trozo de {trozo} bytes"),
        ));
    }
    let mut entrada = File::open(archivo)?;
    let mut entero = Sha256::new();
    let mut hashes = Vec::new();
    let mut buf = vec![0u8; trozo as usize];
    let mut total = 0u64;
    loop {
        let mut n = 0;
        while n < buf.len() {
            let r = entrada.read(&mut buf[n..])?;
            if r == 0 {
                break;
            }
            n += r;
        }
        if n == 0 {
            break;
        }
        entero.update(&buf[..n]);
        hashes.push(sha(&buf[..n]));
        total += n as u64;
        if n < buf.len() {
            break;
        }
    }
    if std::fs::metadata(archivo)?.len() != total {
        return Err(io::Error::other(format!(
            "«{}» cambió mientras se leía",
            archivo.display()
        )));
    }
    Ok(Manifiesto {
        bytes: total as i64,
        trozo,
        resumen: crate::hex::hex(&entero.finalize()),
        hashes,
    })
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Clave {
    ruta: PathBuf,
    largo: u64,
    fecha: i64,
    trozo: u32,
}

static RECORDADOS: Mutex<Option<HashMap<Clave, Manifiesto>>> = Mutex::new(None);

/// **El manifiesto, recordado mientras el archivo no cambie** (mismo largo
/// y fecha): pedir trozos de un video de 2 GB no puede releerlo entero en
/// cada ventana.
pub fn manifiesto_recordado(archivo: &Path, trozo: u32) -> io::Result<Manifiesto> {
    let meta = std::fs::metadata(archivo)?;
    let clave = Clave {
        ruta: archivo.to_path_buf(),
        largo: meta.len(),
        fecha: crate::disco::milis(&meta),
        trozo,
    };
    if let Some(m) = RECORDADOS
        .lock()
        .ok()
        .and_then(|r| r.as_ref().and_then(|r| r.get(&clave).cloned()))
    {
        return Ok(m);
    }
    let m = manifiesto(archivo, trozo)?;
    if let Ok(mut r) = RECORDADOS.lock() {
        let r = r.get_or_insert_with(HashMap::new);
        if r.len() > 256 {
            r.clear();
        }
        r.retain(|k, _| k.ruta != clave.ruta);
        r.insert(clave, m.clone());
    }
    Ok(m)
}

/// Lee el trozo `i` de `archivo` segun `m`.
pub fn leer(archivo: &Path, m: &Manifiesto, i: u32) -> io::Result<Vec<u8>> {
    let mut datos = vec![0u8; m.largo_de(i)];
    let mut f = File::open(archivo)?;
    f.seek(SeekFrom::Start(m.desde(i)))?;
    f.read_exact(&mut datos)?;
    Ok(datos)
}

// ------------------------------------------------------------ los mensajes

/// **Lo que pide quien dirige** (§4.2). Las claves que no se conocen se
/// ignoran; las que faltan toman su valor por defecto.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PeticionDeTrozos {
    pub t: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruta: Option<String>,
    /// `trozos_dame`: el tamano que prefiere quien pide (0: el de quien
    /// responde). `trozos_pide`: el del manifiesto.
    #[serde(skip_serializing_if = "es_cero")]
    pub trozo: u32,
    /// `trozos_pide`, `trozos_van`, `trozos_fin`: la version.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumen: Option<String>,
    /// `trozos_pide`, `trozos_van`: que trozos, en el orden en que viajan.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub indices: Vec<i64>,
    /// `trozos_pon`: el manifiesto de lo que se manda.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifiesto: Option<Manifiesto>,
    /// `trozos_pon`: la miniatura en Base64, si la hay.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previa: Option<String>,
    /// `trozos_dame`: si se quiere la previa.
    #[serde(rename = "conPrevia", skip_serializing_if = "es_falso")]
    pub con_previa: bool,
}

/// **Lo que contesta quien responde** (§4.3). `error` es el mismo campo que
/// el de `Respuesta`.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct RespuestaDeTrozos {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub manifiesto: Option<Manifiesto>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub previa: Option<String>,
    /// `trozos_pon`: los que le faltan (los demas ya los tiene).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub faltan: Option<Vec<i64>>,
    /// `trozos_van`, `trozos_fin`: los que hay que repetir.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub malos: Vec<i64>,
    /// `trozos_pide`: el archivo ya no es esa version; no va nada detras.
    #[serde(skip_serializing_if = "es_falso")]
    pub cambiado: bool,
    /// `trozos_pon`, `trozos_fin`: no se pudo escribir (sin sitio).
    #[serde(skip_serializing_if = "es_falso")]
    pub saltado: bool,
    /// `trozos_fin`: el resumen de lo que quedo escrito.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumen: Option<String>,
}

fn es_cero(n: &u32) -> bool {
    *n == 0
}

fn es_falso(b: &bool) -> bool {
    !*b
}

/// La previa, de bytes al Base64 del cable (nada si esta vacia o es grande).
pub fn previa_a_texto(b: Option<&[u8]>) -> Option<String> {
    use base64::Engine;
    b.filter(|b| !b.is_empty() && b.len() <= PREVIA_MAXIMA)
        .map(|b| base64::engine::general_purpose::STANDARD.encode(b))
}

/// Y del cable a bytes (nada si no se entiende o pasa de [PREVIA_MAXIMA]).
pub fn previa_de_texto(t: Option<&str>) -> Option<Vec<u8>> {
    use base64::Engine;
    t.and_then(|t| base64::engine::general_purpose::STANDARD.decode(t).ok())
        .filter(|b| !b.is_empty() && b.len() <= PREVIA_MAXIMA)
}

// ------------------------------------------------------------ en disco

/// `<raiz>/sincro-trozos`.
pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join(CARPETA)
}

fn llegando(raiz: &Path) -> PathBuf {
    carpeta(raiz).join("llegando")
}

/// El nombre de los ficheros de un archivo a medias: los 32 primeros
/// caracteres del SHA-256 de su ruta relativa.
pub fn nombre(rel: &str) -> String {
    sha(rel.as_bytes())[..32].to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Ficha {
    ruta: String,
    manifiesto: Manifiesto,
}

/// El mapa de bits como `BitSet.toByteArray()` de Java: little-endian, el
/// bit `i` es el trozo `i`, sin ceros al final.
pub fn bits_a_bytes(bits: &[bool]) -> Vec<u8> {
    let mut b = vec![0u8; bits.len().div_ceil(8)];
    for (i, _) in bits.iter().enumerate().filter(|(_, x)| **x) {
        b[i / 8] |= 1 << (i % 8);
    }
    while b.last() == Some(&0) {
        b.pop();
    }
    b
}

/// `BitSet.valueOf(bytes)`, para `n` trozos.
pub fn bytes_a_bits(b: &[u8], n: usize) -> Vec<bool> {
    (0..n)
        .map(|i| b.get(i / 8).is_some_and(|x| x & (1 << (i % 8)) != 0))
        .collect()
}

/// **Un archivo que llega por trozos**, a medias o entero, en
/// `sincro-trozos/llegando/` (§8):
///
/// - `<n>.parte`: los bytes, cada trozo en `indice × trozo`.
/// - `<n>.manifiesto.json`: `{"ruta": R, "manifiesto": M}`. Una vez.
/// - `<n>.estado`: el mapa de bits de los confirmados, reescrito con
///   temporal y renombrado **despues** de bajar el trozo a disco.
///
/// Si llega un manifiesto distinto, lo de antes se tira.
#[derive(Debug)]
pub struct Parcial {
    dir: PathBuf,
    pub rel: String,
    pub manifiesto: Manifiesto,
    base: String,
    confirmados: Vec<bool>,
}

impl Parcial {
    /// Abre (o empieza) lo llegado de `rel` para `m`. Lo de otra version, o
    /// un estado que no cuadra con el `.parte`, se tira.
    pub fn abrir(raiz: &Path, rel: &str, m: &Manifiesto) -> io::Result<Parcial> {
        let dir = llegando(raiz);
        std::fs::create_dir_all(&dir)?;
        let mut p = Parcial {
            dir,
            rel: rel.into(),
            manifiesto: m.clone(),
            base: nombre(rel),
            confirmados: vec![false; m.cuantos() as usize],
        };
        let antes: Option<Ficha> = std::fs::read_to_string(p.ficha())
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok());
        match antes {
            Some(f) if f.ruta == rel && f.manifiesto == *m => {
                let bits = std::fs::read(p.estado()).unwrap_or_default();
                let bits = bytes_a_bits(&bits, m.cuantos() as usize);
                let largo = std::fs::metadata(p.parte()).map_or(0, |x| x.len());
                for (i, b) in bits.into_iter().enumerate() {
                    let i32_ = i as u32;
                    if b && m.desde(i32_) + m.largo_de(i32_) as u64 <= largo {
                        p.confirmados[i] = true;
                    }
                }
            }
            _ => {
                p.borrar();
                let texto = serde_json::to_string(&Ficha {
                    ruta: rel.into(),
                    manifiesto: m.clone(),
                })
                .map_err(io::Error::other)?;
                crate::disco::escribir_atomico(&p.ficha(), texto.as_bytes())?;
            }
        }
        Ok(p)
    }

    pub fn parte(&self) -> PathBuf {
        self.dir.join(format!("{}.parte", self.base))
    }

    fn ficha(&self) -> PathBuf {
        self.dir.join(format!("{}.manifiesto.json", self.base))
    }

    fn estado(&self) -> PathBuf {
        self.dir.join(format!("{}.estado", self.base))
    }

    /// Los trozos que faltan, en orden.
    pub fn faltan(&self) -> Vec<u32> {
        (0..self.manifiesto.cuantos())
            .filter(|i| !self.confirmados[*i as usize])
            .collect()
    }

    pub fn confirmados(&self) -> u32 {
        self.confirmados.iter().filter(|x| **x).count() as u32
    }

    /// Bytes que ya estaban (los que no hace falta mover).
    pub fn ya_tiene(&self) -> i64 {
        (0..self.manifiesto.cuantos())
            .filter(|i| self.confirmados[*i as usize])
            .map(|i| self.manifiesto.largo_de(i) as i64)
            .sum()
    }

    pub fn completo(&self) -> bool {
        self.confirmados.iter().all(|x| *x)
    }

    /// **Pone los trozos buenos de una ventana** (los que su largo y su
    /// resumen cuadran): los escribe, los baja a disco **juntos** y solo
    /// entonces los confirma. Asi un apagon nunca deja confirmado lo que no
    /// llego al disco; lo mas que se pierde es la ventana. Uno malo no se
    /// escribe. Devuelve cuales quedaron y, si el disco fallo, el fallo (lo
    /// escrito antes de el se queda confirmado).
    pub fn poner(&mut self, trozos: &[(u32, &[u8])]) -> (Vec<bool>, io::Result<()>) {
        let mut puestos = vec![false; trozos.len()];
        let r = self.poner_en(trozos, &mut puestos);
        (puestos, r)
    }

    fn poner_en(&mut self, trozos: &[(u32, &[u8])], puestos: &mut [bool]) -> io::Result<()> {
        let mut f: Option<File> = None;
        let mut escritos = Vec::with_capacity(trozos.len());
        let mut fallo = None;
        for (n, &(i, datos)) in trozos.iter().enumerate() {
            if i >= self.manifiesto.cuantos()
                || datos.len() != self.manifiesto.largo_de(i)
                || sha(datos) != self.manifiesto.hashes[i as usize]
            {
                continue;
            }
            let desde = SeekFrom::Start(self.manifiesto.desde(i));
            let escrito = (|| {
                let f = match &mut f {
                    Some(f) => f,
                    None => f.insert(
                        OpenOptions::new()
                            .create(true)
                            .write(true)
                            .truncate(false)
                            .open(self.parte())?,
                    ),
                };
                f.seek(desde)?;
                f.write_all(datos)
            })();
            if let Err(e) = escrito {
                fallo = Some(e);
                break;
            }
            escritos.push((n, i));
        }
        if let Some(f) = f.filter(|_| !escritos.is_empty()) {
            f.sync_data()?;
            drop(f);
            for (n, i) in escritos {
                puestos[n] = true;
                self.confirmados[i as usize] = true;
            }
            self.guardar_estado()?;
        }
        fallo.map_or(Ok(()), Err)
    }

    /// **Comprueba el archivo entero.** Si cuadra, lista vacia. Si no,
    /// relee cada trozo, quita la confirmacion a los malos y los devuelve.
    pub fn comprobar(&mut self) -> io::Result<Vec<u32>> {
        if !self.completo() {
            return Ok(self.faltan());
        }
        let parte = self.parte();
        let largo = std::fs::metadata(&parte).map_or(0, |m| m.len());
        if largo == self.manifiesto.bytes as u64
            && (self.manifiesto.bytes == 0
                || crate::disco::sha256_de(&mut File::open(&parte)?)? == self.manifiesto.resumen)
        {
            if self.manifiesto.bytes == 0 && !parte.exists() {
                File::create(&parte)?;
            }
            return Ok(Vec::new());
        }
        let mut malos: Vec<u32> = (0..self.manifiesto.cuantos())
            .filter(|i| {
                leer(&parte, &self.manifiesto, *i)
                    .map(|d| sha(&d) != self.manifiesto.hashes[*i as usize])
                    .unwrap_or(true)
            })
            .collect();
        if malos.is_empty() {
            malos = (0..self.manifiesto.cuantos()).collect();
        }
        for i in &malos {
            self.confirmados[*i as usize] = false;
        }
        if largo > self.manifiesto.bytes as u64 {
            OpenOptions::new()
                .write(true)
                .open(&parte)?
                .set_len(self.manifiesto.bytes as u64)?;
        }
        self.guardar_estado()?;
        Ok(malos)
    }

    /// **A su sitio, renombrando** el `.parte` ya comprobado encima del
    /// archivo ([crate::disco::Disco::poner_llegado]). Si quedo, se borra lo
    /// de aqui.
    pub fn instalar<D: crate::disco::Disco + ?Sized>(&self, d: &D, chat: &str) -> io::Result<bool> {
        let parte = self.parte();
        if !parte.exists() {
            File::create(&parte)?;
        }
        let ok = d.poner_llegado(chat, &self.rel, &parte)?;
        if ok {
            self.borrar();
        }
        Ok(ok)
    }

    pub fn borrar(&self) {
        let _ = std::fs::remove_file(self.parte());
        let _ = std::fs::remove_file(self.ficha());
        let _ = std::fs::remove_file(self.estado());
    }

    fn guardar_estado(&self) -> io::Result<()> {
        let tmp = self.dir.join(format!("{}.estado.tmp", self.base));
        std::fs::write(&tmp, bits_a_bytes(&self.confirmados))?;
        std::fs::rename(&tmp, self.estado())
    }
}

/// **Tira lo llegado a medias que nadie retoma**: cada archivo a medias se
/// tira entero si **ninguno** de sus ficheros se ha tocado en
/// [DIAS_DE_PARCIAL] dias; los `.tmp` sueltos de mas de una hora, y las
/// previas que llevan ese tiempo esperando. Devuelve cuantos tiro.
pub fn limpiar_viejos(raiz: &Path, ahora: i64) -> usize {
    let tope = DIAS_DE_PARCIAL * 24 * 3_600_000;
    let tocado = |p: &Path| {
        std::fs::metadata(p)
            .map(|m| crate::disco::milis(&m))
            .unwrap_or(0)
    };
    let mut n = 0;
    let mut grupos: HashMap<String, Vec<PathBuf>> = HashMap::new();
    if let Ok(dir) = std::fs::read_dir(llegando(raiz)) {
        for e in dir.flatten() {
            let p = e.path();
            if !p.is_file() {
                continue;
            }
            let nombre = e.file_name().to_string_lossy().to_string();
            let base = nombre.split('.').next().unwrap_or_default().to_string();
            grupos.entry(base).or_default().push(p);
        }
    }
    for grupo in grupos.values() {
        let ultimo = grupo.iter().map(|p| tocado(p)).max().unwrap_or(0);
        for p in grupo {
            let tirar = ahora - ultimo > tope
                || (p.to_string_lossy().ends_with(".tmp") && ahora - tocado(p) > 3_600_000);
            if tirar && std::fs::remove_file(p).is_ok() {
                n += 1;
            }
        }
    }
    if let Ok(dir) = std::fs::read_dir(carpeta(raiz).join("previas")) {
        for e in dir.flatten() {
            let p = e.path();
            if p.is_file() && ahora - tocado(&p) > tope && std::fs::remove_file(&p).is_ok() {
                n += 1;
            }
        }
    }
    n
}

/// **Lo que se sabe de un archivo a medias** ([hueco]).
#[derive(Debug, Clone, PartialEq)]
pub struct Hueco {
    pub rel: String,
    pub bytes: i64,
    pub resumen: String,
    pub confirmados: u32,
    pub trozos: u32,
    pub llegados: i64,
    /// Los bytes seguidos desde el principio que ya son buenos: lo que un
    /// reproductor puede leer mientras llega el resto.
    pub seguidos: i64,
}

impl Hueco {
    pub fn fraccion(&self) -> f32 {
        if self.bytes <= 0 {
            1.0
        } else {
            (self.llegados as f32 / self.bytes as f32).clamp(0.0, 1.0)
        }
    }
}

/// **El hueco de `rel`** (la «tabla de huecos»): si de ese archivo hay algo
/// llegando por trozos, cuantos trozos hay confirmados de cuantos y que
/// version es; `None` si no hay nada a medias. Asi una pantalla distingue
/// «no existe» de «aun llegando (40 %)». Solo lee: no toca nada en disco.
pub fn hueco(raiz: &Path, rel: &str) -> Option<Hueco> {
    let dir = llegando(raiz);
    let base = nombre(rel);
    let ficha: Ficha = std::fs::read_to_string(dir.join(format!("{base}.manifiesto.json")))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .filter(|f: &Ficha| f.ruta == rel)?;
    let m = ficha.manifiesto;
    let largo = std::fs::metadata(dir.join(format!("{base}.parte"))).map_or(0, |x| x.len());
    let bits = bytes_a_bits(
        &std::fs::read(dir.join(format!("{base}.estado"))).unwrap_or_default(),
        m.cuantos() as usize,
    );
    let vale = |i: u32| bits[i as usize] && m.desde(i) + m.largo_de(i) as u64 <= largo;
    let confirmados = (0..m.cuantos()).filter(|i| vale(*i)).count() as u32;
    let llegados = (0..m.cuantos())
        .filter(|i| vale(*i))
        .map(|i| m.largo_de(i) as i64)
        .sum();
    let primero_que_falta = (0..m.cuantos()).find(|i| !vale(*i)).unwrap_or(m.cuantos());
    Some(Hueco {
        rel: rel.into(),
        bytes: m.bytes,
        resumen: m.resumen.clone(),
        confirmados,
        trozos: m.cuantos(),
        llegados,
        seguidos: (m.desde(primero_que_falta) as i64).min(m.bytes),
    })
}

/// **Lo que se puede reproducir de un video que aun llega** (Android
/// `ArchivoQueLlega.porTrozos`, `sincro-trozos/llegando`): el `.parte` y los
/// bytes seguidos y confirmados desde el principio. El `.parte` se escribe
/// a saltos, asi que no vale su largo: solo el prefijo de trozos seguidos.
/// Al instalarse se renombra encima de la ruta; entonces esto da `None` y
/// se lee el archivo entero.
pub fn llegando_de(raiz: &Path, rel: &str) -> Option<(PathBuf, i64, i64)> {
    let h = hueco(raiz, rel)?;
    let parte = llegando(raiz).join(format!("{}.parte", nombre(rel)));
    parte.is_file().then_some((parte, h.seguidos, h.bytes))
}

// ------------------------------------------------------------ previas

/// **Las miniaturas que viajan antes que el original** (Android
/// `PreviasDeLaSincro`). Quien manda un archivo por trozos puede meter en
/// su manifiesto una previa pequena (≤ 32 KB); quien la recibe la guarda en
/// `sincro-trozos/previas/<n>.bin` hasta que llega el original.
///
/// Esto **no genera miniaturas**: [previas::poner_hacedor] es el enganche
/// que pone la aplicacion; sin el, los manifiestos van sin previa.
pub mod previas {
    use super::*;

    type Hacedor = Box<dyn Fn(&Path, &str) -> Option<Vec<u8>> + Send + Sync>;

    static HACER: Mutex<Option<Hacedor>> = Mutex::new(None);

    /// Quien sabe hacer la previa de un archivo (la aplicacion).
    pub fn poner_hacedor(f: Option<Hacedor>) {
        if let Ok(mut h) = HACER.lock() {
            *h = f;
        }
    }

    fn archivo(raiz: &Path, rel: &str) -> PathBuf {
        carpeta(raiz)
            .join("previas")
            .join(format!("{}.bin", nombre(rel)))
    }

    /// La previa de `rel` mientras falta el original, si la hay.
    pub fn de(raiz: &Path, rel: &str) -> Option<Vec<u8>> {
        std::fs::read(archivo(raiz, rel)).ok()
    }

    /// La previa de un archivo de aqui, o nada.
    pub fn sacar(f: &Path, rel: &str) -> Option<Vec<u8>> {
        let h = HACER.lock().ok()?;
        h.as_ref()?(f, rel).filter(|b| !b.is_empty() && b.len() <= PREVIA_MAXIMA)
    }

    pub fn guardar(raiz: &Path, rel: &str, previa: Option<&[u8]>) {
        let Some(b) = previa else { return };
        let f = archivo(raiz, rel);
        if let Some(p) = f.parent() {
            let _ = std::fs::create_dir_all(p);
        }
        let _ = std::fs::write(f, b);
    }

    pub fn quitar(raiz: &Path, rel: &str) {
        let _ = std::fs::remove_file(archivo(raiz, rel));
    }
}

// ------------------------------------------------------------ urgencias

/// **«Pasala delante»** (Android `UrgenciasDeTrozos`): una pantalla (el
/// visor, la galeria) que necesita ya el original de `rel` lo dice aqui; la
/// vuelta en marcha lo mira entre ventana y ventana y lo pasa delante: lo
/// ultimo pedido, primero. Sin vuelta en marcha no hace nada.
pub mod urgencias {
    use super::*;

    static PEDIDOS: Mutex<Option<(u64, HashMap<String, u64>)>> = Mutex::new(None);

    pub fn pedir(rel: &str) {
        if let Ok(mut p) = PEDIDOS.lock() {
            let (n, m) = p.get_or_insert_with(|| (0, HashMap::new()));
            *n += 1;
            m.insert(rel.to_string(), *n);
        }
    }

    pub fn olvidar(rel: &str) {
        if let Ok(mut p) = PEDIDOS.lock()
            && let Some((_, m)) = p.as_mut()
        {
            m.remove(rel);
        }
    }

    /// Los pedidos de entre `rels`, del mas antiguo al mas nuevo.
    pub fn pedidos_de<'r>(rels: impl Iterator<Item = &'r String>) -> Vec<String> {
        let Ok(p) = PEDIDOS.lock() else {
            return Vec::new();
        };
        let Some((_, m)) = p.as_ref() else {
            return Vec::new();
        };
        let mut v: Vec<(u64, String)> = rels
            .filter_map(|r| m.get(r).map(|n| (*n, r.clone())))
            .collect();
        v.sort();
        v.into_iter().map(|(_, r)| r).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn dir(etiqueta: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("trozos-{etiqueta}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn bytes(n: usize) -> Vec<u8> {
        (0..n).map(|i| (i * 31 % 251) as u8).collect()
    }

    #[test]
    fn el_manifiesto_parte_en_trozos_alineados() {
        let d = dir("manifiesto");
        let f = d.join("a.bin");
        let datos = bytes(150_000);
        std::fs::write(&f, &datos).unwrap();
        let m = manifiesto(&f, 65_536).unwrap();
        assert_eq!(m.bytes, 150_000);
        assert_eq!(m.cuantos(), 3);
        assert_eq!(m.largo_de(2), 150_000 - 2 * 65_536);
        assert_eq!(m.resumen, sha(&datos));
        assert_eq!(m.hashes[1], sha(&datos[65_536..131_072]));
        assert!(m.valido());
        assert_eq!(leer(&f, &m, 2).unwrap(), datos[131_072..].to_vec());
        // Vacio: ningun trozo.
        std::fs::write(&f, b"").unwrap();
        let v = manifiesto(&f, 65_536).unwrap();
        assert_eq!(v.cuantos(), 0);
        assert!(v.valido());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn un_manifiesto_de_fuera_se_valida() {
        let bueno = Manifiesto {
            bytes: 70_000,
            trozo: 65_536,
            resumen: "a".repeat(64),
            hashes: vec!["b".repeat(64), "c".repeat(64)],
        };
        assert!(bueno.valido());
        assert!(
            !Manifiesto {
                trozo: 65_537,
                ..bueno.clone()
            }
            .valido()
        );
        assert!(
            !Manifiesto {
                trozo: 4096,
                ..bueno.clone()
            }
            .valido()
        );
        assert!(
            !Manifiesto {
                bytes: -1,
                ..bueno.clone()
            }
            .valido()
        );
        assert!(
            !Manifiesto {
                hashes: vec!["b".repeat(64)],
                ..bueno.clone()
            }
            .valido()
        );
        assert!(
            !Manifiesto {
                resumen: "A".repeat(64),
                ..bueno.clone()
            }
            .valido()
        );
        assert!(
            !Manifiesto {
                hashes: vec!["b".repeat(63), "c".repeat(64)],
                ..bueno
            }
            .valido()
        );
    }

    #[test]
    fn los_mensajes_son_los_del_movil() {
        let p = PeticionDeTrozos {
            t: DAME.into(),
            chat: Some("general".into()),
            ruta: Some("guardados/x.jpg".into()),
            trozo: TROZO,
            con_previa: true,
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"t":"trozos_dame","chat":"general","ruta":"guardados/x.jpg","trozo":524288,"conPrevia":true}"#
        );
        // Lo que no se conoce se ignora; lo que falta, por defecto.
        let r: RespuestaDeTrozos = serde_json::from_str(r#"{"faltan":[],"otra":1}"#).unwrap();
        assert_eq!(r.faltan, Some(vec![]));
        assert!(r.malos.is_empty() && !r.saltado);
        assert_eq!(
            serde_json::to_string(&RespuestaDeTrozos {
                faltan: Some(vec![]),
                ..Default::default()
            })
            .unwrap(),
            r#"{"faltan":[]}"#
        );
    }

    #[test]
    fn el_estado_es_el_bitset_de_java() {
        let mut v = vec![false; 20];
        v[0] = true;
        v[9] = true;
        assert_eq!(bits_a_bytes(&v), vec![0x01, 0x02]);
        assert_eq!(bytes_a_bits(&[0x01, 0x02], 20), v);
        assert!(bits_a_bytes(&[false; 9]).is_empty());
    }

    #[test]
    fn el_parcial_reanuda_desde_lo_confirmado() {
        let d = dir("parcial");
        let datos = bytes(200_000);
        let f = d.join("origen.bin");
        std::fs::write(&f, &datos).unwrap();
        let m = manifiesto(&f, 65_536).unwrap();
        let mut p = Parcial::abrir(&d, "guardados/v.mp4", &m).unwrap();
        assert_eq!(p.faltan(), vec![0, 1, 2, 3]);
        // Uno malo no se confirma.
        assert!(!p.poner(&[(1, &datos[..65_536])]).0[0]);
        assert!(p.poner(&[(1, &leer(&f, &m, 1).unwrap())]).0[0]);
        assert!(p.poner(&[(3, &leer(&f, &m, 3).unwrap())]).0[0]);
        // El hueco: dos de cuatro, y nada seguido desde el principio.
        let h = hueco(&d, "guardados/v.mp4").unwrap();
        assert_eq!((h.confirmados, h.trozos, h.seguidos), (2, 4, 0));
        drop(p);
        // Otra vez, la misma version: sigue donde estaba.
        let mut p = Parcial::abrir(&d, "guardados/v.mp4", &m).unwrap();
        assert_eq!(p.faltan(), vec![0, 2]);
        assert_eq!(p.ya_tiene(), 65_536 + (200_000 - 3 * 65_536));
        assert!(p.poner(&[(0, &leer(&f, &m, 0).unwrap())]).0[0]);
        assert_eq!(hueco(&d, "guardados/v.mp4").unwrap().seguidos, 2 * 65_536);
        assert!(p.poner(&[(2, &leer(&f, &m, 2).unwrap())]).0[0]);
        assert!(p.comprobar().unwrap().is_empty());
        assert_eq!(std::fs::read(p.parte()).unwrap(), datos);
        // Tocado en disco: solo el trozo malo se repite.
        let mut todo = datos.clone();
        todo[70_000] ^= 0xff;
        std::fs::write(p.parte(), &todo).unwrap();
        assert_eq!(p.comprobar().unwrap(), vec![1]);
        assert_eq!(p.faltan(), vec![1]);
        // Otra version: lo de antes se tira.
        let m2 = Manifiesto {
            resumen: "0".repeat(64),
            ..m.clone()
        };
        let p2 = Parcial::abrir(&d, "guardados/v.mp4", &m2).unwrap();
        assert_eq!(p2.faltan().len(), 4);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_limpieza_tira_lo_que_nadie_toco_en_siete_dias() {
        let d = dir("limpieza");
        let m = Manifiesto {
            bytes: 10,
            trozo: 65_536,
            resumen: "a".repeat(64),
            hashes: vec!["b".repeat(64)],
        };
        let p = Parcial::abrir(&d, "guardados/a.jpg", &m).unwrap();
        previas::guardar(&d, "guardados/a.jpg", Some(b"previa"));
        let ahora = crate::disco::milis(&std::fs::metadata(llegando(&d)).unwrap());
        assert_eq!(limpiar_viejos(&d, ahora + 3_600_000), 0);
        assert!(hueco(&d, "guardados/a.jpg").is_some());
        assert_eq!(limpiar_viejos(&d, ahora + 8 * 24 * 3_600_000), 2);
        assert!(hueco(&d, "guardados/a.jpg").is_none());
        drop(p);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn la_urgencia_mas_nueva_va_la_ultima() {
        urgencias::pedir("prueba-urg/a");
        urgencias::pedir("prueba-urg/b");
        urgencias::pedir("prueba-urg/a");
        let rels = ["prueba-urg/a".to_string(), "prueba-urg/b".to_string()];
        assert_eq!(
            urgencias::pedidos_de(rels.iter()),
            vec!["prueba-urg/b", "prueba-urg/a"]
        );
        urgencias::olvidar("prueba-urg/a");
        urgencias::olvidar("prueba-urg/b");
        assert!(urgencias::pedidos_de(rels.iter()).is_empty());
    }
}
