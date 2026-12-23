//! **Duplicar una base** con sus vistas y sus filas, sin que la copia toque
//! la original: las filas llevan ids nuevos y todo lo que la base dice de si
//! misma (las relaciones consigo misma, subtareas incluidas, el orden a mano
//! de cada vista, los filtros, las vistas enlazadas y las subpaginas) pasa a
//! las filas de la copia. Lo que apunta a otras bases se queda igual.
//!
//! Mas que Android 0.288 (`duplicarBase`), que pierde el orden a mano y deja
//! esas relaciones en las filas de la original.

use std::collections::BTreeMap;

use crate::modelo::*;
use crate::repositorio::RepositorioDeBases;
use crate::servicios::{Operacion, PlantillaDeBase};
use crate::validacion::{self, ContextoDeValidacion, Validacion};

pub const ETIQUETA: &str = "duplicar";

/// De cada fila de la original, su copia.
type Ids = BTreeMap<IdFila, IdFila>;

#[derive(Clone, Debug, PartialEq)]
pub struct Copia {
    pub base: IdBase,
    pub filas: usize,
    /// Las filas y los valores que ya no valian y no se copiaron.
    pub sin_copiar: usize,
}

/// Lo que `b` dice de si misma por el id `de`, al id `a`: el destino de sus
/// relaciones y las vistas enlazadas de sus plantillas. Lo hace todo
/// `crear_base`, que es quien sabe el id nuevo.
pub fn trasladar(b: &mut Base, de: &IdBase, a: &IdBase) {
    for p in &mut b.propiedades {
        if let ConfigProp::Relacion { destino, .. } = &mut p.config
            && destino == de
        {
            *destino = a.clone();
        }
        if let ConfigProp::Boton { acciones, .. } = &mut p.config {
            for x in acciones {
                if let AccionDeBoton::CrearFila { base: Some(b), .. } = x
                    && b == de
                {
                    *b = a.clone();
                }
            }
        }
    }
    for x in b.plantillas.iter_mut().flat_map(|t| &mut t.cuerpo) {
        trasladar_bloque(x, de, a);
    }
}

fn trasladar_bloque(b: &mut Bloque, de: &IdBase, a: &IdBase) {
    if let ClaseBloque::VistaEnlazada { base, .. } = &mut b.clase
        && base == de
    {
        *base = a.clone();
    }
}

fn en_fila(f: &mut IdFila, ids: &Ids) {
    if let Some(n) = ids.get(f) {
        *f = n.clone();
    }
}

/// Las filas de la original, por su copia; las demas (de otra base) quedan.
fn en_valor(v: &mut Valor, ids: &Ids) {
    if let Valor::Relacion(l) = v {
        *l = l.iter().map(|f| ids.get(f).unwrap_or(f).clone()).collect();
    }
}

fn en_operando(o: &mut Operando, ids: &Ids) {
    match o {
        Operando::Lit(v) => en_valor(v, ids),
        Operando::Lista(l) => l.iter_mut().for_each(|v| en_valor(v, ids)),
        Operando::Rango(a, b) => {
            en_valor(a, ids);
            en_valor(b, ids);
        }
        Operando::FechaRel(..) | Operando::EstaFila | Operando::Grupo(_) | Operando::Texto(_) => {}
    }
}

fn en_filtro(f: &mut Filtro, ids: &Ids) {
    match f {
        Filtro::Grupo { hijos, .. } => hijos.iter_mut().for_each(|h| en_filtro(h, ids)),
        Filtro::Condicion { valor, .. } => {
            if let Some(o) = valor {
                en_operando(o, ids);
            }
        }
    }
}

/// La clave de un grupo por relacion es el id de la fila.
fn en_agrupacion(a: &mut Agrupacion, ids: &Ids) {
    let clave = |s: &String| {
        ids.get(&IdFila::new(s.clone()))
            .map_or_else(|| s.clone(), |n| n.as_str().to_string())
    };
    a.orden_manual = a.orden_manual.iter().map(clave).collect();
    a.plegados = a.plegados.iter().map(clave).collect();
}

fn en_vista(v: &mut Vista, ids: &Ids) {
    // El orden de las que ya no estan no se lleva.
    v.manual = std::mem::take(&mut v.manual)
        .into_iter()
        .filter_map(|(f, o)| Some((ids.get(&f)?.clone(), o)))
        .collect();
    if let Some(f) = &mut v.filtro {
        en_filtro(f, ids);
    }
    for a in v.agrupar.iter_mut().chain(&mut v.subagrupar) {
        en_agrupacion(a, ids);
    }
}

fn en_bloque(b: &mut Bloque, ids: &Ids) {
    match &mut b.clase {
        ClaseBloque::Subpagina { fila } => en_fila(fila, ids),
        ClaseBloque::VistaEnlazada {
            propia,
            filtro_extra,
            ..
        } => {
            if let Some(v) = propia {
                en_vista(v, ids);
            }
            if let Some(f) = filtro_extra {
                en_filtro(f, ids);
            }
        }
        _ => {}
    }
}

fn en_plantilla(v: &mut ValorPlantilla, ids: &Ids) {
    if let ValorPlantilla::Fijo(v) = v {
        en_valor(v, ids);
    }
}

/// El esquema de la copia. La relacion con otra base se queda como propiedad
/// propia, sin tocar la inversa que tuviera alli; la de la base consigo misma
/// conserva su pareja (Padre y Subtareas), que tambien se copia.
fn esquema(base: &Base, ids: &Ids) -> Base {
    let mut b = base.clone();
    for p in &mut b.propiedades {
        if let ConfigProp::Relacion {
            destino,
            duenia,
            inversa,
            ..
        } = &mut p.config
            && *destino != base.id
        {
            *duenia = true;
            *inversa = None;
        }
        if let ConfigProp::Boton { acciones, .. } = &mut p.config {
            for x in acciones {
                match x {
                    AccionDeBoton::Poner { v: Some(v), .. } => en_plantilla(v, ids),
                    AccionDeBoton::CrearFila { valores, .. } => {
                        valores.values_mut().for_each(|v| en_plantilla(v, ids));
                    }
                    _ => {}
                }
            }
        }
    }
    for v in &mut b.vistas {
        en_vista(v, ids);
    }
    for t in &mut b.plantillas {
        t.valores.values_mut().for_each(|v| en_plantilla(v, ids));
        t.cuerpo.iter_mut().for_each(|x| en_bloque(x, ids));
    }
    for r in &mut b.reglas {
        if let Disparador::Cambia { a: Some(o), .. } = &mut r.cuando {
            en_operando(o, ids);
        }
        for h in &mut r.hacer {
            if let Accion::Poner { v, .. } = h {
                en_plantilla(v, ids);
            }
        }
    }
    b
}

/// Aplica todas de una vez o, si alguna no vale, las que se puedan. Da
/// cuantas quedaron fuera.
fn todas_o_las_que_se_pueda(
    repo: &mut dyn RepositorioDeBases,
    base: &IdBase,
    ops: Vec<Operacion>,
) -> usize {
    if ops.is_empty() {
        return 0;
    }
    let lote = Operacion::Lote {
        base: base.clone(),
        ops,
        etiqueta: ETIQUETA.into(),
    };
    if repo.aplicar(&lote).is_ok() {
        return 0;
    }
    let Operacion::Lote { ops, .. } = lote else {
        return 0;
    };
    ops.iter().filter(|o| repo.aplicar(o).is_err()).count()
}

/// **La copia de `id`**, con sus filas en el mismo orden. Los archivos siguen
/// siendo los mismos, enlazados. `nuevo_id`: el id de una fila nueva.
pub fn duplicar(
    repo: &mut dyn RepositorioDeBases,
    id: &IdBase,
    nombre: &str,
    nuevo_id: &mut dyn FnMut() -> String,
) -> Option<Copia> {
    let base = repo.base(id)?;
    let mut filas: Vec<Fila> = repo.filas(id).filas().cloned().collect();
    filas.sort_by(Fila::por_antiguedad);
    // Las copias nacen a la vez y entonces manda el id: en el mismo orden,
    // las filas sin orden a mano tampoco se mueven.
    let mut nuevos: Vec<IdFila> = filas.iter().map(|_| IdFila::new(nuevo_id())).collect();
    nuevos.sort();
    let ids: Ids = filas.iter().map(|f| f.id.clone()).zip(nuevos).collect();

    let copia = repo.crear_base(
        nombre,
        None,
        Some(&PlantillaDeBase {
            id: "copia".into(),
            nombre: nombre.into(),
            esquema: esquema(&base, &ids),
            filas_de_ejemplo: Vec::new(),
        }),
    );
    let mut sin_copiar = 0;
    let mut crear = Vec::new();
    let mut relacionar = Vec::new();
    for f in &filas {
        let fila = ids[&f.id].clone();
        let mut ctx = ContextoDeValidacion::nuevo(copia.clone());
        ctx.fila = Some(fila.clone());
        ctx.permitir_id = true;
        let mut valores = BTreeMap::new();
        for (pid, v) in &f.valores {
            let Some(p) = base
                .propiedad(pid)
                .filter(|p| p.borrada.is_none() && !p.tipo.es_calculado())
            else {
                continue;
            };
            if let (ConfigProp::Relacion { destino, .. }, Valor::Relacion(l)) = (&p.config, v)
                && destino == id
            {
                // Cuando esten todas las filas; las que ya no estaban en la
                // original no se arrastran.
                let l: std::collections::BTreeSet<IdFila> =
                    l.iter().filter_map(|x| ids.get(x).cloned()).collect();
                if !l.is_empty() {
                    relacionar.push(Operacion::PonerValor {
                        base: copia.clone(),
                        fila: fila.clone(),
                        prop: pid.clone(),
                        v: Some(Valor::Relacion(l)),
                    });
                }
                continue;
            }
            // Un valor que ya no vale (una opcion borrada) no deja fuera a
            // su fila.
            match validacion::validar(p, Some(v), &ctx) {
                Validacion::Ok { .. } => {
                    valores.insert(pid.clone(), v.clone());
                }
                Validacion::Rechazo(_) => sin_copiar += 1,
            }
        }
        let mut cuerpo = f.cuerpo.clone();
        for b in &mut cuerpo {
            trasladar_bloque(b, id, &copia);
            en_bloque(b, &ids);
        }
        crear.push(Operacion::CrearFila {
            base: copia.clone(),
            valores,
            cuerpo,
            plantilla: None,
            id: Some(fila),
            marca: None,
            padre: f.meta.padre.as_ref().map(|x| {
                let mut x = x.clone();
                en_fila(&mut x, &ids);
                x
            }),
        });
    }
    sin_copiar += todas_o_las_que_se_pueda(repo, &copia, crear);
    sin_copiar += todas_o_las_que_se_pueda(repo, &copia, relacionar);
    Some(Copia {
        filas: repo.filas(&copia).filas().count(),
        base: copia,
        sin_copiar,
    })
}
