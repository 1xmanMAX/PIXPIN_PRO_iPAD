//! **La configuracion de una RELACION y de un Rollup** en el editor de
//! propiedad (`ConfiguracionDeRelaciones.kt`, Android 0.288.1), lo puro.

use crate::modelo::*;

/// La relacion `c` hacia otra base. Solo en una propiedad que aun no es una
/// relacion guardada: las filas ya relacionadas son de la base de antes.
pub fn con_destino(c: &ConfigProp, a: &IdBase) -> ConfigProp {
    match c {
        ConfigProp::Relacion {
            varias,
            limite_misma_base,
            ..
        } => ConfigProp::Relacion {
            destino: a.clone(),
            varias: *varias,
            duenia: true,
            inversa: None,
            limite_misma_base: *limite_misma_base,
        },
        c => c.clone(),
    }
}

/// Las relaciones de `b` por las que puede ir un rollup.
pub fn relaciones(b: &Base) -> Vec<&Propiedad> {
    b.vivas()
        .into_iter()
        .filter(|p| p.tipo == TipoProp::Relacion)
        .collect()
}

/// Las propiedades de la otra base que se pueden resumir. Un rollup de otro
/// rollup no se ofrece (el motor no los encadena); un boton no tiene valor.
pub fn resumibles(destino: &Base) -> Vec<&Propiedad> {
    destino
        .vivas()
        .into_iter()
        .filter(|p| !matches!(p.tipo, TipoProp::Resumen | TipoProp::Boton))
        .collect()
}

/// Los calculos que tienen sentido para una propiedad de la otra base (nada:
/// las filas mismas).
pub fn funciones(t: Option<TipoProp>) -> Vec<FuncionResumen> {
    use FuncionResumen as F;
    use TipoProp as T;
    let Some(t) = t else {
        return vec![F::Contar];
    };
    let mut l = vec![
        F::Mostrar,
        F::Contar,
        F::ContarValores,
        F::ContarVacias,
        F::Distintos,
    ];
    l.extend_from_slice(match t {
        T::Numero => &[F::Suma, F::Media, F::Mediana, F::Min, F::Max],
        T::Formula => &[F::Suma, F::Media, F::Min, F::Max],
        T::Fecha | T::Creado | T::Editado => &[F::Min, F::MasReciente, F::RangoFechas],
        T::Casilla => &[F::Marcadas, F::PctMarcadas],
        T::Estado => &[F::PctGrupoHecho],
        _ => &[],
    });
    l
}

/// El rollup por otra relacion: cuenta sus filas.
pub fn rollup_de(relacion: &IdProp) -> ConfigProp {
    ConfigProp::Resumen {
        relacion: relacion.clone(),
        propiedad: None,
        funcion: FuncionResumen::Contar,
        filtro: None,
    }
}

/// El rollup sobre otra propiedad (nada: las filas), con el calculo de antes
/// si le vale. El filtro que tuviera se queda.
pub fn con_propiedad(c: &ConfigProp, p: Option<&Propiedad>) -> ConfigProp {
    let ConfigProp::Resumen {
        relacion,
        propiedad,
        funcion,
        filtro,
    } = c
    else {
        return c.clone();
    };
    let nueva = match p {
        None => FuncionResumen::Contar,
        Some(p) if propiedad.is_some() && funciones(Some(p.tipo)).contains(funcion) => *funcion,
        Some(p) if p.tipo == TipoProp::Numero => FuncionResumen::Suma,
        Some(_) => FuncionResumen::Mostrar,
    };
    ConfigProp::Resumen {
        relacion: relacion.clone(),
        propiedad: p.map(|p| p.id.clone()),
        funcion: nueva,
        filtro: filtro.clone(),
    }
}

pub fn con_funcion(c: &ConfigProp, f: FuncionResumen) -> ConfigProp {
    let mut c = c.clone();
    if let ConfigProp::Resumen { funcion, .. } = &mut c {
        *funcion = f;
    }
    c
}
