//! **PixAgent desde PinDesk** (8-nov-2026, docs/integraciones.md).
//!
//! PixAgent (`1xmanMAX/agente-ia-avanzado-`) se presenta como «el modo
//! avanzado de PixPin»: lo basico (capturas, pines, OCR) lo hace PinDesk, y
//! lo que necesita varios pasos (un plano con fotos, un informe PDF, un
//! diagrama, Python) se le manda a el; lo que hace vuelve a PinDesk, al chat
//! y, si se quiere, fijado en pantalla.
//!
//! Se habla **su protocolo de verdad**, el de su interfaz web
//! (`pixagent/web/server.py`), sin nada nuevo en su lado:
//!
//! | Paso | Como |
//! |---|---|
//! | ¿Esta abierto? | `GET /api/status` (version, `permission_mode`, workspace) |
//! | Adjuntos | `POST /api/upload` (multipart `files`) → `{files: [ruta del workspace]}` |
//! | La tarea | WebSocket `/ws`: `{"type":"chat","text","attachments","client"}` |
//! | Lo que pasa | Los eventos de la sesion: `session`, `tool_start`, `tool_end` (con `files`), `approval_request`, `question`, `error`, `done` |
//! | Permisos | `{"type":"approve","id","ok"}`: **siempre lo decide la persona**; aqui nunca se aprueba solo |
//! | Lo que hizo | `GET /files/<ruta>` |
//!
//! - [`config`]: su `~/.pixagent/config.json` (puerto, token, modo de
//!   permisos) y si esta instalado.
//! - [`protocolo`]: los mensajes y los eventos, y que se queda de una
//!   tarea ([`protocolo::Recogida`]).
//! - [`http`] y [`ws`]: HTTP/1.1 y WebSocket minimos sobre `std::net` (es
//!   un servidor de este equipo, sin TLS).
//! - [`cliente`]: todo junto.
//!
//! Sin Windows y sin `unsafe`: se prueba en Linux contra un servidor de
//! mentira (`cliente::pruebas`) y, con `PIXAGENT_PRUEBA=host:puerto`, contra
//! el PixAgent de verdad.

#![forbid(unsafe_code)]

pub mod cliente;
pub mod config;
pub mod http;
pub mod protocolo;
pub mod ws;

mod sha1;

/// El repositorio de PixAgent: adonde se manda a quien no lo tiene.
pub const REPOSITORIO: &str = "https://github.com/1xmanMAX/agente-ia-avanzado-";

/// Su README (como se instala: `instalar.bat` e `iniciar.bat`).
pub const README: &str = "https://github.com/1xmanMAX/agente-ia-avanzado-#readme";

/// Base64 estandar con relleno (el `Sec-WebSocket-Key` y su respuesta).
pub(crate) fn base64(datos: &[u8]) -> String {
    const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(datos.len().div_ceil(3) * 4);
    for trozo in datos.chunks(3) {
        let b = [
            trozo[0],
            trozo.get(1).copied().unwrap_or(0),
            trozo.get(2).copied().unwrap_or(0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        for i in 0..4 {
            if i <= trozo.len() {
                s.push(ABC[((n >> (18 - 6 * i)) & 63) as usize] as char);
            } else {
                s.push('=');
            }
        }
    }
    s
}

/// Unos bytes al azar sin depender de nada: la hora, un contador y el
/// proceso, revueltos. Solo para la mascara del WebSocket, su clave y el
/// separador del multipart, que no protegen nada (no es criptografia).
pub(crate) fn azar() -> [u8; 16] {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CUENTA: AtomicU64 = AtomicU64::new(0x9E37_79B9_7F4A_7C15);
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let n = CUENTA.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let h = sha1::sha1(format!("{t}:{n}:{}", std::process::id()).as_bytes());
    let mut a = [0u8; 16];
    a.copy_from_slice(&h[..16]);
    a
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn base64_de_los_ejemplos_de_la_rfc() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foob"), "Zm9vYg==");
        assert_eq!(base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn el_azar_no_se_repite() {
        assert_ne!(azar(), azar());
    }
}
