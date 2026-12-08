//! **Que ve y que puede usar cada persona en PinDesk** (7-nov-2026,
//! docs/licencias.md), con el MISMO servidor y las mismas reglas que
//! Android (`servidor/pindesk`, `cuenta/Disponible.kt`, `Firmado.kt`,
//! `Actualizar.kt`).
//!
//! - [`firma`]: comprobar lo que firma el servidor (ECDSA P-256).
//! - [`funciones`]: los ids del catalogo (los de Android y los de Windows) y
//!   el catalogo de fabrica.
//! - [`documentos`]: el catalogo, la licencia, la cuenta, el cupo del
//!   asistente y las respuestas de `/v1/entrar` y `/v1/estado`.
//! - [`disponible`]: la edicion (completa o restringida) y [`Disponible`]:
//!   `ve` y `puede` por id.
//! - [`version`]: la version nueva para Windows de `/v1/version`.
//! - [`guardado`]: lo que se guarda en disco, cifrado con la [`Boveda`] de
//!   cada sistema.
//!
//! Nada aqui borra ni esconde datos del usuario: una funcion oculta o de Pro
//! solo deja de ofrecerse.

#![forbid(unsafe_code)]

/// Los avisos del servidor (Android 0.278).
pub mod avisos;
pub mod borrar_cuenta;
pub mod correo;
pub mod disponible;
pub mod documentos;
pub mod fallo_de_google;
pub mod firma;
pub mod funciones;
pub mod guardado;
/// Un intento de entrar con Google a la vez (Android 0.254).
pub mod intento_de_google;
pub mod version;

#[cfg(test)]
mod pruebas_del_servidor;

pub use disponible::{Disponible, Edicion, abierto_por_edicion};
pub use documentos::{Catalogo, Cuenta, Cupo, Licencia, Plan, Respuesta};
pub use firma::{Huella, Publica};
pub use funciones::Estado;
pub use guardado::{Boveda, Guardado, SinCifrar};

/// **Lo de ahora a partir de lo guardado**: el catalogo y la licencia solo
/// si su firma cuadra con `publica` (sin clave publica, el de fabrica y sin
/// licencia), como `Disponible.cargar` de Android.
pub fn disponible_de(edicion: Edicion, g: &Guardado, publica: Option<&Publica>) -> Disponible {
    let comprobado = |doc: &Option<serde_json::Value>| {
        let k = publica?;
        k.comprobar(doc.as_ref()?)
    };
    Disponible {
        edicion,
        catalogo: comprobado(&g.catalogo).and_then(|v| Catalogo::de(&v)),
        licencia: comprobado(&g.licencia).and_then(|v| Licencia::de(&v)),
    }
}
