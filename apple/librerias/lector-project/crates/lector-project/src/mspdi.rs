//! MSPDI: el XML de Microsoft Project («Guardar como XML»).

use std::collections::{HashMap, HashSet};

use crate::calculo;
use crate::calendario::{resolver_excepciones, ExcepcionCruda, Regla};
use crate::error::{ErrorLectura, Resultado};
use crate::modelo::*;
use crate::mpp::campos::{self, Familia};
use crate::texto::no_vacio;
use crate::tiempo::{fecha_iso, FechaHora};
use crate::xml::{self, Elemento};

fn entero(e: &Elemento, n: &str) -> Option<i64> {
    let t = e.valor(n)?;
    t.parse::<i64>().ok().or_else(|| {
        t.parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .map(|v| v as i64)
    })
}

fn i32_de(e: &Elemento, n: &str) -> Option<i32> {
    entero(e, n).and_then(|v| i32::try_from(v).ok())
}

/// Real con punto decimal; hay generadores que escriben coma.
fn real_de_texto(t: &str) -> Option<f64> {
    t.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
}

fn real(e: &Elemento, n: &str) -> Option<f64> {
    real_de_texto(e.valor(n)?)
}

fn logico(e: &Elemento, n: &str) -> Option<bool> {
    e.valor(n)
        .map(|t| t == "1" || t.eq_ignore_ascii_case("true"))
}

fn fecha(e: &Elemento, n: &str) -> Option<FechaHora> {
    fecha_iso(e.valor(n)?)
}

fn texto(e: &Elemento, n: &str) -> Option<String> {
    e.hijo(n).and_then(|h| no_vacio(h.texto.clone()))
}

/// Duracion XSD (`PT8H0M0S`, en general `PnYnMnDTnHnMnS`, con signo) -> minutos.
/// Un dia XSD vale 24 h; un mes, 30 dias; un ano, 365.
pub(crate) fn duracion_xsd(s: &str) -> Option<f64> {
    let s = s.trim();
    let (signo, s) = match s.strip_prefix('-') {
        Some(r) => (-1.0, r),
        None => (1.0, s),
    };
    let s = s.strip_prefix('P')?;
    let mut minutos = 0.0;
    let mut en_hora = false;
    let mut numero = String::new();
    for c in s.chars() {
        match c {
            'T' => en_hora = true,
            '0'..='9' | '.' | ',' => numero.push(if c == ',' { '.' } else { c }),
            _ => {
                let v: f64 = numero.parse().ok()?;
                numero.clear();
                minutos += v * match (c, en_hora) {
                    ('Y', false) => 365.0 * 1440.0,
                    ('M', false) => 30.0 * 1440.0,
                    ('W', false) => 7.0 * 1440.0,
                    ('D', false) => 1440.0,
                    ('H', true) => 60.0,
                    ('M', true) => 1.0,
                    ('S', true) => 1.0 / 60.0,
                    _ => return None,
                };
            }
        }
    }
    (numero.is_empty() && minutos.is_finite()).then_some(signo * minutos)
}

/// Codigo de formato de duracion -> (unidad, estimada). `None`: usar el formato por defecto.
fn formato(codigo: i64) -> Option<(Unidad, bool)> {
    let base = |c: i64| -> Option<Unidad> {
        Some(match c {
            3 => Unidad::Minutos,
            4 => Unidad::MinutosT,
            5 => Unidad::Horas,
            6 => Unidad::HorasT,
            7 => Unidad::Dias,
            8 => Unidad::DiasT,
            9 => Unidad::Semanas,
            10 => Unidad::SemanasT,
            11 => Unidad::Meses,
            12 => Unidad::MesesT,
            19 => Unidad::Porcentaje,
            20 => Unidad::PorcentajeT,
            _ => return None,
        })
    };
    match codigo {
        35..=44 => base(codigo - 32).map(|u| (u, true)),
        51 => Some((Unidad::Porcentaje, true)),
        52 => Some((Unidad::PorcentajeT, true)),
        53 => Some((Unidad::Dias, true)),
        _ => base(codigo).map(|u| (u, false)),
    }
}

struct Lector {
    conv: Conversion,
    /// Unidad del formato por defecto del proyecto (horas si no lo dice).
    unidad: Unidad,
}

impl Lector {
    fn unidad_de(&self, e: &Elemento, campo: &str) -> (Unidad, bool) {
        entero(e, campo)
            .and_then(formato)
            .unwrap_or((self.unidad, false))
    }

    /// Una duracion XSD presentada en la unidad dada.
    fn duracion(&self, e: &Elemento, campo: &str, unidad: (Unidad, bool)) -> Option<Duracion> {
        let minutos = duracion_xsd(e.valor(campo)?)?;
        let (u, estimada) = unidad;
        let valor = if u.es_porcentaje() {
            minutos
        } else {
            self.conv.desde_minutos(minutos, u)
        };
        Some(Duracion {
            valor,
            unidad: u,
            estimada,
        })
    }

    fn horas(&self, e: &Elemento, campo: &str) -> Option<f64> {
        duracion_xsd(e.valor(campo)?).map(|m| m / 60.0)
    }
}

/// `hh:mm:ss` -> minutos del dia.
fn hora(t: &str) -> Option<u16> {
    let mut p = t.trim().split(':');
    let h: u16 = p.next()?.parse().ok().filter(|h| *h <= 24)?;
    let m: u16 = p.next().unwrap_or("0").parse().ok().filter(|m| *m < 60)?;
    Some((h * 60 + m).min(1440))
}

fn tramos(e: &Elemento) -> Vec<Tramo> {
    let Some(wt) = e.hijo("WorkingTimes") else {
        return Vec::new();
    };
    wt.hijos_de("WorkingTime")
        .filter_map(|w| {
            let desde = hora(w.valor("FromTime")?)?;
            // 00:00 como fin es la medianoche del final del dia.
            let hasta = match hora(w.valor("ToTime")?)? {
                0 => 1440,
                h => h,
            };
            (hasta > desde).then_some(Tramo { desde, hasta })
        })
        .collect()
}

/// Los `WeekDay` de un calendario o de una semana laboral: la semana y las excepciones al estilo
/// antiguo (`DayType` 0).
fn dias_de_semana(
    e: &Elemento,
    por_defecto: &dyn Fn(usize) -> Dia,
) -> (Semana, Vec<ExcepcionCruda>) {
    let mut semana: Semana = std::array::from_fn(por_defecto);
    let mut antiguas = Vec::new();
    let Some(wd) = e.hijo("WeekDays") else {
        return (semana, antiguas);
    };
    for d in wd.hijos_de("WeekDay") {
        let laborable = logico(d, "DayWorking").unwrap_or(false);
        let mut t = tramos(d);
        if laborable && t.is_empty() && d.hijo("WorkingTimes").is_none() {
            t = tramos_estandar();
        }
        match entero(d, "DayType") {
            Some(n @ 1..=7) => {
                // 1 = domingo ... 7 = sabado -> 0 = lunes ... 6 = domingo.
                let i = ((n + 5) % 7) as usize;
                semana[i] = if laborable && !t.is_empty() {
                    Dia::Laborable(t)
                } else {
                    Dia::NoLaborable
                };
            }
            Some(0) => {
                let Some(tp) = d.hijo("TimePeriod") else {
                    continue;
                };
                let (a, b) = (fecha(tp, "FromDate"), fecha(tp, "ToDate"));
                let Some(desde) = a.or(b) else { continue };
                antiguas.push(ExcepcionCruda {
                    nombre: None,
                    desde: desde.fecha,
                    hasta: Some(b.or(a).map_or(desde.fecha, |x| x.fecha)),
                    tramos: if laborable { t } else { Vec::new() },
                    regla: None,
                    repeticiones: 0,
                    diaria: false,
                });
            }
            _ => {}
        }
    }
    (semana, antiguas)
}

fn excepcion(x: &Elemento) -> Option<ExcepcionCruda> {
    let tp = x.hijo("TimePeriod");
    let a = tp.and_then(|t| fecha(t, "FromDate"));
    let b = tp.and_then(|t| fecha(t, "ToDate"));
    let desde = a.or(b)?.fecha;
    let hasta = b.or(a).map(|f| f.fecha);
    let laborable = logico(x, "DayWorking").unwrap_or(false);
    let n = |campo: &str| entero(x, campo).unwrap_or(0).clamp(0, 100_000) as u32;
    let cada = n("Period").max(1);
    let dia_semana = n("MonthItem").saturating_sub(3) % 7;
    let mut diaria = false;
    let regla = match n("Type") {
        1 => {
            diaria = true;
            None
        }
        7 if cada <= 1 => {
            diaria = true;
            None
        }
        7 => Some(Regla::Diaria { cada }),
        6 => Some(Regla::Semanal {
            dias: (n("DaysOfWeek") & 0x7F) as u8,
            cada,
        }),
        4 => Some(Regla::MensualDia {
            dia: n("MonthDay"),
            cada,
        }),
        5 => Some(Regla::MensualRelativa {
            posicion: n("MonthPosition"),
            dia_semana,
            cada,
        }),
        2 => Some(Regla::AnualFecha {
            mes: n("Month") + 1,
            dia: n("MonthDay"),
        }),
        3 => Some(Regla::AnualRelativa {
            mes: n("Month") + 1,
            posicion: n("MonthPosition"),
            dia_semana,
        }),
        _ => None,
    };
    Some(ExcepcionCruda {
        nombre: texto(x, "Name"),
        desde,
        hasta,
        tramos: if laborable { tramos(x) } else { Vec::new() },
        regla,
        repeticiones: n("Occurrences"),
        diaria,
    })
}

fn calendarios(raiz: &Elemento) -> Vec<Calendario> {
    let estandar = semana_estandar();
    let Some(cs) = raiz.hijo("Calendars") else {
        return Vec::new();
    };
    let existentes: HashSet<i32> = cs
        .hijos_de("Calendar")
        .filter_map(|c| i32_de(c, "UID"))
        .collect();
    let mut salida: Vec<Calendario> = Vec::new();
    let mut vistos = HashSet::new();
    for c in cs.hijos_de("Calendar") {
        let Some(uid) = i32_de(c, "UID") else {
            continue;
        };
        if !vistos.insert(uid) {
            continue;
        }
        // Una base inexistente o que apunta a si mismo: calendario base.
        let base =
            i32_de(c, "BaseCalendarUID").filter(|b| *b != uid && *b >= 0 && existentes.contains(b));
        let por_defecto = |i: usize| {
            if base.is_some() {
                Dia::Heredado
            } else {
                estandar[i].clone()
            }
        };
        let (semana, antiguas) = dias_de_semana(c, &por_defecto);
        // Project 2007+ escribe las excepciones dos veces: si hay bloque `Exceptions`, manda ese.
        let crudas = match c.hijo("Exceptions") {
            Some(ex) => ex.hijos_de("Exception").filter_map(excepcion).collect(),
            None => antiguas,
        };
        let semanas = c
            .hijo("WorkWeeks")
            .map(|ww| {
                ww.hijos_de("WorkWeek")
                    .map(|w| {
                        let tp = w.hijo("TimePeriod");
                        SemanaLaboral {
                            nombre: texto(w, "Name"),
                            desde: tp.and_then(|t| fecha(t, "FromDate")).map(|f| f.fecha),
                            hasta: tp.and_then(|t| fecha(t, "ToDate")).map(|f| f.fecha),
                            dias: dias_de_semana(w, &|_| Dia::Heredado).0,
                        }
                    })
                    .filter(|s| s.dias.iter().any(|d| *d != Dia::Heredado))
                    .collect()
            })
            .unwrap_or_default();
        salida.push(Calendario {
            uid,
            nombre: texto(c, "Name").unwrap_or_default(),
            base,
            recurso: None,
            semana,
            excepciones: resolver_excepciones(crudas),
            semanas,
        });
    }
    salida
}

/// Definiciones de campos personalizados y codigos de esquema: alias y listas de valores.
#[derive(Default)]
struct Definiciones {
    alias: Vec<Alias>,
    /// FieldID -> (ValueID -> (texto, padre)).
    valores: HashMap<u32, HashMap<i64, (String, i64)>>,
}

fn definiciones(raiz: &Elemento) -> Definiciones {
    let mut d = Definiciones::default();
    let mut con_alias: HashSet<u32> = HashSet::new();
    let mut por_lista: HashMap<String, u32> = HashMap::new();
    let poner = |d: &mut Definiciones,
                 con_alias: &mut HashSet<u32>,
                 id: u32,
                 alias: Option<String>,
                 nombre: Option<String>| {
        let Some(alias) = alias else { return };
        if !con_alias.insert(id) {
            return;
        }
        let (entidad, campo) = match campos::nombre_personalizado(id) {
            Some(x) => x,
            // Campos de empresa: se identifican por su nombre.
            None => match (id >> 16, nombre) {
                (0x0B40, Some(n)) => (Entidad::Tarea, n),
                (0x0C40, Some(n)) => (Entidad::Recurso, n),
                (0x0F40, Some(n)) => (Entidad::Asignacion, n),
                _ => return,
            },
        };
        d.alias.push(Alias {
            entidad,
            campo,
            alias,
        });
    };
    if let Some(ea) = raiz.hijo("ExtendedAttributes") {
        for a in ea.hijos_de("ExtendedAttribute") {
            let Some(id) = entero(a, "FieldID").and_then(|v| u32::try_from(v).ok()) else {
                continue;
            };
            if let Some(l) = texto(a, "Ltuid") {
                por_lista.insert(l.to_ascii_lowercase(), id);
            }
            let nombre = texto(a, "FieldName").filter(|_| id & 0x8000 != 0);
            let alias = texto(a, "Alias").or_else(|| nombre.clone());
            poner(&mut d, &mut con_alias, id, alias, nombre);
            if let Some(vl) = a.hijo("ValueList") {
                let m = d.valores.entry(id).or_default();
                for v in vl.hijos_de("Value") {
                    if let (Some(k), Some(t)) = (entero(v, "ID"), texto(v, "Value")) {
                        m.insert(k, (t, 0));
                    }
                }
            }
        }
    }
    if let Some(oc) = raiz.hijo("OutlineCodes") {
        for c in oc.hijos_de("OutlineCode") {
            let id = entero(c, "FieldID")
                .and_then(|v| u32::try_from(v).ok())
                .or_else(|| {
                    texto(c, "Guid").and_then(|g| por_lista.get(&g.to_ascii_lowercase()).copied())
                });
            let Some(id) = id else { continue };
            poner(&mut d, &mut con_alias, id, texto(c, "Alias"), None);
            if let Some(vs) = c.hijo("Values") {
                let m = d.valores.entry(id).or_default();
                for v in vs.hijos_de("Value") {
                    if let (Some(k), Some(t)) = (entero(v, "ValueID"), texto(v, "Value")) {
                        m.insert(k, (t, entero(v, "ParentValueID").unwrap_or(0)));
                    }
                }
            }
        }
    }
    d
}

impl Definiciones {
    /// El texto de un valor de lista precedido por los de sus padres.
    fn ruta(&self, id: u32, valor: i64) -> Option<String> {
        let m = self.valores.get(&id)?;
        let mut partes = vec![m.get(&valor)?.0.clone()];
        let mut actual = valor;
        for _ in 0..64 {
            let padre = m.get(&actual)?.1;
            match m.get(&padre) {
                Some(p) if padre != actual => partes.push(p.0.clone()),
                _ => break,
            }
            actual = padre;
        }
        partes.reverse();
        Some(partes.join("."))
    }
}

/// Los valores de campos personalizados de una tarea, recurso o asignacion.
fn personalizados(e: &Elemento, l: &Lector, defs: &Definiciones) -> Vec<Campo> {
    let mut salida: Vec<Campo> = Vec::new();
    let mut poner = |nombre: String, valor: Valor| {
        if !salida.iter().any(|c| c.nombre == nombre) {
            salida.push(Campo { nombre, valor });
        }
    };
    for a in e.hijos_de("ExtendedAttribute") {
        let Some(id) = entero(a, "FieldID").and_then(|v| u32::try_from(v).ok()) else {
            continue;
        };
        let Some((_, fam, n)) = campos::personalizado(id) else {
            continue;
        };
        // El valor directo o, si no, el de la lista de valores del campo.
        let crudo =
            texto(a, "Value").or_else(|| entero(a, "ValueID").and_then(|v| defs.ruta(id, v)));
        let Some(crudo) = crudo else { continue };
        let valor = match fam {
            Familia::Texto | Familia::Codigo | Familia::IndiceCodigo => Some(Valor::Texto(crudo)),
            Familia::Numero => real_de_texto(&crudo)
                .filter(|v| *v != 0.0)
                .map(Valor::Numero),
            Familia::Costo => real_de_texto(&crudo)
                .filter(|v| *v != 0.0)
                .map(|v| Valor::Costo(v / 100.0)),
            Familia::Marca => (crudo.trim() == "1" || crudo.trim().eq_ignore_ascii_case("true"))
                .then_some(Valor::SiNo(true)),
            Familia::Fecha | Familia::Comienzo | Familia::Fin => {
                fecha_iso(&crudo).map(Valor::Fecha)
            }
            Familia::Duracion => duracion_xsd(&crudo).map(|m| {
                let (u, estimada) = l.unidad_de(a, "DurationFormat");
                Valor::Duracion(Duracion {
                    valor: if u.es_porcentaje() {
                        m
                    } else {
                        l.conv.desde_minutos(m, u)
                    },
                    unidad: u,
                    estimada,
                })
            }),
        };
        if let Some(v) = valor {
            poner(fam.nombre(n), v);
        }
    }
    for c in e.hijos_de("OutlineCode") {
        let Some(id) = entero(c, "FieldID").and_then(|v| u32::try_from(v).ok()) else {
            continue;
        };
        let Some((_, fam, n)) = campos::personalizado(id) else {
            continue;
        };
        if let Some(t) = entero(c, "ValueID")
            .and_then(|v| defs.ruta(id, v))
            .and_then(no_vacio)
        {
            poner(fam.nombre(n), Valor::Texto(t));
        }
    }
    salida
}

fn tarea(
    e: &Elemento,
    l: &Lector,
    defs: &Definiciones,
    cals: &HashSet<i32>,
) -> Option<(Tarea, Option<i32>, Vec<Vinculo>)> {
    let uid = i32_de(e, "UID")?;
    let id = i32_de(e, "ID");
    if logico(e, "IsNull") == Some(true) {
        return Some((Tarea::nula(uid, id.unwrap_or(0)), id, Vec::new()));
    }
    let mut t = Tarea::nueva(uid, id.unwrap_or(0));
    let unidad = l.unidad_de(e, "DurationFormat");
    t.nombre = e.hijo("Name").map(|h| h.texto.clone()).unwrap_or_default();
    t.edt = texto(e, "WBS");
    t.numero_esquema = texto(e, "OutlineNumber");
    t.nivel = i32_de(e, "OutlineLevel")
        .unwrap_or(if uid == 0 { 0 } else { 1 })
        .clamp(0, 1000);
    t.inicio = fecha(e, "Start");
    t.fin = fecha(e, "Finish");
    t.duracion = l.duracion(e, "Duration", unidad);
    t.trabajo = l.duracion(e, "Work", (unidad.0, false));
    t.inicio_real = fecha(e, "ActualStart");
    t.fin_real = fecha(e, "ActualFinish");
    t.inicio_temprano = fecha(e, "EarlyStart");
    t.fin_temprano = fecha(e, "EarlyFinish");
    t.inicio_tardio = fecha(e, "LateStart");
    t.fin_tardio = fecha(e, "LateFinish");
    t.porcentaje = real(e, "PercentComplete");
    t.porcentaje_trabajo = real(e, "PercentWorkComplete");
    t.hito = logico(e, "Milestone").unwrap_or(false);
    t.critica = logico(e, "Critical").unwrap_or(false);
    t.activa = logico(e, "Active").unwrap_or(true);
    t.manual = logico(e, "Manual").unwrap_or(false);
    // Las holguras vienen en decimas de minuto de tiempo laborable.
    t.holgura_total = real(e, "TotalSlack").map(|v| Duracion::nueva(v / 10.0, Unidad::Minutos));
    t.holgura_libre = real(e, "FreeSlack").map(|v| Duracion::nueva(v / 10.0, Unidad::Minutos));
    t.costo = real(e, "Cost").map(|v| v / 100.0);
    t.costo_real = real(e, "ActualCost").map(|v| v / 100.0);
    t.costo_fijo = real(e, "FixedCost").map(|v| v / 100.0);
    t.restriccion =
        Restriccion::de_codigo(entero(e, "ConstraintType").unwrap_or(0).clamp(0, 99) as u32);
    t.fecha_restriccion = fecha(e, "ConstraintDate");
    t.fecha_limite = fecha(e, "Deadline");
    t.prioridad = i32_de(e, "Priority").map(|v| v.clamp(0, 1000));
    t.calendario = i32_de(e, "CalendarUID").filter(|c| *c >= 0 && cals.contains(c));
    t.notas = texto(e, "Notes");
    t.hipervinculo = texto(e, "HyperlinkAddress").or_else(|| texto(e, "Hyperlink"));
    t.subproyecto = texto(e, "SubprojectName").is_some();
    t.externa = logico(e, "ExternalTask").unwrap_or(false);
    if t.hito && t.fin.is_none() {
        t.fin = t.inicio;
    }
    // Lineas base: si un numero se repite, vale el ultimo.
    for b in e.hijos_de("Baseline") {
        let numero = entero(b, "Number").unwrap_or(0);
        if !(0..=10).contains(&numero) {
            continue;
        }
        let lb = LineaBase {
            numero: numero as u8,
            inicio: fecha(b, "Start"),
            fin: fecha(b, "Finish"),
            duracion: l.duracion(b, "Duration", (unidad.0, false)),
            trabajo: l.horas(b, "Work"),
            costo: real(b, "Cost").map(|v| v / 100.0),
        };
        t.lineas_base.retain(|x| x.numero != lb.numero);
        if !lb.vacia() {
            t.lineas_base.push(lb);
        }
    }
    t.lineas_base.sort_by_key(|x| x.numero);
    t.campos = personalizados(e, l, defs);
    let mut vinculos = Vec::new();
    for p in e.hijos_de("PredecessorLink") {
        if logico(p, "CrossProject") == Some(true) {
            continue;
        }
        let Some(pred) = i32_de(p, "PredecessorUID") else {
            continue;
        };
        let (u, _) = entero(p, "LagFormat")
            .and_then(formato)
            .unwrap_or((l.unidad, false));
        let lag = real(p, "LinkLag").unwrap_or(0.0);
        let valor = if u.es_porcentaje() {
            lag
        } else {
            l.conv.desde_minutos(lag / 10.0, u)
        };
        let tipo = TipoVinculo::de_codigo(entero(p, "Type").unwrap_or(1).clamp(0, 99) as u32);
        vinculos.push(Vinculo {
            predecesora: pred,
            sucesora: uid,
            tipo,
            posposicion: Duracion::nueva(valor, u),
        });
    }
    Some((t, id, vinculos))
}

pub fn leer(datos: &[u8]) -> Resultado<Proyecto> {
    let raiz = xml::leer(datos)?;
    if raiz.nombre != "Project" {
        return Err(ErrorLectura::Xml(format!(
            "el raíz es <{}>, no <Project>",
            raiz.nombre
        )));
    }
    let mut p = Proyecto::nuevo(Origen::Mspdi);
    {
        let pr = &mut p.propiedades;
        pr.titulo = texto(&raiz, "Title");
        pr.asunto = texto(&raiz, "Subject");
        pr.autor = texto(&raiz, "Author");
        pr.empresa = texto(&raiz, "Company");
        pr.responsable = texto(&raiz, "Manager");
        pr.categoria = texto(&raiz, "Category");
        pr.creado = fecha(&raiz, "CreationDate");
        pr.guardado = fecha(&raiz, "LastSaved");
        pr.inicio = fecha(&raiz, "StartDate");
        pr.fin = fecha(&raiz, "FinishDate");
        pr.fecha_estado = fecha(&raiz, "StatusDate");
        pr.desde_el_comienzo = logico(&raiz, "ScheduleFromStart").unwrap_or(true);
        let positivo = |v: Option<f64>, d: f64| v.filter(|x| *x > 0.0).unwrap_or(d);
        pr.conversion.minutos_dia = positivo(real(&raiz, "MinutesPerDay"), 480.0);
        pr.conversion.minutos_semana = positivo(real(&raiz, "MinutesPerWeek"), 2400.0);
        pr.conversion.dias_mes = positivo(real(&raiz, "DaysPerMonth"), 20.0);
        pr.moneda = texto(&raiz, "CurrencySymbol");
        pr.codigo_moneda = texto(&raiz, "CurrencyCode");
        pr.limite_critica = i32_de(&raiz, "CriticalSlackLimit").unwrap_or(0);
        pr.version_aplicacion = entero(&raiz, "SaveVersion").and_then(|v| u32::try_from(v).ok());
        pr.unidad_duracion = entero(&raiz, "DurationFormat")
            .and_then(formato)
            .map_or(Unidad::Horas, |x| x.0);
    }
    let l = Lector {
        conv: p.propiedades.conversion,
        unidad: p.propiedades.unidad_duracion,
    };
    let defs = definiciones(&raiz);
    p.calendarios = calendarios(&raiz);
    let cals: HashSet<i32> = p.calendarios.iter().map(|c| c.uid).collect();

    // Tareas. Los ID pueden faltar, repetirse o venir desordenados en archivos de terceros.
    let mut vinculos = Vec::new();
    let mut ids: Vec<Option<i32>> = Vec::new();
    let mut vistos = HashSet::new();
    if let Some(ts) = raiz.hijo("Tasks") {
        for e in ts.hijos_de("Task") {
            let Some((t, id, vs)) = tarea(e, &l, &defs, &cals) else {
                continue;
            };
            if !vistos.insert(t.uid) {
                continue;
            }
            p.tareas.push(t);
            ids.push(id);
            vinculos.extend(vs);
        }
    }
    let menor = ids
        .iter()
        .flatten()
        .min()
        .copied()
        .or_else(|| p.tareas.iter().map(|t| t.uid).min());
    let mut contador = if menor == Some(0) { 0 } else { 1 };
    for (t, id) in p.tareas.iter_mut().zip(&ids) {
        match id {
            Some(i) if *i >= contador => {
                t.id = *i;
                contador = i.saturating_add(1);
            }
            _ => {
                t.id = contador;
                contador = contador.saturating_add(1);
            }
        }
    }
    calculo::ordenar_por_id(&mut p.tareas);
    let madres = calculo::madres_por_nivel(&p.tareas);
    calculo::aplicar_jerarquia(&mut p.tareas, &madres, true);
    // La tarea de ID unico 0 es siempre resumen.
    if let Some(t) = p.tareas.iter_mut().find(|t| t.uid == 0 && !t.nula) {
        t.resumen = true;
        // Los comentarios del proyecto son las notas de la tarea 0.
        p.propiedades.comentarios = t.notas.clone();
    }
    calculo::repartir_vinculos(&mut p.tareas, vinculos);

    // Recursos.
    if let Some(rs) = raiz.hijo("Resources") {
        let mut vistos = HashSet::new();
        for (orden, e) in rs.hijos_de("Resource").enumerate() {
            let Some(uid) = i32_de(e, "UID") else {
                continue;
            };
            if !vistos.insert(uid) {
                continue;
            }
            let mut r = Recurso::nuevo(uid, i32_de(e, "ID").unwrap_or(orden as i32));
            r.nombre = e.hijo("Name").map(|h| h.texto.clone()).unwrap_or_default();
            // El recurso interno sin nombre que Project escribe siempre.
            if uid == 0 && r.nombre.trim().is_empty() {
                continue;
            }
            r.tipo = match (entero(e, "Type"), logico(e, "IsCostResource")) {
                (_, Some(true)) | (Some(2), _) => TipoRecurso::Costo,
                (Some(0), _) => TipoRecurso::Material,
                _ => TipoRecurso::Trabajo,
            };
            r.iniciales = texto(e, "Initials");
            r.grupo = texto(e, "Group");
            r.correo = texto(e, "EmailAddress");
            r.etiqueta_material = texto(e, "MaterialLabel");
            r.codigo = texto(e, "Code");
            // Los valores del propio recurso son los vigentes al guardar: no dependen de hoy.
            r.capacidad = real(e, "MaxUnits").map(|v| v * 100.0);
            r.tasa = real(e, "StandardRate");
            r.tasa_extra = real(e, "OvertimeRate");
            r.costo_por_uso = real(e, "CostPerUse").map(|v| v / 100.0);
            r.costo = real(e, "Cost").map(|v| v / 100.0);
            r.trabajo = l
                .horas(e, "Work")
                .map(|h| Duracion::nueva(h, Unidad::Horas));
            r.calendario = i32_de(e, "CalendarUID").filter(|c| *c >= 0 && cals.contains(c));
            r.notas = texto(e, "Notes");
            r.campos = personalizados(e, &l, &defs);
            p.recursos.push(r);
        }
    }

    // Asignaciones.
    if let Some(asg) = raiz.hijo("Assignments") {
        let tareas: HashSet<i32> = p.tareas.iter().filter(|t| !t.nula).map(|t| t.uid).collect();
        let recursos: HashSet<i32> = p.recursos.iter().map(|r| r.uid).collect();
        for (orden, e) in asg.hijos_de("Assignment").enumerate() {
            let Some(tarea) = i32_de(e, "TaskUID").filter(|t| tareas.contains(t)) else {
                continue;
            };
            let recurso = i32_de(e, "ResourceUID").filter(|r| recursos.contains(r));
            let mut a =
                Asignacion::nueva(i32_de(e, "UID").unwrap_or(orden as i32 + 1), tarea, recurso);
            a.unidades = real(e, "Units").map(|v| v * 100.0);
            a.trabajo = l.horas(e, "Work");
            a.trabajo_real = l.horas(e, "ActualWork");
            a.trabajo_restante = l.horas(e, "RemainingWork");
            a.costo = real(e, "Cost").map(|v| v / 100.0);
            a.costo_real = real(e, "ActualCost").map(|v| v / 100.0);
            a.inicio = fecha(e, "Start");
            a.fin = fecha(e, "Finish");
            a.notas = texto(e, "Notes");
            a.campos = personalizados(e, &l, &defs);
            p.asignaciones.push(a);
        }
    }

    // Calendarios derivados: se llaman como su recurso y solo se entregan si alguien los usa.
    let mut usados: HashSet<i32> = p.tareas.iter().filter_map(|t| t.calendario).collect();
    for r in &p.recursos {
        if let Some(c) = r.calendario {
            usados.insert(c);
            if let Some(cal) = p.calendarios.iter_mut().find(|k| k.uid == c) {
                if cal.base.is_some() {
                    cal.recurso = Some(r.uid);
                    if cal.nombre.trim().is_empty() {
                        cal.nombre = r.nombre.clone();
                    }
                }
            }
        }
    }
    let bases: HashSet<i32> = p.calendarios.iter().filter_map(|c| c.base).collect();
    p.calendarios
        .retain(|c| c.base.is_none() || usados.contains(&c.uid) || bases.contains(&c.uid));
    let pedido = i32_de(&raiz, "CalendarUID");
    p.propiedades.calendario = pedido
        .filter(|u| p.calendarios.iter().any(|c| c.uid == *u))
        .or_else(|| p.calendarios.first().map(|c| c.uid));
    p.alias = defs.alias;
    calculo::completar_fechas_del_proyecto(&mut p);
    Ok(p)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn duraciones_xsd() {
        assert_eq!(duracion_xsd("PT16H0M0S"), Some(960.0));
        assert_eq!(duracion_xsd("-PT1H30M"), Some(-90.0));
        assert_eq!(duracion_xsd("P1DT1H"), Some(1500.0));
        assert_eq!(duracion_xsd("hola"), None);
        assert_eq!(duracion_xsd("PT"), Some(0.0));
        let l = Lector {
            conv: Conversion::default(),
            unidad: Unidad::Horas,
        };
        let e =
            xml::leer(b"<T><Duration>PT16H0M0S</Duration><DurationFormat>7</DurationFormat></T>")
                .unwrap();
        let d = l
            .duracion(&e, "Duration", l.unidad_de(&e, "DurationFormat"))
            .unwrap();
        assert_eq!((d.valor, d.unidad), (2.0, Unidad::Dias));
    }

    #[test]
    fn posposicion() {
        let x = b"<Project><Tasks><Task><UID>1</UID><ID>1</ID><Name>a</Name></Task><Task><UID>2</UID><ID>2</ID><Name>b</Name><PredecessorLink><PredecessorUID>1</PredecessorUID><Type>3</Type><LinkLag>4800</LinkLag><LagFormat>7</LagFormat></PredecessorLink></Task></Tasks></Project>";
        let p = leer(x).unwrap();
        let v = &p.tareas[1].predecesoras[0];
        assert_eq!(
            (
                v.predecesora,
                v.tipo,
                v.posposicion.valor,
                v.posposicion.unidad
            ),
            (1, TipoVinculo::CC, 1.0, Unidad::Dias)
        );
    }

    #[test]
    fn no_admitidos() {
        assert!(matches!(
            leer(b"<!DOCTYPE Project><Project/>"),
            Err(ErrorLectura::Xml(_))
        ));
        assert!(matches!(
            leer(b"<Otra><Project/></Otra>"),
            Err(ErrorLectura::Xml(_))
        ));
    }
}
