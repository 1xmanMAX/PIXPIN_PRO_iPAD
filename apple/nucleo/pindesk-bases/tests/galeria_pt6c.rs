//! PT6c: `PortadasDeGaleriaTest` de Android (de donde sale la portada).

use pindesk_bases::interfaz::galeria::*;
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::Muestras;

fn medio(id: &str, orden: &str, msg: &str, modo: ModoMedio) -> Bloque {
    Bloque {
        id: IdBloque::new(id),
        orden: Orden::new(orden),
        sangria: 0,
        clase: ClaseBloque::Medio {
            msg: msg.into(),
            modo,
            pagina: None,
            pie: None,
        },
        resto: None,
    }
}

fn base_con_archivos() -> (Base, IdProp) {
    let mut b = Muestras::registro_de_planos(None);
    let p = IdProp::new("arc001");
    b.propiedades.push(Propiedad::nueva(
        p.clone(),
        "Fotos",
        TipoProp::Archivos,
        ConfigProp::Archivos {
            tipos: Default::default(),
            varios: true,
        },
        Orden::new("z"),
    ));
    (b, p)
}

fn fila(b: &Base, valores: Vec<(IdProp, Valor)>, cuerpo: Vec<Bloque>) -> Fila {
    Fila::nueva(
        IdFila::new("f1"),
        b.id.clone(),
        valores.into_iter().collect(),
        cuerpo,
        MetaFila::simple(0, 0, None, None, "c"),
    )
}

#[test]
fn la_primera_imagen_del_cuerpo_por_su_orden() {
    let (b, _) = base_con_archivos();
    let f = fila(
        &b,
        vec![],
        vec![
            medio("b2", "m", "audio", ModoMedio::Audio),
            medio("b3", "t", "segunda", ModoMedio::Imagen),
            medio("b1", "k", "primera", ModoMedio::Plano),
        ],
    );
    assert_eq!(
        origen(&f, &Portada::PrimeraImagen, &b, &|_| true),
        Some(OrigenDePortada::Mensaje("primera".into()))
    );
    assert_eq!(origen(&f, &Portada::Ninguna, &b, &|_| true), None);
}

#[test]
fn de_una_propiedad_archivos_la_primera_que_se_pinta() {
    let (b, p) = base_con_archivos();
    let lista = vec![
        RefArchivo::Enlace("https://ejemplo.com/a.png".into()),
        RefArchivo::Mensaje("doc".into()),
        RefArchivo::Mensaje("foto".into()),
    ];
    let f = fila(&b, vec![(p.clone(), Valor::Archivos(lista))], vec![]);
    let portada = Portada::Prop(p.clone());
    assert_eq!(
        origen(&f, &portada, &b, &|uid| uid == "foto"),
        Some(OrigenDePortada::Mensaje("foto".into()))
    );
    // Si no sabe pintar ninguno, el primero.
    assert_eq!(
        origen(&f, &portada, &b, &|_| false),
        Some(OrigenDePortada::Enlace("https://ejemplo.com/a.png".into()))
    );
    assert_eq!(propiedades_de_portada(&b).len(), 1);
}
