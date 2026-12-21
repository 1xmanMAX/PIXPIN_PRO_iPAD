//! **Adjuntos pesados, a demanda** (`ademanda1`; Android
//! `sincro/DescargaADemanda.kt` y `docs/sincronizacion-a-demanda.md`, con
//! los arreglos de las tres verificaciones y §14).
//!
//! Lo que hace el PC, el primer paso de §8 del documento de Android:
//!
//! - **Dice su politica en el saludo** (`Hola.descarga`): **«Todos»** (el
//!   valor por omision que pide §7 para el PC: es la copia que protege de la
//!   unica copia). Asi un Android que dirige le sigue mandando todo, como
//!   antes, y ya sabe que el PC habla `ademanda1`.
//! - **Contesta `ademanda_copias`**: cuantos aparatos mas del grupo (sin
//!   contar a quien pregunta) tienen acordada esa misma version, contando
//!   solo a los vistos en los ultimos [`DIAS_PARA_CONTAR`] dias (W1, sin
//!   copias «fantasma»). Con eso el movil sabe si lo que deja a demanda
//!   esta en una sola copia (la replica minima).
//! - **Contesta `ademanda_ofrezco`** con `{}`. Con la politica «Todos» nadie
//!   deberia ofrecerle nada (se le manda); si llega, no hay registro de
//!   pendientes en el PC todavia y el archivo llegara en la vuelta siguiente
//!   que el PC dirija (trae todo).
//!
//! Solo con quien lo dijo y dentro del grupo (a una persona de un chat
//! compartido, «No sé qué es», como antes). `VERSION` no cambia.
//!
//! Lo que **no** hace aun (ver `docs/almacen-sqlite-windows.md`): aplicar
//! la politica del otro al dirigir (ofrecer en vez de mandar lo que un movil
//! no baja solo), el registro de pendientes, la cola y el boton de
//! descarga y los PDF y fotos de lienzo a demanda (§14.1, apagados tambien
//! en Android). La variante de pantalla (`variante1`, encendida en Android)
//! si: el PC la sirve ([`crate::variantes`]).

use serde::{Deserialize, Serialize};

use crate::disco::Disco;

/// La capacidad.
pub const CAPACIDAD: &str = "ademanda1";
/// `{"t":"ademanda_copias","chat":C,"rutas":[…]}` → `tengo`: un numero por
/// ruta, en su orden.
pub const COPIAS: &str = "ademanda_copias";
/// `{"t":"ademanda_ofrezco","chat":C,"archivos":[…]}` → `{}`.
pub const OFREZCO: &str = "ademanda_ofrezco";
/// Hasta cuantos archivos por aviso o rutas por pregunta.
pub const OFRECIDOS_POR_AVISO: usize = 200;
/// «Todos» (`Long.MAX_VALUE`).
pub const TODOS: i64 = i64::MAX;
/// Los dias sin ver a un aparato que hacen que lo acordado con el deje de
/// contar como copia (los mismos que para proponer quitarlo).
pub const DIAS_PARA_CONTAR: i64 = crate::quitar_aparatos::DIAS_SIN_USO as i64;

/// **Lo que un aparato baja solo** por esta conexion (bytes), como va en el
/// saludo (`DescargaADemanda.Politica`). Quien no dice `voz` ni `fotos`:
/// como `tope`; `prefijo` 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Politica {
    pub tope: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fotos: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voz: Option<i64>,
    #[serde(default, skip_serializing_if = "es_cero")]
    pub prefijo: i64,
}

fn es_cero(n: &i64) -> bool {
    *n == 0
}

impl Politica {
    /// La del PC: todo baja solo.
    pub fn del_pc() -> Politica {
        Politica {
            tope: TODOS,
            fotos: Some(TODOS),
            voz: None,
            prefijo: 0,
        }
    }
}

/// **Si lo acordado con `aparato` cuenta como una copia** (W1): solo si se
/// le vio en los ultimos [`DIAS_PARA_CONTAR`] dias. Ante la duda (nunca
/// visto, reloj raro), no cuenta.
pub fn cuenta_como_copia<D: Disco + ?Sized>(d: &D, aparato: &str, ahora: i64) -> bool {
    let visto = d.visto_por_ultima_vez(aparato);
    visto > 0 && ahora - visto >= 0 && ahora - visto < DIAS_PARA_CONTAR * 86_400_000
}

/// **Cuantos aparatos mas tienen confirmado `rel` con la version
/// `resumen`**: los del grupo, sin este ni `sin` (quien pregunta), con los
/// que lo acordado de ese chat nombra esa misma version y que cuentan como
/// copia. No lee el archivo.
pub fn copias_de<D: Disco + ?Sized>(
    d: &D,
    chat: &str,
    rel: &str,
    resumen: &str,
    sin: Option<&str>,
    ahora: i64,
) -> usize {
    let Ok(id) = d.identidad() else {
        return 0;
    };
    id.miembros
        .iter()
        .filter(|m| m.id != id.yo.id && Some(m.id.as_str()) != sin)
        .filter(|m| {
            d.base(&m.id, chat)
                .is_some_and(|b| b.archivos.obtener(rel) == Some(resumen))
        })
        .filter(|m| cuenta_como_copia(d, &m.id, ahora))
        .count()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_politica_del_pc_en_el_saludo() {
        let t = serde_json::to_string(&Politica::del_pc()).unwrap();
        assert_eq!(
            t,
            r#"{"tope":9223372036854775807,"fotos":9223372036854775807}"#
        );
        // La de un movil, con lo que no conoce: se lee igual.
        let p: Politica = serde_json::from_str(
            r#"{"tope":5242880,"fotos":15728640,"voz":5242880,"prefijo":2097152,"otro":1}"#,
        )
        .unwrap();
        assert_eq!(p.tope, 5_242_880);
        assert_eq!(p.prefijo, 2_097_152);
    }
}
