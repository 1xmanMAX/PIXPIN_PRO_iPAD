//! **Plantillas de fila** (`PlantillasDeFila.kt`, §10.3). Puro: calcula
//! operaciones, no escribe; todo va por `EstadoDeBase::aplicar` y entra en
//! deshacer. Borrar deja la marca `borrada` (los ids no se reutilizan).

use std::collections::BTreeMap;

use crate::fecha::{Dia, Hora, Instante};
use crate::interfaz::cuerpo;
use crate::modelo::*;
use crate::orden;
use crate::repositorio::Azar;
use crate::servicios::{CambioEsquema, Operacion};

/// Con que se resuelven los valores relativos al crear la fila: «Hoy»,
/// «Ahora», «Yo» y «Esta pagina» (la fila desde la que se crea, si hay).
#[derive(Clone, Debug)]
pub struct ContextoDePlantilla {
    pub hoy: Dia,
    pub hora: Hora,
    pub yo: Option<RefPersona>,
    pub pagina: Option<IdFila>,
}

/// Quien soy, como persona de una fila (para «Yo»).
pub fn persona_de(yo: &std::collections::BTreeSet<String>) -> Option<RefPersona> {
    let id = yo.iter().next()?;
    let nombre = id.split_once(':').map_or(id.as_str(), |(_, n)| n);
    Some(RefPersona::nueva(id, nombre))
}

pub const ETIQUETA_BORRAR: &str = "plantilla:borrar";
const ALFABETO: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Las vivas, por su orden.
pub fn vivas(base: &Base) -> Vec<&Plantilla> {
    let mut l: Vec<&Plantilla> = base
        .plantillas
        .iter()
        .filter(|p| p.borrada.is_none())
        .collect();
    l.sort_by(|a, b| a.orden.cmp(&b.orden).then_with(|| a.id.cmp(&b.id)));
    l
}

pub fn de<'a>(base: &'a Base, id: Option<&str>) -> Option<&'a Plantilla> {
    let id = id?;
    vivas(base).into_iter().find(|p| p.id == id)
}

/// La de por defecto de `vista`, si sigue viva.
pub fn por_defecto<'a>(base: &'a Base, vista: Option<&Vista>) -> Option<&'a Plantilla> {
    de(base, vista.and_then(|v| v.plantilla_por_defecto.as_deref()))
}

/// Los valores de `p` ya resueltos para una fila nueva (sin las
/// propiedades borradas o de solo lectura).
pub fn valores(base: &Base, p: &Plantilla, cx: &ContextoDePlantilla) -> BTreeMap<IdProp, Valor> {
    p.valores
        .iter()
        .filter_map(|(id, vp)| {
            let prop = base
                .propiedad(id)
                .filter(|x| x.borrada.is_none() && !x.tipo.es_de_solo_lectura())?;
            Some((id.clone(), resolver(prop, vp, cx)?))
        })
        .collect()
}

pub fn resolver(p: &Propiedad, vp: &ValorPlantilla, cx: &ContextoDePlantilla) -> Option<Valor> {
    match vp {
        ValorPlantilla::Fijo(v) => Some(v.clone()),
        ValorPlantilla::Hoy => {
            (p.tipo == TipoProp::Fecha).then(|| Valor::fecha(Instante::dia(cx.hoy)))
        }
        ValorPlantilla::Ahora => {
            if p.tipo != TipoProp::Fecha {
                return None;
            }
            let con_hora = matches!(p.config, ConfigProp::Fecha { con_hora: true, .. });
            Some(Valor::fecha(if con_hora {
                Instante::con_hora(cx.hoy, Hora::hm(cx.hora.hora, cx.hora.minuto), None)
            } else {
                Instante::dia(cx.hoy)
            }))
        }
        ValorPlantilla::Yo => (p.tipo == TipoProp::Persona)
            .then(|| cx.yo.clone().map(|y| Valor::Personas(vec![y])))
            .flatten(),
        ValorPlantilla::EstaPagina => (p.tipo == TipoProp::Relacion)
            .then(|| cx.pagina.clone().map(|f| Valor::Relacion([f].into())))
            .flatten(),
    }
}

/// La operacion que crea una fila con `plantilla` (o en blanco). `extra`
/// manda: son los valores que fija la vista donde se pulso «+».
pub fn crear(
    base: &Base,
    plantilla: Option<&Plantilla>,
    extra: &BTreeMap<IdProp, Valor>,
    cx: &ContextoDePlantilla,
) -> Operacion {
    let mut v = plantilla.map(|p| valores(base, p, cx)).unwrap_or_default();
    for (k, x) in extra {
        let junto = juntar(v.remove(k), x.clone());
        v.insert(k.clone(), junto);
    }
    Operacion::CrearFila {
        base: base.id.clone(),
        valores: v,
        cuerpo: plantilla
            .map(|p| cuerpo::ordenado(p.cuerpo.clone()))
            .unwrap_or_default(),
        plantilla: plantilla.map(|p| p.id.clone()),
        id: None,
        marca: None,
        padre: None,
    }
}

/// Un valor de la vista sobre uno de la plantilla: los de conjunto se suman.
fn juntar(a: Option<Valor>, b: Valor) -> Valor {
    match (a, b) {
        (Some(Valor::Relacion(x)), Valor::Relacion(y)) => {
            Valor::Relacion(x.union(&y).cloned().collect())
        }
        (Some(Valor::Opciones(x)), Valor::Opciones(y)) => {
            Valor::Opciones(x.union(&y).cloned().collect())
        }
        (Some(Valor::Personas(mut x)), Valor::Personas(y)) => {
            for p in y {
                if !x.iter().any(|q| q.id == p.id) {
                    x.push(p);
                }
            }
            Valor::Personas(x)
        }
        (_, b) => b,
    }
}

pub fn nuevo_id(base: &Base, azar: &mut Azar) -> String {
    loop {
        let id: String = (0..6)
            .map(|_| ALFABETO[azar.siguiente(ALFABETO.len())] as char)
            .collect();
        if !base.plantillas.iter().any(|p| p.id == id) {
            return id;
        }
    }
}

fn orden_al_final(base: &Base) -> Orden {
    orden::despues(base.plantillas.iter().map(|p| &p.orden).max())
}

/// Una plantilla nueva, vacia o sacada de una fila («Guardar como
/// plantilla»: sus valores fijos, sin el titulo, y su cuerpo).
pub fn nueva(base: &Base, nombre: &str, azar: &mut Azar, desde: Option<&Fila>) -> Plantilla {
    let valores = desde
        .map(|f| {
            f.valores
                .iter()
                .filter(|(id, _)| {
                    base.propiedad(id).is_some_and(|p| {
                        p.borrada.is_none()
                            && !p.tipo.es_de_solo_lectura()
                            && p.tipo != TipoProp::Titulo
                    })
                })
                .map(|(k, v)| (k.clone(), ValorPlantilla::Fijo(v.clone())))
                .collect()
        })
        .unwrap_or_default();
    Plantilla {
        id: nuevo_id(base, azar),
        nombre: nombre.into(),
        valores,
        cuerpo: desde
            .map(|f| cuerpo::visibles(&f.cuerpo))
            .unwrap_or_default(),
        orden: orden_al_final(base),
        borrada: None,
        resto: None,
    }
}

pub fn poner(base: &Base, p: Plantilla) -> Operacion {
    Operacion::EditarEsquema {
        base: base.id.clone(),
        cambio: CambioEsquema::PonerPlantilla(Box::new(p)),
    }
}

pub fn renombrar(base: &Base, p: &Plantilla, nombre: &str) -> Operacion {
    poner(
        base,
        Plantilla {
            nombre: nombre.into(),
            ..p.clone()
        },
    )
}

pub fn duplicar(base: &Base, p: &Plantilla, nombre: &str, azar: &mut Azar) -> Operacion {
    poner(
        base,
        Plantilla {
            id: nuevo_id(base, azar),
            nombre: nombre.into(),
            orden: orden_al_final(base),
            borrada: None,
            ..p.clone()
        },
    )
}

/// Borrar = marca de borrado; si era la de por defecto de alguna vista,
/// deja de serlo (un solo paso de deshacer).
pub fn borrar(base: &Base, p: &Plantilla, ahora: i64) -> Operacion {
    let mut ops = vec![poner(
        base,
        Plantilla {
            borrada: Some(ahora),
            ..p.clone()
        },
    )];
    for v in base.vistas_vivas() {
        if v.plantilla_por_defecto.as_deref() == Some(p.id.as_str()) {
            ops.push(marcar_por_defecto(base, v, None));
        }
    }
    if ops.len() == 1 {
        ops.remove(0)
    } else {
        Operacion::Lote {
            base: base.id.clone(),
            ops,
            etiqueta: ETIQUETA_BORRAR.into(),
        }
    }
}

/// La marca (o la quita, con nada) como la de por defecto de `vista`.
pub fn marcar_por_defecto(base: &Base, vista: &Vista, id: Option<&str>) -> Operacion {
    let mut v = vista.clone();
    v.plantilla_por_defecto = id.map(str::to_string);
    Operacion::EditarVista {
        base: base.id.clone(),
        id: v.id.clone(),
        vista: Some(Box::new(v)),
    }
}

/// Un valor relativo o fijo para `prop` (nada = quitarlo).
pub fn con_valor(p: &Plantilla, prop: &IdProp, v: Option<ValorPlantilla>) -> Plantilla {
    let mut r = p.clone();
    match v {
        Some(v) => {
            r.valores.insert(prop.clone(), v);
        }
        None => {
            r.valores.remove(prop);
        }
    }
    r
}

/// Que relativos tienen sentido para cada tipo.
pub fn relativos_para(p: &Propiedad) -> Vec<ValorPlantilla> {
    match p.tipo {
        TipoProp::Fecha => vec![ValorPlantilla::Hoy, ValorPlantilla::Ahora],
        TipoProp::Persona => vec![ValorPlantilla::Yo],
        TipoProp::Relacion => vec![ValorPlantilla::EstaPagina],
        _ => Vec::new(),
    }
}

/// «4 propiedades y 4 secciones»: los valores que pone y las secciones de
/// su cuerpo.
pub fn resumen(base: &Base, p: &Plantilla) -> (usize, usize) {
    let props = p
        .valores
        .keys()
        .filter(|id| base.propiedad(id).is_some_and(|x| x.borrada.is_none()))
        .count();
    let secciones = p
        .cuerpo
        .iter()
        .filter(|b| match &b.clase {
            ClaseBloque::VistaEnlazada { .. }
            | ClaseBloque::Medio { .. }
            | ClaseBloque::Subpagina { .. } => true,
            ClaseBloque::Texto { estilo, .. } => matches!(
                estilo,
                EstiloTexto::Titulo1 | EstiloTexto::Titulo2 | EstiloTexto::Titulo3
            ),
            _ => false,
        })
        .count();
    (props, secciones)
}
