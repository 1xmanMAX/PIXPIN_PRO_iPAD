//! **El filtro por categoria de puntos** (Android 0.260,
//! `FiltroDeCategorias.kt`; el usuario, topografo: «quiero ver solo tal
//! categoria; que solo se marquen esos y los demas se pongan opacos, asi se
//! filtran los puntos»).
//!
//! Una **categoria** es una entrada de la leyenda ([`leyenda`]): la clave
//! del codigo de los puntos (`BC`, `VE`, `CA`, `MU`, `PO`, `EST`...), con
//! `""` para «Sin codigo». El filtro es el conjunto de las claves que se
//! ven; `None`, sin filtro (se ve todo). Lo de fuera se pinta atenuado, sin
//! etiqueta, y no se puede tocar ni medir.
//!
//! Se recuerda por archivo ([`escribir`], [`leer`], [`archivo`]), en el
//! aparato: no viaja con el avance.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::levantamiento::Trazada;
use crate::leyenda;
use crate::puntos::Punto;

/// Las categorias que se ven; `None`, sin filtro.
pub type Categorias = Option<BTreeSet<String>>;

/// La opacidad de lo que queda fuera del filtro.
pub const ATENUADO: f32 = 0.22;

/// La categoria de `p`: la clave de su codigo (`""`, sin codigo).
pub fn categoria(p: &Punto) -> String {
    leyenda::clave(&p.descripcion)
}

/// Si `p` se ve con `filtro` (`None`: todo se ve).
pub fn dentro(filtro: &Categorias, p: &Punto) -> bool {
    filtro.as_ref().is_none_or(|f| f.contains(&categoria(p)))
}

/// Si una linea se ve con `filtro`: la de un codigo (las reglas, la union
/// por codigo), por su codigo; la trazada a mano (sin codigo), si alguno de
/// sus puntos se ve.
pub fn linea_dentro(filtro: &Categorias, l: &Trazada) -> bool {
    let Some(f) = filtro else { return true };
    match &l.codigo {
        Some(c) => f.contains(&leyenda::clave(c)),
        None => l.puntos.iter().any(|p| dentro(filtro, p)),
    }
}

/// Los de `puntos` que se ven con `filtro`.
pub fn filtrar<'a>(filtro: &Categorias, puntos: &'a [Punto]) -> Vec<&'a Punto> {
    puntos.iter().filter(|p| dentro(filtro, p)).collect()
}

/// Toca la categoria `clave` (su casilla): si se veia deja de verse y al
/// reves. Sin filtro todas se ven: tocar una la quita. Con todas las de
/// `todas` marcadas, el filtro se quita (`None`).
pub fn alternar(filtro: &Categorias, clave: &str, todas: &[String]) -> Categorias {
    let mut ahora = filtro
        .clone()
        .unwrap_or_else(|| todas.iter().cloned().collect());
    if !ahora.remove(clave) {
        ahora.insert(clave.to_string());
    }
    normalizar(Some(ahora), todas)
}

/// «Solo esta»: solo `clave`.
pub fn solo(clave: &str, todas: &[String]) -> Categorias {
    normalizar(Some(BTreeSet::from([clave.to_string()])), todas)
}

/// `None` si `filtro` deja ver todas las de `todas` (no filtra nada).
pub fn normalizar(filtro: Categorias, todas: &[String]) -> Categorias {
    filtro.filter(|f| todas.is_empty() || !todas.iter().all(|t| f.contains(t)))
}

/// Cuantas de `todas` se ven con `filtro`.
pub fn cuantas(filtro: &Categorias, todas: &[String]) -> usize {
    match filtro {
        None => todas.len(),
        Some(f) => todas.iter().filter(|t| f.contains(*t)).count(),
    }
}

/// El filtro como texto para guardarlo: una clave por linea, cada una con
/// `k:` delante (asi «Sin codigo» tambien cabe). `None` sin filtro.
pub fn escribir(filtro: &Categorias) -> Option<String> {
    filtro.as_ref().map(|f| {
        let mut t = String::from("v1");
        for k in f {
            t.push_str("\nk:");
            t.push_str(k);
        }
        t
    })
}

/// Lo de [`escribir`]; `None` (sin filtro) si no se lee.
pub fn leer(texto: Option<&str>) -> Categorias {
    let mut lineas = texto?.split('\n');
    if lineas.next().map(str::trim_end) != Some("v1") {
        return None;
    }
    Some(
        lineas
            .filter_map(|l| l.trim_end_matches('\r').strip_prefix("k:"))
            .map(str::to_string)
            .collect(),
    )
}

/// Donde se guarda el filtro del archivo `ruta`, en `dir` (la cache del
/// aparato): junto al avance de los ficheros sueltos, con su nombre.
pub fn archivo(dir: &Path, ruta: &str) -> PathBuf {
    let avance = crate::avance::archivo_suelto(dir, ruta);
    let nombre = avance
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let base = nombre
        .strip_suffix(crate::avance::TERMINACION)
        .unwrap_or(&nombre);
    avance.with_file_name(format!("{base}.filtro.txt"))
}

#[cfg(test)]
mod pruebas {
    //! `FiltroDeCategoriasTest.kt` (lo que no es del estado; eso, en
    //! `estado::pruebas_del_filtro`).
    use super::*;

    fn todas() -> Vec<String> {
        vec!["BC".into(), "VE".into(), String::new()]
    }

    fn de(v: &[&str]) -> Categorias {
        Some(v.iter().map(|s| s.to_string()).collect())
    }

    #[test]
    fn alternar_ninguna_y_todas() {
        let todas = todas();
        // Sin filtro todas se ven: tocar una la quita.
        assert_eq!(alternar(&None, "BC", &todas), de(&["VE", ""]));
        // Volver a marcarla deja todas: sin filtro.
        assert_eq!(alternar(&de(&["VE", ""]), "BC", &todas), None);
        assert_eq!(alternar(&de(&["BC"]), "BC", &todas), de(&[]));
        assert_eq!(cuantas(&de(&["BC", "VE"]), &todas), 2);
        assert_eq!(cuantas(&None, &todas), 3);
        assert_eq!(solo("VE", &todas), de(&["VE"]));
        assert_eq!(solo("VE", &["VE".to_string()]), None);
        assert_eq!(normalizar(de(&["BC", "VE", ""]), &todas), None);
        assert_eq!(normalizar(de(&[]), &[]), de(&[]));
    }

    #[test]
    fn se_guarda_y_se_lee_sin_codigo_incluido() {
        assert_eq!(escribir(&None), None);
        for f in [de(&["BC"]), de(&["BC", "VE", ""]), de(&[])] {
            assert_eq!(leer(escribir(&f).as_deref()), f);
        }
        assert_eq!(leer(None), None);
        assert_eq!(leer(Some("basura")), None);
        // Con saltos de Windows tambien.
        assert_eq!(leer(Some("v1\r\nk:BC\r\nk:\r\n")), de(&["BC", ""]));
    }

    #[test]
    fn su_archivo_va_junto_al_avance_suelto() {
        let f = archivo(Path::new("cache"), "obra/calle 3.csv");
        let n = f.file_name().unwrap().to_string_lossy().into_owned();
        assert!(n.ends_with("-calle3.csv.filtro.txt"), "{n}");
        assert_eq!(
            f.parent(),
            Some(Path::new("cache").join("replanteo").as_path())
        );
        assert_ne!(f, archivo(Path::new("cache"), "otra/calle 3.csv"));
    }
}
