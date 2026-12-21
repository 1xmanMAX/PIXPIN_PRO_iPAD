//! **Filtro de los resumenes** («contar donde Estado no es Hecho», §7.6):
//! el filtro del motor de consultas de PT3
//! ([`crate::consultas::MotorDeConsultasColumnar::filtrar_filas`], §6.1–6.3),
//! con las formulas de este motor. Se puede cambiar por otro con
//! [`super::FiltradorDeFilas`].

use super::{Contexto, MotorDeFormulas};
use crate::consultas::semantica::tipo_por_extension;
use crate::modelo::*;

/// Las filas de `filas` que cumplen `filtro` en la base `base`.
pub(crate) fn filtrar<'f>(
    motor: &MotorDeFormulas,
    filtro: &Filtro,
    base: &Base,
    filas: Vec<&'f Fila>,
    ctx: &Contexto,
) -> Vec<&'f Fila> {
    crate::consultas::motor::filtrar_con(
        motor,
        &motor.formateador,
        &tipo_por_extension,
        filtro,
        base,
        filas,
        ctx,
    )
}
