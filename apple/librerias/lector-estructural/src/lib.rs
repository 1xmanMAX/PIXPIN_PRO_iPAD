//! # lector-estructural
//!
//! **Los modelos de cálculo de estructuras, leídos de sus archivos de texto** y hechos escena 3D, para verlos en
//! PinDesk (Android, dentro de `libpixpincad.so`, y el PC con Windows): nudos, barras con su sección extruida,
//! áreas (losas, muros), apoyos, pisos, materiales, cargas y las tablas de casos, combinaciones y resultados.
//!
//! | programa | archivo | qué se lee |
//! |---|---|---|
//! | SAP2000 | `.s2k`, `.$2k` (tablas `TABLE:`) | todo lo de arriba |
//! | ETABS | `.e2k`, `.$et` | todo, con sus pisos (Story) |
//! | SAFE | `.f2k` (tablas) | losas, vigas, columnas, apoyos, cargas |
//! | CSiBridge | `.b2k`, `.$br` (tablas, como SAP2000) | lo mismo que SAP2000 |
//! | STAAD.Pro | `.std` | nudos, barras, placas, secciones, apoyos, cargas (sin `REPEAT`) |
//! | OpenSees | `.tcl` | lo que arma el guion (un trozo seguro de Tcl) |
//! | Robot | `.str` (ROBOT97) | nudos, barras, paneles, apoyos, casos |
//! | SAP2000/ETABS/SAFE/CSiBridge | `.sdb`, `.edb`, `.fdb`, `.bdb` | **solo** programa, versión y miniatura ([`binario`]) |
//!
//! ```no_run
//! let m = lector_estructural::leer_archivo(std::path::Path::new("edificio.e2k")).unwrap();
//! let e = lector_estructural::geometria::escena(&m, &Default::default());
//! for p in &e.piezas {
//!     let ficha = lector_estructural::ficha::de_pieza(&m, p);
//!     // p.puntos, p.normales, p.indices (metros, Z arriba), p.color, p.clase, p.piso…
//!     # let _ = ficha;
//! }
//! ```
//!
//! Sin dependencias y sin `unsafe`; un archivo roto da un modelo vacío o un [`Error`], nunca un pánico.

#![forbid(unsafe_code)]
// Windows (20-nov-2026, ver librerias/SINCRONIA.md): lo que pide clippy 1.97 y el codigo de Android
// no hace, permitido sin tocar el codigo (el tabulador del ejemplo de Robot es a proposito).
#![allow(
    clippy::result_large_err,
    clippy::type_complexity,
    clippy::needless_range_loop,
    clippy::let_and_return,
    clippy::tabs_in_doc_comments
)]

pub mod binario;
pub mod csi_tablas;
pub mod e2k;
pub mod ficha;
pub mod geometria;
pub mod modelo;
pub mod opensees;
pub mod robot;
pub mod secciones;
pub mod staad;
pub mod texto;
pub mod unidades;

pub use modelo::*;

use std::path::Path;

/// Por qué no se leyó un modelo.
#[derive(Debug, Clone, PartialEq)]
pub enum Error {
    /// Un binario de CSI (o de Robot): no se lee, pero se sabe qué es.
    Binario {
        info: Option<binario::InfoBinario>,
        extension: String,
    },
    /// No parece un modelo de ninguno de los programas.
    NoEsEstructural,
    /// Es un modelo, pero no tiene nada que dibujar.
    Vacio(Formato),
    Io(String),
    /// Más grande de lo que se lee.
    Grande(u64),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Binario { info, extension } => {
                let que = info
                    .as_ref()
                    .map(|i| i.texto())
                    .unwrap_or_else(|| format!(".{extension}"));
                write!(
                    f,
                    "es un modelo binario de {que}, que no se puede leer sin el programa. {}",
                    binario::como_exportar(extension)
                )
            }
            Error::NoEsEstructural => write!(
                f,
                "no es un modelo de SAP2000, ETABS, SAFE, CSiBridge, STAAD.Pro, OpenSees ni Robot que se pueda leer"
            ),
            Error::Vacio(fm) => write!(
                f,
                "el modelo de {} no tiene barras, áreas ni apoyos que dibujar",
                fm.programa()
            ),
            Error::Io(e) => write!(f, "{e}"),
            Error::Grande(b) => write!(f, "el modelo es demasiado grande ({} MB)", b / 1_000_000),
        }
    }
}

impl std::error::Error for Error {}

/// Lo más que se lee de un archivo de texto.
pub const TOPE_DE_BYTES: u64 = 400_000_000;

/// La extensión de un nombre, en minúsculas y sin el punto.
pub fn extension(nombre: &str) -> String {
    let n = nombre.rsplit(['/', '\\']).next().unwrap_or(nombre);
    n.rsplit_once('.')
        .map(|(_, e)| e.to_ascii_lowercase())
        .unwrap_or_default()
}

/// Las extensiones que son solo de modelos estructurales (no hace falta mirar dentro).
pub fn es_extension_propia(ext: &str) -> bool {
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "s2k"
            | "$2k"
            | "e2k"
            | "$et"
            | "f2k"
            | "b2k"
            | "$br"
            | "sdb"
            | "edb"
            | "fdb"
            | "bdb"
            | "rtd"
    )
}

/// Las que también usan otros programas (`.std`, `.tcl`, `.str`): hay que mirar dentro ([`parece_estructural`]).
pub fn es_extension_compartida(ext: &str) -> bool {
    matches!(ext.to_ascii_lowercase().as_str(), "std" | "tcl" | "str")
}

/// **Si un archivo es un modelo estructural**, por su nombre y sus primeros bytes (con unos KB basta).
pub fn parece_estructural(cabeza: &[u8], nombre: &str) -> bool {
    let ext = extension(nombre);
    if es_extension_propia(&ext) {
        return true;
    }
    if binario::identificar(cabeza).is_some() {
        return true;
    }
    let t = texto::a_texto(&cabeza[..cabeza.len().min(256 * 1024)]);
    match ext.as_str() {
        "std" => staad::parece(&t),
        "tcl" => opensees::parece(&t),
        "str" => robot::parece(&t),
        "txt" => csi_tablas::parece(&t) || e2k::parece(&t),
        _ => false,
    }
}

/// El formato de un texto, por su extensión y lo que tiene dentro.
pub fn formato_de(t: &str, ext: &str) -> Option<Formato> {
    match ext {
        "e2k" | "$et" => return Some(Formato::Etabs),
        "std" if staad::parece(t) => return Some(Formato::Staad),
        "tcl" if opensees::parece(t) => return Some(Formato::OpenSees),
        "str" if robot::parece(t) => return Some(Formato::Robot),
        _ => {}
    }
    if csi_tablas::parece(t) {
        Some(Formato::Sap2000)
    } else if e2k::parece(t) {
        Some(Formato::Etabs)
    } else if staad::parece(t) {
        Some(Formato::Staad)
    } else if robot::parece(t) {
        Some(Formato::Robot)
    } else if opensees::parece(t) {
        Some(Formato::OpenSees)
    } else {
        None
    }
}

/// **Lee un modelo de sus bytes.** `nombre` da la extensión (decide entre formatos parecidos).
pub fn leer_bytes(b: &[u8], nombre: &str) -> Result<ModeloEstructural, Error> {
    let ext = extension(nombre);
    if binario::es_extension_binaria(&ext) || binario::identificar(b).is_some() {
        return Err(Error::Binario {
            info: binario::identificar(b),
            extension: ext,
        });
    }
    let t = texto::a_texto(b);
    let formato = formato_de(&t, &ext).ok_or(Error::NoEsEstructural)?;
    let mut m = std::panic::catch_unwind(|| match formato {
        Formato::Etabs => e2k::leer(&t),
        Formato::Staad => staad::leer(&t),
        Formato::OpenSees => opensees::leer(&t),
        Formato::Robot => robot::leer(&t),
        _ => csi_tablas::leer(&t, &ext),
    })
    .map_err(|_| Error::Io("el lector de modelos estructurales se cayó con este archivo".into()))?;
    completar(&mut m);
    if m.vacio() {
        return Err(Error::Vacio(m.formato));
    }
    Ok(m)
}

/// **Lee un modelo de un archivo.**
pub fn leer_archivo(ruta: &Path) -> Result<ModeloEstructural, Error> {
    let largo = std::fs::metadata(ruta)
        .map_err(|e| Error::Io(e.to_string()))?
        .len();
    if largo > TOPE_DE_BYTES {
        return Err(Error::Grande(largo));
    }
    let b = std::fs::read(ruta).map_err(|e| Error::Io(e.to_string()))?;
    leer_bytes(&b, &ruta.to_string_lossy())
}

/// Lo que se hace después de leer, igual para todos: el tipo de las barras que el archivo no dice (por su
/// dirección), los niveles si el archivo no tiene pisos (por las cotas de lo horizontal) y el piso de cada cosa.
pub fn completar(m: &mut ModeloEstructural) {
    // Fuera lo que nombra nudos que no hay (un lector no debe dejarlo, pero por si acaso).
    let n = m.nudos.len();
    m.barras.retain(|b| b.i < n && b.j < n);
    m.areas.retain(|a| a.nudos.iter().all(|&i| i < n));
    m.solidos.retain(|a| a.nudos.iter().all(|&i| i < n));
    m.apoyos.retain(|a| a.nudo < n);
    let tol_ang = 10f64.to_radians();
    for k in 0..m.barras.len() {
        let b = &m.barras[k];
        if b.tipo_del_archivo || b.tipo != TipoBarra::Barra {
            continue;
        }
        let (p, q) = (m.nudos[b.i].p, m.nudos[b.j].p);
        let l = distancia(p, q);
        if l <= 0.0 {
            continue;
        }
        let dz = (q[2] - p[2]).abs() / l;
        m.barras[k].tipo = if dz >= tol_ang.cos() {
            TipoBarra::Columna
        } else if dz <= tol_ang.sin() {
            TipoBarra::Viga
        } else {
            TipoBarra::Barra
        };
    }
    let Some((c0, c1)) = geometria::caja(m) else {
        return;
    };
    let tol = (distancia(c0, c1) * 1e-4).max(1e-9);
    if m.pisos.is_empty() || m.pisos.iter().all(|p| p.deducido) {
        m.pisos.clear();
        // Las cotas de lo horizontal (vigas y losas).
        let mut cotas: Vec<f64> = Vec::new();
        for b in &m.barras {
            let (p, q) = (m.nudos[b.i].p, m.nudos[b.j].p);
            if b.tipo == TipoBarra::Viga && (p[2] - q[2]).abs() <= tol {
                cotas.push(p[2]);
            }
        }
        for a in &m.areas {
            let z: Vec<f64> = a.nudos.iter().map(|&i| m.nudos[i].p[2]).collect();
            if z.iter().all(|x| (x - z[0]).abs() <= tol) {
                cotas.push(z[0]);
            }
        }
        cotas.sort_by(f64::total_cmp);
        let mut grupos: Vec<(f64, usize)> = Vec::new();
        for z in cotas {
            match grupos.last_mut() {
                Some((c, k)) if (z - *c).abs() <= tol => *k += 1,
                _ => grupos.push((z, 1)),
            }
        }
        if let Some(primero) = grupos.first().map(|g| g.0)
            && primero - c0[2] > tol
        {
            grupos.insert(0, (c0[2], 0));
        }
        if (2..=80).contains(&grupos.len()) {
            let u = m.unidades.longitud.clone();
            for (z, _) in &grupos {
                let nombre = format!(
                    "Z = {}{}{}",
                    texto::corto(*z),
                    if u.is_empty() { "" } else { " " },
                    u
                );
                m.pisos.push(Piso {
                    nombre,
                    cota: *z,
                    deducido: true,
                });
            }
        }
    }
    if m.pisos.is_empty() {
        return;
    }
    // El piso de lo que no lo tiene: el nivel más alto que no pasa de su punto más alto.
    let cotas: Vec<f64> = m.pisos.iter().map(|p| p.cota).collect();
    let piso_de = |z: f64| -> usize {
        let mut k = 0;
        for (i, c) in cotas.iter().enumerate() {
            if *c <= z + tol {
                k = i;
            }
        }
        k
    };
    for i in 0..m.nudos.len() {
        if m.nudos[i].piso.is_none() {
            m.nudos[i].piso = Some(piso_de(m.nudos[i].p[2]));
        }
    }
    for b in m.barras.iter_mut() {
        if b.piso.is_none() {
            b.piso = Some(piso_de(m.nudos[b.i].p[2].max(m.nudos[b.j].p[2])));
        }
    }
    for a in m.areas.iter_mut() {
        if a.piso.is_none() {
            a.piso = Some(piso_de(
                a.nudos
                    .iter()
                    .map(|&i| m.nudos[i].p[2])
                    .fold(f64::MIN, f64::max),
            ));
        }
    }
}
