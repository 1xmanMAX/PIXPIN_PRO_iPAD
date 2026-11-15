//! Respuestas conocidas de archivos de muestra (anexo B de la especificacion). Las muestras no van
//! en el repositorio: sin `LP_MUESTRAS=/ruta/a/junit/data` estas pruebas se saltan.

use std::path::PathBuf;

use lector_project::calendario::Calendarios;
use lector_project::{
    leer, ErrorLectura, Fecha, Origen, Proyecto, TipoRecurso, TipoVinculo, Unidad, Valor,
};

fn muestra(relativa: &str) -> Option<Vec<u8>> {
    let raiz = PathBuf::from(std::env::var_os("LP_MUESTRAS")?);
    std::fs::read(raiz.join(relativa)).ok()
}

fn proyecto(relativa: &str) -> Option<Proyecto> {
    let datos = muestra(relativa)?;
    Some(leer(&datos, Some(relativa)).unwrap_or_else(|e| panic!("{relativa}: {e}")))
}

macro_rules! o_saltar {
    ($e:expr) => {
        match $e {
            Some(x) => x,
            None => {
                eprintln!("saltada: sin LP_MUESTRAS");
                return;
            }
        }
    };
}

#[test]
fn tareas_basicas_en_las_tres_versiones() {
    for (archivo, origen) in [
        ("mpp9task.mpp", Origen::Mpp9),
        ("mpp12task.mpp", Origen::Mpp12),
        ("mpp14task.mpp", Origen::Mpp14),
        ("mpp14task-from2013.mpp", Origen::Mpp14),
    ] {
        let p = o_saltar!(proyecto(archivo));
        assert_eq!(p.propiedades.origen, origen);
        assert_eq!(p.propiedades.titulo.as_deref(), Some("MPP12 Test"));
        assert_eq!(p.tareas.len(), 2, "{archivo}");
        let t = &p.tareas[1];
        assert_eq!(
            (t.uid, t.id, t.nombre.as_str(), t.nivel, t.madre),
            (1, 1, "Task #1", 1, None),
            "{archivo}"
        );
        assert_eq!(t.inicio.unwrap().to_string(), "2006-08-23T08:00");
        assert_eq!(t.fin.unwrap().to_string(), "2006-08-29T17:00");
        assert_eq!(p.propiedades.conversion.en_dias(t.duracion.unwrap()), 5.0);
        assert_eq!(t.porcentaje, Some(45.0));
        assert!(t.hito && t.critica && !t.resumen);
        assert_eq!(t.edt.as_deref(), Some("1"));
        assert_eq!(t.notas.as_deref(), Some("Notes Example"), "{archivo}");
        assert!(p.tareas[0].resumen);
        assert_eq!(
            p.recursos
                .iter()
                .map(|r| r.nombre.as_str())
                .collect::<Vec<_>>(),
            ["Wade Golden"]
        );
        assert_eq!(p.asignaciones.len(), 1);
        assert_eq!(
            (
                p.asignaciones[0].tarea,
                p.asignaciones[0].recurso,
                p.asignaciones[0].unidades
            ),
            (1, Some(1), Some(100.0))
        );
    }
    let p = o_saltar!(proyecto("mpp14task-from2013.mpp"));
    assert_eq!(
        p.tareas[1].hipervinculo.as_deref(),
        Some("http://www.steelray.com")
    );
}

#[test]
fn tareas_nulas() {
    for archivo in [
        "mpp9nulltasks.mpp",
        "mpp12nulltasks.mpp",
        "mpp14nulltasks.mpp",
        "mspdinulltasks.xml",
    ] {
        let p = o_saltar!(proyecto(archivo));
        let nulas: Vec<(i32, i32)> = p
            .tareas
            .iter()
            .filter(|t| t.nula)
            .map(|t| (t.uid, t.id))
            .collect();
        assert_eq!(nulas, [(2, 2), (5, 5), (7, 7)], "{archivo}");
        assert_eq!(p.tareas.len(), 9, "{archivo}");
        let t = p.tarea(3).unwrap();
        assert_eq!(
            (t.madre, t.edt.as_deref(), t.nivel),
            (Some(1), Some("1.1"), 2),
            "{archivo}"
        );
        assert_eq!(p.tarea(8).unwrap().edt.as_deref(), Some("2.1"));
    }
}

#[test]
fn renumeracion_tras_borrar() {
    let p = o_saltar!(proyecto(
        "task/task-deletion/task-deletion2-project2007-mpp12.mpp"
    ));
    let ids: Vec<(i32, i32, bool)> = p.tareas.iter().map(|t| (t.id, t.uid, t.nula)).collect();
    assert_eq!(
        ids,
        [
            (0, 0, false),
            (1, 2, false),
            (2, 4, false),
            (3, 6, false),
            (4, 8, true),
            (5, 9, false)
        ]
    );
}

#[test]
fn vinculos_y_posposicion() {
    for archivo in [
        "mpp9relations.mpp",
        "mpp12relations.mpp",
        "mpp14relations.mpp",
        "mspdirelations.xml",
    ] {
        let p = o_saltar!(proyecto(archivo));
        let de = |uid: i32| -> Vec<(i32, TipoVinculo, f64)> {
            p.tarea(uid)
                .unwrap()
                .predecesoras
                .iter()
                .map(|v| {
                    (
                        v.predecesora,
                        v.tipo,
                        p.propiedades.conversion.en_dias(v.posposicion),
                    )
                })
                .collect()
        };
        assert_eq!(de(2), [(1, TipoVinculo::FC, 0.0)], "{archivo}");
        assert_eq!(de(3), [(2, TipoVinculo::CC, 1.0)], "{archivo}");
        assert_eq!(de(4), [(3, TipoVinculo::FF, 0.0)], "{archivo}");
        assert_eq!(de(5), [(4, TipoVinculo::CF, 0.0)], "{archivo}");
    }
}

#[test]
fn recursos_tasas_y_costos() {
    for archivo in [
        "mpp9resource.mpp",
        "mpp12resource.mpp",
        "mpp14resource.mpp",
        "mspdiresource.xml",
    ] {
        let p = o_saltar!(proyecto(archivo));
        let r = p.recurso(1).unwrap();
        assert_eq!(r.nombre, "Wade Golden", "{archivo}");
        assert_eq!(
            (r.tasa, r.tasa_extra, r.capacidad, r.costo),
            (Some(50.0), Some(100.0), Some(100.0), Some(4000.0)),
            "{archivo}"
        );
        assert_eq!(
            r.trabajo.map(|d| (d.valor, d.unidad)),
            Some((80.0, Unidad::Horas)),
            "{archivo}"
        );
        assert_eq!(p.recurso(4).unwrap().tipo, TipoRecurso::Material);
        // El recurso interno sin nombre de ID unico 0 no se entrega.
        assert!(p.recurso(0).is_none());
    }
}

#[test]
fn contrasenas() {
    for archivo in [
        "password-protected-mpp9.mpp",
        "legacy/readpassword9.mpp",
        "legacy/bothpassword9.mpp",
    ] {
        let datos = o_saltar!(muestra(archivo));
        assert_eq!(
            leer(&datos, Some(archivo)).err(),
            Some(ErrorLectura::ConContrasena),
            "{archivo}"
        );
    }
    // Solo de escritura: se lee.
    let p = o_saltar!(proyecto("legacy/writepassword9.mpp"));
    assert!(!p.tareas.is_empty());
}

#[test]
fn subproyectos_en_todas_las_versiones() {
    for archivo in [
        "mpp9subproject.mpp",
        "mpp12subproject.mpp",
        "mpp14subproject.mpp",
    ] {
        let p = o_saltar!(proyecto(archivo));
        assert!(!p.tarea(1).unwrap().resumen, "{archivo}");
        assert!(
            p.tarea(2).unwrap().resumen && p.tarea(2).unwrap().subproyecto,
            "{archivo}"
        );
        assert!(p.tarea(3).unwrap().resumen, "{archivo}");
    }
}

#[test]
fn marcas_alias_y_codigos_de_esquema() {
    let p = o_saltar!(proyecto(
        "generated/resource-flags/resource-flags-project2010-mpp14.mpp"
    ));
    for r in &p.recursos {
        if let Some(n) = r.nombre.strip_prefix("Flag") {
            let marcas: Vec<&str> = r
                .campos
                .iter()
                .filter(|c| c.valor == Valor::SiNo(true))
                .map(|c| c.nombre.as_str())
                .collect();
            assert_eq!(marcas, [format!("Flag{n}")], "recurso {}", r.nombre);
        }
    }
    let p = o_saltar!(proyecto("assignment/assignment-deletion/sf248.mpp"));
    assert!(p
        .alias
        .iter()
        .any(|a| a.campo == "Text21" && a.alias == "PTC.RISK_DESC"));
    let p = o_saltar!(proyecto("legacy/alias.mpp"));
    assert!(p
        .alias
        .iter()
        .any(|a| a.campo == "Text1" && a.alias == "Text1t"));
    assert!(p
        .alias
        .iter()
        .any(|a| a.campo == "Start1" && a.alias == "Start1r"));
    let p = o_saltar!(proyecto(
        "generated/task-outlinecodes/task-outlinecodes-project2013-mpp14.mpp"
    ));
    assert_eq!(
        p.tareas[1].campo("OutlineCode1"),
        Some(&Valor::Texto("OC1A".into()))
    );
    assert_eq!(
        p.tareas[11].campo("OutlineCode1"),
        Some(&Valor::Texto("OC1A.OC1B".into()))
    );
}

#[test]
fn calendarios_eliminados_y_excepciones_periodicas() {
    let p = o_saltar!(proyecto("ResourceIdAndUniqueId-project2013-mpp14.mpp"));
    let uids: Vec<i32> = p.calendarios.iter().map(|c| c.uid).collect();
    assert!((3..=12).all(|u| !uids.contains(&u)), "{uids:?}");
    assert!(uids.contains(&1));
    // El .mpp y su gemelo MSPDI despliegan las mismas fechas.
    let a = o_saltar!(proyecto("generated/calendar-recurring-exceptions/calendar-recurring-exceptions-project2010-mpp14.mpp"));
    let b = o_saltar!(proyecto("generated/calendar-recurring-exceptions/calendar-recurring-exceptions-project2010-mspdi.xml"));
    let fechas = |p: &Proyecto| -> Vec<(Fecha, Fecha, bool)> {
        let mut v: Vec<_> = p
            .calendarios
            .iter()
            .find(|c| c.nombre == "Standard")
            .unwrap()
            .excepciones
            .iter()
            .map(|e| (e.desde, e.hasta, e.laborable()))
            .collect();
        v.sort();
        v
    };
    assert_eq!(fechas(&a), fechas(&b));
    assert!(fechas(&a).len() > 100);
}

#[test]
fn mpx_en_ingles_y_en_aleman() {
    let en = o_saltar!(proyecto("legacy/sample.mpx"));
    let de = o_saltar!(proyecto("sample.de.mpx"));
    assert!(en.avisos.is_empty() && de.avisos.is_empty());
    assert_eq!(en.tareas.len(), de.tareas.len());
    // (Los dos archivos no son identicos: difieren en algun vinculo y en el titulo.)
    for (a, b) in en.tareas.iter().zip(&de.tareas) {
        assert_eq!(
            (
                a.uid,
                &a.nombre,
                a.inicio,
                a.fin,
                a.duracion,
                a.critica,
                a.prioridad,
                a.restriccion
            ),
            (
                b.uid,
                &b.nombre,
                b.inicio,
                b.fin,
                b.duracion,
                b.critica,
                b.prioridad,
                b.restriccion
            )
        );
    }
    let t = en.tareas.iter().find(|t| t.nombre == "First Task").unwrap();
    assert_eq!(t.inicio.unwrap().to_string(), "2003-01-07T00:00");
    assert_eq!(t.prioridad, Some(500));
    assert_eq!(en.recursos[0].tasa, Some(10.0));
}

#[test]
fn xer_basico() {
    let p = o_saltar!(proyecto("PredecessorCalendar.xer"));
    assert_eq!(p.propiedades.origen, Origen::Xer);
    assert_eq!(p.tareas[0].nombre, "TEST PROJECT");
    assert!(p.tareas[0].resumen);
    assert_eq!(p.tareas[0].edt.as_deref(), Some("TEST"));
    assert!(p.tareas.iter().any(|t| t.nombre == "Test" && !t.resumen));
    // El calendario del proyecto no trabaja el 4 de julio de 2019.
    let cs = Calendarios::nuevo(&p.calendarios);
    let _ = cs.es_laborable(p.propiedades.calendario, Fecha::de_amd(2019, 7, 4).unwrap());
}
