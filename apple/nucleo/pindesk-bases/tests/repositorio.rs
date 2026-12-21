//! `RepositorioDeBasesFalsoTest.kt` (Android 8c8e9fea): escrituras,
//! inversas, lotes, permisos, papelera y avisos de cambio. Mismos casos; en
//! Android es asincrono (corrutinas), aqui sincrono.

use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use pindesk_bases::decimal::Decimal;
use pindesk_bases::ids;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::{Muestras, RepositorioDeBasesFalso};
use pindesk_bases::servicios::*;

fn yo(s: &str) -> BTreeSet<String> {
    [s.to_string()].into()
}

fn repo(yo: BTreeSet<String>) -> RepositorioDeBasesFalso {
    let ahora = Rc::new(Cell::new(1_765_000_000_000_i64));
    RepositorioDeBasesFalso::new(
        yo,
        "PRUEBA",
        Box::new(move || {
            let v = ahora.get();
            ahora.set(v + 1);
            v
        }),
        3,
    )
}

fn sembrado(quien: &str) -> (RepositorioDeBasesFalso, Base) {
    let mut r = repo(yo(quien));
    let b = Muestras::registro_de_planos(None);
    r.sembrar(b.clone(), Vec::new());
    for op in Muestras::filas_de_planos(&b) {
        assert!(r.aplicar(&op).is_ok());
    }
    (r, b)
}

fn num(n: &str) -> Valor {
    Valor::Numero(Decimal::leer(n).unwrap())
}

fn poner(b: &Base, f: &IdFila, p: IdProp, v: Valor) -> Operacion {
    Operacion::PonerValor {
        base: b.id.clone(),
        fila: f.clone(),
        prop: p,
        v: Some(v),
    }
}

fn esquema(b: &Base, cambio: CambioEsquema) -> Operacion {
    Operacion::EditarEsquema {
        base: b.id.clone(),
        cambio,
    }
}

fn valores(l: &[Fila]) -> Vec<BTreeMap<IdProp, Valor>> {
    l.iter().map(|f| f.valores.clone()).collect()
}

#[test]
fn crear_una_base_le_da_titulo_una_vista_y_permisos_de_su_propietario() {
    let mut r = repo(yo("ap:PRUEBA"));
    let id = r.crear_base("Pendientes", None, None);
    let b = r.base(&id).unwrap();
    assert_eq!("Pendientes", b.nombre);
    assert_eq!(1, b.vivas().len());
    assert_eq!(TipoProp::Titulo, b.vivas()[0].tipo);
    assert_eq!(1, b.vistas_vivas().len());
    assert_eq!(Some("ap:PRUEBA".to_string()), b.permisos.propietario);
    assert_eq!(
        vec![id.clone()],
        r.bases().iter().map(|x| x.id.clone()).collect::<Vec<_>>()
    );
    assert_eq!(0, r.filas(&id).tamano());
}

#[test]
fn crear_filas_asigna_marca_de_creacion_e_id_automatico_max_mas_uno() {
    let (r, b) = sembrado("ap:PRUEBA");
    let filas = r.filas(&b.id).filas().cloned().collect::<Vec<_>>();
    assert_eq!(6, filas.len());
    let n: Vec<i64> = filas
        .iter()
        .map(|f| match f.valores.get(&Muestras::codigo()) {
            Some(Valor::Ident(n)) => *n,
            _ => 0,
        })
        .collect();
    assert_eq!((1..=6).collect::<Vec<i64>>(), n);
    assert!(
        filas
            .iter()
            .all(|f| f.meta.aparato_creador == "PRUEBA" && f.meta.creado >= 1_765_000_000_000)
    );
    let mut ordenadas = filas.clone();
    ordenadas.sort_by(Fila::por_antiguedad);
    assert_eq!(ordenadas, filas);
}

#[test]
fn poner_un_valor_lo_normaliza_y_su_inversa_lo_devuelve() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let f = r.filas(&b.id).fila_en(0).clone();
    let ap = r
        .aplicar(&poner(
            &b,
            &f.id,
            Muestras::titulo(),
            Valor::texto("  Nuevo\ntítulo  "),
        ))
        .unwrap();
    assert_eq!(
        Some(&Valor::texto("Nuevo título")),
        r.filas(&b.id)
            .fila(&f.id)
            .unwrap()
            .valores
            .get(&Muestras::titulo())
    );
    r.aplicar(&ap.inversa).unwrap();
    assert_eq!(f.valores, r.filas(&b.id).fila(&f.id).unwrap().valores);
}

#[test]
fn un_valor_que_no_vale_se_rechaza_con_su_codigo() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let f = r.filas(&b.id).ids()[0].clone();
    let mal = r
        .aplicar(&poner(
            &b,
            &f,
            Muestras::estado(),
            Valor::Opcion(IdOpcion::new("nada")),
        ))
        .unwrap_err();
    assert_eq!(Some(CodigoDeValidacion::OpcionNoExiste), mal.validacion);
    let calc = r
        .aplicar(&poner(&b, &f, IdProp::new("noexiste"), Valor::texto("x")))
        .unwrap_err();
    assert_eq!(CodigoDeError::PropiedadNoExiste, calc.codigo);
}

#[test]
fn borrar_y_restaurar_filas_pasa_por_la_papelera() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let ids: BTreeSet<IdFila> = r.filas(&b.id).ids().into_iter().take(2).collect();
    let ap = r
        .aplicar(&Operacion::BorrarFilas {
            base: b.id.clone(),
            filas: ids.clone(),
        })
        .unwrap();
    assert_eq!(4, r.filas(&b.id).tamano());
    assert_eq!(
        ids,
        r.papelera(&b.id)
            .into_iter()
            .map(|f| f.id)
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(
        Operacion::RestaurarFilas {
            base: b.id.clone(),
            filas: ids
        },
        ap.inversa
    );
    r.aplicar(&ap.inversa).unwrap();
    assert_eq!(6, r.filas(&b.id).tamano());
    assert!(r.papelera(&b.id).is_empty());
}

#[test]
fn deshacer_crear_fila_la_borra_y_rehacer_la_restaura_con_el_mismo_id() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let v = [(Muestras::titulo(), Valor::texto("Nueva"))].into();
    let ap = r
        .aplicar(&Operacion::crear_fila(b.id.clone(), v, Vec::new()))
        .unwrap();
    assert_eq!(1, ap.creadas.len());
    let id = ap.creadas[0].clone();
    let des = r.aplicar(&ap.inversa).unwrap();
    assert!(r.filas(&b.id).fila(&id).is_none());
    r.aplicar(&des.inversa).unwrap();
    assert_eq!(
        Some(&Valor::texto("Nueva")),
        r.filas(&b.id)
            .fila(&id)
            .unwrap()
            .valores
            .get(&Muestras::titulo())
    );
}

#[test]
fn un_lote_es_atomico_y_su_inversa_deshace_todo() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let antes = r.filas(&b.id).filas().cloned().collect::<Vec<_>>();
    let f: Vec<IdFila> = antes.iter().map(|x| x.id.clone()).collect();
    let lote = |ops| Operacion::Lote {
        base: b.id.clone(),
        ops,
        etiqueta: "lote".into(),
    };
    let buena = lote(vec![
        poner(&b, &f[0], Muestras::hojas(), num("10.50")),
        poner(&b, &f[1], Muestras::revisada(), Valor::Casilla(true)),
    ]);
    let ap = r.aplicar(&buena).unwrap();
    assert_eq!(
        Some(&num("10.5")),
        r.filas(&b.id)
            .fila(&f[0])
            .unwrap()
            .valores
            .get(&Muestras::hojas())
    );
    r.aplicar(&ap.inversa).unwrap();
    assert_eq!(
        valores(&antes),
        valores(&r.filas(&b.id).filas().cloned().collect::<Vec<_>>())
    );

    let mala = lote(vec![
        poner(&b, &f[0], Muestras::hojas(), num("99")),
        poner(
            &b,
            &f[1],
            Muestras::estado(),
            Valor::Opcion(IdOpcion::new("zzz")),
        ),
    ]);
    assert!(r.aplicar(&mala).is_err());
    assert_eq!(
        valores(&antes),
        valores(&r.filas(&b.id).filas().cloned().collect::<Vec<_>>())
    );
}

fn texto(id: &str, orden: &str, estilo: EstiloTexto, md: &str, hecha: Option<bool>) -> Bloque {
    Bloque {
        id: IdBloque::new(id),
        orden: Orden::new(orden),
        sangria: 0,
        clase: ClaseBloque::Texto {
            estilo,
            md: md.into(),
            hecha,
        },
        resto: None,
    }
}

#[test]
fn editar_bloques_y_deshacer_deja_el_cuerpo_igual() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let f = r.filas(&b.id).ids()[0].clone();
    let b1 = texto("b1aaaaaa", "V", EstiloTexto::Parrafo, "Hola", None);
    let b2 = texto(
        "b2aaaaaa",
        "k",
        EstiloTexto::Casilla,
        "Revisar",
        Some(false),
    );
    let editar = |cambios| Operacion::EditarBloques {
        base: b.id.clone(),
        fila: f.clone(),
        cambios,
    };
    let a1 = r
        .aplicar(&editar(vec![
            CambioBloque::Poner(b1.clone()),
            CambioBloque::Poner(b2.clone()),
        ]))
        .unwrap();
    assert_eq!(
        vec![b1.clone(), b2.clone()],
        r.filas(&b.id).fila(&f).unwrap().cuerpo
    );
    let adios = texto("b1aaaaaa", "V", EstiloTexto::Parrafo, "Adiós", None);
    let a2 = r
        .aplicar(&editar(vec![
            CambioBloque::Poner(adios.clone()),
            CambioBloque::Quitar(b2.id.clone()),
        ]))
        .unwrap();
    assert_eq!(vec![adios], r.filas(&b.id).fila(&f).unwrap().cuerpo);
    r.aplicar(&a2.inversa).unwrap();
    assert_eq!(vec![b1, b2], r.filas(&b.id).fila(&f).unwrap().cuerpo);
    r.aplicar(&a1.inversa).unwrap();
    assert!(r.filas(&b.id).fila(&f).unwrap().cuerpo.is_empty());
}

#[test]
fn esquema_opciones_plantillas_y_orden_manual_con_sus_inversas() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let nueva = Propiedad::nueva(
        IdProp::new("nue001"),
        "Notas",
        TipoProp::Texto,
        ConfigProp::texto(),
        Orden::new("z"),
    );
    let a = r
        .aplicar(&esquema(
            &b,
            CambioEsquema::PonerPropiedad(Box::new(nueva.clone())),
        ))
        .unwrap();
    assert!(r.base(&b.id).unwrap().propiedad(&nueva.id).is_some());
    r.aplicar(&a.inversa).unwrap();
    assert!(r.base(&b.id).unwrap().propiedad(&nueva.id).is_none());

    let op = Opcion::nueva("ext", "Exterior", Color::Verde, "z", None);
    let a2 = r
        .aplicar(&esquema(
            &b,
            CambioEsquema::PonerOpcion(Muestras::disciplina(), op),
        ))
        .unwrap();
    let vivas = |r: &RepositorioDeBasesFalso| {
        r.base(&b.id)
            .unwrap()
            .propiedad(&Muestras::disciplina())
            .unwrap()
            .opciones()
            .unwrap()
            .vivas()
            .len()
    };
    assert_eq!(4, vivas(&r));
    r.aplicar(&a2.inversa).unwrap();
    assert_eq!(b.propiedades, r.base(&b.id).unwrap().propiedades);

    let f = r.filas(&b.id).ids()[0].clone();
    let vtabla = IdVista::new("vtabla");
    let a3 = r
        .aplicar(&esquema(
            &b,
            CambioEsquema::OrdenManual(vtabla.clone(), f.clone(), Some(Orden::new("a"))),
        ))
        .unwrap();
    let manual = r
        .base(&b.id)
        .unwrap()
        .vistas
        .iter()
        .find(|v| v.id == vtabla)
        .unwrap()
        .manual
        .get(&f)
        .cloned();
    assert_eq!(Some(Orden::new("a")), manual);
    r.aplicar(&a3.inversa).unwrap();
    assert_eq!(b.vistas, r.base(&b.id).unwrap().vistas);

    let t = Plantilla {
        id: "tpl001".into(),
        nombre: "Plano nuevo".into(),
        valores: [(
            Muestras::estado(),
            ValorPlantilla::Fijo(Valor::Opcion(IdOpcion::new("bor"))),
        )]
        .into(),
        cuerpo: Vec::new(),
        orden: Orden::new("V"),
        borrada: None,
        resto: None,
    };
    let a4 = r
        .aplicar(&esquema(
            &b,
            CambioEsquema::PonerPlantilla(Box::new(t.clone())),
        ))
        .unwrap();
    assert_eq!(vec![t], r.base(&b.id).unwrap().plantillas);
    r.aplicar(&a4.inversa).unwrap();
    assert!(r.base(&b.id).unwrap().plantillas.is_empty());
}

#[test]
fn no_se_puede_borrar_la_ultima_vista() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let (v1, v2) = (b.vistas[0].clone(), b.vistas[1].clone());
    let editar = |id: &IdVista, v: Option<Vista>| Operacion::EditarVista {
        base: b.id.clone(),
        id: id.clone(),
        vista: v.map(Box::new),
    };
    r.aplicar(&editar(
        &v1.id,
        Some(Vista {
            borrada: Some(5),
            ..v1.clone()
        }),
    ))
    .unwrap();
    let f = r
        .aplicar(&editar(
            &v2.id,
            Some(Vista {
                borrada: Some(6),
                ..v2.clone()
            }),
        ))
        .unwrap_err();
    assert_eq!(CodigoDeError::UltimaVista, f.codigo);
    let nueva = Vista {
        id: IdVista::new("vnueva"),
        nombre: "Copia".into(),
        ..v2
    };
    let a = r.aplicar(&editar(&nueva.id, Some(nueva.clone()))).unwrap();
    assert_eq!(editar(&nueva.id, None), a.inversa);
}

#[test]
fn solo_lectura_bloquea_a_quien_no_es_editor_y_deja_al_propietario_y_a_los_editores() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let perm = Permisos {
        solo_lectura: true,
        editores: yo("ap:EDIT"),
        propietario: Some("ap:PRUEBA".into()),
    };
    let cabecera = |p: Permisos| {
        esquema(
            &b,
            CambioEsquema::Cabecera {
                nombre: b.nombre.clone(),
                icono: b.icono.clone(),
                dentro_de: b.dentro_de.clone(),
                permisos: p,
            },
        )
    };
    r.aplicar(&cabecera(perm.clone())).unwrap();
    let f = r.filas(&b.id).ids()[0].clone();
    let op = poner(&b, &f, Muestras::hojas(), num("7"));

    r.yo = yo("ap:OTRO");
    assert_eq!(
        CodigoDeError::SinPermiso,
        r.aplicar(&op).unwrap_err().codigo
    );
    r.yo = yo("ap:EDIT");
    assert!(r.aplicar(&op).is_ok());
    // Un editor no puede cambiar los permisos: eso es del propietario.
    let cambio = cabecera(Permisos {
        solo_lectura: false,
        ..perm
    });
    assert_eq!(
        CodigoDeError::SinPermiso,
        r.aplicar(&cambio).unwrap_err().codigo
    );
    r.yo = yo("ap:PRUEBA");
    assert!(r.aplicar(&cambio).is_ok());
    r.yo = yo("ap:OTRO");
    assert!(r.aplicar(&op).is_ok());
}

#[test]
fn cada_escritura_avisa_por_su_base_con_las_filas_tocadas() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let f = r.filas(&b.id).ids()[0].clone();
    r.tomar_cambios();
    r.aplicar(&poner(&b, &f, Muestras::hojas(), num("9")))
        .unwrap();
    let todo = Vista {
        nombre: "Todo".into(),
        ..b.vistas[0].clone()
    };
    r.aplicar(&Operacion::EditarVista {
        base: b.id.clone(),
        id: IdVista::new("vtodos"),
        vista: Some(Box::new(todo)),
    })
    .unwrap();
    let l = r.tomar_cambios();
    assert_eq!(
        CambioEnBase {
            base: b.id.clone(),
            filas: [f].into(),
            esquema: false
        },
        l[0]
    );
    assert_eq!(
        CambioEnBase {
            base: b.id.clone(),
            filas: BTreeSet::new(),
            esquema: true
        },
        l[1]
    );
}

#[test]
fn las_instantaneas_son_inmutables_y_suben_de_version() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let a = r.filas(&b.id);
    let primera = a.ids()[0].clone();
    r.aplicar(&poner(&b, &primera, Muestras::hojas(), num("9")))
        .unwrap();
    let c = r.filas(&b.id);
    assert!(c.version > a.version);
    assert_ne!(
        a.fila_en(0).valores.get(&Muestras::hojas()),
        c.fila(&primera).unwrap().valores.get(&Muestras::hojas())
    );
}

#[test]
fn renumerar_duplicados_como_una_sola_operacion() {
    let (mut r, b) = sembrado("ap:PRUEBA");
    let ids_filas = r.filas(&b.id).ids();
    // Simula dos aparatos que dieron el mismo numero sin conexion.
    r.aplicar(&poner(
        &b,
        &ids_filas[4],
        Muestras::codigo(),
        Valor::Ident(2),
    ))
    .unwrap();
    let filas = r.filas(&b.id).filas().cloned().collect::<Vec<_>>();
    let op = ids::operacion_renumerar(&b.id, &filas, &Muestras::codigo(), "renumerar").unwrap();
    r.aplicar(&op).unwrap();
    let n = |f: &Fila| match f.valores.get(&Muestras::codigo()) {
        Some(Valor::Ident(n)) => *n,
        _ => 0,
    };
    let todos: Vec<i64> = r.filas(&b.id).filas().map(n).collect();
    assert_eq!(todos.len(), todos.iter().collect::<BTreeSet<_>>().len());
    assert_eq!(2, n(r.filas(&b.id).fila(&ids_filas[1]).unwrap()));
    assert_eq!(7, n(r.filas(&b.id).fila(&ids_filas[4]).unwrap()));
}

#[test]
fn con_ejemplos_trae_la_coleccion_de_muestra() {
    let (r, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_765_000_000_000), 7);
    assert_eq!("Registro de planos", r.base(&id).unwrap().nombre);
    assert_eq!(6, r.filas(&id).tamano());
    assert_eq!(1, r.bases().len());
    assert_eq!(6, r.bases()[0].filas);
}

#[test]
fn una_base_que_no_existe_falla_sin_romper() {
    let mut r = repo(yo("ap:PRUEBA"));
    assert!(r.base(&IdBase::new("nada")).is_none());
    assert_eq!(0, r.filas(&IdBase::new("nada")).tamano());
    let f = r
        .aplicar(&Operacion::BorrarFilas {
            base: IdBase::new("nada"),
            filas: [IdFila::new("x")].into(),
        })
        .unwrap_err();
    assert_eq!(CodigoDeError::BaseNoExiste, f.codigo);
}
