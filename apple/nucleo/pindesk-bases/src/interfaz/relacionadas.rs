//! **Las otras bases que necesita la que esta abierta**, ya leidas: para los
//! titulos de sus relaciones y para calcular sus formulas y rollups en la
//! tabla, los filtros, el orden y la pagina de la fila (`basesDeLosCalculados`
//! de `EstadoDeBase.kt`, Android 0.288.1).
//!
//! Se leen al recargar, nunca al pintar. Lo que no ha cambiado conserva su
//! `Arc`: con el viven los resultados ya calculados del motor de formulas.

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::formulas::{Ahora, Contexto};
use crate::interfaz::enlaces::titulo_de_fila;
use crate::modelo::*;
use crate::repositorio::{InstantaneaFilas, RepositorioDeBases};

/// Cuantas relaciones seguidas se leen para las formulas y los rollups (una
/// formula puede leer un rollup de otra base, que mira a una tercera).
pub const SALTOS: usize = 3;

#[derive(Clone)]
struct Leida {
    base: Arc<Base>,
    filas: Arc<InstantaneaFilas>,
}

#[derive(Clone, Default)]
pub struct Relacionadas {
    /// Nada: algo apunta a ella, pero no esta o no se puede leer.
    de: BTreeMap<IdBase, Option<Leida>>,
}

/// Una FORMULA, un RESUMEN o el lado inverso de una relacion.
fn se_calcula(p: &Propiedad) -> bool {
    matches!(p.tipo, TipoProp::Formula | TipoProp::Resumen)
        || matches!(p.config, ConfigProp::Relacion { duenia: false, .. })
}

fn destinos(b: &Base) -> Vec<IdBase> {
    b.vivas()
        .into_iter()
        .filter_map(|p| match &p.config {
            ConfigProp::Relacion { destino, .. } => Some(destino.clone()),
            _ => None,
        })
        .collect()
}

impl Relacionadas {
    /// Las de `b`: las de sus relaciones y, si algo se calcula, las que
    /// alcanzan esas. `antes`: lo leido la vez anterior.
    pub fn leer(repo: &dyn RepositorioDeBases, b: &Base, antes: &Relacionadas) -> Relacionadas {
        let saltos = if b.vivas().into_iter().any(se_calcula) {
            SALTOS
        } else {
            1
        };
        let mut r = Relacionadas::default();
        let mut frente = destinos(b);
        for _ in 0..saltos {
            let mut siguiente = Vec::new();
            for id in frente {
                if id == b.id || r.de.contains_key(&id) {
                    continue;
                }
                let leida = repo.base(&id).map(|base| {
                    let filas = repo.filas(&id);
                    match antes.de.get(&id).and_then(Option::as_ref) {
                        Some(x) => Leida {
                            base: conservar(&x.base, base),
                            filas: conservar_filas(&x.filas, filas),
                        },
                        None => Leida {
                            base: Arc::new(base),
                            filas: Arc::new(filas),
                        },
                    }
                });
                if let Some(l) = &leida {
                    siguiente.extend(destinos(&l.base));
                }
                r.de.insert(id, leida);
            }
            frente = siguiente;
        }
        r
    }

    /// Si `id` es una de ellas (tambien si no se pudo leer): al cambiar, hay
    /// que volver a leer.
    pub fn mira(&self, id: &IdBase) -> bool {
        self.de.contains_key(id)
    }

    pub fn base(&self, id: &IdBase) -> Option<&Arc<Base>> {
        self.de.get(id)?.as_ref().map(|l| &l.base)
    }

    pub fn filas(&self, id: &IdBase) -> Option<&Arc<InstantaneaFilas>> {
        self.de.get(id)?.as_ref().map(|l| &l.filas)
    }

    /// El titulo de una fila de cualquiera de ellas (vacio si no tiene);
    /// nada si no esta en ninguna.
    pub fn titulo(&self, fila: &IdFila) -> Option<String> {
        self.de.values().flatten().find_map(|l| {
            let f = l.filas.fila(fila)?;
            Some(titulo_de_fila(&l.base, f))
        })
    }

    /// Lo que rodea a una evaluacion, con `base` y `filas`, la abierta.
    pub fn contexto(
        self: &Arc<Self>,
        ahora: Ahora,
        base: Option<&Arc<Base>>,
        filas: &Arc<InstantaneaFilas>,
    ) -> Contexto {
        let (a, propias, id) = (self.clone(), filas.clone(), filas.base.clone());
        let (b, propia) = (self.clone(), base.cloned());
        Contexto::new(
            ahora,
            Arc::new(move |x| {
                if *x == id {
                    Some(propias.clone())
                } else {
                    a.filas(x).cloned()
                }
            }),
            Arc::new(move |x| match &propia {
                Some(p) if p.id == *x => Some(p.clone()),
                _ => b.base(x).cloned(),
            }),
        )
    }
}

/// **Una base que se consulta sin abrirla** (una vista enlazada), con las que
/// necesita. Se guarda de una consulta a la siguiente: mientras nada cambie,
/// los rollups no se vuelven a calcular.
#[derive(Clone)]
pub struct LecturaDeBase {
    base: Option<Arc<Base>>,
    filas: Arc<InstantaneaFilas>,
    otras: Arc<Relacionadas>,
}

impl LecturaDeBase {
    /// `antes`: la lectura anterior de la misma base, si la hubo.
    pub fn leer(
        repo: &dyn RepositorioDeBases,
        id: &IdBase,
        antes: Option<&LecturaDeBase>,
    ) -> LecturaDeBase {
        let nada = Relacionadas::default();
        let filas = repo.filas(id);
        let base = repo
            .base(id)
            .map(|b| match antes.and_then(|a| a.base.as_ref()) {
                Some(x) => conservar(x, b),
                None => Arc::new(b),
            });
        let otras = base.as_ref().map_or_else(Relacionadas::default, |b| {
            Relacionadas::leer(repo, b, antes.map_or(&nada, |a| &*a.otras))
        });
        LecturaDeBase {
            base,
            filas: match antes {
                Some(a) => conservar_filas(&a.filas, filas),
                None => Arc::new(filas),
            },
            otras: Arc::new(otras),
        }
    }

    pub fn contexto(&self, ahora: Ahora) -> Contexto {
        self.otras.contexto(ahora, self.base.as_ref(), &self.filas)
    }
}

/// `antes` si `ahora` dice lo mismo.
pub(crate) fn conservar(antes: &Arc<Base>, ahora: Base) -> Arc<Base> {
    if **antes == ahora {
        antes.clone()
    } else {
        Arc::new(ahora)
    }
}

pub(crate) fn conservar_filas(
    antes: &Arc<InstantaneaFilas>,
    ahora: InstantaneaFilas,
) -> Arc<InstantaneaFilas> {
    if antes.es_la_misma(&ahora) {
        antes.clone()
    } else {
        Arc::new(ahora)
    }
}
