//! **Lo que va pegado a una tarea: fotos, su grabacion y archivos** (Android
//! 0.280, `mini/AdjuntosDeTarea.kt`, 9-dic-2026; el usuario: «que el
//! microfono de Tareas conserve la grabacion junto a la tarea» y «adjuntar
//! imagenes y archivos a las tareas, rapido»).
//!
//! **Mismo sitio y mismo formato que las imagenes de siempre**
//! ([`crate::mini::imagenes_de`]): cada adjunto va dentro del texto de la
//! casilla como `![img NN](enlace)`, delante de la fecha. Asi viaja con la
//! sincronizacion (que lleva todo fichero que nombre el texto), se copia al
//! mover la tarea a otro chat y no se lee en el titulo ni en la llamada.
//!
//! Que es cada uno lo dice la extension ([`tipo`]): una foto se ve en
//! miniatura; una grabacion, como chapa que suena; lo demas, como chapa con
//! su nombre que se abre con su programa. El nombre de un archivo se guarda
//! en el de la copia (`tarea-<ms>-<nn>--presupuesto.pdf`, [`nombre_de_copia`])
//! para ensenarlo luego ([`nombre`]).

use crate::mini;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Imagen,
    Audio,
    Archivo,
}

const IMAGENES: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "bmp", "heic", "heif"];
const AUDIOS: [&str; 10] = [
    "m4a", "mp3", "ogg", "oga", "opus", "wav", "aac", "amr", "3gp", "flac",
];

/// Lo que separa, en el nombre de la copia, el numero del nombre original.
const SEPARADOR: &str = "--";

/// Un nombre de archivo largo se corta: el enlace va dentro del texto.
pub const NOMBRE_MAXIMO: usize = 60;

/// El texto mas largo que se toma de lo compartido para la tarea.
pub const COMPARTIDO_MAXIMO: usize = 300;

/// El ultimo trozo de un enlace o una ruta (tras `/` o `\`).
fn ultimo(enlace: &str) -> &str {
    enlace.rsplit(['/', '\\']).next().unwrap_or(enlace)
}

/// La extension del enlace, en minusculas («» si no tiene).
pub fn extension(enlace: &str) -> String {
    let u = ultimo(enlace);
    match u.rsplit_once('.') {
        Some((_, e)) => e.to_lowercase(),
        None => String::new(),
    }
}

/// Que es: foto, grabacion o archivo. Sin extension, como antes, foto.
pub fn tipo(enlace: &str) -> Tipo {
    let e = extension(enlace);
    if AUDIOS.contains(&e.as_str()) {
        Tipo::Audio
    } else if e.is_empty() || IMAGENES.contains(&e.as_str()) {
        Tipo::Imagen
    } else {
        Tipo::Archivo
    }
}

pub fn es_imagen(enlace: &str) -> bool {
    tipo(enlace) == Tipo::Imagen
}

/// **El nombre que se ensena**: el original guardado en la copia
/// (`tarea-…-03--presupuesto.pdf` → `presupuesto.pdf`) o el del fichero.
pub fn nombre(enlace: &str) -> String {
    let f = ultimo(enlace);
    match f.find(SEPARADOR) {
        Some(i) if f.starts_with("tarea-") && i > 0 && i + SEPARADOR.len() < f.len() => {
            f[i + SEPARADOR.len()..].to_string()
        }
        _ => f.to_string(),
    }
}

/// **El nombre de la copia de un archivo**: `tarea-<ms>-<nn>--<limpio>.<ext>`.
/// Sin blancos ni parentesis (cortan el enlace): letras, cifras, `-`, `_` y
/// `.`. Sin nombre original, como las fotos (`tarea-<ms>-<nn>.<ext>`).
pub fn nombre_de_copia(ms: i64, numero: u32, original: Option<&str>) -> String {
    let ext: String = original
        .map(extension)
        .unwrap_or_default()
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let ext = if ext.is_empty() {
        "bin".to_string()
    } else {
        ext
    };
    let base = original
        .map(ultimo)
        .map(|u| u.rsplit_once('.').map_or(u, |(b, _)| b))
        .unwrap_or("");
    let mut limpio = String::new();
    for c in base.chars() {
        let c = if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
            c
        } else {
            '-'
        };
        if c == '-' && limpio.ends_with('-') {
            continue;
        }
        limpio.push(c);
    }
    let recortar = |s: &str| s.trim_matches(['-', '.']).to_string();
    let limpio = recortar(
        &recortar(&limpio)
            .chars()
            .take(NOMBRE_MAXIMO)
            .collect::<String>(),
    );
    let numero = format!("tarea-{ms}-{numero:02}");
    if limpio.is_empty() {
        format!("{numero}.{ext}")
    } else {
        format!("{numero}{SEPARADOR}{limpio}.{ext}")
    }
}

/// Los enlaces de los adjuntos de una casilla (fotos, grabaciones y
/// archivos), en orden.
pub fn de(crudo: &str) -> Vec<String> {
    mini::imagenes_de(mini::partir(crudo).0).1
}

/// **La grabacion de la tarea** (la de su voz): el primer adjunto de audio.
pub fn grabacion(crudo: &str) -> Option<String> {
    de(crudo).into_iter().find(|e| tipo(e) == Tipo::Audio)
}

/// Si la tarea lleva su grabacion (y puede llamar «con mi voz»).
pub fn tiene_grabacion(crudo: &str) -> bool {
    grabacion(crudo).is_some()
}

/// **Lo que se lee de una tarea hecha de algo compartido**: el texto (o, sin
/// el, el asunto) en una linea y sin pasar de [`COMPARTIDO_MAXIMO`].
pub fn texto_compartido(texto: &str, asunto: &str) -> String {
    let base = if texto.trim().is_empty() {
        asunto
    } else {
        texto
    };
    let una = base
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    una.chars()
        .take(COMPARTIDO_MAXIMO)
        .collect::<String>()
        .trim()
        .to_string()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_tipo_va_por_la_extension() {
        assert_eq!(tipo("pixpin:files/a/tarea-1-01.m4a"), Tipo::Audio);
        assert_eq!(tipo("pixpin:files/a/tarea-1-01.JPG"), Tipo::Imagen);
        assert_eq!(tipo("pixpin:files/a/tarea-1-01"), Tipo::Imagen);
        assert_eq!(tipo("pixpin:files/a/tarea-1-01--plano.pdf"), Tipo::Archivo);
    }

    #[test]
    fn el_nombre_de_la_copia_guarda_el_original_sin_lo_que_corta_el_enlace() {
        assert_eq!(
            nombre_de_copia(5, 3, Some(r"C:\Docs\Presupuesto (1).pdf")),
            "tarea-5-03--Presupuesto-1.pdf"
        );
        assert_eq!(nombre_de_copia(5, 1, None), "tarea-5-01.bin");
        assert_eq!(nombre_de_copia(5, 1, Some("()).png")), "tarea-5-01.png");
        assert_eq!(
            nombre("x/tarea-5-03--Presupuesto-1.pdf"),
            "Presupuesto-1.pdf"
        );
        assert_eq!(nombre("x/tarea-5-03.png"), "tarea-5-03.png");
        let largo = nombre_de_copia(1, 1, Some(&format!("{}.txt", "a".repeat(100))));
        assert_eq!(nombre(&largo).len(), NOMBRE_MAXIMO + 4);
    }

    #[test]
    fn la_grabacion_es_el_primer_audio() {
        let crudo =
            "llamar ![img 01](pixpin:f/a.png) ![img 02](pixpin:f/tarea-1-01.m4a) ➕ 2026-12-09";
        assert_eq!(de(crudo).len(), 2);
        assert_eq!(grabacion(crudo).as_deref(), Some("pixpin:f/tarea-1-01.m4a"));
        assert!(!tiene_grabacion("solo texto ➕ 2026-12-09"));
    }

    #[test]
    fn lo_compartido_en_una_linea() {
        assert_eq!(texto_compartido("  hola\n\n mundo ", "x"), "hola mundo");
        assert_eq!(texto_compartido(" ", "Asunto"), "Asunto");
        assert_eq!(texto_compartido(&"a".repeat(400), "").len(), 300);
    }
}
