//! Lo puro del selector de tipo y del editor de un boton (0.288.1).

use pindesk_bases::botones;
use pindesk_bases::interfaz::editor_de_boton::{self as ed, ClaseDeAccion, Eleccion, Ruta};
use pindesk_bases::interfaz::selector_de_tipo::{self as sel, GRUPOS};
use pindesk_bases::interfaz::tabla::Tecla;
use pindesk_bases::interfaz::vistas;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Muestras;

fn nombre(t: TipoProp) -> String {
    match t {
        TipoProp::Numero => "Número".into(),
        t => t.nombre().into(),
    }
}

#[test]
fn se_ofrecen_los_veintidos_tipos_una_vez_cada_uno() {
    let mut l: Vec<TipoProp> = GRUPOS.iter().flat_map(|g| g.iter().copied()).collect();
    assert_eq!(22, l.len());
    l.push(TipoProp::Titulo);
    for t in TipoProp::TODOS {
        assert_eq!(1, l.iter().filter(|x| **x == *t).count(), "{t:?}");
    }
}

#[test]
fn el_buscador_no_mira_acentos_y_sin_nada_ensena_los_tres_grupos() {
    assert_eq!(3, sel::visibles("  ", &nombre).len());
    assert_eq!(vec![vec![TipoProp::Numero]], sel::visibles("NUMÉ", &nombre));
    assert_eq!(
        vec![vec![
            TipoProp::Creado,
            TipoProp::Editado,
            TipoProp::CreadoPor,
            TipoProp::EditadoPor
        ]],
        sel::visibles("ado", &nombre)
            .into_iter()
            .map(|l| l.into_iter().filter(|t| *t != TipoProp::Estado).collect())
            .collect::<Vec<Vec<_>>>()
    );
    assert!(sel::visibles("zzz", &nombre).is_empty());
    let l = sel::visibles("num", &nombre);
    assert_eq!(Some(TipoProp::Numero), sel::foco(&l, Some(TipoProp::Texto)));
    assert_eq!(None, sel::foco(&[], Some(TipoProp::Texto)));
}

#[test]
fn las_flechas_recorren_la_rejilla_y_pasan_de_grupo() {
    let g = sel::visibles("", &nombre);
    let ir = |de, t| sel::mover(&g, Some(de), t).unwrap();
    use TipoProp as T;
    assert_eq!(T::Seleccion, ir(T::Texto, Tecla::Abajo));
    assert_eq!(T::Numero, ir(T::Texto, Tecla::Derecha));
    // De la ultima fila de un grupo a la primera del otro, en su columna.
    assert_eq!(T::Resumen, ir(T::Correo, Tecla::Abajo));
    assert_eq!(T::Correo, ir(T::Resumen, Tecla::Arriba));
    // En los bordes no se mueve.
    assert_eq!(T::Texto, ir(T::Texto, Tecla::Arriba));
    assert_eq!(T::EditadoPor, ir(T::EditadoPor, Tecla::Abajo));
    assert_eq!(T::EditadoPor, ir(T::Texto, Tecla::Fin));
    assert_eq!(Some(T::Texto), sel::mover(&g, None, Tecla::Abajo));
    assert_eq!(None, sel::mover(&[], None, Tecla::Abajo));
    // Un numero impar de resultados: la fila corta.
    let corta = vec![vec![T::Texto, T::Numero, T::Fecha]];
    assert_eq!(
        Some(T::Fecha),
        sel::mover(&corta, Some(T::Numero), Tecla::Abajo)
    );
}

#[test]
fn un_boton_no_se_ofrece_para_filtrar_ordenar_ni_calcular() {
    let mut b = Muestras::registro_de_planos(None);
    b.propiedades.push(Propiedad::nueva(
        IdProp::new("btn"),
        "Cerrar",
        TipoProp::Boton,
        ConfigProp::boton(),
        Orden::new("zz"),
    ));
    let con = vistas::con_valor(&b);
    assert_eq!(b.vivas().len() - 1, con.len());
    assert_eq!(
        vec![FuncionCalculo::Ninguno],
        vistas::calculos_de(TipoProp::Boton)
    );
    assert!(
        vistas::agrupables(&b)
            .iter()
            .all(|p| p.tipo != TipoProp::Boton)
    );
}

/// Todo lo que se ofrece como valor inicial ya funciona, salvo lo que hay que
/// escribir o elegir, que se marca.
#[test]
fn una_accion_nueva_empieza_con_algo_que_vale() {
    let b = Muestras::registro_de_planos(None);
    for p in ed::ponibles(&b) {
        let v = ed::valor_inicial(p, &b.id, true);
        let hay_que_escribir = ed::se_escribe(p, Some(&v)) && p.tipo != TipoProp::Numero;
        assert_eq!(!hay_que_escribir, botones::vale(&b, p, &v), "{:?}", p.tipo);
        let e = ed::elecciones(p, true, &b.id);
        assert_eq!(Some(&Eleccion::Vaciar), e.last());
        assert_eq!(
            usize::from(p.tipo != TipoProp::Multi || !hay_que_escribir),
            e.iter().filter(|x| ed::puesta(x, Some(&v))).count().min(1),
            "{:?}",
            p.tipo
        );
        assert!(!ed::elecciones(p, false, &b.id).contains(&Eleccion::Vaciar));
    }
    let AccionDeBoton::Poner { prop, .. } = ed::nueva(ClaseDeAccion::Poner, &b).unwrap() else {
        panic!()
    };
    assert_ne!(Muestras::titulo(), prop);
    assert_eq!(
        Some(AccionDeBoton::Abrir(Muestras::enlace())),
        ed::nueva(ClaseDeAccion::Abrir, &b)
    );
}

#[test]
fn se_editan_las_acciones() {
    let b = Muestras::registro_de_planos(None);
    let otra = IdBase::new("otra");
    let prop = |id: &IdProp| b.propiedad(id).unwrap();
    let mut l = vec![
        ed::nueva(ClaseDeAccion::Poner, &b).unwrap(),
        ed::nueva(ClaseDeAccion::Crear, &b).unwrap(),
    ];
    let r = Ruta::de(0);
    ed::cambiar_propiedad(&mut l, &r, prop(&Muestras::etiquetas()), &b.id);
    // En «Varias», cada opcion se suma o se quita.
    let urg = Eleccion::Opcion(IdOpcion::new("urg"), "Urgente".into());
    let cli = Eleccion::Opcion(IdOpcion::new("cli"), "Cliente".into());
    for e in [&cli, &urg] {
        let v = ed::valor(&l, &r).unwrap().1.cloned();
        let v = ed::elegido(prop(&Muestras::etiquetas()), e, v.as_ref());
        ed::poner(&mut l, &r, v);
    }
    assert_eq!(
        Some((
            &Muestras::etiquetas(),
            Some(&ValorPlantilla::Fijo(Valor::Opciones(
                [IdOpcion::new("cli")].into()
            )))
        )),
        ed::valor(&l, &r)
    );
    ed::poner(&mut l, &r, None);
    assert_eq!(None, ed::valor(&l, &r).unwrap().1);
    // Los valores de la fila nueva: sin repetir propiedad.
    let a = ed::anadir_valor(&mut l, 1, &b, &b.id).unwrap();
    let c = ed::anadir_valor(&mut l, 1, &b, &b.id).unwrap();
    assert_ne!(a, c);
    let p_c = prop(c.prop.as_ref().unwrap());
    assert_eq!(a, ed::cambiar_propiedad(&mut l, &a, p_c, &b.id));
    let d = ed::cambiar_propiedad(&mut l, &a, prop(&Muestras::entrega()), &b.id);
    assert_eq!(
        Some(&ValorPlantilla::Hoy),
        ed::valor(&l, &d).and_then(|x| x.1)
    );
    ed::poner(&mut l, &d, None);
    assert_eq!(None, ed::valor(&l, &d));
    // Otra base: sus valores eran de la de antes.
    ed::cambiar_base(&mut l, 1, &b.id, &b.id);
    assert!(ed::valor(&l, &c).is_some(), "la misma no toca nada");
    ed::cambiar_base(&mut l, 1, &otra, &b.id);
    assert_eq!(
        AccionDeBoton::CrearFila {
            base: Some(otra),
            valores: Default::default()
        },
        l[1]
    );
    ed::mover(&mut l, 1, -1);
    assert!(matches!(l[0], AccionDeBoton::CrearFila { .. }));
    ed::mover(&mut l, 0, -1);
    ed::mover(&mut l, 1, 1);
    assert!(matches!(l[0], AccionDeBoton::CrearFila { .. }));
}
