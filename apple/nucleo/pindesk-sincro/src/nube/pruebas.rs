//! **Dos aparatos y una nube falsa**: lo que sube una raya, dos personas que
//! pintan a la vez, el 409, una nube del protocolo 1, compactar y «Sin
//! conexión».

use std::io::{Read, Write};

use serde_json::{Value, json};

use super::cliente::Nube;
use super::estado::EstadoDeChat;
use super::falsa::{NubeFalsa, linea};
use super::sin_conexion::{NadaRetenido, Retencion, SinConexion};
use super::trazos;
use super::vuelta::{Informe, Opciones, vuelta_de_chat};
use crate::canonico::Json;
use crate::disco::Disco;
use crate::disco_android::DiscoAndroid;
use crate::disco_android::prueba::presentar;
use crate::kotlin;

const REL: &str = "pins/draw/d1.excalidraw.gz";

pub(super) struct Banco {
    dir: std::path::PathBuf,
    pub(super) a: DiscoAndroid,
    pub(super) b: DiscoAndroid,
}

impl Drop for Banco {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

pub(super) fn trazo(id: &str, v: i64, puntos: usize) -> Value {
    // Puntos distintos en cada trazo (como a mano): si no, el gzip del
    // lienzo entero sale casi de nada y cualquier delta pesaria mas.
    let semilla = id
        .bytes()
        .fold(7u64, |h, b| h.wrapping_mul(31).wrapping_add(b as u64));
    let p: Vec<Value> = (0..puntos as u64)
        .map(|i| {
            let x = semilla.wrapping_mul(i + 3) % 997;
            json!([x as f64 / 7.0, (x * 13 % 991) as f64 / 3.0])
        })
        .collect();
    json!({"id": id, "type": "freedraw", "x": 10, "y": 20, "version": v,
           "versionNonce": v * 7 + 1, "isDeleted": false, "points": p,
           "strokeColor": "#1e1e1e", "strokeWidth": 2})
}

pub(super) fn escribir_lienzo(d: &DiscoAndroid, escena: &Value) {
    let f = d.raiz().join(REL);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let mut e = flate2::write::GzEncoder::new(
        std::fs::File::create(&f).unwrap(),
        flate2::Compression::default(),
    );
    e.write_all(escena.to_string().as_bytes()).unwrap();
    e.finish().unwrap();
}

pub(super) fn leer_lienzo(d: &DiscoAndroid) -> Value {
    let mut s = String::new();
    flate2::read::GzDecoder::new(std::fs::File::open(d.raiz().join(REL)).unwrap())
        .read_to_string(&mut s)
        .unwrap();
    serde_json::from_str(&s).unwrap()
}

pub(super) fn ids(e: &Value) -> Vec<String> {
    let mut v: Vec<String> = trazos::versiones(e).into_keys().collect();
    v.sort();
    v
}

pub(super) fn mensaje(d: &DiscoAndroid, id: &str, texto: &str, clase: &str, referencia: Option<&str>) {
    let m = Json::de_valor(&json!({
        "id": id, "cuando": 1_000, "clase": clase, "texto": texto,
        "proyecto": "p1", "referencia": referencia, "numero": 1,
    }));
    let m = kotlin::normalizar_mensaje(&m).unwrap();
    d.aplicar_mensajes("p1", &[m.a_texto()], &[], 1_000)
        .unwrap();
}

pub(super) fn textos(d: &DiscoAndroid) -> Vec<String> {
    let mut v: Vec<String> = d
        .mensajes("p1")
        .unwrap()
        .iter()
        .filter_map(|m| kotlin::cadena(m, "texto").map(str::to_string))
        .collect();
    v.sort();
    v
}

pub(super) fn montar(etiqueta: &str) -> Banco {
    let dir = std::env::temp_dir().join(format!("pindesk-nube-{etiqueta}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let a = DiscoAndroid::nuevo(dir.join("a/files"), "a");
    let b = DiscoAndroid::nuevo(dir.join("b/files"), "b");
    presentar(&a, "id-a", "PC de Max");
    presentar(&b, "id-b", "PC de Ana");
    let p = kotlin::normalizar_proyecto(&Json::de_valor(&json!({
        "id": "p1", "nombre": "Obra", "creado": 1, "tocado": 1,
    })))
    .unwrap();
    a.guardar_proyecto(&p).unwrap();
    mensaje(&a, "m1", "planta", "DIBUJO", Some("d1"));
    for i in 0..200 {
        mensaje(
            &a,
            &format!("n{i}"),
            &format!("nota numero {i} de la obra"),
            "NOTA",
            None,
        );
    }
    let trazos: Vec<Value> = (0..300).map(|i| trazo(&format!("t{i}"), 1, 30)).collect();
    escribir_lienzo(
        &a,
        &json!({"type": "excalidraw", "version": 2, "elements": trazos, "files": {}}),
    );
    Banco { dir, a, b }
}

fn op<'a>(deltas: bool, ahora: i64, r: &'a dyn Retencion, bajar: bool) -> Opciones<'a> {
    Opciones {
        deltas,
        ahora,
        retencion: r,
        bajar,
        avisos: false,
    }
}

fn nube(f: &NubeFalsa) -> Nube<'_> {
    Nube {
        direccion: "https://nube.ejemplo".into(),
        llave: "pxn_prueba".into(),
        t: f,
    }
}

pub(super) fn anadir_trazo(d: &DiscoAndroid, id: &str) {
    let mut e = leer_lienzo(d);
    e["elements"].as_array_mut().unwrap().push(trazo(id, 1, 30));
    escribir_lienzo(d, &e);
}

#[test]
fn una_raya_sube_solo_la_raya() {
    let banco = montar("raya");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    let i = vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    assert!(i.subido);
    let (todo, _) = f.cuenta();
    // B baja el chat entero.
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true)).unwrap();
    assert_eq!(textos(&banco.b).len(), 201);
    assert_eq!(ids(&leer_lienzo(&banco.b)).len(), 300);
    f.cuenta();

    // Una raya y un texto cambiado.
    anadir_trazo(&banco.a, "raya");
    mensaje(&banco.a, "n7", "nota cambiada", "NOTA", None);
    let i: Informe =
        vuelta_de_chat(&banco.a, &n, "p1", &op(true, 12, &NadaRetenido, false)).unwrap();
    let (bytes, pedidos) = f.cuenta();
    eprintln!(
        "una raya de 30 puntos + un mensaje: parche {} B, delta {} B (antes: {todo} B el chat entero); pedidos {pedidos:?}",
        i.bytes_de_parches, i.bytes_de_objetos
    );
    assert_eq!(i.objetos, 1, "solo el delta");
    assert!(i.bytes_de_objetos < 1_000, "{}", i.bytes_de_objetos);
    assert!(i.bytes_de_parches < 2_000, "{}", i.bytes_de_parches);
    assert!(bytes < todo / 20);
    let inv = f.inventario("p1");
    assert_eq!(linea(&inv, REL).deltas().len(), 1);

    // Y B se trae solo eso.
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 13, &NadaRetenido, true)).unwrap();
    assert!(ids(&leer_lienzo(&banco.b)).contains(&"raya".to_string()));
    assert!(textos(&banco.b).contains(&"nota cambiada".to_string()));
    // Sin cambios, nada sube.
    let i = vuelta_de_chat(&banco.b, &n, "p1", &op(true, 14, &NadaRetenido, false)).unwrap();
    assert!(!i.subido, "{i:?}");
}

#[test]
fn dos_personas_pintan_a_la_vez_el_409_junta_y_quedan_las_dos_rayas() {
    let banco = montar("vez");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true)).unwrap();
    anadir_trazo(&banco.a, "de-max");
    anadir_trazo(&banco.b, "de-ana");
    mensaje(&banco.b, "ana1", "lo de Ana", "NOTA", None);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 12, &NadaRetenido, false)).unwrap();
    // B sube sin haber bajado: 409, baja, junta y vuelve a subir.
    let i = vuelta_de_chat(&banco.b, &n, "p1", &op(true, 13, &NadaRetenido, false)).unwrap();
    assert_eq!(i.conflictos, 1);
    assert!(i.subido);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 14, &NadaRetenido, true)).unwrap();
    for d in [&banco.a, &banco.b] {
        let v = ids(&leer_lienzo(d));
        assert!(v.contains(&"de-max".into()) && v.contains(&"de-ana".into()));
        assert_eq!(v.len(), 302);
        assert!(textos(d).contains(&"lo de Ana".into()));
    }
    // Lo que tiene la nube vale lo mismo.
    let inv = f.inventario("p1");
    let l = linea(&inv, REL);
    let base = super::vuelta::descomprimir(&f.objeto(&l.sha256).unwrap()).unwrap();
    let ds: Vec<Value> = l
        .deltas()
        .iter()
        .map(|d| {
            serde_json::from_str(
                &super::vuelta::descomprimir(&f.objeto(&d.sha256).unwrap()).unwrap(),
            )
            .unwrap()
        })
        .collect();
    assert_eq!(
        ids(&trazos::efectivo(&trazos::escena_de(&base), &ds)).len(),
        302
    );
}

#[test]
fn con_una_nube_del_protocolo_1_sube_el_inventario_y_el_409_tambien_junta() {
    let banco = montar("p1");
    let f = NubeFalsa::nueva(false);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(false, 10, &NadaRetenido, false)).unwrap();
    // PUT, los objetos y el PUT que confirma: dos revisiones.
    assert_eq!(f.revision("p1"), 2);
    assert!(
        f.inventario("p1")
            .archivos
            .iter()
            .all(|a| a.deltas.is_none())
    );
    vuelta_de_chat(&banco.b, &n, "p1", &op(false, 11, &NadaRetenido, true)).unwrap();
    assert_eq!(textos(&banco.b).len(), 201);
    mensaje(&banco.b, "ana1", "lo de Ana", "NOTA", None);
    anadir_trazo(&banco.b, "de-ana");
    vuelta_de_chat(&banco.b, &n, "p1", &op(false, 12, &NadaRetenido, false)).unwrap();
    mensaje(&banco.a, "max1", "lo de Max", "NOTA", None);
    anadir_trazo(&banco.a, "de-max");
    let i = vuelta_de_chat(&banco.a, &n, "p1", &op(false, 13, &NadaRetenido, false)).unwrap();
    assert_eq!(i.conflictos, 1);
    vuelta_de_chat(&banco.b, &n, "p1", &op(false, 14, &NadaRetenido, true)).unwrap();
    for d in [&banco.a, &banco.b] {
        let t = textos(d);
        assert!(t.contains(&"lo de Ana".into()) && t.contains(&"lo de Max".into()));
        assert_eq!(ids(&leer_lienzo(d)).len(), 302);
    }
}

#[test]
fn con_muchos_deltas_se_compacta() {
    let banco = montar("compactar");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    for k in 0..21 {
        anadir_trazo(&banco.a, &format!("r{k}"));
        vuelta_de_chat(&banco.a, &n, "p1", &op(true, 11 + k, &NadaRetenido, false)).unwrap();
        let nd = linea(&f.inventario("p1"), REL).deltas().len();
        assert_eq!(nd, if k < 20 { k as usize + 1 } else { 0 }, "vuelta {k}");
    }
    let est = EstadoDeChat::leer(&banco.a.sincro(), "p1");
    assert!(est.archivos[REL].deltas.is_empty());
}

#[test]
fn sin_conexion_no_sube_ve_lo_de_otros_y_al_descartar_queda_lo_de_la_nube() {
    let banco = montar("sin-conexion");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true)).unwrap();
    let sc = SinConexion::nuevo(&banco.a.sincro());
    sc.retener(&banco.a, "p1", "d1", 12).unwrap();
    assert!(sc.retenido("p1", REL));
    anadir_trazo(&banco.a, "sin-red");
    let i = vuelta_de_chat(&banco.a, &n, "p1", &op(true, 13, &sc, false)).unwrap();
    assert!(!i.subido, "lo de sin conexion no sube");
    // Ana pinta; a Max le llega al fichero y a la copia.
    anadir_trazo(&banco.b, "de-ana");
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 14, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 15, &sc, true)).unwrap();
    let v = ids(&leer_lienzo(&banco.a));
    assert!(v.contains(&"de-ana".into()) && v.contains(&"sin-red".into()));
    // Descartar: queda lo de Ana, se va lo de sin conexion.
    sc.descartar(&banco.a, "p1", "d1").unwrap();
    let v = ids(&leer_lienzo(&banco.a));
    assert!(v.contains(&"de-ana".into()) && !v.contains(&"sin-red".into()));
    assert!(!sc.retenido("p1", REL));

    // Otra vez, ahora volviendo a en linea: sube como delta.
    sc.retener(&banco.a, "p1", "d1", 16).unwrap();
    anadir_trazo(&banco.a, "sin-red-2");
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 17, &sc, false)).unwrap();
    sc.volver("p1", "d1").unwrap();
    let i = vuelta_de_chat(&banco.a, &n, "p1", &op(true, 18, &sc, false)).unwrap();
    assert!(i.subido && i.objetos == 1);
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 19, &NadaRetenido, true)).unwrap();
    assert!(ids(&leer_lienzo(&banco.b)).contains(&"sin-red-2".into()));
}

/// **La revision de urgencia por la nube** (4-nov-2026): los dos revisan
/// otra tarea de la misma lista a la vez; con el 409 se junta tarea a tarea
/// (no con la fusion generica de JSON) y lo juntado vuelve a subir.
#[test]
fn la_urgencia_de_una_lista_se_junta_por_la_nube() {
    use crate::urgencias::{self, Guardada, Tareas};
    let banco = montar("urgencia");
    mensaje(&banco.a, "ls", "# Obra\n- [ ] Mandar", "MINIAPP", None);
    let uid = kotlin::unico(
        &banco
            .a
            .mensajes("p1")
            .unwrap()
            .into_iter()
            .find(|m| kotlin::cadena(m, "id") == Some("ls"))
            .unwrap(),
    );
    let rel = format!("pins/draw/anot-{uid}.urgencia.json");
    let g = |cuando, aparato: &str| Guardada {
        consecuencia: vec![0.0, 0.5, 0.5],
        confianza: 0.6,
        bloquea: 0.0,
        plazo_ajeno: 0.0,
        piden_ya: Some(0.25),
        cuando,
        aparato: aparato.into(),
    };
    let una = |t: &str, x| Tareas::from([(t.to_string(), x)]);
    let (en_a, en_b) = (banco.a.raiz().join(&rel), banco.b.raiz().join(&rel));
    urgencias::anadir(&en_a, &una("Mandar", g(1, "a"))).unwrap();
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true)).unwrap();
    assert!(urgencias::leer(&en_b).contains_key("Mandar"), "viaja");
    urgencias::anadir(&en_a, &una("Pedir cemento", g(2, "a"))).unwrap();
    urgencias::anadir(&en_b, &una("Llamar", g(3, "b"))).unwrap();
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 12, &NadaRetenido, false)).unwrap();
    // B sube sin haber bajado: 409, baja, junta y vuelve a subir.
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 13, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 14, &NadaRetenido, true)).unwrap();
    for f in [&en_a, &en_b] {
        assert_eq!(
            urgencias::leer(f).into_keys().collect::<Vec<_>>(),
            ["Llamar", "Mandar", "Pedir cemento"],
            "en {}",
            f.display()
        );
        // Escrito como lo escribe el movil, no por la fusion generica.
        let t = std::fs::read_to_string(f).unwrap();
        assert!(
            t.starts_with("{\n  \"version\": 1,\n  \"tareas\": [\n"),
            "{t}"
        );
    }
}

/// **El avance del replanteo por la nube** (Android 0.238): los dos marcan
/// otro punto del mismo fichero a la vez; con el 409 se junta punto a punto
/// (no con la fusion generica de JSON) y lo juntado vuelve a subir.
#[test]
fn el_avance_del_replanteo_se_junta_por_la_nube() {
    use pindesk_replanteo::avance::{self as a, Avance};
    let banco = montar("replanteo");
    mensaje(&banco.a, "pt", "A1,10.0,20.0\nA2,11.0,21.0\n", "NOTA", None);
    let uid = kotlin::unico(
        &banco
            .a
            .mensajes("p1")
            .unwrap()
            .into_iter()
            .find(|m| kotlin::cadena(m, "id") == Some("pt"))
            .unwrap(),
    );
    let rel = format!("pins/draw/anot-{uid}.replanteo.json");
    let (en_a, en_b) = (banco.a.raiz().join(&rel), banco.b.raiz().join(&rel));
    a::guardar(&en_a, &Avance::default().marcar("A1", true, 1, "a")).unwrap();
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true)).unwrap();
    assert!(a::leer(&en_b).hecho("A1"), "viaja");
    a::guardar(&en_a, &Avance::default().marcar("A2", true, 2, "a")).unwrap();
    a::guardar(&en_b, &Avance::default().marcar("A1", false, 3, "b")).unwrap();
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 12, &NadaRetenido, false)).unwrap();
    // B sube sin haber bajado: 409, baja, junta y vuelve a subir.
    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 13, &NadaRetenido, false)).unwrap();
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 14, &NadaRetenido, true)).unwrap();
    for f in [&en_a, &en_b] {
        let x = a::leer(f);
        assert!(!x.hecho("A1") && x.hecho("A2"), "en {}", f.display());
        // Escrito como lo escribe el movil, no por la fusion generica.
        let t = std::fs::read_to_string(f).unwrap();
        assert!(
            t.starts_with("{\n  \"version\": 1,\n  \"puntos\": [\n"),
            "{t}"
        );
    }
}

#[test]
fn la_firma_de_yo_es_la_del_texto_del_manual() {
    let ll = crate::compartidos::Llaves::nuevas();
    let t = super::texto_de_yo("ap1", "id-a", &ll.clave());
    assert_eq!(t, format!("pixpin-nube|yo|ap1|id-a|{}", ll.clave()));
    let f = super::firma_de_yo(&ll, "ap1", "id-a");
    assert!(crate::compartidos::Llaves::verificar(
        &ll.clave(),
        t.as_bytes(),
        &f
    ));
    assert!(super::llave_valida("pxn_abcdefghijklmnop"));
    assert!(!super::llave_valida("sk_abcdefghijklmnop"));
}

/// Un archivo de `bytes` bytes que no se comprime solo (como una foto).
fn adjunto(d: &DiscoAndroid, rel: &str, bytes: usize, id: &str) -> Vec<u8> {
    let f = d.raiz().join(rel);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    let mut x = 0x9e37_79b9_u32;
    let b: Vec<u8> = (0..bytes)
        .map(|_| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as u8
        })
        .collect();
    std::fs::write(&f, &b).unwrap();
    let m = Json::de_valor(&json!({
        "id": id, "cuando": 1_000, "clase": "ARCHIVO", "texto": "",
        "proyecto": "p1", "ruta": d.absoluta(rel), "referencia": null, "numero": 1,
    }));
    let m = kotlin::normalizar_mensaje(&m).unwrap();
    d.aplicar_mensajes("p1", &[m.a_texto()], &[], 1_000)
        .unwrap();
    b
}

/// Lo que quedo en la carpeta de lo que se esta bajando.
fn temporales(d: &DiscoAndroid) -> Vec<String> {
    std::fs::read_dir(d.sincro().join("bajando"))
        .map(|r| {
            r.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default()
}

const FOTO: &str = "guardados/foto.png";

#[test]
fn un_archivo_grande_sube_y_baja_a_trozos_sin_dejar_temporales() {
    let banco = montar("a-trozos");
    let foto = adjunto(&banco.a, FOTO, 300 * 1024 + 17, "f1");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    let sha = crate::canonico::sha256_hex(&foto);
    assert_eq!(f.objeto(&sha).as_deref(), Some(&foto[..]), "subio entera");
    assert!(f.a_trozos() >= 1, "la foto sube desde el fichero, a trozos");

    vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true)).unwrap();
    assert_eq!(std::fs::read(banco.b.raiz().join(FOTO)).unwrap(), foto);
    assert!(f.a_trozos() >= 1, "y baja a disco, a trozos");
    assert!(
        temporales(&banco.b).is_empty(),
        "{:?}",
        temporales(&banco.b)
    );
    // Y ya no hay nada que subir.
    let i = vuelta_de_chat(&banco.b, &n, "p1", &op(true, 12, &NadaRetenido, false)).unwrap();
    assert!(!i.subido, "{i:?}");
}

#[test]
fn un_objeto_que_llega_cambiado_no_se_escribe_y_se_borra_su_temporal() {
    let banco = montar("cambiado");
    let foto = adjunto(&banco.a, FOTO, 100 * 1024, "f1");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    vuelta_de_chat(&banco.a, &n, "p1", &op(true, 10, &NadaRetenido, false)).unwrap();
    let sha = crate::canonico::sha256_hex(&foto);
    f.estropear(&sha);

    let r = vuelta_de_chat(&banco.b, &n, "p1", &op(true, 11, &NadaRetenido, true));
    assert!(
        matches!(r, Err(super::cliente::FalloNube::Formato(_))),
        "{r:?}"
    );
    assert!(!banco.b.raiz().join(FOTO).exists(), "no se escribe");
    assert!(
        temporales(&banco.b).is_empty(),
        "{:?}",
        temporales(&banco.b)
    );
}

#[test]
fn bajar_un_objeto_a_disco_comprueba_su_resumen_a_trozos() {
    let banco = montar("objeto-a-disco");
    let f = NubeFalsa::nueva(true);
    let n = nube(&f);
    let b: Vec<u8> = (0..50_000u32).map(|i| (i * 7 % 251) as u8).collect();
    let sha = crate::canonico::sha256_hex(&b);
    n.subir_objeto(&sha, &b).unwrap();
    let destino = banco.dir.join("bajado/objeto");
    let temporal = crate::disco::con_sufijo(&destino, ".bajando");

    assert_eq!(n.bajar_objeto_a(&sha, &destino).unwrap(), b.len() as u64);
    assert_eq!(std::fs::read(&destino).unwrap(), b);
    assert!(!temporal.exists());

    // Cambiado en la nube: error, el temporal se borra y lo de antes queda.
    f.estropear(&sha);
    assert!(matches!(
        n.bajar_objeto_a(&sha, &destino),
        Err(super::cliente::FalloNube::Formato(_))
    ));
    assert!(!temporal.exists(), "el temporal se borra");
    assert_eq!(
        std::fs::read(&destino).unwrap(),
        b,
        "lo de antes no se toca"
    );

    // Lo que no esta: 404, sin temporal.
    let otro = banco.dir.join("bajado/otro");
    assert!(matches!(
        n.bajar_objeto_a(&"0".repeat(64), &otro),
        Err(super::cliente::FalloNube::NoEsta)
    ));
    assert!(!otro.exists() && !crate::disco::con_sufijo(&otro, ".bajando").exists());

    // Y subir desde un fichero va a trozos y la nube lo comprueba.
    f.a_trozos();
    let fichero = banco.dir.join("subir.bin");
    let c: Vec<u8> = b.iter().rev().copied().collect();
    std::fs::write(&fichero, &c).unwrap();
    let sc = crate::canonico::sha256_hex(&c);
    assert_eq!(n.subir_objeto_desde(&sc, &fichero).unwrap(), c.len() as u64);
    assert_eq!(f.objeto(&sc), Some(c));
    assert_eq!(f.a_trozos(), 1);
    assert!(n.subir_objeto_desde(&sha, &fichero).is_err(), "no es ese");
}
