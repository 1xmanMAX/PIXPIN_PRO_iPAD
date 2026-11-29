//! Lo del panel de piezas que va sin pantalla (Android 0.250 y 0.251,
//! `HojaDePiezasTest` y `LupaDeLaMuestraTest` del movil): la zona que se ve,
//! la pieza que se corre para caber en ella, «Poner» al centro, el formato
//! de los favoritos que viaja, la muestra y la lupa de la previsualizacion.

use super::catalogo::Entrada;
use super::favoritos;
use super::lupa::{self, Lupa, Marco};
use super::mano::{ManoDePiezas, Toque};
use super::muestra;
use super::zona_visible::{self, Caja};
use super::*;
use crate::escena::Escena;
use crate::vector::Punto2;

fn medir(texto: &str, _familia: u8, tam: f64) -> (f64, f64) {
    let renglones: Vec<&str> = texto.split('\n').collect();
    let ancho = renglones
        .iter()
        .map(|r| r.chars().count() as f64 * tam * 0.6)
        .fold(0.0, f64::max);
    (ancho, renglones.len() as f64 * tam * 1.25)
}

fn caja_de(escena: &Escena, ids: &[u64]) -> Caja {
    let v: Vec<crate::Elemento> = ids
        .iter()
        .filter_map(|id| escena.buscar(*id).cloned())
        .collect();
    muestra::caja_de(&v).expect("algo puesto")
}

const PANTALLA: Caja = Caja::nueva(0.0, 0.0, 1000.0, 2000.0);

#[test]
fn la_zona_visible_quita_la_hoja_de_abajo_el_panel_del_lado_y_la_barra() {
    let hoja_abajo = Caja::nueva(0.0, 1100.0, 1000.0, 2000.0);
    assert_eq!(
        zona_visible::de(PANTALLA, &[hoja_abajo]),
        Caja::nueva(0.0, 0.0, 1000.0, 1100.0)
    );
    let panel = Caja::nueva(600.0, 0.0, 1000.0, 2000.0);
    let barra = Caja::nueva(200.0, 1850.0, 800.0, 2000.0);
    let zona = zona_visible::de(PANTALLA, &[panel, barra]);
    assert_eq!(zona, Caja::nueva(0.0, 0.0, 600.0, 1850.0));
    assert!(!zona_visible::solapa(zona, &[panel, barra]));
    // El panel del PC, a la izquierda y de alto completo, y la barra arriba.
    let pc = Caja::nueva(0.0, 0.0, 1600.0, 900.0);
    let izquierda = Caja::nueva(16.0, 16.0, 416.0, 884.0);
    let arriba = Caja::nueva(500.0, 0.0, 1100.0, 64.0);
    assert_eq!(
        zona_visible::de(pc, &[izquierda, arriba]),
        Caja::nueva(416.0, 64.0, 1600.0, 900.0)
    );
    // Una tapa que lo cubre todo no deja la zona en nada.
    assert_eq!(
        zona_visible::de(pc, &[Caja::nueva(-10.0, -10.0, 2000.0, 2000.0)]),
        pc
    );
}

#[test]
fn encajar_corre_lo_justo_o_al_centro_y_lo_grande_a_la_esquina() {
    let zona = Caja::nueva(0.0, 0.0, 600.0, 1000.0);
    assert_eq!(
        zona_visible::encajar(Caja::nueva(100.0, 900.0, 300.0, 1150.0), zona, false),
        (0.0, -150.0)
    );
    assert_eq!(
        zona_visible::encajar(Caja::nueva(100.0, 100.0, 300.0, 200.0), zona, false),
        (0.0, 0.0)
    );
    assert_eq!(
        zona_visible::encajar(Caja::nueva(0.0, 0.0, 200.0, 200.0), zona, true),
        (200.0, 400.0)
    );
    assert_eq!(
        zona_visible::encajar(Caja::nueva(50.0, 0.0, 750.0, 100.0), zona, false),
        (-50.0, 0.0)
    );
}

#[test]
fn poner_a_la_vista_centra_la_pieza_y_un_clic_junto_al_panel_la_corre() {
    let mut escena = Escena::nueva();
    let mut mano = ManoDePiezas::default();
    mano.zona_visible = Some(Caja::nueva(0.0, 0.0, 800.0, 900.0));
    mano.coger(
        Receta::nueva(TipoDePieza::Nota, ColorDePieza::Cielo).con("titulo", "Nota"),
        None,
    );
    let Some(Toque::Puesto { ids, terminar }) = mano.poner_a_la_vista(&mut escena, 1.0, &medir, 0)
    else {
        panic!("«Poner» tenia que poner la nota");
    };
    assert!(terminar, "la nota no se queda en la mano");
    let (cx, cy) = caja_de(&escena, &ids).centro();
    assert!(
        (cx - 400.0).abs() <= 1.0 && (cy - 450.0).abs() <= 1.0,
        "{cx}, {cy}"
    );

    mano.coger(
        Receta::nueva(TipoDePieza::Sello, ColorDePieza::Amarillo)
            .con("texto", "APROBADO")
            .con("tinta", tintas::VERDE),
        None,
    );
    let Toque::Puesto { ids, .. } = mano.tocar(
        &mut escena,
        Punto2::nuevo(780.0, 890.0),
        1.0,
        &[],
        &medir,
        0,
    ) else {
        panic!("el sello se pone de un clic");
    };
    let nueva = caja_de(&escena, &ids);
    assert!(nueva.x2 <= 800.01 && nueva.y2 <= 900.01, "{nueva:?}");

    // Las de dos toques no se ponen con «Poner»: esperan al clic.
    mano.coger(
        Receta::nueva(TipoDePieza::Flecha, ColorDePieza::Amarillo),
        None,
    );
    assert!(mano.de_dos_toques());
    assert_eq!(mano.poner_a_la_vista(&mut escena, 1.0, &medir, 0), None);
    // Y sin zona, tampoco.
    mano.zona_visible = None;
    mano.coger(
        Receta::nueva(TipoDePieza::Nota, ColorDePieza::Amarillo),
        None,
    );
    assert_eq!(mano.poner_a_la_vista(&mut escena, 1.0, &medir, 0), None);
}

#[test]
fn la_insignia_puesta_con_poner_se_queda_en_la_mano() {
    let mut escena = Escena::nueva();
    let mut mano = ManoDePiezas::default();
    mano.zona_visible = Some(Caja::nueva(100.0, 100.0, 500.0, 300.0));
    mano.coger(
        Receta::nueva(TipoDePieza::Insignia, ColorDePieza::Coral),
        None,
    );
    let Some(Toque::Puesto { ids, terminar }) = mano.poner_a_la_vista(&mut escena, 1.0, &medir, 0)
    else {
        panic!("la insignia se pone");
    };
    assert!(!terminar);
    let (cx, cy) = caja_de(&escena, &ids).centro();
    assert!((cx - 300.0).abs() <= 1.0 && (cy - 200.0).abs() <= 1.0);
    assert_eq!(mano.tipo(), Some(TipoDePieza::Insignia));
}

#[test]
fn los_favoritos_se_escriben_y_se_leen_igual_a_escala_1_y_sin_lo_del_sitio() {
    let r = Receta::nueva(TipoDePieza::Bocadillo, ColorDePieza::Coral)
        .con_escala(2.5)
        .con("texto", "¿Y esto?")
        .con_n("dx", 30.0)
        .con_n("dy", -40.0)
        .con_n("ancho", 220.0);
    let f = favoritos::nuevo(Entrada::Bocadillo, &r, "  Duda  ", 1_800_000_000_000);
    assert_eq!(f.nombre, "Duda");
    assert!(f.id.starts_with("fav-") && f.id.len() == 16, "{}", f.id);
    assert_eq!(f.receta.escala, 1.0);
    assert_eq!(
        f.receta.numeros.iter().collect::<Vec<_>>(),
        vec![(&"ancho".to_string(), &220.0)]
    );
    let b = favoritos::Favorito {
        id: "fav-b".into(),
        borrado: true,
        ..f.clone()
    };
    let texto = favoritos::a_texto(&[f.clone(), b.clone()]);
    assert!(texto.starts_with('['));
    assert!(texto.contains("\"entrada\":\"bocadillo\""));
    assert!(texto.contains("\"tipo\":\"bocadillo\""));
    assert!(texto.contains("\"updated\":1800000000000"));
    let leidos = favoritos::de_texto(&texto);
    assert_eq!(leidos, vec![f.clone(), b]);
    assert_eq!(favoritos::vivos(&leidos), vec![f]);
    // Lo que no se entiende se salta; lo de otro aparato con campos de mas,
    // se lee y se conserva.
    let otro = r#"[{"id":"x","tipo":"nota","pieza":{"color":"lila","titulo":"A"},"updated":5,"otro":1},{"id":"y","tipo":"nada"},7]"#;
    let leidos = favoritos::de_texto(otro);
    assert_eq!(leidos.len(), 1);
    assert_eq!(leidos[0].entrada, Entrada::Nota);
    assert_eq!(leidos[0].receta.color, ColorDePieza::Lila);
    assert!(favoritos::a_texto(&leidos).contains("\"otro\":1"));
    assert!(favoritos::de_texto("no es json").is_empty());
    // El kit es una cabecera, pero se distingue por su entrada.
    let kit = favoritos::nuevo(
        Entrada::Kit,
        &Receta::nueva(TipoDePieza::Banner, ColorDePieza::Lila),
        "",
        1,
    );
    let vuelta = favoritos::de_texto(&favoritos::a_texto(&[kit]));
    assert_eq!(vuelta[0].entrada, Entrada::Kit);
    assert_eq!(vuelta[0].receta.tipo, TipoDePieza::Banner);
}

#[test]
fn los_favoritos_en_el_disco_se_guardan_renombran_y_borran_marcados() {
    let dir = std::env::temp_dir().join(format!("pindesk-favoritos-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let ruta = dir.join("android").join(favoritos::RUTA);
    assert!(favoritos::leer(&ruta).is_empty());
    let a = favoritos::nuevo(
        Entrada::Nota,
        &Receta::nueva(TipoDePieza::Nota, ColorDePieza::Menta),
        "A",
        10,
    );
    let b = favoritos::nuevo(
        Entrada::Sello,
        &Receta::nueva(TipoDePieza::Sello, ColorDePieza::Amarillo),
        "B",
        20,
    );
    assert!(favoritos::guardar(&ruta, a.clone()));
    assert!(favoritos::guardar(&ruta, b.clone()));
    assert_eq!(
        favoritos::vivos(&favoritos::leer(&ruta))
            .iter()
            .map(|f| f.nombre.as_str())
            .collect::<Vec<_>>(),
        vec!["B", "A"]
    );
    assert!(favoritos::renombrar(&ruta, &a.id, "  Aviso ", 30));
    assert!(favoritos::borrar(&ruta, &b.id, 40));
    let todos = favoritos::leer(&ruta);
    assert_eq!(todos.len(), 2, "el borrado se queda, marcado");
    let vivos = favoritos::vivos(&todos);
    assert_eq!(vivos.len(), 1);
    assert_eq!(vivos[0].nombre, "Aviso");
    assert_eq!(vivos[0].updated, 30);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn un_favorito_cargado_da_los_mismos_elementos_que_la_pieza() {
    let r = Receta::nueva(TipoDePieza::Nota, ColorDePieza::Menta)
        .con("emoji", "📌")
        .con("titulo", "Ojo aquí")
        .con_n("ancho", 220.0);
    let f = favoritos::nuevo(Entrada::Nota, &r, "Aviso verde", 1);
    let leido = &favoritos::de_texto(&favoritos::a_texto(&[f]))[0];
    let json = |v: Vec<crate::Elemento>| {
        v.iter()
            .map(|e| (e.caja(), e.figura.clone()))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        json(muestra::elementos(
            Some(leido.entrada),
            &leido.receta,
            None,
            &medir,
            1.0,
            0
        )),
        json(muestra::elementos(
            Some(Entrada::Nota),
            &r,
            None,
            &medir,
            1.0,
            0
        ))
    );
}

#[test]
fn la_muestra_es_la_pieza_con_lo_que_aun_no_sabe_y_el_kit_entero() {
    let bocadillo = muestra::elementos(
        Some(Entrada::Bocadillo),
        &Receta::nueva(TipoDePieza::Bocadillo, ColorDePieza::Amarillo).con("texto", "Hola"),
        None,
        &medir,
        1.0,
        0,
    );
    assert!(!bocadillo.is_empty());
    let cabecera = Receta::nueva(TipoDePieza::Banner, ColorDePieza::Lila).con("titulo", "Rev");
    let acta = Receta::nueva(TipoDePieza::Acta, ColorDePieza::Lila).con("titulo", "Acta");
    let solo = muestra::elementos(Some(Entrada::Banner), &cabecera, None, &medir, 1.0, 0);
    let kit = muestra::elementos(Some(Entrada::Kit), &cabecera, Some(&acta), &medir, 1.0, 0);
    assert!(kit.len() > solo.len());
    let (arriba, todo) = (
        muestra::caja_de(&solo).unwrap(),
        muestra::caja_de(&kit).unwrap(),
    );
    assert!(todo.y2 > arriba.y2 + 20.0, "el acta va debajo");
    // A escala 2, el doble de grande.
    let doble = muestra::elementos(Some(Entrada::Banner), &cabecera, None, &medir, 2.0, 0);
    let d = muestra::caja_de(&doble).unwrap();
    assert!((d.ancho() / arriba.ancho() - 2.0).abs() < 0.1);
}

// --- La lupa: una caja de 400 x 200 px y una pieza de 180 x 80 unidades
// (200 x 100 con su margen): encaja a 2 px/unidad.

fn marco() -> Marco {
    Marco::de(
        Caja::nueva(0.0, 0.0, 180.0, 80.0),
        400.0,
        200.0,
        lupa::ESCALA_MAXIMA,
    )
}

fn cerca(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn el_encaje_es_la_escala_que_hace_caber_la_pieza_sin_pasar_del_tope() {
    assert!(cerca(marco().base(), 2.0));
    let tope = Marco::de(Caja::nueva(0.0, 0.0, 180.0, 80.0), 400.0, 200.0, 1.0);
    assert!(cerca(tope.base(), 1.0));
    assert!(Lupa::default().encajada());
    assert_eq!(Lupa::default().porciento(), 100);
}

#[test]
fn pellizcar_cambia_la_escala_dentro_de_sus_limites() {
    let m = marco();
    let mut l = Lupa::default().pellizcar(&m, 1.5, (0.0, 0.0), (0.0, 0.0));
    assert!(cerca(l.zoom, 1.5));
    assert!(cerca(l.escala(&m), 3.0));
    for _ in 0..20 {
        l = l.pellizcar(&m, 2.0, (0.0, 0.0), (0.0, 0.0));
    }
    assert!(cerca(l.zoom, lupa::MAXIMO));
    for _ in 0..40 {
        l = l.pellizcar(&m, 0.5, (0.0, 0.0), (0.0, 0.0));
    }
    assert!(cerca(l.zoom, lupa::MINIMO));
    // Lo que no es un numero no rompe nada.
    assert!(cerca(
        l.pellizcar(&m, f64::NAN, (0.0, 0.0), (0.0, 0.0)).zoom,
        lupa::MINIMO
    ));
}

#[test]
fn el_punto_bajo_el_raton_se_queda_quieto_al_pellizcar() {
    let m = marco();
    // 50 px a la derecha y 20 abajo del centro: a 2 px/unidad, el punto
    // (25, 10) de la pieza.
    let z = Lupa::default().pellizcar(&m, 2.0, (50.0, 20.0), (0.0, 0.0));
    assert!(cerca(z.cx + 50.0 / z.escala(&m), 25.0));
    assert!(cerca(z.cy + 20.0 / z.escala(&m), 10.0));
    // La rueda, igual: una muesca hacia arriba acerca y deja quieto el punto.
    let r = Lupa::default().rueda(&m, 120, (50.0, 20.0));
    assert!(r.zoom > 1.0);
    assert!(cerca(r.cx + 50.0 / r.escala(&m), 25.0));
    assert!(Lupa::default().rueda(&m, -120, (0.0, 0.0)).zoom < 1.0);
}

#[test]
fn el_doble_clic_amplia_por_dos_en_ese_punto_y_otro_vuelve_a_encajar() {
    let m = marco();
    let dos = Lupa::default().doble_toque(&m, -100.0, 0.0);
    assert!(cerca(dos.zoom, 2.0));
    assert!(dos.cx < 0.0, "el centro no se fue hacia el clic: {dos:?}");
    assert!(!dos.encajada());
    assert!(dos.doble_toque(&m, 30.0, 30.0).encajada());
}

#[test]
fn mas_y_menos_van_a_pasos_y_arrastrar_solo_mueve_ampliada_sin_dejar_la_pieza_fuera() {
    let m = marco();
    let mas = Lupa::default().mas(&m);
    assert!(cerca(mas.zoom, lupa::PASO));
    assert!(cerca(mas.menos(&m).zoom, 1.0));
    // Encajada no hay nada que mover.
    assert!(Lupa::default().mover(&m, 80.0, 40.0).encajada());
    // Ampliada x3 (6 px/unidad): se ven 400/6 = 66,7 unidades de las 200; se
    // puede ir hasta el canto, no mas.
    let tres = Lupa::nueva(3.0, 0.0, 0.0);
    assert!(cerca(tres.mover(&m, -30.0, 0.0).cx, 5.0));
    let al_canto = tres.mover(&m, -100_000.0, -100_000.0);
    assert!(cerca(al_canto.cx, 100.0 - 400.0 / 12.0));
    assert!(cerca(al_canto.cy, 50.0 - 200.0 / 12.0));
    // Si la pieza se encoge al tocar sus ajustes, el centro vuelve a entrar.
    let pequena = Marco::de(Caja::nueva(0.0, 0.0, 30.0, 10.0), 400.0, 200.0, 2.0);
    assert!(cerca(al_canto.ajustada(&pequena).cx, 0.0));
}
