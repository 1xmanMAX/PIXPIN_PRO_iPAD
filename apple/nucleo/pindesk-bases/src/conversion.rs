//! **Conversion entre tipos** (§3.1; `Conversion.kt`): pura, un valor cada
//! vez ([`convertir`]) o una columna entera ([`columna`], que crea las
//! opciones que hagan falta). Nunca se pierde nada: lo que no se puede
//! convertir va a «(antes) Nombre». Tambien [`LectorDeTexto`]: leer numeros
//! y fechas escritos a mano.

use std::collections::{HashMap, HashSet};

use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::formateador::{Formateador, Regional};
use crate::ids;
use crate::lugar::LugarDeMapa;
use crate::modelo::*;
use crate::orden;
use crate::servicios::{CambioEsquema, Dato, Operacion};
use crate::validacion::{self, ContextoDeValidacion, Validacion};

/// Minusculas y sin tildes (`sinAcentos` de Android), para comparar nombres.
pub fn sin_acentos(texto: &str) -> String {
    texto
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            otro => otro,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EstadoConversion {
    Convertido,
    SinConvertir,
    Vacio,
}

/// Lo que da [`convertir`] para un valor: el nuevo (nulo si queda vacio) y,
/// si algo no cabe, el texto para «(antes) Nombre». Con `Convertido` tambien
/// puede haber `antes` (quitar el rango de una fecha guarda el fin).
#[derive(Clone, Debug, PartialEq)]
pub struct ResultadoConversion {
    pub estado: EstadoConversion,
    pub valor: Option<Valor>,
    pub antes: Option<String>,
}

impl ResultadoConversion {
    pub const VACIO: ResultadoConversion = ResultadoConversion {
        estado: EstadoConversion::Vacio,
        valor: None,
        antes: None,
    };

    pub fn sin(antes: &str) -> ResultadoConversion {
        ResultadoConversion {
            estado: EstadoConversion::SinConvertir,
            valor: None,
            antes: Some(antes.to_string()),
        }
    }

    pub fn ok(v: Option<Valor>, antes: Option<String>) -> ResultadoConversion {
        ResultadoConversion {
            estado: EstadoConversion::Convertido,
            valor: v,
            antes,
        }
    }
}

type PersonaPorNombre<'a> = Box<dyn Fn(&str) -> Option<RefPersona> + 'a>;
type FilaPorTitulo<'a> = Box<dyn Fn(&str) -> Option<IdFila> + 'a>;
type TituloDe<'a> = Box<dyn Fn(&IdFila) -> Option<String> + 'a>;

/// Lo que la conversion necesita de fuera: buscar personas en el directorio
/// (si no esta, `nom:<texto>`), filas por titulo en el destino de una
/// relacion y el titulo de una fila relacionada del origen.
pub struct ContextoDeConversion<'a> {
    pub base: IdBase,
    pub formateador: Formateador,
    pub hoy: Dia,
    /// La zona del aparato (IANA).
    pub zona: String,
    pub persona_por_nombre: PersonaPorNombre<'a>,
    pub fila_por_titulo: FilaPorTitulo<'a>,
    pub titulo_de: TituloDe<'a>,
}

impl<'a> ContextoDeConversion<'a> {
    pub fn nuevo(base: IdBase, hoy: Dia, zona: &str) -> Self {
        ContextoDeConversion {
            base,
            formateador: Formateador::default(),
            hoy,
            zona: zona.to_string(),
            persona_por_nombre: Box::new(|_| None),
            fila_por_titulo: Box::new(|_| None),
            titulo_de: Box::new(|_| None),
        }
    }
}

/// Recuento y resultado de convertir una columna entera (se ensenia antes
/// de cambiar). `cancelada`: mas de 500 opciones distintas.
#[derive(Clone, Debug, PartialEq)]
pub struct ConversionDeColumna {
    pub config: ConfigProp,
    pub resultados: Vec<(IdFila, ResultadoConversion)>,
    pub cancelada: bool,
}

impl ConversionDeColumna {
    fn cuenta(&self, e: EstadoConversion) -> usize {
        self.resultados
            .iter()
            .filter(|(_, r)| r.estado == e)
            .count()
    }
    pub fn convertidos(&self) -> usize {
        self.cuenta(EstadoConversion::Convertido)
    }
    pub fn sin_convertir(&self) -> usize {
        self.cuenta(EstadoConversion::SinConvertir)
    }
    pub fn vacios(&self) -> usize {
        self.cuenta(EstadoConversion::Vacio)
    }
    /// Los que se convierten, pero cambian: el original queda en «(antes)».
    pub fn cambiados(&self) -> usize {
        self.con_antes().saturating_sub(self.sin_convertir())
    }
    /// Filas que dejan algo en «(antes)».
    pub fn con_antes(&self) -> usize {
        self.resultados
            .iter()
            .filter(|(_, r)| r.antes.is_some())
            .count()
    }
    pub fn resultado(&self, f: &IdFila) -> Option<&ResultadoConversion> {
        self.resultados
            .iter()
            .find(|(id, _)| id == f)
            .map(|(_, r)| r)
    }
}

pub const OPCIONES_MAXIMAS: usize = 500;

const TEXTOS: [TipoProp; 6] = [
    TipoProp::Titulo,
    TipoProp::Texto,
    TipoProp::Url,
    TipoProp::Correo,
    TipoProp::Telefono,
    TipoProp::Lugar,
];

fn ok(v: Valor) -> ResultadoConversion {
    ResultadoConversion::ok(Some(v), None)
}

/// Convierte un valor guardado de la propiedad `de` al tipo `a` con
/// `config_destino`.
pub fn convertir(
    valor: Option<&Valor>,
    de: &Propiedad,
    a: TipoProp,
    config_destino: &ConfigProp,
    ctx: &ContextoDeConversion,
) -> ResultadoConversion {
    let Some(valor) = valor else {
        return ResultadoConversion::VACIO;
    };
    if es_vacio(valor) {
        return ResultadoConversion::VACIO;
    }
    let antes = texto(de, valor, ctx);
    if a.es_calculado() {
        return ResultadoConversion::sin(&antes);
    }
    let destino = Propiedad::nueva(
        de.id.clone(),
        &de.nombre,
        a,
        config_destino.clone(),
        de.orden.clone(),
    );
    let r = candidato(valor, de, &destino, &antes, ctx);
    if r.estado != EstadoConversion::Convertido || r.valor.is_none() {
        return r;
    }
    let mut cv = ContextoDeValidacion::nuevo(ctx.base.clone());
    cv.zona = ctx.zona.clone();
    cv.permitir_id = true;
    match validacion::validar(&destino, r.valor.as_ref(), &cv) {
        Validacion::Ok { valor: None, .. } => ResultadoConversion {
            estado: EstadoConversion::Vacio,
            valor: None,
            antes: r.antes,
        },
        Validacion::Ok { valor: Some(v), .. } => ResultadoConversion {
            valor: Some(v),
            ..r
        },
        Validacion::Rechazo(_) => ResultadoConversion::sin(&antes),
    }
}

/// **Materializar** un calculado: se guarda una copia del valor de ahora.
pub fn materializar(
    d: &Dato,
    de: &Propiedad,
    a: TipoProp,
    config_destino: &ConfigProp,
    ctx: &ContextoDeConversion,
) -> ResultadoConversion {
    let fmt = &ctx.formateador;
    let (tipo, v) = match d {
        Dato::Num(n) => (TipoProp::Numero, Valor::Numero(*n)),
        Dato::Txt(t) => (TipoProp::Texto, Valor::Texto(t.clone())),
        Dato::Fecha { inicio, fin } => (
            TipoProp::Fecha,
            Valor::Fecha {
                inicio: inicio.clone(),
                fin: fin.clone(),
            },
        ),
        Dato::Logico(b) => (TipoProp::Casilla, Valor::Casilla(*b)),
        Dato::Lista(_) => (TipoProp::Texto, Valor::Texto(fmt.dato(d, None, &ctx.hoy))),
        Dato::Vacio | Dato::Error(_) | Dato::Filas(_) => return ResultadoConversion::VACIO,
    };
    if matches!(
        a,
        TipoProp::Multi
            | TipoProp::Persona
            | TipoProp::Relacion
            | TipoProp::Url
            | TipoProp::Correo
            | TipoProp::Telefono
    ) {
        return if es_vacio(&v) {
            ResultadoConversion::VACIO
        } else {
            ResultadoConversion::sin(&fmt.dato(d, None, &ctx.hoy))
        };
    }
    let cfg = if tipo == TipoProp::Fecha {
        ConfigProp::fecha(true, true)
    } else {
        ConfigProp::Ninguna
    };
    let origen = Propiedad::nueva(de.id.clone(), &de.nombre, tipo, cfg, de.orden.clone());
    convertir(Some(&v), &origen, a, config_destino, ctx)
}

fn es_vacio(v: &Valor) -> bool {
    match v {
        Valor::Texto(t) => t.trim().is_empty(),
        Valor::Opciones(i) => i.is_empty(),
        Valor::Personas(l) => l.is_empty(),
        Valor::Archivos(l) => l.is_empty(),
        Valor::Relacion(f) => f.is_empty(),
        // «No» es un valor al convertir (opciones «Si» y «No»).
        _ => false,
    }
}

/// El valor en texto, como se guardaria en «(antes)».
pub fn texto(de: &Propiedad, v: &Valor, ctx: &ContextoDeConversion) -> String {
    let fmt = &ctx.formateador;
    match v {
        Valor::Texto(t) => t.clone(),
        Valor::Fecha { inicio, fin } => {
            let cfg = match &de.config {
                ConfigProp::Fecha {
                    con_hora, rango, ..
                } => ConfigProp::Fecha {
                    con_hora: *con_hora,
                    rango: *rango,
                    formato: FormatoFecha::Iso,
                },
                _ => ConfigProp::Fecha {
                    con_hora: true,
                    rango: true,
                    formato: FormatoFecha::Iso,
                },
            };
            fmt.fecha(inicio, fin.as_ref(), Some(&cfg), &ctx.hoy)
        }
        Valor::Numero(n) => n.canonico().texto_plano(),
        Valor::Archivos(l) => l
            .iter()
            .map(|a| match a {
                RefArchivo::Mensaje(uid, _) => format!("msg:{uid}"),
                RefArchivo::Enlace(url) => url.clone(),
            })
            .collect::<Vec<_>>()
            .join(", "),
        Valor::Relacion(f) => f
            .iter()
            .map(|x| (ctx.titulo_de)(x).unwrap_or_else(|| x.as_str().to_string()))
            .collect::<Vec<_>>()
            .join(", "),
        _ => fmt.valor(de, Some(v), &ctx.hoy, &|f| (ctx.titulo_de)(f)),
    }
}

fn opcion_por_nombre<'c>(cfg: &'c ConfigProp, nombre: &str) -> Option<&'c Opcion> {
    let n = sin_acentos(nombre.trim());
    cfg.opciones()?
        .vivas()
        .into_iter()
        .find(|o| sin_acentos(o.nombre.trim()) == n)
}

fn opcion_o_sin(cfg: &ConfigProp, nombre: &str, antes: &str) -> ResultadoConversion {
    opcion_por_nombre(cfg, nombre).map_or_else(
        || ResultadoConversion::sin(antes),
        |o| ok(Valor::Opcion(o.id.clone())),
    )
}

fn opciones_por_nombres(cfg: &ConfigProp, nombres: &[String], antes: &str) -> ResultadoConversion {
    let mut ids = std::collections::BTreeSet::new();
    for n in nombres {
        match opcion_por_nombre(cfg, n) {
            Some(o) => ids.insert(o.id.clone()),
            None => return ResultadoConversion::sin(antes),
        };
    }
    ok(Valor::Opciones(ids))
}

fn trozos(s: &str) -> Vec<String> {
    s.split([',', ';'])
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .map(String::from)
        .collect()
}

/// Nombres de un valor con varios elementos, para pasarlos a otro tipo.
fn nombres(de: &Propiedad, v: &Valor, ctx: &ContextoDeConversion) -> Vec<String> {
    match v {
        Valor::Opcion(id) => de
            .opciones()
            .and_then(|o| o.opcion(id))
            .map(|o| vec![o.nombre.clone()])
            .unwrap_or_default(),
        Valor::Opciones(ids) => de
            .opciones()
            .map(|o| {
                o.vivas()
                    .into_iter()
                    .filter(|x| ids.contains(&x.id))
                    .map(|x| x.nombre.clone())
                    .collect()
            })
            .unwrap_or_default(),
        Valor::Personas(l) => l.iter().map(|p| p.nombre.clone()).collect(),
        Valor::Relacion(f) => f
            .iter()
            .map(|x| (ctx.titulo_de)(x).unwrap_or_else(|| x.as_str().to_string()))
            .collect(),
        Valor::Texto(t) if de.tipo == TipoProp::Lugar => vec![LugarDeMapa::de(t).visible()],
        Valor::Texto(t) => vec![t.trim().to_string()],
        _ => vec![texto(de, v, ctx)],
    }
}

fn tiene_opcion(cfg: &ConfigProp, id: &IdOpcion) -> bool {
    cfg.opciones().and_then(|o| o.opcion(id)).is_some()
}

fn candidato(
    v: &Valor,
    de: &Propiedad,
    destino: &Propiedad,
    antes: &str,
    ctx: &ContextoDeConversion,
) -> ResultadoConversion {
    let a = destino.tipo;
    let cfg = &destino.config;
    let fmt = &ctx.formateador;
    let desde = if TEXTOS.contains(&de.tipo) {
        TipoProp::Texto
    } else {
        de.tipo
    };
    let sin = || ResultadoConversion::sin(antes);
    let desde_texto = |t: &str| de_texto(t, destino, antes, ctx);
    let cfg_num = matches!(de.config, ConfigProp::Numero { .. }).then_some(&de.config);
    let con_texto = matches!(a, TipoProp::Texto | TipoProp::Titulo);
    let a_seleccion = matches!(a, TipoProp::Seleccion | TipoProp::Estado);

    match desde {
        TipoProp::Texto => match v {
            // Un lugar pasa entero a otro texto; a una opcion, una persona o
            // una relacion, por su nombre.
            Valor::Texto(t) if de.tipo == TipoProp::Lugar && !TEXTOS.contains(&a) => {
                desde_texto(&LugarDeMapa::de(t).visible())
            }
            Valor::Texto(t) => desde_texto(t),
            _ => sin(),
        },
        TipoProp::Numero => {
            let Valor::Numero(n) = v else { return sin() };
            match a {
                _ if TEXTOS.contains(&a) => {
                    if con_texto {
                        ok(Valor::Texto(fmt.numero(n, cfg_num)))
                    } else {
                        desde_texto(&n.canonico().texto_plano())
                    }
                }
                TipoProp::Numero => ok(v.clone()),
                TipoProp::Seleccion | TipoProp::Estado => {
                    opcion_o_sin(cfg, &fmt.numero(n, cfg_num), antes)
                }
                TipoProp::Multi => opcion_por_nombre(cfg, &fmt.numero(n, cfg_num))
                    .map_or_else(sin, |o| ok(Valor::Opciones([o.id.clone()].into()))),
                TipoProp::Casilla => {
                    ResultadoConversion::ok((n.signo() != 0).then_some(Valor::Casilla(true)), None)
                }
                // FECHA: sin conversion directa (aviso); PERSONA, RELACION, ARCHIVOS, ID: no.
                _ => sin(),
            }
        }
        TipoProp::Seleccion | TipoProp::Estado => {
            let Valor::Opcion(id) = v else { return sin() };
            let Some(nombre) = de
                .opciones()
                .and_then(|o| o.opcion(id))
                .map(|o| o.nombre.clone())
            else {
                return sin();
            };
            match a {
                TipoProp::Seleccion | TipoProp::Estado => {
                    if tiene_opcion(cfg, id) {
                        ok(v.clone())
                    } else {
                        opcion_o_sin(cfg, &nombre, antes)
                    }
                }
                TipoProp::Multi => {
                    if tiene_opcion(cfg, id) {
                        ok(Valor::Opciones([id.clone()].into()))
                    } else {
                        opcion_por_nombre(cfg, &nombre)
                            .map_or_else(sin, |o| ok(Valor::Opciones([o.id.clone()].into())))
                    }
                }
                TipoProp::Archivos | TipoProp::Id => sin(),
                // Texto, numero, fecha, casilla, URL…, persona y relacion «se leen del nombre».
                _ => desde_texto(&nombre),
            }
        }
        TipoProp::Multi => {
            let Valor::Opciones(ids) = v else {
                return sin();
            };
            let vivas: Vec<&Opcion> = de
                .opciones()
                .map(|o| {
                    o.vivas()
                        .into_iter()
                        .filter(|x| ids.contains(&x.id))
                        .collect()
                })
                .unwrap_or_default();
            let nombres: Vec<String> = vivas.iter().map(|o| o.nombre.clone()).collect();
            match a {
                TipoProp::Texto | TipoProp::Titulo => ok(Valor::Texto(nombres.join(", "))),
                TipoProp::Numero => {
                    if vivas.len() == 1 {
                        desde_texto(&vivas[0].nombre)
                    } else {
                        sin()
                    }
                }
                TipoProp::Seleccion | TipoProp::Estado => {
                    // Con mas de una: entera a «(antes)».
                    if vivas.len() != 1 {
                        return sin();
                    }
                    let o = vivas[0];
                    if tiene_opcion(cfg, &o.id) {
                        ok(Valor::Opcion(o.id.clone()))
                    } else {
                        opcion_o_sin(cfg, &o.nombre, antes)
                    }
                }
                TipoProp::Multi => ok(v.clone()),
                TipoProp::Casilla => ResultadoConversion::ok(
                    (!vivas.is_empty()).then_some(Valor::Casilla(true)),
                    None,
                ),
                TipoProp::Persona => personas(&nombres, ctx),
                TipoProp::Relacion => relacion(&nombres, antes, ctx),
                _ => sin(),
            }
        }
        TipoProp::Fecha => {
            let Valor::Fecha { inicio, fin } = v else {
                return sin();
            };
            match a {
                TipoProp::Texto | TipoProp::Titulo => ok(Valor::Texto(fmt.fecha(
                    inicio,
                    fin.as_ref(),
                    Some(&de.config),
                    &ctx.hoy,
                ))),
                TipoProp::Seleccion | TipoProp::Estado => opcion_o_sin(
                    cfg,
                    &fmt.dia(&inicio.fecha, FormatoFecha::Corta, &ctx.hoy),
                    antes,
                ),
                TipoProp::Fecha => {
                    let (con_hora, rango) = match cfg {
                        ConfigProp::Fecha {
                            con_hora, rango, ..
                        } => (*con_hora, *rango),
                        _ => (true, true),
                    };
                    let ajustar = |i: &Instante| {
                        if con_hora {
                            i.clone()
                        } else {
                            Instante::dia(i.fecha)
                        }
                    };
                    let ini = ajustar(inicio);
                    let fin = fin.as_ref().map(ajustar);
                    match fin {
                        Some(f) if !rango => ResultadoConversion::ok(
                            Some(Valor::fecha(ini)),
                            Some(fmt.instante(&f, FormatoFecha::Iso, &ctx.hoy)),
                        ),
                        fin => ok(Valor::Fecha { inicio: ini, fin }),
                    }
                }
                _ => sin(),
            }
        }
        TipoProp::Casilla => {
            let Valor::Casilla(marcada) = v else {
                return sin();
            };
            match a {
                TipoProp::Texto | TipoProp::Titulo => {
                    ResultadoConversion::ok(marcada.then(|| Valor::Texto(fmt.si_no(true))), None)
                }
                TipoProp::Numero => ResultadoConversion::ok(
                    marcada.then(|| Valor::Numero(Decimal::de_entero(1))),
                    None,
                ),
                TipoProp::Seleccion | TipoProp::Estado => {
                    opcion_o_sin(cfg, &fmt.si_no(*marcada), antes)
                }
                TipoProp::Casilla => ResultadoConversion::ok(marcada.then(|| v.clone()), None),
                _ => sin(),
            }
        }
        TipoProp::Persona => {
            let Valor::Personas(l) = v else { return sin() };
            let nombres: Vec<String> = l.iter().map(|p| p.nombre.clone()).collect();
            match a {
                TipoProp::Texto | TipoProp::Titulo => ok(Valor::Texto(nombres.join(", "))),
                _ if a_seleccion => {
                    if l.len() == 1 {
                        opcion_o_sin(cfg, &l[0].nombre, antes)
                    } else {
                        sin()
                    }
                }
                TipoProp::Multi => opciones_por_nombres(cfg, &nombres, antes),
                TipoProp::Persona => ok(v.clone()),
                _ => sin(),
            }
        }
        TipoProp::Relacion => {
            let Valor::Relacion(filas) = v else {
                return sin();
            };
            let mut titulos = Vec::new();
            for f in filas {
                match (ctx.titulo_de)(f) {
                    Some(t) => titulos.push(t),
                    None => return sin(),
                }
            }
            match a {
                TipoProp::Texto | TipoProp::Titulo => ok(Valor::Texto(titulos.join(", "))),
                _ if a_seleccion => {
                    if titulos.len() == 1 {
                        opcion_o_sin(cfg, &titulos[0], antes)
                    } else {
                        sin()
                    }
                }
                TipoProp::Multi => opciones_por_nombres(cfg, &titulos, antes),
                // Cambiar el destino no se permite (se crea otra relacion).
                TipoProp::Relacion => {
                    let destino_de = |c: &ConfigProp| match c {
                        ConfigProp::Relacion { destino, .. } => Some(destino.clone()),
                        _ => None,
                    };
                    if destino_de(&de.config) == destino_de(cfg) {
                        ok(v.clone())
                    } else {
                        sin()
                    }
                }
                _ => sin(),
            }
        }
        TipoProp::Id => {
            let Valor::Ident(n) = v else { return sin() };
            match a {
                TipoProp::Texto | TipoProp::Titulo => ok(Valor::Texto(ids::texto(*n, &de.config))),
                TipoProp::Numero => ok(Valor::Numero(Decimal::de_entero(*n))),
                TipoProp::Id => ok(v.clone()),
                _ => sin(),
            }
        }
        TipoProp::Archivos => {
            if a == TipoProp::Archivos {
                ok(v.clone())
            } else {
                sin()
            }
        }
        _ => sin(),
    }
}

/// Fila TEXTO de la tabla, que tambien usan los demas cuando «se lee el nombre».
fn de_texto(
    t: &str,
    destino: &Propiedad,
    antes: &str,
    ctx: &ContextoDeConversion,
) -> ResultadoConversion {
    let s = t.trim();
    if s.is_empty() {
        return ResultadoConversion::VACIO;
    }
    let cfg = &destino.config;
    let sin = || ResultadoConversion::sin(antes);
    match destino.tipo {
        TipoProp::Texto => ok(Valor::Texto(t.to_string())),
        TipoProp::Titulo | TipoProp::Url | TipoProp::Correo | TipoProp::Telefono => {
            ok(Valor::Texto(s.to_string()))
        }
        // Al convertir se entienden tambien las coordenadas y los enlaces de
        // mapa que hubiera en el texto.
        // De un enlace queda «Nombre (lat, lon)», y de varias lineas, una: si
        // el texto cambia, el original va a «(antes)».
        TipoProp::Lugar => {
            let t = LugarDeMapa::leer(s).texto();
            let antes = (t != *s).then(|| s.to_string());
            ResultadoConversion::ok(Some(Valor::Texto(t)), antes)
        }
        TipoProp::Numero => LectorDeTexto::numero(s, &ctx.formateador.regional)
            .map_or_else(sin, |n| ok(Valor::Numero(n))),
        TipoProp::Seleccion | TipoProp::Estado => opcion_o_sin(cfg, s, antes),
        TipoProp::Multi => opciones_por_nombres(cfg, &trozos(s), antes),
        TipoProp::Fecha => match LectorDeTexto::fecha(s, &ctx.formateador.regional) {
            Some(i) => {
                let con_hora = match cfg {
                    ConfigProp::Fecha { con_hora, .. } => *con_hora,
                    _ => true,
                };
                let inicio = if con_hora || i.hora.is_none() {
                    Instante {
                        zona: i.hora.map(|_| ctx.zona.clone()),
                        ..i
                    }
                } else {
                    Instante::dia(i.fecha)
                };
                ok(Valor::fecha(inicio))
            }
            None => sin(),
        },
        TipoProp::Casilla => match LectorDeTexto::si_no(s) {
            Some(true) => ok(Valor::Casilla(true)),
            Some(false) => ResultadoConversion::ok(None, None),
            None => sin(),
        },
        TipoProp::Persona => personas(&trozos(s), ctx),
        TipoProp::Relacion => relacion(&trozos(s), antes, ctx),
        // ARCHIVOS, ID: no se convierte desde texto.
        _ => sin(),
    }
}

fn personas(nombres: &[String], ctx: &ContextoDeConversion) -> ResultadoConversion {
    ok(Valor::Personas(
        nombres
            .iter()
            .map(|n| {
                (ctx.persona_por_nombre)(n)
                    .unwrap_or_else(|| RefPersona::nueva(&format!("nom:{n}"), n))
            })
            .collect(),
    ))
}

fn relacion(titulos: &[String], antes: &str, ctx: &ContextoDeConversion) -> ResultadoConversion {
    let mut filas = std::collections::BTreeSet::new();
    for t in titulos {
        match (ctx.fila_por_titulo)(t) {
            Some(f) => filas.insert(f),
            None => return ResultadoConversion::sin(antes),
        };
    }
    ok(Valor::Relacion(filas))
}

/// **Convierte una columna entera**: si el destino usa opciones, primero las
/// prepara (copia las del origen, con sus ids, o crea una por valor distinto
/// con colores rotando; mas de 500 → `cancelada`); luego convierte cada
/// valor. `nuevo_id` da ids de opcion nuevos.
pub fn columna(
    valores: &[(IdFila, Option<Valor>)],
    de: &Propiedad,
    a: TipoProp,
    config_destino: &ConfigProp,
    ctx: &ContextoDeConversion,
    nuevo_id: &mut dyn FnMut() -> String,
) -> ConversionDeColumna {
    let mut cfg = config_destino.clone();
    if a.usa_opciones() {
        let base = config_destino
            .opciones()
            .cloned()
            .unwrap_or_else(|| Opciones::de(Vec::new()));
        let mut nuevas = base.opciones.clone();
        let existe = |nuevas: &[Opcion], nombre: &str| {
            let n = sin_acentos(nombre.trim());
            nuevas
                .iter()
                .any(|o| o.borrada.is_none() && sin_acentos(o.nombre.trim()) == n)
        };
        let mut ultima = base.vivas().last().map(|o| o.orden.clone());
        let mut color = nuevas.len();
        let grupo_nuevo = |g: Option<GrupoEstado>| {
            (a == TipoProp::Estado).then(|| g.unwrap_or(GrupoEstado::PorHacer))
        };
        if let Some(origen) = de.opciones() {
            // SELECCION ↔ ESTADO ↔ MULTI conservan los ids; en ESTADO, lo nuevo va a POR_HACER.
            for o in origen.vivas() {
                if !nuevas.iter().any(|x| x.id == o.id) && !existe(&nuevas, &o.nombre) {
                    let o2 = orden::despues(ultima.as_ref());
                    ultima = Some(o2.clone());
                    nuevas.push(Opcion {
                        orden: o2,
                        grupo: grupo_nuevo(o.grupo),
                        resto: None,
                        ..o.clone()
                    });
                }
            }
        } else {
            let fmt = &ctx.formateador;
            let mut lista_nombres: Vec<String> = Vec::new();
            let mut vistos: HashSet<String> = HashSet::new();
            for (_, v) in valores {
                let v = match v {
                    Some(v) if !es_vacio(v) => v,
                    _ => {
                        if de.tipo == TipoProp::Casilla {
                            let no = fmt.si_no(false);
                            vistos.insert(sin_acentos(&no));
                            if !lista_nombres.contains(&no) {
                                lista_nombres.push(no);
                            }
                        }
                        continue;
                    }
                };
                let lista: Vec<String> = match (de.tipo, v) {
                    (TipoProp::Casilla, _) => vec![fmt.si_no(matches!(v, Valor::Casilla(true)))],
                    (TipoProp::Numero, Valor::Numero(n)) => vec![fmt.numero(n, Some(&de.config))],
                    (TipoProp::Fecha, Valor::Fecha { inicio, .. }) => {
                        vec![fmt.dia(&inicio.fecha, FormatoFecha::Corta, &ctx.hoy)]
                    }
                    (t, _) if TEXTOS.contains(&t) && a == TipoProp::Multi => match v {
                        Valor::Texto(s) if t == TipoProp::Lugar => {
                            trozos(&LugarDeMapa::de(s).visible())
                        }
                        Valor::Texto(s) => trozos(s),
                        _ => Vec::new(),
                    },
                    _ => nombres(de, v, ctx),
                };
                for n in lista {
                    if !n.trim().is_empty() && vistos.insert(sin_acentos(n.trim())) {
                        let n = n.trim().to_string();
                        if !lista_nombres.contains(&n) {
                            lista_nombres.push(n);
                        }
                    }
                }
            }
            let faltan: Vec<String> = lista_nombres
                .into_iter()
                .filter(|n| !existe(&nuevas, n))
                .collect();
            if faltan.len() + base.vivas().len() > OPCIONES_MAXIMAS {
                return ConversionDeColumna {
                    config: config_destino.clone(),
                    resultados: Vec::new(),
                    cancelada: true,
                };
            }
            for n in faltan {
                let o = orden::despues(ultima.as_ref());
                ultima = Some(o.clone());
                let c = Color::TODOS[color % Color::TODOS.len()];
                color += 1;
                nuevas.push(Opcion {
                    id: IdOpcion::new(nuevo_id()),
                    nombre: n.trim().to_string(),
                    color: c,
                    orden: o,
                    grupo: grupo_nuevo(None),
                    borrada: None,
                    resto: None,
                });
            }
        }
        cfg = ConfigProp::Opciones(Opciones {
            opciones: nuevas,
            ..base
        });
    }
    let resultados = valores
        .iter()
        .map(|(f, v)| {
            let entrada = match v {
                None if de.tipo == TipoProp::Casilla && a.usa_opciones() => {
                    Some(Valor::Casilla(false))
                }
                otro => otro.clone(),
            };
            (f.clone(), convertir(entrada.as_ref(), de, a, &cfg, ctx))
        })
        .collect();
    ConversionDeColumna {
        config: cfg,
        resultados,
        cancelada: false,
    }
}

/// **El cambio de tipo como un solo `Lote` que se puede deshacer**: crea (si
/// hace falta) la propiedad oculta «(antes) Nombre» de tipo TEXTO con lo que
/// no cabe, vacia los valores viejos, cambia el tipo y escribe los nuevos.
#[allow(clippy::too_many_arguments)]
pub fn plan_cambio_de_tipo(
    base: &Base,
    filas: &[Fila],
    prop: &IdProp,
    a: TipoProp,
    config_destino: &ConfigProp,
    ctx: &ContextoDeConversion,
    nuevo_id: &mut dyn FnMut() -> String,
    nombre_antes: &dyn Fn(&str) -> String,
) -> Option<(ConversionDeColumna, Operacion)> {
    let p = base.propiedad(prop)?;
    let valores: Vec<(IdFila, Option<Valor>)> = filas
        .iter()
        .map(|f| (f.id.clone(), f.valores.get(prop).cloned()))
        .collect();
    let col = columna(&valores, p, a, config_destino, ctx, nuevo_id);
    let lote = |ops| Operacion::Lote {
        base: base.id.clone(),
        ops,
        etiqueta: "convertir".into(),
    };
    if col.cancelada {
        return Some((col, lote(Vec::new())));
    }
    let mut ops = Vec::new();
    let con_antes: Vec<&(IdFila, ResultadoConversion)> = col
        .resultados
        .iter()
        .filter(|(_, r)| r.antes.is_some())
        .collect();
    if !con_antes.is_empty() {
        let nombre = nombre_antes(&p.nombre);
        // Se reutiliza la de otra vez si no pisa nada de lo que guarda; si
        // no, otra: «(antes) Nombre 2».
        let por_id: HashMap<&IdFila, &Fila> = filas.iter().map(|f| (&f.id, f)).collect();
        let pisa = |x: &Propiedad| {
            con_antes.iter().any(
                |(f, r)| match por_id.get(f).and_then(|y| y.valores.get(&x.id)) {
                    Some(Valor::Texto(t)) => Some(t) != r.antes.as_ref(),
                    Some(_) => true,
                    None => false,
                },
            )
        };
        let vivas = base.vivas();
        let mut nombre = nombre;
        let mut vez = 1;
        let id_antes = loop {
            let mut iguales = vivas.iter().filter(|x| x.nombre == nombre).peekable();
            if iguales.peek().is_none() {
                break None;
            }
            if let Some(x) = iguales.find(|x| x.oculta && x.tipo == TipoProp::Texto && !pisa(x)) {
                break Some(x.id.clone());
            }
            vez += 1;
            nombre = format!("{} {vez}", nombre_antes(&p.nombre));
        };
        let id_antes = match id_antes {
            Some(id) => id,
            None => {
                let id = IdProp::new(nuevo_id());
                let ultima = base.propiedades.iter().map(|x| &x.orden).max();
                let mut nueva = Propiedad::nueva(
                    id.clone(),
                    &nombre,
                    TipoProp::Texto,
                    ConfigProp::texto(),
                    orden::despues(ultima),
                );
                nueva.oculta = true;
                ops.push(Operacion::EditarEsquema {
                    base: base.id.clone(),
                    cambio: CambioEsquema::PonerPropiedad(Box::new(nueva)),
                });
                id
            }
        };
        for (f, r) in con_antes {
            ops.push(Operacion::PonerValor {
                base: base.id.clone(),
                fila: f.clone(),
                prop: id_antes.clone(),
                v: r.antes.clone().map(Valor::Texto),
            });
        }
    }
    for f in filas {
        if f.valores.contains_key(prop) {
            ops.push(Operacion::PonerValor {
                base: base.id.clone(),
                fila: f.id.clone(),
                prop: prop.clone(),
                v: None,
            });
        }
    }
    let mut cambiada = p.clone();
    cambiada.tipo = a;
    cambiada.config = col.config.clone();
    ops.push(Operacion::EditarEsquema {
        base: base.id.clone(),
        cambio: CambioEsquema::PonerPropiedad(Box::new(cambiada)),
    });
    if !a.es_calculado() {
        for (f, r) in &col.resultados {
            if let Some(v) = &r.valor {
                ops.push(Operacion::PonerValor {
                    base: base.id.clone(),
                    fila: f.clone(),
                    prop: prop.clone(),
                    v: Some(v.clone()),
                });
            }
        }
    }
    Some((col, lote(ops)))
}

/// **Leer lo que escribe una persona** (o una celda importada): numeros y
/// fechas en el idioma del aparato.
pub struct LectorDeTexto;

const SI: [&str; 14] = [
    "si",
    "sí",
    "s",
    "x",
    "true",
    "verdadero",
    "1",
    "✓",
    "✔",
    "yes",
    "y",
    "oui",
    "ja",
    "sim",
];
const NO: [&str; 11] = [
    "no", "n", "false", "falso", "0", "✗", "✘", "nein", "non", "nao", "não",
];

const MESES_ES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];

impl LectorDeTexto {
    /// «si, x, true, 1, ✓» → true; «no, false, 0» → false; otra cosa → nulo.
    pub fn si_no(s: &str) -> Option<bool> {
        let t = sin_acentos(s.trim());
        if SI.iter().any(|x| sin_acentos(x) == t) {
            Some(true)
        } else if NO.iter().any(|x| sin_acentos(x) == t) {
            Some(false)
        } else {
            None
        }
    }

    /// Numero con coma o punto: se quitan espacios, simbolos de moneda y los
    /// separadores de miles; con «%» se divide entre 100. Con un solo tipo de
    /// separador, si forma grupos de tres es de miles; si no, el decimal.
    pub fn numero(s: &str, regional: &Regional) -> Option<Decimal> {
        let mut t: String = s
            .trim()
            .chars()
            .filter(|c| !matches!(c, '\u{a0}' | '\u{202f}' | ' '))
            .collect();
        let pct = t.contains('%');
        t = t.replace('%', "");
        t.retain(|c| !matches!(c, '€' | '$' | '£' | '¥'));
        t = quitar_sin_mayusculas(&t, &["eur", "usd", "gbp"]);
        t = t.replace('−', "-");
        let cuerpo = t.strip_prefix(['+', '-']).unwrap_or(&t);
        if cuerpo.is_empty()
            || !cuerpo
                .chars()
                .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
            || !t.chars().any(|c| c.is_ascii_digit())
        {
            return None;
        }
        let punto = t.matches('.').count();
        let coma = t.matches(',').count();
        let normal = if punto > 0 && coma > 0 {
            let dec = if t.rfind(',') > t.rfind('.') {
                ','
            } else {
                '.'
            };
            let miles = if dec == ',' { '.' } else { ',' };
            if t.matches(dec).count() > 1 {
                return None;
            }
            t.replace(miles, "").replace(dec, ".")
        } else if punto + coma == 0 {
            t.clone()
        } else {
            let sep = if punto > 0 { '.' } else { ',' };
            let n = punto.max(coma);
            let grupos = grupos_de_tres(&t, sep);
            if n > 1 {
                if grupos {
                    t.replace(sep, "")
                } else {
                    return None;
                }
            } else if grupos && sep == regional.miles {
                // Uno solo: miles si son tres cifras detras y el idioma usa ese signo para los miles.
                t.replace(sep, "")
            } else {
                t.replace(sep, ".")
            }
        };
        let n = Decimal::leer(&normal)?;
        Some(if pct { n.mover_punto_izquierda(2) } else { n }.canonico())
    }

    fn meses(regional: &Regional) -> Vec<(String, u32)> {
        let mut m: Vec<(String, u32)> = Vec::new();
        for (i, n) in MESES_ES.iter().enumerate() {
            m.push((n.to_string(), i as u32 + 1));
            m.push((n.chars().take(3).collect(), i as u32 + 1));
        }
        m.push(("sept".into(), 9));
        m.push(("setiembre".into(), 9));
        let en = Regional::en_us();
        for r in [regional, &en] {
            for i in 0..12 {
                m.push((sin_acentos(r.meses[i].trim_end_matches('.')), i as u32 + 1));
                m.push((
                    sin_acentos(r.meses_cortos[i].trim_end_matches('.')),
                    i as u32 + 1,
                ));
            }
        }
        m
    }

    fn mes(regional: &Regional, nombre: &str) -> Option<u32> {
        // Como el `HashMap` de Android: el ultimo que se puso gana.
        Self::meses(regional)
            .into_iter()
            .rev()
            .find(|(n, _)| n == nombre)
            .map(|(_, v)| v)
    }

    /// Fecha escrita: `aaaa-mm-dd` (con `THH:mm` opcional), `dd/mm/aaaa` (o
    /// con `-` y `.`; anio de dos cifras = 20xx), «8 dic 2026», «8 de
    /// diciembre de 2026», «martes, 8 de diciembre de 2026», «Dec 8, 2026»,
    /// con hora «10:00» opcional al final.
    pub fn fecha(s: &str, regional: &Regional) -> Option<Instante> {
        let mut t = sin_acentos(s.trim())
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        // `\s+` → « »: el `trim` ya quito los de los bordes.
        let mut hora = None;
        if let Some((inicio, h, mi, se)) = hora_al_final(&t) {
            if h > 23 || mi > 59 || se > 59 {
                return None;
            }
            hora = Hora::nueva(h, mi, se);
            t = t[..inicio].trim().to_string();
        }
        let d = Self::dia(&t, regional)?;
        Some(Instante {
            fecha: d,
            hora,
            zona: None,
        })
    }

    fn dia(t: &str, regional: &Regional) -> Option<Dia> {
        let num = |s: &str, min: usize, max: usize| -> Option<u32> {
            (s.len() >= min && s.len() <= max && s.bytes().all(|c| c.is_ascii_digit()))
                .then(|| s.parse().ok())
                .flatten()
        };
        // aaaa-mm-dd
        let p: Vec<&str> = t.split('-').collect();
        if p.len() == 3
            && let (Some(a), Some(m), Some(d)) = (num(p[0], 4, 4), num(p[1], 1, 2), num(p[2], 1, 2))
        {
            return Dia::nuevo(a as i32, m, d);
        }
        // dd/mm/aa(aa), con «/», «.» o «-» (cada uno el suyo).
        let p: Vec<&str> = t.split(['/', '.', '-']).collect();
        if p.len() == 3
            && let (Some(d), Some(m)) = (num(p[0], 1, 2), num(p[1], 1, 2))
            && (p[2].len() == 2 || p[2].len() == 4)
            && let Some(a) = num(p[2], 2, 4)
        {
            let a = if p[2].len() == 2 { 2000 + a } else { a };
            return Dia::nuevo(a as i32, m, d);
        }
        let candidatos = [t, t.split_once(", ").map_or(t, |(_, r)| r)];
        for u in candidatos {
            if let Some((d, mes, a)) = dia_mes_anio(u) {
                let m = Self::mes(regional, mes)?;
                return Dia::nuevo(a as i32, m, d);
            }
            if let Some((mes, d, a)) = mes_dia_anio(u) {
                let m = Self::mes(regional, mes)?;
                return Dia::nuevo(a as i32, m, d);
            }
        }
        None
    }
}

/// Quita (sin mirar mayusculas) cada aparicion de los codigos ASCII dados.
fn quitar_sin_mayusculas(t: &str, codigos: &[&str]) -> String {
    let mut out = String::new();
    let mut i = 0;
    let b = t.as_bytes();
    'fuera: while i < t.len() {
        for c in codigos {
            if b.len() - i >= c.len() && b[i..i + c.len()].eq_ignore_ascii_case(c.as_bytes()) {
                i += c.len();
                continue 'fuera;
            }
        }
        let ch = t[i..].chars().next().unwrap_or(' ');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// `^[+-]?\d{1,3}(<sep>\d{3})+$`.
fn grupos_de_tres(t: &str, sep: char) -> bool {
    let t = t.strip_prefix(['+', '-']).unwrap_or(t);
    let partes: Vec<&str> = t.split(sep).collect();
    partes.len() >= 2
        && (1..=3).contains(&partes[0].len())
        && partes[0].bytes().all(|c| c.is_ascii_digit())
        && partes[1..]
            .iter()
            .all(|p| p.len() == 3 && p.bytes().all(|c| c.is_ascii_digit()))
}

/// `[ t](\d{1,2}):(\d{2})(?::(\d{2}))?$`: el principio del hueco y la hora.
fn hora_al_final(t: &str) -> Option<(usize, u32, u32, u32)> {
    let b = t.as_bytes();
    let dig = |i: usize| b.get(i).is_some_and(u8::is_ascii_digit);
    let dos = |i: usize| (b[i] - b'0') as u32 * 10 + (b[i + 1] - b'0') as u32;
    let mut mejor: Option<(usize, u32, u32, u32)> = None;
    // Con segundos y sin ellos; gana la que empieza antes (como `Regex.find`).
    for con_segundos in [true, false] {
        let n = b.len();
        let mut fin = n;
        let mut se = 0;
        if con_segundos {
            if n < 3 || b[n - 3] != b':' || !dig(n - 2) || !dig(n - 1) {
                continue;
            }
            se = dos(n - 2);
            fin = n - 3;
        }
        if fin < 3 || b[fin - 3] != b':' || !dig(fin - 2) || !dig(fin - 1) {
            continue;
        }
        let mi = dos(fin - 2);
        let fin_h = fin - 3;
        for largo in [2usize, 1] {
            if fin_h < largo + 1 || !(fin_h - largo..fin_h).all(dig) {
                continue;
            }
            let antes = b[fin_h - largo - 1];
            if antes == b' ' || antes == b't' {
                let h = t[fin_h - largo..fin_h].parse().ok()?;
                let inicio = fin_h - largo - 1;
                if mejor.is_none_or(|m| inicio < m.0) {
                    mejor = Some((inicio, h, mi, se));
                }
                break;
            }
        }
    }
    mejor
}

/// El mes: letras ASCII con un punto opcional detras.
fn mes_de(s: &str) -> Option<&str> {
    let m = s.strip_suffix('.').unwrap_or(s);
    (!m.is_empty() && m.bytes().all(|c| c.is_ascii_lowercase())).then_some(m)
}

fn digitos(s: &str, min: usize, max: usize) -> Option<u32> {
    (s.len() >= min && s.len() <= max && s.bytes().all(|c| c.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// `^(\d{1,2})(?: de)? ([a-z]+)\.?(?: de)? (\d{4})$`.
fn dia_mes_anio(u: &str) -> Option<(u32, &str, u32)> {
    let p: Vec<&str> = u.split(' ').collect();
    let d = digitos(p.first()?, 1, 2)?;
    let a = digitos(p.last()?, 4, 4)?;
    let medio = &p[1..p.len() - 1];
    // Como el regex: primero con el «de» de delante.
    let opciones: Vec<(bool, bool)> =
        vec![(true, true), (true, false), (false, true), (false, false)];
    for (de1, de2) in opciones {
        let largo = 1 + usize::from(de1) + usize::from(de2);
        if medio.len() != largo {
            continue;
        }
        let mut i = 0;
        if de1 {
            if medio[0] != "de" {
                continue;
            }
            i = 1;
        }
        if de2 && medio[i + 1] != "de" {
            continue;
        }
        if let Some(m) = mes_de(medio[i]) {
            return Some((d, m, a));
        }
    }
    None
}

/// `^([a-z]+)\.? (\d{1,2}),? (\d{4})$`.
fn mes_dia_anio(u: &str) -> Option<(&str, u32, u32)> {
    let p: Vec<&str> = u.split(' ').collect();
    if p.len() != 3 {
        return None;
    }
    let m = mes_de(p[0])?;
    let d = digitos(p[1].strip_suffix(',').unwrap_or(p[1]), 1, 2)?;
    let a = digitos(p[2], 4, 4)?;
    Some((m, d, a))
}
