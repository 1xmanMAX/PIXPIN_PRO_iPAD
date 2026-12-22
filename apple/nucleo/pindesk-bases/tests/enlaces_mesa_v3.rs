//! Mesa v3, decision 4: la referencia de archivo con sus datos, la
//! descripcion y la papelera de la base (`ArchivosEnlazados*Test.kt`).

use pindesk_bases::formato::basedatos;
use pindesk_bases::formato::codificacion::{ref_archivo, ref_archivo_de, valor, valor_de};
use pindesk_bases::json::{self, Json};
use pindesk_bases::modelo::*;
use pindesk_bases::repositorio::RepositorioDeBasesFalso;
use pindesk_bases::servicios::*;
use pindesk_bases::validacion::{self, ContextoDeValidacion, Validacion};

fn datos() -> DatosDeArchivo {
    DatosDeArchivo {
        nombre: "Contrato Pepito.pdf".into(),
        tipo: Some("pdf".into()),
        bytes: 19,
        sha: Some("ab".into()),
        chat: Some("p-norte".into()),
        nombre_del_chat: Some("Obra Norte".into()),
        miniatura: Some("TH".into()),
        ruta: Some("guardados/1_Contrato Pepito.pdf".into()),
        cuando: Some(1000),
    }
}

#[test]
fn la_referencia_se_escribe_como_en_android_y_vuelve_igual() {
    let r = RefArchivo::con_datos("CONTRATO01", datos());
    let j = Json::Objeto(ref_archivo(&r));
    assert_eq!(
        json::escribir(&j),
        r#"{"b":19,"c":"p-norte","cn":"Obra Norte","h":"ab","m":"CONTRATO01","n":"Contrato Pepito.pdf","r":"guardados/1_Contrato Pepito.pdf","t":"pdf","th":"TH","w":1000}"#
    );
    assert_eq!(ref_archivo_de(j.como_objeto().unwrap()).unwrap(), r);
    let seca = Json::Objeto(ref_archivo(&RefArchivo::mensaje("U")));
    assert_eq!(json::escribir(&seca), r#"{"m":"U"}"#);
}

#[test]
fn un_dato_mal_escrito_no_pierde_la_referencia_y_sin_nombre_va_a_secas() {
    let l = json::leer(r#"[{"m":"A","n":"a.pdf","b":"x","t":5,"w":7},{"m":"B","r":"guardados/b"},{"u":"https://e.com"}]"#).unwrap();
    let Valor::Archivos(v) = valor_de(TipoProp::Archivos, &l).unwrap() else {
        panic!()
    };
    let d = v[0].datos().unwrap();
    assert_eq!((d.bytes, d.tipo.as_deref(), d.cuando), (0, None, Some(7)));
    assert_eq!(v[1], RefArchivo::mensaje("B"));
    assert_eq!(v[2], RefArchivo::Enlace("https://e.com".into()));
}

#[test]
fn el_mismo_archivo_dos_veces_queda_uno_el_que_mas_sabe() {
    let mas = RefArchivo::con_datos("A", datos());
    let menos = RefArchivo::con_datos(
        "A",
        DatosDeArchivo {
            nombre: "x".into(),
            ..Default::default()
        },
    );
    let otro = RefArchivo::mensaje("B");
    let j = valor(&Valor::Archivos(vec![
        RefArchivo::mensaje("A"),
        otro.clone(),
        mas.clone(),
        menos,
    ]));
    assert_eq!(
        valor_de(TipoProp::Archivos, &j).unwrap(),
        Valor::Archivos(vec![mas, otro])
    );
}

#[test]
fn al_validar_el_mismo_archivo_cuenta_una_vez_y_con_datos_no_se_pide_copia() {
    let p = Propiedad::nueva(
        IdProp::new("a"),
        "Archivos",
        TipoProp::Archivos,
        ConfigProp::Archivos {
            tipos: Default::default(),
            varios: true,
        },
        pindesk_bases::orden::primera(),
    );
    let mut ctx = ContextoDeValidacion::nuevo(IdBase::new("b"));
    ctx.chat_de_la_base = Some("colb".into());
    ctx.chat_de_mensaje = Box::new(|_| Some("p-norte".into()));
    let con = RefArchivo::con_datos("A", datos());
    let v = Valor::Archivos(vec![con.clone(), RefArchivo::mensaje("A")]);
    let Validacion::Ok { valor, copiar, .. } = validacion::validar(&p, Some(&v), &ctx) else {
        panic!()
    };
    assert_eq!(valor, Some(Valor::Archivos(vec![con])));
    assert!(copiar.is_empty(), "{copiar:?}");
    let v = Valor::Archivos(vec![RefArchivo::mensaje("A")]);
    let Validacion::Ok { copiar, .. } = validacion::validar(&p, Some(&v), &ctx) else {
        panic!()
    };
    assert_eq!(copiar.len(), 1, "a secas se sigue avisando de la copia");
}

#[test]
fn la_descripcion_y_la_papelera_se_ponen_se_quitan_y_se_deshacen() {
    let mut r =
        RepositorioDeBasesFalso::new(["ap:x".to_string()].into(), "PRUEBA", Box::new(|| 1_000), 7);
    let id = r.crear_base("Clientes", None, None);
    let otra = r.crear_base("Obras", None, None);
    let extra = |clave: &str, valor: Option<&str>, b: &IdBase| Operacion::EditarEsquema {
        base: b.clone(),
        cambio: CambioEsquema::Extra {
            clave: clave.into(),
            valor: valor.map(Into::into),
        },
    };
    r.aplicar(&extra("desc", Some("Los de siempre"), &id))
        .unwrap();
    assert_eq!(r.bases()[0].descripcion.as_deref(), Some("Los de siempre"));
    let v = r.aplicar(&extra("papelera", Some("500"), &id)).unwrap();
    r.aplicar(&extra("papelera", Some("900"), &otra)).unwrap();
    assert!(r.bases().is_empty());
    let en: Vec<IdBase> = r.bases_en_la_papelera().into_iter().map(|b| b.id).collect();
    assert_eq!(en, [otra.clone(), id.clone()], "la mas reciente primero");
    // Viaja en la cabecera y un aparato de antes la conserva.
    let t = basedatos::escribir(r.base(&id).unwrap());
    assert!(t.contains(r#""desc":"Los de siempre""#) && t.contains(r#""papelera":500"#));
    let b = basedatos::leer(&t, &id, "c").ok().unwrap();
    assert_eq!((b.en_papelera, b.resto_cabecera), (Some(500), None));
    r.aplicar(&v.inversa).unwrap();
    assert_eq!(r.bases().len(), 1);
    r.aplicar(&extra("desc", Some("  "), &id)).unwrap();
    assert!(!basedatos::escribir(r.base(&id).unwrap()).contains("desc"));
    assert!(r.aplicar(&extra("otra", Some("x"), &id)).is_err());
}
