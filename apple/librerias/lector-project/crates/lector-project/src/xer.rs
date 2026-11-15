//! Primavera P6 (XER): un volcado de tablas en texto. El modelo de salida piensa como Project, asi
//! que cada elemento de la EDT se entrega como tarea resumen y sus datos se acumulan de las hijas.

use std::collections::{HashMap, HashSet};

use crate::calendario::{resolver_excepciones, Calendarios, ExcepcionCruda};
use crate::error::{ErrorLectura, Resultado};
use crate::modelo::*;
use crate::texto;
use crate::tiempo::{fecha_iso, Fecha, FechaHora};

/// Dias entre el 30-dic-1899 (el origen de las fechas «de serie») y 1970-01-01.
const SERIE_1970: i64 = 25_569;
const MAX_ANIDAMIENTO: usize = 32;

#[derive(Default)]
struct Tabla {
    columnas: HashMap<String, usize>,
    filas: Vec<Vec<String>>,
}

impl Tabla {
    fn v<'a>(&self, fila: &'a [String], columna: &str) -> Option<&'a str> {
        fila.get(*self.columnas.get(columna)?)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())
    }

    fn fecha(&self, fila: &[String], columna: &str) -> Option<FechaHora> {
        fecha_iso(self.v(fila, columna)?)
    }

    fn id(&self, fila: &[String], columna: &str) -> Option<i64> {
        self.v(fila, columna)?.parse().ok()
    }

    fn tiene(&self, columna: &str) -> bool {
        self.columnas.contains_key(columna)
    }
}

/// Campos de una linea: separados por tabulador; un valor que empieza por comilla llega hasta la
/// de cierre y `""` es una comilla.
fn campos_de(linea: &str) -> Vec<String> {
    linea
        .split('\t')
        .map(|c| match c.strip_prefix('"') {
            Some(r) => r.strip_suffix('"').unwrap_or(r).replace("\"\"", "\""),
            None => c.to_string(),
        })
        .collect()
}

struct Archivo {
    tablas: HashMap<String, Tabla>,
    moneda: Option<String>,
    decimal: char,
    miles: char,
}

static VACIA: std::sync::OnceLock<Tabla> = std::sync::OnceLock::new();

impl Archivo {
    fn tabla(&self, nombre: &str) -> &Tabla {
        self.tablas
            .get(nombre)
            .unwrap_or_else(|| VACIA.get_or_init(Tabla::default))
    }

    /// Numero con el separador decimal y de miles de la moneda por defecto.
    fn num(&self, t: &Tabla, fila: &[String], columna: &str) -> Option<f64> {
        let s = t.v(fila, columna)?;
        let limpio: String = s
            .chars()
            .filter(|c| *c != self.miles && !c.is_whitespace())
            .map(|c| if c == self.decimal { '.' } else { c })
            .collect();
        limpio.parse::<f64>().ok().filter(|v| v.is_finite())
    }
}

fn analizar(datos: &[u8]) -> Archivo {
    let sin_bom = datos.strip_prefix(&[0xEF, 0xBB, 0xBF]).unwrap_or(datos);
    let texto = texto::utf8_o_1252(sin_bom);
    let mut a = Archivo {
        tablas: HashMap::new(),
        moneda: None,
        decimal: '.',
        miles: ',',
    };
    let mut actual: Option<String> = None;
    for linea in texto.split(['\n']) {
        let linea = linea.trim_end_matches('\r');
        let Some((marca, resto)) = linea.split_once('\t').or(Some((linea, ""))) else {
            continue;
        };
        match marca.trim() {
            "ERMHDR" => {
                a.moneda = campos_de(resto)
                    .get(7)
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
            }
            "%T" => {
                let nombre = resto.trim().to_ascii_uppercase();
                a.tablas.entry(nombre.clone()).or_default();
                actual = Some(nombre);
            }
            "%F" => {
                if let Some(t) = actual.as_ref().and_then(|n| a.tablas.get_mut(n)) {
                    t.columnas = campos_de(resto)
                        .into_iter()
                        .enumerate()
                        .map(|(i, c)| (c.trim().to_string(), i))
                        .collect();
                }
            }
            "%R" => {
                if let Some(t) = actual.as_ref().and_then(|n| a.tablas.get_mut(n)) {
                    t.filas.push(campos_de(resto));
                }
            }
            "%E" => break,
            _ => {}
        }
    }
    // Separadores de la moneda por defecto.
    if let Some(m) = a.moneda.clone() {
        let t = a.tabla("CURRTYPE");
        if let Some(f) = t
            .filas
            .iter()
            .find(|f| t.v(f, "curr_short_name") == Some(m.as_str()))
        {
            let dec = t.v(f, "decimal_symbol").and_then(|s| s.chars().next());
            let mil = t.v(f, "digit_group_symbol").and_then(|s| s.chars().next());
            if let Some(d) = dec {
                a.decimal = d;
            }
            a.miles = mil
                .filter(|m| Some(*m) != dec)
                .unwrap_or(if a.decimal == ',' { '.' } else { ',' });
        }
    }
    a
}

/// Un registro del texto estructurado de `clndr_data`.
#[derive(Debug, Default)]
struct Nodo {
    nombre: String,
    atributos: Vec<(String, String)>,
    hijos: Vec<Nodo>,
}

impl Nodo {
    fn atributo(&self, clave: &str) -> Option<&str> {
        self.atributos
            .iter()
            .find(|a| a.0 == clave)
            .map(|a| a.1.as_str())
    }

    fn hijo(&self, nombre: &str) -> Option<&Nodo> {
        self.hijos.iter().find(|h| h.nombre == nombre)
    }
}

/// `registro := "(" numero "||" nombre "(" atributos ")" "(" registro* ")" ")"`. Tolerante: si el
/// texto se corta, devuelve lo leido.
fn registro(b: &[u8], pos: &mut usize, nivel: usize) -> Option<Nodo> {
    let blancos = |pos: &mut usize| {
        while *pos < b.len() && (b[*pos].is_ascii_whitespace() || b[*pos] < 0x20 || b[*pos] == 0x7F)
        {
            *pos += 1;
        }
    };
    blancos(pos);
    if b.get(*pos) != Some(&b'(') || nivel > MAX_ANIDAMIENTO {
        return None;
    }
    *pos += 1;
    // numero "||"
    let barras = b[*pos..].windows(2).position(|w| w == b"||")?;
    *pos += barras + 2;
    let fin_nombre = b[*pos..].iter().position(|c| *c == b'(')?;
    let mut n = Nodo {
        nombre: String::from_utf8_lossy(&b[*pos..*pos + fin_nombre])
            .trim()
            .to_string(),
        ..Default::default()
    };
    *pos += fin_nombre + 1;
    let Some(fin_attrs) = b[*pos..].iter().position(|c| *c == b')') else {
        return Some(n);
    };
    let attrs = String::from_utf8_lossy(&b[*pos..*pos + fin_attrs]).into_owned();
    let partes: Vec<&str> = attrs.split('|').collect();
    for par in partes.chunks(2) {
        if let [k, v] = par {
            n.atributos
                .push((k.trim().to_string(), v.trim().to_string()));
        }
    }
    *pos += fin_attrs + 1;
    blancos(pos);
    if b.get(*pos) != Some(&b'(') {
        return Some(n);
    }
    *pos += 1;
    loop {
        blancos(pos);
        match b.get(*pos) {
            Some(b'(') => match registro(b, pos, nivel + 1) {
                Some(h) => n.hijos.push(h),
                None => return Some(n),
            },
            Some(b')') => {
                *pos += 1;
                break;
            }
            _ => return Some(n),
        }
    }
    blancos(pos);
    if b.get(*pos) == Some(&b')') {
        *pos += 1;
    }
    Some(n)
}

/// `hh:mm` o `8:00 AM` -> minutos del dia.
fn hora(s: &str) -> Option<u16> {
    let t = s.trim().to_ascii_lowercase();
    let (cuerpo, pm, am) = match (t.strip_suffix("pm"), t.strip_suffix("am")) {
        (Some(r), _) => (r.trim(), true, false),
        (_, Some(r)) => (r.trim(), false, true),
        _ => (t.as_str(), false, false),
    };
    let (h, m) = cuerpo.split_once(':')?;
    let mut h: u16 = h.trim().parse().ok().filter(|h| *h <= 24)?;
    let m: u16 = m
        .trim()
        .get(..2)
        .unwrap_or(m.trim())
        .parse()
        .ok()
        .filter(|m| *m < 60)?;
    if pm && h < 12 {
        h += 12;
    }
    if am && h == 12 {
        h = 0;
    }
    Some((h * 60 + m).min(1440))
}

fn tramos_de(n: &Nodo) -> Vec<Tramo> {
    let mut t: Vec<Tramo> = n
        .hijos
        .iter()
        .filter_map(|h| {
            let desde = hora(h.atributo("s")?)?;
            let hasta = match hora(h.atributo("f")?)? {
                0 => 1440,
                x => x,
            };
            (hasta > desde).then_some(Tramo { desde, hasta })
        })
        .collect();
    t.sort_by_key(|x| x.desde);
    t
}

fn calendario(uid: i32, nombre: &str, datos: Option<&str>) -> Calendario {
    let mut c = Calendario::nuevo(uid, nombre);
    let raiz = datos
        .and_then(|d| registro(d.as_bytes(), &mut 0, 0))
        .unwrap_or_default();
    let mut semana: Semana = std::array::from_fn(|_| Dia::NoLaborable);
    if let Some(dias) = raiz.hijo("DaysOfWeek") {
        for d in &dias.hijos {
            // 1 = domingo ... 7 = sabado.
            let Some(n @ 1..=7) = d.nombre.parse::<usize>().ok() else {
                continue;
            };
            let t = tramos_de(d);
            if !t.is_empty() {
                semana[(n + 5) % 7] = Dia::Laborable(t);
            }
        }
    }
    if semana.iter().all(|d| *d == Dia::NoLaborable) {
        // El calendario por defecto de P6: lunes a viernes de 08:00 a 16:00.
        semana = std::array::from_fn(|i| {
            if i < 5 {
                Dia::Laborable(vec![Tramo {
                    desde: 480,
                    hasta: 960,
                }])
            } else {
                Dia::NoLaborable
            }
        });
    }
    c.semana = semana;
    if let Some(ex) = raiz.hijo("Exceptions") {
        let crudas = ex
            .hijos
            .iter()
            .take(100_000)
            .filter_map(|e| {
                let serie: f64 = e.atributo("d")?.parse().ok()?;
                let dia = serie.floor() as i64 - SERIE_1970;
                let fecha = Fecha(
                    i32::try_from(dia)
                        .ok()
                        .filter(|d| (-200_000..2_000_000).contains(d))?,
                );
                Some(ExcepcionCruda {
                    nombre: None,
                    desde: fecha,
                    hasta: Some(fecha),
                    tramos: tramos_de(e),
                    regla: None,
                    repeticiones: 0,
                    diaria: false,
                })
            })
            .collect();
        c.excepciones = resolver_excepciones(crudas);
    }
    c
}

/// HTML de una nota de P6 -> texto plano.
fn html_a_texto(s: &str) -> Option<String> {
    let mut salida = String::new();
    let mut dentro = false;
    let mut etiqueta = String::new();
    for c in s.chars() {
        match c {
            '<' => {
                dentro = true;
                etiqueta.clear();
            }
            '>' if dentro => {
                dentro = false;
                let e = etiqueta.trim_start_matches('/').to_ascii_lowercase();
                if e.starts_with("br")
                    || ((e == "p" || e == "div" || e == "li") && etiqueta.starts_with('/'))
                {
                    salida.push('\n');
                }
            }
            _ if dentro => etiqueta.push(c),
            '\u{7f}' => salida.push('\n'),
            _ => salida.push(c),
        }
    }
    let mut limpio = String::new();
    let mut resto = salida.as_str();
    while let Some(i) = resto.find('&') {
        limpio.push_str(&resto[..i]);
        resto = &resto[i..];
        let fin = resto[1..].find(';').filter(|f| *f <= 8);
        let ch = fin.and_then(|f| match &resto[1..1 + f] {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            n => n
                .strip_prefix('#')
                .and_then(|d| match d.strip_prefix(['x', 'X']) {
                    Some(h) => u32::from_str_radix(h, 16).ok(),
                    None => d.parse().ok(),
                })
                .and_then(char::from_u32),
        });
        match (ch, fin) {
            (Some(c), Some(f)) => {
                limpio.push(c);
                resto = &resto[f + 2..];
            }
            _ => {
                limpio.push('&');
                resto = &resto[1..];
            }
        }
    }
    limpio.push_str(resto);
    texto::no_vacio(limpio.trim().to_string())
}

/// Lo que el modelo no guarda de cada tarea pero hace falta para acumular en los resumenes.
#[derive(Default, Clone)]
struct Extra {
    plan_ini: Option<FechaHora>,
    plan_fin: Option<FechaHora>,
    rest_ini: Option<FechaHora>,
    rest_fin: Option<FechaHora>,
    trabajo_plan: f64,
    costo_plan: f64,
    duracion_real: f64,
    es_edt: bool,
    loe: bool,
    tipo_restriccion: String,
    esperado: bool,
    /// Calendario efectivo (el propio o el del proyecto).
    cal: Option<i32>,
}

fn horas_entre(
    cs: &Calendarios,
    cal: Option<i32>,
    a: Option<FechaHora>,
    b: Option<FechaHora>,
) -> Option<f64> {
    let (a, b) = (a?, b?);
    Some(match cal {
        Some(c) => cs.trabajo_entre(c, a, b) as f64 / 60.0,
        None => 0.0,
    })
}

pub fn leer(datos: &[u8]) -> Resultado<Proyecto> {
    let a = analizar(datos);
    let t_proy = a.tabla("PROJECT");
    let t_task = a.tabla("TASK");
    if t_proy.filas.is_empty() && t_task.filas.is_empty() {
        return Err(ErrorLectura::SinTareas);
    }
    // El proyecto exportado; si ninguno lo dice, el primero.
    let fila_proy: Option<&Vec<String>> = t_proy
        .filas
        .iter()
        .find(|f| t_proy.v(f, "export_flag") == Some("Y"))
        .or(t_proy.filas.first());
    let proj_id = fila_proy
        .and_then(|f| t_proy.v(f, "proj_id"))
        .map(str::to_string);
    let del_proyecto = |t: &Tabla, f: &[String]| -> bool {
        match (&proj_id, t.v(f, "proj_id")) {
            (Some(p), Some(x)) => p == x,
            _ => true,
        }
    };
    let pv = |col: &str| fila_proy.and_then(|f| t_proy.v(f, col));

    let mut p = Proyecto::nuevo(Origen::Xer);
    p.propiedades.unidad_duracion = Unidad::Horas;
    p.propiedades.titulo = pv("proj_short_name").map(str::to_string);
    p.propiedades.creado = pv("create_date").and_then(fecha_iso);
    p.propiedades.fecha_estado = pv("last_recalc_date").and_then(fecha_iso);
    p.propiedades.codigo_moneda = a.moneda.clone();
    {
        let t = a.tabla("CURRTYPE");
        p.propiedades.moneda = a
            .moneda
            .as_ref()
            .and_then(|m| {
                t.filas
                    .iter()
                    .find(|f| t.v(f, "curr_short_name") == Some(m.as_str()))
            })
            .and_then(|f| t.v(f, "curr_symbol"))
            .map(str::to_string);
    }

    // Calendarios.
    let t_cal = a.tabla("CALENDAR");
    let mut por_defecto = None;
    let mut bases: Vec<(i32, i32)> = Vec::new();
    for f in &t_cal.filas {
        let Some(uid) = t_cal.id(f, "clndr_id").and_then(|v| i32::try_from(v).ok()) else {
            continue;
        };
        if p.calendarios.iter().any(|c| c.uid == uid) {
            continue;
        }
        p.calendarios.push(calendario(
            uid,
            t_cal.v(f, "clndr_name").unwrap_or(""),
            t_cal.v(f, "clndr_data"),
        ));
        if t_cal.v(f, "default_flag") == Some("Y") && por_defecto.is_none() {
            por_defecto = Some(uid);
        }
        if let Some(b) = t_cal
            .id(f, "base_clndr_id")
            .and_then(|v| i32::try_from(v).ok())
        {
            bases.push((uid, b));
        }
    }
    for (uid, b) in bases {
        if b != uid && p.calendarios.iter().any(|c| c.uid == b) {
            if let Some(c) = p.calendarios.iter_mut().find(|c| c.uid == uid) {
                c.base = Some(b);
            }
        }
    }
    let cal_proyecto = pv("clndr_id")
        .and_then(|s| s.parse::<i32>().ok())
        .filter(|u| p.calendarios.iter().any(|c| c.uid == *u))
        .or(por_defecto)
        .or_else(|| {
            p.calendarios
                .iter()
                .find(|c| c.nombre == "Standard")
                .map(|c| c.uid)
        })
        .or_else(|| p.calendarios.first().map(|c| c.uid));
    p.propiedades.calendario = cal_proyecto;
    let calendarios = p.calendarios.clone();
    let cs = Calendarios::nuevo(&calendarios);

    // EDT: cada elemento es una tarea resumen.
    let t_wbs = a.tabla("PROJWBS");
    let separador = pv("name_sep_char").unwrap_or(".").to_string();
    struct Edt {
        uid: i32,
        padre: Option<i32>,
        orden: f64,
        corto: String,
    }
    let mut edts: Vec<Edt> = Vec::new();
    let mut tareas: Vec<Tarea> = Vec::new();
    let mut extras: Vec<Extra> = Vec::new();
    let mut indice: HashMap<i32, usize> = HashMap::new();
    for f in t_wbs.filas.iter().filter(|f| del_proyecto(t_wbs, f)) {
        let Some(uid) = t_wbs.id(f, "wbs_id").and_then(|v| i32::try_from(v).ok()) else {
            continue;
        };
        if indice.contains_key(&uid) {
            continue;
        }
        let mut t = Tarea::nueva(uid, 0);
        t.nombre = t_wbs.v(f, "wbs_name").unwrap_or("").to_string();
        t.fecha_limite = t_wbs.fecha(f, "anticip_end_date");
        t.resumen = true;
        indice.insert(uid, tareas.len());
        tareas.push(t);
        extras.push(Extra {
            es_edt: true,
            cal: cal_proyecto,
            ..Default::default()
        });
        edts.push(Edt {
            uid,
            padre: t_wbs
                .id(f, "parent_wbs_id")
                .and_then(|v| i32::try_from(v).ok()),
            orden: a.num(t_wbs, f, "seq_num").unwrap_or(0.0),
            corto: t_wbs.v(f, "wbs_short_name").unwrap_or("").to_string(),
        });
    }
    let ids_edt: HashSet<i32> = edts.iter().map(|e| e.uid).collect();

    // Actividades. `task_id` y `wbs_id` salen de contadores distintos y pueden chocar.
    let sin_linea_base_externa = pv("sum_base_proj_id").is_none();
    let fecha_estado = p.propiedades.fecha_estado;
    let mut traduccion: HashMap<i64, i32> = HashMap::new();
    let mut usados: HashSet<i32> = ids_edt.clone();
    let mut libre = 1i32;
    // (indice de la tarea, EDT que la contiene, codigo de actividad)
    let mut actividades: Vec<(usize, Option<i32>, Option<String>)> = Vec::new();
    for f in t_task.filas.iter().filter(|f| del_proyecto(t_task, f)) {
        let Some(original) = t_task.id(f, "task_id") else {
            continue;
        };
        if traduccion.contains_key(&original) {
            continue;
        }
        let uid = match i32::try_from(original).ok().filter(|u| !usados.contains(u)) {
            Some(u) => u,
            None => {
                while usados.contains(&libre) {
                    libre += 1;
                }
                libre
            }
        };
        usados.insert(uid);
        traduccion.insert(original, uid);
        let num = |c: &str| a.num(t_task, f, c);
        let fe = |c: &str| t_task.fecha(f, c);
        let mut t = Tarea::nueva(uid, 0);
        let mut x = Extra::default();
        t.nombre = t_task.v(f, "task_name").unwrap_or("").to_string();
        let tipo = t_task.v(f, "task_type").unwrap_or("");
        let estado = t_task.v(f, "status_code").unwrap_or("");
        let cal_propio = t_task
            .id(f, "clndr_id")
            .and_then(|v| i32::try_from(v).ok())
            .filter(|c| cs.existe(*c));
        t.calendario = cal_propio.filter(|c| Some(*c) != cal_proyecto);
        x.cal = cal_propio.or(cal_proyecto);
        t.inicio_real = fe("act_start_date");
        t.fin_real = fe("act_end_date");
        t.inicio_temprano = fe("early_start_date");
        t.fin_temprano = fe("early_end_date");
        t.inicio_tardio = fe("late_start_date");
        t.fin_tardio = fe("late_end_date");
        x.rest_ini = fe("restart_date");
        x.rest_fin = fe("reend_date");
        x.plan_ini = fe("target_start_date");
        x.plan_fin = fe("target_end_date");
        x.esperado = fe("expect_end_date").is_some();
        t.inicio = t
            .inicio_real
            .or(x.rest_ini)
            .or(x.plan_ini)
            .or(t.inicio_temprano);
        t.fin = t.fin_real.or(x.rest_fin).or(x.plan_fin).or(t.fin_temprano);
        // Duracion: parte real (en horas laborables de su calendario) y parte restante.
        let planificada = num("target_drtn_hr_cnt").unwrap_or(0.0);
        let restante = num("remain_drtn_hr_cnt").unwrap_or(0.0);
        let real = match t.inicio_real {
            Some(ini) => horas_entre(&cs, x.cal, Some(ini), t.fin_real.or(fecha_estado))
                .unwrap_or(0.0)
                .max(0.0),
            None => 0.0,
        };
        x.duracion_real = real;
        let horas = if real != 0.0 && restante != 0.0 {
            horas_entre(&cs, x.cal, t.inicio, t.fin).unwrap_or(real + restante)
        } else if real != 0.0 {
            real
        } else {
            restante
        };
        t.duracion = Some(Duracion::nueva(horas, Unidad::Horas));
        t.porcentaje = Some(if planificada == 0.0 {
            if restante == 0.0 && estado == "TK_Complete" {
                100.0
            } else {
                0.0
            }
        } else if restante < planificada {
            (planificada - restante) * 100.0 / planificada
        } else {
            0.0
        });
        let trabajo_real = num("act_work_qty").unwrap_or(0.0) + num("act_equip_qty").unwrap_or(0.0);
        let trabajo_rest =
            num("remain_work_qty").unwrap_or(0.0) + num("remain_equip_qty").unwrap_or(0.0);
        t.porcentaje_trabajo = Some(if trabajo_real == 0.0 {
            0.0
        } else {
            trabajo_real * 100.0 / (trabajo_real + trabajo_rest)
        });
        t.trabajo = Some(Duracion::nueva(trabajo_real + trabajo_rest, Unidad::Horas));
        x.trabajo_plan =
            num("target_work_qty").unwrap_or(0.0) + num("target_equip_qty").unwrap_or(0.0);
        x.tipo_restriccion = t_task.v(f, "cstr_type").unwrap_or("").to_string();
        t.restriccion = match x.tipo_restriccion.as_str() {
            "CS_MSO" | "CS_MANDSTART" => Restriccion::DebeComenzarEl,
            "CS_MSOA" => Restriccion::NoComenzarAntesDel,
            "CS_MSOB" => Restriccion::NoComenzarDespuesDel,
            "CS_MEO" | "CS_MANDFIN" => Restriccion::DebeFinalizarEl,
            "CS_MEOA" => Restriccion::NoFinalizarAntesDel,
            "CS_MEOB" => Restriccion::NoFinalizarDespuesDel,
            "CS_ALAP" => Restriccion::LoMasTardePosible,
            _ => Restriccion::LoAntesPosible,
        };
        t.fecha_restriccion = fe("cstr_date");
        t.prioridad = Some(match t_task.v(f, "priority_type") {
            Some("PT_Top") => 900,
            Some("PT_High") => 600,
            Some("PT_Low") => 400,
            Some("PT_Lowest") => 100,
            _ => 500,
        });
        t.hito = tipo == "TT_Mile" || tipo == "TT_FinMile";
        x.loe = tipo == "TT_LOE";
        t.holgura_total = num("total_float_hr_cnt").map(|h| Duracion::nueva(h, Unidad::Horas));
        t.holgura_libre = num("free_float_hr_cnt").map(|h| Duracion::nueva(h, Unidad::Horas));
        // La marca que P6 calculo para el camino mas largo, si viene.
        t.critica = t_task.v(f, "driving_path_flag") == Some("Y");
        if sin_linea_base_externa
            && (x.plan_ini.is_some() || x.plan_fin.is_some() || planificada != 0.0)
        {
            t.lineas_base.push(LineaBase {
                numero: 0,
                inicio: x.plan_ini,
                fin: x.plan_fin,
                duracion: Some(Duracion::nueva(planificada, Unidad::Horas)),
                trabajo: Some(x.trabajo_plan),
                costo: None,
            });
        }
        let edt = t_task
            .id(f, "wbs_id")
            .and_then(|v| i32::try_from(v).ok())
            .filter(|w| ids_edt.contains(w));
        actividades.push((
            tareas.len(),
            edt,
            t_task.v(f, "task_code").map(str::to_string),
        ));
        indice.insert(uid, tareas.len());
        tareas.push(t);
        extras.push(x);
    }

    // Relaciones.
    let t_pred = a.tabla("TASKPRED");
    let mut vinculos: Vec<Vinculo> = Vec::new();
    for f in t_pred.filas.iter().filter(|f| del_proyecto(t_pred, f)) {
        let (Some(suc), Some(pred)) = (
            t_pred.id(f, "task_id").and_then(|v| traduccion.get(&v)),
            t_pred
                .id(f, "pred_task_id")
                .and_then(|v| traduccion.get(&v)),
        ) else {
            continue;
        };
        let tipo = match t_pred.v(f, "pred_type") {
            Some("PR_SS") => TipoVinculo::CC,
            Some("PR_FF") => TipoVinculo::FF,
            Some("PR_SF") => TipoVinculo::CF,
            _ => TipoVinculo::FC,
        };
        vinculos.push(Vinculo {
            predecesora: *pred,
            sucesora: *suc,
            tipo,
            posposicion: Duracion::nueva(
                a.num(t_pred, f, "lag_hr_cnt").unwrap_or(0.0),
                Unidad::Horas,
            ),
        });
    }

    // Recursos, con la tarifa de fecha mas reciente (no la «vigente hoy»: asi no depende del dia).
    // (vigente desde, tasa, tasa de horas extra, capacidad)
    type Tarifa = (Option<FechaHora>, Option<f64>, Option<f64>, Option<f64>);
    let tarifas = |tabla: &str, clave: &str| -> HashMap<i64, Tarifa> {
        let t = a.tabla(tabla);
        let mut m: HashMap<i64, Tarifa> = HashMap::new();
        for f in &t.filas {
            let Some(id) = t.id(f, clave) else { continue };
            let desde = t.fecha(f, "start_date");
            let nueva = (
                desde,
                a.num(t, f, "cost_per_qty"),
                a.num(t, f, "cost_per_qty2"),
                a.num(t, f, "max_qty_per_hr").map(|v| v * 100.0),
            );
            match m.get(&id) {
                Some(vieja) if vieja.0 >= desde => {}
                _ => {
                    m.insert(id, nueva);
                }
            }
        }
        m
    };
    let t_rsrc = a.tabla("RSRC");
    let tar_rec = tarifas("RSRCRATE", "rsrc_id");
    let mut rec_uid: HashMap<i64, i32> = HashMap::new();
    for f in &t_rsrc.filas {
        let Some(original) = t_rsrc.id(f, "rsrc_id") else {
            continue;
        };
        let Ok(uid) = i32::try_from(original) else {
            continue;
        };
        if rec_uid.contains_key(&original) {
            continue;
        }
        let mut r = Recurso::nuevo(uid, p.recursos.len() as i32 + 1);
        r.nombre = t_rsrc.v(f, "rsrc_name").unwrap_or("").to_string();
        r.tipo = if t_rsrc.v(f, "rsrc_type") == Some("RT_Mat") {
            TipoRecurso::Material
        } else {
            TipoRecurso::Trabajo
        };
        r.correo = t_rsrc.v(f, "email_addr").map(str::to_string);
        r.notas = t_rsrc.v(f, "rsrc_notes").and_then(html_a_texto);
        r.calendario = t_rsrc
            .id(f, "clndr_id")
            .and_then(|v| i32::try_from(v).ok())
            .filter(|c| cs.existe(*c));
        if let Some(t) = tar_rec.get(&original) {
            r.tasa = t.1;
            r.tasa_extra = t.2;
            r.capacidad = t.3;
            r.costo_por_uso = Some(0.0);
        }
        rec_uid.insert(original, uid);
        p.recursos.push(r);
    }
    // Los roles van detras, como recursos de trabajo.
    let t_rol = a.tabla("ROLES");
    let tar_rol = tarifas("ROLERATE", "role_id");
    let mut rol_uid: HashMap<i64, i32> = HashMap::new();
    for f in &t_rol.filas {
        let Some(original) = t_rol.id(f, "role_id") else {
            continue;
        };
        let Ok(uid) = i32::try_from(original) else {
            continue;
        };
        if p.recursos.iter().any(|r| r.uid == uid) {
            continue; // choca con un recurso: se omite
        }
        let mut r = Recurso::nuevo(uid, p.recursos.len() as i32 + 1);
        r.nombre = t_rol.v(f, "role_name").unwrap_or("").to_string();
        r.notas = t_rol.v(f, "role_descr").and_then(html_a_texto);
        if let Some(t) = tar_rol.get(&original) {
            r.tasa = t.1;
            r.tasa_extra = t.2;
            r.capacidad = t.3;
            r.costo_por_uso = Some(0.0);
        }
        rol_uid.insert(original, uid);
        p.recursos.push(r);
    }

    // Asignaciones; el costo de cada actividad es la suma de los de sus asignaciones.
    let t_asg = a.tabla("TASKRSRC");
    let mut asg_uid: HashMap<i64, i32> = HashMap::new();
    for f in t_asg.filas.iter().filter(|f| del_proyecto(t_asg, f)) {
        let Some(&tarea) = t_asg.id(f, "task_id").and_then(|v| traduccion.get(&v)) else {
            continue;
        };
        let recurso = match t_asg.id(f, "rsrc_id") {
            Some(r) => rec_uid.get(&r).copied(),
            None => t_asg
                .id(f, "role_id")
                .and_then(|r| rol_uid.get(&r).copied()),
        };
        let Some(recurso) = recurso else { continue };
        let num = |c: &str| a.num(t_asg, f, c).unwrap_or(0.0);
        let original = t_asg.id(f, "taskrsrc_id");
        let uid = original
            .and_then(|v| i32::try_from(v).ok())
            .unwrap_or(p.asignaciones.len() as i32 + 1);
        if let Some(o) = original {
            asg_uid.insert(o, uid);
        }
        let mut x = Asignacion::nueva(uid, tarea, Some(recurso));
        x.unidades = a.num(t_asg, f, "target_qty_per_hr").map(|v| v * 100.0);
        let real = num("act_reg_qty") + num("act_ot_qty");
        x.trabajo_real = Some(real);
        x.trabajo_restante = Some(num("remain_qty"));
        x.trabajo = Some(real + num("remain_qty"));
        let costo_real = num("act_reg_cost") + num("act_ot_cost");
        x.costo_real = Some(costo_real);
        x.costo = Some(costo_real + num("remain_cost"));
        x.inicio = t_asg
            .fecha(f, "act_start_date")
            .or(t_asg.fecha(f, "restart_date"))
            .or(t_asg.fecha(f, "target_start_date"));
        x.fin = t_asg
            .fecha(f, "act_end_date")
            .or(t_asg.fecha(f, "reend_date"))
            .or(t_asg.fecha(f, "target_end_date"));
        if let Some(&i) = indice.get(&tarea) {
            let t = &mut tareas[i];
            t.costo = Some(t.costo.unwrap_or(0.0) + costo_real + num("remain_cost"));
            t.costo_real = Some(t.costo_real.unwrap_or(0.0) + costo_real);
            extras[i].costo_plan += num("target_cost");
        }
        p.asignaciones.push(x);
    }

    // Notas (HTML).
    for (tabla, clave, campo, es_edt) in [
        ("TASKMEMO", "task_id", "task_memo", false),
        ("WBSMEMO", "wbs_id", "wbs_memo", true),
    ] {
        let t = a.tabla(tabla);
        for f in &t.filas {
            let Some(original) = t.id(f, clave) else {
                continue;
            };
            let uid = if es_edt {
                i32::try_from(original).ok().filter(|u| ids_edt.contains(u))
            } else {
                traduccion.get(&original).copied()
            };
            let (Some(uid), Some(nota)) = (uid, t.v(f, campo).and_then(html_a_texto)) else {
                continue;
            };
            if let Some(&i) = indice.get(&uid) {
                tareas[i].notas = Some(match tareas[i].notas.take() {
                    Some(previa) => format!("{previa}\n{nota}"),
                    None => nota,
                });
            }
        }
    }

    // Campos definidos por el usuario.
    {
        let t_tipo = a.tabla("UDFTYPE");
        let t_valor = a.tabla("UDFVALUE");
        // id -> (tabla, nombre, tipo de dato)
        let mut tipos: HashMap<i64, (String, String, String)> = HashMap::new();
        for f in &t_tipo.filas {
            let (Some(id), Some(tabla), Some(nombre)) = (
                t_tipo.id(f, "udf_type_id"),
                t_tipo.v(f, "table_name"),
                t_tipo.v(f, "udf_type_name"),
            ) else {
                continue;
            };
            let entidad = match tabla {
                "TASK" | "PROJWBS" => Entidad::Tarea,
                "RSRC" => Entidad::Recurso,
                "TASKRSRC" => Entidad::Asignacion,
                _ => continue,
            };
            if let Some(rotulo) = t_tipo.v(f, "udf_type_label") {
                p.alias.push(Alias {
                    entidad,
                    campo: nombre.to_string(),
                    alias: rotulo.to_string(),
                });
            }
            tipos.insert(
                id,
                (
                    tabla.to_string(),
                    nombre.to_string(),
                    t_tipo.v(f, "logical_data_type").unwrap_or("").to_string(),
                ),
            );
        }
        for f in &t_valor.filas {
            let (Some(tipo), Some(fk)) = (t_valor.id(f, "udf_type_id"), t_valor.id(f, "fk_id"))
            else {
                continue;
            };
            let Some((tabla, nombre, dato)) = tipos.get(&tipo) else {
                continue;
            };
            let valor = match dato.as_str() {
                "FT_START_DATE" | "FT_END_DATE" => t_valor.fecha(f, "udf_date").map(Valor::Fecha),
                "FT_INT" | "FT_FLOAT_2_DECIMALS" | "FT_STATICTYPE" => {
                    a.num(t_valor, f, "udf_number").map(Valor::Numero)
                }
                "FT_MONEY" => a.num(t_valor, f, "udf_number").map(Valor::Costo),
                _ => t_valor
                    .v(f, "udf_text")
                    .map(|s| Valor::Texto(s.to_string())),
            };
            let Some(valor) = valor else { continue };
            let campo = Campo {
                nombre: nombre.clone(),
                valor,
            };
            match tabla.as_str() {
                "TASK" => {
                    if let Some(&i) = traduccion.get(&fk).and_then(|u| indice.get(u)) {
                        tareas[i].campos.push(campo);
                    }
                }
                "PROJWBS" => {
                    if let Some(&i) = i32::try_from(fk)
                        .ok()
                        .filter(|u| ids_edt.contains(u))
                        .and_then(|u| indice.get(&u))
                    {
                        tareas[i].campos.push(campo);
                    }
                }
                "RSRC" => {
                    if let Some(r) = rec_uid
                        .get(&fk)
                        .and_then(|u| p.recursos.iter_mut().find(|r| r.uid == *u))
                    {
                        r.campos.push(campo);
                    }
                }
                _ => {
                    if let Some(x) = asg_uid
                        .get(&fk)
                        .and_then(|u| p.asignaciones.iter_mut().find(|x| x.uid == *u))
                    {
                        x.campos.push(campo);
                    }
                }
            }
        }
    }

    // Arbol: en cada nivel, primero las actividades por codigo y despues los elementos hijos de la EDT.
    let mut hijos_edt: HashMap<Option<i32>, Vec<usize>> = HashMap::new();
    for (k, e) in edts.iter().enumerate() {
        let padre = e.padre.filter(|x| ids_edt.contains(x) && *x != e.uid);
        hijos_edt.entry(padre).or_default().push(k);
    }
    for v in hijos_edt.values_mut() {
        v.sort_by(|x, y| {
            edts[*x]
                .orden
                .partial_cmp(&edts[*y].orden)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    let mut acts_de: HashMap<Option<i32>, Vec<(usize, Option<String>)>> = HashMap::new();
    for (i, edt, codigo) in actividades {
        acts_de.entry(edt).or_default().push((i, codigo));
    }
    for v in acts_de.values_mut() {
        // Por codigo (texto); las que no tienen, al final.
        v.sort_by(|x, y| match (&x.1, &y.1) {
            (Some(p), Some(q)) => p.cmp(q),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        });
    }
    let corto_de: HashMap<i32, &str> = edts.iter().map(|e| (e.uid, e.corto.as_str())).collect();
    // Primer recorrido (pila explicita): niveles, madres, codigos EDT y numeros de esquema.
    let mut hijas: Vec<Vec<usize>> = vec![Vec::new(); tareas.len()];
    struct Marco {
        edt: Option<i32>,
        nivel: i32,
        codigo: String,
        esquema: String,
    }
    let mut pila = vec![Marco {
        edt: None,
        nivel: 0,
        codigo: String::new(),
        esquema: String::new(),
    }];
    let mut visitados: HashSet<i32> = HashSet::new();
    while let Some(m) = pila.pop() {
        let propio = m.edt.and_then(|u| indice.get(&u).copied());
        let mut k = 0u32;
        let numero = |k: u32| {
            if m.esquema.is_empty() {
                k.to_string()
            } else {
                format!("{}.{k}", m.esquema)
            }
        };
        for (i, _) in acts_de.get(&m.edt).map(Vec::as_slice).unwrap_or(&[]) {
            k += 1;
            let t = &mut tareas[*i];
            t.nivel = m.nivel + 1;
            t.madre = m.edt;
            t.edt = texto::no_vacio(m.codigo.clone());
            t.numero_esquema = Some(numero(k));
            if let Some(pi) = propio {
                hijas[pi].push(*i);
            }
        }
        let mut marcos = Vec::new();
        for &e in hijos_edt.get(&m.edt).map(Vec::as_slice).unwrap_or(&[]) {
            let uid = edts[e].uid;
            if !visitados.insert(uid) || m.nivel > 500 {
                continue;
            }
            k += 1;
            let i = indice[&uid];
            let corto = corto_de.get(&uid).copied().unwrap_or("");
            let codigo = if m.codigo.is_empty() {
                corto.to_string()
            } else {
                format!("{}{separador}{corto}", m.codigo)
            };
            let t = &mut tareas[i];
            t.nivel = m.nivel + 1;
            t.madre = m.edt;
            t.edt = texto::no_vacio(codigo.clone());
            t.numero_esquema = Some(numero(k));
            if let Some(pi) = propio {
                hijas[pi].push(i);
            }
            marcos.push(Marco {
                edt: Some(uid),
                nivel: m.nivel + 1,
                codigo,
                esquema: numero(k),
            });
        }
        for mc in marcos.into_iter().rev() {
            pila.push(mc);
        }
    }
    // Segundo recorrido: el orden final (cada EDT antes que su contenido; dentro, las actividades
    // antes que los sub-elementos).
    let mut orden: Vec<usize> = Vec::new();
    let mut pila: Vec<Option<i32>> = vec![None];
    let mut vistos: HashSet<i32> = HashSet::new();
    while let Some(edt) = pila.pop() {
        if let Some(u) = edt {
            if !vistos.insert(u) {
                continue;
            }
            orden.push(indice[&u]);
        }
        for (i, _) in acts_de.get(&edt).map(Vec::as_slice).unwrap_or(&[]) {
            orden.push(*i);
        }
        for &e in hijos_edt
            .get(&edt)
            .map(Vec::as_slice)
            .unwrap_or(&[])
            .iter()
            .rev()
        {
            if !vistos.contains(&edts[e].uid) {
                pila.push(Some(edts[e].uid));
            }
        }
    }
    // Lo que no cuelga de la raiz (ciclos de padres en un archivo danado) va al final.
    let puestos: HashSet<usize> = orden.iter().copied().collect();
    for (i, t) in tareas.iter_mut().enumerate() {
        if !puestos.contains(&i) {
            t.nivel = 1;
            t.madre = None;
            orden.push(i);
        }
    }

    // Holguras de las actividades que no las traen.
    let tipo_holgura = {
        let t = a.tabla("SCHEDOPTIONS");
        t.filas
            .iter()
            .find(|f| del_proyecto(t, f))
            .and_then(|f| t.v(f, "sched_float_type"))
            .unwrap_or("")
            .to_string()
    };
    let fin_programado = pv("scd_end_date").and_then(fecha_iso);
    let holgura_de_fechas = |t: &Tarea, x: &Extra| -> Option<f64> {
        let de_inicio = horas_entre(&cs, x.cal, t.inicio_temprano, t.inicio_tardio);
        let de_fin = horas_entre(&cs, x.cal, t.fin_temprano, t.fin_tardio);
        match tipo_holgura.as_str() {
            "FT_SS" => de_inicio,
            "FT_FF" => de_fin,
            _ if t.inicio_real.is_some() => de_fin,
            _ => Some(de_inicio?.min(de_fin?)),
        }
    };
    let sucesoras: HashMap<i32, Vec<&Vinculo>> =
        vinculos.iter().fold(HashMap::new(), |mut m, v| {
            m.entry(v.predecesora).or_default().push(v);
            m
        });
    for i in 0..tareas.len() {
        if extras[i].es_edt {
            continue;
        }
        if tareas[i].holgura_total.is_none() {
            let h = if tareas[i].fin_real.is_some() {
                Some(0.0)
            } else {
                holgura_de_fechas(&tareas[i], &extras[i])
            };
            tareas[i].holgura_total = h.map(|v| Duracion::nueva(v, Unidad::Horas));
        }
        if tareas[i].holgura_libre.is_none() {
            let (t, x) = (&tareas[i], &extras[i]);
            let libre = if t.fin_real.is_some()
                || x.esperado
                || x.loe
                || x.tipo_restriccion == "CS_MANDFIN"
            {
                0.0
            } else {
                let empezada = t.inicio_real.is_some();
                let (ini, fin) = if empezada {
                    (x.rest_ini, x.rest_fin)
                } else {
                    (t.inicio_temprano, t.fin_temprano)
                };
                let margenes: Vec<f64> = sucesoras
                    .get(&t.uid)
                    .map(Vec::as_slice)
                    .unwrap_or(&[])
                    .iter()
                    .filter_map(|v| {
                        let j = *indice.get(&v.sucesora)?;
                        if extras[j].loe {
                            return None;
                        }
                        let s = &tareas[j];
                        let (desde, hasta) = match v.tipo {
                            TipoVinculo::FC => (fin, s.inicio_temprano),
                            TipoVinculo::CC => (ini, s.inicio_temprano),
                            TipoVinculo::FF => (fin, s.fin_temprano),
                            TipoVinculo::CF => (ini, s.fin_temprano),
                        };
                        let mut lag = v.posposicion.valor;
                        if v.tipo == TipoVinculo::CC && empezada {
                            lag = (lag - x.duracion_real).max(0.0);
                        }
                        Some(horas_entre(&cs, x.cal, desde, hasta).map_or(0.0, |h| h - lag))
                    })
                    .collect();
                if margenes.is_empty() {
                    if x.tipo_restriccion == "CS_MANDSTART" || x.tipo_restriccion == "CS_MANDFIN" {
                        0.0
                    } else {
                        horas_entre(&cs, x.cal, t.fin_temprano, fin_programado).unwrap_or(0.0)
                    }
                } else {
                    margenes.into_iter().fold(f64::INFINITY, f64::min)
                }
            };
            let libre = ((libre.max(0.0) * 60.0).round()) / 60.0;
            tareas[i].holgura_libre = Some(Duracion::nueva(libre, Unidad::Horas));
        }
    }
    // Critica: por holgura total o por la marca del camino mas largo.
    let por_camino = pv("critical_path_type") == Some("CT_DrivPath");
    let limite = pv("critical_drtn_hr_cnt")
        .and_then(|s| a_numero(&a, s))
        .unwrap_or(0.0)
        .trunc();
    let trae_marca = t_task.tiene("driving_path_flag");
    for i in 0..tareas.len() {
        if extras[i].es_edt {
            continue;
        }
        let t = &mut tareas[i];
        if por_camino {
            t.critica = trae_marca && t.critica && t.fin_real.is_none();
        } else {
            t.critica = t.fin_real.is_none()
                && t.porcentaje != Some(100.0)
                && t.holgura_total.is_some_and(|h| h.valor <= limite);
        }
    }

    // Acumulados de los elementos de la EDT, de abajo arriba (en orden inverso al del arbol).
    for &i in orden.iter().rev() {
        if !extras[i].es_edt || hijas[i].is_empty() {
            if extras[i].es_edt {
                tareas[i].holgura_libre = Some(Duracion::nueva(0.0, Unidad::Horas));
            }
            continue;
        }
        let hs: Vec<usize> = hijas[i].clone();
        let menor = |f: &dyn Fn(usize) -> Option<FechaHora>| hs.iter().filter_map(|&h| f(h)).min();
        let mayor = |f: &dyn Fn(usize) -> Option<FechaHora>| hs.iter().filter_map(|&h| f(h)).max();
        let inicio = menor(&|h| tareas[h].inicio);
        let fin = mayor(&|h| tareas[h].fin);
        let inicio_real = menor(&|h| tareas[h].inicio_real);
        let fin_real = if hs.iter().all(|&h| tareas[h].fin_real.is_some()) {
            mayor(&|h| tareas[h].fin_real)
        } else {
            None
        };
        let it = menor(&|h| tareas[h].inicio_temprano);
        let ft = mayor(&|h| tareas[h].fin_temprano);
        let ita = menor(&|h| tareas[h].inicio_tardio);
        let fta = mayor(&|h| tareas[h].fin_tardio);
        let plan_ini = menor(&|h| extras[h].plan_ini);
        let plan_fin = mayor(&|h| extras[h].plan_fin);
        let rest_ini = menor(&|h| extras[h].rest_ini);
        let rest_fin = mayor(&|h| extras[h].rest_fin);
        let suma = |f: &dyn Fn(usize) -> Option<f64>| -> Option<f64> {
            let v: Vec<f64> = hs.iter().filter_map(|&h| f(h)).collect();
            (!v.is_empty()).then(|| v.iter().sum())
        };
        let trabajo = suma(&|h| tareas[h].trabajo.map(|d| d.valor));
        let costo = suma(&|h| tareas[h].costo);
        let costo_real = suma(&|h| tareas[h].costo_real);
        let costo_fijo = suma(&|h| tareas[h].costo_fijo);
        let trabajo_plan: f64 = hs.iter().map(|&h| extras[h].trabajo_plan).sum();
        let costo_plan: f64 = hs.iter().map(|&h| extras[h].costo_plan).sum();
        let critica = hs.iter().any(|&h| tareas[h].critica);
        // Calendario: el de las hijas si todas usan el mismo y no es el del proyecto.
        let cals_hijas: HashSet<Option<i32>> = hs.iter().map(|&h| extras[h].cal).collect();
        let cal = if cals_hijas.len() == 1 {
            cals_hijas.into_iter().next().flatten().or(cal_proyecto)
        } else {
            cal_proyecto
        };
        let positivo = |v: Option<f64>| v.filter(|x| *x > 0.0).unwrap_or(0.0);
        let r_ini = rest_ini.or(it).or(plan_ini);
        let r_fin = rest_fin.or(ft).or(plan_fin);
        let tramo_restante = positivo(horas_entre(&cs, cal, r_ini, r_fin));
        let duracion = if fin_real.is_some() {
            positivo(horas_entre(&cs, cal, inicio_real, fin_real))
        } else {
            positivo(horas_entre(&cs, cal, inicio_real, r_ini)) + tramo_restante
        };
        let planificado = positivo(horas_entre(&cs, cal, plan_ini, plan_fin));
        let restante = if fin_real.is_some() {
            0.0
        } else {
            tramo_restante
        };
        let porcentaje = if planificado > 0.0 {
            ((planificado - restante) / planificado * 100.0).clamp(0.0, 100.0)
        } else if fin_real.is_some() {
            100.0
        } else {
            0.0
        };
        let x = &mut extras[i];
        x.plan_ini = plan_ini;
        x.plan_fin = plan_fin;
        x.rest_ini = rest_ini;
        x.rest_fin = rest_fin;
        x.trabajo_plan = trabajo_plan;
        x.costo_plan = costo_plan;
        x.cal = cal;
        let t = &mut tareas[i];
        t.inicio = inicio;
        t.fin = fin;
        t.inicio_real = inicio_real;
        t.fin_real = fin_real;
        t.inicio_temprano = it;
        t.fin_temprano = ft;
        t.inicio_tardio = ita;
        t.fin_tardio = fta;
        t.trabajo = trabajo.map(|v| Duracion::nueva(v, Unidad::Horas));
        t.costo = costo;
        t.costo_real = costo_real;
        t.costo_fijo = costo_fijo;
        t.calendario = cal.filter(|c| Some(*c) != cal_proyecto);
        t.critica = critica;
        t.duracion = Some(Duracion::nueva(duracion, Unidad::Horas));
        t.porcentaje = Some(porcentaje);
        t.holgura_libre = Some(Duracion::nueva(0.0, Unidad::Horas));
        if sin_linea_base_externa && (plan_ini.is_some() || plan_fin.is_some()) {
            t.lineas_base = vec![LineaBase {
                numero: 0,
                inicio: plan_ini,
                fin: plan_fin,
                duracion: Some(Duracion::nueva(planificado, Unidad::Horas)),
                trabajo: Some(trabajo_plan),
                costo: Some(costo_plan),
            }];
        }
        // Como en las actividades: terminado, sin holgura.
        let h = if tareas[i].fin_real.is_some() {
            Some(0.0)
        } else {
            holgura_de_fechas(&tareas[i], &extras[i])
        };
        tareas[i].holgura_total = h.map(|v| Duracion::nueva(v, Unidad::Horas));
    }

    // Orden final e ID.
    let raices = hijos_edt.get(&None).map(Vec::len).unwrap_or(0);
    if raices == 1 {
        if let Some(&k) = hijos_edt.get(&None).and_then(|v| v.first()) {
            p.propiedades.titulo = texto::no_vacio(tareas[indice[&edts[k].uid]].nombre.clone())
                .or(p.propiedades.titulo.take());
        }
    }
    let mut celdas: Vec<Option<Tarea>> = tareas.into_iter().map(Some).collect();
    for (n, i) in orden.into_iter().enumerate() {
        if let Some(mut t) = celdas[i].take() {
            t.id = n as i32 + 1;
            p.tareas.push(t);
        }
    }
    crate::calculo::repartir_vinculos(&mut p.tareas, vinculos);
    crate::calculo::completar_fechas_del_proyecto(&mut p);
    Ok(p)
}

fn a_numero(a: &Archivo, s: &str) -> Option<f64> {
    let limpio: String = s
        .chars()
        .filter(|c| *c != a.miles && !c.is_whitespace())
        .map(|c| if c == a.decimal { '.' } else { c })
        .collect();
    limpio.parse().ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const EJEMPLO: &str = "(0||CalendarData()(\n (0||DaysOfWeek()(\n  (0||1()())\n  (0||2()( (0||0(s|08:00|f|12:00)()) (0||1(s|13:00|f|17:00)()) ))\n  (0||3()( (0||0(s|08:00|f|12:00)()) (0||1(s|13:00|f|17:00)()) ))\n  (0||4()( (0||0(s|08:00|f|12:00)()) (0||1(s|13:00|f|17:00)()) ))\n  (0||5()( (0||0(s|08:00|f|12:00)()) (0||1(s|13:00|f|17:00)()) ))\n  (0||6()( (0||0(s|08:00|f|12:00)()) (0||1(s|13:00|f|17:00)()) ))\n  (0||7()())))\n (0||Exceptions()(\n  (0||0(d|43650)())\n  (0||1(d|43651)()))))";

    #[test]
    fn texto_estructurado() {
        let c = calendario(1, "x", Some(EJEMPLO));
        assert_eq!(
            c.semana[0],
            Dia::Laborable(vec![
                Tramo {
                    desde: 480,
                    hasta: 720
                },
                Tramo {
                    desde: 780,
                    hasta: 1020
                }
            ])
        );
        assert_eq!(c.semana[5], Dia::NoLaborable);
        assert_eq!(c.semana[6], Dia::NoLaborable);
        assert_eq!(c.excepciones.len(), 2);
        assert!(c
            .excepciones
            .iter()
            .any(|e| e.desde.to_string() == "2019-07-04" && e.tramos.is_empty()));
    }

    #[test]
    fn texto_cortado_y_anidado() {
        let c = calendario(1, "x", Some(&EJEMPLO[..150]));
        assert_eq!(c.semana[5], Dia::NoLaborable);
        let hondo = "(0||a()(".repeat(10_000);
        let _ = calendario(1, "x", Some(&hondo));
        // Sin dias: el calendario por defecto de P6.
        assert_eq!(
            calendario(1, "x", None).semana[0],
            Dia::Laborable(vec![Tramo {
                desde: 480,
                hasta: 960
            }])
        );
    }

    #[test]
    fn notas_html() {
        assert_eq!(
            html_a_texto("<p>Uno &amp; dos</p><br>tres&nbsp;&#233;").as_deref(),
            Some("Uno & dos\n\ntres é")
        );
        assert_eq!(html_a_texto("<b></b>"), None);
    }

    #[test]
    fn sin_proyecto() {
        assert!(matches!(
            leer(b"ERMHDR\t8.2\n%E\n"),
            Err(ErrorLectura::SinTareas)
        ));
    }
}
