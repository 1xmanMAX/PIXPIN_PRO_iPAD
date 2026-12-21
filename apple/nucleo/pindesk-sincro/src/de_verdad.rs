//! **Dos aparatos de mentira, sincronizandose de verdad.**
//!
//! Puerto de `SincronizarDeVerdadTest.kt`: cada «aparato» es una carpeta
//! `files` como la del movil ([DiscoAndroid]) y se hablan por un socket en
//! esta maquina con el protocolo y el cifrado de verdad. Las dos carpetas y
//! sus prefijos son distintos a proposito: asi se comprueba que lo que viaja
//! no lleva rutas de un aparato dentro. Si esto pasa aqui igual que en
//! Kotlin, el `Respondedor` y la `Sesion` de Rust hacen lo mismo que los del
//! movil; las pruebas del PC contra este «movil» estan en `pindesk-proyecto`.

use std::collections::BTreeSet;
use std::io::{Read, Write};
use std::path::PathBuf;

use serde_json::json;

use crate::canonico::{self, Json};
use crate::disco::{Disco, GENERAL, Marca};
use crate::disco_android::DiscoAndroid;
use crate::disco_android::prueba::{Reloj, conectado, crear_grupo, presentar, sincronizar};
use crate::kotlin;
use crate::mezcla::Mando;
use crate::protocolo::{self, ErrorSincro, Hecho};

struct Par {
    dir: PathBuf,
    tel: DiscoAndroid,
    tab: DiscoAndroid,
    reloj: Reloj,
}

impl Drop for Par {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn montar(etiqueta: &str) -> Par {
    let dir = std::env::temp_dir().join(format!(
        "pixpin-de-verdad-{etiqueta}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let tel = DiscoAndroid::nuevo(dir.join("telefono/files"), "tel");
    let tab = DiscoAndroid::nuevo(dir.join("tableta-de-otro-usuario/data/files"), "tab");
    presentar(&tel, "id-tel", "Teléfono");
    presentar(&tab, "id-tab", "Tableta");
    Par {
        dir,
        tel,
        tab,
        reloj: Reloj::nuevo(),
    }
}

impl Par {
    fn emparejar(&self) {
        crear_grupo(&self.tel, "ABCDE23456", self.reloj.ahora());
        conectado(
            &self.tab,
            &self.tel,
            true,
            Some("ABCDE23456"),
            &self.reloj,
            |_| {},
        )
        .unwrap();
    }

    fn sincronizar(&self, chats: &[&str]) -> Hecho {
        sincronizar(&self.tel, &self.tab, chats, &self.reloj, &|| {}).0
    }

    fn general(&self) -> Hecho {
        self.sincronizar(&[GENERAL])
    }

    /// Una vuelta entera desde el telefono, como la de la pantalla. Con
    /// `responder`, contesta a «¿Que sincronizar?»; sin el, es «con todos».
    fn vuelta_del_tel(
        &self,
        responder: Option<
            &mut dyn FnMut(crate::vuelta::Pregunta) -> Option<crate::vuelta::Eleccion>,
        >,
    ) -> crate::vuelta::Vuelta {
        conectado(&self.tel, &self.tab, false, None, &self.reloj, |s| {
            let mut hecho = Hecho::default();
            match responder {
                Some(r) => {
                    let mut elegir = |_: &crate::mensajes::Aparato, pr| r(pr);
                    crate::vuelta::una(
                        s,
                        Some(&mut elegir),
                        &mut hecho,
                        "",
                        &|| self.reloj.ahora(),
                        &mut |_| {},
                    )
                }
                None => {
                    crate::vuelta::una(s, None, &mut hecho, "", &|| self.reloj.ahora(), &mut |_| {})
                }
            }
            .unwrap()
        })
        .unwrap()
    }

    /// Lo mismo, pero con el telefono al mando: ver
    /// [crate::protocolo::Sesion::quien_manda].
    fn mandando(&self, chats: &[&str]) -> Hecho {
        conectado(&self.tel, &self.tab, false, None, &self.reloj, |s| {
            s.quien_manda(Mando::LoMioManda);
            let mut hecho = Hecho::default();
            for chat in chats {
                let prep = s.preparar(chat).unwrap();
                s.aplicar(&prep, &mut hecho).unwrap();
                let arch = s.preparar_archivos(&prep).unwrap();
                s.aplicar_archivos(&arch, &mut hecho, &mut |_| {}).unwrap();
                s.cerrar(&prep, self.reloj.ahora()).unwrap();
            }
            hecho
        })
        .unwrap()
    }
}

struct Nuevo<'a> {
    id: &'a str,
    texto: &'a str,
    clase: &'a str,
    proyecto: Option<&'a str>,
    ruta: Option<String>,
    referencia: Option<&'a str>,
}

fn nota<'a>(id: &'a str, texto: &'a str) -> Nuevo<'a> {
    Nuevo {
        id,
        texto,
        clase: "NOTA",
        proyecto: None,
        ruta: None,
        referencia: None,
    }
}

/// Como guarda el chat: el siguiente numero de su conversacion y la letra.
fn mensaje(d: &DiscoAndroid, reloj: &Reloj, n: Nuevo<'_>) -> Json {
    let suyos: Vec<Json> = d
        .leer_mensajes()
        .into_iter()
        .filter(|m| kotlin::cadena(m, "proyecto") == n.proyecto)
        .collect();
    let numero = suyos
        .iter()
        .filter_map(|m| kotlin::numero(m, "numero"))
        .max()
        .unwrap_or(0)
        + 1;
    let letra = d.identidad().unwrap().yo.letra;
    let m = Json::de_valor(&json!({
        "id": n.id, "cuando": reloj.tic(), "clase": n.clase, "texto": n.texto,
        "proyecto": n.proyecto, "ruta": n.ruta, "referencia": n.referencia,
        "numero": numero, "letra": letra,
    }));
    d.anadir_mensaje(&m).unwrap();
    kotlin::normalizar_mensaje(&m).unwrap()
}

/// Como hace el chat: reescribe sin el mensaje y deja la marca.
fn borrar(d: &DiscoAndroid, reloj: &Reloj, id: &str) {
    let antes = d.leer_mensajes();
    let despues: Vec<Json> = antes
        .iter()
        .filter(|m| kotlin::cadena(m, "id") != Some(id))
        .cloned()
        .collect();
    d.escribir_mensajes(&despues).unwrap();
    let letra = d.identidad().unwrap().yo.letra;
    let cuando = reloj.tic();
    let marcas: Vec<Marca> = antes
        .iter()
        .filter(|m| kotlin::cadena(m, "id") == Some(id))
        .map(|m| Marca {
            chat: kotlin::chat_de(m),
            sena: kotlin::de_chat(m)
                .or_else(|| {
                    letra
                        .as_ref()
                        .map(|l| format!("{}{l}", kotlin::numero(m, "numero").unwrap_or(0)))
                })
                .unwrap_or_default(),
            cuando,
            uid: Some(kotlin::unico(m)),
            ..Default::default()
        })
        .collect();
    d.anotar_borrados(&marcas).unwrap();
}

fn editar(d: &DiscoAndroid, id: &str, cambio: impl Fn(&mut Json)) {
    let lista: Vec<Json> = d
        .leer_mensajes()
        .into_iter()
        .map(|mut m| {
            if kotlin::cadena(&m, "id") == Some(id) {
                cambio(&mut m);
            }
            m
        })
        .collect();
    d.escribir_mensajes(&lista).unwrap();
}

fn gz(ruta: &std::path::Path, texto: &str) {
    std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
    let mut e = flate2::write::GzEncoder::new(
        std::fs::File::create(ruta).unwrap(),
        flate2::Compression::default(),
    );
    e.write_all(texto.as_bytes()).unwrap();
    e.finish().unwrap();
}

fn dibujo(d: &DiscoAndroid, id: &str, texto: &str, foto: Option<&str>) {
    let files = match foto {
        Some(f) => format!(
            r#""{f}":{{"path":"{}"}}"#,
            d.absoluta(&format!("pins/draw/files/{f}"))
        ),
        None => String::new(),
    };
    let json = format!(r#"{{"elements":[{{"text":"{texto}"}}],"files":{{{files}}}}}"#);
    gz(
        &d.raiz().join(format!("pins/draw/{id}.excalidraw.gz")),
        &json,
    );
}

fn texto_del_dibujo(d: &DiscoAndroid, id: &str) -> String {
    let b = std::fs::read(d.raiz().join(format!("pins/draw/{id}.excalidraw.gz"))).unwrap();
    let mut s = String::new();
    flate2::read::GzDecoder::new(&b[..])
        .read_to_string(&mut s)
        .unwrap();
    s
}

fn lienzo(d: &DiscoAndroid, id: &str, figuras: &[String]) {
    gz(
        &d.raiz().join(format!("pins/draw/{id}.excalidraw.gz")),
        &format!(r#"{{"elements":[{}],"files":{{}}}}"#, figuras.join(",")),
    );
}

fn fig(id: &str, x: i64, color: &str, v: i64, updated: i64) -> String {
    format!(
        r#"{{"id":"{id}","type":"rectangle","x":{x},"strokeColor":"{color}","version":{v},"versionNonce":7,"updated":{updated}}}"#
    )
}

fn f(id: &str) -> String {
    fig(id, 0, "#000", 1, 1)
}

fn figuras(texto: &str) -> Vec<String> {
    texto
        .split("\"id\":\"")
        .skip(1)
        .filter_map(|t| t.split('"').next().map(str::to_string))
        .collect()
}

fn senas(d: &DiscoAndroid, chat: &str) -> BTreeSet<String> {
    d.leer_mensajes()
        .iter()
        .filter(|m| kotlin::chat_de(m) == chat)
        .filter_map(kotlin::de_chat)
        .collect()
}

fn texto_de(d: &DiscoAndroid) -> Vec<String> {
    d.leer_mensajes()
        .iter()
        .map(|m| kotlin::cadena(m, "texto").unwrap_or_default().to_string())
        .collect()
}

fn proyecto(d: &DiscoAndroid, p: serde_json::Value) {
    d.guardar_proyecto(&kotlin::normalizar_proyecto(&Json::de_valor(&p)).unwrap())
        .unwrap();
}

fn hojas(d: &DiscoAndroid) -> Vec<String> {
    let p = d.leer_proyectos().into_iter().next().unwrap();
    p.como_objeto()
        .unwrap()
        .obtener("hojas")
        .unwrap()
        .como_lista()
        .unwrap()
        .iter()
        .map(|h| kotlin::cadena(h, "id").unwrap().to_string())
        .collect()
}

// ------------------------------------------------------------------ pruebas

#[test]
fn unirse_da_la_siguiente_letra_y_los_dos_se_conocen() {
    let p = montar("unirse");
    p.emparejar();
    let tel = p.tel.identidad().unwrap();
    let tab = p.tab.identidad().unwrap();
    assert_eq!(tel.yo.letra.as_deref(), Some("a"));
    assert_eq!(tab.yo.letra.as_deref(), Some("b"));
    assert_eq!(tel.codigo, tab.codigo);
    let ids = |i: &crate::disco::Identidad| -> BTreeSet<String> {
        i.miembros.iter().map(|m| m.id.clone()).collect()
    };
    assert_eq!(ids(&tel), ["id-tab".to_string(), "id-tel".into()].into());
    assert_eq!(ids(&tab), ids(&tel));
}

/// Los dos en el mismo grupo y con la «a» (`LetraRepetidaTest` de Android):
/// la tableta entro antes.
fn con_letra_repetida(p: &Par) {
    use crate::disco::Identidad;
    use crate::mensajes::Aparato;
    let tab = Aparato {
        id: "id-tab".into(),
        nombre: "Tableta".into(),
        letra: Some("a".into()),
        desde: 100,
        ..Default::default()
    };
    let tel = Aparato {
        id: "id-tel".into(),
        nombre: "Teléfono".into(),
        letra: Some("a".into()),
        desde: 200,
        ..Default::default()
    };
    for (d, yo) in [(&p.tab, &tab), (&p.tel, &tel)] {
        d.guardar_identidad(&Identidad {
            yo: yo.clone(),
            codigo: Some("ABCDE23456".into()),
            miembros: vec![tab.clone(), tel.clone()],
            ..Default::default()
        })
        .unwrap();
    }
}

fn letra_de(i: &crate::disco::Identidad, id: &str) -> Option<String> {
    i.miembros
        .iter()
        .find(|m| m.id == id)
        .and_then(|m| m.letra.clone())
}

#[test]
fn al_saludar_el_que_entro_despues_cambia_de_letra_y_el_otro_se_entera() {
    let p = montar("letra-repetida-llama");
    con_letra_repetida(&p);
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |_| {}).unwrap();
    assert_eq!(p.tel.identidad().unwrap().yo.letra.as_deref(), Some("b"));
    assert_eq!(p.tab.identidad().unwrap().yo.letra.as_deref(), Some("a"));
    // La tableta la sabe en el siguiente saludo: el telefono habla por si.
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |_| {}).unwrap();
    let de_la_tab = p.tab.identidad().unwrap();
    assert_eq!(letra_de(&de_la_tab, "id-tel").as_deref(), Some("b"));
    assert!(crate::grupo::choques(&de_la_tab.miembros).is_empty());
    assert!(crate::grupo::choques(&p.tel.identidad().unwrap().miembros).is_empty());
}

#[test]
fn si_llama_el_de_antes_el_otro_cambia_al_contestar_y_se_lo_dice_en_el_mismo_saludo() {
    let p = montar("letra-repetida-contesta");
    con_letra_repetida(&p);
    conectado(&p.tab, &p.tel, false, None, &p.reloj, |_| {}).unwrap();
    assert_eq!(p.tel.identidad().unwrap().yo.letra.as_deref(), Some("b"));
    assert_eq!(p.tab.identidad().unwrap().yo.letra.as_deref(), Some("a"));
    assert_eq!(
        letra_de(&p.tab.identidad().unwrap(), "id-tel").as_deref(),
        Some("b")
    );
}

#[test]
fn quien_vuelve_recupera_su_letra_solo_si_sigue_libre() {
    // La tableta creo el grupo (a). El telefono traia su grupo de antes,
    // tambien con la «a», y la tableta lo conocia con ella.
    let p = montar("letra-repetida-vuelve");
    crear_grupo(&p.tab, "ABCDE23456", 100);
    let mut tab = p.tab.identidad().unwrap();
    tab.miembros.push(crate::mensajes::Aparato {
        id: "id-tel".into(),
        nombre: "Teléfono".into(),
        letra: Some("a".into()),
        desde: 50,
        ..Default::default()
    });
    p.tab.guardar_identidad(&tab).unwrap();
    crear_grupo(&p.tel, "ZZZZZ22222", 50);
    conectado(&p.tel, &p.tab, true, Some("ABCDE23456"), &p.reloj, |_| {}).unwrap();
    assert_eq!(p.tab.identidad().unwrap().yo.letra.as_deref(), Some("a"));
    assert_eq!(p.tel.identidad().unwrap().yo.letra.as_deref(), Some("b"));
    assert!(crate::grupo::choques(&p.tab.identidad().unwrap().miembros).is_empty());
}

#[test]
fn con_otro_codigo_no_se_entienden() {
    let p = montar("otro-codigo");
    crear_grupo(&p.tel, "ABCDE23456", 1);
    crear_grupo(&p.tab, "ZZZZZ99999", 1);
    assert!(conectado(&p.tel, &p.tab, false, None, &p.reloj, |_| {}).is_err());
}

#[test]
fn lo_de_antes_del_grupo_se_sella_con_el_codigo_del_aparato() {
    let p = montar("antes-del-grupo");
    mensaje(&p.tel, &p.reloj, nota("viejo1", "de antes"));
    mensaje(&p.tab, &p.reloj, nota("viejo2", "de antes también"));
    p.emparejar();
    let tel = crate::grupo::codigo_de_aparato("id-tel");
    let tab = crate::grupo::codigo_de_aparato("id-tab");
    assert_eq!(senas(&p.tel, GENERAL), [format!("1·{tel}")].into());
    assert_eq!(senas(&p.tab, GENERAL), [format!("1·{tab}")].into());
    let m = p.tel.leer_mensajes().pop().unwrap();
    assert_eq!(
        kotlin::cadena(&m, "uid"),
        Some(kotlin::codigo_de("m:viejo1").as_str())
    );
    p.general();
    assert_eq!(
        senas(&p.tel, GENERAL),
        [format!("1·{tel}"), format!("1·{tab}")].into()
    );
    assert_eq!(senas(&p.tel, GENERAL), senas(&p.tab, GENERAL));
}

#[test]
fn la_primera_vuelta_junta_los_dos_chats_sin_preguntar_nada() {
    let p = montar("primera");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "hola desde el teléfono"));
    mensaje(&p.tel, &p.reloj, nota("t2", "otra"));
    mensaje(&p.tab, &p.reloj, nota("b1", "hola desde la tableta"));
    assert_eq!(p.general().fusionados, 0);
    assert_eq!(
        senas(&p.tel, GENERAL),
        ["1a".to_string(), "2a".into(), "1b".into()].into()
    );
    assert_eq!(senas(&p.tel, GENERAL), senas(&p.tab, GENERAL));
    let orden = |d: &DiscoAndroid| {
        let mut v: Vec<(i64, String)> = d
            .leer_mensajes()
            .iter()
            .map(|m| {
                (
                    kotlin::numero(m, "cuando").unwrap(),
                    kotlin::cadena(m, "id").unwrap().to_string(),
                )
            })
            .collect();
        v.sort();
        v
    };
    assert_eq!(orden(&p.tel), orden(&p.tab));
}

#[test]
fn sincronizar_dos_veces_seguidas_no_mueve_nada_y_los_sellos_cuadran() {
    let p = montar("dos-veces");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "hola"));
    mensaje(&p.tab, &p.reloj, nota("b1", "adiós"));
    p.general();
    // Lo acordado quedo igual en los dos, con el mismo sello.
    let a = p.tel.base("id-tab", GENERAL).unwrap();
    let b = p.tab.base("id-tel", GENERAL).unwrap();
    assert_eq!(a.sello(), b.sello());
    assert_eq!(a.mensajes.len(), 2);
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        let prep = s.preparar(GENERAL).unwrap();
        assert!(prep.pasos.is_empty(), "sin pasos: {:?}", prep.pasos);
        s.aplicar(&prep, &mut Hecho::default()).unwrap();
        assert!(s.preparar_archivos(&prep).unwrap().pasos.is_empty());
    })
    .unwrap();
}

#[test]
fn lo_que_cambio_en_un_solo_lado_pasa_solo() {
    let p = montar("un-lado");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "versión 1"));
    p.general();
    editar(&p.tab, "t1", |m| {
        kotlin::poner(m, "texto", Json::cadena("versión 2, desde la tableta"))
    });
    assert_eq!(p.general().fusionados, 0);
    assert_eq!(texto_de(&p.tel), ["versión 2, desde la tableta"]);
}

#[test]
fn una_nota_cambiada_en_los_dos_se_junta_parrafo_por_parrafo() {
    let p = montar("parrafos");
    p.emparejar();
    mensaje(
        &p.tel,
        &p.reloj,
        nota("t1", "Introducción\n\nMétodo\n\nResultados"),
    );
    p.general();
    editar(&p.tel, "t1", |m| {
        kotlin::poner(
            m,
            "texto",
            Json::cadena("Introducción corregida\n\nMétodo\n\nResultados"),
        )
    });
    editar(&p.tab, "t1", |m| {
        kotlin::poner(
            m,
            "texto",
            Json::cadena("Introducción\n\nMétodo\n\nResultados\n\nConclusiones"),
        )
    });
    assert_eq!(p.general().fusionados, 1);
    let esperado = "Introducción corregida\n\nMétodo\n\nResultados\n\nConclusiones";
    assert_eq!(texto_de(&p.tel), [esperado]);
    assert_eq!(texto_de(&p.tab), [esperado]);
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        assert!(s.preparar(GENERAL).unwrap().pasos.is_empty())
    })
    .unwrap();
}

#[test]
fn lo_borrado_en_un_lado_y_sin_tocar_en_el_otro_se_borra_en_los_dos() {
    let p = montar("borrado");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "para borrar"));
    mensaje(&p.tel, &p.reloj, nota("t2", "se queda"));
    p.general();
    borrar(&p.tel, &p.reloj, "t1");
    p.general();
    assert_eq!(senas(&p.tab, GENERAL), ["2a".to_string()].into());
    assert_eq!(senas(&p.tel, GENERAL), ["2a".to_string()].into());
    p.general();
    assert_eq!(
        senas(&p.tel, GENERAL),
        ["2a".to_string()].into(),
        "no resucita"
    );
}

#[test]
fn una_marca_de_borrado_de_antes_de_los_codigos_sigue_borrando() {
    let p = montar("marca-vieja");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "viejo"));
    mensaje(&p.tel, &p.reloj, nota("t2", "queda"));
    p.general();
    let quedan: Vec<Json> = p
        .tel
        .leer_mensajes()
        .into_iter()
        .filter(|m| kotlin::cadena(m, "id") != Some("t1"))
        .collect();
    p.tel.escribir_mensajes(&quedan).unwrap();
    p.tel
        .anotar_borrados(&[Marca {
            chat: GENERAL.into(),
            sena: "1a".into(),
            cuando: p.reloj.tic(),
            uid: None,
            ..Default::default()
        }])
        .unwrap();
    p.general();
    assert_eq!(senas(&p.tab, GENERAL), ["2a".to_string()].into());
    p.general();
    assert_eq!(senas(&p.tel, GENERAL), ["2a".to_string()].into());
}

#[test]
fn lo_borrado_en_un_lado_y_cambiado_en_el_otro_se_queda_en_los_dos() {
    let p = montar("borrado-cambiado");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "borrador"));
    p.general();
    borrar(&p.tel, &p.reloj, "t1");
    editar(&p.tab, "t1", |m| {
        kotlin::poner(m, "texto", Json::cadena("borrador mejorado en la tableta"))
    });
    p.general();
    assert_eq!(texto_de(&p.tel), ["borrador mejorado en la tableta"]);
    assert_eq!(texto_de(&p.tab), ["borrador mejorado en la tableta"]);
    p.general();
    assert_eq!(p.tel.leer_mensajes().len(), 1);
}

#[test]
fn los_numeros_nuevos_de_cada_aparato_no_chocan() {
    let p = montar("numeros");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "uno"));
    p.general();
    mensaje(&p.tel, &p.reloj, nota("t2", "segundo del teléfono"));
    mensaje(&p.tab, &p.reloj, nota("b2", "segundo de la tableta"));
    p.general();
    assert_eq!(
        senas(&p.tel, GENERAL),
        ["1a".to_string(), "2a".into(), "2b".into()].into()
    );
    assert_eq!(senas(&p.tel, GENERAL), senas(&p.tab, GENERAL));
}

#[test]
fn los_adjuntos_viajan_y_llegan_con_la_ruta_del_otro_aparato() {
    let p = montar("adjuntos");
    p.emparejar();
    let bytes: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
    let pdf = p.tel.raiz().join("guardados/123_plano.pdf");
    std::fs::create_dir_all(pdf.parent().unwrap()).unwrap();
    std::fs::write(&pdf, &bytes).unwrap();
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "ARCHIVO",
            ruta: Some(p.tel.absoluta("guardados/123_plano.pdf")),
            ..nota("t1", "")
        },
    );
    p.general();
    let llegado = p.tab.leer_mensajes().pop().unwrap();
    let ruta = kotlin::cadena(&llegado, "ruta").unwrap();
    assert!(
        ruta.starts_with(p.tab.prefijo()),
        "con la carpeta de la tableta: {ruta}"
    );
    assert_eq!(
        std::fs::read(p.tab.raiz().join("guardados/123_plano.pdf")).unwrap(),
        bytes
    );
}

#[test]
fn un_lienzo_viaja_con_su_foto_y_sin_rutas_del_telefono_dentro() {
    let p = montar("lienzo-foto");
    p.emparejar();
    let foto = p.tel.raiz().join("pins/draw/files/foto1");
    std::fs::create_dir_all(foto.parent().unwrap()).unwrap();
    std::fs::write(&foto, [1, 2, 3]).unwrap();
    dibujo(&p.tel, "d1", "planta", Some("foto1"));
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "")
        },
    );
    p.general();
    let texto = texto_del_dibujo(&p.tab, "d1");
    assert!(texto.contains("planta"));
    assert!(
        texto.contains(&p.tab.absoluta("pins/draw/files/foto1")),
        "{texto}"
    );
    assert!(!texto.contains(p.tel.prefijo()));
    assert_eq!(
        std::fs::read(p.tab.raiz().join("pins/draw/files/foto1")).unwrap(),
        [1, 2, 3]
    );
}

#[test]
fn un_lienzo_dibujado_en_los_dos_se_junta_figura_por_figura() {
    let p = montar("lienzo-junto");
    p.emparejar();
    lienzo(&p.tel, "d1", &[f("A")]);
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "Planta baja")
        },
    );
    p.general();
    lienzo(&p.tel, "d1", &[f("A"), f("B")]);
    lienzo(&p.tab, "d1", &[fig("A", 0, "#f00", 2, 50), f("C")]);
    let hecho = p.general();
    assert_eq!(hecho.fusionados, 1);
    assert_eq!(figuras(&texto_del_dibujo(&p.tel, "d1")), ["A", "B", "C"]);
    assert_eq!(figuras(&texto_del_dibujo(&p.tab, "d1")), ["A", "B", "C"]);
    assert!(texto_del_dibujo(&p.tel, "d1").contains("#f00"));
    assert_eq!(
        canonico::de(&texto_del_dibujo(&p.tel, "d1")),
        canonico::de(&texto_del_dibujo(&p.tab, "d1"))
    );
    assert_eq!(p.general().fusionados, 0);
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        let prep = s.preparar(GENERAL).unwrap();
        s.aplicar(&prep, &mut Hecho::default()).unwrap();
        assert!(s.preparar_archivos(&prep).unwrap().pasos.is_empty());
    })
    .unwrap();
}

#[test]
fn una_figura_borrada_en_un_lado_y_movida_en_el_otro_vuelve() {
    let p = montar("figura-vuelve");
    p.emparejar();
    lienzo(&p.tel, "d1", &[f("A"), f("B")]);
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "Planta")
        },
    );
    p.general();
    lienzo(&p.tel, "d1", &[f("A")]);
    lienzo(&p.tab, "d1", &[f("A"), fig("B", 300, "#000", 2, 90)]);
    let hecho = p.general();
    assert_eq!(figuras(&texto_del_dibujo(&p.tel, "d1")), ["A", "B"]);
    assert_eq!(hecho.rescatados, 1);
}

#[test]
fn solo_viajan_los_cambios_de_un_lienzo_grande() {
    let p = montar("parches");
    p.emparejar();
    let muchas: Vec<String> = (1..=400)
        .map(|i| fig(&format!("f{i}"), i, "#000", 1, 1))
        .collect();
    lienzo(&p.tel, "d1", &muchas);
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "Grande")
        },
    );
    let (_, primera) = sincronizar(&p.tel, &p.tab, &[GENERAL], &p.reloj, &|| {});
    let cambiadas: Vec<String> = muchas
        .iter()
        .map(|x| {
            if x.contains("\"f9\"") {
                fig("f9", 999, "#000", 2, 5)
            } else {
                x.clone()
            }
        })
        .collect();
    lienzo(&p.tab, "d1", &cambiadas);
    let (hecho, segunda) = sincronizar(&p.tel, &p.tab, &[GENERAL], &p.reloj, &|| {});
    assert!(texto_del_dibujo(&p.tel, "d1").contains("999"));
    assert!(segunda * 3 < primera, "{segunda} contra {primera}");
    assert!(hecho.ahorrados > 0);
}

#[test]
fn un_proyecto_nuevo_llega_entero_y_sus_hojas_se_juntan_despues() {
    let p = montar("proyecto");
    p.emparejar();
    dibujo(&p.tab, "d1", "hoja uno", None);
    proyecto(
        &p.tab,
        json!({"id":"pr-1","nombre":"Reforma","hojas":[{"id":"h1","nombre":"Planta","dibujo":"d1"}],"tocado":5}),
    );
    mensaje(
        &p.tab,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            proyecto: Some("pr-1"),
            referencia: Some("d1"),
            ..nota("b1", "Planta")
        },
    );
    p.sincronizar(&["pr-1"]);
    let tel = p.tel.leer_proyectos();
    assert_eq!(kotlin::cadena(&tel[0], "nombre"), Some("Reforma"));
    assert!(texto_del_dibujo(&p.tel, "d1").contains("hoja uno"));
    assert_eq!(senas(&p.tel, "pr-1"), ["1b".to_string()].into());

    // Cada uno anade una hoja: quedan las dos.
    let con = |d: &DiscoAndroid, h: &str, tocado: i64| {
        let mut pr = d.leer_proyectos().pop().unwrap();
        let mut l = pr
            .como_objeto()
            .unwrap()
            .obtener("hojas")
            .unwrap()
            .como_lista()
            .unwrap()
            .to_vec();
        l.push(Json::de_valor(&json!({"id": h})));
        kotlin::poner(&mut pr, "hojas", Json::Lista(l));
        kotlin::poner(&mut pr, "tocado", Json::numero(tocado));
        d.guardar_proyecto(&pr).unwrap();
    };
    con(&p.tel, "h2", 6);
    con(&p.tab, "h3", 7);
    p.sincronizar(&["pr-1"]);
    assert_eq!(hojas(&p.tel), ["h1", "h2", "h3"]);
    let mut t = hojas(&p.tab);
    t.sort();
    assert_eq!(t, ["h1", "h2", "h3"]);

    // Una hoja quitada a mano en un lado se quita en los dos.
    let mut r = p.tab.leer_proyectos().pop().unwrap();
    let l: Vec<Json> = r
        .como_objeto()
        .unwrap()
        .obtener("hojas")
        .unwrap()
        .como_lista()
        .unwrap()
        .iter()
        .filter(|h| kotlin::cadena(h, "id") != Some("h2"))
        .cloned()
        .collect();
    kotlin::poner(&mut r, "hojas", Json::Lista(l));
    kotlin::poner(&mut r, "tocado", Json::numero(8));
    kotlin::poner(&mut r, "quitadas", Json::Lista(vec![Json::cadena("h2")]));
    p.tab.guardar_proyecto(&r).unwrap();
    p.sincronizar(&["pr-1"]);
    assert_eq!(hojas(&p.tel), ["h1", "h3"]);

    // Pero una que simplemente falta, sin marca, vuelve.
    let mut t = p.tel.leer_proyectos().pop().unwrap();
    let l: Vec<Json> = t
        .como_objeto()
        .unwrap()
        .obtener("hojas")
        .unwrap()
        .como_lista()
        .unwrap()
        .iter()
        .filter(|h| kotlin::cadena(h, "id") != Some("h3"))
        .cloned()
        .collect();
    kotlin::poner(&mut t, "hojas", Json::Lista(l));
    kotlin::poner(&mut t, "tocado", Json::numero(9));
    p.tel.guardar_proyecto(&t).unwrap();
    p.sincronizar(&["pr-1"]);
    let mut h = hojas(&p.tel);
    h.sort();
    assert_eq!(h, ["h1", "h3"]);
}

#[test]
fn un_chat_de_cientos_de_mensajes_pasa_en_tandas() {
    let p = montar("tandas");
    p.emparejar();
    let largo = "x".repeat(4_000);
    for i in 0..450 {
        mensaje(
            &p.tel,
            &p.reloj,
            nota(&format!("t{i}"), &format!("nota {i} {largo}")),
        );
    }
    p.general();
    assert_eq!(p.tab.leer_mensajes().len(), 450);
    assert_eq!(senas(&p.tel, GENERAL), senas(&p.tab, GENERAL));
}

#[test]
fn un_aparato_que_ya_esta_sincronizando_dice_que_esta_ocupado() {
    let p = montar("ocupado");
    p.emparejar();
    assert!(protocolo::ocupar(&p.tab));
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        match s.catalogo() {
            Err(ErrorSincro::Remoto(e)) => assert_eq!(e, crate::mensajes::OCUPADO),
            otro => panic!("debería decir ocupado: {otro:?}"),
        }
    })
    .unwrap();
    protocolo::soltar(&p.tab);
    // Y el que dirigia queda libre para la siguiente.
    assert!(protocolo::ocupar(&p.tel));
    protocolo::soltar(&p.tel);
}

#[test]
fn lo_tocado_mientras_se_sincronizaba_no_trae_lo_viejo_la_vuelta_siguiente() {
    let p = montar("a-ultima-hora");
    p.emparejar();
    dibujo(&p.tel, "d1", "v1", None);
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "Planta")
        },
    );
    p.general();
    dibujo(&p.tel, "d1", "v2", None);
    sincronizar(&p.tel, &p.tab, &[GENERAL], &p.reloj, &|| {
        dibujo(&p.tel, "d1", "v3 guardado a última hora", None)
    });
    assert!(texto_del_dibujo(&p.tab, "d1").contains("v2"));
    assert_eq!(p.general().fusionados, 0, "nada que juntar");
    assert!(texto_del_dibujo(&p.tel, "d1").contains("v3"));
    assert!(
        texto_del_dibujo(&p.tab, "d1").contains("v3"),
        "la tableta recibe lo último"
    );
}

#[test]
fn cada_chat_dice_cuando_se_toco_por_ultima_vez() {
    let p = montar("tocado");
    mensaje(&p.tel, &p.reloj, nota("t1", "hola"));
    proyecto(&p.tel, json!({"id":"pr-1","nombre":"Obra","tocado":5}));
    let tocado = p.reloj.ahora();
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-1"),
            ..nota("t2", "en la obra")
        },
    );
    let chats = p.tel.chats().unwrap();
    assert_eq!(chats[0].tocado, tocado - 1);
    assert_eq!(chats[1].tocado, tocado);
}

#[test]
fn el_caso_de_tesis_sin_maestro_no_se_pierde_ningun_lienzo() {
    let p = montar("tesis");
    p.emparejar();
    dibujo(&p.tab, "d1", "uno", None);
    dibujo(&p.tab, "d2", "dos", None);
    proyecto(
        &p.tab,
        json!({"id":"tesis","nombre":"Tesis","hojas":[{"id":"h1","nombre":"Uno","dibujo":"d1"},{"id":"h2","nombre":"Dos","dibujo":"d2"}],"tocado":5}),
    );
    p.sincronizar(&["tesis"]);
    assert_eq!(hojas(&p.tel), ["h1", "h2"]);

    p.reloj.saltar(1_000);
    dibujo(&p.tab, "d3", "tres", None);
    let mut t = p.tab.leer_proyectos().pop().unwrap();
    let mut l = t
        .como_objeto()
        .unwrap()
        .obtener("hojas")
        .unwrap()
        .como_lista()
        .unwrap()
        .to_vec();
    l.push(Json::de_valor(
        &json!({"id":"h3","nombre":"Tres","dibujo":"d3"}),
    ));
    kotlin::poner(&mut t, "hojas", Json::Lista(l));
    kotlin::poner(&mut t, "tocado", Json::numero(6));
    p.tab.guardar_proyecto(&t).unwrap();
    // El telefono queda roto como lo dejo el envio: el mismo lienzo tres
    // veces, tocado despues.
    let mut r = p.tel.leer_proyectos().pop().unwrap();
    let dos = r
        .como_objeto()
        .unwrap()
        .obtener("hojas")
        .unwrap()
        .como_lista()
        .unwrap()[1]
        .clone();
    kotlin::poner(
        &mut r,
        "hojas",
        Json::Lista(vec![dos.clone(), dos.clone(), dos]),
    );
    kotlin::poner(&mut r, "tocado", Json::numero(9));
    p.tel.guardar_proyecto(&r).unwrap();
    assert_eq!(hojas(&p.tel), ["h2"], "nunca dos hojas con el mismo id");

    p.sincronizar(&["tesis"]);
    let mut a = hojas(&p.tel);
    a.sort();
    assert_eq!(a, ["h1", "h2", "h3"]);
    let mut b = hojas(&p.tab);
    b.sort();
    assert_eq!(b, ["h1", "h2", "h3"]);
    assert!(texto_del_dibujo(&p.tel, "d3").contains("tres"));
    // Y en los dos quedo copia de como estaba antes de esa vuelta.
    let copia = &crate::copias::lista(&p.tel, "tesis")[0];
    assert_eq!(copia.hojas, 1);
    assert!(copia.motivo.contains("Tableta"));
    assert_eq!(crate::copias::lista(&p.tab, "tesis")[0].hojas, 3);
}

#[test]
fn dos_aparatos_que_repararon_su_chat_por_separado_acaban_con_uno() {
    let p = montar("registros");
    p.emparejar();
    proyecto(&p.tel, json!({"id":"p","nombre":"Obra","tocado":1}));
    p.sincronizar(&["p"]);
    let id = "registro-p-d1";
    for d in [&p.tel, &p.tab] {
        mensaje(
            d,
            &p.reloj,
            Nuevo {
                clase: "DIBUJO",
                proyecto: Some("p"),
                referencia: Some("d1"),
                ..nota(id, "Lienzo")
            },
        );
    }
    p.sincronizar(&["p"]);
    let cuantos = |d: &DiscoAndroid| {
        d.leer_mensajes()
            .iter()
            .filter(|m| kotlin::cadena(m, "id") == Some(id))
            .count()
    };
    assert_eq!(cuantos(&p.tel), 1);
    assert_eq!(cuantos(&p.tab), 1);
    assert_eq!(senas(&p.tel, "p"), senas(&p.tab, "p"));
    p.sincronizar(&["p"]);
    assert_eq!(cuantos(&p.tel), 1);
}

#[test]
fn un_proyecto_borrado_en_un_lado_se_borra_en_el_otro_con_su_lapida() {
    let p = montar("lapida");
    p.emparejar();
    proyecto(&p.tel, json!({"id":"pr-9","nombre":"Viejo","tocado":1}));
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-9"),
            ..nota("t1", "algo")
        },
    );
    p.sincronizar(&["pr-9"]);
    assert_eq!(p.tab.leer_proyectos().len(), 1);
    p.reloj.saltar(10_000);
    p.tel
        .borrar_chat("pr-9", "prueba", p.reloj.ahora(), "")
        .unwrap();
    // **Sin preguntar, la lapida se resuelve** (Android 0.245): la tableta
    // lo tiene igual que lo vio el telefono al borrarlo (su testigo), asi que
    // se borra alli tambien, con su copia delante.
    p.vuelta_del_tel(None);
    assert!(
        p.tab.leer_proyectos().is_empty(),
        "sin tocar alli: se borra"
    );
    assert!(senas(&p.tab, "pr-9").is_empty());
    assert!(
        !crate::copias::lista(&p.tab, "pr-9").is_empty(),
        "queda copia de lo borrado"
    );
    // La lapida que se cumplio es la misma en los dos.
    let l_tel = p
        .tel
        .lapidas()
        .into_iter()
        .find(|l| l.chat == "pr-9")
        .unwrap();
    let l_tab = p
        .tab
        .lapidas()
        .into_iter()
        .find(|l| l.chat == "pr-9")
        .unwrap();
    assert!(l_tel.id.is_some() && l_tel.es_la_misma(&l_tab));
}

#[test]
fn sin_preguntar_un_proyecto_borrado_que_alli_cambio_se_queda_con_su_aviso() {
    let p = montar("lapida-cambiada");
    p.emparejar();
    proyecto(&p.tel, json!({"id":"pr-9","nombre":"Viejo","tocado":1}));
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-9"),
            ..nota("t1", "algo")
        },
    );
    p.sincronizar(&["pr-9"]);
    p.reloj.saltar(10_000);
    // La tableta escribe dentro y luego el telefono lo borra sin saberlo.
    mensaje(
        &p.tab,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-9"),
            ..nota("t2", "escrito despues")
        },
    );
    p.tel
        .borrar_chat("pr-9", "prueba", p.reloj.ahora(), "")
        .unwrap();
    p.vuelta_del_tel(None);
    assert_eq!(p.tab.leer_proyectos().len(), 1, "cambiado alli: se queda");
    assert_eq!(senas(&p.tab, "pr-9").len(), 2, "con lo escrito despues");
    let alli = crate::borrados::avisos(&p.tab);
    assert!(
        alli.iter()
            .any(|a| a.chat == "pr-9" && a.uid.is_none() && a.clase == crate::borrados::AQUI_SIGUE),
        "alli se dice que se borro en el otro: {alli:?}"
    );
    let aqui = crate::borrados::avisos(&p.tel);
    assert!(
        aqui.iter()
            .any(|a| a.chat == "pr-9" && a.clase == crate::borrados::ALLI_SIGUE),
        "y aqui, que sigue alli: {aqui:?}"
    );
    assert!(p.tel.leer_proyectos().is_empty(), "ni resucita aqui");
}

/// Un proyecto que la tableta borro y el telefono no ha tocado desde
/// entonces: una vuelta desde el telefono lo borraria AQUI (en el telefono).
fn borrado_en_la_tableta(etiqueta: &str) -> Par {
    let p = montar(etiqueta);
    p.emparejar();
    proyecto(&p.tel, json!({"id":"pr-9","nombre":"Tesis","tocado":1}));
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-9"),
            ..nota("t1", "horas de trabajo")
        },
    );
    p.sincronizar(&["pr-9"]);
    p.reloj.saltar(10_000);
    p.tab
        .borrar_chat("pr-9", "prueba", p.reloj.ahora(), "")
        .unwrap();
    assert!(p.tab.leer_proyectos().is_empty());
    p
}

fn todo_marcado(pr: &crate::vuelta::Pregunta, lo_mio_manda: bool) -> crate::vuelta::Eleccion {
    crate::vuelta::Eleccion {
        elegidos: pr.filas.iter().map(|f| f.id.clone()).collect(),
        lo_mio_manda,
    }
}

#[test]
fn lo_borrado_en_el_otro_llega_sin_marcar_y_desmarcado_no_se_borra_aqui() {
    // K4: el caso del usuario. Borrar aqui por una lapida solo con la
    // casilla marcada; y la casilla empieza SIN marcar.
    let p = borrado_en_la_tableta("k4-desmarcado");
    let mut fila = None;
    p.vuelta_del_tel(Some(&mut |pr: crate::vuelta::Pregunta| {
        fila = pr.filas.iter().find(|f| f.id == "pr-9").cloned();
        // El usuario pulsa «Sincronizar» sin tocar nada.
        Some(crate::vuelta::Eleccion {
            elegidos: pr
                .filas
                .iter()
                .filter(|f| f.marcado)
                .map(|f| f.id.clone())
                .collect(),
            lo_mio_manda: false,
        })
    }));
    let fila = fila.expect("sale en la lista para poder decidir");
    assert!(fila.se_borra_aqui, "la fila dice que se borraria aqui");
    assert!(!fila.marcado, "y empieza sin marcar");
    assert_eq!(p.tel.leer_proyectos().len(), 1, "desmarcado no se borra");
    assert_eq!(senas(&p.tel, "pr-9").len(), 1, "ni sus mensajes");
    assert!(
        p.tab.leer_proyectos().is_empty(),
        "y tampoco se sincroniza: alli sigue borrado"
    );
}

#[test]
fn lo_borrado_en_el_otro_se_borra_aqui_solo_si_se_marca() {
    let p = borrado_en_la_tableta("k4-marcado");
    p.vuelta_del_tel(Some(&mut |pr: crate::vuelta::Pregunta| {
        Some(todo_marcado(&pr, false))
    }));
    assert!(p.tel.leer_proyectos().is_empty(), "marcado: se borra aqui");
    assert!(senas(&p.tel, "pr-9").is_empty());
    // Con copia antes: se puede volver.
    assert!(
        !crate::copias::lista(&p.tel, "pr-9").is_empty(),
        "queda copia de lo borrado"
    );
}

#[test]
fn sin_preguntar_lo_borrado_en_el_otro_y_sin_tocar_aqui_se_borra_aqui_con_copia() {
    // «Sincronizar con todos» (Android 0.245): el telefono no ha tocado el
    // proyecto desde que la tableta lo borro: se borra aqui, con su copia.
    let p = borrado_en_la_tableta("k4-sin-preguntar");
    p.vuelta_del_tel(None);
    assert!(p.tel.leer_proyectos().is_empty());
    assert!(senas(&p.tel, "pr-9").is_empty());
    assert!(
        !crate::copias::lista(&p.tel, "pr-9").is_empty(),
        "queda copia de lo borrado"
    );
    assert!(p.tab.leer_proyectos().is_empty(), "ni resucita alli");
}

#[test]
fn con_lo_mio_manda_lo_borrado_en_el_otro_no_se_borra_aqui_y_vuelve_alla() {
    // El usuario vacio un aparato y quiere que el otro lo vuelva a llenar.
    let p = borrado_en_la_tableta("k4-mio-manda");
    let mut guardado_antes = p.tel.elegidos("id-tab");
    p.vuelta_del_tel(Some(&mut |pr: crate::vuelta::Pregunta| {
        Some(todo_marcado(&pr, true))
    }));
    assert_eq!(p.tel.leer_proyectos().len(), 1, "aqui no se borra nada");
    assert_eq!(p.tab.leer_proyectos().len(), 1, "y alli vuelve entero");
    assert_eq!(senas(&p.tab, "pr-9"), senas(&p.tel, "pr-9"));
    assert!(
        p.tab.lapidas().iter().all(|l| l.chat != "pr-9"),
        "alli se levanta la lapida, o la siguiente vuelta lo quitaria"
    );
    // Lo mio manda es de una vez: no cambia lo elegido de siempre.
    assert_eq!(p.tel.elegidos("id-tab"), guardado_antes.take());
}

// ------------------------------------------------- lo mio manda (una direccion)

#[test]
fn lo_borrado_en_el_otro_se_borra_aqui_de_siempre_y_con_lo_mio_manda_vuelve_alla() {
    // El mismo montaje dos veces: primero como siempre, para dejar escrito
    // que `Acordar` no cambia, y luego con el telefono al mando.
    let normal = montar("mando-borrado-normal");
    let mando = montar("mando-borrado-mando");
    for (p, al_mando) in [(&normal, false), (&mando, true)] {
        p.emparejar();
        mensaje(&p.tel, &p.reloj, nota("t1", "la que borran alli"));
        p.general();
        assert_eq!(p.tab.leer_mensajes().len(), 1);
        p.reloj.saltar(10_000);
        borrar(&p.tab, &p.reloj, "t1");
        if al_mando {
            p.mandando(&[GENERAL]);
        } else {
            p.general();
        }
        if al_mando {
            assert_eq!(texto_de(&p.tel), ["la que borran alli"], "aqui no se borra");
            assert_eq!(texto_de(&p.tab), ["la que borran alli"], "y vuelve alla");
        } else {
            assert!(texto_de(&p.tel).is_empty(), "de siempre: se borra aqui");
            assert!(texto_de(&p.tab).is_empty());
        }
    }
}

#[test]
fn con_lo_mio_manda_lo_que_borre_aqui_no_vuelve_a_entrar_y_lo_que_solo_hay_alli_llega() {
    let p = montar("mando-borrado-mio");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "la mia borrada"));
    p.general();
    p.reloj.saltar(10_000);
    borrar(&p.tel, &p.reloj, "t1");
    mensaje(&p.tab, &p.reloj, nota("b1", "solo suya"));
    p.mandando(&[GENERAL]);
    let aqui = texto_de(&p.tel);
    assert!(!aqui.contains(&"la mia borrada".to_string()), "{aqui:?}");
    assert!(aqui.contains(&"solo suya".to_string()), "lo suyo si llega");
    assert!(
        !texto_de(&p.tab).contains(&"la mia borrada".to_string()),
        "mi borrado va alla"
    );
}

#[test]
fn con_lo_mio_manda_lo_cambiado_en_los_dos_no_se_junta_sino_que_se_manda() {
    let p = montar("mando-fusion");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("t1", "original"));
    p.general();
    p.reloj.saltar(10_000);
    editar(&p.tel, "t1", |m| {
        kotlin::poner(m, "texto", Json::cadena("mio"))
    });
    editar(&p.tab, "t1", |m| {
        kotlin::poner(m, "texto", Json::cadena("suyo"));
    });
    let hecho = p.mandando(&[GENERAL]);
    assert_eq!(hecho.fusionados, 0, "no se junta nada");
    assert_eq!(texto_de(&p.tel), ["mio"]);
    assert_eq!(texto_de(&p.tab), ["mio"]);
}

#[test]
fn con_lo_mio_manda_mi_archivo_no_lo_pisa_el_suyo_y_el_que_aqui_no_hay_se_trae() {
    let p = montar("mando-archivos");
    p.emparejar();
    dibujo(&p.tel, "d1", "mio v1", None);
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "Planta")
        },
    );
    p.general();
    p.reloj.saltar(10_000);
    // Solo el otro lo toca: de siempre esto seria un «traer».
    dibujo(&p.tab, "d1", "suyo v2", None);
    dibujo(&p.tab, "d2", "solo suyo", None);
    mensaje(
        &p.tab,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d2"),
            ..nota("b1", "Alzado")
        },
    );
    p.mandando(&[GENERAL]);
    assert!(
        texto_del_dibujo(&p.tel, "d1").contains("mio v1"),
        "no me pisa"
    );
    assert!(
        texto_del_dibujo(&p.tab, "d1").contains("mio v1"),
        "el mio va"
    );
    assert!(
        texto_del_dibujo(&p.tel, "d2").contains("solo suyo"),
        "lo que aqui no existe si se trae"
    );
}

#[test]
fn de_siempre_el_archivo_que_solo_toco_el_otro_si_me_pisa() {
    // El caso negativo del de arriba: sin mando, lo tocado alli llega.
    let p = montar("mando-archivos-normal");
    p.emparejar();
    dibujo(&p.tel, "d1", "mio v1", None);
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "DIBUJO",
            referencia: Some("d1"),
            ..nota("t1", "Planta")
        },
    );
    p.general();
    p.reloj.saltar(10_000);
    dibujo(&p.tab, "d1", "suyo v2", None);
    p.general();
    assert!(texto_del_dibujo(&p.tel, "d1").contains("suyo v2"));
}

#[test]
fn con_lo_mio_manda_mi_proyecto_queda_entero_y_el_suyo_solo_viaja_si_aqui_no_hay() {
    let p = montar("mando-proyecto");
    p.emparejar();
    proyecto(
        &p.tel,
        json!({"id":"pr-1","nombre":"Reforma","hojas":[{"id":"h1"}],"tocado":5}),
    );
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-1"),
            ..nota("t1", "algo")
        },
    );
    p.sincronizar(&["pr-1"]);
    // El otro le anade una hoja mas tarde: de siempre se sumarian.
    let mut suyo = p.tab.leer_proyectos().pop().unwrap();
    let mut l = suyo
        .como_objeto()
        .unwrap()
        .obtener("hojas")
        .unwrap()
        .como_lista()
        .unwrap()
        .to_vec();
    l.push(Json::de_valor(&json!({"id":"h2"})));
    kotlin::poner(&mut suyo, "hojas", Json::Lista(l));
    kotlin::poner(&mut suyo, "tocado", Json::numero(99));
    p.tab.guardar_proyecto(&suyo).unwrap();
    // Y un proyecto que aqui no existe.
    proyecto(
        &p.tab,
        json!({"id":"pr-2","nombre":"Solo suyo","hojas":[{"id":"z1"}],"tocado":7}),
    );
    mensaje(
        &p.tab,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-2"),
            ..nota("b1", "algo")
        },
    );
    p.mandando(&["pr-1", "pr-2"]);
    let mio = |d: &DiscoAndroid, id: &str| -> Vec<String> {
        let pr = d
            .leer_proyectos()
            .into_iter()
            .find(|p| kotlin::cadena(p, "id") == Some(id))
            .unwrap();
        pr.como_objeto()
            .unwrap()
            .obtener("hojas")
            .unwrap()
            .como_lista()
            .unwrap()
            .iter()
            .map(|h| kotlin::cadena(h, "id").unwrap().to_string())
            .collect()
    };
    assert_eq!(mio(&p.tel, "pr-1"), ["h1"], "el mio, entero");
    assert_eq!(mio(&p.tab, "pr-1"), ["h1"], "y el suyo queda como el mio");
    assert_eq!(mio(&p.tel, "pr-2"), ["z1"], "el que aqui no hay, llega");
}

/// **Tareas al instante** (10-oct-2026): la vuelta recortada a un chat
/// junta ese chat y nada mas, con el cable de siempre: quien responde no
/// nota la diferencia.
#[test]
fn la_vuelta_de_solo_estos_chats_junta_esos_y_deja_los_demas_para_la_entera() {
    let p = montar("solo-estos");
    p.emparejar();
    proyecto(
        &p.tel,
        json!({"id":"pr-1","nombre":"Obra","hojas":[],"tocado":5}),
    );
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-1"),
            ..nota("o1", "- [ ] tarea")
        },
    );
    mensaje(&p.tel, &p.reloj, nota("g1", "en guardados"));
    let solo = |chats: &[&str]| {
        conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
            let mut hecho = Hecho::default();
            let elegidos: BTreeSet<String> = chats.iter().map(|c| c.to_string()).collect();
            crate::vuelta::solo_estos(
                s,
                &elegidos,
                &mut hecho,
                "",
                &|| p.reloj.ahora(),
                &mut |_| {},
            )
            .unwrap();
            hecho
        })
        .unwrap()
    };
    solo(&["pr-1"]);
    assert_eq!(
        senas(&p.tab, "pr-1"),
        ["1a".to_string()].into(),
        "el chat pedido llega"
    );
    assert!(
        senas(&p.tab, GENERAL).is_empty(),
        "caso negativo: el otro no viaja"
    );
    // Lo tachado despues tambien, y otra vez sin tocar «Guardados».
    editar(&p.tel, "o1", |m| {
        kotlin::poner(m, "texto", Json::cadena("- [x] tarea"))
    });
    solo(&["pr-1"]);
    assert!(texto_de(&p.tab).contains(&"- [x] tarea".to_string()));
    assert!(senas(&p.tab, GENERAL).is_empty());
    // Un chat que no esta en ninguno de los dos no rompe nada.
    solo(&["no-existe"]);
    // La entera se lleva el resto.
    p.vuelta_del_tel(None);
    assert_eq!(senas(&p.tab, GENERAL), ["1a".to_string()].into());
}

/// Un chat desmarcado con ese aparato en «¿Que sincronizar?» no se cuela
/// por la vuelta recortada.
#[test]
fn la_vuelta_recortada_respeta_lo_desmarcado_con_ese_aparato() {
    let p = montar("solo-desmarcado");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("g1", "en guardados"));
    p.tel
        .guardar_elegidos("id-tab", &BTreeSet::from(["otro".to_string()]))
        .unwrap();
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        let mut hecho = Hecho::default();
        let chats = BTreeSet::from([GENERAL.to_string()]);
        crate::vuelta::solo_estos(s, &chats, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {})
            .unwrap();
    })
    .unwrap();
    assert!(senas(&p.tab, GENERAL).is_empty());
}

// ------------------------------------- lo nacido despues y lo pequeno primero

/// Elige con el usuario: todo menos `fuera`.
fn todo_menos(pr: &crate::vuelta::Pregunta, fuera: &str) -> crate::vuelta::Eleccion {
    crate::vuelta::Eleccion {
        elegidos: pr
            .filas
            .iter()
            .filter(|f| f.id != fuera)
            .map(|f| f.id.clone())
            .collect(),
        lo_mio_manda: false,
    }
}

#[test]
fn un_chat_nacido_despues_de_elegir_viaja_solo_y_lo_desmarcado_sigue_fuera() {
    // Android 26-oct-2026 (`Disco.elegidosAhora`): con la eleccion guardada,
    // el proyecto donde se grabo la clase —nacido despues de elegir— no
    // viajaba nunca en la vuelta sin preguntar.
    let p = montar("nacido-despues");
    p.emparejar();
    for (pr, nombre) in [("pr-1", "Obra"), ("pr-2", "Privado")] {
        proyecto(&p.tel, json!({"id": pr, "nombre": nombre, "tocado": 1}));
        let id = format!("{pr}-n");
        mensaje(
            &p.tel,
            &p.reloj,
            Nuevo {
                proyecto: Some(pr),
                ..nota(&id, nombre)
            },
        );
    }
    p.vuelta_del_tel(Some(&mut |pr: crate::vuelta::Pregunta| {
        Some(todo_menos(&pr, "pr-2"))
    }));
    assert_eq!(senas(&p.tab, "pr-1").len(), 1);
    assert!(senas(&p.tab, "pr-2").is_empty(), "desmarcado no viaja");
    // Lo ofrecido queda apuntado como en el movil: un chat por linea.
    let ofrecidos = std::fs::read_to_string(p.tel.sincro().join("elegidos/id-tab.ofrecidos"))
        .expect("elegidos/<otro>.ofrecidos, como Android");
    assert!(ofrecidos.lines().any(|l| l == "pr-2"));
    assert!(ofrecidos.lines().any(|l| l == "pr-1"));

    // Nace un chat en cada aparato despues de elegir.
    proyecto(
        &p.tel,
        json!({"id":"pr-3","nombre":"Clase grabada","tocado":2}),
    );
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-3"),
            ..nota("c1", "la clase")
        },
    );
    proyecto(
        &p.tab,
        json!({"id":"pr-4","nombre":"De la tableta","tocado":2}),
    );
    mensaje(
        &p.tab,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-4"),
            ..nota("t4", "de alli")
        },
    );
    // La vuelta automatica (sin preguntar) se los lleva y deja fuera pr-2.
    p.vuelta_del_tel(None);
    assert_eq!(senas(&p.tab, "pr-3").len(), 1, "lo nacido aqui entra");
    assert_eq!(senas(&p.tel, "pr-4").len(), 1, "y lo nacido alli tambien");
    assert!(
        senas(&p.tab, "pr-2").is_empty(),
        "lo desmarcado sigue fuera"
    );
    // Al preguntar otra vez, lo nuevo sale marcado y pr-2 desmarcado.
    let mut marcados = BTreeSet::new();
    p.vuelta_del_tel(Some(&mut |pr: crate::vuelta::Pregunta| {
        marcados = pr
            .filas
            .iter()
            .filter(|f| f.marcado)
            .map(|f| f.id.clone())
            .collect();
        Some(todo_menos(&pr, "pr-2"))
    }));
    assert!(marcados.contains("pr-3") && marcados.contains("pr-4"));
    assert!(!marcados.contains("pr-2"));
}

#[test]
fn elegido_con_una_version_de_antes_lo_nuevo_no_entra_solo() {
    // Sin `.ofrecidos` (elegido antes del 26-oct) se hace como siempre: solo
    // lo elegido. Es lo que hace Android con la lista vieja.
    let p = montar("elegido-de-antes");
    p.emparejar();
    proyecto(&p.tel, json!({"id":"pr-5","nombre":"Nuevo","tocado":1}));
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            proyecto: Some("pr-5"),
            ..nota("n5", "nuevo")
        },
    );
    p.tel
        .guardar_elegidos("id-tab", &BTreeSet::from([GENERAL.to_string()]))
        .unwrap();
    assert_eq!(
        p.tel.elegidos_ahora("id-tab", &["pr-5".to_string()]),
        Some(BTreeSet::from([GENERAL.to_string()]))
    );
    p.vuelta_del_tel(None);
    assert!(senas(&p.tab, "pr-5").is_empty());
}

/// Un adjunto de `bytes` en el telefono, con su mensaje en `proyecto`.
fn adjunto(p: &Par, rel: &str, bytes: usize, id: &str, proyecto: Option<&str>) {
    let f = p.tel.raiz().join(rel);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(&f, vec![7u8; bytes]).unwrap();
    mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "ARCHIVO",
            proyecto,
            ruta: Some(p.tel.absoluta(rel)),
            ..nota(id, "")
        },
    );
}

#[test]
fn los_archivos_van_de_pequeno_a_grande_y_si_se_corta_lo_pequeno_ya_esta() {
    // Android 26-oct-2026 (`aplicarArchivos`): una clase con un video de
    // megas y su captura. Si la vuelta se corta en el video, la captura ya
    // llego, y el video se ofrece otra vez en la vuelta siguiente.
    let p = montar("pequeno-primero");
    p.emparejar();
    // El grande primero en el chat, para que el orden no sea por casualidad.
    adjunto(&p, "guardados/Clase (1).mp4", 3 * 1024 * 1024, "v1", None);
    adjunto(&p, "guardados/clase-1-1.png", 2_000, "c1", None);
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        let mut hecho = Hecho::default();
        let prep = s.preparar(GENERAL).unwrap();
        s.aplicar(&prep, &mut hecho).unwrap();
        let arch = s.preparar_archivos(&prep).unwrap();
        let orden: Vec<String> = arch
            .en_orden()
            .iter()
            .map(|p| p.sena().to_string())
            .collect();
        assert_eq!(
            orden,
            ["guardados/clase-1-1.png", "guardados/Clase (1).mp4"],
            "de pequeno a grande"
        );
        // Se corta despues del primero.
        let primero = arch.en_orden()[0].clone();
        s.aplicar_pasos(&arch, &[&primero], &mut hecho, &mut |_| {})
            .unwrap();
    })
    .unwrap();
    assert!(p.tab.raiz().join("guardados/clase-1-1.png").is_file());
    assert!(!p.tab.raiz().join("guardados/Clase (1).mp4").is_file());
    // La vuelta siguiente trae lo que falto, aunque no se cerro la anterior.
    p.vuelta_del_tel(None);
    assert_eq!(
        std::fs::metadata(p.tab.raiz().join("guardados/Clase (1).mp4"))
            .unwrap()
            .len(),
        3 * 1024 * 1024
    );
    // Y la otra ya no mueve nada: el parentesis no hace que se reenvie.
    let hecho = p.general();
    assert_eq!(hecho.archivos, 0, "nada que mover");
}

#[test]
fn la_prioridad_de_cada_archivo_es_la_de_la_lista_del_usuario() {
    use crate::prioridad::{Nivel, Pieza, nivel};
    // 1 tareas, 2 chats compartidos, 3 archivos, 4 lienzos/notas/textos, 5
    // videos (`Prioridad.nivel` de Android).
    let n = |rel: &str, compartido: bool| {
        nivel(&Pieza {
            compartido,
            ..Pieza::de(rel, 1)
        })
    };
    assert_eq!(n("guardados/plano.pdf", true), Nivel::Compartidos);
    assert_eq!(n("pins/draw/d1.excalidraw.gz", true), Nivel::Compartidos);
    assert_eq!(n("guardados/plano.pdf", false), Nivel::Archivos);
    assert_eq!(n("guardados/foto.png", false), Nivel::Archivos);
    assert_eq!(n("pins/draw/d1.excalidraw.gz", false), Nivel::LienzosYNotas);
    assert_eq!(n("pins/draw/d1.marcas", false), Nivel::LienzosYNotas);
    assert_eq!(n("tablas/t1.json", false), Nivel::LienzosYNotas);
    assert_eq!(n("guardados/Clase (1).mp4", false), Nivel::Pesado);
    assert_eq!(
        n("guardados/Clase (1).MP4", true),
        Nivel::Pesado,
        "un video, ultimo siempre"
    );
    assert_eq!(n("voz/nota.m4a", false), Nivel::Pesado);
}

#[test]
fn una_vuelta_con_archivos_en_varios_chats_los_deja_todos_acordados() {
    // La vuelta mueve los archivos de todos los chats juntos, por
    // prioridad, y cierra cada chat dos veces: lo de los dos lados tiene
    // que quedar igual y acordado, como chat a chat.
    let p = montar("varios-chats-archivos");
    p.emparejar();
    for (pr, n) in [("pr-a", 5_000usize), ("pr-b", 50)] {
        proyecto(&p.tel, json!({"id": pr, "nombre": pr, "tocado": 1}));
        let rel = format!("guardados/{pr}.pdf");
        let id = format!("{pr}-f");
        adjunto(&p, &rel, n, &id, Some(pr));
    }
    adjunto(&p, "guardados/video.mp4", 9_000, "v-g", None);
    p.vuelta_del_tel(None);
    for pr in ["pr-a", "pr-b"] {
        assert!(p.tab.raiz().join(format!("guardados/{pr}.pdf")).is_file());
        assert_eq!(senas(&p.tab, pr).len(), 1);
    }
    assert!(p.tab.raiz().join("guardados/video.mp4").is_file());
    for chat in ["pr-a", "pr-b", GENERAL] {
        let pendiente = conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
            let prep = s.preparar(chat).unwrap();
            let arch = s.preparar_archivos(&prep).unwrap();
            (prep.pasos.len(), arch.pasos.len())
        })
        .unwrap();
        assert_eq!(pendiente, (0, 0), "{chat}: todo acordado");
    }
}

/// **La revision de urgencia de una lista viaja y se junta** (4-nov-2026,
/// la parte de la urgencia de `SincronizarDeVerdadTest` de Android): el
/// fichero de una lista de tareas (un MINIAPP, que no es adjunto ni nota)
/// viaja con su mensaje, y si los dos revisan otra tarea a la vez, al cabo
/// de dos vueltas los dos tienen las tres.
#[test]
fn la_urgencia_de_una_lista_viaja_y_se_junta_en_los_dos() {
    use crate::urgencias::{self, Guardada, Tareas};
    let p = montar("urgencia");
    p.emparejar();
    let lista = mensaje(
        &p.tel,
        &p.reloj,
        Nuevo {
            clase: "MINIAPP",
            ..nota("ls", "# Obra\n- [ ] Mandar la cotización\n")
        },
    );
    let rel = format!("pins/draw/anot-{}.urgencia.json", kotlin::unico(&lista));
    let s = |cuando, aparato: &str| Guardada {
        consecuencia: vec![0.1, 0.2, 0.3, 0.4],
        confianza: 0.6,
        bloquea: 0.8,
        plazo_ajeno: 0.0,
        piden_ya: None,
        cuando,
        aparato: aparato.into(),
    };
    let una = |t: &str, g| Tareas::from([(t.to_string(), g)]);
    let (en_tel, en_tab) = (p.tel.raiz().join(&rel), p.tab.raiz().join(&rel));
    assert!(urgencias::anadir(&en_tel, &una("Mandar la cotización", s(5, "tel"))).unwrap());
    assert!(
        p.tel
            .alcance(GENERAL)
            .unwrap()
            .iter()
            .any(|(r, _)| *r == rel),
        "es del mensaje de la lista aunque no sea adjunto ni nota"
    );
    p.general();
    assert!(
        urgencias::leer(&en_tab).contains_key("Mandar la cotización"),
        "la urgencia de la lista viaja"
    );

    // Los dos revisan otra tarea a la vez; la de la tableta, mas nueva.
    urgencias::anadir(&en_tel, &una("Pedir cemento", s(7, "tel"))).unwrap();
    urgencias::anadir(&en_tab, &una("Llamar al cliente", s(8, "tab"))).unwrap();
    std::fs::File::options()
        .write(true)
        .open(&en_tab)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    p.general();
    p.general();
    for f in [&en_tel, &en_tab] {
        assert_eq!(
            urgencias::leer(f).into_keys().collect::<Vec<_>>(),
            ["Llamar al cliente", "Mandar la cotización", "Pedir cemento"],
            "en {}",
            f.display()
        );
    }
    assert_eq!(
        std::fs::read(&en_tel).unwrap(),
        std::fs::read(&en_tab).unwrap(),
        "byte a byte"
    );
    // Y ya no queda nada por mover.
    let pendiente = conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        let prep = s.preparar(GENERAL).unwrap();
        s.preparar_archivos(&prep).unwrap().pasos.len()
    })
    .unwrap();
    assert_eq!(pendiente, 0, "todo acordado");
}

/// **El avance del replanteo de un fichero de puntos viaja y se junta**
/// (Android 0.238, `el avance del replanteo de un fichero de puntos viaja y
/// se junta` de `SincronizarDeVerdadTest`): lo marcado en un aparato llega
/// al otro, y si los dos marcan a la vez (uno quita una marca y toma un
/// punto en campo) al cabo de dos vueltas los dos tienen lo mismo, byte a
/// byte.
#[test]
fn el_avance_del_replanteo_viaja_y_se_junta_en_los_dos() {
    use pindesk_replanteo::avance::{self as a, Avance};
    use pindesk_replanteo::levantamiento::Tomado;
    let p = montar("replanteo");
    p.emparejar();
    let m = mensaje(
        &p.tel,
        &p.reloj,
        nota("pt", "A1,10.0,20.0,1.0,Eje\nA2,11.0,21.0,1.0,Eje\n"),
    );
    let rel = format!("pins/draw/anot-{}.replanteo.json", kotlin::unico(&m));
    let (en_tel, en_tab) = (p.tel.raiz().join(&rel), p.tab.raiz().join(&rel));
    a::guardar(&en_tel, &Avance::default().marcar("A1", true, 5, "tel")).unwrap();
    p.general();
    assert!(a::leer(&en_tab).hecho("A1"), "el avance viaja");

    // Los dos marcan a la vez: se juntan, y lo quitado en uno tambien llega.
    a::guardar(&en_tel, &Avance::default().marcar("A2", true, 7, "tel")).unwrap();
    let tomado = Tomado {
        id: "aaaaaaaaaaaa".into(),
        nombre: "L1".into(),
        norte: "12.001".into(),
        este: "22.002".into(),
        codigo: "BORDE".into(),
        de: Some("A1".into()),
        cuando: 8,
        aparato: "tab".into(),
        ..Default::default()
    };
    a::guardar(
        &en_tab,
        &Avance::default()
            .marcar("A1", false, 8, "tab")
            .con_tomado(tomado),
    )
    .unwrap();
    std::fs::File::options()
        .write(true)
        .open(&en_tab)
        .unwrap()
        .set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(60))
        .unwrap();
    p.general();
    p.general();
    for f in [&en_tel, &en_tab] {
        let x = a::leer(f);
        assert!(!x.hecho("A1"), "en {}", f.display());
        assert!(x.hecho("A2"), "en {}", f.display());
        assert_eq!(
            x.vivos()[0].norte,
            "12.001",
            "el punto tomado tambien viaja"
        );
    }
    assert_eq!(
        std::fs::read(&en_tel).unwrap(),
        std::fs::read(&en_tab).unwrap(),
        "byte a byte"
    );
}

#[test]
fn un_adjunto_pequeno_se_mide_una_vez_y_la_cache_no_se_reescribe_sin_cambios() {
    // 8-nov-2026: cada vuelta de la nube volvia a medir cada foto de menos
    // de 4 MB. Ahora se recuerda por tamano y fecha, como lo grande.
    let p = montar("resumenes");
    adjunto(&p, "guardados/foto.png", 2_000, "f1", None);
    let foto = |d: &DiscoAndroid| {
        d.archivos(GENERAL, &Default::default())
            .unwrap()
            .into_iter()
            .find(|a| a.ruta == "guardados/foto.png")
            .unwrap()
    };
    let a = foto(&p.tel);
    let bueno = canonico::sha256_hex(&[7u8; 2_000]);
    assert_eq!(a.resumen, bueno);
    assert_eq!(a.crudo, bueno, "el crudo de un binario es el de sus bytes");
    let cache = p.tel.sincro().join("resumenes.txt");
    let texto = std::fs::read_to_string(&cache).unwrap();
    assert!(texto.contains("guardados/foto.png\t2000:"), "{texto}");

    // Lo apuntado vale mientras no cambie el archivo: con un resumen falso
    // a mano (y el mismo tamano y fecha), sale el falso. Es la prueba de
    // que no se volvio a medir.
    let falso = texto.replace(&bueno, "falso");
    std::fs::write(&cache, &falso).unwrap();
    let b = foto(&p.tel);
    assert_eq!(b.resumen, "falso");
    assert_eq!(b.crudo, "falso");

    // Sin nada nuevo que apuntar, el fichero no se reescribe.
    let viejo = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_000_000);
    std::fs::File::options()
        .write(true)
        .open(&cache)
        .unwrap()
        .set_modified(viejo)
        .unwrap();
    let _ = foto(&p.tel);
    assert_eq!(
        std::fs::metadata(&cache).unwrap().modified().unwrap(),
        viejo,
        "no se reescribio"
    );

    // Caso negativo: el archivo cambia (otro tamano) y se vuelve a medir.
    std::fs::write(p.tel.raiz().join("guardados/foto.png"), vec![9u8; 3_000]).unwrap();
    let c = foto(&p.tel);
    assert_eq!(c.resumen, canonico::sha256_hex(&[9u8; 3_000]));
    assert!(
        std::fs::read_to_string(&cache)
            .unwrap()
            .contains("guardados/foto.png\t3000:")
    );
}

// ------------------------------------------------ quien va primero (0.236)

/// Responde `hacia` en otro hilo (con quien atiende los sueltos, que lo
/// guarda en «Enviados») y `desde` dirige aqui; `a_mano`: con el `hola` de
/// una manual (`Sesion::conectar_a_mano`).
fn con_turno<T>(
    p: &Par,
    a_mano: bool,
    uso: impl FnOnce(&mut protocolo::Sesion<'_, DiscoAndroid, std::net::TcpStream>) -> T,
) -> protocolo::Resultado<T> {
    let escucha = std::net::TcpListener::bind(("127.0.0.1", 0))?;
    let puerto = escucha.local_addr()?.port();
    std::thread::scope(|hilos| {
        hilos.spawn(|| {
            if let Ok((flujo, _)) = escucha.accept() {
                let r = protocolo::Respondedor {
                    disco: &p.tab,
                    estado: &|_| {},
                    ahora: &|| p.reloj.ahora(),
                    mi_puerto: 0,
                    al_saludar: &|_, _| {},
                    suelto: None,
                };
                // Como el PC: quien atiende se puede cerrar desde fuera si
                // se queda quieto (`turno::cortar_las_quietas`).
                let otro = flujo.try_clone().ok();
                crate::turno::con_cierre(
                    move || {
                        if let Some(o) = &otro {
                            let _ = o.shutdown(std::net::Shutdown::Both);
                        }
                    },
                    || {
                        let _ = r.atender_con(flujo, [7u8; 32], None, &crate::CAPACIDADES);
                    },
                );
            }
        });
        let flujo = std::net::TcpStream::connect(("127.0.0.1", puerto))?;
        let mut s = if a_mano {
            protocolo::Sesion::conectar_a_mano(
                flujo,
                &p.tel,
                false,
                None,
                || p.reloj.ahora(),
                0,
                [3u8; 32],
                &mut |_| {},
            )?
        } else {
            protocolo::Sesion::conectar(
                flujo,
                &p.tel,
                false,
                None,
                || p.reloj.ahora(),
                0,
                [3u8; 32],
            )?
        };
        let r = uso(&mut s);
        s.adios();
        Ok(r)
    })
}

fn es_ocupado<T: std::fmt::Debug>(r: protocolo::Resultado<T>) -> bool {
    matches!(&r, Err(ErrorSincro::Remoto(e)) if e == crate::mensajes::OCUPADO)
}

#[test]
fn enviados_no_viaja_ni_en_el_catalogo_ni_en_la_vuelta_ni_pidiendolo() {
    crate::turno::reiniciar();
    let p = montar("enviados");
    p.emparejar();
    // Cada uno tiene su «Enviados», con el mismo id, y algo dentro.
    for (d, id) in [(&p.tel, "env-tel"), (&p.tab, "env-tab")] {
        proyecto(
            d,
            json!({"id": crate::turno::ENVIADOS, "nombre": "Enviados", "tocado": 1}),
        );
        mensaje(
            d,
            &p.reloj,
            Nuevo {
                proyecto: Some(crate::turno::ENVIADOS),
                ..nota(id, "solo de aqui")
            },
        );
    }
    mensaje(&p.tel, &p.reloj, nota("g1", "esto si viaja"));
    // Ni copia de seguridad (`Copias` de Android).
    assert!(
        !crate::copias::hacer(&p.tel, crate::turno::ENVIADOS, "prueba", p.reloj.ahora()).unwrap()
    );
    con_turno(&p, false, |s| {
        let catalogo = s.catalogo().unwrap();
        assert!(
            !catalogo.iter().any(|c| c.id == crate::turno::ENVIADOS),
            "no se ofrece: {catalogo:?}"
        );
        // Y pedido a mano, se dice que no viaja.
        let r = s
            .pedir_sin_lanzar(&crate::mensajes::Peticion::sobre(
                "inventario",
                crate::turno::ENVIADOS,
            ))
            .unwrap();
        assert_eq!(r.error.as_deref(), Some(crate::turno::NO_VIAJA));
        // La conversacion sigue sana despues del «no».
        assert!(s.lapidas().is_ok());
    })
    .unwrap();
    let v = p.vuelta_del_tel(None);
    assert!(!v.cancelada);
    let ids = |d: &DiscoAndroid| -> Vec<String> {
        d.leer_mensajes()
            .iter()
            .filter_map(|m| kotlin::cadena(m, "id").map(String::from))
            .collect()
    };
    let tab = ids(&p.tab);
    assert!(tab.contains(&"g1".to_string()), "lo normal pasa: {tab:?}");
    assert!(
        !tab.contains(&"env-tel".to_string()),
        "lo de «Enviados» no: {tab:?}"
    );
    assert!(!ids(&p.tel).contains(&"env-tab".to_string()));
    // Borrar mi «Enviados» no borra el suyo.
    p.reloj.saltar(10_000);
    p.tel
        .borrar_chat(crate::turno::ENVIADOS, "prueba", p.reloj.ahora(), "")
        .unwrap();
    p.vuelta_del_tel(Some(&mut |pr: crate::vuelta::Pregunta| {
        assert!(!pr.filas.iter().any(|f| f.id == crate::turno::ENVIADOS));
        assert!(pr.se_borran_alli.is_empty(), "{:?}", pr.se_borran_alli);
        Some(todo_marcado(&pr, false))
    }));
    assert!(ids(&p.tab).contains(&"env-tab".to_string()));
}

#[test]
fn una_automatica_cede_el_paso_a_un_envio_y_la_manual_no() {
    crate::turno::reiniciar();
    let p = montar("cede");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("n1", "uno"));
    let envio = crate::turno::Envio::empezar();
    let r = con_turno(&p, false, |s| {
        s.ceder_el_paso(true);
        let mut hecho = Hecho::default();
        crate::vuelta::una(s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {})
    })
    .unwrap();
    match r {
        Err(e) => assert!(e.cedio(), "cedio, no fallo: {e:?}"),
        Ok(v) => panic!("tenia que ceder: {v:?}"),
    }
    // Se despidio bien: los dos quedan libres para lo siguiente.
    assert!(protocolo::ocupar(&p.tab), "el otro quedo libre");
    protocolo::soltar(&p.tab);
    assert!(protocolo::ocupar(&p.tel));
    protocolo::soltar(&p.tel);
    // La pulsada a mano no cede aunque siga el envio.
    let r = con_turno(&p, true, |s| {
        let mut hecho = Hecho::default();
        crate::vuelta::una(s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {})
    })
    .unwrap();
    assert!(r.is_ok(), "{r:?}");
    drop(envio);
    assert_eq!(texto_de(&p.tab), texto_de(&p.tel), "la manual paso lo suyo");
    crate::turno::reiniciar();
}

#[test]
fn con_una_manual_aqui_la_automatica_del_otro_oye_ocupado_y_la_manual_no() {
    crate::turno::reiniciar();
    let p = montar("manual-delante");
    p.emparejar();
    let manual = crate::turno::Manual::empezar();
    // Sin el «ocupado» de delante: la primera peticion lo recibe.
    assert!(es_ocupado(con_turno(&p, false, |s| s.catalogo()).unwrap()));
    // Pedida a mano por el otro, se atiende.
    let r = con_turno(&p, true, |s| s.catalogo()).unwrap();
    assert!(r.is_ok(), "{r:?}");
    drop(manual);
    crate::turno::reiniciar();
}

#[test]
fn la_automatica_que_ya_se_atiende_se_corta_en_la_siguiente_peticion() {
    crate::turno::reiniciar();
    let p = montar("corte-seguro");
    p.emparejar();
    con_turno(&p, false, |s| {
        assert!(s.catalogo().is_ok(), "sin manual, se atiende");
        let manual = crate::turno::Manual::empezar();
        assert!(es_ocupado(s.lapidas()), "punto seguro: ocupado");
        // Y lo sigue diciendo hasta el adios.
        assert!(es_ocupado(s.catalogo()));
        drop(manual);
    })
    .unwrap();
    // El cerrojo del otro se solto.
    assert!(protocolo::ocupar(&p.tab));
    protocolo::soltar(&p.tab);
    crate::turno::reiniciar();
}

#[test]
fn la_automatica_del_otro_quieta_veinte_segundos_se_cierra_para_la_manual() {
    // §9.5: «si lleva 20 s sin pedir nada, se le cierra». Lo atendido queda
    // libre (el cerrojo) sin esperar a los 5 minutos de quien atiende.
    crate::turno::reiniciar();
    let p = montar("quieta");
    p.emparejar();
    con_turno(&p, false, |s| {
        assert!(s.catalogo().is_ok());
        assert_eq!(crate::turno::atendidas(), 1);
        let manual = crate::turno::Manual::empezar();
        // Recien pedido: no se le cierra todavia.
        assert_eq!(crate::turno::atendidas(), 1);
        crate::turno::cortar_las_quietas(ahora_ms() + crate::turno::QUIETA_MAX + 1, false);
        assert!(s.lapidas().is_err(), "la conexion se cerro");
        drop(manual);
    })
    .unwrap();
    assert!(protocolo::ocupar(&p.tab), "el cerrojo del otro se solto");
    protocolo::soltar(&p.tab);
    // La manual del otro no se cierra por quieta.
    con_turno(&p, true, |s| {
        let manual = crate::turno::Manual::empezar();
        crate::turno::cortar_las_quietas(ahora_ms() + crate::turno::QUIETA_MAX + 1, false);
        assert!(s.catalogo().is_ok(), "sigue atendida");
        drop(manual);
    })
    .unwrap();
    crate::turno::reiniciar();
}

#[test]
fn detener_para_la_vuelta_en_un_punto_seguro_sin_ser_un_fallo() {
    crate::turno::reiniciar();
    let p = montar("detener");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("n1", "uno"));
    // La que dirige este aparato, aunque sea manual.
    let r = con_turno(&p, true, |s| {
        crate::turno::detener(ahora_ms());
        let mut hecho = Hecho::default();
        crate::vuelta::una(s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {})
    })
    .unwrap();
    match r {
        Err(e) => assert!(e.detenida() && !e.cedio(), "detenida: {e:?}"),
        Ok(v) => panic!("tenia que pararse: {v:?}"),
    }
    assert!(crate::turno::automatica_en_pausa(ahora_ms()));
    assert!(protocolo::ocupar(&p.tab), "se despidio bien");
    protocolo::soltar(&p.tab);
    // (Lo que se atiende oye «ocupado» en su siguiente peticion: en
    // `turno::pruebas`, que en las pruebas «Detener» es solo del hilo.)
    crate::turno::reiniciar();
    // Despues, como siempre.
    let v = p.vuelta_del_tel(None);
    assert!(!v.cancelada);
}

fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

#[test]
fn una_manual_espera_a_que_la_automatica_suelte_el_cerrojo() {
    use std::cell::Cell;
    let p = montar("espera-cerrojo");
    assert!(protocolo::ocupar(&p.tel));
    let reloj = Cell::new(0i64);
    let mut dicho = Vec::new();
    // A la tercera mirada lo soltó la automatica.
    let entro = protocolo::ocupar_con_turno(
        &p.tel,
        true,
        &mut |t| dicho.push(t.to_string()),
        60_000,
        &|| reloj.get(),
        &|ms| {
            reloj.set(reloj.get() + ms);
            if reloj.get() >= 450 {
                protocolo::soltar(&p.tel);
            }
        },
    );
    assert!(entro);
    assert_eq!(dicho.len(), 1, "se dice una vez que espera");
    protocolo::soltar(&p.tel);
    // Sin manual no se espera; y con el plazo cumplido, tampoco.
    assert!(protocolo::ocupar(&p.tel));
    assert!(!protocolo::ocupar_con_turno(
        &p.tel,
        false,
        &mut |_| panic!(),
        60_000,
        &|| 0,
        &|_| panic!()
    ));
    let reloj = Cell::new(0i64);
    assert!(!protocolo::ocupar_con_turno(
        &p.tel,
        true,
        &mut |_| {},
        1_000,
        &|| reloj.get(),
        &|ms| reloj.set(reloj.get() + ms)
    ));
    protocolo::soltar(&p.tel);
}

/// Quien recibe un `suelto` en la prueba: apunta lo que llego y dice que
/// quedo en su «Enviados».
struct AlEnviados(std::sync::Arc<std::sync::Mutex<Vec<crate::al_lienzo::Suelto>>>);

impl crate::al_lienzo::Recibe for AlEnviados {
    fn aceptar(&mut self, _: &crate::al_lienzo::Suelto) -> Result<(), String> {
        Ok(())
    }
    fn guardar(
        &mut self,
        p: &crate::al_lienzo::Suelto,
        _: &std::path::Path,
    ) -> Result<crate::al_lienzo::Llegada, String> {
        self.0.lock().unwrap().push(p.clone());
        Ok(crate::al_lienzo::Llegada {
            donde: crate::al_lienzo::Donde::ChatAbierto,
            chat: Some("Enviados".into()),
            solo_aqui: true,
        })
    }
}

#[test]
fn un_envio_entra_aunque_el_otro_este_sincronizando_y_sin_ocupado_delante() {
    crate::turno::reiniciar();
    let p = montar("envio-ocupado");
    p.emparejar();
    // El otro, en mitad de una vuelta con otro aparato.
    assert!(protocolo::ocupar(&p.tab));
    let llegados = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
    let fichero = p.dir.join("informe.pdf");
    std::fs::write(&fichero, b"%PDF-1.4 prueba").unwrap();
    let escucha = std::net::TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let puerto = escucha.local_addr().unwrap().port();
    let llegada = std::thread::scope(|hilos| {
        hilos.spawn(|| {
            let (flujo, _) = escucha.accept().unwrap();
            let fabrica = |_: &crate::mensajes::Aparato| -> Box<dyn crate::al_lienzo::Recibe> {
                Box::new(AlEnviados(llegados.clone()))
            };
            let r = protocolo::Respondedor {
                disco: &p.tab,
                estado: &|_| {},
                ahora: &|| p.reloj.ahora(),
                mi_puerto: 0,
                al_saludar: &|_, _| {},
                suelto: Some(&fabrica),
            };
            let _ = r.atender_con(flujo, [7u8; 32], None, &crate::CAPACIDADES);
        });
        let flujo = std::net::TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        let id = p.tel.identidad().unwrap();
        let mut c = crate::al_lienzo::Conexion::abrir(
            flujo,
            "ABCDE23456",
            [3u8; 32],
            crate::mensajes::Hola {
                yo: id.yo.clone(),
                miembros: id.miembros.clone(),
                ..Default::default()
            },
        )
        .unwrap();
        // Sin el «ocupado» de delante, el primer archivo entra a la primera.
        let l = c.mandar(&fichero, "informe.pdf").unwrap();
        c.adios();
        l
    });
    assert!(llegada.solo_aqui, "quedo en «Enviados»: {llegada:?}");
    assert_eq!(llegada.chat.as_deref(), Some("Enviados"));
    let llegados = llegados.lock().unwrap();
    assert_eq!(llegados.len(), 1);
    assert!(llegados[0].enviados, "va marcado como envio a mi mismo");
    protocolo::soltar(&p.tab);
}

#[test]
fn lo_borrado_con_testigo_se_borra_alli_aunque_no_quede_nada_acordado() {
    // S10 de `BorradosQueViajanTest` (Android 0.245): una vuelta cortada, o un
    // aparato que olvido lo acordado. Antes lo borrado volvia.
    let p = montar("testigo-sin-base");
    p.emparejar();
    let m = mensaje(&p.tel, &p.reloj, nota("t1", "se borrara"));
    mensaje(&p.tel, &p.reloj, nota("t2", "se queda"));
    p.general();
    assert_eq!(senas(&p.tab, GENERAL).len(), 2);
    let uid = kotlin::unico(&m);
    crate::borrados::borrar_mensaje(&p.tel, GENERAL, &uid, p.reloj.tic()).unwrap();
    // Los dos olvidan lo acordado.
    crate::disco::olvidar_bases_en(&p.tel.sincro(), GENERAL).unwrap();
    crate::disco::olvidar_bases_en(&p.tab.sincro(), GENERAL).unwrap();
    p.general();
    assert_eq!(senas(&p.tab, GENERAL).len(), 1, "se borra alli");
    assert_eq!(senas(&p.tel, GENERAL).len(), 1, "y no vuelve aqui");
    // Alli queda en su papelera, «Borrado en Telefono».
    let t = crate::borrados::tirado(&p.tab, GENERAL, &uid).expect("en la papelera de alli");
    assert_eq!(t.de_nombre.as_deref(), Some("Teléfono"));
    // Restaurarlo alli lo devuelve a los dos: gana a la marca de aqui.
    crate::borrados::devolver(&p.tab, GENERAL, &uid, p.reloj.tic()).unwrap();
    p.general();
    assert_eq!(senas(&p.tel, GENERAL).len(), 2, "vuelve a los dos");
    assert!(
        crate::borrados::avisos(&p.tel).is_empty(),
        "devuelto a proposito: sin aviso"
    );
}

#[test]
fn lo_borrado_aqui_y_cambiado_alli_se_queda_con_su_aviso_en_los_dos() {
    // S08: A borra y B edita lo mismo. Gana lo editado y se dice.
    let p = montar("testigo-editado");
    p.emparejar();
    let m = mensaje(&p.tel, &p.reloj, nota("t1", "antes"));
    p.general();
    let uid = kotlin::unico(&m);
    crate::borrados::borrar_mensaje(&p.tel, GENERAL, &uid, p.reloj.tic()).unwrap();
    editar(&p.tab, "t1", |m| {
        kotlin::poner(m, "texto", Json::cadena("cambiado"))
    });
    p.general();
    assert_eq!(senas(&p.tel, GENERAL).len(), 1, "lo cambiado vuelve");
    assert!(
        crate::borrados::avisos(&p.tel)
            .iter()
            .any(|a| a.uid.as_deref() == Some(uid.as_str())),
        "con su aviso aqui"
    );
    assert!(
        crate::borrados::avisos(&p.tab)
            .iter()
            .any(|a| a.uid.as_deref() == Some(uid.as_str())),
        "y alli"
    );
}

/// **`comprimido1`** (dic-2026, `CompresionDeLaSincroTest` de Android):
/// sincronizaciones enteras entre aparatos nuevos, con uno de antes (sin la
/// capacidad) en cada lado y con un PinDesk sin ninguna capacidad. Todos
/// acaban con lo mismo; solo entre nuevos va comprimido por el cable.
#[test]
fn comprimido_entre_nuevos_y_tal_cual_con_los_de_antes() {
    let nuevo: &[&str] = &crate::CAPACIDADES;
    let de_antes: Vec<&str> = crate::CAPACIDADES
        .iter()
        .copied()
        .filter(|c| *c != crate::COMPRIMIDO)
        .collect();
    let casos: [(&str, &[&str], &[&str], bool); 4] = [
        ("nuevos", nuevo, nuevo, true),
        ("dirige-de-antes", &de_antes, nuevo, false),
        ("responde-de-antes", nuevo, &de_antes, false),
        ("sin-capacidades", nuevo, &[], false),
    ];
    for (etiqueta, caps_tel, caps_tab, comprime) in casos {
        let p = montar(&format!("comprimido-{etiqueta}"));
        p.emparejar();
        for i in 0..120 {
            mensaje(
                &p.tel,
                &p.reloj,
                nota(
                    &format!("m{i}"),
                    &format!(
                        "Nota {i} sobre la viga del forjado de la planta {} y su revisión",
                        i % 7
                    ),
                ),
            );
        }
        let trazos: Vec<String> = (0..200)
            .map(|i| fig(&format!("e{i}"), i * 37 % 900, "#1e1e1e", 1, i))
            .collect();
        lienzo(&p.tel, "plano1", &trazos);
        mensaje(
            &p.tel,
            &p.reloj,
            Nuevo {
                clase: "DIBUJO",
                referencia: Some("plano1"),
                ..nota("dib1", "")
            },
        );
        mensaje(&p.tab, &p.reloj, nota("t1", "De la tableta"));

        let (total, cable) = crate::disco_android::prueba::conectado_con(
            &p.tel,
            &p.tab,
            false,
            None,
            &p.reloj,
            caps_tel,
            caps_tab,
            |s| {
                let mut hecho = Hecho::default();
                let prep = s.preparar(GENERAL).unwrap();
                s.aplicar(&prep, &mut hecho).unwrap();
                let arch = s.preparar_archivos(&prep).unwrap();
                s.aplicar_archivos(&arch, &mut hecho, &mut |_| {}).unwrap();
                s.cerrar(&prep, p.reloj.ahora()).unwrap();
                (s.enviados() + s.recibidos(), s.por_el_cable())
            },
        )
        .unwrap();

        for d in [&p.tel, &p.tab] {
            let ids: BTreeSet<String> = d
                .leer_mensajes()
                .iter()
                .filter_map(|m| kotlin::cadena(m, "id").map(str::to_string))
                .collect();
            for i in 0..120 {
                assert!(ids.contains(&format!("m{i}")), "{etiqueta}: falta m{i}");
            }
            assert!(ids.contains("t1") && ids.contains("dib1"), "{etiqueta}");
        }
        assert_eq!(
            figuras(&texto_del_dibujo(&p.tab, "plano1")),
            figuras(&texto_del_dibujo(&p.tel, "plano1")),
            "{etiqueta}: el lienzo"
        );
        if comprime {
            assert!(
                cable * 2 < total,
                "{etiqueta}: por el cable {cable} de {total}"
            );
        } else {
            assert_eq!(cable, total, "{etiqueta}: tal cual");
        }
    }
}

/// **`variante1`** (Android `VariantesDePantalla`, §14.2): a quien la dijo
/// y dentro del grupo, el PC sirve la version de pantalla de una foto (con
/// su SHA y en trozos) y la conversacion sigue sana; lo de fuera del chat,
/// error; sin la capacidad, «No sé qué es».
#[test]
fn variante_de_pantalla_a_quien_la_dijo() {
    fn mitad(p: &std::path::Path) -> Option<Vec<u8>> {
        let b = std::fs::read(p).ok()?;
        Some(b[..b.len() / 2].to_vec())
    }
    crate::variantes::poner_hacer(mitad);
    let p = montar("variante");
    p.emparejar();
    adjunto(&p, "guardados/obra.jpg", 600_000, "f1", None);
    p.general();
    let mut con: Vec<&str> = crate::CAPACIDADES.to_vec();
    con.push(crate::variantes::CAPACIDAD);
    let pedir = |rel: &str| {
        let mut q = crate::mensajes::Peticion::sobre(crate::variantes::DAME, GENERAL);
        q.ruta = Some(rel.into());
        q
    };
    crate::disco_android::prueba::conectado_con(
        &p.tab,
        &p.tel,
        false,
        None,
        &p.reloj,
        &con,
        &crate::CAPACIDADES,
        |s| {
            let r = s.pedir_sin_lanzar(&pedir("guardados/obra.jpg")).unwrap();
            assert_eq!(r.error, None);
            assert_eq!(r.bytes, 300_000);
            let b = s.recibir_bytes(r.bytes as usize).unwrap();
            assert_eq!(r.resumen, Some(crate::canonico::sha256_hex(&b)));
            let r = s.pedir_sin_lanzar(&pedir("guardados/no-esta.jpg")).unwrap();
            assert!(r.error.is_some());
            assert!(s.lapidas().is_ok());
        },
    )
    .unwrap();
    // Quien no la dijo: como antes.
    conectado(&p.tab, &p.tel, false, None, &p.reloj, |s| {
        let r = s.pedir_sin_lanzar(&pedir("guardados/obra.jpg")).unwrap();
        assert!(r.error.unwrap().starts_with("No sé qué es"));
    })
    .unwrap();
    // La variante no esta en lo que la sincronizacion recorre.
    assert!(
        !p.tab.raiz().join("guardados/obra.jpg").exists()
            || std::fs::metadata(p.tab.raiz().join("guardados/obra.jpg"))
                .unwrap()
                .len()
                == 600_000
    );
}

/// **`ademanda1`** (Android `DescargaADemanda`, §6): dentro del grupo se
/// contesta `ademanda_copias` (un numero por ruta, en su orden) y
/// `ademanda_ofrezco` (`{}`), y la conversacion sigue sana; el PC dice en
/// su saludo que baja todo solo.
#[test]
fn ademanda_copias_y_ofrezco_dentro_del_grupo() {
    let p = montar("ademanda");
    p.emparejar();
    mensaje(&p.tel, &p.reloj, nota("g1", "hola"));
    p.general();
    conectado(&p.tel, &p.tab, false, None, &p.reloj, |s| {
        let mut q = crate::mensajes::Peticion::sobre(crate::ademanda::COPIAS, GENERAL);
        q.rutas = vec!["guardados/a.mp4".into(), "guardados/b.jpg".into()];
        let r = s.pedir_sin_lanzar(&q).unwrap();
        assert_eq!(r.error, None);
        assert_eq!(r.tengo, ["0", "0"]);
        let r = s
            .pedir_sin_lanzar(&crate::mensajes::Peticion::sobre(
                crate::ademanda::OFREZCO,
                GENERAL,
            ))
            .unwrap();
        assert_eq!(r.error, None);
        assert!(s.lapidas().is_ok());
    })
    .unwrap();
    // Cada uno apunto lo que el otro dijo saber (`marcas1` y lo demas).
    let tel = p.tel.identidad().unwrap().yo.id;
    let tab = p.tab.identidad().unwrap().yo.id;
    let vistas = p
        .tab
        .capacidades_vistas(&tel)
        .expect("el que responde apunta");
    assert!(
        vistas.contains(crate::puerta_del_marcador::CAPACIDAD),
        "{vistas:?}"
    );
    let vistas = p
        .tel
        .capacidades_vistas(&tab)
        .expect("el que dirige apunta");
    assert!(
        vistas.contains(crate::puerta_del_marcador::CAPACIDAD),
        "{vistas:?}"
    );
    assert_eq!(p.tel.capacidades_vistas("nadie"), None);
    // El saludo con la politica del PC, de ida y vuelta.
    let hola = crate::mensajes::Hola {
        capacidades: vec![crate::ademanda::CAPACIDAD.into()],
        descarga: Some(crate::ademanda::Politica::del_pc()),
        ..Default::default()
    };
    let t = serde_json::to_string(&hola).unwrap();
    assert!(
        t.contains(r#""descarga":{"tope":9223372036854775807"#),
        "{t}"
    );
    let de_vuelta: crate::mensajes::Hola = serde_json::from_str(&t).unwrap();
    assert_eq!(
        de_vuelta.descarga,
        Some(crate::ademanda::Politica::del_pc())
    );
}
