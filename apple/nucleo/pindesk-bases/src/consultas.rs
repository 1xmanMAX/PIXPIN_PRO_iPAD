//! **El motor de consultas de referencia** (`MotorDeConsultasSencillo.kt`,
//! §13.1): sencillo y sin optimizar (recorre las filas una a una), para que
//! la interfaz de colecciones (PT5, [`crate::interfaz`]) trabaje mientras
//! llega el de PT3, y como oraculo de sus pruebas.
//!
//! Sigue las reglas de §6 en lo esencial: vacios y negativas (§6.1), fechas
//! relativas (§6.2), grupos Y/O (§6.3), busqueda por palabras (§6.4, sin
//! erratas), orden estable con los vacios al final (§6.5), grupos con filas
//! en varios grupos y «Vacio» al final (§6.6) y calculos al pie (§6.7). Las
//! etiquetas y los textos de los calculos salen del [`Formateador`].
//!
//! **PT3 completo queda pendiente** (en Android aun esta en curso): el motor
//! con indices y la instantanea columnar, `docs/casos-consultas.json` y el
//! tamano total de los archivos. Cuando llegue, implementa
//! [`MotorDeConsultas`] y la interfaz lo recibe igual.
//!
//! El filtro (§6.1–6.3) es el mismo que usan los resumenes con filtro de las
//! formulas ([`filtrar_filas`], que llama `formulas::filtro`): una sola copia.

use std::cell::RefCell;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use crate::conversion::sin_acentos;
use crate::decimal::{Decimal, Redondeo};
use crate::fecha::{Dia, Instante, dias_del_mes};
use crate::formateador::Formateador;
use crate::formulas::lexico::es_cifra;
use crate::formulas::{Contexto, MotorDeFormulas, ResolverRelacion};
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::{Aviso, CodigoDeAviso, Dato, ValorCalculado};

// ─────────────────────────────── Contratos ───────────────────────────────

/// Una consulta: la vista de una base, un filtro de mas (vistas enlazadas,
/// combinado con Y) y la busqueda (§6.4, nunca guardada en la vista).
#[derive(Clone, Debug, PartialEq)]
pub struct Consulta {
    pub base: Base,
    pub vista: Vista,
    pub filtro_extra: Option<Filtro>,
    pub busqueda: Option<String>,
}

/// Un grupo del resultado. [`GrupoResultado::SIN_GRUPO`] es el unico grupo
/// de una vista sin agrupar; [`GrupoResultado::CLAVE_VACIO`], el «Vacio».
#[derive(Clone, Debug, PartialEq)]
pub struct GrupoResultado {
    pub clave: String,
    pub etiqueta: String,
    pub filas: Vec<IdFila>,
    pub subgrupos: Vec<GrupoResultado>,
    pub calculos: BTreeMap<IdProp, ValorCalculado>,
}

impl GrupoResultado {
    pub const SIN_GRUPO: &'static str = "";
    pub const CLAVE_VACIO: &'static str = "\u{0}vacio";
    pub const CLAVE_OTROS: &'static str = "\u{0}otros";
}

/// Lo que da una consulta: solo identificadores, en su orden y por grupos.
#[derive(Clone, Debug, PartialEq)]
pub struct ResultadoConsulta {
    pub total: usize,
    pub coinciden: usize,
    pub grupos: Vec<GrupoResultado>,
    pub calculos: BTreeMap<IdProp, ValorCalculado>,
    pub avisos: Vec<Aviso>,
}

impl ResultadoConsulta {
    pub fn vacio() -> ResultadoConsulta {
        ResultadoConsulta {
            total: 0,
            coinciden: 0,
            grupos: Vec::new(),
            calculos: BTreeMap::new(),
            avisos: Vec::new(),
        }
    }

    /// Todas las filas en el orden final (sin repetir las que salen en
    /// varios grupos).
    pub fn filas(&self) -> Vec<IdFila> {
        fn rec(g: &GrupoResultado, vistas: &mut Vec<IdFila>, ya: &mut BTreeSet<IdFila>) {
            for f in &g.filas {
                if ya.insert(f.clone()) {
                    vistas.push(f.clone());
                }
            }
            for s in &g.subgrupos {
                rec(s, vistas, ya);
            }
        }
        let mut vistas = Vec::new();
        let mut ya = BTreeSet::new();
        for g in &self.grupos {
            rec(g, &mut vistas, &mut ya);
        }
        vistas
    }
}

/// El motor de consultas (PT3 dara otro; la interfaz solo ve esto).
pub trait MotorDeConsultas {
    fn ejecutar(&self, c: &Consulta, datos: &InstantaneaFilas, ctx: &Contexto)
    -> ResultadoConsulta;
}

/// Lo que vale una formula en una fila (el motor no compila: lo pide).
pub trait EvaluadorDeFormulas: Send + Sync {
    fn evaluar(&self, fuente: &str, esquema: &[Propiedad], fila: &Fila, ctx: &Contexto) -> Dato;
}

/// Evaluador nulo: toda formula da vacio (`SinFormulas`).
pub struct SinFormulas;

impl EvaluadorDeFormulas for SinFormulas {
    fn evaluar(&self, _: &str, _: &[Propiedad], _: &Fila, _: &Contexto) -> Dato {
        Dato::Vacio
    }
}

struct PorBases<'a>(&'a Contexto);

impl ResolverRelacion for PorBases<'_> {
    fn esquema(&self, destino: &IdBase) -> Option<Arc<Vec<Propiedad>>> {
        (self.0.bases)(destino).map(|b| Arc::new(b.propiedades.clone()))
    }
}

impl EvaluadorDeFormulas for MotorDeFormulas {
    fn evaluar(&self, fuente: &str, esquema: &[Propiedad], fila: &Fila, ctx: &Contexto) -> Dato {
        let comp = self.compilar(fuente, esquema, &PorBases(ctx));
        MotorDeFormulas::evaluar(self, &comp, fila, ctx).dato
    }
}

// ─────────────────────────────── Fechas relativas ───────────────────────────────

/// Intervalos de las fechas relativas (§6.2), en dias locales
/// (`FechasRelativas.intervalo`). `semana_empieza`: 1 lunes … 7 domingo.
pub fn intervalo_relativo(r: RelativaFecha, n: i32, hoy: Dia, semana_empieza: u32) -> (Dia, Dia) {
    let lunes = inicio_de_semana(hoy, semana_empieza);
    let k = i64::from(n.max(1));
    let mes = |d: Dia, delta: i64| {
        let t = i64::from(d.anio) * 12 + i64::from(d.mes) - 1 + delta;
        let anio = t.div_euclid(12) as i32;
        let m = (t.rem_euclid(12) + 1) as u32;
        let ini = Dia::nuevo(anio, m, 1).unwrap_or(d);
        let fin = Dia::nuevo(anio, m, dias_del_mes(anio, m)).unwrap_or(d);
        (ini, fin)
    };
    use RelativaFecha as R;
    match r {
        R::Hoy => (hoy, hoy),
        R::Ayer => (hoy.mas_dias(-1), hoy.mas_dias(-1)),
        R::Manana => (hoy.mas_dias(1), hoy.mas_dias(1)),
        R::EstaSemana => (lunes, lunes.mas_dias(6)),
        R::SemanaPasada => (lunes.mas_dias(-7), lunes.mas_dias(-1)),
        R::SemanaQueViene => (lunes.mas_dias(7), lunes.mas_dias(13)),
        R::EsteMes => mes(hoy, 0),
        R::MesPasado => mes(hoy, -1),
        R::MesQueViene => mes(hoy, 1),
        R::EsteAnio => (
            Dia::nuevo(hoy.anio, 1, 1).unwrap_or(hoy),
            Dia::nuevo(hoy.anio, 12, 31).unwrap_or(hoy),
        ),
        R::ProximosNDias => (hoy, hoy.mas_dias(k - 1)),
        R::UltimosNDias => (hoy.mas_dias(-(k - 1)), hoy),
        R::ProximasNSemanas => (lunes, lunes.mas_dias(7 * k - 1)),
        R::UltimasNSemanas => (lunes.mas_dias(-7 * (k - 1)), lunes.mas_dias(6)),
    }
}

/// El primer dia de la semana de `d` (`previousOrSame(semanaEmpieza)`).
pub fn inicio_de_semana(d: Dia, semana_empieza: u32) -> Dia {
    let atras = (i64::from(d.dia_de_la_semana()) - i64::from(semana_empieza)).rem_euclid(7);
    d.mas_dias(-atras)
}

/// Semana ISO (la primera de enero puede ser la 53 del anio anterior, §12.2).
pub fn semana_iso(d: Dia) -> u32 {
    // El jueves de su semana decide el anio.
    let jueves = d.mas_dias(4 - i64::from(d.dia_de_la_semana()));
    let primero = Dia::nuevo(jueves.anio, 1, 1).unwrap_or(jueves);
    (primero.dias_hasta(&jueves) / 7 + 1) as u32
}

/// Dias de `a` a `b` (`ChronoUnit.DAYS.between`).
pub fn dias(a: Dia, b: Dia) -> i64 {
    a.dias_hasta(&b)
}

// ─────────────────────────────── Orden natural ───────────────────────────────

fn comparar_utf16(a: &str, b: &str) -> Ordering {
    a.encode_utf16().cmp(b.encode_utf16())
}

/// Orden natural sin tildes ni mayusculas: «A-9» < «A-10».
pub fn natural(a: &str, b: &str) -> Ordering {
    let x: Vec<char> = sin_acentos(a).chars().collect();
    let y: Vec<char> = sin_acentos(b).chars().collect();
    let (mut i, mut j) = (0, 0);
    while i < x.len() && j < y.len() {
        let (ci, cj) = (x[i], y[j]);
        if ci.is_ascii_digit() && cj.is_ascii_digit() {
            let mut fi = i;
            while fi < x.len() && x[fi].is_ascii_digit() {
                fi += 1;
            }
            let mut fj = j;
            while fj < y.len() && y[fj].is_ascii_digit() {
                fj += 1;
            }
            let da: String = x[i..fi].iter().collect();
            let db: String = y[j..fj].iter().collect();
            let (da, db) = (da.trim_start_matches('0'), db.trim_start_matches('0'));
            let k = da.len().cmp(&db.len()).then_with(|| da.cmp(db));
            if k != Ordering::Equal {
                return k;
            }
            i = fi;
            j = fj;
        } else {
            if ci != cj {
                return comparar_utf16(&ci.to_string(), &cj.to_string());
            }
            i += 1;
            j += 1;
        }
    }
    let k = (x.len() - i).cmp(&(y.len() - j));
    if k != Ordering::Equal {
        k
    } else {
        comparar_utf16(a, b)
    }
}

// ─────────────────────────────── El motor ───────────────────────────────

/// El motor sencillo. `formulas`: con que se evaluan las formulas (de serie,
/// [`SinFormulas`]; la interfaz le da el [`MotorDeFormulas`]).
pub struct MotorDeConsultasSencillo {
    pub formateador: Formateador,
    pub formulas: Arc<dyn EvaluadorDeFormulas>,
}

impl Default for MotorDeConsultasSencillo {
    fn default() -> Self {
        MotorDeConsultasSencillo {
            formateador: Formateador::default(),
            formulas: Arc::new(SinFormulas),
        }
    }
}

impl MotorDeConsultasSencillo {
    pub const LIMITE_GRUPOS: usize = 200;

    pub fn new(formateador: Formateador) -> Self {
        MotorDeConsultasSencillo {
            formateador,
            formulas: Arc::new(SinFormulas),
        }
    }

    pub fn con_formulas(mut self, f: Arc<dyn EvaluadorDeFormulas>) -> Self {
        self.formulas = f;
        self
    }
}

impl MotorDeConsultas for MotorDeConsultasSencillo {
    fn ejecutar(
        &self,
        c: &Consulta,
        datos: &InstantaneaFilas,
        ctx: &Contexto,
    ) -> ResultadoConsulta {
        let e = Ejecucion {
            formulas: self.formulas.as_ref(),
            ctx,
            avisos: RefCell::new(Vec::new()),
        };
        Consultar {
            e: &e,
            c,
            fmt: &self.formateador,
        }
        .ejecutar(datos)
    }
}

/// Las filas de `filas` que cumplen `filtro` en la base `base` (lo que
/// piden los resumenes con filtro de las formulas).
pub fn filtrar_filas<'f>(
    formulas: &dyn EvaluadorDeFormulas,
    filtro: &Filtro,
    base: &Base,
    filas: Vec<&'f Fila>,
    ctx: &Contexto,
) -> Vec<&'f Fila> {
    let e = Ejecucion {
        formulas,
        ctx,
        avisos: RefCell::new(Vec::new()),
    };
    filas
        .into_iter()
        .filter(|f| e.cumple(filtro, f, base))
        .collect()
}

fn opcion_viva<'p>(p: &'p Propiedad, id: &IdOpcion) -> Option<&'p Opcion> {
    p.opciones()
        .and_then(|o| o.opcion(id))
        .filter(|o| o.borrada.is_none())
}

fn en_blanco(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

fn aviso(codigo: CodigoDeAviso, prop: Option<IdProp>, n: i32) -> Aviso {
    Aviso {
        codigo,
        prop,
        filas: BTreeSet::new(),
        n,
    }
}

/// Lo que vale una fila y si cumple un filtro: lo comun a consultas y
/// resumenes.
struct Ejecucion<'a> {
    formulas: &'a dyn EvaluadorDeFormulas,
    ctx: &'a Contexto,
    avisos: RefCell<Vec<Aviso>>,
}

impl Ejecucion<'_> {
    fn hoy(&self) -> Dia {
        self.ctx.ahora.fecha
    }

    fn avisar(&self, a: Aviso) {
        let mut l = self.avisos.borrow_mut();
        if !l.contains(&a) {
            l.push(a);
        }
    }

    /// Lo que vale una propiedad en una fila, ya resuelto (los calculados
    /// tambien). Nada = vacio.
    fn valor(&self, f: &Fila, p: &Propiedad, b: &Base) -> Option<Valor> {
        let persona = |id: &Option<String>| {
            id.as_ref().map(|i| {
                let nombre = i.split_once(':').map_or(i.as_str(), |(_, r)| r);
                Valor::Personas(vec![RefPersona::nueva(i, nombre)])
            })
        };
        match p.tipo {
            TipoProp::Creado => Some(self.fecha_de_ms(f.meta.creado)),
            TipoProp::Editado => Some(self.fecha_de_ms(f.meta.editado)),
            TipoProp::CreadoPor => persona(&f.meta.creado_por),
            TipoProp::EditadoPor => persona(&f.meta.editado_por),
            TipoProp::Formula => {
                let fuente = match &p.config {
                    ConfigProp::Formula { fuente } => fuente.as_str(),
                    _ => "",
                };
                match self.formulas.evaluar(fuente, &b.propiedades, f, self.ctx) {
                    Dato::Num(n) => Some(Valor::Numero(n)),
                    Dato::Txt(t) => (!t.is_empty()).then_some(Valor::Texto(t)),
                    Dato::Logico(v) => Some(Valor::Casilla(v)),
                    Dato::Fecha { inicio, fin } => Some(Valor::Fecha { inicio, fin }),
                    _ => None,
                }
            }
            TipoProp::Resumen => None,
            _ => f.valores.get(&p.id).cloned(),
        }
    }

    fn fecha_de_ms(&self, ms: i64) -> Valor {
        let z = self.ctx.ahora.zona();
        let (d, h) = z.local(ms.div_euclid(1000));
        Valor::fecha(Instante::con_hora(d, h, Some(&z.id)))
    }

    fn es_vacio(p: &Propiedad, v: Option<&Valor>) -> bool {
        match v {
            None => true,
            Some(Valor::Texto(t)) => en_blanco(t),
            Some(Valor::Opcion(id)) => opcion_viva(p, id).is_none(),
            Some(Valor::Opciones(ids)) => !ids.iter().any(|id| opcion_viva(p, id).is_some()),
            Some(Valor::Personas(v)) => v.is_empty(),
            Some(Valor::Archivos(v)) => v.is_empty(),
            Some(Valor::Relacion(v)) => v.is_empty(),
            Some(Valor::Casilla(b)) => !b,
            _ => false,
        }
    }

    // ───────────── Filtro (§6.1–6.3) ─────────────

    fn cumple(&self, f: &Filtro, fila: &Fila, b: &Base) -> bool {
        match f {
            Filtro::Grupo { todas, hijos } => {
                if hijos.is_empty() {
                    true
                } else if *todas {
                    hijos.iter().all(|h| self.cumple(h, fila, b))
                } else {
                    hijos.iter().any(|h| self.cumple(h, fila, b))
                }
            }
            Filtro::Condicion { ruta, op, valor } => {
                self.condicion(ruta, *op, valor.as_ref(), fila, b)
            }
        }
    }

    fn sin_propiedad(&self, p: &IdProp) -> bool {
        self.avisar(aviso(CodigoDeAviso::FiltroSinPropiedad, Some(p.clone()), 0));
        true // se ignora (§12.2)
    }

    fn condicion(
        &self,
        ruta: &RutaProp,
        op: Operador,
        valor: Option<&Operando>,
        fila: &Fila,
        b: &Base,
    ) -> bool {
        if let Some(atraves) = &ruta.atraves {
            let Some(rel) = b
                .propiedad(atraves)
                .filter(|p| p.borrada.is_none() && p.tipo == TipoProp::Relacion)
            else {
                return self.sin_propiedad(atraves);
            };
            let ConfigProp::Relacion { destino, .. } = &rel.config else {
                return self.sin_propiedad(atraves);
            };
            let Some(base_destino) = (self.ctx.bases)(destino) else {
                return false;
            };
            let Some(filas) = (self.ctx.otras)(destino) else {
                return false;
            };
            let directa = RutaProp::de(ruta.prop.clone());
            return match fila.valores.get(&rel.id) {
                Some(Valor::Relacion(ids)) => ids.iter().any(|id| {
                    filas
                        .fila(id)
                        .is_some_and(|f| self.condicion(&directa, op, valor, f, &base_destino))
                }),
                _ => false,
            };
        }
        let Some(p) = b.propiedad(&ruta.prop).filter(|p| p.borrada.is_none()) else {
            return self.sin_propiedad(&ruta.prop);
        };
        let v = self.valor(fila, p, b);
        let vacio = Self::es_vacio(p, v.as_ref());
        match op {
            Operador::Vacio => return vacio,
            Operador::NoVacio => return !vacio,
            Operador::Marcada => return matches!(v, Some(Valor::Casilla(true))),
            Operador::NoMarcada => return !matches!(v, Some(Valor::Casilla(true))),
            _ => {}
        }
        if vacio {
            return op.es_negativo();
        }
        match &v {
            Some(Valor::Texto(t)) => texto(p, t, op, valor),
            Some(Valor::Numero(n)) => numero(n, op, valor),
            Some(Valor::Ident(n)) => numero(&Decimal::de_entero(*n), op, valor),
            Some(Valor::Opcion(id)) => opcion(p, id, op, valor),
            Some(Valor::Opciones(ids)) => multi(ids, op, valor),
            Some(Valor::Fecha { inicio, fin }) => self.fecha(inicio, fin.as_ref(), op, valor),
            Some(Valor::Personas(v)) => {
                let ids: BTreeSet<&str> = v.iter().map(|x| x.id.as_str()).collect();
                self.personas(&ids, op, valor)
            }
            Some(Valor::Relacion(ids)) => self.relacion(ids, op, valor),
            Some(Valor::Archivos(v)) => op == Operador::Contiene && archivos(v, valor),
            Some(Valor::Casilla(_)) | None => false,
        }
    }

    fn personas(&self, ids: &BTreeSet<&str>, op: Operador, o: Option<&Operando>) -> bool {
        let q: BTreeSet<&str> = match o {
            Some(Operando::Lit(Valor::Personas(v))) => v.iter().map(|x| x.id.as_str()).collect(),
            Some(Operando::Lista(l)) => l
                .iter()
                .flat_map(|v| match v {
                    Valor::Personas(p) => p.iter().map(|x| x.id.as_str()).collect::<Vec<_>>(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => BTreeSet::new(),
        };
        match op {
            Operador::Contiene | Operador::Es => ids.iter().any(|i| q.contains(i)),
            Operador::NoContiene | Operador::NoEs => !ids.iter().any(|i| q.contains(i)),
            Operador::SoyYo => ids.iter().any(|i| self.ctx.yo.contains(*i)),
            _ => false,
        }
    }

    fn relacion(&self, ids: &BTreeSet<IdFila>, op: Operador, o: Option<&Operando>) -> bool {
        let q: BTreeSet<IdFila> = match o {
            Some(Operando::EstaFila) => self.ctx.esta_fila.iter().cloned().collect(),
            Some(Operando::Lit(Valor::Relacion(f))) => f.clone(),
            Some(Operando::Lista(l)) => l
                .iter()
                .flat_map(|v| match v {
                    Valor::Relacion(f) => f.iter().cloned().collect::<Vec<_>>(),
                    _ => Vec::new(),
                })
                .collect(),
            _ => BTreeSet::new(),
        };
        match op {
            Operador::Contiene | Operador::Es => ids.iter().any(|i| q.contains(i)),
            Operador::NoContiene | Operador::NoEs => !ids.iter().any(|i| q.contains(i)),
            _ => false,
        }
    }

    /// Intervalo de dias locales [desde, hasta] de un operando de fecha.
    fn intervalo(&self, o: Option<&Operando>) -> Option<(Dia, Dia)> {
        match o {
            Some(Operando::Lit(Valor::Fecha { inicio, fin })) => {
                Some((inicio.fecha, fin.as_ref().unwrap_or(inicio).fecha))
            }
            Some(Operando::Rango(a, b)) => {
                let a = match a {
                    Valor::Fecha { inicio, .. } => inicio.fecha,
                    _ => return None,
                };
                let b = match b {
                    Valor::Fecha { inicio, fin } => fin.as_ref().unwrap_or(inicio).fecha,
                    _ => return None,
                };
                Some((a.min(b), a.max(b)))
            }
            Some(Operando::FechaRel(r, n)) => Some(intervalo_relativo(
                *r,
                *n,
                self.hoy(),
                self.ctx.semana_empieza,
            )),
            _ => None,
        }
    }

    fn fecha(
        &self,
        inicio: &Instante,
        fin: Option<&Instante>,
        op: Operador,
        o: Option<&Operando>,
    ) -> bool {
        let ini = inicio.fecha;
        let fin = fin.unwrap_or(inicio).fecha;
        let Some((d, h)) = self.intervalo(o) else {
            return op.es_negativo();
        };
        match op {
            Operador::Es | Operador::Entre | Operador::Relativa => fin >= d && ini <= h,
            Operador::NoEs => fin < d || ini > h,
            Operador::Antes => fin < d,
            Operador::Despues => ini > h,
            Operador::EnOAntes => fin <= h,
            Operador::EnODespues => ini >= d,
            _ => false,
        }
    }
}

fn texto_de(o: Option<&Operando>) -> Option<&str> {
    match o {
        Some(Operando::Texto(t)) => Some(t),
        Some(Operando::Lit(Valor::Texto(t))) => Some(t),
        _ => None,
    }
}

fn cifras(s: &str) -> String {
    s.chars()
        .filter(|c| c.len_utf16() == 1 && es_cifra(*c as u16))
        .collect()
}

fn texto(p: &Propiedad, v: &str, op: Operador, o: Option<&Operando>) -> bool {
    let Some(q) = texto_de(o) else {
        return op.es_negativo();
    };
    let (a, b) = if p.tipo == TipoProp::Telefono {
        (cifras(v), cifras(q))
    } else {
        (sin_acentos(v.trim()), sin_acentos(q.trim()))
    };
    match op {
        Operador::Es => a == b,
        Operador::NoEs => a != b,
        Operador::Contiene => a.contains(&b),
        Operador::NoContiene => !a.contains(&b),
        Operador::Empieza => a.starts_with(&b),
        Operador::Termina => a.ends_with(&b),
        _ => false,
    }
}

fn numero_de(v: &Valor) -> Option<Decimal> {
    match v {
        Valor::Numero(n) => Some(*n),
        Valor::Ident(n) => Some(Decimal::de_entero(*n)),
        _ => None,
    }
}

fn numero(n: &Decimal, op: Operador, o: Option<&Operando>) -> bool {
    if op == Operador::Entre {
        let Some(Operando::Rango(d, h)) = o else {
            return false;
        };
        let (Some(d), Some(h)) = (numero_de(d), numero_de(h)) else {
            return false;
        };
        return *n >= d.min(h) && *n <= h.max(d);
    }
    let x = match o {
        Some(Operando::Lit(v)) => numero_de(v),
        _ => None,
    };
    let Some(x) = x else {
        return op.es_negativo();
    };
    let k = n.cmp(&x);
    use std::cmp::Ordering::*;
    match op {
        Operador::Igual | Operador::Es => k == Equal,
        Operador::Distinto | Operador::NoEs => k != Equal,
        Operador::Mayor => k == Greater,
        Operador::MayorIgual => k != Less,
        Operador::Menor => k == Less,
        Operador::MenorIgual => k != Greater,
        _ => false,
    }
}

fn opciones(o: Option<&Operando>) -> BTreeSet<IdOpcion> {
    let de = |v: &Valor| match v {
        Valor::Opcion(id) => vec![id.clone()],
        Valor::Opciones(ids) => ids.iter().cloned().collect(),
        _ => Vec::new(),
    };
    match o {
        Some(Operando::Lit(v)) => de(v).into_iter().collect(),
        Some(Operando::Lista(l)) => l.iter().flat_map(de).collect(),
        _ => BTreeSet::new(),
    }
}

fn opcion(p: &Propiedad, id: &IdOpcion, op: Operador, o: Option<&Operando>) -> bool {
    match op {
        Operador::Es | Operador::AlgunaDe => opciones(o).contains(id),
        Operador::NoEs | Operador::NingunaDe => !opciones(o).contains(id),
        Operador::GrupoEs => {
            let g = match o {
                Some(Operando::Grupo(g)) => Some(*g),
                _ => None,
            };
            opcion_viva(p, id).and_then(|x| x.grupo) == g
        }
        _ => false,
    }
}

fn multi(ids: &BTreeSet<IdOpcion>, op: Operador, o: Option<&Operando>) -> bool {
    let q = opciones(o);
    match op {
        Operador::Contiene | Operador::AlgunaDe | Operador::Es => ids.iter().any(|i| q.contains(i)),
        Operador::NoContiene | Operador::NingunaDe | Operador::NoEs => {
            !ids.iter().any(|i| q.contains(i))
        }
        Operador::TodasDe => q.is_subset(ids),
        _ => false,
    }
}

fn archivos(v: &[RefArchivo], o: Option<&Operando>) -> bool {
    let Some(tipo) = texto_de(o).map(str::to_lowercase) else {
        return !v.is_empty();
    };
    v.iter().any(|r| match r {
        RefArchivo::Enlace(url) => {
            let u = url.to_lowercase();
            u.rsplit_once('.').map_or(u.as_str(), |(_, e)| e) == tipo
        }
        _ => false,
    })
}

// ─────────────────────────────── La consulta entera ───────────────────────────────

/// La posicion de un grupo, para ordenarlos (`Comparable<*>` en Android:
/// solo se comparan dos del mismo tipo; si no, por la etiqueta).
#[derive(Clone, Debug, PartialEq)]
enum Pos {
    Ent(i64),
    Dia(Dia),
    Num(Decimal),
    Txt(String),
}

fn comparar_pos(a: &Pos, b: &Pos) -> Option<Ordering> {
    match (a, b) {
        (Pos::Ent(x), Pos::Ent(y)) => Some(x.cmp(y)),
        (Pos::Dia(x), Pos::Dia(y)) => Some(x.cmp(y)),
        (Pos::Num(x), Pos::Num(y)) => Some(x.cmp(y)),
        (Pos::Txt(x), Pos::Txt(y)) => Some(comparar_utf16(x, y)),
        _ => None,
    }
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

struct Consultar<'a> {
    e: &'a Ejecucion<'a>,
    c: &'a Consulta,
    fmt: &'a Formateador,
}

impl Consultar<'_> {
    fn base(&self) -> &Base {
        &self.c.base
    }

    fn vista(&self) -> &Vista {
        &self.c.vista
    }

    fn valor(&self, f: &Fila, p: &Propiedad) -> Option<Valor> {
        self.e.valor(f, p, self.base())
    }

    fn ejecutar(&self, datos: &InstantaneaFilas) -> ResultadoConsulta {
        let vista = self.vista();
        let filtro = match (&vista.filtro, &self.c.filtro_extra) {
            (Some(a), Some(b)) => Some(Filtro::Grupo {
                todas: true,
                hijos: vec![a.clone(), b.clone()],
            }),
            (None, Some(b)) => Some(b.clone()),
            (a, None) => a.clone(),
        };
        if Filtro::profundidad(filtro.as_ref()) > Filtro::PROFUNDIDAD_MAXIMA {
            self.e
                .avisar(aviso(CodigoDeAviso::FiltroDemasiadoProfundo, None, 0));
        }
        if Filtro::condiciones(filtro.as_ref()) > Filtro::CONDICIONES_MAXIMAS {
            self.e
                .avisar(aviso(CodigoDeAviso::DemasiadasCondiciones, None, 0));
        }
        let palabras: Vec<String> = self
            .c
            .busqueda
            .as_deref()
            .map(|b| {
                sin_acentos(b)
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| w.encode_utf16().count() >= 2)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let base = self.base();
        let coinciden: Vec<&Fila> = datos
            .filas()
            .iter()
            .filter(|f| {
                filtro.as_ref().is_none_or(|x| self.e.cumple(x, f, base))
                    && (palabras.is_empty() || self.busca(f, &palabras))
            })
            .collect();
        let mut ordenadas = coinciden.clone();
        self.ordenar(&mut ordenadas);
        let grupos = self.agrupar(
            &ordenadas,
            vista.agrupar.as_ref(),
            vista.subagrupar.as_ref(),
        );
        let calculos = self.calculos(&ordenadas);
        ResultadoConsulta {
            total: datos.tamano(),
            coinciden: coinciden.len(),
            grupos,
            calculos,
            avisos: self.e.avisos.borrow().clone(),
        }
    }

    // ───────────── Busqueda (§6.4) ─────────────

    fn busca(&self, f: &Fila, palabras: &[String]) -> bool {
        let mut sb = String::new();
        for p in self.base().vivas() {
            match f.valores.get(&p.id) {
                Some(Valor::Texto(t)) => {
                    sb.push_str(t);
                    sb.push(' ');
                }
                Some(Valor::Opcion(id)) => {
                    if let Some(o) = opcion_viva(p, id) {
                        sb.push_str(&o.nombre);
                        sb.push(' ');
                    }
                }
                Some(Valor::Opciones(ids)) => {
                    for id in ids {
                        if let Some(o) = opcion_viva(p, id) {
                            sb.push_str(&o.nombre);
                            sb.push(' ');
                        }
                    }
                }
                Some(Valor::Personas(v)) => {
                    for x in v {
                        sb.push_str(&x.nombre);
                        sb.push(' ');
                    }
                }
                _ => {}
            }
        }
        for b in &f.cuerpo {
            if let ClaseBloque::Texto { md, .. } = &b.clase {
                sb.push_str(md);
                sb.push(' ');
            }
        }
        let t = sin_acentos(&sb);
        palabras.iter().all(|w| t.contains(w.as_str()))
    }

    // ───────────── Orden (§6.5) ─────────────

    fn ordenar(&self, filas: &mut [&Fila]) {
        let base = self.base();
        let criterios: Vec<(&Propiedad, bool)> = self
            .vista()
            .ordenes
            .iter()
            .take(5)
            .filter_map(|cr| {
                base.propiedad(&cr.ruta.prop)
                    .filter(|p| p.borrada.is_none())
                    .map(|p| (p, cr.asc))
            })
            .collect();
        // Los valores de cada fila, una sola vez (las formulas cuestan).
        let mut cache: HashMap<(IdFila, usize), Option<Valor>> = HashMap::new();
        for f in filas.iter() {
            for (i, (p, _)) in criterios.iter().enumerate() {
                cache.insert((f.id.clone(), i), self.valor(f, p));
            }
        }
        let manual = &self.vista().manual;
        filas.sort_by(|a, b| {
            for (i, (p, asc)) in criterios.iter().enumerate() {
                let va = cache.get(&(a.id.clone(), i)).cloned().flatten();
                let vb = cache.get(&(b.id.clone(), i)).cloned().flatten();
                let k = self.comparar_valores(p, va.as_ref(), vb.as_ref(), *asc);
                if k != Ordering::Equal {
                    return k;
                }
            }
            match (manual.get(&a.id), manual.get(&b.id)) {
                (Some(ma), Some(mb)) if ma != mb => return ma.cmp(mb),
                (Some(_), None) => return Ordering::Less,
                (None, Some(_)) => return Ordering::Greater,
                _ => {}
            }
            Fila::por_antiguedad(a, b)
        });
    }

    /// Vacios siempre al final, tambien en descendente. La casilla se ordena
    /// como si/no (no como vacia).
    fn comparar_valores(
        &self,
        p: &Propiedad,
        a: Option<&Valor>,
        b: Option<&Valor>,
        asc: bool,
    ) -> Ordering {
        let va = p.tipo != TipoProp::Casilla && Ejecucion::es_vacio(p, a);
        let vb = p.tipo != TipoProp::Casilla && Ejecucion::es_vacio(p, b);
        match (va, vb) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Greater,
            (false, true) => return Ordering::Less,
            _ => {}
        }
        let k = comparar_llenos(p, a, b);
        if asc { k } else { k.reverse() }
    }

    // ───────────── Grupos (§6.6) ─────────────

    fn claves(&self, f: &Fila, a: &Agrupacion, p: &Propiedad) -> Vec<Clave> {
        let v = self.valor(f, p);
        if p.tipo != TipoProp::Casilla && Ejecucion::es_vacio(p, v.as_ref()) {
            return Vec::new();
        }
        let fmt = self.fmt;
        match a.por {
            PorGrupo::GrupoEstado => match &v {
                Some(Valor::Opcion(id)) => opcion_viva(p, id)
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
            PorGrupo::Dia | PorGrupo::Semana | PorGrupo::Mes | PorGrupo::Anio => match &v {
                Some(Valor::Fecha { inicio, .. }) => vec![self.periodo(inicio.fecha, a.por)],
                _ => Vec::new(),
            },
            PorGrupo::Rango => {
                let Some(n) = v.as_ref().and_then(numero_de) else {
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
            PorGrupo::Valor => match &v {
                Some(Valor::Opcion(id)) => opcion_viva(p, id)
                    .map(|o| {
                        vec![clave(
                            o.id.as_str(),
                            o.nombre.clone(),
                            Pos::Ent(posicion_de_grupo(p, o)),
                        )]
                    })
                    .unwrap_or_default(),
                Some(Valor::Opciones(ids)) => ids
                    .iter()
                    .filter_map(|id| opcion_viva(p, id))
                    .map(|o| {
                        clave(
                            o.id.as_str(),
                            o.nombre.clone(),
                            Pos::Ent(posicion(p, &o.id)),
                        )
                    })
                    .collect(),
                Some(Valor::Personas(l)) => l
                    .iter()
                    .map(|x| {
                        clave(
                            x.id.clone(),
                            x.nombre.clone(),
                            Pos::Txt(sin_acentos(&x.nombre)),
                        )
                    })
                    .collect(),
                Some(Valor::Relacion(l)) => l
                    .iter()
                    .map(|x| clave(x.as_str(), x.as_str(), Pos::Txt(x.0.clone())))
                    .collect(),
                Some(Valor::Casilla(b)) => vec![clave(
                    if *b { "si" } else { "no" },
                    fmt.si_no(*b),
                    Pos::Ent(if *b { 0 } else { 1 }),
                )],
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
                Some(Valor::Fecha { inicio, .. }) => {
                    vec![self.periodo(inicio.fecha, PorGrupo::Dia)]
                }
                Some(Valor::Texto(t)) => {
                    let t = t.trim();
                    vec![clave(sin_acentos(t), t, Pos::Txt(sin_acentos(t)))]
                }
                Some(Valor::Archivos(_)) => Vec::new(),
            },
        }
    }

    fn periodo(&self, d: Dia, por: PorGrupo) -> Clave {
        let fmt = self.fmt;
        match por {
            PorGrupo::Semana => {
                let lunes = inicio_de_semana(d, self.e.ctx.semana_empieza);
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
                fmt.dia(&d, FormatoFecha::Corta, &self.e.hoy()),
                Pos::Dia(d),
            ),
        }
    }

    fn agrupar(
        &self,
        filas: &[&Fila],
        a: Option<&Agrupacion>,
        sub: Option<&Agrupacion>,
    ) -> Vec<GrupoResultado> {
        let base = self.base();
        let p = a.and_then(|a| base.propiedad(&a.ruta.prop).filter(|p| p.borrada.is_none()));
        let (Some(a), Some(p)) = (a, p) else {
            return vec![GrupoResultado {
                clave: GrupoResultado::SIN_GRUPO.into(),
                etiqueta: String::new(),
                filas: filas.iter().map(|f| f.id.clone()).collect(),
                subgrupos: Vec::new(),
                calculos: self.calculos(filas),
            }];
        };
        let fmt = self.fmt;
        // En orden de llegada, como un `LinkedHashMap`.
        let mut por_clave: Vec<(Clave, Vec<&Fila>)> = Vec::new();
        let mut indice: HashMap<String, usize> = HashMap::new();
        let mut vacias: Vec<&Fila> = Vec::new();
        let mut en_varios = false;
        for f in filas {
            let mut ks = self.claves(f, a, p);
            let mut vistas = BTreeSet::new();
            ks.retain(|k| vistas.insert(k.clave.clone()));
            if ks.is_empty() {
                vacias.push(f);
            }
            if ks.len() > 1 {
                en_varios = true;
            }
            for k in ks {
                let i = *indice.entry(k.clave.clone()).or_insert_with(|| {
                    por_clave.push((k.clone(), Vec::new()));
                    por_clave.len() - 1
                });
                por_clave[i].1.push(f);
            }
        }
        if en_varios {
            self.e.avisar(aviso(
                CodigoDeAviso::FilasEnVariosGrupos,
                Some(p.id.clone()),
                0,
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
        if !a.ocultar_vacios && a.por == PorGrupo::Valor && p.tipo.usa_opciones() {
            if let Some(o) = p.opciones() {
                for o in o.vivas() {
                    anadir(clave(
                        o.id.as_str(),
                        o.nombre.clone(),
                        Pos::Ent(posicion_de_grupo(p, o)),
                    ));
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
                        (Some(px), Some(py)) => comparar_pos(px, py),
                        _ => None,
                    };
                    por_pos.unwrap_or_else(|| natural(&x.etiqueta, &y.etiqueta))
                }
            }
        });
        if a.ocultar_vacios {
            por_clave.retain(|(_, fs)| !fs.is_empty());
        }
        let limite = MotorDeConsultasSencillo::LIMITE_GRUPOS;
        let mut grupos: Vec<GrupoResultado> = por_clave
            .iter()
            .map(|(k, fs)| self.grupo(&k.clave, &k.etiqueta, fs, sub))
            .collect();
        if grupos.len() > limite {
            let mut ya = BTreeSet::new();
            let mut resto: Vec<&Fila> = por_clave[limite - 1..]
                .iter()
                .flat_map(|(_, fs)| fs.iter().copied())
                .filter(|f| ya.insert(f.id.clone()))
                .collect();
            self.ordenar(&mut resto);
            self.e.avisar(aviso(
                CodigoDeAviso::GruposRecortados,
                Some(p.id.clone()),
                (grupos.len() - limite + 1) as i32,
            ));
            grupos.truncate(limite - 1);
            grupos.push(self.grupo(
                GrupoResultado::CLAVE_OTROS,
                &fmt.otros(por_clave.len() - limite + 1),
                &resto,
                sub,
            ));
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
        filas: &[&Fila],
        sub: Option<&Agrupacion>,
    ) -> GrupoResultado {
        GrupoResultado {
            clave: clave.into(),
            etiqueta: etiqueta.into(),
            filas: filas.iter().map(|f| f.id.clone()).collect(),
            subgrupos: if sub.is_some() {
                self.agrupar(filas, sub, None)
            } else {
                Vec::new()
            },
            calculos: self.calculos(filas),
        }
    }

    // ───────────── Calculos (§6.7) ─────────────

    fn calculos(&self, filas: &[&Fila]) -> BTreeMap<IdProp, ValorCalculado> {
        let mut r = BTreeMap::new();
        for (pid, f) in &self.vista().calculos {
            if *f == FuncionCalculo::Ninguno {
                continue;
            }
            let Some(p) = self.base().propiedad(pid).filter(|p| p.borrada.is_none()) else {
                continue;
            };
            r.insert(pid.clone(), self.calcular(*f, p, filas));
        }
        r
    }

    fn calcular(&self, f: FuncionCalculo, p: &Propiedad, filas: &[&Fila]) -> ValorCalculado {
        let valores: Vec<Option<Valor>> = filas.iter().map(|x| self.valor(x, p)).collect();
        let llenos: Vec<&Valor> = valores
            .iter()
            .filter(|v| !Ejecucion::es_vacio(p, v.as_ref()))
            .filter_map(Option::as_ref)
            .collect();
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
        let mut nums: Vec<Decimal> = llenos.iter().filter_map(|v| numero_de(v)).collect();
        nums.sort();
        let fechas: Vec<(&Instante, &Instante)> = llenos
            .iter()
            .filter_map(|v| match v {
                Valor::Fecha { inicio, fin } => Some((inicio, fin.as_ref().unwrap_or(inicio))),
                _ => None,
            })
            .collect();
        let cfg_num = matches!(p.config, ConfigProp::Numero { .. }).then_some(&p.config);
        let suma = |l: &[Decimal]| l.iter().fold(Decimal::CERO, |a, b| a.sumar(b).unwrap_or(a));
        let temprana = || {
            fechas
                .iter()
                .min_by(|a, b| a.0.cmp(b.0))
                .map(|(i, _)| Dato::Fecha {
                    inicio: (*i).clone(),
                    fin: None,
                })
        };
        let tardia = || {
            fechas
                .iter()
                .reduce(|m, x| if x.1 > m.1 { x } else { m })
                .map(|(_, f)| Dato::Fecha {
                    inicio: (*f).clone(),
                    fin: None,
                })
        };
        let marcadas = valores
            .iter()
            .filter(|v| matches!(v, Some(Valor::Casilla(true))))
            .count();
        let dato = match f {
            FuncionCalculo::Ninguno => Dato::Vacio,
            FuncionCalculo::Contar => num(filas.len()),
            FuncionCalculo::ContarValores => num(llenos.len()),
            FuncionCalculo::ContarVacias => num(filas.len() - llenos.len()),
            FuncionCalculo::PctVacias => Dato::Num(pct(filas.len() - llenos.len(), filas.len())),
            FuncionCalculo::PctNoVacias => Dato::Num(pct(llenos.len(), filas.len())),
            FuncionCalculo::Distintos => {
                let s: BTreeSet<String> = llenos.iter().flat_map(|v| elementos(v)).collect();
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
                } else if !fechas.is_empty() {
                    let ini = fechas.iter().map(|x| x.0).min().cloned();
                    let fin = fechas.iter().map(|x| x.1).max().cloned();
                    match (ini, fin) {
                        (Some(i), Some(f)) => Dato::Fecha {
                            inicio: i,
                            fin: Some(f),
                        },
                        _ => Dato::Vacio,
                    }
                } else {
                    Dato::Vacio
                }
            }
            FuncionCalculo::Marcadas => num(marcadas),
            FuncionCalculo::PctMarcadas => Dato::Num(pct(marcadas, filas.len())),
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
                        opcion_viva(p, id).and_then(|o| o.grupo) == Some(GrupoEstado::Hecho)
                    })
                    .count();
                Dato::Num(pct(hechas, con_estado.len()))
            }
            FuncionCalculo::MasTemprana => temprana().unwrap_or(Dato::Vacio),
            FuncionCalculo::MasTardia => tardia().unwrap_or(Dato::Vacio),
            // Necesita los bytes de los mensajes: lo da el motor de PT3.
            FuncionCalculo::TamanoTotal => Dato::Vacio,
        };
        let texto = self.fmt.calculo(f, &dato, cfg_num, &self.e.hoy());
        ValorCalculado { dato, texto }
    }
}

fn nombre_de_grupo(g: GrupoEstado) -> &'static str {
    match g {
        GrupoEstado::PorHacer => "POR_HACER",
        GrupoEstado::EnCurso => "EN_CURSO",
        GrupoEstado::Hecho => "HECHO",
    }
}

fn posicion(p: &Propiedad, id: &IdOpcion) -> i64 {
    p.opciones()
        .and_then(|o| o.vivas().iter().position(|x| &x.id == id))
        .map_or(-1, |i| i as i64)
}

/// Orden de un grupo de opcion: en ESTADO, primero el grupo (POR_HACER <
/// EN_CURSO < HECHO) y luego la opcion.
fn posicion_de_grupo(p: &Propiedad, o: &Opcion) -> i64 {
    let grupo = if p.tipo == TipoProp::Estado {
        o.grupo
            .map_or(GrupoEstado::TODOS.len() as i64, |g| g as i64)
            * 100_000
    } else {
        0
    };
    grupo + posicion(p, &o.id)
}

fn comparar_llenos(p: &Propiedad, a: Option<&Valor>, b: Option<&Valor>) -> Ordering {
    match (a, b) {
        (Some(Valor::Texto(x)), Some(Valor::Texto(y))) => {
            if p.tipo == TipoProp::Telefono {
                comparar_utf16(&cifras(x), &cifras(y))
            } else {
                natural(x, y)
            }
        }
        (Some(Valor::Numero(x)), Some(Valor::Numero(y))) => x.cmp(y),
        (Some(Valor::Ident(x)), Some(Valor::Ident(y))) => x.cmp(y),
        (Some(Valor::Opcion(x)), Some(Valor::Opcion(y))) => {
            if p.tipo == TipoProp::Estado {
                let g = |id| opcion_viva(p, id).and_then(|o| o.grupo);
                g(x).cmp(&g(y))
                    .then_with(|| posicion(p, x).cmp(&posicion(p, y)))
            } else {
                posicion(p, x).cmp(&posicion(p, y))
            }
        }
        (Some(Valor::Opciones(x)), Some(Valor::Opciones(y))) => {
            let primera = |ids: &BTreeSet<IdOpcion>| {
                ids.iter()
                    .map(|id| posicion(p, id))
                    .filter(|i| *i >= 0)
                    .min()
                    .unwrap_or(i64::MAX)
            };
            let (pa, pb) = (primera(x), primera(y));
            if pa != pb {
                pa.cmp(&pb)
            } else {
                x.len().cmp(&y.len())
            }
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
        ) => ia
            .cmp(ib)
            .then_with(|| fa.as_ref().unwrap_or(ia).cmp(fb.as_ref().unwrap_or(ib))),
        (Some(Valor::Personas(x)), Some(Valor::Personas(y))) => match (x.first(), y.first()) {
            (Some(a), Some(b)) => natural(&a.nombre, &b.nombre),
            _ => Ordering::Equal,
        },
        (Some(Valor::Casilla(x)), Some(Valor::Casilla(y))) => x.cmp(y),
        (None, Some(Valor::Casilla(y))) => false.cmp(y),
        (Some(Valor::Casilla(x)), None) => x.cmp(&false),
        (Some(Valor::Archivos(x)), Some(Valor::Archivos(y))) => x.len().cmp(&y.len()),
        (Some(Valor::Relacion(x)), Some(Valor::Relacion(y))) => match (x.first(), y.first()) {
            (Some(a), Some(b)) => a.cmp(b),
            _ => Ordering::Equal,
        },
        _ => Ordering::Equal,
    }
}

/// Los elementos distintos de un valor (para «Distintos»).
fn elementos(v: &Valor) -> Vec<String> {
    match v {
        Valor::Opciones(ids) => ids.iter().map(|i| format!("o:{}", i.as_str())).collect(),
        Valor::Personas(l) => l.iter().map(|x| format!("p:{}", x.id)).collect(),
        Valor::Relacion(l) => l.iter().map(|x| format!("r:{}", x.as_str())).collect(),
        Valor::Archivos(l) => l.iter().map(|x| format!("a:{x:?}")).collect(),
        Valor::Texto(t) => vec![format!("t:{}", sin_acentos(t.trim()))],
        Valor::Numero(n) => vec![format!("n:{}", n.canonico().texto_plano())],
        otro => vec![format!("v:{otro:?}")],
    }
}
