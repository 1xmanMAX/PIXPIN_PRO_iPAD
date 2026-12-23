//! **El arbol compilado y su evaluacion** (las clases `Ex` de `Compilador.kt`,
//! `Operadores.kt` y `Funciones.kt`). Cada nodo lleva su posicion, su tipo al
//! compilar y el formato que hereda; evalua sobre una fila.

use std::sync::Arc;

use super::funciones::{self, Funcion, L};
use super::hondura;
use super::nucleo::*;
use super::numeros::{self, Big, Modo};
use super::resumenes;
use super::textos::claves;
use crate::decimal::Decimal;
use crate::fecha::Instante;
use crate::modelo::*;
use crate::servicios::{Dato, ErrorDeFormula};

pub(crate) struct Ex {
    pub desde: i32,
    pub hasta: i32,
    pub tipo: TipoF,
    pub formato: Option<FormatoDeResultado>,
    pub nodo: Nodo,
}

/// La propiedad destino de un resumen o de una funcion de relacion.
pub(crate) struct Destino {
    pub prop: Propiedad,
    pub lector: Arc<Lector>,
}

pub(crate) enum Nodo {
    Constante(Dato),
    /// Un trozo con error: nunca se evalua.
    Hueco,
    Envuelto(Box<Ex>),
    LeerProp {
        lector: Arc<Lector>,
        nombre: String,
    },
    Aritmetico(String, Box<Ex>, Box<Ex>),
    Unir(Box<Ex>, Box<Ex>),
    Logico(bool, Box<Ex>, Box<Ex>),
    No(Box<Ex>),
    Negativo(Box<Ex>),
    Comparacion(String, Box<Ex>, Box<Ex>),
    Llamada {
        f: &'static Funcion,
        args: Vec<Ex>,
    },
    Si(Box<Ex>, Box<Ex>, Box<Ex>),
    SiVacio(Box<Ex>, Box<Ex>),
    YO(bool, Vec<Ex>),
    Elegir(Vec<Ex>),
    Segun(Vec<Ex>),
    Relacional {
        nombre: &'static str,
        rel: Box<Ex>,
        info: Arc<InfoRelacion>,
        destino: Option<Arc<Destino>>,
        extra: Vec<Ex>,
    },
}

impl Ex {
    pub fn new(desde: i32, hasta: i32, tipo: TipoF, nodo: Nodo) -> Ex {
        Ex {
            desde,
            hasta,
            tipo,
            formato: None,
            nodo,
        }
    }

    pub fn constante(v: Dato, desde: i32, hasta: i32) -> Ex {
        Ex::new(desde, hasta, TipoF::de(&v), Nodo::Constante(v))
    }

    pub fn hueco(desde: i32, hasta: i32) -> Ex {
        Ex::new(desde, hasta, TipoF::Desc, Nodo::Hueco)
    }

    pub fn con_formato(mut self, f: Option<FormatoDeResultado>) -> Ex {
        self.formato = f;
        self
    }

    pub fn es_hueco(&self) -> bool {
        matches!(self.nodo, Nodo::Hueco)
    }

    pub fn pos(&self) -> (i32, i32) {
        (self.desde, self.hasta)
    }

    pub fn ev(&self, c: &mut Comun, fila: &Fila, src: &Fuente) -> R<Dato> {
        c.bajar(self.desde, self.hasta)?;
        let r = self.ev_nodo(c, fila, src);
        c.nodos -= 1;
        r
    }

    /// Lo que se anida sin parentesis (hasta doscientos niveles), con la pila
    /// justa: lo demas va en funciones aparte.
    fn ev_nodo(&self, c: &mut Comun, fila: &Fila, src: &Fuente) -> R<Dato> {
        match &self.nodo {
            Nodo::Constante(v) => Ok(v.clone()),
            Nodo::Hueco => Ok(Dato::Vacio),
            Nodo::Envuelto(a) => a.ev(c, fila, src),
            Nodo::LeerProp { lector, .. } => lector.leer(c, fila),
            Nodo::Aritmetico(op, a, b) => {
                let da = a.ev(c, fila, src)?;
                let db = b.ev(c, fila, src)?;
                self.aritmetico(op, (a, da), (b, db), c, src)
            }
            Nodo::Unir(a, b) => {
                let da = a.ev(c, fila, src)?;
                let db = b.ev(c, fila, src)?;
                self.unir((a, da), (b, db), c, src)
            }
            Nodo::Logico(todas, a, b) => {
                let op = if *todas { "y" } else { "o" };
                let va = valor_logico(a, op, c, fila, src)?;
                let r = if *todas {
                    va && valor_logico(b, op, c, fila, src)?
                } else {
                    va || valor_logico(b, op, c, fila, src)?
                };
                Ok(Dato::Logico(r))
            }
            Nodo::No(a) => {
                let d = a.ev(c, fila, src)?;
                self.negar_logico(a, d, c, src)
            }
            Nodo::Negativo(a) => {
                let d = a.ev(c, fila, src)?;
                self.negar(a, d, c, src)
            }
            Nodo::Comparacion(op, a, b) => {
                let da = a.ev(c, fila, src)?;
                let db = b.ev(c, fila, src)?;
                self.comparacion(op, (a, da), (b, db), c, src)
            }
            _ => self.ev_funcion(c, fila, src),
        }
    }

    /// Las funciones: a lo sumo, doce niveles por formula.
    #[inline(never)]
    fn ev_funcion(&self, c: &mut Comun, fila: &Fila, src: &Fuente) -> R<Dato> {
        match &self.nodo {
            Nodo::Llamada { f, args } => {
                let mut vs = Vec::with_capacity(args.len());
                for (i, a) in args.iter().enumerate() {
                    let d = a.ev(c, fila, src)?;
                    let p = f.param(i);
                    if matches!(d, Dato::Vacio) {
                        if !p.vacio_ok {
                            return Ok(Dato::Vacio);
                        }
                    } else if funciones::acepta_dato(&d) & p.acepta == 0 {
                        let m = mensajes(c, src);
                        return Err(funciones::error_de_tipo(&m, f, i, &TipoF::de(&d), a));
                    }
                    vs.push(d);
                }
                c.paso(self.desde, self.hasta)?;
                let mut l = L {
                    c,
                    v: vs,
                    f,
                    args,
                    desde: self.desde,
                    hasta: self.hasta,
                    src,
                };
                (f.imp())(&mut l)
            }
            Nodo::Si(cond, a, b) => match cond.ev(c, fila, src)? {
                Dato::Logico(true) => a.ev(c, fila, src),
                Dato::Logico(false) => b.ev(c, fila, src),
                Dato::Vacio => Ok(Dato::Vacio),
                d => {
                    let f = funciones::buscar("si");
                    Err(funciones::error_de_tipo(
                        &mensajes(c, src),
                        f,
                        0,
                        &TipoF::de(&d),
                        cond,
                    ))
                }
            },
            Nodo::SiVacio(a, b) => {
                let d = a.ev(c, fila, src)?;
                if es_vacio(&d) {
                    b.ev(c, fila, src)
                } else {
                    Ok(d)
                }
            }
            Nodo::YO(todas, args) => {
                let op = if *todas { "y" } else { "o" };
                for a in args {
                    let v = valor_logico(a, op, c, fila, src)?;
                    if *todas && !v {
                        return Ok(Dato::Logico(false));
                    }
                    if !*todas && v {
                        return Ok(Dato::Logico(true));
                    }
                }
                Ok(Dato::Logico(*todas))
            }
            Nodo::Elegir(args) => {
                let d = args[0].ev(c, fila, src)?;
                if matches!(d, Dato::Vacio) {
                    return Ok(Dato::Vacio);
                }
                let Dato::Num(n) = &d else {
                    let f = funciones::buscar("elegir");
                    return Err(funciones::error_de_tipo(
                        &mensajes(c, src),
                        f,
                        0,
                        &TipoF::de(&d),
                        &args[0],
                    ));
                };
                if *n < Decimal::UNO || *n >= Decimal::de_entero(args.len() as i64) {
                    return Ok(Dato::Vacio);
                }
                // toInt(): trunca.
                let k = numeros::con_escala(&Big::de(n), 0, Modo::Suelo)
                    .a_i64()
                    .unwrap_or(0) as usize;
                args[k].ev(c, fila, src)
            }
            Nodo::Segun(args) => {
                let x = args[0].ev(c, fila, src)?;
                let mut i = 1;
                while i + 1 < args.len() {
                    let caso = args[i].ev(c, fila, src)?;
                    if iguales(&x, &caso, &c.zona) {
                        return args[i + 1].ev(c, fila, src);
                    }
                    i += 2;
                }
                if i < args.len() {
                    args[i].ev(c, fila, src)
                } else {
                    Ok(Dato::Vacio)
                }
            }
            Nodo::Relacional {
                nombre,
                rel,
                info,
                destino,
                extra,
            } => self.relacional(nombre, rel, info, destino.as_deref(), extra, c, fila, src),
            // Lo de `ev_nodo`.
            _ => Ok(Dato::Vacio),
        }
    }

    #[inline(never)]
    fn unir(&self, (a, da): (&Ex, Dato), (b, db): (&Ex, Dato), c: &Comun, src: &Fuente) -> R<Dato> {
        let x = a_texto(&da, c.motor);
        let y = a_texto(&db, c.motor);
        match (x, y) {
            (Some(x), Some(y)) => Ok(Dato::Txt(x + &y)),
            (x, y) => Err(mensajes(c, src).operar(
                "&",
                a.pos(),
                &TipoF::de(&da),
                x.is_none(),
                b.pos(),
                &TipoF::de(&db),
                y.is_none(),
                self.desde,
                self.hasta,
            )),
        }
    }

    #[inline(never)]
    fn negar_logico(&self, a: &Ex, d: Dato, c: &Comun, src: &Fuente) -> R<Dato> {
        match d {
            Dato::Logico(v) => Ok(Dato::Logico(!v)),
            Dato::Vacio => Ok(Dato::Logico(true)),
            d => Err(error_logico(c, src, a, "no", &d)),
        }
    }

    #[inline(never)]
    fn negar(&self, a: &Ex, d: Dato, c: &Comun, src: &Fuente) -> R<Dato> {
        if matches!(d, Dato::Vacio) {
            return Ok(Dato::Vacio);
        }
        match numero(&d) {
            Some(n) => normal(&Big::de(&n).neg(), Some(c), self.desde, self.hasta),
            None => {
                let m = mensajes(c, src);
                let f = m.frase(&TipoF::de(&d), a.desde, a.hasta);
                Err(m.error(
                    "E-TIPO",
                    self.desde,
                    self.hasta,
                    claves::TIPO_SIGNO,
                    &[f.into()],
                ))
            }
        }
    }

    // Fuera de `ev_nodo` y con los datos ya evaluados: asi cada nivel de la
    // formula gasta poca pila.
    #[inline(never)]
    fn aritmetico(
        &self,
        op: &str,
        (a, da): (&Ex, Dato),
        (b, db): (&Ex, Dato),
        c: &Comun,
        src: &Fuente,
    ) -> R<Dato> {
        let suma = op == "+" || op == "-";
        let x =
            numero(&da).or_else(|| (matches!(da, Dato::Vacio) && suma).then_some(Decimal::CERO));
        let y =
            numero(&db).or_else(|| (matches!(db, Dato::Vacio) && suma).then_some(Decimal::CERO));
        let (Some(x), Some(y)) = (x, y) else {
            let mal_a = !matches!(da, Dato::Vacio) && numero(&da).is_none();
            let mal_b = !matches!(db, Dato::Vacio) && numero(&db).is_none();
            if mal_a || mal_b {
                return Err(mensajes(c, src).operar(
                    op,
                    a.pos(),
                    &TipoF::de(&da),
                    mal_a,
                    b.pos(),
                    &TipoF::de(&db),
                    mal_b,
                    self.desde,
                    self.hasta,
                ));
            }
            return Ok(Dato::Vacio);
        };
        let (bx, by) = (Big::de(&x), Big::de(&y));
        let (d, h) = (self.desde, self.hasta);
        match op {
            "+" => normal(&numeros::sumar(&bx, &by), Some(c), d, h),
            "-" => normal(&numeros::restar(&bx, &by), Some(c), d, h),
            "*" => normal(&numeros::multiplicar(&bx, &by), Some(c), d, h),
            "/" => {
                if by.es_cero() {
                    return Err(div0(c, d, h));
                }
                normal(
                    &numeros::dividir(&bx, &by, 20, Modo::MitadPar),
                    Some(c),
                    d,
                    h,
                )
            }
            "%" => {
                if by.es_cero() {
                    return Err(div0(c, d, h));
                }
                normal(&resto(&bx, &by), Some(c), d, h)
            }
            _ => potencia(&x, &y, c, d, h, "^"),
        }
    }

    #[inline(never)]
    fn comparacion(
        &self,
        op: &str,
        (a, da): (&Ex, Dato),
        (b, db): (&Ex, Dato),
        c: &Comun,
        src: &Fuente,
    ) -> R<Dato> {
        let tipo = |c: &Comun| {
            let ta = TipoF::de(&da);
            let tb = TipoF::de(&db);
            mensajes(c, src).operar(
                op,
                a.pos(),
                &ta,
                ta != TipoF::Num,
                b.pos(),
                &tb,
                tb != TipoF::Num,
                self.desde,
                self.hasta,
            )
        };
        if op == "=" || op == "≠" {
            if !es_vacio(&da) && !es_vacio(&db) && !comparables(&da, &db) {
                return Err(tipo(c));
            }
            let ig = iguales(&da, &db, &c.zona);
            return Ok(Dato::Logico(if op == "=" { ig } else { !ig }));
        }
        if es_vacio(&da) || es_vacio(&db) {
            return Ok(Dato::Vacio);
        }
        let Some(k) = comparar(&da, &db, &c.zona) else {
            return Err(tipo(c));
        };
        Ok(Dato::Logico(match op {
            "<" => k < 0,
            "<=" => k <= 0,
            ">" => k > 0,
            _ => k >= 0,
        }))
    }

    #[allow(clippy::too_many_arguments)]
    fn relacional(
        &self,
        nombre: &str,
        rel: &Ex,
        info: &InfoRelacion,
        destino: Option<&Destino>,
        extra: &[Ex],
        c: &mut Comun,
        fila: &Fila,
        src: &Fuente,
    ) -> R<Dato> {
        let d = rel.ev(c, fila, src)?;
        let Dato::Filas(ids) = d else {
            return Ok(if nombre == "contar" {
                Dato::Num(Decimal::CERO)
            } else {
                Dato::Vacio
            });
        };
        let inst = c.instantanea(&info.destino);
        let mut filas: Vec<&Fila> = Vec::new();
        if let Some(inst) = &inst {
            for id in &ids {
                c.paso(self.desde, self.hasta)?;
                if let Some(f) = inst.fila(id) {
                    filas.push(f);
                }
            }
        }
        if nombre == "contar" {
            let n = if inst.is_none() {
                ids.len()
            } else {
                filas.len()
            };
            return Ok(num_entero(n as i64));
        }
        let (dd, hh) = (self.desde, self.hasta);
        match nombre {
            "relacion" => {
                let vs = resumenes::valores(&filas, destino, c)?;
                let l: Vec<Dato> = aplanado(&vs).into_iter().filter(|x| !es_vacio(x)).collect();
                Ok(if l.is_empty() {
                    Dato::Vacio
                } else {
                    Dato::Lista(l)
                })
            }
            "suma_de" => resumenes::calcular(FuncionResumen::Suma, &filas, destino, c, dd, hh),
            "media_de" => resumenes::calcular(FuncionResumen::Media, &filas, destino, c, dd, hh),
            "min_de" => resumenes::calcular(FuncionResumen::Min, &filas, destino, c, dd, hh),
            "max_de" => resumenes::calcular(FuncionResumen::Max, &filas, destino, c, dd, hh),
            "pct_marcadas" => {
                resumenes::calcular(FuncionResumen::PctMarcadas, &filas, destino, c, dd, hh)
            }
            "contar_si" => {
                let buscado = extra[0].ev(c, fila, src)?;
                let vs = resumenes::valores(&filas, destino, c)?;
                let z = &c.zona;
                let n = vs
                    .iter()
                    .filter(|v| match v {
                        Dato::Lista(l) if !matches!(buscado, Dato::Lista(_)) => {
                            l.iter().any(|x| iguales(x, &buscado, z))
                        }
                        _ => iguales(v, &buscado, z),
                    })
                    .count();
                Ok(num_entero(n as i64))
            }
            _ => {
                // unir_de
                let sep = match extra.first() {
                    Some(e) => {
                        let d = e.ev(c, fila, src)?;
                        a_texto(&d, c.motor).unwrap_or_else(|| ", ".into())
                    }
                    None => ", ".into(),
                };
                let vs = resumenes::valores(&filas, destino, c)?;
                let partes: Vec<Dato> =
                    aplanado(&vs).into_iter().filter(|x| !es_vacio(x)).collect();
                if partes.is_empty() {
                    return Ok(Dato::Vacio);
                }
                let hoy = c.hoy;
                Ok(Dato::Txt(
                    partes
                        .iter()
                        .map(|p| mostrar(p, c.motor, &hoy))
                        .collect::<Vec<_>>()
                        .join(&sep),
                ))
            }
        }
    }
}

pub(crate) fn mensajes<'a>(c: &'a Comun, src: &'a Fuente) -> Mensajes<'a> {
    Mensajes {
        textos: c.textos(),
        fuente: src,
    }
}

fn valor_logico(x: &Ex, op: &str, c: &mut Comun, fila: &Fila, src: &Fuente) -> R<bool> {
    match x.ev(c, fila, src)? {
        Dato::Logico(v) => Ok(v),
        Dato::Vacio => Ok(false),
        d => Err(error_logico(c, src, x, op, &d)),
    }
}

fn error_logico(c: &Comun, src: &Fuente, x: &Ex, op: &str, d: &Dato) -> ErrorDeFormula {
    let m = mensajes(c, src);
    let f = m.frase(&TipoF::de(d), x.desde, x.hasta);
    m.error(
        "E-TIPO",
        x.desde,
        x.hasta,
        claves::TIPO_LOGICO,
        &[op.into(), f.into()],
    )
}

pub(crate) fn div0(c: &Comun, desde: i32, hasta: i32) -> ErrorDeFormula {
    ErrorDeFormula {
        codigo: "E-DIV0".into(),
        mensaje: c.textos().texto(claves::DIV0, &[]),
        desde,
        hasta,
    }
}

/// Numero de un dato: los logicos cuentan 1 y 0.
pub(crate) fn numero(d: &Dato) -> Option<Decimal> {
    match d {
        Dato::Num(n) => Some(*n),
        Dato::Logico(b) => Some(if *b { Decimal::UNO } else { Decimal::CERO }),
        _ => None,
    }
}

/// a mod b con el signo del divisor (como resto()).
pub(crate) fn resto(a: &Big, b: &Big) -> Big {
    let r = numeros::resto_truncado(a, b);
    if r.signo() != 0 && r.signo() != b.signo() {
        numeros::sumar(&r, b)
    } else {
        r
    }
}

/// `potencia()` y `^`.
pub(crate) fn potencia(
    x: &Decimal,
    y: &Decimal,
    c: &Comun,
    desde: i32,
    hasta: i32,
    nombre: &str,
) -> R<Dato> {
    let bx = Big::de(x);
    let by = Big::de(y);
    if es_entero(y) && y.abs() <= Decimal::de_entero(9999) {
        let n = by.a_i64().unwrap_or(0);
        if x.signo() == 0 && n < 0 {
            return Err(div0(c, desde, hasta));
        }
        // Antes de elevar: si el resultado va a pasar de 10^36, no hace falta calcularlo.
        let enteras = i64::from(bx.cifras()) - bx.escala;
        if bx.abs().comparar(&Big::entero(1)) == std::cmp::Ordering::Greater
            && n > 0
            && enteras * n > 40
        {
            return normal(&Big::entero(10).mover_derecha(39), Some(c), desde, hasta);
        }
        let r = if n >= 0 {
            numeros::potencia_mc(&bx, n as u32, 20)
        } else {
            let p = numeros::potencia_mc(&bx, (-n) as u32, 20);
            numeros::dividir(&Big::entero(1), &p, 20, Modo::MitadPar)
        };
        return normal(&r, Some(c), desde, hasta);
    }
    let d = bx.a_f64().powf(by.a_f64());
    if !d.is_finite() {
        return Err(ErrorDeFormula {
            codigo: "E-VALOR".into(),
            mensaje: c.textos().texto(
                claves::VALOR,
                &[
                    nombre.into(),
                    c.motor.formateador.cifras(x, None, false).into(),
                ],
            ),
            desde,
            hasta,
        });
    }
    normal(
        &numeros::redondear(&Big::de_f64(d), 18, Modo::MitadPar),
        Some(c),
        desde,
        hasta,
    )
}

// ─────────────────────────────── Lectores (§7.2) ───────────────────────────────

/// Lee el valor de una propiedad en una fila.
pub(crate) enum Lector {
    Nada,
    Texto(IdProp),
    Lugar(IdProp),
    Numero(IdProp),
    Ident(IdProp),
    Opcion(IdProp, Vec<(IdOpcion, String)>),
    Multi(IdProp, Vec<(IdOpcion, String)>),
    Persona(IdProp),
    Casilla(IdProp),
    Fecha(IdProp),
    Archivos(IdProp),
    Creado,
    Editado,
    CreadoPor,
    EditadoPor,
    /// Una formula de la base: se evalua sobre la fila, una sola vez por llamada.
    Formula {
        prop: IdProp,
        raiz: Option<Arc<Ex>>,
        fuente: Arc<Fuente>,
    },
    Relacion(Arc<InfoRelacion>),
    Resumen {
        propiedad: Option<IdProp>,
        funcion: FuncionResumen,
        filtro: Option<Filtro>,
        rel: Arc<InfoRelacion>,
        destino: Option<Arc<Destino>>,
        esquema: Option<Arc<Vec<Propiedad>>>,
    },
}

fn texto_o_vacio(s: &str) -> Dato {
    if s.chars().all(char::is_whitespace) {
        Dato::Vacio
    } else {
        Dato::Txt(s.to_string())
    }
}

impl Lector {
    pub fn leer(&self, c: &mut Comun, fila: &Fila) -> R<Dato> {
        let v = |id: &IdProp| fila.valores.get(id);
        Ok(match self {
            Lector::Nada => Dato::Vacio,
            Lector::Texto(id) => match v(id) {
                Some(Valor::Texto(t)) => texto_o_vacio(t),
                _ => Dato::Vacio,
            },
            Lector::Lugar(id) => match v(id) {
                Some(Valor::Texto(t)) => texto_o_vacio(&crate::lugar::LugarDeMapa::de(t).visible()),
                _ => Dato::Vacio,
            },
            Lector::Numero(id) => match v(id) {
                Some(Valor::Numero(n)) => Dato::Num(*n),
                _ => Dato::Vacio,
            },
            Lector::Ident(id) => match v(id) {
                Some(Valor::Ident(n)) => num_entero(*n),
                _ => Dato::Vacio,
            },
            Lector::Opcion(id, nombres) => match v(id) {
                Some(Valor::Opcion(o)) => nombres
                    .iter()
                    .find(|(x, _)| x == o)
                    .map_or(Dato::Vacio, |(_, n)| texto_o_vacio(n)),
                _ => Dato::Vacio,
            },
            Lector::Multi(id, vivas) => match v(id) {
                Some(Valor::Opciones(ids)) => {
                    let l: Vec<Dato> = vivas
                        .iter()
                        .filter(|(x, _)| ids.contains(x))
                        .map(|(_, n)| Dato::Txt(n.clone()))
                        .collect();
                    if l.is_empty() {
                        Dato::Vacio
                    } else {
                        Dato::Lista(l)
                    }
                }
                _ => Dato::Vacio,
            },
            Lector::Persona(id) => {
                let l: Vec<Dato> = match v(id) {
                    Some(Valor::Personas(p)) => {
                        p.iter().map(|x| Dato::Txt(x.nombre.clone())).collect()
                    }
                    _ => Vec::new(),
                };
                if l.is_empty() {
                    Dato::Vacio
                } else {
                    Dato::Lista(l)
                }
            }
            Lector::Casilla(id) => Dato::Logico(matches!(v(id), Some(Valor::Casilla(true)))),
            Lector::Fecha(id) => match v(id) {
                Some(Valor::Fecha { inicio, fin }) => Dato::Fecha {
                    inicio: inicio.clone(),
                    fin: fin.clone(),
                },
                _ => Dato::Vacio,
            },
            Lector::Archivos(id) => num_entero(match v(id) {
                Some(Valor::Archivos(l)) => l.len() as i64,
                _ => 0,
            }),
            Lector::Creado => de_ms(fila.meta.creado, c),
            Lector::Editado => de_ms(fila.meta.editado, c),
            Lector::CreadoPor => persona(fila.meta.creado_por.as_deref()),
            Lector::EditadoPor => persona(fila.meta.editado_por.as_deref()),
            Lector::Formula { prop, raiz, fuente } => {
                let Some(r) = raiz else {
                    return Ok(Dato::Vacio);
                };
                let k = (prop.clone(), fila.id.clone(), fila.base.clone());
                if let Some(d) = c.memo.get(&k) {
                    return Ok(d.clone());
                }
                let d = r.ev(c, fila, fuente)?;
                c.memo.insert(k, d.clone());
                d
            }
            Lector::Relacion(rel) => Dato::Filas(resumenes::ids(c, fila, rel)),
            Lector::Resumen {
                propiedad,
                funcion,
                filtro,
                rel,
                destino,
                esquema,
            } => {
                // Con el filtro: dos rollups iguales salvo en el no son el
                // mismo numero.
                let clave = format!(
                    "\u{0}r:{}:{}:{}:{}",
                    rel.prop,
                    propiedad.as_ref().map_or("", |p| p.as_str()),
                    funcion.nombre(),
                    filtro.as_ref().map_or(String::new(), |f| format!("{f:?}"))
                );
                let k = (IdProp::new(clave), fila.id.clone(), fila.base.clone());
                if let Some(d) = c.memo.get(&k) {
                    return Ok(d.clone());
                }
                let inst = c.instantanea(&rel.destino);
                let mut filas = resumenes::filas(c, fila, rel, inst.as_deref())?;
                if let (Some(filtro), Some(esquema)) = (filtro, esquema)
                    && !filas.is_empty()
                {
                    // Las bases que mire el filtro tambien cuentan para saber
                    // si este resultado sigue valiendo.
                    let (ctx, miradas) = c.ctx.apuntando();
                    filas = hondura::dentro(c.nodos, || {
                        c.motor.filtrar(filtro, &rel.destino, esquema, filas, &ctx)
                    });
                    c.apuntar(&miradas);
                    if let Some(e) = hondura::roto() {
                        return Err(e);
                    }
                }
                let d = resumenes::calcular(*funcion, &filas, destino.as_deref(), c, -1, -1)?;
                c.memo.insert(k, d.clone());
                d
            }
        })
    }
}

fn de_ms(ms: i64, c: &Comun) -> Dato {
    if ms <= 0 {
        return Dato::Vacio;
    }
    let (dia, hora) = c.zona.local(ms.div_euclid(1000));
    Dato::Fecha {
        inicio: Instante::con_hora(dia, hora, Some(&c.zona.id)),
        fin: None,
    }
}

fn persona(id: Option<&str>) -> Dato {
    match id {
        Some(i) => {
            let r = i.split_once(':').map_or(i, |(_, r)| r);
            if r.chars().all(char::is_whitespace) {
                Dato::Vacio
            } else {
                Dato::Txt(r.to_string())
            }
        }
        None => Dato::Vacio,
    }
}
