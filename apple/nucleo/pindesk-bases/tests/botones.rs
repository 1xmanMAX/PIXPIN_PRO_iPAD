//! `EjecutorDeBotonTest.kt` (Android 0.288.1): **lo que hace un boton**, todo
//! o nada y en un solo paso de deshacer aunque escriba en otra base; y lo del
//! PC: el doble clic, las plantillas y la papelera.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pindesk_bases::botones::{self, Motivo};
use pindesk_bases::fecha::{Dia, Hora};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::interfaz::{Accion, EstadoDeBase, Pulsado, RepoCompartido};
use pindesk_bases::modelo::*;
use pindesk_bases::plantillas::fila::ContextoDePlantilla;
use pindesk_bases::plantillas::modo::RepositorioDePlantilla;
use pindesk_bases::repositorio::{Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::{CambioEsquema, Operacion};

fn p(id: &str) -> IdProp {
    IdProp::new(id)
}

fn avisos_id() -> IdBase {
    IdBase::new("Avisos0001")
}

fn permisos(solo_lectura: bool, propietario: &str) -> Permisos {
    Permisos {
        solo_lectura,
        propietario: Some(propietario.into()),
        ..Permisos::default()
    }
}

fn mios() -> Permisos {
    permisos(false, "ap:PRUEBA")
}

struct Montado {
    repo: RepoCompartido,
    id: IdBase,
    estado: EstadoDeBase,
    fila: IdFila,
    ms: Rc<Cell<i64>>,
}

fn montar_con(acciones: Vec<AccionDeBoton>, confirmar: bool, otra: Permisos) -> Montado {
    let (mut repo, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1), 5);
    let mut avisos = Muestras::registro_de_planos(Some(avisos_id()));
    avisos.nombre = "Avisos".into();
    avisos.permisos = otra;
    avisos.vistas.clear();
    avisos.propiedades = vec![
        Propiedad::nueva(
            p("t"),
            "Título",
            TipoProp::Titulo,
            ConfigProp::Ninguna,
            Orden::new("V"),
        ),
        Propiedad::nueva(
            p("r"),
            "Plano",
            TipoProp::Relacion,
            ConfigProp::relacion(id.clone(), true, true, None),
            Orden::new("k"),
        ),
    ];
    repo.sembrar(avisos, Vec::new());
    repo.aplicar(&Operacion::EditarEsquema {
        base: id.clone(),
        cambio: CambioEsquema::PonerPropiedad(Box::new(Propiedad::nueva(
            p("btn"),
            "Cerrar",
            TipoProp::Boton,
            ConfigProp::Boton {
                texto: "Cerrar".into(),
                acciones,
                confirmar,
            },
            Orden::new("zz"),
        ))),
    })
    .unwrap();
    let fila = repo.filas(&id).ids()[0].clone();
    let repo: RepoCompartido = Rc::new(RefCell::new(repo));
    let ms = Rc::new(Cell::new(1_000_000));
    let reloj = ms.clone();
    let mut estado = EstadoDeBase::new(id.clone(), repo.clone(), Box::new(ahora))
        .con_yo(["ap:PRUEBA".to_string()].into())
        .con_azar(5)
        .con_reloj(Box::new(move || reloj.get()));
    estado.recargar();
    Montado {
        repo,
        id,
        estado,
        fila,
        ms,
    }
}

fn montar(acciones: Vec<AccionDeBoton>) -> Montado {
    montar_con(acciones, false, mios())
}

fn ahora() -> Ahora {
    Ahora {
        fecha: Dia::nuevo(2026, 12, 10).unwrap(),
        hora: Hora::hm(9, 0),
        zona: "Europe/Madrid".into(),
    }
}

impl Montado {
    fn valores(&self) -> BTreeMap<IdProp, Valor> {
        let r = self.repo.borrow();
        r.filas(&self.id).fila(&self.fila).unwrap().valores.clone()
    }
    fn avisos(&self) -> Vec<Fila> {
        let r = self.repo.borrow();
        r.filas(&avisos_id()).filas().cloned().collect()
    }
    /// Una pulsacion bastante despues de la anterior.
    fn pulsar(&mut self, confirmado: bool) -> Pulsado {
        self.ms.set(self.ms.get() + 10_000);
        self.estado.pulsar_boton(&self.fila, &p("btn"), confirmado)
    }
    fn esquema(&self, cambio: CambioEsquema) {
        let op = Operacion::EditarEsquema {
            base: self.id.clone(),
            cambio,
        };
        self.repo.borrow_mut().aplicar(&op).unwrap();
    }
}

fn poner(prop: IdProp, v: ValorPlantilla) -> AccionDeBoton {
    AccionDeBoton::Poner { prop, v: Some(v) }
}

fn vaciar(prop: IdProp) -> AccionDeBoton {
    AccionDeBoton::Poner { prop, v: None }
}

fn fijo(v: Valor) -> ValorPlantilla {
    ValorPlantilla::Fijo(v)
}

fn emitido() -> Valor {
    Valor::Opcion(IdOpcion::new("emi"))
}

fn crear(base: Option<IdBase>, valores: Vec<(IdProp, ValorPlantilla)>) -> AccionDeBoton {
    AccionDeBoton::CrearFila {
        base,
        valores: valores.into_iter().collect(),
    }
}

fn cerrar_y_avisar() -> Vec<AccionDeBoton> {
    vec![
        poner(Muestras::estado(), fijo(emitido())),
        poner(Muestras::entrega(), ValorPlantilla::Hoy),
        vaciar(Muestras::hojas()),
        crear(
            Some(avisos_id()),
            vec![
                (p("t"), fijo(Valor::texto("Plano cerrado"))),
                (p("r"), ValorPlantilla::EstaPagina),
            ],
        ),
    ]
}

fn dia_de(v: Option<&Valor>) -> Option<Dia> {
    match v {
        Some(Valor::Fecha { inicio, .. }) => Some(inicio.fecha),
        _ => None,
    }
}

#[test]
fn pone_valores_crea_una_fila_en_otra_base_y_se_deshace_todo_de_una_vez() {
    let mut m = montar(cerrar_y_avisar());
    let antes = m.valores();
    assert_eq!(Pulsado::Hecho(Vec::new()), m.pulsar(false));
    let v = m.valores();
    assert_eq!(Some(&emitido()), v.get(&Muestras::estado()));
    assert_eq!(Some(ahora().fecha), dia_de(v.get(&Muestras::entrega())));
    assert_eq!(None, v.get(&Muestras::hojas()));
    assert_eq!(None, v.get(&p("btn")), "un botón no guarda valor");
    let avisos = m.avisos();
    assert_eq!(1, avisos.len());
    assert_eq!(
        BTreeMap::from([
            (p("t"), Valor::texto("Plano cerrado")),
            (p("r"), Valor::Relacion([m.fila.clone()].into())),
        ]),
        avisos[0].valores
    );
    assert_eq!(Some(Accion::Boton), m.estado.hecho().map(|h| h.accion));
    assert!(m.estado.deshacer());
    assert_eq!(antes, m.valores(), "un solo «Deshacer»");
    assert!(m.avisos().is_empty() && !m.estado.puede_deshacer());
    assert!(m.estado.rehacer());
    assert_eq!(v, m.valores());
    assert_eq!(1, m.avisos().len());
}

/// El doble clic, Intro mantenido y el clic que cae sobre la pregunta.
#[test]
fn una_pulsacion_doble_no_ejecuta_dos_veces() {
    let mut m = montar(vec![crear(Some(avisos_id()), Vec::new())]);
    let btn = p("btn");
    for (espera, filas) in [(0, 1), (120, 1), (400, 1), (499, 1), (500, 2), (90, 2)] {
        m.ms.set(m.ms.get() + espera);
        m.estado.pulsar_boton(&m.fila, &btn, false);
        assert_eq!(filas, m.avisos().len(), "a los {espera} ms");
    }
    // El de otra fila no espera.
    let otra = m.estado.filas().ids()[1].clone();
    m.estado.pulsar_boton(&otra, &btn, false);
    assert_eq!(3, m.avisos().len());
    // Y si pregunta, el segundo clic no la contesta.
    let mut m = montar_con(vec![crear(Some(avisos_id()), Vec::new())], true, mios());
    assert!(matches!(m.pulsar(false), Pulsado::Preguntar { .. }));
    m.ms.set(m.ms.get() + 150);
    assert_eq!(Pulsado::Nada, m.estado.pulsar_boton(&m.fila, &btn, true));
    assert!(m.avisos().is_empty());
    m.pulsar(true);
    assert_eq!(1, m.avisos().len());
}

#[test]
fn si_cita_algo_borrado_avisa_y_no_hace_nada_a_medias() {
    let falla = |motivo, a: AccionDeBoton, otra: Permisos, antes: &dyn Fn(&Montado)| {
        let bien = poner(Muestras::entrega(), ValorPlantilla::Hoy);
        let mut m = montar_con(vec![bien, a], false, otra);
        antes(&m);
        m.estado.recargar();
        let v = m.valores();
        match m.pulsar(false) {
            Pulsado::NoSePuede(n) => assert_eq!(motivo, n.motivo),
            otro => panic!("{motivo:?}: {otro:?}"),
        }
        assert_eq!(v, m.valores(), "{motivo:?} no cambia la fila");
        assert!(m.avisos().is_empty() && m.estado.hecho().is_none());
        assert!(!m.estado.puede_deshacer());
    };
    let nada = |_: &Montado| {};
    falla(
        Motivo::PropiedadBorrada,
        vaciar(Muestras::hojas()),
        mios(),
        &|m| {
            let b = m.repo.borrow().base(&m.id).unwrap();
            let mut x = b.propiedad(&Muestras::hojas()).unwrap().clone();
            x.borrada = Some(5);
            m.esquema(CambioEsquema::PonerPropiedad(Box::new(x)));
        },
    );
    falla(
        Motivo::OpcionBorrada,
        poner(Muestras::estado(), fijo(emitido())),
        mios(),
        &|m| {
            let b = m.repo.borrow().base(&m.id).unwrap();
            let o = b
                .propiedad(&Muestras::estado())
                .unwrap()
                .opciones()
                .unwrap();
            let mut o = o.opcion(&IdOpcion::new("emi")).unwrap().clone();
            o.borrada = Some(5);
            m.esquema(CambioEsquema::PonerOpcion(Muestras::estado(), o));
        },
    );
    let no_esta = Some(IdBase::new("NoEsta0001"));
    falla(
        Motivo::BaseNoDisponible,
        crear(no_esta, Vec::new()),
        mios(),
        &nada,
    );
    falla(
        Motivo::BaseNoDisponible,
        crear(Some(avisos_id()), Vec::new()),
        mios(),
        &|m| {
            let op = Operacion::EditarEsquema {
                base: avisos_id(),
                cambio: CambioEsquema::papelera(Some(9)),
            };
            m.repo.borrow_mut().aplicar(&op).unwrap();
        },
    );
    falla(
        Motivo::SinPermiso,
        crear(Some(avisos_id()), Vec::new()),
        permisos(true, "ap:OTRO"),
        &nada,
    );
    let casos = [
        (
            Motivo::PropiedadDeOtroTipo,
            poner(Muestras::hojas(), fijo(Valor::texto("no es número"))),
        ),
        (Motivo::PropiedadDeOtroTipo, vaciar(Muestras::codigo())),
        (
            Motivo::PropiedadDeOtroTipo,
            crear(None, vec![(Muestras::titulo(), ValorPlantilla::EstaPagina)]),
        ),
        (
            Motivo::ValorNoValido,
            poner(
                Muestras::etiquetas(),
                fijo(Valor::Opciones(BTreeSet::new())),
            ),
        ),
        (
            Motivo::AccionDesconocida,
            AccionDeBoton::Desconocida(Default::default()),
        ),
    ];
    for (motivo, a) in casos {
        falla(motivo, a, mios(), &nada);
    }
    falla(
        Motivo::SinEnlace,
        AccionDeBoton::Abrir(Muestras::enlace()),
        mios(),
        &|m| {
            let op = Operacion::PonerValor {
                base: m.id.clone(),
                fila: m.fila.clone(),
                prop: Muestras::enlace(),
                v: None,
            };
            m.repo.borrow_mut().aplicar(&op).unwrap();
        },
    );
    let mut vacio = montar(Vec::new());
    assert!(matches!(
        vacio.pulsar(false),
        Pulsado::NoSePuede(botones::NoSePuede {
            motivo: Motivo::SinAcciones,
            ..
        })
    ));
}

#[test]
fn pregunta_solo_si_asi_se_configura() {
    let hoy = || vec![poner(Muestras::entrega(), ValorPlantilla::Hoy)];
    let mut m = montar_con(hoy(), true, mios());
    let v = m.valores();
    let Pulsado::Preguntar { boton, titulo } = m.pulsar(false) else {
        panic!("no pregunta")
    };
    assert_eq!("Cerrar", boton);
    assert_eq!(Some(&Valor::Texto(titulo)), v.get(&Muestras::titulo()));
    assert_eq!(v, m.valores());
    assert_eq!(Pulsado::Hecho(Vec::new()), m.pulsar(true));
    assert_eq!(
        Some(ahora().fecha),
        dia_de(m.valores().get(&Muestras::entrega()))
    );
}

#[test]
fn abre_el_enlace_que_acaba_de_poner() {
    let mut m = montar(vec![
        poner(
            Muestras::enlace(),
            fijo(Valor::texto("https://ejemplo.org/plano")),
        ),
        AccionDeBoton::Abrir(Muestras::enlace()),
    ]);
    assert_eq!(
        Pulsado::Hecho(vec!["https://ejemplo.org/plano".into()]),
        m.pulsar(false)
    );
    // Otra vez: ya esta puesto; solo abre, y no hay paso que deshacer.
    m.estado.deshacer();
    m.estado.rehacer();
    m.estado.olvidar_hecho();
    assert!(matches!(m.pulsar(false), Pulsado::Hecho(l) if l.len() == 1));
    assert!(m.estado.hecho().is_none());
}

/// En una plantilla no hay fila sobre la que actuar; en la papelera, tampoco.
#[test]
fn no_actua_en_una_plantilla_ni_en_la_papelera() {
    let m = montar(vec![crear(Some(avisos_id()), Vec::new())]);
    m.esquema(CambioEsquema::PonerPlantilla(Box::new(Plantilla {
        id: "pl1".into(),
        nombre: "Plano tipo".into(),
        valores: Default::default(),
        cuerpo: Vec::new(),
        orden: Orden::new("V"),
        borrada: None,
        resto: None,
    })));
    let modo = RepositorioDePlantilla::new(m.repo.clone(), m.id.clone(), "pl1");
    let fila = modo.fila.clone();
    let repo: RepoCompartido = Rc::new(RefCell::new(modo));
    let mut e = EstadoDeBase::new(m.id.clone(), repo, Box::new(ahora))
        .con_yo(["ap:PRUEBA".to_string()].into());
    e.recargar();
    assert!(e.filas().fila(&fila).is_some());
    assert!(matches!(
        e.pulsar_boton(&fila, &p("btn"), false),
        Pulsado::NoSePuede(botones::NoSePuede {
            motivo: Motivo::EnPlantilla,
            ..
        })
    ));
    assert!(m.avisos().is_empty());
    // La fila, en la papelera de la base.
    let mut m = m;
    let filas: BTreeSet<IdFila> = [m.fila.clone()].into();
    let tirar = Operacion::BorrarFilas {
        base: m.id.clone(),
        filas,
    };
    m.repo.borrow_mut().aplicar(&tirar).unwrap();
    assert_eq!(Pulsado::Nada, m.pulsar(false));
    // La base entera, en la papelera de bases.
    m.fila = m.repo.borrow().filas(&m.id).ids()[0].clone();
    m.esquema(CambioEsquema::papelera(Some(7)));
    assert!(matches!(m.pulsar(false), Pulsado::NoSePuede(_)));
    assert!(m.avisos().is_empty());
}

#[test]
fn si_una_parte_falla_la_otra_vuelve_a_como_estaba() {
    let m = montar(Vec::new());
    let antes = m.valores();
    let r = m.repo.borrow_mut().aplicar(&Operacion::EnVariasBases {
        base: m.id.clone(),
        partes: vec![
            Operacion::PonerValor {
                base: m.id.clone(),
                fila: m.fila.clone(),
                prop: Muestras::titulo(),
                v: Some(Valor::texto("a medias")),
            },
            Operacion::PonerValor {
                base: avisos_id(),
                fila: IdFila::new("NoEsta0001"),
                prop: p("t"),
                v: Some(Valor::texto("x")),
            },
        ],
    });
    assert!(r.is_err());
    assert_eq!(antes, m.valores());
}

/// «Yo» lleva nombre: sin el, la fila se rechazaba.
#[test]
fn yo_se_pone_como_persona() {
    let mut m = montar(vec![poner(Muestras::responsable(), ValorPlantilla::Yo)]);
    assert_eq!(Pulsado::Hecho(Vec::new()), m.pulsar(false));
    assert_eq!(
        Some(&Valor::Personas(vec![RefPersona::nueva(
            "ap:PRUEBA",
            "PRUEBA"
        )])),
        m.valores().get(&Muestras::responsable())
    );
    // Sin saber quien soy, se dice.
    let b = m.repo.borrow().base(&m.id).unwrap();
    let f = m.estado.filas().fila(&m.fila).unwrap().clone();
    let r = botones::planear(
        &b,
        &f,
        &[poner(Muestras::responsable(), ValorPlantilla::Yo)],
        &|_| None,
        &["ap:PRUEBA".to_string()].into(),
        &ContextoDePlantilla {
            hoy: ahora().fecha,
            hora: ahora().hora,
            yo: None,
            pagina: None,
        },
    );
    assert_eq!(Motivo::ValorNoValido, r.unwrap_err().motivo);
}

/// La copia de una base crea sus filas en ella misma, no en la original.
#[test]
fn el_boton_de_una_base_duplicada_apunta_a_la_copia() {
    let m = montar(vec![
        crear(Some(IdBase::new("MuestraPl1")), Vec::new()),
        crear(Some(avisos_id()), Vec::new()),
    ]);
    let mut n = 0;
    let c = pindesk_bases::interfaz::copia::duplicar(
        &mut *m.repo.borrow_mut(),
        &m.id,
        "Copia",
        &mut || {
            n += 1;
            format!("Copia{n:05}")
        },
    )
    .unwrap();
    let b = m.repo.borrow().base(&c.base).unwrap();
    let ConfigProp::Boton { acciones, .. } = &b.propiedad(&p("btn")).unwrap().config else {
        panic!("sin boton")
    };
    let destinos: Vec<Option<IdBase>> = acciones
        .iter()
        .map(|a| match a {
            AccionDeBoton::CrearFila { base, .. } => base.clone(),
            _ => None,
        })
        .collect();
    assert_eq!(vec![Some(c.base), Some(avisos_id())], destinos);
}
