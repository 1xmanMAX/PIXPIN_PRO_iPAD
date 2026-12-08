//! Las pruebas de las figuras propias que viajan: `FigurasQueViajanTest.kt`
//! de Android una a una, entre «telefonos» de mentira que se hablan por un
//! socket con el protocolo y el cifrado de verdad, mas el cable byte a byte
//! y un aparato de antes que no sabe de figuras. Las figuras son bytes
//! inventados en `figuras-propias/<id>.png`: el paso no mira dentro.

use std::path::{Path, PathBuf};
use std::time::{Duration, UNIX_EPOCH};

use super::*;
use crate::disco::Disco;
use crate::disco_android::DiscoAndroid;
use crate::disco_android::prueba::{Reloj, conectado, crear_grupo, presentar};
use crate::mensajes::{Peticion, Respuesta};
use crate::protocolo::Hecho;

const T0: i64 = 1_790_000_000_000;

struct Tres {
    dir: PathBuf,
    tel: DiscoAndroid,
    tab: DiscoAndroid,
    reloj: Reloj,
}

impl Drop for Tres {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn montar(etiqueta: &str) -> Tres {
    let dir =
        std::env::temp_dir().join(format!("pixpin-figuras-{etiqueta}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let tel = DiscoAndroid::nuevo(dir.join("telefono/files"), "tel");
    let tab = DiscoAndroid::nuevo(dir.join("tableta/files"), "tab");
    presentar(&tel, "id-tel", "Teléfono");
    presentar(&tab, "id-tab", "Tableta");
    let reloj = Reloj::nuevo();
    reloj.saltar(T0 - reloj.ahora());
    crear_grupo(&tel, "ABCDE23456", reloj.ahora());
    conectado(&tab, &tel, true, Some("ABCDE23456"), &reloj, |_| {}).unwrap();
    Tres {
        dir,
        tel,
        tab,
        reloj,
    }
}

/// Una vuelta, solo las figuras.
fn sincronizar(desde: &DiscoAndroid, hacia: &DiscoAndroid, reloj: &Reloj) -> Hecho {
    let mut hecho = Hecho::default();
    let ahora = reloj.ahora();
    let ok = conectado(desde, hacia, false, None, reloj, |s| {
        s.figuras(&mut hecho, ahora, &mut |_| {})
    })
    .unwrap()
    .unwrap();
    assert!(ok, "el otro sabe de figuras");
    hecho
}

fn hacer(d: &DiscoAndroid, id: &str, cuando: i64, bytes: usize, semilla: u8) -> PathBuf {
    let dir = carpeta(&d.raiz());
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join(format!("{id}.png"));
    let datos: Vec<u8> = (0..bytes)
        .map(|i| (i as u8).wrapping_mul(31).wrapping_add(semilla))
        .collect();
    std::fs::write(&f, datos).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&f)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_millis(cuando as u64))
        .unwrap();
    f
}

fn semilla_de(id: &str) -> u8 {
    id.bytes()
        .fold(0u8, |a, b| a.wrapping_mul(7).wrapping_add(b))
}

fn figuras(d: &DiscoAndroid) -> Vec<String> {
    locales(&d.raiz()).into_keys().collect()
}

fn hora(f: &Path) -> i64 {
    crate::disco::milis(&std::fs::metadata(f).unwrap())
}

#[test]
fn las_figuras_de_cada_uno_pasan_al_otro_con_su_hora_y_no_se_repiten() {
    let t = montar("pasan");
    // Mas de un trozo.
    hacer(
        &t.tel,
        "m1a-tel1",
        T0 - 60_000,
        1_300_000,
        semilla_de("m1a-tel1"),
    );
    hacer(
        &t.tab,
        "m1b-tab1",
        T0 - 30_000,
        2000,
        semilla_de("m1b-tab1"),
    );
    let h = sincronizar(&t.tel, &t.tab, &t.reloj);
    assert_eq!(h.figuras, 2);
    assert_eq!(figuras(&t.tel), ["m1a-tel1", "m1b-tab1"]);
    assert_eq!(figuras(&t.tel), figuras(&t.tab));
    let a = abrir(&t.tel.raiz(), "m1a-tel1").unwrap();
    let b = abrir(&t.tab.raiz(), "m1a-tel1").unwrap();
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    // El orden de «Mias» va por la hora: llega con la suya.
    assert_eq!(hora(&a), hora(&b));
    // Otra vuelta, al reves: ya estan iguales.
    let otra = sincronizar(&t.tab, &t.tel, &t.reloj);
    assert_eq!((otra.figuras, otra.figuras_quitadas), (0, 0));
}

#[test]
fn borrar_una_en_un_aparato_la_borra_en_el_otro_y_no_vuelve() {
    let t = montar("borrar");
    hacer(&t.tel, "m1a-uno", T0 - 60_000, 2000, 1);
    hacer(&t.tel, "m1a-dos", T0 - 50_000, 2000, 2);
    sincronizar(&t.tel, &t.tab, &t.reloj);
    assert_eq!(figuras(&t.tab), ["m1a-dos", "m1a-uno"]);
    // Borrada en la tableta, como hace «Mias» (borrar el fichero).
    std::fs::remove_file(abrir(&t.tab.raiz(), "m1a-uno").unwrap()).unwrap();
    t.reloj.saltar(5000);
    // Dirige el telefono: es el quien la quita de su carpeta.
    let h = sincronizar(&t.tel, &t.tab, &t.reloj);
    assert_eq!(figuras(&t.tel), ["m1a-dos"]);
    assert_eq!(h.figuras_quitadas, 1);
    assert_eq!(h.figuras, 0, "la borrada no vuelve a pasar");
    sincronizar(&t.tel, &t.tab, &t.reloj);
    sincronizar(&t.tab, &t.tel, &t.reloj);
    assert_eq!(figuras(&t.tab), ["m1a-dos"]);
    assert_eq!(figuras(&t.tel), ["m1a-dos"]);
    // La lapida se queda en el registro.
    assert!(!leer(&t.tel.raiz()).por_id()["m1a-uno"].viva());
}

#[test]
fn una_que_aun_no_llego_no_cuenta_como_borrada() {
    let t = montar("nueva");
    hacer(&t.tel, "m1a-nueva", T0, 2000, 3);
    // La tableta mira lo suyo antes de saber nada: no la tenia.
    poner_al_dia(&t.tab.raiz(), t.reloj.ahora()).unwrap();
    sincronizar(&t.tab, &t.tel, &t.reloj);
    assert_eq!(figuras(&t.tab), ["m1a-nueva"]);
    assert_eq!(figuras(&t.tel), ["m1a-nueva"]);
}

#[test]
fn el_mismo_recorte_pegado_en_los_dos_aparatos_se_queda_en_una_sola_figura() {
    let t = montar("repetida");
    hacer(&t.tel, "m1a-zzzz", T0 - 2000, 2000, 7);
    hacer(&t.tab, "m1a-aaaa", T0 - 1000, 2000, 7);
    hacer(&t.tab, "m1c-otra", T0 - 500, 2000, 9);
    sincronizar(&t.tel, &t.tab, &t.reloj);
    assert_eq!(figuras(&t.tel), ["m1a-aaaa", "m1c-otra"]);
    assert_eq!(figuras(&t.tab), ["m1a-aaaa", "m1c-otra"]);
    let h = sincronizar(&t.tab, &t.tel, &t.reloj);
    assert_eq!(h.figuras, 0);
    assert_eq!(figuras(&t.tel), ["m1a-aaaa", "m1c-otra"]);
}

#[test]
fn lo_borrado_en_un_tercero_llega_a_todos_pasando_por_el_de_en_medio() {
    let t = montar("tercero");
    let pc = DiscoAndroid::nuevo(t.dir.join("tercero/files"), "ter");
    presentar(&pc, "id-ter", "Portátil");
    conectado(&pc, &t.tel, true, Some("ABCDE23456"), &t.reloj, |_| {}).unwrap();
    hacer(&t.tel, "m1a-viaja", T0, 2000, 4);
    sincronizar(&t.tel, &t.tab, &t.reloj);
    sincronizar(&pc, &t.tel, &t.reloj);
    assert_eq!(figuras(&pc), ["m1a-viaja"]);
    std::fs::remove_file(abrir(&pc.raiz(), "m1a-viaja").unwrap()).unwrap();
    t.reloj.saltar(60_000);
    sincronizar(&pc, &t.tel, &t.reloj);
    assert!(figuras(&t.tel).is_empty());
    sincronizar(&t.tel, &t.tab, &t.reloj);
    assert!(figuras(&t.tab).is_empty());
}

#[test]
fn un_aparato_de_antes_contesta_no_se_y_la_vuelta_sigue() {
    let t = montar("antes");
    crate::protocolo::sin_figuras::fingir(&t.tab.raiz());
    hacer(&t.tel, "m1a-sola", T0, 2000, 5);
    let r = conectado(&t.tel, &t.tab, false, None, &t.reloj, |s| {
        let mut h = Hecho::default();
        let sabe = s.figuras(&mut h, T0, &mut |_| {}).unwrap();
        // La conversacion sigue sana: otra peticion se contesta.
        let catalogo = s.pedir_sin_lanzar(&Peticion::de("catalogo")).unwrap();
        (sabe, h, catalogo.error)
    })
    .unwrap();
    assert!(!r.0, "no sabe de figuras");
    assert_eq!(r.1, Hecho::default());
    assert_eq!(r.2, None);
    assert!(figuras(&t.tab).is_empty());
    assert_eq!(figuras(&t.tel), ["m1a-sola"]);
}

#[test]
fn juntar_da_lo_mismo_en_los_dos_sentidos() {
    let e = |id: &str, r: &str, cuando: i64, borrada: Option<i64>| Entrada {
        id: id.into(),
        resumen: r.into(),
        bytes: 10,
        cuando,
        borrada,
        ..Default::default()
    };
    let a = vec![
        e("x", "r1", 100, None),
        e("y", "r2", 200, Some(500)),
        e("w", "r9", 50, None),
    ];
    let b = vec![
        e("y", "r2", 200, None),
        e("z", "r1", 300, None),
        e("w", "r9", 50, Some(700)),
    ];
    let ab = juntar(&a, &b);
    assert_eq!(ab, juntar(&b, &a));
    let p: HashMap<String, Entrada> = ab.into_iter().map(|e| (e.id.clone(), e)).collect();
    assert!(!p["y"].viva(), "borrada en uno, borrada");
    assert!(!p["w"].viva());
    assert!(p["x"].viva(), "de las dos iguales queda la de nombre menor");
    assert!(!p["z"].viva());
    assert_eq!(p["z"].borrada, Some(300));
}

#[test]
fn un_nombre_con_ruta_o_raro_no_se_acepta() {
    for malo in ["../fuera", "a/b", "", "..", "x\\y", "ñandú", "a b"] {
        assert!(id_valido(Some(malo)).is_err(), "{malo}");
    }
    assert!(id_valido(None).is_err());
    assert_eq!(id_valido(Some("miu7x2k-a9z0")).unwrap(), "miu7x2k-a9z0");
}

#[test]
fn el_cable_es_el_de_android() {
    // Las entradas, como las escribe kotlinx (sin lo que va por omision).
    let l = vec![
        Entrada {
            id: "m1a-uno".into(),
            resumen: "ab".into(),
            bytes: 10,
            cuando: 100,
            borrada: None,
            ..Default::default()
        },
        Entrada {
            borrada: Some(5),
            ..Entrada::nueva("m1a-dos")
        },
    ];
    assert_eq!(
        entradas_a_texto(&l),
        r#"[{"id":"m1a-uno","resumen":"ab","bytes":10,"cuando":100},{"id":"m1a-dos","borrada":5}]"#
    );
    assert_eq!(entradas_de_texto(&entradas_a_texto(&l)), l);
    // Lo que no se entiende es una lista vacia; los campos de mas se ignoran.
    assert!(entradas_de_texto("no").is_empty());
    assert_eq!(
        entradas_de_texto(r#"[{"id":"a","nuevo":1}]"#),
        vec![Entrada::nueva("a")]
    );
    // La respuesta a `figuras`.
    let r = Respuesta {
        figuras: Some("[]".into()),
        tengo: vec!["a".into()],
        ..Default::default()
    };
    assert_eq!(
        serde_json::to_string(&r).unwrap(),
        r#"{"tengo":["a"],"figuras":"[]"}"#
    );
    let p = Peticion {
        t: PON.into(),
        ruta: Some("a".into()),
        bytes: 3,
        ..Default::default()
    };
    let j = serde_json::to_string(&p).unwrap();
    assert!(j.starts_with(r#"{"t":"ponfigura""#), "{j}");
    assert!(
        j.contains(r#""ruta":"a""#) && j.contains(r#""bytes":3"#),
        "{j}"
    );
    // El registro de Android se lee tal cual.
    let e: Estado =
        serde_json::from_str(r#"{"entradas":[{"id":"a","resumen":"r"}],"tenia":["a"]}"#).unwrap();
    assert_eq!(e.tenia.len(), 1);
    assert_eq!(e.entradas[0].resumen, "r");
}

/// Una figura vectorial inventada (lo que da «Tomar del PDF»): un SVG propio
/// pequeno.
fn hacer_svg(d: &DiscoAndroid, id: &str, cuando: i64) -> PathBuf {
    let dir = carpeta(&d.raiz());
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join(format!("{id}.svg"));
    std::fs::write(
        &f,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" data-pindesk=\"tomar-1\" viewBox=\"0 0 20 10\" width=\"20pt\" height=\"10pt\"><path d=\"M2 2L18 2L18 8L2 8Z\" fill=\"#000000\"/></svg>",
    )
    .unwrap();
    std::fs::File::options()
        .write(true)
        .open(&f)
        .unwrap()
        .set_modified(UNIX_EPOCH + Duration::from_millis(cuando as u64))
        .unwrap();
    f
}

fn extension(f: &Path) -> &str {
    f.extension().and_then(|x| x.to_str()).unwrap_or("")
}

#[test]
fn una_figura_vectorial_viaja_como_svg_y_se_borra_en_los_dos() {
    let t = montar("svg");
    hacer_svg(&t.tel, "m1a-vec", T0 - 60_000);
    hacer(&t.tab, "m1b-foto", T0 - 30_000, 2000, 6);
    let h = sincronizar(&t.tel, &t.tab, &t.reloj);
    assert_eq!(h.figuras, 2);
    let a = abrir(&t.tel.raiz(), "m1a-vec").unwrap();
    let b = abrir(&t.tab.raiz(), "m1a-vec").unwrap();
    assert_eq!(extension(&b), "svg", "llega con su extension");
    assert_eq!(std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
    assert_eq!(leer(&t.tab.raiz()).por_id()["m1a-vec"].ext, SVG);
    // La foto sigue siendo PNG.
    assert_eq!(extension(&abrir(&t.tel.raiz(), "m1b-foto").unwrap()), "png");
    // Borrada en la tableta, se borra en el telefono.
    std::fs::remove_file(&b).unwrap();
    t.reloj.saltar(1000);
    // Dirige el telefono: es el quien la quita de su carpeta.
    let otra = sincronizar(&t.tel, &t.tab, &t.reloj);
    assert_eq!(otra.figuras_quitadas, 1);
    assert_eq!(figuras(&t.tel), ["m1b-foto"]);
}

#[test]
fn al_juntar_con_un_aparato_de_antes_la_vectorial_no_pierde_su_extension() {
    let nueva = Entrada {
        id: "x".into(),
        resumen: "r1".into(),
        bytes: 10,
        cuando: 100,
        borrada: None,
        ext: SVG.into(),
    };
    let de_antes = Entrada {
        ext: PNG.into(),
        ..nueva.clone()
    };
    assert_eq!(
        juntar(
            std::slice::from_ref(&nueva),
            std::slice::from_ref(&de_antes)
        )[0]
        .ext,
        SVG
    );
    assert_eq!(
        juntar(
            std::slice::from_ref(&de_antes),
            std::slice::from_ref(&nueva)
        )[0]
        .ext,
        SVG
    );
    // Un registro de antes (sin «ext») se lee como PNG, y una PNG no
    // escribe «ext»; una SVG si.
    assert_eq!(
        entradas_de_texto(r#"[{"id":"y","resumen":"r"}]"#)[0].ext,
        PNG
    );
    assert!(!entradas_a_texto(std::slice::from_ref(&de_antes)).contains("ext"));
    assert!(entradas_a_texto(&[nueva]).contains(r#""ext":"svg""#));
}

#[test]
fn la_extension_se_mira_por_el_contenido() {
    assert_eq!(extension_de_bytes(b"\xEF\xBB\xBF  <svg/>"), SVG);
    assert_eq!(extension_de_bytes(b"\n<?xml version=\"1.0\"?><svg/>"), SVG);
    assert_eq!(extension_de_bytes(b"\x89PNG\r\n\x1a\n"), PNG);
    assert_eq!(extension_de_bytes(b""), PNG);
}
