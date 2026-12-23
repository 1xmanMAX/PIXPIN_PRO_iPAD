//! Tipos al compilar, datos, fechas y mensajes (`Nucleo.kt`, `Valores.kt`).

use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;

use super::Miradas;
use super::hondura;
use super::lexico::normalizar;
use super::numeros::{self, Big, Modo};
use super::textos::{Arg, TextosDeFormulas, claves};
use super::zonas::Zona;
use super::{Contexto, MotorDeFormulas, TipoDato};
use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::modelo::{ConfigProp, IdBase, IdFila, IdProp};
use crate::repositorio::InstantaneaFilas;
use crate::servicios::{Dato, ErrorDeFormula};

pub(crate) type R<T> = Result<T, ErrorDeFormula>;

// ─────────────────────────────── Tipos al compilar (§7.2) ───────────────────────────────

/// Lo que se sabe de una relacion al compilar.
#[derive(Clone, Debug)]
pub(crate) struct InfoRelacion {
    pub prop: IdProp,
    pub destino: IdBase,
    /// Sesion de compilacion de la base destino (indice en la raiz; nada = sin acceso).
    pub sesion: Option<usize>,
    pub misma_base: bool,
    /// Lado no duenio: las filas se buscan en el destino por su propiedad inversa.
    pub inversa: Option<IdProp>,
}

impl PartialEq for InfoRelacion {
    fn eq(&self, o: &Self) -> bool {
        self.prop == o.prop && self.destino == o.destino
    }
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) enum TipoF {
    Num,
    Txt,
    Log,
    Fecha,
    Vacio,
    /// No se sabe al compilar: se comprueba al evaluar.
    Desc,
    Lista(Box<TipoF>),
    Filas(Option<Arc<InfoRelacion>>),
}

impl TipoF {
    pub fn sabido(&self) -> bool {
        !matches!(self, TipoF::Vacio | TipoF::Desc)
    }

    pub fn dato(&self) -> Option<TipoDato> {
        Some(match self {
            TipoF::Num => TipoDato::Numero,
            TipoF::Txt => TipoDato::Texto,
            TipoF::Log => TipoDato::Logico,
            TipoF::Fecha => TipoDato::Fecha,
            TipoF::Vacio => TipoDato::Vacio,
            TipoF::Desc => return None,
            TipoF::Lista(_) => TipoDato::Lista,
            TipoF::Filas(_) => TipoDato::Filas,
        })
    }

    pub fn clave(&self) -> &'static str {
        match self {
            TipoF::Num => claves::T_NUMERO,
            TipoF::Txt => claves::T_TEXTO,
            TipoF::Log => claves::T_LOGICO,
            TipoF::Fecha => claves::T_FECHA,
            TipoF::Lista(_) => claves::T_LISTA,
            TipoF::Filas(_) => claves::T_FILAS,
            TipoF::Vacio | TipoF::Desc => claves::T_VACIO,
        }
    }

    pub fn de(d: &Dato) -> TipoF {
        match d {
            Dato::Num(_) => TipoF::Num,
            Dato::Txt(_) => TipoF::Txt,
            Dato::Logico(_) => TipoF::Log,
            Dato::Fecha { .. } => TipoF::Fecha,
            Dato::Lista(_) => TipoF::Lista(Box::new(TipoF::Desc)),
            Dato::Filas(_) => TipoF::Filas(None),
            Dato::Vacio => TipoF::Vacio,
            Dato::Error(_) => TipoF::Desc,
        }
    }

    /// El mismo «tipo de clase» (`ta::class == tb::class`).
    pub fn misma_clase(&self, o: &TipoF) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(o)
    }

    /// El tipo comun de dos ramas (si no coinciden, Desc).
    pub fn union(a: &TipoF, b: &TipoF) -> TipoF {
        match (a, b) {
            _ if a == b => a.clone(),
            (TipoF::Vacio, _) => b.clone(),
            (_, TipoF::Vacio) => a.clone(),
            (TipoF::Lista(x), TipoF::Lista(y)) => TipoF::Lista(Box::new(TipoF::union(x, y))),
            (TipoF::Filas(x), TipoF::Filas(y)) => {
                let dx = x.as_ref().map(|r| &r.destino);
                let dy = y.as_ref().map(|r| &r.destino);
                TipoF::Filas(if dx == dy { x.clone() } else { None })
            }
            _ => TipoF::Desc,
        }
    }
}

/// Formato al mostrar que se hereda de la propiedad leida.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum FormatoDeResultado {
    Numero(ConfigProp),
    Porcentaje,
}

// ─────────────────────────────── Evaluacion ───────────────────────────────

/// Lo que comparten todas las filas que toca una misma llamada a `evaluar`.
pub(crate) struct Comun<'c> {
    pub ctx: &'c Contexto,
    pub motor: &'c MotorDeFormulas,
    pub inicio: i64,
    pub zona: Zona,
    pub hoy: Dia,
    pub pasos: u32,
    /// Nodos en los que se esta dentro ([`super::hondura`]).
    pub nodos: u32,
    /// Instantaneas de otras bases leidas (para validar la cache).
    pub usadas: Vec<(IdBase, Option<Arc<InstantaneaFilas>>)>,
    /// Formulas ya calculadas en esta llamada: (propiedad, fila, base) → dato.
    pub memo: HashMap<(IdProp, IdFila, IdBase), Dato>,
}

impl<'c> Comun<'c> {
    pub fn new(ctx: &'c Contexto, motor: &'c MotorDeFormulas) -> Comun<'c> {
        Comun {
            ctx,
            motor,
            inicio: motor.reloj(),
            zona: ctx.ahora.zona(),
            hoy: ctx.ahora.fecha,
            pasos: 0,
            nodos: hondura::nodos(),
            usadas: Vec::new(),
            memo: HashMap::new(),
        }
    }

    pub fn textos(&self) -> &dyn TextosDeFormulas {
        self.motor.textos.as_ref()
    }

    /// Suma las bases que miro un filtro ([`Contexto::apuntando`]).
    pub fn apuntar(&mut self, miradas: &Miradas) {
        for (b, i) in miradas.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            if !self.usadas.iter().any(|(x, _)| *x == b) {
                self.usadas.push((b, i));
            }
        }
    }

    pub fn instantanea(&mut self, b: &IdBase) -> Option<Arc<InstantaneaFilas>> {
        let i = (self.ctx.otras)(b);
        if !self.usadas.iter().any(|(x, _)| x == b) {
            self.usadas.push((b.clone(), i.clone()));
        }
        i
    }

    /// Entra en un nodo del arbol; el que entra, sale ([`Self::nodos`]).
    pub fn bajar(&mut self, desde: i32, hasta: i32) -> R<()> {
        if self.nodos >= hondura::MAX {
            return Err(hondura::romper(ErrorDeFormula {
                codigo: "E-PROFUNDA".into(),
                mensaje: self.textos().texto(claves::PROFUNDA, &[]),
                desde,
                hasta,
            }));
        }
        self.nodos += 1;
        Ok(())
    }

    /// Cada 512 pasos se mira el reloj (2 ms por fila, §7.5).
    pub fn paso(&mut self, desde: i32, hasta: i32) -> R<()> {
        self.pasos = self.pasos.wrapping_add(1);
        if self.pasos & 511 == 0 && self.motor.reloj() - self.inicio > self.motor.limite_ns {
            return Err(ErrorDeFormula {
                codigo: "E-TIEMPO".into(),
                mensaje: self.textos().texto(claves::TIEMPO, &[]),
                desde,
                hasta,
            });
        }
        Ok(())
    }
}

// ─────────────────────────────── Numeros ───────────────────────────────

/// Hasta 18 cifras significativas, sin ceros de mas; desde 10^36, E-VALOR.
pub(crate) fn normal(v: &Big, c: Option<&Comun>, desde: i32, hasta: i32) -> R<Dato> {
    if !v.es_cero() && i64::from(v.cifras()) - 1 - v.escala >= 36 {
        let m = c
            .map(|c| c.textos().texto(claves::GRANDE, &[]))
            .unwrap_or_default();
        return Err(ErrorDeFormula {
            codigo: "E-VALOR".into(),
            mensaje: m,
            desde,
            hasta,
        });
    }
    let r = if v.cifras() > 18 {
        numeros::redondear(v, 18, Modo::MitadPar)
    } else {
        v.clone()
    };
    if r.es_cero() {
        return Ok(Dato::Num(Decimal::CERO));
    }
    let mut r = r.sin_ceros();
    if r.escala < 0 {
        r = numeros::con_escala(&r, 0, Modo::MitadPar);
    }
    Ok(Dato::Num(r.a_decimal().unwrap_or(Decimal::CERO)))
}

pub(crate) fn es_entero(v: &Decimal) -> bool {
    v.signo() == 0 || v.sin_ceros().escala() <= 0
}

/// Un entero como `Dato`.
pub(crate) fn num_entero(n: i64) -> Dato {
    Dato::Num(Decimal::de_entero(n))
}

// ─────────────────────────────── Fechas ───────────────────────────────

pub(crate) fn zona_de(i: &Instante, por_defecto: &Zona) -> Zona {
    i.zona
        .as_deref()
        .and_then(Zona::de)
        .unwrap_or_else(|| por_defecto.clone())
}

/// El dia local en la zona del aparato: una hora con zona se pasa a la del
/// aparato; todo el dia no se mueve (§12.2).
pub(crate) fn dia(i: &Instante, zona: &Zona) -> Dia {
    let (Some(h), Some(_)) = (i.hora, i.zona.as_ref()) else {
        return i.fecha;
    };
    let e = zona_de(i, zona).epoca_de(&i.fecha, &h);
    zona.local(e).0
}

/// Segundos desde 1970 (todo el dia = 00:00 local).
pub(crate) fn segundos(i: &Instante, zona: &Zona) -> i64 {
    zona_de(i, zona).epoca_de(&i.fecha, &i.hora.unwrap_or(Hora::MEDIANOCHE))
}

// ─────────────────────────────── Datos (§7.2, §3) ───────────────────────────────

fn en_blanco(s: &str) -> bool {
    s.chars().all(char::is_whitespace)
}

/// Vacio como en §6.1: sin valor, texto en blanco o lista sin elementos.
pub(crate) fn es_vacio(d: &Dato) -> bool {
    match d {
        Dato::Vacio => true,
        Dato::Txt(t) => en_blanco(t),
        Dato::Lista(l) => l.is_empty(),
        Dato::Filas(l) => l.is_empty(),
        _ => false,
    }
}

/// Dos datos se pueden comparar si son del mismo tipo (o uno esta vacio).
pub(crate) fn comparables(a: &Dato, b: &Dato) -> bool {
    std::mem::discriminant(a) == std::mem::discriminant(b)
        || matches!(a, Dato::Vacio)
        || matches!(b, Dato::Vacio)
}

/// `=`: textos sin mayusculas ni tildes; fechas de todo el dia, por dias.
pub(crate) fn iguales(a: &Dato, b: &Dato, zona: &Zona) -> bool {
    if es_vacio(a) || es_vacio(b) {
        return es_vacio(a) && es_vacio(b);
    }
    match (a, b) {
        (Dato::Num(x), Dato::Num(y)) => x == y,
        (Dato::Txt(x), Dato::Txt(y)) => normalizar(x) == normalizar(y),
        (Dato::Logico(x), Dato::Logico(y)) => x == y,
        (
            Dato::Fecha {
                inicio: ai,
                fin: af,
            },
            Dato::Fecha {
                inicio: bi,
                fin: bf,
            },
        ) => fecha_igual(Some(ai), Some(bi), zona) && fecha_igual(af.as_ref(), bf.as_ref(), zona),
        (Dato::Lista(x), Dato::Lista(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(p, q)| iguales(p, q, zona))
        }
        (Dato::Filas(x), Dato::Filas(y)) => {
            let sx: BTreeSet<&IdFila> = x.iter().collect();
            let sy: BTreeSet<&IdFila> = y.iter().collect();
            sx == sy
        }
        _ => false,
    }
}

fn fecha_igual(x: Option<&Instante>, y: Option<&Instante>, zona: &Zona) -> bool {
    match (x, y) {
        (Some(x), Some(y)) => {
            if x.todo_el_dia() || y.todo_el_dia() {
                dia(x, zona) == dia(y, zona)
            } else {
                segundos(x, zona) == segundos(y, zona)
            }
        }
        (None, None) => true,
        _ => false,
    }
}

/// Orden de dos datos del mismo tipo; nada si no se pueden ordenar.
pub(crate) fn comparar(a: &Dato, b: &Dato, zona: &Zona) -> Option<i32> {
    use std::cmp::Ordering;
    let o = |x: Ordering| x as i32;
    match (a, b) {
        (Dato::Num(x), Dato::Num(y)) => Some(o(x.cmp(y))),
        (Dato::Txt(x), Dato::Txt(y)) => Some(natural(&normalizar(x), &normalizar(y))),
        (Dato::Logico(x), Dato::Logico(y)) => Some(o(x.cmp(y))),
        (Dato::Fecha { inicio: x, .. }, Dato::Fecha { inicio: y, .. }) => {
            Some(if x.todo_el_dia() || y.todo_el_dia() {
                o(dia(x, zona).cmp(&dia(y, zona)))
            } else {
                o(segundos(x, zona).cmp(&segundos(y, zona)))
            })
        }
        _ => None,
    }
}

/// Orden natural («A-9» < «A-10»), por unidades UTF-16 como Kotlin.
pub(crate) fn natural(a: &str, b: &str) -> i32 {
    use super::lexico::es_cifra;
    let a: Vec<u16> = a.encode_utf16().collect();
    let b: Vec<u16> = b.encode_utf16().collect();
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let (ca, cb) = (a[i], b[j]);
        if es_cifra(ca) && es_cifra(cb) {
            let mut fi = i;
            while fi < a.len() && es_cifra(a[fi]) {
                fi += 1;
            }
            let mut fj = j;
            while fj < b.len() && es_cifra(b[fj]) {
                fj += 1;
            }
            let cero = u16::from(b'0');
            let na: Vec<u16> = a[i..fi]
                .iter()
                .copied()
                .skip_while(|&c| c == cero)
                .collect();
            let nb: Vec<u16> = b[j..fj]
                .iter()
                .copied()
                .skip_while(|&c| c == cero)
                .collect();
            if na.len() != nb.len() {
                return na.len() as i32 - nb.len() as i32;
            }
            for (x, y) in na.iter().zip(&nb) {
                if x != y {
                    return i32::from(*x) - i32::from(*y);
                }
            }
            i = fi;
            j = fj;
        } else {
            if ca != cb {
                return i32::from(ca) - i32::from(cb);
            }
            i += 1;
            j += 1;
        }
    }
    (a.len() - i) as i32 - (b.len() - j) as i32
}

/// Para `&` y concatenar(): numero → texto (sin miles), vacio → "".
pub(crate) fn a_texto(d: &Dato, motor: &MotorDeFormulas) -> Option<String> {
    match d {
        Dato::Txt(t) => Some(t.clone()),
        Dato::Num(n) => Some(motor.formateador.cifras(n, None, false)),
        Dato::Vacio => Some(String::new()),
        _ => None,
    }
}

/// Como se ve (texto(), unir()): numeros con el idioma, fechas cortas, si/no.
pub(crate) fn mostrar(d: &Dato, motor: &MotorDeFormulas, hoy: &Dia) -> String {
    match d {
        Dato::Num(n) => motor.formateador.cifras(n, None, false),
        Dato::Lista(l) => l
            .iter()
            .map(|x| mostrar(x, motor, hoy))
            .collect::<Vec<_>>()
            .join(", "),
        _ => motor.formateador.dato(d, None, hoy),
    }
}

/// Aplana listas: los elementos de una lista cuentan uno a uno.
pub(crate) fn aplanar(ds: &[Dato], r: &mut Vec<Dato>) {
    for d in ds {
        match d {
            Dato::Lista(l) => aplanar(l, r),
            otro => r.push(otro.clone()),
        }
    }
}

pub(crate) fn aplanado(ds: &[Dato]) -> Vec<Dato> {
    let mut r = Vec::new();
    aplanar(ds, &mut r);
    r
}

// ─────────────────────────────── Mensajes ───────────────────────────────

/// La fuente de una formula, en UTF-16 (para los trozos de los mensajes).
#[derive(Clone, Debug, Default)]
pub(crate) struct Fuente(pub Vec<u16>);

impl Fuente {
    pub fn de(s: &str) -> Fuente {
        Fuente(s.encode_utf16().collect())
    }
}

/// Construye los mensajes con el trozo de fuente que corresponde.
pub(crate) struct Mensajes<'a> {
    pub textos: &'a dyn TextosDeFormulas,
    pub fuente: &'a Fuente,
}

/// `trim()` de Kotlin sobre unidades UTF-16.
fn recortar(u: &[u16]) -> &[u16] {
    let blanco = |c: &u16| super::lexico::es_blanco(*c);
    let ini = u.iter().position(|c| !blanco(c)).unwrap_or(u.len());
    let fin = u.iter().rposition(|c| !blanco(c)).map_or(ini, |p| p + 1);
    &u[ini..fin.max(ini)]
}

impl<'a> Mensajes<'a> {
    pub fn fragmento(&self, desde: i32, hasta: i32) -> String {
        let n = self.fuente.0.len() as i32;
        if desde < 0 || hasta > n || desde >= hasta {
            return String::new();
        }
        let f = recortar(&self.fuente.0[desde as usize..hasta as usize]);
        if f.len() > 40 {
            let mut s = String::from_utf16_lossy(&f[..39]);
            s.push('…');
            s
        } else {
            String::from_utf16_lossy(f)
        }
    }

    pub fn frase(&self, t: &TipoF, desde: i32, hasta: i32) -> String {
        let base = self.textos.texto(t.clave(), &[]);
        if desde < 0 {
            return base;
        }
        let f = self.fragmento(desde, hasta);
        if f.is_empty() {
            base
        } else {
            self.textos
                .texto(claves::CON_FRAGMENTO, &[base.into(), f.into()])
        }
    }

    pub fn frase_sola(&self, t: &TipoF) -> String {
        self.frase(t, -1, -1)
    }

    pub fn error(
        &self,
        codigo: &str,
        desde: i32,
        hasta: i32,
        clave: &str,
        datos: &[Arg],
    ) -> ErrorDeFormula {
        ErrorDeFormula {
            codigo: codigo.into(),
            mensaje: self.textos.texto(clave, datos),
            desde,
            hasta,
        }
    }

    /// E-TIPO de un operador con sus dos lados; `mal_a`/`mal_b` dicen que
    /// lado no vale (ese lleva su trozo de fuente).
    #[allow(clippy::too_many_arguments)]
    pub fn operar(
        &self,
        op: &str,
        a: (i32, i32),
        ta: &TipoF,
        mal_a: bool,
        b: (i32, i32),
        tb: &TipoF,
        mal_b: bool,
        desde: i32,
        hasta: i32,
    ) -> ErrorDeFormula {
        let verbo = self.textos.texto(
            match op {
                "+" => claves::OP_SUMAR,
                "-" => claves::OP_RESTAR,
                "*" => claves::OP_MULTIPLICAR,
                "/" => claves::OP_DIVIDIR,
                "&" => claves::OP_UNIR,
                "%" | "^" => claves::OP_OPERAR,
                _ => claves::OP_COMPARAR,
            },
            &[],
        );
        let fa = if mal_a {
            self.frase(ta, a.0, a.1)
        } else {
            self.frase_sola(ta)
        };
        let fb = if mal_b {
            self.frase(tb, b.0, b.1)
        } else {
            self.frase_sola(tb)
        };
        let aritmetico = matches!(op, "+" | "-" | "*" | "/" | "%" | "^");
        let texto = if aritmetico && mal_a && *ta == TipoF::Txt && !mal_b {
            Some(a)
        } else if aritmetico && mal_b && *tb == TipoF::Txt && !mal_a {
            Some(b)
        } else {
            None
        };
        match texto {
            Some((d, h)) => self.error(
                "E-TIPO",
                desde,
                hasta,
                claves::TIPO_OPERAR_NUMERO,
                &[
                    verbo.into(),
                    fa.into(),
                    fb.into(),
                    self.fragmento(d, h).into(),
                ],
            ),
            None => self.error(
                "E-TIPO",
                desde,
                hasta,
                claves::TIPO_OPERAR,
                &[verbo.into(), fa.into(), fb.into()],
            ),
        }
    }
}
