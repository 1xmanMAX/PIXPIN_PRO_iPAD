//! PT6d: `DependientesAlMoverTest` (empujar las dependientes al mover una
//! barra) y lo basico de `CalculoDeCronogramaTest` de Android.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Instant as Reloj;

use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formulas::zonas::Zona;
use pindesk_bases::interfaz::cronograma::*;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{InstantaneaFilas, Muestras};

fn ini() -> IdProp {
    IdProp::new("ini001")
}
fn fin() -> IdProp {
    IdProp::new("fin001")
}
fn dep() -> IdProp {
    IdProp::new("dep001")
}

fn base() -> Base {
    let mut b = Muestras::registro_de_planos(None);
    let fecha = || ConfigProp::Fecha {
        con_hora: true,
        rango: false,
        formato: FormatoFecha::Corta,
    };
    b.propiedades.push(Propiedad::nueva(
        ini(),
        "Inicio",
        TipoProp::Fecha,
        fecha(),
        Orden::new("x1"),
    ));
    b.propiedades.push(Propiedad::nueva(
        fin(),
        "Fin",
        TipoProp::Fecha,
        fecha(),
        Orden::new("x2"),
    ));
    b.propiedades.push(Propiedad::nueva(
        dep(),
        "Depende de",
        TipoProp::Relacion,
        ConfigProp::Relacion {
            destino: b.id.clone(),
            varias: true,
            duenia: true,
            inversa: None,
            limite_misma_base: false,
        },
        Orden::new("x3"),
    ));
    b
}

fn opciones(fin_: Option<IdProp>) -> OpcionesVista {
    OpcionesVista::Cronograma {
        inicio: ini(),
        fin: fin_,
        escala: Escala::Mes,
        dependencias: Some(dep()),
    }
}

fn zona() -> Zona {
    Zona::de("Europe/Madrid").unwrap()
}
fn dia(s: &str) -> Instante {
    Instante::dia(Dia::leer(s).unwrap())
}
fn hora(s: &str, h: u32) -> Instante {
    Instante::con_hora(Dia::leer(s).unwrap(), Hora::hm(h, 0), None)
}
fn fv(s: &str) -> Option<Valor> {
    Some(Valor::Fecha {
        inicio: dia(s),
        fin: None,
    })
}

fn fila(b: &Base, r: &str, i: Option<Instante>, f: Option<Instante>, deps: &[&str]) -> Fila {
    let mut v = BTreeMap::new();
    if let Some(i) = i {
        v.insert(
            ini(),
            Valor::Fecha {
                inicio: i,
                fin: None,
            },
        );
    }
    if let Some(f) = f {
        v.insert(
            fin(),
            Valor::Fecha {
                inicio: f,
                fin: None,
            },
        );
    }
    if !deps.is_empty() {
        v.insert(
            dep(),
            Valor::Relacion(deps.iter().map(|d| IdFila::new(*d)).collect()),
        );
    }
    Fila::nueva(
        IdFila::new(r),
        b.id.clone(),
        v,
        Vec::new(),
        MetaFila::simple(0, 0, None, None, "c"),
    )
}

fn filas(b: &Base, fs: Vec<Fila>) -> InstantaneaFilas {
    InstantaneaFilas::de(b.id.clone(), fs, 1)
}

fn mover(
    b: &Base,
    fs: &InstantaneaFilas,
    r: &str,
    d: i64,
    a: Asidero,
    o: &OpcionesVista,
) -> PlanAlMover {
    let id = IdFila::new(r);
    let cambios = valores_al_mover(fs.fila(&id).unwrap(), o, a, d);
    plan_al_mover(b, o, fs, &zona(), &id, cambios)
}

fn dias(p: &PlanAlMover) -> BTreeMap<String, i64> {
    p.empujes
        .dias
        .iter()
        .map(|(f, d)| (f.0.clone(), *d))
        .collect()
}

fn fechas(p: &PlanAlMover, r: &str) -> (Option<Valor>, Option<Valor>) {
    let t = p.todos();
    let m = t
        .iter()
        .find(|(f, _)| f.0 == r)
        .map(|(_, m)| m.clone())
        .unwrap_or_default();
    (
        m.get(&ini()).cloned().flatten(),
        m.get(&fin()).cloned().flatten(),
    )
}

fn mapa(l: &[(&str, i64)]) -> BTreeMap<String, i64> {
    l.iter().map(|(a, b)| (a.to_string(), *b)).collect()
}

#[test]
fn cadena_en_cascada_lo_justo_y_conservando_la_duracion() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "a",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-10")),
                &[],
            ),
            fila(
                &b,
                "b",
                Some(dia("2026-12-11")),
                Some(dia("2026-12-15")),
                &["a"],
            ),
            fila(
                &b,
                "c",
                Some(dia("2026-12-17")),
                Some(dia("2026-12-20")),
                &["b"],
            ),
            fila(&b, "d", Some(dia("2026-12-21")), None, &["c"]),
            fila(
                &b,
                "e",
                Some(dia("2027-01-10")),
                Some(dia("2027-01-12")),
                &["d"],
            ),
        ],
    );
    let p = mover(&b, &fs, "a", 3, Asidero::Todo, &o);
    assert!(p.afecta_a_otras());
    assert_eq!(BTreeSet::from([IdFila::new("b")]), p.empujes.nuevas);
    assert_eq!(mapa(&[("b", 3), ("c", 2), ("d", 2)]), dias(&p));
    assert_eq!(3, p.n());
    assert_eq!((fv("2026-12-14"), fv("2026-12-18")), fechas(&p, "b"));
    assert_eq!((fv("2026-12-19"), fv("2026-12-22")), fechas(&p, "c"));
    assert_eq!((fv("2026-12-23"), None), fechas(&p, "d"));
    assert_eq!((fv("2026-12-04"), fv("2026-12-13")), fechas(&p, "a"));
    assert_eq!(4, p.todos().len());
    assert!(p.empujes.ciclos.is_empty());
}

#[test]
fn alargar_el_fin_tambien_empuja() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "a",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-10")),
                &[],
            ),
            fila(
                &b,
                "b",
                Some(dia("2026-12-11")),
                Some(dia("2026-12-15")),
                &["a"],
            ),
        ],
    );
    let p = mover(&b, &fs, "a", 2, Asidero::Fin, &o);
    assert_eq!(mapa(&[("b", 2)]), dias(&p));
    assert_eq!((fv("2026-12-13"), fv("2026-12-17")), fechas(&p, "b"));
}

#[test]
fn diamante_cada_una_una_vez_y_hasta_la_mas_tardia() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "a",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-10")),
                &[],
            ),
            fila(
                &b,
                "b",
                Some(dia("2026-12-11")),
                Some(dia("2026-12-22")),
                &["a"],
            ),
            fila(
                &b,
                "c",
                Some(dia("2026-12-11")),
                Some(dia("2026-12-23")),
                &["a"],
            ),
            fila(
                &b,
                "d",
                Some(dia("2026-12-24")),
                Some(dia("2026-12-30")),
                &["b", "c"],
            ),
            fila(
                &b,
                "e",
                Some(dia("2026-12-31")),
                Some(dia("2027-01-02")),
                &["d"],
            ),
        ],
    );
    let p = mover(&b, &fs, "a", 2, Asidero::Todo, &o);
    assert_eq!(
        BTreeSet::from([IdFila::new("b"), IdFila::new("c")]),
        p.empujes.nuevas
    );
    assert_eq!(mapa(&[("b", 2), ("c", 2), ("d", 2), ("e", 2)]), dias(&p));
    assert_eq!((fv("2026-12-26"), fv("2027-01-01")), fechas(&p, "d"));
    assert_eq!(5, p.todos().len());
}

#[test]
fn un_ciclo_con_la_movida_se_corta_y_se_avisa() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "a",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-05")),
                &["b"],
            ),
            fila(
                &b,
                "b",
                Some(dia("2026-12-06")),
                Some(dia("2026-12-08")),
                &["a"],
            ),
        ],
    );
    let p = mover(&b, &fs, "a", 1, Asidero::Todo, &o);
    assert_eq!(mapa(&[("b", 1)]), dias(&p));
    assert_eq!(vec![(IdFila::new("b"), IdFila::new("a"))], p.empujes.ciclos);
    assert_eq!((fv("2026-12-02"), fv("2026-12-06")), fechas(&p, "a"));
}

#[test]
fn un_ciclo_mas_abajo_tambien_se_corta() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "x",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-05")),
                &[],
            ),
            fila(
                &b,
                "a",
                Some(dia("2026-12-06")),
                Some(dia("2026-12-08")),
                &["x", "b"],
            ),
            fila(
                &b,
                "b",
                Some(dia("2026-12-09")),
                Some(dia("2026-12-10")),
                &["a"],
            ),
        ],
    );
    let p = mover(&b, &fs, "x", 1, Asidero::Todo, &o);
    assert_eq!(mapa(&[("a", 1), ("b", 1)]), dias(&p));
    assert_eq!(vec![(IdFila::new("b"), IdFila::new("a"))], p.empujes.ciclos);
}

#[test]
fn hitos_el_mismo_dia_vale_y_se_empuja_hasta_ese_dia() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(&b, "h", Some(dia("2026-12-10")), None, &[]),
            fila(
                &b,
                "b",
                Some(dia("2026-12-10")),
                Some(dia("2026-12-12")),
                &["h"],
            ),
        ],
    );
    assert!(!mover(&b, &fs, "h", -1, Asidero::Todo, &o).afecta_a_otras());
    let p = mover(&b, &fs, "h", 2, Asidero::Todo, &o);
    assert_eq!(mapa(&[("b", 2)]), dias(&p));
    assert_eq!((fv("2026-12-12"), fv("2026-12-14")), fechas(&p, "b"));
    assert_eq!((fv("2026-12-12"), None), fechas(&p, "h"));
}

#[test]
fn sin_fecha_de_fin_y_sin_fechas() {
    let b = base();
    let solo = opciones(None);
    let fs = filas(
        &b,
        vec![
            fila(&b, "a", Some(dia("2026-12-01")), None, &[]),
            fila(&b, "b", Some(dia("2026-12-01")), None, &["a"]),
            fila(&b, "s", None, None, &["a"]),
            fila(&b, "t", Some(dia("2026-12-01")), None, &["s"]),
        ],
    );
    let p = mover(&b, &fs, "a", 4, Asidero::Todo, &solo);
    assert_eq!(mapa(&[("b", 4)]), dias(&p));
    let todos = p.todos();
    let b_cambios = &todos.iter().find(|(f, _)| f.0 == "b").unwrap().1;
    assert_eq!(&BTreeMap::from([(ini(), fv("2026-12-05"))]), b_cambios);
    assert!(!todos.iter().any(|(f, _)| f.0 == "s" || f.0 == "t"));
}

#[test]
fn con_hora_se_conserva_la_hora() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "a",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-08")),
                &[],
            ),
            fila(
                &b,
                "b",
                Some(hora("2026-12-09", 9)),
                Some(hora("2026-12-09", 13)),
                &["a"],
            ),
        ],
    );
    let p = mover(&b, &fs, "a", 2, Asidero::Todo, &o);
    assert_eq!(mapa(&[("b", 2)]), dias(&p));
    let v = |i| {
        Some(Valor::Fecha {
            inicio: i,
            fin: None,
        })
    };
    assert_eq!(
        (v(hora("2026-12-11", 9)), v(hora("2026-12-11", 13))),
        fechas(&p, "b")
    );
}

#[test]
fn nunca_se_adelanta_nada() {
    let b = base();
    let o = opciones(Some(fin()));
    let fs = filas(
        &b,
        vec![
            fila(
                &b,
                "a",
                Some(dia("2026-12-01")),
                Some(dia("2026-12-10")),
                &[],
            ),
            fila(
                &b,
                "b",
                Some(dia("2026-12-20")),
                Some(dia("2026-12-25")),
                &["a"],
            ),
        ],
    );
    let antes = mover(&b, &fs, "a", -5, Asidero::Todo, &o);
    assert!(antes.empujes.vacio() && !antes.afecta_a_otras());
    assert_eq!(1, antes.todos().len());
    assert!(!mover(&b, &fs, "a", 9, Asidero::Todo, &o).afecta_a_otras());
    assert_eq!(
        mapa(&[("b", 1)]),
        dias(&mover(&b, &fs, "a", 10, Asidero::Todo, &o))
    );
}

#[test]
fn dos_mil_filas_en_cadena_sin_desbordar_y_rapido() {
    let b = base();
    let o = opciones(Some(fin()));
    let inicio = Dia::leer("2026-01-01").unwrap();
    let fs: Vec<Fila> = (0..2000)
        .map(|i| {
            let d = inicio.mas_dias(i * 2);
            let deps: Vec<String> = if i > 0 {
                vec![format!("t{}", i - 1)]
            } else {
                Vec::new()
            };
            let deps: Vec<&str> = deps.iter().map(String::as_str).collect();
            fila(
                &b,
                &format!("t{i}"),
                Some(Instante::dia(d)),
                Some(Instante::dia(d.mas_dias(1))),
                &deps,
            )
        })
        .collect();
    let fs = filas(&b, fs);
    let t = Reloj::now();
    let p = mover(&b, &fs, "t0", 1, Asidero::Todo, &o);
    assert_eq!(1999, p.n());
    assert!(t.elapsed().as_millis() < 2_000, "{:?}", t.elapsed());
}

#[test]
fn incumplidas_marcas_escala_y_ajuste_al_mover() {
    let b = base();
    let o = opciones(Some(fin()));
    let z = zona();
    // Todo el dia: acabar el 10 y empezar el 10 incumple; el 11 no; tras un hito del 10, el 10 vale.
    let fa = fila(
        &b,
        "a",
        Some(dia("2026-12-01")),
        Some(dia("2026-12-10")),
        &[],
    );
    let fb = fila(
        &b,
        "b",
        Some(dia("2026-12-10")),
        Some(dia("2026-12-12")),
        &["a"],
    );
    let fc = fila(
        &b,
        "c",
        Some(dia("2026-12-11")),
        Some(dia("2026-12-12")),
        &["a"],
    );
    let tramos = [&fa, &fb, &fc]
        .iter()
        .map(|f| (f.id.clone(), tramo_de(f, &o, &z).unwrap()))
        .collect();
    let preds = BTreeMap::from([
        (IdFila::new("b"), vec![IdFila::new("a")]),
        (IdFila::new("c"), vec![IdFila::new("a")]),
    ]);
    let inc = dependencias_incumplidas(&tramos, &preds);
    assert_eq!(
        vec![IdFila::new("b")],
        inc.keys().cloned().collect::<Vec<_>>()
    );
    assert_eq!(UnidadDeMarca::Dia, unidad_para(44.0));
    assert_eq!(UnidadDeMarca::Mes, unidad_para(2.4));
    let m = marcas(
        Dia::leer("2026-01-15").unwrap(),
        Dia::leer("2026-07-01").unwrap(),
        UnidadDeMarca::Trimestre,
        1,
        10,
    );
    assert_eq!(
        vec!["2026-01-01", "2026-04-01"],
        m.iter().map(|d| d.to_string()).collect::<Vec<_>>()
    );
    let v = b.vistas[0].clone();
    let v = Vista {
        opciones: o.clone(),
        ..v
    };
    assert_eq!(EscalaCrono::Mes, escala_de(&v));
    let dia_ = con_escala(&v, EscalaCrono::Dia);
    assert_eq!(EscalaCrono::Dia, escala_de(&dia_));
    assert_eq!(
        EscalaCrono::Semana,
        escala_de(&con_escala(&dia_, EscalaCrono::Semana))
    );
    assert_eq!(AlMover::Preguntar, al_mover_de(&v));
    let s = con_al_mover(&dia_, AlMover::Siempre);
    assert_eq!(AlMover::Siempre, al_mover_de(&s));
    assert_eq!(
        EscalaCrono::Dia,
        escala_de(&s),
        "las dos marcas conviven en opc"
    );
    assert_eq!(
        AlMover::Preguntar,
        al_mover_de(&con_al_mover(&s, AlMover::Preguntar))
    );
}

/// «Fin: …» y «Depende de: …» de la barra (`ElegirFin`,
/// `ElegirDependencia`): solo fechas que no son el inicio y relaciones con
/// la misma base.
#[test]
fn elegir_fin_y_dependencia() {
    let b = base();
    let v = Vista {
        opciones: opciones(None),
        ..b.vistas[0].clone()
    };
    let (fechas, relaciones) = candidatas(&b, &v);
    assert!(fechas.iter().any(|p| p.id == fin()));
    assert!(fechas.iter().all(|p| p.id != ini()));
    assert_eq!(
        vec![dep()],
        relaciones.iter().map(|p| p.id.clone()).collect::<Vec<_>>()
    );
    let con_f = con_fin(&v, Some(fin()));
    assert!(
        matches!(&con_f.opciones, OpcionesVista::Cronograma { fin: Some(f), .. } if *f == fin())
    );
    let igual = con_fin(&v, Some(ini()));
    assert!(matches!(
        &igual.opciones,
        OpcionesVista::Cronograma { fin: None, .. }
    ));
    let sin = con_dependencias(&v, &b, None);
    assert!(matches!(
        &sin.opciones,
        OpcionesVista::Cronograma {
            dependencias: None,
            ..
        }
    ));
    let mala = con_dependencias(&v, &b, Some(fin()));
    assert!(matches!(
        &mala.opciones,
        OpcionesVista::Cronograma {
            dependencias: None,
            ..
        }
    ));
    let buena = con_dependencias(&sin, &b, Some(dep()));
    assert!(
        matches!(&buena.opciones, OpcionesVista::Cronograma { dependencias: Some(d), .. } if *d == dep())
    );
}

/// «Cambiar inicio y fin» (`valoresConFechas`): el fin nunca antes del
/// inicio, igual al inicio es un hito, y solo lo que cambia.
#[test]
fn cambiar_inicio_y_fin_sin_arrastrar() {
    let b = base();
    let o = opciones(None);
    let f = fila(
        &b,
        "a",
        Some(dia("2026-03-02")),
        Some(dia("2026-03-05")),
        &[],
    );
    let d = |s: &str| Dia::leer(s).unwrap();
    let v = valores_con_fechas(&f, &o, d("2026-03-03"), Some(d("2026-03-01")));
    assert_eq!(1, v.len());
    assert!(
        matches!(&v[0].1, Some(Valor::Fecha { inicio, fin: None }) if inicio.fecha == d("2026-03-03")),
        "{v:?}"
    );
    let v = valores_con_fechas(&f, &o, d("2026-03-02"), Some(d("2026-03-09")));
    assert!(
        matches!(&v[0].1, Some(Valor::Fecha { fin: Some(fi), .. }) if fi.fecha == d("2026-03-09"))
    );
    let fs = fechas_de(&f, &o).unwrap();
    assert!(valores_con_fechas(&f, &o, fs.0.fecha, fs.1.map(|x| x.fecha)).is_empty());
    // Con fin separado: dos propiedades.
    let o2 = opciones(Some(fin()));
    let v = valores_con_fechas(&f, &o2, d("2026-03-02"), None);
    assert!(v.iter().any(|(k, x)| *k == fin() && x.is_none()), "{v:?}");
}
