//! `ModeloDeTablaTest.kt` (PT6a), `ModeloDeGruposTest.kt` y
//! `OrdenManualConcurrenteTest.kt` (PT6b) de Android, con los mismos casos:
//! el modelo de la tabla, el del tablero y la lista, y el orden manual
//! concurrente (sobre el motor de verdad de PT3 y el codec).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Instant;

use pindesk_bases::consultas::{
    Consulta, GrupoResultado as G, MotorDeConsultas, MotorDeConsultasColumnar, ResultadoConsulta,
};
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::interfaz::colocar;
use pindesk_bases::interfaz::grupos::{self, *};
use pindesk_bases::interfaz::tabla::{self, Celda, ElementoDeTabla, Tecla};
use pindesk_bases::modelo::*;
use pindesk_bases::orden;
use pindesk_bases::repositorio::{Azar, InstantaneaFilas, Muestras};

fn base() -> Base {
    Muestras::registro_de_planos(None)
}
fn vista(b: &Base, id: &str) -> Vista {
    b.vistas
        .iter()
        .find(|v| v.id.as_str() == id)
        .unwrap()
        .clone()
}
fn op(s: &str) -> Valor {
    Valor::Opcion(IdOpcion::new(s))
}
fn mapa(l: Vec<(IdProp, Valor)>) -> BTreeMap<IdProp, Valor> {
    l.into_iter().collect()
}

// ─────────────────────────────── ModeloDeTablaTest ───────────────────────────────

#[test]
fn las_columnas_empiezan_por_el_titulo_fijo_y_siguen_las_visibles() {
    let b = base();
    let todos = vista(&b, "vtodos");
    let c = tabla::columnas(&b, &todos, 412, false);
    assert_eq!(
        vec![Muestras::titulo()],
        c.fijas
            .iter()
            .map(|x| x.prop.id.clone())
            .collect::<Vec<_>>()
    );
    let esperadas: Vec<IdProp> = todos
        .visibles
        .iter()
        .skip(1)
        .map(|x| x.prop.clone())
        .collect();
    assert_eq!(
        esperadas,
        c.moviles
            .iter()
            .map(|x| x.prop.id.clone())
            .collect::<Vec<_>>()
    );
    assert_eq!(0, c.moviles[0].x);
    assert_eq!(c.moviles[0].ancho, c.moviles[1].x);
    assert_eq!(
        (0..c.cuantas()).collect::<Vec<_>>(),
        c.todas().map(|x| x.indice).collect::<Vec<_>>()
    );
}

#[test]
fn sin_el_titulo_entre_las_visibles_se_anade_delante() {
    let b = base();
    let v = Vista {
        visibles: vec![
            ColumnaVisible::de(Muestras::hojas()),
            ColumnaVisible::de(Muestras::estado()),
        ],
        ..vista(&b, "vtodos")
    };
    let c = tabla::columnas(&b, &v, 412, false);
    assert_eq!(
        vec![Muestras::titulo(), Muestras::hojas(), Muestras::estado()],
        c.todas().map(|x| x.prop.id.clone()).collect::<Vec<_>>()
    );
}

#[test]
fn las_fijas_no_pasan_de_la_parte_maxima_de_la_pantalla() {
    let b = base();
    let todos = vista(&b, "vtodos");
    let v = tabla::con_fijas(&todos, 3);
    assert_eq!(3, tabla::columnas(&b, &v, 1200, false).fijas.len());
    // En 412 px, tres columnas pasan del 60 %: se fijan menos.
    assert!(tabla::columnas(&b, &v, 412, false).fijas.len() < 3);
    let cero = tabla::con_fijas(&todos, 0);
    assert_eq!(0, tabla::columnas(&b, &cero, 412, false).fijas.len());
}

#[test]
fn el_ancho_se_recorta_entre_48_y_480() {
    let b = base();
    let todos = vista(&b, "vtodos");
    let v = tabla::con_ancho(&todos, &b, &Muestras::hojas(), 5000);
    let c = tabla::columnas(&b, &v, 412, false);
    assert_eq!(480, c.columna_de(&Muestras::hojas()).unwrap().ancho);
    let w = tabla::con_ancho(&todos, &b, &Muestras::hojas(), 1);
    let c = tabla::columnas(&b, &w, 412, false);
    assert_eq!(48, c.columna_de(&Muestras::hojas()).unwrap().ancho);
}

#[test]
fn mover_y_ocultar_columnas() {
    let b = base();
    let todos = vista(&b, "vtodos");
    let pos = |v: &Vista| v.visibles.iter().position(|c| c.prop == Muestras::hojas());
    let v = tabla::con_movida(&todos, &b, &Muestras::hojas(), -1);
    assert_eq!(pos(&todos).unwrap() - 1, pos(&v).unwrap());
    assert!(pos(&tabla::con_oculta(&todos, &b, &Muestras::hojas())).is_none());
    assert_eq!(todos, tabla::con_oculta(&todos, &b, &Muestras::titulo()));
    assert!(matches!(
        tabla::con_fijas(&todos, 2).opciones,
        OpcionesVista::Tabla { fijas: 2, .. }
    ));
}

#[test]
fn la_ventana_solo_tiene_las_que_se_ven_mas_una_a_cada_lado() {
    let b = base();
    let todos = vista(&b, "vtodos");
    let c = tabla::columnas(&b, &todos, 412, false);
    let visible = 412.0 - c.ancho_fijas() as f32;
    let w0 = c.ventana(0.0, visible, 1).unwrap();
    assert_eq!(0, *w0.start());
    let ultima_que_se_ve = c
        .moviles
        .iter()
        .rposition(|x| (x.x as f32) < visible)
        .unwrap();
    assert_eq!((ultima_que_se_ve + 1).min(c.moviles.len() - 1), *w0.end());
    let d = c.moviles[3].x as f32 + 10.0;
    let w = c.ventana(d, visible, 1).unwrap();
    assert_eq!(2, *w.start());
    assert_eq!(w, c.ventana(d + 5.0, visible, 1).unwrap());
    let max = c.desplazamiento_maximo(visible, tabla::ANCHO_MAS);
    assert_eq!(
        c.moviles.len() - 1,
        *c.ventana(max, visible, 1).unwrap().end()
    );
}

#[test]
fn desplazar_para_ver_una_columna() {
    let b = base();
    let c = tabla::columnas(&b, &vista(&b, "vtodos"), 412, false);
    let visible = 200.0;
    let i = c.moviles.len() - 1;
    let d = c.desplazamiento_para_ver(i, 0.0, visible);
    assert!((c.moviles[i].fin() as f32 - visible - d).abs() < 0.01);
    assert!((c.moviles[0].x as f32 - c.desplazamiento_para_ver(0, d, visible)).abs() < 0.01);
    assert!((c.desplazamiento_para_ver(0, 10.0, 1000.0)).abs() < 0.01);
    assert!((10.0 - c.desplazamiento_para_ver(1, 10.0, 1000.0)).abs() < 0.01);
}

fn grupo(clave: &str, etiqueta: &str, filas: &[&str], sub: Vec<G>) -> G {
    G {
        clave: clave.into(),
        etiqueta: etiqueta.into(),
        filas: filas.iter().map(|f| IdFila::new(*f)).collect(),
        subgrupos: sub,
        calculos: BTreeMap::new(),
    }
}

fn resultado_de(grupos: Vec<G>) -> ResultadoConsulta {
    let n = grupos.iter().map(|g| g.filas.len()).sum();
    ResultadoConsulta {
        total: n,
        coinciden: n,
        grupos,
        calculos: BTreeMap::new(),
        avisos: Vec::new(),
    }
}

fn resultado() -> ResultadoConsulta {
    resultado_de(vec![
        grupo("arq", "Arquitectura", &["a1", "a2"], vec![]),
        grupo("est", "Estructura", &["e1"], vec![]),
        grupo(G::CLAVE_VACIO, "Vacio", &["x"], vec![]),
    ])
}

#[test]
fn la_lista_plana_lleva_cabeceras_filas_y_nueva_por_grupo() {
    let b = base();
    let todos = vista(&b, "vtodos");
    let l = tabla::aplanar(&resultado(), &b, &todos, true);
    assert_eq!(
        vec![0, 1, 1, 2, 0, 1, 2, 0, 1, 2],
        l.iter().map(ElementoDeTabla::tipo).collect::<Vec<_>>()
    );
    let ElementoDeTabla::Anadir { valores, .. } = &l[3] else {
        panic!()
    };
    assert_eq!(&mapa(vec![(Muestras::disciplina(), op("arq"))]), valores);
    let ElementoDeTabla::Anadir { valores, .. } = l.last().unwrap() else {
        panic!()
    };
    assert!(valores.is_empty());
    let claves: BTreeSet<&str> = l.iter().map(ElementoDeTabla::clave).collect();
    assert_eq!(l.len(), claves.len());
    let ns: Vec<usize> = l
        .iter()
        .filter_map(|e| match e {
            ElementoDeTabla::DeFila { n, .. } => Some(*n),
            _ => None,
        })
        .collect();
    assert_eq!(vec![0, 1, 2, 3], ns);
}

#[test]
fn un_grupo_plegado_no_ensenia_sus_filas() {
    let b = base();
    let mut a = Agrupacion::de(RutaProp::de(Muestras::disciplina()));
    a.plegados = ["arq".to_string()].into();
    let v = Vista {
        agrupar: Some(a),
        ..vista(&b, "vtodos")
    };
    let l = tabla::aplanar(&resultado(), &b, &v, false);
    assert!(matches!(
        &l[0],
        ElementoDeTabla::Cabecera { plegado: true, .. }
    ));
    assert!(matches!(&l[1], ElementoDeTabla::Cabecera { .. }));
    assert!(
        !l.iter()
            .any(|e| matches!(e, ElementoDeTabla::Anadir { .. }))
    );
}

#[test]
fn sin_agrupar_la_clave_es_el_id_de_la_fila() {
    let b = base();
    let r = resultado_de(vec![grupo(G::SIN_GRUPO, "", &["a", "b"], vec![])]);
    let v = Vista {
        agrupar: None,
        ..vista(&b, "vtodos")
    };
    let l = tabla::aplanar(&r, &b, &v, true);
    assert_eq!(
        vec!["a", "b", "+:"],
        l.iter().map(ElementoDeTabla::clave).collect::<Vec<_>>()
    );
}

#[test]
fn subgrupos_con_los_valores_de_los_dos_niveles() {
    let b = base();
    let sub = vec![
        grupo("emi", "Emitido", &["a1"], vec![]),
        grupo("rev", "En revision", &["a2"], vec![]),
    ];
    let r = resultado_de(vec![grupo("arq", "Arquitectura", &["a1", "a2"], sub)]);
    let v = Vista {
        subagrupar: Some(Agrupacion::de(RutaProp::de(Muestras::estado()))),
        ..vista(&b, "vtodos")
    };
    let l = tabla::aplanar(&r, &b, &v, true);
    assert_eq!(
        vec![0, 0, 1, 2, 0, 1, 2],
        l.iter().map(ElementoDeTabla::tipo).collect::<Vec<_>>()
    );
    assert!(matches!(&l[1], ElementoDeTabla::Cabecera { nivel: 1, .. }));
    let ElementoDeTabla::Anadir { valores, .. } = &l[3] else {
        panic!()
    };
    assert_eq!(
        &mapa(vec![
            (Muestras::disciplina(), op("arq")),
            (Muestras::estado(), op("emi"))
        ]),
        valores
    );
}

#[test]
fn valores_de_grupo_por_tipo() {
    let b = base();
    let vg = tabla::valores_de_grupo;
    assert_eq!(
        mapa(vec![(Muestras::revisada(), Valor::Casilla(true))]),
        vg(&b, &Muestras::revisada(), PorGrupo::Valor, "si", "Si")
    );
    assert!(vg(&b, &Muestras::revisada(), PorGrupo::Valor, "no", "No").is_empty());
    assert_eq!(
        mapa(vec![(Muestras::estado(), op("emi"))]),
        vg(
            &b,
            &Muestras::estado(),
            PorGrupo::GrupoEstado,
            "HECHO",
            "Hecho"
        )
    );
    assert_eq!(
        mapa(vec![(Muestras::etiquetas(), Valor::opciones(["urg"]))]),
        vg(
            &b,
            &Muestras::etiquetas(),
            PorGrupo::Valor,
            "urg",
            "Urgente"
        )
    );
    assert!(vg(&b, &Muestras::entrega(), PorGrupo::Mes, "2026-12", "dic").is_empty());
    assert!(vg(&b, &Muestras::codigo(), PorGrupo::Valor, "3", "3").is_empty());
}

#[test]
fn el_teclado_se_mueve_por_las_filas_y_salta_cabeceras() {
    let b = base();
    let l = tabla::aplanar(&resultado(), &b, &vista(&b, "vtodos"), true);
    let cols = 4;
    let c = |e, k| Celda {
        elemento: e,
        columna: k,
    };
    let m = |a: Option<Celda>, t| tabla::mover(a, t, &l, cols);
    let primera = m(None, Tecla::Abajo).unwrap();
    assert_eq!(c(1, 0), primera);
    assert_eq!(Some(c(2, 0)), m(Some(primera), Tecla::Abajo));
    assert_eq!(Some(c(5, 0)), m(Some(c(2, 0)), Tecla::Abajo));
    assert_eq!(Some(c(2, 0)), m(Some(c(5, 0)), Tecla::Arriba));
    assert_eq!(Some(c(1, 0)), m(Some(c(1, 0)), Tecla::Arriba));
    assert_eq!(Some(c(1, 0)), m(Some(c(1, 0)), Tecla::Izquierda));
    assert_eq!(Some(c(1, 3)), m(Some(c(1, 3)), Tecla::Derecha));
    assert_eq!(Some(c(2, 0)), m(Some(c(1, 3)), Tecla::Tab));
    assert_eq!(Some(c(1, 3)), m(Some(c(2, 0)), Tecla::TabAtras));
    assert_eq!(Some(c(1, 3)), m(Some(c(1, 1)), Tecla::Fin));
    assert_eq!(Some(c(1, 0)), m(Some(c(1, 2)), Tecla::Inicio));
    assert_eq!(None, tabla::mover(Some(c(1, 0)), Tecla::Abajo, &l, 0));
}

#[test]
fn codigo_y_titulo() {
    let p = tabla::partir_codigo;
    assert_eq!(
        (Some("E-101".to_string()), "Cimentación".to_string()),
        p("E-101 Cimentación")
    );
    assert_eq!(
        (Some("A201".to_string()), "Planta baja".to_string()),
        p("A201 Planta baja")
    );
    assert_eq!((None, "Reunión de obra".to_string()), p("Reunión de obra"));
    assert_eq!((None, "E-101".to_string()), p("E-101"));
}

// ─────────────────────────────── ModeloDeGruposTest ───────────────────────────────

fn ahora() -> Ahora {
    Ahora::leer("2026-12-10T09:00:00+01:00[Europe/Madrid]").unwrap()
}

fn ctx() -> Contexto {
    let mut c = Contexto::new(ahora(), Arc::new(|_| None), Arc::new(|_| None));
    c.yo = ["ap:PRUEBA".to_string()].into();
    c
}

fn fila(b: &Base, n: usize, valores: Vec<(IdProp, Valor)>) -> Fila {
    let mut meta = MetaFila::simple(1_000 + n as i64, 1_000 + n as i64, None, None, &b.chat);
    meta.aparato_creador = "A".into();
    Fila::nueva(
        IdFila::new(format!("f{n:05}")),
        b.id.clone(),
        mapa(valores),
        Vec::new(),
        meta,
    )
}

fn filas(b: &Base) -> Vec<Fila> {
    let t = |s: &str| Valor::texto(s);
    vec![
        fila(
            b,
            1,
            vec![
                (Muestras::titulo(), t("E-101 Cimentación")),
                (Muestras::estado(), op("bor")),
                (Muestras::disciplina(), op("est")),
            ],
        ),
        fila(
            b,
            2,
            vec![
                (Muestras::titulo(), t("E-102 Forjado")),
                (Muestras::estado(), op("rev")),
                (Muestras::disciplina(), op("est")),
            ],
        ),
        fila(
            b,
            3,
            vec![
                (Muestras::titulo(), t("A-201 Planta")),
                (Muestras::estado(), op("rev")),
                (Muestras::disciplina(), op("arq")),
            ],
        ),
        fila(
            b,
            4,
            vec![
                (Muestras::titulo(), t("I-301 Saneamiento")),
                (Muestras::disciplina(), op("ins")),
            ],
        ),
    ]
}

fn consultar(b: &Base, v: &Vista, fs: &[Fila]) -> ResultadoConsulta {
    let motor = MotorDeConsultasColumnar::default();
    let datos = InstantaneaFilas::de(b.id.clone(), fs.to_vec(), 1);
    motor.ejecutar(
        &Consulta {
            base: b.clone(),
            vista: v.clone(),
            filtro_extra: None,
            busqueda: None,
        },
        &datos,
        &ctx(),
    )
}

fn agrupado(b: &Base, v: &Vista, fs: &[Fila], vacia: bool, mov: Option<&Movimiento>) -> Agrupado {
    Agrupado::de(
        b,
        v,
        &consultar(b, v, fs),
        "Sin valor",
        vacia,
        &|_| None,
        mov,
    )
}

fn sin() -> &'static str {
    G::SIN_GRUPO
}

#[test]
fn columnas_por_estado_con_su_recuento_y_la_columna_sin_valor() {
    let b = base();
    let t = vista(&b, "vtabla");
    let m = agrupado(&b, &t, &filas(&b), true, None);
    let claves: Vec<&str> = m.visibles().iter().map(|c| c.clave.as_str()).collect();
    assert_eq!(vec!["bor", "rev", "emi", "anu", G::CLAVE_VACIO], claves);
    let totales: Vec<usize> = m.visibles().iter().map(|c| c.total()).collect();
    assert_eq!(vec![1, 2, 0, 0, 1], totales);
    assert_eq!("Sin valor", m.columna(G::CLAVE_VACIO).unwrap().etiqueta);
    assert_eq!(
        "Borrador",
        m.columna("bor").unwrap().opcion.as_ref().unwrap().nombre
    );
    assert!(m.a_mano && m.columnas_movibles && !m.con_carriles());
}

#[test]
fn un_tablero_sin_agrupacion_propia_usa_columnas_por_y_carriles_como_el_motor() {
    let b = base();
    let fs = filas(&b);
    let v = Vista {
        agrupar: None,
        subagrupar: None,
        opciones: OpcionesVista::Tablero {
            columnas_por: RutaProp::de(Muestras::estado()),
            carriles: Some(RutaProp::de(Muestras::disciplina())),
            portada: None,
            tamano: Tamano::M,
        },
        ..vista(&b, "vtabla")
    };
    let m = agrupado(&b, &v, &fs, true, None);
    assert_eq!(
        Some(Muestras::estado()),
        m.prop_columna.as_ref().map(|p| p.id.clone())
    );
    assert_eq!(
        Some(Muestras::disciplina()),
        m.prop_carril.as_ref().map(|p| p.id.clone())
    );
    assert_eq!(&[fs[1].id.clone()], m.lista("rev", "est"));
    let mut a = agrupacion_de(&v).unwrap();
    a.plegados = ["rev".to_string()].into();
    let plegada = con_agrupacion(&v, Some(a), subagrupacion_de(&v));
    assert_eq!(
        BTreeSet::from(["rev".to_string()]),
        plegada.agrupar.as_ref().unwrap().plegados
    );
    assert_eq!(
        Muestras::disciplina(),
        plegada.subagrupar.unwrap().ruta.prop
    );
}

#[test]
fn la_columna_sin_valor_se_ofrece_aunque_no_tenga_filas() {
    let b = base();
    let t = vista(&b, "vtabla");
    let fs = filas(&b);
    let m = agrupado(&b, &t, &fs[..3], true, None);
    let ultima = (*m.visibles().last().unwrap()).clone();
    assert_eq!(G::CLAVE_VACIO, ultima.clave);
    assert_eq!(0, ultima.total());
    let l = agrupado(&b, &t, &fs[..3], false, None);
    assert!(!l.columnas.iter().any(Columna::es_vacia));
}

#[test]
fn carriles_por_disciplina_en_cada_columna_plegados_y_columnas_ocultas() {
    let b = base();
    let fs = filas(&b);
    let mut s = Agrupacion::de(RutaProp::de(Muestras::disciplina()));
    s.plegados = ["arq".to_string()].into();
    let mut a = Agrupacion::de(RutaProp::de(Muestras::estado()));
    a.plegados = ["emi".to_string()].into();
    let v = grupos::con_ocultas(
        &Vista {
            subagrupar: Some(s),
            agrupar: Some(a),
            ..vista(&b, "vtabla")
        },
        &["bor".to_string()].into(),
    );
    let m = agrupado(&b, &v, &fs, true, None);
    assert!(m.con_carriles() && m.carriles_movibles);
    assert_eq!(
        vec!["arq", "est", "ins"],
        m.carriles.iter().map(|c| c.0.as_str()).collect::<Vec<_>>()
    );
    assert_eq!(BTreeSet::from(["arq".to_string()]), m.carriles_plegados);
    assert_eq!(
        vec!["bor"],
        m.ocultas()
            .iter()
            .map(|c| c.clave.as_str())
            .collect::<Vec<_>>()
    );
    assert!(m.columna("emi").unwrap().plegada);
    let rev = m.columna("rev").unwrap();
    assert_eq!(vec![fs[2].id.clone()], rev.carril("arq").unwrap().filas);
    assert_eq!(vec![fs[1].id.clone()], rev.carril("est").unwrap().filas);
    assert_eq!(2, rev.total());
}

#[test]
fn valor_al_pasar_de_columna_para_cada_tipo() {
    let b = base();
    let estado = b.propiedad(&Muestras::estado()).unwrap().clone();
    let p = |v: Option<Valor>| Destino::Poner(v);
    assert_eq!(
        p(Some(op("emi"))),
        nuevo_valor(
            &estado,
            PorGrupo::Valor,
            Some(&op("bor")),
            "bor",
            "emi",
            "Emitido"
        )
    );
    assert_eq!(
        p(None),
        nuevo_valor(
            &estado,
            PorGrupo::Valor,
            Some(&op("bor")),
            "bor",
            G::CLAVE_VACIO,
            ""
        )
    );
    assert_eq!(
        p(Some(op("emi"))),
        nuevo_valor(
            &estado,
            PorGrupo::GrupoEstado,
            Some(&op("bor")),
            "POR_HACER",
            "HECHO",
            ""
        )
    );
    assert_eq!(
        p(Some(op("anu"))),
        nuevo_valor(
            &estado,
            PorGrupo::GrupoEstado,
            Some(&op("anu")),
            "HECHO",
            "HECHO",
            ""
        )
    );
    let etiquetas = b.propiedad(&Muestras::etiquetas()).unwrap().clone();
    assert_eq!(
        p(Some(Valor::opciones(["cli"]))),
        nuevo_valor(
            &etiquetas,
            PorGrupo::Valor,
            Some(&Valor::opciones(["urg"])),
            "urg",
            "cli",
            ""
        )
    );
    assert_eq!(
        p(Some(Valor::opciones(["cli"]))),
        nuevo_valor(
            &etiquetas,
            PorGrupo::Valor,
            Some(&Valor::opciones(["urg", "cli"])),
            "urg",
            G::CLAVE_VACIO,
            ""
        )
    );
    let resp = b.propiedad(&Muestras::responsable()).unwrap().clone();
    let per = |l: &[(&str, &str)]| {
        Valor::Personas(l.iter().map(|(i, n)| RefPersona::nueva(i, n)).collect())
    };
    assert_eq!(
        p(Some(per(&[("nom:Irene P.", "Irene P.")]))),
        nuevo_valor(
            &resp,
            PorGrupo::Valor,
            Some(&per(&[("nom:Lucía R.", "Lucía R.")])),
            "nom:Lucía R.",
            "nom:Irene P.",
            "Irene P."
        )
    );
    let varias = Propiedad {
        config: ConfigProp::Persona { varias: true },
        ..resp.clone()
    };
    assert_eq!(
        p(Some(per(&[
            ("nom:Irene P.", "Irene P."),
            ("nom:Marcos T.", "Marcos T.")
        ]))),
        nuevo_valor(
            &varias,
            PorGrupo::Valor,
            Some(&per(&[
                ("nom:Lucía R.", "Lucía R."),
                ("nom:Marcos T.", "Marcos T.")
            ])),
            "nom:Lucía R.",
            "nom:Irene P.",
            "Irene P."
        )
    );
    let rel = Propiedad::nueva(
        IdProp::new("rel001"),
        "Obra",
        TipoProp::Relacion,
        ConfigProp::relacion(IdBase::new("otra"), false, true, None),
        Orden::new("z"),
    );
    assert_eq!(
        p(Some(Valor::relacion(["obra2"]))),
        nuevo_valor(
            &rel,
            PorGrupo::Valor,
            Some(&Valor::relacion(["obra1"])),
            "obra1",
            "obra2",
            ""
        )
    );
    let rev = b.propiedad(&Muestras::revisada()).unwrap().clone();
    assert_eq!(
        p(Some(Valor::Casilla(true))),
        nuevo_valor(&rev, PorGrupo::Valor, None, "no", "si", "")
    );
    assert_eq!(
        p(None),
        nuevo_valor(
            &rev,
            PorGrupo::Valor,
            Some(&Valor::Casilla(true)),
            "si",
            "no",
            ""
        )
    );
    let hojas = b.propiedad(&Muestras::hojas()).unwrap().clone();
    assert_eq!(
        Destino::Imposible,
        nuevo_valor(&hojas, PorGrupo::Valor, None, "1", "2", "")
    );
    let entrega = b.propiedad(&Muestras::entrega()).unwrap().clone();
    assert_eq!(
        Destino::Imposible,
        nuevo_valor(&entrega, PorGrupo::Semana, None, "a", "b", "")
    );
    assert_eq!(
        Destino::Imposible,
        nuevo_valor(&estado, PorGrupo::Valor, None, "bor", G::CLAVE_OTROS, "")
    );
    let formula = Propiedad {
        tipo: TipoProp::Formula,
        ..estado.clone()
    };
    assert_eq!(
        Destino::Imposible,
        nuevo_valor(&formula, PorGrupo::Valor, None, "a", "b", "")
    );
}

#[test]
fn plan_de_mover_a_otra_columna_en_un_sitio_concreto() {
    let b = base();
    let t = vista(&b, "vtabla");
    let fs = filas(&b);
    let m = agrupado(&b, &t, &fs, true, None);
    let f = &fs[0];
    let de = m.lugar_de(&f.id, None).unwrap();
    assert_eq!(Lugar::new("bor", sin(), 0), de);
    let plan = planear(
        &m,
        &t,
        f,
        &de,
        &Lugar::new("rev", sin(), 1),
        &mut Azar::new(1),
    )
    .unwrap();
    assert_eq!(
        BTreeMap::from([(Muestras::estado(), Some(op("rev")))]),
        plan.valores
    );
    let ordenes: BTreeMap<IdFila, Orden> = plan.ordenes.iter().cloned().collect();
    assert_eq!(
        BTreeSet::from([fs[1].id.clone(), f.id.clone()]),
        ordenes.keys().cloned().collect()
    );
    assert!(ordenes[&fs[1].id] < ordenes[&f.id]);
    assert!(planear(&m, &t, f, &de, &de, &mut Azar::new(1)).is_none());
}

#[test]
fn con_la_vista_ordenada_solo_se_cambia_de_columna_nunca_el_orden() {
    let b = base();
    let fs = filas(&b);
    let v = Vista {
        ordenes: vec![CriterioOrden {
            ruta: RutaProp::de(Muestras::titulo()),
            asc: true,
        }],
        ..vista(&b, "vtabla")
    };
    let m = agrupado(&b, &v, &fs, true, None);
    assert!(!m.a_mano);
    let f = &fs[1];
    let de = m.lugar_de(&f.id, None).unwrap();
    let a0 = Lugar {
        indice: 0,
        ..de.clone()
    };
    assert!(planear(&m, &v, f, &de, &a0, &mut Azar::new(1)).is_none());
    let plan = planear(
        &m,
        &v,
        f,
        &de,
        &Lugar::new("emi", sin(), 0),
        &mut Azar::new(1),
    )
    .unwrap();
    assert!(plan.ordenes.is_empty());
    assert_eq!(
        BTreeMap::from([(Muestras::estado(), Some(op("emi")))]),
        plan.valores
    );
}

#[test]
fn plan_de_cambiar_de_columna_y_de_carril_a_la_vez_y_valores_de_una_fila_nueva() {
    let b = base();
    let fs = filas(&b);
    let v = Vista {
        subagrupar: Some(Agrupacion::de(RutaProp::de(Muestras::disciplina()))),
        ..vista(&b, "vtabla")
    };
    let m = agrupado(&b, &v, &fs, true, None);
    let f = &fs[1];
    let de = m.lugar_de(&f.id, None).unwrap();
    assert_eq!(Lugar::new("rev", "est", 0), de);
    let plan = planear(
        &m,
        &v,
        f,
        &de,
        &Lugar::new("emi", "arq", 0),
        &mut Azar::new(1),
    )
    .unwrap();
    assert_eq!(
        BTreeMap::from([
            (Muestras::estado(), Some(op("emi"))),
            (Muestras::disciplina(), Some(op("arq")))
        ]),
        plan.valores
    );
    assert_eq!(
        mapa(vec![
            (Muestras::estado(), op("emi")),
            (Muestras::disciplina(), op("ins"))
        ]),
        valores_de_sitio(&m, "emi", "ins")
    );
    assert!(valores_de_sitio(&m, G::CLAVE_VACIO, sin()).is_empty());
}

#[test]
fn el_movimiento_pedido_se_pinta_ya_en_su_sitio_nuevo() {
    let b = base();
    let t = vista(&b, "vtabla");
    let fs = filas(&b);
    let m = agrupado(&b, &t, &fs, true, None);
    let f = fs[0].id.clone();
    let mov = Movimiento {
        fila: f.clone(),
        de: Lugar::new("bor", sin(), 0),
        a: Lugar::new("rev", sin(), 1),
    };
    let con = agrupado(&b, &t, &fs, true, Some(&mov));
    assert!(con.columna("bor").unwrap().filas().is_empty());
    assert_eq!(
        vec![fs[1].id.clone(), f, fs[2].id.clone()],
        con.columna("rev").unwrap().filas()
    );
    assert_eq!(m.columna("emi"), con.columna("emi"));
}

fn visibles(m: &Agrupado, c: &str, alto: f32, cabecera: f32) -> Vec<ElementoVisible> {
    let mut r = Vec::new();
    let mut y = 0.0;
    let col = m.columna(c).unwrap();
    for l in &col.carriles {
        if m.con_carriles() {
            r.push(ElementoVisible {
                pieza: Pieza::Cabecera(c.into(), l.clave.clone()),
                inicio: y,
                alto: cabecera,
            });
            y += cabecera;
        }
        for f in &l.filas {
            r.push(ElementoVisible {
                pieza: Pieza::Tarjeta(c.into(), l.clave.clone(), f.clone()),
                inicio: y,
                alto,
            });
            y += alto;
        }
        r.push(ElementoVisible {
            pieza: Pieza::Nueva(c.into(), l.clave.clone()),
            inicio: y,
            alto: 48.0,
        });
        y += 48.0;
    }
    r
}

#[test]
fn hueco_bajo_el_raton_dentro_de_una_columna() {
    let b = base();
    let t = vista(&b, "vtabla");
    let fs = filas(&b);
    let m = agrupado(&b, &t, &fs, true, None);
    let arr = fs[0].id.clone();
    let vis = visibles(&m, "rev", 100.0, 48.0);
    let d = |y: f32| destino_en_lista(&vis, y, &arr, &m, Some("rev"));
    assert_eq!(Some(Lugar::new("rev", sin(), 0)), d(30.0));
    assert_eq!(Some(Lugar::new("rev", sin(), 1)), d(70.0));
    assert_eq!(Some(Lugar::new("rev", sin(), 1)), d(120.0));
    assert_eq!(Some(Lugar::new("rev", sin(), 2)), d(180.0));
    assert_eq!(Some(Lugar::new("rev", sin(), 2)), d(220.0));
    assert_eq!(Some(Lugar::new("rev", sin(), 2)), d(900.0));
    assert_eq!(
        Some(Lugar::new("emi", sin(), 0)),
        destino_en_lista(
            &visibles(&m, "emi", 100.0, 48.0),
            10.0,
            &arr,
            &m,
            Some("emi")
        )
    );
    assert_eq!(
        Some(Lugar::new("emi", sin(), 0)),
        destino_en_lista(&[], 10.0, &arr, &m, Some("emi"))
    );
}

#[test]
fn sobre_la_propia_fila_arrastrada_el_hueco_es_su_sitio_de_siempre() {
    let b = base();
    let t = vista(&b, "vtabla");
    let fs = filas(&b);
    let m = agrupado(&b, &t, &fs, true, None);
    let arr = fs[2].id.clone();
    let vis = visibles(&m, "rev", 100.0, 48.0);
    assert_eq!(
        m.lugar_de(&arr, None),
        destino_en_lista(&vis, 150.0, &arr, &m, Some("rev"))
    );
    assert_eq!(
        Some(Lugar::new("rev", sin(), 0)),
        destino_en_lista(&vis, 20.0, &arr, &m, Some("rev"))
    );
}

#[test]
fn hueco_con_carriles_cabeceras_y_carril_plegado() {
    let b = base();
    let fs = filas(&b);
    let v = Vista {
        subagrupar: Some(Agrupacion::de(RutaProp::de(Muestras::disciplina()))),
        ..vista(&b, "vtabla")
    };
    let m = agrupado(&b, &v, &fs, true, None);
    let arr = fs[0].id.clone();
    let vis = visibles(&m, "rev", 100.0, 48.0);
    let d = |y: f32| destino_en_lista(&vis, y, &arr, &m, Some("rev"));
    assert_eq!(Some(Lugar::new("rev", "arq", 0)), d(10.0));
    assert_eq!(Some(Lugar::new("rev", "arq", 1)), d(120.0));
    assert_eq!(Some(Lugar::new("rev", "est", 0)), d(220.0));
    assert_eq!(Some(Lugar::new("rev", "ins", 0)), d(460.0));
}

#[test]
fn dos_mil_tarjetas_el_modelo_y_el_plan_de_un_movimiento_son_instantaneos() {
    let b = base();
    let t = vista(&b, "vtabla");
    let ops = ["bor", "rev", "emi"];
    let muchas: Vec<Fila> = (0..2000)
        .map(|i| {
            fila(
                &b,
                10 + i,
                vec![
                    (Muestras::titulo(), Valor::texto(&format!("Tarea {i}"))),
                    (Muestras::estado(), op(ops[i % 3])),
                    (Muestras::disciplina(), op("arq")),
                ],
            )
        })
        .collect();
    let r = consultar(&b, &t, &muchas);
    let t0 = Instant::now();
    let m = Agrupado::de(&b, &t, &r, "Sin valor", true, &|_| None, None);
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(2000, m.columnas.iter().map(|c| c.total()).sum::<usize>());
    assert!(ms < 200.0, "modelo de 2.000 tarjetas en {ms} ms");
    let f = m.columna("bor").unwrap().filas()[0].clone();
    let fila_f = muchas.iter().find(|x| x.id == f).unwrap();
    let t1 = Instant::now();
    let plan = planear(
        &m,
        &t,
        fila_f,
        &m.lugar_de(&f, None).unwrap(),
        &Lugar::new("rev", sin(), 300),
        &mut Azar::new(1),
    )
    .unwrap();
    let ms_plan = t1.elapsed().as_secs_f64() * 1000.0;
    assert_eq!(301, plan.ordenes.len());
    assert!(ms_plan < 200.0, "plan en {ms_plan} ms");
}

// ─────────────────────────────── OrdenManualConcurrenteTest ───────────────────────────────

fn ids(n: usize, prefijo: &str) -> Vec<IdFila> {
    (0..n)
        .map(|i| IdFila::new(format!("{prefijo}{i:04}")))
        .collect()
}

/// El orden que pinta el motor con un orden manual: primero las que lo
/// tienen (por clave), luego por antiguedad (aqui, el id).
fn ordenar(filas: &[IdFila], manual: &BTreeMap<IdFila, Orden>) -> Vec<IdFila> {
    let mut l = filas.to_vec();
    l.sort_by(|a, b| {
        let (ma, mb) = (manual.get(a), manual.get(b));
        ma.is_none()
            .cmp(&mb.is_none())
            .then_with(|| ma.cmp(&mb))
            .then_with(|| a.cmp(b))
    });
    l
}

fn junto(
    manual: &BTreeMap<IdFila, Orden>,
    cambios: &[&[(IdFila, Orden)]],
) -> BTreeMap<IdFila, Orden> {
    let mut m = manual.clone();
    for c in cambios {
        m.extend(c.iter().cloned());
    }
    m
}

fn numerado(columna: &[IdFila]) -> BTreeMap<IdFila, Orden> {
    columna
        .iter()
        .cloned()
        .zip(orden::renumerar(columna.len()))
        .collect()
}

#[test]
fn entre_con_azar_siempre_cae_estrictamente_dentro_y_es_una_clave_valida() {
    let mut r = Azar::new(11);
    let mut claves: Vec<Orden> = Vec::new();
    for _ in 0..10_000 {
        let i = if claves.is_empty() {
            0
        } else {
            r.siguiente(claves.len() + 1)
        };
        let a = if i > 0 {
            claves.get(i - 1).cloned()
        } else {
            None
        };
        let b = claves.get(i).cloned();
        let c = colocar::entre_con_azar(a.as_ref(), b.as_ref(), &mut r).unwrap();
        assert!(a.as_ref().is_none_or(|a| *a < c));
        assert!(b.as_ref().is_none_or(|b| c < *b));
        assert!(orden::es_valida(&c.0));
        claves.insert(i, c);
    }
    let mut ordenadas = claves.clone();
    ordenadas.sort();
    assert_eq!(ordenadas, claves);
    assert_eq!(claves.len(), claves.iter().collect::<BTreeSet<_>>().len());
}

#[test]
fn entre_con_azar_respeta_el_limite_cuando_la_clave_media_es_prefijo_del_de_arriba() {
    let mut r = Azar::new(3);
    for _ in 0..2000 {
        let c = colocar::entre_con_azar(Some(&Orden::new("V")), Some(&Orden::new("WA")), &mut r)
            .unwrap();
        assert!(c > Orden::new("V") && c < Orden::new("WA"));
    }
}

#[test]
fn dos_aparatos_colocan_filas_distintas_en_el_mismo_hueco_a_la_vez_y_no_chocan() {
    let mut choques = 0;
    let mut semillas = Azar::new(2026);
    for _ in 0..10_000 {
        let columna = ids(5, "f");
        let manual = numerado(&columna);
        let (x, y) = (IdFila::new("x"), IdFila::new("y"));
        let hueco = semillas.siguiente(columna.len() + 1);
        let mut cx = columna.clone();
        cx.push(x.clone());
        let mut cy = columna.clone();
        cy.push(y.clone());
        let a = colocar::colocar(
            &cx,
            &manual,
            &x,
            hueco,
            &mut Azar::new(semillas.siguiente(1 << 30) as u64),
        );
        let b = colocar::colocar(
            &cy,
            &manual,
            &y,
            hueco,
            &mut Azar::new(semillas.siguiente(1 << 30) as u64),
        );
        assert_eq!(1, a.len());
        assert_eq!(1, b.len());
        if a[0].1 == b[0].1 {
            choques += 1;
        }
        let j = junto(&manual, &[&a, &b]);
        let mut todas = columna.clone();
        todas.push(x.clone());
        todas.push(y.clone());
        let visto = ordenar(&todas, &j);
        let sin_xy: Vec<IdFila> = visto
            .iter()
            .filter(|f| **f != x && **f != y)
            .cloned()
            .collect();
        assert_eq!(columna, sin_xy);
        let ix = visto.iter().position(|f| *f == x).unwrap();
        let iy = visto.iter().position(|f| *f == y).unwrap();
        assert_eq!(hueco, ix.min(iy));
        assert_eq!(1, ix.abs_diff(iy));
    }
    assert_eq!(0, choques, "claves repetidas entre los dos aparatos");
}

#[test]
fn los_dos_aparatos_mueven_la_misma_fila_y_gana_uno_sin_dejar_el_orden_roto() {
    let columna = ids(6, "f");
    let manual = numerado(&columna);
    let f = columna[2].clone();
    let a = colocar::colocar(&columna, &manual, &f, 0, &mut Azar::new(1));
    let b = colocar::colocar(&columna, &manual, &f, 5, &mut Azar::new(2));
    for (primero, segundo, esperado) in [(&a, &b, 5), (&b, &a, 0)] {
        let visto = ordenar(&columna, &junto(&manual, &[primero, segundo]));
        assert_eq!(
            columna.iter().collect::<BTreeSet<_>>(),
            visto.iter().collect::<BTreeSet<_>>()
        );
        assert_eq!(esperado, visto.iter().position(|x| *x == f).unwrap());
    }
}

#[test]
fn colocar_detras_de_filas_sin_orden_les_da_uno_seguido_y_la_que_se_mueve_queda_donde_se_pidio() {
    let c = ids(8, "f");
    let manual = BTreeMap::from([
        (c[0].clone(), Orden::new("V")),
        (c[1].clone(), Orden::new("k")),
    ]);
    let f = c[7].clone();
    let r = colocar::colocar(&c, &manual, &f, 4, &mut Azar::new(5));
    assert_eq!(
        BTreeSet::from([c[2].clone(), c[3].clone(), f.clone()]),
        r.iter().map(|x| x.0.clone()).collect()
    );
    let visto = ordenar(&c, &junto(&manual, &[&r]));
    assert_eq!(
        vec![
            c[0].clone(),
            c[1].clone(),
            c[2].clone(),
            c[3].clone(),
            f,
            c[4].clone(),
            c[5].clone(),
            c[6].clone()
        ],
        visto
    );
}

#[test]
fn subir_y_bajar_en_una_columna_sin_ningun_orden_manual() {
    let c = ids(4, "f");
    let vacio = BTreeMap::new();
    let arriba = colocar::colocar(&c, &vacio, &c[2], 1, &mut Azar::new(1));
    assert_eq!(
        vec![c[0].clone(), c[2].clone(), c[1].clone(), c[3].clone()],
        ordenar(&c, &junto(&vacio, &[&arriba]))
    );
    let abajo = colocar::colocar(&c, &vacio, &c[0], 1, &mut Azar::new(1));
    assert_eq!(
        vec![c[1].clone(), c[0].clone(), c[2].clone(), c[3].clone()],
        ordenar(&c, &junto(&vacio, &[&abajo]))
    );
}

#[test]
fn vecinas_empatadas_por_un_choque_que_llego_de_fuera_se_renumera_la_columna() {
    let c = ids(4, "f");
    let manual: BTreeMap<IdFila, Orden> = c.iter().map(|f| (f.clone(), Orden::new("V"))).collect();
    let r = colocar::colocar(&c, &manual, &c[3], 1, &mut Azar::new(1));
    assert_eq!(
        c.iter().cloned().collect::<BTreeSet<_>>(),
        r.iter().map(|x| x.0.clone()).collect()
    );
    let visto = ordenar(&c, &junto(&manual, &[&r]));
    assert_eq!(
        vec![c[0].clone(), c[3].clone(), c[1].clone(), c[2].clone()],
        visto
    );
    assert_eq!(
        4,
        r.iter().map(|x| x.1.clone()).collect::<BTreeSet<_>>().len()
    );
}

#[test]
fn mil_movimientos_seguidos_al_mismo_sitio_no_pasan_del_largo_maximo() {
    let c = ids(10, "f");
    let mut manual = numerado(&c);
    let mut r = Azar::new(9);
    for _ in 0..1000 {
        let visto = ordenar(&c, &manual);
        let f = visto[r.siguiente(visto.len())].clone();
        let cambios = colocar::colocar(&visto, &manual, &f, 1, &mut r);
        manual.extend(cambios);
        assert!(manual.values().all(|o| o.0.len() <= orden::LARGO_MAXIMO));
    }
}

#[test]
fn las_columnas_ocultas_viajan_en_el_resto_de_la_vista_y_el_codec_las_conserva() {
    use pindesk_bases::formato::codecs::basedatos;
    let b = base();
    let v = vista(&b, "vtabla");
    let claves: BTreeSet<String> = ["emi".to_string(), G::CLAVE_VACIO.to_string()].into();
    let oculta = grupos::con_ocultas(&v, &claves);
    let mut b2 = b.clone();
    for x in &mut b2.vistas {
        if x.id == v.id {
            *x = oculta.clone();
        }
    }
    let texto = basedatos::escribir(&b2);
    let leida = match basedatos::leer(&texto, &b.id, &b.chat) {
        pindesk_bases::formato::Lectura::Ok { v, .. } => v,
        _ => panic!("no se lee"),
    };
    let v2 = leida.vistas.iter().find(|x| x.id == v.id).unwrap();
    assert_eq!(claves, grupos::columnas_ocultas(v2));
    assert!(grupos::columnas_ocultas(&grupos::con_ocultas(v2, &BTreeSet::new())).is_empty());
    assert_eq!(None, grupos::con_ocultas(&v, &BTreeSet::new()).resto);
}
