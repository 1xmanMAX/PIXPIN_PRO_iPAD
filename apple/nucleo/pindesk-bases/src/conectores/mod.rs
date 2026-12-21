//! **Conectores (PT9, especificacion §8)**: importar y exportar colecciones
//! (CSV/TSV, XLSX, Markdown y JSON), pegar tablas, hacer filas con lo que
//! viene de fuera (un mensaje del chat, lo que se suelta en la ventana) y
//! convertir tablas y listas de tareas en colecciones. Porte puro de
//! `bases/conectores/*.kt` y `excel/LibroDeColeccion.kt` de Android
//! (**commit 231537ab3b**), con los mismos nombres.
//!
//! | Modulo | De Android | Que es |
//! |---|---|---|
//! | [`texto_de_archivo`] | `TextoDeArchivo.kt` | codificacion adivinada (BOM, UTF-16 sin BOM, UTF-8, Windows-1252) |
//! | [`lector_csv`] | `LectorCsv.kt` | CSV/TSV tolerante y el separador adivinado; [`lector_csv::Tablas`] |
//! | [`lector_markdown`] | `LectorMarkdown.kt` | tablas GFM |
//! | [`lector_de_celdas`] | `LectorDeCeldas.kt` | numeros y fechas decididos por columna |
//! | [`detector_de_tipos`] | `DetectorDeTipos.kt` | el tipo sugerido de cada columna |
//! | [`formato_json`] | `FormatoJson.kt` | la copia completa en JSON (ida y vuelta exacta) y el JSON de fuera |
//! | [`importador`] | `Importador.kt` | vista previa, plan, informe e importar en un solo lote |
//! | [`exportadores`] | `Exportadores.kt`, `ExportadorXlsx.kt` | CSV, Markdown, JSON y XLSX |
//! | [`libro_de_coleccion`] | `LibroDeColeccion.kt` | el `.xlsx` de exportar (cabecera fija, autofiltro, formatos) |
//! | [`pegar`] | `Pegar.kt` | pegar tabuladores, HTML, Markdown o CSV |
//! | [`filas_de_fuera`] | `FilasDeFuera.kt` | mensaje → fila, lo soltado → fila, tareas y tablas ↔ coleccion |
//! | [`restaurar`] | `Restaurar.kt` | restaurar una copia JSON como coleccion nueva |
//!
//! **Lo propio de Windows:** el «Compartir» de Android es aqui arrastrar y
//! soltar o el portapapeles; la interfaz (apps/pindesk) llama a
//! [`filas_de_fuera::FilasDeFuera::de_compartido`] con lo soltado. El XLSX
//! de fuera lo lee el lector de hojas de la app (`pindesk-hojas`) y llega
//! aqui como valores ([`lector_csv::Tablas::de_filas`]).
//!
//! Las pruebas `tests/conectores_casos.rs` ejecutan los casos de
//! `docs/casos-importacion.json` de Android (copia sin tocar en
//! `tests/datos/`).

pub mod detector_de_tipos;
pub mod exportadores;
pub mod filas_de_fuera;
pub mod formato_json;
pub mod importador;
pub mod json_ordenado;
pub mod lector_csv;
pub mod lector_de_celdas;
pub mod lector_markdown;
pub mod libro_de_coleccion;
pub mod pegar;
pub mod restaurar;
pub mod texto_de_archivo;

use crate::modelo::TipoProp;

/// Una tabla leida de fuera: cabeceras, filas (todas del mismo ancho) y el
/// tipo sugerido de cada columna (`TablaImportada` de Android).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TablaImportada {
    pub cabeceras: Vec<String>,
    pub filas: Vec<Vec<String>>,
    pub tipos_sugeridos: Vec<TipoProp>,
}

/// Largo en unidades UTF-16 (`String.length` de Kotlin).
pub(crate) fn largo(s: &str) -> usize {
    s.encode_utf16().count()
}

/// `isBlank` de Kotlin.
pub(crate) fn en_blanco(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// `\s` de Java (solo los espacios ASCII).
pub(crate) fn es_espacio_java(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r')
}

/// Los ids nuevos (`ALFABETO` de Android).
pub(crate) const ALFABETO: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Un id de `n` letras del [`ALFABETO`].
pub(crate) fn id_al_azar(azar: &mut crate::repositorio::Azar, n: usize) -> String {
    (0..n)
        .map(|_| ALFABETO[azar.siguiente(ALFABETO.len())] as char)
        .collect()
}
