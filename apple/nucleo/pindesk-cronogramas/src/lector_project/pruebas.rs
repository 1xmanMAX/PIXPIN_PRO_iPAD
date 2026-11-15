//! Los originales de Project con la libreria enlazada: `muestras/obra.mpx`
//! (un MPX de Project 98 con su calendario: el sabado se trabaja medio dia y
//! el lunes 9 de marzo es feriado) y el MSPDI de siempre, `muestras/casa.xml`,
//! que tambien lee el lector propio.

use super::{Fallo, codigo, de_proyecto, es_original, leer};
use crate::cronograma::{self, Origen, Relacion};
use crate::fecha::Fecha;

const MPX: &[u8] = include_bytes!("../../muestras/obra.mpx");
const XML: &[u8] = include_bytes!("../../muestras/casa.xml");
const XER: &[u8] = include_bytes!("../../muestras/obra.xer");

fn dia(a: i32, m: u8, d: u8) -> i64 {
    Fecha::nueva(a, m, d, 0, 0, 0).unwrap().dias()
}

#[test]
fn un_mpx_es_la_gantt_de_siempre() {
    let p = leer(MPX, "Casa Lima.mpx").unwrap();
    assert_eq!(p.nombre, "Casa Lima");
    assert_eq!(p.origen, Origen::MsProjectMpx);
    assert_eq!(p.tareas.len(), 8);
    let nombres: Vec<&str> = p.tareas.iter().map(|t| t.nombre.as_str()).collect();
    assert_eq!(nombres[0], "Obras preliminares");
    assert_eq!(nombres[7], "Fin de estructuras");
    let pre = &p.tareas[0];
    assert!(pre.resumen && !pre.hito);
    assert_eq!((pre.nivel, pre.codigo.as_str()), (0, "1"));
    let trazo = &p.tareas[1];
    assert_eq!(
        (trazo.nivel, trazo.codigo.as_str(), trazo.id.as_str()),
        (1, "1.1", "2")
    );
    assert_eq!(trazo.inicio, Fecha::nueva(2026, 3, 2, 8, 0, 0));
    assert_eq!(trazo.fin, Fecha::nueva(2026, 3, 3, 17, 0, 0));
    assert_eq!(trazo.duracion_dias, Some(2.0));
    assert_eq!(trazo.avance, Some(100.0));
    // Las predecesoras: el ID de la fila para leer, el ID unico para la
    // flecha, y su relacion (con posposicion: «5SS+2d»).
    let vaciado = &p.tareas[5];
    assert_eq!(vaciado.predecesoras.len(), 1);
    assert_eq!(vaciado.predecesoras[0].codigo, "5");
    assert_eq!(vaciado.predecesoras[0].id, "5");
    assert_eq!(
        vaciado.predecesoras[0].relacion,
        Some(Relacion::ComienzoComienzo)
    );
    assert_eq!(p.tareas[6].predecesoras[0].relacion, Some(Relacion::FinFin));
    assert_eq!(
        p.tareas[2].predecesoras[0].relacion,
        Some(Relacion::FinComienzo)
    );
    // La tarea de 0 dias es un hito aunque el .mpx no lo marque.
    let fin = &p.tareas[7];
    assert!(fin.hito && !fin.resumen);
    // El calendario del archivo: el sabado se trabaja (medio dia), el
    // domingo no y el lunes 9 es feriado.
    let libres = p.libres.as_ref().unwrap();
    assert!(libres.contains(&dia(2026, 3, 8)), "domingo");
    assert!(libres.contains(&dia(2026, 3, 9)), "el feriado");
    assert!(!libres.contains(&dia(2026, 3, 7)), "el sabado se trabaja");
    assert!(!libres.contains(&dia(2026, 3, 10)));
    // Y la pagina sale con todo.
    let html = crate::pagina::cronograma(&p, &crate::pruebas::Catalogo::de("es-ES"));
    assert!(html.contains("MS Project (.mpx)") && html.contains("Muros de albanileria"));
}

#[test]
fn el_mspdi_por_la_libreria_dice_lo_mismo_que_el_lector_propio() {
    let propio = cronograma::mspdi(XML, "casa.xml").unwrap();
    let libreria = leer(XML, "casa.xml").unwrap();
    assert_eq!(libreria.nombre, propio.nombre);
    assert_eq!(libreria.nombre, "Casa Torres");
    assert_eq!(libreria.origen, Origen::MsProject);
    assert_eq!(libreria.tareas.len(), propio.tareas.len());
    for (a, b) in libreria.tareas.iter().zip(&propio.tareas) {
        assert_eq!(a.nombre, b.nombre);
        assert_eq!(a.id, b.id);
        assert_eq!(a.nivel, b.nivel, "{}", a.nombre);
        assert_eq!(a.inicio, b.inicio, "{}", a.nombre);
        assert_eq!(a.fin, b.fin, "{}", a.nombre);
        assert_eq!(
            (a.resumen, a.critica),
            (b.resumen, b.critica),
            "{}",
            a.nombre
        );
        let dias = |x: Option<f64>| x.map(|d| (d * 100.0).round());
        assert_eq!(dias(a.duracion_dias), dias(b.duracion_dias), "{}", a.nombre);
        let codigos = |t: &cronograma::Tarea| -> Vec<String> {
            t.predecesoras.iter().map(|p| p.codigo.clone()).collect()
        };
        assert_eq!(codigos(a), codigos(b), "{}", a.nombre);
    }
}

/// El `.xer` lo lee el lector propio (con la EDT de P6 como filas de
/// resumen, que la libreria no da); la libreria es la reserva del visor si el
/// propio no puede, y lee las mismas actividades.
#[test]
fn el_xer_por_la_libreria_trae_las_mismas_actividades() {
    let propio = cronograma::xer_de_bytes(XER, "obra.xer").unwrap();
    let libreria = leer(XER, "obra.xer").unwrap();
    assert_eq!(libreria.origen, Origen::Primavera);
    let actividades = |p: &crate::Proyecto| -> Vec<String> {
        let mut v: Vec<String> = p
            .tareas
            .iter()
            .filter(|t| !t.resumen)
            .map(|t| t.nombre.clone())
            .collect();
        v.sort();
        v
    };
    assert_eq!(actividades(&libreria), actividades(&propio));
    // Por que el propio va primero con los .xer: el codigo de cada actividad
    // es su `task_code` de P6 y la duracion sale aunque el archivo no traiga
    // la tabla CALENDAR (la libreria la calcula con el calendario).
    assert!(
        propio
            .tareas
            .iter()
            .any(|t| t.codigo == "A1000" && t.duracion_dias == Some(5.0) && !t.hito)
    );
}

#[test]
fn lo_que_no_se_lee_lo_dice_con_su_codigo() {
    match leer(b"esto no es un plan", "plan.mpp") {
        Err(Fallo::NoSeLee { codigo, mensaje }) => {
            assert_ne!(codigo, 0);
            assert!(!mensaje.is_empty());
        }
        otro => panic!("{otro:?}"),
    }
    assert!(matches!(leer(b"", "vacio.mpp"), Err(Fallo::NoSeLee { .. })));
    // Cortado y estropeado: nunca un panico.
    for n in [10, MPX.len() / 3, MPX.len() / 2] {
        let _ = leer(&MPX[..n], "corto.mpx");
    }
    let mut x = 0x9e37_79b9_7f4a_7c15u64;
    for _ in 0..200 {
        let mut b = MPX.to_vec();
        for _ in 0..6 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let i = (x as usize) % b.len();
            b[i] = (x >> 32) as u8;
        }
        let _ = leer(&b, "roto.mpx");
    }
    // Un nombre con NUL no rompe nada.
    let _ = leer(MPX, "ob\0ra.mpx");
}

#[test]
fn sin_tareas_o_sin_calendario() {
    // Solo la tarea 0 (el resumen del proyecto): sin tareas.
    let mut p = lector_project::Proyecto::nuevo(lector_project::Origen::Mpp14);
    let mut cero = lector_project::Tarea::nueva(0, 0);
    cero.nombre = "Hospital".into();
    cero.nivel = 0;
    p.tareas.push(cero);
    assert!(matches!(
        de_proyecto(&p, "h.mpp"),
        Err(Fallo::NoSeLee {
            codigo: codigo::SIN_TAREAS,
            ..
        })
    ));
    // Con una tarea de 840 minutos en un proyecto de 420 min/dia: 2 dias; el
    // titulo, el de la tarea 0; una nula no cuenta.
    p.propiedades.conversion.minutos_dia = 420.0;
    let mut a = lector_project::Tarea::nueva(1, 1);
    a.nombre = "A".into();
    a.nivel = 1;
    a.duracion = Some(lector_project::Duracion::nueva(
        840.0,
        lector_project::Unidad::Minutos,
    ));
    p.tareas.push(a);
    let mut nula = lector_project::Tarea::nula(2, 2);
    nula.nivel = 1;
    p.tareas.push(nula);
    let g = de_proyecto(&p, "h.mpp").unwrap();
    assert_eq!(g.nombre, "Hospital");
    assert_eq!(g.origen, Origen::MsProjectMpp);
    assert_eq!(g.tareas.len(), 1);
    assert_eq!(g.tareas[0].duracion_dias, Some(2.0));
    // Caso negativo: sin fechas ni calendario no hay libres (la Gantt
    // sombrea entonces sabado y domingo).
    assert_eq!(g.libres, None);
    let mut con_fechas = p.clone();
    con_fechas.tareas[1].inicio = lector_project::FechaHora::nueva(2026, 3, 2, 8, 0);
    con_fechas.tareas[1].fin = lector_project::FechaHora::nueva(2026, 3, 3, 17, 0);
    assert_eq!(de_proyecto(&con_fechas, "h.mpp").unwrap().libres, None);
    // Un porcentaje no es un plazo.
    p.tareas[1].duracion = Some(lector_project::Duracion::nueva(
        50.0,
        lector_project::Unidad::Porcentaje,
    ));
    assert_eq!(
        de_proyecto(&p, "h.mpp").unwrap().tareas[0].duracion_dias,
        None
    );
}

#[test]
fn cada_error_de_la_libreria_tiene_su_texto() {
    assert_eq!(Fallo::clave(codigo::CONTRASENA), "obra-mpp-contrasena");
    assert_eq!(
        Fallo::clave(codigo::VERSION_NO_SOPORTADA),
        "obra-mpp-version"
    );
    assert_eq!(Fallo::clave(codigo::SIN_TAREAS), "obra-mpp-sin-tareas");
    for c in [
        codigo::FORMATO_DESCONOCIDO,
        codigo::TRUNCADO,
        codigo::DANADO,
        codigo::XML,
    ] {
        assert_eq!(Fallo::clave(c), "obra-mpp-danado");
    }
    // Caso negativo: lo que no se conoce, el texto general.
    for c in [codigo::PANICO, codigo::ES, codigo::ARGUMENTO, 99, -3] {
        assert_eq!(Fallo::clave(c), "obra-mpp-fallo");
    }
    for c in -1..=11 {
        assert!(crate::pagina::CLAVES.contains(&Fallo::clave(c)), "{c}");
    }
    // Cada error de la libreria, con su codigo.
    use lector_project::ErrorLectura as E;
    for (e, c) in [
        (E::FormatoDesconocido, codigo::FORMATO_DESCONOCIDO),
        (E::Cortado("x".into()), codigo::TRUNCADO),
        (E::Danado("x".into()), codigo::DANADO),
        (
            E::VersionNoSoportada("x".into()),
            codigo::VERSION_NO_SOPORTADA,
        ),
        (E::ConContrasena, codigo::CONTRASENA),
        (E::Xml("x".into()), codigo::XML),
        (E::SinTareas, codigo::SIN_TAREAS),
    ] {
        assert!(
            matches!(Fallo::de_error(&e), Fallo::NoSeLee { codigo, mensaje } if codigo == c && !mensaje.is_empty())
        );
    }
    assert!(es_original("Plan.MPP") && es_original("p.mpt") && es_original("v.mpx"));
    assert!(!es_original("casa.xml") && !es_original("obra.xer") && !es_original("mpp"));
}
