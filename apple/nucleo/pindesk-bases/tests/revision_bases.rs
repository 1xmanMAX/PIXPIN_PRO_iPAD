//! Lo que encontro la revision de las bases (0.25.30): lotes grandes,
//! formulas muy hondas, rollups que se miran a si mismos, «(antes)» que se
//! pisaba y un deshacer que falla.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use pindesk_bases::consultas::MotorDeConsultasColumnar;
use pindesk_bases::decimal::Decimal;
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formateador::Formateador;
use pindesk_bases::formulas::{Ahora, Contexto, MotorDeFormulas};
use pindesk_bases::interfaz::{EstadoDeBase, RepoCompartido};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::{Dato, Operacion};

fn p(id: &str) -> IdProp {
    IdProp::new(id)
}

fn prop(id: &str, nombre: &str, t: TipoProp, c: ConfigProp) -> Propiedad {
    Propiedad::nueva(p(id), nombre, t, c, Orden::new(format!("z{id}")))
}

fn ahora() -> Ahora {
    Ahora {
        fecha: Dia::nuevo(2026, 12, 23).unwrap(),
        hora: Hora::hm(9, 0),
        zona: "UTC".into(),
    }
}

fn base(id: &str, mut props: Vec<Propiedad>) -> Base {
    let mut b = Muestras::registro_de_planos(Some(IdBase::new(id)));
    let titulo = prop("tit", "Título", TipoProp::Titulo, ConfigProp::Ninguna);
    props.insert(0, titulo);
    b.propiedades = props;
    b.vistas.truncate(1);
    let v = &mut b.vistas[0];
    v.agrupar = None;
    v.calculos.clear();
    v.ordenes.clear();
    b
}

fn fila(b: &str, id: &str, i: i64, valores: Vec<(&str, Valor)>) -> Fila {
    let v = valores.into_iter().map(|(k, v)| (p(k), v)).collect();
    let meta = MetaFila::simple(i, 0, None, None, "c");
    Fila::nueva(IdFila::new(id), IdBase::new(b), v, Vec::new(), meta)
}

fn abrir(sembrar: Vec<(Base, Vec<Fila>)>) -> (EstadoDeBase, Arc<MotorDeFormulas>, RepoCompartido) {
    let mut r = RepositorioDeBasesFalso::new(Default::default(), "PC", Box::new(|| 1), 1);
    let id = sembrar[0].0.id.clone();
    for (b, f) in sembrar {
        r.sembrar(b, f);
    }
    let repo: RepoCompartido = Rc::new(RefCell::new(r));
    let motor = Arc::new(MotorDeFormulas::default());
    let consultas =
        MotorDeConsultasColumnar::new(Formateador::default()).con_formulas(motor.clone());
    let mut e = EstadoDeBase::new(id, repo.clone(), Box::new(ahora))
        .con_motor(Box::new(consultas))
        .con_azar(3);
    e.recargar();
    (e, motor, repo)
}

fn texto_de(e: &EstadoDeBase, f: &str, x: &str) -> Option<String> {
    match e.filas().fila(&IdFila::new(f))?.valores.get(&p(x))? {
        Valor::Texto(t) => Some(t.clone()),
        otro => panic!("{otro:?}"),
    }
}

fn con_n_filas(n: usize) -> EstadoDeBase {
    let texto = prop("txt", "Cantidad", TipoProp::Texto, ConfigProp::texto());
    let filas = (0..n)
        .map(|i| {
            let v = vec![
                ("tit", Valor::Texto(format!("Fila {i}"))),
                ("txt", Valor::Texto(format!("{}", i % 97))),
            ];
            fila("b", &format!("f{i:06}"), i as i64, v)
        })
        .collect();
    abrir(vec![(base("b", vec![texto]), filas)]).0
}

/// Crear un ID, convertir una columna y deshacerlo, en milisegundos.
fn medir(n: usize) -> [u128; 4] {
    let mut e = con_n_filas(n);
    let mut cuanto = |f: &mut dyn FnMut(&mut EstadoDeBase) -> bool| {
        let t = Instant::now();
        assert!(f(&mut e));
        t.elapsed().as_millis()
    };
    let ide = prop("ide", "Código", TipoProp::Id, ConfigProp::id("", 3));
    let mut num = prop(
        "txt",
        "Cantidad",
        TipoProp::Numero,
        ConfigProp::numero(FormatoNumero::Decimal),
    );
    num.orden = Orden::new("ztxt");
    let igual = |n: &str| n.to_string();
    let r = [
        cuanto(&mut |e| e.guardar_propiedad(&ide, &igual)),
        cuanto(&mut |e| e.deshacer()),
        cuanto(&mut |e| e.guardar_propiedad(&num, &igual)),
        cuanto(&mut |e| e.deshacer()),
    ];
    assert_eq!(Some("5".into()), texto_de(&e, "f000005", "txt"));
    r
}

/// A: un lote no copia la base con cada valor.
#[test]
fn a_un_lote_grande_no_copia_la_base_entera_con_cada_valor() {
    let r = medir(5_000);
    println!("5.000 filas: {r:?} ms");
    assert!(r.iter().all(|ms| *ms < 8_000), "{r:?}");
}

#[test]
#[ignore = "medida: ejecutar con --release --ignored"]
fn a_medida_de_lotes_de_5000_y_20000() {
    for n in [5_000, 20_000] {
        let [id, sin_id, convertir, volver] = medir(n);
        println!("{n}: ID {id} ms, deshacer {sin_id}, convertir {convertir}, deshacer {volver}");
    }
}

fn en_un_hilo<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    // Sin optimizar, cada funcion gasta varias veces mas. La ventana de
    // Windows tiene 1 MB: optimizado ha de sobrar con la mitad.
    let pila = if cfg!(debug_assertions) {
        2 << 20
    } else {
        512 << 10
    };
    let h = std::thread::Builder::new().stack_size(pila).spawn(f);
    h.unwrap().join().unwrap()
}

/// Compila, evalua, da texto y suelta; el codigo del error o «ok».
fn probar(fuente: String) -> String {
    let m = MotorDeFormulas::default();
    let esquema = [prop(
        "n",
        "N",
        TipoProp::Numero,
        ConfigProp::numero(FormatoNumero::Decimal),
    )];
    let nada = |_: &IdBase| None;
    let f = m.compilar(&fuente, &esquema, &nada);
    let cx = Contexto::new(ahora(), Arc::new(|_| None), Arc::new(|_| None));
    let fila = fila(
        "b",
        "f",
        1,
        vec![("n", Valor::Numero(Decimal::de_entero(1)))],
    );
    let v = m.evaluar(&f, &fila, &cx);
    let _ = v.texto.len() + format!("{:?}", v.dato).len();
    match v.dato {
        Dato::Error(e) => e.codigo,
        _ => "ok".into(),
    }
}

/// B: lo muy hondo da E-PROFUNDA, no un desbordamiento.
#[test]
fn b_las_formulas_muy_hondas_dan_un_error_y_no_desbordan() {
    for (que, fuente) in [
        ("!", format!("{}verdadero", "!".repeat(1_980))),
        ("no", format!("{}falso", "no ".repeat(650))),
        ("-", format!("{}1", "-".repeat(1_990))),
        ("^", format!("1{}", "^1".repeat(990))),
        ("^-", format!("1{}", "^-1".repeat(660))),
        ("+", format!("1{}", "+1".repeat(990))),
        ("(", format!("{}1", "(".repeat(1_990))),
        ("-(", format!("{}1", "-(".repeat(990))),
    ] {
        assert_eq!("E-PROFUNDA", en_un_hilo(move || probar(fuente)), "{que}");
    }
    // Lo que Android acepta (hasta 200 nodos) sigue valiendo.
    for (que, fuente) in [
        ("!", format!("{}verdadero", "!".repeat(199))),
        ("-", format!("{}[N]", "-".repeat(199))),
        ("^", format!("1{}", "^1".repeat(99))),
        ("+", format!("[N]{}", "+[N]".repeat(99))),
        ("y", format!("verdadero{}", " y verdadero".repeat(99))),
        ("&", format!("\"a\"{}", "&\"a\"".repeat(99))),
        (
            "si",
            format!("{}1{}", "si(verdadero;".repeat(12), ";0)".repeat(12)),
        ),
    ] {
        assert_eq!("ok", en_un_hilo(move || probar(fuente)), "{que}");
    }
}

fn relacion(a: &str) -> ConfigProp {
    ConfigProp::relacion(IdBase::new(a), true, true, None)
}

fn resumen(rel: &str, prop: Option<&str>, f: FuncionResumen, filtro: Option<&str>) -> ConfigProp {
    ConfigProp::Resumen {
        relacion: p(rel),
        propiedad: prop.map(p),
        funcion: f,
        filtro: filtro.map(|x| Filtro::Grupo {
            todas: true,
            hijos: vec![Filtro::Condicion {
                ruta: RutaProp::de(p(x)),
                op: Operador::MayorIgual,
                valor: Some(Operando::Lit(Valor::Numero(Decimal::CERO))),
            }],
        }),
    }
}

fn a_filas(l: &[&str]) -> Valor {
    Valor::Relacion(l.iter().map(|x| IdFila::new(*x)).collect())
}

/// C: un rollup cuyo filtro mira una columna que depende de el.
#[test]
fn c_un_rollup_que_se_filtra_por_si_mismo_da_un_error_a_la_vista() {
    en_un_hilo(|| {
        let suya = |b: &str, i: usize, con: &[&str]| {
            fila(b, &format!("{b}{i}"), i as i64, vec![("rel", a_filas(con))])
        };
        let a = base(
            "a",
            vec![
                prop("rel", "Suyas", TipoProp::Relacion, relacion("b")),
                prop(
                    "cta",
                    "Cuenta",
                    TipoProp::Resumen,
                    resumen("rel", None, FuncionResumen::Contar, Some("dep")),
                ),
                prop(
                    "sin",
                    "Sin filtro",
                    TipoProp::Resumen,
                    resumen("rel", None, FuncionResumen::Contar, None),
                ),
            ],
        );
        let b = base(
            "b",
            vec![
                prop("rel", "Vuelta", TipoProp::Relacion, relacion("a")),
                prop(
                    "dep",
                    "Depende",
                    TipoProp::Resumen,
                    resumen("rel", Some("cta"), FuncionResumen::Suma, None),
                ),
            ],
        );
        let todas_b = ["b0", "b1", "b2"];
        let fa = (0..3).map(|i| suya("a", i, &todas_b)).collect();
        let fb = (0..3).map(|i| suya("b", i, &["a0", "a1", "a2"])).collect();
        let (e, motor, _) = abrir(vec![(a, fa), (b, fb)]);
        let v = e.valores(motor, 0).unwrap();
        for i in 0..3 {
            let f = e.filas().fila(&IdFila::new(format!("a{i}"))).unwrap();
            let de = |x: &str| v.calculado(f, e.base().unwrap().propiedad(&p(x)).unwrap());
            assert!(
                matches!(de("cta"), Dato::Error(ref x) if x.codigo == "E-CICLO"),
                "{:?}",
                de("cta")
            );
            assert_eq!(Dato::Num(Decimal::de_entero(3)), de("sin"));
        }
    });
}

/// Un arbol de tareas que se resume por niveles con filtro no es un ciclo: se
/// calcula; y uno sin fin practico da un error, sin colgarse ni desbordar.
#[test]
fn c_un_arbol_por_niveles_se_calcula_y_uno_larguisimo_da_un_error() {
    en_un_hilo(|| {
        let arbol = |largo: usize| {
            let b = base(
                "t",
                vec![
                    prop("sub", "Subtareas", TipoProp::Relacion, relacion("t")),
                    prop(
                        "con",
                        "Con algo",
                        TipoProp::Resumen,
                        resumen("sub", None, FuncionResumen::Contar, Some("con")),
                    ),
                ],
            );
            let filas = (0..largo)
                .map(|i| {
                    // Dos caminos en cada nivel: sin recordar, seria 2^n.
                    let h = [format!("t{}", i + 1), format!("t{}", i + 2)];
                    let h: Vec<&str> = h.iter().map(String::as_str).collect();
                    fila("t", &format!("t{i}"), i as i64, vec![("sub", a_filas(&h))])
                })
                .collect();
            let (e, motor, _) = abrir(vec![(b, filas)]);
            let v = e.valores(motor, 0).unwrap();
            let f = e.filas().fila(&IdFila::new("t0")).unwrap();
            let t = Instant::now();
            let d = v.calculado(f, e.base().unwrap().propiedad(&p("con")).unwrap());
            assert!(t.elapsed().as_secs() < 5);
            d
        };
        assert_eq!(Dato::Num(Decimal::de_entero(2)), arbol(8));
        assert!(matches!(arbol(400), Dato::Error(ref x) if x.codigo == "E-PROFUNDA"));
    });
}

/// Una columna que lee a otra, que lee a otra… tampoco desborda.
#[test]
fn c_una_cadena_larga_de_formulas_no_desborda() {
    let cadena = |n: usize| {
        en_un_hilo(move || {
            let mut l = vec![prop(
                "f0",
                "F0",
                TipoProp::Numero,
                ConfigProp::numero(FormatoNumero::Decimal),
            )];
            for i in 1..=n {
                let fuente = format!("[F{}]{}", i - 1, "+1".repeat(20));
                let c = ConfigProp::Formula { fuente };
                l.push(prop(
                    &format!("f{i}"),
                    &format!("F{i}"),
                    TipoProp::Formula,
                    c,
                ));
            }
            let una = fila("b", "x", 1, vec![("f0", Valor::Numero(Decimal::CERO))]);
            let (e, motor, _) = abrir(vec![(base("b", l), vec![una])]);
            let v = e.valores(motor, 0).unwrap();
            let f = e.filas().fila(&IdFila::new("x")).unwrap();
            v.calculado(
                f,
                e.base().unwrap().propiedad(&p(&format!("f{n}"))).unwrap(),
            )
        })
    };
    assert_eq!(Dato::Num(Decimal::de_entero(160)), cadena(8));
    assert!(matches!(cadena(400), Dato::Error(_)));
}

fn a_tipo(e: &EstadoDeBase, tipo: TipoProp, config: ConfigProp) -> Propiedad {
    let mut x = e.base().unwrap().propiedad(&p("txt")).unwrap().clone();
    x.tipo = tipo;
    x.config = config;
    x
}

fn ocultas(e: &EstadoDeBase) -> Vec<Propiedad> {
    let b = e.base().unwrap();
    b.vivas()
        .into_iter()
        .filter(|x| x.oculta)
        .cloned()
        .collect()
}

/// D: convertir dos veces no pisa lo guardado la primera.
#[test]
fn d_convertir_otra_vez_no_pisa_lo_guardado_en_antes() {
    let texto = prop("txt", "Dato", TipoProp::Texto, ConfigProp::texto());
    let f = |i: i64, v: &str| fila("b", &format!("f{i}"), i, vec![("txt", Valor::texto(v))]);
    let (mut e, _, _) = abrir(vec![(base("b", vec![texto]), vec![f(1, "uno"), f(2, "7")])]);
    let antes = |n: &str| format!("(antes) {n}");
    let numero = || ConfigProp::numero(FormatoNumero::Decimal);
    let x = a_tipo(&e, TipoProp::Numero, numero());
    assert!(e.guardar_propiedad(&x, &antes));
    let x = a_tipo(&e, TipoProp::Texto, ConfigProp::texto());
    assert!(e.guardar_propiedad(&x, &antes));
    assert_eq!(1, ocultas(&e).len());
    e.poner_valor(
        &IdFila::new("f1"),
        &p("txt"),
        Some(Valor::texto("otra cosa")),
    );
    let x = a_tipo(&e, TipoProp::Numero, numero());
    assert!(e.guardar_propiedad(&x, &antes));
    let l = ocultas(&e);
    let guardado: BTreeSet<Option<String>> = l
        .iter()
        .map(|x| texto_de(&e, "f1", x.id.as_str()))
        .collect();
    assert_eq!(
        BTreeSet::from([Some("uno".into()), Some("otra cosa".into())]),
        guardado
    );
    assert_ne!(l[0].nombre, l[1].nombre, "se distinguen");
    // Si no pisa nada, se reutiliza la que hay.
    let x = a_tipo(&e, TipoProp::Texto, ConfigProp::texto());
    assert!(e.guardar_propiedad(&x, &antes));
    e.poner_valor(&IdFila::new("f2"), &p("txt"), Some(Valor::texto("dos")));
    let x = a_tipo(&e, TipoProp::Numero, numero());
    assert!(e.guardar_propiedad(&x, &antes));
    assert_eq!(2, ocultas(&e).len());
}

/// D: a Lugar, lo que cambia al entenderlo se guarda en «(antes)».
#[test]
fn d_al_pasar_a_lugar_el_texto_que_cambia_se_guarda() {
    let texto = prop("txt", "Sitio", TipoProp::Texto, ConfigProp::texto());
    let f = |i: i64, v: &str| fila("b", &format!("f{i}"), i, vec![("txt", Valor::texto(v))]);
    let enlace = "Nave https://maps.apple.com/?ll=40.1,-3.2&z=17";
    let filas = vec![
        f(1, "Nave Azul"),
        f(2, enlace),
        f(3, "Calle Olmo 3\nPortal B"),
        f(4, "Nave (40.100000, -3.200000)"),
    ];
    let (mut e, _, _) = abrir(vec![(base("b", vec![texto]), filas)]);
    let c = e
        .previsualizar_conversion(&p("txt"), TipoProp::Lugar, &ConfigProp::Ninguna)
        .unwrap();
    assert_eq!((4, 0), (c.convertidos(), c.sin_convertir()));
    let con_antes = c.resultados.iter().filter(|(_, r)| r.antes.is_some());
    assert_eq!(2, con_antes.count());
    let x = a_tipo(&e, TipoProp::Lugar, ConfigProp::Ninguna);
    assert!(e.guardar_propiedad(&x, &|n| format!("(antes) {n}")));
    let o = ocultas(&e)[0].id.clone();
    assert_eq!(
        Some("Nave (40.100000, -3.200000)".into()),
        texto_de(&e, "f2", "txt")
    );
    assert_eq!(Some(enlace.into()), texto_de(&e, "f2", o.as_str()));
    assert_eq!(
        Some("Calle Olmo 3\nPortal B".into()),
        texto_de(&e, "f3", o.as_str())
    );
    assert_eq!(None, texto_de(&e, "f1", o.as_str()));
    assert_eq!(None, texto_de(&e, "f4", o.as_str()));
}

/// E: un deshacer que falla se puede volver a intentar.
#[test]
fn e_un_deshacer_que_falla_no_pierde_el_paso() {
    let texto = prop("txt", "Dato", TipoProp::Texto, ConfigProp::texto());
    let filas = vec![fila("b", "f1", 1, vec![("txt", Valor::texto("uno"))])];
    let (mut e, _, repo) = abrir(vec![(base("b", vec![texto]), filas)]);
    let f = IdFila::new("f1");
    assert!(e.poner_valor(&f, &p("txt"), Some(Valor::texto("dos"))));
    // Otro aparato manda la fila a la papelera.
    let filas: BTreeSet<IdFila> = [f.clone()].into();
    let b = IdBase::new("b");
    let tirar = Operacion::BorrarFilas {
        base: b.clone(),
        filas: filas.clone(),
    };
    repo.borrow_mut().aplicar(&tirar).unwrap();
    e.recargar();
    assert!(!e.deshacer() && e.error().is_some());
    assert!(e.puede_deshacer(), "el paso sigue ahi");
    let volver = Operacion::RestaurarFilas { base: b, filas };
    repo.borrow_mut().aplicar(&volver).unwrap();
    e.recargar();
    assert!(e.deshacer());
    assert_eq!(Some("uno".into()), texto_de(&e, "f1", "txt"));
    // Y al rehacer, igual.
    repo.borrow_mut().aplicar(&tirar).unwrap();
    e.recargar();
    assert!(!e.rehacer() && e.puede_rehacer());
}

/// Dos rollups iguales salvo en el filtro, dentro de la misma formula: cada
/// uno con su numero (el segundo tomaba el del primero).
#[test]
fn g_dos_rollups_que_solo_cambian_en_el_filtro_no_se_confunden() {
    let a = base(
        "a",
        vec![
            prop("rel", "Suyas", TipoProp::Relacion, relacion("b")),
            prop(
                "con",
                "Con",
                TipoProp::Resumen,
                resumen("rel", None, FuncionResumen::Contar, Some("n")),
            ),
            prop(
                "sin",
                "Sin",
                TipoProp::Resumen,
                resumen("rel", None, FuncionResumen::Contar, None),
            ),
            prop(
                "f",
                "Junto",
                TipoProp::Formula,
                ConfigProp::Formula {
                    fuente: "[Sin] * 10 + [Con]".into(),
                },
            ),
        ],
    );
    let b = base(
        "b",
        vec![prop("n", "N", TipoProp::Numero, ConfigProp::Ninguna)],
    );
    let n = |i: i64| vec![("n", Valor::Numero(Decimal::de_entero(i)))];
    let fa = vec![fila(
        "a",
        "a0",
        0,
        vec![("rel", a_filas(&["b0", "b1", "b2"]))],
    )];
    let fb = vec![
        fila("b", "b0", 0, n(5)),
        fila("b", "b1", 1, n(-5)),
        fila("b", "b2", 2, n(-7)),
    ];
    let (e, motor, _) = abrir(vec![(a, fa), (b, fb)]);
    let v = e.valores(motor, 0).unwrap();
    let f = e.filas().fila(&IdFila::new("a0")).unwrap();
    let junto = v.calculado(f, e.base().unwrap().propiedad(&p("f")).unwrap());
    assert_eq!(Dato::Num(Decimal::de_entero(31)), junto);
}
