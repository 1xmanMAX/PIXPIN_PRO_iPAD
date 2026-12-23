//! **El editor de las acciones de un BOTON** (`ConfiguracionDeBoton.kt`), lo
//! puro: que se puede poner, con que empieza cada accion y como cambia la
//! lista. La hoja solo lo pinta.

use std::collections::BTreeMap;

use crate::decimal::Decimal;
use crate::modelo::*;

/// Lo que admite el texto de un boton.
pub const TEXTO_MAX: usize = 60;

/// Donde esta un valor dentro de las acciones: la accion y, si crea una fila,
/// la propiedad de la fila nueva.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Ruta {
    pub accion: usize,
    pub prop: Option<IdProp>,
}

impl Ruta {
    pub fn de(accion: usize) -> Ruta {
        Ruta { accion, prop: None }
    }
    pub fn en(accion: usize, prop: IdProp) -> Ruta {
        Ruta {
            accion,
            prop: Some(prop),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseDeAccion {
    Poner,
    Crear,
    Abrir,
}

/// Lo que se ofrece para el valor de una propiedad.
#[derive(Clone, Debug, PartialEq)]
pub enum Eleccion {
    Hoy,
    Ahora,
    Yo,
    EstaFila,
    /// Escribirlo en un campo.
    Escribir,
    Opcion(IdOpcion, String),
    Marcada,
    /// Una fila de la base relacionada: se elige de la lista de la pantalla.
    Filas,
    Vaciar,
}

/// Las propiedades en las que un boton puede poner algo (los archivos se
/// adjuntan a mano; la relacion inversa se calcula).
pub fn ponibles(b: &Base) -> Vec<&Propiedad> {
    b.vivas()
        .into_iter()
        .filter(|p| {
            !p.tipo.es_de_solo_lectura()
                && p.tipo != TipoProp::Archivos
                && !matches!(p.config, ConfigProp::Relacion { duenia: false, .. })
        })
        .collect()
}

fn a_esta(p: &Propiedad, esta_base: &IdBase) -> bool {
    matches!(&p.config, ConfigProp::Relacion { destino, .. } if destino == esta_base)
}

/// Con que empieza un valor nuevo: algo que ya funciona sin tocar nada mas
/// (hoy, marcada, una opcion…) o, si no hay, sin elegir.
pub fn valor_inicial(p: &Propiedad, esta_base: &IdBase, en_esta_fila: bool) -> ValorPlantilla {
    use TipoProp as T;
    let vivas = p.opciones().map(|o| o.vivas()).unwrap_or_default();
    ValorPlantilla::Fijo(match p.tipo {
        T::Fecha => return ValorPlantilla::Hoy,
        T::Persona => return ValorPlantilla::Yo,
        T::Relacion if a_esta(p, esta_base) && !en_esta_fila => return ValorPlantilla::EstaPagina,
        T::Relacion => Valor::Relacion(Default::default()),
        T::Casilla => Valor::Casilla(true),
        T::Numero => Valor::Numero(Decimal::de_entero(1)),
        T::Multi => Valor::Opciones(vivas.first().map(|o| o.id.clone()).into_iter().collect()),
        T::Seleccion | T::Estado => match vivas.last() {
            Some(o) => Valor::Opcion(o.id.clone()),
            None => Valor::Opciones(Default::default()),
        },
        _ => Valor::Texto(String::new()),
    })
}

/// Una accion nueva; nada si en la base no hay con que.
pub fn nueva(clase: ClaseDeAccion, b: &Base) -> Option<AccionDeBoton> {
    match clase {
        ClaseDeAccion::Poner => {
            let l = ponibles(b);
            let p = l
                .iter()
                .find(|p| p.tipo != TipoProp::Titulo)
                .or(l.first())?;
            Some(AccionDeBoton::Poner {
                prop: p.id.clone(),
                v: Some(valor_inicial(p, &b.id, true)),
            })
        }
        ClaseDeAccion::Crear => Some(AccionDeBoton::CrearFila {
            base: None,
            valores: BTreeMap::new(),
        }),
        ClaseDeAccion::Abrir => b
            .vivas()
            .into_iter()
            .find(|p| p.tipo == TipoProp::Url)
            .map(|p| AccionDeBoton::Abrir(p.id.clone())),
    }
}

/// La propiedad y el valor de `r` (nada en el valor = vaciar).
pub fn valor<'a>(
    l: &'a [AccionDeBoton],
    r: &'a Ruta,
) -> Option<(&'a IdProp, Option<&'a ValorPlantilla>)> {
    match (l.get(r.accion)?, &r.prop) {
        (AccionDeBoton::Poner { prop, v }, None) => Some((prop, v.as_ref())),
        (AccionDeBoton::CrearFila { valores, .. }, Some(p)) => {
            valores.get_key_value(p).map(|(k, v)| (k, Some(v)))
        }
        _ => None,
    }
}

/// Cambia el valor de `r`. Vaciar solo vale en la fila del boton: en una
/// nueva es no ponerlo.
pub fn poner(l: &mut [AccionDeBoton], r: &Ruta, nuevo: Option<ValorPlantilla>) {
    match (l.get_mut(r.accion), &r.prop) {
        (Some(AccionDeBoton::Poner { v, .. }), None) => *v = nuevo,
        (Some(AccionDeBoton::CrearFila { valores, .. }), Some(p)) => match nuevo {
            Some(v) => {
                valores.insert(p.clone(), v);
            }
            None => {
                valores.remove(p);
            }
        },
        _ => {}
    }
}

/// Otra propiedad en `r`, con su valor inicial. Devuelve donde queda.
pub fn cambiar_propiedad(
    l: &mut [AccionDeBoton],
    r: &Ruta,
    p: &Propiedad,
    esta_base: &IdBase,
) -> Ruta {
    let inicial = |en_esta| valor_inicial(p, esta_base, en_esta);
    match (l.get_mut(r.accion), &r.prop) {
        (Some(AccionDeBoton::Poner { prop, v }), None) if *prop != p.id => {
            *prop = p.id.clone();
            *v = Some(inicial(true));
        }
        (Some(AccionDeBoton::CrearFila { valores, .. }), Some(antes))
            if *antes != p.id && !valores.contains_key(&p.id) =>
        {
            valores.remove(antes);
            valores.insert(p.id.clone(), inicial(false));
            return Ruta::en(r.accion, p.id.clone());
        }
        _ => {}
    }
    r.clone()
}

/// Sube (-1) o baja (+1) una accion.
pub fn mover(l: &mut [AccionDeBoton], i: usize, delta: i32) {
    if let Some(j) = i.checked_add_signed(delta as isize)
        && i < l.len()
        && j < l.len()
    {
        l.swap(i, j);
    }
}

/// Un valor mas para la fila que crea la accion `i`: la primera propiedad de
/// `destino` que aun no tiene. Nada si ya estan todas.
pub fn anadir_valor(
    l: &mut [AccionDeBoton],
    i: usize,
    destino: &Base,
    esta_base: &IdBase,
) -> Option<Ruta> {
    let Some(AccionDeBoton::CrearFila { valores, .. }) = l.get_mut(i) else {
        return None;
    };
    let p = ponibles(destino)
        .into_iter()
        .find(|p| !valores.contains_key(&p.id))?;
    valores.insert(p.id.clone(), valor_inicial(p, esta_base, false));
    Some(Ruta::en(i, p.id.clone()))
}

/// En que base crea la fila la accion `i`; al cambiarla, sus valores eran de
/// la otra.
pub fn cambiar_base(l: &mut [AccionDeBoton], i: usize, nueva: &IdBase, esta_base: &IdBase) {
    if let Some(AccionDeBoton::CrearFila { base, valores }) = l.get_mut(i) {
        let nueva = (nueva != esta_base).then(|| nueva.clone());
        if *base != nueva {
            *base = nueva;
            valores.clear();
        }
    }
}

/// Las elecciones para el valor de `p`. `en_esta_fila`: es de la fila del
/// boton (se puede vaciar) y no de una nueva.
pub fn elecciones(p: &Propiedad, en_esta_fila: bool, esta_base: &IdBase) -> Vec<Eleccion> {
    use TipoProp as T;
    let mut l = Vec::new();
    match p.tipo {
        T::Fecha => {
            l.push(Eleccion::Hoy);
            if matches!(p.config, ConfigProp::Fecha { con_hora: true, .. }) {
                l.push(Eleccion::Ahora);
            }
            l.push(Eleccion::Escribir);
        }
        T::Persona => l.extend([Eleccion::Yo, Eleccion::Escribir]),
        T::Casilla => l.push(Eleccion::Marcada),
        T::Seleccion | T::Estado | T::Multi => l.extend(
            p.opciones()
                .map(|o| o.vivas())
                .unwrap_or_default()
                .into_iter()
                .map(|o| Eleccion::Opcion(o.id.clone(), o.nombre.clone())),
        ),
        T::Relacion => {
            if !en_esta_fila && a_esta(p, esta_base) {
                l.push(Eleccion::EstaFila);
            }
            l.push(Eleccion::Filas);
        }
        _ => l.push(Eleccion::Escribir),
    }
    if en_esta_fila {
        l.push(Eleccion::Vaciar);
    }
    l
}

/// Lo que se pone al elegir `e` teniendo `actual` (en «Varias», una opcion
/// se suma o se quita). Nada = vaciar.
pub fn elegido(
    p: &Propiedad,
    e: &Eleccion,
    actual: Option<&ValorPlantilla>,
) -> Option<ValorPlantilla> {
    Some(match e {
        Eleccion::Hoy => ValorPlantilla::Hoy,
        Eleccion::Ahora => ValorPlantilla::Ahora,
        Eleccion::Yo => ValorPlantilla::Yo,
        Eleccion::EstaFila => ValorPlantilla::EstaPagina,
        Eleccion::Vaciar => return None,
        Eleccion::Marcada => ValorPlantilla::Fijo(Valor::Casilla(true)),
        Eleccion::Opcion(id, _) if p.tipo == TipoProp::Multi => {
            let mut s = match actual {
                Some(ValorPlantilla::Fijo(Valor::Opciones(s))) => s.clone(),
                _ => Default::default(),
            };
            if !s.remove(id) {
                s.insert(id.clone());
            }
            ValorPlantilla::Fijo(Valor::Opciones(s))
        }
        Eleccion::Opcion(id, _) => ValorPlantilla::Fijo(Valor::Opcion(id.clone())),
        Eleccion::Escribir | Eleccion::Filas => match actual {
            Some(f @ ValorPlantilla::Fijo(_)) => f.clone(),
            _ if *e == Eleccion::Filas => ValorPlantilla::Fijo(Valor::Relacion(Default::default())),
            _ => ValorPlantilla::Fijo(Valor::Texto(String::new())),
        },
    })
}

/// Si `e` es lo que esta puesto.
pub fn puesta(e: &Eleccion, actual: Option<&ValorPlantilla>) -> bool {
    use ValorPlantilla as V;
    match (e, actual) {
        (Eleccion::Vaciar, None)
        | (Eleccion::Hoy, Some(V::Hoy))
        | (Eleccion::Ahora, Some(V::Ahora))
        | (Eleccion::Yo, Some(V::Yo))
        | (Eleccion::EstaFila, Some(V::EstaPagina))
        | (Eleccion::Escribir | Eleccion::Filas, Some(V::Fijo(_)))
        | (Eleccion::Marcada, Some(V::Fijo(Valor::Casilla(true)))) => true,
        (Eleccion::Opcion(id, _), Some(V::Fijo(Valor::Opcion(x)))) => id == x,
        (Eleccion::Opcion(id, _), Some(V::Fijo(Valor::Opciones(s)))) => s.contains(id),
        _ => false,
    }
}

/// Si el valor se escribe en un campo (con el fijo puesto).
pub fn se_escribe(p: &Propiedad, v: Option<&ValorPlantilla>) -> bool {
    matches!(v, Some(ValorPlantilla::Fijo(_)))
        && !p.tipo.usa_opciones()
        && !matches!(p.tipo, TipoProp::Casilla | TipoProp::Relacion)
}
