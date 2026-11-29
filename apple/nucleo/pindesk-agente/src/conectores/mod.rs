//! **Los conectores del agente** (Android `agente/conectores/`, `751dab1a`;
//! `docs/mcp.md`): servidores MCP remotos (Google Drive, Notion, GitHub,
//! Linear o uno propio) cuyas herramientas usa la pildora.
//!
//! - [`cliente`]: el cliente MCP propio por Streamable HTTP, las dos epocas
//!   del protocolo, JSON y SSE, `x-mcp-header` y los topes.
//! - [`oauth`]: OAuth 2.1 con PKCE, registro dinamico y la vuelta a
//!   `http://127.0.0.1:<puerto>/` (RFC 8252).
//! - [`conector`]: lo que se guarda de cada uno (sin su secreto).
//! - [`acciones`]: sus herramientas como acciones del agente, lo que se
//!   pregunta y como va el resultado al modelo.
//! - [`transporte`]: la red, que pone la app (en Windows, WinHTTP); asi
//!   todo esto se prueba en Linux.
//!
//! Lo que guarda la lista y los secretos (cifrados con DPAPI) y la pantalla
//! de Ajustes son de la app: `apps/pindesk/src/conectores.rs`.

pub mod acciones;
pub mod cliente;
pub mod conector;
pub mod oauth;
pub mod transporte;
pub mod url;

pub use acciones::{AccionDeConector, es_de_conector};
pub use cliente::{ClienteMcp, Credencial, Desafio, ErrorMcp, HerramientaMcp, ResultadoMcp};
pub use conector::{Auth, Conector};
pub use transporte::{PeticionHttp, RespuestaHttp, Transporte};
