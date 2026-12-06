//! pindesk-nivel — la politica de rendimiento como funcion pura.
//!
//! Este crate decide en que nivel corre la aplicacion (`Completo` o `Ligero`)
//! y con que presupuesto de recursos, a partir de los `Hechos` del equipo.
//! No sabe recogerlos: eso es hablar con Windows y vive en `pindesk_shell`.
//! Separar la recogida (L1) de la decision (L0) permite probar la politica
//! con equipos inventados que seria carisimo tener delante: la maquina suelo,
//! una VM con WARP, un sobremesa con VRAM de sobra.
//!
//! Diseno: docs/superpowers/specs/2026-08-31-rendimiento-equipos-modestos-design.md
#![forbid(unsafe_code)]

pub mod cache_por_peso;
pub mod gama;
pub mod hechos;
pub mod lru_por_peso;
pub mod mapas_de_vista;
pub mod nivel;
/// Mapas de bits para volver a usar (las vistas previas del chat).
pub mod pool_de_mapas;
/// A Windows le falta memoria: el aviso y quien lo atiende.
pub mod presion;
pub mod presupuesto;
pub mod releible;

pub use cache_por_peso::CachePorPeso;
pub use gama::{Fuerza, Gama};
pub use hechos::{FL_11_0, GIB, Hechos};
pub use lru_por_peso::LruPorPeso;
pub use nivel::{Decision, Nivel, Preferencia, Razon, decidir};
pub use pool_de_mapas::PoolDeMapas;
pub use presupuesto::{Presupuesto, divisor_de_caches};
pub use releible::Releible;
