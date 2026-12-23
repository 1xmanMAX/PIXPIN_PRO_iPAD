//! **Aplica una [`Operacion`] a una base en memoria y calcula su inversa
//! antes de escribir** (§11.1; `AplicadorDeOperaciones.kt`). Puro: no guarda
//! nada. Lo usa [`crate::repositorio::RepositorioDeBasesFalso`]; el almacen
//! de verdad (PT2) puede reutilizarlo sobre los documentos.
//!
//! Reglas:
//! - sin permiso de edicion (decision 9) todo se rechaza con `SinPermiso`;
//! - cada valor pasa por la validacion y se guarda normalizado;
//! - un `Lote` es atomico: si una parte falla, no se aplica nada;
//! - no se puede borrar la ultima vista viva (§9.8);
//! - crear una fila le da su marca de creacion (decision 4) y los ID
//!   automaticos (`max + 1`).

use std::collections::{BTreeMap, BTreeSet};

use crate::ids;
use crate::modelo::*;
use crate::servicios::*;
use crate::validacion::{self, ContextoDeValidacion, Validacion};

/// Una base con sus filas vivas y las de la papelera, en memoria.
#[derive(Clone, Debug, PartialEq)]
pub struct EstadoDeBase {
    pub base: Base,
    pub filas: BTreeMap<IdFila, Fila>,
    pub papelera: BTreeMap<IdFila, Fila>,
}

impl EstadoDeBase {
    pub fn de(base: Base) -> EstadoDeBase {
        EstadoDeBase {
            base,
            filas: BTreeMap::new(),
            papelera: BTreeMap::new(),
        }
    }

    fn existe(&self, f: &IdFila) -> bool {
        self.filas.contains_key(f) || self.papelera.contains_key(f)
    }
}

type ChatDeMensaje<'a> = Box<dyn Fn(&str) -> Option<String> + 'a>;
type ExisteFila<'a> = Box<dyn Fn(&IdBase, &IdFila) -> Option<bool> + 'a>;

/// Lo que el aplicador necesita de fuera: quien escribe (permisos), el
/// reloj, ids nuevos y el contexto de validacion.
pub struct ContextoDeAplicacion<'a> {
    pub yo: BTreeSet<String>,
    pub aparato: String,
    pub ahora: &'a mut dyn FnMut() -> i64,
    pub nuevo_id_fila: &'a mut dyn FnMut() -> IdFila,
    pub zona: String,
    pub chat_de_mensaje: ChatDeMensaje<'a>,
    pub existe_fila: ExisteFila<'a>,
}

impl ContextoDeAplicacion<'_> {
    pub fn persona(&self) -> String {
        format!("ap:{}", self.aparato)
    }
}

/// El estado nuevo, la inversa y que cambio (para emitir [`CambioEnBase`]).
#[derive(Clone, Debug, PartialEq)]
pub struct Aplicacion {
    pub estado: EstadoDeBase,
    pub aplicado: Aplicado,
    pub filas: BTreeSet<IdFila>,
    pub esquema: bool,
}

pub type Resultado<T> = Result<T, ErrorDeBase>;

fn fallo<T>(
    c: CodigoDeError,
    prop: Option<&IdProp>,
    fila: Option<&IdFila>,
    v: Option<CodigoDeValidacion>,
) -> Resultado<T> {
    Err(ErrorDeBase {
        codigo: c,
        prop: prop.cloned(),
        fila: fila.cloned(),
        validacion: v,
        detalle: None,
    })
}

fn falla<T>(c: CodigoDeError) -> Resultado<T> {
    fallo(c, None, None, None)
}

pub fn aplicar(
    e: &EstadoDeBase,
    op: &Operacion,
    ctx: &mut ContextoDeAplicacion,
) -> Resultado<Aplicacion> {
    if op.base() != &e.base.id {
        return falla(CodigoDeError::BaseNoExiste);
    }
    if !e.base.puede_editar(&ctx.yo) {
        return falla(CodigoDeError::SinPermiso);
    }
    if e.base.formato_futuro() {
        return falla(CodigoDeError::FormatoFuturo);
    }
    // La unica copia, tambien para un lote entero: si algo falla se tira, y
    // `e` sigue como estaba.
    let mut estado = e.clone();
    let h = paso(&mut estado, op, ctx)?;
    Ok(Aplicacion {
        estado,
        aplicado: h.aplicado,
        filas: h.filas,
        esquema: h.esquema,
    })
}

/// Lo que dice un paso ya hecho sobre el estado.
struct Hecho {
    aplicado: Aplicado,
    filas: BTreeSet<IdFila>,
    esquema: bool,
}

fn ok(aplicado: Aplicado, filas: BTreeSet<IdFila>, esquema: bool) -> Resultado<Hecho> {
    Ok(Hecho {
        aplicado,
        filas,
        esquema,
    })
}

/// Un paso sobre `e`, que ya es la copia de [`aplicar`]: si falla puede
/// quedar a medias.
fn paso(e: &mut EstadoDeBase, op: &Operacion, ctx: &mut ContextoDeAplicacion) -> Resultado<Hecho> {
    match op {
        Operacion::PonerValor {
            base,
            fila,
            prop,
            v,
        } => poner_valor(e, base, fila, prop, v.as_ref(), ctx),
        Operacion::CrearFila { .. } => crear_fila(e, op, ctx),
        Operacion::BorrarFilas { base, filas } => {
            let ids: BTreeSet<IdFila> = filas
                .iter()
                .filter(|f| e.filas.contains_key(*f))
                .cloned()
                .collect();
            if ids.is_empty() {
                return fallo(CodigoDeError::FilaNoExiste, None, filas.iter().next(), None);
            }
            for id in &ids {
                if let Some(f) = e.filas.remove(id) {
                    e.papelera.insert(id.clone(), f);
                }
            }
            let inversa = Operacion::RestaurarFilas {
                base: base.clone(),
                filas: ids.clone(),
            };
            ok(Aplicado::de(inversa), ids, false)
        }
        Operacion::RestaurarFilas { base, filas } => {
            let ids: BTreeSet<IdFila> = filas
                .iter()
                .filter(|f| e.papelera.contains_key(*f))
                .cloned()
                .collect();
            if ids.is_empty() {
                return fallo(CodigoDeError::FilaNoExiste, None, filas.iter().next(), None);
            }
            for id in &ids {
                if let Some(f) = e.papelera.remove(id) {
                    e.filas.insert(id.clone(), f);
                }
            }
            let inversa = Operacion::BorrarFilas {
                base: base.clone(),
                filas: ids.clone(),
            };
            ok(Aplicado::de(inversa), ids, false)
        }
        Operacion::EditarBloques {
            base,
            fila,
            cambios,
        } => editar_bloques(e, base, fila, cambios, ctx),
        Operacion::EditarEsquema { base, cambio } => editar_esquema(e, base, cambio, ctx),
        Operacion::EditarVista { base, id, vista } => editar_vista(e, base, id, vista.as_deref()),
        Operacion::Lote {
            base,
            ops,
            etiqueta,
        } => lote(e, base, ops, etiqueta, ctx),
        // La reparte el repositorio (`aplicar_por_partes`): aqui solo hay
        // una base.
        Operacion::EnVariasBases { .. } => falla(CodigoDeError::BaseNoExiste),
    }
}

/// Padre de una fila en la relacion «Padre» (a la misma base, una, duenia).
fn padre_de(e: &EstadoDeBase, f: &IdFila) -> Option<IdFila> {
    let fila = e.filas.get(f)?;
    let padre = e.base.vivas().into_iter().find(|p| {
        p.tipo == TipoProp::Relacion
            && matches!(&p.config, ConfigProp::Relacion { destino, varias, duenia, .. } if *destino == e.base.id && !varias && *duenia)
    })?;
    match fila.valores.get(&padre.id) {
        Some(Valor::Relacion(filas)) => filas.iter().next().cloned(),
        _ => None,
    }
}

fn validar(
    e: &EstadoDeBase,
    fila: &IdFila,
    ctx: &ContextoDeAplicacion,
    p: &Propiedad,
    v: Option<&Valor>,
) -> Validacion {
    let mut vc = ContextoDeValidacion::nuevo(e.base.id.clone());
    vc.fila = Some(fila.clone());
    vc.chat_de_la_base = Some(e.base.chat.clone());
    vc.zona = ctx.zona.clone();
    vc.chat_de_mensaje = Box::new(|m| (ctx.chat_de_mensaje)(m));
    vc.existe_fila = Box::new(|b, f| {
        if *b == e.base.id {
            Some(e.existe(f))
        } else {
            (ctx.existe_fila)(b, f)
        }
    });
    vc.padre_de = Box::new(|f| padre_de(e, f));
    vc.permitir_id = true;
    validacion::validar(p, v, &vc)
}

fn tocar(mut f: Fila, ctx: &mut ContextoDeAplicacion) -> Fila {
    f.meta.editado = (ctx.ahora)();
    f.meta.editado_por = Some(ctx.persona());
    f
}

fn poner_valor(
    e: &mut EstadoDeBase,
    base: &IdBase,
    fila: &IdFila,
    prop: &IdProp,
    v: Option<&Valor>,
    ctx: &mut ContextoDeAplicacion,
) -> Resultado<Hecho> {
    let Some(f) = e.filas.get(fila) else {
        return fallo(CodigoDeError::FilaNoExiste, None, Some(fila), None);
    };
    let Some(p) = e.base.propiedad(prop) else {
        return fallo(CodigoDeError::PropiedadNoExiste, Some(prop), None, None);
    };
    if p.tipo.es_calculado() {
        return fallo(CodigoDeError::PropiedadCalculada, Some(prop), None, None);
    }
    let (valor, avisos) = match validar(e, fila, ctx, p, v) {
        Validacion::Rechazo(c) => {
            return fallo(
                CodigoDeError::ValorNoValido,
                Some(prop),
                Some(fila),
                Some(c),
            );
        }
        Validacion::Ok { valor, avisos, .. } => (valor, avisos),
    };
    let antes = f.valores.get(prop).cloned();
    let mut nueva = f.clone();
    match valor {
        None => nueva.valores.remove(prop),
        Some(v) => nueva.valores.insert(prop.clone(), v),
    };
    let nueva = tocar(nueva, ctx);
    e.filas.insert(fila.clone(), nueva);
    let aplicado = Aplicado {
        inversa: Operacion::PonerValor {
            base: base.clone(),
            fila: fila.clone(),
            prop: prop.clone(),
            v: antes,
        },
        creadas: Vec::new(),
        avisos: avisos
            .into_iter()
            .map(|c| Aviso {
                codigo: c,
                prop: Some(prop.clone()),
                filas: [fila.clone()].into(),
                n: 0,
            })
            .collect(),
    };
    ok(aplicado, [fila.clone()].into(), false)
}

fn crear_fila(
    e: &mut EstadoDeBase,
    op: &Operacion,
    ctx: &mut ContextoDeAplicacion,
) -> Resultado<Hecho> {
    let Operacion::CrearFila {
        base,
        valores: entrada,
        cuerpo,
        id,
        marca,
        padre,
        ..
    } = op
    else {
        return falla(CodigoDeError::OperacionVacia);
    };
    let id = id.clone().unwrap_or_else(|| (ctx.nuevo_id_fila)());
    if e.existe(&id) {
        return fallo(CodigoDeError::Conflicto, None, Some(&id), None);
    }
    let mut valores = BTreeMap::new();
    let mut avisos = Vec::new();
    for (pid, v) in entrada {
        let Some(p) = e.base.propiedad(pid) else {
            return fallo(CodigoDeError::PropiedadNoExiste, Some(pid), None, None);
        };
        if p.tipo.es_calculado() {
            return fallo(CodigoDeError::PropiedadCalculada, Some(pid), None, None);
        }
        match validar(e, &id, ctx, p, Some(v)) {
            Validacion::Rechazo(c) => {
                return fallo(CodigoDeError::ValorNoValido, Some(pid), Some(&id), Some(c));
            }
            Validacion::Ok {
                valor, avisos: a, ..
            } => {
                if let Some(v) = valor {
                    valores.insert(pid.clone(), v);
                }
                avisos.extend(a.into_iter().map(|c| Aviso {
                    codigo: c,
                    prop: Some(pid.clone()),
                    filas: [id.clone()].into(),
                    n: 0,
                }));
            }
        }
    }
    for p in e.base.vivas() {
        if p.tipo == TipoProp::Id && !valores.contains_key(&p.id) {
            let n = ids::siguiente(e.filas.values().chain(e.papelera.values()), &p.id);
            valores.insert(p.id.clone(), Valor::Ident(n));
        }
    }
    let marca = marca.clone().unwrap_or_else(|| MarcaDeCreacion {
        ms: (ctx.ahora)(),
        aparato: ctx.aparato.clone(),
    });
    let mut cuerpo = cuerpo.clone();
    ordenar_cuerpo(&mut cuerpo);
    let quien = format!("ap:{}", marca.aparato);
    let mut meta = MetaFila::simple(marca.ms, marca.ms, Some(&quien), Some(&quien), &e.base.chat);
    meta.padre = padre.clone();
    meta.aparato_creador = marca.aparato.clone();
    let fila = Fila::nueva(id.clone(), e.base.id.clone(), valores, cuerpo, meta);
    e.filas.insert(id.clone(), fila);
    let aplicado = Aplicado {
        inversa: Operacion::BorrarFilas {
            base: base.clone(),
            filas: [id.clone()].into(),
        },
        creadas: vec![id.clone()],
        avisos,
    };
    ok(aplicado, [id].into(), false)
}

fn editar_bloques(
    e: &mut EstadoDeBase,
    base: &IdBase,
    fila: &IdFila,
    cambios: &[CambioBloque],
    ctx: &mut ContextoDeAplicacion,
) -> Resultado<Hecho> {
    let Some(f) = e.filas.get(fila) else {
        return fallo(CodigoDeError::FilaNoExiste, None, Some(fila), None);
    };
    if cambios.is_empty() {
        return falla(CodigoDeError::OperacionVacia);
    }
    let mut cuerpo: Vec<Bloque> = f.cuerpo.clone();
    let mut inversos = Vec::new();
    for c in cambios {
        match c {
            CambioBloque::Poner(b) => match cuerpo.iter_mut().find(|x| x.id == b.id) {
                Some(x) => inversos.push(CambioBloque::Poner(std::mem::replace(x, b.clone()))),
                None => {
                    cuerpo.push(b.clone());
                    inversos.push(CambioBloque::Quitar(b.id.clone()));
                }
            },
            CambioBloque::Quitar(id) => {
                let Some(i) = cuerpo.iter().position(|x| &x.id == id) else {
                    return fallo(CodigoDeError::BloqueNoExiste, None, Some(fila), None);
                };
                inversos.push(CambioBloque::Poner(cuerpo.remove(i)));
            }
        }
    }
    ordenar_cuerpo(&mut cuerpo);
    let mut nueva = f.clone();
    nueva.cuerpo = cuerpo;
    let nueva = tocar(nueva, ctx);
    e.filas.insert(fila.clone(), nueva);
    inversos.reverse();
    let inversa = Operacion::EditarBloques {
        base: base.clone(),
        fila: fila.clone(),
        cambios: inversos,
    };
    ok(Aplicado::de(inversa), [fila.clone()].into(), false)
}

/// Pone `nuevo` en lugar del que cumpla `mismo` (o lo aniade); da el de antes.
fn poner<T: Clone>(lista: &mut Vec<T>, nuevo: T, mismo: impl Fn(&T) -> bool) -> Option<T> {
    match lista.iter().position(mismo) {
        Some(i) => Some(std::mem::replace(&mut lista[i], nuevo)),
        None => {
            lista.push(nuevo);
            None
        }
    }
}

fn editar_esquema(
    e: &mut EstadoDeBase,
    base: &IdBase,
    cambio: &CambioEsquema,
    ctx: &ContextoDeAplicacion,
) -> Resultado<Hecho> {
    let nb = &mut e.base;
    let inverso = match cambio {
        CambioEsquema::Cabecera {
            nombre,
            icono,
            dentro_de,
            permisos,
        } => {
            if *permisos != nb.permisos && !nb.permisos.puede_cambiar_permisos(&ctx.yo) {
                return falla(CodigoDeError::SinPermiso);
            }
            use std::mem::replace;
            CambioEsquema::Cabecera {
                nombre: replace(&mut nb.nombre, nombre.clone()),
                icono: replace(&mut nb.icono, icono.clone()),
                dentro_de: replace(&mut nb.dentro_de, dentro_de.clone()),
                permisos: replace(&mut nb.permisos, permisos.clone()),
            }
        }
        CambioEsquema::Extra { clave, valor } => {
            let antes = nb.extra(clave);
            let valor = valor.clone().filter(|v| !v.trim().is_empty());
            match clave.as_str() {
                Base::EXTRA_DESCRIPCION => nb.descripcion = valor,
                Base::EXTRA_PAPELERA => nb.en_papelera = valor.and_then(|v| v.parse().ok()),
                _ => return falla(CodigoDeError::OperacionVacia),
            }
            CambioEsquema::Extra {
                clave: clave.clone(),
                valor: antes,
            }
        }
        CambioEsquema::PonerPropiedad(p) => {
            match poner(&mut nb.propiedades, (**p).clone(), |x| x.id == p.id) {
                Some(antes) => CambioEsquema::PonerPropiedad(Box::new(antes)),
                None => CambioEsquema::QuitarPropiedad(p.id.clone()),
            }
        }
        CambioEsquema::QuitarPropiedad(id) => {
            let Some(i) = nb.propiedades.iter().position(|x| &x.id == id) else {
                return fallo(CodigoDeError::PropiedadNoExiste, Some(id), None, None);
            };
            CambioEsquema::PonerPropiedad(Box::new(nb.propiedades.remove(i)))
        }
        CambioEsquema::PonerOpcion(prop, opcion) => {
            let Some(p) = nb.propiedades.iter_mut().find(|x| &x.id == prop) else {
                return fallo(CodigoDeError::PropiedadNoExiste, Some(prop), None, None);
            };
            let ConfigProp::Opciones(cfg) = &mut p.config else {
                return fallo(
                    CodigoDeError::ValorNoValido,
                    Some(prop),
                    None,
                    Some(CodigoDeValidacion::TipoNoCoincide),
                );
            };
            match poner(&mut cfg.opciones, opcion.clone(), |x| x.id == opcion.id) {
                Some(antes) => CambioEsquema::PonerOpcion(prop.clone(), antes),
                None => CambioEsquema::QuitarOpcion(prop.clone(), opcion.id.clone()),
            }
        }
        CambioEsquema::QuitarOpcion(prop, id) => {
            let Some(p) = nb.propiedades.iter_mut().find(|x| &x.id == prop) else {
                return fallo(CodigoDeError::PropiedadNoExiste, Some(prop), None, None);
            };
            let ConfigProp::Opciones(cfg) = &mut p.config else {
                return fallo(
                    CodigoDeError::ValorNoValido,
                    Some(prop),
                    None,
                    Some(CodigoDeValidacion::TipoNoCoincide),
                );
            };
            let Some(i) = cfg.opciones.iter().position(|o| &o.id == id) else {
                return fallo(
                    CodigoDeError::ValorNoValido,
                    Some(prop),
                    None,
                    Some(CodigoDeValidacion::OpcionNoExiste),
                );
            };
            CambioEsquema::PonerOpcion(prop.clone(), cfg.opciones.remove(i))
        }
        CambioEsquema::PonerPlantilla(t) => {
            match poner(&mut nb.plantillas, (**t).clone(), |x| x.id == t.id) {
                Some(antes) => CambioEsquema::PonerPlantilla(Box::new(antes)),
                None => CambioEsquema::QuitarPlantilla(t.id.clone()),
            }
        }
        CambioEsquema::QuitarPlantilla(id) => {
            let Some(i) = nb.plantillas.iter().position(|x| &x.id == id) else {
                return falla(CodigoDeError::OperacionVacia);
            };
            CambioEsquema::PonerPlantilla(Box::new(nb.plantillas.remove(i)))
        }
        CambioEsquema::PonerRegla(r) => {
            match poner(&mut nb.reglas, (**r).clone(), |x| x.id == r.id) {
                Some(antes) => CambioEsquema::PonerRegla(Box::new(antes)),
                None => CambioEsquema::QuitarRegla(r.id.clone()),
            }
        }
        CambioEsquema::QuitarRegla(id) => {
            let Some(i) = nb.reglas.iter().position(|x| &x.id == id) else {
                return falla(CodigoDeError::OperacionVacia);
            };
            CambioEsquema::PonerRegla(Box::new(nb.reglas.remove(i)))
        }
        CambioEsquema::OrdenManual(vista, fila, orden) => {
            let Some(v) = nb.vistas.iter_mut().find(|x| &x.id == vista) else {
                return falla(CodigoDeError::VistaNoExiste);
            };
            let antes = match orden {
                None => v.manual.remove(fila),
                Some(o) => v.manual.insert(fila.clone(), o.clone()),
            };
            CambioEsquema::OrdenManual(vista.clone(), fila.clone(), antes)
        }
    };
    let inversa = Operacion::EditarEsquema {
        base: base.clone(),
        cambio: inverso,
    };
    ok(Aplicado::de(inversa), BTreeSet::new(), true)
}

fn editar_vista(
    e: &mut EstadoDeBase,
    base: &IdBase,
    id: &IdVista,
    vista: Option<&Vista>,
) -> Resultado<Hecho> {
    let nb = &mut e.base;
    let i = nb.vistas.iter().position(|v| &v.id == id);
    let antes = i.map(|i| nb.vistas[i].clone());
    let queda_viva = vista.is_some_and(|v| v.borrada.is_none());
    if !queda_viva
        && antes.as_ref().is_some_and(|a| a.borrada.is_none())
        && nb.vistas_vivas().len() <= 1
    {
        return falla(CodigoDeError::UltimaVista);
    }
    if vista.is_none() && antes.is_none() {
        return falla(CodigoDeError::VistaNoExiste);
    }
    if vista.is_some_and(|v| &v.id != id) {
        return falla(CodigoDeError::Conflicto);
    }
    match (vista, i) {
        (None, _) => nb.vistas.retain(|v| &v.id != id),
        (Some(v), None) => nb.vistas.push(v.clone()),
        (Some(v), Some(i)) => nb.vistas[i] = v.clone(),
    }
    let inversa = Operacion::EditarVista {
        base: base.clone(),
        id: id.clone(),
        vista: antes.map(Box::new),
    };
    ok(Aplicado::de(inversa), BTreeSet::new(), true)
}

fn lote(
    e: &mut EstadoDeBase,
    base: &IdBase,
    ops: &[Operacion],
    etiqueta: &str,
    ctx: &mut ContextoDeAplicacion,
) -> Resultado<Hecho> {
    let mut inversas = Vec::new();
    let mut creadas = Vec::new();
    let mut avisos = Vec::new();
    let mut filas = BTreeSet::new();
    let mut esquema = false;
    for o in ops {
        if o.base() != base {
            return falla(CodigoDeError::BaseNoExiste);
        }
        let r = paso(e, o, ctx)?;
        inversas.push(r.aplicado.inversa);
        creadas.extend(r.aplicado.creadas);
        avisos.extend(r.aplicado.avisos);
        filas.extend(r.filas);
        esquema |= r.esquema;
    }
    inversas.reverse();
    let aplicado = Aplicado {
        inversa: Operacion::Lote {
            base: base.clone(),
            ops: inversas,
            etiqueta: etiqueta.to_string(),
        },
        creadas,
        avisos,
    };
    ok(aplicado, filas, esquema)
}
