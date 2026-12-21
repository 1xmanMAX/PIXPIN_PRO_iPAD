//! **El chat «Mesa» de las colecciones del sistema** (`MesaDelSistema` de
//! `bases/sistema/LoPropioQueViaja.kt` de Android, 14-dic-2026, «a medias»
//! alli): lo que el usuario anade a Chats, Mensajes, Tareas, Archivos,
//! Fotos, Lienzos y Grabaciones viaja en un chat reservado, igual en todos
//! los aparatos, con un documento `basedatos` por coleccion del sistema; y
//! los valores, en `propiedades` del mensaje o del proyecto
//! (`{"sistema:<n>":{"<prop>":v}}`).
//!
//! Windows aun no tiene colecciones del sistema (PT9): de momento solo hace
//! falta **reconocer** ese chat para no ensenar sus documentos como
//! colecciones (lo que llegue de un movil) y conservar `propiedades` tal
//! cual (el `resto` de `Mensaje` y de `Ficha` ya lo hace). Leer y escribir lo
//! propio, y migrar el archivo local, es [`crate::lo_propio_que_viaja`].

use crate::contrato::Mensaje;

/// `col` + 10 signos: lo oculta el mismo predicado que a cualquier chat de
/// coleccion (`Indice::visibles`).
pub const CHAT: &str = "colMesa000000";
pub const NOMBRE: &str = "Mesa";
pub const UID_DEL_CHAT: &str = "Mesa000000";
pub const APARATO: &str = "MESA";
/// 13-dic-2026 00:00 UTC, fija: el chat y sus documentos nacen iguales en
/// todos los aparatos.
pub const NACIO: i64 = 1_797_120_000_000;
/// Los valores propios de «Mensajes guardados» (no es un proyecto) van en
/// el proyecto de Mesa con esta clave.
pub const GUARDADOS: &str = "sistema:chats#guardados";

/// Los nombres de las colecciones del sistema (`BaseDelSistema.nombre`).
pub const BASES: [&str; 7] = [
    "chats",
    "mensajes",
    "tareas",
    "archivos",
    "fotos",
    "lienzos",
    "grabaciones",
];

/// El codigo unico del documento de esquema de la coleccion `nombre`.
pub fn uid_de(nombre: &str) -> String {
    format!("Mesa0{nombre}")
}

/// La coleccion del sistema cuyo esquema tiene ese codigo.
pub fn base_de(uid: Option<&str>) -> Option<&'static str> {
    let uid = uid?;
    BASES.iter().copied().find(|b| uid_de(b) == uid)
}

/// Si `m` es el documento de esquema de una coleccion del sistema (no una
/// coleccion que ensenar en Mesa).
pub fn es_esquema(m: &Mensaje) -> bool {
    m.proyecto.as_deref() == Some(CHAT) && base_de(m.uid.as_deref()).is_some()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_los_esquemas_del_chat_mesa() {
        assert!(pindesk_proyecto::almacen::es_chat_de_coleccion(CHAT));
        let m = Mensaje {
            proyecto: Some(CHAT.into()),
            uid: Some(uid_de("tareas")),
            ..Default::default()
        };
        assert!(es_esquema(&m));
        let otro = Mensaje {
            uid: Some("Mesa0otra".into()),
            ..m.clone()
        };
        assert!(!es_esquema(&otro));
    }
}
