//! **Comprobador de tipos y compilador** (§7.2; `Compilador.kt`,
//! `Operadores.kt`). La sintaxis se convierte en un arbol de [`Ex`] ya
//! resuelto. Las formulas que usan otras formulas o resumenes se compilan aqui
//! mismo (una [`Sesion`] por esquema), y asi se detectan los ciclos (E-CICLO)
//! y las cadenas de resumenes entre bases (E-RESUMEN-CADENA).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

use super::analizador::{Analizador, Clase, Sintaxis};
use super::ex::{Destino, Ex, Lector, Nodo};
use super::funciones;
use super::hondura;
use super::lexico::normalizar;
use super::nucleo::*;
use super::resumenes;
use super::textos::{Arg, TextosDeFormulas, claves};
use super::{MotorDeFormulas, ResolverRelacion};
use crate::modelo::*;
use crate::servicios::{Dato, ErrorDeFormula};

/// Lo que se sabe de una propiedad dentro de las formulas.
pub(crate) struct InfoProp {
    pub prop: Propiedad,
    pub tipo: TipoF,
    pub lector: Arc<Lector>,
    /// Saltos entre bases de propiedades calculadas (para E-RESUMEN-CADENA).
    pub saltos: i32,
    pub deps: Vec<IdProp>,
    pub formato: Option<FormatoDeResultado>,
    pub usa_ahora: bool,
    /// No se puede usar: (codigo, mensaje), en la posicion de la referencia.
    pub fallo: Option<(String, String)>,
    /// Se compilo tocando un ciclo: no se guarda en el memo de la sesion.
    pub ciclo: bool,
    /// Lo hondo que es al leerla, con las que lee ella ([`hondura::MAX`]).
    pub alto: u32,
}

impl InfoProp {
    fn simple(prop: &Propiedad, tipo: TipoF, lector: Lector) -> InfoProp {
        InfoProp {
            prop: prop.clone(),
            tipo,
            lector: Arc::new(lector),
            saltos: 0,
            deps: Vec::new(),
            formato: None,
            usa_ahora: false,
            fallo: None,
            ciclo: false,
            alto: 0,
        }
    }

    fn con_fallo(prop: &Propiedad, codigo: &str, mensaje: String, ciclo: bool) -> InfoProp {
        InfoProp {
            fallo: Some((codigo.to_string(), mensaje)),
            ciclo,
            ..InfoProp::simple(prop, TipoF::Desc, Lector::Nada)
        }
    }

    pub fn calculada(&self) -> bool {
        matches!(self.prop.tipo, TipoProp::Formula | TipoProp::Resumen)
    }

    pub fn destino(&self) -> Destino {
        Destino {
            prop: self.prop.clone(),
            lector: self.lector.clone(),
        }
    }
}

fn anadir(v: &mut Vec<IdProp>, id: &IdProp) {
    if !v.contains(id) {
        v.push(id.clone());
    }
}

/// Estado de una compilacion entera (puede abarcar varias bases).
pub(crate) struct Raiz<'r> {
    pub motor: &'r MotorDeFormulas,
    pub resolver: &'r dyn ResolverRelacion,
    pub sesiones: RefCell<Vec<Rc<Sesion>>>,
    /// Esquemas que se pidieron al resolver (para validar la cache de compiladas).
    pub consultados: RefCell<super::Consultados>,
    /// Nodos en los que se esta dentro al compilar.
    nodos: Cell<u32>,
}

impl<'r> Raiz<'r> {
    pub fn new(motor: &'r MotorDeFormulas, resolver: &'r dyn ResolverRelacion) -> Self {
        Raiz {
            motor,
            resolver,
            sesiones: RefCell::new(Vec::new()),
            consultados: RefCell::new(Vec::new()),
            nodos: Cell::new(0),
        }
    }

    pub fn esquema(&self, destino: &IdBase) -> Option<Arc<Vec<Propiedad>>> {
        let e = self.resolver.esquema(destino);
        let mut c = self.consultados.borrow_mut();
        if !c.iter().any(|(b, _)| b == destino) {
            c.push((destino.clone(), e.clone()));
        }
        e
    }

    pub fn sesion(&self, esquema: Arc<Vec<Propiedad>>, nivel: i32) -> Rc<Sesion> {
        let mut ss = self.sesiones.borrow_mut();
        if let Some(s) = ss
            .iter()
            .find(|s| Arc::ptr_eq(&s.esquema, &esquema) || *s.esquema == *esquema)
        {
            return s.clone();
        }
        let s = Rc::new(Sesion::new(ss.len(), esquema, nivel));
        ss.push(s.clone());
        s
    }

    fn por_indice(&self, i: usize) -> Rc<Sesion> {
        self.sesiones.borrow()[i].clone()
    }

    fn textos(&self) -> &dyn TextosDeFormulas {
        self.motor.textos.as_ref()
    }
}

/// Compilacion dentro de un esquema: propiedades por nombre, memo y pila.
pub(crate) struct Sesion {
    pub idx: usize,
    pub esquema: Arc<Vec<Propiedad>>,
    pub nivel: i32,
    vivas: Vec<Propiedad>,
    por_nombre: HashMap<String, usize>,
    memo: RefCell<HashMap<IdProp, Rc<InfoProp>>>,
    pila: RefCell<Vec<Propiedad>>,
    /// La propiedad que se esta compilando desde fuera, si se sabe.
    pub propia: RefCell<Option<IdProp>>,
    /// Fuente de la formula raiz: una formula del esquema con esa fuente es «ella misma».
    pub fuente_raiz: RefCell<Option<String>>,
    /// La formula raiz es la de `propia`; si no (`id_prop` de un resumen), leerla arriba no es un ciclo.
    pub propia_es_raiz: Cell<bool>,
}

impl Sesion {
    fn new(idx: usize, esquema: Arc<Vec<Propiedad>>, nivel: i32) -> Sesion {
        let vivas: Vec<Propiedad> = esquema
            .iter()
            .filter(|p| p.borrada.is_none())
            .cloned()
            .collect();
        let mut por_nombre = HashMap::new();
        for (i, p) in vivas.iter().enumerate() {
            por_nombre.entry(normalizar(p.nombre.trim())).or_insert(i);
        }
        Sesion {
            idx,
            esquema,
            nivel,
            vivas,
            por_nombre,
            memo: RefCell::new(HashMap::new()),
            pila: RefCell::new(Vec::new()),
            propia: RefCell::new(None),
            fuente_raiz: RefCell::new(None),
            propia_es_raiz: Cell::new(true),
        }
    }

    pub fn buscar(&self, nombre: &str) -> Option<Propiedad> {
        self.vivas
            .iter()
            .find(|p| p.nombre == nombre)
            .or_else(|| {
                self.por_nombre
                    .get(&normalizar(nombre.trim()))
                    .map(|&i| &self.vivas[i])
            })
            .cloned()
    }

    pub fn por_id(&self, id: &IdProp) -> Option<Propiedad> {
        self.vivas.iter().find(|p| &p.id == id).cloned()
    }

    pub fn sugerencia(&self, nombre: &str) -> Option<String> {
        resumenes::parecido(nombre, self.vivas.iter().map(|p| p.nombre.as_str()))
    }

    fn es_ella(&self, p: &Propiedad) -> bool {
        let propia = self.propia.borrow();
        (propia.as_ref() == Some(&p.id)
            && (self.propia_es_raiz.get() || !self.pila.borrow().is_empty()))
            || (propia.is_none()
                && self.nivel == 0
                && self
                    .fuente_raiz
                    .borrow()
                    .as_ref()
                    .is_some_and(|f| match &p.config {
                        ConfigProp::Formula { fuente } => fuente == f,
                        _ => false,
                    }))
    }

    /// ¿Ciclo? Si `p` ya se esta compilando (o es la raiz), el error con el camino.
    fn ciclo(&self, raiz: &Raiz, p: &Propiedad) -> Option<InfoProp> {
        let pila = self.pila.borrow();
        let i = pila.iter().position(|x| x.id == p.id);
        let t = raiz.textos();
        let camino = |desde: usize| {
            let mut nombres: Vec<&str> = pila[desde..].iter().map(|x| x.nombre.as_str()).collect();
            nombres.push(&p.nombre);
            nombres
                .iter()
                .map(|n| format!("\"{n}\""))
                .collect::<Vec<_>>()
                .join(" → ")
        };
        let mensaje = match i {
            None if self.es_ella(p) => t.texto(claves::CICLO, &[camino(0).into()]),
            Some(i) => {
                if self.es_ella(p) {
                    t.texto(claves::CICLO, &[camino(i + 1).into()])
                } else {
                    t.texto(
                        claves::CICLO_OTRA,
                        &[p.nombre.clone().into(), camino(i + 1).into()],
                    )
                }
            }
            None => return None,
        };
        Some(InfoProp::con_fallo(p, "E-CICLO", mensaje, true))
    }

    /// La sesion del destino de una relacion; nada = sin acceso.
    fn destino(
        self: &Rc<Self>,
        raiz: &Raiz,
        destino: &IdBase,
        inversa: Option<&IdProp>,
    ) -> (Option<usize>, bool) {
        let inv = inversa.and_then(|i| self.por_id(i));
        let misma = inv.is_some_and(|inv| {
            inv.tipo == TipoProp::Relacion
                && matches!(&inv.config, ConfigProp::Relacion { destino: d, .. } if d == destino)
        });
        if misma {
            return (Some(self.idx), true);
        }
        let Some(e) = raiz.esquema(destino) else {
            return (None, false);
        };
        if Arc::ptr_eq(&e, &self.esquema) || *e == *self.esquema {
            return (Some(self.idx), true);
        }
        if self.nivel >= 3 {
            return (None, false);
        }
        (Some(raiz.sesion(e, self.nivel + 1).idx), false)
    }
}

/// Lo que se sabe de `p` (con el memo de la sesion).
pub(crate) fn info(raiz: &Raiz, s: &Rc<Sesion>, p: &Propiedad) -> Rc<InfoProp> {
    if let Some(i) = s.memo.borrow().get(&p.id) {
        return i.clone();
    }
    let nodos = raiz.nodos.get();
    raiz.nodos.set(nodos + hondura::PROPIEDAD);
    let r = Rc::new(match p.tipo {
        TipoProp::Formula => formula(raiz, s, p),
        TipoProp::Resumen => resumen(raiz, s, p),
        TipoProp::Relacion => relacion(raiz, s, p),
        _ => {
            let mut i = InfoProp::simple(p, tipo_de(p), guardado(p));
            if matches!(p.config, ConfigProp::Numero { .. }) {
                i.formato = Some(FormatoDeResultado::Numero(p.config.clone()));
            }
            i
        }
    });
    raiz.nodos.set(nodos);
    if !r.ciclo {
        s.memo.borrow_mut().insert(p.id.clone(), r.clone());
    }
    r
}

fn formula(raiz: &Raiz, s: &Rc<Sesion>, p: &Propiedad) -> InfoProp {
    if let Some(c) = s.ciclo(raiz, p) {
        return c;
    }
    let fuente = match &p.config {
        ConfigProp::Formula { fuente } => fuente.clone(),
        _ => String::new(),
    };
    s.pila.borrow_mut().push(p.clone());
    let c = Compilador::new(raiz, s.clone(), &fuente).compilar();
    s.pila.borrow_mut().pop();
    if let Some(e0) = c.errores.first() {
        return if e0.codigo == "E-CICLO" || e0.codigo == "E-RESUMEN-CADENA" {
            InfoProp::con_fallo(p, &e0.codigo, e0.mensaje.clone(), c.ciclo)
        } else {
            let m = raiz
                .textos()
                .texto(claves::PROP_CON_ERROR, &[p.nombre.clone().into()]);
            InfoProp::con_fallo(p, "E-PROP", m, c.ciclo)
        };
    }
    let tipo = c.raiz.as_ref().map_or(TipoF::Vacio, |r| r.tipo.clone());
    let formato = c.raiz.as_ref().and_then(|r| r.formato.clone());
    let mut deps = c.deps.clone();
    anadir(&mut deps, &p.id);
    InfoProp {
        prop: p.clone(),
        tipo,
        lector: Arc::new(Lector::Formula {
            prop: p.id.clone(),
            raiz: c.raiz.map(Arc::new),
            fuente: c.fuente.clone(),
        }),
        saltos: c.saltos,
        deps,
        formato,
        usa_ahora: c.usa_ahora,
        fallo: None,
        ciclo: c.ciclo,
        alto: c.alto + hondura::PROPIEDAD,
    }
}

fn relacion(raiz: &Raiz, s: &Rc<Sesion>, p: &Propiedad) -> InfoProp {
    let ConfigProp::Relacion {
        destino,
        duenia,
        inversa,
        ..
    } = &p.config
    else {
        return InfoProp::simple(p, TipoF::Filas(None), Lector::Nada);
    };
    let (ses, misma) = s.destino(raiz, destino, inversa.as_ref());
    let info = Arc::new(InfoRelacion {
        prop: p.id.clone(),
        destino: destino.clone(),
        sesion: ses,
        misma_base: misma,
        inversa: if *duenia { None } else { inversa.clone() },
    });
    InfoProp::simple(p, TipoF::Filas(Some(info.clone())), Lector::Relacion(info))
}

fn resumen(raiz: &Raiz, s: &Rc<Sesion>, p: &Propiedad) -> InfoProp {
    if let Some(c) = s.ciclo(raiz, p) {
        return c;
    }
    let ConfigProp::Resumen {
        relacion: rel_id,
        propiedad,
        funcion,
        filtro,
    } = &p.config
    else {
        return InfoProp::simple(p, TipoF::Vacio, Lector::Nada);
    };
    let prohibido = || {
        let m = raiz
            .textos()
            .texto(claves::PROP_CON_ERROR, &[p.nombre.clone().into()]);
        InfoProp::con_fallo(p, "E-PROP", m, false)
    };
    let Some(rel) = s.por_id(rel_id).filter(|r| r.tipo == TipoProp::Relacion) else {
        return prohibido();
    };
    let ir = info(raiz, s, &rel);
    let TipoF::Filas(Some(info_rel)) = &ir.tipo else {
        return prohibido();
    };
    let info_rel = info_rel.clone();
    s.pila.borrow_mut().push(p.clone());
    let r = (|| {
        let sd = info_rel.sesion.map(|i| raiz.por_indice(i));
        let destino: Option<Rc<InfoProp>> = match propiedad {
            Some(id) => {
                let Some(dp) = sd.as_ref().and_then(|sd| sd.por_id(id)) else {
                    return prohibido();
                };
                Some(info(raiz, sd.as_ref().unwrap_or(s), &dp))
            }
            None => None,
        };
        if let Some(d) = &destino
            && let Some((cod, msg)) = &d.fallo
        {
            return InfoProp::con_fallo(p, cod, msg.clone(), d.ciclo);
        }
        if let Some(d) = &destino
            && d.calculada()
            && d.saltos >= 1
        {
            let m = raiz.textos().texto(claves::RESUMEN_CADENA, &[]);
            return InfoProp::con_fallo(p, "E-RESUMEN-CADENA", m, false);
        }
        let tipo = resumenes::tipo(*funcion, destino.as_ref().map(|d| &d.tipo));
        let formato =
            resumenes::formato(*funcion, destino.as_ref().and_then(|d| d.formato.as_ref()));
        let saltos = i32::from(destino.as_ref().is_some_and(|d| d.calculada()));
        let mut deps = vec![p.id.clone()];
        anadir(&mut deps, &rel.id);
        if info_rel.misma_base
            && let Some(d) = &destino
        {
            for x in &d.deps {
                anadir(&mut deps, x);
            }
        }
        InfoProp {
            prop: p.clone(),
            tipo,
            lector: Arc::new(Lector::Resumen {
                propiedad: propiedad.clone(),
                funcion: *funcion,
                filtro: filtro.clone(),
                rel: info_rel.clone(),
                destino: destino.as_ref().map(|d| Arc::new(d.destino())),
                esquema: sd.as_ref().map(|s| s.esquema.clone()),
            }),
            saltos,
            deps,
            formato,
            usa_ahora: destino.as_ref().is_some_and(|d| d.usa_ahora),
            fallo: None,
            ciclo: destino.as_ref().is_some_and(|d| d.ciclo),
            alto: destino.as_ref().map_or(0, |d| d.alto) + hondura::PROPIEDAD,
        }
    })();
    s.pila.borrow_mut().pop();
    r
}

/// Tipo de cada propiedad guardada (§7.2).
fn tipo_de(p: &Propiedad) -> TipoF {
    use TipoProp as T;
    match p.tipo {
        T::Titulo
        | T::Texto
        | T::Url
        | T::Correo
        | T::Telefono
        | T::Lugar
        | T::Seleccion
        | T::Estado
        | T::CreadoPor
        | T::EditadoPor => TipoF::Txt,
        T::Numero | T::Id | T::Archivos => TipoF::Num,
        T::Multi | T::Persona => TipoF::Lista(Box::new(TipoF::Txt)),
        T::Casilla => TipoF::Log,
        T::Fecha | T::Creado | T::Editado => TipoF::Fecha,
        T::Relacion => TipoF::Filas(None),
        T::Resumen | T::Formula | T::Boton => TipoF::Desc,
    }
}

/// Lector de las propiedades guardadas y de las de metadatos.
fn guardado(p: &Propiedad) -> Lector {
    use TipoProp as T;
    let id = p.id.clone();
    match p.tipo {
        T::Titulo | T::Texto | T::Url | T::Correo | T::Telefono => Lector::Texto(id),
        T::Lugar => Lector::Lugar(id),
        T::Numero => Lector::Numero(id),
        T::Id => Lector::Ident(id),
        T::Seleccion | T::Estado => Lector::Opcion(
            id,
            p.opciones()
                .map(|o| {
                    o.opciones
                        .iter()
                        .filter(|x| x.borrada.is_none())
                        .map(|x| (x.id.clone(), x.nombre.clone()))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        T::Multi => Lector::Multi(
            id,
            p.opciones()
                .map(|o| {
                    o.vivas()
                        .into_iter()
                        .map(|x| (x.id.clone(), x.nombre.clone()))
                        .collect()
                })
                .unwrap_or_default(),
        ),
        T::Persona => Lector::Persona(id),
        T::Casilla => Lector::Casilla(id),
        T::Fecha => Lector::Fecha(id),
        T::Archivos => Lector::Archivos(id),
        T::Creado => Lector::Creado,
        T::Editado => Lector::Editado,
        T::CreadoPor => Lector::CreadoPor,
        T::EditadoPor => Lector::EditadoPor,
        _ => Lector::Nada,
    }
}

/// Lo que sale de compilar una fuente dentro de una sesion.
pub(crate) struct Compilacion {
    pub raiz: Option<Ex>,
    pub errores: Vec<ErrorDeFormula>,
    pub deps: Vec<IdProp>,
    pub saltos: i32,
    pub usa_ahora: bool,
    pub ciclo: bool,
    pub alto: u32,
    pub fuente: Arc<Fuente>,
}

pub(crate) struct Compilador<'r, 'm> {
    pub raiz: &'r Raiz<'m>,
    pub sesion: Rc<Sesion>,
    pub fuente: Arc<Fuente>,
    pub errores: Vec<ErrorDeFormula>,
    pub deps: Vec<IdProp>,
    pub saltos: i32,
    pub usa_ahora: bool,
    pub ciclo: bool,
    /// Los nodos que habia al empezar, y los que hay desde ahi hasta el fondo.
    desde: u32,
    alto: u32,
}

impl<'r, 'm> Compilador<'r, 'm> {
    pub fn new(raiz: &'r Raiz<'m>, sesion: Rc<Sesion>, fuente: &str) -> Self {
        Compilador {
            raiz,
            sesion,
            fuente: Arc::new(Fuente::de(fuente)),
            errores: Vec::new(),
            deps: Vec::new(),
            saltos: 0,
            usa_ahora: false,
            ciclo: false,
            desde: raiz.nodos.get(),
            alto: 0,
        }
    }

    pub fn textos(&self) -> &'r dyn TextosDeFormulas {
        self.raiz.motor.textos.as_ref()
    }

    pub fn m(&self) -> Mensajes<'_> {
        Mensajes {
            textos: self.textos(),
            fuente: &self.fuente,
        }
    }

    pub fn compilar(mut self) -> Compilacion {
        let fuente = self.fuente.clone();
        let arbol = Analizador::new(&fuente.0, self.raiz.motor.coma_decimal, self.textos())
            .and_then(|mut a| a.analizar());
        let arbol = match arbol {
            Ok(a) => a,
            Err(f) => {
                return Compilacion {
                    raiz: None,
                    errores: vec![ErrorDeFormula {
                        codigo: f.codigo.into(),
                        mensaje: f.mensaje,
                        desde: f.desde,
                        hasta: f.hasta,
                    }],
                    deps: Vec::new(),
                    saltos: 0,
                    usa_ahora: false,
                    ciclo: false,
                    alto: 0,
                    fuente,
                };
            }
        };
        let raiz = arbol.map(|s| self.c(&s));
        // sortedBy { desde }: estable.
        self.errores.sort_by_key(|e| e.desde);
        Compilacion {
            raiz,
            errores: self.errores,
            deps: self.deps,
            saltos: self.saltos,
            usa_ahora: self.usa_ahora,
            ciclo: self.ciclo,
            alto: self.alto,
            fuente,
        }
    }

    pub fn error(&mut self, e: ErrorDeFormula) -> Ex {
        let (d, h) = (e.desde, e.hasta);
        if !self
            .errores
            .iter()
            .any(|x| x.desde == e.desde && x.hasta == e.hasta && x.codigo == e.codigo)
        {
            self.errores.push(e);
        }
        Ex::hueco(d, h)
    }

    pub fn error_de(
        &mut self,
        codigo: &str,
        desde: i32,
        hasta: i32,
        clave: &str,
        datos: &[Arg],
    ) -> Ex {
        let e = self.m().error(codigo, desde, hasta, clave, datos);
        self.error(e)
    }

    pub fn c(&mut self, s: &Sintaxis) -> Ex {
        if !self.cabe(1) {
            return self.error_de("E-PROFUNDA", s.desde, s.hasta, claves::PROFUNDA, &[]);
        }
        let nodos = self.raiz.nodos.get();
        self.raiz.nodos.set(nodos + 1);
        let r = self.c_nodo(s);
        self.raiz.nodos.set(nodos);
        r
    }

    /// Si caben `alto` nodos mas debajo de donde se esta (y los apunta). Una
    /// cadena de formulas que se leen unas a otras no debe agotar la pila ni
    /// al compilarla, ni al evaluarla, ni al soltarla.
    fn cabe(&mut self, alto: u32) -> bool {
        let fondo = self.raiz.nodos.get() + alto;
        self.alto = self.alto.max(fondo - self.desde);
        fondo <= hondura::MAX
    }

    /// Lo que no baja mas va aparte, para que cada nivel gaste poca pila.
    fn c_nodo(&mut self, s: &Sintaxis) -> Ex {
        match &s.clase {
            Clase::Parentesis(a) => {
                let a = Box::new(self.c(a));
                Self::parentesis(a, s)
            }
            Clase::Un { op, a } => {
                let a = Box::new(self.c(a));
                self.un(op, a, s)
            }
            Clase::Bin { op, a, b } => {
                let a = Box::new(self.c(a));
                let b = Box::new(self.c(b));
                self.bin(op, a, b, s)
            }
            Clase::Llamada { .. } => funciones::compilar(self, s),
            _ => self.hoja(s),
        }
    }

    #[inline(never)]
    fn hoja(&mut self, s: &Sintaxis) -> Ex {
        let (d, h) = (s.desde, s.hasta);
        match &s.clase {
            Clase::Num(v) => match normal(v, None, d, h) {
                Ok(n) => Ex::constante(n, d, h),
                // Un literal de mas de 36 cifras (en Android, una excepcion).
                Err(_) => self.error_de("E-VALOR", d, h, claves::GRANDE, &[]),
            },
            Clase::Txt(t) => Ex::constante(Dato::Txt(t.clone()), d, h),
            Clase::Log(b) => Ex::constante(Dato::Logico(*b), d, h),
            Clase::Prop(nombre) => self.prop(nombre, d, h),
            _ => Ex::constante(Dato::Vacio, d, h),
        }
    }

    #[inline(never)]
    fn parentesis(a: Box<Ex>, s: &Sintaxis) -> Ex {
        let tipo = a.tipo.clone();
        let formato = a.formato.clone();
        Ex::new(s.desde, s.hasta, tipo, Nodo::Envuelto(a)).con_formato(formato)
    }

    #[inline(never)]
    fn un(&mut self, op: &str, a: Box<Ex>, s: &Sintaxis) -> Ex {
        let (d, h) = (s.desde, s.hasta);
        if op == "-" {
            if !vale_aritmetico(&a.tipo) {
                let f = self.m().frase(&a.tipo, a.desde, a.hasta);
                return self.error_de("E-TIPO", d, h, claves::TIPO_SIGNO, &[f.into()]);
            }
            return Ex::new(d, h, TipoF::Num, Nodo::Negativo(a));
        }
        if !vale_logico(&a.tipo) {
            let f = self.m().frase(&a.tipo, a.desde, a.hasta);
            return self.error_de(
                "E-TIPO",
                a.desde,
                a.hasta,
                claves::TIPO_LOGICO,
                &["no".into(), f.into()],
            );
        }
        Ex::new(d, h, TipoF::Log, Nodo::No(a))
    }

    #[inline(never)]
    fn bin(&mut self, op: &str, a: Box<Ex>, b: Box<Ex>, s: &Sintaxis) -> Ex {
        let (d, h) = (s.desde, s.hasta);
        if a.es_hueco() || b.es_hueco() {
            return Ex::hueco(d, h);
        }
        match comprobar(op, &a, &b, d, h, &self.m()) {
            Some(e) => self.error(e),
            None => crear(op, *a, *b, d, h),
        }
    }

    fn prop(&mut self, nombre: &str, desde: i32, hasta: i32) -> Ex {
        let Some(p) = self.sesion.buscar(nombre) else {
            let s = self.sesion.clone();
            return self.falta_prop(nombre, desde, hasta, &s);
        };
        let i = info(self.raiz, &self.sesion, &p);
        self.usar(&i, desde, hasta)
    }

    pub fn falta_prop(&mut self, nombre: &str, desde: i32, hasta: i32, s: &Sesion) -> Ex {
        match s.sugerencia(nombre) {
            Some(sug) => self.error_de(
                "E-PROP",
                desde,
                hasta,
                claves::PROP_SUGERENCIA,
                &[nombre.into(), sug.into()],
            ),
            None => self.error_de("E-PROP", desde, hasta, claves::PROP, &[nombre.into()]),
        }
    }

    /// Usa una propiedad de esta base en la formula.
    pub fn usar(&mut self, i: &InfoProp, desde: i32, hasta: i32) -> Ex {
        if i.ciclo {
            self.ciclo = true;
        }
        if let Some((cod, msg)) = &i.fallo {
            return self.error(ErrorDeFormula {
                codigo: cod.clone(),
                mensaje: msg.clone(),
                desde,
                hasta,
            });
        }
        if !self.cabe(i.alto) {
            return self.error_de("E-PROFUNDA", desde, hasta, claves::PROFUNDA, &[]);
        }
        anadir(&mut self.deps, &i.prop.id);
        for d in &i.deps {
            anadir(&mut self.deps, d);
        }
        self.saltos = self.saltos.max(i.saltos);
        if i.usa_ahora {
            self.usa_ahora = true;
        }
        Ex::new(
            desde,
            hasta,
            i.tipo.clone(),
            Nodo::LeerProp {
                lector: i.lector.clone(),
                nombre: i.prop.nombre.clone(),
            },
        )
        .con_formato(i.formato.clone())
    }

    /// Usa una propiedad de la base destino de una relacion (relacion(),
    /// suma_de()…). Leer a traves de una relacion una calculada que a su vez
    /// lee calculadas de otra base es una cadena (E-RESUMEN-CADENA).
    pub fn usar_destino(
        &mut self,
        rel: &InfoRelacion,
        nombre: &str,
        desde: i32,
        hasta: i32,
    ) -> Option<Rc<InfoProp>> {
        let Some(si) = rel.sesion else {
            let s = self.sesion.clone();
            self.falta_prop(nombre, desde, hasta, &s);
            return None;
        };
        let s = self.raiz.por_indice(si);
        let Some(p) = s.buscar(nombre) else {
            self.falta_prop(nombre, desde, hasta, &s);
            return None;
        };
        let i = info(self.raiz, &s, &p);
        if i.ciclo {
            self.ciclo = true;
        }
        if let Some((cod, msg)) = &i.fallo {
            self.error(ErrorDeFormula {
                codigo: cod.clone(),
                mensaje: msg.clone(),
                desde,
                hasta,
            });
            return None;
        }
        if !self.cabe(i.alto) {
            self.error_de("E-PROFUNDA", desde, hasta, claves::PROFUNDA, &[]);
            return None;
        }
        if i.calculada() && i.saltos >= 1 {
            self.error_de(
                "E-RESUMEN-CADENA",
                desde,
                hasta,
                claves::RESUMEN_CADENA,
                &[],
            );
            return None;
        }
        if i.calculada() {
            self.saltos = self.saltos.max(1);
        }
        if i.usa_ahora {
            self.usa_ahora = true;
        }
        anadir(&mut self.deps, &rel.prop);
        if rel.misma_base {
            for d in &i.deps {
                anadir(&mut self.deps, d);
            }
            anadir(&mut self.deps, &i.prop.id);
        }
        Some(i)
    }
}

// ─────────────────────────────── Operadores (§7.1–7.2) ───────────────────────────────

pub(crate) fn vale_aritmetico(t: &TipoF) -> bool {
    !t.sabido() || *t == TipoF::Num || *t == TipoF::Log
}

fn vale_unir(t: &TipoF) -> bool {
    !t.sabido() || *t == TipoF::Num || *t == TipoF::Txt
}

pub(crate) fn vale_logico(t: &TipoF) -> bool {
    !t.sabido() || *t == TipoF::Log
}

const ARITMETICOS: [&str; 6] = ["+", "-", "*", "/", "%", "^"];

/// Comprobacion al compilar: el error, o nada si puede valer.
fn comprobar(
    op: &str,
    a: &Ex,
    b: &Ex,
    desde: i32,
    hasta: i32,
    m: &Mensajes,
) -> Option<ErrorDeFormula> {
    let (ta, tb) = (&a.tipo, &b.tipo);
    if ARITMETICOS.contains(&op) {
        let (va, vb) = (vale_aritmetico(ta), vale_aritmetico(tb));
        return (!(va && vb))
            .then(|| m.operar(op, a.pos(), ta, !va, b.pos(), tb, !vb, desde, hasta));
    }
    match op {
        "&" => {
            let (va, vb) = (vale_unir(ta), vale_unir(tb));
            (!(va && vb)).then(|| m.operar(op, a.pos(), ta, !va, b.pos(), tb, !vb, desde, hasta))
        }
        "y" | "o" => {
            if !vale_logico(ta) {
                let f = m.frase(ta, a.desde, a.hasta);
                Some(m.error(
                    "E-TIPO",
                    a.desde,
                    a.hasta,
                    claves::TIPO_LOGICO,
                    &[op.into(), f.into()],
                ))
            } else if !vale_logico(tb) {
                let f = m.frase(tb, b.desde, b.hasta);
                Some(m.error(
                    "E-TIPO",
                    b.desde,
                    b.hasta,
                    claves::TIPO_LOGICO,
                    &[op.into(), f.into()],
                ))
            } else {
                None
            }
        }
        _ => {
            if !ta.sabido() || !tb.sabido() {
                return None;
            }
            let mismo = ta.misma_clase(tb);
            let ordenable = matches!(ta, TipoF::Num | TipoF::Txt | TipoF::Fecha | TipoF::Log);
            if mismo && (op == "=" || op == "≠" || ordenable) {
                return None;
            }
            Some(m.operar(
                op,
                a.pos(),
                ta,
                *ta != TipoF::Num,
                b.pos(),
                tb,
                *tb != TipoF::Num,
                desde,
                hasta,
            ))
        }
    }
}

fn crear(op: &str, a: Ex, b: Ex, desde: i32, hasta: i32) -> Ex {
    let (a, b) = (Box::new(a), Box::new(b));
    if ARITMETICOS.contains(&op) {
        return Ex::new(
            desde,
            hasta,
            TipoF::Num,
            Nodo::Aritmetico(op.to_string(), a, b),
        );
    }
    match op {
        "&" => Ex::new(desde, hasta, TipoF::Txt, Nodo::Unir(a, b)),
        "y" => Ex::new(desde, hasta, TipoF::Log, Nodo::Logico(true, a, b)),
        "o" => Ex::new(desde, hasta, TipoF::Log, Nodo::Logico(false, a, b)),
        _ => Ex::new(
            desde,
            hasta,
            TipoF::Log,
            Nodo::Comparacion(op.to_string(), a, b),
        ),
    }
}
