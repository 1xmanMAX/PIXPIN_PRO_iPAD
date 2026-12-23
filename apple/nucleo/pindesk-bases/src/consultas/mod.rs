//! **Consultas de colecciones** (§6, §11.4): filtrar, buscar, ordenar,
//! agrupar y calcular sobre las filas de una base.
//!
//! - [`motor::MotorDeConsultasColumnar`] es **el motor de PT3** (porte de
//!   `bases/consultas/*.kt`, Android b3de3505): sobre la
//!   [`instantanea::InstantaneaColumnar`] (columnas perezosas por trozos de
//!   64 filas, incremental), con ruta rapida, busqueda con erratas, orden
//!   estable, grupos con filas en varios grupos, calculos al pie, ventanas y
//!   cancelacion. Es el que usan la interfaz ([`crate::interfaz`]) y los
//!   resumenes con filtro de las formulas ([`crate::formulas`]).
//! - [`sencillo::MotorDeConsultasSencillo`] es **el de referencia** (PT1,
//!   `MotorDeConsultasSencillo.kt`): sin optimizar, se conserva como oraculo
//!   de las pruebas de equivalencia (`tests/consultas_equivalencia.rs`).
//!
//! Las decisiones donde la especificacion no llega estan en
//! `docs/bases-de-datos/notas-pt3.md` de Android (D1–D10); donde el motor de
//! referencia da otra cosa (condiciones que se ignoran, sinonimos, fechas con
//! hora y zona, busqueda con erratas…) manda el de PT3.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::conversion::sin_acentos;
use crate::fecha::{Dia, dias_del_mes};
use crate::formulas::{Contexto, MotorDeFormulas, ResolverRelacion};
use crate::modelo::*;
use crate::repositorio::InstantaneaFilas;
use crate::servicios::{Aviso, Dato, ValorCalculado};

pub mod instantanea;
pub mod motor;
pub mod normal;
pub mod semantica;
pub mod sencillo;
pub mod ventanas;

pub use instantanea::{Familia, InstantaneaColumnar};
pub use motor::{Cancelacion, MotorDeConsultasColumnar, TareaDeConsulta};
pub use sencillo::{MotorDeConsultasSencillo, filtrar_filas};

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

/// El motor de consultas (la interfaz solo ve esto).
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

/// Los esquemas de las bases de un contexto; el de una misma `Arc<Base>` es
/// siempre el mismo, asi reconocer una formula ya compilada no los compara.
pub(crate) struct PorBases<'a>(pub &'a MotorDeFormulas, pub &'a Contexto);

impl ResolverRelacion for PorBases<'_> {
    fn esquema(&self, destino: &IdBase) -> Option<Arc<Vec<Propiedad>>> {
        (self.1.bases)(destino).map(|b| self.0.esquema_de(&b))
    }
}

impl EvaluadorDeFormulas for MotorDeFormulas {
    fn evaluar(&self, fuente: &str, esquema: &[Propiedad], fila: &Fila, ctx: &Contexto) -> Dato {
        let comp = self.compilar(fuente, esquema, &PorBases(self, ctx));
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

pub(crate) fn comparar_utf16(a: &str, b: &str) -> Ordering {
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
