//! **El resumen SHA de cada mensaje** (la columna `sha`): el que calcula la
//! sincronizacion (`Disco::apuntes` aqui, `Disco.resumenDe` en Android) sobre
//! el JSON portatil del mensaje. Depende del chat de la sincronizacion (el
//! `proyecto` y las rutas portatiles), que no siempre es la ficha: por eso
//! el resumidor recibe la ficha y la linea, y [`resumidor_de`] traduce la
//! ficha al chat con el reparto de la vista.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

/// `(ficha, linea de guardados.jsonl) → resumen SHA`.
pub type Resumidor = Arc<dyn Fn(&str, &str) -> String + Send + Sync>;

/// Version del resumen guardado en `mensajes.sha_v` (como Android).
pub const VERSION_DEL_RESUMEN: i64 = 1;

/// El resumen de una linea que no es un objeto JSON: el SHA de su texto
/// (no viaja como mensaje; solo para que la columna no quede vacia).
fn de_texto(linea: &str) -> String {
    pindesk_sincro::canonico::sha256_hex(linea.as_bytes())
}

/// Un resumidor para pruebas y herramientas: la ficha es el chat.
pub fn resumidor_simple() -> Resumidor {
    Arc::new(|ficha: &str, linea: &str| {
        pindesk_proyecto::vista::resumen_de_linea(ficha, linea).unwrap_or_else(|| de_texto(linea))
    })
}

/// **El resumidor de una raiz**: la ficha se traduce al chat de la
/// sincronizacion como lo hace la vista (`vista::chats_por_ficha`),
/// recordado y releido cuando cambia la lista de fichas.
pub fn resumidor_de(raiz: &Path) -> Resumidor {
    struct Mapa {
        firma: u64,
        chats: HashMap<String, String>,
    }
    let raiz: PathBuf = raiz.to_path_buf();
    let mapa: Mutex<Option<Mapa>> = Mutex::new(None);
    Arc::new(move |ficha: &str, linea: &str| {
        let indice = pindesk_proyecto::almacen::ruta(&raiz);
        let firma = crate::jsonl::firma_de(&indice);
        let chat = {
            let mut g = mapa.lock().unwrap_or_else(|e| e.into_inner());
            if g.as_ref().is_none_or(|m| m.firma != firma) {
                *g = Some(Mapa {
                    firma,
                    chats: pindesk_proyecto::vista::chats_por_ficha(&raiz),
                });
            }
            g.as_ref()
                .and_then(|m| m.chats.get(ficha).cloned())
                .unwrap_or_else(|| ficha.to_string())
        };
        pindesk_proyecto::vista::resumen_de_linea(&chat, linea).unwrap_or_else(|| de_texto(linea))
    })
}
