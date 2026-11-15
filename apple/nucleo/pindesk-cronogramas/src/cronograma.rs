//! **Los cronogramas de obra**: puerto de `motor/CronogramaDeObra.kt` de
//! Android (v0.181.0). Lo que se lee:
//!
//! - **Primavera P6 `.xer`**: el texto de exportacion de P6, tablas `%T`
//!   (nombre), `%F` (campos) y `%R` (filas) separadas por tabuladores. Se
//!   usan `PROJECT`, `PROJWBS` (la EDT), `TASK` y `TASKPRED`.
//! - **MS Project en XML (MSPDI)**: «Guardar como → XML» de Project,
//!   ProjectLibre, GanttProject… Sin DTD ni entidades (`pindesk_docs::xml`).
//!
//! Los originales de MS Project (`.mpp`, `.mpt`, `.mpx`) los lee
//! `lector-project` (la libreria propia, la misma de Android):
//! [`crate::lector_project`]. La pagina (la tabla con la EDT y la Gantt a la
//! manera de Project) va en [`crate::pagina`].

use std::collections::{HashMap, HashSet};

use crate::NoSeLee;
use crate::fecha::Fecha;
use crate::juego::{self, Juego};

/// El tipo de relacion con una predecesora. Fin-comienzo es la de siempre y
/// no se escribe.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relacion {
    /// Fin-comienzo (FS).
    FinComienzo,
    /// Comienzo-comienzo (SS).
    ComienzoComienzo,
    /// Fin-fin (FF).
    FinFin,
    /// Comienzo-fin (SF).
    ComienzoFin,
}

/// Una predecesora: el codigo (o el numero) de la actividad, como se lee en
/// la tabla, su [`Tarea::id`] (para dibujar la flecha, Android v0.196.0) y su
/// relacion.
#[derive(Debug, Clone, PartialEq)]
pub struct Predecesora {
    pub codigo: String,
    /// El `id` de la tarea predecesora (vacio si no se sabe).
    pub id: String,
    pub relacion: Option<Relacion>,
}

/// Una fila del cronograma: una actividad, un hito o un resumen (una EDT).
#[derive(Debug, Clone, PartialEq)]
pub struct Tarea {
    pub id: String,
    pub codigo: String,
    pub nombre: String,
    /// La sangria en la EDT: 0 arriba.
    pub nivel: usize,
    pub inicio: Option<Fecha>,
    pub fin: Option<Fecha>,
    pub duracion_dias: Option<f64>,
    /// El avance fisico, de 0 a 100.
    pub avance: Option<f64>,
    pub hito: bool,
    pub resumen: bool,
    pub critica: bool,
    pub predecesoras: Vec<Predecesora>,
    pub holgura_dias: Option<f64>,
    pub costo: Option<f64>,
}

impl Tarea {
    fn simple(id: String, codigo: String, nombre: String, nivel: usize) -> Tarea {
        Tarea {
            id,
            codigo,
            nombre,
            nivel,
            inicio: None,
            fin: None,
            duracion_dias: None,
            avance: None,
            hito: false,
            resumen: false,
            critica: false,
            predecesoras: Vec::new(),
            holgura_dias: None,
            costo: None,
        }
    }
}

/// De que programa viene.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origen {
    Primavera,
    /// El XML de Project (MSPDI).
    MsProject,
    /// Un `.mpp` (Project 98 a 2024), leido con `lector-project`.
    MsProjectMpp,
    /// Una plantilla `.mpt`, como el `.mpp`.
    MsProjectMpt,
    /// Un `.mpx` (el texto de Project 4 a 98).
    MsProjectMpx,
}

impl Origen {
    /// Como se ensena (son nombres de programa: no se traducen).
    pub fn rotulo(self) -> &'static str {
        match self {
            Origen::Primavera => "Primavera P6 (.xer)",
            Origen::MsProject => "MS Project (XML)",
            Origen::MsProjectMpp => "MS Project (.mpp)",
            Origen::MsProjectMpt => "MS Project (.mpt)",
            Origen::MsProjectMpx => "MS Project (.mpx)",
        }
    }
}

/// Un cronograma leido.
#[derive(Debug, Clone, PartialEq)]
pub struct Proyecto {
    pub nombre: String,
    pub tareas: Vec<Tarea>,
    pub origen: Origen,
    /// Los dias no laborables del calendario del proyecto (domingos,
    /// feriados...), en dias desde el 1-1-1970 y ordenados, para sombrearlos
    /// en la Gantt como Project (Android v0.196.0). `None` si el formato no
    /// los trae: entonces sabado y domingo.
    pub libres: Option<Vec<i64>>,
}

impl Proyecto {
    /// El primer inicio.
    pub fn inicio(&self) -> Option<Fecha> {
        self.tareas.iter().filter_map(|t| t.inicio).min()
    }

    /// El ultimo fin.
    pub fn fin(&self) -> Option<Fecha> {
        self.tareas.iter().filter_map(|t| t.fin).max()
    }
}

/// El nombre sin la extension (`substringBeforeLast('.')`).
pub(crate) fn tronco(nombre: &str) -> &str {
    nombre.rsplit_once('.').map_or(nombre, |(a, _)| a)
}

fn numero(s: Option<&String>) -> Option<f64> {
    s.and_then(|v| v.trim().parse::<f64>().ok())
        .filter(|v| v.is_finite())
}

// ----------------------------------------------------------------- Primavera P6 (.xer)

/// Una fila de una tabla: campo → valor.
pub type Fila = HashMap<String, String>;

/// **Las tablas de un `.xer`**: nombre → filas, en el orden del fichero.
pub fn tablas_xer(texto: &str) -> HashMap<String, Vec<Fila>> {
    let mut tablas: HashMap<String, Vec<Fila>> = HashMap::new();
    let mut tabla: Option<String> = None;
    let mut campos: Vec<String> = Vec::new();
    for linea in texto.lines() {
        let l = linea.trim_end_matches('\r');
        if l.starts_with("%T") {
            let nombre = l.split_once('\t').map_or("", |(_, r)| r).trim().to_string();
            tablas.entry(nombre.clone()).or_default();
            tabla = Some(nombre);
        } else if l.starts_with("%F") {
            campos = l.split('\t').skip(1).map(str::to_string).collect();
        } else if l.starts_with("%R")
            && let Some(t) = &tabla
        {
            let v: Vec<&str> = l.split('\t').skip(1).collect();
            let fila: Fila = campos
                .iter()
                .enumerate()
                .map(|(i, c)| (c.clone(), v.get(i).copied().unwrap_or("").to_string()))
                .collect();
            tablas.entry(t.clone()).or_default().push(fila);
        }
    }
    tablas
}

/// Lee un `.xer` (los bytes: P6 los escribe en Windows-1252).
pub fn xer_de_bytes(bytes: &[u8], nombre: &str) -> Result<Proyecto, NoSeLee> {
    xer(&juego::descodificar(bytes, Juego::Windows1252), nombre)
}

/// **Lee un `.xer`**: cada EDT como fila de resumen y, debajo, sus
/// actividades (por fecha de inicio) y sus EDT hijas (por su orden).
pub fn xer(texto: &str, nombre: &str) -> Result<Proyecto, NoSeLee> {
    let t = tablas_xer(texto);
    let vacio = Vec::new();
    let tareas = t.get("TASK").ok_or(NoSeLee::XerSinTareas)?;
    let proyecto = t.get("PROJECT").and_then(|p| p.first());
    let campo = |f: &Fila, c: &str| f.get(c).cloned().unwrap_or_default();

    // La EDT: por su id (la ultima gana, como `associateBy`), en el orden en
    // que aparece cada id.
    let filas_wbs = t.get("PROJWBS").unwrap_or(&vacio);
    let mut wbs: HashMap<String, &Fila> = HashMap::new();
    let mut orden_ids: Vec<String> = Vec::new();
    for w in filas_wbs {
        let id = campo(w, "wbs_id");
        if wbs.insert(id.clone(), w).is_none() {
            orden_ids.push(id);
        }
    }
    let es_nodo_proyecto = |w: &Fila| w.get("proj_node_flag").is_some_and(|f| f == "Y");
    let mut niveles: HashMap<String, usize> = HashMap::new();
    fn nivel(
        id: &str,
        guarda: usize,
        wbs: &HashMap<String, &Fila>,
        memo: &mut HashMap<String, usize>,
    ) -> usize {
        if let Some(n) = memo.get(id) {
            return *n;
        }
        let Some(p) = wbs.get(id) else {
            return 0;
        };
        let n = if p.get("proj_node_flag").is_some_and(|f| f == "Y") || guarda > 40 {
            0
        } else {
            let padre = p.get("parent_wbs_id").cloned().unwrap_or_default();
            1 + nivel(&padre, guarda + 1, wbs, memo)
        };
        memo.insert(id.to_string(), n);
        n
    }

    let mut preds: HashMap<String, Vec<&Fila>> = HashMap::new();
    for p in t.get("TASKPRED").unwrap_or(&vacio) {
        preds.entry(campo(p, "task_id")).or_default().push(p);
    }
    let codigo_de: HashMap<String, String> = tareas
        .iter()
        .map(|a| (campo(a, "task_id"), campo(a, "task_code")))
        .collect();
    let horas_dia = proyecto
        .and_then(|p| numero(p.get("day_hr_cnt")))
        .filter(|h| *h > 0.0)
        .unwrap_or(8.0);
    let mut por_wbs: HashMap<String, Vec<&Fila>> = HashMap::new();
    for a in tareas {
        por_wbs.entry(campo(a, "wbs_id")).or_default().push(a);
    }
    let seq = |w: &Fila| {
        w.get("seq_num")
            .and_then(|s| s.trim().parse::<i64>().ok())
            .unwrap_or(0)
    };
    let mut orden_wbs: Vec<&Fila> = orden_ids.iter().map(|id| wbs[id]).collect();
    for id in &orden_ids {
        nivel(id, 0, &wbs, &mut niveles);
    }
    orden_wbs.sort_by_key(|w| {
        (
            niveles.get(&campo(w, "wbs_id")).copied().unwrap_or(0),
            seq(w),
        )
    });
    let mut hijos: HashMap<String, Vec<&Fila>> = HashMap::new();
    for id in &orden_ids {
        let w = wbs[id];
        hijos.entry(campo(w, "parent_wbs_id")).or_default().push(w);
    }

    let fecha = |a: &Fila, c: &str| a.get(c).and_then(|s| Fecha::de_xer(s));
    let relacion = |p: &Fila| match p.get("pred_type").map(String::as_str) {
        Some("PR_FS") => Some(Relacion::FinComienzo),
        Some("PR_SS") => Some(Relacion::ComienzoComienzo),
        Some("PR_FF") => Some(Relacion::FinFin),
        Some("PR_SF") => Some(Relacion::ComienzoFin),
        _ => None,
    };

    struct Bajada<'a> {
        salida: Vec<Tarea>,
        vistas_wbs: HashSet<String>,
        wbs: &'a HashMap<String, &'a Fila>,
    }
    let mut b = Bajada {
        salida: Vec::new(),
        vistas_wbs: HashSet::new(),
        wbs: &wbs,
    };

    // Recorre la EDT desde `id`. Una EDT ya vista no se vuelve a bajar: una
    // vuelta en el arbol (un padre que es su nieto) no cuelga la lectura.
    let bajar = |id: &str, n: usize, b: &mut Bajada| {
        let mut pila: Vec<(String, usize)> = vec![(id.to_string(), n)];
        while let Some((id, n)) = pila.pop() {
            if !b.vistas_wbs.insert(id.clone()) {
                continue;
            }
            let w = b.wbs.get(&id).copied();
            let es_resumen = w.is_some_and(|w| !es_nodo_proyecto(w));
            let sus = por_wbs.get(&id).cloned().unwrap_or_default();
            if let Some(w) = w.filter(|_| es_resumen) {
                let ini = sus
                    .iter()
                    .filter_map(|a| {
                        fecha(a, "act_start_date").or_else(|| fecha(a, "target_start_date"))
                    })
                    .min();
                let fin = sus
                    .iter()
                    .filter_map(|a| {
                        fecha(a, "act_end_date").or_else(|| fecha(a, "target_end_date"))
                    })
                    .max();
                let mut r = Tarea::simple(
                    format!("wbs{id}"),
                    campo(w, "wbs_short_name"),
                    campo(w, "wbs_name"),
                    n,
                );
                r.inicio = ini;
                r.fin = fin;
                r.resumen = true;
                b.salida.push(r);
            }
            let mut ordenadas = sus.clone();
            ordenadas
                .sort_by_key(|a| fecha(a, "target_start_date").map_or((1, None), |f| (0, Some(f))));
            for a in ordenadas {
                let tipo = campo(a, "task_type");
                let flotante = numero(a.get("total_float_hr_cnt"));
                let mut x = Tarea::simple(
                    campo(a, "task_id"),
                    campo(a, "task_code"),
                    campo(a, "task_name"),
                    if es_resumen { n + 1 } else { n },
                );
                x.inicio = fecha(a, "act_start_date")
                    .or_else(|| fecha(a, "target_start_date"))
                    .or_else(|| fecha(a, "early_start_date"));
                x.fin = fecha(a, "act_end_date")
                    .or_else(|| fecha(a, "target_end_date"))
                    .or_else(|| fecha(a, "early_end_date"));
                x.duracion_dias = numero(a.get("target_drtn_hr_cnt")).map(|h| h / horas_dia);
                x.avance = numero(a.get("phys_complete_pct"));
                x.hito = tipo == "TT_Mile" || tipo == "TT_FinMile";
                x.critica = a.get("driving_path_flag").is_some_and(|f| f == "Y")
                    || flotante.is_some_and(|f| f <= 0.0);
                x.predecesoras = preds
                    .get(&campo(a, "task_id"))
                    .map(|ps| {
                        ps.iter()
                            .map(|p| {
                                let pid = campo(p, "pred_task_id");
                                Predecesora {
                                    codigo: codigo_de.get(&pid).cloned().unwrap_or(pid.clone()),
                                    id: pid,
                                    relacion: relacion(p),
                                }
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                x.holgura_dias = flotante.map(|f| f / horas_dia);
                b.salida.push(x);
            }
            let mut sus_hijos = hijos.get(&id).cloned().unwrap_or_default();
            sus_hijos.sort_by_key(|h| seq(h));
            let siguiente = if es_resumen { n + 1 } else { n };
            // En la pila, al reves: el primero sale primero.
            for h in sus_hijos.into_iter().rev() {
                pila.push((campo(h, "wbs_id"), siguiente));
            }
        }
    };
    let raices: Vec<String> = orden_wbs
        .iter()
        .filter(|w| es_nodo_proyecto(w) || !wbs.contains_key(&campo(w, "parent_wbs_id")))
        .map(|w| campo(w, "wbs_id"))
        .collect();
    if raices.is_empty() {
        bajar("", 0, &mut b);
    } else {
        for r in &raices {
            bajar(r, 0, &mut b);
        }
    }
    // Las actividades sin EDT conocida, al final.
    let vistas: HashSet<String> = b.salida.iter().map(|t| t.id.clone()).collect();
    let mut salida = b.salida;
    for a in tareas {
        if vistas.contains(&campo(a, "task_id")) {
            continue;
        }
        let mut x = Tarea::simple(
            campo(a, "task_id"),
            campo(a, "task_code"),
            campo(a, "task_name"),
            0,
        );
        x.inicio = fecha(a, "target_start_date");
        x.fin = fecha(a, "target_end_date");
        x.duracion_dias = numero(a.get("target_drtn_hr_cnt")).map(|h| h / horas_dia);
        x.avance = numero(a.get("phys_complete_pct"));
        salida.push(x);
    }
    let nombre_proyecto = proyecto
        .and_then(|p| p.get("proj_short_name"))
        .filter(|s| !s.trim().is_empty())
        .cloned()
        .unwrap_or_else(|| tronco(nombre).to_string());
    Ok(Proyecto {
        nombre: nombre_proyecto,
        tareas: salida,
        origen: Origen::Primavera,
        libres: None,
    })
}

// ----------------------------------------------------------------- MS Project XML (MSPDI)

/// «PT40H0M0S» → horas (tambien con dias: «P2DT4H»).
pub fn horas(d: &str) -> Option<f64> {
    let s = d.trim();
    let s = s.strip_prefix('-').unwrap_or(s);
    let s = s.strip_prefix('P')?;
    let (fecha, hora) = match s.split_once('T') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    // Una parte «12.5X»: el numero y la letra, en ese orden.
    fn partes(s: &str, letras: &[char]) -> Option<Vec<f64>> {
        let mut v = vec![0.0; letras.len()];
        let mut resto = s;
        let mut desde = 0;
        while !resto.is_empty() {
            let fin = resto.find(|c: char| !(c.is_ascii_digit() || c == '.'))?;
            let letra = resto[fin..].chars().next()?;
            let i = letras[desde..].iter().position(|l| *l == letra)? + desde;
            let num = &resto[..fin];
            if num.is_empty()
                || num.matches('.').count() > 1
                || num.ends_with('.')
                || num.starts_with('.')
            {
                return None;
            }
            v[i] = num.parse().ok()?;
            desde = i + 1;
            resto = &resto[fin + letra.len_utf8()..];
        }
        Some(v)
    }
    let dias = partes(fecha, &['D'])?;
    let hms = match hora {
        Some(h) => partes(h, &['H', 'M', 'S'])?,
        None => vec![0.0; 3],
    };
    Some(dias[0] * 24.0 + hms[0] + hms[1] / 60.0 + hms[2] / 3600.0)
}

/// El texto de un XML: UTF-8 o UTF-16 por su marca, o el juego que diga su
/// declaracion si es uno de un byte.
fn texto_de_xml(bytes: &[u8]) -> String {
    if let Some(r) = bytes.strip_prefix(&[0xFF, 0xFE]) {
        let u: Vec<u16> = r
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u);
    }
    if let Some(r) = bytes.strip_prefix(&[0xFE, 0xFF]) {
        let u: Vec<u16> = r
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u);
    }
    let cabeza = juego::latin1(&bytes[..bytes.len().min(200)]).to_ascii_lowercase();
    let declarado = cabeza
        .split_once("encoding=")
        .and_then(|(_, r)| {
            let r = r.trim_start_matches(['"', '\'']);
            r.split(['"', '\'']).next()
        })
        .unwrap_or("utf-8");
    match declarado {
        "windows-1252" | "iso-8859-1" | "latin1" | "cp1252" => {
            juego::descodificar(bytes, Juego::Windows1252)
        }
        _ => String::from_utf8_lossy(bytes).into_owned(),
    }
}

/// Si el principio de un `.xml` es de MS Project.
pub fn es_xml_de_project(cabeza: &[u8]) -> bool {
    let t = texto_de_xml(&cabeza[..cabeza.len().min(4096)]);
    t.contains("schemas.microsoft.com/project") || (t.contains("<Project") && t.contains("<Tasks"))
}

/// **Lee un MSPDI** (el XML de MS Project).
pub fn mspdi(bytes: &[u8], nombre: &str) -> Result<Proyecto, NoSeLee> {
    let texto = texto_de_xml(bytes);
    let raiz = pindesk_docs::xml::leer(&texto).ok_or(NoSeLee::XmlIlegible)?;
    let hijo = |e: &pindesk_docs::xml::Nodo, n: &str| e.hijo(n).map(|x| x.texto());
    let minutos_dia = hijo(&raiz, "MinutesPerDay")
        .and_then(|s| s.trim().parse::<f64>().ok())
        .filter(|m| *m > 0.0)
        .unwrap_or(480.0);
    let crudas = raiz.descendientes("Task");
    let mut por_uid: HashMap<String, String> = HashMap::new();
    for e in &crudas {
        let uid = hijo(e, "UID").unwrap_or_default();
        let id = hijo(e, "ID").unwrap_or_else(|| uid.clone());
        por_uid.insert(uid, id);
    }
    let num = |s: Option<String>| {
        s.and_then(|v| v.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
    };
    let tareas: Vec<Tarea> = crudas
        .iter()
        .filter(|e| {
            hijo(e, "IsNull").as_deref() != Some("1")
                && !(hijo(e, "UID").as_deref() == Some("0")
                    && hijo(e, "OutlineLevel").as_deref() == Some("0"))
        })
        .map(|e| {
            let predecesoras = e
                .descendientes("PredecessorLink")
                .iter()
                .map(|p| Predecesora {
                    codigo: hijo(p, "PredecessorUID")
                        .and_then(|u| por_uid.get(&u).cloned())
                        .unwrap_or_else(|| "?".into()),
                    id: hijo(p, "PredecessorUID").unwrap_or_default(),
                    relacion: match hijo(p, "Type").as_deref() {
                        Some("0") => Some(Relacion::FinFin),
                        Some("1") => Some(Relacion::FinComienzo),
                        Some("2") => Some(Relacion::ComienzoFin),
                        Some("3") => Some(Relacion::ComienzoComienzo),
                        _ => None,
                    },
                })
                .collect();
            let nivel = hijo(e, "OutlineLevel")
                .and_then(|s| s.trim().parse::<i64>().ok())
                .unwrap_or(1);
            Tarea {
                id: hijo(e, "UID").unwrap_or_default(),
                codigo: hijo(e, "WBS").or_else(|| hijo(e, "ID")).unwrap_or_default(),
                nombre: hijo(e, "Name").unwrap_or_default(),
                nivel: (nivel - 1).max(0) as usize,
                inicio: hijo(e, "Start").and_then(|s| Fecha::de_iso(&s)),
                fin: hijo(e, "Finish").and_then(|s| Fecha::de_iso(&s)),
                duracion_dias: hijo(e, "Duration")
                    .and_then(|d| horas(&d))
                    .map(|h| h * 60.0 / minutos_dia),
                avance: num(hijo(e, "PercentComplete")),
                hito: hijo(e, "Milestone").as_deref() == Some("1"),
                resumen: hijo(e, "Summary").as_deref() == Some("1"),
                critica: hijo(e, "Critical").as_deref() == Some("1"),
                predecesoras,
                // En decimas de minuto.
                holgura_dias: num(hijo(e, "TotalSlack")).map(|s| s / 10.0 / minutos_dia),
                costo: num(hijo(e, "Cost")).map(|c| c / 100.0).filter(|c| *c > 0.0),
            }
        })
        .collect();
    if tareas.is_empty() {
        return Err(NoSeLee::XmlSinTareas);
    }
    let nombre_proyecto = hijo(&raiz, "Title")
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            hijo(&raiz, "Name")
                .map(|n| tronco(&n).to_string())
                .filter(|s| !s.trim().is_empty())
        })
        .unwrap_or_else(|| tronco(nombre).to_string());
    Ok(Proyecto {
        nombre: nombre_proyecto,
        tareas,
        origen: Origen::MsProject,
        libres: None,
    })
}
