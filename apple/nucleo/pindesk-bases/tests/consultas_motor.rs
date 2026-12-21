//! `MotorDeConsultasColumnarTest.kt` (Android b3de3505): el motor de PT3 sobre
//! una coleccion de planos (datos inventados). Mismos casos.

mod sinteticas;

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use pindesk_bases::consultas::normal;
use pindesk_bases::consultas::semantica::tipo_por_extension;
use pindesk_bases::consultas::ventanas::{self, Elemento};
use pindesk_bases::consultas::*;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::formulas::{Ahora, Contexto};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::InstantaneaFilas;
use pindesk_bases::servicios::{Aviso, CodigoDeAviso, Dato, ErrorDeFormula};

fn id(s: &str) -> IdProp {
    IdProp::new(s)
}

fn b_id() -> IdBase {
    IdBase::new("planos01")
}

fn obras_id() -> IdBase {
    IdBase::new("obras001")
}

const TIT: &str = "tit";
const EST: &str = "est";
const DIS: &str = "dis";
const ETI: &str = "eti";
const HOJ: &str = "hoj";
const ENT: &str = "ent";
const REV: &str = "rev";
const RES: &str = "res";
const OBR: &str = "obr";
const ARC: &str = "arc";
const FRM: &str = "frm";
const RSM: &str = "rsm";
const BOR: &str = "bor";
const OTIT: &str = "otit";

fn op(i: &str, n: &str, o: &str, g: Option<GrupoEstado>, borrada: Option<i64>) -> Opcion {
    Opcion {
        borrada,
        ..Opcion::nueva(i, n, Color::Gris, o, g)
    }
}

fn prop(i: &str, nombre: &str, t: TipoProp, c: ConfigProp, o: &str) -> Propiedad {
    Propiedad::nueva(id(i), nombre, t, c, Orden::new(o))
}

fn base() -> Base {
    use GrupoEstado::*;
    let ops = |l: Vec<Opcion>| ConfigProp::Opciones(Opciones::de(l));
    sinteticas::base(
        b_id(),
        "Planos",
        "chat-planos",
        vec![
            prop(TIT, "Título", TipoProp::Titulo, ConfigProp::Ninguna, "A"),
            prop(
                EST,
                "Estado",
                TipoProp::Estado,
                ops(vec![
                    op("bor", "Borrador", "B", Some(PorHacer), None),
                    op("rev", "En revisión", "C", Some(EnCurso), None),
                    op("emi", "Emitido", "D", Some(Hecho), None),
                    op("anu", "Anulado", "E", Some(Hecho), None),
                    op("vie", "Viejo", "F", Some(EnCurso), Some(9)),
                ]),
                "B",
            ),
            prop(
                DIS,
                "Disciplina",
                TipoProp::Seleccion,
                ops(vec![
                    op("arq", "Arquitectura", "B", None, None),
                    op("est", "Estructura", "C", None, None),
                    op("ins", "Instalaciones", "D", None, None),
                ]),
                "C",
            ),
            prop(
                ETI,
                "Etiquetas",
                TipoProp::Multi,
                ops(vec![
                    op("urg", "Urgente", "B", None, None),
                    op("cli", "Cliente", "C", None, None),
                    op("obs", "Obsoleta", "D", None, Some(3)),
                ]),
                "D",
            ),
            prop(
                HOJ,
                "Hojas",
                TipoProp::Numero,
                ConfigProp::numero(FormatoNumero::Entero),
                "E",
            ),
            prop(
                ENT,
                "Entrega",
                TipoProp::Fecha,
                ConfigProp::fecha(true, true),
                "F",
            ),
            prop(REV, "Revisada", TipoProp::Casilla, ConfigProp::Ninguna, "G"),
            prop(
                RES,
                "Responsable",
                TipoProp::Persona,
                ConfigProp::Persona { varias: true },
                "H",
            ),
            prop(
                OBR,
                "Obra",
                TipoProp::Relacion,
                ConfigProp::relacion(obras_id(), true, true, None),
                "I",
            ),
            prop(
                ARC,
                "Archivos",
                TipoProp::Archivos,
                ConfigProp::archivos(),
                "J",
            ),
            prop(
                FRM,
                "Coste",
                TipoProp::Formula,
                ConfigProp::Formula {
                    fuente: "[Hojas] * 10".into(),
                },
                "K",
            ),
            prop(
                RSM,
                "Presupuesto de la obra",
                TipoProp::Resumen,
                ConfigProp::Resumen {
                    relacion: id(OBR),
                    propiedad: Some(id("onum")),
                    funcion: FuncionResumen::Suma,
                    filtro: None,
                },
                "L",
            ),
            Propiedad {
                borrada: Some(5),
                ..prop(
                    BOR,
                    "Borrada",
                    TipoProp::Numero,
                    ConfigProp::numero(FormatoNumero::Entero),
                    "M",
                )
            },
        ],
        Vec::new(),
    )
}

fn obras() -> Base {
    sinteticas::base(
        obras_id(),
        "Obras",
        "chat-obras",
        vec![prop(
            OTIT,
            "Obra",
            TipoProp::Titulo,
            ConfigProp::Ninguna,
            "A",
        )],
        Vec::new(),
    )
}

fn filas_obras() -> InstantaneaFilas {
    let f = |i: &str, t: &str, m: i64| {
        Fila::nueva(
            IdFila::new(i),
            obras_id(),
            [(id(OTIT), Valor::texto(t))].into(),
            Vec::new(),
            MetaFila::simple(m, m, None, None, "chat-obras"),
        )
    };
    InstantaneaFilas::de(
        obras_id(),
        vec![f("o1", "Zaragoza, nave", 1), f("o2", "Ávila, colegio", 2)],
        0,
    )
}

fn lucia() -> RefPersona {
    RefPersona::nueva("nom:Lucía R.", "Lucía R.")
}
fn marcos() -> RefPersona {
    RefPersona::nueva("nom:Marcos T.", "Marcos T.")
}
fn yo() -> RefPersona {
    RefPersona::nueva("ap:YO01", "Yo")
}

/// Una fila de planos (como `fila(...)` en Kotlin, con los argumentos por
/// nombre en un `Default`).
#[derive(Default)]
struct F {
    est: Option<&'static str>,
    dis: Option<&'static str>,
    eti: &'static [&'static str],
    hojas: Option<i64>,
    dia: Option<u32>,
    rev: bool,
    res: Vec<RefPersona>,
    obra: &'static [&'static str],
    arc: Vec<RefArchivo>,
    cuerpo: Option<&'static str>,
}

thread_local! {
    static MARCA: Cell<i64> = const { Cell::new(1_765_000_000_000) };
}

fn fila(i: &str, tit: Option<&str>, f: F) -> Fila {
    let mut v = BTreeMap::new();
    if let Some(t) = tit {
        v.insert(id(TIT), Valor::texto(t));
    }
    if let Some(e) = f.est {
        v.insert(id(EST), Valor::Opcion(IdOpcion::new(e)));
    }
    if let Some(d) = f.dis {
        v.insert(id(DIS), Valor::Opcion(IdOpcion::new(d)));
    }
    if !f.eti.is_empty() {
        v.insert(id(ETI), Valor::opciones(f.eti.iter().copied()));
    }
    if let Some(h) = f.hojas {
        v.insert(id(HOJ), Valor::Numero(Decimal::de_entero(h)));
    }
    if let Some(d) = f.dia {
        v.insert(
            id(ENT),
            Valor::fecha(Instante::dia(Dia::nuevo(2026, 12, d).unwrap())),
        );
    }
    if f.rev {
        v.insert(id(REV), Valor::Casilla(true));
    }
    if !f.res.is_empty() {
        v.insert(id(RES), Valor::Personas(f.res));
    }
    if !f.obra.is_empty() {
        v.insert(
            id(OBR),
            Valor::Relacion(f.obra.iter().map(|x| IdFila::new(*x)).collect()),
        );
    }
    if !f.arc.is_empty() {
        v.insert(id(ARC), Valor::Archivos(f.arc));
    }
    let marca = MARCA.with(|m| {
        m.set(m.get() + 60_000);
        m.get()
    });
    let bloques = f
        .cuerpo
        .map(|c| {
            vec![Bloque {
                id: IdBloque::new(format!("b{i}")),
                orden: Orden::new("V"),
                sangria: 0,
                clase: ClaseBloque::Texto {
                    estilo: EstiloTexto::Parrafo,
                    md: c.into(),
                    hecha: None,
                },
                resto: None,
            }]
        })
        .unwrap_or_default();
    let mut meta = MetaFila::simple(
        marca,
        marca,
        Some("ap:YO01"),
        Some("ap:YO01"),
        "chat-planos",
    );
    meta.aparato_creador = "AP01".into();
    Fila::nueva(IdFila::new(i), b_id(), v, bloques, meta)
}

fn filas() -> Vec<Fila> {
    vec![
        fila(
            "p01",
            Some("E-101 Cimentación"),
            F {
                est: Some("emi"),
                dis: Some("est"),
                eti: &["cli"],
                hojas: Some(3),
                dia: Some(2),
                rev: true,
                res: vec![lucia()],
                obra: &["o1"],
                arc: vec![RefArchivo::Enlace("https://ej.com/e101.dwg".into())],
                cuerpo: Some("Zapatas corridas de hormigón"),
            },
        ),
        fila(
            "p02",
            Some("E-102 Forjado de planta primera"),
            F {
                est: Some("rev"),
                dis: Some("est"),
                eti: &["urg"],
                hojas: Some(2),
                dia: Some(8),
                res: vec![lucia(), marcos()],
                obra: &["o1", "o2"],
                ..F::default()
            },
        ),
        fila(
            "p03",
            Some("A-201 Planta baja"),
            F {
                est: Some("emi"),
                dis: Some("arq"),
                hojas: Some(1),
                dia: Some(1),
                rev: true,
                res: vec![marcos()],
                obra: &["o2"],
                ..F::default()
            },
        ),
        fila(
            "p04",
            Some("A-202 Alzados"),
            F {
                est: Some("bor"),
                dis: Some("arq"),
                eti: &["cli", "urg"],
                dia: Some(15),
                ..F::default()
            },
        ),
        fila(
            "p05",
            Some("I-301 Saneamiento"),
            F {
                est: Some("rev"),
                dis: Some("ins"),
                hojas: Some(4),
                res: vec![yo()],
                ..F::default()
            },
        ),
        fila(
            "p06",
            Some("I-302 Electricidad"),
            F {
                est: Some("anu"),
                dis: Some("ins"),
                eti: &["obs"],
                hojas: Some(2),
                dia: Some(20),
                res: vec![yo()],
                obra: &["oX"],
                ..F::default()
            },
        ),
        fila(
            "p07",
            Some("A-10 Detalles"),
            F {
                est: Some("vie"),
                hojas: Some(10),
                dia: Some(9),
                ..F::default()
            },
        ),
        fila(
            "p08",
            None,
            F {
                dis: Some("arq"),
                hojas: Some(3),
                dia: Some(9),
                ..F::default()
            },
        ),
    ]
}

fn ahora() -> Ahora {
    Ahora::leer("2026-12-09T10:00:00+01:00[Europe/Madrid]").unwrap()
}

fn ctx_con(esta_fila: Option<&str>, ahora: Ahora, semana: u32) -> Contexto {
    let fo = Arc::new(filas_obras());
    let ob = Arc::new(obras());
    let mut c = Contexto::new(
        ahora,
        Arc::new(move |b| (b == &obras_id()).then(|| fo.clone())),
        Arc::new(move |b| (b == &obras_id()).then(|| ob.clone())),
    );
    c.yo = ["ap:YO01".to_string()].into();
    c.esta_fila = esta_fila.map(IdFila::new);
    c.semana_empieza = semana;
    c
}

fn ctx() -> Contexto {
    ctx_con(None, ahora(), 1)
}

/// Doble del evaluador de formulas: da `por_fila`. Cuenta las
/// evaluaciones y guarda las fuentes.
struct EvaluadorFijo {
    por_fila: Box<dyn Fn(&Fila) -> Dato + Send + Sync>,
    evaluaciones: AtomicUsize,
    fuentes: Mutex<Vec<String>>,
}

impl EvaluadorFijo {
    fn new(f: impl Fn(&Fila) -> Dato + Send + Sync + 'static) -> Arc<EvaluadorFijo> {
        Arc::new(EvaluadorFijo {
            por_fila: Box::new(f),
            evaluaciones: AtomicUsize::new(0),
            fuentes: Mutex::new(Vec::new()),
        })
    }

    fn evaluaciones(&self) -> usize {
        self.evaluaciones.load(Ordering::SeqCst)
    }
}

impl EvaluadorDeFormulas for EvaluadorFijo {
    fn evaluar(&self, fuente: &str, _: &[Propiedad], fila: &Fila, _: &Contexto) -> Dato {
        self.evaluaciones.fetch_add(1, Ordering::SeqCst);
        self.fuentes.lock().unwrap().push(fuente.to_string());
        (self.por_fila)(fila)
    }
}

fn error() -> Dato {
    Dato::Error(ErrorDeFormula {
        codigo: "E-DIV0".into(),
        mensaje: String::new(),
        desde: 0,
        hasta: 0,
    })
}

#[derive(Default)]
struct V {
    filtro: Option<Filtro>,
    ordenes: Vec<CriterioOrden>,
    agrupar: Option<Agrupacion>,
    sub: Option<Agrupacion>,
    calculos: BTreeMap<IdProp, FuncionCalculo>,
    manual: BTreeMap<IdFila, Orden>,
    tablero: Option<OpcionesVista>,
}

fn vista(v: V) -> Vista {
    let mut x = sinteticas::vista(v.filtro, v.ordenes, v.agrupar, v.sub, v.calculos);
    x.id = IdVista::new("v1");
    x.nombre = "Vista".into();
    x.manual = v.manual;
    if let Some(o) = v.tablero {
        x.tipo = TipoVista::Tablero;
        x.opciones = o;
    }
    x
}

fn filtrada(f: Filtro) -> Vista {
    vista(V {
        filtro: Some(f),
        ..V::default()
    })
}

fn ordenada(ordenes: Vec<CriterioOrden>) -> Vista {
    vista(V {
        ordenes,
        ..V::default()
    })
}

fn agrupada(a: Agrupacion) -> Vista {
    vista(V {
        agrupar: Some(a),
        ..V::default()
    })
}

struct Q<'a> {
    busqueda: Option<&'a str>,
    extra: Option<Filtro>,
    c: Option<Contexto>,
    d: Option<&'a InstantaneaFilas>,
    m: Option<&'a MotorDeConsultasColumnar>,
}

const Q0: Q<'static> = Q {
    busqueda: None,
    extra: None,
    c: None,
    d: None,
    m: None,
};

fn datos() -> InstantaneaFilas {
    InstantaneaFilas::de(b_id(), filas(), 0)
}

fn qq(v: Vista, q: Q<'_>) -> ResultadoConsulta {
    let d0;
    let d = match q.d {
        Some(d) => d,
        None => {
            d0 = datos();
            &d0
        }
    };
    let m0 = MotorDeConsultasColumnar::default();
    let m = q.m.unwrap_or(&m0);
    let c = Consulta {
        base: base(),
        vista: v,
        filtro_extra: q.extra,
        busqueda: q.busqueda.map(str::to_string),
    };
    m.ejecutar(&c, d, &q.c.unwrap_or_else(ctx))
}

fn q(v: Vista) -> ResultadoConsulta {
    qq(v, Q0)
}

fn busca(s: &str) -> Vec<String> {
    ids(&qq(
        vista(V::default()),
        Q {
            busqueda: Some(s),
            ..Q0
        },
    )
    .filas())
}

fn y(c: Vec<Filtro>) -> Filtro {
    Filtro::Grupo {
        todas: true,
        hijos: c,
    }
}

fn o(c: Vec<Filtro>) -> Filtro {
    Filtro::Grupo {
        todas: false,
        hijos: c,
    }
}

fn cond(p: &str, op: Operador, v: Option<Operando>) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp::de(id(p)),
        op,
        valor: v,
    }
}

fn cond_a(p: &str, op: Operador, v: Option<Operando>, a: &str) -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp {
            prop: id(p),
            atraves: Some(id(a)),
        },
        op,
        valor: v,
    }
}

fn lit_op(s: &str) -> Option<Operando> {
    Some(Operando::Lit(Valor::Opcion(IdOpcion::new(s))))
}

fn lista_op(s: &str) -> Option<Operando> {
    Some(Operando::Lista(vec![Valor::Opcion(IdOpcion::new(s))]))
}

fn lit_n(n: i64) -> Option<Operando> {
    Some(Operando::Lit(Valor::Numero(Decimal::de_entero(n))))
}

fn criterio(p: &str, asc: bool) -> CriterioOrden {
    CriterioOrden {
        ruta: RutaProp::de(id(p)),
        asc,
    }
}

fn agr(p: &str) -> Agrupacion {
    Agrupacion::de(RutaProp::de(id(p)))
}

fn ids(l: &[IdFila]) -> Vec<String> {
    l.iter().map(|i| i.as_str().to_string()).collect()
}

fn claves(r: &ResultadoConsulta) -> Vec<String> {
    r.grupos.iter().map(|g| g.clave.clone()).collect()
}

fn aviso(codigo: CodigoDeAviso, prop: Option<&str>, n: i32) -> Aviso {
    Aviso {
        codigo,
        prop: prop.map(id),
        filas: BTreeSet::new(),
        n,
    }
}

// ───────────── Filtros, grupos Y/O y casos limite ─────────────

#[test]
fn grupos_y_y_o_hasta_tres_niveles_y_el_filtro_extra_de_una_vista_enlazada() {
    use Operador::*;
    let f = o(vec![
        y(vec![cond(DIS, Es, lit_op("est")), cond(REV, Marcada, None)]),
        y(vec![
            cond(ETI, Contiene, lista_op("urg")),
            o(vec![cond(HOJ, Vacio, None), cond(HOJ, Mayor, lit_n(1))]),
        ]),
    ]);
    assert_eq!(
        vec!["p01", "p02", "p04"],
        ids(&q(filtrada(f.clone())).filas())
    );
    // Y(filtro de la vista, filtro extra), §6.3
    let extra = cond(
        RES,
        Contiene,
        Some(Operando::Lit(Valor::Personas(vec![lucia()]))),
    );
    assert_eq!(
        vec!["p01", "p02"],
        ids(&qq(
            filtrada(f),
            Q {
                extra: Some(extra),
                ..Q0
            }
        )
        .filas())
    );
    assert_eq!(8, q(filtrada(y(Vec::new()))).coinciden); // grupo vacio = verdadero
    let hondo = y(vec![y(vec![y(vec![y(vec![cond(REV, Marcada, None)])])])]);
    let r = q(filtrada(hondo));
    assert_eq!(vec!["p01", "p03"], ids(&r.filas()));
    assert!(
        r.avisos
            .contains(&aviso(CodigoDeAviso::FiltroDemasiadoProfundo, None, 0))
    );
    let muchas = y((0..51).map(|_| cond(HOJ, Menor, lit_n(100))).collect());
    assert!(
        q(filtrada(muchas))
            .avisos
            .iter()
            .any(|a| a.codigo == CodigoDeAviso::DemasiadasCondiciones)
    );
}

#[test]
fn propiedad_borrada_en_filtro_orden_grupo_y_calculo_se_ignora_y_avisa() {
    let r = q(vista(V {
        filtro: Some(y(vec![
            cond(BOR, Operador::Mayor, lit_n(1)),
            cond(REV, Operador::Marcada, None),
        ])),
        ordenes: vec![criterio(BOR, false)],
        agrupar: Some(agr(BOR)),
        calculos: [(id(BOR), FuncionCalculo::Suma)].into(),
        ..V::default()
    }));
    assert_eq!(vec!["p01", "p03"], ids(&r.filas()));
    assert_eq!(
        vec![aviso(CodigoDeAviso::FiltroSinPropiedad, Some(BOR), 0)],
        r.avisos
    );
    assert_eq!(1, r.grupos.len());
    assert_eq!(GrupoResultado::SIN_GRUPO, r.grupos[0].clave);
    assert!(r.calculos.is_empty());
    // Una propiedad que no existe en el esquema, igual.
    assert_eq!(
        8,
        q(filtrada(y(vec![cond("nada", Operador::Vacio, None)]))).coinciden
    );
}

#[test]
fn opcion_borrada_cuenta_como_vacia_y_no_es_incluye_las_filas_sin_estado() {
    use Operador::*;
    assert_eq!(
        vec!["p07", "p08"],
        ids(&q(filtrada(y(vec![cond(EST, Vacio, None)]))).filas())
    );
    assert_eq!(
        vec!["p01", "p02", "p03", "p04", "p05", "p07", "p08"],
        ids(&q(filtrada(y(vec![cond(EST, NoEs, lit_op("anu"))]))).filas())
    );
    // p06 solo tiene «Obsoleta» (borrada): su MULTI esta vacia.
    assert!(
        ids(&q(filtrada(y(vec![cond(ETI, Vacio, None)]))).filas()).contains(&"p06".to_string())
    );
    assert_eq!(
        6,
        q(filtrada(y(vec![cond(ETI, NoContiene, lista_op("cli"))]))).coinciden
    );
}

#[test]
fn relacion_con_esta_fila_filas_sin_resolver_y_condiciones_a_traves_de_la_relacion() {
    use Operador::*;
    assert_eq!(
        vec!["p02", "p03"],
        ids(&qq(
            filtrada(y(vec![cond(OBR, Contiene, Some(Operando::EstaFila))])),
            Q {
                c: Some(ctx_con(Some("o2"), ahora(), 1)),
                ..Q0
            }
        )
        .filas())
    );
    // p06 apunta a una obra que no existe: cuenta como vacia.
    assert!(
        ids(&q(filtrada(y(vec![cond(OBR, Vacio, None)]))).filas()).contains(&"p06".to_string())
    );
    let por_titulo = q(filtrada(y(vec![cond_a(
        OTIT,
        Contiene,
        Some(Operando::Texto("avila".into())),
        OBR,
    )])));
    assert_eq!(vec!["p02", "p03"], ids(&por_titulo.filas()));
}

// ───────────── Busqueda (§6.4) ─────────────

#[test]
fn busqueda_sin_tildes_por_el_principio_de_palabra_con_una_errata_y_en_todos_los_campos() {
    let nada: Vec<String> = Vec::new();
    assert_eq!(vec!["p01"], busca("cimentacion"));
    assert_eq!(vec!["p01"], busca("CIMENTACIÓN e-101"));
    assert_eq!(vec!["p01"], busca("cimentasion")); // una errata (>= 5 letras)
    assert_eq!(vec!["p01"], busca("cimetnacion")); // letras bailadas
    assert_eq!(nada, busca("cimentasiom")); // dos erratas: no
    assert_eq!(vec!["p02", "p03"], busca("plamta")); // «plamta» → «planta»
    assert_eq!(nada, busca("baha")); // 4 letras: sin erratas
    assert_eq!(vec!["p03"], busca("baj plan")); // las dos, en cualquier orden y por el principio
    assert_eq!(nada, busca("lant")); // no a mitad de palabra
    assert_eq!(vec!["p05", "p06"], busca("instalaciones")); // nombre de la opcion
    assert_eq!(vec!["p02", "p03"], busca("marcos")); // persona
    assert_eq!(vec!["p02", "p03"], busca("colegio")); // titulo de la fila relacionada
    assert_eq!(vec!["p01"], busca("zapatas hormigon")); // cuerpo
    assert_eq!(
        vec!["p02"],
        ids(&qq(
            filtrada(y(vec![cond(REV, Operador::NoMarcada, None)])),
            Q {
                busqueda: Some("planta"),
                ..Q0
            }
        )
        .filas())
    ); // Y con el filtro
    assert_eq!(
        8,
        qq(
            vista(V::default()),
            Q {
                busqueda: Some(" a "),
                ..Q0
            }
        )
        .coinciden
    ); // palabras de 1 letra no cuentan
}

#[test]
fn resaltado_y_fragmento() {
    let t = "E-101 Cimentación";
    let r = normal::coincidencias(t, Some("cimentación"));
    assert_eq!(1, r.len());
    assert_eq!("Cimentación", &t[r[0].clone()]);
    let t2 = "A-201 Planta baja";
    let r2 = normal::coincidencias(t2, Some("plant"));
    assert_eq!(
        vec!["Plant"],
        r2.iter().map(|x| &t2[x.clone()]).collect::<Vec<_>>()
    );
    assert_eq!(
        Some("…de hormigón armado…".to_string()),
        normal::fragmento(
            "Zapatas corridas de hormigón armado en todo el perímetro",
            Some("hormigon"),
            20
        )
    );
    assert_eq!(
        None,
        normal::fragmento("nada que ver", Some("hormigon"), 20)
    );
}

// ───────────── Orden (§6.5) ─────────────

#[test]
fn orden_multiple_con_vacios_al_final_en_los_dos_sentidos_y_orden_natural() {
    let asc = q(ordenada(vec![criterio(HOJ, true)]));
    assert_eq!(
        vec!["p03", "p02", "p06", "p01", "p08", "p05", "p07", "p04"],
        ids(&asc.filas())
    ); // empates por creacion
    let desc = q(ordenada(vec![criterio(HOJ, false)]));
    assert_eq!(
        vec!["p07", "p05", "p01", "p08", "p02", "p06", "p03", "p04"],
        ids(&desc.filas())
    );
    let tit = q(ordenada(vec![criterio(TIT, true)]));
    assert_eq!(
        vec!["p07", "p03", "p04", "p01", "p02", "p05", "p06", "p08"],
        ids(&tit.filas())
    ); // natural; sin titulo al final
    let dos = q(ordenada(vec![criterio(DIS, true), criterio(ENT, false)]));
    assert_eq!(
        vec!["p04", "p08", "p03", "p02", "p01", "p06", "p05", "p07"],
        ids(&dos.filas())
    );
    let estado = q(ordenada(vec![criterio(EST, true)]));
    assert_eq!(
        vec!["p04", "p02", "p05", "p01", "p03", "p06", "p07", "p08"],
        ids(&estado.filas())
    ); // por grupo y opcion; borrada = vacia
    let relacion = q(ordenada(vec![criterio(OBR, true)]));
    assert_eq!(
        vec!["p03", "p01", "p02"],
        ids(&relacion.filas())[..3].to_vec()
    ); // «Avila» < «Zaragoza»
    let casilla = q(ordenada(vec![criterio(REV, false)]));
    assert_eq!(vec!["p01", "p03"], ids(&casilla.filas())[..2].to_vec()); // marcadas primero en descendente
}

#[test]
fn sin_criterios_manda_el_orden_manual_y_luego_la_creacion_y_con_criterios_el_manual_desempata() {
    let manual: BTreeMap<IdFila, Orden> = [
        (IdFila::new("p05"), Orden::new("B")),
        (IdFila::new("p02"), Orden::new("C")),
    ]
    .into();
    assert_eq!(
        vec!["p05", "p02", "p01", "p03", "p04", "p06", "p07", "p08"],
        ids(&q(vista(V {
            manual,
            ..V::default()
        }))
        .filas())
    );
    let r = q(vista(V {
        ordenes: vec![criterio(HOJ, true)],
        manual: [
            (IdFila::new("p06"), Orden::new("B")),
            (IdFila::new("p02"), Orden::new("C")),
        ]
        .into(),
        ..V::default()
    }));
    assert_eq!(vec!["p03", "p06", "p02"], ids(&r.filas())[..3].to_vec());
}

#[test]
fn el_resultado_es_el_mismo_al_barajar_la_entrada() {
    let sint = sinteticas::filas(800, 3, false);
    let b = sinteticas::esquema();
    let c = sinteticas::contexto();
    let m = MotorDeConsultasColumnar::default();
    let cr = |p: &str, asc: bool| CriterioOrden {
        ruta: RutaProp::de(id(p)),
        asc,
    };
    let vistas = [
        sinteticas::vista(None, vec![cr("se2", true)], None, None, BTreeMap::new()), // muchos empates
        sinteticas::vista(
            None,
            vec![cr("ca1", false), cr("pe1", true)],
            None,
            None,
            BTreeMap::new(),
        ),
        sinteticas::vista(
            None,
            Vec::new(),
            Some(agr("mu1")),
            Some(agr("se2")),
            [(id("nu1"), FuncionCalculo::Media)].into(),
        ),
        sinteticas::vista_todo(),
    ];
    let consulta = |v: &Vista| Consulta {
        base: b.clone(),
        vista: v.clone(),
        filtro_extra: None,
        busqueda: Some("planta".into()),
    };
    let d0 = InstantaneaFilas::de(b.id.clone(), sint.clone(), 0);
    let esperado: Vec<ResultadoConsulta> = vistas
        .iter()
        .map(|v| m.ejecutar(&consulta(v), &d0, &c))
        .collect();
    for k in 0..5 {
        let mut barajadas = sint.clone();
        sinteticas::Rng::new(k).barajar(&mut barajadas);
        let d = InstantaneaFilas::de(b.id.clone(), barajadas, 0);
        for (i, v) in vistas.iter().enumerate() {
            assert_eq!(esperado[i], m.ejecutar(&consulta(v), &d, &c));
        }
    }
}

// ───────────── Grupos (§6.6) ─────────────

#[test]
fn multi_reparte_la_fila_en_varios_grupos_y_los_calculos_del_total_la_cuentan_una_vez() {
    let r = q(vista(V {
        agrupar: Some(agr(ETI)),
        calculos: [
            (id(HOJ), FuncionCalculo::Suma),
            (id(TIT), FuncionCalculo::Contar),
        ]
        .into(),
        ..V::default()
    }));
    assert_eq!(vec!["urg", "cli", GrupoResultado::CLAVE_VACIO], claves(&r)); // la borrada no sale
    assert_eq!(vec!["p02", "p04"], ids(&r.grupos[0].filas));
    assert_eq!(vec!["p01", "p04"], ids(&r.grupos[1].filas));
    assert_eq!(
        vec!["p03", "p05", "p06", "p07", "p08"],
        ids(&r.grupos[2].filas)
    );
    assert_eq!("Vacío", r.grupos[2].etiqueta);
    assert_eq!("2", r.grupos[0].calculos[&id(TIT)].texto);
    assert_eq!("2", r.grupos[1].calculos[&id(TIT)].texto);
    assert_eq!("8", r.calculos[&id(TIT)].texto); // el total: una vez cada fila
    assert_eq!(Dato::Num(Decimal::de_entero(25)), r.calculos[&id(HOJ)].dato);
    assert_eq!(
        vec![aviso(CodigoDeAviso::FilasEnVariosGrupos, Some(ETI), 1)],
        r.avisos
    );
    assert_eq!(8, r.filas().len()); // sin repetir
}

#[test]
fn grupos_de_opciones_vacios_ocultar_vacios_orden_manual_y_estado_por_grupo() {
    let arq = || Some(y(vec![cond(DIS, Operador::Es, lit_op("arq"))]));
    let todos = q(vista(V {
        filtro: arq(),
        agrupar: Some(agr(EST)),
        ..V::default()
    }));
    assert_eq!(
        vec!["bor", "rev", "emi", "anu", GrupoResultado::CLAVE_VACIO],
        claves(&todos)
    );
    assert_eq!(
        vec![1, 0, 1, 0, 1],
        todos
            .grupos
            .iter()
            .map(|g| g.filas.len())
            .collect::<Vec<_>>()
    );
    let ocultos = q(vista(V {
        filtro: arq(),
        agrupar: Some(Agrupacion {
            ocultar_vacios: true,
            ..agr(EST)
        }),
        ..V::default()
    }));
    assert_eq!(
        vec!["bor", "emi", GrupoResultado::CLAVE_VACIO],
        claves(&ocultos)
    );
    let manual = q(agrupada(Agrupacion {
        orden_manual: vec!["ins".into(), "arq".into()],
        ..agr(DIS)
    }));
    assert_eq!(
        vec!["ins", "arq", "est", GrupoResultado::CLAVE_VACIO],
        claves(&manual)
    );
    let por_grupo = q(vista(V {
        agrupar: Some(Agrupacion {
            por: PorGrupo::GrupoEstado,
            ..agr(EST)
        }),
        calculos: [(id(EST), FuncionCalculo::PctGrupoHecho)].into(),
        ..V::default()
    }));
    assert_eq!(
        vec![
            "POR_HACER",
            "EN_CURSO",
            "HECHO",
            GrupoResultado::CLAVE_VACIO
        ],
        claves(&por_grupo)
    );
    assert_eq!(
        vec!["Por hacer", "En curso", "Hecho", "Vacío"],
        por_grupo
            .grupos
            .iter()
            .map(|g| g.etiqueta.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![1, 2, 3, 2],
        por_grupo
            .grupos
            .iter()
            .map(|g| g.filas.len())
            .collect::<Vec<_>>()
    );
    // 3 hechas de 6 con estado
    assert_eq!(
        Dato::Num(Decimal::leer("50.0").unwrap()),
        por_grupo.calculos[&id(EST)].dato
    );
}

#[test]
fn subagrupacion_grupos_por_fecha_y_por_rango_relacion_por_titulo_y_personas_en_varios_grupos() {
    let r = q(vista(V {
        agrupar: Some(agr(DIS)),
        sub: Some(agr(REV)),
        ..V::default()
    }));
    let arq = r.grupos.iter().find(|g| g.clave == "arq").unwrap();
    assert_eq!(
        vec!["si", "no"],
        arq.subgrupos
            .iter()
            .map(|g| g.clave.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        vec![vec!["p03"], vec!["p04", "p08"]],
        arq.subgrupos
            .iter()
            .map(|g| ids(&g.filas))
            .collect::<Vec<_>>()
    );
    let semanas = q(agrupada(Agrupacion {
        por: PorGrupo::Semana,
        ..agr(ENT)
    }));
    assert_eq!(
        vec![
            "2026-11-30",
            "2026-12-07",
            "2026-12-14",
            GrupoResultado::CLAVE_VACIO
        ],
        claves(&semanas)
    );
    assert_eq!("Semana del 7 dic", semanas.grupos[1].etiqueta);
    let rango = q(agrupada(Agrupacion {
        por: PorGrupo::Rango,
        paso: Some(Decimal::de_entero(3)),
        ..agr(HOJ)
    }));
    assert_eq!(
        vec!["0", "3", "9", GrupoResultado::CLAVE_VACIO],
        claves(&rango)
    );
    let obra = q(agrupada(agr(OBR)));
    assert_eq!(
        vec!["Ávila, colegio", "Zaragoza, nave", "Vacío"],
        obra.grupos
            .iter()
            .map(|g| g.etiqueta.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(vec!["o2", "o1", GrupoResultado::CLAVE_VACIO], claves(&obra));
    let personas = q(agrupada(agr(RES)));
    assert_eq!(
        vec!["Lucía R.", "Marcos T.", "Yo", "Vacío"],
        personas
            .grupos
            .iter()
            .map(|g| g.etiqueta.as_str())
            .collect::<Vec<_>>()
    );
    assert_eq!(vec!["p02", "p03"], ids(&personas.grupos[1].filas));
}

#[test]
fn tablero_sin_agrupacion_agrupa_por_sus_columnas() {
    let r = q(vista(V {
        tablero: Some(OpcionesVista::Tablero {
            columnas_por: RutaProp::de(id(DIS)),
            carriles: Some(RutaProp::de(id(REV))),
            portada: None,
            tamano: Tamano::M,
        }),
        ..V::default()
    }));
    assert_eq!(
        vec!["arq", "est", "ins", GrupoResultado::CLAVE_VACIO],
        claves(&r)
    );
    assert_eq!(
        vec!["si", "no"],
        r.grupos[0]
            .subgrupos
            .iter()
            .map(|g| g.clave.as_str())
            .collect::<Vec<_>>()
    );
}

#[test]
fn mas_de_200_grupos_se_reunen_en_otros() {
    let muchas: Vec<Fila> = (0..260)
        .map(|i| {
            fila(
                &format!("m{i:03}"),
                Some(&format!("Plano {i}")),
                F {
                    hojas: Some(i),
                    ..F::default()
                },
            )
        })
        .collect();
    let d = InstantaneaFilas::de(b_id(), muchas, 0);
    let r = qq(agrupada(agr(HOJ)), Q { d: Some(&d), ..Q0 });
    assert_eq!(200, r.grupos.len());
    let ultimo = r.grupos.last().unwrap();
    assert_eq!(GrupoResultado::CLAVE_OTROS, ultimo.clave);
    assert_eq!("Otros (61)", ultimo.etiqueta);
    assert_eq!(61, ultimo.filas.len());
    assert!(
        r.avisos
            .iter()
            .any(|a| a.codigo == CodigoDeAviso::GruposRecortados && a.n == 61)
    );
}

// ───────────── Calculos (§6.7) ─────────────

#[test]
fn calculos_al_pie_sobre_las_filas_que_cumplen_el_filtro() {
    use FuncionCalculo::*;
    let calc: BTreeMap<IdProp, FuncionCalculo> = [
        (id(HOJ), Media),
        (id(TIT), PctNoVacias),
        (id(REV), PctMarcadas),
        (id(ENT), Rango),
        (id(RES), Distintos),
        (id(ETI), ContarValores),
    ]
    .into();
    let r = q(vista(V {
        calculos: calc,
        ..V::default()
    }));
    assert_eq!("3,6", r.calculos[&id(HOJ)].texto); // 25 / 7 = 3,57 → decimales del formato (0) + 1
    assert_eq!("87,5\u{a0}%", r.calculos[&id(TIT)].texto);
    assert_eq!("25,0\u{a0}%", r.calculos[&id(REV)].texto);
    assert_eq!("1 dic – 20 dic", r.calculos[&id(ENT)].texto);
    assert_eq!(Dato::Num(Decimal::de_entero(3)), r.calculos[&id(RES)].dato);
    assert_eq!(Dato::Num(Decimal::de_entero(3)), r.calculos[&id(ETI)].dato); // la de «Obsoleta» sola no cuenta
    let filtrado = q(vista(V {
        filtro: Some(y(vec![cond(DIS, Operador::Es, lit_op("ins"))])),
        calculos: [(id(HOJ), Mediana)].into(),
        ..V::default()
    }));
    assert_eq!(
        Dato::Num(Decimal::de_entero(3)),
        filtrado.calculos[&id(HOJ)].dato
    );
}

#[test]
fn tamano_total_con_los_bytes_que_da_quien_conoce_los_mensajes() {
    let m = MotorDeConsultasColumnar::default().con_bytes(|r| match r {
        RefArchivo::Enlace(_) => Some(1_572_864),
        _ => None,
    });
    let v = || {
        vista(V {
            calculos: [(id(ARC), FuncionCalculo::TamanoTotal)].into(),
            ..V::default()
        })
    };
    let r = qq(v(), Q { m: Some(&m), ..Q0 });
    assert_eq!(
        Dato::Num(Decimal::de_entero(1_572_864)),
        r.calculos[&id(ARC)].dato
    );
    assert_eq!("1,5\u{a0}MB", r.calculos[&id(ARC)].texto);
    assert_eq!(Dato::Vacio, q(v()).calculos[&id(ARC)].dato);
}

// ───────────── Formulas y resumenes por la interfaz de PT4 ─────────────

fn hojas(f: &Fila) -> Option<Decimal> {
    match f.valores.get(&id(HOJ)) {
        Some(Valor::Numero(n)) => Some(*n),
        _ => None,
    }
}

fn con(ev: &Arc<EvaluadorFijo>) -> MotorDeConsultasColumnar {
    MotorDeConsultasColumnar::default().con_formulas(ev.clone())
}

#[test]
fn formulas_y_resumenes_solo_se_evaluan_si_hacen_falta_y_una_vez_por_fila() {
    let ev = EvaluadorFijo::new(|f| match hojas(f) {
        Some(n) => Dato::Num(n.multiplicar(&Decimal::de_entero(10)).unwrap()),
        None => error(),
    });
    let m = con(&ev);
    qq(ordenada(vec![criterio(HOJ, true)]), Q { m: Some(&m), ..Q0 });
    assert_eq!(0, ev.evaluaciones());
    let r = qq(
        vista(V {
            filtro: Some(y(vec![cond(FRM, Operador::Mayor, lit_n(15))])),
            ordenes: vec![criterio(FRM, false)],
            agrupar: Some(Agrupacion {
                por: PorGrupo::Rango,
                paso: Some(Decimal::de_entero(50)),
                ..agr(FRM)
            }),
            calculos: [(id(FRM), FuncionCalculo::Suma)].into(),
            ..V::default()
        }),
        Q { m: Some(&m), ..Q0 },
    );
    assert_eq!(8, ev.evaluaciones()); // una por fila aunque se use en el filtro, el orden, el grupo y el calculo
    assert_eq!(
        vec!["p05", "p01", "p08", "p02", "p06", "p07"],
        ids(&r.filas())
    ); // por grupos de 50
    assert_eq!(
        Dato::Num(Decimal::de_entero(240)),
        r.calculos[&id(FRM)].dato
    );
    // El error cuenta como vacio: cumple VACIO.
    let ev2 = EvaluadorFijo::new(|f| {
        if f.id.as_str() == "p04" {
            error()
        } else {
            Dato::Num(Decimal::UNO)
        }
    });
    let m2 = con(&ev2);
    let vacias = qq(
        filtrada(y(vec![cond(FRM, Operador::Vacio, None)])),
        Q { m: Some(&m2), ..Q0 },
    );
    assert_eq!(vec!["p04"], ids(&vacias.filas()));
    let evr = EvaluadorFijo::new(|f| {
        let n = match f.valores.get(&id(OBR)) {
            Some(Valor::Relacion(l)) => l.len(),
            _ => 0,
        };
        Dato::Num(Decimal::de_entero(n as i64))
    });
    let mr = con(&evr);
    let resumen = qq(
        filtrada(y(vec![cond(RSM, Operador::MayorIgual, lit_n(2))])),
        Q { m: Some(&mr), ..Q0 },
    );
    assert_eq!(vec!["p02"], ids(&resumen.filas()));
    let fuentes: BTreeSet<String> = evr.fuentes.lock().unwrap().iter().cloned().collect();
    assert_eq!(BTreeSet::from(["id_prop(\"rsm\")".to_string()]), fuentes); // el resumen, por la interfaz de PT4
}

#[test]
fn filtrar_filas_para_los_resumenes_con_filtro_de_pt4() {
    let f = cond(
        EST,
        Operador::GrupoEs,
        Some(Operando::Grupo(GrupoEstado::Hecho)),
    );
    let fs = filas();
    let al_reves: Vec<&Fila> = fs.iter().rev().collect();
    let m = MotorDeConsultasColumnar::default();
    let r = m.filtrar_filas(&f, &base(), al_reves, &ctx());
    assert_eq!(
        vec!["p06", "p03", "p01"],
        r.iter().map(|f| f.id.as_str()).collect::<Vec<_>>()
    ); // en el orden en que llegan
    assert!(m.filtrar_filas(&f, &base(), Vec::new(), &ctx()).is_empty());
}

// ───────────── Fechas (§6.2) con ahora fijo ─────────────

#[test]
fn fechas_relativas_con_la_semana_que_empieza_en_domingo_y_una_fecha_con_hora_de_otra_zona() {
    let esta_semana = || {
        filtrada(y(vec![cond(
            ENT,
            Operador::Relativa,
            Some(Operando::FechaRel(RelativaFecha::EstaSemana, 1)),
        )]))
    };
    let con_domingo = qq(
        esta_semana(),
        Q {
            c: Some(ctx_con(None, ahora(), 7)),
            ..Q0
        },
    );
    assert_eq!(vec!["p02", "p07", "p08"], ids(&con_domingo.filas())); // del domingo 6 al sabado 12
    let con_lunes = q(esta_semana());
    assert_eq!(vec!["p02", "p07", "p08"], ids(&con_lunes.filas())); // del lunes 7 al domingo 13
    let mut ny = fila("ny1", Some("Reunión"), F::default());
    ny.valores.insert(
        id(ENT),
        Valor::fecha(Instante::con_hora(
            Dia::nuevo(2026, 12, 8).unwrap(),
            Hora::hm(20, 0),
            Some("America/New_York"),
        )),
    );
    let d = InstantaneaFilas::de(b_id(), vec![ny], 0);
    let rel = |r: RelativaFecha| {
        filtrada(y(vec![cond(
            ENT,
            Operador::Relativa,
            Some(Operando::FechaRel(r, 1)),
        )]))
    };
    assert_eq!(
        1,
        qq(rel(RelativaFecha::Hoy), Q { d: Some(&d), ..Q0 }).coinciden
    ); // 9-dic 02:00 en Madrid
    assert_eq!(
        0,
        qq(rel(RelativaFecha::Ayer), Q { d: Some(&d), ..Q0 }).coinciden
    );
    let grupos = qq(
        agrupada(Agrupacion {
            por: PorGrupo::Dia,
            ..agr(ENT)
        }),
        Q { d: Some(&d), ..Q0 },
    );
    assert_eq!("2026-12-09", grupos.grupos[0].clave);
    // Cambio de ano: la semana del 28-dic-2026 al 3-ene-2027 es una sola.
    let mut y2 = fila("y2", Some("b"), F::default());
    y2.valores.insert(
        id(ENT),
        Valor::fecha(Instante::dia(Dia::nuevo(2027, 1, 3).unwrap())),
    );
    let fin = vec![
        fila(
            "y1",
            Some("a"),
            F {
                dia: Some(28),
                ..F::default()
            },
        ),
        y2,
    ];
    let df = InstantaneaFilas::de(b_id(), fin, 0);
    let sem = qq(
        agrupada(Agrupacion {
            por: PorGrupo::Semana,
            ..agr(ENT)
        }),
        Q { d: Some(&df), ..Q0 },
    );
    assert_eq!(vec!["2026-12-28"], claves(&sem));
    let anio = qq(
        agrupada(Agrupacion {
            por: PorGrupo::Anio,
            ..agr(ENT)
        }),
        Q { d: Some(&df), ..Q0 },
    );
    assert_eq!(vec!["2026", "2027"], claves(&anio));
}

// ───────────── Ventanas (§6.8) y segundo plano ─────────────

#[test]
fn ventanas_y_lista_plana_con_grupos_plegados() {
    let d = datos();
    let r = q(vista(V {
        agrupar: Some(agr(DIS)),
        ordenes: vec![criterio(TIT, true)],
        ..V::default()
    }));
    let todas = r.filas();
    let w = ventanas::filas(&d, &todas, 2, 3);
    assert_eq!(
        todas[2..5].to_vec(),
        w.iter().map(|f| f.id.clone()).collect::<Vec<_>>()
    );
    assert!(ventanas::filas(&d, &todas, 50, 3).is_empty());
    let plano = ventanas::aplanar(&r, &BTreeSet::from(["est".to_string()]), &BTreeSet::new());
    assert_eq!(
        4,
        plano
            .iter()
            .filter(|e| matches!(e, Elemento::Cabecera { .. }))
            .count()
    );
    assert!(
        !plano
            .iter()
            .any(|e| matches!(e, Elemento::Fila { ruta, .. } if ruta == &vec!["est".to_string()]))
    );
    assert_eq!(
        todas.len() - 2,
        plano
            .iter()
            .filter(|e| matches!(e, Elemento::Fila { .. }))
            .count()
    );
}

#[test]
fn en_segundo_plano_da_lo_mismo_y_se_puede_cancelar() {
    let v = vista(V {
        filtro: Some(y(vec![cond(HOJ, Operador::Mayor, lit_n(1))])),
        ordenes: vec![criterio(TIT, true)],
        ..V::default()
    });
    let motor = Arc::new(MotorDeConsultasColumnar::default());
    let consulta = |v: Vista| Consulta {
        base: base(),
        vista: v,
        filtro_extra: None,
        busqueda: None,
    };
    let tarea = motor.en_segundo_plano(consulta(v.clone()), Arc::new(datos()), ctx());
    assert_eq!(Some(q(v)), tarea.esperar());
    // Una consulta lenta (formula de 1 ms por fila sobre 5.000 filas) se corta al cancelar.
    let lento = EvaluadorFijo::new(|_| {
        std::thread::sleep(Duration::from_millis(1));
        Dato::Num(Decimal::UNO)
    });
    let lenta = Arc::new(con(&lento));
    let muchas: Vec<Fila> = (0..5000)
        .map(|i| {
            fila(
                &format!("l{i:04}"),
                Some(&format!("Plano {i}")),
                F {
                    hojas: Some(i),
                    ..F::default()
                },
            )
        })
        .collect();
    let t = Instant::now();
    let tarea = lenta.en_segundo_plano(
        consulta(filtrada(y(vec![cond(FRM, Operador::NoVacio, None)]))),
        Arc::new(InstantaneaFilas::de(b_id(), muchas, 0)),
        ctx(),
    );
    std::thread::sleep(Duration::from_millis(100));
    tarea.cancelar();
    assert_eq!(None, tarea.esperar());
    assert!(
        t.elapsed() < Duration::from_millis(2500),
        "tardo {:?}",
        t.elapsed()
    );
    assert!(lento.evaluaciones() < 5000);
}

#[test]
fn tipos_de_archivo_por_la_extension() {
    let e = |s: &str| RefArchivo::Enlace(s.into());
    assert_eq!(
        Some("plano".to_string()),
        tipo_por_extension(&e("https://ej.com/a/E-101.DWG"))
    );
    assert_eq!(
        Some("imagen".to_string()),
        tipo_por_extension(&e("https://ej.com/foto.jpeg?x=1#y"))
    );
    assert_eq!(
        Some("otro".to_string()),
        tipo_por_extension(&e("https://ej.com/notas"))
    );
    assert_eq!(None, tipo_por_extension(&RefArchivo::Mensaje("abc".into())));
    let m = MotorDeConsultasColumnar::default().con_tipo_de_archivo(|r| match r {
        RefArchivo::Mensaje(_) => Some("pdf".into()),
        otro => tipo_por_extension(otro),
    });
    let arc = |t: &str| {
        filtrada(y(vec![cond(
            ARC,
            Operador::Contiene,
            Some(Operando::Texto(t.into())),
        )]))
    };
    assert_eq!(0, q(arc("pdf")).coinciden);
    assert_eq!(1, q(arc("plano")).coinciden);
    assert_eq!(0, qq(arc("pdf"), Q { m: Some(&m), ..Q0 }).coinciden);
}
