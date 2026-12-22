//! **El almacen de mensajes** de PinDesk (port del almacen de PinDesk
//! Android, `almacen/**`; ver `docs/almacen-sqlite-windows.md`).
//!
//! - [`contrato`]: lo que pide la app a cualquier almacen
//!   (`AlmacenDeMensajes.kt`): lecturas por chat, transacciones con espera
//!   duradera o agrupada, avisos de cambios y exportacion JSONL.
//! - [`jsonl`]: el almacen de siempre (un `guardados.jsonl` por ficha),
//!   con la llave del cuaderno y `duradero` (fsync).
//! - [`sqlite`]: el almacen nuevo (esquema V3 identico al de Android,
//!   WAL + `synchronous=FULL`, un escritor serie que agrupa).
//! - [`migracion`]: la migracion en sombra (el JSONL sigue mandando; el
//!   SQLite se rellena, se verifica chat a chat y solo entonces sirve
//!   lecturas), con interruptor y vuelta atras.
//! - [`colecciones`]: el repositorio de colecciones persistente (PT2).

pub mod codec;
pub mod colecciones;
pub mod contrato;
pub mod historial;
pub mod jsonl;
pub mod lo_propio_que_viaja;
/// El marcador de tarea vive en `pindesk-frase` (lo usan la app y el lanzador).
pub use pindesk_frase::marcador;
pub mod migracion;
pub mod por_enlazar;
pub mod resumen;
pub mod sistema;
pub mod sqlite;

pub use contrato::{AlmacenDeMensajes, ErrorDeAlmacen, Espera, Transaccion};

/// **El almacen del proceso** para una raiz de datos: un solo
/// [`migracion::AlmacenDoble`] por raiz (todos los que escriben comparten
/// sus avisos y su reflejo) y, la primera vez, la migracion en sombra de
/// fondo (empieza a los 90 s, para no competir con el arranque, y da una
/// vuelta cada 15 min; con el interruptor `sombra` apagado no hace nada).
pub fn del_proceso(raiz: &std::path::Path) -> std::sync::Arc<migracion::AlmacenDoble> {
    use std::collections::HashMap;
    use std::path::PathBuf;
    use std::sync::{Arc, Mutex, OnceLock};
    static TODOS: OnceLock<Mutex<HashMap<PathBuf, Arc<migracion::AlmacenDoble>>>> = OnceLock::new();
    let mut todos = TODOS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    todos
        .entry(raiz.to_path_buf())
        .or_insert_with(|| {
            let doble = Arc::new(migracion::AlmacenDoble::new(
                raiz,
                resumen::resumidor_de(raiz),
            ));
            let m = Arc::new(migracion::Migracion::new(doble.clone()));
            let _ = m.arrancar(
                std::time::Duration::from_secs(90),
                std::time::Duration::from_secs(15 * 60),
            );
            doble
        })
        .clone()
}

/// **S4: los resumenes guardados para el `Disco` del PC**
/// (`DiscoPc::con_resumenes`): los de la sombra SQLite de la raiz, solo de
/// los chats que sirve.
pub fn resumenes_para_disco(raiz: &std::path::Path) -> pindesk_proyecto::vista::ResumenesGuardados {
    let doble = del_proceso(raiz);
    std::sync::Arc::new(move |ficha: &str| doble.resumenes_guardados(ficha))
}
