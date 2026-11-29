//! Los casos de `BorrarUnaClaseTest` de Android 0.246 que son puros.

use super::*;
use serde_json::json;

fn m(id: &str, clase: Clase, cuando: i64) -> Mensaje {
    Mensaje {
        id: id.into(),
        cuando,
        clase: Some(clase),
        proyecto: Some("p1".into()),
        ..Default::default()
    }
}

fn de_la_nota(id: &str, nota: &str, cuando: i64) -> Mensaje {
    let mut x = m(id, Clase::Imagen, cuando);
    x.resto
        .insert(EN_GRABACION.into(), json!({"de": nota, "ms": 1000}));
    x
}

fn carpeta(id: &str, doc: serde_json::Value) -> Mensaje {
    Mensaje {
        miniapp: Some(carpeta_de_paginas::MINIAPP.into()),
        texto: doc.to_string(),
        nombre: "Clase de física".into(),
        ..m(id, Clase::MiniApp, 1)
    }
}

fn paginas(ids: &[&str]) -> serde_json::Value {
    json!(
        ids.iter()
            .map(|i| json!({"id": i, "titulo": ""}))
            .collect::<Vec<_>>()
    )
}

/// Una clase con su carpeta: la nota (con una captura y un video que dice
/// llevar), dos fotos dentro, una foto de la nota fuera de la carpeta, un
/// comentario a una foto y un mensaje suelto que no es de la clase.
fn una_clase() -> Vec<Mensaje> {
    let mut voz = m("v", Clase::Voz, 2);
    voz.nombre = "Clase.m4a".into();
    voz.resto.insert("grabacion".into(), json!("clase"));
    voz.resto
        .insert("capturas".into(), json!([{"ms": 5000, "id": "c3"}]));
    voz.resto.insert("video".into(), json!({"id": "vid"}));
    let mut comentario = m("r", Clase::Nota, 9);
    comentario.responde_a = Some("c1".into());
    vec![
        carpeta(
            "k",
            json!({"formato":1,"tipo":"grabacion","voz":"v","video":"vid",
                   "paginas": paginas(&["v", "vid", "c1", "c2"])}),
        ),
        voz,
        m("vid", Clase::Archivo, 3),
        de_la_nota("c1", "v", 4),
        de_la_nota("c2", "v", 5),
        m("c3", Clase::Imagen, 6),
        de_la_nota("f", "v", 7),
        comentario,
        m("s", Clase::Nota, 10),
    ]
}

fn ids(v: &[Mensaje]) -> Vec<&str> {
    v.iter().map(|m| m.id.as_str()).collect()
}

#[test]
fn borrar_una_clase_se_lleva_todo_lo_suyo_y_nada_mas() {
    let todos = una_clase();
    let p = plan(&todos[..1], &todos);
    assert!(p.con_contenido());
    assert!(p.de_grabacion);
    assert_eq!(p.nombre, "Clase de física");
    assert_eq!(ids(&p.contenido), ["v", "vid", "c1", "c2", "c3", "f", "r"]);
    // «Conservar las fotos en el chat»: las fotos se quedan.
    let sin_fotos: Vec<&str> = p.a_borrar(true).iter().map(|m| m.id.as_str()).collect();
    assert_eq!(sin_fotos, ["k", "v", "vid", "r"]);
    assert_eq!(p.fotos().len(), 4);
}

#[test]
fn un_mensaje_que_no_es_contenedor_no_trae_nada() {
    let todos = una_clase();
    let s = todos.iter().find(|m| m.id == "s").unwrap().clone();
    assert!(!plan(&[s], &todos).con_contenido());
}

#[test]
fn lo_que_tambien_esta_en_otro_cuaderno_que_se_queda_se_queda() {
    let todos = vec![
        carpeta("a", json!({"formato":1,"paginas": paginas(&["l", "x"])})),
        carpeta("b", json!({"formato":1,"paginas": paginas(&["l"])})),
        m("l", Clase::Dibujo, 2),
        m("x", Clase::Dibujo, 3),
    ];
    let p = plan(&todos[..1], &todos);
    assert_eq!(ids(&p.contenido), ["x"], "el lienzo de los dos se queda");
    // Y un subcuaderno se va con lo suyo.
    let con_sub = vec![
        carpeta("a", json!({"formato":1,"paginas": paginas(&["sub"])})),
        carpeta("sub", json!({"formato":1,"paginas": paginas(&["y"])})),
        m("y", Clase::Dibujo, 2),
    ];
    assert_eq!(ids(&plan(&con_sub[..1], &con_sub).contenido), ["sub", "y"]);
}

#[test]
fn a_la_papelera_va_todo_junto_con_su_contenedor() {
    let todos = una_clase();
    let p = plan(&todos[..1], &todos);
    let idos: Vec<Mensaje> = p.a_borrar(false).into_iter().cloned().collect();
    let g = grupos_para_la_papelera(&idos, &todos);
    assert_eq!(g.len(), idos.len() - 1, "todos menos la carpeta");
    assert!(g.values().all(|c| c == "k"));
    assert!(!g.contains_key("k"));
    // Uno solo no hace grupo.
    assert!(grupos_para_la_papelera(&idos[..1], &todos).is_empty());
}

#[test]
fn las_piezas_de_una_clase_sin_carpeta_van_juntas() {
    let mut todos = una_clase();
    todos.remove(0);
    let g = huerfanos(&todos);
    assert_eq!(g.len(), 1);
    assert_eq!(g[0].voz, "v");
    assert_eq!(g[0].representante().id, "v");
    assert_eq!(ids(&g[0].piezas), ["v", "c1", "c2", "f"]);
    let escondidos = escondidos_por_huerfanos(&g);
    assert!(escondidos.contains("c1") && !escondidos.contains("v"));
    let p = plan_de_huerfanos(&g[0], &todos);
    assert_eq!(p.cuantos(), 6, "las piezas y lo que cuelga de la nota");
    // Con su carpeta no hay huerfanos; con una sola pieza, tampoco.
    assert!(huerfanos(&una_clase()).is_empty());
    assert!(huerfanos(&[de_la_nota("c1", "v", 1)]).is_empty());
}

#[test]
fn conservar_una_foto_la_suelta_de_su_grabacion() {
    let mut f = de_la_nota("f", "v", 1);
    f.resto.insert(PARA_GRABACION.into(), json!(true));
    assert!(soltar_de_la_grabacion(&mut f));
    assert!(nota_de_la_pieza(&f).is_none());
    assert!(!soltar_de_la_grabacion(&mut f));
}
