//! El contrato del almacen, igual para el JSONL, el SQLite y el doble; la
//! migracion en sombra y el repositorio de colecciones persistente.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use pindesk_almacen::contrato::{AlmacenDeMensajes, Espera, Mensaje, transaccion};
use pindesk_almacen::jsonl::{AlmacenJsonl, leer_cuaderno};
use pindesk_almacen::migracion::{AlDia, AlmacenDoble, Migracion};
use pindesk_almacen::resumen::resumidor_simple;
use pindesk_almacen::sqlite::{AlmacenSqlite, esquema};
use pindesk_proyecto::cuaderno::Clase;

static N: AtomicU64 = AtomicU64::new(0);

fn carpeta() -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pindesk-almacen-{}-{}",
        std::process::id(),
        N.fetch_add(1, Ordering::SeqCst)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn msj(uid: &str, cuando: i64, texto: &str) -> Mensaje {
    Mensaje {
        id: format!("m-{uid}"),
        cuando,
        clase: Some(Clase::Nota),
        texto: texto.into(),
        uid: Some(uid.into()),
        aparato: Some("A1".into()),
        ..Default::default()
    }
}

fn anadir(a: &dyn AlmacenDeMensajes, chat: &str, m: Vec<Mensaje>) {
    transaccion(a, chat, Espera::Duradera, |t| {
        t.anadir(m);
        Ok(())
    })
    .unwrap();
}

fn uids(a: &dyn AlmacenDeMensajes, chat: &str) -> Vec<String> {
    a.del_chat(chat)
        .unwrap()
        .iter()
        .map(Mensaje::codigo_unico)
        .collect()
}

/// Lo mismo para cualquier almacen: altas, cambios, bajas, busqueda.
fn contrato(a: &dyn AlmacenDeMensajes) {
    let chat = "chat1";
    assert!(a.del_chat(chat).unwrap().is_empty());
    let v0 = a.version();
    anadir(
        a,
        chat,
        vec![msj("u1", 1, "hola mundo"), msj("u2", 2, "adios")],
    );
    assert_eq!(uids(a, chat), ["u1", "u2"]);
    assert!(a.version() > v0);
    assert!(a.cambios_desde(v0).iter().any(|c| c.chats.contains(chat)));
    // Poner cambia en su sitio; quitar quita.
    transaccion(a, chat, Espera::Agrupada, |t| {
        let mut m = t.mensajes()[0].clone();
        m.texto = "hola de nuevo".into();
        assert!(t.poner(m));
        t.quitar(&BTreeSet::from(["u2".to_string()]));
        t.anadir(vec![msj("u3", 3, "tercero")]);
        Ok(())
    })
    .unwrap();
    a.vaciar().unwrap();
    assert_eq!(uids(a, chat), ["u1", "u3"]);
    assert_eq!(a.del_chat(chat).unwrap()[0].texto, "hola de nuevo");
    assert_eq!(a.por_uid(chat, "u3").unwrap().unwrap().texto, "tercero");
    let r = a.buscar("NUEVO", Some(chat), 10).unwrap();
    assert_eq!(r.len(), 1, "{r:?}");
    assert_eq!(r[0].1.codigo_unico(), "u1");
    let mut salida = Vec::new();
    assert_eq!(a.exportar_jsonl(chat, &mut salida).unwrap(), 2);
    assert_eq!(String::from_utf8(salida).unwrap().lines().count(), 2);
    // Un fallo dentro de la transaccion no escribe nada.
    let r = transaccion(a, chat, Espera::Agrupada, |t| {
        t.anadir(vec![msj("u9", 9, "no")]);
        Err::<(), _>(pindesk_almacen::ErrorDeAlmacen("para".into()))
    });
    assert!(r.is_err());
    a.vaciar().unwrap();
    assert_eq!(uids(a, chat), ["u1", "u3"]);
}

#[test]
fn contrato_jsonl() {
    let d = carpeta();
    contrato(&AlmacenJsonl::new(&d, resumidor_simple()));
}

#[test]
fn contrato_sqlite_y_reabrir() {
    let d = carpeta();
    {
        let s = AlmacenSqlite::abrir(&d, resumidor_simple()).unwrap();
        contrato(&s);
        assert!(s.quick_check().unwrap());
    }
    let s = AlmacenSqlite::abrir(&d, resumidor_simple()).unwrap();
    assert_eq!(uids(&s, "chat1"), ["u1", "u3"]);
    assert_eq!(s.escrituras_fallidas(), 0);
}

#[test]
fn contrato_doble() {
    let d = carpeta();
    let doble = Arc::new(AlmacenDoble::new(&d, resumidor_simple()));
    let m = Migracion::new(doble.clone());
    assert!(m.asegurar_sombra());
    contrato(doble.as_ref());
}

#[test]
fn n1_un_fallo_de_lectura_no_es_un_almacen_vacio() {
    let d = carpeta();
    assert!(leer_cuaderno(&d.join("no-esta.jsonl")).unwrap().is_none());
    // Una carpeta en lugar del fichero: error, no vacio.
    let ruta = d.join("raro.jsonl");
    std::fs::create_dir_all(&ruta).unwrap();
    assert!(leer_cuaderno(&ruta).is_err());
    let a = AlmacenJsonl::new(&d, resumidor_simple());
    std::fs::create_dir_all(a.ruta("roto")).unwrap();
    assert!(a.del_chat("roto").is_err());
    assert!(
        transaccion(&a, "roto", Espera::Duradera, |t| {
            t.anadir(vec![msj("x", 1, "x")]);
            Ok(())
        })
        .is_err()
    );
}

#[test]
fn jsonl_conserva_lineas_y_las_ilegibles() {
    let d = carpeta();
    let a = AlmacenJsonl::new(&d, resumidor_simple());
    anadir(&a, "c", vec![msj("u1", 1, "uno")]);
    let ruta = a.ruta("c");
    let mut texto = std::fs::read_to_string(&ruta).unwrap();
    texto.push_str("esto no es json\n");
    std::fs::write(&ruta, &texto).unwrap();
    anadir(&a, "c", vec![msj("u2", 2, "dos")]);
    transaccion(&a, "c", Espera::Duradera, |t| {
        let mut m = t.mensajes()[1].clone();
        m.texto = "DOS".into();
        t.poner(m);
        Ok(())
    })
    .unwrap();
    let final_ = std::fs::read_to_string(&ruta).unwrap();
    assert!(final_.contains("esto no es json"), "{final_}");
    assert_eq!(uids(&a, "c"), ["u1", "u2"]);
}

#[test]
fn esquema_v1_migra_a_v3() {
    let d = carpeta();
    let ruta = d.join(esquema::ARCHIVO);
    {
        let c = rusqlite::Connection::open(&ruta).unwrap();
        for sql in esquema::V1 {
            c.execute_batch(sql).unwrap();
        }
        c.pragma_update(None, "user_version", 1).unwrap();
    }
    let s = AlmacenSqlite::abrir_en(&ruta, resumidor_simple()).unwrap();
    assert!(s.quick_check().unwrap());
    contrato(&s);
    drop(s);
    let c = rusqlite::Connection::open(&ruta).unwrap();
    let v: i64 = c
        .pragma_query_value(None, "user_version", |f| f.get(0))
        .unwrap();
    assert_eq!(v, esquema::VERSION);
}

#[test]
fn una_base_danada_se_aparta_y_se_rehace() {
    let d = carpeta();
    let ruta = d.join(esquema::ARCHIVO);
    std::fs::write(
        &ruta,
        b"esto no es una base de datos sqlite, son bytes cualesquiera",
    )
    .unwrap();
    let s = AlmacenSqlite::abrir_en(&ruta, resumidor_simple()).unwrap();
    contrato(&s);
    let apartadas = std::fs::read_dir(&d)
        .unwrap()
        .filter(|e| {
            e.as_ref()
                .unwrap()
                .file_name()
                .to_string_lossy()
                .contains("danada")
        })
        .count();
    assert_eq!(apartadas, 1);
}

#[test]
fn el_escritor_agrupa_muchas_altas() {
    let d = carpeta();
    let s = Arc::new(AlmacenSqlite::abrir(&d, resumidor_simple()).unwrap());
    let hilos: Vec<_> = (0..4)
        .map(|h| {
            let s = s.clone();
            std::thread::spawn(move || {
                for i in 0..25 {
                    let uid = format!("h{h}-{i}");
                    transaccion(s.as_ref(), "c", Espera::Agrupada, |t| {
                        t.anadir(vec![msj(&uid, i, "x")]);
                        Ok(())
                    })
                    .unwrap();
                }
            })
        })
        .collect();
    for h in hilos {
        h.join().unwrap();
    }
    s.vaciar().unwrap();
    assert_eq!(s.del_chat("c").unwrap().len(), 100);
    s.soltar_cache();
    assert_eq!(s.del_chat("c").unwrap().len(), 100);
}

fn escribir_jsonl(d: &Path, chat: &str, m: &[Mensaje]) {
    let a = AlmacenJsonl::new(d, resumidor_simple());
    anadir(&a, chat, m.to_vec());
}

#[test]
fn migracion_importa_verifica_y_sirve() {
    let d = carpeta();
    escribir_jsonl(&d, "c", &[msj("u1", 1, "uno"), msj("u2", 2, "dos")]);
    let doble = Arc::new(AlmacenDoble::new(&d, resumidor_simple()));
    let m = Migracion::new(doble.clone());
    assert!(m.asegurar_sombra());
    assert!(doble.sirve("c").is_none());
    assert!(matches!(
        m.poner_al_dia("c", false).unwrap(),
        AlDia::Reimportado
    ));
    assert!(doble.sirve("c").is_some());
    assert!(matches!(
        m.poner_al_dia("c", true).unwrap(),
        AlDia::Cuadraba
    ));
    // Lo escrito por el doble se refleja y la sombra sigue sirviendo.
    anadir(doble.as_ref(), "c", vec![msj("u3", 3, "tres")]);
    doble.vaciar().unwrap();
    for _ in 0..200 {
        if doble.sirve("c").is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(doble.sirve("c").is_some());
    assert_eq!(uids(doble.as_ref(), "c"), ["u1", "u2", "u3"]);
    // Alguien escribe el JSONL por detras: la sombra deja de servir hasta
    // que se vuelve a poner al dia.
    escribir_jsonl(&d, "c", &[msj("u4", 4, "cuatro")]);
    assert!(doble.sirve("c").is_none());
    assert_eq!(uids(doble.as_ref(), "c"), ["u1", "u2", "u3", "u4"]);
    assert!(matches!(
        m.poner_al_dia("c", false).unwrap(),
        AlDia::Reimportado
    ));
    assert!(doble.sirve("c").is_some());
    let s = doble.sombra().unwrap();
    assert_eq!(uids(s.as_ref(), "c"), ["u1", "u2", "u3", "u4"]);
}

mod colecciones {
    use super::*;
    use pindesk_almacen::colecciones::{RepositorioDeBasesAlmacen, chat_de};
    use pindesk_bases::modelo::*;
    use pindesk_bases::repositorio::RepositorioDeBases;
    use pindesk_bases::servicios::Operacion;

    fn repo(d: &Path, a: Arc<dyn AlmacenDeMensajes>) -> RepositorioDeBasesAlmacen {
        let mut t = 1_000;
        RepositorioDeBasesAlmacen::new(
            d,
            a,
            "A1",
            Box::new(move || {
                t += 1;
                t
            }),
            7,
        )
    }

    fn crear_con_filas(r: &mut RepositorioDeBasesAlmacen) -> (IdBase, Vec<IdFila>) {
        let id = r.crear_base("Tareas", None, None);
        let mut filas = Vec::new();
        for _ in 0..3 {
            let a = r
                .aplicar(&Operacion::crear_fila(
                    id.clone(),
                    Default::default(),
                    Vec::new(),
                ))
                .unwrap();
            filas.extend(a.creadas);
        }
        (id, filas)
    }

    #[test]
    fn persiste_al_reabrir_jsonl() {
        let d = carpeta();
        let a: Arc<dyn AlmacenDeMensajes> = Arc::new(AlmacenJsonl::new(&d, resumidor_simple()));
        let mut r = repo(&d, a.clone());
        let (id, filas) = crear_con_filas(&mut r);
        assert_eq!(filas.len(), 3);
        assert_eq!(r.filas(&id).tamano(), 3);
        let cambios = r.tomar_cambios();
        assert!(cambios.iter().any(|c| c.base == id));
        drop(r);
        // Otro proceso: lo lee todo de disco.
        let a: Arc<dyn AlmacenDeMensajes> = Arc::new(AlmacenJsonl::new(&d, resumidor_simple()));
        let r = repo(&d, a);
        assert_eq!(r.bases().len(), 1);
        assert_eq!(r.base(&id).unwrap().nombre, "Tareas");
        let inst = r.filas(&id);
        let leidas: BTreeSet<_> = inst.ids().into_iter().collect();
        assert_eq!(leidas, filas.iter().cloned().collect());
        // Esta en el chat de la coleccion, como en Android.
        let chat = chat_de(id.as_str());
        let mensajes = AlmacenJsonl::new(&d, resumidor_simple())
            .del_chat(&chat)
            .unwrap();
        assert_eq!(mensajes.len(), 4);
        assert!(
            mensajes
                .iter()
                .any(|m| m.id == format!("base-{}", id.as_str()))
        );
        assert!(
            mensajes
                .iter()
                .filter(|m| m.miniapp.as_deref() == Some("fila"))
                .count()
                == 3
        );
    }

    #[test]
    fn persiste_en_el_doble() {
        let d = carpeta();
        let doble = Arc::new(AlmacenDoble::new(&d, resumidor_simple()));
        let m = Migracion::new(doble.clone());
        assert!(m.asegurar_sombra());
        let a: Arc<dyn AlmacenDeMensajes> = doble.clone();
        let mut r = repo(&d, a);
        let (id, filas) = crear_con_filas(&mut r);
        doble.vaciar().unwrap();
        let r2 = repo(&d, Arc::new(AlmacenJsonl::new(&d, resumidor_simple())));
        assert_eq!(r2.filas(&id).tamano(), filas.len());
    }

    #[test]
    fn borrar_deja_marca_y_restaurar_devuelve() {
        let d = carpeta();
        let a: Arc<dyn AlmacenDeMensajes> = Arc::new(AlmacenJsonl::new(&d, resumidor_simple()));
        let mut r = repo(&d, a);
        let (id, filas) = crear_con_filas(&mut r);
        let borrar = Operacion::BorrarFilas {
            base: id.clone(),
            filas: BTreeSet::from([filas[0].clone()]),
        };
        let a = r.aplicar(&borrar).unwrap();
        assert_eq!(r.filas(&id).tamano(), 2);
        let papelera = r.papelera(&id);
        assert_eq!(papelera.len(), 1, "la papelera de siempre tiene la fila");
        // Deshacer (la inversa) la devuelve con sus valores.
        r.aplicar(&a.inversa).unwrap();
        assert_eq!(r.filas(&id).tamano(), 3);
        assert!(r.papelera(&id).is_empty());
    }

    #[test]
    fn ve_lo_que_llega_de_fuera() {
        let d = carpeta();
        let a: Arc<dyn AlmacenDeMensajes> = Arc::new(AlmacenJsonl::new(&d, resumidor_simple()));
        let mut r = repo(&d, a);
        let (id, _) = crear_con_filas(&mut r);
        let _ = r.tomar_cambios();
        // Otro (la sincronizacion) escribe en el chat de la coleccion.
        let mut otro = repo(&d, Arc::new(AlmacenJsonl::new(&d, resumidor_simple())));
        otro.aplicar(&Operacion::crear_fila(
            id.clone(),
            Default::default(),
            Vec::new(),
        ))
        .unwrap();
        let cambios = r.tomar_cambios();
        assert!(cambios.iter().any(|c| c.base == id), "{cambios:?}");
        assert_eq!(r.filas(&id).tamano(), 4);
    }
}
