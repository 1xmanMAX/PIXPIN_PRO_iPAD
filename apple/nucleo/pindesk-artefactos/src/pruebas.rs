//! Las de `ArtefactosTest.kt` de Android, y alguna mas.

use super::*;
use serde_json::{Map, Value};

fn args(s: &str) -> Map<String, Value> {
    match serde_json::from_str::<Value>(s).unwrap() {
        Value::Object(o) => o,
        _ => panic!("no es un objeto"),
    }
}

const BUENA: &str = r#"<!doctype html><html><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
        <style>body{margin:0}</style></head><body><button id="b">+</button><script>
        let n = 0; const re = /a[}]b/g; document.getElementById('b').onclick = () => { n++; if (n > 2) { console.log(`n=${n}`) } };
        </script></body></html>"#;

#[test]
fn crear_una_miniapp_valida_y_sin_avisos() {
    let p = validar(
        CREAR,
        &args(r#"{"nombre":"Mi calculadora!.html","contenido":"x"}"#),
    )
    .unwrap();
    let Pedido::Crear { nombre, .. } = p else {
        panic!()
    };
    assert_eq!(nombre, "Mi calculadora_.html");
    assert_eq!(revisar("a.html", BUENA), Vec::<String>::new());
    assert!(con_revision("a.html", BUENA).starts_with("Revision: bien"));
}

#[test]
fn el_html_cortado_se_detecta() {
    let cortado = &BUENA[..BUENA.find("n++;").unwrap()];
    let r = revisar("a.html", cortado);
    assert!(r.iter().any(|x| x.contains("</html>")), "{r:?}");
    assert!(r.iter().any(|x| x.contains("<script>")), "{r:?}");
    let sin_cierre = BUENA.replace("console.log(`n=${n}`) }", "console.log(1)");
    let r = revisar("a.html", &sin_cierre);
    assert!(r.iter().any(|x| x.contains("sin cerrar")), "{r:?}");
}

#[test]
fn lo_que_le_falta_a_una_miniapp() {
    let r = revisar(
        "a.html",
        "<html><body><script>alert(1); localStorage.x=1</script></body></html>",
    );
    assert!(r.iter().any(|x| x.contains("viewport")));
    assert!(r.iter().any(|x| x.contains("alert")));
    assert!(r.iter().any(|x| x.contains("localStorage")));
    assert!(r.iter().any(|x| x.contains("charset")));
    let http = revisar("a.html", r#"<html><img src = "http://x.com/a.png"></html>"#);
    assert!(http.iter().any(|x| x.contains("http://")), "{http:?}");
    // Un `<script src>` no se mira por dentro, ni se confunde «alerta(».
    let r = revisar(
        "a.html",
        r#"<html><meta charset="utf-8"><meta name="viewport"><script src="x.js"></script><script>alerta(1)</script></html>"#,
    );
    assert!(r.is_empty(), "{r:?}");
}

#[test]
fn svg_json_csv_y_js() {
    assert!(revisar("a.svg", "<svg><rect/>").len() >= 2);
    assert!(revisar("a.svg", r#"<svg xmlns="http://www.w3.org/2000/svg"></svg>"#).is_empty());
    assert!(revisar("a.json", "{\"a\": [1, 2}")[0].starts_with("no es JSON valido"));
    assert!(revisar("a.json", "{\"a\": [1, 2]}").is_empty());
    let r = revisar("a.csv", "a,b,c\n1,2,3\n4,\"5,5\",6\n7,8\n");
    assert_eq!(r, vec!["la fila 4 tiene 2 columnas y la primera 3"]);
    assert!(revisar("a.csv", "a;b\n1,5;2\n").is_empty());
    assert!(revisar("a.js", "function f() { return [1, 2; }")[0].contains("no encaja"));
    assert!(revisar("a.js", "// }\nconst s = '}'; /* ) */ f(1)").is_empty());
}

#[test]
fn una_extension_que_no_es_de_texto_no_se_crea() {
    assert!(validar(CREAR, &args(r#"{"nombre":"x.exe","contenido":"a"}"#)).is_err());
    let e = validar(CREAR, &args(r#"{"nombre":"x.pdf","contenido":"a"}"#)).unwrap_err();
    assert!(e.contains("crear_pdf"));
    let e = validar(CREAR, &args(r#"{"nombre":"x.html","contenido":"  "}"#)).unwrap_err();
    assert!(e.contains("vacio"));
    assert_eq!(nombre_limpio("C:\\tmp\\..\\a b.html", None), "a b.html");
    assert_eq!(nombre_limpio(".bashrc", None), "archivo.bashrc");
    assert_eq!(nombre_limpio("informe.txt", Some("pdf")), "informe.pdf");
    assert_eq!(nombre_limpio("Planta casa", Some("dxf")), "Planta casa.dxf");
}

#[test]
fn editar_cambia_trozos_exactos_y_todo_o_nada() {
    let t = "uno\ndos\ntres\ndos\n";
    let c = |b: &str, p: &str, todas| Cambio {
        buscar: b.into(),
        poner: p.into(),
        todas,
    };
    assert_eq!(
        editar(t, &[c("uno", "1", false)]).unwrap(),
        ("1\ndos\ntres\ndos\n".to_string(), 1)
    );
    assert!(
        editar(t, &[c("dos", "2", false)])
            .unwrap_err()
            .contains("2 veces")
    );
    assert_eq!(
        editar(t, &[c("dos", "2", true)]).unwrap(),
        ("uno\n2\ntres\n2\n".to_string(), 2)
    );
    // El segundo falla: no se aplica ninguno.
    let mal = editar(t, &[c("uno", "1", false), c("cuatro", "4", false)]).unwrap_err();
    assert!(mal.contains("no aparece") && mal.contains("cambio 2"));
    // Y dice lo mas parecido.
    let e = editar(
        "let total = 0;\nfunction sumar() {}\n",
        &[c("function sumar(a)", "", false)],
    )
    .unwrap_err();
    assert!(e.contains("linea 2"), "{e}");
    // Validado desde el modelo.
    let p = validar(
        EDITAR,
        &args(r#"{"nombre":" a.html ","cambios":[{"buscar":"x","poner":"y","todas":"sí"}]}"#),
    )
    .unwrap();
    assert_eq!(
        p,
        Pedido::Editar {
            nombre: "a.html".into(),
            cambios: vec![c("x", "y", true)]
        }
    );
    assert!(validar(EDITAR, &args(r#"{"nombre":"a","cambios":[{"buscar":""}]}"#)).is_err());
}

#[test]
fn leer_numera_y_dice_por_donde_seguir() {
    let t: String = (1..=50)
        .map(|i| format!("linea {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    let r = numerar(&t, 10, Some(12), LETRAS_AL_LEER);
    assert!(
        r.starts_with("10│ linea 10\n11│ linea 11\n12│ linea 12\n"),
        "{r}"
    );
    assert!(r.contains("sigue con desde=13"));
    assert!(numerar(&t, 1, None, 60).contains("sigue con desde="));
    assert!(numerar(&t, 1, None, LETRAS_AL_LEER).ends_with("(lineas 1–50 de 50)"));
    assert!(numerar("", 3, None, 100).contains("de 1"));
    let p = validar(LEER, &args(r#"{"nombre":"a.md","desde":"0"}"#)).unwrap();
    assert_eq!(
        p,
        Pedido::Leer {
            nombre: Some("a.md".into()),
            desde: 1,
            hasta: None
        }
    );
}

#[test]
fn el_pdf_toma_su_papel() {
    let p = validar(
        PDF,
        &args(r#"{"nombre":"informe","html":"<p>x</p>","papel":"Carta","horizontal":true}"#),
    )
    .unwrap();
    assert_eq!(
        p,
        Pedido::Pdf {
            nombre: "informe.pdf".into(),
            html: "<p>x</p>".into(),
            papel: Papel::Carta,
            horizontal: true
        }
    );
    assert!(validar(PDF, &args(r#"{"html":"x","papel":"B5"}"#)).is_err());
    let r = resultado_pdf("a.pdf", 2, Papel::A4, false, 3000, "<p>x</p>", false, false);
    assert!(r.starts_with("Creado «a.pdf» en el chat: 2 hoja(s) A4, 3 KB."));
    assert!(!r.contains("Va adjunta"));
    let r = resultado_pdf("a.pdf", 2, Papel::A4, false, 3000, "<p>x</p>", false, true);
    assert!(
        r.contains("3 KB. Va adjunta la primera hoja: revisa que se vea bien."),
        "{r}"
    );
    assert!(!r.contains("viewport"));
    let pdf = b"%PDF-1.4\n1 0 obj << /Type /Pages /Kids [2 0 R 3 0 R] >>\n2 0 obj << /Type /Page >>\n3 0 obj <</Type/Page/Parent 1 0 R>>";
    assert_eq!(hojas_de_pdf(pdf), 2);
}

#[test]
fn el_plano_sale_como_dxf_con_sus_capas_y_cotas() {
    let p = validar(
        PLANO,
        &args(
            r#"{"nombre":"Planta casa","unidades":"m",
            "capas":[{"nombre":"Muros","color":7},{"nombre":"Cotas","color":2}],
            "entidades":[
              {"tipo":"rectangulo","capa":"Muros","esquina":[0,0],"tam":[8,6]},
              {"tipo":"linea","capa":"Muros","puntos":[[4,0],[4,6]]},
              {"tipo":"arco","capa":"Puertas","centro":[4,1],"radio":0.9,"desde":90,"hasta":180},
              {"tipo":"texto","capa":"Textos","en":[1,3],"texto":"Dormitorio 24 m²"},
              {"tipo":"cota","capa":"Cotas","puntos":[[0,0],[8,0]],"separacion":-0.8}
            ]}"#,
        ),
    )
    .unwrap();
    let Pedido::Plano { nombre, plano } = p else {
        panic!()
    };
    assert_eq!(nombre, "Planta casa.dxf");
    let d = dxf::escribir(&plano);
    assert!(d.starts_with("0\nSECTION\n2\nHEADER\n"));
    assert!(d.trim_end().ends_with("0\nEOF"));
    for e in [
        "POLYLINE",
        "LINE",
        "ARC",
        "TEXT",
        "LAYER\n2\nMUROS",
        "LAYER\n2\nPUERTAS",
        "LAYER\n2\n0\n",
        "8.00",
        "$INSUNITS\n70\n6\n",
    ] {
        assert!(d.contains(e), "falta {e:?}");
    }
    assert!(d.contains("\\U+00B2"), "las tildes van escapadas");
    assert!(d.is_ascii());
    let r = dxf::resumen(&plano);
    assert!(r.starts_with("mide 8.00 × "), "{r}");
    assert!(
        r.contains("1 arco")
            && r.contains("2 polilinea")
            && r.contains("capas: MUROS, PUERTAS, TEXTOS, COTAS"),
        "{r}"
    );
    assert!(
        resultado_plano(&nombre, &plano, true, false).starts_with("Reemplazado «Planta casa.dxf»")
    );
}

#[test]
fn el_dxf_escribe_los_numeros_como_el_de_android() {
    let plano = dxf::Plano {
        unidades: "cm".into(),
        capas: vec![],
        entidades: vec![dxf::Entidad::Circulo {
            capa: "0".into(),
            centro: (1.5, -2.0),
            radio: 0.125,
        }],
    };
    let d = dxf::escribir(&plano);
    assert!(
        d.contains("CIRCLE\n8\n0\n10\n1.5\n20\n-2.0\n30\n0.0\n40\n0.125\n"),
        "{d}"
    );
    assert!(d.contains("$INSUNITS\n70\n5\n"));
    assert_eq!(dxf::medida(345.4, "cm"), "345");
}

#[test]
fn un_plano_mal_dice_que_falta() {
    let e = validar(
        PLANO,
        &args(r#"{"nombre":"x","entidades":[{"tipo":"circulo","centro":[0,0]}]}"#),
    )
    .unwrap_err();
    assert!(e.contains("radio"));
    assert!(validar(PLANO, &args(r#"{"entidades":[]}"#)).is_err());
    assert!(
        validar(PLANO, &args(r#"{"entidades":[{"tipo":"spline"}]}"#))
            .unwrap_err()
            .contains("spline")
    );
    assert!(
        validar(
            PLANO,
            &args(r#"{"unidades":"pies","entidades":[{"tipo":"linea","puntos":[[0,0],[1,1]]}]}"#)
        )
        .is_err()
    );
}

#[test]
fn cuando_el_pedido_es_de_crear() {
    assert!(pide_crear("Hazme una calculadora de notas para mi clase"));
    assert!(pide_crear("créame un PDF con el informe de la semana"));
    assert!(pide_crear(
        "dibuja el plano de mi casa? no: genera un plano de una casa de 8x6"
    ));
    assert!(pide_crear("arregla el index.html"));
    assert!(pide_crear("una miniapp para contar"));
    assert!(!pide_crear("¿qué hora es en Lima?"));
    assert!(!pide_crear("añade leche a la lista de la compra"));
    assert!(!pide_crear("haz una tabla en el lienzo"));
    assert!(!pide_crear("mira el index.htmlx"));
}

#[test]
fn las_siete_herramientas_y_sus_nombres() {
    let h = herramientas();
    let mut nombres: Vec<&str> = h.iter().map(|e| e.nombre).collect();
    // El orden de Android: Python y juntar primero.
    assert_eq!(&nombres[..2], &[PYTHON, JUNTAR]);
    nombres.sort();
    let mut todos = NOMBRES.to_vec();
    todos.sort();
    assert_eq!(nombres, todos);
    for e in &h {
        assert_eq!(e.parametros["type"], "object");
        assert!(es_artefacto(e.nombre));
    }
    assert!(!es_artefacto("dibujar_en_lienzo"));
    assert!(es_texto("plano.DXF") && es_texto("a.md") && !es_texto("a.pdf"));
    assert!(INSTRUCCIONES.contains("editar_archivo"));
    let r = resultado_crear("a.md", "# hola\n", false);
    assert!(
        r.starts_with("Creado «a.md» en el chat (2 lineas, 1 KB)"),
        "{r}"
    );
}

/// Las de `ArtefactosTest.pythonYJuntarSeValidan` de Android (v0.180.0).
#[test]
fn python_y_juntar_se_validan() {
    let Pedido::Python {
        codigo,
        archivos,
        paquetes,
    } = validar(
        PYTHON,
        &args(r#"{"codigo":"print(1)","archivos":["datos.csv"],"paquetes":["fpdf2","rm -rf /"]}"#),
    )
    .unwrap()
    else {
        panic!()
    };
    assert_eq!(codigo, "print(1)");
    assert_eq!(archivos, vec!["datos.csv"]);
    assert_eq!(
        paquetes,
        vec!["fpdf2"],
        "lo que no es un nombre de paquete, fuera"
    );
    assert!(validar(PYTHON, &args(r#"{"codigo":"  "}"#)).is_err());
    assert!(
        validar(PYTHON, &args(r#"{}"#))
            .unwrap_err()
            .contains("codigo")
    );
    let Pedido::Juntar {
        nombre,
        titulo,
        por_hoja,
        ultimas,
        pies,
        papel,
        imagenes,
        horizontal,
    } = validar(
        JUNTAR,
        &args(r#"{"nombre":"Fotos obra","titulo":"Avance semana 3","por_hoja":4,"pies":["Losa","Columnas"]}"#),
    )
    .unwrap()
    else {
        panic!()
    };
    assert_eq!(nombre, "Fotos obra.pdf");
    assert_eq!(titulo, "Avance semana 3");
    assert_eq!((por_hoja, ultimas), (4, 12));
    assert_eq!(pies, vec!["Losa", "Columnas"]);
    assert_eq!(papel, Papel::A4);
    assert!(imagenes.is_empty() && !horizontal);
    assert!(
        validar(JUNTAR, &args(r#"{"nombre":"x","por_hoja":3}"#))
            .unwrap_err()
            .contains("por_hoja")
    );
    assert!(validar(JUNTAR, &args(r#"{"nombre":"x","papel":"A5"}"#)).is_err());
    let Pedido::Juntar { ultimas, papel, .. } = validar(
        JUNTAR,
        &args(r#"{"nombre":"x","ultimas":900,"papel":"letter"}"#),
    )
    .unwrap() else {
        panic!()
    };
    assert_eq!((ultimas, papel), (200, Papel::Carta));
}

/// Los esquemas, como los de Android: lo que el modelo pide vale en las dos.
#[test]
fn los_esquemas_de_python_y_juntar_son_los_de_android() {
    let h = herramientas();
    let py = h.iter().find(|e| e.nombre == PYTHON).unwrap();
    assert_eq!(py.parametros["required"], serde_json::json!(["codigo"]));
    assert_eq!(py.parametros["properties"]["codigo"]["maxLength"], 200_000);
    assert_eq!(py.parametros["properties"]["archivos"]["maxItems"], 30);
    assert_eq!(py.parametros["properties"]["paquetes"]["maxItems"], 12);
    assert!(py.descripcion.contains("entrada/"));
    let j = h.iter().find(|e| e.nombre == JUNTAR).unwrap();
    assert_eq!(j.parametros["required"], serde_json::json!(["nombre"]));
    assert_eq!(
        j.parametros["properties"]["por_hoja"]["enum"],
        serde_json::json!([1, 2, 4, 6])
    );
    assert_eq!(
        j.parametros["properties"]["papel"]["enum"],
        serde_json::json!(["A4", "carta", "A3"])
    );
    assert!(INSTRUCCIONES.contains("ejecutar_python") && INSTRUCCIONES.contains("CAPTURA"));
}
