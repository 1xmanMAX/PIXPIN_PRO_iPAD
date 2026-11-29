//! **El tipo MIME de cada archivo que sale de PinDesk**, por su extension
//! (Android 0.255, `data/TiposMime.kt`): una sola tabla para lo que se manda
//! al movil por la Wi-Fi, lo que se suelta en un lienzo y el nombre con que
//! sale un original.
//!
//! El usuario (25-nov-2026): «al compartir un DWG a WhatsApp no llega nada» y
//! «al guardar o descargar no se guarda tal cual». Cada sitio sacaba el tipo
//! a su manera, y un DWG se anunciaba como imagen (`image/vnd.dwg`):
//! WhatsApp, al ver `image/...`, lo trataba como foto y lo descartaba. Un
//! plano es un documento: aqui sale como `application/acad` (y el DXF,
//! `application/dxf`). Lo que no esta en la tabla va sin tipo o como
//! [`GENERICO`], nunca con un comodin.
//!
//! Sin nada del sistema: se prueba en la CI de Linux.

/// Lo que se dice cuando no se sabe que es.
pub const GENERICO: &str = "application/octet-stream";
/// Un paquete de proyecto (`.pindesk` ZIP).
pub const ZIP: &str = "application/zip";
/// Un lienzo suelto (`.pindesk` JSON).
pub const LIENZO: &str = "application/vnd.pindesk+json";

/// **La tabla**, extension (en minuscula, sin punto) -> MIME. Los de los
/// planos van con su nombre de documento (`application/...`), nunca
/// `image/...`. Donde no hay uno registrado (Revit, Primavera, BC3) el
/// `application/x-...` de costumbre: lo que importa es que no sea generico ni
/// de imagen y que el nombre lleve su extension. La misma que la de Android.
pub const TABLA: &[(&str, &str)] = &[
    // Planos y modelos
    ("dwg", "application/acad"),
    ("dxf", "application/dxf"),
    ("dwf", "model/vnd.dwf"),
    ("skp", "application/vnd.sketchup.skp"),
    ("ifc", "application/x-step"),
    ("rvt", "application/vnd.autodesk.revit"),
    ("rfa", "application/vnd.autodesk.revit"),
    ("step", "model/step"),
    ("stp", "model/step"),
    ("stl", "model/stl"),
    ("obj", "model/obj"),
    ("3dm", "model/vnd.3dm"),
    ("kmz", "application/vnd.google-earth.kmz"),
    ("kml", "application/vnd.google-earth.kml+xml"),
    // Obra: cronogramas y presupuestos
    ("mpp", "application/vnd.ms-project"),
    ("mpt", "application/vnd.ms-project"),
    ("mpx", "application/x-project"),
    ("xer", "application/x-primavera-xer"),
    ("bc3", "application/x-fiebdc-bc3"),
    // Documentos
    ("pdf", "application/pdf"),
    ("epub", "application/epub+zip"),
    ("doc", "application/msword"),
    ("dot", "application/msword"),
    (
        "docx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    ),
    ("docm", "application/vnd.ms-word.document.macroenabled.12"),
    (
        "dotx",
        "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
    ),
    ("xls", "application/vnd.ms-excel"),
    ("xlt", "application/vnd.ms-excel"),
    (
        "xlsx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    ),
    ("xlsm", "application/vnd.ms-excel.sheet.macroenabled.12"),
    (
        "xltx",
        "application/vnd.openxmlformats-officedocument.spreadsheetml.template",
    ),
    ("ppt", "application/vnd.ms-powerpoint"),
    ("pps", "application/vnd.ms-powerpoint"),
    (
        "pptx",
        "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    ),
    (
        "pptm",
        "application/vnd.ms-powerpoint.presentation.macroenabled.12",
    ),
    (
        "ppsx",
        "application/vnd.openxmlformats-officedocument.presentationml.slideshow",
    ),
    (
        "potx",
        "application/vnd.openxmlformats-officedocument.presentationml.template",
    ),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("rtf", "application/rtf"),
    // Lo de PinDesk
    ("pindesk", ZIP),
    ("pixpin", ZIP),
    ("excalidraw", "application/vnd.excalidraw+json"),
    ("leccion", "application/json"),
    ("gz", "application/gzip"),
    // Texto
    ("txt", "text/plain"),
    ("log", "text/plain"),
    ("ini", "text/plain"),
    ("cfg", "text/plain"),
    ("md", "text/markdown"),
    ("markdown", "text/markdown"),
    ("csv", "text/csv"),
    ("tsv", "text/tab-separated-values"),
    ("srt", "application/x-subrip"),
    ("vtt", "text/vtt"),
    ("json", "application/json"),
    ("xml", "text/xml"),
    ("html", "text/html"),
    ("htm", "text/html"),
    ("xhtml", "application/xhtml+xml"),
    // Imagenes
    ("png", "image/png"),
    ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"),
    ("webp", "image/webp"),
    ("gif", "image/gif"),
    ("bmp", "image/bmp"),
    ("heic", "image/heic"),
    ("heif", "image/heif"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("svg", "image/svg+xml"),
    // Video
    ("mp4", "video/mp4"),
    ("m4v", "video/x-m4v"),
    ("3gp", "video/3gpp"),
    ("webm", "video/webm"),
    ("mkv", "video/x-matroska"),
    ("mov", "video/quicktime"),
    ("avi", "video/x-msvideo"),
    // Audio
    ("m4a", "audio/mp4"),
    ("mp3", "audio/mpeg"),
    ("ogg", "audio/ogg"),
    ("oga", "audio/ogg"),
    ("opus", "audio/opus"),
    ("wav", "audio/x-wav"),
    ("flac", "audio/flac"),
    ("aac", "audio/aac"),
    ("amr", "audio/amr"),
    // Archivos comprimidos y paquetes
    ("zip", ZIP),
    ("rar", "application/vnd.rar"),
    ("7z", "application/x-7z-compressed"),
    ("apk", "application/vnd.android.package-archive"),
];

/// Las extensiones con dos contenidos posibles: un `.pindesk` es el ZIP de un
/// proyecto o el JSON de un lienzo.
const DE_DOS_CARAS: &[&str] = &["pindesk", "pixpin"];

/// Las extensiones que son lo mismo con otro nombre: no se le pega una a
/// quien ya lleva la otra.
const EQUIVALENTES: &[(&str, &str)] = &[
    ("jpg", "jpg"),
    ("jpeg", "jpg"),
    ("htm", "html"),
    ("html", "html"),
    ("tif", "tif"),
    ("tiff", "tif"),
    ("md", "md"),
    ("markdown", "md"),
    ("step", "step"),
    ("stp", "step"),
    ("heic", "heic"),
    ("heif", "heic"),
];

fn equivalente(ext: &str) -> Option<&'static str> {
    EQUIVALENTES
        .iter()
        .find(|(e, _)| *e == ext)
        .map(|(_, c)| *c)
}

/// Si `a` y `b` son la misma extension o equivalentes (`jpeg` y `jpg`).
fn misma_extension(a: &str, b: &str) -> bool {
    a == b || equivalente(a).is_some_and(|c| Some(c) == equivalente(b))
}

/// La extension de `nombre`, en minuscula y sin punto; vacia si no tiene.
/// Mira solo el final de la ruta.
pub fn extension(nombre: &str) -> String {
    let final_ = nombre.rsplit(['/', '\\']).next().unwrap_or("");
    match final_.rsplit_once('.') {
        Some((_, e)) => e.trim().to_lowercase(),
        None => String::new(),
    }
}

/// El MIME de la tabla para `nombre`, o `None` si su extension no esta.
pub fn de(nombre: &str) -> Option<&'static str> {
    let ext = extension(nombre);
    TABLA.iter().find(|(e, _)| *e == ext).map(|(_, m)| *m)
}

/// Si `mime` no dice nada: vacio, `*/*`, [`GENERICO`] o con comodin.
pub fn es_generico(mime: Option<&str>) -> bool {
    let m = mime
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_lowercase();
    m.is_empty() || m == GENERICO || m.contains('*') || !m.contains('/')
}

/// **El tipo con que sale `nombre`**, dado el que propone quien lo hizo
/// (`dado`). Manda la tabla (y quita el `image/vnd.dwg` que WhatsApp
/// descarta). En los de dos caras (`.pindesk`), lo que diga quien lo hizo si
/// no es generico. Sin extension en la tabla, el dado si dice algo; si no,
/// [`GENERICO`]. Nunca devuelve un comodin.
pub fn para_archivo(nombre: &str, dado: Option<&str>) -> String {
    let ext = extension(nombre);
    let limpio = dado
        .map(|d| d.split(';').next().unwrap_or("").trim().to_lowercase())
        .filter(|d| !es_generico(Some(d)));
    if DE_DOS_CARAS.contains(&ext.as_str())
        && let Some(l) = limpio
    {
        return l;
    }
    de(nombre)
        .map(str::to_string)
        .or(limpio)
        .unwrap_or_else(|| GENERICO.to_string())
}

/// [`para_archivo`] sin tipo propuesto: el de la tabla o [`GENERICO`].
pub fn de_o_generico(nombre: &str) -> &'static str {
    de(nombre).unwrap_or(GENERICO)
}

/// El tipo de un `.pindesk` por sus primeros bytes: el ZIP del proyecto
/// (`PK`) o el JSON del lienzo. `None` si no es de dos caras o no hay bytes.
pub fn por_contenido(nombre: &str, cabeza: &[u8]) -> Option<&'static str> {
    if !DE_DOS_CARAS.contains(&extension(nombre).as_str()) || cabeza.is_empty() {
        return None;
    }
    Some(if cabeza.starts_with(b"PK") {
        ZIP
    } else {
        LIENZO
    })
}

/// La extension que corresponde a `mime`, la primera de la tabla; `None` si
/// no esta.
pub fn extension_de(mime: &str) -> Option<&'static str> {
    if es_generico(Some(mime)) {
        return None;
    }
    let m = mime.split(';').next().unwrap_or("").trim().to_lowercase();
    TABLA.iter().find(|(_, t)| *t == m).map(|(e, _)| *e)
}

/// **`nombre` con su extension**: si ya acaba en `extension` (o en una
/// equivalente, sin importar mayusculas), tal cual; si no, se le pone. Asi un
/// mensaje que se llama «Planta baja» y cuyo archivo es `..._planta.dwg` sale
/// como `Planta baja.dwg`, y uno que ya se llama `Planta.dwg` no acaba en
/// `Planta.dwg.dwg`. Quita lo que no puede ir en un nombre de archivo.
pub fn con_extension(nombre: &str, extension: Option<&str>) -> String {
    let sano: String = nombre
        .chars()
        .map(|c| {
            if matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|')
                || (c as u32) < 0x20
            {
                '_'
            } else {
                c
            }
        })
        .collect();
    let sano = sano.trim().trim_end_matches('.');
    let sano = if sano.trim().is_empty() {
        "archivo"
    } else {
        sano
    };
    let ext = extension
        .map(|e| e.trim().trim_start_matches('.').to_lowercase())
        .unwrap_or_default();
    let actual = self::extension(sano);
    if ext.is_empty() || misma_extension(&actual, &ext) {
        return sano.to_string();
    }
    format!("{sano}.{ext}")
}

/// **El nombre con que sale un archivo tal cual** (Android 0.255,
/// `ExportarVisor.nombreTalCual`): el que ve el usuario (`nombre`, el de su
/// mensaje), sin lo que no puede ir en un nombre, **con la extension del
/// archivo** (`archivo`, su nombre en el disco) si no la trae: un mensaje
/// «Planta baja» cuyo archivo es un `.dwg` salia como `Planta baja`, sin
/// extension, y WhatsApp lo descartaba. Sin cortarle la extension al
/// acortarlo a 80 letras. Con `nombre` vacio, el del archivo.
pub fn nombre_tal_cual(nombre: &str, archivo: &str) -> String {
    let disco = archivo.rsplit(['/', '\\']).next().unwrap_or(archivo);
    let mut ext = extension(disco);
    if ext.is_empty() || ext == "bin" {
        let suya = extension(nombre);
        if !suya.is_empty() {
            ext = suya;
        }
    }
    let limpio: String = nombre
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, ' ' | '(' | ')' | '.' | '_' | '-') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let limpio = limpio.trim();
    let limpio = if limpio.is_empty() { disco } else { limpio };
    let con = con_extension(limpio, (!ext.is_empty()).then_some(ext.as_str()));
    if con.chars().count() <= 80 {
        return con;
    }
    let sufijo = if ext.is_empty() {
        String::new()
    } else {
        format!(".{ext}")
    };
    let cuerpo: String = con
        .chars()
        .take(con.chars().count() - sufijo.chars().count())
        .take(80 - sufijo.chars().count())
        .collect();
    format!("{}{sufijo}", cuerpo.trim_end())
}

/// **El tipo de varios a la vez**: el mismo si coinciden; si no, su familia
/// (`image/*`), o `*/*`.
pub fn comun(mimes: &[&str]) -> String {
    let mut distintos: Vec<String> = Vec::new();
    for m in mimes {
        let m = m.to_lowercase();
        if !distintos.contains(&m) {
            distintos.push(m);
        }
    }
    if let [uno] = distintos.as_slice() {
        return uno.clone();
    }
    let mut familias: Vec<&str> = distintos
        .iter()
        .map(|m| m.split('/').next().unwrap_or(""))
        .collect();
    familias.dedup();
    match familias.as_slice() {
        [f] => format!("{f}/*"),
        _ => "*/*".to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `TiposMimeTest` de Android.
    use super::*;

    /// Todos los formatos que maneja la app tienen un tipo de verdad, ni
    /// generico ni comodin.
    #[test]
    fn cada_formato_de_la_app_tiene_su_tipo() {
        let todos = [
            "dwg",
            "dxf",
            "pdf",
            "png",
            "jpg",
            "jpeg",
            "webp",
            "gif",
            "heic",
            "svg",
            "mp4",
            "mov",
            "webm",
            "mkv",
            "3gp",
            "m4a",
            "mp3",
            "ogg",
            "opus",
            "wav",
            "flac",
            "aac",
            "amr",
            "doc",
            "docx",
            "xls",
            "xlsx",
            "ppt",
            "pptx",
            "odt",
            "ods",
            "mpp",
            "xer",
            "bc3",
            "ifc",
            "rvt",
            "rfa",
            "obj",
            "stl",
            "step",
            "pindesk",
            "pixpin",
            "excalidraw",
            "txt",
            "md",
            "markdown",
            "csv",
            "tsv",
            "json",
            "epub",
            "html",
            "htm",
            "zip",
            "srt",
            "vtt",
            "log",
        ];
        let sin: Vec<&str> = todos
            .iter()
            .copied()
            .filter(|e| de(&format!("archivo.{e}")).is_none_or(|m| es_generico(Some(m))))
            .collect();
        assert!(sin.is_empty(), "sin tipo: {sin:?}");
    }

    /// **Un plano nunca es una imagen**.
    #[test]
    fn un_dwg_sale_como_documento_y_no_como_imagen() {
        assert_eq!(para_archivo("Planta baja.DWG", None), "application/acad");
        assert_eq!(
            para_archivo("Planta baja.dwg", Some("image/vnd.dwg")),
            "application/acad"
        );
        assert_eq!(
            para_archivo("Planta baja.dwg", Some("*/*")),
            "application/acad"
        );
        assert_eq!(
            para_archivo("corte.dxf", Some("image/vnd.dxf")),
            "application/dxf"
        );
        for ext in [
            "dwg", "dxf", "dwf", "ifc", "rvt", "obj", "stl", "mpp", "xer", "bc3",
        ] {
            assert!(
                !para_archivo(&format!("a.{ext}"), None).starts_with("image/"),
                "{ext}"
            );
        }
    }

    #[test]
    fn genericos_y_comodines_no_son_un_tipo() {
        for m in [
            None,
            Some(""),
            Some("*/*"),
            Some(GENERICO),
            Some("image/*"),
            Some("rara"),
        ] {
            assert!(es_generico(m), "{m:?}");
        }
        assert!(!es_generico(Some("application/pdf")));
        assert_eq!(para_archivo("sin-extension", Some("*/*")), GENERICO);
        assert_eq!(
            para_archivo("raro.cosa", Some("application/x-cosa")),
            "application/x-cosa"
        );
        assert_eq!(de_o_generico("raro.cosa"), GENERICO);
    }

    /// Un `.pindesk` puede ser el ZIP del proyecto o el JSON del lienzo.
    #[test]
    fn un_pindesk_es_zip_o_lienzo() {
        assert_eq!(para_archivo("Obra.pindesk", None), ZIP);
        assert_eq!(para_archivo("Croquis.pindesk", Some(LIENZO)), LIENZO);
        assert_eq!(por_contenido("a.pindesk", b"PK\x03\x04"), Some(ZIP));
        assert_eq!(por_contenido("a.pindesk", b"{\"type\""), Some(LIENZO));
        assert_eq!(por_contenido("a.pdf", b"%PDF"), None);
        assert_eq!(por_contenido("a.pindesk", b""), None);
    }

    #[test]
    fn el_nombre_lleva_su_extension_una_sola_vez() {
        assert_eq!(con_extension("Planta baja", Some("dwg")), "Planta baja.dwg");
        assert_eq!(
            con_extension("Planta baja.DWG", Some("dwg")),
            "Planta baja.DWG"
        );
        assert_eq!(
            con_extension("Cronograma.mpp", Some("mpp")),
            "Cronograma.mpp"
        );
        assert_eq!(con_extension("foto.jpeg", Some("jpg")), "foto.jpeg");
        assert_eq!(con_extension("Plano v1.2", Some("pdf")), "Plano v1.2.pdf");
        assert_eq!(con_extension("a/b", Some("md")), "a_b.md");
        assert_eq!(con_extension("  ", Some("txt")), "archivo.txt");
        assert_eq!(con_extension("cosa", None), "cosa");
        assert_eq!(con_extension("nota.", Some(".MD")), "nota.md");
    }

    #[test]
    fn la_extension_mira_solo_el_final() {
        assert_eq!(extension(r"C:\obra.v2\Planta"), "");
        assert_eq!(extension("carpeta/Planta.DWG"), "dwg");
        assert_eq!(extension("sin"), "");
        assert_eq!(extension_de("application/acad"), Some("dwg"));
        assert_eq!(extension_de("image/jpeg; q=1"), Some("jpg"));
        assert_eq!(extension_de("*/*"), None);
    }

    #[test]
    fn el_original_sale_con_el_nombre_que_ve_el_usuario_y_su_extension() {
        assert_eq!(
            nombre_tal_cual("Planta baja", "1700000_planta.dwg"),
            "Planta baja.dwg"
        );
        assert_eq!(nombre_tal_cual("Planta.dwg", "x/Planta.dwg"), "Planta.dwg");
        assert_eq!(nombre_tal_cual("Cronograma.mpp", "a.mpp"), "Cronograma.mpp");
        // Del movil, guardado como .bin: la del nombre.
        assert_eq!(nombre_tal_cual("informe.pdf", "123_abc.bin"), "informe.pdf");
        assert_eq!(nombre_tal_cual("a:b?", "c.png"), "a_b_.png");
        assert_eq!(
            nombre_tal_cual("  ", r"C:\chat\archivos\foto.jpg"),
            "foto.jpg"
        );
        let largo = "x".repeat(200);
        let n = nombre_tal_cual(&largo, "p.dwg");
        assert!(n.ends_with(".dwg") && n.chars().count() == 80, "{n}");
    }

    #[test]
    fn el_tipo_de_varios() {
        assert_eq!(comun(&["image/png", "image/png"]), "image/png");
        assert_eq!(comun(&["image/png", "image/jpeg"]), "image/*");
        assert_eq!(comun(&["image/png", "application/acad"]), "*/*");
    }
}
