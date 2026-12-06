//! **El logo del tipo de un archivo** (15-nov-2026, el usuario: «los logos
//! de todos los archivos tienen que ser el de su extension, como el de Revit
//! el .rvt, no un plano que lleva dentro»).
//!
//! Hasta ahora un `.rvt` se ensenaba con la miniatura que guarda Revit (el
//! plano o el modelo de dentro) y un PDF con su primera pagina encima de la
//! fila. El movil nunca lo hizo: un archivo del chat es la hoja de su color
//! con la extension (`IconoDeArchivo.kt`), y solo las fotos y los videos
//! ensenan lo que llevan. Aqui se hace igual en todas partes y, ademas, los
//! formatos con marca conocida llevan su letra, como su programa: la «R»
//! azul de Revit, la «A» roja de AutoCAD, la «W» de Word, la «X» de Excel...
//!
//! - **La forma** es la de siempre: la hoja con la esquina doblada
//!   (`pindesk_render::icono::archivo`). No se copia ningun logo de verdad:
//!   una letra, un color y la esquina doblada bastan para reconocerlo.
//! - **El color** sale de la tabla del movil (`color_de_extension`), igual
//!   en los dos aparatos, salvo en los formatos de marca que el movil pinta
//!   con el color de su familia: Revit va azul, no amarillo «plano», que
//!   era justo lo que no los distinguia. AutoCAD (DWG y DXF) va ambar con
//!   la letra oscura (21-nov-2026, el usuario: el rojo de antes se
//!   confundia con el de los PDF).
//! - **La marca** ([`Logo::marca`]) va grande en el centro y, debajo, la
//!   extension en pequeno. Sin marca, la extension sola en el centro, como
//!   en el movil.
//! - **Las fotos y los videos** ([`es_foto_o_video`]) siguen con su
//!   miniatura de verdad donde la haya: eso SI es lo que son.

use crate::color_de_extension as ce;

/// El logo de un tipo de archivo, listo para pintar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Logo {
    /// El color de la hoja, `0xRRGGBB`.
    pub color: u32,
    /// Si la letra va en oscuro (sobre los colores claros no se lee el
    /// blanco).
    pub texto_oscuro: bool,
    /// La marca grande del centro: una letra («R», «A», «W»), un simbolo
    /// («♪», «€») o una sigla corta («P6», «M↓»). `None`: solo la extension.
    pub marca: Option<&'static str>,
    /// La extension en minusculas y a cuatro letras como mucho, como el
    /// movil (`ColorDeExtension.rotulo`). Vacia si no tiene.
    pub rotulo: String,
}

/// Un formato con marca: sus extensiones, su marca y su color.
struct Marca {
    exts: &'static [&'static str],
    marca: Option<&'static str>,
    color: u32,
    texto_oscuro: bool,
}

const fn marca(
    exts: &'static [&'static str],
    marca: Option<&'static str>,
    color: u32,
    texto_oscuro: bool,
) -> Marca {
    Marca {
        exts,
        marca,
        color,
        texto_oscuro,
    }
}

/// El azul de Revit (proyectos y plantillas).
pub const REVIT: u32 = 0x186BC7;
/// Las familias de Revit, un azul mas claro: se distinguen del proyecto.
pub const FAMILIA_REVIT: u32 = 0x4C8DDB;
/// El ambar de AutoCAD (el `.dwg` y el `.dxf`), con la letra oscura: nada
/// que ver con el rojo de los PDF, y algo mas tostado que el amarillo
/// «plano» del movil para que se lea sobre el fondo claro.
pub const AUTOCAD: u32 = 0xF0A202;
/// Los modelos IFC (buildingSMART), en verde azulado.
pub const IFC: u32 = 0x00897B;
/// Navisworks.
pub const NAVISWORKS: u32 = 0x2E8540;
/// Microsoft Project: el verde oscuro, distinto del de Excel.
pub const PROJECT: u32 = 0x31752F;
/// Primavera P6 (`.xer`).
pub const PRIMAVERA: u32 = 0xC74634;
/// Los presupuestos BC3 (FIEBDC).
pub const BC3: u32 = 0x0B7285;
/// Markdown: la marca «M↓» sobre casi negro, como su logo.
pub const MARKDOWN: u32 = 0x343A40;
/// Las barajas de Anki.
pub const ANKI: u32 = 0x3D5A80;

// Los del movil (`color_de_extension`): copiados aqui porque una tabla
// `const` no puede leerlos de su `Familia` (lleva un `Cow`). La prueba
// `los_colores_copiados_son_los_del_movil` comprueba que son los mismos.
const WORD: u32 = 0x0072E4;
const EXCEL: u32 = 0x0E7F2E;
const POWERPOINT: u32 = 0xBA5A00;
const HTML: u32 = 0xFFB27A;
const PINDESK: u32 = 0x9050D8;

/// Los formatos que llevan marca. Lo que no esta aqui se pinta como en el
/// movil: la hoja del color de su familia con la extension.
const MARCAS: &[Marca] = &[
    // Planos y BIM.
    marca(&["rvt", "rte"], Some("R"), REVIT, false),
    marca(&["rfa", "rft"], Some("R"), FAMILIA_REVIT, false),
    marca(&["dwg", "dxf", "dwt", "dws"], Some("A"), AUTOCAD, true),
    marca(&["ifc", "ifczip", "ifcxml"], None, IFC, false),
    marca(&["nwd", "nwc", "nwf"], Some("N"), NAVISWORKS, false),
    // Cronogramas y presupuestos.
    marca(&["mpp", "mpt"], Some("P"), PROJECT, false),
    marca(&["xer"], Some("P6"), PRIMAVERA, false),
    marca(&["bc3"], Some("€"), BC3, false),
    // Office: el color del movil y la letra del programa.
    marca(
        &["doc", "docx", "docm", "dot", "dotx"],
        Some("W"),
        WORD,
        false,
    ),
    marca(&["xls", "xlsx", "xlsm", "xlsb"], Some("X"), EXCEL, false),
    marca(
        &["ppt", "pptx", "pptm", "pps", "ppsx", "pot", "potx"],
        Some("P"),
        POWERPOINT,
        false,
    ),
    // Texto y web.
    marca(&["md", "markdown"], Some("M↓"), MARKDOWN, false),
    marca(&["html", "htm"], Some("</>"), HTML, true),
    // Estudio y lo propio de PinDesk.
    marca(&["apkg", "colpkg"], Some("★"), ANKI, false),
    marca(&["excalidraw"], Some("✎"), PINDESK, false),
    marca(&["pindesk", "pixpin"], Some("P"), PINDESK, false),
];

/// La marca de un formato que no la tiene por extension sino por familia:
/// el audio lleva su nota musical.
fn marca_de_familia(f: &ce::Familia) -> Option<&'static str> {
    (*f == ce::AUDIO).then_some("♪")
}

/// **El logo de `nombre`** (un nombre de fichero o una ruta, de Windows o
/// no): el de su formato si tiene marca, o el del movil (su familia y su
/// extension) si no.
pub fn de(nombre: &str) -> Logo {
    let rotulo = ce::rotulo(nombre);
    if let Some(ext) = ce::extension(nombre)
        && let Some(m) = MARCAS.iter().find(|m| m.exts.contains(&ext.as_str()))
    {
        return Logo {
            color: m.color,
            texto_oscuro: m.texto_oscuro,
            marca: m.marca,
            rotulo,
        };
    }
    let f = ce::de(nombre);
    Logo {
        color: f.color,
        texto_oscuro: f.texto_oscuro,
        marca: marca_de_familia(&f),
        rotulo,
    }
}

/// El color del logo en `(r, g, b)` de 0 a 1, para pintar.
pub fn rgb(l: &Logo) -> (f32, f32, f32) {
    let c = |d: u32| ((l.color >> d) & 0xFF) as f32 / 255.0;
    (c(16), c(8), c(0))
}

/// Las fotos que se leen como imagen: estas SI ensenan su miniatura.
const FOTOS: &[&str] = &[
    "jpg", "jpeg", "png", "webp", "gif", "heic", "heif", "bmp", "tif", "tiff", "avif", "ico", "dng",
];

/// **Si `nombre` es una foto o un video**: lo unico que ensena lo que lleva
/// dentro en vez de su logo. Un SVG, un PSD o un AI no: son dibujos de
/// otro programa, y llevan su hoja como cualquier documento.
pub fn es_foto_o_video(nombre: &str) -> bool {
    match ce::extension(nombre) {
        Some(ext) => FOTOS.contains(&ext.as_str()) || ce::de(nombre) == ce::VIDEO,
        None => false,
    }
}

/// **Si `nombre` es seguro un documento** (un plano, un PDF, un Word, un
/// audio, un comprimido...): de la tabla, y de una familia que no es de
/// fotos ni de videos. Lo que no esta en la tabla no se sabe, y no lo es.
/// Para no intentar leer como imagen lo que nunca lo sera.
pub fn es_documento(nombre: &str) -> bool {
    if ce::extension(nombre).is_none() || es_foto_o_video(nombre) {
        return false;
    }
    let f = ce::de(nombre);
    [
        ce::PDF,
        ce::WORD,
        ce::HOJA,
        ce::PRESENTACION,
        ce::PLANO,
        ce::MODELO,
        ce::AUDIO,
        ce::COMPRIMIDO,
        ce::CODIGO,
        ce::TEXTO,
        ce::LIBRO,
        ce::APLICACION,
        ce::PINDESK,
        ce::WEB,
    ]
    .contains(&f)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn con_marca(nombre: &str) -> (Option<&'static str>, u32) {
        let l = de(nombre);
        (l.marca, l.color)
    }

    #[test]
    fn revit_lleva_su_r_azul_y_no_el_amarillo_de_los_planos() {
        assert_eq!(con_marca("Nave industrial.rvt"), (Some("R"), REVIT));
        assert_eq!(de("Nave industrial.rvt").rotulo, "rvt");
        // La familia, la misma R en otro azul.
        assert_eq!(con_marca("Puerta.rfa"), (Some("R"), FAMILIA_REVIT));
        assert_ne!(REVIT, FAMILIA_REVIT);
        // Caso negativo: ya no es el amarillo «plano» del movil.
        assert_ne!(de("a.rvt").color, ce::PLANO.color);
        assert!(!de("a.rvt").texto_oscuro);
    }

    #[test]
    fn cada_formato_de_obra_tiene_su_logo() {
        assert_eq!(con_marca("planta.dwg"), (Some("A"), AUTOCAD));
        assert!(de("planta.dwg").texto_oscuro, "sobre el ambar, oscura");
        // El DXF tambien es de AutoCAD: su «A» ambar, con su extension.
        let dxf = de("corte.dxf");
        assert_eq!((dxf.marca, dxf.color), (Some("A"), AUTOCAD));
        assert!(dxf.texto_oscuro, "sobre el ambar la letra va oscura");
        assert_eq!(dxf.rotulo, "dxf");
        assert_eq!(con_marca("modelo.ifc"), (None, IFC));
        assert_eq!(de("modelo.ifc").rotulo, "ifc");
        assert_eq!(con_marca("coordinacion.nwd"), (Some("N"), NAVISWORKS));
        assert_eq!(con_marca("obra.mpp"), (Some("P"), PROJECT));
        assert_eq!(con_marca("programa.xer"), (Some("P6"), PRIMAVERA));
        assert_eq!(con_marca("presupuesto.bc3"), (Some("€"), BC3));
        // AutoCAD no es rojo como los PDF: ambar (mucho verde, poco azul).
        assert_ne!(AUTOCAD, ce::PDF.color);
        let (r, g, b) = rgb(&de("planta.dwg"));
        assert!(r > 0.8 && g > 0.5 && b < 0.2, "{r} {g} {b}");
        let (_, g_pdf, _) = rgb(&de("Tesis.pdf"));
        assert!(g > g_pdf + 0.2, "el ambar se distingue del rojo");
        assert!(!de("Tesis.pdf").texto_oscuro);
        // Ni el verde de Project el de Excel.
        assert_ne!(PROJECT, ce::HOJA.color);
    }

    #[test]
    fn office_lleva_la_letra_de_su_programa_y_el_color_del_movil() {
        assert_eq!(con_marca("informe.docx"), (Some("W"), ce::WORD.color));
        assert_eq!(con_marca("viejo.doc"), (Some("W"), ce::WORD.color));
        assert_eq!(con_marca("cuentas.xlsx"), (Some("X"), ce::HOJA.color));
        assert_eq!(
            con_marca("charla.pptx"),
            (Some("P"), ce::PRESENTACION.color)
        );
        // El PDF, rojo y con su extension, como en el movil.
        let pdf = de("Tesis.pdf");
        assert_eq!(
            (pdf.marca, pdf.color, pdf.rotulo.as_str()),
            (None, 0xD8303C, "pdf")
        );
        // Caso negativo: lo de LibreOffice no es de Microsoft, sin letra.
        assert_eq!(con_marca("acta.odt"), (None, ce::WORD.color));
        assert_eq!(con_marca("datos.ods"), (None, ce::HOJA.color));
    }

    #[test]
    fn texto_web_libros_y_comprimidos() {
        assert_eq!(con_marca("LEEME.md"), (Some("M↓"), MARKDOWN));
        assert_eq!(con_marca("notas.markdown"), (Some("M↓"), MARKDOWN));
        assert_eq!(de("notas.markdown").rotulo, "mark");
        assert_eq!(con_marca("index.html"), (Some("</>"), ce::CODIGO.color));
        assert_eq!(con_marca("index.htm"), (Some("</>"), ce::CODIGO.color));
        // Sin marca: la hoja y la extension del movil.
        assert_eq!(con_marca("apuntes.txt"), (None, ce::TEXTO.color));
        assert_eq!(con_marca("datos.csv"), (None, ce::HOJA.color));
        assert_eq!(con_marca("libro.epub"), (None, ce::LIBRO.color));
        assert_eq!(con_marca("copia.zip"), (None, ce::COMPRIMIDO.color));
        assert_eq!(con_marca("logo.svg"), (None, ce::IMAGEN.color));
        assert_eq!(de("logo.svg").rotulo, "svg");
    }

    #[test]
    fn audio_anki_lienzo_y_lo_de_pindesk() {
        for audio in ["clase.mp3", "nota.m4a", "toma.WAV", "disco.flac"] {
            assert_eq!(con_marca(audio), (Some("♪"), ce::AUDIO.color), "{audio}");
        }
        assert_eq!(con_marca("Vocabulario.apkg"), (Some("★"), ANKI));
        assert_eq!(con_marca("Todo.colpkg"), (Some("★"), ANKI));
        assert_eq!(
            con_marca("boceto.excalidraw"),
            (Some("✎"), ce::PINDESK.color)
        );
        assert_eq!(de("boceto.excalidraw").rotulo, "exca");
        assert_eq!(con_marca("Obra.pixpin"), (Some("P"), ce::PINDESK.color));
        assert_eq!(con_marca("Obra.pindesk"), (Some("P"), ce::PINDESK.color));
        // La pagina del navegador del agente: su pastilla WEB.
        assert_eq!(con_marca("iberia.com.web"), (None, ce::WEB.color));
    }

    #[test]
    fn en_mayusculas_y_con_ruta_de_windows_es_el_mismo_logo() {
        assert_eq!(de("NAVE.RVT"), de("nave.rvt"));
        assert_eq!(
            de(r"C:\Obras\Planos\PLANTA BAJA.DWG"),
            de("planta baja.dwg")
        );
        assert_eq!(de("Informe.DocX").marca, Some("W"));
        assert_eq!(de("PRESUPUESTO.BC3").rotulo, "bc3");
        // Un punto en una carpeta no es la extension.
        assert_eq!(de(r"C:\obra.rvt\LEEME"), de("LEEME"));
    }

    #[test]
    fn lo_desconocido_lleva_su_extension_y_el_color_del_movil() {
        let l = de("a.xyz");
        assert_eq!(l.marca, None);
        assert_eq!(l.rotulo, "xyz");
        // El mismo color que saca el movil con la suma de sus letras.
        assert_eq!(l.color, ce::de("a.xyz").color);
        assert_eq!(l.texto_oscuro, ce::de("a.xyz").texto_oscuro);
        assert_eq!(de("OTRO.XYZ"), l);
        // Lo largo se corta a cuatro letras, como en el movil.
        assert_eq!(de("datos.parquet").rotulo, "parq");
        // Sin extension: gris y sin rotulo.
        let sin = de("LEEME");
        assert_eq!(
            (sin.marca, sin.color, sin.rotulo.as_str()),
            (None, 0xB4B4AE, "")
        );
        assert_eq!(de(""), sin);
    }

    #[test]
    fn solo_las_fotos_y_los_videos_ensenan_lo_que_llevan() {
        for si in [
            "foto.JPG",
            "captura.png",
            "obra.heic",
            "toma.mp4",
            "clip.MOV",
            "a.webm",
        ] {
            assert!(es_foto_o_video(si), "{si}");
        }
        // Casos negativos: planos, documentos y dibujos de otro programa.
        for no in [
            "nave.rvt",
            "planta.dwg",
            "Tesis.pdf",
            "informe.docx",
            "logo.svg",
            "cartel.psd",
            "boceto.excalidraw",
            "clase.mp3",
            "LEEME",
            "",
        ] {
            assert!(!es_foto_o_video(no), "{no}");
        }
    }

    #[test]
    fn un_documento_no_se_intenta_leer_como_imagen() {
        for doc in [
            "nave.rvt",
            "planta.DWG",
            "Tesis.pdf",
            "a.docx",
            "clase.mp3",
            "x.zip",
        ] {
            assert!(es_documento(doc), "{doc}");
        }
        // Casos negativos: las fotos, los videos, lo desconocido y lo que no
        // tiene extension se siguen intentando.
        for no in [
            "foto.jpg",
            "toma.mp4",
            "rara.xyz",
            "portapapeles",
            "logo.svg",
        ] {
            assert!(!es_documento(no), "{no}");
        }
    }

    #[test]
    fn los_colores_copiados_son_los_del_movil() {
        assert_eq!(WORD, ce::WORD.color);
        assert_eq!(EXCEL, ce::HOJA.color);
        assert_eq!(POWERPOINT, ce::PRESENTACION.color);
        assert_eq!(HTML, ce::CODIGO.color);
        assert_eq!(PINDESK, ce::PINDESK.color);
        // La letra de la marca va oscura donde la de la familia lo va.
        assert_eq!(de("index.html").texto_oscuro, ce::CODIGO.texto_oscuro);
    }

    #[test]
    fn la_letra_de_cada_marca_se_lee_sobre_su_color() {
        for m in MARCAS {
            let k = ce::contraste(m.color, ce::tinta(m.texto_oscuro));
            // Las marcas llevan letra grande (la «R», la «A»): 3 a 1 basta
            // (WCAG para texto grande); la de su familia, con letra
            // pequena, pide 4,5 y lo comprueba `color_de_extension`.
            assert!(k >= 3.0, "{:?}: {k:.2} a 1", m.exts);
        }
    }

    #[test]
    fn el_color_se_pasa_a_rgb_sin_perder_nada() {
        let (r, g, b) = rgb(&de("a.rvt"));
        let a = |c: f32| (c * 255.0).round() as u32;
        assert_eq!((a(r), a(g), a(b)), (0x18, 0x6B, 0xC7));
    }
}
