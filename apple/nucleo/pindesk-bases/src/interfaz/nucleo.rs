//! **Deshacer y rehacer dentro del documento de una fila** (PT7, §11.1):
//! `NucleoDelEditor.kt` de Android, puro y sin corrutinas. Cada gesto es un
//! paso; lo escrito en un mismo bloque **seguido** (pausas de menos de
//! [`AGRUPAR_MS`]) es uno solo. Cada paso guarda la inversa que da el
//! repositorio; deshacer es escribirla, asi que se sincroniza como
//! cualquier edicion.
//!
//! **Choques**: si un bloque o un valor cambio por otro lado despues del
//! paso, deshacer no lo pisa: solo revierte lo que sigue como lo dejo el
//! paso, y lo dice con [`Deshecho::parcial`].

use std::collections::{BTreeMap, HashMap, VecDeque};

use crate::aplicador::Resultado;
use crate::modelo::*;
use crate::servicios::{Aplicado, CambioBloque, ErrorDeBase, Operacion};

/// Lo escrito con pausas menores que esto en el mismo bloque es un paso.
pub const AGRUPAR_MS: i64 = 1_500;
/// Los pasos que se guardan.
pub const PASOS: usize = 100;

/// Lo que hay ahora en el documento, para ver choques al deshacer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct EstadoActual {
    pub cuerpo: Vec<Bloque>,
    pub valores: BTreeMap<IdProp, Valor>,
}

/// La unica puerta de escritura (el repositorio o una pagina) y la lectura
/// del estado actual.
pub trait PuertaDelEditor {
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado>;
    fn leer(&self) -> Option<EstadoActual>;
}

#[derive(Clone, Debug, PartialEq)]
struct Paso {
    inversa: Operacion,
    hecho: Operacion,
    texto: Option<IdBloque>,
    cuando: i64,
}

/// Resultado de deshacer o rehacer.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deshecho {
    pub hecho: bool,
    pub parcial: bool,
    pub error: Option<ErrorDeBase>,
}

#[derive(Default)]
pub struct NucleoDelEditor {
    deshacer: VecDeque<Paso>,
    rehacer: VecDeque<Paso>,
}

impl NucleoDelEditor {
    pub fn puede_deshacer(&self) -> bool {
        !self.deshacer.is_empty()
    }
    pub fn puede_rehacer(&self) -> bool {
        !self.rehacer.is_empty()
    }
    pub fn cuantos(&self) -> usize {
        self.deshacer.len()
    }

    /// Corta la agrupacion: el siguiente caracter sera un paso nuevo.
    pub fn cortar(&mut self) {
        if let Some(p) = self.deshacer.back_mut() {
            p.texto = None;
        }
    }

    /// Aplica `op` y apila su inversa. `texto`: el bloque en que se escribe
    /// (para agrupar lo seguido). `ahora`: el reloj, en ms.
    pub fn hacer(
        &mut self,
        puerta: &mut dyn PuertaDelEditor,
        op: Operacion,
        texto: Option<IdBloque>,
        ahora: i64,
    ) -> Resultado<Aplicado> {
        let r = puerta.aplicar(&op)?;
        let hecho = lo_hecho(puerta, op);
        match self.deshacer.back_mut() {
            Some(u) if texto.is_some() && u.texto == texto && ahora - u.cuando <= AGRUPAR_MS => {
                // Mismo bloque, seguido: se queda la inversa del primero.
                u.hecho = hecho;
                u.cuando = ahora;
            }
            _ => {
                self.deshacer.push_back(Paso {
                    inversa: r.inversa.clone(),
                    hecho,
                    texto,
                    cuando: ahora,
                });
                while self.deshacer.len() > PASOS {
                    self.deshacer.pop_front();
                }
            }
        }
        self.rehacer.clear();
        Ok(r)
    }

    pub fn deshacer(&mut self, puerta: &mut dyn PuertaDelEditor, ahora: i64) -> Deshecho {
        paso(&mut self.deshacer, &mut self.rehacer, puerta, ahora)
    }

    pub fn rehacer(&mut self, puerta: &mut dyn PuertaDelEditor, ahora: i64) -> Deshecho {
        paso(&mut self.rehacer, &mut self.deshacer, puerta, ahora)
    }
}

fn lo_hecho(puerta: &dyn PuertaDelEditor, op: Operacion) -> Operacion {
    if contiene_valores(&op)
        && let Some(a) = puerta.leer()
    {
        return guardado(&op, &a);
    }
    op
}

fn paso(
    de: &mut VecDeque<Paso>,
    a: &mut VecDeque<Paso>,
    puerta: &mut dyn PuertaDelEditor,
    ahora: i64,
) -> Deshecho {
    let Some(p) = de.pop_back() else {
        return Deshecho::default();
    };
    let (op, parcial) = match puerta.leer() {
        None => (Some(p.inversa.clone()), false),
        Some(actual) => sin_choques(&p.inversa, &p.hecho, &actual),
    };
    let Some(op) = op else {
        return Deshecho {
            hecho: false,
            parcial: true,
            error: None,
        };
    };
    match puerta.aplicar(&op) {
        Err(e) => {
            de.push_back(p);
            Deshecho {
                hecho: false,
                parcial: false,
                error: Some(e),
            }
        }
        Ok(r) => {
            let hecho = lo_hecho(puerta, op);
            a.push_back(Paso {
                inversa: r.inversa,
                hecho,
                texto: None,
                cuando: ahora,
            });
            while a.len() > PASOS {
                a.pop_front();
            }
            Deshecho {
                hecho: true,
                parcial,
                error: None,
            }
        }
    }
}

fn contiene_valores(op: &Operacion) -> bool {
    match op {
        Operacion::PonerValor { .. } => true,
        Operacion::Lote { ops, .. } => ops.iter().any(contiene_valores),
        Operacion::EnVariasBases { base, partes } => partes
            .iter()
            .any(|p| p.base() == base && contiene_valores(p)),
        _ => false,
    }
}

/// `op` con los valores tal como quedaron guardados en `actual` (el
/// repositorio normaliza: recorta, ordena…).
pub fn guardado(op: &Operacion, actual: &EstadoActual) -> Operacion {
    match op {
        Operacion::PonerValor {
            base, fila, prop, ..
        } => Operacion::PonerValor {
            base: base.clone(),
            fila: fila.clone(),
            prop: prop.clone(),
            v: actual.valores.get(prop).cloned(),
        },
        Operacion::Lote {
            base,
            ops,
            etiqueta,
        } => Operacion::Lote {
            base: base.clone(),
            ops: ops.iter().map(|o| guardado(o, actual)).collect(),
            etiqueta: etiqueta.clone(),
        },
        Operacion::EnVariasBases { base, partes } => Operacion::EnVariasBases {
            base: base.clone(),
            partes: partes
                .iter()
                .map(|p| {
                    if p.base() == base {
                        guardado(p, actual)
                    } else {
                        p.clone()
                    }
                })
                .collect(),
        },
        o => o.clone(),
    }
}

/// La parte de `inversa` que se puede aplicar sin pisar lo que otro cambio
/// despues de `hecho`, y si se quito algo.
pub fn sin_choques(
    inversa: &Operacion,
    hecho: &Operacion,
    actual: &EstadoActual,
) -> (Option<Operacion>, bool) {
    match (inversa, hecho) {
        (
            Operacion::EditarBloques {
                base,
                fila,
                cambios,
            },
            Operacion::EditarBloques {
                cambios: cambios_hechos,
                ..
            },
        ) => {
            let mut esperado: HashMap<&IdBloque, Option<&Bloque>> = HashMap::new();
            for c in cambios_hechos {
                match c {
                    CambioBloque::Poner(b) => esperado.insert(&b.id, Some(b)),
                    CambioBloque::Quitar(id) => esperado.insert(id, None),
                };
            }
            let por_id: HashMap<&IdBloque, &Bloque> =
                actual.cuerpo.iter().map(|b| (&b.id, b)).collect();
            let quedan: Vec<CambioBloque> = cambios
                .iter()
                .filter(|c| {
                    let id = match c {
                        CambioBloque::Poner(b) => &b.id,
                        CambioBloque::Quitar(id) => id,
                    };
                    match esperado.get(id) {
                        None => true,
                        Some(e) => por_id.get(id).copied() == *e,
                    }
                })
                .cloned()
                .collect();
            let parcial = quedan.len() != cambios.len();
            let op = (!quedan.is_empty()).then(|| Operacion::EditarBloques {
                base: base.clone(),
                fila: fila.clone(),
                cambios: quedan,
            });
            (op, parcial)
        }
        (Operacion::PonerValor { .. }, Operacion::PonerValor { prop, v, .. }) => {
            if actual.valores.get(prop) == v.as_ref() {
                (Some(inversa.clone()), false)
            } else {
                (None, true)
            }
        }
        (
            Operacion::Lote {
                base,
                ops,
                etiqueta,
            },
            Operacion::Lote { ops: hechos, .. },
        ) if ops.len() == hechos.len() => {
            // La inversa de un lote va al reves.
            let mut parcial = false;
            let n = hechos.len();
            let quedan: Vec<Operacion> = ops
                .iter()
                .enumerate()
                .filter_map(|(i, inv)| {
                    let (o, p) = sin_choques(inv, &hechos[n - 1 - i], actual);
                    parcial |= p;
                    o
                })
                .collect();
            let op = (!quedan.is_empty()).then(|| Operacion::Lote {
                base: base.clone(),
                ops: quedan,
                etiqueta: etiqueta.clone(),
            });
            (op, parcial)
        }
        (
            Operacion::EnVariasBases { base, partes },
            Operacion::EnVariasBases { partes: hechas, .. },
        ) if partes.len() == hechas.len() => {
            let mut parcial = false;
            let n = hechas.len();
            let quedan: Vec<Operacion> = partes
                .iter()
                .enumerate()
                .filter_map(|(i, inv)| {
                    // La de otra base no esta en este documento.
                    if inv.base() != base {
                        return Some(inv.clone());
                    }
                    let (o, p) = sin_choques(inv, &hechas[n - 1 - i], actual);
                    parcial |= p;
                    o
                })
                .collect();
            let op = (!quedan.is_empty()).then(|| Operacion::EnVariasBases {
                base: base.clone(),
                partes: quedan,
            });
            (op, parcial)
        }
        _ => (Some(inversa.clone()), false),
    }
}
