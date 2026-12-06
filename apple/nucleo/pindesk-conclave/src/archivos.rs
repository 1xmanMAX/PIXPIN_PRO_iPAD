//! **Abrir un archivo con contrasena y la vida de su copia en claro.**
//! Puerto de `conclave/ArchivosConClave.kt` y `conclave/Descifrados.kt`
//! (Android 0.210).
//!
//! El visor mira si lo esta ([`examinar`]), pide la contrasena y [`abrir`]
//! escribe la copia **en claro** en la carpeta privada que diga la
//! aplicacion (en Windows, `%LOCALAPPDATA%\PinDesk\con-clave`, con un nombre
//! al azar): nunca en una carpeta compartida, ni en lo que se sincroniza o
//! se copia.
//!
//! El documento **sigue siendo el original** para todo lo demas —su tinta,
//! sus marcadores, su mensaje del chat, lo que se comparte—: solo quien de
//! verdad lee los bytes para pintar (el lector de PDF, el de Office, el de
//! hojas, el asistente) pregunta aqui con [`legible`] y lee la copia. Al
//! cerrar el visor la copia se borra ([`cerrar`]); lo que quede de un cierre
//! a la fuerza se borra al arrancar ([`limpiar`]). La lista de lo abierto
//! vive solo en memoria.
//!
//! La contrasena no se escribe en ningun registro ni sale del equipo; este
//! modulo no la guarda nunca (la aplicacion la recuerda, cifrada, solo si el
//! usuario marca «Recordar en este dispositivo»).

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{Porque, office, ole, pdf};

/// Que hacer al abrir.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Examen {
    /// No tiene contrasena: se abre como siempre.
    Plano,
    /// Cifrado, pero se abre sin preguntar (un PDF con solo permisos, un
    /// Excel protegido contra escritura).
    AbreSolo,
    PideClave,
    NoSePuede(Porque),
}

/// Lo que paso al probar una contrasena.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Resultado {
    Abierto,
    ClaveMala,
    NoSePuede(Porque),
}

/// **Lo que se le dice al asistente** de un archivo con contrasena: que pida
/// al usuario abrirlo en PinDesk. La contrasena no se pide nunca en el chat
/// ni le llega a el.
pub const PARA_EL_ASISTENTE: &str = "el archivo tiene contraseña: pide al usuario que lo abra primero en PinDesk, donde se le pedirá; no le pidas nunca la contraseña en el chat";

/// Lo abierto ahora: la ruta del original (normalizada) → su copia en claro
/// y cuantos visores la usan.
static ABIERTOS: Mutex<Vec<(String, PathBuf, u32)>> = Mutex::new(Vec::new());

/// Lo ya mirado por [`bloqueado`]: ruta → (tamano y fecha, si lo esta).
static VISTOS: Mutex<Option<HashMap<String, (String, bool)>>> = Mutex::new(None);

/// La ruta como clave: en Windows da igual mayusculas que minusculas y
/// `/` que `\`.
fn llave(ruta: &Path) -> String {
    let s = ruta.to_string_lossy();
    if cfg!(windows) {
        s.replace('/', "\\").to_lowercase()
    } else {
        s.into_owned()
    }
}

fn abiertos() -> std::sync::MutexGuard<'static, Vec<(String, PathBuf, u32)>> {
    ABIERTOS.lock().unwrap_or_else(|e| e.into_inner())
}

/// La ruta que hay que leer de verdad para `ruta`: su copia en claro si
/// esta abierta, o ella misma.
pub fn legible(ruta: &Path) -> PathBuf {
    let k = llave(ruta);
    abiertos()
        .iter()
        .find(|(r, _, _)| *r == k)
        .map(|(_, c, _)| c.clone())
        .unwrap_or_else(|| ruta.to_path_buf())
}

/// Si `ruta` es un archivo con contrasena abierto ahora.
pub fn esta(ruta: &Path) -> bool {
    let k = llave(ruta);
    abiertos().iter().any(|(r, c, _)| *r == k && c.is_file())
}

/// Los bytes de `ruta`, en claro si es uno de estos.
pub fn leer(ruta: &Path) -> std::io::Result<Vec<u8>> {
    std::fs::read(legible(ruta))
}

/// Otro visor usa la copia en claro que ya esta abierta (no se vuelve a
/// preguntar). `false` si no lo esta.
pub fn retener(ruta: &Path) -> bool {
    let k = llave(ruta);
    let mut v = abiertos();
    match v.iter_mut().find(|(r, c, _)| *r == k && c.is_file()) {
        Some(e) => {
            e.2 += 1;
            true
        }
        None => false,
    }
}

/// Un visor se cierra: cuando ya no lo usa ninguno, la copia en claro se
/// borra. Devuelve si se borro.
pub fn cerrar(ruta: &Path) -> bool {
    let k = llave(ruta);
    let quitada = {
        let mut v = abiertos();
        let Some(i) = v.iter().position(|(r, _, _)| *r == k) else {
            return false;
        };
        if v[i].2 > 1 {
            v[i].2 -= 1;
            return false;
        }
        v.remove(i).1
    };
    let _ = std::fs::remove_file(&quitada);
    true
}

fn poner(ruta: &Path, claro: PathBuf) {
    let k = llave(ruta);
    let viejo = {
        let mut v = abiertos();
        match v.iter_mut().find(|(r, _, _)| *r == k) {
            Some(e) => {
                e.2 += 1;
                Some(std::mem::replace(&mut e.1, claro.clone()))
            }
            None => {
                v.push((k, claro.clone(), 1));
                None
            }
        }
    };
    if let Some(v) = viejo
        && v != claro
    {
        let _ = std::fs::remove_file(v);
    }
}

/// Al arrancar (solo el proceso principal): lo que quedo de un cierre a la
/// fuerza en `carpeta`.
pub fn limpiar(carpeta: &Path) {
    if let Ok(l) = std::fs::read_dir(carpeta) {
        for e in l.flatten() {
            if e.path().is_file() {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Los primeros bytes: el `%PDF-` puede venir algo mas alla del principio.
fn leer_cabeza(ruta: &Path) -> Option<Vec<u8>> {
    let mut f = std::fs::File::open(ruta).ok()?;
    let mut b = vec![0u8; 1024];
    let mut n = 0;
    while n < b.len() {
        match f.read(&mut b[n..]) {
            Ok(0) => break,
            Ok(r) => n += r,
            Err(_) => return None,
        }
    }
    b.truncate(n);
    Some(b)
}

/// Un PDF cifrado lleva `/Encrypt` en su cola (o, si esta linealizado, al
/// principio). Mirar los extremos ahorra leer entero cada PDF que se abre,
/// que es casi siempre uno sin contrasena.
fn parece_cifrado(ruta: &Path) -> bool {
    const TROZO: u64 = 256 * 1024;
    let Ok(mut f) = std::fs::File::open(ruta) else {
        return false;
    };
    let largo = f.metadata().map(|m| m.len()).unwrap_or(0);
    for desde in [0, largo.saturating_sub(TROZO)] {
        let mut b = vec![0u8; TROZO.min(largo - desde) as usize];
        if f.seek(SeekFrom::Start(desde)).is_err() || f.read_exact(&mut b).is_err() {
            return false;
        }
        if pdf::sintaxis::buscar(&b, 0, b"/Encrypt").is_some() {
            return true;
        }
    }
    false
}

/// **Si `ruta` tiene contrasena.** Lee el archivo entero solo si de verdad
/// parece cifrado. Trabajo de disco.
///
/// Un PDF que lleva `/Encrypt` y no se entiende **no se da por plano**: se
/// dice por que (con contrasena pero danado, con un certificado, o de un
/// modo que no se sabe).
pub fn examinar(ruta: &Path) -> Examen {
    let Some(cabeza) = (if ruta.is_file() {
        leer_cabeza(ruta)
    } else {
        None
    }) else {
        return Examen::Plano;
    };
    if cabeza.len() < 8 {
        return Examen::Plano;
    }
    if pdf::es_pdf(&cabeza) {
        if !parece_cifrado(ruta) {
            return Examen::Plano;
        }
        let Ok(bytes) = std::fs::read(ruta) else {
            return Examen::NoSePuede(Porque::Danado);
        };
        return match pdf::examinar(&bytes) {
            pdf::Estado::Plano => Examen::Plano,
            pdf::Estado::AbreSolo => Examen::AbreSolo,
            pdf::Estado::PideClave => Examen::PideClave,
            pdf::Estado::NoSePuede => Examen::NoSePuede(pdf::porque(&bytes)),
        };
    }
    if ole::es(&cabeza) {
        let Ok(bytes) = std::fs::read(ruta) else {
            return Examen::Plano;
        };
        return match office::examinar(&bytes) {
            office::Estado::Plano => Examen::Plano,
            office::Estado::AbreSolo => Examen::AbreSolo,
            office::Estado::PideClave => Examen::PideClave,
            office::Estado::NoSePuede => Examen::NoSePuede(Porque::NoSePuede),
        };
    }
    Examen::Plano
}

/// **Si `ruta` es un PDF que pide contrasena y no esta abierto ahora**: para
/// lo que pinta un PDF sin poder preguntar —las miniaturas del chat y de las
/// carpetas, el asistente, la busqueda—, que entonces ensena un candado o
/// lo dice en vez de quedarse en blanco. Se recuerda por ruta, tamano y
/// fecha, asi que mirarlo para cada miniatura no cuesta: solo lee el archivo
/// entero el primero que parece cifrado.
pub fn bloqueado(ruta: &Path) -> bool {
    if esta(ruta) {
        return false;
    }
    let Ok(m) = std::fs::metadata(ruta) else {
        return false;
    };
    if !m.is_file() {
        return false;
    }
    let sello = sello_de(&m);
    let k = llave(ruta);
    {
        let v = VISTOS.lock().unwrap_or_else(|e| e.into_inner());
        if let Some((s, si)) = v.as_ref().and_then(|m| m.get(&k))
            && *s == sello
        {
            return *si;
        }
    }
    let si = leer_cabeza(ruta).is_some_and(|c| pdf::es_pdf(&c))
        && parece_cifrado(ruta)
        && std::fs::read(ruta).is_ok_and(|b| {
            matches!(
                pdf::examinar(&b),
                pdf::Estado::PideClave | pdf::Estado::NoSePuede
            )
        });
    let mut v = VISTOS.lock().unwrap_or_else(|e| e.into_inner());
    let mapa = v.get_or_insert_with(HashMap::new);
    if mapa.len() > 256 {
        mapa.clear();
    }
    mapa.insert(k, (sello, si));
    si
}

/// Lo que ya se sabe de [`bloqueado`] sin leer el archivo (solo su tamano y
/// su fecha): para quien pinta en el hilo de la ventana. `None` si aun no se
/// miro o el archivo cambio.
pub fn visto_bloqueado(ruta: &Path) -> Option<bool> {
    if esta(ruta) {
        return Some(false);
    }
    let sello = sello_de(&std::fs::metadata(ruta).ok()?);
    let v = VISTOS.lock().unwrap_or_else(|e| e.into_inner());
    v.as_ref()?
        .get(&llave(ruta))
        .filter(|(s, _)| *s == sello)
        .map(|(_, si)| *si)
}

fn sello_de(m: &std::fs::Metadata) -> String {
    format!(
        "{}:{:?}",
        m.len(),
        m.modified()
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
    )
}

/// Si `ruta` es un PDF u Office que pide contrasena (y no esta abierto
/// ahora). Solo para avisar: lee el archivo.
pub fn tiene_clave(ruta: &Path) -> bool {
    if esta(ruta) {
        return false;
    }
    let Some(cabeza) = leer_cabeza(ruta) else {
        return false;
    };
    if cabeza.len() < 8 {
        return false;
    }
    if pdf::es_pdf(&cabeza) {
        bloqueado(ruta)
    } else if ole::es(&cabeza) {
        std::fs::read(ruta).is_ok_and(|b| office::examinar(&b) == office::Estado::PideClave)
    } else {
        false
    }
}

/// **Si `ruta` es un PDF cifrado que abre con la contrasena vacia** (solo
/// tiene la de propietario: «no imprimir», «no copiar»…). Android
/// `4bb94442` (`ArchivosConClave.soloPropietario`; el usuario: esos se leen,
/// se buscan y van a la IA de la nube como cualquier PDF, y su indice se
/// guarda en disco; los que piden la de usuario siguen como antes). Lee el
/// archivo entero solo si de verdad parece cifrado. Trabajo de disco.
pub fn solo_propietario(ruta: &Path) -> bool {
    leer_cabeza(ruta).is_some_and(|c| pdf::es_pdf(&c))
        && parece_cifrado(ruta)
        && std::fs::read(ruta).is_ok_and(|b| pdf::examinar(&b) == pdf::Estado::AbreSolo)
}

/// **Los bytes de un PDF, listos para leer o mandar** (Android
/// `ArchivosConClave.pdfEnClaro`): ellos mismos si no esta cifrado;
/// descifrados con la contrasena vacia si solo tiene la de propietario (la
/// nube no abre uno cifrado ni se parte); `None` si pide contrasena de
/// verdad o no se entiende.
pub fn pdf_en_claro(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if !pdf::tiene_encrypt(&bytes) {
        return Some(bytes);
    }
    if pdf::examinar(&bytes) != pdf::Estado::AbreSolo {
        return None;
    }
    pdf::descifrar(&bytes, "").ok().flatten()
}

/// **Por que no se abre un PDF** que el visor no pudo pintar: con contrasena
/// o danado, que son cosas distintas para quien lo tiene delante.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoAbre {
    /// Lleva `/Encrypt`: tiene contrasena y no se pudo abrir.
    ConClave,
    /// Danado, o PinDesk no lo entiende.
    Danado,
}

pub fn por_que_no_se_abre(ruta: &Path) -> NoAbre {
    match std::fs::read(ruta) {
        Ok(b) if pdf::es_pdf(&b) && pdf::tiene_encrypt(&b) => NoAbre::ConClave,
        _ => NoAbre::Danado,
    }
}

/// Una linea de depuracion con el esquema del PDF. Ni la contrasena ni el
/// contenido.
pub fn describir(ruta: &Path) -> String {
    match std::fs::read(ruta) {
        Ok(b) if pdf::es_pdf(&b) => format!("PDF {}, {} bytes", pdf::describir(&b), b.len()),
        Ok(b) if ole::es(&b) => format!("Office {:?}, {} bytes", office::examinar(&b), b.len()),
        Ok(b) => format!("otro, {} bytes", b.len()),
        Err(e) => format!("no se lee: {e}"),
    }
}

/// **Descifra `ruta` con `clave`** y deja la copia en claro lista para los
/// visores, en `carpeta`. Trabajo de disco y de calculo. Con una contrasena
/// mala no queda nada en la carpeta.
pub fn abrir(ruta: &Path, clave: &str, carpeta: &Path) -> Resultado {
    let bytes = match std::fs::read(ruta) {
        Ok(b) => b,
        Err(e) if e.kind() == std::io::ErrorKind::OutOfMemory => {
            return Resultado::NoSePuede(Porque::MuyGrande);
        }
        Err(_) => return Resultado::NoSePuede(Porque::NoSePuede),
    };
    let claro = if pdf::es_pdf(&bytes) {
        pdf::descifrar(&bytes, clave).map_err(|e| e.porque())
    } else {
        office::descifrar(&bytes, clave).map_err(|e| e.porque())
    };
    let claro = match claro {
        Ok(Some(c)) => c,
        Ok(None) => return Resultado::ClaveMala,
        Err(p) => return Resultado::NoSePuede(p),
    };
    if std::fs::create_dir_all(carpeta).is_err() {
        return Resultado::NoSePuede(Porque::NoSePuede);
    }
    let destino = carpeta.join(format!("{}{}", al_azar(ruta), extension(ruta, &bytes)));
    if std::fs::write(&destino, &claro).is_err() {
        let _ = std::fs::remove_file(&destino);
        return Resultado::NoSePuede(Porque::NoSePuede);
    }
    poner(ruta, destino);
    Resultado::Abierto
}

/// **La huella del archivo** (SHA-256 de su contenido, en hexadecimal): por
/// ella se recuerda una contrasena, no por el nombre. El mismo archivo en
/// otra carpeta la encuentra, y otro con el mismo nombre no.
pub fn huella(ruta: &Path) -> Option<String> {
    let b = std::fs::read(ruta).ok()?;
    Some(
        crate::cripto::sha256(&[&b])
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect(),
    )
}

/// Un nombre que no se adivina ni dice de que archivo viene.
fn al_azar(ruta: &Path) -> String {
    static CUENTA: AtomicU64 = AtomicU64::new(0);
    let ahora = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let semilla = format!(
        "{ahora}:{}:{}:{}",
        CUENTA.fetch_add(1, Ordering::Relaxed),
        std::process::id(),
        ruta.display()
    );
    crate::cripto::sha256(&[semilla.as_bytes()])[..16]
        .iter()
        .map(|x| format!("{x:02x}"))
        .collect()
}

/// La del original (los visores de Office miran la extension); un `.xls`
/// sigue siendo `.xls`.
fn extension(ruta: &Path, bytes: &[u8]) -> String {
    if pdf::es_pdf(bytes) {
        return ".pdf".into();
    }
    let e = ruta
        .extension()
        .map(|e| e.to_string_lossy().to_lowercase())
        .unwrap_or_default();
    if !e.is_empty() && e.len() <= 5 && e.chars().all(|c| c.is_ascii_alphanumeric()) {
        format!(".{e}")
    } else {
        String::new()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn muestra(n: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("muestras")
            .join(n)
    }

    /// Una carpeta propia por prueba, para que no se pisen.
    fn carpeta(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!(
            "pindesk-conclave-{}-{}",
            nombre,
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(&c).unwrap();
        c
    }

    fn copiar(n: &str, donde: &Path) -> PathBuf {
        let f = donde.join(n);
        std::fs::copy(muestra(n), &f).unwrap();
        f
    }

    fn cuantos(c: &Path) -> usize {
        std::fs::read_dir(c).map(|l| l.count()).unwrap_or(0)
    }

    #[test]
    fn pdf_con_clave_se_abre_en_la_cache_y_se_borra_al_cerrar() {
        let base = carpeta("pdf");
        let cache = base.join("con-clave");
        let f = copiar("pdf-aes-128.pdf", &base);
        assert_eq!(examinar(&f), Examen::PideClave);
        assert_eq!(visto_bloqueado(&f), None, "aun no se miro");
        assert!(bloqueado(&f));
        assert_eq!(visto_bloqueado(&f), Some(true));
        assert!(tiene_clave(&f));

        assert_eq!(abrir(&f, "mala", &cache), Resultado::ClaveMala);
        assert!(!esta(&f));
        assert_eq!(legible(&f), f);
        assert_eq!(cuantos(&cache), 0, "no queda nada de un intento fallido");

        assert_eq!(abrir(&f, "clave", &cache), Resultado::Abierto);
        assert!(esta(&f));
        let claro = legible(&f);
        assert_eq!(
            claro.parent().unwrap().canonicalize().unwrap(),
            cache.canonicalize().unwrap()
        );
        assert!(claro.to_string_lossy().ends_with(".pdf"));
        assert!(
            !claro.to_string_lossy().contains("aes-128"),
            "el nombre de la copia no dice de donde viene"
        );
        let original = std::fs::read(&f).unwrap();
        assert!(
            pdf::leer(&original).unwrap().cifrado(),
            "el original no se toca"
        );
        let en_claro = std::fs::read(&claro).unwrap();
        assert!(!pdf::leer(&en_claro).unwrap().cifrado());
        // Ya abierto, se lee la copia y no se ve candado.
        assert_eq!(leer(&f).unwrap(), en_claro);
        assert!(!bloqueado(&f));
        assert!(!tiene_clave(&f));

        // Un segundo visor la retiene: al cerrar el primero sigue ahi.
        assert!(retener(&f));
        assert!(!cerrar(&f));
        assert!(claro.exists());
        assert!(cerrar(&f));
        assert!(!esta(&f));
        assert!(!claro.exists());
        assert!(tiene_clave(&f));
        assert!(!retener(&f));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn excel_con_clave_conserva_su_extension() {
        let base = carpeta("excel");
        let cache = base.join("con-clave");
        let f = copiar("excel-agile.xlsx", &base);
        assert_eq!(examinar(&f), Examen::PideClave);
        assert!(tiene_clave(&f));
        assert!(
            !bloqueado(&f),
            "el candado de las miniaturas es solo de PDF"
        );
        assert_eq!(abrir(&f, "clave", &cache), Resultado::Abierto);
        let claro = legible(&f);
        assert!(claro.to_string_lossy().ends_with(".xlsx"));
        assert_eq!(std::fs::read(&claro).unwrap()[..2], *b"PK");
        cerrar(&f);
        assert!(!claro.exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn lo_que_abre_solo_y_lo_plano() {
        let base = carpeta("solo");
        assert_eq!(
            examinar(&copiar("pdf-solo-propietario.pdf", &base)),
            Examen::AbreSolo
        );
        assert_eq!(examinar(&copiar("pdf-plano.pdf", &base)), Examen::Plano);
        assert!(!bloqueado(&base.join("pdf-plano.pdf")));
        assert_eq!(examinar(&base.join("no-existe.pdf")), Examen::Plano);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Android `PdfSoloPropietarioTest`: el de solo propietario se lee como
    /// uno plano y a la nube va descifrado; el que pide la de usuario, no.
    #[test]
    fn el_de_solo_propietario_va_en_claro_y_el_de_usuario_no() {
        let base = carpeta("solo-propietario");
        let propietario = copiar("pdf-solo-propietario.pdf", &base);
        let usuario = copiar("pdf-rc4-128.pdf", &base);
        let plano = copiar("pdf-plano.pdf", &base);
        assert!(solo_propietario(&propietario));
        assert!(!solo_propietario(&usuario));
        assert!(!solo_propietario(&plano));
        assert!(!tiene_clave(&propietario));
        assert!(tiene_clave(&usuario));
        let claro = pdf_en_claro(std::fs::read(&propietario).unwrap()).unwrap();
        assert!(!pdf::tiene_encrypt(&claro));
        assert_eq!(pdf::examinar(&claro), pdf::Estado::Plano);
        assert!(pdf_en_claro(std::fs::read(&usuario).unwrap()).is_none());
        let b = std::fs::read(&plano).unwrap();
        assert_eq!(pdf_en_claro(b.clone()).unwrap(), b, "el plano, tal cual");
    }

    #[test]
    fn un_pdf_cifrado_que_no_se_entiende_dice_danado_y_no_plano() {
        let base = carpeta("danado");
        // Un PDF con `/Encrypt` cuyo indice y objetos no se leen.
        let f = base.join("roto.pdf");
        std::fs::write(&f, b"%PDF-1.7\n trailer << /Encrypt 9 0 R >>\n%%EOF\n").unwrap();
        assert_eq!(examinar(&f), Examen::NoSePuede(Porque::Danado));
        assert_eq!(por_que_no_se_abre(&f), NoAbre::ConClave);
        assert!(bloqueado(&f));
        let g = base.join("plano-roto.pdf");
        std::fs::write(&g, b"%PDF-1.7\n basura\n").unwrap();
        assert_eq!(por_que_no_se_abre(&g), NoAbre::Danado);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn limpiar_borra_lo_que_quedo_de_un_cierre_a_la_fuerza() {
        let base = carpeta("limpiar");
        std::fs::write(base.join("resto.pdf"), b"x").unwrap();
        limpiar(&base);
        assert_eq!(cuantos(&base), 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn la_huella_va_por_el_contenido() {
        let base = carpeta("huella");
        let a = copiar("pdf-aes-128.pdf", &base);
        let b = base.join("otro-nombre.pdf");
        std::fs::copy(&a, &b).unwrap();
        assert_eq!(huella(&a), huella(&b));
        assert_eq!(huella(&a).unwrap().len(), 64);
        assert_ne!(huella(&a), huella(&copiar("pdf-rc4-40.pdf", &base)));
        let _ = std::fs::remove_dir_all(&base);
    }
}
