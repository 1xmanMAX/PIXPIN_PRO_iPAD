//! Las pruebas de las piezas: el JSON que sale es el del contrato del movil
//! (`docs/piezas-de-anotar.md`), se lee y se rehace igual, las insignias van
//! seguidas y el acta al dia.

use serde_json::Value;

use super::construir::{self, construir_json};
use super::en_escena;
use super::geometria;
use super::mano::{ManoDePiezas, Toque};
use super::*;
use crate::escena::Escena;
use crate::excalidraw;
use crate::vector::Punto2;

/// Un medidor fijo, como el `APROXIMADO` del movil: las pruebas no tienen
/// DirectWrite.
fn medir(texto: &str, _familia: u8, tam: f64) -> (f64, f64) {
    let renglones: Vec<&str> = texto.split('\n').collect();
    let ancho = renglones
        .iter()
        .map(|r| r.chars().count() as f64 * tam * 0.6)
        .fold(0.0, f64::max);
    (ancho, renglones.len() as f64 * tam * 1.25)
}

fn receta(tipo: TipoDePieza) -> Receta {
    Receta::nueva(tipo, ColorDePieza::Amarillo)
}

fn rol(v: &Value) -> &str {
    v["customData"]["rol"].as_str().unwrap_or("")
}

#[test]
fn el_azar_es_el_de_java() {
    // `new Random(42).nextDouble()` y el siguiente.
    let mut a = AzarDeJava::nuevo(42);
    assert!((a.doble() - 0.727_563_680_032_868_1).abs() < 1e-15);
    assert!((a.doble() - 0.683_223_471_759_845_4).abs() < 1e-15);
    assert_eq!(hash_de_java("hello"), 99_162_322);
    assert_eq!(hash_de_java(""), 0);
}

#[test]
fn la_receta_va_y_vuelve_por_el_json() {
    let r = receta(TipoDePieza::Nota)
        .con_color(ColorDePieza::Cielo)
        .con_escala(1.5)
        .con("titulo", "Hola")
        .con_n("ancho", 240.0);
    let j = r.a_json();
    assert_eq!(j["color"], "cielo");
    assert_eq!(j["escala"], 1.5);
    assert_eq!(j["titulo"], "Hola");
    assert!(j["ancho"].is_f64());
    let vuelta = Receta::de_json(TipoDePieza::Nota, j.as_object().unwrap());
    assert_eq!(vuelta, r);
}

#[test]
fn la_nota_lleva_sus_roles_ids_y_receta_en_el_papel() {
    let r = receta(TipoDePieza::Nota)
        .con("emoji", "📌")
        .con("titulo", "Ojo")
        .con("cuerpo", "Revisar la cota de la puerta");
    let v = construir_json(&r, "pieza-abc", &medir, 7);
    let roles: Vec<&str> = v.iter().map(rol).collect();
    assert_eq!(
        roles,
        ["sombra", "papel", "cinta", "emoji", "titulo", "cuerpo"]
    );
    for e in &v {
        assert_eq!(e["groupIds"][0], "pieza-abc");
        assert_eq!(e["customData"]["pindesk"], "nota");
        assert_eq!(e["id"].as_str().unwrap(), format!("pieza-abc-{}", rol(e)));
        // El giro de la nota: −2 grados en todas sus partes.
        assert!(e["angle"].as_f64().unwrap() < 0.0);
    }
    let papel = &v[1];
    assert_eq!(papel["customData"]["pieza"]["titulo"], "Ojo");
    assert_eq!(papel["strokeColor"], "#ffd43b");
    assert_eq!(papel["backgroundColor"], "#fff3bf");
    assert_eq!(papel["roughness"], 1);
    assert!(v[0]["customData"].get("pieza").is_none());
    assert_eq!(v[0]["opacity"], 14);
}

#[test]
fn el_emoji_va_pelado() {
    let v = construir_json(&receta(TipoDePieza::Emoji), "pieza-e", &medir, 0);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0]["customData"], serde_json::json!({"pindesk": "emoji"}));
    assert_eq!(v[0]["type"], "text");
    assert_eq!(v[0]["textAlign"], "center");
}

#[test]
fn el_marcador_no_tiene_borde() {
    let v = construir_json(
        &receta(TipoDePieza::Marcador)
            .con_n("w", 100.0)
            .con_n("h", 20.0),
        "pieza-m",
        &medir,
        0,
    );
    assert_eq!(v[0]["strokeColor"], "#ffd43b00");
    assert_eq!(v[0]["opacity"], 40);
    assert_eq!(v[0]["roundness"], Value::Null);
    // Y al leerlo, el trazo es de alfa cero: no se pinta.
    let e = &excalidraw::elementos_de_json(&v)[0];
    assert_eq!(e.trazo.a, 0.0);
}

#[test]
fn los_roles_repetidos_llevan_sufijo() {
    let v = construir_json(&receta(TipoDePieza::Membrete), "pieza-mb", &medir, 0);
    let rayas: Vec<&str> = v
        .iter()
        .map(rol)
        .filter(|r| r.starts_with("raya"))
        .collect();
    assert_eq!(rayas, ["raya", "raya-2", "raya-3"]);
}

#[test]
fn el_sello_va_en_mayusculas_y_su_marco_abraza_el_texto() {
    let v = construir_json(
        &receta(TipoDePieza::Sello)
            .con("texto", "aprobado")
            .con("tinta", tintas::VERDE),
        "pieza-s",
        &medir,
        0,
    );
    let texto = v.iter().find(|e| rol(e) == "texto").unwrap();
    assert_eq!(texto["text"], "APROBADO");
    let marco = v.iter().find(|e| rol(e) == "marco-interior").unwrap();
    assert!(marco["width"].as_f64().unwrap() > texto["width"].as_f64().unwrap());
    assert_eq!(marco["strokeColor"], tintas::VERDE);
}

#[test]
fn los_trazos_a_mano_son_freedraw_finos_y_se_repiten_con_el_grupo() {
    let r = receta(TipoDePieza::Circulo)
        .con_n("w", 100.0)
        .con_n("h", 40.0);
    let a = construir_json(&r, "pieza-c", &medir, 0);
    let b = construir_json(&r, "pieza-c", &medir, 99);
    assert_eq!(a[0]["type"], "freedraw");
    assert_eq!(a[0]["simulatePressure"], true);
    assert_eq!(a[0]["strokeWidth"], 0.8);
    assert_eq!(a[0]["points"], b[0]["points"]);
    let c = construir_json(&r, "pieza-otra", &medir, 0);
    assert_ne!(a[0]["points"], c[0]["points"]);
}

#[test]
fn la_escala_lo_agranda_todo() {
    let r = receta(TipoDePieza::Insignia).con_n("numero", 3.0);
    let uno = construir_json(&r, "pieza-i", &medir, 0);
    let dos = construir_json(&r.clone().con_escala(2.0), "pieza-i", &medir, 0);
    assert_eq!(
        dos[0]["width"].as_f64().unwrap(),
        2.0 * uno[0]["width"].as_f64().unwrap()
    );
    assert_eq!(
        dos[1]["fontSize"].as_f64().unwrap(),
        2.0 * uno[1]["fontSize"].as_f64().unwrap()
    );
    assert_eq!(uno[1]["text"], "3");
    assert_eq!(uno[1]["strokeColor"], tintas::BLANCO);
}

#[test]
fn todas_las_piezas_se_construyen_y_se_reconocen() {
    for tipo in TipoDePieza::TODOS {
        let r = receta(tipo);
        let v = construir_json(&r, "pieza-t", &medir, 0);
        assert!(!v.is_empty(), "{tipo:?} sin elementos");
        let elementos = excalidraw::elementos_de_json(&v);
        assert_eq!(elementos.len(), v.len(), "{tipo:?} pierde elementos");
        let mut escena = Escena::nueva();
        for e in elementos {
            escena.anadir(e);
        }
        let p = en_escena::piezas(&escena);
        assert_eq!(p.len(), 1, "{tipo:?}");
        assert_eq!(p[0].receta.tipo, tipo);
    }
}

/// Una escena con `n` insignias puestas con la mano.
fn con_insignias(n: usize) -> (Escena, ManoDePiezas) {
    let mut escena = Escena::nueva();
    let mut mano = ManoDePiezas::default();
    mano.coger(receta(TipoDePieza::Insignia), None);
    for i in 0..n {
        mano.texto_del_punto = format!("punto {}", i + 1);
        let t = mano.tocar(
            &mut escena,
            Punto2::nuevo(100.0 * i as f32, 0.0),
            1.0,
            &[],
            &medir,
            i as i64,
        );
        assert!(matches!(
            t,
            Toque::Puesto {
                terminar: false,
                ..
            }
        ));
    }
    (escena, mano)
}

#[test]
fn las_insignias_se_numeran_solas_y_se_renumeran_al_borrar() {
    let (mut escena, _) = con_insignias(3);
    let numeros: Vec<f64> = en_escena::insignias(&escena)
        .iter()
        .map(|p| p.receta.n("numero", 0.0))
        .collect();
    assert_eq!(numeros, [1.0, 2.0, 3.0]);
    // Se borra la 2 entera: la 3 pasa a ser la 2.
    let dos = en_escena::insignias(&escena)[1].clone();
    for id in dos.elementos {
        escena.borrar_apuntando(id);
    }
    assert!(en_escena::al_dia(&mut escena, &medir, 9));
    let p = en_escena::insignias(&escena);
    assert_eq!(p.len(), 2);
    assert_eq!(p[1].receta.n("numero", 0.0), 2.0);
    assert_eq!(p[1].receta.t("texto", ""), "punto 3");
    let numero = p[1]
        .elementos
        .iter()
        .filter_map(|id| escena.buscar(*id))
        .find(|e| en_escena::rol_de(e) == Some("numero"))
        .unwrap();
    assert!(matches!(&numero.figura, crate::Figura::Texto { texto, .. } if texto == "2"));
    // Ya seguidas, no hay nada que hacer.
    assert!(!en_escena::al_dia(&mut escena, &medir, 10));
}

#[test]
fn rehacer_conserva_los_ids_y_el_sitio() {
    let mut escena = Escena::nueva();
    let r = receta(TipoDePieza::Nota).con("titulo", "Uno");
    for e in construir::construir_en(&r, "pieza-n", 300.0, 200.0, &medir, 0) {
        escena.anadir(e);
    }
    let antes = en_escena::piezas(&escena)[0].clone();
    let papel_antes = escena.buscar(antes.base).unwrap().clone();
    let nueva = antes
        .receta
        .clone()
        .con("titulo", "Dos")
        .con_color(ColorDePieza::Lila)
        .con("cuerpo", "Un cuerpo nuevo de varias palabras");
    assert!(en_escena::rehacer(
        &mut escena,
        "pieza-n",
        &nueva,
        &medir,
        1
    ));
    let despues = en_escena::piezas(&escena)[0].clone();
    assert_eq!(despues.base, antes.base, "el papel conserva su id");
    assert_eq!(despues.receta.color, ColorDePieza::Lila);
    let papel = escena.buscar(despues.base).unwrap();
    assert!((papel.angulo - papel_antes.angulo).abs() < 1e-6);
    // Mas texto, mas alto, hacia abajo: la esquina se queda donde estaba.
    assert!(papel.alto > papel_antes.alto);
    assert!((papel.x - papel_antes.x).abs() < 0.01);
    assert!((papel.y - papel_antes.y).abs() < 0.01);
    // Deshacer lo deja como estaba, en un paso.
    assert!(escena.deshacer());
    assert_eq!(en_escena::piezas(&escena)[0].receta.t("titulo", ""), "Uno");
}

#[test]
fn el_kit_pone_cabecera_y_acta_y_el_acta_sigue_los_puntos() {
    let mut escena = Escena::nueva();
    let mut mano = ManoDePiezas::default();
    let t = |k: &str| k.to_string();
    mano.coger(
        catalogo::de_fabrica(catalogo::Entrada::Kit, ColorDePieza::Coral, &t, "22 nov"),
        Some(catalogo::acta_de_fabrica(ColorDePieza::Coral, &t)),
    );
    mano.tocar(&mut escena, Punto2::nuevo(0.0, 0.0), 1.0, &[], &medir, 0);
    assert_eq!(mano.tipo(), Some(TipoDePieza::Insignia));
    let tipos: Vec<TipoDePieza> = en_escena::piezas(&escena)
        .iter()
        .map(|p| p.receta.tipo)
        .collect();
    assert_eq!(tipos, [TipoDePieza::Banner, TipoDePieza::Acta]);
    mano.texto_del_punto = "Falta la junta".into();
    mano.tocar(&mut escena, Punto2::nuevo(50.0, 300.0), 1.0, &[], &medir, 1);
    mano.tocar(&mut escena, Punto2::nuevo(90.0, 300.0), 1.0, &[], &medir, 2);
    en_escena::al_dia(&mut escena, &medir, 3);
    let acta = en_escena::piezas(&escena)
        .into_iter()
        .find(|p| p.receta.tipo == TipoDePieza::Acta)
        .unwrap();
    assert_eq!(acta.receta.t("cuerpo", ""), "1. Falta la junta\n2.");
}

#[test]
fn el_bocadillo_y_la_flecha_piden_dos_toques_y_la_flecha_se_ata() {
    let mut escena = Escena::nueva();
    let mut mano = ManoDePiezas::default();
    mano.coger(receta(TipoDePieza::Nota).con("titulo", "N"), None);
    mano.tocar(&mut escena, Punto2::nuevo(0.0, 0.0), 1.0, &[], &medir, 0);
    let nota = en_escena::piezas(&escena)[0].clone();

    mano.coger(receta(TipoDePieza::Flecha), None);
    assert_eq!(
        mano.tocar(&mut escena, Punto2::nuevo(0.0, 0.0), 1.0, &[], &medir, 1),
        Toque::Primero
    );
    let t = mano.tocar(&mut escena, Punto2::nuevo(400.0, 0.0), 1.0, &[], &medir, 2);
    let Toque::Puesto { ids, terminar } = t else {
        panic!("sin flecha");
    };
    assert!(terminar);
    let flecha = escena.buscar(ids[0]).unwrap();
    let b = flecha.extras.enganche_inicio.as_ref().expect("atada");
    let papel = escena.buscar(nota.base).unwrap();
    assert_eq!(Some(&b.elemento), papel.extras.id_de_fichero.as_ref());
    assert!(
        papel
            .extras
            .atados
            .iter()
            .any(|a| Some(&a.id) == flecha.extras.id_de_fichero.as_ref())
    );

    mano.coger(receta(TipoDePieza::Bocadillo).con("texto", "Aqui"), None);
    assert_eq!(
        mano.tocar(
            &mut escena,
            Punto2::nuevo(500.0, 500.0),
            1.0,
            &[],
            &medir,
            3
        ),
        Toque::Primero
    );
    mano.tocar(
        &mut escena,
        Punto2::nuevo(700.0, 300.0),
        1.0,
        &[],
        &medir,
        4,
    );
    let boca = en_escena::piezas(&escena)
        .into_iter()
        .find(|p| p.receta.tipo == TipoDePieza::Bocadillo)
        .unwrap();
    assert_eq!(boca.receta.n("dx", 0.0), -200.0);
    assert_eq!(boca.receta.n("dy", 0.0), 200.0);
}

#[test]
fn el_visto_se_va_a_la_casilla_cercana() {
    let mut escena = Escena::nueva();
    let mut mano = ManoDePiezas::default();
    mano.coger(receta(TipoDePieza::Visto).con("estado", "hecho"), None);
    let casilla = [100.0, 100.0, 110.0, 110.0];
    mano.tocar(
        &mut escena,
        Punto2::nuevo(112.0, 104.0),
        1.0,
        &[casilla],
        &medir,
        0,
    );
    let p = &en_escena::piezas(&escena)[0];
    assert_eq!(p.receta.n("tamano", 0.0), 12.0);
    // Y se queda en la mano para la siguiente.
    assert!(mano.se_queda());
}

#[test]
fn las_piezas_viajan_por_el_fichero_con_su_custom_data() {
    let (escena, _) = con_insignias(2);
    let lienzo = excalidraw::con_escena(&excalidraw::Lienzo::vacio(), &escena);
    let texto = excalidraw::escribir(&lienzo);
    let json: Value = serde_json::from_str(&texto).unwrap();
    let elementos = json["elements"].as_array().unwrap();
    let base = elementos
        .iter()
        .find(|e| e["customData"]["rol"] == "circulo")
        .unwrap();
    assert_eq!(base["customData"]["pindesk"], "insignia");
    assert_eq!(base["customData"]["pieza"]["numero"], 1.0);
    let grupo = base["groupIds"][0].as_str().unwrap();
    assert!(grupo.starts_with("pieza-"));
    assert_eq!(base["id"], format!("{grupo}-circulo"));
    // Y se vuelve a abrir igual.
    let leido = excalidraw::a_escena(&excalidraw::leer(&texto).unwrap());
    let p = en_escena::insignias(&leido);
    assert_eq!(p.len(), 2);
    assert_eq!(p[1].receta.t("texto", ""), "punto 2");
}

#[test]
fn una_pieza_del_movil_se_reconoce() {
    let json = r##"{"type":"excalidraw","elements":[
      {"id":"pieza-Ab1-circulo","type":"ellipse","x":10,"y":10,"width":34,"height":34,
       "strokeColor":"#ff8787","backgroundColor":"#ff8787","groupIds":["pieza-Ab1"],"seed":5,
       "customData":{"pindesk":"insignia","rol":"circulo","pieza":{"color":"coral","escala":1.0,"numero":4.0,"texto":"Junta"}}},
      {"id":"pieza-Ab1-numero","type":"text","x":20,"y":15,"width":12,"height":20,"text":"4",
       "fontSize":19,"fontFamily":7,"strokeColor":"#ffffff","groupIds":["pieza-Ab1"],"seed":6,
       "customData":{"pindesk":"insignia","rol":"numero"}}]}"##;
    let mut escena = excalidraw::a_escena(&excalidraw::leer(json).unwrap());
    let p = en_escena::piezas(&escena);
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].receta.color, ColorDePieza::Coral);
    // Sola, es la 1: se renumera y conserva sus ids.
    assert!(en_escena::al_dia(&mut escena, &medir, 0));
    let numero = escena
        .visibles()
        .find(|e| en_escena::rol_de(e) == Some("numero"))
        .unwrap();
    assert_eq!(
        numero.extras.id_de_fichero.as_deref(),
        Some("pieza-Ab1-numero")
    );
}

#[test]
fn la_geometria_a_mano() {
    let mut azar = AzarDeJava::del_grupo("pieza-x");
    let c = geometria::circulo(100.0, 40.0, &mut azar);
    assert_eq!(c.len(), 61);
    // Da algo mas de una vuelta: el final no cierra donde empezo.
    let (a, z) = (c[0], c[60]);
    assert!((a.0 - z.0).hypot(a.1 - z.1) > 1.0);
    assert!(geometria::colita(100.0, 50.0, 10.0, 5.0).is_none());
    let cola = geometria::colita(100.0, 50.0, 200.0, 0.0).unwrap();
    assert!(cola[0].0 > 40.0 && cola[2] == (200.0, 0.0));
    assert_eq!(
        geometria::filas_de_avance("Muros=60\nCubierta = 120 %\n=5\nSuelta"),
        vec![
            ("Muros".to_string(), 60),
            ("Cubierta".to_string(), 100),
            ("Suelta".to_string(), 0)
        ]
    );
    let cajas = [[0.0, 0.0, 10.5, 2.0], [0.0, 3.0, 8.0, 5.0]];
    assert_eq!(
        geometria::cajas_de(&geometria::cajas_a_texto(&cajas)),
        cajas.to_vec()
    );
    let s = geometria::subrayado((0.0, 0.0, 100.0, 18.0), &mut azar).unwrap();
    assert!(s.iter().all(|p| p.1 > 18.0 - 4.0));
    assert!(geometria::subrayado((0.0, 0.0, 0.0, 18.0), &mut azar).is_none());
}

#[test]
fn las_escalas_de_cada_capa() {
    assert!((escala::pdf(1400.0, 595.0) - 1.764_705_882).abs() < 1e-6);
    assert_eq!(escala::imagen(400.0), 1.0);
    assert_eq!(escala::imagen(4000.0), 5.0);
    assert_eq!(escala::plano(4.0), 0.25);
}

#[test]
fn el_catalogo_no_deja_piezas_sin_sitio() {
    let todas: Vec<catalogo::Entrada> = catalogo::Categoria::TODAS
        .iter()
        .flat_map(|c| c.entradas().iter().copied())
        .collect();
    assert_eq!(todas.len(), 19);
    let t = |k: &str| k.to_string();
    for e in todas {
        if let Some(tipo) = e.tipo() {
            let r = catalogo::de_fabrica(e, ColorDePieza::Menta, &t, "1 ene");
            assert_eq!(r.tipo, tipo);
        }
    }
    let r = catalogo::con_reciente(&["😀".into(), "📌".into()], "📌");
    assert_eq!(r, ["📌", "😀"]);
}

/// La galeria (Android `8d047e0a`): todas las piezas con receta, una vez y
/// en el orden de las categorias; y la huella de su miniatura.
#[test]
fn la_galeria_trae_cada_pieza_una_vez_y_la_huella_cambia_con_la_receta() {
    let g = catalogo::para_la_galeria();
    assert_eq!(g.first(), Some(&catalogo::Entrada::Nota));
    assert!(!g.contains(&catalogo::Entrada::Nube));
    assert!(g.contains(&catalogo::Entrada::Kit));
    let sin_repetir: std::collections::HashSet<_> = g.iter().collect();
    assert_eq!(sin_repetir.len(), g.len());
    assert_eq!(
        g.len(),
        catalogo::Entrada::TODAS
            .iter()
            .filter(|e| e.tipo().is_some())
            .count()
    );

    let a = receta(TipoDePieza::Nota).con("titulo", "Ojo");
    assert_eq!(a.huella(), a.clone().huella());
    assert_ne!(a.huella(), a.clone().con("titulo", "Ojo!").huella());
    assert_ne!(a.huella(), a.clone().con_color(ColorDePieza::Lila).huella());
    assert_ne!(a.huella(), a.clone().con_n("numero", 2.0).huella());
}
