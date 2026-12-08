//! **Los formatos que PinDesk abre desde Windows** (6-dic-2026, el dueño:
//! «que a todos los formatos que abre PinDesk la aplicacion pueda estar
//! dentro de Windows como aplicacion predeterminada… y los iconos de estos
//! formatos, que aparezcan como aparecen dentro de PinDesk, el mismo formato
//! DWG o PDF, pero en la esquinita una bolita moradita»).
//!
//! Una sola lista, pura, para todo lo que lo necesita:
//!
//! - el registro de Windows (`pindesk_shell::asociaciones`): un tipo propio
//!   **por extension** (`PinDesk.pdf`, `PinDesk.dwg`…) con su icono, que es
//!   lo que hace que el Explorador ensene un PDF como PDF y no con el icono
//!   de PinDesk;
//! - Ajustes → Apps predeterminadas, que ensena las familias;
//! - el generador de los iconos (`pindesk-ui/examples/iconos_de_formatos.rs`)
//!   y el `.rc` que los mete en `pindesk.exe` ([`recursos_rc`]).
//!
//! Solo entra lo que PinDesk lee **bien** y por la extension: los textos,
//! los CSV, el HTML o los Office viejos (que dependen de la vista previa de
//! Office del equipo) siguen con su programa. Windows 11 tiene un boton
//! «Establecer como predeterminada» que se queda con TODO lo que la app
//! declara de una vez: declarar un `.txt` aqui seria quitarle al usuario el
//! Bloc de notas sin que lo pidiera.

/// **De que funcion del catalogo depende una familia** (la edicion
/// restringida esconde funciones, `pindesk_cuenta::ve`): lo escondido no se
/// registra en Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Funcion {
    /// Siempre (el reproductor de audio, los lienzos propios).
    Siempre,
    /// Los pines (`pines`): fotos y videos.
    Pines,
    /// Los visores de documentos (`visores`).
    Visores,
    /// Los planos DWG/DXF (`planos.cad`).
    PlanosCad,
}

impl Funcion {
    /// El id de la funcion en el catalogo (`pindesk_licencia::funciones`),
    /// o `None` si no depende de ninguna.
    pub const fn id(self) -> Option<&'static str> {
        match self {
            Funcion::Siempre => None,
            Funcion::Pines => Some("pines"),
            Funcion::Visores => Some("visores"),
            Funcion::PlanosCad => Some("planos.cad"),
        }
    }
}

/// Una familia de formatos: lo que se ensena junto en Ajustes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Familia {
    /// Nombre interno, estable.
    pub id: &'static str,
    /// La clave de su nombre en el catalogo de idiomas.
    pub clave: &'static str,
    /// Sus extensiones, en minusculas y sin el punto.
    pub extensiones: &'static [&'static str],
    pub funcion: Funcion,
}

/// Las imagenes que el pin abre (`pindesk_codec::imagen`: las de `image` y,
/// de reserva, las que lee Windows). HEIC/HEIF/AVIF/JPEG XL van aunque el
/// equipo no tenga su extension de la tienda: abrirlas sin ella saca un pin
/// que dice cual instalar, que es mejor que el «no se puede abrir» del Visor.
pub const IMAGENES: [&str; 15] = [
    "png", "jpg", "jpeg", "jfif", "gif", "bmp", "webp", "tif", "tiff", "ico", "heic", "heif",
    "avif", "jxl", "jxr",
];
/// Los videos que el pin reproduce (`pindesk_pin::contenido`).
pub const VIDEOS: [&str; 10] = [
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv", "mpg", "mpeg", "ts",
];
/// Los videos que se declaran a Windows: los de [`VIDEOS`] sin el `.ts`,
/// que en la mayoria de los equipos es TypeScript (el boton «Establecer como
/// predeterminada» de Windows 11 se lo quitaria a su editor).
pub const VIDEOS_EN_WINDOWS: [&str; 9] = [
    "mp4", "mkv", "webm", "mov", "avi", "m4v", "wmv", "mpg", "mpeg",
];
/// Los audios que suenan en el reproductor flotante (los mismos que el
/// plugin de Flow Launcher, `pindesk_lanzador::resultados::es_audio`).
pub const AUDIOS: [&str; 10] = [
    "mp3", "m4a", "wav", "aac", "flac", "ogg", "opus", "wma", "3gp", "amr",
];
/// Los lienzos `.pindesk` (y los `.excalidraw` de antes) y los proyectos
/// `.pixpin` del movil.
pub const PROPIOS: [&str; 3] = ["pindesk", "excalidraw", "pixpin"];
/// Los modelos de calculo de estructuras (Android 0.240 y `00c1e6cf`):
/// SAP2000, ETABS, SAFE, CSiBridge, STAAD.Pro, Robot, CYPECAD y Tekla.
pub const ESTRUCTURAS: [&str; 21] = [
    "s2k", "$2k", "e2k", "$et", "f2k", "b2k", "$br", "std", "sdb", "edb", "$sf", "fdb", "bdb",
    "sbk", "ebk", "fbk", "bbk", "rtd", "c3e", "cyp", "db1",
];

/// **Todas las familias**, en el orden en que salen en Ajustes. El orden de
/// las extensiones da el numero de su icono ([`id_del_icono`]): anadir al
/// final no mueve los de antes (y si se mueven, la app reescribe el
/// registro al arrancar: no se rompe nada).
pub const FAMILIAS: [Familia; 14] = [
    Familia {
        id: "pdf",
        clave: "formatos-pdf",
        extensiones: &["pdf"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "planos",
        clave: "formatos-planos",
        extensiones: &["dwg", "dxf"],
        funcion: Funcion::PlanosCad,
    },
    Familia {
        id: "word",
        clave: "formatos-word",
        extensiones: &["docx", "docm", "dotx", "dotm"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "hojas",
        clave: "formatos-hojas",
        extensiones: &["xlsx", "xlsm"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "presentaciones",
        clave: "formatos-presentaciones",
        extensiones: &["pptx", "pptm", "ppsx", "ppsm", "potx", "potm"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "bim",
        clave: "formatos-bim",
        extensiones: &["ifc", "rvt", "rfa"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "estructuras",
        clave: "formatos-estructuras",
        extensiones: &ESTRUCTURAS,
        funcion: Funcion::Visores,
    },
    Familia {
        id: "obra",
        clave: "formatos-obra",
        extensiones: &["xer", "mpp", "mpt", "mpx", "bc3"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "libros",
        clave: "formatos-libros",
        extensiones: &["epub"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "notas",
        clave: "formatos-notas",
        extensiones: &["md", "markdown"],
        funcion: Funcion::Visores,
    },
    Familia {
        id: "imagenes",
        clave: "formatos-imagenes",
        extensiones: &IMAGENES,
        funcion: Funcion::Pines,
    },
    Familia {
        id: "videos",
        clave: "formatos-videos",
        extensiones: &VIDEOS_EN_WINDOWS,
        funcion: Funcion::Pines,
    },
    Familia {
        id: "audios",
        clave: "formatos-audios",
        extensiones: &AUDIOS,
        funcion: Funcion::Siempre,
    },
    Familia {
        id: "propios",
        clave: "formatos-propios",
        extensiones: &PROPIOS,
        funcion: Funcion::Siempre,
    },
];

/// El numero del primer icono de formato en los recursos de `pindesk.exe`
/// (el 1 es el de la app).
pub const PRIMER_ICONO: u16 = 200;

/// Una extension sin el punto y en minusculas.
fn limpia(ext: &str) -> String {
    ext.trim().trim_start_matches('.').to_ascii_lowercase()
}

/// **Todas las extensiones**, con su familia, en el orden de los iconos.
pub fn todas() -> impl Iterator<Item = (&'static Familia, &'static str)> {
    FAMILIAS
        .iter()
        .flat_map(|f| f.extensiones.iter().map(move |e| (f, *e)))
}

/// La familia de una extension (con o sin punto, en cualquier caja).
pub fn familia_de(ext: &str) -> Option<&'static Familia> {
    let e = limpia(ext);
    FAMILIAS
        .iter()
        .find(|f| f.extensiones.contains(&e.as_str()))
}

/// La extension tal como puede ir en un nombre de tipo o de fichero: el `$`
/// de los binarios de CSI (`.$2k`, `.$et`) pasa a `_`.
fn para_nombre(ext: &str) -> String {
    limpia(ext)
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

/// **El tipo propio de una extension** en el registro: `PinDesk.pdf`.
pub fn progid(ext: &str) -> String {
    format!("PinDesk.{}", para_nombre(ext))
}

/// El fichero de su icono (`recursos/formatos/<este>`): `pdf.ico`.
pub fn fichero_del_icono(ext: &str) -> String {
    format!("{}.ico", para_nombre(ext))
}

/// **El numero de su icono** en los recursos de `pindesk.exe`, o `None` si
/// la extension no es de la lista.
pub fn id_del_icono(ext: &str) -> Option<u16> {
    let e = limpia(ext);
    todas()
        .position(|(_, x)| x == e)
        .map(|i| PRIMER_ICONO + i as u16)
}

/// **El nombre del tipo** en el Explorador (columna «Tipo»): la extension en
/// mayusculas y de quien es, igual en todos los idiomas: «PDF (PinDesk)».
pub fn nombre_del_tipo(ext: &str) -> String {
    format!("{} (PinDesk)", limpia(ext).to_ascii_uppercase())
}

/// **El `formatos.rc`** que mete los iconos en `pindesk.exe` (lo escribe el
/// generador; una prueba mira que el del repositorio es este).
pub fn recursos_rc() -> String {
    let mut s = String::from(
        "// Generado por crates/pindesk-ui/examples/iconos_de_formatos.rs: no se toca a mano.\n\
         // Los iconos de cada formato (pindesk_docs::formatos), con la bolita de PinDesk.\n",
    );
    for (_, ext) in todas() {
        let id = id_del_icono(ext).unwrap_or_default();
        s.push_str(&format!(
            "{id} ICON \"recursos/formatos/{}\"\n",
            fichero_del_icono(ext)
        ));
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_extension_esta_en_su_familia_y_en_una_sola() {
        assert_eq!(familia_de("pdf").map(|f| f.id), Some("pdf"));
        assert_eq!(familia_de(".DWG").map(|f| f.id), Some("planos"));
        assert_eq!(familia_de("Xlsx").map(|f| f.id), Some("hojas"));
        assert_eq!(familia_de("rvt").map(|f| f.id), Some("bim"));
        assert_eq!(familia_de("$2k").map(|f| f.id), Some("estructuras"));
        assert_eq!(familia_de("mp3").map(|f| f.id), Some("audios"));
        assert_eq!(familia_de("pindesk").map(|f| f.id), Some("propios"));
        // Caso negativo: lo que su programa hace mejor no se declara (Windows
        // 11 se quedaria con todo de un boton).
        for fuera in [
            "txt", "csv", "html", "json", "xml", "doc", "xls", "ppt", "zip", "exe", "ts",
        ] {
            assert!(familia_de(fuera).is_none(), "{fuera}");
        }
        let mut v: Vec<&str> = todas().map(|(_, e)| e).collect();
        let antes = v.len();
        v.sort_unstable();
        v.dedup();
        assert_eq!(v.len(), antes, "una extension en dos familias");
        for e in v {
            assert_eq!(e, e.to_ascii_lowercase());
            assert!(!e.starts_with('.'));
        }
    }

    #[test]
    fn los_tipos_y_los_iconos_tienen_nombres_validos() {
        assert_eq!(progid("pdf"), "PinDesk.pdf");
        assert_eq!(progid(".DWG"), "PinDesk.dwg");
        assert_eq!(progid("$2k"), "PinDesk._2k");
        assert_eq!(fichero_del_icono("$et"), "_et.ico");
        assert_eq!(nombre_del_tipo("xlsx"), "XLSX (PinDesk)");
        for (_, e) in todas() {
            let p = progid(e);
            assert!(
                p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '_'),
                "{p}"
            );
        }
        // Dos extensiones distintas no comparten tipo ni icono.
        let mut tipos: Vec<String> = todas().map(|(_, e)| progid(e)).collect();
        tipos.sort();
        tipos.dedup();
        assert_eq!(tipos.len(), todas().count());
    }

    #[test]
    fn los_iconos_van_seguidos_desde_el_primero() {
        assert_eq!(id_del_icono("pdf"), Some(PRIMER_ICONO));
        assert_eq!(id_del_icono("dwg"), Some(PRIMER_ICONO + 1));
        let ultimo = PRIMER_ICONO + todas().count() as u16 - 1;
        assert_eq!(id_del_icono("pixpin"), Some(ultimo));
        // Caso negativo: lo que no es de la lista no tiene icono.
        assert_eq!(id_del_icono("txt"), None);
        let rc = recursos_rc();
        assert!(
            rc.contains("200 ICON \"recursos/formatos/pdf.ico\""),
            "{rc}"
        );
        assert!(rc.contains("ICON \"recursos/formatos/_2k.ico\""));
        assert_eq!(rc.matches(" ICON ").count(), todas().count());
    }

    /// El `formatos.rc` del repositorio es el que sale de la lista, y cada
    /// icono que nombra esta: si se anade un formato, hay que correr el
    /// generador (`cargo run -p pindesk-ui --example iconos_de_formatos`).
    #[test]
    fn el_rc_y_los_iconos_del_repositorio_estan_al_dia() {
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        // En el Mac, la app de Windows vive en `por-traducir/pindesk`.
        let app = [raiz.join("../../apps/pindesk"), raiz.join("../../por-traducir/pindesk")]
            .into_iter()
            .find(|d| d.join("formatos.rc").exists())
            .unwrap_or_else(|| raiz.join("../../apps/pindesk"));
        let rc = std::fs::read_to_string(app.join("formatos.rc")).expect("formatos.rc");
        assert_eq!(rc.replace("\r\n", "\n"), recursos_rc());
        for (_, e) in todas() {
            let ico = app.join("recursos/formatos").join(fichero_del_icono(e));
            let b = std::fs::read(&ico).unwrap_or_default();
            // Cabecera de un .ico: 0, 1 (icono) y cuantas imagenes.
            assert!(b.len() > 6 && b[..4] == [0, 0, 1, 0], "{}", ico.display());
        }
    }

    #[test]
    fn los_videos_de_windows_son_los_del_pin_sin_el_ts() {
        for v in VIDEOS_EN_WINDOWS {
            assert!(VIDEOS.contains(&v), "{v}");
        }
        assert_eq!(VIDEOS_EN_WINDOWS.len() + 1, VIDEOS.len());
        assert!(!VIDEOS_EN_WINDOWS.contains(&"ts"));
    }

    #[test]
    fn las_funciones_son_las_del_catalogo() {
        assert_eq!(Funcion::Visores.id(), Some("visores"));
        assert_eq!(Funcion::PlanosCad.id(), Some("planos.cad"));
        assert_eq!(Funcion::Pines.id(), Some("pines"));
        assert_eq!(Funcion::Siempre.id(), None);
        // Caso negativo: los planos no van con los visores (la restringida
        // los vende aparte).
        assert_ne!(familia_de("dwg").map(|f| f.funcion), Some(Funcion::Visores));
    }
}
