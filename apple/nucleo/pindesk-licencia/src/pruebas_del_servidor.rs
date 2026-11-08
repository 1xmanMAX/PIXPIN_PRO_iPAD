//! **Rust y Node firman y comprueban igual**: lo que firmo el servidor de
//! verdad (`servidor/pindesk`, Node 22) se comprueba aqui con su clave
//! publica, y lo tocado no vale. Las muestras (`pruebas/servidor.json`) las
//! hace `herramientas/vectores-firma.mjs` arrancando ese servidor con un
//! Google de mentira; para hacerlas otra vez:
//!
//! ```sh
//! node herramientas/vectores-firma.mjs <android>/servidor/pindesk > crates/pindesk-licencia/pruebas/servidor.json
//! ```

use serde_json::Value;

use crate::documentos::Plan;
use crate::funciones::{self, Estado};
use crate::{
    Catalogo, Disponible, Edicion, Guardado, Licencia, Publica, Respuesta, disponible_de, firma,
    version,
};

fn muestras() -> Value {
    serde_json::from_str(include_str!("../pruebas/servidor.json")).unwrap()
}

fn clave(m: &Value) -> Publica {
    Publica::de_base64(m["publica"].as_str().unwrap()).unwrap()
}

#[test]
fn el_id_de_la_clave_es_el_del_servidor() {
    let m = muestras();
    let id = firma::id_de_clave(m["publica"].as_str().unwrap()).unwrap();
    assert_eq!(id, m["clave"].as_str().unwrap());
    assert_eq!(m["catalogo"]["clave"].as_str().unwrap(), id);
}

#[test]
fn el_catalogo_firmado_se_comprueba_y_se_lee() {
    let m = muestras();
    let v = clave(&m)
        .comprobar(&m["catalogo"])
        .expect("firma del catalogo");
    let c = Catalogo::de(&v).unwrap();
    assert_eq!(c.funciones["visores"].estado, Estado::Gratis);
    assert_eq!(c.funciones["riel.lapiz"].estado, Estado::Oculta);
    assert_eq!(c.funciones["chats"].estado, Estado::Pro);
    let (e, desde) = c.funciones["capturas"].proximo.unwrap();
    assert_eq!(e, Estado::Pro);
    assert!(desde > m["ahora"].as_i64().unwrap());
    assert_eq!(
        c.funciones["capturas"].aviso.as_deref(),
        Some("Desde el 14 será parte de Pro")
    );
    // El nombre con tildes y puntos suspensivos (UTF-8 dentro del base64url).
    assert_eq!(
        c.funciones["visores"].nombre.as_deref(),
        Some("Visores (PDF, Office, planos, 3D…)")
    );
}

#[test]
fn lo_tocado_o_firmado_por_otro_no_vale() {
    let m = muestras();
    let k = clave(&m);
    for (que, doc) in m["malos"].as_object().unwrap() {
        assert!(k.comprobar(doc).is_none(), "valio {que}");
    }
    // Y con otra clave publica, nada de lo bueno vale.
    let otra = Publica::de_base64(
        "MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAE9Ma/lfrEJwUzL9vENH6YqgJldUz11dJFei6DZd1oYgK/WybAEJkoRg3/wsx/7cfs0eX0dcDbtPdxpI3Vu+GyEA==",
    )
    .unwrap();
    assert!(otra.comprobar(&m["catalogo"]).is_none());
}

#[test]
fn todas_las_firmas_valen_tambien_las_de_s_alta() {
    // ECDSA da una firma distinta cada vez; la mitad tienen la «s» por
    // encima de n/2. Node las da asi y Java las acepta: aqui tambien.
    let m = muestras();
    let k = clave(&m);
    let muchas = m["muchas"].as_array().unwrap();
    assert!(muchas.len() >= 16);
    for (i, d) in muchas.iter().enumerate() {
        let v = k
            .comprobar(d)
            .unwrap_or_else(|| panic!("no valio la firma {i}"));
        assert_eq!(v["i"].as_u64(), Some(i as u64));
        assert_eq!(v["texto"].as_str(), Some("ñandú ✦ 😀 «comillas» \"y\" \\"));
    }
}

#[test]
fn entrar_da_la_prueba_de_30_dias_firmada() {
    let m = muestras();
    let k = clave(&m);
    let r = Respuesta::de(m["entrar"].to_string().as_bytes()).unwrap();
    assert!(r.nueva);
    assert!(r.sesion.as_deref().is_some_and(|s| s.contains('.')));
    let cuenta = r.cuenta.unwrap();
    assert_eq!(cuenta.email, "ana@gmail.com");
    assert_eq!(cuenta.nombre.as_deref(), Some("Ana Pérez ✦"));
    let l = Licencia::de(&k.comprobar(r.licencia.as_ref().unwrap()).unwrap()).unwrap();
    assert_eq!(l.plan, Plan::Prueba);
    assert_eq!(l.cuenta, "ana@gmail.com");
    let ahora = m["ahora"].as_i64().unwrap();
    assert_eq!(l.hasta.unwrap() - ahora, 30 * 86_400_000);
    assert_eq!(l.vence - ahora, 7 * 86_400_000);
    assert_eq!(l.dias_que_quedan(ahora), Some(30));
    assert!(k.comprobar(r.catalogo.as_ref().unwrap()).is_some());
}

#[test]
fn estado_trae_el_cupo_y_la_sesion_renovada() {
    let m = muestras();
    let r = Respuesta::de(m["estado"].to_string().as_bytes()).unwrap();
    let cupo = r.cupo.unwrap();
    // En la prueba, el cupo de Pro.
    assert_eq!((cupo.total, cupo.usado, cupo.quedan), (150, 0, 150));
    assert!(r.sesion.is_some());
    assert!(!r.nueva);
}

#[test]
fn con_lo_guardado_la_restringida_obedece_al_servidor() {
    let m = muestras();
    let k = clave(&m);
    let r = Respuesta::de(m["entrar"].to_string().as_bytes()).unwrap();
    let g = Guardado {
        sesion: r.sesion.clone(),
        cuenta: r.cuenta.clone(),
        catalogo: r.catalogo.clone(),
        licencia: r.licencia.clone(),
        ..Default::default()
    };
    let ahora = m["ahora"].as_i64().unwrap();
    let d = disponible_de(Edicion::Restringida, &g, Some(&k));
    // Chats es Pro en este catalogo y la cuenta esta en su prueba.
    assert!(d.ve(funciones::CHATS, ahora) && d.puede(funciones::CHATS, ahora));
    assert!(!d.ve(funciones::RIEL_LAPIZ, ahora));
    // Pasada la licencia (7 dias sin red), Chats se ve pero no se usa.
    let despues = ahora + 8 * 86_400_000;
    assert!(d.ve(funciones::CHATS, despues) && !d.puede(funciones::CHATS, despues));
    // Lo guardado tocado a mano: no cuenta (el de fabrica y sin licencia).
    let mut tocado = g.clone();
    tocado.licencia = Some(m["malos"]["otra_clave"].clone());
    tocado.catalogo = Some(m["malos"]["datos_cambiados"].clone());
    let d = disponible_de(Edicion::Restringida, &tocado, Some(&k));
    assert_eq!(d, Disponible::nuevo(Edicion::Restringida));
    // Sin clave publica (sin servidor): el de fabrica.
    assert!(
        disponible_de(Edicion::Restringida, &g, None)
            .catalogo
            .is_none()
    );
}

#[test]
fn la_version_para_windows_va_firmada() {
    let m = muestras();
    let k = clave(&m);
    let v = k.comprobar(&m["version"]).unwrap();
    // Lo de Android sigue alli tal cual.
    assert_eq!(v["versionCode"].as_i64(), Some(300));
    let n = version::desde(&v, "0.1.0").unwrap();
    assert_eq!(n.version, "0.2.0");
    assert_eq!(n.sha256, "b".repeat(64));
    assert_eq!(n.tamano, Some(52_000_000));
    assert!(!n.obligatoria);
    assert!(version::desde(&v, "0.2.0").is_none());
    // El servidor sin version publicada contesta `{"sin": true}`: nada.
    assert!(k.comprobar(&m["sin_version"]).is_none());
}
