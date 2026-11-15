//! **Los originales de MS Project** (`.mpp` de Project 98 a 2024, `.mpt`,
//! `.mpx`) con `lector-project`, la libreria propia de PinDesk
//! (`librerias/lector-project`, la misma que Android; ver su
//! `PROCEDENCIA.md`).
//!
//! La libreria se escribio desde cero en noviembre de 2026 a partir de la
//! especificacion de `docs/formato-project` y es **propietaria**, como
//! PinDesk: va **enlazada** (dependencia por ruta), sin DLL aparte, sin JSON
//! de por medio y sin `unsafe`. La anterior, derivada de MPXJ, era LGPL y por
//! eso se cargaba al vuelo como `lector_project.dll` (ver
//! `docs/lector-project.md`).
//!
//! Lo que hace este modulo:
//!
//! - [`de_proyecto`]: el modelo de la libreria ([`lector_project::Proyecto`])
//!   al [`Proyecto`] de siempre, el de la Gantt, con los dias no laborables
//!   del calendario del proyecto (`Calendarios::es_laborable`, con la
//!   herencia, las excepciones y las semanas laborales).
//! - [`leer`]: lee los bytes con la libreria y los pasa por [`de_proyecto`].
//!
//! Si la libreria no lo lee (contrasena, version que no conoce, archivo
//! danado) devuelve su codigo y su mensaje ([`Fallo::NoSeLee`]), que la app
//! ensena en una pagina amable.

use std::collections::HashMap;

use ::lector_project as lp;
use lp::calendario::Calendarios;

use crate::cronograma::{Origen, Predecesora, Proyecto, Relacion, Tarea, tronco};
use crate::fecha::Fecha;

/// Los codigos de error (los `LP_ERR_*` de la API en C de la libreria, que
/// usa tambien Android). Cada [`lp::ErrorLectura`] tiene el suyo.
pub mod codigo {
    pub const FORMATO_DESCONOCIDO: i32 = 1;
    pub const TRUNCADO: i32 = 2;
    pub const DANADO: i32 = 3;
    pub const VERSION_NO_SOPORTADA: i32 = 4;
    pub const CONTRASENA: i32 = 5;
    pub const XML: i32 = 6;
    pub const SIN_TAREAS: i32 = 7;
    pub const ES: i32 = 8;
    pub const ARGUMENTO: i32 = 9;
    pub const PANICO: i32 = 10;
}

/// Por que un original de Project no se ensena.
#[derive(Debug, Clone, PartialEq)]
pub enum Fallo {
    /// La libreria no lo lee: su codigo ([`codigo`]) y su mensaje (en
    /// espanol, tal cual).
    NoSeLee { codigo: i32, mensaje: String },
}

impl Fallo {
    /// La clave del texto amable de un [`Fallo::NoSeLee`] (las de
    /// [`crate::pagina::CLAVES`]).
    pub fn clave(codigo: i32) -> &'static str {
        match codigo {
            codigo::CONTRASENA => "obra-mpp-contrasena",
            codigo::VERSION_NO_SOPORTADA => "obra-mpp-version",
            codigo::SIN_TAREAS => "obra-mpp-sin-tareas",
            codigo::FORMATO_DESCONOCIDO | codigo::TRUNCADO | codigo::DANADO | codigo::XML => {
                "obra-mpp-danado"
            }
            _ => "obra-mpp-fallo",
        }
    }

    /// El fallo de un error de la libreria, con su codigo y su mensaje.
    pub fn de_error(e: &lp::ErrorLectura) -> Fallo {
        let codigo = match e {
            lp::ErrorLectura::FormatoDesconocido => codigo::FORMATO_DESCONOCIDO,
            lp::ErrorLectura::Cortado(_) => codigo::TRUNCADO,
            lp::ErrorLectura::Danado(_) => codigo::DANADO,
            lp::ErrorLectura::VersionNoSoportada(_) => codigo::VERSION_NO_SOPORTADA,
            lp::ErrorLectura::ConContrasena => codigo::CONTRASENA,
            lp::ErrorLectura::Xml(_) => codigo::XML,
            lp::ErrorLectura::SinTareas => codigo::SIN_TAREAS,
        };
        Fallo::NoSeLee {
            codigo,
            mensaje: e.to_string(),
        }
    }
}

/// Si es un original de MS Project que lee la libreria (por su extension).
pub fn es_original(nombre: &str) -> bool {
    matches!(crate::extension(nombre).as_str(), "mpp" | "mpt" | "mpx")
}

/// **Lee un original de Project** (o un MSPDI o un `.xer`: la libreria
/// tambien los lee, y el visor la usa si los lectores propios no pueden).
pub fn leer(bytes: &[u8], nombre: &str) -> Result<Proyecto, Fallo> {
    // La libreria no entra en panico con un archivo malo (sus pruebas de
    // mutaciones lo vigilan); por si acaso, en las compilaciones que
    // desenrollan, un panico es un fallo y no se lleva el visor.
    let leido =
        std::panic::catch_unwind(|| lp::leer(bytes, Some(nombre))).map_err(|_| Fallo::NoSeLee {
            codigo: codigo::PANICO,
            mensaje: "El lector de Project fallo con este archivo".into(),
        })?;
    let p = leido.map_err(|e| Fallo::de_error(&e))?;
    de_proyecto(&p, nombre)
}

// ----------------------------------------------------------------- el modelo

/// Una fecha y hora de la libreria (al minuto, sin zona) como [`Fecha`].
fn fecha(f: lp::FechaHora) -> Option<Fecha> {
    let (a, m, d) = f.fecha.amd();
    // 24:00 (el fin de un dia, en algunos calendarios) no sale del dia.
    let minuto = f.minuto.min(1439);
    Fecha::nueva(
        a,
        u8::try_from(m).ok()?,
        u8::try_from(d).ok()?,
        (minuto / 60) as u8,
        (minuto % 60) as u8,
        0,
    )
}

/// Una duracion en dias, con las medidas del proyecto (las transcurridas,
/// en dias de calendario). Un porcentaje no es un plazo.
fn en_dias(d: Option<lp::Duracion>, conv: &lp::Conversion) -> Option<f64> {
    let d = d?;
    if d.unidad.es_porcentaje() {
        return None;
    }
    Some(conv.en_dias(d)).filter(|x| x.is_finite())
}

/// El origen por la extension del nombre.
fn origen(nombre: &str) -> Origen {
    match crate::extension(nombre).as_str() {
        "mpt" => Origen::MsProjectMpt,
        "mpx" => Origen::MsProjectMpx,
        "xml" => Origen::MsProject,
        "xer" => Origen::Primavera,
        _ => Origen::MsProjectMpp,
    }
}

fn limpio(s: &str) -> Option<String> {
    let s = s.trim();
    (!s.is_empty()).then(|| s.to_string())
}

/// Cuantos dias del calendario se preguntan como mucho (once anos).
const MAX_DIAS_LIBRES: i64 = 4000;
/// Los dias de mas a cada lado del plan: la Gantt empieza el lunes de la
/// semana del inicio (o el dia 1 del mes) y acaba con holgura.
const MARGEN_LIBRES: i64 = 40;

/// **El modelo de la libreria → [`Proyecto`]** (el de la Gantt): las tareas
/// visibles (sin la 0, el resumen del proyecto, ni las nulas) en el orden del
/// archivo, con la EDT (o el numero de esquema), las fechas, la duracion y la
/// holgura en dias, el avance, las predecesoras y el costo; y los dias que no
/// se trabajan segun el calendario del proyecto. Sin tareas,
/// [`Fallo::NoSeLee`] con [`codigo::SIN_TAREAS`].
pub fn de_proyecto(p: &lp::Proyecto, nombre: &str) -> Result<Proyecto, Fallo> {
    let conv = p.propiedades.conversion;
    // En P6 un hito lo es por su tipo (la libreria lo marca); una duracion
    // de 0 puede ser solo que el .xer no trae su calendario.
    let de_p6 = p.propiedades.origen == lp::Origen::Xer;
    // El numero de fila (el «ID» de Project) de cada ID unico: es lo que
    // ensena la columna de predecesoras, como el MSPDI.
    let fila_de: HashMap<i32, String> = p
        .tareas
        .iter()
        .filter(|t| !t.nula)
        .map(|t| (t.uid, t.id.to_string()))
        .collect();
    // La tarea 0 (el resumen del proyecto) no va, como en Project; su nombre
    // sirve de titulo si el archivo no trae uno.
    let mut titulo_de_la_cero = None;
    let mut tareas = Vec::new();
    for t in &p.tareas {
        if t.nula {
            continue;
        }
        if t.nivel <= 0 {
            titulo_de_la_cero = titulo_de_la_cero.or_else(|| limpio(&t.nombre));
            continue;
        }
        let duracion = en_dias(t.duracion, &conv);
        let predecesoras = t
            .predecesoras
            .iter()
            .map(|v| Predecesora {
                codigo: fila_de
                    .get(&v.predecesora)
                    .cloned()
                    .unwrap_or_else(|| "?".into()),
                id: v.predecesora.to_string(),
                relacion: Some(match v.tipo {
                    lp::TipoVinculo::FC => Relacion::FinComienzo,
                    lp::TipoVinculo::CC => Relacion::ComienzoComienzo,
                    lp::TipoVinculo::FF => Relacion::FinFin,
                    lp::TipoVinculo::CF => Relacion::ComienzoFin,
                }),
            })
            .collect();
        tareas.push(Tarea {
            id: t.uid.to_string(),
            // La EDT si la trae; si no, el numero de esquema (el .mpp no
            // guarda la EDT con mascara: Project la calcula), y si no, el ID.
            codigo: t
                .edt
                .as_deref()
                .and_then(limpio)
                .or_else(|| t.numero_esquema.as_deref().and_then(limpio))
                .unwrap_or_else(|| t.id.to_string()),
            nombre: t.nombre.trim().to_string(),
            nivel: (t.nivel - 1) as usize,
            inicio: t.inicio.and_then(fecha),
            fin: t.fin.and_then(fecha),
            duracion_dias: duracion,
            avance: t.porcentaje.filter(|x| x.is_finite()),
            // Un hito: lo que el archivo marca, o una tarea de 0 dias (un
            // .mpx no siempre trae la marca; Project la pone sola).
            hito: t.hito || (!de_p6 && !t.resumen && duracion == Some(0.0)),
            resumen: t.resumen,
            critica: t.critica,
            predecesoras,
            holgura_dias: en_dias(t.holgura_total, &conv),
            costo: t.costo.filter(|c| c.is_finite() && *c > 0.0),
        });
    }
    if tareas.is_empty() {
        return Err(Fallo::de_error(&lp::ErrorLectura::SinTareas));
    }
    let nombre_proyecto = p
        .propiedades
        .titulo
        .as_deref()
        .and_then(limpio)
        .or(titulo_de_la_cero)
        .unwrap_or_else(|| tronco(nombre).to_string());
    let mut proyecto = Proyecto {
        nombre: nombre_proyecto,
        tareas,
        origen: origen(nombre),
        libres: None,
    };
    // El calendario del proyecto, si lo hay y existe: con el, cada dia.
    let cs = Calendarios::nuevo(&p.calendarios);
    let cal = p.propiedades.calendario.filter(|c| cs.existe(*c));
    proyecto.libres = libres(&proyecto, &mut |f: &Fecha| {
        let cal = cal?;
        let dia = lp::Fecha(i32::try_from(f.dias()).ok()?);
        Some(cs.es_laborable(Some(cal), dia))
    });
    Ok(proyecto)
}

/// Los dias que no se trabajan entre el inicio y el fin del plan (con su
/// margen), preguntados a `laborable`. `None` si no sabe ninguno.
fn libres(p: &Proyecto, laborable: &mut dyn FnMut(&Fecha) -> Option<bool>) -> Option<Vec<i64>> {
    let (ini, fin) = (p.inicio()?, p.fin()?);
    let desde = ini.dias() - MARGEN_LIBRES;
    let hasta = (fin.dias() + MARGEN_LIBRES).min(desde + MAX_DIAS_LIBRES);
    let mut sabido = false;
    let mut fuera = Vec::new();
    for d in desde..=hasta {
        let f = Fecha::de_dias(d);
        match laborable(&f) {
            Some(true) => sabido = true,
            Some(false) => {
                sabido = true;
                fuera.push(d);
            }
            None => {}
        }
    }
    sabido.then_some(fuera)
}

#[cfg(test)]
mod pruebas;
