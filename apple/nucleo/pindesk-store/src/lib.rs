//! pindesk-store — ver docs/superpowers/specs/2026-08-09-pixpin-pc-master-design.md
//!
//! Este crate no puede contener `unsafe`. Si alguna vez lo necesitara, seria
//! señal de que la frontera de capas se ha roto y hay que arreglar el diseño,
//! no relajar la regla.
#![forbid(unsafe_code)]

pub mod ajustes;
pub mod almacen;
pub mod bandeja;
pub mod barra_inferior;
pub mod cache_previas;
pub mod comandos;
pub mod estado;
pub mod funciones_que_uso;
pub mod grupos_de_trabajo;
pub mod herramientas;
pub mod idioma;
pub mod lo_copiado;
pub mod menu_del_icono;
pub mod regiones;
pub mod rutas;
pub mod textos_formato;
pub mod textos_formulas;

pub use ajustes::{
    Ajustes, Asistente, Atajos, Capturas, ColorTema, ErrorAjustes, EstiloColor, FormatoColor,
    ModoDeIdiomas, ModoNoche, MotorDeVoz, PreferenciaIdioma, Rendimiento, Sincro, Suavizado, Tinta,
    VistaPrincipal, Voz, cargar, guardar,
};
pub use comandos::{CATALOGO, Comando, Descriptor, Enlaces};
pub use idioma::{Catalogo, Idioma, resolver_idioma};
pub use rutas::{NOMBRE_AJUSTES, Ubicacion, resolver};

pub use almacen::{Almacen, ColorGrupo, Entrada, ErrorAlmacen, Grupo, PinGuardado, TipoEntrada};
