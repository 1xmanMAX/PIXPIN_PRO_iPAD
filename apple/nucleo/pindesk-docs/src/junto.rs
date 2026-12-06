//! **Donde va lo de un documento** (5-dic-2026, el usuario: «cuando abro de
//! forma rapida un archivo con el espacio se crean archivos de PinDesk en la
//! carpeta haciendo que se vea desordenada; que no se creen ahi sino en otra
//! parte de archivos temporales y se vayan limpiando al cerrarlos; si quiero
//! guardarlos, que se tenga que enviar el archivo al chat»).
//!
//! Lo que un visor guarda de un documento (por donde iba, los marcos, las
//! vistas, la tinta, los comentarios, las marcas de texto) va en ficheros
//! que cuelgan de su nombre: `<doc>.pixpin-lectura`, `<doc>.pixpin-marcos`,
//! `<doc>.pixpin-anotado/`... Antes iban siempre junto al documento. Ahora,
//! si la app dice que el documento se lee **de paso** (de fuera de los
//! chats, ver [`registrar_desvio`]), van a una carpeta temporal suya, con el
//! mismo nombre: la carpeta del usuario no se toca. Lo que ya estaba junto
//! al documento (de antes) se sigue usando ahi, para no perderlo.
//!
//! Es puro salvo el desvio, que pone la app al arrancar (sin el, todo va
//! junto al documento, como antes: las pruebas y las herramientas).

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// La regla de la app: la carpeta temporal de `doc` si se lee de paso.
type Desvio = fn(&Path) -> Option<PathBuf>;

static DESVIO: OnceLock<Desvio> = OnceLock::new();

/// **Pone la regla** (una vez, al arrancar): para cada documento, la carpeta
/// donde va lo suyo si no debe ir junto a el; `None`, junto a el.
pub fn registrar_desvio(f: Desvio) {
    let _ = DESVIO.set(f);
}

fn desvio(doc: &Path) -> Option<PathBuf> {
    DESVIO.get().and_then(|f| f(doc))
}

/// **La carpeta donde va lo de `doc`**: la temporal si se lee de paso, si no
/// la suya.
pub fn carpeta(doc: &Path) -> PathBuf {
    desvio(doc).unwrap_or_else(|| doc.parent().map(Path::to_path_buf).unwrap_or_default())
}

/// **El fichero (o carpeta) `<doc><terminacion>`** donde va lo de `doc`:
/// junto a el si ya existe ahi (de antes) o si no se lee de paso; si no, en
/// su carpeta temporal, con el mismo nombre.
pub fn al_lado(doc: &Path, terminacion: &str) -> PathBuf {
    let mut nombre = doc
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_else(|| "documento".into());
    nombre.push(terminacion);
    let junto = doc.with_file_name(&nombre);
    match desvio(doc) {
        Some(c) if !junto.exists() => c.join(nombre),
        _ => junto,
    }
}

/// **El nombre de la carpeta temporal** de un documento, puro y estable entre
/// versiones (FNV-1a de su ruta en minusculas, como la ve Windows, que no
/// distingue mayusculas): el mismo documento cae siempre en la misma.
pub fn nombre_temporal(doc: &Path) -> String {
    let texto = doc.to_string_lossy().replace('/', "\\").to_lowercase();
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.as_bytes() {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_nombre_temporal_es_estable_y_no_distingue_mayusculas() {
        let a = nombre_temporal(Path::new(r"C:\Users\Max\Documentos\Informe.pdf"));
        let b = nombre_temporal(Path::new(r"c:\users\max\documentos\INFORME.PDF"));
        let c = nombre_temporal(Path::new("C:/Users/Max/Documentos/Informe.pdf"));
        assert_eq!(a, b);
        assert_eq!(a, c);
        assert_eq!(a.len(), 16);
        assert_ne!(a, nombre_temporal(Path::new(r"C:\Users\Max\Otro.pdf")));
    }

    #[test]
    fn sin_desvio_va_junto_al_documento() {
        // En las pruebas nadie registra el desvio: todo junto, como antes.
        let doc = Path::new("carpeta").join("libro.epub");
        assert_eq!(
            al_lado(&doc, ".pixpin-lectura"),
            Path::new("carpeta").join("libro.epub.pixpin-lectura")
        );
        assert_eq!(carpeta(&doc), Path::new("carpeta"));
    }
}
