//! Los vectores de `QuitarAparatosTest` de Android, en Rust.
//!
//! Primero las reglas, sin red: quitar uno, quitar varios, no quitarse a si
//! mismo, lo que se borra de cada uno y los que se proponen por no usarse.
//! Despues, con aparatos de mentira que se hablan con el protocolo de verdad
//! (`disco_android::prueba`): la baja llega al otro aparato del grupo, el
//! quitado ya no sincroniza, puede volver emparejandose de nuevo, y **un
//! aparato de antes** —que no sabe de bajas— ni se rompe ni lo trae de vuelta.
//! Y el JSON, el mismo que escribe Android.

use std::collections::BTreeSet;
use std::path::PathBuf;

use super::*;
use crate::canonico::Json;
use crate::disco::{Disco, GENERAL};
use crate::disco_android::DiscoAndroid;
use crate::disco_android::prueba::{Reloj, conectado, crear_grupo, presentar, sincronizar};
use crate::mensajes::{Hola, QUITADO, QUITADO_ALLI};
use crate::protocolo::ErrorSincro;

fn aparato(id: &str, nombre: &str, letra: &str, desde: i64, tipo: Option<&str>) -> Aparato {
    Aparato {
        id: id.into(),
        nombre: nombre.into(),
        letra: Some(letra.into()),
        desde,
        tipo: tipo.map(str::to_string),
        ..Default::default()
    }
}

fn yo() -> Aparato {
    aparato("yo", "Este", "a", 10, None)
}

fn tablet() -> Aparato {
    aparato("tab", "Tablet vieja", "b", 20, Some(TIPO_TABLETA))
}

fn portatil() -> Aparato {
    aparato("port", "Portátil", "c", 30, Some(TIPO_PC))
}

fn movil() -> Aparato {
    aparato("mov", "Móvil del trabajo", "d", 40, Some(TIPO_MOVIL))
}

fn identidad(otros: &[Aparato]) -> Identidad {
    let mut miembros = vec![yo()];
    miembros.extend_from_slice(otros);
    Identidad {
        yo: yo(),
        codigo: Some("ABCDE23456".into()),
        miembros,
        bajas: Vec::new(),
    }
}

fn baja(id: &str, cuando: i64, por: Option<&str>) -> Baja {
    Baja {
        id: id.into(),
        cuando,
        por: por.map(str::to_string),
    }
}

fn ids(v: &[Aparato]) -> Vec<&str> {
    v.iter().map(|a| a.id.as_str()).collect()
}

fn ids_s(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

const DIA_MS: i64 = 24 * 60 * 60 * 1000;

// ------------------------------------------------------------- las reglas

#[test]
fn quitar_uno() {
    let (nueva, quitados) = quitar(&identidad(&[tablet(), portatil()]), &ids_s(&["tab"]), 1_000);
    assert_eq!(ids(&quitados), ["tab"]);
    assert_eq!(ids(&nueva.miembros), ["yo", "port"]);
    assert_eq!(nueva.bajas, [baja("tab", 1_000, Some("yo"))]);
}

#[test]
fn quitar_varios_de_una_vez() {
    let (nueva, quitados) = quitar(
        &identidad(&[tablet(), portatil(), movil()]),
        &ids_s(&["tab", "mov", "no-existe"]),
        1_000,
    );
    let q: BTreeSet<&str> = ids(&quitados).into_iter().collect();
    assert_eq!(q, ["mov", "tab"].into());
    assert_eq!(ids(&nueva.miembros), ["yo", "port"]);
    let b: BTreeSet<&str> = nueva.bajas.iter().map(|b| b.id.as_str()).collect();
    assert_eq!(b, ["mov", "tab"].into());
}

#[test]
fn no_se_quita_a_si_mismo() {
    let i = identidad(&[tablet()]);
    let (nueva, quitados) = quitar(&i, &ids_s(&["yo"]), 1_000);
    assert!(quitados.is_empty());
    assert_eq!(nueva, i);
    // Ni con otros a la vez: el resto se quita, el no.
    let (otra, q2) = quitar(&i, &ids_s(&["yo", "tab"]), 1_000);
    assert_eq!(ids(&q2), ["tab"]);
    assert!(otra.miembros.iter().any(|a| a.id == "yo"));
    assert!(otra.bajas.iter().all(|b| b.id != "yo"));
    // Y una baja suya que llegue de otro no lo borra de su propia lista.
    let con_baja = aplicar(&i, &[baja("yo", 5_000, None)]);
    assert!(con_baja.miembros.iter().any(|a| a.id == "yo"));
    // Ni sale en la lista de quitar.
    assert!(fichas(&i, |_| 0).iter().all(|f| f.aparato.id != "yo"));
}

#[test]
fn la_baja_no_toca_al_que_vuelve_a_emparejarse() {
    let b = baja("tab", 1_000, None);
    assert!(le_toca(
        &b,
        &Aparato {
            desde: 20,
            ..tablet()
        }
    ));
    assert!(!le_toca(
        &b,
        &Aparato {
            desde: 1_001,
            ..tablet()
        }
    ));
    // Con el reloj de aqui por detras del de quien lo quito, entra justo
    // despues de la baja.
    assert_eq!(desde_al_volver("tab", std::slice::from_ref(&b), 500), 1_001);
    assert_eq!(
        desde_al_volver("tab", std::slice::from_ref(&b), 2_000),
        2_000
    );
    // Sin baja, ahora.
    assert_eq!(desde_al_volver("otro", &[b], 500), 500);
}

#[test]
fn las_bajas_se_juntan_una_por_aparato_la_mas_nueva() {
    let j = juntar_bajas(
        &[baja("a", 5, None), baja("b", 9, None)],
        &[baja("a", 7, None), baja("c", 1, None)],
    );
    let por_id: Vec<(&str, i64)> = j.iter().map(|b| (b.id.as_str(), b.cuando)).collect();
    // De la mas vieja a la mas nueva, como Android.
    assert_eq!(por_id, [("c", 1), ("a", 7), ("b", 9)]);
    let muchas: Vec<Baja> = (1..=(TOPE_DE_BAJAS as i64 + 20))
        .map(|n| baja(&format!("x{n}"), n, None))
        .collect();
    let tope = juntar_bajas(&muchas, &[]);
    assert_eq!(tope.len(), TOPE_DE_BAJAS);
    assert!(
        tope.iter().all(|b| b.cuando > 20),
        "se quedan las mas nuevas"
    );
    // Una sin id no cuenta.
    assert!(juntar_bajas(&[baja(" ", 3, None)], &[]).is_empty());
}

#[test]
fn se_proponen_los_que_no_se_ven_en_30_dias() {
    let ahora = 100 * DIA_MS;
    let visto = |id: &str| match id {
        "tab" => ahora - 45 * DIA_MS,
        "port" => ahora - 2 * DIA_MS,
        _ => 0,
    };
    let f = fichas(&identidad(&[tablet(), portatil(), movil()]), visto);
    let sin = sin_uso(&f, ahora, DIAS_SIN_USO);
    assert_eq!(
        sin.iter()
            .map(|f| f.aparato.id.as_str())
            .collect::<Vec<_>>(),
        ["tab"]
    );
    // El que nunca se vio desde aqui sale en la lista (para marcarlo a
    // mano), pero no se propone solo.
    assert!(f.iter().any(|x| x.aparato.id == "mov" && x.nunca_visto()));
    assert_eq!(
        f.iter()
            .find(|x| x.aparato.id == "tab")
            .unwrap()
            .dias(ahora),
        45
    );
    assert_eq!(
        sin_uso(&f, ahora, 1)
            .iter()
            .map(|f| f.aparato.id.as_str())
            .collect::<Vec<_>>(),
        ["tab", "port"]
    );
    // El orden: los nunca vistos primero y luego los vistos hace mas.
    assert_eq!(
        f.iter().map(|f| f.aparato.id.as_str()).collect::<Vec<_>>(),
        ["mov", "tab", "port"]
    );
}

#[test]
fn quien_saluda_quitado_se_mira_por_la_ficha_mas_nueva() {
    let b = [baja("tab", 1_000, None)];
    // Su ficha es vieja: quitado.
    assert!(saluda_un_quitado(&tablet(), &[], &b));
    // Volvio a emparejarse (desde nuevo en la ficha guardada aqui): no.
    let nueva = Aparato {
        desde: 2_000,
        ..tablet()
    };
    assert!(!saluda_un_quitado(
        &tablet(),
        std::slice::from_ref(&nueva),
        &b
    ));
    assert!(!saluda_un_quitado(&nueva, &[], &b));
}

#[test]
fn al_juntar_los_quitados_no_vuelven_de_ningun_lado() {
    let b = [baja("tab", 1_000, Some("yo"))];
    let mios = vec![yo(), portatil()];
    let suyos = vec![tablet(), movil(), yo()];
    let j = juntar_miembros(&mios, &suyos, Some(&movil()), &b, Some("yo"));
    assert_eq!(ids(&j), ["yo", "port", "mov"]);
    // Ni hablando el mismo por si.
    let j = juntar_miembros(&mios, &suyos, Some(&tablet()), &b, Some("yo"));
    assert!(j.iter().all(|a| a.id != "tab"));
    // Pero la ficha nueva de uno que volvio entra, y la vieja se va.
    let vuelto = Aparato {
        desde: 5_000,
        ..tablet()
    };
    let j = juntar_miembros(
        &[yo(), tablet()],
        std::slice::from_ref(&vuelto),
        None,
        &b,
        Some("yo"),
    );
    assert_eq!(j.iter().find(|a| a.id == "tab"), Some(&vuelto));
}

// ------------------------------------------------------------- el JSON

#[test]
fn el_saludo_con_bajas_es_el_json_de_android_y_lo_lee_uno_de_antes() {
    let hola = Hola {
        yo: aparato("yo", "Móvil", "a", 1, Some(TIPO_MOVIL)),
        miembros: vec![tablet()],
        bajas: vec![baja("viejo", 5, Some("yo"))],
        ..Default::default()
    };
    let texto = serde_json::to_string(&hola).unwrap();
    assert_eq!(
        texto,
        r#"{"yo":{"id":"yo","nombre":"Móvil","letra":"a","desde":1,"tipo":"movil"},"miembros":[{"id":"tab","nombre":"Tablet vieja","letra":"b","desde":20,"tipo":"tableta"}],"version":4,"bajas":[{"id":"viejo","cuando":5,"por":"yo"}]}"#
    );
    // Lo que lee un PinDesk de antes: sin `bajas` ni `tipo`, ignorando lo
    // que no conoce (`serde(default)` sin `deny_unknown_fields`).
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct AparatoDeAntes {
        id: String,
        #[allow(dead_code)]
        nombre: String,
    }
    #[derive(serde::Deserialize, Default)]
    #[serde(default)]
    struct HolaDeAntes {
        yo: AparatoDeAntes,
        miembros: Vec<AparatoDeAntes>,
        version: u32,
    }
    let leido: HolaDeAntes = serde_json::from_str(&texto).unwrap();
    assert_eq!(leido.yo.id, "yo");
    assert_eq!(leido.miembros.len(), 1);
    assert_eq!(leido.miembros[0].id, "tab");
    assert_eq!(leido.version, 4);
    // Y sin bajas ni tipo, el saludo es el de siempre: ni una clave mas.
    let de_siempre = serde_json::to_string(&Hola {
        yo: aparato("yo", "Móvil", "a", 1, None),
        ..Default::default()
    })
    .unwrap();
    assert!(!de_siempre.contains("bajas") && !de_siempre.contains("tipo"));
}

#[test]
fn el_saludo_de_android_con_bajas_y_campos_nuevos_se_entiende_y_no_se_pierde_nada() {
    // Tal como lo escribe Android, con un campo que aqui no existe en la
    // ficha y otro en el saludo.
    let json = r#"{"yo":{"id":"m","nombre":"Móvil","letra":"a","desde":3,"tipo":"movil","futuro":{"x":1}},"miembros":[],"version":4,"bajas":[{"id":"viejo","cuando":5,"por":"m"},{"id":"otro","cuando":9}],"cosaNueva":true}"#;
    let h: Hola = serde_json::from_str(json).unwrap();
    assert_eq!(h.yo.tipo.as_deref(), Some(TIPO_MOVIL));
    assert_eq!(
        h.bajas,
        [baja("viejo", 5, Some("m")), baja("otro", 9, None)]
    );
    // El campo de la ficha que no se conoce viaja de vuelta tal cual.
    let de_vuelta = serde_json::to_string(&h.yo).unwrap();
    assert_eq!(
        de_vuelta,
        r#"{"id":"m","nombre":"Móvil","letra":"a","desde":3,"tipo":"movil","futuro":{"x":1}}"#
    );
    // Un saludo de un aparato de antes (sin bajas): vacio, sin romper nada.
    let viejo: Hola =
        serde_json::from_str(r#"{"yo":{"id":"a","nombre":"Tel"},"version":4}"#).unwrap();
    assert!(viejo.bajas.is_empty() && viejo.yo.tipo.is_none() && viejo.yo.resto.is_empty());
}

// ------------------------------------------------------ con lo de disco

struct Carpeta(PathBuf);

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn carpeta(etiqueta: &str) -> Carpeta {
    let d = std::env::temp_dir().join(format!(
        "pixpin-quitar-aparatos-{etiqueta}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    Carpeta(d)
}

#[test]
fn quitar_borra_lo_que_este_aparato_guardaba_de_el() {
    let c = carpeta("borra");
    let d = DiscoAndroid::nuevo(c.0.join("uno/files"), "uno");
    presentar(&d, "yo", "Este");
    crear_grupo(&d, "ABCDE23456", 10);
    let i = d.identidad().unwrap();
    d.guardar_identidad(&Identidad {
        miembros: [i.miembros.clone(), vec![tablet(), portatil()]].concat(),
        ..i
    })
    .unwrap();
    let sincro = d.sincro();
    std::fs::create_dir_all(&sincro).unwrap();
    std::fs::write(
        sincro.join("direcciones.txt"),
        "tab\t192.168.1.30\t47474\nport\t192.168.1.31\t47474\n",
    )
    .unwrap();
    d.guardar_elegidos_de(
        "tab",
        &["chat-1".to_string()].into(),
        &["chat-1".to_string()].into(),
    )
    .unwrap();
    d.apuntar_vez("tab", 1_000).unwrap();
    d.apuntar_visto("tab", 90_000).unwrap();
    d.diario()
        .poner_cursor("tab", "chat-1", Some(crate::diario::Cursor::default()));
    let base = sincro.join("base/tab");
    std::fs::create_dir_all(&base).unwrap();
    std::fs::write(base.join("chat-1.json"), "{}").unwrap();
    assert_eq!(d.visto_por_ultima_vez("tab"), 90_000);

    let quitados = d.quitar_del_grupo(&ids_s(&["tab", "yo"]), 100_000).unwrap();
    assert_eq!(ids(&quitados), ["tab"]);
    let despues = d.identidad().unwrap();
    assert!(despues.miembros.iter().all(|a| a.id != "tab"));
    assert!(
        despues.miembros.iter().any(|a| a.id == "yo") && despues.codigo.is_some(),
        "no se quito a si mismo"
    );
    assert_eq!(despues.bajas, [baja("tab", 100_000, Some("yo"))]);
    let dirs = std::fs::read_to_string(sincro.join("direcciones.txt")).unwrap();
    assert_eq!(dirs, "port\t192.168.1.31\t47474\n");
    assert_eq!(d.elegidos("tab"), None);
    assert_eq!(d.visto_por_ultima_vez("tab"), 0);
    assert!(d.diario().cursores("tab").chats.is_empty());
    assert!(!base.exists());
    // La identidad en disco, con el formato de Android.
    let texto = std::fs::read_to_string(sincro.join("identidad.json")).unwrap();
    assert!(
        texto.contains(r#""bajas":[{"id":"tab","cuando":100000,"por":"yo"}]"#),
        "{texto}"
    );
    // Quitar a quien ya no esta no hace nada.
    assert!(
        d.quitar_del_grupo(&ids_s(&["tab"]), 200_000)
            .unwrap()
            .is_empty()
    );
}

// ------------------------------------------- con aparatos de mentira

struct Mundo {
    _c: Carpeta,
    reloj: Reloj,
}

fn mundo(etiqueta: &str) -> Mundo {
    Mundo {
        _c: carpeta(etiqueta),
        reloj: Reloj::nuevo(),
    }
}

impl Mundo {
    fn aparato(&self, nombre: &str) -> DiscoAndroid {
        let d = DiscoAndroid::nuevo(self._c.0.join(format!("{nombre}/files")), nombre);
        presentar(&d, &format!("id-{nombre}"), nombre);
        d
    }

    /// El primero crea el grupo y los demas se unen a el.
    fn grupo(&self, quienes: &[&DiscoAndroid]) {
        crear_grupo(quienes[0], "ABCDE23456", self.reloj.tic());
        for a in &quienes[1..] {
            self.unir(a, quienes[0]);
        }
    }

    fn unir(&self, nuevo: &DiscoAndroid, dentro: &DiscoAndroid) {
        self.reloj.tic();
        conectado(nuevo, dentro, true, Some("ABCDE23456"), &self.reloj, |_| {}).unwrap();
    }

    /// Una vuelta de `quien` con `con_quien`: el saludo y el chat general.
    fn wifi(&self, quien: &DiscoAndroid, con_quien: &DiscoAndroid) -> Result<(), ErrorSincro> {
        self.reloj.tic();
        conectado(quien, con_quien, false, None, &self.reloj, |s| {
            let mut hecho = crate::protocolo::Hecho::default();
            let prep = s.preparar(GENERAL).unwrap();
            s.aplicar(&prep, &mut hecho).unwrap();
            let arch = s.preparar_archivos(&prep).unwrap();
            s.aplicar_archivos(&arch, &mut hecho, &mut |_| {}).unwrap();
            s.cerrar(&prep, self.reloj.ahora()).unwrap();
        })
    }

    /// Dos vueltas, una en cada sentido.
    fn se_ven(&self, a: &DiscoAndroid, b: &DiscoAndroid) {
        self.wifi(a, b).unwrap();
        self.wifi(b, a).unwrap();
    }

    fn no_sincroniza(&self, quien: &DiscoAndroid, con_quien: &DiscoAndroid) -> String {
        match self.wifi(quien, con_quien) {
            Ok(()) => panic!("sincronizo y no debia"),
            Err(e) => e.to_string(),
        }
    }
}

fn miembros(d: &DiscoAndroid) -> BTreeSet<String> {
    d.identidad()
        .unwrap()
        .miembros
        .into_iter()
        .map(|a| a.id)
        .collect()
}

fn id_de(d: &DiscoAndroid) -> String {
    d.identidad().unwrap().yo.id
}

#[test]
fn la_baja_llega_al_resto_del_grupo() {
    let m = mundo("llega");
    let movil = m.aparato("movil");
    let tablet = m.aparato("tablet");
    let viejo = m.aparato("viejo");
    m.grupo(&[&movil, &tablet, &viejo]);
    // Que todos se conozcan.
    m.se_ven(&movil, &tablet);
    m.se_ven(&tablet, &viejo);
    m.se_ven(&movil, &tablet);
    let v = id_de(&viejo);
    assert!(miembros(&movil).contains(&v) && miembros(&tablet).contains(&v));

    // El movil quita al viejo; la tableta aun no lo sabe.
    movil
        .quitar_del_grupo(std::slice::from_ref(&v), m.reloj.tic())
        .unwrap();
    assert!(!miembros(&movil).contains(&v));
    assert!(miembros(&tablet).contains(&v));

    // Al sincronizar, se lo dice: la tableta lo olvida tambien, y no se lo
    // devuelve al movil.
    m.se_ven(&movil, &tablet);
    assert!(!miembros(&tablet).contains(&v));
    assert!(!miembros(&movil).contains(&v));
    let bajas: Vec<String> = tablet
        .identidad()
        .unwrap()
        .bajas
        .into_iter()
        .map(|b| b.id)
        .collect();
    assert_eq!(bajas, std::slice::from_ref(&v));

    // El quitado ya no sincroniza con ninguno de los dos, en ningun sentido.
    assert_eq!(m.no_sincroniza(&viejo, &movil), QUITADO);
    assert_eq!(m.no_sincroniza(&viejo, &tablet), QUITADO);
    assert_eq!(m.no_sincroniza(&tablet, &viejo), QUITADO_ALLI);
    // Y su lista de miembros, que aun los trae a todos, no lo cuela de vuelta.
    m.se_ven(&movil, &tablet);
    assert!(!miembros(&movil).contains(&v) && !miembros(&tablet).contains(&v));
}

#[test]
fn el_quitado_vuelve_si_se_empareja_otra_vez() {
    let m = mundo("vuelve");
    let movil = m.aparato("movil");
    let tablet = m.aparato("tablet");
    let viejo = m.aparato("viejo");
    m.grupo(&[&movil, &tablet, &viejo]);
    m.se_ven(&movil, &tablet);
    let v = id_de(&viejo);
    movil
        .quitar_del_grupo(std::slice::from_ref(&v), m.reloj.tic())
        .unwrap();
    m.se_ven(&movil, &tablet);
    m.reloj.saltar(DIA_MS);

    // Vuelve con el codigo, por la tableta: entra como nuevo y la baja vieja
    // ya no le toca.
    m.unir(&viejo, &tablet);
    assert!(miembros(&tablet).contains(&v));
    m.se_ven(&tablet, &movil);
    assert!(miembros(&movil).contains(&v), "el movil lo acepta de nuevo");
    m.wifi(&viejo, &movil).unwrap();
    assert!(miembros(&movil).contains(&v));
}

#[test]
fn el_que_vuelve_con_el_reloj_atrasado_entra_despues_de_su_baja() {
    let m = mundo("atrasado");
    let movil = m.aparato("movil");
    let viejo = m.aparato("viejo");
    m.grupo(&[&movil, &viejo]);
    let v = id_de(&viejo);
    // Quitado «en el futuro»: el reloj de quien lo quito iba adelantado.
    let futuro = m.reloj.ahora() + 10 * DIA_MS;
    movil
        .quitar_del_grupo(std::slice::from_ref(&v), futuro)
        .unwrap();
    m.unir(&viejo, &movil);
    let ficha = movil
        .identidad()
        .unwrap()
        .miembros
        .into_iter()
        .find(|a| a.id == v)
        .expect("entro de nuevo");
    assert_eq!(ficha.desde, futuro + 1);
    m.wifi(&viejo, &movil).unwrap();
}

/// Un mensaje en el chat general, como lo guarda el chat.
fn escribe(d: &DiscoAndroid, reloj: &Reloj, id: &str, texto: &str) {
    let letra = d.identidad().unwrap().yo.letra;
    let m = Json::de_valor(&serde_json::json!({
        "id": id, "cuando": reloj.tic(), "clase": "NOTA", "texto": texto,
        "numero": 1, "letra": letra,
    }));
    d.anadir_mensaje(&m).unwrap();
}

fn tiene(d: &DiscoAndroid, id: &str) -> bool {
    d.leer_mensajes()
        .iter()
        .any(|m| crate::kotlin::cadena(m, "id") == Some(id))
}

/// **Un PC o un PinDesk de antes** no sabe de bajas: no las guarda, no las
/// manda y sigue teniendo al quitado en su lista. Se finge asi: tras cada
/// vuelta, sus bajas fuera y el quitado otra vez en su lista.
#[test]
fn un_aparato_de_antes_no_se_rompe_ni_lo_trae_de_vuelta() {
    let m = mundo("de-antes");
    let movil = m.aparato("movil");
    let pc = m.aparato("pc");
    let viejo = m.aparato("viejo");
    m.grupo(&[&movil, &pc, &viejo]);
    m.se_ven(&movil, &pc);
    m.se_ven(&pc, &viejo);
    m.se_ven(&movil, &pc);
    let v = id_de(&viejo);
    let ficha_del_viejo = pc
        .identidad()
        .unwrap()
        .miembros
        .into_iter()
        .find(|a| a.id == v)
        .unwrap();
    let como_de_antes = || {
        let i = pc.identidad().unwrap();
        let mut miembros: Vec<Aparato> = i.miembros.into_iter().filter(|a| a.id != v).collect();
        miembros.push(ficha_del_viejo.clone());
        pc.guardar_identidad(&Identidad {
            miembros,
            bajas: Vec::new(),
            ..i
        })
        .unwrap();
    };

    movil
        .quitar_del_grupo(std::slice::from_ref(&v), m.reloj.tic())
        .unwrap();
    escribe(&pc, &m.reloj, "nota-del-pc", "Lo escrito en el PC");
    for _ in 0..2 {
        // Las dos direcciones siguen sincronizando lo de siempre.
        m.wifi(&movil, &pc).unwrap();
        como_de_antes();
        m.wifi(&pc, &movil).unwrap();
        como_de_antes();
    }
    assert!(tiene(&movil, "nota-del-pc"), "lo del PC llego al movil");
    assert!(
        !miembros(&movil).contains(&v),
        "el movil no lo vuelve a poner en su lista"
    );
    assert!(movil.identidad().unwrap().bajas.iter().any(|b| b.id == v));
    // Y con el `sincronizar` de siempre (sin vuelta entera) tampoco.
    sincronizar(&movil, &pc, &[GENERAL], &m.reloj, &|| {});
    assert!(!miembros(&movil).contains(&v));
}

// ---------------------------------------------------------- duplicados

fn ficha(a: Aparato, visto: i64) -> Ficha {
    Ficha { aparato: a, visto }
}

#[test]
fn los_duplicados_son_mismo_nombre_y_tipo_y_se_queda_el_visto_mas_reciente() {
    let viejo = aparato("mov-1", "HUAWEI P40", "d", 40, Some(TIPO_MOVIL));
    let medio = aparato("mov-2", "Huawei P40 ", "d", 50, Some(TIPO_MOVIL));
    let nuevo = aparato("mov-3", "HUAWEI P40", "d", 60, Some(TIPO_MOVIL));
    // Misma letra y nombre, pero otro tipo: no es el mismo.
    let tableta = aparato("tab-1", "HUAWEI P40", "e", 10, Some(TIPO_TABLETA));
    let fichas = vec![
        ficha(viejo, 1_000),
        ficha(nuevo, 9_000),
        ficha(medio, 5_000),
        ficha(tableta, 2_000),
        ficha(portatil(), 3_000),
    ];
    assert_eq!(duplicados(&fichas, Some(&yo())), ["mov-1", "mov-2"]);
    // Sin duplicados, nada.
    assert!(duplicados(&[ficha(portatil(), 1), ficha(movil(), 2)], None).is_empty());
}

#[test]
fn a_la_par_gana_el_que_entro_despues_y_el_nunca_visto_pierde() {
    let a = aparato("a", "Tablet", "b", 20, Some(TIPO_TABLETA));
    let b = aparato("b", "Tablet", "b", 70, Some(TIPO_TABLETA));
    assert_eq!(
        duplicados(&[ficha(a.clone(), 0), ficha(b.clone(), 0)], None),
        ["a"]
    );
    assert_eq!(
        duplicados(&[ficha(a.clone(), 5), ficha(b.clone(), 0)], None),
        ["b"]
    );
    assert_eq!(duplicados(&[ficha(a, 5), ficha(b, 5)], None), ["a"]);
}

#[test]
fn la_ficha_vieja_de_este_aparato_es_duplicado_y_este_se_queda() {
    let yo = aparato("yo", "PC de Max", "a", 100, Some(TIPO_PC));
    // La de antes de reinstalar, vista hace poco por otro camino: aun asi,
    // la que se queda es este aparato.
    let antes = aparato("yo-viejo", "pc de max", "a", 10, Some(TIPO_PC));
    let fichas = vec![ficha(antes, 9_999), ficha(portatil(), 1)];
    assert_eq!(duplicados(&fichas, Some(&yo)), ["yo-viejo"]);
    // Quitarlos usa las bajas de siempre: el viejo sale y queda su baja.
    let i = Identidad {
        yo: yo.clone(),
        codigo: Some("ABCDE23456".into()),
        miembros: vec![yo, fichas[0].aparato.clone(), portatil()],
        bajas: Vec::new(),
    };
    let (nueva, quitados) = quitar(&i, &duplicados(&fichas, Some(&i.yo)), 500);
    assert_eq!(quitados.len(), 1);
    assert!(!nueva.miembros.iter().any(|a| a.id == "yo-viejo"));
    assert_eq!(nueva.bajas.len(), 1);
    assert_eq!(nueva.bajas[0].id, "yo-viejo");
}

#[test]
fn sin_nombre_no_hay_duplicado() {
    let a = aparato("a", " ", "b", 20, None);
    let b = aparato("b", "", "b", 70, None);
    assert!(duplicados(&[ficha(a, 1), ficha(b, 2)], None).is_empty());
}
