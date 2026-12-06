//! La papelera, los avisos y las marcas con testigo sobre el `Disco` del
//! movil de las pruebas (`disco_android`). Lo que pasa entre dos aparatos
//! esta en `de_verdad`.

use super::*;
use crate::disco_android::DiscoAndroid;
use serde_json::json;

fn carpeta(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pindesk-borrados-{nombre}-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn disco(nombre: &str) -> DiscoAndroid {
    let d = DiscoAndroid::nuevo(carpeta(nombre), nombre);
    d.guardar_identidad(&crate::disco::Identidad {
        yo: Aparato {
            id: format!("id-{nombre}"),
            nombre: "Tableta".into(),
            ..Default::default()
        },
        ..Default::default()
    })
    .unwrap();
    d
}

/// Un mensaje con adjunto en `guardados/`, y su fichero.
fn con_foto(d: &DiscoAndroid, id: &str) -> Json {
    let rel = format!("guardados/{id}.png");
    let f = d.raiz().join(&rel);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, b"foto").unwrap();
    let m = Json::de_valor(&json!({
        "id": id, "cuando": 1000, "clase": "IMAGEN", "texto": "pie",
        "ruta": d.absoluta(&rel), "nombre": format!("{id}.png"),
    }));
    d.anadir_mensaje(&m).unwrap();
    d.mensajes_por_clave(crate::disco::GENERAL)
        .unwrap()
        .into_iter()
        .find(|(_, x)| kotlin::cadena(x, "id") == Some(id))
        .unwrap()
        .1
}

fn otro() -> Aparato {
    Aparato {
        id: "id-pc".into(),
        nombre: "PC".into(),
        ..Default::default()
    }
}

#[test]
fn lo_borrado_va_a_la_papelera_con_su_adjunto_y_restaurar_lo_devuelve_con_devuelto() {
    let d = disco("papelera");
    let m = con_foto(&d, "m1");
    let uid = kotlin::unico(&m);
    let quien = otro();
    aplicar_sabiendo(
        &d,
        crate::disco::GENERAL,
        &[],
        std::slice::from_ref(&uid),
        5_000,
        &Sabido {
            marcas: &[],
            quien: Some(&quien),
        },
    )
    .unwrap();
    assert!(
        d.mensajes_por_clave(crate::disco::GENERAL)
            .unwrap()
            .is_empty()
    );
    assert!(
        !d.raiz().join("guardados/m1.png").exists(),
        "el adjunto se movio"
    );
    let t = tirado(&d, crate::disco::GENERAL, &uid).expect("en la papelera");
    assert_eq!(
        t.de_nombre.as_deref(),
        Some("PC"),
        "borrado en quien lo mando"
    );
    assert_eq!(t.archivos.len(), 1);
    // La marca lleva su testigo y quien.
    let mk = d
        .marcas()
        .into_iter()
        .find(|x| x.uid.as_deref() == Some(&uid))
        .unwrap();
    assert_eq!(mk.visto.as_deref(), Some(kotlin::resumen_de(&m).as_str()));
    assert_eq!(mk.aparato.as_deref(), Some("id-pc"));
    // Restaurar.
    assert!(devolver(&d, crate::disco::GENERAL, &uid, 9_000).unwrap());
    let vuelto = d
        .mensajes_por_clave(crate::disco::GENERAL)
        .unwrap()
        .into_iter()
        .find(|(k, _)| *k == uid)
        .unwrap()
        .1;
    assert_eq!(kotlin::numero(&vuelto, DEVUELTO), Some(9_000));
    assert!(
        d.raiz().join("guardados/m1.png").is_file(),
        "el adjunto volvio"
    );
    assert!(tirado(&d, crate::disco::GENERAL, &uid).is_none());
    assert!(
        !d.marcas().iter().any(|x| x.uid.as_deref() == Some(&uid)),
        "sin marca"
    );
    // Devuelto a proposito: no merece aviso contra la marca vieja.
    assert!(a_proposito(&vuelto, Some(&kotlin::resumen_de(&m))));
    assert!(!a_proposito(&m, Some(&kotlin::resumen_de(&m))));
}

#[test]
fn una_marca_que_llega_de_algo_que_nunca_hubo_se_guarda_y_un_para_siempre_vacia_la_papelera() {
    let d = disco("pasar");
    let m = con_foto(&d, "m2");
    let uid = kotlin::unico(&m);
    let quien = otro();
    let ajena = Marca {
        chat: crate::disco::GENERAL.into(),
        sena: "3·K7Q2".into(),
        cuando: 1_234,
        uid: Some("NUNCAESTUVO".into()),
        aparato: Some("id-tercero".into()),
        de_nombre: Some("Telefono".into()),
        visto: Some("abc".into()),
        fin: false,
    };
    aplicar_sabiendo(
        &d,
        crate::disco::GENERAL,
        &[],
        &["NUNCAESTUVO".into(), uid.clone()],
        5_000,
        &Sabido {
            marcas: std::slice::from_ref(&ajena),
            quien: Some(&quien),
        },
    )
    .unwrap();
    let guardada = d
        .marcas()
        .into_iter()
        .find(|x| x.uid.as_deref() == Some("NUNCAESTUVO"))
        .expect("se guarda para pasarla");
    assert_eq!(guardada.de_nombre.as_deref(), Some("Telefono"));
    assert_eq!(guardada.cuando, 1_234);
    assert!(tirado(&d, crate::disco::GENERAL, &uid).is_some());
    // Llega el «para siempre» de lo que esta en la papelera.
    let fin = Marca {
        uid: Some(uid.clone()),
        fin: true,
        ..ajena.clone()
    };
    aplicar_sabiendo(
        &d,
        crate::disco::GENERAL,
        &[],
        &[],
        6_000,
        &Sabido {
            marcas: std::slice::from_ref(&fin),
            quien: Some(&quien),
        },
    )
    .unwrap();
    assert!(
        tirado(&d, crate::disco::GENERAL, &uid).is_none(),
        "fuera de la papelera"
    );
    assert!(
        d.marcas()
            .iter()
            .any(|x| x.uid.as_deref() == Some(&uid) && x.fin)
    );
}

#[test]
fn lo_que_vuelve_vivo_contra_una_marca_deja_su_aviso_y_borrar_para_siempre_pone_fin() {
    let d = disco("aviso");
    let m = con_foto(&d, "m3");
    let uid = kotlin::unico(&m);
    aplicar_sabiendo(
        &d,
        crate::disco::GENERAL,
        &[],
        std::slice::from_ref(&uid),
        5_000,
        &Sabido::default(),
    )
    .unwrap();
    // Llega cambiado (otro pie): gano a la marca.
    let mut cambiado = m.clone();
    kotlin::poner(&mut cambiado, "texto", Json::cadena("otro pie"));
    aplicar_sabiendo(
        &d,
        crate::disco::GENERAL,
        &[cambiado.a_texto()],
        &[],
        6_000,
        &Sabido::default(),
    )
    .unwrap();
    let a = avisos(&d);
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].uid.as_deref(), Some(uid.as_str()));
    assert!(
        tirado(&d, crate::disco::GENERAL, &uid).is_none(),
        "sale de la papelera"
    );
    // «Borrar» desde el aviso: se borra con el testigo de lo que hay.
    borrar_mensaje(&d, crate::disco::GENERAL, &uid, 7_000).unwrap();
    assert!(avisos(&d).is_empty());
    let mk = d
        .marcas()
        .into_iter()
        .rev()
        .find(|x| x.uid.as_deref() == Some(&uid))
        .unwrap();
    assert_eq!(
        mk.visto.as_deref(),
        Some(kotlin::resumen_de(&cambiado).as_str())
    );
    assert_eq!(mk.de_nombre.as_deref(), Some("Tableta"));
    borrar_para_siempre(&d, crate::disco::GENERAL, &uid).unwrap();
    assert!(papelera(&d).is_empty());
    assert!(
        d.marcas()
            .iter()
            .any(|x| x.uid.as_deref() == Some(&uid) && x.fin)
    );
}

#[test]
fn la_papelera_caduca_a_los_treinta_dias_de_entrar_y_agrupa_por_contenedor() {
    let d = disco("caduca");
    let m = con_foto(&d, "m4");
    let uid = kotlin::unico(&m);
    meter(
        &d,
        crate::disco::GENERAL,
        &m,
        0,
        None,
        None,
        &HashSet::new(),
        10,
        Some("CLASE"),
    )
    .unwrap();
    let todo = papelera(&d);
    assert_eq!(todo.len(), 1);
    let e = entradas_de(todo.clone());
    assert_eq!(e[0].clave, "CLASE");
    assert_eq!(e[0].dentro.len(), 1);
    assert_eq!(caducar(&d, 10 + DIAS_EN_LA_PAPELERA * DIA), 0);
    assert_eq!(caducar(&d, 11 + DIAS_EN_LA_PAPELERA * DIA), 1);
    assert!(tirado(&d, crate::disco::GENERAL, &uid).is_none());
}

#[test]
fn un_aviso_repetido_se_queda_callado_si_ya_se_dijo_entendido() {
    let d = disco("callado");
    let a = AvisoDeBorrado {
        chat: "p1".into(),
        cuando: 5,
        lapida: Some(LapidaDeChat {
            chat: "p1".into(),
            cuando: 5,
            id: Some("x:5".into()),
            ..Default::default()
        }),
        ..Default::default()
    };
    anotar_aviso(&d, a.clone());
    callar_avisos(&d, "p1");
    anotar_aviso(&d, a.clone());
    let l = avisos(&d);
    assert_eq!(l.len(), 1);
    assert!(l[0].callado);
    // Y lo conservado se reconoce por su id.
    let lap = a.lapida.clone().unwrap();
    assert!(!conservado(&d, &lap));
    anotar_conservado(&d, &lap);
    anotar_conservado(&d, &lap);
    assert_eq!(conservados(&d).len(), 1);
    assert!(conservado(
        &d,
        &LapidaDeChat {
            cuando: 999_999,
            ..lap
        }
    ));
}

#[test]
fn el_aviso_se_escribe_como_android() {
    let a = AvisoDeBorrado {
        chat: "general".into(),
        uid: Some("K7".into()),
        de_nombre: Some("Tableta".into()),
        cuando: 3,
        ..Default::default()
    };
    let t = serde_json::to_string(&a).unwrap();
    assert_eq!(
        t,
        r#"{"chat":"general","uid":"K7","deNombre":"Tableta","cuando":3,"clase":"aqui"}"#
    );
    let leido: AvisoDeBorrado = serde_json::from_str(r#"{"chat":"x"}"#).unwrap();
    assert_eq!(leido.clase, AQUI_SIGUE);
}

#[test]
fn deshacer_devuelve_de_una_vez_lo_de_varias_entradas_y_nada_mas() {
    // El «Deshacer» del chat (Android 29-nov-2026): la clase (un grupo) y
    // una suelta vuelven juntas; lo que no se pidio se queda en la papelera.
    let d = disco("deshacer");
    let a = con_foto(&d, "a1");
    let b = con_foto(&d, "b1");
    let c = con_foto(&d, "c1");
    let (ua, ub, uc) = (kotlin::unico(&a), kotlin::unico(&b), kotlin::unico(&c));
    aplicar_sabiendo(
        &d,
        crate::disco::GENERAL,
        &[],
        &[ua.clone(), ub.clone(), uc.clone()],
        5_000,
        &Sabido::default(),
    )
    .unwrap();
    assert_eq!(papelera(&d).len(), 3);
    let claves: HashSet<String> = [ua.clone(), ub.clone()].into();
    assert!(devolver_varios(&d, crate::disco::GENERAL, &claves, 9_000).unwrap());
    let hay: HashSet<String> = d
        .mensajes_por_clave(crate::disco::GENERAL)
        .unwrap()
        .into_iter()
        .map(|(k, _)| k)
        .collect();
    assert_eq!(hay, [ua, ub].into());
    assert_eq!(papelera(&d).len(), 1);
    assert!(tirado(&d, crate::disco::GENERAL, &uc).is_some());
    // Caso negativo: sin claves, o con una que no esta, no vuelve nada.
    assert!(!devolver_varios(&d, crate::disco::GENERAL, &HashSet::new(), 9_500).unwrap());
    let otra: HashSet<String> = ["NOESTA".to_string()].into();
    assert!(!devolver_varios(&d, crate::disco::GENERAL, &otra, 9_500).unwrap());
}
