//! Nada que enlace una fila viva se destruye, con el `Disco` del movil de
//! las pruebas y dos aparatos hablando el protocolo de verdad
//! (`NadaEnlazadoSeDestruyeTest.kt`, `ArchivosEnlazadosEnLaSincroTest.kt`).
//! Datos inventados.

use std::path::Path;
use std::sync::atomic::Ordering;

use super::*;
use crate::borrados::{SIN_RENOMBRAR, Sabido, Tirado};
use crate::disco::Marca;
use crate::disco_android::DiscoAndroid;
use crate::disco_android::prueba::{Reloj, crear_grupo, presentar, sincronizar};
use crate::protocolo::Hecho;
use serde_json::json;

const PDF: &str = "guardados/1765000000001_Contrato.pdf";
const TINTA: &str = "pins/draw/anot-CONTRATO01.marcas";
const NORTE: &str = "p-norte";
const COL: &str = "colBASE000001";
const DATOS: &str = r#"{"b":18,"c":"p-norte","cn":"Obra Norte","m":"CONTRATO01","n":"Contrato.pdf","r":"guardados/1765000000001_Contrato.pdf","t":"pdf","w":1000}"#;

struct Aparato {
    d: DiscoAndroid,
}

impl std::ops::Deref for Aparato {
    type Target = DiscoAndroid;
    fn deref(&self) -> &DiscoAndroid {
        &self.d
    }
}

impl Drop for Aparato {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(self.d.raiz());
    }
}

fn aparato(nombre: &str) -> Aparato {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let dir = std::env::temp_dir().join(format!(
        "pindesk-enlazados-{nombre}-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let d = DiscoAndroid::nuevo(dir, nombre);
    presentar(&d, &format!("id-{nombre}"), nombre);
    Aparato { d }
}

fn fila(refs: &[&str]) -> String {
    format!(
        "{}\n{{\"id\":\"arch\",\"k\":\"x\",\"v\":[{}]}}",
        r#"{"base":"BASE000001","doc":"fila","formato":1,"k":"cab"}"#,
        refs.join(",")
    )
}

impl Aparato {
    fn proyecto(&self, id: &str, nombre: &str) {
        self.d
            .guardar_proyecto(&Json::de_valor(
                &json!({"id": id, "nombre": nombre, "creado": 1, "tocado": 1}),
            ))
            .unwrap();
    }

    fn pon(&self, chat: &str, mut v: serde_json::Value) {
        v["proyecto"] = json!(chat);
        let m = kotlin::normalizar_mensaje(&Json::de_valor(&v)).unwrap();
        self.d
            .aplicar_mensajes(chat, &[m.a_texto()], &[], hoy())
            .unwrap();
    }

    /// El contrato en «Obra Norte», con algo anotado encima.
    fn contrato(&self) {
        self.proyecto(NORTE, "Obra Norte");
        self.escribe(PDF, "contrato inventado");
        self.escribe(TINTA, "3 firma");
        self.pon(
            NORTE,
            json!({"id": "m-pdf", "uid": "CONTRATO01", "cuando": 1000, "clase": "ARCHIVO",
                "nombre": "Contrato.pdf", "bytes": 18, "ruta": format!("{PORTATIL}{PDF}")}),
        );
    }

    /// «Clientes», con una fila que enlaza el contrato.
    fn clientes(&self) {
        self.proyecto(COL, "Clientes");
        self.pon(
            COL,
            json!({"id": "base", "uid": "BASE000001", "cuando": 1, "clase": "MINIAPP", "miniapp": "basedatos",
                "texto": r#"{"doc":"basedatos","formato":1,"k":"cab","nombre":"Clientes"}"#}),
        );
        self.enlaza(&[DATOS]);
    }

    fn enlaza(&self, refs: &[&str]) {
        self.pon(
            COL,
            json!({"id": "fila-FILA000001", "uid": "FILA000001", "cuando": 2, "clase": "MINIAPP",
                "miniapp": "fila", "texto": fila(refs)}),
        );
    }

    fn escribe(&self, rel: &str, t: &str) {
        let f = self.d.raiz().join(rel);
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, t).unwrap();
        self.d.diario().archivo(rel);
    }

    fn existe(&self, rel: &str) -> bool {
        self.d.raiz().join(rel).is_file()
    }

    fn sigue(&self) -> bool {
        self.existe(PDF) && self.existe(TINTA)
    }

    /// Como borra el chat: con su marca y a la papelera.
    fn borra(&self, chat: &str, uid: &str, ahora: i64) {
        borrados::borrar_mensaje(&self.d, chat, uid, ahora).unwrap();
    }

    fn borra_chat(&self, chat: &str) {
        self.d.borrar_chat(chat, "prueba", 9_000, "").unwrap();
    }

    fn tirados(&self) -> Vec<Tirado> {
        borrados::papelera(&self.d)
    }

    fn texto_de_la_fila(&self) -> String {
        let l = self.d.mensajes_por_clave(COL).unwrap();
        let (_, m) = l.iter().find(|(k, _)| k == "FILA000001").unwrap();
        kotlin::cadena(m, "texto").unwrap().to_string()
    }
}

fn grupo(a: &Aparato, otros: &[&Aparato]) {
    crear_grupo(&a.d, "ABCD-EFGH", 1);
    for o in otros {
        crear_grupo(&o.d, "ABCD-EFGH", 1);
        let mut i = a.identidad().unwrap();
        i.miembros.push(o.identidad().unwrap().yo);
        a.guardar_identidad(&i).unwrap();
    }
    let todos = a.identidad().unwrap().miembros;
    for o in otros {
        let mut i = o.identidad().unwrap();
        i.miembros = todos.clone();
        o.guardar_identidad(&i).unwrap();
    }
}

/// La vuelta caduca la papelera con la hora de verdad: lo que se cuenta entre
/// vueltas, tambien.
fn hoy() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

fn se_ven(a: &Aparato, b: &Aparato, chats: &[&str]) -> Hecho {
    let r = Reloj::nuevo();
    r.saltar(hoy());
    sincronizar(&a.d, &b.d, chats, &r, &|| {}).0
}

const TODO: [&str; 3] = [NORTE, COL, GENERAL];

fn quieta(h: &Hecho) -> bool {
    h.traidos + h.enviados + h.fusionados + h.archivos == 0
}

#[test]
fn si_no_se_puede_leer_que_esta_enlazado_no_se_tira_nada() {
    let a = aparato("a");
    a.contrato();
    a.borra(NORTE, "CONTRATO01", 6_000);
    assert!(!a.existe(PDF));
    a.ciega.store(true, Ordering::SeqCst);
    assert_eq!(borrados::caducar(&a.d, i64::MAX), 0);
    assert_eq!(a.tirados()[0].archivos.len(), 2);
    let d = borrados::vaciar_papelera(&a.d).unwrap();
    assert_eq!(
        (d.fuera.len(), d.en_uso.len(), d.sin_poder.len()),
        (0, 0, 1)
    );
    assert!(a.marcas().iter().all(|m| !m.fin));
    // Y al borrar, su archivo se queda donde estaba.
    a.contrato();
    assert!(a.sigue());
    a.borra(NORTE, "CONTRATO01", 7_000);
    assert!(a.sigue());
    a.ciega.store(false, Ordering::SeqCst);
    let m = a.tirados()[0].mensaje().unwrap();
    assert!(protegidas(&a.d, NORTE, &[&m]).is_empty(), "nadie lo enlaza");
}

#[test]
fn una_linea_que_no_se_lee_cuenta_como_que_enlaza_lo_que_nombra() {
    let u = |s: &str| HashSet::from([s.to_string()]);
    let r = "guardados/1_a \"b\".pdf";
    let linea = serde_json::to_string(&json!({"texto": fila(&[&format!(
        r#"{{"m":"U1","n":"x","r":{}}}"#, serde_json::to_string(r).unwrap())])}))
    .unwrap();
    let f = FilaDeMesa {
        chat: COL.into(),
        uid: String::new(),
        texto: linea[..linea.len() - 4].into(),
        ilegible: true,
    };
    assert_eq!(
        cita(&f, &u("U1"), &u(r)),
        (vec!["U1".to_string()], vec![r.to_string()])
    );
    assert_eq!(cita(&f, &u("U2"), &u("guardados/z")), Default::default());
}

#[test]
fn al_quitar_el_ultimo_enlace_va_a_la_papelera_y_sus_dias_empiezan_ahi() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.borra(NORTE, "CONTRATO01", 6_000);
    assert!(a.sigue(), "borrar el mensaje no se lleva lo enlazado");
    let quitar = |ahora| {
        let m = kotlin::normalizar_mensaje(&Json::de_valor(
            &json!({"id": "fila-FILA000001", "uid": "FILA000001", "cuando": 2, "clase": "MINIAPP",
                "miniapp": "fila", "texto": fila(&[]), "proyecto": COL}),
        ))
        .unwrap();
        a.aplicar_mensajes(COL, &[m.a_texto()], &[], ahora).unwrap();
    };
    let luego = 6_000 + 25 * borrados::DIA;
    quitar(luego);
    let t = &a.tirados()[0];
    assert_eq!((t.uid.as_str(), &t.suelto), ("CONTRATO01", &None));
    assert_eq!(t.archivos.keys().collect::<Vec<_>>(), [PDF, TINTA]);
    assert_eq!(borrados::caducar(&a.d, luego + 29 * borrados::DIA), 0);
    a.enlaza(&[DATOS]);
    assert!(a.sigue(), "deshacer lo devuelve en el acto");
    borrados::vaciar_papelera(&a.d).unwrap();
    assert_eq!(borrados::caducar(&a.d, i64::MAX), 1, "la entrada si se va");
    assert!(a.sigue());
}

#[test]
fn con_el_mensaje_vivo_u_otro_que_lo_nombra_quitar_el_enlace_no_mueve_nada() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.enlaza(&[]);
    assert!(a.sigue() && a.tirados().is_empty());
    a.enlaza(&[DATOS]);
    a.pon(
        GENERAL,
        json!({"id": "copia", "uid": "OTRO000001", "cuando": 9, "clase": "ARCHIVO",
            "ruta": format!("{PORTATIL}{PDF}")}),
    );
    a.borra(NORTE, "CONTRATO01", 6_000);
    a.enlaza(&[]);
    assert!(a.existe(PDF));
}

#[test]
fn borrar_en_otro_aparato_no_se_lleva_el_archivo_y_llega_a_uno_nuevo() {
    let (a, b, c) = (aparato("a"), aparato("b"), aparato("c"));
    grupo(&a, &[&b, &c]);
    a.contrato();
    a.clientes();
    se_ven(&a, &b, &TODO);
    assert!(b.sigue());
    assert_eq!(b.texto_de_la_fila(), a.texto_de_la_fila());
    assert!(quieta(&se_ven(&a, &b, &TODO)));
    a.borra(NORTE, "CONTRATO01", hoy());
    se_ven(&a, &b, &TODO);
    assert!(b.mensajes(NORTE).unwrap().is_empty());
    for x in [&a, &b] {
        assert!(x.sigue());
        borrados::caducar(&x.d, hoy() + 40 * borrados::DIA);
        assert!(x.sigue());
    }
    se_ven(&a, &c, &TODO);
    assert!(
        c.sigue(),
        "aunque el mensaje ya no exista en ninguno, con lo anotado"
    );
    // Lo que ninguna fila enlaza si se va con su mensaje.
    a.escribe("guardados/17_Suelto.pdf", "x");
    a.pon(
        NORTE,
        json!({"id": "s", "uid": "SUELTO0001", "cuando": 9, "clase": "ARCHIVO",
            "ruta": format!("{PORTATIL}guardados/17_Suelto.pdf")}),
    );
    a.borra(NORTE, "SUELTO0001", hoy());
    assert!(!a.existe("guardados/17_Suelto.pdf"));
}

#[test]
fn si_el_chat_de_origen_no_ha_viajado_el_archivo_llega_con_la_base() {
    let (a, b) = (aparato("a"), aparato("b"));
    grupo(&a, &[&b]);
    a.contrato();
    a.clientes();
    se_ven(&b, &a, &[COL]);
    assert!(b.mensajes(NORTE).unwrap().is_empty());
    assert!(b.sigue());
    // Cuando llega el chat de origen no se trae otra vez.
    assert_eq!(se_ven(&a, &b, &[NORTE]).archivos, 0);
}

#[test]
fn borrado_para_siempre_y_luego_suelto_no_se_destruye_en_la_vuelta_siguiente() {
    let (a, b) = (aparato("a"), aparato("b"));
    grupo(&a, &[&b]);
    a.contrato();
    a.clientes();
    se_ven(&a, &b, &TODO);
    let fin = [Marca {
        chat: NORTE.into(),
        cuando: hoy(),
        uid: Some("CONTRATO01".into()),
        fin: true,
        ..Default::default()
    }];
    borrados::aplicar_sabiendo(
        &a.d,
        NORTE,
        &[],
        &["CONTRATO01".into()],
        hoy(),
        &Sabido {
            marcas: &fin,
            quien: None,
        },
    )
    .unwrap();
    assert!(a.sigue(), "con fin tampoco");
    se_ven(&a, &b, &TODO);
    assert!(a.sigue() && b.sigue());
    a.enlaza(&[]);
    assert_eq!(a.tirados().len(), 1);
    for n in 0..3 {
        se_ven(&a, &b, &TODO);
        a.pon(
            NORTE,
            json!({"id": format!("n{n}"), "cuando": 10 + n, "clase": "NOTA", "texto": "hola"}),
        );
        se_ven(&b, &a, &TODO);
    }
    for x in [&a, &b] {
        assert!(
            x.tirados()
                .iter()
                .any(|t| t.archivos.contains_key(PDF) && t.archivos.contains_key(TINTA)),
            "{:?}",
            x.tirados()
        );
    }
}

#[test]
fn borrar_la_base_con_el_ultimo_enlace_deja_el_archivo_restaurable() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.borra_chat(NORTE);
    assert!(a.sigue());
    a.borra_chat(COL);
    let t = a
        .tirados()
        .into_iter()
        .find(|t| t.suelto.is_some())
        .unwrap();
    assert_eq!(
        (t.suelto.as_deref(), t.chat.as_str()),
        (Some("CONTRATO01"), GENERAL)
    );
    assert!(!a.existe(PDF));
    assert!(borrados::devolver(&a.d, &t.chat, &t.uid, 9_999).unwrap());
    assert!(a.existe(PDF));
    assert!(a.existe(&TINTA.replace("CONTRATO01", &t.uid)));
    assert_eq!(a.mensajes(GENERAL).unwrap().len(), 1);
}

#[test]
fn un_suelto_restaurado_borrado_y_soltado_otra_vez_se_junta_con_su_entrada() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.borra_chat(NORTE);
    a.enlaza(&[]);
    let t = a
        .tirados()
        .into_iter()
        .find(|t| t.archivos.contains_key(PDF))
        .unwrap();
    assert_eq!(t.chat, COL, "el chat de origen ya no esta");
    borrados::devolver(&a.d, &t.chat, &t.uid, 9_999).unwrap();
    a.borra(&t.chat, &t.uid, 10_000);
    a.enlaza(&[DATOS]);
    assert!(a.existe(PDF));
    a.enlaza(&[]);
    let otra = a
        .tirados()
        .into_iter()
        .find(|t| t.archivos.contains_key(PDF))
        .unwrap();
    assert_eq!(
        (otra.uid, otra.suelto.as_deref(), otra.archivos.len()),
        (t.uid, Some("CONTRATO01"), 2)
    );
}

#[test]
fn borrar_para_siempre_lo_que_usa_una_base_lo_dice_y_la_entrada_se_queda() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.borra(NORTE, "CONTRATO01", 6_000);
    a.pon(
        GENERAL,
        json!({"id": "n", "uid": "NOTA000001", "cuando": 9, "clase": "NOTA", "texto": "nota"}),
    );
    a.borra(GENERAL, "NOTA000001", 6_100);
    let d = borrados::vaciar_papelera(&a.d).unwrap();
    let uids = |l: &[Tirado]| l.iter().map(|t| t.uid.clone()).collect::<Vec<_>>();
    assert_eq!(uids(&d.fuera), ["NOTA000001"]);
    assert_eq!(uids(&d.en_uso), ["CONTRATO01"]);
    assert!(d.sin_poder.is_empty());
    assert_eq!(borrados::bases_que_usan(&a.d, &d.en_uso[0]), ["Clientes"]);
    assert_eq!(uids(&a.tirados()), ["CONTRATO01"]);
    assert!(a.sigue());
    let fin = |a: &Aparato| {
        a.marcas()
            .iter()
            .any(|m| m.uid.as_deref() == Some("CONTRATO01") && m.fin)
    };
    assert!(!fin(&a), "a los demas no se les manda borrarla");
    let d = borrados::borrar_para_siempre(&a.d, NORTE, "CONTRATO01").unwrap();
    assert_eq!(uids(&d.en_uso), ["CONTRATO01"]);
    assert!(!fin(&a));
    a.enlaza(&[]);
    let d = borrados::borrar_para_siempre(&a.d, NORTE, "CONTRATO01").unwrap();
    assert_eq!(uids(&d.fuera), ["CONTRATO01"]);
    assert!(!a.existe(PDF) && a.tirados().is_empty() && fin(&a));
}

#[test]
fn un_rescate_que_falla_se_reintenta_y_uno_que_no_se_hizo_al_arrancar() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.enlaza(&[]);
    a.borra(NORTE, "CONTRATO01", 6_000);
    let g = a.raiz().join("guardados");
    std::fs::remove_dir_all(&g).unwrap();
    std::fs::write(&g, "estorbo").unwrap();
    a.enlaza(&[DATOS]);
    std::fs::remove_file(&g).unwrap();
    assert!(!a.existe(PDF));
    borrados::caducar(&a.d, 6_001);
    assert!(a.sigue(), "la vuelta siguiente");
    // Un cierre entre la escritura y el rescate: nadie apunto nada.
    let m = a.tirados()[0].mensaje().unwrap();
    borrados::meter(&a.d, NORTE, &m, 1, None, None, &HashSet::new(), 1, None).unwrap();
    assert!(!a.existe(PDF));
    assert!(borrados::repasar(&a.d));
    assert!(a.sigue(), "al arrancar");
}

#[test]
fn una_copia_a_medias_no_se_da_por_buena_ni_destruye_el_original() {
    fn un_byte(de: &Path, a: &Path) -> io::Result<()> {
        std::fs::write(a, &std::fs::read(de)?[..1])
    }
    fn un_byte_y_falla(de: &Path, a: &Path) -> io::Result<()> {
        un_byte(de, a)?;
        Err(io::Error::other("sin sitio"))
    }
    fn ceros(de: &Path, a: &Path) -> io::Result<()> {
        std::fs::write(a, vec![0; std::fs::read(de)?.len()])
    }
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.enlaza(&[]);
    a.borra(NORTE, "CONTRATO01", 6_000);
    for corta in [un_byte as borrados::CopiaDePrueba, un_byte_y_falla, ceros] {
        SIN_RENOMBRAR.set(Some(Some(corta)));
        a.enlaza(&[DATOS]);
        assert_eq!(borrados::tirar_varios(&a.d, &a.tirados()), 0);
        assert!(!a.existe(PDF));
        assert!(borrados::sacar(&a.d, &a.tirados()[0]).is_empty());
        assert_eq!(a.tirados()[0].archivos.len(), 2, "el original sigue");
        let l = std::fs::read_dir(a.raiz().join("guardados")).unwrap();
        assert_eq!(l.count(), 0, "sin temporales");
        a.enlaza(&[]);
    }
    SIN_RENOMBRAR.set(Some(None));
    a.enlaza(&[DATOS]);
    SIN_RENOMBRAR.set(None);
    assert!(a.sigue(), "copiando bien, vuelve entero");
    assert_eq!(
        std::fs::read_to_string(a.raiz().join(PDF)).unwrap(),
        "contrato inventado"
    );
}

#[test]
fn la_0287_recibe_de_vuelta_los_datos_y_la_sincronizacion_se_queda_quieta() {
    let (a, c) = (aparato("a"), aparato("c"));
    grupo(&a, &[&c]);
    a.contrato();
    a.clientes();
    se_ven(&a, &c, &TODO);
    // La 0.287.0 reescribe la fila a secas, sin pasar por lo de ahora.
    let l: Vec<Json> = c
        .leer_mensajes()
        .into_iter()
        .map(|mut m| {
            if kotlin::unico(&m) == "FILA000001" {
                kotlin::poner(
                    &mut m,
                    "texto",
                    Json::cadena(fila(&[r#"{"m":"CONTRATO01"}"#])),
                );
            }
            m
        })
        .collect();
    c.escribir_mensajes(&l).unwrap();
    se_ven(&a, &c, &TODO);
    assert!(a.texto_de_la_fila().contains(DATOS));
    se_ven(&a, &c, &TODO);
    assert_eq!(a.texto_de_la_fila(), c.texto_de_la_fila());
    assert!(quieta(&se_ven(&a, &c, &TODO)));
    assert!(quieta(&se_ven(&c, &a, &TODO)));
}

#[test]
fn si_un_mensaje_enlazado_cambia_de_archivo_las_filas_apuntan_al_nuevo() {
    let a = aparato("a");
    a.contrato();
    a.clientes();
    a.escribe("guardados/1765000000002_Contrato.pdf", "otro");
    a.pon(
        NORTE,
        json!({"id": "m-pdf", "uid": "CONTRATO01", "cuando": 1000, "clase": "ARCHIVO",
            "nombre": "Contrato v2.pdf", "bytes": 4,
            "ruta": format!("{PORTATIL}guardados/1765000000002_Contrato.pdf")}),
    );
    let t = a.texto_de_la_fila();
    assert_eq!(
        registros::rutas_de(Some(&t)),
        ["guardados/1765000000002_Contrato.pdf"]
    );
    assert!(t.contains(r#""n":"Contrato v2.pdf""#) && t.contains(r#""b":4"#));
    assert!(t.contains(r#""cn":"Obra Norte""#) && !t.contains("\"h\""));
}

/// Una base con miles de filas que llega entera: lo de aqui se mira una vez,
/// no una por cada fila que llega.
#[test]
fn conservar_los_datos_de_muchas_filas_no_es_cuadratico() {
    let a = aparato("a");
    let filas = |refs: &str, n: usize| -> Vec<Json> {
        (0..n)
            .map(|i| {
                Json::de_valor(&json!({"id": format!("f{i}"), "uid": format!("FILA{i:06}"),
                    "cuando": i, "clase": "MINIAPP", "texto": fila(&[refs])}))
            })
            .collect()
    };
    let tarda = |n: usize| {
        let (aqui, mut llegan) = (filas(DATOS, n), filas(DATOS, n));
        llegan.reverse();
        let t = std::time::Instant::now();
        sin_perder_datos(&a.d, &aqui, &mut llegan);
        t.elapsed().as_secs_f64()
    };
    let _ = tarda(200);
    let (pocas, muchas) = (tarda(500), tarda(8000));
    // 16 veces mas filas: 16 veces mas tiempo, no 256.
    assert!(muchas < pocas * 80.0, "{pocas} s y {muchas} s");
    // Y con dos iguales aqui manda la primera, como siempre.
    let mut dos = filas(DATOS, 1);
    dos.extend(filas(r#"{"m":"CONTRATO01"}"#, 1));
    let mut llega = filas(r#"{"m":"CONTRATO01"}"#, 1);
    sin_perder_datos(&a.d, &dos, &mut llega);
    assert!(kotlin::cadena(&llega[0], "texto").unwrap().contains(DATOS));
}
