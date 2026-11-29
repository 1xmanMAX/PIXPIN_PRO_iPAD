//! **La red de los conectores**, detras de un rasgo: el cliente MCP y su
//! OAuth piden aqui y la app pone la red de verdad (en Windows, WinHTTP:
//! `pindesk_ia::nube::http::abrir_mcp`). Asi todo lo de este modulo se
//! prueba en Linux con un servidor de mentira en memoria
//! (`tests/conectores.rs`), sin sockets.
//!
//! Lo que pide a la red de verdad: **no seguir redirecciones** (con la
//! cabecera del token puesta, no se va a otro sitio), sin cookies ni las
//! credenciales del sistema, y entregar el cuerpo a medida que llega (un
//! flujo SSE puede no cerrarse nunca: el cliente para en cuanto tiene su
//! respuesta).

use std::io::Read;

/// Lo que se manda.
#[derive(Clone, PartialEq, Eq)]
pub struct PeticionHttp {
    /// `GET` o `POST`.
    pub metodo: &'static str,
    pub url: String,
    /// La credencial va aqui, y por eso [`std::fmt::Debug`] no las ensena.
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Vec<u8>,
}

impl std::fmt::Debug for PeticionHttp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PeticionHttp")
            .field("metodo", &self.metodo)
            .field("cabeceras", &self.cabeceras.len())
            .field("cuerpo", &self.cuerpo.len())
            .finish()
    }
}

impl PeticionHttp {
    /// El valor de una cabecera (sin mirar mayusculas).
    pub fn cabecera(&self, nombre: &str) -> Option<&str> {
        buscar(&self.cabeceras, nombre)
    }
}

/// Lo que contesto el servidor: el codigo (sea el que sea, tambien 4xx),
/// sus cabeceras y el cuerpo, que se lee a trozos.
pub struct RespuestaHttp {
    pub codigo: u16,
    pub cabeceras: Vec<(String, String)>,
    pub cuerpo: Box<dyn Read>,
}

impl RespuestaHttp {
    /// El valor de una cabecera (sin mirar mayusculas).
    pub fn cabecera(&self, nombre: &str) -> Option<&str> {
        buscar(&self.cabeceras, nombre)
    }

    pub fn bien(&self) -> bool {
        (200..300).contains(&self.codigo)
    }
}

fn buscar<'a>(cabeceras: &'a [(String, String)], nombre: &str) -> Option<&'a str> {
    cabeceras
        .iter()
        .find(|(k, _)| k.eq_ignore_ascii_case(nombre))
        .map(|(_, v)| v.as_str())
}

/// **La red.** `Err` solo si no se llego a hablar con el servidor (sin red,
/// DNS, TLS, tiempo); el motivo no lleva la direccion ni las cabeceras.
pub trait Transporte: Send + Sync {
    fn pedir(&self, p: &PeticionHttp) -> Result<RespuestaHttp, String>;
}

/// **Lee el cuerpo entero**, como mucho `tope` bytes (`None` si pasa).
pub fn leer_con_tope(r: &mut dyn Read, tope: usize) -> Option<Vec<u8>> {
    let mut v = Vec::new();
    let mut buf = [0u8; 16 * 1024];
    loop {
        match r.read(&mut buf) {
            Ok(0) => return Some(v),
            Ok(n) => {
                v.extend_from_slice(&buf[..n]);
                if v.len() > tope {
                    return None;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            // Un corte a medias: lo que llego (quien llama ve si le vale).
            Err(_) => return Some(v),
        }
    }
}
