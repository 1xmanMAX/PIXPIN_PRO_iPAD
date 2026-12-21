//! **La version de pantalla de una foto pesada** (`variante1`; Android
//! `sincro/VariantesDePantalla.kt` y §14.2 de `docs/sincronizacion-a-demanda.md`,
//! encendida en 0.287.0): a un movil que deja a demanda una foto del PC, el PC
//! le sirve un JPEG de [`LADO`] px de lado largo que baja solo, y el original
//! sigue a demanda («Descargar original, 18 MB»).
//!
//! El PC solo **sirve** (con la politica «Todos» nunca deja nada a demanda, asi
//! que nunca pide). La variante nunca es el original: vive en una cache aparte
//! (`sincro/variantes/`, fuera de lo que la sincronizacion recorre), con su
//! propio SHA, y no entra en lo acordado ni cuenta como copia.
//!
//! Hacerla (leer la foto, girarla por su EXIF, reducirla y codificarla) es de
//! quien sabe de imagenes: la aplicacion lo pone con [`poner_hacer`]. Sin eso,
//! `variante1` no se anuncia y todo sigue como antes.
//!
//! Lo que cuesta en el PC, como en Android: como mucho [`TIEMPO_POR_VUELTA`]
//! haciendo variantes por conversacion (pasado eso, [`LUEGO`] a las que no
//! esten hechas) y [`TOPE_DE_SERVIDAS`] en la cache (fuera las menos usadas).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};

/// La capacidad.
pub const CAPACIDAD: &str = "variante1";
/// `{"t":"variante_dame","chat":C,"ruta":R}` → `{"bytes":N,"resumen":"<sha256>"}`
/// y N bytes en trozos; `{}` (bytes 0) si no hay.
pub const DAME: &str = "variante_dame";
/// El lado largo de la variante.
pub const LADO: u32 = 1280;
/// La calidad JPEG.
pub const CALIDAD: u8 = 82;
/// Lo mas que puede pesar una variante.
pub const MAXIMO: usize = 2 << 20;
/// De cuanto en cuanto viaja por el canal.
pub const TROZO: usize = 256 * 1024;
/// Lo que se dedica a HACER variantes en una conversacion.
pub const TIEMPO_POR_VUELTA: Duration = Duration::from_secs(2);
/// El error con el que se dice «esta, en otra vuelta» (no es que no haya).
pub const LUEGO: &str = "Variante: en la próxima vuelta";
/// Lo mas que ocupan las variantes servidas.
pub const TOPE_DE_SERVIDAS: u64 = 200 << 20;

/// Saca la variante de la foto de esa ruta, o `None` si no es una foto, ya es
/// pequena o no se puede.
pub type Hacer = fn(&Path) -> Option<Vec<u8>>;

static HACER: OnceLock<Hacer> = OnceLock::new();

/// Lo pone la aplicacion, una vez, al arrancar.
pub fn poner_hacer(f: Hacer) {
    let _ = HACER.set(f);
}

/// Si este aparato sabe hacer variantes (y entonces anuncia [`CAPACIDAD`]).
pub fn sabe_hacer() -> bool {
    HACER.get().is_some()
}

fn hacer() -> Option<Hacer> {
    HACER.get().copied()
}

/// Lo que se sabe de una variante guardada. `sello`: tamano y fecha del
/// original del que se saco, para rehacerla si cambia. `bytes` 0: no se pudo
/// hacer (no se vuelve a intentar con esa version).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    pub original: String,
    pub sello: String,
    pub resumen: String,
    pub bytes: i64,
    pub rel: String,
}

pub fn carpeta(raiz: &Path) -> PathBuf {
    raiz.join("sincro").join("variantes")
}

fn nombre(chat: &str, rel: &str) -> String {
    crate::trozos::nombre(&format!("{chat}/{rel}"))
}

fn archivo(raiz: &Path, chat: &str, rel: &str) -> PathBuf {
    carpeta(raiz).join(format!("{}.jpg", nombre(chat, rel)))
}

fn archivo_de_meta(raiz: &Path, chat: &str, rel: &str) -> PathBuf {
    carpeta(raiz).join(format!("{}.json", nombre(chat, rel)))
}

fn sello(original: &Path) -> Option<String> {
    let m = std::fs::metadata(original).ok()?;
    let t = m
        .modified()
        .ok()?
        .duration_since(SystemTime::UNIX_EPOCH)
        .ok()?
        .as_millis();
    Some(format!("{}:{t}", m.len()))
}

fn meta(raiz: &Path, chat: &str, rel: &str) -> Option<Meta> {
    serde_json::from_str(&std::fs::read_to_string(archivo_de_meta(raiz, chat, rel)).ok()?).ok()
}

/// Si ya se sabe la respuesta para esta version del original (hecha o «no
/// hay»): darla no cuesta.
pub fn sabida(raiz: &Path, chat: &str, rel: &str, original: &Path) -> bool {
    let Some(m) = meta(raiz, chat, rel) else {
        return false;
    };
    Some(&m.sello) == sello(original).as_ref()
        && (m.bytes == 0 || archivo(raiz, chat, rel).is_file())
}

/// **La variante de `rel`** (sus bytes y su SHA), hecha ahora o de la cache.
pub fn servir(raiz: &Path, chat: &str, rel: &str, original: &Path) -> Option<(Vec<u8>, String)> {
    servir_con(hacer()?, raiz, chat, rel, original, TOPE_DE_SERVIDAS)
}

/// [`servir`] con quien las hace y el tope de la cache dados (pruebas).
pub fn servir_con(
    hacer: Hacer,
    raiz: &Path,
    chat: &str,
    rel: &str,
    original: &Path,
    tope: u64,
) -> Option<(Vec<u8>, String)> {
    let s = sello(original)?;
    let jpg = archivo(raiz, chat, rel);
    if let Some(m) = meta(raiz, chat, rel).filter(|m| m.sello == s) {
        if m.bytes == 0 {
            return None;
        }
        if let Ok(b) = std::fs::read(&jpg) {
            if crate::canonico::sha256_hex(&b) == m.resumen {
                // Usada: la ultima en irse.
                if let Ok(f) = std::fs::File::options().append(true).open(&jpg) {
                    let _ = f.set_modified(SystemTime::now());
                }
                return Some((b, m.resumen));
            }
        }
    }
    let _ = std::fs::create_dir_all(carpeta(raiz));
    let hecha = hacer(original).filter(|b| !b.is_empty() && b.len() <= MAXIMO);
    let mut m = Meta {
        sello: s,
        rel: rel.into(),
        ..Default::default()
    };
    let Some(b) = hecha else {
        let _ = std::fs::remove_file(&jpg);
        guardar_meta(raiz, chat, rel, &m);
        return None;
    };
    m.resumen = crate::canonico::sha256_hex(&b);
    m.bytes = b.len() as i64;
    let temporal = jpg.with_extension("jpg.tmp");
    if std::fs::write(&temporal, &b).is_err() || std::fs::rename(&temporal, &jpg).is_err() {
        let _ = std::fs::remove_file(&temporal);
        return Some((b, m.resumen));
    }
    guardar_meta(raiz, chat, rel, &m);
    recortar(raiz, tope, &jpg);
    Some((b, m.resumen))
}

fn guardar_meta(raiz: &Path, chat: &str, rel: &str, m: &Meta) {
    if let Ok(t) = serde_json::to_string(m) {
        let _ = std::fs::write(archivo_de_meta(raiz, chat, rel), t);
    }
}

/// Fuera las menos usadas hasta caber en `tope` (nunca `queda`), y lo suelto
/// (una imagen sin ficha, un temporal de un corte).
fn recortar(raiz: &Path, tope: u64, queda: &Path) {
    let Ok(dir) = std::fs::read_dir(carpeta(raiz)) else {
        return;
    };
    let mut imagenes = Vec::new();
    for e in dir.flatten() {
        let p = e.path();
        match p.extension().and_then(|x| x.to_str()) {
            Some("jpg") => {
                if !p.with_extension("json").is_file() {
                    let _ = std::fs::remove_file(&p);
                    continue;
                }
                let Ok(md) = e.metadata() else { continue };
                imagenes.push((md.modified().unwrap_or(SystemTime::UNIX_EPOCH), md.len(), p));
            }
            Some("tmp") if p != queda.with_extension("jpg.tmp") => {
                let _ = std::fs::remove_file(&p);
            }
            _ => {}
        }
    }
    let mut total: u64 = imagenes.iter().map(|(_, n, _)| n).sum();
    imagenes.sort();
    for (_, n, p) in imagenes {
        if total <= tope {
            break;
        }
        if p == queda {
            continue;
        }
        let _ = std::fs::remove_file(&p);
        let _ = std::fs::remove_file(p.with_extension("json"));
        total -= n;
    }
}

/// Las capacidades con [`CAPACIDAD`] si este aparato sabe hacer variantes.
pub fn con_la_capacidad<'a>(capacidades: &[&'a str]) -> Vec<&'a str> {
    let mut v = capacidades.to_vec();
    if sabe_hacer() && !v.contains(&CAPACIDAD) {
        v.push(CAPACIDAD);
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn raiz() -> PathBuf {
        let d = std::env::temp_dir().join(format!(
            "pindesk-variantes-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn mitad(p: &Path) -> Option<Vec<u8>> {
        let b = std::fs::read(p).ok()?;
        (b.len() > 4).then(|| b[..b.len() / 2].to_vec())
    }

    fn nada(_: &Path) -> Option<Vec<u8>> {
        None
    }

    #[test]
    fn sirve_la_hecha_y_la_rehace_si_cambia_el_original() {
        let r = raiz();
        let foto = r.join("foto.jpg");
        std::fs::write(&foto, vec![7u8; 1000]).unwrap();
        assert!(!sabida(&r, "c", "guardados/foto.jpg", &foto));
        let (b, sha) = servir_con(
            mitad,
            &r,
            "c",
            "guardados/foto.jpg",
            &foto,
            TOPE_DE_SERVIDAS,
        )
        .unwrap();
        assert_eq!(b.len(), 500);
        assert_eq!(sha, crate::canonico::sha256_hex(&b));
        assert!(sabida(&r, "c", "guardados/foto.jpg", &foto));
        // De la cache: sin volver a hacerla.
        let (b2, _) =
            servir_con(nada, &r, "c", "guardados/foto.jpg", &foto, TOPE_DE_SERVIDAS).unwrap();
        assert_eq!(b, b2);
        // Otra version del original: se rehace.
        std::fs::write(&foto, vec![8u8; 2000]).unwrap();
        assert!(!sabida(&r, "c", "guardados/foto.jpg", &foto));
        let (b3, _) = servir_con(
            mitad,
            &r,
            "c",
            "guardados/foto.jpg",
            &foto,
            TOPE_DE_SERVIDAS,
        )
        .unwrap();
        assert_eq!(b3.len(), 1000);
        // Nunca en la carpeta del chat ni con el nombre del original.
        assert!(
            carpeta(&r)
                .join(format!("{}.jpg", nombre("c", "guardados/foto.jpg")))
                .is_file()
        );
        let _ = std::fs::remove_dir_all(&r);
    }

    #[test]
    fn sin_variante_se_recuerda_y_lo_viejo_se_va() {
        let r = raiz();
        let foto = r.join("a.png");
        std::fs::write(&foto, vec![1u8; 100]).unwrap();
        assert!(servir_con(nada, &r, "c", "a.png", &foto, TOPE_DE_SERVIDAS).is_none());
        assert!(sabida(&r, "c", "a.png", &foto));
        // Tope: con sitio para una, la menos usada se va.
        let otra = r.join("b.jpg");
        std::fs::write(&otra, vec![2u8; 100]).unwrap();
        servir_con(mitad, &r, "c", "b.jpg", &otra, 60).unwrap();
        let tercera = r.join("d.jpg");
        std::fs::write(&tercera, vec![3u8; 100]).unwrap();
        servir_con(mitad, &r, "c", "d.jpg", &tercera, 60).unwrap();
        assert!(!archivo(&r, "c", "b.jpg").exists());
        assert!(archivo(&r, "c", "d.jpg").is_file());
        assert!(!sabida(&r, "c", "b.jpg", &otra));
        let _ = std::fs::remove_dir_all(&r);
    }
}
