//! `MotorDeConsultasSencilloTest.kt` y `MotorDeConsultasSencilloTiposTest.kt`
//! (Android a926cb43): el motor de referencia sobre la coleccion de muestra y
//! tipo por tipo, operador por operador. Mismos casos (datos inventados).

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;
use std::sync::Arc;

use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Instante};
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{InstantaneaFilas, Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::{CodigoDeAviso, Dato};

fn reloj() -> Box<dyn FnMut() -> i64> {
    let t = Rc::new(Cell::new(1_765_000_000_000_i64));
    Box::new(move || {
        let v = t.get();
        t.set(v + 1);
        v
    })
}

fn n(s: &str) -> Valor {
    Valor::Numero(Decimal::leer(s).unwrap())
}

fn dec(s: &str) -> Decimal {
    Decimal::leer(s).unwrap()
}

fn dia(a: i32, m: u32, d: u32) -> Dia {
    Dia::nuevo(a, m, d).unwrap()
}

fn cond(p: IdProp, op: Operador, v: Option<Operando>) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp::de(p),
        op,
        valor: v,
    }
}

fn grupo(todas: bool, hijos: Vec<Filtro>) -> Filtro {
    Filtro::Grupo { todas, hijos }
}

fn opcion(id: &str) -> Valor {
    Valor::Opcion(IdOpcion::new(id))
}

fn consulta(b: &Base, v: Vista, extra: Option<Filtro>, busqueda: Option<&str>) -> Consulta {
    Consulta {
        base: b.clone(),
        vista: v,
        filtro_extra: extra,
        busqueda: busqueda.map(str::to_string),
    }
}

// ─────────────────────────────── Sobre la muestra ───────────────────────────────

mod muestra {
    use super::*;

    fn ctx() -> Contexto {
        let mut c = Contexto::new(
            Ahora::leer("2026-12-09T10:00:00+01:00[Europe/Madrid]").unwrap(),
            Arc::new(|_| None),
            Arc::new(|_| None),
        );
        c.yo = ["ap:PRUEBA".to_string()].into();
        c
    }

    fn datos() -> (Base, InstantaneaFilas) {
        let (r, id) = RepositorioDeBasesFalso::con_ejemplos(reloj(), 3);
        (r.base(&id).unwrap().clone(), r.filas(&id))
    }

    fn titulos(d: &InstantaneaFilas, ids: &[IdFila]) -> Vec<String> {
        ids.iter()
            .map(
                |i| match d.fila(i).unwrap().valores.get(&Muestras::titulo()) {
                    Some(Valor::Texto(t)) => t.split(' ').next().unwrap().to_string(),
                    _ => String::new(),
                },
            )
            .collect()
    }

    fn vista(
        b: &Base,
        filtro: Option<Filtro>,
        ordenes: Vec<CriterioOrden>,
        agrupar: Option<Agrupacion>,
        calculos: BTreeMap<IdProp, FuncionCalculo>,
    ) -> Vista {
        Vista {
            filtro,
            ordenes,
            agrupar,
            calculos,
            ..b.vistas[0].clone()
        }
    }

    fn filtrada(b: &Base, f: Filtro) -> Vista {
        vista(b, Some(f), Vec::new(), None, BTreeMap::new())
    }

    fn simple(b: &Base) -> Vista {
        vista(b, None, Vec::new(), None, BTreeMap::new())
    }

    fn ejecutar(c: Consulta, d: &InstantaneaFilas) -> ResultadoConsulta {
        MotorDeConsultasSencillo::default().ejecutar(&c, d, &ctx())
    }

    #[test]
    fn filtra_con_las_negativas_verdaderas_en_vacio() {
        let (b, d) = datos();
        let no_anulado = filtrada(
            &b,
            grupo(
                true,
                vec![cond(
                    Muestras::estado(),
                    Operador::NoEs,
                    Some(Operando::Lit(opcion("anu"))),
                )],
            ),
        );
        assert_eq!(
            5,
            ejecutar(consulta(&b, no_anulado, None, None), &d).coinciden
        );
        let vacias = filtrada(
            &b,
            grupo(true, vec![cond(Muestras::hojas(), Operador::Vacio, None)]),
        );
        assert_eq!(
            vec!["A-202"],
            titulos(&d, &ejecutar(consulta(&b, vacias, None, None), &d).filas())
        );
        let mayor = filtrada(
            &b,
            grupo(
                true,
                vec![cond(
                    Muestras::hojas(),
                    Operador::Mayor,
                    Some(Operando::Lit(n("2"))),
                )],
            ),
        );
        let t: BTreeSet<String> =
            titulos(&d, &ejecutar(consulta(&b, mayor, None, None), &d).filas())
                .into_iter()
                .collect();
        assert_eq!(
            t,
            ["E-101", "I-301"].iter().map(|s| s.to_string()).collect()
        );
    }

    #[test]
    fn grupos_y_y_o_anidados_y_grupo_vacio_verdadero() {
        let (b, d) = datos();
        let f = grupo(
            false,
            vec![
                grupo(
                    true,
                    vec![
                        cond(
                            Muestras::disciplina(),
                            Operador::Es,
                            Some(Operando::Lit(opcion("est"))),
                        ),
                        cond(Muestras::revisada(), Operador::Marcada, None),
                    ],
                ),
                cond(
                    Muestras::etiquetas(),
                    Operador::Contiene,
                    Some(Operando::Lista(vec![opcion("urg")])),
                ),
            ],
        );
        let r = ejecutar(consulta(&b, filtrada(&b, f), None, None), &d);
        let t: BTreeSet<String> = titulos(&d, &r.filas()).into_iter().collect();
        assert_eq!(
            t,
            ["E-101", "E-102", "A-202"]
                .iter()
                .map(|s| s.to_string())
                .collect()
        );
        assert_eq!(
            6,
            ejecutar(
                consulta(&b, filtrada(&b, grupo(true, vec![])), None, None),
                &d
            )
            .coinciden
        );
    }

    #[test]
    fn fechas_relativas_con_ahora_fijo() {
        let (b, d) = datos();
        let semana = filtrada(
            &b,
            grupo(
                true,
                vec![cond(
                    Muestras::entrega(),
                    Operador::Relativa,
                    Some(Operando::FechaRel(RelativaFecha::EstaSemana, 0)),
                )],
            ),
        );
        // Semana del lunes 7 al domingo 13 de diciembre de 2026: solo «E-102».
        assert_eq!(
            vec!["E-102"],
            titulos(&d, &ejecutar(consulta(&b, semana, None, None), &d).filas())
        );
        assert_eq!(
            (dia(2026, 12, 7), dia(2026, 12, 13)),
            intervalo_relativo(RelativaFecha::EstaSemana, 0, dia(2026, 12, 9), 1)
        );
        assert_eq!(
            (dia(2026, 12, 9), dia(2026, 12, 15)),
            intervalo_relativo(RelativaFecha::ProximosNDias, 7, dia(2026, 12, 9), 1)
        );
    }

    #[test]
    fn ordena_con_los_vacios_al_final_tambien_en_descendente_y_orden_natural() {
        let (b, d) = datos();
        let orden = |asc| CriterioOrden {
            ruta: RutaProp::de(Muestras::hojas()),
            asc,
        };
        let asc = ejecutar(
            consulta(
                &b,
                vista(&b, None, vec![orden(true)], None, BTreeMap::new()),
                None,
                None,
            ),
            &d,
        );
        assert_eq!("A-202", titulos(&d, &asc.filas()).last().unwrap());
        let desc = ejecutar(
            consulta(
                &b,
                vista(&b, None, vec![orden(false)], None, BTreeMap::new()),
                None,
                None,
            ),
            &d,
        );
        assert_eq!("I-301", titulos(&d, &desc.filas()).first().unwrap());
        assert_eq!("A-202", titulos(&d, &desc.filas()).last().unwrap());
        assert!(natural("A-9", "A-10").is_lt());
        assert!(natural("árbol", "Arco").is_lt());
    }

    #[test]
    fn agrupa_por_opcion_con_grupos_vacios_multi_en_varios_grupos_y_calculos() {
        let (b, d) = datos();
        let calc: BTreeMap<IdProp, FuncionCalculo> = [
            (Muestras::hojas(), FuncionCalculo::Suma),
            (Muestras::titulo(), FuncionCalculo::Contar),
            (Muestras::estado(), FuncionCalculo::PctGrupoHecho),
        ]
        .into();
        let v = vista(
            &b,
            None,
            Vec::new(),
            Some(Agrupacion::de(RutaProp::de(Muestras::etiquetas()))),
            calc,
        );
        let r = ejecutar(consulta(&b, v, None, None), &d);
        assert_eq!(
            vec!["urg", "cli", GrupoResultado::CLAVE_VACIO],
            r.grupos
                .iter()
                .map(|g| g.clave.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(2, r.grupos[0].filas.len());
        assert!(
            r.avisos
                .iter()
                .any(|a| a.codigo == CodigoDeAviso::FilasEnVariosGrupos)
        );
        assert_eq!("12", r.calculos[&Muestras::hojas()].texto);
        assert_eq!("6", r.calculos[&Muestras::titulo()].texto);
        assert_eq!("50,0\u{a0}%", r.calculos[&Muestras::estado()].texto);
        assert_eq!(
            Dato::Num(dec("2")),
            r.grupos[0].calculos[&Muestras::titulo()].dato
        );
    }

    #[test]
    fn agrupa_por_grupo_de_estado_y_subagrupa() {
        let (b, d) = datos();
        let mut a = Agrupacion::de(RutaProp::de(Muestras::estado()));
        a.por = PorGrupo::GrupoEstado;
        let mut sub = Agrupacion::de(RutaProp::de(Muestras::disciplina()));
        sub.ocultar_vacios = true;
        let v = Vista {
            subagrupar: Some(sub),
            ..vista(&b, None, Vec::new(), Some(a), BTreeMap::new())
        };
        let r = ejecutar(consulta(&b, v, None, None), &d);
        assert_eq!(
            vec!["POR_HACER", "EN_CURSO", "HECHO"],
            r.grupos
                .iter()
                .map(|g| g.clave.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            vec!["Por hacer", "En curso", "Hecho"],
            r.grupos
                .iter()
                .map(|g| g.etiqueta.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(3, r.grupos[2].filas.len());
        assert_eq!(
            vec!["arq", "est", "ins"],
            r.grupos[2]
                .subgrupos
                .iter()
                .map(|g| g.clave.as_str())
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn busca_por_palabras_sin_tildes_en_cualquier_campo_y_combina_con_el_filtro_extra() {
        let (b, d) = datos();
        let r = ejecutar(consulta(&b, simple(&b), None, Some("cimentacion")), &d);
        assert_eq!(vec!["E-101"], titulos(&d, &r.filas()));
        let r2 = ejecutar(consulta(&b, simple(&b), None, Some("lucia estructura")), &d);
        assert_eq!(2, r2.coinciden);
        let extra = cond(Muestras::revisada(), Operador::Marcada, None);
        assert_eq!(
            1,
            ejecutar(consulta(&b, simple(&b), Some(extra), Some("lucia")), &d).coinciden
        );
    }

    #[test]
    fn una_propiedad_borrada_en_el_filtro_se_ignora_con_aviso() {
        let (b, d) = datos();
        let v = filtrada(
            &b,
            grupo(
                true,
                vec![cond(IdProp::new("borrad"), Operador::NoVacio, None)],
            ),
        );
        let r = ejecutar(consulta(&b, v, None, None), &d);
        assert_eq!(6, r.coinciden);
        assert!(
            r.avisos
                .iter()
                .any(|a| a.codigo == CodigoDeAviso::FiltroSinPropiedad)
        );
    }

    #[test]
    fn el_resultado_es_estable_al_barajar_la_entrada() {
        let (b, d) = datos();
        let v = vista(
            &b,
            None,
            vec![CriterioOrden {
                ruta: RutaProp::de(Muestras::disciplina()),
                asc: true,
            }],
            None,
            BTreeMap::new(),
        );
        let a = ejecutar(consulta(&b, v.clone(), None, None), &d).filas();
        let mut filas = d.filas().cloned().collect::<Vec<_>>();
        filas.reverse();
        filas.rotate_left(2);
        let barajada = InstantaneaFilas::de(b.id.clone(), filas, 0);
        assert_eq!(a, ejecutar(consulta(&b, v, None, None), &barajada).filas());
    }
}

// ─────────────────────────────── Tipo por tipo ───────────────────────────────

mod tipos {
    use super::*;

    fn b1() -> IdBase {
        IdBase::new("B1")
    }
    fn otra_id() -> IdBase {
        IdBase::new("B2")
    }
    fn id(s: &str) -> IdProp {
        IdProp::new(s)
    }

    fn o(i: &str, n: &str, g: Option<GrupoEstado>, b: Option<i64>) -> Opcion {
        Opcion {
            borrada: b,
            ..Opcion::nueva(i, n, Color::Azul, i, g)
        }
    }

    fn p(i: &str, t: TipoProp, c: ConfigProp) -> Propiedad {
        Propiedad::nueva(id(i), i, t, c, Orden::new(i))
    }

    fn base_de(
        id: IdBase,
        nombre: &str,
        chat: &str,
        propiedades: Vec<Propiedad>,
        vistas: Vec<Vista>,
    ) -> Base {
        Base {
            id,
            nombre: nombre.into(),
            icono: None,
            chat: chat.into(),
            propiedades,
            vistas,
            plantillas: Vec::new(),
            reglas: Vec::new(),
            dentro_de: None,
            permisos: Permisos::default(),
            fuente: None,
            resto: Vec::new(),
            resto_cabecera: None,
            formato: FORMATO_ACTUAL,
            descripcion: None,
            en_papelera: None,
        }
    }

    pub(super) fn vista_todo() -> Vista {
        Vista {
            id: IdVista::new("v1"),
            nombre: "Todo".into(),
            tipo: TipoVista::Tabla,
            orden: Orden::new("V"),
            filtro: None,
            ordenes: Vec::new(),
            agrupar: None,
            subagrupar: None,
            visibles: Vec::new(),
            calculos: BTreeMap::new(),
            opciones: OpcionesVista::tabla(),
            plantilla_por_defecto: None,
            manual: BTreeMap::new(),
            borrada: None,
            resto: None,
        }
    }

    fn base() -> Base {
        let opciones = |l: Vec<Opcion>| ConfigProp::Opciones(Opciones::de(l));
        base_de(
            b1(),
            "Pruebas",
            "c",
            vec![
                p("tit", TipoProp::Titulo, ConfigProp::Ninguna),
                p("txt", TipoProp::Texto, ConfigProp::texto()),
                p("tel", TipoProp::Telefono, ConfigProp::Ninguna),
                p(
                    "num",
                    TipoProp::Numero,
                    ConfigProp::Numero {
                        formato: FormatoNumero::Decimal,
                        decimales: 1,
                        miles: true,
                        unidad: None,
                        moneda: None,
                    },
                ),
                p("ida", TipoProp::Id, ConfigProp::id("T-", 2)),
                p(
                    "sel",
                    TipoProp::Seleccion,
                    opciones(vec![
                        o("a", "Alfa", None, None),
                        o("b", "Beta", None, None),
                        o("x", "Borrada", None, Some(1)),
                    ]),
                ),
                p(
                    "est",
                    TipoProp::Estado,
                    opciones(vec![
                        o("p", "Pendiente", Some(GrupoEstado::PorHacer), None),
                        o("c", "Curso", Some(GrupoEstado::EnCurso), None),
                        o("h", "Hecha", Some(GrupoEstado::Hecho), None),
                    ]),
                ),
                p(
                    "mul",
                    TipoProp::Multi,
                    opciones(vec![
                        o("r", "Rojo", None, None),
                        o("v", "Verde", None, None),
                        o("z", "Azul", None, None),
                    ]),
                ),
                p("fec", TipoProp::Fecha, ConfigProp::fecha(false, true)),
                p(
                    "per",
                    TipoProp::Persona,
                    ConfigProp::Persona { varias: true },
                ),
                p("cas", TipoProp::Casilla, ConfigProp::Ninguna),
                p("arc", TipoProp::Archivos, ConfigProp::archivos()),
                p(
                    "rel",
                    TipoProp::Relacion,
                    ConfigProp::relacion(otra_id(), true, true, None),
                ),
                p("cre", TipoProp::Creado, ConfigProp::Ninguna),
                p("edi", TipoProp::Editado, ConfigProp::Ninguna),
                p("cpo", TipoProp::CreadoPor, ConfigProp::Ninguna),
                p(
                    "for",
                    TipoProp::Formula,
                    ConfigProp::Formula {
                        fuente: "doble".into(),
                    },
                ),
                p(
                    "res",
                    TipoProp::Resumen,
                    ConfigProp::Resumen {
                        relacion: id("rel"),
                        propiedad: None,
                        funcion: FuncionResumen::Contar,
                        filtro: None,
                    },
                ),
            ],
            vec![vista_todo()],
        )
    }

    fn otra() -> Base {
        base_de(
            otra_id(),
            "Obras",
            "c2",
            vec![
                p("ot", TipoProp::Titulo, ConfigProp::Ninguna),
                p(
                    "oe",
                    TipoProp::Seleccion,
                    ConfigProp::Opciones(Opciones::de(vec![
                        o("en", "En obra", None, None),
                        o("fi", "Fin", None, None),
                    ])),
                ),
                p(
                    "om",
                    TipoProp::Numero,
                    ConfigProp::numero(FormatoNumero::Entero),
                ),
            ],
            Vec::new(),
        )
    }

    pub(super) fn fila(k: i64, v: Vec<(&str, Valor)>) -> Fila {
        let ms = 1_796_083_200_000_i64 + k * 86_400_000;
        let mut meta = MetaFila::simple(
            ms,
            ms + 1000,
            Some(&format!("ap:A{k}")),
            Some(&format!("ap:B{k}")),
            "c",
        );
        meta.aparato_creador = format!("A{k}");
        Fila::nueva(
            IdFila::new(format!("f{k}")),
            b1(),
            v.into_iter().map(|(p, x)| (id(p), x)).collect(),
            vec![Bloque {
                id: IdBloque::new(format!("b{k}")),
                orden: Orden::new("V"),
                sangria: 0,
                clase: ClaseBloque::Texto {
                    estilo: EstiloTexto::Parrafo,
                    md: format!("cuerpo número {k} palabraclave{k}"),
                    hecha: None,
                },
                resto: None,
            }],
            meta,
        )
    }

    fn d(m: u32, x: u32) -> Instante {
        Instante::dia(dia(2026, m, x))
    }

    fn opciones(ids: &[&str]) -> Valor {
        Valor::opciones(ids.iter().copied())
    }

    fn filas() -> Vec<Fila> {
        vec![
            fila(
                1,
                vec![
                    ("tit", Valor::texto("A-9 Cimentación")),
                    ("txt", Valor::texto("Hormigón armado")),
                    ("tel", Valor::texto("+34 600 11 22 33")),
                    ("num", n("2.5")),
                    ("ida", Valor::Ident(1)),
                    ("sel", opcion("a")),
                    ("est", opcion("p")),
                    ("mul", opciones(&["r", "v"])),
                    ("fec", Valor::fecha(d(12, 7))),
                    (
                        "per",
                        Valor::Personas(vec![RefPersona::nueva("ap:YO", "Yo mismo")]),
                    ),
                    ("cas", Valor::Casilla(true)),
                    (
                        "arc",
                        Valor::Archivos(vec![RefArchivo::Enlace("https://e.com/plano.pdf".into())]),
                    ),
                    ("rel", Valor::relacion(["o1"])),
                ],
            ),
            fila(
                2,
                vec![
                    ("tit", Valor::texto("A-10 Estructura")),
                    ("num", n("10")),
                    ("ida", Valor::Ident(2)),
                    ("sel", opcion("b")),
                    ("est", opcion("h")),
                    ("mul", opciones(&["v"])),
                    ("fec", Valor::rango(d(12, 1), d(12, 20))),
                    (
                        "per",
                        Valor::Personas(vec![RefPersona::nueva("nom:Ana", "Ana")]),
                    ),
                    ("rel", Valor::relacion(["o2"])),
                ],
            ),
            fila(
                3,
                vec![
                    ("tit", Valor::texto("B-1 Instalaciones")),
                    ("num", n("-4")),
                    ("ida", Valor::Ident(3)),
                    ("sel", opcion("x")),
                    ("est", opcion("c")),
                    ("fec", Valor::fecha(d(11, 2))),
                    ("txt", Valor::texto("  ")),
                ],
            ),
            fila(
                4,
                vec![
                    ("tit", Valor::texto("c-2 Acabados")),
                    ("ida", Valor::Ident(4)),
                    ("fec", Valor::fecha(d(12, 14))),
                    ("cas", Valor::Casilla(true)),
                ],
            ),
        ]
    }

    fn datos() -> InstantaneaFilas {
        InstantaneaFilas::de(b1(), filas(), 0)
    }

    fn obras() -> InstantaneaFilas {
        let f = |k: &str, v: Vec<(&str, Valor)>, ms: i64| {
            Fila::nueva(
                IdFila::new(k),
                otra_id(),
                v.into_iter().map(|(p, x)| (id(p), x)).collect(),
                Vec::new(),
                MetaFila::simple(ms, ms, None, None, "c2"),
            )
        };
        InstantaneaFilas::de(
            otra_id(),
            vec![
                f(
                    "o1",
                    vec![
                        ("ot", Valor::texto("Nave 3")),
                        ("oe", opcion("en")),
                        ("om", n("5")),
                    ],
                    1,
                ),
                f(
                    "o2",
                    vec![("ot", Valor::texto("Casa")), ("oe", opcion("fi"))],
                    2,
                ),
            ],
            0,
        )
    }

    /// Una «formula» de prueba: el doble de `num`.
    struct Doble;

    impl EvaluadorDeFormulas for Doble {
        fn evaluar(&self, _: &str, _: &[Propiedad], fila: &Fila, _: &Contexto) -> Dato {
            match fila.valores.get(&id("num")) {
                Some(Valor::Numero(v)) => Dato::Num(v.multiplicar(&Decimal::de_entero(2)).unwrap()),
                _ => Dato::Vacio,
            }
        }
    }

    fn ctx() -> Contexto {
        let obras = Arc::new(obras());
        let otra = Arc::new(otra());
        let mut c = Contexto::new(
            Ahora::leer("2026-12-09T12:00:00+01:00[Europe/Madrid]").unwrap(),
            Arc::new(move |b| (b == &otra_id()).then(|| obras.clone())),
            Arc::new(move |b| (b == &otra_id()).then(|| otra.clone())),
        );
        c.yo = ["ap:YO".to_string()].into();
        c.esta_fila = Some(IdFila::new("o1"));
        c
    }

    fn motor() -> MotorDeConsultasSencillo {
        MotorDeConsultasSencillo::default().con_formulas(Arc::new(Doble))
    }

    fn q_con(
        f: Option<Filtro>,
        busqueda: Option<&str>,
        datos: &InstantaneaFilas,
    ) -> ResultadoConsulta {
        let filtro = f.map(|f| match f {
            Filtro::Grupo { .. } => f,
            otro => grupo(true, vec![otro]),
        });
        let v = Vista {
            filtro,
            ..vista_todo()
        };
        motor().ejecutar(&consulta(&base(), v, None, busqueda), datos, &ctx())
    }

    fn q(f: Option<Filtro>, busqueda: Option<&str>) -> ResultadoConsulta {
        q_con(f, busqueda, &datos())
    }

    fn ids(f: Filtro) -> BTreeSet<String> {
        q(Some(f), None)
            .filas()
            .iter()
            .map(|i| i.as_str().trim_start_matches('f').to_string())
            .collect()
    }

    fn s(l: &[&str]) -> BTreeSet<String> {
        l.iter().map(|x| x.to_string()).collect()
    }

    fn c(p: &str, op: Operador, v: Option<Operando>) -> Filtro {
        cond(id(p), op, v)
    }

    fn lit(v: Valor) -> Option<Operando> {
        Some(Operando::Lit(v))
    }

    fn t(x: &str) -> Option<Operando> {
        Some(Operando::Texto(x.into()))
    }

    #[test]
    fn texto_sin_tildes_ni_mayusculas() {
        assert_eq!(s(&["1"]), ids(c("txt", Operador::Contiene, t("HORMIGON"))));
        assert_eq!(
            s(&["2", "3", "4"]),
            ids(c("txt", Operador::NoContiene, t("hormigon")))
        );
        assert_eq!(s(&["1"]), ids(c("tit", Operador::Empieza, t("a-9"))));
        assert_eq!(
            s(&["4"]),
            ids(c("tit", Operador::Termina, lit(Valor::texto("ACABADOS"))))
        );
        assert_eq!(s(&["2"]), ids(c("tit", Operador::Es, t("a-10 estructura"))));
        assert_eq!(
            s(&["1", "3", "4"]),
            ids(c("tit", Operador::NoEs, t("a-10 estructura")))
        );
        assert_eq!(s(&["2", "3", "4"]), ids(c("txt", Operador::Vacio, None)));
        assert_eq!(s(&["1"]), ids(c("tel", Operador::Contiene, t("600-112"))));
    }

    #[test]
    fn numeros_e_id() {
        assert_eq!(s(&["2"]), ids(c("num", Operador::Mayor, lit(n("2.5")))));
        assert_eq!(
            s(&["1", "2"]),
            ids(c("num", Operador::MayorIgual, lit(n("2.50"))))
        );
        assert_eq!(s(&["3"]), ids(c("num", Operador::Menor, lit(n("0")))));
        assert_eq!(
            s(&["1", "3"]),
            ids(c("num", Operador::MenorIgual, lit(n("2.5"))))
        );
        assert_eq!(s(&["1"]), ids(c("num", Operador::Igual, lit(n("2.5")))));
        assert_eq!(
            s(&["2", "3", "4"]),
            ids(c("num", Operador::Distinto, lit(n("2.5"))))
        );
        assert_eq!(
            s(&["1", "3"]),
            ids(c(
                "num",
                Operador::Entre,
                Some(Operando::Rango(n("2.5"), n("-4")))
            ))
        );
        assert_eq!(s(&["4"]), ids(c("num", Operador::Vacio, None)));
        assert_eq!(
            s(&["2", "3"]),
            ids(c(
                "ida",
                Operador::Entre,
                Some(Operando::Rango(Valor::Ident(2), Valor::Ident(3)))
            ))
        );
        assert_eq!(s(&["2"]), ids(c("for", Operador::Igual, lit(n("20")))));
    }

    #[test]
    fn seleccion_estado_y_multi() {
        assert_eq!(s(&["1"]), ids(c("sel", Operador::Es, lit(opcion("a")))));
        assert_eq!(
            s(&["2", "3", "4"]),
            ids(c("sel", Operador::NoEs, lit(opcion("a"))))
        );
        assert_eq!(
            s(&["1", "2"]),
            ids(c(
                "sel",
                Operador::AlgunaDe,
                Some(Operando::Lista(vec![opcion("a"), opcion("b")]))
            ))
        );
        assert_eq!(
            s(&["2", "3", "4"]),
            ids(c(
                "sel",
                Operador::NingunaDe,
                Some(Operando::Lista(vec![opcion("a")]))
            ))
        );
        assert_eq!(s(&["3", "4"]), ids(c("sel", Operador::Vacio, None)));
        assert_eq!(
            s(&["2"]),
            ids(c(
                "est",
                Operador::GrupoEs,
                Some(Operando::Grupo(GrupoEstado::Hecho))
            ))
        );
        assert_eq!(
            s(&["1", "2"]),
            ids(c("mul", Operador::Contiene, lit(opciones(&["v"]))))
        );
        assert_eq!(
            s(&["2", "3", "4"]),
            ids(c(
                "mul",
                Operador::NoContiene,
                Some(Operando::Lista(vec![opcion("r")]))
            ))
        );
        assert_eq!(
            s(&["1"]),
            ids(c("mul", Operador::TodasDe, lit(opciones(&["r", "v"]))))
        );
    }

    #[test]
    fn fechas_por_dias_con_rangos_que_se_solapan() {
        let d8 = lit(Valor::fecha(d(12, 8)));
        assert_eq!(s(&["2"]), ids(c("fec", Operador::Es, d8.clone())));
        assert_eq!(s(&["1", "3"]), ids(c("fec", Operador::Antes, d8.clone())));
        assert_eq!(s(&["4"]), ids(c("fec", Operador::Despues, d8.clone())));
        assert_eq!(
            s(&["1", "3"]),
            ids(c("fec", Operador::EnOAntes, lit(Valor::fecha(d(12, 7)))))
        );
        assert_eq!(
            s(&["4"]),
            ids(c("fec", Operador::EnODespues, lit(Valor::fecha(d(12, 14)))))
        );
        assert_eq!(s(&["1", "3", "4"]), ids(c("fec", Operador::NoEs, d8)));
        assert_eq!(
            s(&["1", "2"]),
            ids(c(
                "fec",
                Operador::Entre,
                Some(Operando::Rango(
                    Valor::fecha(d(12, 3)),
                    Valor::fecha(d(12, 7))
                ))
            ))
        );
        let rel = |r, k| Some(Operando::FechaRel(r, k));
        assert_eq!(
            s(&["1", "2", "4"]),
            ids(c("fec", Operador::Relativa, rel(RelativaFecha::EsteMes, 0)))
        );
        assert_eq!(
            s(&["1", "2"]),
            ids(c(
                "fec",
                Operador::Relativa,
                rel(RelativaFecha::UltimosNDias, 3)
            ))
        );
        assert_eq!(
            s(&["1", "2", "3", "4"]),
            ids(c(
                "cre",
                Operador::Relativa,
                rel(RelativaFecha::EsteAnio, 0)
            ))
        );
        assert_eq!(
            s(&["4"]),
            ids(c("edi", Operador::Despues, lit(Valor::fecha(d(12, 4)))))
        );
    }

    #[test]
    fn personas_casilla_archivos_y_relaciones() {
        let ana = || Valor::Personas(vec![RefPersona::nueva("nom:Ana", "Ana")]);
        assert_eq!(s(&["1"]), ids(c("per", Operador::SoyYo, None)));
        assert_eq!(s(&["2"]), ids(c("per", Operador::Contiene, lit(ana()))));
        assert_eq!(
            s(&["1", "3", "4"]),
            ids(c(
                "per",
                Operador::NoContiene,
                Some(Operando::Lista(vec![ana()]))
            ))
        );
        assert_eq!(s(&["1", "4"]), ids(c("cas", Operador::Marcada, None)));
        assert_eq!(s(&["2", "3"]), ids(c("cas", Operador::NoMarcada, None)));
        assert_eq!(s(&["2", "3"]), ids(c("cas", Operador::Vacio, None)));
        assert_eq!(s(&["1"]), ids(c("arc", Operador::Contiene, t("pdf"))));
        assert_eq!(s(&["2", "3", "4"]), ids(c("arc", Operador::Vacio, None)));
        assert_eq!(
            s(&["1"]),
            ids(c("rel", Operador::Contiene, Some(Operando::EstaFila)))
        );
        assert_eq!(
            s(&["2"]),
            ids(c("rel", Operador::Contiene, lit(Valor::relacion(["o2"]))))
        );
        assert_eq!(
            s(&["2", "3", "4"]),
            ids(c("rel", Operador::NoContiene, Some(Operando::EstaFila)))
        );
        let atraves = Filtro::Condicion {
            ruta: RutaProp {
                prop: id("oe"),
                atraves: Some(id("rel")),
            },
            op: Operador::Es,
            valor: lit(opcion("en")),
        };
        assert_eq!(s(&["1"]), ids(atraves));
        assert_eq!(
            s(&["1"]),
            ids(c(
                "cpo",
                Operador::Contiene,
                lit(Valor::Personas(vec![RefPersona::nueva("ap:A1", "A1")]))
            ))
        );
        assert_eq!(
            s(&["1", "2", "3", "4"]),
            ids(c("res", Operador::Vacio, None))
        );
    }

    #[test]
    fn busqueda_en_cuerpo_opciones_y_personas() {
        let refs = |r: ResultadoConsulta| r.filas().iter().map(|i| i.0.clone()).collect::<Vec<_>>();
        assert_eq!(vec!["f3"], refs(q(None, Some("palabraclave3"))));
        assert_eq!(vec!["f2"], refs(q(None, Some("beta ana"))));
        assert_eq!(4, q(None, Some("x")).coinciden);
    }

    fn agrupada(a: Agrupacion, calc: Vec<(&str, FuncionCalculo)>) -> ResultadoConsulta {
        let v = Vista {
            agrupar: Some(a),
            calculos: calc.into_iter().map(|(p, f)| (id(p), f)).collect(),
            ..vista_todo()
        };
        motor().ejecutar(&consulta(&base(), v, None, None), &datos(), &ctx())
    }

    fn por(p: &str, por: PorGrupo) -> Agrupacion {
        Agrupacion {
            por,
            ..Agrupacion::de(RutaProp::de(id(p)))
        }
    }

    fn claves(r: &ResultadoConsulta) -> Vec<String> {
        r.grupos.iter().map(|g| g.clave.clone()).collect()
    }

    #[test]
    fn agrupaciones_por_fecha_numero_persona_relacion_casilla_y_texto() {
        let v = GrupoResultado::CLAVE_VACIO;
        let semana = agrupada(por("fec", PorGrupo::Semana), vec![]);
        assert_eq!(
            vec!["2026-11-02", "2026-11-30", "2026-12-07", "2026-12-14"],
            claves(&semana)
        );
        assert_eq!(
            vec![
                "Semana del 2 nov",
                "Semana del 30 nov",
                "Semana del 7 dic",
                "Semana del 14 dic"
            ],
            semana
                .grupos
                .iter()
                .map(|g| g.etiqueta.as_str())
                .collect::<Vec<_>>()
        );
        assert_eq!(
            vec!["2026-11", "2026-12"],
            claves(&agrupada(por("fec", PorGrupo::Mes), vec![]))
        );
        assert_eq!(
            vec!["2026"],
            claves(&agrupada(por("fec", PorGrupo::Anio), vec![]))
        );
        assert_eq!(
            vec!["2026-11-02", "2026-12-01", "2026-12-07", "2026-12-14"],
            claves(&agrupada(por("fec", PorGrupo::Dia), vec![]))
        );
        let mut r = por("num", PorGrupo::Rango);
        r.paso = Some(dec("5"));
        let rango = agrupada(r, vec![]);
        assert_eq!(vec!["-5", "0", "10", v], claves(&rango));
        assert_eq!("-5 – 0", rango.grupos[0].etiqueta);
        assert_eq!(
            vec!["nom:Ana", "ap:YO", v],
            claves(&agrupada(por("per", PorGrupo::Valor), vec![]))
        );
        assert_eq!(
            vec!["o1", "o2", v],
            claves(&agrupada(por("rel", PorGrupo::Valor), vec![]))
        );
        assert_eq!(
            vec!["si", "no"],
            claves(&agrupada(por("cas", PorGrupo::Valor), vec![]))
        );
        assert_eq!(
            vec!["-4", "2.5", "10", v],
            claves(&agrupada(por("num", PorGrupo::Valor), vec![]))
        );
        assert_eq!(
            4,
            agrupada(por("tit", PorGrupo::Valor), vec![]).grupos.len()
        );
        assert_eq!(
            vec!["1", "2", "3", "4"],
            claves(&agrupada(por("ida", PorGrupo::Valor), vec![]))
        );
        assert_eq!(
            vec!["2026-11-02", "2026-12-01", "2026-12-07", "2026-12-14"],
            claves(&agrupada(por("fec", PorGrupo::Valor), vec![]))
        );
    }

    #[test]
    fn orden_manual_de_grupos_ocultar_vacios_y_propiedad_borrada() {
        let mut a = por("sel", PorGrupo::Valor);
        a.orden_manual = vec!["b".into()];
        a.ocultar_vacios = true;
        assert_eq!(
            vec!["b", "a", GrupoResultado::CLAVE_VACIO],
            claves(&agrupada(a, vec![]))
        );
        assert_eq!(
            vec![GrupoResultado::SIN_GRUPO],
            claves(&agrupada(por("nada", PorGrupo::Valor), vec![]))
        );
        assert_eq!(
            vec!["p", "c", "h", GrupoResultado::CLAVE_VACIO],
            claves(&agrupada(por("est", PorGrupo::Valor), vec![]))
        );
    }

    #[test]
    fn mas_de_200_grupos_se_juntan_en_otros() {
        let muchas: Vec<Fila> = (1..=250)
            .map(|i| {
                fila(
                    100 + i,
                    vec![
                        ("tit", Valor::texto(&format!("Fila {i}"))),
                        ("num", n(&i.to_string())),
                    ],
                )
            })
            .collect();
        let v = Vista {
            agrupar: Some(por("num", PorGrupo::Valor)),
            ..vista_todo()
        };
        let r = motor().ejecutar(
            &consulta(&base(), v, None, None),
            &InstantaneaFilas::de(b1(), muchas, 0),
            &ctx(),
        );
        assert_eq!(200, r.grupos.len());
        assert_eq!(GrupoResultado::CLAVE_OTROS, r.grupos.last().unwrap().clave);
        assert_eq!("Otros (51)", r.grupos.last().unwrap().etiqueta);
        assert_eq!(51, r.grupos.last().unwrap().filas.len());
        assert!(
            r.avisos
                .iter()
                .any(|a| a.codigo == CodigoDeAviso::GruposRecortados)
        );
    }

    #[test]
    fn todos_los_calculos() {
        let calc = |p: &str, f: FuncionCalculo| {
            agrupada(por("nada", PorGrupo::Valor), vec![(p, f)]).calculos[&id(p)].clone()
        };
        use FuncionCalculo as F;
        assert_eq!("4", calc("tit", F::Contar).texto);
        assert_eq!("1", calc("txt", F::ContarValores).texto);
        assert_eq!("3", calc("txt", F::ContarVacias).texto);
        assert_eq!("75,0\u{a0}%", calc("txt", F::PctVacias).texto);
        assert_eq!("25,0\u{a0}%", calc("txt", F::PctNoVacias).texto);
        assert_eq!("2", calc("mul", F::Distintos).texto);
        assert_eq!("8,5", calc("num", F::Suma).texto);
        assert_eq!("2,83", calc("num", F::Media).texto);
        assert_eq!("2,5", calc("num", F::Mediana).texto);
        assert_eq!("-4,0", calc("num", F::Min).texto);
        assert_eq!("10,0", calc("num", F::Max).texto);
        assert_eq!("14,0", calc("num", F::Rango).texto);
        assert_eq!("2", calc("cas", F::Marcadas).texto);
        assert_eq!("50,0\u{a0}%", calc("cas", F::PctMarcadas).texto);
        assert_eq!("33,3\u{a0}%", calc("est", F::PctGrupoHecho).texto);
        assert_eq!("2 nov 2026", calc("fec", F::MasTemprana).texto);
        assert_eq!("20 dic 2026", calc("fec", F::MasTardia).texto);
        assert_eq!("2 nov – 20 dic", calc("fec", F::Rango).texto);
        assert_eq!("2 nov 2026", calc("fec", F::Min).texto);
        assert_eq!("20 dic 2026", calc("fec", F::Max).texto);
        assert_eq!(Dato::Vacio, calc("arc", F::TamanoTotal).dato);
        assert_eq!(Dato::Vacio, calc("txt", F::Suma).dato);
        let v = Vista {
            calculos: [(id("num"), F::Mediana), (id("tit"), F::Ninguno)].into(),
            ..vista_todo()
        };
        let dos = InstantaneaFilas::de(b1(), filas().into_iter().take(2).collect(), 0);
        let par = motor().ejecutar(&consulta(&base(), v, None, None), &dos, &ctx());
        assert_eq!("6,3", par.calculos[&id("num")].texto);
        assert_eq!(Dato::Num(dec("6.25")), par.calculos[&id("num")].dato);
        assert!(!par.calculos.contains_key(&id("tit")));
    }

    #[test]
    fn orden_por_cada_tipo_con_vacios_al_final_y_orden_manual() {
        let orden = |p: &str, asc: bool| {
            let v = Vista {
                ordenes: vec![CriterioOrden {
                    ruta: RutaProp::de(id(p)),
                    asc,
                }],
                ..vista_todo()
            };
            motor()
                .ejecutar(&consulta(&base(), v, None, None), &datos(), &ctx())
                .filas()
                .iter()
                .map(|i| i.as_str().trim_start_matches('f').to_string())
                .collect::<Vec<_>>()
        };
        assert_eq!(vec!["1", "2", "3", "4"], orden("tit", true));
        assert_eq!(vec!["3", "1", "2", "4"], orden("num", true));
        assert_eq!(vec!["1", "2", "3", "4"], orden("sel", true));
        assert_eq!(vec!["1", "3", "2", "4"], orden("est", true));
        assert_eq!(vec!["1", "2", "3", "4"], orden("mul", true));
        assert_eq!(vec!["3", "2", "1", "4"], orden("fec", true));
        assert_eq!(vec!["4", "1", "2", "3"], orden("fec", false));
        assert_eq!(vec!["2", "1", "3", "4"], orden("per", true));
        assert_eq!(vec!["1", "4", "2", "3"], orden("cas", false));
        assert_eq!(vec!["4", "3", "2", "1"], orden("ida", false));
        assert_eq!(vec!["1", "2", "3", "4"], orden("arc", true));
        assert_eq!(vec!["1", "2", "3", "4"], orden("rel", true));
        assert_eq!(vec!["2", "1", "3", "4"], orden("for", false));
        let manual = Vista {
            manual: [
                (IdFila::new("f3"), Orden::new("a")),
                (IdFila::new("f1"), Orden::new("b")),
            ]
            .into(),
            ..vista_todo()
        };
        let r = motor().ejecutar(&consulta(&base(), manual, None, None), &datos(), &ctx());
        assert_eq!(
            vec!["f3", "f1", "f2", "f4"],
            r.filas().iter().map(|i| i.0.clone()).collect::<Vec<_>>()
        );
    }

    #[test]
    fn filtro_demasiado_hondo_o_largo_avisa() {
        let mut f = c("cas", Operador::Marcada, None);
        for _ in 0..4 {
            f = grupo(true, vec![f]);
        }
        assert!(
            q(Some(f), None)
                .avisos
                .iter()
                .any(|a| a.codigo == CodigoDeAviso::FiltroDemasiadoProfundo)
        );
        let largo = grupo(
            false,
            (1..=51)
                .map(|_| c("cas", Operador::Marcada, None))
                .collect(),
        );
        assert!(
            q(Some(largo.clone()), None)
                .avisos
                .iter()
                .any(|a| a.codigo == CodigoDeAviso::DemasiadasCondiciones)
        );
        assert_eq!(2, q(Some(largo), None).coinciden);
        assert_eq!(1, Filtro::profundidad(Some(&grupo(true, vec![]))));
    }

    #[test]
    fn todas_las_fechas_relativas() {
        let hoy = dia(2026, 12, 31);
        let i = |r, k| intervalo_relativo(r, k, hoy, 1);
        use RelativaFecha as R;
        assert_eq!((hoy, hoy), i(R::Hoy, 0));
        assert_eq!((dia(2026, 12, 30), dia(2026, 12, 30)), i(R::Ayer, 0));
        assert_eq!((dia(2027, 1, 1), dia(2027, 1, 1)), i(R::Manana, 0));
        assert_eq!((dia(2026, 12, 28), dia(2027, 1, 3)), i(R::EstaSemana, 0));
        assert_eq!(
            (dia(2026, 12, 21), dia(2026, 12, 27)),
            i(R::SemanaPasada, 0)
        );
        assert_eq!((dia(2027, 1, 4), dia(2027, 1, 10)), i(R::SemanaQueViene, 0));
        assert_eq!((dia(2026, 12, 1), dia(2026, 12, 31)), i(R::EsteMes, 0));
        assert_eq!((dia(2026, 11, 1), dia(2026, 11, 30)), i(R::MesPasado, 0));
        assert_eq!((dia(2027, 1, 1), dia(2027, 1, 31)), i(R::MesQueViene, 0));
        assert_eq!((dia(2026, 1, 1), dia(2026, 12, 31)), i(R::EsteAnio, 0));
        assert_eq!((hoy, dia(2027, 1, 6)), i(R::ProximosNDias, 7));
        assert_eq!((dia(2026, 12, 25), hoy), i(R::UltimosNDias, 7));
        assert_eq!(
            (dia(2026, 12, 28), dia(2027, 1, 10)),
            i(R::ProximasNSemanas, 2)
        );
        assert_eq!(
            (dia(2026, 12, 21), dia(2027, 1, 3)),
            i(R::UltimasNSemanas, 2)
        );
        assert_eq!((hoy, hoy), i(R::ProximosNDias, 0));
        // Semana que empieza en domingo (Ajustes).
        assert_eq!(
            (dia(2026, 12, 27), dia(2027, 1, 2)),
            intervalo_relativo(R::EstaSemana, 0, hoy, 7)
        );
        assert_eq!(53, semana_iso(dia(2027, 1, 1)));
        assert_eq!(30, dias(dia(2026, 12, 1), hoy));
    }

    #[test]
    fn instantanea_simple() {
        let a = InstantaneaFilas::de(b1(), filas(), 3);
        let mut primera = filas()[0].clone();
        primera.valores.clear();
        let b = a.con(&[primera], &[IdFila::new("f4")].into());
        assert_eq!(4, a.tamano());
        assert_eq!(3, b.tamano());
        assert_eq!(4, b.version);
        assert_eq!(-1, b.indice(&IdFila::new("f4")));
        assert_eq!(0, b.indice(&IdFila::new("f1")));
        assert!(b.fila(&IdFila::new("f1")).unwrap().valores.is_empty());
        assert_eq!(a, InstantaneaFilas::de(b1(), filas(), 3));
        assert_eq!(0, InstantaneaFilas::vacia(b1()).tamano());
        assert_eq!(
            Dato::Vacio,
            SinFormulas.evaluar("x", &[], &filas()[0], &ctx())
        );
        let r = ResultadoConsulta {
            total: 2,
            coinciden: 2,
            grupos: vec![GrupoResultado {
                clave: String::new(),
                etiqueta: String::new(),
                filas: vec![IdFila::new("f1")],
                subgrupos: vec![GrupoResultado {
                    clave: "s".into(),
                    etiqueta: String::new(),
                    filas: vec![IdFila::new("f2"), IdFila::new("f1")],
                    subgrupos: Vec::new(),
                    calculos: BTreeMap::new(),
                }],
                calculos: BTreeMap::new(),
            }],
            calculos: BTreeMap::new(),
            avisos: Vec::new(),
        };
        assert_eq!(vec![IdFila::new("f1"), IdFila::new("f2")], r.filas());
    }
}
