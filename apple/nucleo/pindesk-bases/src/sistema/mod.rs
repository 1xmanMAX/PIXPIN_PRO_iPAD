//! **Colecciones del sistema (PT9, especificacion §8.3)**: lo que ya existe
//! en PinDesk —chats, mensajes, tareas, archivos, fotos, lienzos y
//! grabaciones— visto como colecciones de solo lectura con propiedades
//! calculadas, a las que el usuario puede anadir **propiedades propias**,
//! vistas y plantillas. Porte puro de `bases/sistema/*.kt` de Android
//! (**commit 231537ab3b**).
//!
//! | Modulo | De Android | Que es |
//! |---|---|---|
//! | [`datos`] | `DatosDelSistema.kt` | lo que entra (chats, mensajes, tareas) y los textos |
//! | [`clasificador`] | `ClasificadorDelInbox.kt` (0.288.0) | que entra en el Inbox y de que tipo es |
//! | [`proveedor`] | `ProveedorDeBaseDelSistema.kt` | esquema fijo y filas calculadas |
//! | [`lo_propio`] | `LoPropio.kt` | lo que anade el usuario, en memoria o en disco |
//! | [`repositorio`] | `RepositorioDelSistema.kt` | el [`crate::repositorio::RepositorioDeBases`] de `sistema:*` y el combinado |
//!
//! El adaptador que lee los mensajes de la app (`FuenteDelSistemaAndroid`
//! en Android) es de la app: implementa [`repositorio::FuenteDelSistema`]
//! y, si quiere, [`repositorio::EscritorDelSistema`].

pub mod clasificador;
pub mod datos;
pub mod lo_propio;
pub mod proveedor;
pub mod repositorio;

pub use clasificador::TipoDelInbox;
pub use datos::*;
pub use lo_propio::{AlmacenDeLoPropio, LoPropio, LoPropioEnDisco, LoPropioEnMemoria};
pub use proveedor::{PropsDelSistema, ProveedorDeBaseDelSistema, id_opcion};
pub use repositorio::{
    EscritorDelSistema, FuenteDelSistema, RepositorioConSistema, RepositorioDelSistema,
};
