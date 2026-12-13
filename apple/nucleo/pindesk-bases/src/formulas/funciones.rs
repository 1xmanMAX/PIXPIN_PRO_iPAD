//! **Funciones** (§7.3; `Funciones.kt`). Todas devuelven vacio si un dato
//! obligatorio esta vacio, salvo las marcadas con `vacio_ok` (si_vacio,
//! vacio, y/o, contar, contar_lista, concatenar…). Cada dato se comprueba al
//! compilar con el tipo que se sabe y otra vez al evaluar.

use std::sync::{Arc, LazyLock};

use super::analizador::{Clase, Sintaxis};
use super::compilador::Compilador;
use super::ex::{self, Ex, Nodo, numero};
use super::formatos;
use super::nucleo::*;
use super::numeros::{self, Big, Modo};
use super::resumenes;
use super::textos::{Arg, NombreDeDato, claves};
use crate::conversion::LectorDeTexto;
use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante, dias_del_mes};
use crate::modelo::{IdFila, IdProp};
use crate::servicios::{Dato, ErrorDeFormula};

/// Tipos que acepta un dato (mascara).
pub(crate) mod acepta {
    pub const NUM: u8 = 1;
    pub const TXT: u8 = 2;
    pub const LOG: u8 = 4;
    pub const FECHA: u8 = 8;
    pub const LISTA: u8 = 16;
    pub const FILAS: u8 = 32;
    pub const CUALQ: u8 = 63;
}
use acepta::*;

pub(crate) fn acepta_tipo(t: &TipoF) -> u8 {
    match t {
        TipoF::Num => NUM,
        TipoF::Txt => TXT,
        TipoF::Log => LOG,
        TipoF::Fecha => FECHA,
        TipoF::Lista(_) => LISTA,
        TipoF::Filas(_) => FILAS,
        _ => CUALQ,
    }
}

pub(crate) fn acepta_dato(d: &Dato) -> u8 {
    match d {
        Dato::Num(_) => NUM,
        Dato::Txt(_) => TXT,
        Dato::Logico(_) => LOG,
        Dato::Fecha { .. } => FECHA,
        Dato::Lista(_) => LISTA,
        Dato::Filas(_) => FILAS,
        _ => CUALQ,
    }
}

/// El tipo que se pide, para el mensaje («necesita un texto»).
fn pedido(m: u8) -> TipoF {
    if m & NUM != 0 {
        TipoF::Num
    } else if m & TXT != 0 {
        TipoF::Txt
    } else if m & LOG != 0 {
        TipoF::Log
    } else if m & FECHA != 0 {
        TipoF::Fecha
    } else if m & LISTA != 0 {
        TipoF::Lista(Box::new(TipoF::Desc))
    } else {
        TipoF::Filas(None)
    }
}

pub(crate) struct Param {
    pub nombre: NombreDeDato,
    pub acepta: u8,
    pub opcional: bool,
    pub vacio_ok: bool,
}

type Imp = fn(&mut L) -> R<Dato>;
type TipoDe = fn(&[Ex]) -> TipoF;

/// Como se compila una llamada.
pub(crate) enum Compila {
    /// Evalua los datos y calcula.
    Simple {
        tipo: TipoDe,
        imp: Imp,
    },
    Si,
    SiVacio,
    YO(bool),
    No,
    Elegir,
    Segun,
    /// contar(), relacion(), suma_de()…: lo que se pide a la propiedad (nada = contar).
    Relacional(Option<u8>),
    PorId,
}

pub(crate) struct Funcion {
    pub nombre: &'static str,
    pub params: Vec<Param>,
    /// Grupo que se repite al final (suma: numero…; segun: caso; resultado…).
    pub resto: Option<Vec<Param>>,
    pub minimo: usize,
    /// Dato que se nombra detras de «…» en E-ARGS (segun: «si no coincide»).
    pub final_: Option<NombreDeDato>,
    pub compila: Compila,
}

impl Funcion {
    pub fn maximo(&self) -> usize {
        if self.resto.is_some() {
            usize::MAX
        } else {
            self.params.len()
        }
    }

    pub fn param(&self, i: usize) -> &Param {
        if i < self.params.len() {
            &self.params[i]
        } else {
            let r = self.resto.as_ref().expect("resto");
            &r[(i - self.params.len()) % r.len()]
        }
    }

    pub fn imp(&self) -> Imp {
        match self.compila {
            Compila::Simple { imp, .. } => imp,
            _ => |_| Ok(Dato::Vacio),
        }
    }
}

/// Lo que ve la implementacion de una funcion al evaluar: los datos ya
/// calculados y comprobados.
pub(crate) struct L<'a, 'c> {
    pub c: &'a mut Comun<'c>,
    pub v: Vec<Dato>,
    pub f: &'static Funcion,
    pub args: &'a [Ex],
    pub desde: i32,
    pub hasta: i32,
    pub src: &'a Fuente,
}

impl L<'_, '_> {
    fn n(&self) -> usize {
        self.v.len()
    }

    fn hay(&self, i: usize) -> bool {
        i < self.v.len() && !matches!(self.v[i], Dato::Vacio)
    }

    fn num(&self, i: usize) -> Decimal {
        numero(&self.v[i]).unwrap_or(Decimal::CERO)
    }

    fn big(&self, i: usize) -> Big {
        Big::de(&self.num(i))
    }

    fn txt(&self, i: usize) -> String {
        match &self.v[i] {
            Dato::Txt(s) => s.clone(),
            d => a_texto(d, self.c.motor).unwrap_or_default(),
        }
    }

    fn fecha(&self, i: usize) -> (Instante, Option<Instante>) {
        match &self.v[i] {
            Dato::Fecha { inicio, fin } => (inicio.clone(), fin.clone()),
            _ => unreachable!("dato comprobado"),
        }
    }

    fn dia(&self, i: usize) -> Dia {
        dia(&self.fecha(i).0, &self.c.zona)
    }

    fn numero(&self, b: &Big) -> R<Dato> {
        normal(b, Some(self.c), self.desde, self.hasta)
    }

    fn cifras(&self, d: &Decimal) -> String {
        self.c.motor.formateador.cifras(d, None, false)
    }

    fn valor(&self, mostrado: impl Into<String>) -> ErrorDeFormula {
        ErrorDeFormula {
            codigo: "E-VALOR".into(),
            mensaje: self.c.textos().texto(
                claves::VALOR,
                &[self.f.nombre.into(), mostrado.into().into()],
            ),
            desde: self.desde,
            hasta: self.hasta,
        }
    }

    fn mensajes(&self) -> Mensajes<'_> {
        Mensajes {
            textos: self.c.textos(),
            fuente: self.src,
        }
    }

    /// Un entero entre `min` y `max`; si no, E-VALOR.
    fn entero(&self, i: usize, min: i64, max: i64) -> R<i64> {
        let b = self.num(i);
        if !es_entero(&b) || b < Decimal::de_entero(min) || b > Decimal::de_entero(max) {
            return Err(self.valor(self.cifras(&b)));
        }
        Ok(Big::de(&b).a_i64().unwrap_or(0))
    }
}

// ─────────────── Catalogo ───────────────

static CATALOGO: LazyLock<Vec<Funcion>> = LazyLock::new(lista);

/// Otros nombres que se aceptan (ano → anio).
fn alias(n: &str) -> &str {
    match n {
        "ano" => "anio",
        "raiz_cuadrada" => "raiz",
        "si_esta_vacio" => "si_vacio",
        _ => n,
    }
}

pub(crate) fn buscar_opt(nombre: &str) -> Option<&'static Funcion> {
    CATALOGO.iter().find(|f| f.nombre == nombre)
}

pub(crate) fn buscar(nombre: &str) -> &'static Funcion {
    buscar_opt(nombre).expect("funcion del catalogo")
}

/// Los nombres del catalogo (sin las reservadas), en su orden.
pub fn nombres() -> Vec<&'static str> {
    CATALOGO
        .iter()
        .map(|f| f.nombre)
        .filter(|n| *n != "id_prop")
        .collect()
}

fn p(nombre: NombreDeDato, acepta: u8) -> Param {
    Param {
        nombre,
        acepta,
        opcional: false,
        vacio_ok: false,
    }
}

fn opc(nombre: NombreDeDato, acepta: u8) -> Param {
    Param {
        opcional: true,
        ..p(nombre, acepta)
    }
}

fn vok(nombre: NombreDeDato, acepta: u8) -> Param {
    Param {
        vacio_ok: true,
        ..p(nombre, acepta)
    }
}

fn opc_vok(nombre: NombreDeDato, acepta: u8) -> Param {
    Param {
        opcional: true,
        vacio_ok: true,
        ..p(nombre, acepta)
    }
}

fn simple(nombre: &'static str, params: Vec<Param>, tipo: TipoDe, imp: Imp) -> Funcion {
    let minimo = params.iter().filter(|p| !p.opcional).count();
    Funcion {
        nombre,
        params,
        resto: None,
        minimo,
        final_: None,
        compila: Compila::Simple { tipo, imp },
    }
}

fn con_resto(
    nombre: &'static str,
    params: Vec<Param>,
    resto: Vec<Param>,
    minimo: usize,
    compila: Compila,
) -> Funcion {
    Funcion {
        nombre,
        params,
        resto: Some(resto),
        minimo,
        final_: None,
        compila,
    }
}

fn especial(nombre: &'static str, params: Vec<Param>, compila: Compila) -> Funcion {
    let minimo = params.iter().filter(|p| !p.opcional).count();
    Funcion {
        nombre,
        params,
        resto: None,
        minimo,
        final_: None,
        compila,
    }
}

fn t_num(_: &[Ex]) -> TipoF {
    TipoF::Num
}
fn t_txt(_: &[Ex]) -> TipoF {
    TipoF::Txt
}
fn t_log(_: &[Ex]) -> TipoF {
    TipoF::Log
}
fn t_fecha(_: &[Ex]) -> TipoF {
    TipoF::Fecha
}

fn lista() -> Vec<Funcion> {
    use NombreDeDato as N;
    let n = N::Numero;
    let t = N::Texto;
    let fe = N::Fecha;
    let lis = N::Lista;
    let mut r = Vec::new();
    // Matematicas
    let agregado = || vec![vok(n, NUM | LISTA | LOG)];
    let extremos = || vec![vok(n, NUM | LISTA | LOG | FECHA)];
    r.push(con_resto(
        "suma",
        vec![],
        agregado(),
        1,
        Compila::Simple {
            tipo: t_num,
            imp: suma,
        },
    ));
    r.push(con_resto(
        "media",
        vec![],
        agregado(),
        1,
        Compila::Simple {
            tipo: t_num,
            imp: media,
        },
    ));
    r.push(con_resto(
        "min",
        vec![],
        extremos(),
        1,
        Compila::Simple {
            tipo: extremo_tipo,
            imp: |l| extremo(l, false),
        },
    ));
    r.push(con_resto(
        "max",
        vec![],
        extremos(),
        1,
        Compila::Simple {
            tipo: extremo_tipo,
            imp: |l| extremo(l, true),
        },
    ));
    let dec = || opc(N::Decimales, NUM);
    r.push(simple("redondear", vec![p(n, NUM), dec()], t_num, |l| {
        redondear(l, Modo::MitadArriba)
    }));
    r.push(simple(
        "redondear_arriba",
        vec![p(n, NUM), dec()],
        t_num,
        |l| redondear(l, Modo::Techo),
    ));
    r.push(simple(
        "redondear_abajo",
        vec![p(n, NUM), dec()],
        t_num,
        |l| redondear(l, Modo::Suelo),
    ));
    r.push(simple("abs", vec![p(n, NUM)], t_num, |l| {
        l.numero(&l.big(0).abs())
    }));
    r.push(simple("raiz", vec![p(n, NUM)], t_num, |l| {
        let x = l.num(0);
        if x.signo() < 0 {
            return Err(l.valor(l.cifras(&x)));
        }
        l.numero(&numeros::raiz(&Big::de(&x), 20))
    }));
    r.push(simple(
        "potencia",
        vec![p(n, NUM), p(N::Exponente, NUM)],
        t_num,
        |l| ex::potencia(&l.num(0), &l.num(1), l.c, l.desde, l.hasta, "potencia"),
    ));
    r.push(simple(
        "resto",
        vec![p(n, NUM), p(N::Divisor, NUM)],
        t_num,
        |l| {
            if l.num(1).signo() == 0 {
                return Err(ex::div0(l.c, l.desde, l.hasta));
            }
            l.numero(&ex::resto(&l.big(0), &l.big(1)))
        },
    ));
    r.push(simple("entero", vec![p(n, NUM)], t_num, |l| {
        l.numero(&numeros::con_escala(&l.big(0), 0, Modo::Suelo))
    }));
    r.push(simple("signo", vec![p(n, NUM)], t_num, |l| {
        Ok(num_entero(i64::from(l.num(0).signo())))
    }));
    r.push(simple("pi", vec![], t_num, |l| {
        l.numero(&Big::de(
            &Decimal::leer("3.14159265358979324").unwrap_or(Decimal::CERO),
        ))
    }));
    // Texto
    r.push(con_resto(
        "concatenar",
        vec![],
        vec![vok(t, TXT | NUM)],
        1,
        Compila::Simple {
            tipo: t_txt,
            imp: |l| Ok(Dato::Txt((0..l.n()).map(|i| l.txt(i)).collect())),
        },
    ));
    r.push(simple("largo", vec![p(t, TXT)], t_num, |l| {
        Ok(num_entero(l.txt(0).chars().count() as i64))
    }));
    r.push(simple("mayusculas", vec![p(t, TXT)], t_txt, |l| {
        Ok(Dato::Txt(l.txt(0).to_uppercase()))
    }));
    r.push(simple("minusculas", vec![p(t, TXT)], t_txt, |l| {
        Ok(Dato::Txt(l.txt(0).to_lowercase()))
    }));
    r.push(simple("recortar", vec![p(t, TXT)], t_txt, |l| {
        Ok(Dato::Txt(recortar(&l.txt(0))))
    }));
    r.push(simple(
        "contiene",
        vec![p(t, TXT), p(N::Buscado, TXT)],
        t_log,
        |l| {
            Ok(Dato::Logico(
                normalizar(&l.txt(0)).contains(&normalizar(&l.txt(1))),
            ))
        },
    ));
    r.push(simple(
        "empieza",
        vec![p(t, TXT), p(N::Buscado, TXT)],
        t_log,
        |l| {
            Ok(Dato::Logico(
                normalizar(&l.txt(0)).starts_with(&normalizar(&l.txt(1))),
            ))
        },
    ));
    r.push(simple(
        "reemplazar",
        vec![p(t, TXT), p(N::Buscado, TXT), vok(N::Reemplazo, TXT | NUM)],
        t_txt,
        |l| Ok(Dato::Txt(reemplazar(&l.txt(0), &l.txt(1), &l.txt(2)))),
    ));
    let cant = || p(N::Cantidad, NUM);
    r.push(simple("izquierda", vec![p(t, TXT), cant()], t_txt, |l| {
        let k = l.entero(1, 0, 100_000)?;
        Ok(Dato::Txt(trozo(&l.txt(0), 0, k)))
    }));
    r.push(simple("derecha", vec![p(t, TXT), cant()], t_txt, |l| {
        let s = l.txt(0);
        let k = l.entero(1, 0, 100_000)?;
        let cp = s.chars().count() as i64;
        Ok(Dato::Txt(trozo(&s, (cp - k).max(0), k)))
    }));
    r.push(simple(
        "extraer",
        vec![p(t, TXT), p(N::Posicion, NUM), cant()],
        t_txt,
        |l| {
            let desde = l.entero(1, 1, 100_000)? - 1;
            let k = l.entero(2, 0, 100_000)?;
            Ok(Dato::Txt(trozo(&l.txt(0), desde, k)))
        },
    ));
    r.push(simple(
        "texto",
        vec![p(N::Valor, CUALQ), opc(N::Formato, TXT)],
        t_txt,
        |l| Ok(Dato::Txt(formatos::texto(l))),
    ));
    r.push(simple(
        "numero",
        vec![p(t, TXT | NUM | LOG)],
        t_num,
        |l| match &l.v[0] {
            Dato::Txt(s) => match LectorDeTexto::numero(s, &l.c.motor.formateador.regional) {
                Some(n) => l.numero(&Big::de(&n)),
                None => Err(ErrorDeFormula {
                    codigo: "E-VALOR".into(),
                    mensaje: l
                        .c
                        .textos()
                        .texto(claves::NO_ES_NUMERO, &[s.clone().into()]),
                    desde: l.desde,
                    hasta: l.hasta,
                }),
            },
            _ => l.numero(&l.big(0)),
        },
    ));
    r.push(simple(
        "rellenar",
        vec![p(t, TXT | NUM), p(N::Largo, NUM), opc(N::Relleno, TXT)],
        t_txt,
        rellenar,
    ));
    r.push(simple(
        "unir",
        vec![
            p(lis, LISTA | FILAS | TXT | NUM),
            opc_vok(N::Separador, TXT),
        ],
        t_txt,
        |l| {
            let sep = if l.n() > 1 { l.txt(1) } else { ", ".into() };
            let partes: Vec<Dato> = aplanado(&l.v[..1])
                .into_iter()
                .filter(|d| !es_vacio(d))
                .collect();
            if partes.is_empty() {
                return Ok(Dato::Vacio);
            }
            let hoy = l.c.hoy;
            Ok(Dato::Txt(
                partes
                    .iter()
                    .map(|d| mostrar(d, l.c.motor, &hoy))
                    .collect::<Vec<_>>()
                    .join(&sep),
            ))
        },
    ));
    // Fechas
    r.push(simple("hoy", vec![], t_fecha, |l| {
        Ok(fecha_dato(Instante::dia(l.c.hoy), None))
    }));
    r.push(simple("ahora", vec![], t_fecha, |l| {
        let a = &l.c.ctx.ahora;
        let h = Hora::hm(a.hora.hora, a.hora.minuto);
        Ok(fecha_dato(
            Instante::con_hora(a.fecha, h, Some(&a.zona)),
            None,
        ))
    }));
    r.push(simple(
        "fecha",
        vec![p(N::Anio, NUM), p(N::Mes, NUM), p(N::Dia, NUM)],
        t_fecha,
        |l| {
            let a = l.entero(0, 1, 9999)?;
            let m = l.entero(1, 1, 12)?;
            let d = l.entero(2, 1, 31)?;
            match Dia::nuevo(a as i32, m as u32, d as u32) {
                Some(f) => Ok(fecha_dato(Instante::dia(f), None)),
                None => Err(l.valor(format!("{a}-{m}-{d}"))),
            }
        },
    ));
    let dos = || vec![p(fe, FECHA), p(fe, FECHA)];
    r.push(simple("dias_entre", dos(), t_num, |l| {
        Ok(num_entero(l.dia(0).dias_hasta(&l.dia(1))))
    }));
    r.push(simple("semanas_entre", dos(), t_num, |l| {
        Ok(num_entero(l.dia(0).dias_hasta(&l.dia(1)) / 7))
    }));
    r.push(simple("meses_entre", dos(), t_num, |l| {
        Ok(num_entero(meses_entre(&l.dia(0), &l.dia(1))))
    }));
    r.push(simple(
        "sumar_dias",
        vec![p(fe, FECHA), p(N::Dias, NUM)],
        t_fecha,
        |l| mover(l, |d, k| Some(d.mas_dias(k))),
    ));
    r.push(simple(
        "sumar_meses",
        vec![p(fe, FECHA), p(N::Meses, NUM)],
        t_fecha,
        |l| mover(l, sumar_meses),
    ));
    r.push(simple("dia", vec![p(fe, FECHA)], t_num, |l| {
        Ok(num_entero(i64::from(l.dia(0).dia)))
    }));
    r.push(simple("mes", vec![p(fe, FECHA)], t_num, |l| {
        Ok(num_entero(i64::from(l.dia(0).mes)))
    }));
    r.push(simple("anio", vec![p(fe, FECHA)], t_num, |l| {
        Ok(num_entero(i64::from(l.dia(0).anio)))
    }));
    r.push(simple("dia_semana", vec![p(fe, FECHA)], t_num, |l| {
        Ok(num_entero(i64::from(l.dia(0).dia_de_la_semana())))
    }));
    r.push(simple("semana", vec![p(fe, FECHA)], t_num, |l| {
        Ok(num_entero(i64::from(semana_iso(&l.dia(0)))))
    }));
    r.push(simple("inicio", vec![p(fe, FECHA)], t_fecha, |l| {
        Ok(fecha_dato(l.fecha(0).0, None))
    }));
    r.push(simple("fin", vec![p(fe, FECHA)], t_fecha, |l| {
        let (i, f) = l.fecha(0);
        Ok(fecha_dato(f.unwrap_or(i), None))
    }));
    r.push(simple(
        "formato_fecha",
        vec![p(fe, FECHA), opc(N::Formato, TXT)],
        t_txt,
        |l| {
            let formato = if l.n() > 1 {
                l.txt(1)
            } else {
                "dd/mm/aaaa".into()
            };
            Ok(Dato::Txt(formatos::fecha(&l.fecha(0).0, &formato, l.c)))
        },
    ));
    r.push(simple("laborables_entre", dos(), t_num, |l| {
        Ok(num_entero(laborables(&l.dia(0), &l.dia(1))))
    }));
    // Logicas
    r.push(especial(
        "si",
        vec![
            p(N::Condicion, LOG),
            vok(N::SiSeCumple, CUALQ),
            vok(N::SiNo, CUALQ),
        ],
        Compila::Si,
    ));
    r.push(especial(
        "si_vacio",
        vec![vok(N::Valor, CUALQ), vok(N::Alternativa, CUALQ)],
        Compila::SiVacio,
    ));
    r.push(con_resto(
        "y",
        vec![],
        vec![vok(N::Condicion, LOG)],
        1,
        Compila::YO(true),
    ));
    r.push(con_resto(
        "o",
        vec![],
        vec![vok(N::Condicion, LOG)],
        1,
        Compila::YO(false),
    ));
    r.push(especial("no", vec![vok(N::Condicion, LOG)], Compila::No));
    r.push(simple("vacio", vec![vok(N::Valor, CUALQ)], t_log, |l| {
        Ok(Dato::Logico(es_vacio(&l.v[0])))
    }));
    r.push(con_resto(
        "elegir",
        vec![p(N::Indice, NUM)],
        vec![vok(N::Opcion, CUALQ)],
        2,
        Compila::Elegir,
    ));
    r.push(Funcion {
        final_: Some(N::Otro),
        ..con_resto(
            "segun",
            vec![vok(N::Valor, CUALQ)],
            vec![vok(N::Caso, CUALQ), vok(N::Resultado, CUALQ)],
            3,
            Compila::Segun,
        )
    });
    // Relaciones
    let rel = || vok(N::Relacion, FILAS);
    let prop = || p(N::Propiedad, TXT);
    r.push(especial("contar", vec![rel()], Compila::Relacional(None)));
    r.push(especial(
        "relacion",
        vec![rel(), prop()],
        Compila::Relacional(Some(CUALQ)),
    ));
    r.push(especial(
        "suma_de",
        vec![rel(), prop()],
        Compila::Relacional(Some(NUM)),
    ));
    r.push(especial(
        "media_de",
        vec![rel(), prop()],
        Compila::Relacional(Some(NUM)),
    ));
    r.push(especial(
        "min_de",
        vec![rel(), prop()],
        Compila::Relacional(Some(NUM | FECHA)),
    ));
    r.push(especial(
        "max_de",
        vec![rel(), prop()],
        Compila::Relacional(Some(NUM | FECHA)),
    ));
    r.push(especial(
        "contar_si",
        vec![rel(), prop(), vok(N::Valor, CUALQ)],
        Compila::Relacional(Some(CUALQ)),
    ));
    r.push(especial(
        "pct_marcadas",
        vec![rel(), prop()],
        Compila::Relacional(Some(LOG)),
    ));
    r.push(especial(
        "unir_de",
        vec![rel(), prop(), opc_vok(N::Separador, TXT)],
        Compila::Relacional(Some(CUALQ)),
    ));
    // Listas
    r.push(simple(
        "contar_lista",
        vec![vok(lis, LISTA | FILAS)],
        t_num,
        |l| {
            Ok(match &l.v[0] {
                Dato::Lista(v) => num_entero(v.len() as i64),
                Dato::Filas(v) => num_entero(v.len() as i64),
                _ => Dato::Num(Decimal::CERO),
            })
        },
    ));
    r.push(simple(
        "primero",
        vec![p(lis, LISTA | FILAS)],
        |a| elemento(&a[0].tipo),
        |l| Ok(elemento_en(&l.v[0], true)),
    ));
    r.push(simple(
        "ultimo",
        vec![p(lis, LISTA | FILAS)],
        |a| elemento(&a[0].tipo),
        |l| Ok(elemento_en(&l.v[0], false)),
    ));
    r.push(simple(
        "incluye",
        vec![vok(lis, LISTA | FILAS), vok(N::Valor, CUALQ)],
        t_log,
        |l| {
            let z = &l.c.zona;
            Ok(Dato::Logico(match &l.v[0] {
                Dato::Lista(v) => v.iter().any(|x| iguales(x, &l.v[1], z)),
                Dato::Filas(v) => match &l.v[1] {
                    Dato::Txt(s) => v.contains(&IdFila::new(s.clone())),
                    _ => false,
                },
                _ => false,
            }))
        },
    ));
    // Reservada: una propiedad por su id (para calcular una columna RESUMEN o FORMULA por la interfaz).
    r.push(especial("id_prop", vec![p(N::Id, TXT)], Compila::PorId));
    r
}

// ─────────────── Compilacion de una llamada ───────────────

pub(crate) fn compilar(c: &mut Compilador, s: &Sintaxis) -> Ex {
    let Clase::Llamada {
        nombre,
        escrito,
        args,
        desde_nombre,
        hasta_nombre,
    } = &s.clase
    else {
        unreachable!("llamada")
    };
    let nombre = alias(nombre);
    let Some(f) = buscar_opt(nombre) else {
        return match resumenes::parecido(escrito, nombres()) {
            Some(sug) => c.error_de(
                "E-FUNC",
                *desde_nombre,
                *hasta_nombre,
                claves::FUNC_SUGERENCIA,
                &[escrito.as_str().into(), sug.into()],
            ),
            None => c.error_de(
                "E-FUNC",
                *desde_nombre,
                *hasta_nombre,
                claves::FUNC,
                &[escrito.as_str().into()],
            ),
        };
    };
    if nombre == "hoy" || nombre == "ahora" {
        c.usa_ahora = true;
    }
    let n = args.len();
    if n < f.minimo || n > f.maximo() {
        let e = error_de_args(c, f, s);
        return c.error(e);
    }
    let exs: Vec<Ex> = args.iter().map(|a| c.c(a)).collect();
    if exs.iter().any(Ex::es_hueco) {
        return Ex::hueco(s.desde, s.hasta);
    }
    for (i, a) in exs.iter().enumerate() {
        let p = f.param(i);
        if a.tipo.sabido() && acepta_tipo(&a.tipo) & p.acepta == 0 {
            let e = if p.acepta == FILAS {
                error_de_relacion(c, f, a)
            } else {
                error_de_tipo(&c.m(), f, i, &a.tipo, a)
            };
            return c.error(e);
        }
    }
    let (d, h) = (s.desde, s.hasta);
    match &f.compila {
        Compila::Simple { tipo, .. } => {
            let t = tipo(&exs);
            Ex::new(d, h, t, Nodo::Llamada { f, args: exs })
        }
        Compila::Si => {
            let mut it = exs.into_iter();
            let (cond, a, b) = (it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
            let t = TipoF::union(&a.tipo, &b.tipo);
            let formato = a.formato.clone().or_else(|| b.formato.clone());
            Ex::new(d, h, t, Nodo::Si(Box::new(cond), Box::new(a), Box::new(b)))
                .con_formato(formato)
        }
        Compila::SiVacio => {
            let mut it = exs.into_iter();
            let (a, b) = (it.next().unwrap(), it.next().unwrap());
            let t = TipoF::union(&a.tipo, &b.tipo);
            Ex::new(d, h, t, Nodo::SiVacio(Box::new(a), Box::new(b)))
        }
        Compila::YO(todas) => Ex::new(d, h, TipoF::Log, Nodo::YO(*todas, exs)),
        Compila::No => {
            let a = exs.into_iter().next().unwrap();
            Ex::new(d, h, TipoF::Log, Nodo::No(Box::new(a)))
        }
        Compila::Elegir => {
            let t = exs[1..]
                .iter()
                .map(|e| e.tipo.clone())
                .reduce(|x, y| TipoF::union(&x, &y))
                .unwrap_or(TipoF::Desc);
            Ex::new(d, h, t, Nodo::Elegir(exs))
        }
        Compila::Segun => {
            let mut ts: Vec<&TipoF> = exs[2..].iter().step_by(2).map(|e| &e.tipo).collect();
            if exs.len() % 2 == 0 {
                ts.push(&exs[exs.len() - 1].tipo);
            }
            let t = ts
                .into_iter()
                .cloned()
                .reduce(|x, y| TipoF::union(&x, &y))
                .unwrap_or(TipoF::Desc);
            Ex::new(d, h, t, Nodo::Segun(exs))
        }
        Compila::Relacional(pide) => relacional(c, s, exs, f, *pide),
        Compila::PorId => {
            let id = match &exs[0].nodo {
                Nodo::Constante(Dato::Txt(t)) => t.clone(),
                _ => return c.error_de("E-PROP", d, h, claves::PROP_COMILLAS, &[]),
            };
            let Some(prop) = c.sesion.por_id(&IdProp::new(id.clone())) else {
                return c.error_de("E-PROP", d, h, claves::PROP, &[id.into()]);
            };
            let i = super::compilador::info(c.raiz, &c.sesion, &prop);
            c.usar(&i, d, h)
        }
    }
}

fn error_de_args(c: &Compilador, f: &Funcion, s: &Sintaxis) -> ErrorDeFormula {
    let tx = c.textos();
    let mut nombres: Vec<String> = f
        .params
        .iter()
        .map(|p| tx.texto(&p.nombre.recurso(), &[]))
        .collect();
    if let Some(r) = &f.resto {
        nombres.extend(r.iter().map(|p| tx.texto(&p.nombre.recurso(), &[])));
        nombres.push("…".into());
    }
    if let Some(fi) = f.final_ {
        nombres.push(tx.texto(&fi.recurso(), &[]));
    }
    let nombres = nombres.join("; ");
    let m = c.m();
    let (d, h) = (s.desde, s.hasta);
    let nombre: Arg = f.nombre.into();
    if f.resto.is_some() && f.minimo <= 1 {
        m.error(
            "E-ARGS",
            d,
            h,
            claves::ARGS_AL_MENOS_UNO,
            &[nombre, nombres.into()],
        )
    } else if f.resto.is_some() {
        m.error(
            "E-ARGS",
            d,
            h,
            claves::ARGS_AL_MENOS,
            &[nombre, (f.minimo as i64).into(), nombres.into()],
        )
    } else if f.minimo == f.maximo() && f.maximo() == 0 {
        m.error("E-ARGS", d, h, claves::ARGS_NINGUNO, &[nombre])
    } else if f.minimo == f.maximo() && f.maximo() == 1 {
        m.error("E-ARGS", d, h, claves::ARGS_UNO, &[nombre, nombres.into()])
    } else if f.minimo == f.maximo() {
        m.error(
            "E-ARGS",
            d,
            h,
            claves::ARGS,
            &[nombre, (f.maximo() as i64).into(), nombres.into()],
        )
    } else {
        m.error(
            "E-ARGS",
            d,
            h,
            claves::ARGS_ENTRE,
            &[
                nombre,
                (f.minimo as i64).into(),
                (f.maximo() as i64).into(),
                nombres.into(),
            ],
        )
    }
}

pub(crate) fn error_de_tipo(
    m: &Mensajes,
    f: &Funcion,
    i: usize,
    t: &TipoF,
    a: &Ex,
) -> ErrorDeFormula {
    let p = f.param(i);
    m.error(
        "E-TIPO",
        a.desde,
        a.hasta,
        claves::TIPO_DATO,
        &[
            f.nombre.into(),
            m.frase_sola(&pedido(p.acepta)).into(),
            (i as i64 + 1).into(),
            m.frase(t, a.desde, a.hasta).into(),
        ],
    )
}

fn error_de_relacion(c: &Compilador, f: &Funcion, a: &Ex) -> ErrorDeFormula {
    let m = c.m();
    let nombre = match &a.nodo {
        Nodo::LeerProp { nombre, .. } => nombre.clone(),
        Nodo::Envuelto(x) => match &x.nodo {
            Nodo::LeerProp { nombre, .. } => nombre.clone(),
            _ => m.fragmento(a.desde, a.hasta),
        },
        _ => m.fragmento(a.desde, a.hasta),
    };
    m.error(
        "E-REL",
        a.desde,
        a.hasta,
        claves::REL,
        &[nombre.into(), f.nombre.into()],
    )
}

/// contar(), relacion(), suma_de()…: la relacion (con su destino) y la
/// propiedad del destino, por su nombre.
fn relacional(
    c: &mut Compilador,
    s: &Sintaxis,
    a: Vec<Ex>,
    f: &'static Funcion,
    pide: Option<u8>,
) -> Ex {
    let nombre = f.nombre;
    let (d, h) = (s.desde, s.hasta);
    let rel = match &a[0].tipo {
        TipoF::Filas(Some(r)) => r.clone(),
        _ => {
            let e = error_de_relacion(c, f, &a[0]);
            return c.error(e);
        }
    };
    let mut a = a.into_iter();
    let rel_ex = Box::new(a.next().unwrap());
    let Some(pide) = pide else {
        return Ex::new(
            d,
            h,
            TipoF::Num,
            Nodo::Relacional {
                nombre,
                rel: rel_ex,
                info: rel,
                destino: None,
                extra: Vec::new(),
            },
        );
    };
    let a1 = a.next().unwrap();
    let nom = match &a1.nodo {
        Nodo::Constante(Dato::Txt(t)) => t.clone(),
        _ => return c.error_de("E-PROP", a1.desde, a1.hasta, claves::PROP_COMILLAS, &[]),
    };
    let Some(destino) = c.usar_destino(&rel, &nom, a1.desde, a1.hasta) else {
        return Ex::hueco(d, h);
    };
    let elem = match &destino.tipo {
        TipoF::Lista(x) => (**x).clone(),
        t => t.clone(),
    };
    if pide != CUALQ && elem.sabido() && acepta_tipo(&elem) & pide == 0 {
        let m = c.m();
        let e = m.error(
            "E-TIPO",
            a1.desde,
            a1.hasta,
            claves::TIPO_DATO,
            &[
                nombre.into(),
                m.frase_sola(&pedido(pide)).into(),
                2i64.into(),
                m.frase(&elem, a1.desde, a1.hasta).into(),
            ],
        );
        return c.error(e);
    }
    let tipo = match nombre {
        "relacion" => TipoF::Lista(Box::new(elem)),
        "min_de" | "max_de" => {
            if elem.sabido() {
                elem
            } else {
                TipoF::Desc
            }
        }
        "unir_de" => TipoF::Txt,
        _ => TipoF::Num,
    };
    let formato = match nombre {
        "pct_marcadas" => Some(FormatoDeResultado::Porcentaje),
        "suma_de" | "media_de" | "min_de" | "max_de" => destino.formato.clone(),
        _ => None,
    };
    Ex::new(
        d,
        h,
        tipo,
        Nodo::Relacional {
            nombre,
            rel: rel_ex,
            info: rel,
            destino: Some(Arc::new(destino.destino())),
            extra: a.collect(),
        },
    )
    .con_formato(formato)
}

// ─────────────── Ayudas de las implementaciones ───────────────

fn fecha_dato(inicio: Instante, fin: Option<Instante>) -> Dato {
    Dato::Fecha { inicio, fin }
}

fn decimales(l: &L) -> R<i64> {
    if l.n() > 1 && l.hay(1) {
        l.entero(1, -18, 18)
    } else {
        Ok(0)
    }
}

fn redondear(l: &mut L, modo: Modo) -> R<Dato> {
    let d = decimales(l)?;
    l.numero(&numeros::con_escala(&l.big(0), d, modo))
}

fn agregados(l: &L) -> R<Option<Vec<Decimal>>> {
    let mut r = Vec::new();
    for d in aplanado(&l.v) {
        match d {
            Dato::Vacio => {}
            Dato::Num(n) => r.push(n),
            Dato::Logico(b) => r.push(if b { Decimal::UNO } else { Decimal::CERO }),
            d => {
                return Err(error_de_tipo(
                    &l.mensajes(),
                    l.f,
                    0,
                    &TipoF::de(&d),
                    &l.args[0],
                ));
            }
        }
    }
    Ok(if r.is_empty() { None } else { Some(r) })
}

fn suma(l: &mut L) -> R<Dato> {
    match agregados(l)? {
        Some(v) => {
            let s = v
                .iter()
                .fold(Big::cero(), |acc, x| numeros::sumar(&acc, &Big::de(x)));
            l.numero(&s)
        }
        None => Ok(Dato::Vacio),
    }
}

fn media(l: &mut L) -> R<Dato> {
    match agregados(l)? {
        Some(v) => resumenes::media(&v, l.c, l.desde, l.hasta),
        None => Ok(Dato::Vacio),
    }
}

fn extremo_tipo(a: &[Ex]) -> TipoF {
    let ts: Vec<&TipoF> = a
        .iter()
        .map(|e| match &e.tipo {
            TipoF::Lista(x) => &**x,
            t => t,
        })
        .filter(|t| t.sabido())
        .collect();
    if !ts.is_empty() && ts.iter().all(|t| **t == TipoF::Fecha) {
        TipoF::Fecha
    } else if ts.iter().all(|t| **t == TipoF::Num || **t == TipoF::Log) {
        TipoF::Num
    } else {
        TipoF::Desc
    }
}

fn extremo(l: &mut L, max: bool) -> R<Dato> {
    let vs: Vec<Dato> = aplanado(&l.v)
        .into_iter()
        .map(|d| match d {
            Dato::Logico(b) => Dato::Num(if b { Decimal::UNO } else { Decimal::CERO }),
            d => d,
        })
        .collect();
    for d in &vs {
        if !matches!(d, Dato::Vacio | Dato::Num(_) | Dato::Fecha { .. }) {
            return Err(error_de_tipo(
                &l.mensajes(),
                l.f,
                0,
                &TipoF::de(d),
                &l.args[0],
            ));
        }
    }
    Ok(resumenes::extremo(&vs, max, l.c))
}

/// `String.trim()` de Kotlin: quita lo que es `isWhitespace` en los extremos.
fn recortar(s: &str) -> String {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
        .to_string()
}

/// `String.replace(viejo, nuevo)` de Kotlin (con viejo vacio, entre cada
/// unidad UTF-16).
fn reemplazar(s: &str, viejo: &str, nuevo: &str) -> String {
    if !viejo.is_empty() {
        return s.replace(viejo, nuevo);
    }
    let mut r = String::from(nuevo);
    for ch in s.chars() {
        r.push(ch);
        r.push_str(nuevo);
    }
    r
}

/// `n` caracteres (puntos de codigo) desde `desde`.
fn trozo(s: &str, desde: i64, n: i64) -> String {
    let cp = s.chars().count() as i64;
    if desde >= cp || n <= 0 {
        return String::new();
    }
    s.chars()
        .skip(desde as usize)
        .take((cp.min(desde + n) - desde) as usize)
        .collect()
}

fn rellenar(l: &mut L) -> R<Dato> {
    let s = l.txt(0);
    let k = l.entero(1, 0, 1000)?;
    let c = if l.n() > 2 { l.txt(2) } else { " ".into() };
    if c.is_empty() {
        return Err(l.valor("\"\""));
    }
    let falta = k - s.chars().count() as i64;
    if falta <= 0 {
        return Ok(Dato::Txt(s));
    }
    // c.repeat(falta / c.length + 1).take(falta): en unidades UTF-16.
    let cu: Vec<u16> = c.encode_utf16().collect();
    let veces = falta as usize / cu.len() + 1;
    let relleno: Vec<u16> = cu
        .iter()
        .copied()
        .cycle()
        .take((veces * cu.len()).min(falta as usize))
        .collect();
    Ok(Dato::Txt(String::from_utf16_lossy(&relleno) + &s))
}

/// `ChronoUnit.MONTHS.between`.
pub(crate) fn meses_entre(a: &Dia, b: &Dia) -> i64 {
    let p = |d: &Dia| (i64::from(d.anio) * 12 + i64::from(d.mes) - 1) * 32 + i64::from(d.dia);
    (p(b) - p(a)) / 32
}

/// `LocalDate.plusMonths`: el dia se recorta al ultimo del mes.
fn sumar_meses(d: Dia, k: i64) -> Option<Dia> {
    let total = i64::from(d.anio) * 12 + i64::from(d.mes) - 1 + k;
    let anio = i32::try_from(total.div_euclid(12)).ok()?;
    let mes = (total.rem_euclid(12) + 1) as u32;
    Dia::nuevo(anio, mes, d.dia.min(dias_del_mes(anio, mes)))
}

fn mover(l: &mut L, f: fn(Dia, i64) -> Option<Dia>) -> R<Dato> {
    let (ini, fin) = l.fecha(0);
    let k = l.entero(1, -3_650_000, 3_650_000)?;
    let m = |i: Instante| -> R<Instante> {
        match f(i.fecha, k) {
            Some(d) if (1..=9999).contains(&d.anio) => Ok(Instante { fecha: d, ..i }),
            _ => Err(l.valor(k.to_string())),
        }
    };
    let a = m(ini)?;
    let b = match fin {
        Some(x) => Some(m(x)?),
        None => None,
    };
    Ok(fecha_dato(a, b))
}

/// Semana ISO (`IsoFields.WEEK_OF_WEEK_BASED_YEAR`).
pub(crate) fn semana_iso(d: &Dia) -> u32 {
    let dow = i64::from(d.dia_de_la_semana());
    // El jueves de la misma semana decide el anio.
    let jueves = d.mas_dias(4 - dow);
    let primero = Dia::nuevo(jueves.anio, 1, 1).map_or(jueves.ordinal(), |x| x.ordinal());
    ((jueves.ordinal() - primero) / 7 + 1) as u32
}

/// Dias de lunes a viernes entre dos fechas, las dos incluidas (negativo si b < a).
pub(crate) fn laborables(a: &Dia, b: &Dia) -> i64 {
    if b < a {
        return -laborables(b, a);
    }
    let dias = a.dias_hasta(b) + 1;
    let semanas = dias / 7;
    let mut r = semanas * 5;
    let mut d = a.mas_dias(semanas * 7);
    while d <= *b {
        if d.dia_de_la_semana() < 6 {
            r += 1;
        }
        d = d.mas_dias(1);
    }
    r
}

fn elemento(t: &TipoF) -> TipoF {
    match t {
        TipoF::Lista(x) => (**x).clone(),
        TipoF::Filas(_) => TipoF::Txt,
        _ => TipoF::Desc,
    }
}

fn elemento_en(d: &Dato, primero: bool) -> Dato {
    match d {
        Dato::Lista(v) => (if primero { v.first() } else { v.last() })
            .cloned()
            .unwrap_or(Dato::Vacio),
        Dato::Filas(v) => (if primero { v.first() } else { v.last() })
            .map_or(Dato::Vacio, |x| Dato::Txt(x.0.clone())),
        _ => Dato::Vacio,
    }
}

use super::lexico::normalizar;
