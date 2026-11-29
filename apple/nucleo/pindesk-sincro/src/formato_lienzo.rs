//! **La extension de los lienzos, en un solo sitio** (Android 0.243,
//! `motor/FormatoLienzo.kt`, 21-nov-2026: «la app se llama PinDesk y todos
//! los lienzos deben usar la extension `.pindesk`»). Ver
//! `docs/extension-pindesk.md` de Android.
//!
//! - **Se lee siempre `.pindesk` y `.excalidraw`**: el de excalidraw.com, el
//!   del PC de antes y el de cualquiera. Toda pregunta de «¿es un lienzo?»
//!   pasa por aqui y no por un `ends_with(".excalidraw")` suelto.
//! - **Lo que sale como fichero de lienzo suelto es `.pindesk`**, con el
//!   MIME [MIME] (`application/vnd.pindesk+json`).
//! - **El contenido no cambia**: es el JSON de Excalidraw de siempre
//!   (`"type": "excalidraw"`, `version`, `elements`, `appState`, `files`).
//!
//! **`.pindesk` es tambien el paquete de proyecto** (un ZIP). Un `.pindesk`
//! es un lienzo si por dentro es el JSON (empieza por `{`, o es gzip de eso)
//! y dice `"type": "excalidraw"` en su cabeza; es un paquete si empieza por
//! `PK`. Lo decide [es_contenido_de_lienzo], nunca el nombre solo.
//!
//! **El almacen de la sincronizacion no se renombra**: `pins/draw/<id>.excalidraw.gz`
//! es una ruta del protocolo y la sincronizacion empareja por la ruta;
//! renombrarlo seria borrar un fichero y crear otro en todos los aparatos.
//! Se reconoce tambien `<id>.pindesk.gz` ([ALMACENES]) para el dia en que se
//! cambie de comun acuerdo (en Android, `MIGRAR_EL_ALMACEN = false`). Lo
//! mismo las entradas `lienzos/<d>.excalidraw` del paquete y de la carpeta
//! del proyecto (que es la forma del paquete): se escriben como siempre y se
//! lee tambien `lienzos/<d>.pindesk`.

use std::io::Read;
use std::path::Path;

/// La extension de los lienzos de PinDesk, con su punto.
pub const EXTENSION: &str = ".pindesk";
/// La de antes (y la de Excalidraw): se lee siempre.
pub const EXTENSION_DE_ANTES: &str = ".excalidraw";
/// Las dos, la nueva delante.
pub const EXTENSIONES: [&str; 2] = [EXTENSION, EXTENSION_DE_ANTES];
/// El MIME de un lienzo `.pindesk` suelto (el JSON). El paquete ZIP sigue
/// con el suyo.
pub const MIME: &str = "application/vnd.pindesk+json";
/// El de Excalidraw: se acepta al recibir.
pub const MIME_DE_ANTES: &str = "application/vnd.excalidraw+json";
/// Los dos MIME que se aceptan como lienzo.
pub const MIMES: [&str; 2] = [MIME, MIME_DE_ANTES];
/// El lienzo comprimido en el almacen de la sincronizacion: el de siempre.
pub const ALMACEN: &str = ".excalidraw.gz";
/// El que se usaria tras la migracion; se reconoce ya.
pub const ALMACEN_NUEVO: &str = ".pindesk.gz";
/// Los dos del almacen, el nuevo delante.
pub const ALMACENES: [&str; 2] = [ALMACEN_NUEVO, ALMACEN];
/// **La capacidad del saludo** (`lienzopindesk1`): «este aparato abre y
/// reconoce lienzos `.pindesk`» (adjuntos, nombres, entradas
/// `lienzos/<d>.pindesk` de un paquete, `pins/draw/<id>.pindesk.gz`). Solo
/// informa: no pide renombrar nada.
pub const CAPACIDAD: &str = "lienzopindesk1";

/// Cuanto se mira de un fichero para saber si es un lienzo.
const CABEZA: usize = 4096;

fn acaba_en(n: &str, fin: &str) -> bool {
    n.len() >= fin.len()
        && n.is_char_boundary(n.len() - fin.len())
        && n[n.len() - fin.len()..].eq_ignore_ascii_case(fin)
}

/// Si `nombre` acaba en `.pindesk` (lienzo o paquete: hay que mirar dentro).
pub fn es_pindesk(nombre: &str) -> bool {
    acaba_en(nombre.trim(), EXTENSION)
}

/// Si el **nombre solo** basta para decir que es un lienzo: `.excalidraw`,
/// `.excalidraw.gz` o `.pindesk.gz`. Un `.pindesk` a secas no basta.
pub fn es_nombre_de_lienzo(nombre: &str) -> bool {
    let n = nombre.trim();
    acaba_en(n, EXTENSION_DE_ANTES) || ALMACENES.iter().any(|f| acaba_en(n, f))
}

/// Si `nombre` lleva alguna extension de lienzo, `.pindesk` incluida.
pub fn tiene_extension(nombre: &str) -> bool {
    es_nombre_de_lienzo(nombre) || es_pindesk(nombre)
}

/// Si `rel` (una ruta del almacen, `pins/draw/<id>.excalidraw.gz`) es la de
/// un lienzo comprimido.
pub fn es_del_almacen(rel: &str) -> bool {
    ALMACENES.iter().any(|f| rel.ends_with(f))
}

/// `rel` sin la terminacion del almacen; tal cual si no la tiene.
pub fn sin_almacen(rel: &str) -> &str {
    ALMACENES
        .iter()
        .find_map(|f| rel.strip_suffix(f))
        .unwrap_or(rel)
}

/// `nombre` sin su extension de lienzo (`.pindesk`, `.excalidraw`,
/// `.pindesk.gz`, `.excalidraw.gz`), sin distinguir mayusculas.
pub fn sin_extension(nombre: &str) -> &str {
    let n = nombre.trim();
    for fin in ALMACENES.iter().chain(EXTENSIONES.iter()) {
        if acaba_en(n, fin) {
            return n[..n.len() - fin.len()].trim();
        }
    }
    n
}

/// El nombre de fichero con que sale un lienzo: `base` + `.pindesk`.
pub fn nombre_de_fichero(base: &str) -> String {
    let b = sin_extension(base);
    format!("{}{EXTENSION}", if b.is_empty() { "Lienzo" } else { b })
}

/// Si la extension sin punto `ext` es de lienzo (`pindesk` o `excalidraw`).
pub fn es_extension(ext: &str) -> bool {
    let e = ext.trim_start_matches('.');
    EXTENSIONES.iter().any(|x| x[1..].eq_ignore_ascii_case(e))
}

/// Si `mime` es el de un lienzo.
pub fn es_mime(mime: &str) -> bool {
    let m = mime.split(';').next().unwrap_or("").trim();
    MIMES.iter().any(|x| x.eq_ignore_ascii_case(m))
}

/// **Si los primeros bytes son de un lienzo**: el JSON de Excalidraw (en
/// texto o en gzip) que dice `"type": "excalidraw"` en su cabeza. Un ZIP
/// (`PK`, el paquete) no lo es.
pub fn es_contenido_de_lienzo(cabeza: &[u8]) -> bool {
    if cabeza.starts_with(b"PK") {
        return false;
    }
    let texto = if cabeza.starts_with(&[0x1f, 0x8b]) {
        let mut buf = Vec::with_capacity(CABEZA);
        let mut gz = flate2::read::GzDecoder::new(cabeza);
        let mut trozo = [0u8; 1024];
        while buf.len() < CABEZA {
            match gz.read(&mut trozo) {
                Ok(0) | Err(_) => break,
                Ok(n) => buf.extend_from_slice(&trozo[..n]),
            }
        }
        if buf.is_empty() {
            return false;
        }
        buf
    } else {
        cabeza.to_vec()
    };
    let texto = String::from_utf8_lossy(&texto);
    let limpio = texto.trim_start_matches(['\u{feff}', ' ', '\n', '\r', '\t']);
    limpio.starts_with('{') && dice_excalidraw(limpio)
}

/// `"type"\s*:\s*"excalidraw"` sin expresiones regulares.
fn dice_excalidraw(texto: &str) -> bool {
    let mut resto = texto;
    while let Some(i) = resto.find("\"type\"") {
        let tras = resto[i + 6..].trim_start();
        if let Some(t) = tras.strip_prefix(':')
            && t.trim_start().starts_with("\"excalidraw\"")
        {
            return true;
        }
        resto = &resto[i + 6..];
    }
    false
}

/// [es_contenido_de_lienzo] de los primeros bytes de `archivo`; falso si no
/// se deja leer.
pub fn es_contenido_de_lienzo_en(archivo: &Path) -> bool {
    let Ok(f) = std::fs::File::open(archivo) else {
        return false;
    };
    let mut cabeza = Vec::with_capacity(CABEZA);
    if f.take(CABEZA as u64).read_to_end(&mut cabeza).is_err() {
        return false;
    }
    es_contenido_de_lienzo(&cabeza)
}

/// **Si es un lienzo**, por el nombre y, para un `.pindesk`, por lo que hay
/// dentro de `archivo`. Un `.excalidraw` vale siempre por el nombre.
pub fn es_lienzo(nombre: &str, archivo: Option<&Path>) -> bool {
    if es_nombre_de_lienzo(nombre) {
        return true;
    }
    match archivo {
        Some(a) if es_pindesk(nombre) || a.to_str().is_some_and(es_pindesk) => {
            es_contenido_de_lienzo_en(a)
        }
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::io::Write;

    #[test]
    fn los_nombres_son_los_de_android() {
        assert!(es_nombre_de_lienzo("a.excalidraw"));
        assert!(es_nombre_de_lienzo("A.EXCALIDRAW"));
        assert!(es_nombre_de_lienzo("pins/draw/a.excalidraw.gz"));
        assert!(es_nombre_de_lienzo("pins/draw/a.pindesk.gz"));
        assert!(
            !es_nombre_de_lienzo("Tesis.pindesk"),
            "puede ser un paquete"
        );
        assert!(tiene_extension("Tesis.pindesk"));
        assert!(es_pindesk(" Tesis.PINDESK "));
        assert_eq!(sin_extension("Planta.pindesk"), "Planta");
        assert_eq!(sin_extension("k7.excalidraw.gz"), "k7");
        assert_eq!(sin_extension("k7.pindesk.gz"), "k7");
        assert_eq!(sin_extension("Planta"), "Planta");
        assert_eq!(nombre_de_fichero("Planta.excalidraw"), "Planta.pindesk");
        assert_eq!(nombre_de_fichero(""), "Lienzo.pindesk");
        assert!(es_del_almacen("pins/draw/x.pindesk.gz"));
        assert!(es_del_almacen("pins/draw/x.excalidraw.gz"));
        assert!(!es_del_almacen("pins/draw/x.croquis.gz"));
        assert_eq!(sin_almacen("pins/draw/x.pindesk.gz"), "pins/draw/x");
        assert!(es_extension("pindesk") && es_extension(".Excalidraw"));
        assert!(!es_extension("zip"));
        assert!(es_mime("application/vnd.pindesk+json; charset=utf-8"));
        assert!(es_mime("application/vnd.excalidraw+json"));
        assert!(!es_mime("application/zip"));
    }

    #[test]
    fn un_pindesk_es_lienzo_o_paquete_por_sus_primeros_bytes() {
        let json = br#"  {"type" : "excalidraw","version":2,"elements":[]}"#;
        assert!(es_contenido_de_lienzo(json));
        assert!(!es_contenido_de_lienzo(b"PK\x03\x04resto"));
        assert!(!es_contenido_de_lienzo(br#"{"type":"otra"}"#));
        assert!(!es_contenido_de_lienzo(b"no es json"));
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::default());
        gz.write_all(json).unwrap();
        assert!(es_contenido_de_lienzo(&gz.finish().unwrap()));
    }

    #[test]
    fn es_lienzo_mira_dentro_solo_de_un_pindesk() {
        let dir = std::env::temp_dir().join(format!("formato-lienzo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let lienzo = dir.join("Planta.pindesk");
        std::fs::write(&lienzo, br#"{"type":"excalidraw","elements":[]}"#).unwrap();
        let paquete = dir.join("Tesis.pindesk");
        std::fs::write(&paquete, b"PK\x03\x04").unwrap();
        assert!(es_lienzo("Planta.pindesk", Some(&lienzo)));
        assert!(!es_lienzo("Tesis.pindesk", Some(&paquete)));
        assert!(es_lienzo("viejo.excalidraw", None));
        assert!(!es_lienzo("Planta.pindesk", None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
