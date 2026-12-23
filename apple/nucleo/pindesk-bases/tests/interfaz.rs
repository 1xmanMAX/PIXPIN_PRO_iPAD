//! `ArbolDeFiltroTest.kt` y `EstadoDeBaseTest.kt` (Android, PT5): el arbol
//! del constructor de filtros y el estado de la pantalla de coleccion sobre
//! el doble en memoria de PT1 (datos inventados de `Muestras`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use pindesk_bases::consultas::{Consulta, MotorDeConsultas, MotorDeConsultasSencillo};
use pindesk_bases::formulas::Ahora;
use pindesk_bases::interfaz::arbol_de_filtro as arbol;
use pindesk_bases::interfaz::arbol_de_filtro::ClaseDeOperando;
use pindesk_bases::interfaz::vistas;
use pindesk_bases::interfaz::{Accion, EstadoDeBase, Hecho, RepoCompartido};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::CodigoDeError;

fn c() -> Filtro {
    Filtro::Condicion {
        ruta: RutaProp::de(Muestras::titulo()),
        op: Operador::Contiene,
        valor: Some(Operando::Texto("a".into())),
    }
}

fn hijos(f: &Filtro) -> &Vec<Filtro> {
    match f {
        Filtro::Grupo { hijos, .. } => hijos,
        _ => panic!("no es grupo"),
    }
}

// ─────────────────────────────── ArbolDeFiltroTest ───────────────────────────────

#[test]
fn grupo_dentro_de_grupo_si_un_nivel_mas_no() {
    let c = c();
    let mut a = arbol::anadir_condicion(&arbol::vacio(), &[], &c).unwrap();
    a = arbol::anadir_grupo(&a, &[], &c, false).unwrap(); // nivel 2 en [1]
    assert_eq!(2, Filtro::profundidad(Some(&a)));
    assert!(arbol::cabe_grupo_en(&[1]));
    a = arbol::anadir_grupo(&a, &[1], &c, false).unwrap(); // nivel 3 en [1, 1]
    assert_eq!(3, Filtro::profundidad(Some(&a)));
    assert!(!arbol::cabe_grupo_en(&[1, 1]));
    assert!(
        arbol::anadir_grupo(&a, &[1, 1], &c, false).is_none(),
        "un cuarto nivel no se crea"
    );
    assert!(
        arbol::convertir_en_grupo(&a, &[1, 1, 0]).is_none(),
        "convertir en grupo dentro del nivel 3 tampoco"
    );
    assert!(
        arbol::reemplazar(&a, &[1, 0], &hijos(&a)[1].clone()).is_none(),
        "ni metiendo un grupo de 2 niveles en el nivel 2"
    );
    // Condiciones si, en cualquier nivel.
    assert!(arbol::anadir_condicion(&a, &[1, 1], &c).is_some());
    assert!(arbol::editable(Some(&a)));
    let g = |h: Filtro| Filtro::Grupo {
        todas: true,
        hijos: vec![h],
    };
    assert!(!arbol::editable(Some(&g(g(g(g(c.clone())))))));
}

#[test]
fn editar_mover_duplicar_quitar() {
    let c = c();
    let otra = match &c {
        Filtro::Condicion { ruta, valor, .. } => Filtro::Condicion {
            ruta: ruta.clone(),
            op: Operador::Es,
            valor: valor.clone(),
        },
        _ => unreachable!(),
    };
    let mut a = arbol::anadir_condicion(&arbol::vacio(), &[], &c).unwrap();
    a = arbol::anadir_condicion(&a, &[], &otra).unwrap();
    a = arbol::mover(&a, &[1], -1).unwrap();
    assert_eq!(otra, hijos(&a)[0]);
    assert!(arbol::mover(&a, &[0], -1).is_none());
    a = arbol::duplicar(&a, &[0]).unwrap();
    assert_eq!(&vec![otra.clone(), otra.clone(), c.clone()], hijos(&a));
    a = arbol::convertir_en_grupo(&a, &[2]).unwrap();
    assert_eq!(
        Filtro::Grupo {
            todas: true,
            hijos: vec![c.clone()]
        },
        hijos(&a)[2]
    );
    a = arbol::poner_todas(&a, &[2], false).unwrap();
    assert!(matches!(hijos(&a)[2], Filtro::Grupo { todas: false, .. }));
    a = arbol::quitar(&a, &[0]).unwrap();
    assert_eq!(2, hijos(&a).len());
    assert!(arbol::para_guardar(&arbol::quitar(&a, &[]).unwrap()).is_none());
}

#[test]
fn no_pasa_de_50_condiciones() {
    let c = c();
    let mut a = arbol::vacio();
    for _ in 0..Filtro::CONDICIONES_MAXIMAS {
        a = arbol::anadir_condicion(&a, &[], &c).unwrap();
    }
    assert!(arbol::anadir_condicion(&a, &[], &c).is_none());
    assert!(arbol::duplicar(&a, &[0]).is_none());
}

#[test]
fn cada_tipo_tiene_operadores_y_un_valor_que_vale() {
    let b = Muestras::registro_de_planos(None);
    for p in b.vivas() {
        let cond = arbol::condicion_por_defecto(p);
        let Filtro::Condicion { op, valor, .. } = &cond else {
            unreachable!()
        };
        assert!(arbol::operadores_de(p.tipo).contains(op), "{}", p.nombre);
        for op in arbol::operadores_de(p.tipo) {
            let v = arbol::operando_por_defecto(p, op, valor.as_ref());
            let clase = arbol::clase(p.tipo, op);
            assert_eq!(
                clase == ClaseDeOperando::Ninguno,
                v.is_none(),
                "{} {:?}",
                p.nombre,
                op
            );
        }
    }
    assert_eq!(
        vec![Operador::Marcada, Operador::NoMarcada],
        arbol::operadores_de(TipoProp::Casilla)
    );
    assert!(arbol::operadores_de(TipoProp::Estado).contains(&Operador::GrupoEs));
}

// ─────────────────────────────── EstadoDeBaseTest ───────────────────────────────

fn reloj() -> Box<dyn FnMut() -> i64> {
    let t = Rc::new(Cell::new(1_765_000_000_000_i64));
    Box::new(move || {
        let v = t.get();
        t.set(v + 1);
        v
    })
}

fn estado() -> (EstadoDeBase, Rc<RefCell<RepositorioDeBasesFalso>>) {
    let (repo, id) = RepositorioDeBasesFalso::con_ejemplos(reloj(), 3);
    let repo = Rc::new(RefCell::new(repo));
    let compartido: RepoCompartido = repo.clone();
    let ahora = Ahora::leer("2026-12-10T09:00:00+01:00[Europe/Madrid]").unwrap();
    let mut e = EstadoDeBase::new(id, compartido, Box::new(move || ahora.clone()))
        .con_yo(["ap:PRUEBA".to_string()].into())
        .con_azar(3)
        .con_reloj(Box::new(|| 1_765_000_000_000));
    e.recargar();
    (e, repo)
}

fn nombres(e: &EstadoDeBase) -> Vec<String> {
    e.base()
        .unwrap()
        .vistas_vivas()
        .iter()
        .map(|v| v.nombre.clone())
        .collect()
}

fn vivas(e: &EstadoDeBase) -> Vec<Vista> {
    e.base()
        .unwrap()
        .vistas_vivas()
        .into_iter()
        .cloned()
        .collect()
}

#[test]
fn crear_duplicar_renombrar_reordenar_y_borrar_vistas_con_deshacer() {
    let (mut e, repo) = estado();
    assert_eq!(vec!["Todos", "Por estado"], nombres(&e));
    let o =
        vistas::opciones_por_defecto(TipoVista::Galeria, e.base().unwrap(), None, None).unwrap();
    let nueva = e
        .crear_vista("Láminas", TipoVista::Galeria, o, None)
        .unwrap();
    assert_eq!(nueva, e.vista().unwrap().id);
    assert_eq!(vec!["Todos", "Por estado", "Láminas"], nombres(&e));
    let primera = vivas(&e)[0].id.clone();
    let copia = e.duplicar_vista(&primera, "Todos (copia)").unwrap();
    assert_eq!(
        vec!["Todos", "Todos (copia)", "Por estado", "Láminas"],
        nombres(&e)
    );
    assert_eq!(vivas(&e)[0].agrupar, vivas(&e)[1].agrupar);
    assert!(e.renombrar_vista(&copia, "Revisión"));
    assert!(e.mover_vista(&copia, 1));
    assert_eq!(
        vec!["Todos", "Por estado", "Revisión", "Láminas"],
        nombres(&e)
    );
    assert!(!e.mover_vista(&nueva, 1), "la ultima no baja mas");
    assert!(e.mover_vista(&nueva, -3));
    assert_eq!("Láminas", nombres(&e)[0]);
    assert!(e.borrar_vista(&nueva));
    assert_eq!(Some(Accion::VistaBorrada), e.hecho().map(|h| h.accion));
    assert_eq!(3, vivas(&e).len());
    assert!(e.deshacer());
    assert_eq!("Láminas", nombres(&e)[0]);
    assert!(e.rehacer());
    assert_eq!(3, vivas(&e).len());
    // Nunca la ultima.
    for v in vivas(&e).into_iter().skip(1) {
        assert!(e.borrar_vista(&v.id));
    }
    let unica = vivas(&e)[0].id.clone();
    assert!(!e.borrar_vista(&unica));
    assert_eq!(
        Some(CodigoDeError::UltimaVista),
        e.error().map(|x| x.codigo)
    );
    assert!(!repo.borrow().historial.is_empty());
}

#[test]
fn el_recuento_en_directo_es_el_del_motor_y_la_busqueda_no_se_guarda() {
    let (mut e, _) = estado();
    let op = |id: &str| Some(Operando::Lit(Valor::Opcion(IdOpcion::new(id))));
    let f = Filtro::Grupo {
        todas: true,
        hijos: vec![
            Filtro::Condicion {
                ruta: RutaProp::de(Muestras::estado()),
                op: Operador::NoEs,
                valor: op("anu"),
            },
            Filtro::Grupo {
                todas: false,
                hijos: vec![
                    Filtro::Condicion {
                        ruta: RutaProp::de(Muestras::disciplina()),
                        op: Operador::Es,
                        valor: op("est"),
                    },
                    Filtro::Condicion {
                        ruta: RutaProp::de(Muestras::entrega()),
                        op: Operador::Relativa,
                        valor: Some(Operando::FechaRel(RelativaFecha::ProximosNDias, 7)),
                    },
                ],
            },
        ],
    };
    let mut v = e.vista().unwrap().clone();
    v.filtro = Some(f.clone());
    let consulta = Consulta {
        base: e.base().unwrap().clone(),
        vista: v,
        filtro_extra: None,
        busqueda: None,
    };
    let motor = MotorDeConsultasSencillo::default()
        .ejecutar(&consulta, e.filas(), &e.contexto())
        .coinciden;
    assert_eq!(motor, e.contar(Some(&f), None));
    assert_eq!(3, motor); // E-101, E-102 (Estructura) y A-202 (entrega el 15)
    e.buscar(Some("forjado"));
    assert_eq!(1, e.resultado().coinciden);
    assert!(e.vista().unwrap().filtro.is_none());
    e.buscar(None);
    assert_eq!(6, e.resultado().coinciden);
}

#[test]
fn seleccion_y_acciones_en_lote_como_un_solo_paso() {
    let (mut e, _) = estado();
    let ids: Vec<IdFila> = e.resultado().filas().into_iter().take(3).collect();
    for i in &ids {
        e.alternar(i);
    }
    assert_eq!(3, e.seleccion().len());
    let marcada = |e: &EstadoDeBase, i: &IdFila| {
        e.filas()
            .fila(i)
            .unwrap()
            .valores
            .get(&Muestras::revisada())
            == Some(&Valor::Casilla(true))
    };
    assert!(e.poner_en_lote(&Muestras::revisada(), Some(Valor::Casilla(true))));
    assert!(ids.iter().all(|i| marcada(&e, i)));
    assert!(e.deshacer());
    assert!(
        ids.iter().filter(|i| marcada(&e, i)).count() < 3,
        "deshacer devuelve cada fila a como estaba"
    );
    assert!(e.duplicar_seleccion());
    assert_eq!(9, e.filas().tamano());
    assert!(!e.seleccionando());
    for i in &ids {
        e.alternar(i);
    }
    assert!(e.borrar_seleccion());
    assert_eq!(6, e.filas().tamano());
    assert_eq!(
        Some(Hecho {
            accion: Accion::Borradas,
            n: 3
        }),
        e.hecho()
    );
    assert!(e.deshacer());
    assert_eq!(9, e.filas().tamano());
}

#[test]
fn cambiar_de_tipo_avisa_con_los_recuentos_de_convertir_y_se_deshace_entero() {
    let (mut e, _) = estado();
    let vacias = ConfigProp::Opciones(Opciones::de(Vec::new()));
    // Varias -> Seleccion: E-101 {Cliente}, E-102 {Urgente} pasan; A-202
    // {Cliente, Urgente} no cabe en una.
    let c = e
        .previsualizar_conversion(&Muestras::etiquetas(), TipoProp::Seleccion, &vacias)
        .unwrap();
    assert_eq!(2, c.convertidos());
    assert_eq!(1, c.sin_convertir());
    assert_eq!(3, c.vacios());
    let mut p = e
        .base()
        .unwrap()
        .propiedad(&Muestras::etiquetas())
        .unwrap()
        .clone();
    p.tipo = TipoProp::Seleccion;
    p.config = vacias;
    assert!(e.guardar_propiedad(&p, &|n| format!("(antes) {n}")));
    let b = e.base().unwrap();
    assert_eq!(
        TipoProp::Seleccion,
        b.propiedad(&Muestras::etiquetas()).unwrap().tipo
    );
    assert!(
        b.vivas()
            .iter()
            .any(|p| p.oculta && p.nombre == "(antes) Etiquetas")
    );
    assert_eq!(Some(Accion::Convertida), e.hecho().map(|h| h.accion));
    assert!(e.deshacer());
    let b = e.base().unwrap();
    assert_eq!(
        TipoProp::Multi,
        b.propiedad(&Muestras::etiquetas()).unwrap().tipo
    );
    assert!(!b.vivas().iter().any(|p| p.oculta));
    // Mismo tipo: sin aviso.
    assert!(
        e.previsualizar_conversion(&Muestras::hojas(), TipoProp::Numero, &ConfigProp::Ninguna)
            .is_none()
    );
}

#[test]
fn una_propiedad_nueva_sale_en_todas_las_vistas_y_sus_opciones_van_una_a_una() {
    let (mut e, _) = estado();
    let mut p = Propiedad::nueva(
        IdProp::new("fase01"),
        "Fase",
        TipoProp::Seleccion,
        ConfigProp::Opciones(Opciones::de(Vec::new())),
        Orden::new("V"),
    );
    let o = e.opcion_nueva(&p, "Proyecto", &[], None);
    p.config = ConfigProp::Opciones(Opciones::de(vec![o]));
    assert!(e.guardar_propiedad(&p, &|n| n.to_string()));
    let guardada = e.base().unwrap().propiedad(&p.id).unwrap();
    let nombres: Vec<&str> = guardada
        .opciones()
        .unwrap()
        .vivas()
        .iter()
        .map(|o| o.nombre.as_str())
        .collect();
    assert_eq!(vec!["Proyecto"], nombres);
    assert!(
        vivas(&e)
            .iter()
            .all(|v| v.visibles.iter().any(|c| c.prop == p.id))
    );
    assert!(e.alternar_visible(&p.id));
    assert!(!e.vista().unwrap().visibles.iter().any(|c| c.prop == p.id));
    assert!(e.borrar_propiedad(&p.id));
    assert!(!e.base().unwrap().vivas().iter().any(|x| x.id == p.id));
    assert!(
        !e.borrar_propiedad(&Muestras::titulo()),
        "el titulo no se borra"
    );
    let mut v = e.vista().unwrap().clone();
    v.opciones = OpcionesVista::Tabla {
        fijas: 1,
        ajustar_texto: true,
        altura_fila: 52,
    };
    assert!(e.cambiar_vista(v));
}

#[test]
fn escuchar_solo_recarga_con_cambios_de_esta_base() {
    let (mut e, repo) = estado();
    let otra = repo.borrow_mut().crear_base("Otra", None, None);
    let cambios = repo.borrow_mut().tomar_cambios();
    assert!(
        !e.escuchar(
            &cambios
                .into_iter()
                .filter(|c| c.base == otra)
                .collect::<Vec<_>>()
        )
    );
    let fila = e.resultado().filas()[0].clone();
    repo.borrow_mut()
        .aplicar(&pindesk_bases::servicios::Operacion::BorrarFilas {
            base: e.id.clone(),
            filas: [fila].into(),
        })
        .unwrap();
    let cambios = repo.borrow_mut().tomar_cambios();
    assert!(e.escuchar(&cambios));
    assert_eq!(5, e.filas().tamano());
}

#[test]
fn opciones_por_defecto_de_cada_tipo_de_vista() {
    let b = Muestras::registro_de_planos(None);
    for t in TipoVista::TODOS {
        let o = vistas::opciones_por_defecto(*t, &b, None, None);
        assert!(o.is_some(), "{t:?}");
        if let Some(elecciones) = vistas::elecciones_de(*t, &b) {
            let p = vistas::propiedad_elegida(o.as_ref().unwrap()).unwrap();
            assert!(elecciones.iter().any(|x| &x.id == p));
        }
    }
    assert!(vistas::calculos_de(TipoProp::Casilla).contains(&FuncionCalculo::PctMarcadas));
    assert_eq!(
        FuncionCalculo::Ninguno,
        vistas::calculos_de(TipoProp::Url)[0]
    );
    let mut n = 0;
    let estado = vistas::config_por_defecto(
        TipoProp::Estado,
        &b,
        false,
        &|g| g.nombre().to_string(),
        &mut || {
            n += 1;
            format!("o{n}")
        },
    )
    .unwrap();
    assert_eq!(3, estado.opciones().unwrap().vivas().len());
}

/// Un ID recien puesto numera las filas que ya habia (Android 0.288.1).
#[test]
fn una_columna_id_nueva_numera_las_filas_que_ya_hay() {
    let (repo, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1), 7);
    let repo: RepoCompartido = Rc::new(RefCell::new(repo));
    let ahora = || Ahora {
        fecha: pindesk_bases::fecha::Dia::nuevo(2026, 12, 22).unwrap(),
        hora: pindesk_bases::fecha::Hora::hm(9, 0),
        zona: "UTC".into(),
    };
    let mut e = EstadoDeBase::new(id, repo, Box::new(ahora)).con_yo(["ap:PRUEBA".into()].into());
    e.recargar();
    let nueva = Propiedad::nueva(
        IdProp::new("ide"),
        "Número",
        TipoProp::Id,
        ConfigProp::id("N-", 2),
        Orden::new("V"),
    );
    assert!(e.guardar_propiedad(&nueva, &|n| n.to_string()));
    let n: Vec<Option<Valor>> = e
        .filas()
        .filas()
        .map(|f| f.valores.get(&nueva.id).cloned())
        .collect();
    let espera: Vec<Option<Valor>> = (1..=n.len() as i64)
        .map(|i| Some(Valor::Ident(i)))
        .collect();
    assert_eq!(espera, n);
    assert!(e.deshacer(), "en un solo paso");
    assert!(e.base().unwrap().propiedad(&nueva.id).is_none());
}
