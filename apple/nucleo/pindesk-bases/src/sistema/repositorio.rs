//! **El repositorio de las colecciones del sistema**
//! (`RepositorioDelSistema.kt`). Implementa [`RepositorioDeBases`] para los
//! ids `sistema:*`:
//! - **lee** una foto de la [`FuenteDelSistema`] y monta cada coleccion con
//!   [`ProveedorDeBaseDelSistema`] mas lo propio ([`AlmacenDeLoPropio`]);
//! - **se pone al dia** con [`RepositorioDelSistema::refrescar`] (la app lo
//!   llama cada vez que cambian sus mensajes), comparando fila a fila con lo
//!   anterior: la instantanea se actualiza **solo con las filas que
//!   cambiaron** y se apunta un [`CambioEnBase`] por coleccion afectada;
//! - **escribe** lo propio (propiedades, valores, vistas, plantillas) con el
//!   aplicador de siempre (misma validacion e inversa para deshacer) y lo
//!   calculado escribible con el [`EscritorDelSistema`]; lo demas se
//!   rechaza: no se crean ni se borran filas.
//!
//! En Android es asincrono (`Flow` de avisos); aqui es sincrono, como el
//! resto de repositorios de Windows: lee la foto la primera vez que alguien
//! mira y despues solo al llamar a `refrescar`.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::aplicador::{self, ContextoDeAplicacion, EstadoDeBase, Resultado};
use crate::modelo::*;
use crate::repositorio::{InstantaneaFilas, RepositorioDeBases};
use crate::servicios::*;

use super::datos::*;
use super::lo_propio::{AlmacenDeLoPropio, LoPropio};
use super::proveedor::{PropsDelSistema, ProveedorDeBaseDelSistema};

/// De donde salen los datos: una foto de lo que hay ahora.
pub trait FuenteDelSistema {
    fn foto(&self) -> FotoDelSistema;
}

/// Las escrituras que ya existen: etiqueta y fijado de un mensaje, hecha de
/// una tarea, nombre de un chat. Devuelve false si no se pudo; el
/// repositorio vuelve a leer la fuente justo despues.
pub trait EscritorDelSistema {
    fn poner(
        &mut self,
        b: BaseDelSistema,
        fila: &IdFila,
        prop: &str,
        v: Option<&Valor>,
        foto: &FotoDelSistema,
    ) -> bool;
}

struct Estado {
    fija: Base,
    calculadas: HashMap<IdFila, Fila>,
    propio: Option<LoPropio>,
    base: Base,
    filas: InstantaneaFilas,
}

#[derive(Default)]
struct Interior {
    foto: Option<FotoDelSistema>,
    estados: HashMap<BaseDelSistema, Estado>,
    version: i64,
    cambios: Vec<CambioEnBase>,
}

pub struct RepositorioDelSistema {
    fuente: Box<dyn FuenteDelSistema>,
    almacen: RefCell<Box<dyn AlmacenDeLoPropio>>,
    escritor: Option<Box<dyn EscritorDelSistema>>,
    proveedor: ProveedorDeBaseDelSistema,
    /// Identidades de quien escribe (`ap:<aparato>`, `cu:<cuenta>`).
    pub yo: BTreeSet<String>,
    aparato: String,
    reloj: Box<dyn FnMut() -> i64>,
    /// Que colecciones se ofrecen (por defecto, todas).
    activas: Vec<BaseDelSistema>,
    interior: RefCell<Interior>,
}

impl RepositorioDelSistema {
    pub fn new(
        fuente: Box<dyn FuenteDelSistema>,
        almacen: Box<dyn AlmacenDeLoPropio>,
        escritor: Option<Box<dyn EscritorDelSistema>>,
        textos: Box<dyn TextosDelSistema>,
        zona: &str,
        reloj: Box<dyn FnMut() -> i64>,
    ) -> Self {
        RepositorioDelSistema {
            fuente,
            almacen: RefCell::new(almacen),
            escritor,
            proveedor: ProveedorDeBaseDelSistema::new(textos, zona),
            yo: ["ap:PRUEBA".to_string()].into(),
            aparato: "PRUEBA".into(),
            reloj,
            activas: BaseDelSistema::TODAS.to_vec(),
            interior: RefCell::new(Interior::default()),
        }
    }

    /// Quien escribe (lo sabe la app al abrir su almacen).
    pub fn con_identidad(mut self, yo: BTreeSet<String>, aparato: &str) -> Self {
        self.yo = yo;
        self.aparato = aparato.into();
        self
    }

    /// Solo estas colecciones.
    pub fn con_activas(mut self, activas: Vec<BaseDelSistema>) -> Self {
        self.activas = activas;
        self
    }

    /// Vuelve a leer la fuente y apunta lo que cambio.
    pub fn refrescar(&self) {
        let nueva = self.fuente.foto();
        let mut i = self.interior.borrow_mut();
        let i = &mut *i;
        for &b in &self.activas {
            let antes = i.estados.remove(&b);
            let propio = match &antes {
                Some(e) => e.propio.clone(),
                None => self.almacen.borrow().leer(b),
            };
            let fija = self.proveedor.esquema(b, &nueva);
            let calc: HashMap<IdFila, Fila> = self
                .proveedor
                .filas(b, &nueva)
                .into_iter()
                .map(|f| (f.id.clone(), f))
                .collect();
            let base = combinar(&fija, propio.as_ref());
            let Some(antes) = antes else {
                i.version += 1;
                let filas = calc
                    .values()
                    .map(|f| con_propio(f, propio.as_ref(), &base))
                    .collect();
                let filas = InstantaneaFilas::de(b.id(), filas, i.version);
                i.estados.insert(
                    b,
                    Estado {
                        fija,
                        calculadas: calc,
                        propio,
                        base,
                        filas,
                    },
                );
                continue;
            };
            let cambiadas: Vec<Fila> = calc
                .iter()
                .filter(|(id, f)| antes.calculadas.get(*id) != Some(*f))
                .map(|(_, f)| con_propio(f, propio.as_ref(), &base))
                .collect();
            let quitadas: BTreeSet<IdFila> = antes
                .calculadas
                .keys()
                .filter(|id| !calc.contains_key(*id))
                .cloned()
                .collect();
            let esquema = antes.fija != fija;
            if cambiadas.is_empty() && quitadas.is_empty() && !esquema {
                i.estados.insert(b, antes);
                continue;
            }
            let filas = if cambiadas.is_empty() && quitadas.is_empty() {
                antes.filas.clone()
            } else {
                antes.filas.con(&cambiadas, &quitadas)
            };
            let mut ids: BTreeSet<IdFila> = cambiadas.iter().map(|f| f.id.clone()).collect();
            ids.extend(quitadas);
            i.cambios.push(CambioEnBase {
                base: b.id(),
                filas: ids,
                esquema,
            });
            i.estados.insert(
                b,
                Estado {
                    fija,
                    calculadas: calc,
                    propio,
                    base,
                    filas,
                },
            );
        }
        i.foto = Some(nueva);
    }

    fn cargado(&self) {
        if self.interior.borrow().foto.is_none() {
            self.refrescar();
        }
    }

    /// La ultima foto leida (para el escritor y las pruebas).
    pub fn foto(&self) -> Option<FotoDelSistema> {
        self.interior.borrow().foto.clone()
    }

    /// Hace `f` con la ultima foto, sin copiarla (el indice del Inbox).
    pub fn con_foto<R>(&self, f: impl FnOnce(&FotoDelSistema) -> R) -> R {
        self.cargado();
        match self.interior.borrow().foto.as_ref() {
            Some(x) => f(x),
            None => f(&FotoDelSistema::default()),
        }
    }

    fn una(&mut self, b: BaseDelSistema, op: &Operacion) -> Resultado<Aplicado> {
        // Lo calculado escribible: por la escritura de siempre.
        if let Operacion::PonerValor {
            base,
            fila,
            prop,
            v,
            ..
        } = op
        {
            if PropsDelSistema::es_del_sistema(prop) {
                if !PropsDelSistema::es_escribible(prop) || self.escritor.is_none() {
                    return fallo(CodigoDeError::PropiedadCalculada, Some(prop));
                }
                let (antes, foto) = {
                    let i = self.interior.borrow();
                    let antes = i.estados.get(&b).and_then(|e| {
                        e.filas
                            .fila(fila)
                            .and_then(|f| f.valores.get(prop).cloned())
                    });
                    (antes, i.foto.clone())
                };
                let hecho = match (foto, self.escritor.as_mut()) {
                    (Some(f), Some(e)) => e.poner(b, fila, prop.as_str(), v.as_ref(), &f),
                    _ => false,
                };
                if !hecho {
                    return fallo(CodigoDeError::ValorNoValido, Some(prop));
                }
                self.refrescar();
                return Ok(Aplicado::de(Operacion::PonerValor {
                    base: base.clone(),
                    fila: fila.clone(),
                    prop: prop.clone(),
                    v: antes,
                }));
            }
        }
        let zona = self.proveedor.zona().to_string();
        let yo = self.yo.clone();
        let aparato = self.aparato.clone();
        let mut i = self.interior.borrow_mut();
        let i = &mut *i;
        let Some(e) = i.estados.get(&b) else {
            return fallo(CodigoDeError::BaseNoExiste, None);
        };
        if let Some(error) = permitida(e, op) {
            return Err(error);
        }
        let estado = EstadoDeBase {
            base: e.base.clone(),
            filas: e.filas.filas().map(|f| (f.id.clone(), f.clone())).collect(),
            papelera: BTreeMap::new(),
        };
        let mut nuevo = || IdFila::new("");
        let mut ctx = ContextoDeAplicacion {
            yo,
            aparato,
            ahora: self.reloj.as_mut(),
            nuevo_id_fila: &mut nuevo,
            zona,
            chat_de_mensaje: Box::new(|_| None),
            existe_fila: Box::new(|_, _| None),
        };
        let a = aplicador::aplicar(&estado, op, &mut ctx)?;
        drop(ctx);
        // Lo propio que queda: esquema (propias, ajustes de las calculadas,
        // vistas, plantillas) y valores propios.
        let propias: Vec<Propiedad> = a
            .estado
            .base
            .propiedades
            .iter()
            .filter(|p| {
                !PropsDelSistema::es_del_sistema(&p.id)
                    || e.fija.propiedad(&p.id).is_some_and(|f| cosmetico(f, p))
            })
            .cloned()
            .collect();
        let ids_propios: BTreeSet<IdProp> = propias
            .iter()
            .filter(|p| !PropsDelSistema::es_del_sistema(&p.id))
            .map(|p| p.id.clone())
            .collect();
        let esquema = Base {
            propiedades: propias,
            nombre: String::new(),
            fuente: Some(b.id().as_str().into()),
            ..a.estado.base.clone()
        };
        let mut valores = BTreeMap::new();
        for f in a.estado.filas.values() {
            let v: BTreeMap<IdProp, Valor> = f
                .valores
                .iter()
                .filter(|(k, _)| ids_propios.contains(*k))
                .map(|(k, v)| (k.clone(), v.clone()))
                .collect();
            if !v.is_empty() {
                valores.insert(f.id.clone(), v);
            }
        }
        let propio = LoPropio { esquema, valores };
        self.almacen.borrow_mut().guardar(b, &propio);
        let base = combinar(&e.fija, Some(&propio));
        let filas = if a.esquema {
            i.version += 1;
            InstantaneaFilas::de(
                b.id(),
                e.calculadas
                    .values()
                    .map(|f| con_propio(f, Some(&propio), &base))
                    .collect(),
                i.version,
            )
        } else {
            let cambiadas: Vec<Fila> = a
                .filas
                .iter()
                .filter_map(|id| {
                    e.calculadas
                        .get(id)
                        .map(|f| con_propio(f, Some(&propio), &base))
                })
                .collect();
            e.filas.con(&cambiadas, &BTreeSet::new())
        };
        let Some(e) = i.estados.remove(&b) else {
            return fallo(CodigoDeError::BaseNoExiste, None);
        };
        i.estados.insert(
            b,
            Estado {
                fija: e.fija,
                calculadas: e.calculadas,
                propio: Some(propio),
                base,
                filas,
            },
        );
        i.cambios.push(CambioEnBase {
            base: b.id(),
            filas: a.filas,
            esquema: a.esquema,
        });
        Ok(a.aplicado)
    }
}

fn fallo<T>(c: CodigoDeError, p: Option<&IdProp>) -> Resultado<T> {
    Err(ErrorDeBase {
        prop: p.cloned(),
        ..ErrorDeBase::de(c)
    })
}

fn error(c: CodigoDeError, p: Option<&IdProp>) -> Option<ErrorDeBase> {
    fallo::<()>(c, p).err()
}

/// Que no se puede hacer en una coleccion del sistema (nada = se puede).
fn permitida(e: &Estado, op: &Operacion) -> Option<ErrorDeBase> {
    use CodigoDeError::*;
    let calculada = |p: &IdProp| {
        if PropsDelSistema::es_del_sistema(p) {
            error(PropiedadCalculada, Some(p))
        } else {
            None
        }
    };
    match op {
        Operacion::CrearFila { .. }
        | Operacion::BorrarFilas { .. }
        | Operacion::RestaurarFilas { .. }
        | Operacion::EditarBloques { .. } => error(SinPermiso, None),
        Operacion::PonerValor { prop, .. } => calculada(prop),
        Operacion::EditarEsquema { cambio, .. } => match cambio {
            CambioEsquema::Cabecera { .. } | CambioEsquema::Extra { .. } => error(SinPermiso, None),
            CambioEsquema::PonerPropiedad(p) => match e.fija.propiedad(&p.id) {
                Some(f) if cosmetico(f, p) && p.borrada.is_none() => None,
                Some(_) => error(PropiedadCalculada, Some(&p.id)),
                None => None,
            },
            CambioEsquema::QuitarPropiedad(id) => calculada(id),
            CambioEsquema::PonerOpcion(id, _) => calculada(id),
            CambioEsquema::QuitarOpcion(id, _) => calculada(id),
            _ => None,
        },
        Operacion::EditarVista { .. }
        | Operacion::Lote { .. }
        | Operacion::EnVariasBases { .. } => None,
    }
}

/// De una calculada solo se cambia lo que no toca el dato: nombre, orden,
/// ocultarla, descripcion, «ver en la ficha».
fn cosmetico(fija: &Propiedad, p: &Propiedad) -> bool {
    p.tipo == fija.tipo && p.config == fija.config
}

fn combinar(fija: &Base, propio: Option<&LoPropio>) -> Base {
    let Some(propio) = propio else {
        return fija.clone();
    };
    let ajustes: HashMap<&IdProp, &Propiedad> = propio
        .esquema
        .propiedades
        .iter()
        .map(|p| (&p.id, p))
        .collect();
    let mut props: Vec<Propiedad> = fija
        .propiedades
        .iter()
        .map(|f| match ajustes.get(&f.id) {
            Some(a) => Propiedad {
                nombre: if a.nombre.trim().is_empty() {
                    f.nombre.clone()
                } else {
                    a.nombre.clone()
                },
                orden: a.orden.clone(),
                oculta: a.oculta,
                descripcion: a.descripcion.clone(),
                ver_en_ficha: a.ver_en_ficha,
                ..f.clone()
            },
            None => f.clone(),
        })
        .collect();
    props.extend(
        propio
            .esquema
            .propiedades
            .iter()
            .filter(|p| !PropsDelSistema::es_del_sistema(&p.id))
            .cloned(),
    );
    let vistas = if propio.esquema.vistas.is_empty() {
        fija.vistas.clone()
    } else {
        let propias: BTreeSet<&IdVista> = propio.esquema.vistas.iter().map(|v| &v.id).collect();
        fija.vistas
            .iter()
            .filter(|v| !propias.contains(&v.id))
            .chain(propio.esquema.vistas.iter())
            .cloned()
            .collect()
    };
    Base {
        propiedades: props,
        vistas,
        plantillas: propio.esquema.plantillas.clone(),
        reglas: propio.esquema.reglas.clone(),
        ..fija.clone()
    }
}

fn con_propio(f: &Fila, propio: Option<&LoPropio>, base: &Base) -> Fila {
    let Some(v) = propio.and_then(|p| p.valores.get(&f.id)) else {
        return f.clone();
    };
    let mut r = f.clone();
    for (k, x) in v {
        if base.propiedad(k).is_some_and(|p| p.borrada.is_none()) {
            r.valores.insert(k.clone(), x.clone());
        }
    }
    r
}

impl RepositorioDeBases for RepositorioDelSistema {
    fn bases(&self) -> Vec<ResumenBase> {
        self.cargado();
        let i = self.interior.borrow();
        self.activas
            .iter()
            .filter_map(|b| {
                i.estados.get(b).map(|e| ResumenBase {
                    id: b.id(),
                    nombre: e.base.nombre.clone(),
                    icono: e.base.icono.clone(),
                    chat: e.base.chat.clone(),
                    filas: e.filas.tamano(),
                    dentro_de: None,
                    fuente: Some(b.id().as_str().into()),
                    permisos: e.base.permisos.clone(),
                    editado: e.filas.filas().map(|f| f.meta.editado).max().unwrap_or(0),
                    descripcion: None,
                    en_papelera: None,
                })
            })
            .collect()
    }

    fn base(&self, id: &IdBase) -> Option<Base> {
        let b = BaseDelSistema::de(id)?;
        self.cargado();
        self.interior
            .borrow()
            .estados
            .get(&b)
            .map(|e| e.base.clone())
    }

    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        let Some(b) = BaseDelSistema::de(id) else {
            return InstantaneaFilas::vacia(id.clone());
        };
        self.cargado();
        self.interior
            .borrow()
            .estados
            .get(&b)
            .map(|e| e.filas.clone())
            .unwrap_or_else(|| InstantaneaFilas::vacia(id.clone()))
    }

    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        if matches!(op, Operacion::EnVariasBases { .. }) {
            // La reparte `RepositorioConSistema`.
            return fallo(CodigoDeError::BaseNoExiste, None);
        }
        let Some(b) = BaseDelSistema::de(op.base()) else {
            return fallo(CodigoDeError::BaseNoExiste, None);
        };
        self.cargado();
        let ops: Vec<&Operacion> = match op {
            Operacion::Lote { ops, .. } => ops.iter().collect(),
            otra => vec![otra],
        };
        let mut inversas: Vec<Operacion> = Vec::new();
        for o in ops {
            match self.una(b, o) {
                Ok(a) => inversas.push(a.inversa),
                Err(e) => {
                    // Lo hecho del lote, deshecho (lo mejor posible).
                    for inv in inversas.iter().rev() {
                        let _ = self.una(b, inv);
                    }
                    return Err(e);
                }
            }
        }
        let inversa = match op {
            Operacion::Lote { base, etiqueta, .. } => Operacion::Lote {
                base: base.clone(),
                ops: inversas.into_iter().rev().collect(),
                etiqueta: etiqueta.clone(),
            },
            _ => match inversas.pop() {
                Some(i) => i,
                None => return fallo(CodigoDeError::OperacionVacia, None),
            },
        };
        Ok(Aplicado::de(inversa))
    }

    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        std::mem::take(&mut self.interior.borrow_mut().cambios)
    }

    /// Las colecciones del sistema no se crean: quien llama debe usar el
    /// repositorio propio (lo hace [`RepositorioConSistema`]). Devuelve un id
    /// que no existe.
    fn crear_base(
        &mut self,
        _nombre: &str,
        _dentro_de: Option<IdFila>,
        _desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        IdBase::new(IdBase::PREFIJO_SISTEMA)
    }
}

/// **Las colecciones de siempre y las del sistema en un solo repositorio**:
/// lo que pide la pantalla va a uno u otro por el id (`sistema:*`). Las
/// colecciones nuevas, siempre al propio.
pub struct RepositorioConSistema<R: RepositorioDeBases> {
    pub propio: R,
    pub sistema: RepositorioDelSistema,
}

impl<R: RepositorioDeBases> RepositorioConSistema<R> {
    pub fn new(propio: R, sistema: RepositorioDelSistema) -> Self {
        RepositorioConSistema { propio, sistema }
    }
}

impl<R: RepositorioDeBases> RepositorioDeBases for RepositorioConSistema<R> {
    fn bases(&self) -> Vec<ResumenBase> {
        let mut v = self.propio.bases();
        v.extend(self.sistema.bases());
        v
    }
    fn bases_en_la_papelera(&self) -> Vec<ResumenBase> {
        self.propio.bases_en_la_papelera()
    }
    fn base(&self, id: &IdBase) -> Option<Base> {
        if id.es_del_sistema() {
            self.sistema.base(id)
        } else {
            self.propio.base(id)
        }
    }
    fn filas(&self, id: &IdBase) -> InstantaneaFilas {
        if id.es_del_sistema() {
            self.sistema.filas(id)
        } else {
            self.propio.filas(id)
        }
    }
    fn aplicar(&mut self, op: &Operacion) -> Resultado<Aplicado> {
        if let Operacion::EnVariasBases { base, partes } = op {
            return aplicar_por_partes(base, partes, &mut |p| self.aplicar(p));
        }
        if op.base().es_del_sistema() {
            self.sistema.aplicar(op)
        } else {
            self.propio.aplicar(op)
        }
    }
    fn tomar_cambios(&mut self) -> Vec<CambioEnBase> {
        let mut v = self.propio.tomar_cambios();
        v.extend(self.sistema.tomar_cambios());
        v
    }
    fn crear_base(
        &mut self,
        nombre: &str,
        dentro_de: Option<IdFila>,
        desde: Option<&PlantillaDeBase>,
    ) -> IdBase {
        self.propio.crear_base(nombre, dentro_de, desde)
    }
    fn aplicar_como(&mut self, op: &Operacion, origen: &'static str) -> Resultado<Aplicado> {
        if let Operacion::EnVariasBases { base, partes } = op {
            return aplicar_por_partes(base, partes, &mut |p| self.aplicar_como(p, origen));
        }
        if op.base().es_del_sistema() {
            self.sistema.aplicar(op)
        } else {
            self.propio.aplicar_como(op, origen)
        }
    }
    fn historial_de_fila(
        &self,
        base: &IdBase,
        fila: &IdFila,
    ) -> Vec<crate::historial::EntradaDeHistorial> {
        if base.es_del_sistema() {
            Vec::new()
        } else {
            self.propio.historial_de_fila(base, fila)
        }
    }
}
