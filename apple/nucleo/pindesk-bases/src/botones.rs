//! **Lo que hace un boton** (propiedad BOTON, `EjecutorDeBoton.kt`, Android
//! 0.288.1), decidido entero antes de escribir nada. Puro: [`planear`]
//! comprueba todas las acciones; si una cita una propiedad u opcion borrada,
//! una base que ya no esta o un valor que no vale, no se hace ninguna. Las
//! acciones van en orden sobre una copia de los valores: «poner el enlace» y
//! luego «abrirlo» abre el nuevo.
//!
//! Quien escribe es [`EstadoDeBase::pulsar_boton`]: un solo paso de deshacer,
//! aunque toque dos bases ([`Operacion::EnVariasBases`]).
//!
//! [`EstadoDeBase::pulsar_boton`]: crate::interfaz::EstadoDeBase::pulsar_boton

use std::collections::{BTreeMap, BTreeSet};

use crate::modelo::*;
use crate::plantillas::fila::{self as plantillas, ContextoDePlantilla};
use crate::plantillas::modo;
use crate::servicios::{CodigoDeValidacion, Operacion};
use crate::validacion::{self, ContextoDeValidacion, Validacion};

/// La etiqueta del lote de un boton.
pub const ETIQUETA: &str = "boton";

/// Por que un boton no puede hacer lo suyo. La interfaz lo traduce.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Motivo {
    SinAcciones,
    PropiedadBorrada,
    PropiedadDeOtroTipo,
    OpcionBorrada,
    ValorNoValido,
    BaseNoDisponible,
    SinPermiso,
    SinEnlace,
    AccionDesconocida,
    /// En una plantilla no hay fila sobre la que actuar.
    EnPlantilla,
}

/// No se hace nada. `nombre`: la propiedad o la base de la que habla el
/// motivo, si se sabe.
#[derive(Clone, Debug, PartialEq)]
pub struct NoSePuede {
    pub motivo: Motivo,
    pub nombre: Option<String>,
}

/// Se puede: `op` (un solo paso de deshacer; nada si solo abre enlaces) y
/// despues los `enlaces`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    pub op: Option<Operacion>,
    pub enlaces: Vec<String>,
}

fn alto<T>(motivo: Motivo, nombre: Option<&str>) -> Result<T, NoSePuede> {
    Err(NoSePuede {
        motivo,
        nombre: nombre.map(str::to_string),
    })
}

/// Lo que dice el boton de `p`: su texto o, sin el, el nombre de la propiedad.
pub fn texto_del_boton(p: &Propiedad) -> &str {
    match &p.config {
        ConfigProp::Boton { texto, .. } if !texto.trim().is_empty() => texto.trim(),
        _ => &p.nombre,
    }
}

/// `acciones` sobre `fila`. `otras`: las demas bases, como estan ahora.
pub fn planear(
    base: &Base,
    fila: &Fila,
    acciones: &[AccionDeBoton],
    otras: &dyn Fn(&IdBase) -> Option<Base>,
    yo: &BTreeSet<String>,
    cx: &ContextoDePlantilla,
) -> Result<Plan, NoSePuede> {
    if fila.id.as_str().starts_with(modo::PREFIJO) {
        return alto(Motivo::EnPlantilla, None);
    }
    if base.en_papelera.is_some() {
        return alto(Motivo::BaseNoDisponible, Some(&base.nombre));
    }
    if acciones.is_empty() {
        return alto(Motivo::SinAcciones, None);
    }
    let cx = ContextoDePlantilla {
        pagina: Some(fila.id.clone()),
        ..cx.clone()
    };
    let mut valores = fila.valores.clone();
    // Por base, en el orden en que se tocan.
    let mut partes: Vec<(IdBase, Vec<Operacion>)> = Vec::new();
    let mut anadir = |b: &IdBase, op: Operacion| match partes.iter_mut().find(|(x, _)| x == b) {
        Some((_, l)) => l.push(op),
        None => partes.push((b.clone(), vec![op])),
    };
    let mut puestas: BTreeSet<IdProp> = BTreeSet::new();
    let mut enlaces = Vec::new();
    for a in acciones {
        match a {
            AccionDeBoton::Poner { prop, v } => {
                let p = propiedad(base, prop)?;
                let v = match v {
                    Some(v) => valor(base, p, v, &cx, Some(&fila.id))?,
                    // Lo calculado tampoco se vacia.
                    None if p.tipo.es_de_solo_lectura() => {
                        return alto(Motivo::PropiedadDeOtroTipo, Some(&p.nombre));
                    }
                    None => None,
                };
                editable(base, yo)?;
                match &v {
                    Some(v) => valores.insert(p.id.clone(), v.clone()),
                    None => valores.remove(&p.id),
                };
                if fila.valores.get(&p.id) != v.as_ref() || puestas.contains(&p.id) {
                    puestas.insert(p.id.clone());
                    anadir(
                        &base.id,
                        Operacion::PonerValor {
                            base: base.id.clone(),
                            fila: fila.id.clone(),
                            prop: p.id.clone(),
                            v,
                        },
                    );
                }
            }
            AccionDeBoton::CrearFila {
                base: otra,
                valores: pedidos,
            } => {
                let leida;
                let destino = match otra {
                    Some(id) if *id != base.id => {
                        leida = otras(id);
                        match &leida {
                            Some(b) if b.en_papelera.is_none() => b,
                            b => {
                                return alto(
                                    Motivo::BaseNoDisponible,
                                    b.as_ref().map(|b| b.nombre.as_str()),
                                );
                            }
                        }
                    }
                    _ => base,
                };
                editable(destino, yo)?;
                let mut nuevos = BTreeMap::new();
                for (id, vp) in pedidos {
                    let p = propiedad(destino, id)?;
                    let a_esta = matches!(&p.config,
                        ConfigProp::Relacion { destino, .. } if *destino == base.id);
                    if *vp == ValorPlantilla::EstaPagina && !a_esta {
                        return alto(Motivo::PropiedadDeOtroTipo, Some(&p.nombre));
                    }
                    if let Some(v) = valor(destino, p, vp, &cx, None)? {
                        nuevos.insert(id.clone(), v);
                    }
                }
                anadir(
                    &destino.id,
                    Operacion::crear_fila(destino.id.clone(), nuevos, Vec::new()),
                );
            }
            AccionDeBoton::Abrir(prop) => {
                let p = propiedad(base, prop)?;
                if p.tipo != TipoProp::Url {
                    return alto(Motivo::PropiedadDeOtroTipo, Some(&p.nombre));
                }
                let url = match valores.get(&p.id) {
                    Some(Valor::Texto(t)) => validacion::url(t.trim()),
                    _ => None,
                };
                match url {
                    Some(u) => enlaces.push(u),
                    None => return alto(Motivo::SinEnlace, Some(&p.nombre)),
                }
            }
            AccionDeBoton::Desconocida(_) => return alto(Motivo::AccionDesconocida, None),
        }
    }
    let mut partes: Vec<Operacion> = partes
        .into_iter()
        .map(|(b, mut ops)| {
            if ops.len() == 1 {
                ops.remove(0)
            } else {
                Operacion::Lote {
                    base: b,
                    ops,
                    etiqueta: ETIQUETA.into(),
                }
            }
        })
        .collect();
    let op = match partes.len() {
        0 => None,
        1 => partes.pop(),
        _ => Some(Operacion::EnVariasBases {
            base: base.id.clone(),
            partes,
        }),
    };
    Ok(Plan { op, enlaces })
}

fn propiedad<'a>(b: &'a Base, id: &IdProp) -> Result<&'a Propiedad, NoSePuede> {
    match b.propiedad(id) {
        Some(p) if p.borrada.is_none() => Ok(p),
        p => alto(Motivo::PropiedadBorrada, p.map(|p| p.nombre.as_str())),
    }
}

fn editable(b: &Base, yo: &BTreeSet<String>) -> Result<(), NoSePuede> {
    if b.formato_futuro() || !b.puede_editar(yo) {
        return alto(Motivo::SinPermiso, Some(&b.nombre));
    }
    Ok(())
}

/// El valor de verdad, ya validado. Nada = vacio (una casilla sin marcar).
fn valor(
    b: &Base,
    p: &Propiedad,
    vp: &ValorPlantilla,
    cx: &ContextoDePlantilla,
    fila: Option<&IdFila>,
) -> Result<Option<Valor>, NoSePuede> {
    let nombre = Some(p.nombre.as_str());
    if p.tipo.es_de_solo_lectura() {
        return alto(Motivo::PropiedadDeOtroTipo, nombre);
    }
    let Some(v) = plantillas::resolver(p, vp, cx) else {
        let sin_mi = *vp == ValorPlantilla::Yo && p.tipo == TipoProp::Persona;
        return alto(
            if sin_mi {
                Motivo::ValorNoValido
            } else {
                Motivo::PropiedadDeOtroTipo
            },
            nombre,
        );
    };
    if sin_elegir(&v) {
        return alto(Motivo::ValorNoValido, nombre);
    }
    let mut cv = ContextoDeValidacion::nuevo(b.id.clone());
    cv.fila = fila.cloned();
    match validacion::validar(p, Some(&v), &cv) {
        Validacion::Ok { valor, .. } => Ok(valor),
        Validacion::Rechazo(c) => alto(
            match c {
                CodigoDeValidacion::OpcionBorrada | CodigoDeValidacion::OpcionNoExiste => {
                    Motivo::OpcionBorrada
                }
                CodigoDeValidacion::TipoNoCoincide => Motivo::PropiedadDeOtroTipo,
                _ => Motivo::ValorNoValido,
            },
            nombre,
        ),
    }
}

/// Sin elegir todavia (el editor lo deja asi al anadir la accion): no es lo
/// mismo que «vaciar».
fn sin_elegir(v: &Valor) -> bool {
    match v {
        Valor::Texto(t) => t.trim().is_empty(),
        Valor::Opciones(l) => l.is_empty(),
        Valor::Personas(l) => l.is_empty(),
        Valor::Relacion(l) => l.is_empty(),
        _ => false,
    }
}

/// Si `vp` se podria poner en `p` (para avisar en el editor antes de guardar).
pub fn vale(b: &Base, p: &Propiedad, vp: &ValorPlantilla) -> bool {
    match vp {
        ValorPlantilla::Fijo(v) => {
            !sin_elegir(v)
                && matches!(
                    validacion::validar(p, Some(v), &ContextoDeValidacion::nuevo(b.id.clone())),
                    Validacion::Ok { .. }
                )
        }
        ValorPlantilla::Hoy | ValorPlantilla::Ahora => p.tipo == TipoProp::Fecha,
        ValorPlantilla::Yo => p.tipo == TipoProp::Persona,
        ValorPlantilla::EstaPagina => p.tipo == TipoProp::Relacion,
    }
}

/// Lo que se tarda, como mucho, entre los dos clics de uno doble.
pub const DOBLE_MS: i64 = 500;

/// **Dos pulsaciones seguidas son una**: el doble clic por costumbre, Intro
/// mantenido, o el segundo clic que esperaba en la cola mientras se escribia.
#[derive(Debug, Default)]
pub struct Freno {
    ultima: Option<(IdFila, IdProp, i64)>,
}

impl Freno {
    /// Si esta pulsacion cuenta. Las que no cuentan alargan la espera: una
    /// rafaga entera es una pulsacion.
    pub fn pasa(&mut self, fila: &IdFila, prop: &IdProp, ahora: i64) -> bool {
        let repetida = self.es_doble(fila, prop, ahora);
        self.apuntar(fila, prop, ahora);
        !repetida
    }

    /// Si una pulsacion ahora seria la segunda de una doble.
    pub fn es_doble(&self, fila: &IdFila, prop: &IdProp, ahora: i64) -> bool {
        self.ultima.as_ref().is_some_and(|(f, p, cuando)| {
            f == fila && p == prop && (0..DOBLE_MS).contains(&(ahora - cuando))
        })
    }

    /// La pulsacion acabo (escribir pudo tardar): se cuenta desde aqui.
    pub fn apuntar(&mut self, fila: &IdFila, prop: &IdProp, ahora: i64) {
        self.ultima = Some((fila.clone(), prop.clone(), ahora));
    }
}
