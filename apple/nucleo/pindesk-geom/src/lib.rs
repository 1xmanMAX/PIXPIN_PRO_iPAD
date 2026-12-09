//! pindesk-geom — geometria pura, sin una sola llamada al sistema operativo.
//!
//! Aqui vive la aritmetica donde de verdad se cometen errores: el escritorio
//! virtual con DPI mixto, la normalizacion del arrastre, la resolucion del
//! ajuste automatico. Al no depender de Windows ni de la GPU, se prueba en
//! milisegundos y con disposiciones de monitores inventadas que seria
//! carisimo reproducir en hardware.
#![forbid(unsafe_code)]

pub mod ajuste;
/// Los triangulos de un modelo 3D para chocar con ellos (el modo paseo).
pub mod choques;
/// Las coordenadas de un plano de Civil 3D: UTM, datums y georreferencia.
pub mod civil;
/// Las tijeras del visor 3D: la caja de seccion a la vista o escondida.
pub mod corte3d;
/// La escala de Windows de cada monitor: elegir, convertir y reescalar.
pub mod dpi;
/// La zona densa de un plano para encuadrarlo, sin lo suelto lejos.
pub mod encuadre;
/// Mover la vista libre, sin iman al centro (todos los visores).
pub mod libre;
pub mod marco_vivo;
pub mod monitores;
pub mod parrafos;
/// El modo paseo del visor 3D: fantasma y creativo.
pub mod paseo;
pub mod pin_geometria;
pub mod punto;
pub mod rect;
/// Niveles de optimizacion medidos y aprendidos (el 3D y los planos).
pub mod ritmo;
pub mod seleccion;
pub mod seleccion_texto;
/// Acercar el modelo 3D sin ir y venir: la rueda, el pellizco y su camino.
pub mod zoom3d;

pub use ajuste::{Candidato, resolver_ajuste};
pub use monitores::{DisposicionMonitores, Monitor};
pub use parrafos::{LineaTexto, a_texto, agrupar};
pub use pin_geometria::{
    Esquina, esquina_en, iman_de_bordes, recolocar_en_area, redimension_libre,
    redimension_proporcional,
};
pub use punto::Punto;
pub use rect::Rect;
pub use seleccion::{Seleccion, Tirador};
