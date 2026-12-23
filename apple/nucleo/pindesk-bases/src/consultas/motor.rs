//! **El motor de consultas de PT3** (§6, §11.4; `MotorDeConsultasColumnar.kt`,
//! Android b3de3505): implementa [`MotorDeConsultas`] sobre la
//! [`InstantaneaColumnar`] (que es la [`InstantaneaFilas`] del PC).
//!
//! - Filtros por tipo y operador con vacios (§6.1), fechas relativas con la
//!   zona del aparato (§6.2), grupos Y/O con las condiciones baratas primero
//!   y cortocircuito (§6.3), busqueda sin tildes y con una errata (§6.4),
//!   orden multiple estable con los vacios al final (§6.5), agrupacion y
//!   subagrupacion con filas en varios grupos (§6.6), calculos al pie y por
//!   grupo (§6.7) y solo ids en el resultado (§6.8).
//! - FORMULA y RESUMEN se piden al [`EvaluadorDeFormulas`] (la formula con
//!   su fuente; el resumen como `id_prop("<id>")`) solo para las filas que
//!   hacen falta, una vez por fila y consulta. A las formulas se les da el
//!   contexto de quien llama con `otras` y `bases` completados con la propia
//!   base (notas-pt3 D6).
//! - Puro y determinista. [`MotorDeConsultasColumnar::ejecutar_cancelable`]
//!   pregunta cada pocos cientos de filas y comparaciones si seguir;
//!   [`MotorDeConsultasColumnar::en_segundo_plano`] lo lleva a otro hilo con
//!   una [`Cancelacion`].
//! - [`MotorDeConsultasColumnar::filtrar_filas`] es el filtrador de los
//!   resumenes con filtro de PT4 (§7.6); el [`crate::formulas::MotorDeFormulas`]
//!   lo usa de serie.
//!
//! Las decisiones donde la especificacion no llegaba son las de
//! `notas-pt3.md` §2 de Android (D1–D10): una condicion que no se entiende
//! se quita del arbol; sinonimos de operadores; fechas en segundos locales
//! del aparato; vacios de relacion; a traves de la relacion, «alguna fila
//! cumple»; calculados perezosos; busqueda por el principio de palabra con
//! una errata; desempates por orden manual y antiguedad; «Otros» desde el
//! grupo 200.

use std::borrow::Cow;
use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering as Atomico};
use std::thread::JoinHandle;

use super::instantanea::{ColLista, ColNumero, ColOpcion, ColTexto, InstantaneaColumnar, TROZO};
use super::normal;
use super::semantica::{
    DIA, Fam, Preparada, Reloj, coste, numero_de, operador_para, sin_operando, tipo_por_extension,
};
use super::sencillo::nombre_de_grupo;
use super::{
    Consulta, EvaluadorDeFormulas, GrupoResultado, MotorDeConsultas, ResultadoConsulta,
    SinFormulas, comparar_utf16, inicio_de_semana,
};
use crate::decimal::{Decimal, Redondeo};
use crate::fecha::{Dia, Hora, Instante};
use crate::formateador::{ESPACIO, Formateador};
use crate::formulas::{Contexto, FiltradorDeFilas};
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::{Aviso, CodigoDeAviso, Dato, ValorCalculado};

type FnTipo = dyn Fn(&RefArchivo) -> Option<String> + Send + Sync;
type FnBytes = dyn Fn(&RefArchivo) -> Option<i64> + Send + Sync;
/// Tipo de un archivo («imagen», «pdf», «plano», «audio», «video», «otro»).
pub type TipoDeArchivo = Arc<FnTipo>;
/// Tamano en bytes de un archivo (para TAMANO_TOTAL).
pub type BytesDe = Arc<FnBytes>;

/// **El motor de PT3.** `tipo_de_archivo` da el tipo de un archivo y
/// `bytes_de` su tamano: los dos los sabe quien conoce los mensajes del chat
/// (PT2); de serie, por la extension del enlace y sin tamanos. `rapido` =
/// falso fuerza la ruta generica en todo (solo para las pruebas de
/// equivalencia).
pub struct MotorDeConsultasColumnar {
    pub formateador: Formateador,
    pub formulas: Arc<dyn EvaluadorDeFormulas>,
    pub tipo_de_archivo: TipoDeArchivo,
    pub bytes_de: BytesDe,
    pub rapido: bool,
}

impl Default for MotorDeConsultasColumnar {
    fn default() -> Self {
        MotorDeConsultasColumnar::new(Formateador::default())
    }
}

/// Para cortar una consulta desde otro hilo.
#[derive(Clone, Debug, Default)]
pub struct Cancelacion(Arc<AtomicBool>);

impl Cancelacion {
    pub fn cancelar(&self) {
        self.0.store(true, Atomico::Relaxed);
    }

    pub fn cancelada(&self) -> bool {
        self.0.load(Atomico::Relaxed)
    }
}

/// Una consulta en otro hilo ([`MotorDeConsultasColumnar::en_segundo_plano`]).
pub struct TareaDeConsulta {
    cancelacion: Cancelacion,
    hilo: JoinHandle<Option<ResultadoConsulta>>,
}

impl TareaDeConsulta {
    /// Corta la consulta (vuelve en cuanto lo nota: cada pocos cientos de
    /// filas).
    pub fn cancelar(&self) {
        self.cancelacion.cancelar();
    }

    pub fn terminada(&self) -> bool {
        self.hilo.is_finished()
    }

    /// El resultado (nada si se cancelo).
    pub fn esperar(self) -> Option<ResultadoConsulta> {
        self.hilo.join().ok().flatten()
    }
}

impl MotorDeConsultasColumnar {
    pub const LIMITE_GRUPOS: usize = 200;
    pub const MAX_CRITERIOS: usize = 5;

    pub fn new(formateador: Formateador) -> Self {
        MotorDeConsultasColumnar {
            formateador,
            formulas: Arc::new(SinFormulas),
            tipo_de_archivo: Arc::new(tipo_por_extension),
            bytes_de: Arc::new(|_| None),
            rapido: true,
        }
    }

    pub fn con_formulas(mut self, f: Arc<dyn EvaluadorDeFormulas>) -> Self {
        self.formulas = f;
        self
    }

    pub fn con_tipo_de_archivo(
        mut self,
        f: impl Fn(&RefArchivo) -> Option<String> + Send + Sync + 'static,
    ) -> Self {
        self.tipo_de_archivo = Arc::new(f);
        self
    }

    pub fn con_bytes(
        mut self,
        f: impl Fn(&RefArchivo) -> Option<i64> + Send + Sync + 'static,
    ) -> Self {
        self.bytes_de = Arc::new(f);
        self
    }

    /// Sin la ruta rapida (solo para las pruebas de equivalencia).
    pub fn sin_ruta_rapida(mut self) -> Self {
        self.rapido = false;
        self
    }

    /// Igual que [`MotorDeConsultas::ejecutar`], preguntando a `seguir` cada
    /// poco: si dice que no, la consulta se corta y da nada.
    pub fn ejecutar_cancelable(
        &self,
        c: &Consulta,
        datos: &InstantaneaFilas,
        ctx: &Contexto,
        seguir: &dyn Fn() -> bool,
    ) -> Option<ResultadoConsulta> {
        let e = Ejecucion::nueva(
            Piezas {
                formulas: self.formulas.as_ref(),
                fmt: &self.formateador,
                tipo_de_archivo: self.tipo_de_archivo.as_ref(),
                bytes_de: Some(self.bytes_de.as_ref()),
                rapido: self.rapido,
            },
            &c.base,
            &c.vista,
            datos,
            ctx,
            seguir,
            None,
        );
        e.ejecutar(c.filtro_extra.as_ref(), c.busqueda.as_deref())
    }

    /// La consulta en otro hilo, fuera del de la interfaz; la tarea se puede
    /// cancelar.
    pub fn en_segundo_plano(
        self: &Arc<Self>,
        c: Consulta,
        datos: Arc<InstantaneaFilas>,
        ctx: Contexto,
    ) -> TareaDeConsulta {
        let cancelacion = Cancelacion::default();
        let corte = cancelacion.clone();
        let motor = self.clone();
        let hilo = std::thread::spawn(move || {
            motor.ejecutar_cancelable(&c, &datos, &ctx, &|| !corte.cancelada())
        });
        TareaDeConsulta { cancelacion, hilo }
    }

    /// Las `filas` de la base `base` que cumplen `filtro` (en su orden). Es
    /// el filtrador de los resumenes con filtro de PT4 (§7.6).
    pub fn filtrar_filas<'f>(
        &self,
        filtro: &Filtro,
        base: &Base,
        filas: Vec<&'f Fila>,
        ctx: &Contexto,
    ) -> Vec<&'f Fila> {
        filtrar_con(
            self.formulas.as_ref(),
            &self.formateador,
            self.tipo_de_archivo.as_ref(),
            filtro,
            base,
            filas,
            ctx,
        )
    }
}

impl MotorDeConsultas for MotorDeConsultasColumnar {
    fn ejecutar(
        &self,
        c: &Consulta,
        datos: &InstantaneaFilas,
        ctx: &Contexto,
    ) -> ResultadoConsulta {
        self.ejecutar_cancelable(c, datos, ctx, &|| true)
            .unwrap_or_else(ResultadoConsulta::vacio)
    }
}

impl FiltradorDeFilas for MotorDeConsultasColumnar {
    fn filtrar<'f>(
        &self,
        filtro: &Filtro,
        base: &Base,
        filas: Vec<&'f Fila>,
        ctx: &Contexto,
    ) -> Vec<&'f Fila> {
        self.filtrar_filas(filtro, base, filas, ctx)
    }
}

/// El filtro del motor de PT3 con un evaluador de formulas cualquiera (el
/// que usa de serie el [`crate::formulas::MotorDeFormulas`]). La instantanea
/// interna solo tiene `filas`: lo que se mira dentro de la misma base
/// (Padre.Estado, relacion vacia) se busca en `ctx.otras(base)` si lo hay.
pub(crate) fn filtrar_con<'f>(
    formulas: &dyn EvaluadorDeFormulas,
    fmt: &Formateador,
    tipo_de_archivo: &FnTipo,
    filtro: &Filtro,
    base: &Base,
    filas: Vec<&'f Fila>,
    ctx: &Contexto,
) -> Vec<&'f Fila> {
    if filas.is_empty() {
        return filas;
    }
    let d = InstantaneaColumnar::de(
        base.id.clone(),
        filas.iter().map(|f| (*f).clone()).collect(),
        0,
    );
    let vista = Vista {
        id: IdVista::new(""),
        nombre: String::new(),
        tipo: TipoVista::Tabla,
        orden: Orden::new("V"),
        filtro: None,
        ordenes: Vec::new(),
        agrupar: None,
        subagrupar: None,
        visibles: Vec::new(),
        calculos: BTreeMap::new(),
        opciones: OpcionesVista::tabla(),
        plantilla_por_defecto: None,
        manual: BTreeMap::new(),
        borrada: None,
        resto: None,
    };
    let propia = (ctx.otras)(&base.id);
    let e = Ejecucion::nueva(
        Piezas {
            formulas,
            fmt,
            tipo_de_archivo,
            bytes_de: None,
            rapido: true,
        },
        base,
        &vista,
        &d,
        ctx,
        &|| true,
        propia,
    );
    let Some(pred) = e.compilar(filtro) else {
        return filas;
    };
    let dentro: HashSet<&IdFila> = (0..d.tamano())
        .map(|i| d.hueco_en(i))
        .filter(|&h| pred.ok(&e, h))
        .filter_map(|h| d.fila_del_hueco(h).map(|f| &f.id))
        .collect();
    let dentro: HashSet<IdFila> = dentro.into_iter().cloned().collect();
    filas
        .into_iter()
        .filter(|f| dentro.contains(&f.id))
        .collect()
}

// ═══════════════════════════════════════════════════════════════════════════

struct Piezas<'a> {
    formulas: &'a dyn EvaluadorDeFormulas,
    fmt: &'a Formateador,
    tipo_de_archivo: &'a FnTipo,
    bytes_de: Option<&'a FnBytes>,
    rapido: bool,
}

/// Las filas de una base: la propia (prestada) u otra.
#[derive(Clone)]
enum Fil<'e> {
    Propia(&'e InstantaneaColumnar),
    Otra(Arc<InstantaneaColumnar>),
}

impl std::ops::Deref for Fil<'_> {
    type Target = InstantaneaColumnar;
    fn deref(&self) -> &InstantaneaColumnar {
        match self {
            Fil::Propia(d) => d,
            Fil::Otra(a) => a,
        }
    }
}

/// El esquema de una base: la propia (prestado) u otra.
#[derive(Clone)]
enum Esq<'e> {
    Propia(&'e Base),
    Otra(Arc<Base>),
}

impl std::ops::Deref for Esq<'_> {
    type Target = Base;
    fn deref(&self) -> &Base {
        match self {
            Esq::Propia(b) => b,
            Esq::Otra(a) => a,
        }
    }
}

struct Ejecucion<'a> {
    pz: Piezas<'a>,
    base: &'a Base,
    vista: &'a Vista,
    d: &'a InstantaneaColumnar,
    ctx: &'a Contexto,
    seguir: &'a dyn Fn() -> bool,
    /// Las filas de esta base para las relaciones con la misma base (nada =
    /// `d`).
    propia: Option<Arc<InstantaneaFilas>>,
    reloj: Reloj,
    hoy: Dia,
    avisos: RefCell<Vec<Aviso>>,
    pasos: Cell<u32>,
    cortada: Cell<bool>,
    calculados: RefCell<HashMap<IdProp, Vec<Option<Option<Valor>>>>>,
    otras: RefCell<HashMap<IdBase, Option<Arc<InstantaneaFilas>>>>,
    esquemas: RefCell<HashMap<IdBase, Option<Arc<Base>>>>,
    posiciones: RefCell<HashMap<IdProp, Rc<HashMap<String, i64>>>>,
    ctx_formulas: OnceCell<Contexto>,
}

fn aviso(codigo: CodigoDeAviso, prop: Option<IdProp>, n: i32) -> Aviso {
    Aviso {
        codigo,
        prop,
        filas: BTreeSet::new(),
        n,
    }
}

fn opcion_viva<'p>(p: &'p Propiedad, id: &str) -> Option<&'p Opcion> {
    p.opciones()?
        .opciones
        .iter()
        .find(|o| o.id.0 == id)
        .filter(|o| o.borrada.is_none())
}

fn destino_de(p: &Propiedad) -> Option<&IdBase> {
    match &p.config {
        ConfigProp::Relacion { destino, .. } => Some(destino),
        _ => None,
    }
}

fn en_blanco(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// Un predicado de filtro ya compilado.
enum Pred<'e> {
    Siempre,
    Grupo {
        todas: bool,
        hijos: Vec<Pred<'e>>,
    },
    AtRaves(Box<AtRaves<'e>>),
    Calculado {
        p: &'e Propiedad,
        calc: Calculado,
    },
    Generica {
        p: &'e Propiedad,
        prep: Preparada,
        original: Operador,
    },
    Rapida(Rapida<'e>),
    Busqueda(Box<Busqueda<'e>>),
}

struct AtRaves<'e> {
    rel: IdProp,
    destino: Esq<'e>,
    p: Propiedad,
    otras: Option<Fil<'e>>,
    calc: Option<Calculado>,
    prep: Option<Preparada>,
    op: Operador,
}

/// Una condicion sobre un valor calculado: la familia depende del resultado
/// de cada fila (se prepara una por familia).
struct Calculado {
    op: Operador,
    valor: Option<Operando>,
    preparadas: RefCell<HashMap<Fam, Option<Preparada>>>,
}

enum Rapida<'e> {
    TextoVacio(Arc<ColTexto>, bool),
    Texto(Arc<ColTexto>, Preparada),
    NumeroVacio(Arc<ColNumero>, bool),
    Numero(Arc<ColNumero>, Preparada),
    Opcion {
        col: Arc<ColOpcion>,
        vacio: bool,
        p: &'e Propiedad,
        prep: Preparada,
        por_trozo: RefCell<Vec<Option<Vec<bool>>>>,
    },
    Multi {
        col: Arc<ColLista>,
        p: &'e Propiedad,
        prep: Preparada,
        por_trozo: RefCell<Vec<Option<Vec<u8>>>>,
    },
    Casilla(Arc<super::instantanea::ColCasilla>, Operador, Option<bool>),
    FechaMeta(bool, Preparada),
    Fecha(Arc<super::instantanea::ColFecha>, Preparada),
}

struct Busqueda<'e> {
    palabras: Vec<String>,
    largos: Vec<usize>,
    textos: Vec<Arc<ColTexto>>,
    opciones: Vec<(&'e Propiedad, Arc<ColOpcion>)>,
    listas: Vec<(&'e Propiedad, Arc<ColLista>)>,
    nombre_opcion: RefCell<HashMap<(IdProp, String), Option<String>>>,
    titulos: RefCell<HashMap<(IdBase, String), Option<String>>>,
    nombre_persona: RefCell<HashMap<String, String>>,
    memo: Vec<RefCell<HashMap<String, bool>>>,
}

impl Pred<'_> {
    fn coste(&self) -> u8 {
        match self {
            Pred::Siempre => 0,
            Pred::Grupo { hijos, .. } => hijos.iter().map(Pred::coste).max().unwrap_or(0),
            Pred::AtRaves(_) | Pred::Calculado { .. } => 3,
            Pred::Generica { prep, .. } => coste(prep.fam),
            Pred::Rapida(r) => match r {
                Rapida::TextoVacio(..) | Rapida::Texto(..) | Rapida::Multi { .. } => 2,
                _ => 1,
            },
            Pred::Busqueda(_) => 2,
        }
    }

    fn ok(&self, e: &Ejecucion<'_>, h: usize) -> bool {
        match self {
            Pred::Siempre => true,
            Pred::Grupo { todas, hijos } => {
                if *todas {
                    hijos.iter().all(|x| x.ok(e, h))
                } else {
                    hijos.iter().any(|x| x.ok(e, h))
                }
            }
            Pred::AtRaves(a) => {
                let Some(Valor::Relacion(ids)) = e.fila(h).valores.get(&a.rel) else {
                    return false;
                };
                let Some(otras) = &a.otras else {
                    return false;
                };
                ids.iter().any(|id| {
                    let Some(f) = otras.fila(id) else {
                        return false;
                    };
                    let v = e.valor_en_fila(&a.destino, f, &a.p);
                    match (&a.calc, &a.prep) {
                        (Some(c), _) => c.cumple(e, &a.destino, &a.p, v.as_deref()),
                        (None, Some(prep)) => e.cumple(&a.destino, &a.p, v.as_deref(), prep, a.op),
                        _ => false,
                    }
                })
            }
            Pred::Calculado { p, calc } => {
                let v = e.valor(h, p);
                calc.cumple(e, e.base, p, v.as_deref())
            }
            Pred::Generica { p, prep, original } => {
                let v = e.valor(h, p);
                e.cumple(e.base, p, v.as_deref(), prep, *original)
            }
            Pred::Rapida(r) => r.ok(e, h),
            Pred::Busqueda(b) => b.ok(e, h),
        }
    }
}

impl Calculado {
    fn new(op: Operador, valor: Option<Operando>) -> Calculado {
        Calculado {
            op,
            valor,
            preparadas: RefCell::new(HashMap::new()),
        }
    }

    fn cumple(&self, e: &Ejecucion<'_>, b: &Base, p: &Propiedad, v: Option<&Valor>) -> bool {
        let Some(fv) = Fam::de_valor(v) else {
            return match self.op {
                Operador::Vacio | Operador::NoMarcada => true,
                Operador::NoVacio | Operador::Marcada => false,
                otro => otro.es_negativo(),
            };
        };
        let prep = self
            .preparadas
            .borrow_mut()
            .entry(fv)
            .or_insert_with(|| {
                operador_para(fv, self.op).map(|op| {
                    Preparada::new(
                        fv,
                        op,
                        self.valor.as_ref(),
                        &e.reloj,
                        e.ctx.esta_fila.as_ref(),
                    )
                })
            })
            .clone();
        match prep {
            Some(prep) if prep.usable => e.cumple(b, p, v, &prep, self.op),
            _ => false,
        }
    }
}

impl Rapida<'_> {
    fn ok(&self, e: &Ejecucion<'_>, h: usize) -> bool {
        match self {
            Rapida::TextoVacio(col, vacio) => col.norm(h).is_none() == *vacio,
            Rapida::Texto(col, prep) => match col.norm(h) {
                None => prep.op.es_negativo(),
                Some(n) => prep.texto(n),
            },
            Rapida::NumeroVacio(col, vacio) => col.dbl(h).is_nan() == *vacio,
            Rapida::Numero(col, prep) => {
                let x = col.dbl(h);
                match col.num(h) {
                    Some(n) if !x.is_nan() => prep.numero(n, x),
                    _ => prep.op.es_negativo(),
                }
            }
            Rapida::Opcion {
                col,
                vacio,
                p,
                prep,
                por_trozo,
            } => {
                let (t, k) = col.de(h);
                if k < 0 {
                    return *vacio;
                }
                let mut m = por_trozo.borrow_mut();
                if m.len() < col.trozos.len() {
                    m.resize(col.trozos.len(), None);
                }
                let r = m[t].get_or_insert_with(|| {
                    col.trozos[t]
                        .dic
                        .iter()
                        .map(|id| {
                            let v = Valor::Opcion(IdOpcion::new(id.clone()));
                            e.cumple(e.base, p, Some(&v), prep, prep.op)
                        })
                        .collect()
                });
                r[k as usize]
            }
            Rapida::Multi {
                col,
                p,
                prep,
                por_trozo,
            } => {
                let t = h / TROZO;
                let tr = &col.trozos[t];
                let mut m = por_trozo.borrow_mut();
                if m.len() < col.trozos.len() {
                    m.resize(col.trozos.len(), None);
                }
                // Por trozo: 0 = opcion borrada (no cuenta), 1 = viva sin
                // casar, 2 = viva y casa.
                let marcas = m[t].get_or_insert_with(|| {
                    tr.dic
                        .iter()
                        .map(|id| {
                            if opcion_viva(p, id).is_none() {
                                0
                            } else if prep.ids.as_ref().is_some_and(|q| q.contains(id)) {
                                2
                            } else {
                                1
                            }
                        })
                        .collect()
                });
                let (mut vivas, mut casan) = (0, 0);
                if let Some(ks) = &tr.cods[h % TROZO] {
                    for &k in ks {
                        let x = marcas[k as usize];
                        if x > 0 {
                            vivas += 1;
                        }
                        if x == 2 {
                            casan += 1;
                        }
                    }
                }
                match prep.op {
                    Operador::Vacio => vivas == 0,
                    Operador::NoVacio => vivas > 0,
                    Operador::Contiene => casan > 0,
                    _ => vivas == 0 || casan == 0,
                }
            }
            Rapida::Casilla(col, op, valor) => {
                let m = col.marcada(h);
                match op {
                    Operador::Marcada | Operador::NoVacio => m,
                    Operador::NoMarcada | Operador::Vacio => !m,
                    Operador::Es => Some(m) == *valor,
                    _ => Some(m) != *valor,
                }
            }
            Rapida::FechaMeta(creado, prep) => {
                let meta = &e.fila(h).meta;
                let s = e
                    .reloj
                    .de_ms(if *creado { meta.creado } else { meta.editado });
                match prep.op {
                    Operador::Vacio => false,
                    Operador::NoVacio => true,
                    _ => prep.fecha(s, s),
                }
            }
            Rapida::Fecha(col, prep) => {
                let tr = &col.trozos[h / TROZO];
                let j = h % TROZO;
                let di = tr.d_ini[j];
                if di == i64::MIN {
                    return match prep.op {
                        Operador::Vacio => true,
                        Operador::NoVacio => false,
                        _ => prep.op.es_negativo(),
                    };
                }
                match prep.op {
                    Operador::Vacio => return false,
                    Operador::NoVacio => return true,
                    _ => {}
                }
                let z = if tr.hay_zona {
                    tr.zona[j].as_deref()
                } else {
                    None
                };
                let punto = |d: i64, s: i64, fin: bool| {
                    if s < 0 {
                        d * DIA + if fin { DIA - 1 } else { 0 }
                    } else {
                        match z {
                            None => d * DIA + s,
                            Some(z) => e.reloj.local(d, s, z),
                        }
                    }
                };
                let mut a = punto(di, tr.s_ini[j], false);
                let mut b = punto(tr.d_fin[j], tr.s_fin[j], true);
                if b < a {
                    std::mem::swap(&mut a, &mut b);
                }
                prep.fecha(a, b)
            }
        }
    }
}

impl Busqueda<'_> {
    fn casa_en(&self, n: &str, qi: usize) -> bool {
        let q = &self.palabras[qi];
        if normal::empieza_palabra(n, q) {
            return true;
        }
        let lq = self.largos[qi];
        if lq < normal::ERRATA_DESDE {
            return false;
        }
        let mut memo = self.memo[qi].borrow_mut();
        normal::cada_palabra(n, |w| {
            if w.chars().count() + 1 < lq {
                return false;
            }
            if let Some(&r) = memo.get(w) {
                return r;
            }
            let r = normal::casa(q, w);
            memo.insert(w.to_string(), r);
            r
        })
    }

    fn nombre_de(&self, p: &Propiedad, id: &str) -> Option<String> {
        self.nombre_opcion
            .borrow_mut()
            .entry((p.id.clone(), id.to_string()))
            .or_insert_with(|| opcion_viva(p, id).map(|o| normal::texto(&o.nombre)))
            .clone()
    }

    fn titulo(&self, e: &Ejecucion<'_>, p: &Propiedad, id: &str) -> Option<String> {
        let destino = destino_de(p)?;
        self.titulos
            .borrow_mut()
            .entry((destino.clone(), id.to_string()))
            .or_insert_with(|| {
                let b = e.esquema_de(destino)?;
                let t = b.titulo()?;
                let filas = e.filas_de(destino)?;
                match filas.fila(&IdFila::new(id))?.valores.get(&t.id) {
                    Some(Valor::Texto(s)) => Some(normal::texto(s)),
                    _ => None,
                }
            })
            .clone()
    }

    fn palabra_en_fila(&self, e: &Ejecucion<'_>, h: usize, qi: usize) -> bool {
        for col in &self.textos {
            if let Some(n) = col.norm(h)
                && self.casa_en(n, qi)
            {
                return true;
            }
        }
        let (t, j) = (h / TROZO, h % TROZO);
        for (p, col) in &self.opciones {
            let tr = &col.trozos[t];
            let k = tr.cod[j];
            if k >= 0
                && let Some(n) = self.nombre_de(p, &tr.dic[k as usize])
                && self.casa_en(&n, qi)
            {
                return true;
            }
        }
        for (p, col) in &self.listas {
            let tr = &col.trozos[t];
            let Some(ks) = &tr.cods[j] else {
                continue;
            };
            for &k in ks {
                let k = k as usize;
                let n = match p.tipo {
                    TipoProp::Multi => self.nombre_de(p, &tr.dic[k]),
                    TipoProp::Persona => Some(
                        self.nombre_persona
                            .borrow_mut()
                            .entry(tr.nombres[k].clone())
                            .or_insert_with(|| normal::texto(&tr.nombres[k]))
                            .clone(),
                    ),
                    _ => self.titulo(e, p, &tr.dic[k]),
                };
                if let Some(n) = n
                    && self.casa_en(&n, qi)
                {
                    return true;
                }
            }
        }
        false
    }

    fn ok(&self, e: &Ejecucion<'_>, h: usize) -> bool {
        (0..self.palabras.len()).all(|qi| self.palabra_en_fila(e, h, qi))
    }
}

/// Una ruta resuelta: la propiedad y, si va a traves de una relacion, la
/// relacion y la base destino.
struct Ruta<'e> {
    p: Propiedad,
    b: Esq<'e>,
    rel: Option<IdProp>,
    otras: Option<Fil<'e>>,
}

/// La posicion de un grupo, para ordenarlos (`Comparable<*>` en Android:
/// solo se comparan dos del mismo tipo; si no, por la etiqueta).
#[derive(Clone, Debug)]
enum Pos {
    Ent(i64),
    Dia(Dia),
    Num(Decimal),
    Txt(String),
}

#[derive(Clone, Debug)]
struct Clave {
    clave: String,
    etiqueta: String,
    posicion: Option<Pos>,
}

fn clave(clave: impl Into<String>, etiqueta: impl Into<String>, posicion: Pos) -> Clave {
    Clave {
        clave: clave.into(),
        etiqueta: etiqueta.into(),
        posicion: Some(posicion),
    }
}

/// Clave de orden ya extraida para las filas que coinciden (por posicion
/// en `sel`).
struct ClaveOrden<'e> {
    vacio: Vec<bool>,
    asc: bool,
    llave: Llave<'e>,
}

enum Llave<'e> {
    Numero(Vec<f64>, Vec<Option<Decimal>>),
    Texto(Vec<Option<String>>, Vec<Cow<'e, str>>),
    Entero(Vec<i64>),
    Fecha(Vec<i64>, Vec<i64>),
    Generica {
        vals: Vec<Option<Valor>>,
        ruta: Ruta<'e>,
        pos: Rc<HashMap<String, i64>>,
        titulos: RefCell<HashMap<IdFila, String>>,
    },
}

impl<'a> Ejecucion<'a> {
    #[allow(clippy::too_many_arguments)]
    fn nueva(
        pz: Piezas<'a>,
        base: &'a Base,
        vista: &'a Vista,
        d: &'a InstantaneaColumnar,
        ctx: &'a Contexto,
        seguir: &'a dyn Fn() -> bool,
        propia: Option<Arc<InstantaneaFilas>>,
    ) -> Ejecucion<'a> {
        let hoy = ctx.ahora.fecha;
        Ejecucion {
            pz,
            base,
            vista,
            d,
            ctx,
            seguir,
            propia,
            reloj: Reloj::new(ctx.ahora.zona(), hoy, ctx.semana_empieza),
            hoy,
            avisos: RefCell::new(Vec::new()),
            pasos: Cell::new(0),
            cortada: Cell::new(false),
            calculados: RefCell::new(HashMap::new()),
            otras: RefCell::new(HashMap::new()),
            esquemas: RefCell::new(HashMap::new()),
            posiciones: RefCell::new(HashMap::new()),
            ctx_formulas: OnceCell::new(),
        }
    }

    fn avisar(&self, a: Aviso) {
        let mut l = self.avisos.borrow_mut();
        if !l.contains(&a) {
            l.push(a);
        }
    }

    /// Cuenta un paso; cada 256, pregunta si seguir. Verdadero = cortar.
    fn paso(&self) -> bool {
        let n = self.pasos.get().wrapping_add(1);
        self.pasos.set(n);
        if n & 255 == 0 && !(self.seguir)() {
            self.cortada.set(true);
        }
        self.cortada.get()
    }

    fn ejecutar(
        &self,
        extra: Option<&Filtro>,
        busqueda: Option<&str>,
    ) -> Option<ResultadoConsulta> {
        if !(self.seguir)() {
            return None;
        }
        let filtro: Option<Filtro> = match (&self.vista.filtro, extra) {
            (Some(a), Some(b)) => Some(Filtro::Grupo {
                todas: true,
                hijos: vec![a.clone(), b.clone()],
            }),
            (None, Some(b)) => Some(b.clone()),
            (a, None) => a.clone(),
        };
        if Filtro::profundidad(filtro.as_ref()) > Filtro::PROFUNDIDAD_MAXIMA {
            self.avisar(aviso(CodigoDeAviso::FiltroDemasiadoProfundo, None, 0));
        }
        if Filtro::condiciones(filtro.as_ref()) > Filtro::CONDICIONES_MAXIMAS {
            self.avisar(aviso(CodigoDeAviso::DemasiadasCondiciones, None, 0));
        }
        let pred = filtro.as_ref().and_then(|f| self.compilar(f));
        let busca = self.predicado_de_busqueda(normal::palabras(busqueda));
        // Recorre en orden de antiguedad (asi un orden estable deja los
        // empates por creacion).
        let n = self.d.tamano();
        let mut sel: Vec<usize> = Vec::new();
        for i in 0..n {
            if self.paso() {
                return None;
            }
            let h = self.d.hueco_en(i);
            if pred.as_ref().is_none_or(|p| p.ok(self, h))
                && busca.as_ref().is_none_or(|b| b.ok(self, h))
            {
                sel.push(h);
            }
        }
        let k = sel.len();
        let ordenadas = self.ordenar(sel);
        let mut agr = self.vista.agrupar.clone();
        let mut sub = self.vista.subagrupar.clone();
        if agr.is_none()
            && self.vista.tipo == TipoVista::Tablero
            && let OpcionesVista::Tablero {
                columnas_por,
                carriles,
                ..
            } = &self.vista.opciones
        {
            agr = Some(Agrupacion::de(columnas_por.clone()));
            if sub.is_none() {
                sub = carriles.clone().map(Agrupacion::de);
            }
        }
        let grupos = self.agrupar(&ordenadas, agr.as_ref(), sub.as_ref());
        let calculos = self.calculos(&ordenadas);
        if self.cortada.get() {
            return None;
        }
        Some(ResultadoConsulta {
            total: n,
            coinciden: k,
            grupos,
            calculos,
            avisos: self.avisos.borrow().clone(),
        })
    }

    // ───────────────────────────── Valores ─────────────────────────────

    fn fila(&self, h: usize) -> &'a Fila {
        self.d.fila_del_hueco(h).expect("hueco ocupado")
    }

    fn esquema_de(&self, id: &IdBase) -> Option<Esq<'a>> {
        if id == &self.base.id {
            return Some(Esq::Propia(self.base));
        }
        self.esquemas
            .borrow_mut()
            .entry(id.clone())
            .or_insert_with(|| (self.ctx.bases)(id))
            .clone()
            .map(Esq::Otra)
    }

    fn filas_de(&self, id: &IdBase) -> Option<Fil<'_>> {
        if id == &self.base.id {
            return Some(match &self.propia {
                Some(a) => Fil::Propia(a),
                None => Fil::Propia(self.d),
            });
        }
        self.otras
            .borrow_mut()
            .entry(id.clone())
            .or_insert_with(|| (self.ctx.otras)(id))
            .clone()
            .map(Fil::Otra)
    }

    /// El contexto que se pasa a las formulas: `otras` da tambien esta base
    /// (las relaciones con la misma base y los lados inversos se leen de
    /// ahi, notas-pt4 §2) y `bases`, su esquema, aunque quien llama no los
    /// de.
    fn ctx_formulas(&self) -> &Contexto {
        self.ctx_formulas.get_or_init(|| {
            let id = self.base.id.clone();
            let propia: Arc<InstantaneaFilas> = match &self.propia {
                Some(a) => a.clone(),
                // La de quien llama, si es esta: con ella valen los
                // resultados que ya tuviera calculados el motor.
                None => (self.ctx.otras)(&id)
                    .filter(|x| x.es_la_misma(self.d))
                    .unwrap_or_else(|| Arc::new(self.d.clone())),
            };
            let esquema = (self.ctx.bases)(&id)
                .filter(|b| **b == *self.base)
                .unwrap_or_else(|| Arc::new(self.base.clone()));
            let otras = self.ctx.otras.clone();
            let bases = self.ctx.bases.clone();
            let id2 = id.clone();
            let mut c = self.ctx.clone();
            c.otras = Arc::new(move |b: &IdBase| {
                if b == &id {
                    Some(propia.clone())
                } else {
                    otras(b)
                }
            });
            c.bases = Arc::new(move |b: &IdBase| {
                if b == &id2 {
                    Some(esquema.clone())
                } else {
                    bases(b)
                }
            });
            c
        })
    }

    /// Valor ya resuelto de `p` en el hueco `h` de esta base (los
    /// calculados, una vez por consulta).
    fn valor(&self, h: usize, p: &Propiedad) -> Option<Cow<'a, Valor>> {
        let f = self.fila(h);
        if matches!(p.tipo, TipoProp::Formula | TipoProp::Resumen) {
            if let Some(Some(v)) = self.calculados.borrow().get(&p.id).and_then(|l| l.get(h)) {
                return v.clone().map(Cow::Owned);
            }
            let v = self.valor_en_fila(self.base, f, p).map(Cow::into_owned);
            let mut m = self.calculados.borrow_mut();
            let l = m
                .entry(p.id.clone())
                .or_insert_with(|| vec![None; self.d.huecos_totales()]);
            l[h] = Some(v.clone());
            return v.map(Cow::Owned);
        }
        self.valor_en_fila(self.base, f, p)
    }

    /// Valor de `p` en una fila de la base `b` (esta u otra, para las rutas
    /// a traves de relaciones).
    fn valor_en_fila<'f>(&self, b: &Base, f: &'f Fila, p: &Propiedad) -> Option<Cow<'f, Valor>> {
        let persona = |id: &Option<String>| {
            id.as_ref().map(|i| {
                let nombre = i.split_once(':').map_or(i.as_str(), |(_, r)| r);
                Cow::Owned(Valor::Personas(vec![RefPersona::nueva(i, nombre)]))
            })
        };
        match p.tipo {
            TipoProp::Creado => Some(Cow::Owned(self.fecha_de_ms(f.meta.creado))),
            TipoProp::Editado => Some(Cow::Owned(self.fecha_de_ms(f.meta.editado))),
            TipoProp::CreadoPor => persona(&f.meta.creado_por),
            TipoProp::EditadoPor => persona(&f.meta.editado_por),
            TipoProp::Formula => {
                let fuente = match &p.config {
                    ConfigProp::Formula { fuente } => fuente.as_str(),
                    _ => "",
                };
                let d = self
                    .pz
                    .formulas
                    .evaluar(fuente, &b.propiedades, f, self.ctx_formulas());
                self.dato_a_valor(d).map(Cow::Owned)
            }
            TipoProp::Resumen => {
                // Por la interfaz de PT4: `id_prop("<id>")` da el valor de
                // cualquier propiedad, tambien un resumen.
                let fuente = format!(
                    "id_prop(\"{}\")",
                    p.id.0.replace('\\', "\\\\").replace('"', "\\\"")
                );
                let d = self
                    .pz
                    .formulas
                    .evaluar(&fuente, &b.propiedades, f, self.ctx_formulas());
                self.dato_a_valor(d).map(Cow::Owned)
            }
            _ => crate::lugar::para_consultar(p, f.valores.get(&p.id)),
        }
    }

    fn fecha_de_ms(&self, ms: i64) -> Valor {
        let s = self.reloj.de_ms(ms);
        let dia = s.div_euclid(DIA);
        let r = s - dia * DIA;
        let hora = Hora::nueva((r / 3600) as u32, ((r % 3600) / 60) as u32, (r % 60) as u32)
            .unwrap_or(Hora::MEDIANOCHE);
        Valor::fecha(Instante::con_hora(
            Dia::de_ordinal(dia),
            hora,
            Some(&self.reloj.zona.id),
        ))
    }

    /// Un resultado de formula o resumen como valor (error o vacio → nada,
    /// §6.1 y §6.5).
    fn dato_a_valor(&self, x: Dato) -> Option<Valor> {
        match x {
            Dato::Num(n) => Some(Valor::Numero(n)),
            Dato::Txt(t) => (!en_blanco(&t)).then_some(Valor::Texto(t)),
            Dato::Logico(b) => Some(Valor::Casilla(b)),
            Dato::Fecha { inicio, fin } => Some(Valor::Fecha { inicio, fin }),
            Dato::Filas(f) => (!f.is_empty()).then(|| Valor::Relacion(f.into_iter().collect())),
            Dato::Lista(l) => {
                let partes: Vec<String> = l
                    .into_iter()
                    .filter_map(|d| self.dato_a_valor(d))
                    .map(|v| self.como_texto(&v))
                    .filter(|t| !en_blanco(t))
                    .collect();
                (!partes.is_empty()).then(|| Valor::Texto(partes.join(", ")))
            }
            Dato::Vacio | Dato::Error(_) => None,
        }
    }

    fn como_texto(&self, v: &Valor) -> String {
        match v {
            Valor::Texto(t) => t.clone(),
            Valor::Numero(n) => n.canonico().texto_plano(),
            Valor::Casilla(b) => self.pz.fmt.si_no(*b),
            Valor::Fecha { inicio, fin } => {
                self.pz.fmt.fecha(inicio, fin.as_ref(), None, &self.hoy)
            }
            _ => String::new(),
        }
    }

    /// Ids de los elementos que cuentan: en MULTI solo las opciones vivas; en
    /// RELACION, las filas que existen.
    fn vivos<'v>(&self, p: &Propiedad, v: &'v Valor) -> Vec<&'v str> {
        match v {
            Valor::Opciones(ids) => ids
                .iter()
                .filter(|id| opcion_viva(p, id.as_str()).is_some())
                .map(|id| id.as_str())
                .collect(),
            Valor::Personas(l) => l.iter().map(|x| x.id.as_str()).collect(),
            Valor::Relacion(f) => {
                let otras = if p.tipo == TipoProp::Relacion {
                    destino_de(p).and_then(|d| self.filas_de(d))
                } else {
                    None
                };
                match otras {
                    None => f.iter().map(|x| x.as_str()).collect(),
                    Some(o) => f
                        .iter()
                        .filter(|x| o.indice(x) >= 0)
                        .map(|x| x.as_str())
                        .collect(),
                }
            }
            _ => Vec::new(),
        }
    }

    /// Vacio segun §6.1 (la casilla sin marcar cuenta como vacia).
    fn es_vacio(&self, p: &Propiedad, v: Option<&Valor>) -> bool {
        match v {
            None => true,
            Some(Valor::Texto(t)) => {
                if p.tipo == TipoProp::Telefono {
                    normal::digitos(t).is_empty()
                } else {
                    en_blanco(t)
                }
            }
            Some(Valor::Opcion(id)) => {
                p.tipo.usa_opciones() && opcion_viva(p, id.as_str()).is_none()
            }
            Some(x @ Valor::Opciones(_)) | Some(x @ Valor::Relacion(_)) => {
                self.vivos(p, x).is_empty()
            }
            Some(Valor::Personas(l)) => l.is_empty(),
            Some(Valor::Archivos(l)) => l.is_empty(),
            Some(Valor::Casilla(b)) => !b,
            Some(Valor::Numero(_) | Valor::Fecha { .. } | Valor::Ident(_)) => false,
        }
    }

    // ───────────────────────────── Filtro (§6.1–6.3) ─────────────────────────────

    /// Compila un filtro. Nada = se ignora (condicion sobre una propiedad
    /// borrada, operador sin sentido para el tipo u operando que falta). Un
    /// grupo vacio de verdad es verdadero (§6.3); uno que se queda vacio
    /// porque se ignoran todas sus condiciones, se ignora.
    fn compilar(&self, f: &Filtro) -> Option<Pred<'_>> {
        match f {
            Filtro::Grupo { todas, hijos } => {
                if hijos.is_empty() {
                    return Some(Pred::Siempre);
                }
                let mut hs: Vec<Pred> = hijos.iter().filter_map(|h| self.compilar(h)).collect();
                if hs.is_empty() {
                    return None;
                }
                hs.sort_by_key(Pred::coste);
                Some(Pred::Grupo {
                    todas: *todas,
                    hijos: hs,
                })
            }
            Filtro::Condicion { ruta, op, valor } => self.condicion(ruta, *op, valor.as_ref()),
        }
    }

    fn sin_propiedad<T>(&self, p: &IdProp) -> Option<T> {
        self.avisar(aviso(CodigoDeAviso::FiltroSinPropiedad, Some(p.clone()), 0));
        None
    }

    fn condicion(
        &self,
        ruta: &RutaProp,
        op: Operador,
        valor: Option<&Operando>,
    ) -> Option<Pred<'_>> {
        let esta = self.ctx.esta_fila.as_ref();
        if let Some(atraves) = &ruta.atraves {
            let Some(rel) = self
                .base
                .propiedad(atraves)
                .filter(|p| p.borrada.is_none() && p.tipo == TipoProp::Relacion)
            else {
                return self.sin_propiedad(atraves);
            };
            let Some(dest_id) = destino_de(rel) else {
                return self.sin_propiedad(atraves);
            };
            let Some(destino) = self.esquema_de(dest_id) else {
                return self.sin_propiedad(&ruta.prop);
            };
            let Some(p) = destino
                .propiedad(&ruta.prop)
                .filter(|p| p.borrada.is_none())
                .cloned()
            else {
                return self.sin_propiedad(&ruta.prop);
            };
            let fam = Fam::de(p.tipo);
            // Una FORMULA o un RESUMEN del destino: la familia sale del
            // resultado de cada fila, como en esta base.
            let (calc, prep) = if fam == Fam::Calculado {
                if valor.is_none() && !sin_operando(op) {
                    return None;
                }
                (Some(Calculado::new(op, valor.cloned())), None)
            } else {
                let op2 = operador_para(fam, op)?;
                let prep = Preparada::new(fam, op2, valor, &self.reloj, esta);
                if !prep.usable {
                    return None;
                }
                (None, Some(prep))
            };
            return Some(Pred::AtRaves(Box::new(AtRaves {
                rel: rel.id.clone(),
                otras: self.filas_de(dest_id),
                destino,
                p,
                calc,
                prep,
                op,
            })));
        }
        let Some(p) = self
            .base
            .propiedad(&ruta.prop)
            .filter(|p| p.borrada.is_none())
        else {
            return self.sin_propiedad(&ruta.prop);
        };
        let fam = Fam::de(p.tipo);
        if fam == Fam::Calculado {
            if valor.is_none() && !sin_operando(op) {
                return None;
            }
            return Some(Pred::Calculado {
                p,
                calc: Calculado::new(op, valor.cloned()),
            });
        }
        let op2 = operador_para(fam, op)?;
        let prep = Preparada::new(fam, op2, valor, &self.reloj, esta);
        if !prep.usable {
            return None;
        }
        if self.pz.rapido
            && let Some(r) = self.rapida(p, &prep)
        {
            return Some(Pred::Rapida(r));
        }
        Some(Pred::Generica {
            p,
            prep,
            original: op,
        })
    }

    /// **La ruta generica**: la referencia de §6.1 sobre un valor ya
    /// resuelto. `original` es el operador tal como llego.
    fn cumple(
        &self,
        b: &Base,
        p: &Propiedad,
        v: Option<&Valor>,
        prep: &Preparada,
        _original: Operador,
    ) -> bool {
        let _ = b;
        if prep.fam == Fam::Casilla {
            let marcada = matches!(v, Some(Valor::Casilla(true)));
            return match prep.op {
                Operador::Marcada | Operador::NoVacio => marcada,
                Operador::NoMarcada | Operador::Vacio => !marcada,
                Operador::Es => Some(marcada) == prep.casilla,
                Operador::NoEs => Some(marcada) != prep.casilla,
                _ => false,
            };
        }
        let vacio = self.es_vacio(p, v);
        match prep.op {
            Operador::Vacio => return vacio,
            Operador::NoVacio => return !vacio,
            _ => {}
        }
        if vacio {
            return prep.op.es_negativo();
        }
        let Some(v) = v else {
            return false;
        };
        match (prep.fam, v) {
            (Fam::Texto, Valor::Texto(t)) => prep.texto(&normal::texto(t)),
            (Fam::Telefono, Valor::Texto(t)) => prep.texto(&normal::digitos(t)),
            (Fam::Numero, Valor::Numero(n)) => prep.numero(n, super::semantica::a_doble(n)),
            (Fam::Numero, Valor::Ident(n)) => {
                let d = Decimal::de_entero(*n);
                prep.numero(&d, super::semantica::a_doble(&d))
            }
            (Fam::Seleccion | Fam::Estado, Valor::Opcion(id)) => prep.opcion(
                id.as_str(),
                opcion_viva(p, id.as_str()).and_then(|o| o.grupo),
            ),
            (Fam::Multi | Fam::Relacion, _) => prep.conjunto(&self.vivos(p, v), &self.ctx.yo, &[]),
            (Fam::Persona, Valor::Personas(l)) => {
                let ids: Vec<&str> = l.iter().map(|x| x.id.as_str()).collect();
                let nombres: Vec<&str> = l.iter().map(|x| x.nombre.as_str()).collect();
                prep.conjunto(&ids, &self.ctx.yo, &nombres)
            }
            (Fam::Fecha, Valor::Fecha { inicio, fin }) => {
                let (a, b) = self.reloj.intervalo(inicio, fin.as_ref());
                prep.fecha(a, b)
            }
            (Fam::Archivos, Valor::Archivos(l)) => {
                let tipos: Vec<Option<String>> =
                    l.iter().map(|r| (self.pz.tipo_de_archivo)(r)).collect();
                prep.archivos(&tipos)
            }
            _ => false,
        }
    }

    /// **Ruta rapida** sobre las columnas para los tipos mas usados; nada =
    /// se usa la generica.
    fn rapida(&self, p: &'a Propiedad, prep: &Preparada) -> Option<Rapida<'a>> {
        let prep = prep.clone();
        Some(match prep.fam {
            Fam::Texto | Fam::Telefono => {
                let col = if p.tipo == TipoProp::Lugar {
                    self.d.lugar(&p.id)
                } else {
                    self.d.texto(&p.id, prep.fam == Fam::Telefono)
                };
                match prep.op {
                    Operador::Vacio => Rapida::TextoVacio(col, true),
                    Operador::NoVacio => Rapida::TextoVacio(col, false),
                    _ => Rapida::Texto(col, prep),
                }
            }
            Fam::Numero => {
                let col = self.d.numero(&p.id);
                match prep.op {
                    Operador::Vacio => Rapida::NumeroVacio(col, true),
                    Operador::NoVacio => Rapida::NumeroVacio(col, false),
                    _ => Rapida::Numero(col, prep),
                }
            }
            Fam::Seleccion | Fam::Estado => {
                let col = self.d.opcion(&p.id);
                let vacio = self.cumple(self.base, p, None, &prep, prep.op);
                Rapida::Opcion {
                    por_trozo: RefCell::new(vec![None; col.trozos.len()]),
                    col,
                    vacio,
                    p,
                    prep,
                }
            }
            Fam::Multi => {
                if !matches!(
                    prep.op,
                    Operador::Contiene | Operador::NoContiene | Operador::Vacio | Operador::NoVacio
                ) {
                    return None;
                }
                let col = self.d.lista(&p.id);
                Rapida::Multi {
                    por_trozo: RefCell::new(vec![None; col.trozos.len()]),
                    col,
                    p,
                    prep,
                }
            }
            Fam::Casilla => {
                if !matches!(
                    prep.op,
                    Operador::Marcada
                        | Operador::NoVacio
                        | Operador::NoMarcada
                        | Operador::Vacio
                        | Operador::Es
                        | Operador::NoEs
                ) {
                    return None;
                }
                Rapida::Casilla(self.d.casilla(&p.id), prep.op, prep.casilla)
            }
            Fam::Fecha => {
                if matches!(p.tipo, TipoProp::Creado | TipoProp::Editado) {
                    Rapida::FechaMeta(p.tipo == TipoProp::Creado, prep)
                } else {
                    Rapida::Fecha(self.d.fecha(&p.id), prep)
                }
            }
            _ => return None,
        })
    }

    // ───────────────────────────── Busqueda (§6.4) ─────────────────────────────

    fn predicado_de_busqueda(&self, palabras: Vec<String>) -> Option<Pred<'a>> {
        if palabras.is_empty() {
            return None;
        }
        let mut textos = Vec::new();
        let mut opciones = Vec::new();
        let mut listas = Vec::new();
        for p in self.base.vivas() {
            match p.tipo {
                TipoProp::Titulo
                | TipoProp::Texto
                | TipoProp::Url
                | TipoProp::Correo
                | TipoProp::Telefono => textos.push(self.d.texto(&p.id, false)),
                TipoProp::Lugar => textos.push(self.d.lugar(&p.id)),
                TipoProp::Seleccion | TipoProp::Estado => opciones.push((p, self.d.opcion(&p.id))),
                TipoProp::Multi | TipoProp::Persona | TipoProp::Relacion => {
                    listas.push((p, self.d.lista(&p.id)));
                }
                _ => {}
            }
        }
        textos.push(self.d.cuerpo());
        Some(Pred::Busqueda(Box::new(Busqueda {
            largos: palabras.iter().map(|q| q.chars().count()).collect(),
            memo: palabras
                .iter()
                .map(|_| RefCell::new(HashMap::new()))
                .collect(),
            palabras,
            textos,
            opciones,
            listas,
            nombre_opcion: RefCell::new(HashMap::new()),
            titulos: RefCell::new(HashMap::new()),
            nombre_persona: RefCell::new(HashMap::new()),
        })))
    }

    // ───────────────────────────── Orden (§6.5) ─────────────────────────────

    fn ruta(&self, r: &RutaProp) -> Option<Ruta<'_>> {
        let Some(a) = &r.atraves else {
            let p = self
                .base
                .propiedad(&r.prop)
                .filter(|p| p.borrada.is_none())?;
            return Some(Ruta {
                p: p.clone(),
                b: Esq::Propia(self.base),
                rel: None,
                otras: None,
            });
        };
        let rel = self
            .base
            .propiedad(a)
            .filter(|p| p.borrada.is_none() && p.tipo == TipoProp::Relacion)?;
        let dest_id = destino_de(rel)?;
        let dest = self.esquema_de(dest_id)?;
        let p = dest
            .propiedad(&r.prop)
            .filter(|p| p.borrada.is_none())?
            .clone();
        Some(Ruta {
            p,
            otras: self.filas_de(dest_id),
            b: dest,
            rel: Some(rel.id.clone()),
        })
    }

    /// Los valores de la ruta en un hueco: uno, o los de las filas
    /// relacionadas.
    fn valores(&self, r: &Ruta<'_>, h: usize) -> Vec<Option<Valor>> {
        let Some(rel) = &r.rel else {
            return vec![self.valor(h, &r.p).map(Cow::into_owned)];
        };
        let Some(Valor::Relacion(ids)) = self.fila(h).valores.get(rel) else {
            return Vec::new();
        };
        let Some(o) = &r.otras else {
            return Vec::new();
        };
        ids.iter()
            .filter_map(|id| o.fila(id))
            .map(|f| self.valor_en_fila(&r.b, f, &r.p).map(Cow::into_owned))
            .collect()
    }

    fn primero(&self, r: &Ruta<'_>, h: usize) -> Option<Valor> {
        if r.rel.is_none() {
            return self.valor(h, &r.p).map(Cow::into_owned);
        }
        self.valores(r, h)
            .into_iter()
            .find(|v| !self.es_vacio(&r.p, v.as_ref()))
            .flatten()
    }

    fn clave_de_orden<'e>(&'e self, r: Ruta<'e>, asc: bool, sel: &[usize]) -> ClaveOrden<'e> {
        let n = sel.len();
        let p = &r.p;
        let directa = r.rel.is_none() && self.pz.rapido;
        if directa && Fam::de(p.tipo) == Fam::Numero {
            let col = self.d.numero(&p.id);
            let dbl: Vec<f64> = sel.iter().map(|&h| col.dbl(h)).collect();
            let num: Vec<Option<Decimal>> = sel.iter().map(|&h| col.num(h).copied()).collect();
            return ClaveOrden {
                vacio: dbl.iter().map(|x| x.is_nan()).collect(),
                asc,
                llave: Llave::Numero(dbl, num),
            };
        }
        if directa
            && matches!(
                p.tipo,
                TipoProp::Titulo
                    | TipoProp::Texto
                    | TipoProp::Url
                    | TipoProp::Correo
                    | TipoProp::Lugar
            )
        {
            let lugar = p.tipo == TipoProp::Lugar;
            let col = if lugar {
                self.d.lugar(&p.id)
            } else {
                self.d.texto(&p.id, false)
            };
            let norm: Vec<Option<String>> = sel
                .iter()
                .map(|&h| col.norm(h).map(str::to_string))
                .collect();
            let orig: Vec<Cow<'a, str>> = sel
                .iter()
                .map(|&h| match self.fila(h).valores.get(&p.id) {
                    Some(Valor::Texto(t)) if lugar => {
                        Cow::Owned(crate::lugar::LugarDeMapa::de(t).visible())
                    }
                    Some(Valor::Texto(t)) => Cow::Borrowed(t.as_str()),
                    _ => Cow::Borrowed(""),
                })
                .collect();
            return ClaveOrden {
                vacio: norm.iter().map(Option::is_none).collect(),
                asc,
                llave: Llave::Texto(norm, orig),
            };
        }
        if directa && p.tipo.usa_opciones() && p.tipo != TipoProp::Multi {
            let pos = self.posiciones(p);
            let col = self.d.opcion(&p.id);
            let k: Vec<i64> = sel
                .iter()
                .map(|&h| {
                    let (t, c) = col.de(h);
                    if c < 0 {
                        -1
                    } else {
                        pos.get(&col.trozos[t].dic[c as usize])
                            .copied()
                            .unwrap_or(-1)
                    }
                })
                .collect();
            return ClaveOrden {
                vacio: k.iter().map(|x| *x < 0).collect(),
                asc,
                llave: Llave::Entero(k),
            };
        }
        if directa && p.tipo == TipoProp::Fecha {
            let mut vacio = vec![false; n];
            let mut ini = vec![0i64; n];
            let mut fin = vec![0i64; n];
            for (i, &h) in sel.iter().enumerate() {
                match self.valor(h, p).as_deref() {
                    // Un dia completo cuenta desde sus 00:00 (§3).
                    Some(Valor::Fecha { inicio, fin: f }) => {
                        let (a, b) = self.reloj.intervalo(inicio, f.as_ref());
                        ini[i] = a;
                        fin[i] = b;
                    }
                    _ => vacio[i] = true,
                }
            }
            return ClaveOrden {
                vacio,
                asc,
                llave: Llave::Fecha(ini, fin),
            };
        }
        // Generica: el valor (o el primero de las filas relacionadas) y la
        // comparacion de §3.
        let mut vals = Vec::with_capacity(n);
        let mut vacio = Vec::with_capacity(n);
        for &h in sel {
            if self.paso() {
                break;
            }
            let v = self.primero(&r, h);
            vacio.push(
                p.tipo != TipoProp::Casilla
                    && (r.rel.is_none() || v.is_none())
                    && self.es_vacio(p, v.as_ref()),
            );
            vals.push(v);
        }
        vals.resize(n, None);
        vacio.resize(n, true);
        let pos = if p.tipo.usa_opciones() {
            self.posiciones(p)
        } else {
            Rc::new(HashMap::new())
        };
        ClaveOrden {
            vacio,
            asc,
            llave: Llave::Generica {
                vals,
                ruta: r,
                pos,
                titulos: RefCell::new(HashMap::new()),
            },
        }
    }

    fn comparar_claves(&self, cr: &ClaveOrden<'_>, i: usize, j: usize) -> Ordering {
        let (vi, vj) = (cr.vacio[i], cr.vacio[j]);
        if vi || vj {
            // Vacios al final, tambien en descendente.
            return match (vi, vj) {
                (true, true) => Ordering::Equal,
                (true, false) => Ordering::Greater,
                _ => Ordering::Less,
            };
        }
        let k = match &cr.llave {
            Llave::Numero(dbl, num) => {
                let (a, b) = (dbl[i], dbl[j]);
                if a < b {
                    Ordering::Less
                } else if a > b {
                    Ordering::Greater
                } else {
                    num[i].cmp(&num[j])
                }
            }
            Llave::Texto(norm, orig) => {
                let a = norm[i].as_deref().unwrap_or("");
                let b = norm[j].as_deref().unwrap_or("");
                normal::natural(a, b).then_with(|| comparar_utf16(&orig[i], &orig[j]))
            }
            Llave::Entero(k) => k[i].cmp(&k[j]),
            Llave::Fecha(ini, fin) => ini[i].cmp(&ini[j]).then(fin[i].cmp(&fin[j])),
            Llave::Generica {
                vals,
                ruta,
                pos,
                titulos,
            } => self.comparar_llenos(ruta, vals[i].as_ref(), vals[j].as_ref(), pos, titulos),
        };
        if cr.asc { k } else { k.reverse() }
    }

    /// Posicion de cada opcion viva en el orden de la propiedad (ESTADO:
    /// primero el grupo, H12).
    fn posiciones(&self, p: &Propiedad) -> Rc<HashMap<String, i64>> {
        if let Some(r) = self.posiciones.borrow().get(&p.id) {
            return r.clone();
        }
        let mut m = HashMap::new();
        if let Some(o) = p.opciones() {
            for (i, x) in o.vivas().into_iter().enumerate() {
                let g = if p.tipo == TipoProp::Estado {
                    x.grupo
                        .map_or(GrupoEstado::TODOS.len() as i64, |g| g as i64)
                        * 100_000
                } else {
                    0
                };
                m.insert(x.id.0.clone(), g + i as i64);
            }
        }
        let r = Rc::new(m);
        self.posiciones.borrow_mut().insert(p.id.clone(), r.clone());
        r
    }

    fn titulo_de_fila(
        &self,
        p: &Propiedad,
        id: &IdFila,
        cache: &RefCell<HashMap<IdFila, String>>,
    ) -> String {
        if let Some(t) = cache.borrow().get(id) {
            return t.clone();
        }
        let t = (|| {
            let dest = destino_de(p)?;
            let filas = self.filas_de(dest)?;
            let f = filas.fila(id)?;
            let titulo = self
                .esquema_de(dest)
                .and_then(|b| b.titulo().map(|t| t.id.clone()));
            let t = match titulo.and_then(|t| f.valores.get(&t)) {
                Some(Valor::Texto(s)) => s.as_str(),
                _ => "",
            };
            Some(normal::texto(t))
        })()
        .unwrap_or_else(|| format!("\u{FFFF}{}", id.as_str()));
        cache.borrow_mut().insert(id.clone(), t.clone());
        t
    }

    fn comparar_llenos(
        &self,
        r: &Ruta<'_>,
        a: Option<&Valor>,
        c: Option<&Valor>,
        pos: &HashMap<String, i64>,
        titulos: &RefCell<HashMap<IdFila, String>>,
    ) -> Ordering {
        let p = &r.p;
        match (a, c) {
            (Some(Valor::Texto(x)), Some(Valor::Texto(y))) => {
                if p.tipo == TipoProp::Telefono {
                    normal::digitos(x).cmp(&normal::digitos(y))
                } else {
                    normal::natural(&normal::texto(x), &normal::texto(y))
                        .then_with(|| comparar_utf16(x, y))
                }
            }
            (Some(Valor::Numero(x)), Some(Valor::Numero(y))) => x.cmp(y),
            (Some(Valor::Ident(x)), Some(Valor::Ident(y))) => x.cmp(y),
            (Some(Valor::Opcion(x)), Some(Valor::Opcion(y))) => {
                let px = pos.get(x.as_str()).copied().unwrap_or(i64::MAX);
                let py = pos.get(y.as_str()).copied().unwrap_or(i64::MAX);
                px.cmp(&py)
            }
            (Some(Valor::Opciones(x)), Some(Valor::Opciones(y))) => {
                let px: Vec<i64> = x
                    .iter()
                    .filter_map(|i| pos.get(i.as_str()).copied())
                    .collect();
                let py: Vec<i64> = y
                    .iter()
                    .filter_map(|i| pos.get(i.as_str()).copied())
                    .collect();
                let mx = px.iter().min().copied().unwrap_or(i64::MAX);
                let my = py.iter().min().copied().unwrap_or(i64::MAX);
                mx.cmp(&my).then(px.len().cmp(&py.len()))
            }
            (
                Some(Valor::Fecha {
                    inicio: ia,
                    fin: fa,
                }),
                Some(Valor::Fecha {
                    inicio: ib,
                    fin: fb,
                }),
            ) => {
                let x = self.reloj.intervalo(ia, fa.as_ref());
                let y = self.reloj.intervalo(ib, fb.as_ref());
                x.0.cmp(&y.0).then(x.1.cmp(&y.1))
            }
            (Some(Valor::Personas(x)), Some(Valor::Personas(y))) => match (x.first(), y.first()) {
                (Some(a), Some(b)) => {
                    normal::natural(&normal::texto(&a.nombre), &normal::texto(&b.nombre))
                }
                _ => Ordering::Equal,
            },
            (a @ (Some(Valor::Casilla(_)) | None), c @ (Some(Valor::Casilla(_)) | None))
                if p.tipo == TipoProp::Casilla =>
            {
                let m = |v: Option<&Valor>| matches!(v, Some(Valor::Casilla(true)));
                m(a).cmp(&m(c))
            }
            (Some(Valor::Casilla(x)), Some(Valor::Casilla(y))) => x.cmp(y),
            (Some(Valor::Archivos(x)), Some(Valor::Archivos(y))) => x.len().cmp(&y.len()),
            (Some(x @ Valor::Relacion(_)), Some(y @ Valor::Relacion(_))) => {
                let t = |v: &Valor| {
                    self.vivos(p, v)
                        .first()
                        .map(|id| self.titulo_de_fila(p, &IdFila::new(*id), titulos))
                        .unwrap_or_else(|| "\u{FFFF}".to_string())
                };
                normal::natural(&t(x), &t(y))
            }
            _ => Ordering::Equal,
        }
    }

    fn ordenar(&self, sel: Vec<usize>) -> Vec<usize> {
        let criterios: Vec<ClaveOrden> = self
            .vista
            .ordenes
            .iter()
            .take(MotorDeConsultasColumnar::MAX_CRITERIOS)
            .filter_map(|cr| {
                self.ruta(&cr.ruta)
                    .map(|r| self.clave_de_orden(r, cr.asc, &sel))
            })
            .collect();
        let manual = &self.vista.manual;
        let man: Option<Vec<Option<&Orden>>> = (!manual.is_empty())
            .then(|| sel.iter().map(|&h| manual.get(&self.fila(h).id)).collect());
        if criterios.is_empty() && man.is_none() {
            return sel; // ya va por antiguedad
        }
        // `sel` llega en orden de antiguedad: el ultimo desempate es la
        // posicion (creacion y luego id).
        let mut idx: Vec<usize> = (0..sel.len()).collect();
        let comparaciones = Cell::new(0u32);
        idx.sort_by(|&i, &j| {
            let c = comparaciones.get().wrapping_add(1);
            comparaciones.set(c);
            if c & 4095 == 0 && !(self.seguir)() {
                self.cortada.set(true);
            }
            if self.cortada.get() {
                return i.cmp(&j);
            }
            for cr in &criterios {
                let k = self.comparar_claves(cr, i, j);
                if k != Ordering::Equal {
                    return k;
                }
            }
            if let Some(m) = &man {
                match (m[i], m[j]) {
                    (Some(a), Some(b)) => {
                        let k = a.cmp(b);
                        if k != Ordering::Equal {
                            return k;
                        }
                    }
                    (Some(_), None) => return Ordering::Less,
                    (None, Some(_)) => return Ordering::Greater,
                    _ => {}
                }
            }
            i.cmp(&j)
        });
        idx.into_iter().map(|i| sel[i]).collect()
    }

    // ───────────────────────────── Grupos (§6.6) ─────────────────────────────

    fn claves(
        &self,
        h: usize,
        a: &Agrupacion,
        r: &Ruta<'_>,
        titulos: &RefCell<HashMap<IdFila, String>>,
    ) -> Vec<Clave> {
        let vs = self.valores(r, h);
        if vs.len() == 1 {
            return self.claves_de(vs[0].as_ref(), a, r, titulos);
        }
        let mut out: Vec<Clave> = Vec::new();
        for v in &vs {
            for k in self.claves_de(v.as_ref(), a, r, titulos) {
                if !out.iter().any(|x| x.clave == k.clave) {
                    out.push(k);
                }
            }
        }
        out
    }

    fn claves_de(
        &self,
        v: Option<&Valor>,
        a: &Agrupacion,
        r: &Ruta<'_>,
        titulos: &RefCell<HashMap<IdFila, String>>,
    ) -> Vec<Clave> {
        let p = &r.p;
        let fmt = self.pz.fmt;
        if p.tipo != TipoProp::Casilla && self.es_vacio(p, v) {
            return Vec::new();
        }
        match a.por {
            PorGrupo::GrupoEstado => match v {
                Some(Valor::Opcion(id)) => opcion_viva(p, id.as_str())
                    .and_then(|o| o.grupo)
                    .map(|g| {
                        vec![clave(
                            nombre_de_grupo(g),
                            fmt.grupo_estado(g),
                            Pos::Ent(g as i64),
                        )]
                    })
                    .unwrap_or_default(),
                _ => Vec::new(),
            },
            PorGrupo::Dia | PorGrupo::Semana | PorGrupo::Mes | PorGrupo::Anio => match v {
                Some(Valor::Fecha { inicio, fin }) => {
                    vec![self.periodo(self.dia_local(inicio, fin.as_ref()), a.por)]
                }
                _ => Vec::new(),
            },
            PorGrupo::Rango => {
                let Some(n) = numero_de(v) else {
                    return Vec::new();
                };
                let paso = a
                    .paso
                    .filter(|x| x.signo() > 0)
                    .unwrap_or(Decimal::de_entero(10));
                let k = n
                    .dividir(&paso, 0, Redondeo::Abajo)
                    .unwrap_or(Decimal::CERO);
                let desde = k.multiplicar(&paso).unwrap_or(Decimal::CERO);
                let hasta = desde.sumar(&paso).unwrap_or(desde);
                vec![clave(
                    desde.canonico().texto_plano(),
                    fmt.rango_numeros(&desde, &hasta),
                    Pos::Num(desde),
                )]
            }
            PorGrupo::Valor => match v {
                Some(Valor::Opcion(id)) => opcion_viva(p, id.as_str())
                    .map(|o| {
                        let pos = self
                            .posiciones(p)
                            .get(o.id.as_str())
                            .copied()
                            .unwrap_or(i64::MAX);
                        vec![clave(o.id.as_str(), o.nombre.clone(), Pos::Ent(pos))]
                    })
                    .unwrap_or_default(),
                Some(Valor::Opciones(ids)) => {
                    let pos = self.posiciones(p);
                    ids.iter()
                        .filter_map(|id| opcion_viva(p, id.as_str()))
                        .map(|o| {
                            clave(
                                o.id.as_str(),
                                o.nombre.clone(),
                                Pos::Ent(pos.get(o.id.as_str()).copied().unwrap_or(i64::MAX)),
                            )
                        })
                        .collect()
                }
                Some(Valor::Personas(l)) => l
                    .iter()
                    .map(|x| {
                        clave(
                            x.id.clone(),
                            x.nombre.clone(),
                            Pos::Txt(normal::texto(&x.nombre)),
                        )
                    })
                    .collect(),
                Some(x @ Valor::Relacion(_)) => self
                    .vivos(p, x)
                    .into_iter()
                    .map(|id| {
                        let fila = IdFila::new(id);
                        let t = self.titulo_de_fila(p, &fila, titulos);
                        let et = if t.starts_with('\u{FFFF}') {
                            fmt.textos.fila_no_disponible()
                        } else if t.is_empty() {
                            fmt.textos.sin_titulo()
                        } else {
                            self.titulo_original(p, &fila).unwrap_or_else(|| t.clone())
                        };
                        clave(id, et, Pos::Txt(t))
                    })
                    .collect(),
                Some(Valor::Casilla(b)) => vec![if *b {
                    clave("si", fmt.si_no(true), Pos::Ent(0))
                } else {
                    clave("no", fmt.si_no(false), Pos::Ent(1))
                }],
                None => {
                    if p.tipo == TipoProp::Casilla {
                        vec![clave("no", fmt.si_no(false), Pos::Ent(1))]
                    } else {
                        Vec::new()
                    }
                }
                Some(Valor::Numero(n)) => {
                    let cfg = matches!(p.config, ConfigProp::Numero { .. }).then_some(&p.config);
                    vec![clave(
                        n.canonico().texto_plano(),
                        fmt.numero(n, cfg),
                        Pos::Num(*n),
                    )]
                }
                Some(Valor::Ident(n)) => vec![clave(n.to_string(), n.to_string(), Pos::Ent(*n))],
                Some(Valor::Fecha { inicio, fin }) => {
                    vec![self.periodo(self.dia_local(inicio, fin.as_ref()), PorGrupo::Dia)]
                }
                Some(Valor::Texto(t)) => {
                    let n = normal::texto(t);
                    vec![clave(n.clone(), t.trim(), Pos::Txt(n))]
                }
                Some(Valor::Archivos(_)) => Vec::new(),
            },
        }
    }

    fn titulo_original(&self, p: &Propiedad, id: &IdFila) -> Option<String> {
        let dest = destino_de(p)?;
        let t = self.esquema_de(dest)?.titulo()?.id.clone();
        match self.filas_de(dest)?.fila(id)?.valores.get(&t) {
            Some(Valor::Texto(s)) => Some(s.trim().to_string()).filter(|s| !s.is_empty()),
            _ => None,
        }
    }

    fn dia_local(&self, inicio: &Instante, fin: Option<&Instante>) -> Dia {
        Dia::de_ordinal(self.reloj.intervalo(inicio, fin).0.div_euclid(DIA))
    }

    fn periodo(&self, d: Dia, por: PorGrupo) -> Clave {
        let fmt = self.pz.fmt;
        match por {
            PorGrupo::Semana => {
                let lunes = inicio_de_semana(d, self.ctx.semana_empieza);
                clave(lunes.to_string(), fmt.semana_del(&lunes), Pos::Dia(lunes))
            }
            PorGrupo::Mes => clave(
                format!("{:04}-{:02}", d.anio, d.mes),
                fmt.mes(&d),
                Pos::Dia(Dia::nuevo(d.anio, d.mes, 1).unwrap_or(d)),
            ),
            PorGrupo::Anio => clave(
                d.anio.to_string(),
                d.anio.to_string(),
                Pos::Ent(d.anio.into()),
            ),
            _ => clave(
                d.to_string(),
                fmt.dia(&d, FormatoFecha::Corta, &self.hoy),
                Pos::Dia(d),
            ),
        }
    }

    fn agrupar(
        &self,
        filas: &[usize],
        a: Option<&Agrupacion>,
        sub: Option<&Agrupacion>,
    ) -> Vec<GrupoResultado> {
        let r = a.and_then(|a| self.ruta(&a.ruta));
        let (Some(a), Some(r)) = (a, r) else {
            return vec![GrupoResultado {
                clave: GrupoResultado::SIN_GRUPO.into(),
                etiqueta: String::new(),
                filas: self.ids(filas),
                subgrupos: Vec::new(),
                calculos: self.calculos(filas),
            }];
        };
        let fmt = self.pz.fmt;
        let p = &r.p;
        let titulos = RefCell::new(HashMap::new());
        // En orden de llegada, como un `LinkedHashMap`.
        let mut por_clave: Vec<(Clave, Vec<usize>)> = Vec::new();
        let mut indice: HashMap<String, usize> = HashMap::new();
        let mut vacias: Vec<usize> = Vec::new();
        let mut en_varios = 0;
        for &h in filas {
            if self.paso() {
                break;
            }
            let ks = self.claves(h, a, &r, &titulos);
            if ks.is_empty() {
                vacias.push(h);
            }
            if ks.len() > 1 {
                en_varios += 1;
            }
            for k in ks {
                let i = *indice.entry(k.clave.clone()).or_insert_with(|| {
                    por_clave.push((k, Vec::new()));
                    por_clave.len() - 1
                });
                por_clave[i].1.push(h);
            }
        }
        if en_varios > 0 {
            self.avisar(aviso(
                CodigoDeAviso::FilasEnVariosGrupos,
                Some(p.id.clone()),
                en_varios,
            ));
        }
        let mut anadir = |k: Clave| {
            if !indice.contains_key(&k.clave) {
                indice.insert(k.clave.clone(), por_clave.len());
                por_clave.push((k, Vec::new()));
            }
        };
        // Los grupos de opciones salen aunque no tengan filas (salvo
        // «ocultar vacios»).
        if !a.ocultar_vacios && a.por == PorGrupo::Valor && p.tipo.usa_opciones() && r.rel.is_none()
        {
            let pos = self.posiciones(p);
            if let Some(o) = p.opciones() {
                for o in o.vivas() {
                    let x = pos.get(o.id.as_str()).copied().unwrap_or(i64::MAX);
                    anadir(clave(o.id.as_str(), o.nombre.clone(), Pos::Ent(x)));
                }
            }
        }
        if !a.ocultar_vacios && a.por == PorGrupo::GrupoEstado {
            for g in GrupoEstado::TODOS {
                anadir(clave(
                    nombre_de_grupo(*g),
                    fmt.grupo_estado(*g),
                    Pos::Ent(*g as i64),
                ));
            }
        }
        let manual: HashMap<&str, usize> = a
            .orden_manual
            .iter()
            .enumerate()
            .map(|(i, c)| (c.as_str(), i))
            .collect();
        por_clave.sort_by(|(x, _), (y, _)| {
            match (manual.get(x.clave.as_str()), manual.get(y.clave.as_str())) {
                (Some(mx), Some(my)) => mx.cmp(my),
                (Some(_), None) => Ordering::Less,
                (None, Some(_)) => Ordering::Greater,
                _ => {
                    let por_pos = match (&x.posicion, &y.posicion) {
                        (Some(Pos::Ent(a)), Some(Pos::Ent(b))) => Some(a.cmp(b)),
                        (Some(Pos::Dia(a)), Some(Pos::Dia(b))) => Some(a.cmp(b)),
                        (Some(Pos::Num(a)), Some(Pos::Num(b))) => Some(a.cmp(b)),
                        (Some(Pos::Txt(a)), Some(Pos::Txt(b))) => Some(normal::natural(a, b)),
                        _ => None,
                    };
                    por_pos
                        .unwrap_or_else(|| {
                            normal::natural(
                                &normal::texto(&x.etiqueta),
                                &normal::texto(&y.etiqueta),
                            )
                        })
                        .then_with(|| comparar_utf16(&x.clave, &y.clave))
                }
            }
        });
        if a.ocultar_vacios {
            por_clave.retain(|(_, fs)| !fs.is_empty());
        }
        let limite = MotorDeConsultasColumnar::LIMITE_GRUPOS;
        let mut grupos = Vec::new();
        if por_clave.len() > limite {
            for (k, fs) in &por_clave[..limite - 1] {
                grupos.push(self.grupo(&k.clave, &k.etiqueta, fs, sub));
            }
            let resto = &por_clave[limite - 1..];
            let dentro: HashSet<usize> = resto
                .iter()
                .flat_map(|(_, fs)| fs.iter().copied())
                .collect();
            // Mismo orden que el resultado.
            let en_orden: Vec<usize> = filas
                .iter()
                .copied()
                .filter(|h| dentro.contains(h))
                .collect();
            self.avisar(aviso(
                CodigoDeAviso::GruposRecortados,
                Some(p.id.clone()),
                resto.len() as i32,
            ));
            grupos.push(self.grupo(
                GrupoResultado::CLAVE_OTROS,
                &fmt.otros(resto.len()),
                &en_orden,
                sub,
            ));
        } else {
            for (k, fs) in &por_clave {
                grupos.push(self.grupo(&k.clave, &k.etiqueta, fs, sub));
            }
        }
        if !vacias.is_empty() || (!a.ocultar_vacios && grupos.is_empty()) {
            grupos.push(self.grupo(GrupoResultado::CLAVE_VACIO, &fmt.vacio(), &vacias, sub));
        }
        grupos
    }

    fn grupo(
        &self,
        clave: &str,
        etiqueta: &str,
        filas: &[usize],
        sub: Option<&Agrupacion>,
    ) -> GrupoResultado {
        GrupoResultado {
            clave: clave.into(),
            etiqueta: etiqueta.into(),
            filas: self.ids(filas),
            subgrupos: if sub.is_some() {
                self.agrupar(filas, sub, None)
            } else {
                Vec::new()
            },
            calculos: self.calculos(filas),
        }
    }

    fn ids(&self, filas: &[usize]) -> Vec<IdFila> {
        filas.iter().map(|&h| self.fila(h).id.clone()).collect()
    }

    // ───────────────────────────── Calculos (§6.7) ─────────────────────────────

    fn calculos(&self, filas: &[usize]) -> BTreeMap<IdProp, ValorCalculado> {
        let mut r = BTreeMap::new();
        for (pid, f) in &self.vista.calculos {
            if *f == FuncionCalculo::Ninguno {
                continue;
            }
            let Some(p) = self.base.propiedad(pid).filter(|p| p.borrada.is_none()) else {
                continue;
            };
            r.insert(pid.clone(), self.calcular(*f, p, filas));
        }
        r
    }

    fn calcular(&self, f: FuncionCalculo, p: &Propiedad, filas: &[usize]) -> ValorCalculado {
        let total = filas.len();
        let num = |n: usize| Dato::Num(Decimal::de_entero(n as i64));
        let pct = |a: usize, b: usize| {
            if b == 0 {
                Decimal::CERO
            } else {
                Decimal::de_entero((a * 100) as i64)
                    .dividir(&Decimal::de_entero(b as i64), 1, Redondeo::MitadArriba)
                    .unwrap_or(Decimal::CERO)
            }
        };
        let cfg_num = matches!(p.config, ConfigProp::Numero { .. }).then_some(&p.config);
        let mut valores: Vec<Option<Cow<'a, Valor>>> = Vec::with_capacity(total);
        for &h in filas {
            if self.paso() {
                break;
            }
            valores.push(self.valor(h, p));
        }
        let llenos: Vec<&Valor> = valores
            .iter()
            .map(|v| v.as_deref())
            .filter(|v| !self.es_vacio(p, *v))
            .flatten()
            .collect();
        let mut nums: Vec<Decimal> = llenos.iter().filter_map(|v| numero_de(Some(v))).collect();
        nums.sort();
        let fechas: Vec<(&Instante, Option<&Instante>)> = llenos
            .iter()
            .filter_map(|v| match v {
                Valor::Fecha { inicio, fin } => Some((inicio, fin.as_ref())),
                _ => None,
            })
            .collect();
        let temprana = || -> Option<Dato> {
            let mut mejor: Option<(i64, &Instante)> = None;
            for (i, fi) in &fechas {
                let a = self.reloj.intervalo(i, *fi).0;
                if mejor.is_none_or(|(m, mi)| (a, *i) < (m, mi)) {
                    mejor = Some((a, i));
                }
            }
            mejor.map(|(_, i)| Dato::Fecha {
                inicio: i.clone(),
                fin: None,
            })
        };
        let tardia = || -> Option<Dato> {
            let mut mejor: Option<(i64, &Instante)> = None;
            for (i, fi) in &fechas {
                let b = self.reloj.intervalo(i, *fi).1;
                let f = fi.unwrap_or(i);
                if mejor.is_none_or(|(m, mf)| (b, f) > (m, mf)) {
                    mejor = Some((b, f));
                }
            }
            mejor.map(|(_, f)| Dato::Fecha {
                inicio: f.clone(),
                fin: None,
            })
        };
        let suma = |l: &[Decimal]| l.iter().fold(Decimal::CERO, |a, b| a.sumar(b).unwrap_or(a));
        let marcadas = valores
            .iter()
            .filter(|v| matches!(v.as_deref(), Some(Valor::Casilla(true))))
            .count();
        let dato = match f {
            FuncionCalculo::Ninguno => Dato::Vacio,
            FuncionCalculo::Contar => num(total),
            FuncionCalculo::ContarValores => num(llenos.len()),
            FuncionCalculo::ContarVacias => num(total - llenos.len()),
            FuncionCalculo::PctVacias => Dato::Num(pct(total - llenos.len(), total)),
            FuncionCalculo::PctNoVacias => Dato::Num(pct(llenos.len(), total)),
            FuncionCalculo::Distintos => {
                let s: HashSet<String> = llenos.iter().flat_map(|v| self.elementos(p, v)).collect();
                num(s.len())
            }
            FuncionCalculo::Suma => {
                if nums.is_empty() {
                    Dato::Vacio
                } else {
                    Dato::Num(suma(&nums))
                }
            }
            FuncionCalculo::Media => {
                if nums.is_empty() {
                    Dato::Vacio
                } else {
                    let dec = match cfg_num {
                        Some(ConfigProp::Numero { decimales, .. }) => *decimales,
                        _ => 0,
                    };
                    Dato::Num(
                        suma(&nums)
                            .dividir(
                                &Decimal::de_entero(nums.len() as i64),
                                dec + 1,
                                Redondeo::MitadArriba,
                            )
                            .unwrap_or(Decimal::CERO),
                    )
                }
            }
            FuncionCalculo::Mediana => {
                if nums.is_empty() {
                    Dato::Vacio
                } else if nums.len() % 2 == 1 {
                    Dato::Num(nums[nums.len() / 2])
                } else {
                    let a = nums[nums.len() / 2 - 1];
                    let b = nums[nums.len() / 2];
                    let s = a.sumar(&b).unwrap_or(a);
                    Dato::Num(s.dividir_exacto(&Decimal::de_entero(2)).unwrap_or(s))
                }
            }
            FuncionCalculo::Min => nums
                .first()
                .map(|n| Dato::Num(*n))
                .or_else(temprana)
                .unwrap_or(Dato::Vacio),
            FuncionCalculo::Max => nums
                .last()
                .map(|n| Dato::Num(*n))
                .or_else(tardia)
                .unwrap_or(Dato::Vacio),
            FuncionCalculo::Rango => {
                if let (Some(a), Some(b)) = (nums.first(), nums.last()) {
                    Dato::Num(b.restar(a).unwrap_or(Decimal::CERO))
                } else {
                    match (temprana(), tardia()) {
                        (
                            Some(Dato::Fecha { inicio: t, .. }),
                            Some(Dato::Fecha { inicio: u, .. }),
                        ) => Dato::Fecha {
                            inicio: t,
                            fin: Some(u),
                        },
                        _ => Dato::Vacio,
                    }
                }
            }
            FuncionCalculo::Marcadas => num(marcadas),
            FuncionCalculo::PctMarcadas => Dato::Num(pct(marcadas, total)),
            FuncionCalculo::PctGrupoHecho => {
                let con_estado: Vec<&IdOpcion> = llenos
                    .iter()
                    .filter_map(|v| match v {
                        Valor::Opcion(id) => Some(id),
                        _ => None,
                    })
                    .collect();
                let hechas = con_estado
                    .iter()
                    .filter(|id| {
                        opcion_viva(p, id.as_str()).and_then(|o| o.grupo)
                            == Some(GrupoEstado::Hecho)
                    })
                    .count();
                Dato::Num(pct(hechas, con_estado.len()))
            }
            FuncionCalculo::MasTemprana => temprana().unwrap_or(Dato::Vacio),
            FuncionCalculo::MasTardia => tardia().unwrap_or(Dato::Vacio),
            FuncionCalculo::TamanoTotal => {
                let mut suma = 0i64;
                let mut alguno = false;
                if let Some(bytes) = self.pz.bytes_de {
                    for v in &valores {
                        if let Some(Valor::Archivos(l)) = v.as_deref() {
                            for r in l {
                                if let Some(b) = bytes(r) {
                                    suma += b;
                                    alguno = true;
                                }
                            }
                        }
                    }
                }
                if alguno {
                    Dato::Num(Decimal::de_entero(suma))
                } else {
                    Dato::Vacio
                }
            }
        };
        let texto = match (&dato, f) {
            (Dato::Num(n), FuncionCalculo::TamanoTotal) => self.tamano(n),
            _ => self.pz.fmt.calculo(f, &dato, cfg_num, &self.hoy),
        };
        ValorCalculado { dato, texto }
    }

    /// Los elementos distintos de un valor (para «Distintos»).
    fn elementos(&self, p: &Propiedad, v: &Valor) -> Vec<String> {
        match v {
            Valor::Opciones(_) | Valor::Relacion(_) => self
                .vivos(p, v)
                .into_iter()
                .map(|x| format!("e:{x}"))
                .collect(),
            Valor::Personas(l) => l.iter().map(|x| format!("e:{}", x.id)).collect(),
            Valor::Archivos(l) => l.iter().map(|x| format!("a:{x:?}")).collect(),
            Valor::Texto(t) => vec![format!(
                "t:{}",
                if p.tipo == TipoProp::Telefono {
                    normal::digitos(t)
                } else {
                    normal::texto(t)
                }
            )],
            Valor::Numero(n) => vec![format!("n:{}", n.canonico().texto_plano())],
            Valor::Fecha { inicio, fin } => {
                let (a, b) = self.reloj.intervalo(inicio, fin.as_ref());
                vec![format!("f:{a}:{b}")]
            }
            otro => vec![format!("v:{otro:?}")],
        }
    }

    /// «1,5 MB»: tamano en unidades binarias (los simbolos no se traducen).
    fn tamano(&self, bytes: &Decimal) -> String {
        const UNIDADES: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
        let mil = Decimal::de_entero(1024);
        let mut x = *bytes;
        let mut u = 0;
        while x >= mil && u < UNIDADES.len() - 1 {
            x = x.dividir(&mil, 10, Redondeo::MitadArriba).unwrap_or(x);
            u += 1;
        }
        let d = if u == 0 { 0 } else { 1 };
        format!(
            "{}{ESPACIO}{}",
            self.pz.fmt.cifras(&x, Some(d), true),
            UNIDADES[u]
        )
    }
}
