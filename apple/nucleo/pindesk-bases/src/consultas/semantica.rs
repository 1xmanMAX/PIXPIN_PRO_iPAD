//! **La semantica de las condiciones** (`Semantica.kt`): familias de
//! comparacion, sinonimos de operadores (notas-pt3 D2), el operando ya
//! preparado ([`Preparada`]), el reloj en segundos locales del aparato (D3)
//! y el tipo de archivo por la extension.

use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};

use super::intervalo_relativo;
use super::normal;
use crate::decimal::Decimal;
use crate::fecha::{Dia, Hora, Instante};
use crate::formulas::Zona;
use crate::modelo::*;

/// Familia de comparacion de una propiedad (§6.1): decide que operadores
/// tienen sentido y como se lee el operando. Los calculados (FORMULA,
/// RESUMEN) toman la familia del valor de cada fila.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fam {
    Texto,
    Telefono,
    Numero,
    Seleccion,
    Estado,
    Multi,
    Fecha,
    Persona,
    Casilla,
    Archivos,
    Relacion,
    Calculado,
}

impl Fam {
    pub fn de(t: TipoProp) -> Fam {
        use TipoProp as T;
        match t {
            T::Titulo | T::Texto | T::Url | T::Correo | T::Lugar => Fam::Texto,
            T::Telefono => Fam::Telefono,
            T::Numero | T::Id => Fam::Numero,
            T::Seleccion => Fam::Seleccion,
            T::Estado => Fam::Estado,
            T::Multi => Fam::Multi,
            T::Fecha | T::Creado | T::Editado => Fam::Fecha,
            T::Persona | T::CreadoPor | T::EditadoPor => Fam::Persona,
            T::Casilla => Fam::Casilla,
            T::Archivos => Fam::Archivos,
            T::Relacion => Fam::Relacion,
            // Un boton no tiene valor: siempre vacio.
            T::Formula | T::Resumen | T::Boton => Fam::Calculado,
        }
    }

    /// Familia de un valor calculado (o de un valor suelto).
    pub fn de_valor(v: Option<&Valor>) -> Option<Fam> {
        Some(match v? {
            Valor::Texto(_) => Fam::Texto,
            Valor::Numero(_) | Valor::Ident(_) => Fam::Numero,
            Valor::Casilla(_) => Fam::Casilla,
            Valor::Fecha { .. } => Fam::Fecha,
            Valor::Relacion(_) => Fam::Relacion,
            Valor::Opcion(_) => Fam::Seleccion,
            Valor::Opciones(_) => Fam::Multi,
            Valor::Personas(_) => Fam::Persona,
            Valor::Archivos(_) => Fam::Archivos,
        })
    }
}

/// Coste de evaluacion para ordenar las condiciones de un grupo (§6.3):
/// baratas primero.
pub(crate) fn coste(f: Fam) -> u8 {
    match f {
        Fam::Casilla | Fam::Seleccion | Fam::Estado | Fam::Numero | Fam::Fecha => 1,
        Fam::Multi | Fam::Texto | Fam::Telefono | Fam::Persona | Fam::Archivos => 2,
        Fam::Relacion | Fam::Calculado => 3,
    }
}

/// Operador efectivo para una familia (§6.1), con los sinonimos aceptados
/// (ES = IGUAL en numeros, ES = CONTIENE en listas…). Nada = no tiene
/// sentido para esa familia. VACIO y NO_VACIO valen para todas.
pub fn operador_para(f: Fam, op: Operador) -> Option<Operador> {
    use Operador as O;
    if op == O::Vacio || op == O::NoVacio {
        return Some(op);
    }
    match f {
        Fam::Texto | Fam::Telefono => match op {
            O::Es | O::NoEs | O::Contiene | O::NoContiene | O::Empieza | O::Termina => Some(op),
            O::Igual => Some(O::Es),
            O::Distinto => Some(O::NoEs),
            _ => None,
        },
        Fam::Numero => match op {
            O::Igual
            | O::Distinto
            | O::Mayor
            | O::MayorIgual
            | O::Menor
            | O::MenorIgual
            | O::Entre => Some(op),
            O::Es => Some(O::Igual),
            O::NoEs => Some(O::Distinto),
            _ => None,
        },
        Fam::Seleccion | Fam::Estado => match op {
            O::Es | O::AlgunaDe | O::NoEs | O::NingunaDe => Some(op),
            O::Igual => Some(O::Es),
            O::Distinto => Some(O::NoEs),
            O::GrupoEs if f == Fam::Estado => Some(op),
            _ => None,
        },
        Fam::Multi => match op {
            O::Contiene | O::NoContiene | O::TodasDe => Some(op),
            O::AlgunaDe | O::Es => Some(O::Contiene),
            O::NingunaDe | O::NoEs => Some(O::NoContiene),
            _ => None,
        },
        Fam::Fecha => match op {
            O::Es
            | O::NoEs
            | O::Antes
            | O::Despues
            | O::EnOAntes
            | O::EnODespues
            | O::Entre
            | O::Relativa => Some(op),
            O::Igual => Some(O::Es),
            O::Distinto => Some(O::NoEs),
            O::Menor => Some(O::Antes),
            O::Mayor => Some(O::Despues),
            O::MenorIgual => Some(O::EnOAntes),
            O::MayorIgual => Some(O::EnODespues),
            _ => None,
        },
        Fam::Persona => match op {
            O::Contiene | O::NoContiene | O::SoyYo => Some(op),
            O::Es | O::AlgunaDe => Some(O::Contiene),
            O::NoEs | O::NingunaDe => Some(O::NoContiene),
            _ => None,
        },
        Fam::Casilla => match op {
            O::Marcada | O::NoMarcada | O::Es | O::NoEs => Some(op),
            O::Igual => Some(O::Es),
            O::Distinto => Some(O::NoEs),
            _ => None,
        },
        Fam::Archivos => match op {
            O::Contiene | O::NoContiene => Some(op),
            _ => None,
        },
        Fam::Relacion => match op {
            O::Contiene | O::NoContiene => Some(op),
            O::Es | O::AlgunaDe => Some(O::Contiene),
            O::NoEs | O::NingunaDe => Some(O::NoContiene),
            _ => None,
        },
        Fam::Calculado => Some(op),
    }
}

/// Los que no necesitan operando.
pub(crate) fn sin_operando(op: Operador) -> bool {
    matches!(
        op,
        Operador::Vacio
            | Operador::NoVacio
            | Operador::Marcada
            | Operador::NoMarcada
            | Operador::SoyYo
    )
}

/// Segundos de un dia.
pub const DIA: i64 = 86_400;

/// Lo que queda de una fecha, en **segundos locales del aparato**
/// (`dia·86400 + segundo del dia`), con la zona ya aplicada: el inicio de un
/// dia completo es su 00:00:00 y el final, su 23:59:59.
pub struct Reloj {
    pub zona: Zona,
    pub hoy: Dia,
    pub semana_empieza: u32,
    zonas: RefCell<HashMap<String, Option<Zona>>>,
}

fn segundo_del_dia(h: &Hora) -> i64 {
    i64::from(h.hora) * 3600 + i64::from(h.minuto) * 60 + i64::from(h.segundo)
}

impl Reloj {
    pub fn new(zona: Zona, hoy: Dia, semana_empieza: u32) -> Reloj {
        Reloj {
            zona,
            hoy,
            semana_empieza,
            zonas: RefCell::new(HashMap::new()),
        }
    }

    pub fn segundos(&self, i: &Instante, fin: bool, zona_comun: Option<&str>) -> i64 {
        let dia = i.fecha.ordinal();
        let Some(h) = &i.hora else {
            return dia * DIA + if fin { DIA - 1 } else { 0 };
        };
        match i.zona.as_deref().or(zona_comun) {
            Some(z) if z != self.zona.id => self.local(dia, segundo_del_dia(h), z),
            _ => dia * DIA + segundo_del_dia(h),
        }
    }

    /// Pasa una fecha y hora local de la zona `z` a segundos locales del
    /// aparato (una zona desconocida cuenta como la del aparato).
    pub fn local(&self, dia: i64, seg: i64, z: &str) -> i64 {
        if z == self.zona.id {
            return dia * DIA + seg;
        }
        let mut zonas = self.zonas.borrow_mut();
        let zz = zonas.entry(z.to_string()).or_insert_with(|| Zona::de(z));
        let Some(zz) = zz.as_ref().filter(|x| **x != self.zona) else {
            return dia * DIA + seg;
        };
        let hora = Hora::nueva(
            (seg / 3600) as u32,
            ((seg % 3600) / 60) as u32,
            (seg % 60) as u32,
        )
        .unwrap_or(Hora::MEDIANOCHE);
        let epoca = zz.epoca_de(&Dia::de_ordinal(dia), &hora);
        epoca + self.zona.desfase_en(epoca)
    }

    /// Milisegundos desde 1970 (CREADO, EDITADO) en segundos locales del
    /// aparato.
    pub fn de_ms(&self, ms: i64) -> i64 {
        let s = ms.div_euclid(1000);
        s + self.zona.desfase_en(s)
    }

    /// `[inicio, fin]` de una fecha en segundos locales.
    pub fn intervalo(&self, inicio: &Instante, fin: Option<&Instante>) -> (i64, i64) {
        let z = inicio
            .zona
            .as_deref()
            .or_else(|| fin.and_then(|f| f.zona.as_deref()));
        let a = self.segundos(inicio, false, z);
        let b = self.segundos(fin.unwrap_or(inicio), true, z);
        if b < a { (b, a) } else { (a, b) }
    }

    pub fn relativa(&self, r: RelativaFecha, n: i32) -> (i64, i64) {
        let (d, h) = intervalo_relativo(r, n, self.hoy, self.semana_empieza);
        (d.ordinal() * DIA, h.ordinal() * DIA + DIA - 1)
    }
}

/// **Una condicion ya preparada** para una familia: el operador efectivo y
/// el operando en la forma que se compara (texto normalizado, numero
/// exacto, conjunto de ids, intervalo en segundos locales…). `usable` =
/// falso si el operando falta o no se entiende (la condicion se ignora,
/// notas-pt3 D1).
#[derive(Clone, Debug)]
pub struct Preparada {
    pub fam: Fam,
    pub op: Operador,
    pub texto: Option<String>,
    pub num: Option<Decimal>,
    pub num_dbl: f64,
    pub desde: Option<Decimal>,
    pub hasta: Option<Decimal>,
    pub ids: Option<BTreeSet<String>>,
    pub grupo: Option<GrupoEstado>,
    pub ini: i64,
    pub fin: i64,
    pub casilla: Option<bool>,
    pub texto_libre: Option<String>,
    pub usable: bool,
}

/// Un numero como `double` (correctamente redondeado, asi que monotono).
pub fn a_doble(n: &Decimal) -> f64 {
    n.texto_plano().parse().unwrap_or(f64::NAN)
}

pub(crate) fn numero_de(v: Option<&Valor>) -> Option<Decimal> {
    match v? {
        Valor::Numero(n) => Some(*n),
        Valor::Ident(n) => Some(Decimal::de_entero(*n)),
        _ => None,
    }
}

fn ids_de(v: &Valor) -> Vec<String> {
    match v {
        Valor::Opcion(id) => vec![id.0.clone()],
        Valor::Opciones(ids) => ids.iter().map(|x| x.0.clone()).collect(),
        Valor::Personas(l) => l.iter().map(|p| p.id.clone()).collect(),
        Valor::Relacion(f) => f.iter().map(|x| x.0.clone()).collect(),
        _ => Vec::new(),
    }
}

impl Preparada {
    pub fn new(
        fam: Fam,
        op: Operador,
        o: Option<&Operando>,
        r: &Reloj,
        esta_fila: Option<&IdFila>,
    ) -> Preparada {
        let mut p = Preparada {
            fam,
            op,
            texto: None,
            num: None,
            num_dbl: f64::NAN,
            desde: None,
            hasta: None,
            ids: None,
            grupo: None,
            ini: i64::MIN,
            fin: i64::MIN,
            casilla: None,
            texto_libre: None,
            usable: false,
        };
        let texto_de = |o: Option<&Operando>| match o {
            Some(Operando::Texto(t)) => Some(t.clone()),
            Some(Operando::Lit(Valor::Texto(t))) => Some(t.clone()),
            _ => None,
        };
        match fam {
            Fam::Texto | Fam::Telefono => {
                p.texto = texto_de(o)
                    .map(|q| {
                        if fam == Fam::Telefono {
                            normal::digitos(&q)
                        } else {
                            normal::texto(&q)
                        }
                    })
                    .filter(|t| !t.is_empty());
            }
            Fam::Numero => {
                if op == Operador::Entre {
                    if let Some(Operando::Rango(a, b)) = o
                        && let (Some(x), Some(y)) = (numero_de(Some(a)), numero_de(Some(b)))
                    {
                        p.desde = Some(x.min(y));
                        p.hasta = Some(x.max(y));
                    }
                } else if let Some(Operando::Lit(v)) = o {
                    p.num = numero_de(Some(v));
                }
            }
            Fam::Seleccion | Fam::Estado | Fam::Multi | Fam::Persona | Fam::Relacion => {
                if op == Operador::GrupoEs {
                    if let Some(Operando::Grupo(g)) = o {
                        p.grupo = Some(*g);
                    }
                } else {
                    match o {
                        Some(Operando::Lit(v)) => p.ids = Some(ids_de(v).into_iter().collect()),
                        Some(Operando::Lista(l)) => {
                            p.ids = Some(l.iter().flat_map(ids_de).collect());
                        }
                        Some(Operando::EstaFila) if fam == Fam::Relacion => {
                            p.ids = Some(esta_fila.iter().map(|f| f.0.clone()).collect());
                        }
                        Some(Operando::Texto(t)) if fam == Fam::Persona => {
                            p.texto_libre = Some(normal::texto(t)).filter(|t| !t.is_empty());
                        }
                        _ => {}
                    }
                }
            }
            Fam::Fecha => {
                let iv = match o {
                    Some(Operando::Lit(Valor::Fecha { inicio, fin })) => {
                        Some(r.intervalo(inicio, fin.as_ref()))
                    }
                    Some(Operando::Rango(
                        Valor::Fecha {
                            inicio: ia,
                            fin: fa,
                        },
                        Valor::Fecha {
                            inicio: ib,
                            fin: fb,
                        },
                    )) => {
                        let x = r.intervalo(ia, fa.as_ref());
                        let y = r.intervalo(ib, fb.as_ref());
                        Some((x.0.min(y.0), x.1.max(y.1)))
                    }
                    Some(Operando::FechaRel(rel, n)) => Some(r.relativa(*rel, *n)),
                    _ => None,
                };
                if let Some((a, b)) = iv {
                    p.ini = a;
                    p.fin = b;
                }
            }
            Fam::Casilla => {
                if let Some(Operando::Lit(Valor::Casilla(v))) = o {
                    p.casilla = Some(*v);
                }
            }
            Fam::Archivos => {
                p.texto_libre = texto_de(o)
                    .map(|t| normal::texto(&t))
                    .filter(|t| !t.is_empty());
            }
            Fam::Calculado => {}
        }
        p.num_dbl = p.num.as_ref().map_or(f64::NAN, a_doble);
        p.usable = sin_operando(op)
            || match fam {
                Fam::Texto | Fam::Telefono => p.texto.is_some(),
                Fam::Numero => {
                    if op == Operador::Entre {
                        p.desde.is_some()
                    } else {
                        p.num.is_some()
                    }
                }
                Fam::Seleccion | Fam::Estado => {
                    if op == Operador::GrupoEs {
                        p.grupo.is_some()
                    } else {
                        p.ids.is_some()
                    }
                }
                Fam::Multi | Fam::Relacion => p.ids.is_some(),
                Fam::Persona => p.ids.is_some() || p.texto_libre.is_some(),
                Fam::Fecha => p.ini != i64::MIN,
                Fam::Casilla => p.casilla.is_some(),
                Fam::Archivos => p.texto_libre.is_some(),
                Fam::Calculado => true,
            };
        p
    }

    // ───── Comparaciones elementales (las usan la ruta generica y la rapida) ─────

    pub fn texto(&self, n: &str) -> bool {
        let q = self.texto.as_deref().unwrap_or("");
        match self.op {
            Operador::Es => n == q,
            Operador::NoEs => n != q,
            Operador::Contiene => n.contains(q),
            Operador::NoContiene => !n.contains(q),
            Operador::Empieza => n.starts_with(q),
            Operador::Termina => n.ends_with(q),
            _ => false,
        }
    }

    /// Signo de `v − operando` con el atajo del `double` (monotono: si los
    /// `double` difieren, deciden).
    pub fn numero(&self, v: &Decimal, vd: f64) -> bool {
        use std::cmp::Ordering::*;
        if self.op == Operador::Entre {
            return match (&self.desde, &self.hasta) {
                (Some(d), Some(h)) => v >= d && v <= h,
                _ => false,
            };
        }
        let Some(num) = &self.num else {
            return false;
        };
        let k = if vd < self.num_dbl {
            Less
        } else if vd > self.num_dbl {
            Greater
        } else {
            v.cmp(num)
        };
        match self.op {
            Operador::Igual => k == Equal,
            Operador::Distinto => k != Equal,
            Operador::Mayor => k == Greater,
            Operador::MayorIgual => k != Less,
            Operador::Menor => k == Less,
            Operador::MenorIgual => k != Greater,
            _ => false,
        }
    }

    /// Una fecha con intervalo `[a, b]` en segundos locales (§6.1: solapar
    /// para ES/ENTRE/RELATIVA; todo antes o despues para los demas).
    pub fn fecha(&self, a: i64, b: i64) -> bool {
        match self.op {
            Operador::Es | Operador::Entre | Operador::Relativa => b >= self.ini && a <= self.fin,
            Operador::NoEs => b < self.ini || a > self.fin,
            Operador::Antes => b < self.ini,
            Operador::Despues => a > self.fin,
            Operador::EnOAntes => b <= self.fin,
            Operador::EnODespues => a >= self.ini,
            _ => false,
        }
    }

    fn en_ids(&self, x: &str) -> bool {
        self.ids.as_ref().is_some_and(|s| s.contains(x))
    }

    /// Conjuntos (MULTI, PERSONA, RELACION): `vivos` son los elementos de la
    /// fila que cuentan; `nombres`, los nombres de las personas.
    pub fn conjunto(&self, vivos: &[&str], yo: &BTreeSet<String>, nombres: &[&str]) -> bool {
        let libre = |nombres: &[&str]| {
            self.texto_libre.as_ref().is_some_and(|q| {
                nombres
                    .iter()
                    .any(|n| normal::texto(n).contains(q.as_str()))
            })
        };
        match self.op {
            Operador::Contiene => vivos.iter().any(|v| self.en_ids(v)) || libre(nombres),
            Operador::NoContiene => !vivos.iter().any(|v| self.en_ids(v)) && !libre(nombres),
            Operador::TodasDe => self
                .ids
                .as_ref()
                .is_none_or(|s| s.iter().all(|x| vivos.contains(&x.as_str()))),
            Operador::SoyYo => vivos.iter().any(|v| yo.contains(*v)),
            _ => false,
        }
    }

    /// Una opcion viva (SELECCION, ESTADO) con su grupo.
    pub fn opcion(&self, id: &str, grupo_de: Option<GrupoEstado>) -> bool {
        match self.op {
            Operador::Es | Operador::AlgunaDe => self.en_ids(id),
            Operador::NoEs | Operador::NingunaDe => !self.en_ids(id),
            Operador::GrupoEs => grupo_de == self.grupo,
            _ => false,
        }
    }

    pub fn archivos(&self, tipos: &[Option<String>]) -> bool {
        let casa = |t: &Option<String>| t.is_some() && t.as_deref() == self.texto_libre.as_deref();
        match self.op {
            Operador::Contiene => tipos.iter().any(casa),
            Operador::NoContiene => !tipos.iter().any(casa),
            _ => false,
        }
    }
}

/// Tipo de un archivo para «Archivos contiene» (§6.1): imagen, pdf, plano,
/// audio, video u otro, por la extension. Un archivo del chat (`m`) no
/// lleva nombre en la fila: sin un resolutor (lo da quien conoce los
/// mensajes) no tiene tipo.
pub fn tipo_por_extension(r: &RefArchivo) -> Option<String> {
    // Con sus datos ya dice su tipo, tambien en otro aparato sin el mensaje.
    if let Some(d) = r.datos() {
        let ext = d.nombre.rsplit_once('.').map_or("", |(_, e)| e);
        return Some(
            d.tipo
                .clone()
                .unwrap_or_else(|| tipo_de_extension(ext).to_string()),
        );
    }
    let RefArchivo::Enlace(url) = r else {
        return None;
    };
    let sin = url.split(['?', '#']).next().unwrap_or("");
    let nombre = sin.rsplit('/').next().unwrap_or("");
    let ext = nombre.rsplit_once('.').map_or("", |(_, e)| e);
    Some(tipo_de_extension(ext).to_string())
}

pub fn tipo_de_extension(ext: &str) -> &'static str {
    match ext.to_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "heic" | "heif" | "bmp" | "svg" | "avif"
        | "tif" | "tiff" => "imagen",
        "pdf" => "pdf",
        "dwg" | "dxf" | "dwf" | "ifc" | "rvt" | "skp" => "plano",
        "mp3" | "m4a" | "aac" | "ogg" | "oga" | "opus" | "wav" | "flac" | "amr" => "audio",
        "mp4" | "m4v" | "mov" | "mkv" | "webm" | "avi" | "3gp" | "3gpp" => "video",
        _ => "otro",
    }
}
