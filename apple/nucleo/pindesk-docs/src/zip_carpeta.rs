//! **Un ZIP del chat como mini carpeta** (Android 0.236, `guardados/zip/`:
//! `ArchivoZip.kt` y `CarpetaZip.kt`; el usuario: «si subo un zip, que se
//! vea como una mini carpeta; pueda abrir cada archivo independientemente
//! pero se abra con todas sus referencias»). El mensaje sigue siendo el
//! `.zip` (se sincroniza tal cual); la mini carpeta se saca de el:
//!
//! - su arbol se lee del indice del ZIP, sin sacar nada;
//! - al abrir un archivo, el ZIP **entero** se saca una vez en la cache, en
//!   su carpeta (`<cache>/<huella>/`, la huella de ruta, peso y fecha): asi
//!   cada visor encuentra lo que el archivo referencia por su ruta relativa
//!   (el DWG su ortofoto, un HTML sus imagenes y su CSS, un OBJ su MTL). Si
//!   no cabe entero (por los limites o el sitio libre), solo lo de la
//!   carpeta del archivo;
//! - la cache se poda: solo las ultimas [`EN_CACHE`].
//!
//! Con las defensas que hacen falta con un archivo que llega de cualquier
//! sitio:
//!
//! - **Zip-slip**: un nombre absoluto (`/etc/x`, `C:\x`) o con `..` no sale
//!   nunca de su carpeta: se queda fuera (y se cuenta en
//!   [`ArchivoZip::omitidas`]).
//! - **Bombas**: un tope de entradas, de bytes en total y por entrada, y de
//!   cuanto puede crecer al descomprimir ([`Limites`]); lo que sale nunca
//!   pasa de lo que el indice dice que mide, y se comprueba su CRC.
//! - **Con contrasena**: se ven en el arbol, pero no se sacan (se dice).
//! - **Nombres**: UTF-8 si el ZIP lo marca o si los bytes lo son; si no,
//!   CP437, la pagina de los ZIP de Windows.

use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Cuantas carpetas de ZIP sacadas se quedan en la cache.
pub const EN_CACHE: usize = 6;
/// La marca de un ZIP sacado entero.
const LISTO: &str = ".pindesk-zip-listo";

/// Por que no se pudo (para decirlo en el idioma de la app).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fallo {
    /// No es un ZIP, esta roto o cortado, o lo sacado no cuadra (su CRC o su
    /// tamano): `nombre` de la entrada si es de una.
    Roto(Option<String>),
    /// Va con contrasena.
    ConContrasena(String),
    /// Usa una compresion que PinDesk no lee.
    Compresion(String),
    /// Demasiado grande, demasiados archivos o crece demasiado (una bomba).
    DemasiadoGrande(Option<String>),
    /// No se pudo escribir en el disco.
    Disco(String),
}

impl std::fmt::Display for Fallo {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Fallo::Roto(n) => write!(f, "zip roto {}", n.as_deref().unwrap_or("")),
            Fallo::ConContrasena(n) => write!(f, "con contraseña: {n}"),
            Fallo::Compresion(n) => write!(f, "compresión no soportada: {n}"),
            Fallo::DemasiadoGrande(n) => {
                write!(f, "demasiado grande {}", n.as_deref().unwrap_or(""))
            }
            Fallo::Disco(e) => write!(f, "disco: {e}"),
        }
    }
}

/// Los topes contra las bombas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limites {
    pub entradas: usize,
    pub total: u64,
    pub por_entrada: u64,
    /// Lo que puede crecer una entrada grande al descomprimir.
    pub proporcion: u64,
    /// Desde que tamano se mira la proporcion.
    pub desde_proporcion: u64,
}

impl Default for Limites {
    fn default() -> Self {
        Limites {
            entradas: 50_000,
            total: 4 << 30,
            por_entrada: 2 << 30,
            proporcion: 1_000,
            desde_proporcion: 64 << 20,
        }
    }
}

/// Una entrada: `ruta` ya limpia (con «/», sin `..`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entrada {
    pub ruta: String,
    pub carpeta: bool,
    /// Guardada (0), Deflate (8) u otra.
    pub metodo: u16,
    pub comprimido: u64,
    pub tamano: u64,
    pub cifrada: bool,
    /// Su numero en el ZIP (`None`: una carpeta que el ZIP no apunta).
    indice: Option<usize>,
}

impl Entrada {
    pub fn nombre(&self) -> &str {
        let r = self.ruta.trim_end_matches('/');
        r.rsplit_once('/').map_or(r, |(_, n)| n)
    }

    pub fn padre(&self) -> &str {
        let r = self.ruta.trim_end_matches('/');
        r.rsplit_once('/').map_or("", |(p, _)| p)
    }

    pub fn se_saca(&self) -> bool {
        !self.cifrada && matches!(self.metodo, 0 | 8)
    }
}

/// El indice de un ZIP.
#[derive(Debug, Clone)]
pub struct ArchivoZip {
    pub archivo: PathBuf,
    pub entradas: Vec<Entrada>,
    /// Los nombres que se quedan fuera (se saldrian de su carpeta).
    pub omitidas: Vec<String>,
}

/// Los 128 de arriba de CP437.
const CP437_ALTO: &str = "ÇüéâäàåçêëèïîìÄÅÉæÆôöòûùÿÖÜ¢£¥₧ƒáíóúñÑªº¿⌐¬½¼¡«»░▒▓│┤╡╢╖╕╣║╗╝╜╛┐└┴┬├─┼╞╟╚╔╩╦╠═╬╧╨╤╥╙╘╒╓╫╪┘┌█▄▌▐▀αßΓπΣσµτΦΘΩδ∞φε∩≡±≥≤⌠⌡÷≈°∙·√ⁿ²■\u{a0}";

/// El nombre de una entrada: UTF-8 si lo marca o si lo es; si no, CP437.
pub fn nombre_de(b: &[u8], utf8: bool) -> String {
    if let Ok(s) = std::str::from_utf8(b) {
        return s.to_string();
    }
    if utf8 {
        return String::from_utf8_lossy(b).into_owned();
    }
    let alto: Vec<char> = CP437_ALTO.chars().collect();
    b.iter()
        .map(|&c| {
            if c < 128 {
                c as char
            } else {
                alto.get(c as usize - 128).copied().unwrap_or('?')
            }
        })
        .collect()
}

/// La ruta limpia de una entrada: «/» como separador, sin «./», y **`None`
/// si se saldria de su carpeta** (absoluta, con unidad de Windows o con
/// `..`) o si queda vacia.
pub fn limpiar(nombre: &str) -> Option<String> {
    let n = nombre.replace('\\', "/");
    let b = n.as_bytes();
    if n.starts_with('/') || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':') {
        return None;
    }
    let trozos: Vec<&str> = n
        .split('/')
        .filter(|t| !t.is_empty() && *t != ".")
        .collect();
    if trozos.is_empty() || trozos.iter().any(|t| *t == ".." || t.contains('\0')) {
        return None;
    }
    let mut r = trozos.join("/");
    if n.ends_with('/') {
        r.push('/');
    }
    Some(r)
}

/// `ruta` dentro de `raiz`, o `None` si se saliera (por si acaso, ademas
/// de [`limpiar`]).
pub fn dentro(raiz: &Path, ruta: &str) -> Option<PathBuf> {
    let limpia = limpiar(ruta)?;
    let mut f = raiz.to_path_buf();
    for t in limpia.trim_end_matches('/').split('/') {
        // Ni una unidad ni un nombre raro de Windows a mitad de ruta.
        if t.contains(':') {
            return None;
        }
        f.push(t);
    }
    f.starts_with(raiz).then_some(f)
}

fn roto<E>(_: E) -> Fallo {
    Fallo::Roto(None)
}

impl ArchivoZip {
    /// Lee el indice de `f`.
    pub fn abrir(f: &Path, limites: &Limites) -> Result<ArchivoZip, Fallo> {
        let fichero = std::fs::File::open(f).map_err(|e| Fallo::Disco(e.to_string()))?;
        let mut z = zip::ZipArchive::new(std::io::BufReader::new(fichero)).map_err(roto)?;
        if z.len() > limites.entradas {
            return Err(Fallo::DemasiadoGrande(None));
        }
        let mut entradas = Vec::with_capacity(z.len());
        let mut omitidas = Vec::new();
        for i in 0..z.len() {
            let e = z.by_index_raw(i).map_err(roto)?;
            let crudo = e.name_raw().to_vec();
            let nombre = if std::str::from_utf8(&crudo).is_ok() {
                nombre_de(&crudo, true)
            } else {
                e.name().to_string()
            };
            let Some(limpia) = limpiar(&nombre) else {
                omitidas.push(nombre);
                continue;
            };
            let metodo = match e.compression() {
                zip::CompressionMethod::Stored => 0,
                zip::CompressionMethod::Deflated => 8,
                _ => 99,
            };
            entradas.push(Entrada {
                carpeta: nombre.ends_with('/') || nombre.ends_with('\\') || e.is_dir(),
                ruta: limpia,
                metodo,
                comprimido: e.compressed_size(),
                tamano: e.size(),
                cifrada: e.encrypted(),
                indice: Some(i),
            });
        }
        Ok(ArchivoZip {
            archivo: f.to_path_buf(),
            entradas,
            omitidas,
        })
    }

    /// Lo que hay en `carpeta` (ruta sin «/» final; "" la raiz): carpetas
    /// primero, por nombre.
    pub fn dentro_de(&self, carpeta: &str) -> Vec<Entrada> {
        let pref = if carpeta.is_empty() {
            String::new()
        } else {
            format!("{carpeta}/")
        };
        let mut hijos: Vec<(String, Entrada)> = Vec::new();
        let mut poner = |k: String, e: Entrada, manda: bool| {
            if let Some(h) = hijos.iter_mut().find(|(c, _)| *c == k) {
                if manda {
                    h.1 = e;
                }
            } else {
                hijos.push((k, e));
            }
        };
        for e in &self.entradas {
            let Some(resto) = e.ruta.strip_prefix(&pref) else {
                continue;
            };
            let resto = resto.trim_end_matches('/');
            if resto.is_empty() {
                continue;
            }
            match resto.split_once('/') {
                // Una carpeta que el ZIP no apunta por si misma: se pone igual.
                Some((primero, _)) => poner(
                    format!("{primero}/"),
                    Entrada {
                        ruta: format!("{pref}{primero}/"),
                        carpeta: true,
                        metodo: 0,
                        comprimido: 0,
                        tamano: 0,
                        cifrada: false,
                        indice: None,
                    },
                    false,
                ),
                None if e.carpeta => poner(format!("{resto}/"), e.clone(), true),
                None => poner(resto.to_string(), e.clone(), true),
            }
        }
        let mut v: Vec<Entrada> = hijos.into_iter().map(|(_, e)| e).collect();
        v.sort_by(|a, b| {
            (!a.carpeta, a.nombre().to_lowercase()).cmp(&(!b.carpeta, b.nombre().to_lowercase()))
        });
        v
    }

    /// Los archivos (no carpetas).
    pub fn archivos(&self) -> impl Iterator<Item = &Entrada> {
        self.entradas.iter().filter(|e| !e.carpeta)
    }

    /// Lo que mide todo descomprimido, segun el indice.
    pub fn tamano_total(&self) -> u64 {
        self.archivos().map(|e| e.tamano).sum()
    }

    /// La entrada de `ruta` (sin mirar mayusculas si no esta exacta).
    pub fn entrada(&self, ruta: &str) -> Option<&Entrada> {
        self.entradas.iter().find(|e| e.ruta == ruta).or_else(|| {
            let r = ruta.to_lowercase();
            self.entradas.iter().find(|e| e.ruta.to_lowercase() == r)
        })
    }

    /// Saca `e` en `destino` (la raiz de lo sacado: la entrada va en su
    /// ruta dentro). Se escribe aparte y se renombra al acabar: uno a
    /// medias no se confunde con uno sacado.
    pub fn sacar(&self, e: &Entrada, destino: &Path, l: &Limites) -> Result<PathBuf, Fallo> {
        let nombre = || Some(e.nombre().to_string());
        let salida = dentro(destino, &e.ruta).ok_or(Fallo::Roto(nombre()))?;
        if e.carpeta {
            std::fs::create_dir_all(&salida).map_err(|x| Fallo::Disco(x.to_string()))?;
            return Ok(salida);
        }
        if e.cifrada {
            return Err(Fallo::ConContrasena(e.nombre().into()));
        }
        if !e.se_saca() {
            return Err(Fallo::Compresion(e.nombre().into()));
        }
        if e.tamano > l.por_entrada
            || (e.tamano > l.desde_proporcion
                && e.comprimido > 0
                && e.tamano / e.comprimido > l.proporcion)
        {
            return Err(Fallo::DemasiadoGrande(nombre()));
        }
        if std::fs::metadata(&salida).is_ok_and(|m| m.is_file() && m.len() == e.tamano) {
            return Ok(salida);
        }
        if let Some(p) = salida.parent() {
            std::fs::create_dir_all(p).map_err(|x| Fallo::Disco(x.to_string()))?;
        }
        let mut tmp = salida.clone().into_os_string();
        tmp.push(".parte");
        let tmp = PathBuf::from(tmp);
        let r = self.sacar_a(e, &tmp);
        if let Err(x) = r {
            let _ = std::fs::remove_file(&tmp);
            return Err(x);
        }
        std::fs::rename(&tmp, &salida).map_err(|x| {
            let _ = std::fs::remove_file(&tmp);
            Fallo::Disco(x.to_string())
        })?;
        Ok(salida)
    }

    fn sacar_a(&self, e: &Entrada, tmp: &Path) -> Result<(), Fallo> {
        let nombre = || Some(e.nombre().to_string());
        let i = e.indice.ok_or(Fallo::Roto(nombre()))?;
        let f = std::fs::File::open(&self.archivo).map_err(|x| Fallo::Disco(x.to_string()))?;
        let mut z = zip::ZipArchive::new(std::io::BufReader::new(f)).map_err(roto)?;
        let dentro = z.by_index(i).map_err(|x| match x {
            zip::result::ZipError::UnsupportedArchive(m) if m.contains("assword") => {
                Fallo::ConContrasena(e.nombre().into())
            }
            zip::result::ZipError::UnsupportedArchive(_) => Fallo::Compresion(e.nombre().into()),
            _ => Fallo::Roto(nombre()),
        })?;
        let mut out = std::io::BufWriter::new(
            std::fs::File::create(tmp).map_err(|x| Fallo::Disco(x.to_string()))?,
        );
        // Nunca mas de lo que dice el indice: una bomba que miente sobre su
        // tamano se corta aqui. El lector del ZIP comprueba el CRC al final.
        let mut lector = dentro.take(e.tamano.saturating_add(1));
        let mut buf = vec![0u8; 1 << 16];
        let mut escritos = 0u64;
        loop {
            let n = lector.read(&mut buf).map_err(|_| Fallo::Roto(nombre()))?;
            if n == 0 {
                break;
            }
            escritos += n as u64;
            if escritos > e.tamano {
                return Err(Fallo::DemasiadoGrande(nombre()));
            }
            out.write_all(&buf[..n])
                .map_err(|x| Fallo::Disco(x.to_string()))?;
        }
        if escritos != e.tamano {
            return Err(Fallo::Roto(nombre()));
        }
        out.flush().map_err(|x| Fallo::Disco(x.to_string()))?;
        Ok(())
    }

    /// Saca todo lo que se puede en `destino`. `al_avanzar`: bytes sacados y
    /// total. Devuelve los fallos de cada entrada (las demas salen igual).
    pub fn sacar_todo(
        &self,
        destino: &Path,
        l: &Limites,
        al_avanzar: &mut dyn FnMut(u64, u64),
    ) -> Result<Vec<Fallo>, Fallo> {
        let total = self.tamano_total();
        if total > l.total {
            return Err(Fallo::DemasiadoGrande(None));
        }
        let mut fallos = Vec::new();
        let mut hecho = 0u64;
        for e in self.archivos() {
            if let Err(f) = self.sacar(e, destino, l) {
                fallos.push(f);
            }
            hecho += e.tamano;
            al_avanzar(hecho, total);
        }
        Ok(fallos)
    }
}

pub fn es_zip(nombre: &str) -> bool {
    nombre
        .rsplit_once('.')
        .is_some_and(|(_, e)| e.eq_ignore_ascii_case("zip"))
}

/// La huella de un ZIP (ruta, peso y fecha), para su carpeta en la cache.
pub fn huella(zip: &Path) -> String {
    let m = std::fs::metadata(zip).ok();
    let fecha = m
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_millis());
    let texto = format!(
        "{}|{}|{fecha}",
        zip.display(),
        m.as_ref().map_or(0, |m| m.len())
    );
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// La carpeta donde se saca `zip` dentro de `cache`.
pub fn carpeta_de(cache: &Path, zip: &Path) -> PathBuf {
    cache.join(huella(zip))
}

/// Si `archivo` es algo sacado de un ZIP en `cache`: la carpeta raiz de ese
/// ZIP (para buscar sus referencias).
pub fn raiz_de(cache: &Path, archivo: &Path) -> Option<PathBuf> {
    let c = cache.canonicalize().ok()?;
    let a = archivo.canonicalize().ok()?;
    let resto = a.strip_prefix(&c).ok()?;
    let primero = resto.components().next()?;
    Some(c.join(primero))
}

/// Fuera las carpetas de ZIP viejas: se quedan las [`EN_CACHE`] mas
/// recientes (y `menos`, la que se va a usar).
pub fn podar(cache: &Path, menos: Option<&Path>) {
    let Ok(l) = std::fs::read_dir(cache) else {
        return;
    };
    let mut todas: Vec<(std::time::SystemTime, PathBuf)> = l
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .map(|e| e.path())
        .filter(|p| Some(p.as_path()) != menos)
        .filter_map(|p| Some((std::fs::metadata(&p).ok()?.modified().ok()?, p)))
        .collect();
    todas.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (_, p) in todas.into_iter().skip(EN_CACHE - 1) {
        let _ = std::fs::remove_dir_all(p);
    }
}

/// **Saca `e` de `zip` para abrirla con sus referencias**: el ZIP entero si
/// cabe (una vez), o la carpeta de la entrada. `libre`: el sitio libre en la
/// cache. Devuelve el archivo sacado.
pub fn sacar_para_abrir(
    cache: &Path,
    zip: &ArchivoZip,
    e: &Entrada,
    libre: u64,
    l: &Limites,
    al_avanzar: &mut dyn FnMut(u64, u64),
) -> Result<PathBuf, Fallo> {
    let carpeta = carpeta_de(cache, &zip.archivo);
    let listo = carpeta.join(LISTO);
    if !listo.is_file() {
        podar(cache, Some(&carpeta));
        std::fs::create_dir_all(&carpeta).map_err(|x| Fallo::Disco(x.to_string()))?;
        let total = zip.tamano_total();
        let margen = 200u64 << 20;
        if total <= l.total && total.saturating_add(margen) < libre {
            zip.sacar_todo(&carpeta, l, al_avanzar)?;
            let _ = std::fs::write(&listo, "1");
        } else {
            // Solo lo de su carpeta (y sus subcarpetas), donde suelen estar
            // sus referencias.
            let pref = if e.padre().is_empty() {
                String::new()
            } else {
                format!("{}/", e.padre())
            };
            let a_sacar: Vec<&Entrada> = zip
                .archivos()
                .filter(|x| x.ruta.starts_with(&pref))
                .collect();
            let suma: u64 = a_sacar.iter().map(|x| x.tamano).sum();
            if suma.saturating_add(margen) < libre {
                for x in a_sacar {
                    let _ = zip.sacar(x, &carpeta, l);
                }
            }
        }
    }
    // Es de las recientes (la poda mira la fecha).
    let _ = std::fs::File::options()
        .append(true)
        .open(&listo)
        .or_else(|_| std::fs::File::create(carpeta.join(".pindesk-zip-usado")));
    zip.sacar(e, &carpeta, l)
}

/// **El plano principal de un eTransmit**: el que dice su informe
/// (`<plano>.txt`: «Esta transferencia se basa en X.dwg», «This transmittal
/// is based on X.dwg») o, si no, el unico DWG de la raiz.
pub fn plano_principal<'a>(zip: &'a ArchivoZip, informe: Option<&str>) -> Option<&'a Entrada> {
    let planos: Vec<&Entrada> = zip
        .archivos()
        .filter(|e| e.nombre().to_lowercase().ends_with(".dwg"))
        .collect();
    if planos.is_empty() {
        return None;
    }
    if let Some(t) = informe {
        let bajo = t.to_lowercase();
        for clave in [
            "se basa en",
            "based on",
            "basiert auf",
            "basata su",
            "est basée sur",
            "baseia-se em",
        ] {
            if let Some(i) = bajo.find(clave) {
                let resto = &t[i + clave.len()..];
                if let Some(fin) = resto.to_lowercase().find(".dwg") {
                    let n = resto[..fin + 4].trim();
                    let n = n.rsplit(['\\', '/']).next().unwrap_or(n);
                    if let Some(p) = planos.iter().find(|p| p.nombre().eq_ignore_ascii_case(n)) {
                        return Some(p);
                    }
                }
            }
        }
    }
    let en_la_raiz: Vec<&&Entrada> = planos.iter().filter(|p| p.padre().is_empty()).collect();
    if en_la_raiz.len() == 1 {
        return Some(en_la_raiz[0]);
    }
    (planos.len() == 1).then(|| planos[0])
}

/// El informe de eTransmit de un ZIP: un `.txt` de la raiz con el nombre de
/// un DWG de la raiz.
pub fn informe_de_transmision(zip: &ArchivoZip) -> Option<&Entrada> {
    let base = |n: &str| n.rsplit_once('.').map_or(n, |(b, _)| b).to_lowercase();
    let dwgs: Vec<String> = zip
        .archivos()
        .filter(|e| e.padre().is_empty() && e.nombre().to_lowercase().ends_with(".dwg"))
        .map(|e| base(e.nombre()))
        .collect();
    zip.archivos().find(|e| {
        e.padre().is_empty()
            && e.nombre().to_lowercase().ends_with(".txt")
            && dwgs.contains(&base(e.nombre()))
            && e.tamano < 1_000_000
    })
}

/// El texto de un informe: UTF-8 si lo es; si no, la pagina de Windows
/// (Latin-1, que basta para los acentos).
pub fn texto_de(b: &[u8]) -> String {
    match std::str::from_utf8(b) {
        Ok(s) => s.to_string(),
        Err(_) => b.iter().map(|&c| c as char).collect(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use zip::write::SimpleFileOptions;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(n: &str) -> Tmp {
        static CUENTA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "pindesk-zip-{}-{}-{n}",
            std::process::id(),
            CUENTA.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }

    fn hacer_zip(ruta: &Path, cosas: &[(&str, &[u8])]) {
        hacer_zip_con(ruta, cosas, zip::CompressionMethod::Deflated);
    }

    fn hacer_zip_con(ruta: &Path, cosas: &[(&str, &[u8])], metodo: zip::CompressionMethod) {
        let f = std::fs::File::create(ruta).unwrap();
        let mut z = zip::ZipWriter::new(f);
        let o = SimpleFileOptions::default().compression_method(metodo);
        for (n, b) in cosas {
            if n.ends_with('/') {
                z.add_directory(*n, o).unwrap();
            } else {
                z.start_file(*n, o).unwrap();
                z.write_all(b).unwrap();
            }
        }
        z.finish().unwrap();
    }

    #[test]
    fn las_rutas_que_se_salen_se_quedan_fuera() {
        assert_eq!(limpiar("a/./b\\c.txt").as_deref(), Some("a/b/c.txt"));
        assert_eq!(limpiar("carpeta/").as_deref(), Some("carpeta/"));
        for malo in [
            "../x",
            "a/../../x",
            "/etc/passwd",
            "C:\\x",
            "c:x",
            "",
            "./",
            "a/\0b",
        ] {
            assert_eq!(limpiar(malo), None, "{malo:?}");
        }
        let r = Path::new("raiz");
        assert_eq!(dentro(r, "a/b.txt"), Some(r.join("a").join("b.txt")));
        assert_eq!(dentro(r, "a/x:y"), None);
    }

    #[test]
    fn los_nombres_en_cp437_o_utf8() {
        assert_eq!(nombre_de("Año.dwg".as_bytes(), false), "Año.dwg");
        // «Ñ» en CP437 es 0xA5.
        assert_eq!(nombre_de(b"\xa5o.dwg", false), "Ño.dwg");
    }

    #[test]
    fn el_arbol_de_un_zip_y_sacar_con_sus_referencias() {
        let t = tmp("arbol");
        let z = t.0.join("obra.zip");
        hacer_zip(
            &z,
            &[
                ("Plano.dwg", b"dwg"),
                ("Plano.txt", b"Esta transferencia se basa en Plano.dwg."),
                ("02. Fotos/orto.jpg", b"jpg"),
                ("vacia/", b""),
                ("../fuera.txt", b"no"),
            ],
        );
        let a = ArchivoZip::abrir(&z, &Limites::default()).unwrap();
        assert_eq!(a.omitidas, ["../fuera.txt"]);
        let raiz: Vec<String> = a.dentro_de("").iter().map(|e| e.ruta.clone()).collect();
        assert_eq!(raiz, ["02. Fotos/", "vacia/", "Plano.dwg", "Plano.txt"]);
        assert_eq!(a.dentro_de("02. Fotos").len(), 1);
        assert_eq!(a.archivos().count(), 3);
        let inf = informe_de_transmision(&a).unwrap();
        assert_eq!(inf.nombre(), "Plano.txt");
        assert_eq!(
            plano_principal(&a, Some("This transmittal is based on Plano.dwg")).map(|e| e.nombre()),
            Some("Plano.dwg")
        );
        // Abrir el plano saca todo: su ortofoto queda al lado.
        let cache = t.0.join("cache");
        let plano = a.entrada("plano.DWG").unwrap().clone();
        let f = sacar_para_abrir(
            &cache,
            &a,
            &plano,
            u64::MAX,
            &Limites::default(),
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(std::fs::read(&f).unwrap(), b"dwg");
        let raiz_zip = raiz_de(&cache, &f).unwrap();
        assert!(raiz_zip.join("02. Fotos").join("orto.jpg").is_file());
        assert!(!cache.join("fuera.txt").exists() && !t.0.join("fuera.txt").exists());
    }

    #[test]
    fn una_bomba_o_lo_que_miente_no_sale() {
        let t = tmp("bomba");
        let z = t.0.join("b.zip");
        hacer_zip(&z, &[("ceros.bin", &vec![0u8; 200_000])]);
        let a = ArchivoZip::abrir(&z, &Limites::default()).unwrap();
        let e = a.entradas[0].clone();
        let estricto = Limites {
            desde_proporcion: 1000,
            proporcion: 10,
            ..Limites::default()
        };
        assert!(matches!(
            a.sacar(&e, &t.0.join("x"), &estricto),
            Err(Fallo::DemasiadoGrande(_))
        ));
        // El indice dice menos de lo que sale: se corta.
        let mut mentira = e.clone();
        mentira.tamano = 1000;
        assert!(
            a.sacar(&mentira, &t.0.join("y"), &Limites::default())
                .is_err()
        );
        assert!(!t.0.join("y").join("ceros.bin").exists());
        // Y entera, bien.
        let f = a.sacar(&e, &t.0.join("z"), &Limites::default()).unwrap();
        assert_eq!(std::fs::metadata(f).unwrap().len(), 200_000);
        let pocas = Limites {
            entradas: 0,
            ..Limites::default()
        };
        assert!(matches!(
            ArchivoZip::abrir(&z, &pocas),
            Err(Fallo::DemasiadoGrande(None))
        ));
    }

    #[test]
    fn lo_roto_y_lo_que_no_es_zip() {
        let t = tmp("roto");
        let f = t.0.join("no.zip");
        std::fs::write(&f, b"esto no es un zip").unwrap();
        assert!(matches!(
            ArchivoZip::abrir(&f, &Limites::default()),
            Err(Fallo::Roto(None))
        ));
        // Un CRC cambiado: se dice estropeado.
        let z = t.0.join("crc.zip");
        hacer_zip_con(
            &z,
            &[("a.txt", b"hola hola hola")],
            zip::CompressionMethod::Stored,
        );
        let mut b = std::fs::read(&z).unwrap();
        let p = b.windows(14).position(|w| w == b"hola hola hola").unwrap();
        b[p] = b'H';
        std::fs::write(&z, &b).unwrap();
        let a = ArchivoZip::abrir(&z, &Limites::default()).unwrap();
        assert!(
            a.sacar(&a.entradas[0], &t.0.join("s"), &Limites::default())
                .is_err()
        );
        assert!(!t.0.join("s").join("a.txt").exists());
    }

    #[test]
    fn la_cache_se_poda() {
        let t = tmp("poda");
        for i in 0..(EN_CACHE + 3) {
            std::fs::create_dir_all(t.0.join(format!("c{i}"))).unwrap();
        }
        podar(&t.0, None);
        assert_eq!(std::fs::read_dir(&t.0).unwrap().count(), EN_CACHE - 1);
        assert!(es_zip("Obra.ZIP") && !es_zip("zip"));
    }
}
