//! **Nubes de puntos y mallas de escaner**: un fichero mapeado en memoria
//! pasa a puntos con su color, su intensidad y su clase, listos para la
//! tarjeta grafica.
//!
//! Un escaneo trae decenas o cientos de millones de puntos y un telefono no
//! los puede ensenar todos: se guardan `tope` como mucho, repartidos por todo
//! el fichero, y **barajados**: pintar los `n` primeros es siempre ver la nube
//! entera con menos detalle (asi se mueve suelta y al parar se completa).

mod bytes;
mod e57;
mod las;
mod laz;
pub mod malla;
mod pcd;
mod ply;
mod recoger;
mod splat;
mod texto;

use std::path::Path;

pub use recoger::Nube;
use recoger::Recoger;

/// Las extensiones de nubes que se leen. Un `.ply` puede ser tambien una
/// malla: ver [`ply_es_malla`].
pub const EXTENSIONES: &[&str] = &[
    "las", "laz", "e57", "ply", "pcd", "xyz", "xyzrgb", "xyzn", "asc", "pts", "ptx", "splat", "spz",
];

/// Si un fichero, por su extension, se abre como nube.
pub fn se_abre(ext: &str) -> bool {
    EXTENSIONES.contains(&ext.to_ascii_lowercase().as_str())
}

/// **Si `ruta` se abre como nube**, mirando dentro cuando el nombre no basta:
/// un PLY puede ser una malla, y un XYZ, un PTS o un TXT, el levantamiento de
/// una estacion total.
pub fn es_nube(ruta: &Path) -> bool {
    let ext = extension(ruta);
    match ext.as_str() {
        "ply" => !ply_es_malla(ruta),
        "xyz" | "xyzrgb" | "xyzn" | "asc" | "pts" | "txt" => {
            use std::io::Read;
            let Ok(f) = std::fs::File::open(ruta) else { return false };
            let bytes = f.metadata().map(|m| m.len()).unwrap_or(0);
            let mut cabeza = Vec::new();
            f.take(64 * 1024).read_to_end(&mut cabeza).is_ok() && texto::es_escaneo(&cabeza, ext == "pts", bytes)
        }
        _ => se_abre(&ext),
    }
}

fn extension(ruta: &Path) -> String {
    ruta.extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default()
}

fn mapear(ruta: &Path) -> Result<memmap2::Mmap, String> {
    let f = std::fs::File::open(ruta).map_err(|e| e.to_string())?;
    if f.metadata().map_err(|e| e.to_string())?.len() == 0 {
        return Err("el fichero esta vacio".into());
    }
    // SAFETY: solo se lee, y nadie de la app lo cambia mientras se abre.
    unsafe { memmap2::Mmap::map(&f) }.map_err(|e| e.to_string())
}

/// Si un `.ply` trae caras (entonces es una malla, no una nube).
pub fn ply_es_malla(ruta: &Path) -> bool {
    mapear(ruta).is_ok_and(|m| ply::tiene_caras(&m))
}

/// **Lee la nube** de `ruta`, con `tope` puntos como mucho.
pub fn leer(ruta: &Path, tope: usize) -> Result<Nube, String> {
    let m = mapear(ruta)?;
    leer_bytes(&m, &extension(ruta), tope)
}

/// Como [`leer`], de unos bytes; `ext` dice el formato si ellos no lo dicen.
pub fn leer_bytes(b: &[u8], ext: &str, tope: usize) -> Result<Nube, String> {
    let mut r = Recoger::nuevo(tope.max(1));
    // Lo que se reconoce por como empieza no depende del nombre.
    let formato = if b.starts_with(b"LASF") {
        las::leer(b, &mut r)?
    } else if b.starts_with(b"ASTM-E57") {
        e57::leer(b, &mut r)?;
        "E57"
    } else if b.starts_with(b"ply") {
        ply::leer(b, &mut r)?
    } else {
        match ext.to_ascii_lowercase().as_str() {
            "pcd" => {
                pcd::leer(b, &mut r)?;
                "PCD"
            }
            "splat" => {
                splat::leer_splat(b, &mut r)?;
                "Splat"
            }
            "spz" => {
                splat::leer_spz(b, &mut r)?;
                "SPZ"
            }
            "ptx" => {
                texto::leer_ptx(b, &mut r)?;
                "PTX"
            }
            "pts" => {
                texto::leer(b, &mut r, true)?;
                "PTS"
            }
            "xyz" | "xyzrgb" | "xyzn" | "asc" | "txt" | "csv" => {
                texto::leer(b, &mut r, false)?;
                "XYZ"
            }
            "las" | "laz" => return Err("no es un LAS".into()),
            "e57" => return Err("no es un E57".into()),
            "ply" => return Err("no es un PLY".into()),
            otra => return Err(format!("no se leen nubes .{otra}")),
        }
    };
    r.acabar(formato)
}

#[cfg(test)]
mod pruebas;
