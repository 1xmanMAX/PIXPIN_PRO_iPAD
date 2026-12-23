//! **Nada que enlace una fila viva se destruye, en el PC**: cada chat con su
//! carpeta, las escrituras por el almacen y un movil de mentira con el que se
//! sincroniza de verdad (`NadaEnlazadoSeDestruyeTest.kt`,
//! `ArchivosEnlazadosEnLaSincroTest.kt`). Datos inventados.

use std::path::PathBuf;

use pindesk_almacen::contrato::{Espera, transaccion};
use pindesk_almacen::jsonl::AlmacenJsonl;
use pindesk_proyecto::almacen;
use pindesk_proyecto::cuaderno::{self, Mensaje};
use pindesk_proyecto::vista::{self, DiscoPc};
use pindesk_sincro::borrados;
use pindesk_sincro::canonico::Json;
use pindesk_sincro::disco::{Disco, GENERAL, PORTATIL};
use pindesk_sincro::disco_android::DiscoAndroid;
use pindesk_sincro::disco_android::prueba::{
    Reloj, conectado, crear_grupo, presentar, sincronizar,
};
use pindesk_sincro::kotlin;
use pindesk_sincro::protocolo::Hecho;
use serde_json::json;

const PDF: &str = "guardados/1765000000001_Contrato.pdf";
const TINTA: &str = "pins/draw/anot-CONTRATO01.marcas";
const LIENZO: &str = "pins/draw/anot-CONTRATO01.excalidraw.gz";
const NORTE: &str = "p-norte";
const COL: &str = "colBASE000001";
const TODO: [&str; 3] = [NORTE, COL, GENERAL];

fn hoy() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

struct Pc {
    raiz: PathBuf,
}

impl Drop for Pc {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.raiz);
    }
}

fn pc() -> Pc {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let raiz = std::env::temp_dir().join(format!(
        "pindesk-enlazados-pc-{}-{}",
        std::process::id(),
        N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&raiz);
    let p = Pc { raiz };
    presentar(&p.d(), "id-pc", "Portatil");
    almacen::asegurar_guardados(&p.raiz, 1, "PC01").unwrap();
    p
}

fn proyecto(d: &dyn Disco, id: &str, nombre: &str) {
    d.guardar_proyecto(&Json::de_valor(
        &json!({"id": id, "nombre": nombre, "creado": 1, "tocado": 1}),
    ))
    .unwrap();
}

fn mensaje(chat: &str, mut v: serde_json::Value) -> String {
    if chat != GENERAL {
        v["proyecto"] = json!(chat);
    }
    kotlin::normalizar_mensaje(&Json::de_valor(&v))
        .unwrap()
        .a_texto()
}

fn escribe(d: &dyn Disco, chat: &str, rel: &str, t: &str) {
    let f = d.ruta(chat, rel);
    std::fs::create_dir_all(f.parent().unwrap()).unwrap();
    std::fs::write(f, t).unwrap();
}

fn datos(rel: &str) -> String {
    format!(
        r#"{{"c":"p-norte","cn":"Obra Norte","m":"CONTRATO01","n":"Contrato.pdf","r":"{rel}","t":"pdf","w":1000}}"#
    )
}

fn fila(refs: &str) -> serde_json::Value {
    json!({"id": "fila-FILA000001", "uid": "FILA000001", "cuando": 2, "clase": "MINIAPP", "miniapp": "fila",
        "texto": format!("{}\n{{\"id\":\"arch\",\"k\":\"x\",\"v\":[{refs}]}}",
            r#"{"base":"BASE000001","doc":"fila","formato":1,"k":"cab"}"#)})
}

/// «Obra Norte» con el contrato y lo anotado encima, y «Clientes» con una
/// fila que lo enlaza.
fn montar(d: &dyn Disco) {
    proyecto(d, NORTE, "Obra Norte");
    for (r, t) in [(PDF, "contrato inventado"), (TINTA, "3 firma")] {
        escribe(d, NORTE, r, t);
    }
    let m = mensaje(
        NORTE,
        json!({"id": "m-pdf", "uid": "CONTRATO01", "cuando": 1000, "clase": "ARCHIVO", "nombre": "Contrato.pdf",
            "bytes": 18, "ruta": format!("{PORTATIL}{PDF}")}),
    );
    d.aplicar_mensajes(NORTE, &[m], &[], hoy()).unwrap();
    proyecto(d, COL, "Clientes");
    let base = mensaje(
        COL,
        json!({"id": "base", "uid": "BASE000001", "cuando": 1, "clase": "MINIAPP", "miniapp": "basedatos",
            "texto": r#"{"doc":"basedatos","formato":1,"k":"cab","nombre":"Clientes"}"#}),
    );
    let f = mensaje(COL, fila(&datos(PDF)));
    d.aplicar_mensajes(COL, &[base, f], &[], hoy()).unwrap();
}

impl Pc {
    fn d(&self) -> DiscoPc {
        DiscoPc::nuevo(&self.raiz)
    }

    fn ficha(&self, chat: &str) -> String {
        self.d().ficha_de(chat).unwrap().id
    }

    fn carpeta(&self, chat: &str) -> PathBuf {
        almacen::carpeta(&self.raiz, &self.ficha(chat))
    }

    /// La fila, con otros enlaces, escrita como la Mesa.
    fn enlaza(&self, refs: &str) {
        let a = AlmacenJsonl::new(
            &self.raiz,
            pindesk_almacen::resumen::resumidor_de(&self.raiz),
        );
        let m: Mensaje = serde_json::from_str(&mensaje(COL, fila(refs))).unwrap();
        transaccion(&a, &self.ficha(COL), Espera::Agrupada, |t| {
            t.poner(m.clone());
            Ok(())
        })
        .unwrap();
    }

    /// Como borra el chat: fuera del cuaderno, su marca y su adjunto.
    fn borra(&self, chat: &str, id: &str) {
        let f = self.ficha(chat);
        let quitados = cuaderno::quitar(&self.carpeta(chat), &[id.to_string()].into()).unwrap();
        assert_eq!(quitados.len(), 1);
        vista::anotar_borrados(&self.raiz, &f, &quitados, hoy()).unwrap();
        let r = vista::ruta_real(&self.raiz, &f, quitados[0].ruta.as_ref().unwrap()).unwrap();
        if r.is_file() && !vista::enlazado(&self.raiz, &f, &quitados[0]) {
            std::fs::remove_file(r).unwrap();
        }
    }

    fn borra_chat(&self, chat: &str) {
        let (n, mal) = almacen::borrar_proyectos(&self.raiz, &[self.ficha(chat)], hoy()).unwrap();
        assert_eq!((n, mal.len()), (1, 0));
    }

    fn cuantos(&self, nombre: &str) -> usize {
        fn mira(d: PathBuf, n: &str) -> usize {
            std::fs::read_dir(d)
                .unwrap()
                .flatten()
                .map(|e| match e.path() {
                    p if p.is_dir() => mira(p, n),
                    p => usize::from(p.file_name().unwrap().to_string_lossy().ends_with(n)),
                })
                .sum()
        }
        mira(self.raiz.join("proyectos"), nombre)
    }
}

fn lee(d: &dyn Disco, chat: &str, rel: &str) -> Option<String> {
    std::fs::read_to_string(d.ruta(chat, rel)).ok()
}

fn sigue(d: &dyn Disco) -> bool {
    lee(d, COL, PDF).as_deref() == Some("contrato inventado")
        && lee(d, COL, TINTA).as_deref() == Some("3 firma")
}

#[test]
fn borrar_el_mensaje_no_se_lleva_lo_enlazado_y_quitar_el_enlace_lo_lleva_a_la_papelera() {
    let p = pc();
    montar(&p.d());
    p.borra(NORTE, "m-pdf");
    assert!(sigue(&p.d()));
    let d = borrados::vaciar_papelera(&p.d()).unwrap();
    assert_eq!((d.fuera.len(), d.en_uso.len()), (0, 1));
    assert_eq!(borrados::bases_que_usan(&p.d(), &d.en_uso[0]), ["Clientes"]);
    p.enlaza("");
    assert!(lee(&p.d(), COL, PDF).is_none() && lee(&p.d(), NORTE, TINTA).is_none());
    let t = &borrados::papelera(&p.d())[0];
    assert_eq!(t.archivos.keys().collect::<Vec<_>>(), [PDF, TINTA]);
    // Deshacer.
    p.enlaza(&datos(PDF));
    assert!(sigue(&p.d()));
    p.enlaza("");
    let d = borrados::vaciar_papelera(&p.d()).unwrap();
    assert_eq!(d.fuera.len(), 1);
    assert_eq!(p.cuantos("_Contrato.pdf"), 0);
}

#[test]
fn borrar_el_chat_de_origen_deja_el_archivo_y_lo_anotado_con_la_base() {
    let p = pc();
    montar(&p.d());
    escribe(&p.d(), NORTE, LIENZO, "{}");
    p.borra_chat(NORTE);
    assert!(sigue(&p.d()));
    assert_eq!(lee(&p.d(), COL, LIENZO).as_deref(), Some("{}"));
    assert!(p.carpeta(COL).join("lienzos").is_dir());
    // El chat entero sigue en la papelera, con lo suyo.
    let en = almacen::en_papelera(&p.raiz);
    let en = en.iter().find(|e| e.ficha.nombre == "Obra Norte").unwrap();
    almacen::recuperar(&p.raiz, en, hoy()).unwrap();
    assert_eq!(
        lee(&p.d(), NORTE, PDF).as_deref(),
        Some("contrato inventado")
    );
    assert!(sigue(&p.d()));
}

#[test]
fn si_no_se_leen_las_filas_no_se_borra_el_chat_ni_se_vacia_nada() {
    let p = pc();
    montar(&p.d());
    let f = p.carpeta(COL).join("guardados.jsonl");
    std::fs::rename(&f, f.with_extension("aparte")).unwrap();
    std::fs::create_dir(&f).unwrap();
    assert!(almacen::borrar_proyectos(&p.raiz, &[p.ficha(NORTE)], hoy()).is_err());
    assert!(p.d().ficha_de(NORTE).is_some());
    p.borra(NORTE, "m-pdf");
    assert_eq!(
        borrados::caducar(&p.d(), i64::MAX),
        1,
        "sin archivos dentro"
    );
    std::fs::remove_dir(&f).unwrap();
    std::fs::rename(f.with_extension("aparte"), &f).unwrap();
    assert!(sigue(&p.d()));
}

#[test]
fn una_linea_rota_que_lo_nombra_lo_protege() {
    let p = pc();
    montar(&p.d());
    let f = p.carpeta(COL).join("guardados.jsonl");
    let t = std::fs::read_to_string(&f).unwrap();
    std::fs::write(&f, t.trim_end().trim_end_matches('}')).unwrap();
    p.borra(NORTE, "m-pdf");
    assert!(sigue(&p.d()));
}

#[test]
fn borrar_la_base_deja_el_archivo_suelto_en_la_papelera_y_se_puede_restaurar() {
    let p = pc();
    montar(&p.d());
    p.borra(NORTE, "m-pdf");
    let fuera =
        || pindesk_almacen::colecciones::borrar_base_para_siempre(&p.raiz, "BASE000001", hoy());
    assert!(fuera().unwrap() && !fuera().unwrap());
    let l = borrados::papelera(&p.d());
    let t = l.iter().find(|t| t.archivos.contains_key(PDF)).unwrap();
    assert_eq!((t.chat.as_str(), t.archivos.len()), (NORTE, 2));
    assert!(borrados::devolver(&p.d(), &t.chat, &t.uid, hoy()).unwrap());
    assert_eq!(
        lee(&p.d(), NORTE, PDF).as_deref(),
        Some("contrato inventado")
    );
}

fn con_movil(p: &Pc) -> (DiscoAndroid, Reloj) {
    let m = DiscoAndroid::nuevo(p.raiz.join("movil-de-prueba/files"), "movil");
    presentar(&m, "id-movil", "Telefono");
    let r = Reloj::nuevo();
    r.saltar(hoy());
    crear_grupo(&m, "ABCDE23456", r.ahora());
    conectado(&p.d(), &m, true, Some("ABCDE23456"), &r, |_| {}).unwrap();
    (m, r)
}

fn quieta(h: &Hecho) -> bool {
    h.traidos + h.enviados + h.fusionados + h.archivos == 0
}

#[test]
fn del_movil_llega_una_sola_vez_y_lo_ven_los_dos_chats() {
    let p = pc();
    let (m, r) = con_movil(&p);
    montar(&m);
    // La base primero: su chat de origen aun no ha viajado.
    let h = sincronizar(&p.d(), &m, &[COL], &r, &|| {}).0;
    assert_eq!(h.archivos, 2);
    assert!(sigue(&p.d()));
    let h = sincronizar(&p.d(), &m, &TODO, &r, &|| {}).0;
    assert_eq!(h.archivos, 0, "no se trae otra vez");
    assert_eq!(
        lee(&p.d(), NORTE, PDF).as_deref(),
        Some("contrato inventado")
    );
    assert_eq!(p.cuantos("_Contrato.pdf"), 1);
    assert!(quieta(&sincronizar(&m, &p.d(), &TODO, &r, &|| {}).0));
    // Y borrar la base aqui no deja al chat sin su archivo.
    p.borra_chat(COL);
    assert_eq!(
        lee(&p.d(), NORTE, PDF).as_deref(),
        Some("contrato inventado")
    );
    assert_eq!(lee(&p.d(), NORTE, TINTA).as_deref(), Some("3 firma"));
}

#[test]
fn borrado_en_el_movil_o_en_el_pc_el_archivo_sigue_en_los_dos() {
    let p = pc();
    let (m, r) = con_movil(&p);
    montar(&m);
    sincronizar(&p.d(), &m, &TODO, &r, &|| {});
    assert_eq!(p.cuantos("_Contrato.pdf"), 1);
    borrados::borrar_mensaje(&m, NORTE, "CONTRATO01", r.ahora()).unwrap();
    for _ in 0..2 {
        sincronizar(&m, &p.d(), &TODO, &r, &|| {});
        assert!(p.d().mensajes(NORTE).unwrap().is_empty());
        assert!(sigue(&p.d()) && sigue(&m));
    }
    assert!(quieta(&sincronizar(&p.d(), &m, &TODO, &r, &|| {}).0));
    // Al irse el ultimo enlace, a la papelera en los dos.
    p.enlaza("");
    sincronizar(&p.d(), &m, &TODO, &r, &|| {});
    for d in [&p.d() as &dyn Disco, &m] {
        assert!(lee(d, COL, PDF).is_none());
        assert!(borrados::papelera(d).iter().any(|t| t.archivos.len() == 2));
    }
}

#[test]
fn lo_nacido_en_el_pc_se_enlaza_por_su_ruta_de_viaje_y_sobrevive_a_su_chat() {
    let p = pc();
    montar(&p.d());
    let rel = "guardados/pc/p-norte/archivos/plano.pdf";
    std::fs::create_dir_all(p.carpeta(NORTE).join("archivos")).unwrap();
    std::fs::write(p.carpeta(NORTE).join("archivos/plano.pdf"), "plano").unwrap();
    p.enlaza(&datos(rel).replace("CONTRATO01", "PLANO00001"));
    let (m, r) = con_movil(&p);
    sincronizar(&p.d(), &m, &TODO, &r, &|| {});
    assert_eq!(lee(&m, COL, rel).as_deref(), Some("plano"));
    p.borra_chat(NORTE);
    assert_eq!(lee(&p.d(), COL, rel).as_deref(), Some("plano"));
    sincronizar(&p.d(), &m, &[COL], &r, &|| {});
    assert_eq!(lee(&m, COL, rel).as_deref(), Some("plano"));
}

#[test]
fn en_la_vuelta_entera_el_archivo_de_dos_chats_pasa_una_vez_en_los_dos_sentidos() {
    // Por trozos (mas de 1 MB) y por el camino de siempre.
    for largo in [3_000_000, 2_000] {
        let vuelta = |de: &DiscoPc, a: &DiscoAndroid, r: &Reloj| {
            let mut hecho = Hecho::default();
            conectado(de, a, false, None, r, |s| {
                pindesk_sincro::vuelta::una(s, None, &mut hecho, "", &|| r.ahora(), &mut |_| {})
                    .unwrap()
            })
            .unwrap();
            hecho
        };
        let bytes = "0123456789".repeat(largo / 10);
        // Traer.
        let p = pc();
        let (m, r) = con_movil(&p);
        montar(&m);
        escribe(&m, NORTE, PDF, &bytes);
        let h = vuelta(&p.d(), &m, &r);
        assert_eq!((h.archivos, h.saltados.len()), (2, 0), "{largo}");
        assert_eq!(p.cuantos("_Contrato.pdf"), 1);
        assert!(lee(&p.d(), NORTE, PDF) == Some(bytes.clone()) && lee(&p.d(), COL, PDF).is_some());
        assert!(quieta(&vuelta(&p.d(), &m, &r)));
        // Mandar.
        let p = pc();
        let (m, r) = con_movil(&p);
        montar(&p.d());
        escribe(&p.d(), NORTE, PDF, &bytes);
        let h = vuelta(&p.d(), &m, &r);
        assert_eq!((h.archivos, h.saltados.len()), (2, 0), "{largo}");
        assert!(lee(&m, COL, PDF) == Some(bytes));
        assert!(quieta(&vuelta(&p.d(), &m, &r)));
    }
}

/// Lo que hace la papelera de bases de la Mesa, sobre el almacen de verdad:
/// tirarla, restaurarla y borrarla para siempre, con el mismo repositorio
/// abierto de antes.
#[test]
fn una_base_se_tira_se_restaura_y_se_borra_para_siempre() {
    use pindesk_almacen::contrato::AlmacenDeMensajes;
    use pindesk_bases::repositorio::RepositorioDeBases;
    use pindesk_bases::servicios::{CambioEsquema, Operacion};

    let p = pc();
    let a: std::sync::Arc<dyn AlmacenDeMensajes> = pindesk_almacen::del_proceso(&p.raiz);
    let mut r = pindesk_almacen::colecciones::RepositorioDeBasesAlmacen::new(
        &p.raiz,
        a.clone(),
        "PC01",
        Box::new(hoy),
        7,
    );
    let id = r.crear_base("Clientes", None, None);
    let otra = r.crear_base("Obras", None, None);
    let poner = |r: &mut dyn RepositorioDeBases, cuando: Option<i64>| {
        r.aplicar(&Operacion::EditarEsquema {
            base: id.clone(),
            cambio: CambioEsquema::papelera(cuando),
        })
        .unwrap()
    };
    let vivas = |r: &dyn RepositorioDeBases| r.bases().iter().any(|b| b.id == id);
    poner(&mut r, Some(hoy()));
    assert!(!vivas(&r) && r.bases_en_la_papelera().len() == 1);
    poner(&mut r, None);
    assert!(vivas(&r) && r.bases_en_la_papelera().is_empty());
    poner(&mut r, Some(hoy()));
    let borrada =
        pindesk_almacen::colecciones::borrar_base_para_siempre(&p.raiz, id.as_str(), hoy());
    assert!(borrada.unwrap());
    a.soltar_cache();
    let _ = r.tomar_cambios();
    assert!(!vivas(&r) && r.bases_en_la_papelera().is_empty());
    assert!(r.base(&id).is_none());
    assert!(r.bases().iter().any(|b| b.id == otra), "la otra sigue");
}

/// **Duplicar una base**: el orden a mano y lo que dice de si misma van a las
/// filas de la copia, y cambiar la copia no toca la original.
#[test]
fn la_copia_de_una_base_no_toca_la_original() {
    use std::collections::BTreeMap;

    use pindesk_bases::interfaz::copia;
    use pindesk_bases::modelo::*;
    use pindesk_bases::orden;
    use pindesk_bases::repositorio::RepositorioDeBases;
    use pindesk_bases::servicios::{CambioEsquema, Operacion};

    let p = pc();
    let abrir = |semilla| {
        pindesk_almacen::colecciones::RepositorioDeBasesAlmacen::new(
            &p.raiz,
            pindesk_almacen::del_proceso(&p.raiz),
            "PC01",
            Box::new(hoy),
            semilla,
        )
    };
    let mut r = abrir(7);
    let id = r.crear_base("Tareas", None, None);
    let obras = r.crear_base("Obras", None, None);
    let titulo = r.base(&id).unwrap().titulo().unwrap().id.clone();
    let fila = |r: &mut dyn RepositorioDeBases, b: &IdBase, valores, cuerpo| {
        r.aplicar(&Operacion::crear_fila(b.clone(), valores, cuerpo))
            .unwrap()
            .creadas[0]
            .clone()
    };
    let norte = fila(&mut r, &obras, BTreeMap::new(), Vec::new());
    let relacion = |id_prop: &str, destino: &IdBase, varias, duenia, inversa: Option<&str>| {
        Propiedad::nueva(
            IdProp::new(id_prop),
            id_prop,
            TipoProp::Relacion,
            ConfigProp::relacion(destino.clone(), varias, duenia, inversa.map(IdProp::new)),
            orden::despues(None),
        )
    };
    let (padre, subtareas, obra) = (
        IdProp::new("padre1"),
        IdProp::new("subta1"),
        IdProp::new("obras1"),
    );
    for x in [
        relacion("padre1", &id, false, true, Some("subta1")),
        relacion("subta1", &id, true, false, Some("padre1")),
        relacion("obras1", &obras, true, true, None),
    ] {
        r.aplicar(&Operacion::EditarEsquema {
            base: id.clone(),
            cambio: CambioEsquema::PonerPropiedad(Box::new(x)),
        })
        .unwrap();
    }
    let vista_enlazada = Bloque {
        id: IdBloque::new("b1"),
        orden: orden::despues(None),
        sangria: 0,
        clase: ClaseBloque::VistaEnlazada {
            base: id.clone(),
            vista: None,
            propia: None,
            filtro_extra: None,
            alto: 300,
        },
        resto: None,
    };
    let con = |t: &str| BTreeMap::from([(titulo.clone(), Valor::texto(t))]);
    // La hija nace antes que su madre: al copiar, la madre aun no existe.
    let hija = fila(&mut r, &id, con("hija"), Vec::new());
    let madre = fila(&mut r, &id, con("madre"), vec![vista_enlazada]);
    let suelta = fila(&mut r, &id, con("suelta"), Vec::new());
    let poner = |r: &mut dyn RepositorioDeBases, b: &IdBase, f: &IdFila, p: &IdProp, v| {
        r.aplicar(&Operacion::PonerValor {
            base: b.clone(),
            fila: f.clone(),
            prop: p.clone(),
            v,
        })
        .unwrap()
    };
    poner(
        &mut r,
        &id,
        &hija,
        &padre,
        Some(Valor::relacion([madre.as_str()])),
    );
    poner(
        &mut r,
        &id,
        &hija,
        &obra,
        Some(Valor::relacion([norte.as_str()])),
    );
    // A mano: suelta, hija, madre.
    let o = orden::renumerar(3);
    let mut v = r.base(&id).unwrap().vistas_vivas()[0].clone();
    v.manual = [&suelta, &hija, &madre]
        .into_iter()
        .cloned()
        .zip(o)
        .collect();
    r.aplicar(&Operacion::EditarVista {
        base: id.clone(),
        id: v.id.clone(),
        vista: Some(Box::new(v.clone())),
    })
    .unwrap();
    let antes: Vec<Fila> = r.filas(&id).filas().cloned().collect();
    let esquema_antes = r.base(&id).unwrap();

    let mut nuevo = pindesk_proyecto::codigos::nuevo;
    let c = copia::duplicar(&mut r, &id, "Tareas (copia)", &mut nuevo).unwrap();
    assert_eq!((c.filas, c.sin_copiar), (3, 0));

    // Desde el disco, con otro repositorio.
    let mut r = abrir(8);
    let b = r.base(&c.base).unwrap();
    let titulo_de = |f: &Fila| match f.valores.get(&titulo) {
        Some(Valor::Texto(t)) => t.clone(),
        _ => String::new(),
    };
    let copias: BTreeMap<String, Fila> = r
        .filas(&c.base)
        .filas()
        .map(|f| (titulo_de(f), f.clone()))
        .collect();
    let de = |t: &str| copias[t].id.clone();
    assert!(antes.iter().all(|a| copias.values().all(|f| f.id != a.id)));
    // Sin orden a mano, el de siempre.
    let mut l: Vec<&Fila> = copias.values().collect();
    l.sort_by(|a, b| Fila::por_antiguedad(a, b));
    let l: Vec<String> = l.into_iter().map(titulo_de).collect();
    let mut de_antes: Vec<&Fila> = antes.iter().collect();
    de_antes.sort_by(|a, b| Fila::por_antiguedad(a, b));
    assert_eq!(l, de_antes.into_iter().map(titulo_de).collect::<Vec<_>>());
    // A mano, el mismo.
    let m = &b.vistas_vivas()[0].manual;
    assert_eq!(m.len(), 3);
    assert!(m[&de("suelta")] < m[&de("hija")] && m[&de("hija")] < m[&de("madre")]);
    // Las relaciones consigo misma, a la copia; con otra base, igual.
    for x in [&padre, &subtareas] {
        let ConfigProp::Relacion {
            destino, inversa, ..
        } = &b.propiedad(x).unwrap().config
        else {
            panic!("relacion");
        };
        assert!(destino == &c.base && inversa.is_some());
    }
    assert_eq!(
        copias["hija"].valores[&padre],
        Valor::relacion([de("madre").as_str()])
    );
    assert_eq!(
        copias["hija"].valores[&obra],
        Valor::relacion([norte.as_str()])
    );
    assert!(matches!(
        &b.propiedad(&obra).unwrap().config,
        ConfigProp::Relacion { destino, .. } if destino == &obras
    ));
    assert!(matches!(
        &copias["madre"].cuerpo[0].clase,
        ClaseBloque::VistaEnlazada { base, .. } if base == &c.base
    ));

    // Editar la subtarea de la copia: la original, como estaba.
    poner(
        &mut r,
        &c.base,
        &de("hija"),
        &titulo,
        Some(Valor::texto("otra")),
    );
    poner(
        &mut r,
        &c.base,
        &de("hija"),
        &padre,
        Some(Valor::relacion([de("suelta").as_str()])),
    );
    let despues: Vec<Fila> = r.filas(&id).filas().cloned().collect();
    assert_eq!(antes, despues);
    assert_eq!(esquema_antes, r.base(&id).unwrap());
}

/// Un valor que ya no vale (su columna o su opcion se borraron, o su fila ya
/// no esta) no deja fuera de la copia a la fila que lo tiene.
#[test]
fn al_duplicar_no_se_pierde_ninguna_fila() {
    use std::collections::BTreeMap;

    use pindesk_bases::interfaz::copia;
    use pindesk_bases::modelo::*;
    use pindesk_bases::orden;
    use pindesk_bases::repositorio::RepositorioDeBases;
    use pindesk_bases::servicios::{CambioEsquema, Operacion};

    let p = pc();
    let mut r = pindesk_almacen::colecciones::RepositorioDeBasesAlmacen::new(
        &p.raiz,
        pindesk_almacen::del_proceso(&p.raiz),
        "PC01",
        Box::new(hoy),
        7,
    );
    let id = r.crear_base("Tareas", None, None);
    let (padre, nota) = (IdProp::new("padre1"), IdProp::new("notas1"));
    let mut borrable = Propiedad::nueva(
        nota.clone(),
        "Nota",
        TipoProp::Texto,
        ConfigProp::texto(),
        orden::despues(None),
    );
    let poner = |r: &mut dyn RepositorioDeBases, x: &Propiedad| {
        r.aplicar(&Operacion::EditarEsquema {
            base: id.clone(),
            cambio: CambioEsquema::PonerPropiedad(Box::new(x.clone())),
        })
        .unwrap();
    };
    poner(&mut r, &borrable);
    poner(
        &mut r,
        &Propiedad::nueva(
            padre.clone(),
            "Padre",
            TipoProp::Relacion,
            ConfigProp::relacion(id.clone(), false, true, None),
            orden::despues(None),
        ),
    );
    let mut fila = |valores| {
        r.aplicar(&Operacion::crear_fila(id.clone(), valores, Vec::new()))
            .unwrap()
            .creadas[0]
            .clone()
    };
    let ida = fila(BTreeMap::new());
    fila(BTreeMap::from([
        (nota.clone(), Valor::texto("algo")),
        (padre.clone(), Valor::relacion([ida.as_str()])),
    ]));
    r.aplicar(&Operacion::BorrarFilas {
        base: id.clone(),
        filas: [ida].into(),
    })
    .unwrap();
    borrable.borrada = Some(hoy());
    poner(&mut r, &borrable);
    let mut nuevo = pindesk_proyecto::codigos::nuevo;
    let c = copia::duplicar(&mut r, &id, "Copia", &mut nuevo).unwrap();
    assert_eq!((c.filas, c.sin_copiar), (1, 0));
    let l = r.filas(&c.base);
    let f = l.filas().next().unwrap();
    assert!(!f.valores.contains_key(&padre) && !f.valores.contains_key(&nota));
}

// ------------------------------------------------- lo que encontro la revision

/// Un adjunto de «Enviados» de hace mucho; devuelve como viaja su ruta.
fn en_enviados(p: &Pc, codigo: &str, nombre: &str) -> String {
    use pindesk_proyecto::enviados::{self, ENVIADOS};
    enviados::asegurar(&p.raiz, "Enviados", 1, "PC01").unwrap();
    let rel = almacen::guardar_adjunto(&p.raiz, ENVIADOS, nombre, b"plano inventado").unwrap();
    let mut m = Mensaje::adjunto(
        cuaderno::Clase::Archivo,
        nombre,
        &rel,
        15,
        &cuaderno::Sello {
            cuando: 1000,
            numero: 1,
            aparato: "PC01".into(),
            proyecto: ENVIADOS.into(),
        },
    );
    m.uid = Some(codigo.into());
    cuaderno::anadir(&almacen::carpeta(&p.raiz, ENVIADOS), &m).unwrap();
    vista::virtual_de(ENVIADOS, &rel)
}

#[test]
fn lo_que_caduca_en_enviados_no_se_lleva_lo_que_enlaza_una_fila() {
    use pindesk_proyecto::enviados;
    let p = pc();
    montar(&p.d());
    let plano = en_enviados(&p, "PLANO00001", "plano.pdf");
    let suelto = en_enviados(&p, "SUELTO0001", "suelto.pdf");
    p.enlaza(&datos(&plano).replace("CONTRATO01", "PLANO00001"));
    assert_eq!(enviados::limpiar(&p.raiz, hoy()).unwrap(), 2);
    assert!(p.d().mensajes(enviados::ENVIADOS).unwrap().is_empty());
    assert_eq!(
        lee(&p.d(), COL, &plano).as_deref(),
        Some("plano inventado"),
        "la fila lo sigue encontrando"
    );
    assert_eq!(p.cuantos("suelto.pdf"), 0, "lo que nadie enlaza, si se va");
    assert!(!p.d().ruta(COL, &suelto).exists());
    // Y al quitarlo de la fila no se pierde: a la papelera.
    p.enlaza("");
    assert!(lee(&p.d(), COL, &plano).is_none());
    assert!(
        borrados::papelera(&p.d())
            .iter()
            .any(|t| t.archivos.contains_key(&plano))
    );
}

#[test]
fn sin_leer_la_mesa_no_caduca_nada_en_enviados() {
    use pindesk_proyecto::enviados;
    let p = pc();
    montar(&p.d());
    en_enviados(&p, "SUELTO0001", "suelto.pdf");
    let f = p.carpeta(COL).join("guardados.jsonl");
    std::fs::rename(&f, f.with_extension("aparte")).unwrap();
    std::fs::create_dir(&f).unwrap();
    assert!(enviados::limpiar(&p.raiz, hoy()).is_err());
    std::fs::remove_dir(&f).unwrap();
    std::fs::rename(f.with_extension("aparte"), &f).unwrap();
    assert_eq!(p.d().mensajes(enviados::ENVIADOS).unwrap().len(), 1);
    assert_eq!(p.cuantos("suelto.pdf"), 1);
}

/// El indice que no se puede leer (otro programa lo tiene, a medio escribir).
fn sin_indice<T>(p: &Pc, f: impl FnOnce() -> T) -> T {
    let r = almacen::ruta(&p.raiz);
    let bueno = std::fs::read(&r).unwrap();
    std::fs::write(&r, "{").unwrap();
    let x = f();
    std::fs::write(&r, bueno).unwrap();
    x
}

#[test]
fn con_el_indice_ilegible_todo_cuenta_como_enlazado() {
    let p = pc();
    montar(&p.d());
    let norte = p.ficha(NORTE);
    let col = p.ficha(COL);
    let quitados = cuaderno::quitar(&p.carpeta(NORTE), &["m-pdf".to_string()].into()).unwrap();
    sin_indice(&p, || {
        let d = p.d();
        assert!(d.filas_de_mesa().is_err() && d.chats().is_err());
        assert!(d.mensajes(COL).is_err());
        assert!(vista::enlazado(&p.raiz, &norte, &quitados[0]));
        assert!(vista::anotar_borrados(&p.raiz, &norte, &quitados, hoy()).is_err());
        assert!(vista::anotar_movidos(&p.raiz, &norte, &quitados, hoy()).is_err());
        assert!(vista::dejar_lo_que_usan_otros(&d, &[NORTE.to_string()]).is_err());
        assert!(vista::limpiar_el_buzon(&p.raiz, &norte, hoy()).is_ok());
        assert!(d.borrar_chat(NORTE, "prueba", hoy(), "PC01").is_err());
    });
    assert!(sigue(&p.d()));
    vista::anotar_borrados(&p.raiz, &norte, &quitados, hoy()).unwrap();
    assert!(sigue(&p.d()));
    // Ni la papelera destruye nada mientras tanto.
    p.enlaza("");
    assert_eq!(borrados::papelera(&p.d()).len(), 1);
    sin_indice(&p, || {
        assert_eq!(borrados::caducar(&p.d(), i64::MAX), 0);
        assert_eq!(
            borrados::vaciar_papelera(&p.d()).unwrap().sin_poder.len(),
            1
        );
    });
    assert_eq!(borrados::papelera(&p.d())[0].archivos.len(), 2);
    assert_eq!(p.ficha(COL), col, "la lista sigue como estaba");
}

#[test]
fn una_lectura_fallida_del_indice_no_se_recuerda() {
    let p = pc();
    montar(&p.d());
    let r = almacen::ruta(&p.raiz);
    let bueno = std::fs::read(&r).unwrap();
    let hora = std::fs::metadata(&r).unwrap().modified().unwrap();
    // Mismo tamano y misma fecha: el fichero de siempre, que un momento no
    // se dejo leer.
    let poner = |b: &[u8]| {
        std::fs::write(&r, b).unwrap();
        std::fs::File::options()
            .write(true)
            .open(&r)
            .unwrap()
            .set_modified(hora)
            .unwrap();
    };
    let d = p.d();
    poner(&vec![b'x'; bueno.len()]);
    assert!(d.mapa().is_empty());
    poner(&bueno);
    assert_eq!(d.filas_de_mesa().unwrap().len(), 2);
    assert!(d.ficha_de(COL).is_some());
}

#[test]
fn sin_indice_todavia_no_es_un_error() {
    let p = pc();
    std::fs::remove_file(almacen::ruta(&p.raiz)).unwrap();
    let d = p.d();
    assert!(d.filas_de_mesa().unwrap().is_empty());
    assert_eq!(d.chats().unwrap().len(), 1);
    let m = Mensaje {
        ruta: Some("archivos/x.pdf".into()),
        clase: Some(cuaderno::Clase::Archivo),
        ..Default::default()
    };
    assert!(!vista::enlazado(&p.raiz, "nadie", &m));
    assert!(vista::anotar_borrados(&p.raiz, "nadie", &[m], hoy()).is_ok());
}

#[test]
fn lo_que_llega_con_el_indice_ilegible_no_lo_pisa() {
    let p = pc();
    montar(&p.d());
    let m = mensaje(
        "p-otro",
        json!({"id": "n", "uid": "NUEVA00001", "cuando": 5, "clase": "NOTA", "texto": "hola"}),
    );
    sin_indice(&p, || {
        assert!(p.d().aplicar_mensajes("p-otro", &[m], &[], hoy()).is_err());
        assert_eq!(std::fs::read(almacen::ruta(&p.raiz)).unwrap(), b"{");
    });
}

fn archivador(p: &Pc) -> pindesk_proyecto::chats_archivados::Archivador {
    pindesk_proyecto::chats_archivados::Archivador::nuevo(&p.raiz)
}

#[test]
fn archivar_el_chat_de_origen_deja_el_archivo_con_la_fila() {
    let p = pc();
    montar(&p.d());
    // Tambien lo nacido en este PC, que se cita por la carpeta de su chat.
    let plano = "guardados/pc/p-norte/archivos/plano.pdf";
    std::fs::create_dir_all(p.carpeta(NORTE).join("archivos")).unwrap();
    std::fs::write(p.carpeta(NORTE).join("archivos/plano.pdf"), "plano").unwrap();
    p.enlaza(&format!(
        "{},{}",
        datos(PDF),
        datos(plano).replace("CONTRATO01", "PLANO00001")
    ));
    let norte = p.ficha(NORTE);
    let bien = |p: &Pc| sigue(&p.d()) && lee(&p.d(), COL, plano).as_deref() == Some("plano");
    let r = archivador(&p)
        .archivar(std::slice::from_ref(&norte), hoy())
        .unwrap();
    assert_eq!(r.hechos, std::slice::from_ref(&norte));
    assert!(p.d().ficha_de(NORTE).is_none());
    assert!(bien(&p), "archivado");
    // Desarchivar: vuelve lo suyo, una sola vez, y la fila lo sigue viendo.
    archivador(&p).desarchivar(&[norte]).unwrap();
    assert!(bien(&p), "desarchivado");
    assert_eq!(
        lee(&p.d(), NORTE, PDF).as_deref(),
        Some("contrato inventado")
    );
    assert!(p.carpeta(NORTE).join("archivos/plano.pdf").is_file());
    assert_eq!(p.cuantos("_Contrato.pdf"), 1);
    assert_eq!(p.cuantos("plano.pdf"), 1);
}

#[test]
fn lo_anotado_con_el_chat_archivado_no_se_pierde_al_desarchivar() {
    let p = pc();
    montar(&p.d());
    let norte = p.ficha(NORTE);
    archivador(&p)
        .archivar(std::slice::from_ref(&norte), hoy())
        .unwrap();
    escribe(&p.d(), COL, TINTA, "4 firma y sello");
    archivador(&p).desarchivar(&[norte]).unwrap();
    assert_eq!(lee(&p.d(), COL, TINTA).as_deref(), Some("4 firma y sello"));
}

#[test]
fn si_no_se_puede_dejar_la_copia_no_se_archiva() {
    use pindesk_sincro::archivados as arc;
    let p = pc();
    montar(&p.d());
    let norte = p.ficha(NORTE);
    let todo = || p.d().ficha_de(NORTE).is_some() && sigue(&p.d());
    // Donde iria la copia hay un fichero que estorba.
    let estorbo = p.carpeta(COL).join("android");
    let _ = std::fs::remove_dir_all(&estorbo);
    std::fs::write(&estorbo, "x").unwrap();
    assert!(
        archivador(&p)
            .archivar(std::slice::from_ref(&norte), hoy())
            .is_err()
    );
    std::fs::remove_file(&estorbo).unwrap();
    assert!(todo() && arc::ids(&p.raiz).is_empty());
    assert!(arc::leer_operacion(&p.raiz).is_none());
    // Y si no se leen las filas, igual.
    let f = p.carpeta(COL).join("guardados.jsonl");
    std::fs::rename(&f, f.with_extension("aparte")).unwrap();
    std::fs::create_dir(&f).unwrap();
    assert!(archivador(&p).archivar(&[norte], hoy()).is_err());
    std::fs::remove_dir(&f).unwrap();
    std::fs::rename(f.with_extension("aparte"), &f).unwrap();
    assert!(todo() && arc::ids(&p.raiz).is_empty());
}

/// Cortado despues de escribir el contenedor: quien lo acaba tambien deja
/// antes lo enlazado.
#[test]
fn acabar_un_archivar_cortado_deja_lo_enlazado() {
    use pindesk_sincro::archivados::Paso;
    let p = pc();
    montar(&p.d());
    let mut a = archivador(&p);
    a.fallar_en = Some(Paso::TrasSustituir);
    assert!(a.archivar(&[p.ficha(NORTE)], hoy()).is_err());
    // Entretanto la copia de la base se fue (otra fila, otra vuelta).
    let _ = std::fs::remove_dir_all(p.carpeta(COL).join("android"));
    archivador(&p).repasar().unwrap();
    assert!(p.d().ficha_de(NORTE).is_none());
    assert!(sigue(&p.d()));
}

// ------------------------------------------- lo que encontro la 2.a revision

/// Un proyecto con `n` adjuntos que enlaza la base: borrarlo o archivarlo
/// copia los `n`, y da tiempo a escribir mientras.
fn con_mucho_que_copiar(p: &Pc, n: usize) -> String {
    montar(&p.d());
    let mut refs = vec![datos(PDF)];
    let archivos = p.carpeta(NORTE).join("archivos");
    std::fs::create_dir_all(&archivos).unwrap();
    for i in 0..n {
        std::fs::write(archivos.join(format!("g{i}.bin")), vec![7u8; 200_000]).unwrap();
        refs.push(
            datos(&format!("guardados/pc/p-norte/archivos/g{i}.bin"))
                .replace("CONTRATO01", &format!("GRANDE{i:04}")),
        );
    }
    let refs = refs.join(",");
    p.enlaza(&refs);
    refs
}

/// Espera a que empiece la copia en la carpeta de la base.
fn espera_la_copia(p: &Pc) {
    let alli = p.carpeta(COL).join("android/guardados/pc/p-norte/archivos");
    for _ in 0..20_000 {
        if std::fs::read_dir(&alli).is_ok_and(|mut l| l.next().is_some()) {
            return;
        }
        std::thread::sleep(std::time::Duration::from_micros(500));
    }
    panic!("no empezo la copia");
}

#[test]
fn lo_creado_y_renombrado_mientras_se_borra_un_chat_no_se_pierde() {
    let p = pc();
    con_mucho_que_copiar(&p, 150);
    proyecto(&p.d(), "p-sur", "Obra Sur");
    let sur = p.ficha("p-sur");
    std::thread::scope(|s| {
        let borra = s.spawn(|| p.borra_chat(NORTE));
        espera_la_copia(&p);
        proyecto(&p.d(), "p-este", "Obra Este");
        proyecto(&p.d(), "p-sur", "Obra Sur bis");
        borra.join().unwrap();
    });
    let nombre = |c: &str| p.d().ficha_de(c).map(|f| f.nombre);
    assert_eq!(nombre("p-este").as_deref(), Some("Obra Este"));
    assert_eq!(nombre("p-sur").as_deref(), Some("Obra Sur bis"));
    assert_eq!(p.ficha("p-sur"), sur);
    assert!(nombre(NORTE).is_none());
    assert!(sigue(&p.d()));
}

/// Un plano que llega al chat y se enlaza a la base cuando ya se copia.
fn plano_de_ultima_hora(p: &Pc, refs: &str) -> &'static str {
    const NUEVO: &str = "guardados/1765000000009_Plano.pdf";
    escribe(&p.d(), NORTE, NUEVO, "plano nuevo");
    let m = mensaje(
        NORTE,
        json!({"id": "m-plano", "uid": "PLANO00009", "cuando": 2000, "clase": "ARCHIVO", "nombre": "Plano.pdf",
            "bytes": 11, "ruta": format!("{PORTATIL}{NUEVO}")}),
    );
    p.d().aplicar_mensajes(NORTE, &[m], &[], hoy()).unwrap();
    p.enlaza(&format!(
        "{refs},{}",
        datos(NUEVO).replace("CONTRATO01", "PLANO00009")
    ));
    NUEVO
}

#[test]
fn lo_que_se_enlaza_mientras_se_borra_su_chat_no_se_pierde() {
    let p = pc();
    let refs = con_mucho_que_copiar(&p, 400);
    std::thread::scope(|s| {
        let borra = s.spawn(|| p.borra_chat(NORTE));
        espera_la_copia(&p);
        let nuevo = plano_de_ultima_hora(&p, &refs);
        assert!(!borra.is_finished(), "tiene que pasar durante la copia");
        borra.join().unwrap();
        assert_eq!(lee(&p.d(), COL, nuevo).as_deref(), Some("plano nuevo"));
    });
    assert!(p.d().ficha_de(NORTE).is_none() && sigue(&p.d()));
}

/// La ultima mirada: con la carpeta ya en la papelera y el chat fuera de la
/// lista, lo que se enlazo entre medias se saca de alli.
#[test]
fn lo_enlazado_se_deja_tambien_desde_la_papelera() {
    let p = pc();
    montar(&p.d());
    p.enlaza("");
    let _ = std::fs::remove_dir_all(p.carpeta(COL).join("android"));
    p.borra_chat(NORTE);
    let alli = almacen::en_papelera(&p.raiz)[0].carpeta.clone();
    p.enlaza(&datos(PDF));
    assert!(!sigue(&p.d()));
    let vienen = [(NORTE.to_string(), alli)];
    assert!(vista::dejar_lo_de(&p.d(), &vienen).unwrap() > 0);
    assert!(sigue(&p.d()));
}

/// Escrito con el contenedor ya hecho y antes de sacarlo de la lista (si es
/// antes, el contenedor no cuadra y no se archiva nada).
#[test]
fn lo_escrito_en_un_chat_mientras_se_archiva_lo_deja_en_la_lista() {
    use pindesk_sincro::archivados::{self as arc, Paso};
    let p = pc();
    montar(&p.d());
    let mut a = archivador(&p);
    a.fallar_en = Some(Paso::TrasSustituir);
    assert!(a.archivar(&[p.ficha(NORTE)], hoy()).is_err());
    let nuevo = plano_de_ultima_hora(&p, &datos(PDF));
    archivador(&p).repasar().unwrap();
    assert!(p.d().ficha_de(NORTE).is_some());
    assert_eq!(p.d().mensajes(NORTE).unwrap().len(), 2);
    assert_eq!(lee(&p.d(), COL, nuevo).as_deref(), Some("plano nuevo"));
    assert!(sigue(&p.d()));
    assert!(arc::ids(&p.raiz).is_empty() && arc::leer_operacion(&p.raiz).is_none());
}

#[test]
fn cambiar_el_indice_a_la_vez_no_pierde_nada_ni_se_llama_dentro_de_si() {
    use pindesk_proyecto::almacen::{Ficha, Indice};
    let p = pc();
    std::thread::scope(|s| {
        for h in 0..4 {
            let raiz = &p.raiz;
            s.spawn(move || {
                for i in 0..25 {
                    let f = Ficha::nueva(&format!("{h}-{i}"), 1, "PC01");
                    Indice::cambiar(raiz, |x| {
                        x.proyectos.push(f);
                        Ok(())
                    })
                    .unwrap();
                }
            });
        }
    });
    assert_eq!(Indice::leer(&p.raiz).proyectos.len(), 101);
    let dentro = Indice::cambiar(&p.raiz, |_| {
        Ok(Indice::cambiar(&p.raiz, |_| Ok(())).is_err())
    });
    assert!(dentro.unwrap());
    Indice::cambiar(&p.raiz, |_| Ok(())).unwrap();
    // Ilegible: no se pisa.
    sin_indice(&p, || {
        assert!(
            Indice::cambiar(&p.raiz, |x| {
                x.proyectos.clear();
                Ok(())
            })
            .is_err()
        );
        assert_eq!(std::fs::read(almacen::ruta(&p.raiz)).unwrap(), b"{");
    });
}

/// Estropea el `proyecto.json` de un chat.
fn dana(p: &Pc, ficha: &str, como: &[u8]) -> Vec<u8> {
    let f = almacen::carpeta(&p.raiz, ficha).join("proyecto.json");
    let antes = std::fs::read(&f).unwrap();
    std::fs::write(&f, como).unwrap();
    antes
}

#[test]
fn un_proyecto_danado_no_bloquea_a_los_demas() {
    for como in [&b"\xff\xfe\x00"[..], &b"{\"id\":"[..], &b""[..]] {
        let p = pc();
        montar(&p.d());
        // Uno del movil, con una ficha que no se llama como su chat.
        proyecto(&p.d(), "p_raro/1", "Raro");
        proyecto(&p.d(), "p-sur", "Obra Sur");
        let raro = p.ficha("p-sur");
        let bueno = dana(&p, &raro, como);
        let marcado = p.ficha("p_raro/1");
        assert_ne!(marcado, "p_raro/1");
        dana(&p, &marcado, como);
        assert_eq!(vista::fichas_danadas(&p.raiz).len(), 2);
        let d = p.d();
        // Sigue en la lista, con el id de su ficha.
        assert!(d.mapa().iter().any(|(_, f)| f.id == raro));
        assert_eq!(d.mapa().len(), 5);
        assert_eq!(d.mensajes(NORTE).unwrap().len(), 1);
        assert!(d.filas_de_mesa().is_ok());
        // Los demas se borran, se archivan y reciben.
        proyecto(&d, "p-este", "Obra Este");
        p.borra_chat("p-este");
        let norte = p.ficha(NORTE);
        archivador(&p)
            .archivar(std::slice::from_ref(&norte), hoy())
            .unwrap();
        archivador(&p).desarchivar(&[norte]).unwrap();
        assert!(sigue(&p.d()));
        // El suyo no se sincroniza ni se pisa.
        assert!(d.archivado("p-sur") && d.archivado("p_raro/1"));
        assert!(d.proyecto_portatil("p-sur").is_err());
        std::fs::write(
            almacen::carpeta(&p.raiz, &raro).join("proyecto.json"),
            &bueno,
        )
        .unwrap();
        assert!(!p.d().archivado("p-sur") && !d.archivado("p-sur"));
    }
}

/// Le cambia el id a una ficha, y a su carpeta.
fn otro_nombre(p: &Pc, de: &str, a: &str) {
    std::fs::rename(almacen::carpeta(&p.raiz, de), almacen::carpeta(&p.raiz, a)).unwrap();
    let mut i = almacen::Indice::leer(&p.raiz);
    let f = i.proyectos.iter_mut().find(|f| f.id == de).unwrap();
    f.id = a.into();
    f.resto.clear();
    i.guardar(&p.raiz).unwrap();
}

/// Un chat cuya ficha no se llama como el (importado): con su
/// `proyecto.json` danado no se sabe cual es.
fn importado(p: &Pc) -> String {
    let d = p.d();
    proyecto(&d, "p-movil", "Del movil");
    let f = p.ficha("p-movil");
    // La ficha de un paquete importado tiene su propio id.
    otro_nombre(p, &f, "importado1");
    let m = mensaje(
        "p-movil",
        json!({"id": "n", "uid": "NOTA000001", "cuando": 5, "clase": "NOTA", "texto": "hola"}),
    );
    p.d().aplicar_mensajes("p-movil", &[m], &[], hoy()).unwrap();
    assert_eq!(p.ficha("p-movil"), "importado1");
    "importado1".into()
}

#[test]
fn el_danado_no_se_toma_por_borrado_ni_por_nuevo_al_sincronizar() {
    let p = pc();
    montar(&p.d());
    let f = importado(&p);
    let (m, r) = con_movil(&p);
    sincronizar(&p.d(), &m, &TODO, &r, &|| {});
    sincronizar(&p.d(), &m, &["p-movil"], &r, &|| {});
    assert_eq!(m.mensajes("p-movil").unwrap().len(), 1);
    let bueno = dana(&p, &f, b"\xff\xfe");
    p.d().barrer();
    let mios = p.d();
    // Ni es «importado1» nuevo, ni «p-movil» desaparecio.
    assert!(mios.archivado("p-movil") && mios.archivado(&f));
    assert!(mios.ficha_de("p-movil").is_none());
    assert!(mios.leer_ficha_de("p-movil").is_err());
    // Lo que llega para el no hace otro, ni lo borra.
    let nota = mensaje(
        "p-movil",
        json!({"id": "n2", "uid": "NOTA000002", "cuando": 6, "clase": "NOTA", "texto": "mas"}),
    );
    assert!(
        mios.aplicar_mensajes("p-movil", &[nota], &[], hoy())
            .is_err()
    );
    assert!(
        mios.borrar_chat("p-movil", "prueba", hoy(), "OTRO")
            .is_err()
    );
    assert!(mios.borrar_chat(&f, "prueba", hoy(), "OTRO").is_err());
    let antes = mios.mapa().len();
    // La vuelta de todos los chats sigue y al movil no le falta nada.
    r.saltar(1000);
    let mut hecho = Hecho::default();
    conectado(&p.d(), &m, false, None, &r, |s| {
        pindesk_sincro::vuelta::una(s, None, &mut hecho, "", &|| r.ahora(), &mut |_| {}).unwrap()
    })
    .unwrap();
    assert_eq!(m.mensajes("p-movil").unwrap().len(), 1);
    assert!(m.lapidas().iter().all(|l| l.chat != "p-movil"));
    assert!(m.mensajes(&f).unwrap().is_empty());
    assert_eq!(p.d().mapa().len(), antes);
    // Arreglado, sigue donde estaba.
    std::fs::write(almacen::carpeta(&p.raiz, &f).join("proyecto.json"), bueno).unwrap();
    assert_eq!(p.ficha("p-movil"), f);
    assert!(!p.d().archivado("p-movil"));
    sincronizar(&p.d(), &m, &["p-movil"], &r, &|| {});
    assert_eq!(p.d().mensajes("p-movil").unwrap().len(), 1);
}

#[test]
fn lo_que_enlaza_el_danado_sigue_protegido() {
    let p = pc();
    montar(&p.d());
    // La base, como importada y danada: no se sabe que es una base.
    let col = p.ficha(COL);
    let raiz = &p.raiz;
    otro_nombre(&p, &col, "importada2");
    assert_eq!(p.ficha(COL), "importada2");
    dana(&p, "importada2", b"\xff\xfe");
    let norte = p.ficha(NORTE);
    let quitados = cuaderno::quitar(&p.carpeta(NORTE), &["m-pdf".to_string()].into()).unwrap();
    assert!(vista::enlazado(raiz, &norte, &quitados[0]));
    // El suyo no se borra ni se archiva.
    let una = ["importada2".to_string()];
    assert!(almacen::borrar_proyectos(raiz, &una, hoy()).is_err());
    assert!(archivador(&p).archivar(&una, hoy()).is_err());
    assert!(almacen::carpeta(raiz, "importada2").is_dir());
    assert!(p.d().mapa().iter().any(|(_, f)| f.id == "importada2"));
}

/// Un boton que escribe en dos bases, en el almacen de verdad: todo o nada, y
/// se deshace junto (`EjecutorDeBotonTest`, Android 0.288.1).
#[test]
fn dos_bases_a_la_vez_son_todo_o_nada_y_se_deshacen_juntas() {
    use pindesk_bases::modelo::{IdFila, Valor};
    use pindesk_bases::repositorio::RepositorioDeBases;
    use pindesk_bases::servicios::Operacion;

    let p = pc();
    let mut r = pindesk_almacen::colecciones::RepositorioDeBasesAlmacen::new(
        &p.raiz,
        pindesk_almacen::del_proceso(&p.raiz),
        "PC01",
        Box::new(hoy),
        7,
    );
    let a = r.crear_base("Una", None, None);
    let b = r.crear_base("Otra", None, None);
    let ta = r.base(&a).unwrap().titulo().unwrap().id.clone();
    let tb = r.base(&b).unwrap().titulo().unwrap().id.clone();
    let con = |t: &pindesk_bases::modelo::IdProp, s: &str| [(t.clone(), Valor::texto(s))].into();
    r.aplicar(&Operacion::crear_fila(
        a.clone(),
        con(&ta, "antes"),
        Vec::new(),
    ))
    .unwrap();
    let f = r.filas(&a).ids()[0].clone();
    let poner = |s: &str| Operacion::PonerValor {
        base: a.clone(),
        fila: f.clone(),
        prop: ta.clone(),
        v: Some(Valor::texto(s)),
    };
    let las_dos = |uno: Operacion, otro: Operacion| Operacion::EnVariasBases {
        base: a.clone(),
        partes: vec![uno, otro],
    };
    let ver = |r: &dyn RepositorioDeBases| {
        (
            r.filas(&a).fila(&f).unwrap().valores.get(&ta).cloned(),
            r.filas(&b).tamano(),
        )
    };
    let hecho = r
        .aplicar(&las_dos(
            poner("después"),
            Operacion::crear_fila(b.clone(), con(&tb, "aviso"), Vec::new()),
        ))
        .unwrap();
    assert_eq!((Some(Valor::texto("después")), 1), ver(&r));
    let rehacer = r
        .aplicar_como(&hecho.inversa, pindesk_bases::historial::DESHACER)
        .unwrap();
    assert_eq!((Some(Valor::texto("antes")), 0), ver(&r));
    r.aplicar(&rehacer.inversa).unwrap();
    assert_eq!((Some(Valor::texto("después")), 1), ver(&r));
    // La segunda parte falla (una fila que no existe): la primera se
    // devuelve a como estaba.
    let mala = Operacion::PonerValor {
        base: b.clone(),
        fila: IdFila::new("NoEsta0001"),
        prop: tb.clone(),
        v: Some(Valor::texto("x")),
    };
    assert!(r.aplicar(&las_dos(poner("a medias"), mala)).is_err());
    assert_eq!((Some(Valor::texto("después")), 1), ver(&r));
}
