//! PT8: `PlantillasDeFilaTest`, `PlantillasPropiasTest` y el documento
//! `plantilla` de `PlantillasQueViajanTest` (Android).

use std::collections::BTreeMap;

use pindesk_bases::fecha::{Dia, Hora, Instante};
use pindesk_bases::modelo::*;
use pindesk_bases::plantillas::{fila as pf, propias};
use pindesk_bases::repositorio::{Azar, Muestras};
use pindesk_bases::servicios::Operacion;

fn cx() -> pf::ContextoDePlantilla {
    pf::ContextoDePlantilla {
        hoy: Dia::nuevo(2026, 12, 14).unwrap(),
        hora: Hora::hm(9, 30),
        yo: Some(RefPersona::nueva("yo", "Yo")),
        pagina: Some(IdFila::new("pag")),
    }
}

fn fila(b: &Base, id: &str, v: Vec<(IdProp, Valor)>) -> Fila {
    Fila::nueva(
        IdFila::new(id),
        b.id.clone(),
        v.into_iter().collect(),
        Vec::new(),
        MetaFila::simple(0, 0, None, None, "c"),
    )
}

#[test]
fn crear_resuelve_los_relativos_y_lo_de_la_vista_manda() {
    let mut b = Muestras::registro_de_planos(None);
    let mut azar = Azar::new(7);
    let mut p = pf::nueva(&b, "Plano", &mut azar, None);
    p.valores.insert(Muestras::entrega(), ValorPlantilla::Hoy);
    p.valores
        .insert(Muestras::responsable(), ValorPlantilla::Yo);
    p.valores.insert(
        Muestras::disciplina(),
        ValorPlantilla::Fijo(Valor::Opcion(IdOpcion::new("arq"))),
    );
    p.valores.insert(
        Muestras::etiquetas(),
        ValorPlantilla::Fijo(Valor::opciones(["urg"])),
    );
    // Un relativo que no pega con el tipo no pone nada.
    p.valores.insert(Muestras::hojas(), ValorPlantilla::Ahora);
    b.plantillas.push(p.clone());
    let extra: BTreeMap<IdProp, Valor> = [
        (Muestras::disciplina(), Valor::Opcion(IdOpcion::new("est"))),
        (Muestras::etiquetas(), Valor::opciones(["cli"])),
    ]
    .into();
    let Operacion::CrearFila {
        valores, plantilla, ..
    } = pf::crear(&b, Some(&p), &extra, &cx())
    else {
        panic!("no es crear fila");
    };
    assert_eq!(plantilla.as_deref(), Some(p.id.as_str()));
    assert_eq!(
        valores.get(&Muestras::entrega()),
        Some(&Valor::fecha(Instante::dia(cx().hoy)))
    );
    assert_eq!(
        valores.get(&Muestras::responsable()),
        Some(&Valor::Personas(vec![RefPersona::nueva("yo", "Yo")]))
    );
    assert_eq!(
        valores.get(&Muestras::disciplina()),
        Some(&Valor::Opcion(IdOpcion::new("est")))
    );
    assert_eq!(
        valores.get(&Muestras::etiquetas()),
        Some(&Valor::opciones(["urg", "cli"]))
    );
    assert!(!valores.contains_key(&Muestras::hojas()));
}

#[test]
fn guardar_una_fila_como_plantilla_sin_el_titulo_y_borrarla() {
    let mut b = Muestras::registro_de_planos(None);
    let f = fila(
        &b,
        "f",
        vec![
            (Muestras::titulo(), Valor::texto("A-101 Planta")),
            (
                Muestras::hojas(),
                Valor::Numero(pindesk_bases::decimal::Decimal::de_entero(3)),
            ),
        ],
    );
    let mut azar = Azar::new(1);
    let p = pf::nueva(&b, "Desde fila", &mut azar, Some(&f));
    assert!(!p.valores.contains_key(&Muestras::titulo()));
    assert!(p.valores.contains_key(&Muestras::hojas()));
    assert_eq!(pf::resumen(&b, &p), (1, 0));
    b.plantillas.push(p.clone());
    b.vistas[0].plantilla_por_defecto = Some(p.id.clone());
    assert_eq!(
        pf::por_defecto(&b, Some(&b.vistas[0])).map(|x| &x.id),
        Some(&p.id)
    );
    let Operacion::Lote { ops, etiqueta, .. } = pf::borrar(&b, &p, 99) else {
        panic!("borrar la de por defecto es un lote");
    };
    assert_eq!(etiqueta, pf::ETIQUETA_BORRAR);
    assert_eq!(ops.len(), 2);
    let otro = pf::nuevo_id(&b, &mut azar);
    assert_ne!(otro, p.id);
    assert_eq!(otro.len(), 6);
}

#[test]
fn la_plantilla_de_coleccion_va_y_vuelve_por_su_documento() {
    let b = Muestras::registro_de_planos(None);
    let filas = vec![
        fila(&b, "a", vec![(Muestras::titulo(), Valor::texto("A-101"))]),
        fila(&b, "b", vec![(Muestras::titulo(), Valor::texto("A-102"))]),
    ];
    let p = propias::desde_coleccion(&b, &filas, "mia", "Mis planos", true);
    assert_eq!(p.esquema.id.as_str(), "propia:mia");
    assert_eq!(p.esquema.dentro_de, None);
    assert_eq!(p.filas_de_ejemplo.len(), 2);
    let texto = propias::escribir(&p, 1234);
    assert_eq!(propias::creada(&texto), Some(1234));
    let leida = propias::leer(&texto).expect("se lee");
    assert_eq!(leida.id, "mia");
    assert_eq!(leida.nombre, "Mis planos");
    assert_eq!(leida.esquema.propiedades.len(), p.esquema.propiedades.len());
    assert_eq!(leida.esquema.vistas.len(), p.esquema.vistas.len());
    assert_eq!(leida.filas_de_ejemplo.len(), 2);
    assert_eq!(
        leida.filas_de_ejemplo[0].valores.get(&Muestras::titulo()),
        Some(&Valor::texto("A-101"))
    );
    // Sin filas de ejemplo, solo el esquema; y una basedatos no es plantilla.
    let sin = propias::desde_coleccion(&b, &filas, "x", "X", false);
    assert!(sin.filas_de_ejemplo.is_empty());
    assert!(propias::leer(&pindesk_bases::formato::codecs::basedatos::escribir(&b)).is_none());
    assert_eq!(propias::relaciones_con_otras(&p), 0);
}

/// `RepositorioDePlantillaTest`: el modo plantilla edita la plantilla como
/// una fila y el deshacer la deja como estaba.
#[test]
fn el_modo_plantilla_edita_como_una_fila() {
    use pindesk_bases::interfaz::RepoCompartido;
    use pindesk_bases::plantillas::modo::RepositorioDePlantilla;
    use pindesk_bases::repositorio::{RepositorioDeBases, RepositorioDeBasesFalso};
    use std::cell::RefCell;
    use std::rc::Rc;

    let (falso, id) = RepositorioDeBasesFalso::con_ejemplos(Box::new(|| 1_765_000_000_000), 5);
    let real: RepoCompartido = Rc::new(RefCell::new(falso));
    let b = real.borrow().base(&id).unwrap();
    let mut azar = Azar::new(3);
    let mut p = pf::nueva(&b, "Plano", &mut azar, None);
    p.valores
        .insert(Muestras::responsable(), ValorPlantilla::Yo);
    let pid = p.id.clone();
    real.borrow_mut().aplicar(&pf::poner(&b, p)).unwrap();

    let mut m = RepositorioDePlantilla::new(real.clone(), id.clone(), &pid);
    let filas = m.filas(&id);
    assert_eq!(filas.ids(), vec![m.fila.clone()]);
    let a = m
        .aplicar(&Operacion::PonerValor {
            base: id.clone(),
            fila: m.fila.clone(),
            prop: Muestras::disciplina(),
            v: Some(Valor::Opcion(IdOpcion::new("arq"))),
        })
        .unwrap();
    let ver = |real: &RepoCompartido| {
        real.borrow()
            .base(&id)
            .unwrap()
            .plantillas
            .iter()
            .find(|x| x.id == pid)
            .cloned()
            .unwrap()
    };
    let ahora = ver(&real);
    assert_eq!(
        ahora.valores.get(&Muestras::disciplina()),
        Some(&ValorPlantilla::Fijo(Valor::Opcion(IdOpcion::new("arq"))))
    );
    // El relativo sigue ahi y no sale como valor de la fila.
    assert_eq!(
        ahora.valores.get(&Muestras::responsable()),
        Some(&ValorPlantilla::Yo)
    );
    let f = m.filas(&id);
    let f = f.filas().next().unwrap();
    assert!(!f.valores.contains_key(&Muestras::responsable()));
    // Un bloque.
    let bl = Bloque {
        id: IdBloque::new("b1"),
        orden: Orden::new("V"),
        sangria: 0,
        clase: ClaseBloque::Texto {
            estilo: EstiloTexto::Parrafo,
            md: "hola".into(),
            hecha: None,
        },
        resto: None,
    };
    m.aplicar(&Operacion::EditarBloques {
        base: id.clone(),
        fila: m.fila.clone(),
        cambios: vec![pindesk_bases::servicios::CambioBloque::Poner(bl)],
    })
    .unwrap();
    assert_eq!(ver(&real).cuerpo.len(), 1);
    // Borrar la fila virtual no se puede.
    assert!(
        m.aplicar(&Operacion::BorrarFilas {
            base: id.clone(),
            filas: [m.fila.clone()].into(),
        })
        .is_err()
    );
    // Deshacer el valor.
    m.aplicar(&a.inversa).unwrap();
    assert!(!ver(&real).valores.contains_key(&Muestras::disciplina()));
}
