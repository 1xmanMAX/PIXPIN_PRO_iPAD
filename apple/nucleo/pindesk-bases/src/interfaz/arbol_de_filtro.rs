//! **El arbol del constructor de filtros** (`ArbolDeFiltro.kt`, PT5,
//! maqueta 03, §6.3): las ediciones que hace la pantalla, puras, para poder
//! probar el limite de niveles sin pintar nada.
//!
//! Un nodo se senala con su **ruta**: los indices desde la raiz (`[]` es la
//! raiz, `[2]` el tercer hijo, `[2, 0]` el primero de ese grupo). Niveles:
//! la raiz es el 1; un grupo dentro de ella, el 2; uno dentro de ese, el 3.
//! Mas no ([`Filtro::PROFUNDIDAD_MAXIMA`]): toda funcion que crearia un
//! nivel 4 devuelve `None` y el arbol no cambia. Tampoco se pasa de
//! [`Filtro::CONDICIONES_MAXIMAS`] condiciones. La raiz es siempre un
//! [`Filtro::Grupo`].

use crate::decimal::Decimal;
use crate::modelo::*;

/// La raiz vacia («todas de estas», sin condiciones).
pub fn vacio() -> Filtro {
    Filtro::Grupo {
        todas: true,
        hijos: Vec::new(),
    }
}

fn hijos(f: &Filtro) -> Option<&Vec<Filtro>> {
    match f {
        Filtro::Grupo { hijos, .. } => Some(hijos),
        Filtro::Condicion { .. } => None,
    }
}

/// Lo que mide de hondo el arbol si se pone `nodo` en un grupo del nivel `nivel`.
fn hondo_con(nivel: usize, nodo: &Filtro) -> usize {
    nivel - 1 + Filtro::profundidad(Some(nodo)).max(1)
}

pub fn nodo<'a>(raiz: &'a Filtro, ruta: &[usize]) -> Option<&'a Filtro> {
    let mut n = raiz;
    for &i in ruta {
        n = hijos(n)?.get(i)?;
    }
    Some(n)
}

/// El nivel del grupo de la ruta (la raiz es 1).
pub fn nivel(ruta: &[usize]) -> usize {
    ruta.len() + 1
}

/// Si el arbol se puede editar aqui: uno mas hondo (llegado de otro aparato)
/// se ensena en solo lectura (§6.3).
pub fn editable(raiz: Option<&Filtro>) -> bool {
    Filtro::profundidad(raiz) <= Filtro::PROFUNDIDAD_MAXIMA
}

/// Si dentro del grupo de `ruta_grupo` cabe otro grupo.
pub fn cabe_grupo_en(ruta_grupo: &[usize]) -> bool {
    nivel(ruta_grupo) < Filtro::PROFUNDIDAD_MAXIMA
}

/// Cambia el nodo de `ruta` por lo que de `f` (nada = quitarlo).
fn cambiar(raiz: &Filtro, ruta: &[usize], f: &dyn Fn(&Filtro) -> Option<Filtro>) -> Option<Filtro> {
    let Some((&i, resto)) = ruta.split_first() else {
        return f(raiz).filter(|n| matches!(n, Filtro::Grupo { .. }));
    };
    let Filtro::Grupo { todas, hijos } = raiz else {
        return None;
    };
    let hijo = hijos.get(i)?;
    let nuevo = if resto.is_empty() {
        f(hijo)
    } else {
        Some(cambiar(hijo, resto, f)?)
    };
    let mut hijos = hijos.clone();
    match nuevo {
        None => {
            hijos.remove(i);
        }
        Some(n) => hijos[i] = n,
    }
    Some(Filtro::Grupo {
        todas: *todas,
        hijos,
    })
}

/// Cambia el grupo de `ruta_grupo` con `f` (que devuelve nada si no se puede).
fn dentro(
    raiz: &Filtro,
    ruta_grupo: &[usize],
    f: &dyn Fn(bool, &[Filtro]) -> Option<Filtro>,
) -> Option<Filtro> {
    let g = nodo(raiz, ruta_grupo)?;
    let Filtro::Grupo { todas, hijos } = g else {
        return None;
    };
    let nuevo = f(*todas, hijos)?;
    if ruta_grupo.is_empty() {
        Some(nuevo)
    } else {
        cambiar(raiz, ruta_grupo, &|_| Some(nuevo.clone()))
    }
}

fn cabe(resultado: Option<Filtro>) -> Option<Filtro> {
    resultado.filter(|r| {
        Filtro::profundidad(Some(r)) <= Filtro::PROFUNDIDAD_MAXIMA
            && Filtro::condiciones(Some(r)) <= Filtro::CONDICIONES_MAXIMAS
    })
}

fn con(todas: bool, hijos: &[Filtro], mas: Filtro) -> Filtro {
    let mut h = hijos.to_vec();
    h.push(mas);
    Filtro::Grupo { todas, hijos: h }
}

pub fn anadir_condicion(raiz: &Filtro, ruta_grupo: &[usize], c: &Filtro) -> Option<Filtro> {
    cabe(dentro(raiz, ruta_grupo, &|t, h| Some(con(t, h, c.clone()))))
}

/// Un grupo nuevo («Alguna de estas», como en la maqueta) con `primera` dentro.
pub fn anadir_grupo(
    raiz: &Filtro,
    ruta_grupo: &[usize],
    primera: &Filtro,
    todas: bool,
) -> Option<Filtro> {
    if !cabe_grupo_en(ruta_grupo) {
        return None;
    }
    let g = Filtro::Grupo {
        todas,
        hijos: vec![primera.clone()],
    };
    cabe(dentro(raiz, ruta_grupo, &|t, h| Some(con(t, h, g.clone()))))
}

pub fn reemplazar(raiz: &Filtro, ruta: &[usize], n: &Filtro) -> Option<Filtro> {
    if !ruta.is_empty() && hondo_con(nivel(&ruta[..ruta.len() - 1]), n) > Filtro::PROFUNDIDAD_MAXIMA
    {
        return None;
    }
    cabe(cambiar(raiz, ruta, &|_| Some(n.clone())))
}

pub fn quitar(raiz: &Filtro, ruta: &[usize]) -> Option<Filtro> {
    if ruta.is_empty() {
        Some(vacio())
    } else {
        cambiar(raiz, ruta, &|_| None)
    }
}

pub fn duplicar(raiz: &Filtro, ruta: &[usize]) -> Option<Filtro> {
    let (&ultimo, padre) = ruta.split_last()?;
    let n = nodo(raiz, ruta)?.clone();
    cabe(dentro(raiz, padre, &|t, h| {
        let mut h = h.to_vec();
        h.insert(ultimo + 1, n.clone());
        Some(Filtro::Grupo { todas: t, hijos: h })
    }))
}

/// Mueve el nodo un puesto (`delta` -1 sube, +1 baja) dentro de su grupo.
pub fn mover(raiz: &Filtro, ruta: &[usize], delta: i32) -> Option<Filtro> {
    let (&i, padre) = ruta.split_last()?;
    dentro(raiz, padre, &|t, h| {
        let j = i as i64 + i64::from(delta);
        if j < 0 || j as usize >= h.len() {
            return None;
        }
        let mut h = h.to_vec();
        let x = h.remove(i);
        h.insert(j as usize, x);
        Some(Filtro::Grupo { todas: t, hijos: h })
    })
}

/// «Convertir en grupo»: la condicion pasa a ser el unico hijo de un grupo
/// nuevo, si cabe un nivel mas.
pub fn convertir_en_grupo(raiz: &Filtro, ruta: &[usize]) -> Option<Filtro> {
    let (_, padre) = ruta.split_last()?;
    let n = nodo(raiz, ruta)?;
    if !matches!(n, Filtro::Condicion { .. }) || !cabe_grupo_en(padre) {
        return None;
    }
    let g = Filtro::Grupo {
        todas: true,
        hijos: vec![n.clone()],
    };
    reemplazar(raiz, ruta, &g)
}

pub fn poner_todas(raiz: &Filtro, ruta_grupo: &[usize], todas: bool) -> Option<Filtro> {
    dentro(raiz, ruta_grupo, &|_, h| {
        Some(Filtro::Grupo {
            todas,
            hijos: h.to_vec(),
        })
    })
}

/// Lo que se guarda en la vista: un filtro vacio es «sin filtro».
pub fn para_guardar(raiz: &Filtro) -> Option<Filtro> {
    hijos(raiz)
        .is_some_and(|h| !h.is_empty())
        .then(|| raiz.clone())
}

// ─────────────────────────────── Operadores por tipo ───────────────────────────────

/// Que control pide el valor de una condicion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseDeOperando {
    Ninguno,
    Texto,
    Numero,
    RangoNumero,
    Opcion,
    Opciones,
    Grupo,
    Fecha,
    Relativa,
    Dias,
    EstaFila,
}

/// **Operadores de cada tipo** (§6.1), en el orden en que se ofrecen; el
/// primero es el de por defecto.
pub fn operadores_de(tipo: TipoProp) -> Vec<Operador> {
    use Operador as O;
    let texto = vec![
        O::Contiene,
        O::NoContiene,
        O::Es,
        O::NoEs,
        O::Empieza,
        O::Termina,
        O::Vacio,
        O::NoVacio,
    ];
    let numero = vec![
        O::Igual,
        O::Distinto,
        O::Mayor,
        O::MayorIgual,
        O::Menor,
        O::MenorIgual,
        O::Entre,
        O::Vacio,
        O::NoVacio,
    ];
    let seleccion = vec![
        O::Es,
        O::NoEs,
        O::AlgunaDe,
        O::NingunaDe,
        O::Vacio,
        O::NoVacio,
    ];
    let fecha = vec![
        O::Es,
        O::Antes,
        O::Despues,
        O::EnOAntes,
        O::EnODespues,
        O::Relativa,
        O::Vacio,
        O::NoVacio,
    ];
    let persona = vec![O::SoyYo, O::Contiene, O::NoContiene, O::Vacio, O::NoVacio];
    use TipoProp as T;
    match tipo {
        T::Titulo | T::Texto | T::Url | T::Correo | T::Telefono | T::Lugar | T::Formula => texto,
        // No guarda valor: no se ofrece para filtrar.
        T::Boton => Vec::new(),
        T::Numero | T::Id | T::Resumen => numero,
        T::Seleccion => seleccion,
        T::Estado => {
            let mut s = seleccion;
            s.push(O::GrupoEs);
            s
        }
        T::Multi => vec![O::Contiene, O::NoContiene, O::TodasDe, O::Vacio, O::NoVacio],
        T::Fecha | T::Creado | T::Editado => fecha,
        T::Persona | T::CreadoPor | T::EditadoPor => persona,
        T::Casilla => vec![O::Marcada, O::NoMarcada],
        T::Archivos => vec![O::NoVacio, O::Vacio, O::Contiene],
        T::Relacion => vec![O::Contiene, O::NoContiene, O::Vacio, O::NoVacio],
    }
}

pub fn clase(tipo: TipoProp, op: Operador) -> ClaseDeOperando {
    use ClaseDeOperando as C;
    use Operador as O;
    use TipoProp as T;
    match op {
        O::Vacio | O::NoVacio | O::Marcada | O::NoMarcada | O::SoyYo => C::Ninguno,
        O::GrupoEs => C::Grupo,
        O::Relativa => C::Relativa,
        O::Entre => C::RangoNumero,
        O::AlgunaDe | O::NingunaDe | O::TodasDe => C::Opciones,
        _ => match tipo {
            T::Numero | T::Id | T::Resumen => C::Numero,
            T::Seleccion | T::Estado => C::Opcion,
            T::Multi => C::Opciones,
            T::Fecha | T::Creado | T::Editado => C::Fecha,
            T::Relacion => C::EstaFila,
            _ => C::Texto,
        },
    }
}

/// La condicion con la que nace una tarjeta para `p`: su primer operador y
/// un valor razonable.
pub fn condicion_por_defecto(p: &Propiedad) -> Filtro {
    let op = operadores_de(p.tipo)[0];
    Filtro::Condicion {
        ruta: RutaProp::de(p.id.clone()),
        op,
        valor: operando_por_defecto(p, op, None),
    }
}

/// Al cambiar de operador se conserva el valor si sirve; si no, uno nuevo.
pub fn operando_por_defecto(
    p: &Propiedad,
    op: Operador,
    antes: Option<&Operando>,
) -> Option<Operando> {
    let primera = p
        .opciones()
        .and_then(|o| o.vivas().first().map(|x| x.id.clone()));
    use ClaseDeOperando as C;
    match clase(p.tipo, op) {
        C::Ninguno => None,
        C::Grupo => Some(match antes {
            Some(g @ Operando::Grupo(_)) => g.clone(),
            _ => Operando::Grupo(GrupoEstado::Hecho),
        }),
        C::Relativa | C::Dias => Some(match antes {
            Some(r @ Operando::FechaRel(..)) => r.clone(),
            _ => Operando::FechaRel(RelativaFecha::ProximosNDias, 7),
        }),
        C::Fecha => Some(match antes {
            Some(r @ Operando::FechaRel(..)) => r.clone(),
            _ => Operando::FechaRel(RelativaFecha::Hoy, 0),
        }),
        C::RangoNumero => Some(match antes {
            Some(r @ Operando::Rango(..)) => r.clone(),
            _ => Operando::Rango(
                Valor::Numero(Decimal::CERO),
                Valor::Numero(Decimal::de_entero(10)),
            ),
        }),
        C::Numero => Some(match antes {
            Some(l @ Operando::Lit(Valor::Numero(_))) => l.clone(),
            _ => Operando::Lit(Valor::Numero(Decimal::CERO)),
        }),
        C::Opcion => match antes {
            Some(l @ Operando::Lit(Valor::Opcion(_))) => Some(l.clone()),
            Some(Operando::Lista(l)) if !l.is_empty() => Some(Operando::Lit(l[0].clone())),
            _ => primera.map(|id| Operando::Lit(Valor::Opcion(id))),
        },
        C::Opciones => Some(match antes {
            Some(l @ Operando::Lista(_)) => l.clone(),
            Some(Operando::Lit(v)) => Operando::Lista(vec![v.clone()]),
            _ => Operando::Lista(primera.map(Valor::Opcion).into_iter().collect()),
        }),
        C::Texto => Some(match antes {
            Some(t @ Operando::Texto(_)) => t.clone(),
            _ => Operando::Texto(String::new()),
        }),
        C::EstaFila => Some(Operando::EstaFila),
    }
}
