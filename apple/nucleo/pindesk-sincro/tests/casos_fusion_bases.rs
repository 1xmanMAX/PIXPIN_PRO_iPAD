//! **Los casos compartidos de `docs/casos-fusion-bases.json`** de PinDesk
//! Android (copia sin tocar en `tests/datos/`; `CasosFusionBasesTest.kt`).
//! Cada caso trae base, mio, suyo, `ganaMio` y el resultado **byte a byte**,
//! con cuantos choques y rescates. Tambien por la puerta de verdad: el
//! `texto` de un mensaje dentro de `fusion::json`.

use pindesk_sincro::canonico::{Json, Objeto};
use pindesk_sincro::fusion::{self, Criterio, Cuenta};
use pindesk_sincro::registros;

struct Caso {
    nombre: String,
    grupo: String,
    base: Option<String>,
    mio: String,
    suyo: String,
    gana_mio: bool,
    esperado: String,
    choques: u32,
    rescatados: u32,
}

fn casos() -> Vec<Caso> {
    let texto = std::fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/tests/datos/casos-fusion-bases.json"
    ))
    .unwrap();
    let v: serde_json::Value = serde_json::from_str(&texto).unwrap();
    let t = |c: &serde_json::Value, k: &str| c[k].as_str().map(str::to_string);
    v["casos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| Caso {
            nombre: t(c, "nombre").unwrap(),
            grupo: t(c, "grupo").unwrap_or_default(),
            base: t(c, "base"),
            mio: t(c, "mio").unwrap(),
            suyo: t(c, "suyo").unwrap(),
            gana_mio: c["ganaMio"].as_bool().unwrap(),
            esperado: t(c, "esperado").unwrap(),
            choques: c["choques"].as_u64().unwrap() as u32,
            rescatados: c["rescatados"].as_u64().unwrap() as u32,
        })
        .collect()
}

#[test]
fn hay_al_menos_60_casos_de_cada_grupo() {
    let c = casos();
    assert!(c.len() >= 60, "{}", c.len());
    for g in [
        "campo", "conjunto", "bloque", "borrado", "cabecera", "resto",
    ] {
        assert!(c.iter().any(|x| x.grupo == g), "grupo {g}");
    }
}

#[test]
fn cada_caso_da_exactamente_lo_esperado() {
    let mut fallos = Vec::new();
    for c in casos() {
        let mut cuenta = Cuenta::default();
        let r = registros::juntar(c.base.as_deref(), &c.mio, &c.suyo, c.gana_mio, &mut cuenta);
        if r.as_deref() != Some(c.esperado.as_str()) {
            fallos.push(format!(
                "{}:\n  esperado: {}\n  salio:    {:?}",
                c.nombre, c.esperado, r
            ));
        } else if cuenta.choques != c.choques || cuenta.rescatados != c.rescatados {
            fallos.push(format!(
                "{}: choques {}/{} rescatados {}/{}",
                c.nombre, cuenta.choques, c.choques, cuenta.rescatados, c.rescatados
            ));
        }
    }
    assert!(fallos.is_empty(), "{}", fallos.join("\n"));
}

#[test]
fn con_los_lados_cambiados_solo_cambia_quien_gana_los_choques() {
    for c in casos() {
        if c.nombre.contains("ARCHIVOS") {
            continue;
        }
        let a = registros::juntar(
            c.base.as_deref(),
            &c.mio,
            &c.suyo,
            c.gana_mio,
            &mut Cuenta::default(),
        );
        let b = registros::juntar(
            c.base.as_deref(),
            &c.suyo,
            &c.mio,
            !c.gana_mio,
            &mut Cuenta::default(),
        );
        assert_eq!(a, b, "{}", c.nombre);
    }
}

fn msg(t: Option<&str>) -> Option<Json> {
    t.map(|t| {
        Json::Objeto(Objeto::de(vec![
            ("id".into(), Json::cadena("m1")),
            ("texto".into(), Json::cadena(t)),
            ("miniapp".into(), Json::cadena("fila")),
        ]))
    })
}

#[test]
fn por_fusion_json_dentro_de_un_mensaje() {
    for c in casos().into_iter().filter(|c| c.base.is_some()) {
        let (b, m, s) = (
            msg(c.base.as_deref()),
            msg(Some(&c.mio)),
            msg(Some(&c.suyo)),
        );
        let criterio = Criterio {
            mio_mas_nuevo: c.gana_mio,
            desfase: 0,
        };
        let junto = fusion::json(
            b.as_ref(),
            m.as_ref(),
            s.as_ref(),
            &criterio,
            &mut Cuenta::default(),
        )
        .unwrap();
        let esperado = if c.mio == c.suyo {
            c.mio.clone()
        } else {
            c.esperado.clone()
        };
        let base = c.base.clone().unwrap();
        let tal = if base == c.mio {
            Some(c.suyo.clone())
        } else if base == c.suyo {
            Some(c.mio.clone())
        } else {
            None
        };
        let salio = junto
            .como_objeto()
            .and_then(|o| o.obtener("texto"))
            .and_then(Json::como_cadena)
            .unwrap()
            .to_string();
        assert_eq!(salio, tal.unwrap_or(esperado), "{}", c.nombre);
    }
}

#[test]
fn lo_que_no_es_un_documento_sigue_como_antes() {
    let mut k = Cuenta::default();
    assert_eq!(
        registros::juntar(Some("a"), "a\nb", "c\na", true, &mut k),
        None
    );
    let tabla = r#"{"celdas":{"A1":"1"}}"#;
    assert_eq!(registros::juntar(None, tabla, tabla, true, &mut k), None);
    assert_eq!(
        registros::juntar(
            None,
            "{\"k\":\"cab\",\"doc\":\"fila\",\"formato\":1}",
            "texto libre",
            true,
            &mut k
        ),
        None
    );
    let o = |t: &str| Json::Objeto(Objeto::de(vec![("texto".into(), Json::cadena(t))]));
    let r = fusion::json(
        Some(&o("uno\ndos\ntres")),
        Some(&o("UNO\ndos\ntres")),
        Some(&o("uno\ndos\nTRES")),
        &Criterio::default(),
        &mut k,
    )
    .unwrap();
    assert_eq!(
        r.como_objeto()
            .unwrap()
            .obtener("texto")
            .unwrap()
            .como_cadena(),
        Some("UNO\ndos\nTRES")
    );
}

#[test]
fn las_citas_de_una_fila() {
    let fila = "{\"base\":\"B\",\"doc\":\"fila\",\"formato\":1,\"k\":\"cab\"}\n{\"id\":\"b1\",\"k\":\"b\",\"m\":\"M2\"}\n{\"id\":\"p1\",\"k\":\"x\",\"v\":[{\"m\":\"M1\"},{\"m\":\"M2\"}]}";
    assert_eq!(registros::citas(Some(fila)), vec!["M2", "M1"]);
    assert!(registros::citas(Some("hola")).is_empty());
}
