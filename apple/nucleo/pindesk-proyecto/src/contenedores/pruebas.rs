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

// ------------------------------------------------------------ restos de clases borradas
// Los casos puros de `BorrarClaseEnteraTest` de Android (29-nov-2026).

/// La clase sin su carpeta (se borro solo la tarjeta) y, ademas, un apunte
/// en PDF que contesta a la nota.
fn sin_tarjeta() -> Vec<Mensaje> {
    let mut todos = una_clase();
    todos.remove(0);
    let mut apuntes = m("pdf", Clase::Archivo, 11);
    apuntes.responde_a = Some("v".into());
    todos.push(apuntes);
    todos
}

#[test]
fn lo_que_dejo_un_borrado_de_solo_la_tarjeta_se_recoge_si_su_carpeta_esta_tirada() {
    let todos = sin_tarjeta();
    let restos = restos_de_clases_borradas(
        &todos,
        |_| false,
        |voz, viva| {
            assert_eq!(voz, "v");
            assert!(viva, "la nota sigue en el chat");
            true
        },
    );
    // La nota, lo que dice ser suyo, lo que lleva su lista (`c3`, `vid`), el
    // comentario a una foto y los apuntes. El suelto no.
    let mut van = ids(&restos);
    van.sort();
    assert_eq!(van, ["c1", "c2", "c3", "f", "pdf", "r", "v", "vid"]);
    // Sin prueba de borrado no se toca nada.
    assert!(restos_de_clases_borradas(&todos, |_| false, |_, _| false).is_empty());
    // Con su carpeta viva, nunca.
    assert!(restos_de_clases_borradas(&una_clase(), |_| false, |_, _| true).is_empty());
}

#[test]
fn si_hay_algo_intocable_el_grupo_entero_se_queda() {
    let todos = sin_tarjeta();
    // Una foto devuelta a proposito (o con su aviso de «borrado en otro
    // aparato»): la clase entera sigue junta, como «Clase sin contenedor».
    assert!(restos_de_clases_borradas(&todos, |m| m.id == "c2", |_, _| true).is_empty());
    // Y tambien si lo intocable es un comentario de una pieza.
    assert!(restos_de_clases_borradas(&todos, |m| m.id == "r", |_, _| true).is_empty());
}

#[test]
fn sin_la_nota_las_piezas_se_recogen_por_lo_que_dicen_ser() {
    let todos: Vec<Mensaje> = sin_tarjeta().into_iter().filter(|m| m.id != "v").collect();
    let restos = restos_de_clases_borradas(
        &todos,
        |_| false,
        |voz, viva| {
            assert_eq!(voz, "v");
            !viva
        },
    );
    // Sin la nota no se sabe de su lista: `c3` y `vid` se quedan.
    let mut van = ids(&restos);
    van.sort();
    assert_eq!(van, ["c1", "c2", "f", "pdf", "r"]);
    assert_eq!(clave_de_clase(&todos[0]), None, "vid no dice ser de nadie");
}

#[test]
fn lo_que_se_va_despues_que_su_clase_va_con_la_entrada_de_su_clase() {
    let todos = sin_tarjeta();
    let tirada = una_clase()[0].clone();
    let papelera = ClasesEnLaPapelera::de([(&tirada, "UIDCARPETA", None)], &HashSet::new());
    assert!(papelera.carpeta_tirada("v"));
    assert!(!papelera.nota_tirada("v"));
    assert_eq!(papelera.entrada_de("v"), Some("UIDCARPETA"));
    let g = grupos_de_restos(&todos, HashMap::new(), &papelera);
    // Todo lo de la clase, y lo que contesta a la nota, con la carpeta.
    for id in ["v", "c1", "c2", "f", "pdf"] {
        assert_eq!(g.get(id).map(String::as_str), Some("UIDCARPETA"), "{id}");
    }
    assert!(!g.contains_key("s"));
    // Lo del lote que se esta tirando ahora no cuenta como su entrada.
    let fuera: HashSet<String> = ["UIDCARPETA".to_string()].into();
    let sin = ClasesEnLaPapelera::de([(&tirada, "UIDCARPETA", None)], &fuera);
    assert_eq!(sin.entrada_de("v"), None);
}

#[test]
fn sin_su_clase_en_la_papelera_lo_de_una_clase_va_junto_entre_si() {
    let todos = sin_tarjeta();
    let g = grupos_de_restos(&todos, HashMap::new(), &ClasesEnLaPapelera::default());
    // Con la nota en el lote, ella es la entrada.
    let nota = todos.iter().find(|m| m.id == "v").unwrap().codigo_unico();
    assert_eq!(g.get("c1"), Some(&nota));
    assert!(!g.contains_key("v"), "la nota no se apunta a si misma");
    // Sin la nota, con la primera pieza por su hora.
    let piezas: Vec<Mensaje> = todos
        .iter()
        .filter(|m| ["c1", "c2"].contains(&m.id.as_str()))
        .cloned()
        .collect();
    let g = grupos_de_restos(&piezas, HashMap::new(), &ClasesEnLaPapelera::default());
    assert_eq!(g.get("c2"), Some(&piezas[0].codigo_unico()));
    assert!(!g.contains_key("c1"));
    // Una sola pieza sin su clase no hace grupo.
    assert!(
        grupos_de_restos(&piezas[..1], HashMap::new(), &ClasesEnLaPapelera::default()).is_empty()
    );
}
