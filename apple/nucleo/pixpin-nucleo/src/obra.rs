//! **Cronogramas y presupuestos de obra en el visor** (Windows f4f5bd83,
//! `apps/pindesk/src/visor_obra.rs`; Android v0.181.0 `ObraAPagina.kt`): un
//! Primavera P6 (`.xer`), un MS Project en XML (mirando dentro del `.xml`) o
//! un presupuesto BC3 se leen con `pindesk-cronogramas` y se pasan a una
//! pagina —la Gantt con la EDT; el arbol de capitulos y partidas con sus
//! totales— que el Mac abre en su visor de paginas (`VisorHtml`).
//!
//! La pagina vive en la cache (`<raiz>/cache/obra/<huella>/<nombre>.html`,
//! la misma de Windows) y se lee **en nombre del original**
//! (`pindesk_proyecto::anotado::suplir`): lo anotado va al adjunto del chat y
//! viaja como lo de cualquier documento.
//!
//! **Los originales de MS Project** (`.mpp` de Project 98 a 2024, `.mpt`,
//! `.mpx`) se leen con `lector-project`, la libreria propia en Rust que usa
//! Android (`librerias/lector-project`). Si no puede (contrasena, version que
//! no conoce, danado), una pagina lo explica. Como en Android, el `.xer` y el
//! `.xml` tambien van primero por ella —trae los calendarios, y la Gantt
//! sombrea los feriados de verdad— y, si no puede, por los de siempre.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use pindesk_cronogramas::Obra;
use pindesk_cronogramas::lector_project::{self, Fallo};
use pindesk_store::Catalogo;

use crate::Nucleo;
use crate::textos::CatalogoDeTextos;

/// Cuantas paginas se guardan en la cache (las de los ultimos abiertos).
const EN_CACHE: usize = 8;

/// Lo que salio de abrir un fichero de obra: la pagina, o por que no.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct PaginaDeObra {
    /// La ruta de la pagina `.html` (vacia si no se pudo).
    pub pagina: String,
    /// El aviso, ya en el idioma de la app (vacio si salio bien).
    pub aviso: String,
}

/// Si `nombre` es un cronograma (`.xer`, `.mpp`, `.mpt`, `.mpx`) o un
/// presupuesto (`.bc3`).
fn se_abre(nombre: &str) -> bool {
    pindesk_cronogramas::se_lee(nombre) || lector_project::es_original(nombre)
}

fn es_xml_de_project(ruta: &Path) -> bool {
    use std::io::Read;
    let Ok(f) = std::fs::File::open(ruta) else {
        return false;
    };
    let mut cabeza = Vec::with_capacity(4096);
    if f.take(4096).read_to_end(&mut cabeza).is_err() {
        return false;
    }
    pindesk_cronogramas::es_xml_de_project(&cabeza)
}

/// **Si el fichero de `ruta` se abre como pagina de obra**: un `.xer`, un
/// `.bc3`, un original de MS Project o su `.xml`.
#[uniffi::export]
pub fn es_de_obra(ruta: String) -> bool {
    let ruta = Path::new(&ruta);
    let nombre = pindesk_docs::nombre(ruta);
    se_abre(&nombre) || (pindesk_docs::extension(&nombre) == "xml" && es_xml_de_project(ruta))
}

/// Los rotulos de la pagina, del catalogo del usuario.
struct Rotulos<'a>(&'a Catalogo);

impl pindesk_cronogramas::Textos for Rotulos<'_> {
    fn t(&self, clave: &str) -> String {
        crate::textos::texto(self.0, clave)
    }

    fn con(&self, clave: &str, variable: &str, valor: &str) -> String {
        let mut args = fluent_bundle::FluentArgs::new();
        args.set(variable, valor.to_string());
        self.0.t_args(clave, &args)
    }

    fn etiqueta(&self) -> String {
        self.0.idioma().etiqueta().to_string()
    }

    fn con_varios(&self, clave: &str, variables: &[(&str, &str)]) -> String {
        let mut args = fluent_bundle::FluentArgs::new();
        for (k, v) in variables {
            args.set(*k, v.to_string());
        }
        self.0.t_args(clave, &args)
    }
}

#[uniffi::export]
impl Nucleo {
    /// **La pagina de un cronograma o presupuesto** (`ruta`), escrita en la
    /// cache y suplida por su original. Se rehace cada vez (es cosa de
    /// milisegundos) para que salga en el idioma de ahora.
    pub fn pagina_de_obra(&self, ruta: String, textos: Arc<CatalogoDeTextos>) -> PaginaDeObra {
        let original = PathBuf::from(&ruta);
        let c = textos.catalogo();
        let mal = |clave: &str| PaginaDeObra {
            pagina: String::new(),
            aviso: format!("{}: {}", crate::textos::texto(c, "obra-error-titulo"), crate::textos::texto(c, clave)),
        };
        match pagina(self.ruta(), &original, c) {
            Ok(Ok(p)) => {
                pindesk_proyecto::anotado::suplir(&p, &original);
                PaginaDeObra {
                    pagina: p.to_string_lossy().into_owned(),
                    aviso: String::new(),
                }
            }
            Ok(Err(e)) => mal(e.clave()),
            Err(_) => mal("obra-error-leer"),
        }
    }
}

/// Donde va la pagina de `original` en la cache.
fn pagina_de(raiz: &Path, original: &Path) -> Option<PathBuf> {
    let clave = crate::planos::clave(original)?;
    let tronco = pindesk_docs::sin_extension(&pindesk_docs::nombre(original));
    Some(raiz.join("cache").join("obra").join(clave).join(format!("{tronco}.html")))
}

/// Lee `original` y escribe su pagina (fuera, un fallo de disco; dentro, por
/// que no se lee). Solo se escribe si cambio.
fn pagina(
    raiz: &Path,
    original: &Path,
    textos: &Catalogo,
) -> std::io::Result<Result<PathBuf, pindesk_cronogramas::NoSeLee>> {
    let bytes = std::fs::read(original)?;
    let nombre = pindesk_docs::nombre(original);
    let con_la_libreria = matches!(pindesk_docs::extension(&nombre).as_str(), "xer" | "xml")
        .then(|| lector_project::leer(&bytes, &nombre).ok())
        .flatten()
        .filter(|p| !p.tareas.is_empty());
    let html = if let Some(p) = con_la_libreria {
        pindesk_cronogramas::pagina(&Obra::Cronograma(p), &Rotulos(textos))
    } else if lector_project::es_original(&nombre) {
        match lector_project::leer(&bytes, &nombre) {
            Ok(p) => pindesk_cronogramas::pagina(&Obra::Cronograma(p), &Rotulos(textos)),
            Err(Fallo::NoSeLee { codigo, mensaje }) => {
                pindesk_cronogramas::pagina::no_se_lee(&nombre, codigo, &mensaje, &Rotulos(textos))
            }
        }
    } else {
        match pindesk_cronogramas::leer(&bytes, &nombre) {
            Ok(o) => pindesk_cronogramas::pagina(&o, &Rotulos(textos)),
            Err(e) => return Ok(Err(e)),
        }
    };
    let destino = pagina_de(raiz, original).ok_or_else(|| std::io::Error::other("sin huella"))?;
    let carpeta = destino.parent().ok_or_else(|| std::io::Error::other("sin carpeta"))?;
    std::fs::create_dir_all(carpeta)?;
    if std::fs::read_to_string(&destino).ok().as_deref() != Some(html.as_str()) {
        std::fs::write(&destino, html)?;
    }
    if let Some(cache) = carpeta.parent() {
        podar(cache, carpeta);
    }
    Ok(Ok(destino))
}

/// Deja en la cache las [`EN_CACHE`] paginas mas nuevas (y la de ahora).
fn podar(cache: &Path, actual: &Path) {
    let Ok(entradas) = std::fs::read_dir(cache) else {
        return;
    };
    let mut carpetas: Vec<(std::time::SystemTime, PathBuf)> = entradas
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir() && p != actual)
        .map(|p| {
            let t = std::fs::metadata(&p)
                .and_then(|m| m.modified())
                .unwrap_or(std::time::UNIX_EPOCH);
            (t, p)
        })
        .collect();
    carpetas.sort_by_key(|c| std::cmp::Reverse(c.0));
    for (_, p) in carpetas.into_iter().skip(EN_CACHE.saturating_sub(1)) {
        let _ = std::fs::remove_dir_all(p);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use pindesk_store::Idioma;

    #[test]
    fn se_abren_el_xer_el_bc3_y_el_xml_de_project() {
        assert!(se_abre("Obra Las Palmas.xer"));
        assert!(se_abre("PRESUPUESTO.BC3"));
        assert!(se_abre("plan.mpp") && se_abre("PLANTILLA.MPT") && se_abre("viejo.mpx"));
        // Caso negativo: un .xml cualquiera, a lo suyo.
        assert!(!se_abre("plan.txt"));
        let dir = std::env::temp_dir().join(format!("pindesk-mac-obra-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let project = dir.join("casa.xml");
        std::fs::write(
            &project,
            r#"<?xml version="1.0"?><Project xmlns="http://schemas.microsoft.com/project"><Tasks/></Project>"#,
        )
        .unwrap();
        let otro = dir.join("puntos.xml");
        std::fs::write(&otro, r#"<?xml version="1.0"?><LandXML/>"#).unwrap();
        assert!(es_de_obra(project.to_string_lossy().into()));
        assert!(!es_de_obra(otro.to_string_lossy().into()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un cronograma de Project y uno de Primavera, con sus tareas; y uno que
    /// no es de Project, con la pagina que lo explica.
    #[test]
    fn los_originales_de_project_se_abren_como_en_android() {
        let raiz = std::env::temp_dir().join(format!("pindesk-obra-project-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let muestras = concat!(env!("CARGO_MANIFEST_DIR"), "/../pindesk-cronogramas/muestras");
        for n in ["obra.mpx", "obra.xer", "casa.xml"] {
            let bytes = std::fs::read(format!("{muestras}/{n}")).unwrap();
            let p = lector_project::leer(&bytes, n).unwrap();
            let f = raiz.join(n);
            std::fs::write(&f, &bytes).unwrap();
            let html = std::fs::read_to_string(pagina(&raiz, &f, &textos).unwrap().unwrap()).unwrap();
            let t = p.tareas.iter().find(|t| t.nombre.chars().all(|c| c.is_alphanumeric() || c == ' ')).unwrap();
            assert!(html.contains(&t.nombre), "{n}: falta «{}»", t.nombre);
        }
        let malo = raiz.join("plan.mpp");
        std::fs::write(&malo, b"no es un plan").unwrap();
        let html = std::fs::read_to_string(pagina(&raiz, &malo, &textos).unwrap().unwrap()).unwrap();
        assert!(html.contains(&textos.t("obra-mpp-no-se-lee")), "{html}");
        let _ = std::fs::remove_dir_all(&raiz);
    }

    #[test]
    fn la_pagina_va_a_la_cache_y_lo_roto_no_deja_pagina() {
        let raiz = std::env::temp_dir().join(format!("pindesk-mac-obra-cache-{}", std::process::id()));
        std::fs::create_dir_all(&raiz).unwrap();
        let bc3 = raiz.join("vivienda.bc3");
        std::fs::write(
            &bc3,
            "~V|X|FIEBDC-3/2016|X||ANSI|\r\n~C|O##||Obra|||0|\r\n~C|01#||Cap|||0|\r\n~C|P1|m|Partida|10||0|\r\n~D|O##|01#\\1\\1\\|\r\n~D|01#|P1\\1\\3\\|\r\n",
        )
        .unwrap();
        let textos = Catalogo::nuevo(Idioma::Espanol);
        let p = pagina(&raiz, &bc3, &textos).unwrap().unwrap();
        assert!(p.starts_with(raiz.join("cache").join("obra")));
        let html = std::fs::read_to_string(&p).unwrap();
        assert!(html.contains("Partida") && html.contains("30.00"), "{html}");
        let roto = raiz.join("roto.bc3");
        std::fs::write(&roto, "~V|X||||ANSI|\r\n").unwrap();
        assert!(matches!(
            pagina(&raiz, &roto, &textos),
            Ok(Err(pindesk_cronogramas::NoSeLee::Bc3SinRaiz))
        ));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
