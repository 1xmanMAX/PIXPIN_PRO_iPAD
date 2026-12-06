//! **Un color por tipo de archivo** (`motor/ColorDeExtension.kt` del movil,
//! v0.98.4, 30-sep-2026, pedido por el usuario con una captura de Telegram:
//! «rojo para todo PDF, azul para docx y similares, amarillo para dwg y
//! similares»).
//!
//! Telegram solo tiene cuatro colores y reparte el resto por la primera
//! letra. Aqui, como en el movil, cada **familia** tiene el suyo, para que de
//! un vistazo se sepa que es: los parecidos (docx, doc, odt...) comparten
//! color. Lo que no esta en la tabla sale siempre del mismo color, sacado de
//! su extension con la MISMA cuenta que el movil (la suma de sus letras), asi
//! que un `.xyz` es del mismo color en los dos aparatos.
//!
//! La tabla esta copiada tal cual (la de Android `12bcdae6`, 29-nov-2026:
//! cada familia de un color que no se confunde con otro): cambiar aqui un
//! color o una extension haria que el mismo archivo se viera distinto en el
//! PC y en el telefono.

use std::borrow::Cow;

/// Una familia de archivos: su nombre, su color (`0xRRGGBB`) y si la
/// extension escrita encima va en oscuro (sobre el amarillo, el blanco no se
/// lee).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Familia {
    pub nombre: Cow<'static, str>,
    pub color: u32,
    pub texto_oscuro: bool,
}

const fn familia(nombre: &'static str, color: u32, texto_oscuro: bool) -> Familia {
    Familia {
        nombre: Cow::Borrowed(nombre),
        color,
        texto_oscuro,
    }
}

/// **La tinta de la extension sobre los colores claros** (Android
/// `12bcdae6`, 29-nov-2026): el amarillo de los planos, el rosa del audio...
/// 10,2 a 1 sobre el amarillo.
pub const TINTA_OSCURA: u32 = 0x2B2100;

// **Cada familia, de un color que no se confunde con otro** (Android
// `12bcdae6`, 29-nov-2026; el usuario, con la captura de un `.edb` de ETABS
// del mismo verde que los `.CSV`: «los formatos diferentes que tengan colores
// diferentes, que se distingan al visualizarlos»). Antes, la hoja de calculo,
// la estructura y las aplicaciones eran tres verdes casi iguales (CIEDE2000
// entre 2 y 5), Word y Web dos azules, video y PinDesk dos violetas, modelo
// y codigo dos turquesas. Ahora **todo par de familias esta a 20 o mas** en
// CIEDE2000 (y a 25 o mas en CIE76; lo vigilan las pruebas). Se quedan los
// tonos que el usuario ya conoce (PDF rojo, Word azul, hoja verde,
// presentacion naranja, plano amarillo) y los demas se reparten por el resto
// del circulo y por la claridad: cinco familias van claras con la extension
// en [`TINTA_OSCURA`], las otras hondas con la extension en blanco, todas a
// 4,5 a 1 o mas.

pub const PDF: Familia = familia("PDF", 0xD8303C, false);
pub const WORD: Familia = familia("Documento", 0x0072E4, false);
pub const HOJA: Familia = familia("Hoja de calculo", 0x0E7F2E, false);
pub const PRESENTACION: Familia = familia("Presentacion", 0xBA5A00, false);
pub const PLANO: Familia = familia("Plano", 0xFFC800, true);
pub const MODELO: Familia = familia("Modelo 3D", 0x007E8A, false);
/// Los modelos de calculo de estructuras (Android 0.240): SAP2000, ETABS,
/// SAFE, CSiBridge, STAAD.Pro, Robot. Rojo oxido, lejos del verde de las
/// hojas.
pub const ESTRUCTURA: Familia = familia("Estructura", 0x7A1C04, false);
pub const IMAGEN: Familia = familia("Imagen", 0xD2308A, false);
pub const AUDIO: Familia = familia("Audio", 0xFFA3DA, true);
pub const VIDEO: Familia = familia("Video", 0x7E063C, false);
pub const COMPRIMIDO: Familia = familia("Comprimido", 0x6B5A3C, false);
pub const CODIGO: Familia = familia("Codigo y web", 0xFFB27A, true);
pub const TEXTO: Familia = familia("Texto", 0x76727C, false);
pub const LIBRO: Familia = familia("Libro", 0x4E2A72, false);
pub const APLICACION: Familia = familia("Aplicacion", 0x3DDC84, true);
pub const PINDESK: Familia = familia("PixPin", 0x9050D8, false);
/// **Las paginas del navegador del agente** (Android `20a56a08`,
/// 14-nov-2026): la pastilla «WEB» con su color propio.
pub const WEB: Familia = familia("Web", 0x90D8FF, true);

/// Todas las familias de la tabla, para las pruebas y para quien quiera
/// ensenar la leyenda.
pub const FAMILIAS: [&Familia; 17] = [
    &PDF,
    &WORD,
    &HOJA,
    &PRESENTACION,
    &PLANO,
    &MODELO,
    &ESTRUCTURA,
    &IMAGEN,
    &AUDIO,
    &VIDEO,
    &COMPRIMIDO,
    &CODIGO,
    &TEXTO,
    &LIBRO,
    &APLICACION,
    &PINDESK,
    &WEB,
];

/// Lo que no tiene extension: un gris claro, lejos del gris del texto,
/// «Archivo» (no lleva rotulo; si lo lleva, en oscuro).
pub const SIN_EXTENSION: Familia = familia("Archivo", 0xB4B4AE, true);

/// La tabla del movil (`porExtension`), familia por familia.
const TABLA: &[(&Familia, &[&str])] = &[
    (&PDF, &["pdf"]),
    (
        &WORD,
        &[
            "doc", "docx", "docm", "dot", "dotx", "dotm", "odt", "fodt", "rtf", "pages", "wps",
            "wpd",
        ],
    ),
    (
        &HOJA,
        &[
            "xls", "xlsx", "xlsm", "xlsb", "xlt", "xltx", "xltm", "csv", "tsv", "ods", "fods",
            "numbers",
        ],
    ),
    (
        &PRESENTACION,
        &[
            "ppt", "pptx", "pptm", "pps", "ppsx", "pot", "potx", "odp", "key",
        ],
    ),
    (
        &PLANO,
        &[
            "dwg", "dxf", "dwf", "dwfx", "dgn", "dwt", "dws", "plt", "rvt", "rfa", "rte", "ifc",
            "nwd", "nwc", "pln",
        ],
    ),
    (
        &ESTRUCTURA,
        &[
            "s2k", "$2k", "e2k", "$et", "f2k", "$sf", "b2k", "$br", "std", "sdb", "edb", "fdb",
            "bdb", "sbk", "ebk", "fbk", "bbk", "rtd", "c3e", "cyp", "db1",
        ],
    ),
    (
        &MODELO,
        &[
            "obj", "stl", "fbx", "3ds", "blend", "skp", "gltf", "glb", "dae", "ply", "step", "stp",
            "iges", "igs", "3dm", "usdz", "3mf",
        ],
    ),
    (
        &IMAGEN,
        &[
            "jpg", "jpeg", "jfif", "png", "webp", "gif", "heic", "heif", "bmp", "tif", "tiff",
            "svg", "psd", "ai", "eps", "raw", "dng", "cr2", "nef", "arw", "avif", "ico",
        ],
    ),
    (
        &AUDIO,
        &[
            "mp3", "m4a", "aac", "wav", "ogg", "oga", "opus", "flac", "amr", "wma", "aif", "aiff",
            "mid", "midi",
        ],
    ),
    (
        &VIDEO,
        &[
            "mp4", "mov", "avi", "mkv", "webm", "3gp", "m4v", "wmv", "flv", "mpg", "mpeg", "mts",
            "m2ts", "ogv",
        ],
    ),
    (
        &COMPRIMIDO,
        &[
            "zip", "rar", "7z", "tar", "gz", "tgz", "bz2", "xz", "zst", "lz", "cab", "iso",
        ],
    ),
    (
        &CODIGO,
        &[
            "html", "htm", "css", "scss", "js", "mjs", "jsx", "ts", "tsx", "json", "xml", "kt",
            "kts", "java", "py", "c", "h", "cpp", "hpp", "cs", "rs", "go", "swift", "dart", "php",
            "rb", "lua", "r", "sh", "bat", "ps1", "sql", "yml", "yaml", "toml", "gradle", "tex",
            "m", "ipynb",
        ],
    ),
    (
        &TEXTO,
        &[
            "txt", "md", "markdown", "log", "ini", "cfg", "conf", "srt", "vtt",
        ],
    ),
    (
        &LIBRO,
        &["epub", "mobi", "azw", "azw3", "fb2", "djvu", "cbz", "cbr"],
    ),
    (
        &APLICACION,
        &[
            "apk", "aab", "xapk", "apks", "apkm", "exe", "msi", "msix", "dmg", "pkg", "deb", "rpm",
            "appimage", "ipa", "jar",
        ],
    ),
    (&PINDESK, &["pindesk", "pixpin", "excalidraw"]),
    (&WEB, &["web", "mhtml", "mht", "webarchive"]),
];

/// Para lo que no esta en la tabla: cinco colores **elegidos lejos de todas
/// las familias** (a 15 o mas en CIEDE2000; antes habia un amarillo como el
/// de los planos y un azul como el de los libros), todos claros, con la
/// extension en [`TINTA_OSCURA`]. `RESTO` del movil, en su orden: el orden
/// es parte de la cuenta.
pub const RESTO: [u32; 5] = [0x9C9C6C, 0x9C9CD8, 0x00C0BA, 0xC68A84, 0xC6DE60];

/// La luminancia relativa de un `0xRRGGBB` (WCAG 2).
pub fn luminancia(color: u32) -> f64 {
    let canal = |d: u32| {
        let x = ((color >> d) & 0xFF) as f64 / 255.0;
        if x <= 0.04045 {
            x / 12.92
        } else {
            ((x + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * canal(16) + 0.7152 * canal(8) + 0.0722 * canal(0)
}

/// El contraste WCAG entre dos `0xRRGGBB`, de 1 a 21.
pub fn contraste(a: u32, b: u32) -> f64 {
    let (la, lb) = (luminancia(a), luminancia(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// Si sobre `color` la extension va en [`TINTA_OSCURA`]: cuando el blanco
/// no llega a 4,5 a 1 (`oscuroSobre` del movil).
pub fn oscuro_sobre(color: u32) -> bool {
    1.05 / (luminancia(color) + 0.05) < 4.5
}

/// La tinta de la extension sobre una familia: [`TINTA_OSCURA`] o blanco.
pub fn tinta(texto_oscuro: bool) -> u32 {
    if texto_oscuro { TINTA_OSCURA } else { 0xFFFFFF }
}

/// La extension de `nombre`, en minusculas, o `None` si no tiene.
///
/// Lo de despues del ultimo punto del ultimo tramo de la ruta, como el movil
/// (`substringAfterLast('/')` y luego `'.'`); aqui tambien se corta por `\`,
/// que es la barra de las rutas de Windows y en el movil no aparece. Mas de
/// diez letras no es una extension, es un nombre con un punto en medio.
pub fn extension(nombre: &str) -> Option<String> {
    let tramo = nombre.rsplit(['/', '\\']).next().unwrap_or(nombre);
    let (_, ext) = tramo.rsplit_once('.')?;
    let ext = ext.to_lowercase();
    // `length <= 10` de Kotlin cuenta unidades UTF-16.
    (!ext.trim().is_empty() && ext.encode_utf16().count() <= 10).then_some(ext)
}

/// La familia de `nombre`: la de su extension, o una hecha a su medida si no
/// esta en la tabla.
pub fn de(nombre: &str) -> Familia {
    let Some(ext) = extension(nombre) else {
        return SIN_EXTENSION;
    };
    if let Some((f, _)) = TABLA.iter().find(|(_, exts)| exts.contains(&ext.as_str())) {
        return (*f).clone();
    }
    // Siempre el mismo para la misma extension: la suma de sus letras
    // (`sumOf { it.code }`, unidades UTF-16), igual que el movil.
    let suma: u64 = ext.encode_utf16().map(u64::from).sum();
    let color = RESTO[(suma % RESTO.len() as u64) as usize];
    Familia {
        nombre: Cow::Owned(ext.to_uppercase()),
        color,
        texto_oscuro: oscuro_sobre(color),
    }
}

/// Lo que se escribe en el icono: la extension en minusculas, como Telegram,
/// cortada a 4 letras. Vacio si no tiene.
pub fn rotulo(nombre: &str) -> String {
    extension(nombre)
        .map(|e| e.chars().take(4).collect())
        .unwrap_or_default()
}

/// El color de la familia en `(r, g, b)` de 0 a 1, para pintar.
pub fn rgb(f: &Familia) -> (f32, f32, f32) {
    let c = |d: u32| ((f.color >> d) & 0xFF) as f32 / 255.0;
    (c(16), c(8), c(0))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// sRGB (D65) a CIELAB.
    fn lab(c: u32) -> [f64; 3] {
        let lineal = |d: u32| {
            let x = ((c >> d) & 0xFF) as f64 / 255.0;
            if x <= 0.04045 {
                x / 12.92
            } else {
                ((x + 0.055) / 1.055).powf(2.4)
            }
        };
        let (r, g, b) = (lineal(16), lineal(8), lineal(0));
        let x = (0.4124 * r + 0.3576 * g + 0.1805 * b) / 0.95047;
        let y = 0.2126 * r + 0.7152 * g + 0.0722 * b;
        let z = (0.0193 * r + 0.1192 * g + 0.9505 * b) / 1.08883;
        let f = |t: f64| {
            if t > 216.0 / 24389.0 {
                t.cbrt()
            } else {
                (24389.0 / 27.0 * t + 16.0) / 116.0
            }
        };
        let (fx, fy, fz) = (f(x), f(y), f(z));
        [116.0 * fy - 16.0, 500.0 * (fx - fy), 200.0 * (fy - fz)]
    }

    /// CIE76: la distancia en Lab sin corregir.
    fn de76(a: u32, b: u32) -> f64 {
        let (x, y) = (lab(a), lab(b));
        ((x[0] - y[0]).powi(2) + (x[1] - y[1]).powi(2) + (x[2] - y[2]).powi(2)).sqrt()
    }

    /// CIEDE2000 (Sharma, Wu y Dalal, 2005), con kL = kC = kH = 1, como
    /// `ColorDeExtensionTest.de00` del movil.
    fn de00(c1: u32, c2: u32) -> f64 {
        let [l1, a1, b1] = lab(c1);
        let [l2, a2, b2] = lab(c2);
        let p7 = |c: f64| (c.powi(7) / (c.powi(7) + 25f64.powi(7))).sqrt();
        let cm = (a1.hypot(b1) + a2.hypot(b2)) / 2.0;
        let g = 0.5 * (1.0 - p7(cm));
        let (a1p, a2p) = ((1.0 + g) * a1, (1.0 + g) * a2);
        let (c1p, c2p) = (a1p.hypot(b1), a2p.hypot(b2));
        let angulo = |c: f64, b: f64, a: f64| {
            if c == 0.0 {
                0.0
            } else {
                (b.atan2(a).to_degrees() + 360.0) % 360.0
            }
        };
        let (h1p, h2p) = (angulo(c1p, b1, a1p), angulo(c2p, b2, a2p));
        let (dl, dc) = (l2 - l1, c2p - c1p);
        let mut dh = h2p - h1p;
        if c1p * c2p == 0.0 {
            dh = 0.0
        } else if dh > 180.0 {
            dh -= 360.0
        } else if dh < -180.0 {
            dh += 360.0
        }
        let dhh = 2.0 * (c1p * c2p).sqrt() * (dh / 2.0).to_radians().sin();
        let (lm, cpm) = ((l1 + l2) / 2.0, (c1p + c2p) / 2.0);
        let hm = if c1p * c2p == 0.0 {
            h1p + h2p
        } else if (h1p - h2p).abs() <= 180.0 {
            (h1p + h2p) / 2.0
        } else if h1p + h2p < 360.0 {
            (h1p + h2p + 360.0) / 2.0
        } else {
            (h1p + h2p - 360.0) / 2.0
        };
        let cos = |g: f64| g.to_radians().cos();
        let t = 1.0 - 0.17 * cos(hm - 30.0) + 0.24 * cos(2.0 * hm) + 0.32 * cos(3.0 * hm + 6.0)
            - 0.20 * cos(4.0 * hm - 63.0);
        let dth = 30.0 * (-((hm - 275.0) / 25.0).powi(2)).exp();
        let rc = 2.0 * p7(cpm);
        let sl = 1.0 + 0.015 * (lm - 50.0).powi(2) / (20.0 + (lm - 50.0).powi(2)).sqrt();
        let sc = 1.0 + 0.045 * cpm;
        let sh = 1.0 + 0.015 * cpm * t;
        let rt = -(2.0 * dth).to_radians().sin() * rc;
        ((dl / sl).powi(2) + (dc / sc).powi(2) + (dhh / sh).powi(2) + rt * (dc / sc) * (dhh / sh))
            .sqrt()
    }

    /// Entre dos familias (CIEDE2000) y en CIE76, como en el movil.
    const UMBRAL: f64 = 20.0;
    const UMBRAL_76: f64 = 25.0;
    /// Lo que no esta en la tabla, frente a cualquier familia.
    const UMBRAL_RESTO: f64 = 15.0;

    #[test]
    fn la_cuenta_de_ciede2000_cuadra() {
        assert!(de00(0x268442, 0x268442).abs() < 1e-9);
        assert!((de00(0x000000, 0xFFFFFF) - 100.0).abs() < 0.01);
        // Simetrica.
        assert!((de00(0xD04146, 0x2B71E1) - de00(0x2B71E1, 0xD04146)).abs() < 1e-6);
    }

    #[test]
    // Las constantes de la tabla tambien se comprueban: es lo que se prueba.
    #[allow(clippy::assertions_on_constants)]
    fn cada_familia_tiene_su_color_como_en_el_movil() {
        assert_eq!(de("Tesis final.PDF"), PDF);
        assert_eq!(de("informe.docx"), WORD);
        assert_eq!(de("viejo.doc"), WORD);
        assert_eq!(de("Planta baja.dwg"), PLANO);
        assert_eq!(de("corte.dxf"), PLANO);
        assert_eq!(de("cuentas.xlsx"), HOJA);
        assert_eq!(de("datos.CSV"), HOJA);
        assert_eq!(de("charla.pptx"), PRESENTACION);
        assert_eq!(de("Edificio B.edb"), ESTRUCTURA);
        assert_eq!(de("pizarra.excalidraw"), PINDESK);
        // «markdown» tambien, como en el movil (`poner(TEXTO, ..., "markdown", ...)`).
        assert_eq!(de("LEEME.markdown"), TEXTO);
        assert_eq!(de("/storage/Download/PixPin-0.98.4.apk"), APLICACION);
        // Las extensiones nuevas de la tabla.
        assert_eq!(de("plantilla.xltx"), HOJA);
        assert_eq!(de("pieza.3mf"), MODELO);
        assert_eq!(de("Cargo.toml"), CODIGO);
        assert_eq!(de("pagina.mhtml"), WEB);
        assert_eq!(PDF.color, 0xD8303C);
        assert!(PLANO.texto_oscuro, "sobre el amarillo el texto va oscuro");
        assert!(!PDF.texto_oscuro);
    }

    /// Lo que pidio el usuario el 29-nov-2026 con la captura del `.edb`
    /// verde como los `.CSV`.
    #[test]
    fn un_edb_no_sale_del_color_de_las_hojas_de_calculo() {
        let (edb, csv) = (de("modelo.edb").color, de("tabla.csv").color);
        assert!(de00(edb, csv) >= UMBRAL, "{:.1}", de00(edb, csv));
        // Y los parecidos, del mismo: xls, xlsx y csv.
        assert_eq!(de("a.xls").color, csv);
        assert_eq!(de("a.xlsx").color, csv);
    }

    #[test]
    fn la_extension_se_lee_sobre_el_color_de_cada_familia() {
        for f in FAMILIAS.iter().copied().chain([&SIN_EXTENSION]) {
            let k = contraste(f.color, tinta(f.texto_oscuro));
            assert!(k >= 4.5, "{}: #{:06X} da {k:.2} a 1", f.nombre, f.color);
            // La tinta es la que toca: oscura solo donde el blanco no llega.
            assert_eq!(f.texto_oscuro, oscuro_sobre(f.color), "{}", f.nombre);
        }
        for c in RESTO {
            let k = contraste(c, tinta(oscuro_sobre(c)));
            assert!(k >= 4.5, "resto #{c:06X}: {k:.2} a 1");
        }
    }

    #[test]
    fn cada_par_de_familias_se_distingue() {
        let mut nombres: Vec<&str> = FAMILIAS.iter().map(|f| f.nombre.as_ref()).collect();
        nombres.sort_unstable();
        nombres.dedup();
        assert_eq!(nombres.len(), FAMILIAS.len(), "cada familia una vez");
        let mut malos = Vec::new();
        for (i, a) in FAMILIAS.iter().enumerate() {
            for b in &FAMILIAS[i + 1..] {
                let d = de00(a.color, b.color);
                if d < UMBRAL || de76(a.color, b.color) < UMBRAL_76 {
                    malos.push(format!("{} / {}: {d:.1}", a.nombre, b.nombre));
                }
            }
        }
        assert!(malos.is_empty(), "demasiado parecidas: {malos:?}");
        // Caso negativo: la paleta de antes no pasaba (hoja y estructura,
        // el mismo verde).
        assert!(de00(0x2E9E4F, 0x2F9E44) < UMBRAL);
    }

    #[test]
    fn lo_que_no_esta_en_la_tabla_no_se_confunde_con_ninguna_familia() {
        for c in RESTO.into_iter().chain([SIN_EXTENSION.color]) {
            for f in FAMILIAS {
                let d = de00(c, f.color);
                assert!(d >= UMBRAL_RESTO, "#{c:06X} a {d:.1} de {}", f.nombre);
            }
        }
        for ext in [
            "xyz", "abc", "qwe", "kml", "ttf", "eml", "ics", "vcf", "gpx", "bak", "dat", "tmp",
        ] {
            assert!(RESTO.contains(&de(&format!("a.{ext}")).color), "{ext}");
        }
    }

    #[test]
    fn los_modelos_de_calculo_son_de_la_familia_estructura() {
        // `ModelosEstructuralesTest` de Android: su color en el chat.
        assert_eq!(de("edificio.e2k"), ESTRUCTURA);
        assert_eq!(de("copia.$2k"), ESTRUCTURA);
        assert_eq!(de("losa.$sf"), ESTRUCTURA);
        assert_eq!(de("MODELO.SDB").nombre, "Estructura");
        assert_eq!(ESTRUCTURA.color, 0x7A1C04);
        // Caso negativo: un IFC sigue siendo de los planos.
        assert_eq!(de("casa.ifc"), PLANO);
    }

    #[test]
    fn la_pastilla_web_del_navegador_lleva_su_color() {
        assert_eq!(de("iberia.com.web"), WEB);
        assert_eq!(WEB.color, 0x90D8FF);
        assert_eq!(rotulo("pagina.web"), "web");
        // Caso negativo: no es el azul de los documentos.
        assert_ne!(WEB.color, WORD.color);
    }

    #[test]
    fn una_ruta_de_windows_mira_solo_el_nombre_del_fichero() {
        assert_eq!(de(r"C:\Users\Max\Planos\nave.rvt"), PLANO);
        // Caso negativo: un punto en una carpeta no es la extension.
        assert_eq!(de(r"C:\obra.v2\LEEME"), SIN_EXTENSION);
    }

    #[test]
    fn lo_que_no_esta_en_la_tabla_sale_siempre_igual_y_con_la_cuenta_del_movil() {
        let una = de("a.xyz");
        assert_eq!(una.color, de("otro nombre.XYZ").color);
        assert_eq!(una.nombre, "XYZ");
        // x+y+z = 120+121+122 = 363; 363 % 5 = 3 -> 0xC68A84.
        assert_eq!(una.color, 0xC68A84);
        assert!(una.texto_oscuro, "todos los del resto son claros");
        // «abc»: 97+98+99 = 294; 294 % 5 = 4 -> 0xC6DE60.
        assert_eq!(de("a.abc").color, 0xC6DE60);
    }

    #[test]
    fn sin_extension_es_un_archivo_gris_sin_rotulo() {
        assert_eq!(de("sin extension").nombre, "Archivo");
        assert_eq!(de("sin extension").color, 0xB4B4AE);
        assert_eq!(de("acaba en punto."), SIN_EXTENSION);
        assert_eq!(de(""), SIN_EXTENSION);
        // Mas de diez letras despues del punto no es una extension.
        assert_eq!(de("nota.esto-no-es-extension"), SIN_EXTENSION);
        assert_eq!(rotulo("LEEME"), "");
    }

    #[test]
    fn el_rotulo_es_la_extension_corta_en_minusculas() {
        assert_eq!(rotulo("a.PDF"), "pdf");
        assert_eq!(rotulo("a.xlsx"), "xlsx");
        assert_eq!(rotulo("proyecto.pixpin"), "pixp");
        assert_eq!(rotulo("proyecto.pindesk"), "pind");
        assert_eq!(rotulo("dibujo.excalidraw"), "exca");
        assert_eq!(de("a.pixpin"), de("a.pindesk"));
    }

    #[test]
    fn el_color_se_pasa_a_rgb_sin_perder_nada() {
        let (r, g, b) = rgb(&PDF);
        assert_eq!(
            (
                (r * 255.0).round(),
                (g * 255.0).round(),
                (b * 255.0).round()
            ),
            (216.0, 48.0, 60.0)
        );
    }
}
