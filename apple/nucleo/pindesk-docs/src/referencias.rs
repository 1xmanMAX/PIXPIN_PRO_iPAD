//! **Encontrar lo que un documento referencia** (Android 0.236,
//! `planos/civil/BuscarReferencias.kt`): la ortofoto de una IMAGE de un
//! plano viene con la ruta del ordenador donde se dibujo
//! (`D:\obra\fotos aereas\ORTO.ecw`, `.\fotos aereas\ORTO.ecw`) y aqui el
//! plano vive en otra carpeta: la del chat, la de un ZIP abierto como mini
//! carpeta. Se busca, por orden:
//!
//! 1. la ruta relativa al plano, y cada final suyo (`fotos aereas/ORTO.ecw`,
//!    `ORTO.ecw`), en cada raiz;
//! 2. por nombre, en el arbol de cada raiz (sin mirar mayusculas);
//! 3. entre los archivos sueltos que se le den (nombre visible → archivo).
//!
//! Y lo mismo con **otras extensiones**: una ortofoto en un formato que no
//! se lee (JPEG 2000, MrSID, un ECW v3) se usa si a su lado esta exportada en
//! GeoTIFF, JPEG, PNG o ECW con el mismo nombre (o con el del plano); y al
//! reves, si el plano pide la GeoTIFF y solo esta el ECW, el ECW (Android
//! 0.237: ECW v1 y v2 se leen con `lector-ecw`). Nunca sale de una raiz
//! (`..` se queda dentro) y mira un numero acotado de archivos.

use std::path::{Path, PathBuf};

/// Las imagenes que se leen, por preferencia. ECW (nov-2026, Android 0.237)
/// con el lector propio (`lector-ecw`); quien busca tras un ECW que no se
/// pudo leer (un v3) lo quita de las `leibles` de [`imagen_entre`] y entonces
/// cuenta como de las que no se leen.
pub const QUE_SE_LEEN: [&str; 9] = [
    "tif", "tiff", "jpg", "jpeg", "png", "webp", "bmp", "gif", "ecw",
];
/// Las que no (MrSID es cerrado; JPEG 2000 sin decodificador libre).
pub const QUE_NO_SE_LEEN: [&str; 4] = ["jp2", "j2k", "jpx", "sid"];

/// Los trozos de una ruta de Windows o de Unix, sin la unidad ni los «.».
pub fn trozos(ruta: &str) -> Vec<String> {
    let mut t: Vec<String> = ruta
        .replace('\\', "/")
        .split('/')
        .map(str::trim)
        .filter(|s| !s.is_empty() && *s != ".")
        .map(str::to_string)
        .collect();
    if t.first().is_some_and(|p| {
        let b = p.as_bytes();
        b.len() == 2 && b[0].is_ascii_alphabetic() && b[1] == b':'
    }) {
        t.remove(0);
    }
    t
}

fn igual(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// El archivo de `trozos` bajo `raiz`, con los nombres sin mirar
/// mayusculas; «..» sube, sin salir nunca de la raiz.
pub fn bajo(raiz: &Path, trozos: &[String]) -> Option<PathBuf> {
    let mut actual = raiz.to_path_buf();
    let mut pila: Vec<PathBuf> = Vec::new();
    for t in trozos {
        if t == ".." {
            actual = pila.pop()?;
            continue;
        }
        let exacto = actual.join(t);
        let sig = if exacto.exists() {
            exacto
        } else {
            std::fs::read_dir(&actual)
                .ok()?
                .flatten()
                .find(|e| igual(&e.file_name().to_string_lossy(), t))?
                .path()
        };
        pila.push(actual);
        actual = sig;
    }
    actual.is_file().then_some(actual)
}

/// Los archivos del arbol de `raiz` cuyo nombre (en minusculas) esta en
/// `nombres`, sin pasar de `max` mirados ni de `hondo` carpetas.
pub fn por_nombre(raiz: &Path, nombres: &[String], max: usize, hondo: usize) -> Vec<PathBuf> {
    fn ir(
        d: &Path,
        n: usize,
        hondo: usize,
        nombres: &[String],
        mirados: &mut usize,
        max: usize,
        r: &mut Vec<PathBuf>,
    ) {
        if n > hondo {
            return;
        }
        let Ok(l) = std::fs::read_dir(d) else { return };
        let mut hijos: Vec<_> = l.flatten().collect();
        hijos.sort_by_key(|e| e.file_name());
        for h in hijos {
            *mirados += 1;
            if *mirados > max {
                return;
            }
            let p = h.path();
            // Sin seguir enlaces: un enlace a la raiz daria vueltas.
            let es_carpeta = h.file_type().is_ok_and(|t| t.is_dir());
            if es_carpeta {
                ir(&p, n + 1, hondo, nombres, mirados, max, r);
            } else if nombres.contains(&h.file_name().to_string_lossy().to_lowercase()) {
                r.push(p);
            }
        }
    }
    let mut r = Vec::new();
    let mut mirados = 0;
    if raiz.is_dir() {
        ir(raiz, 0, hondo, nombres, &mut mirados, max, &mut r);
    }
    r
}

/// Lo que se encontro para una referencia.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hallazgo {
    /// Una imagen que se lee. `la_pedida`: es la que dice el plano (no otra
    /// con su nombre).
    Imagen {
        archivo: PathBuf,
        la_pedida: bool,
    },
    /// Solo esta en un formato que no se lee (`extension`: «ecw»...).
    SinLeer {
        archivo: Option<PathBuf>,
        extension: String,
    },
    NoEsta,
}

fn base_y_ext(nombre: &str) -> (String, String) {
    match nombre.rsplit_once('.') {
        Some((b, e)) if !b.is_empty() => (b.to_string(), e.to_lowercase()),
        _ => (nombre.to_string(), String::new()),
    }
}

/// Busca la imagen de `ruta` (la del IMAGEDEF) para el plano `plano` (su
/// nombre, para probar con el) en `raices` y entre `sueltos`. Devuelve la
/// mejor: la misma si se lee; si no, otra con el mismo nombre y una
/// extension que se lee; si no, la que no se lee (para decir por que).
pub fn imagen(
    ruta: &str,
    plano: Option<&str>,
    raices: &[PathBuf],
    sueltos: &[(String, PathBuf)],
) -> Hallazgo {
    imagen_entre(ruta, plano, raices, sueltos, &QUE_SE_LEEN)
}

/// Como [`imagen`], con las extensiones que se leen (`leibles`, por
/// preferencia): las de [`QUE_SE_LEEN`] que no esten cuentan como de las que
/// no se leen.
pub fn imagen_entre(
    ruta: &str,
    plano: Option<&str>,
    raices: &[PathBuf],
    sueltos: &[(String, PathBuf)],
    leibles: &[&str],
) -> Hallazgo {
    let que_no: Vec<&str> = QUE_NO_SE_LEEN
        .iter()
        .chain(QUE_SE_LEEN.iter().filter(|e| !leibles.contains(e)))
        .copied()
        .collect();
    let t = trozos(ruta);
    let Some(nombre) = t.last().cloned() else {
        return Hallazgo::NoEsta;
    };
    let (base, ext) = base_y_ext(&nombre);
    let base_plano = plano.and_then(|p| trozos(p).last().map(|n| base_y_ext(n).0));
    let con_ext = |e: &str| {
        let mut v = t[..t.len() - 1].to_vec();
        v.push(format!("{base}.{e}"));
        v
    };
    let mut candidatos: Vec<(Vec<String>, bool)> = Vec::new();
    if leibles.contains(&ext.as_str()) {
        candidatos.push((t.clone(), true));
    }
    for e in leibles.iter().filter(|e| **e != ext) {
        candidatos.push((con_ext(e), false));
    }
    if let Some(bp) = &base_plano {
        for e in leibles {
            candidatos.push((vec![format!("{bp}.{e}")], false));
        }
    }
    let buscar = |tr: &[String]| -> Option<PathBuf> {
        raices
            .iter()
            .find_map(|r| (0..tr.len()).find_map(|i| bajo(r, &tr[i..])))
    };
    for (c, pedida) in &candidatos {
        if let Some(f) = buscar(c) {
            return Hallazgo::Imagen {
                archivo: f,
                la_pedida: *pedida,
            };
        }
    }
    // Por nombre en el arbol y entre los sueltos.
    let por_orden: Vec<(String, bool)> = candidatos
        .iter()
        .filter_map(|(c, p)| c.last().map(|n| (n.to_lowercase(), *p)))
        .collect();
    let nombres: Vec<String> = por_orden.iter().map(|(n, _)| n.clone()).collect();
    let en_arbol: Vec<PathBuf> = raices
        .iter()
        .flat_map(|r| por_nombre(r, &nombres, 20_000, 8))
        .collect();
    for (n, pedida) in &por_orden {
        let hallado = en_arbol
            .iter()
            .find(|f| {
                f.file_name()
                    .is_some_and(|x| x.to_string_lossy().to_lowercase() == *n)
            })
            .cloned()
            .or_else(|| {
                sueltos
                    .iter()
                    .find(|(k, f)| k.to_lowercase() == *n && f.is_file())
                    .map(|(_, f)| f.clone())
            });
        if let Some(f) = hallado {
            return Hallazgo::Imagen {
                archivo: f,
                la_pedida: *pedida,
            };
        }
    }
    // La que no se lee: se dice cual y en que formato.
    let mut no_leibles: Vec<&str> = Vec::new();
    for e in std::iter::once(ext.as_str()).chain(que_no.iter().copied()) {
        if que_no.contains(&e) && !no_leibles.contains(&e) {
            no_leibles.push(e);
        }
    }
    for e in no_leibles {
        let c = con_ext(e);
        let ultimo = c.last().cloned().unwrap_or_default();
        let f = buscar(&c)
            .or_else(|| {
                raices
                    .iter()
                    .flat_map(|r| por_nombre(r, &[ultimo.to_lowercase()], 20_000, 8))
                    .next()
            })
            .or_else(|| {
                sueltos
                    .iter()
                    .find(|(k, _)| igual(k, &ultimo))
                    .map(|(_, f)| f.clone())
            });
        if f.is_some() {
            return Hallazgo::SinLeer {
                archivo: f,
                extension: e.to_string(),
            };
        }
    }
    if que_no.contains(&ext.as_str()) {
        return Hallazgo::SinLeer {
            archivo: None,
            extension: ext,
        };
    }
    Hallazgo::NoEsta
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Tmp(PathBuf);
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }
    fn tmp(n: &str) -> Tmp {
        static CUENTA: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let d = std::env::temp_dir().join(format!(
            "pindesk-ref-{}-{}-{n}",
            std::process::id(),
            CUENTA.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tmp(d)
    }
    fn archivo(raiz: &Path, ruta: &str) -> PathBuf {
        let f = raiz.join(ruta);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(&f, "x").unwrap();
        f
    }
    fn imagen_(archivo: &Path, la_pedida: bool) -> Hallazgo {
        Hallazgo::Imagen {
            archivo: archivo.to_path_buf(),
            la_pedida,
        }
    }

    #[test]
    fn los_trozos_de_una_ruta_de_windows() {
        assert_eq!(
            trozos("D:\\obra\\02. Fotos aereas\\orto.ecw"),
            ["obra", "02. Fotos aereas", "orto.ecw"]
        );
        assert_eq!(
            trozos(".\\02. Fotos aereas\\orto.ecw"),
            ["02. Fotos aereas", "orto.ecw"]
        );
        assert_eq!(trozos("../fotos/a.tif"), ["..", "fotos", "a.tif"]);
    }

    /// Lo que se busca tras un ECW que no se pudo leer (un v3).
    fn sin_ecw() -> Vec<&'static str> {
        QUE_SE_LEEN
            .iter()
            .copied()
            .filter(|e| *e != "ecw")
            .collect()
    }

    #[test]
    fn la_ecw_se_lee_y_sin_lector_se_dice_que_no() {
        let r = tmp("etransmit");
        archivo(&r.0, "Plano.dwg");
        let ecw = archivo(&r.0, "02. Fotos aereas/ORTO_Ñ.ecw");
        let raices = std::slice::from_ref(&r.0);
        assert_eq!(
            imagen(
                ".\\02. Fotos aereas\\ORTO_Ñ.ecw",
                Some("Plano.dwg"),
                raices,
                &[]
            ),
            imagen_(&ecw, true)
        );
        assert_eq!(
            imagen_entre(
                ".\\02. Fotos aereas\\ORTO_Ñ.ecw",
                Some("Plano.dwg"),
                raices,
                &[],
                &sin_ecw()
            ),
            Hallazgo::SinLeer {
                archivo: Some(ecw),
                extension: "ecw".into()
            }
        );
        // Sin nada: no esta... salvo que la pedida sea una que no se lee.
        let v = tmp("vacia");
        assert_eq!(
            imagen("C:\\x\\otra.ecw", None, std::slice::from_ref(&v.0), &[]),
            Hallazgo::NoEsta
        );
        assert_eq!(
            imagen_entre(
                "C:\\x\\otra.ecw",
                None,
                std::slice::from_ref(&v.0),
                &[],
                &sin_ecw()
            ),
            Hallazgo::SinLeer {
                archivo: None,
                extension: "ecw".into()
            }
        );
        assert_eq!(
            imagen("C:\\x\\otra.jp2", None, std::slice::from_ref(&v.0), &[]),
            Hallazgo::SinLeer {
                archivo: None,
                extension: "jp2".into()
            }
        );
        assert_eq!(
            imagen("C:\\x\\otra.jpg", None, std::slice::from_ref(&v.0), &[]),
            Hallazgo::NoEsta
        );
    }

    #[test]
    fn la_exportada_con_el_mismo_nombre_se_usa_sola() {
        let r = tmp("exportada");
        archivo(&r.0, "02. Fotos aereas/ORTO_N.ecw");
        let tif = archivo(&r.0, "02. Fotos aereas/orto_n.TIF");
        let h = imagen_entre(
            "D:\\proyectos\\obra\\02. Fotos aereas\\ORTO_N.ecw",
            Some("Plano.dwg"),
            std::slice::from_ref(&r.0),
            &[],
            &sin_ecw(),
        );
        // En un disco que no distingue mayusculas la ruta exacta ya vale.
        match h {
            Hallazgo::Imagen { archivo, la_pedida } => {
                assert!(!la_pedida);
                assert!(igual(&archivo.to_string_lossy(), &tif.to_string_lossy()));
            }
            otro => panic!("{otro:?}"),
        }
        // Con el lector, la pedida (la ECW, con su piramide).
        match imagen(
            "D:\\proyectos\\obra\\02. Fotos aereas\\ORTO_N.ecw",
            Some("Plano.dwg"),
            std::slice::from_ref(&r.0),
            &[],
        ) {
            Hallazgo::Imagen { archivo, .. } => {
                assert_eq!(archivo.extension().unwrap().to_string_lossy(), "ecw")
            }
            otro => panic!("{otro:?}"),
        }
    }

    #[test]
    fn pide_la_geotiff_y_solo_esta_la_ecw() {
        let r = tmp("obra");
        let ecw = archivo(&r.0, "fotos/orto.ECW");
        let raices = std::slice::from_ref(&r.0);
        assert_eq!(
            imagen("C:\\x\\fotos\\orto.tif", Some("Plano.dwg"), raices, &[]),
            imagen_(&ecw, false)
        );
        assert_eq!(
            imagen_entre(
                "C:\\x\\fotos\\orto.tif",
                Some("Plano.dwg"),
                raices,
                &[],
                &sin_ecw()
            ),
            Hallazgo::SinLeer {
                archivo: Some(ecw),
                extension: "ecw".into()
            }
        );
    }

    #[test]
    fn por_ruta_absoluta_relativa_o_por_nombre() {
        let r = tmp("zip");
        let jpg = archivo(&r.0, "imagenes/sub/foto.jpg");
        assert_eq!(
            imagen(
                "E:\\cosas\\imagenes\\sub\\foto.jpg",
                None,
                std::slice::from_ref(&r.0),
                &[]
            ),
            imagen_(&jpg, true)
        );
        assert_eq!(
            imagen(
                "C:\\otra\\cosa\\FOTO.JPG",
                None,
                std::slice::from_ref(&r.0),
                &[]
            ),
            imagen_(&jpg, true)
        );
        let fuera: Vec<String> = ["..", "..", "etc", "passwd"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        assert_eq!(bajo(&r.0, &fuera), None);
    }

    #[test]
    fn entre_los_sueltos_del_chat_y_con_el_nombre_del_plano() {
        let chat = tmp("chat");
        let suelto = archivo(&chat.0, "a1b2c3");
        let p = tmp("p");
        assert_eq!(
            imagen(
                "C:\\x\\orto.png",
                None,
                std::slice::from_ref(&p.0),
                &[("Orto.png".into(), suelto.clone())]
            ),
            imagen_(&suelto, true)
        );
        let pl = tmp("plano");
        let con_nombre = archivo(&pl.0, "Planta.jpg");
        assert_eq!(
            imagen(
                "C:\\x\\orto.ecw",
                Some("Planta.dwg"),
                std::slice::from_ref(&pl.0),
                &[]
            ),
            imagen_(&con_nombre, false)
        );
    }
}
