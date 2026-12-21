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
fn esquema_v1_migra_a_v4() {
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
    assert_eq!(v, 4);
    // Migrada, el indice de busqueda queda «sin construir» y sin firmas.
    let (hasta, listo, firmas): (i64, i64, i64) = c
        .query_row(
            "SELECT hasta, listo, (SELECT count(*) FROM firmas) FROM indices WHERE nombre = 'firmas'",
            [],
            |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?)),
        )
        .unwrap();
    assert_eq!((hasta, listo, firmas), (0, 0, 0));
}

/// Como Android con `indiceDeBusqueda` apagado (lo de fabrica): una base
/// nueva nace con el indice «listo», y al abrirla se marca sin construir; si
/// alguien dejo firmas (un Android con el interruptor encendido), se tiran.
#[test]
fn el_indice_de_busqueda_apagado_no_deja_firmas() {
    let d = carpeta();
    let ruta = d.join(esquema::ARCHIVO);
    {
        let c = rusqlite::Connection::open(&ruta).unwrap();
        esquema::crear(&c).unwrap();
        let listo: i64 = c
            .query_row(
                "SELECT listo FROM indices WHERE nombre = 'firmas'",
                [],
                |f| f.get(0),
            )
            .unwrap();
        assert_eq!(listo, 1);
        c.execute_batch(
            "INSERT INTO firmas(id, cuando, f) VALUES(1, 5, x'28001000');
             UPDATE indices SET hasta = 7 WHERE nombre = 'firmas'",
        )
        .unwrap();
    }
    let s = AlmacenSqlite::abrir_en(&ruta, resumidor_simple()).unwrap();
    contrato(&s);
    drop(s);
    let c = rusqlite::Connection::open(&ruta).unwrap();
    let fila: (i64, String, i64, i64, i64) = c
        .query_row(
            "SELECT version, entorno, hasta, listo, (SELECT count(*) FROM firmas) FROM indices WHERE nombre = 'firmas'",
            [],
            |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?, f.get(3)?, f.get(4)?)),
        )
        .unwrap();
    assert_eq!(fila, (1, String::new(), 0, 0, 0));
    // Sin la fila de `indices`, se vuelve a poner.
    c.execute_batch("DELETE FROM indices").unwrap();
    drop(c);
    let s = AlmacenSqlite::abrir_en(&ruta, resumidor_simple()).unwrap();
    drop(s);
    let c = rusqlite::Connection::open(&ruta).unwrap();
    let n: i64 = c
        .query_row(
            "SELECT count(*) FROM indices WHERE nombre = 'firmas' AND hasta = 0 AND listo = 0",
            [],
            |f| f.get(0),
        )
        .unwrap();
    assert_eq!(n, 1);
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
    // El vigia (vuelta ligera) pone al dia las fichas de la lista.
    let mut indice = pindesk_proyecto::almacen::Indice::leer(&d);
    let mut f = pindesk_proyecto::almacen::Ficha::nueva("c", 1, "A1");
    f.id = "c".into();
    indice.proyectos.push(f);
    indice.guardar(&d).unwrap();
    escribir_jsonl(&d, "c", &[msj("u5", 5, "cinco")]);
    assert!(doble.sirve("c").is_none());
    assert_eq!(m.vuelta_ligera(), 1);
    assert!(doble.sirve("c").is_some());
    assert_eq!(m.vuelta_ligera(), 0);
}

/// **Base de datos rapida, como Android 0.287.0**: encendida de fabrica, la
/// vuelta migra y queda «activa»; «Volver al almacen anterior» apaga en el
/// acto, libera el espacio y no pierde nada (el JSONL se siguio escribiendo);
/// encenderla otra vez vuelve a migrar y a servir.
#[test]
fn base_rapida_activa_vuelta_atras_y_otra_vez() {
    use pindesk_almacen::migracion::{EstadoDeMigracion, EstadoVisible, Motivo, bytes_en_disco};
    let d = carpeta();
    let mut indice = pindesk_proyecto::almacen::Indice::leer(&d);
    for c in ["a", "b"] {
        let mut f = pindesk_proyecto::almacen::Ficha::nueva(c, 1, "A1");
        f.id = c.into();
        indice.proyectos.push(f);
        escribir_jsonl(
            &d,
            c,
            &[
                msj(&format!("{c}1"), 1, "uno"),
                msj(&format!("{c}2"), 2, "dos"),
            ],
        );
    }
    indice.guardar(&d).unwrap();
    let doble = Arc::new(AlmacenDoble::new(&d, resumidor_simple()));
    // De fabrica: sombra encendida y lecturas `todo`.
    assert!(doble.interruptor().sombra());
    assert_eq!(doble.estado(), EstadoDeMigracion::Esperando);
    assert_eq!(
        doble.estado_visible(),
        EstadoVisible::EnEspera(Motivo::Comprobando)
    );
    let m = Migracion::new(doble.clone());
    assert_eq!(m.una_vuelta().unwrap(), 2);
    assert_eq!(doble.estado(), EstadoDeMigracion::Verde { chats: 2 });
    assert_eq!(doble.estado_visible(), EstadoVisible::Activa);
    assert!(doble.sirve("a").is_some() && doble.sirve("b").is_some());
    assert!(bytes_en_disco(&d) > 0);
    // «Migrando NN %»: la regla de Android (no antes de 1 s, nunca 100 %).
    let imp = |hechos, total, desde| EstadoDeMigracion::Importando {
        hechos,
        total,
        desde,
    };
    assert_eq!(
        EstadoVisible::de(&imp(1, 2, 10_000), true, 12_000),
        EstadoVisible::Migrando(50)
    );
    assert_eq!(
        EstadoVisible::de(&imp(2, 2, 10_000), true, 12_000),
        EstadoVisible::Migrando(99)
    );
    assert_eq!(
        EstadoVisible::de(&imp(1, 2, 10_000), true, 10_500),
        EstadoVisible::EnEspera(Motivo::Comprobando)
    );
    // Vuelta atras con liberar: nada se sirve, la base se borra, el JSONL
    // sigue entero y se sigue escribiendo.
    doble.apagar(true).unwrap();
    assert!(!doble.interruptor().sombra());
    assert!(doble.sombra().is_none() && doble.sirve("a").is_none());
    assert_eq!(
        doble.estado_visible(),
        EstadoVisible::EnEspera(Motivo::Apagada)
    );
    assert!(!d.join(esquema::ARCHIVO).exists(), "la base se borro");
    assert_eq!(bytes_en_disco(&d), 0);
    anadir(doble.as_ref(), "a", vec![msj("a3", 3, "tres")]);
    assert_eq!(uids(doble.as_ref(), "a"), ["a1", "a2", "a3"]);
    // Apagada, la vuelta no abre nada.
    assert_eq!(m.una_vuelta().unwrap(), 0);
    assert!(!d.join(esquema::ARCHIVO).exists());
    assert_eq!(doble.estado(), EstadoDeMigracion::Apagada);
    // Otro arranque lo lee del archivo.
    let otro = AlmacenDoble::new(&d, resumidor_simple());
    assert!(!otro.interruptor().sombra());
    drop(otro);
    // Encenderla otra vez: migra de nuevo, con lo escrito mientras.
    doble.encender().unwrap();
    assert_eq!(m.una_vuelta().unwrap(), 2);
    assert_eq!(doble.estado_visible(), EstadoVisible::Activa);
    let s = doble.sirve("a").expect("vuelve a servir");
    assert_eq!(uids(s.as_ref(), "a"), ["a1", "a2", "a3"]);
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
        // El historial (§11.2): la fila nacio y se fue.
        let h = r.historial_de(&id, &filas[0]);
        assert!(h.len() >= 2, "{h:?}");
        assert!(h.first().unwrap().antes.is_none());
        assert!(h.last().unwrap().despues.is_none() && h.last().unwrap().k == "cab");
        assert_eq!(r.filas(&id).tamano(), 2);
        let papelera = r.papelera(&id);
        assert_eq!(papelera.len(), 1, "la papelera de siempre tiene la fila");
        // Deshacer (la inversa) la devuelve con sus valores.
        r.aplicar(&a.inversa).unwrap();
        assert_eq!(r.filas(&id).tamano(), 3);
        assert!(r.papelera(&id).is_empty());
    }

    /// El historial como lo lee la interfaz (`historial_de_fila`) y el
    /// deshacer apuntado como «deshacer» (`aplicar_como`).
    #[test]
    fn historial_de_fila_por_el_contrato() {
        use pindesk_bases::historial::{self as h, Cambio, QueLePaso};
        let d = carpeta();
        let a: Arc<dyn AlmacenDeMensajes> = Arc::new(AlmacenJsonl::new(&d, resumidor_simple()));
        let mut r = repo(&d, a);
        let (id, filas) = crear_con_filas(&mut r);
        let titulo = r.base(&id).unwrap().titulo().unwrap().id.clone();
        let poner = |v: &str| Operacion::PonerValor {
            base: id.clone(),
            fila: filas[0].clone(),
            prop: titulo.clone(),
            v: Some(Valor::Texto(v.into())),
        };
        let dyn_r: &mut dyn RepositorioDeBases = &mut r;
        dyn_r.aplicar(&poner("uno")).unwrap();
        let hecho = dyn_r.aplicar(&poner("dos")).unwrap();
        dyn_r.aplicar_como(&hecho.inversa, h::DESHACER).unwrap();
        let borrar = dyn_r
            .aplicar(&Operacion::BorrarFilas {
                base: id.clone(),
                filas: BTreeSet::from([filas[0].clone()]),
            })
            .unwrap();
        dyn_r.aplicar(&borrar.inversa).unwrap();
        let l = dyn_r.historial_de_fila(&id, &filas[0]);
        assert_eq!(
            l.first().map(|e| &e.cambio),
            Some(&Cambio::Fila(QueLePaso::Creada)),
            "{l:?}"
        );
        let valores: Vec<&h::EntradaDeHistorial> = l
            .iter()
            .filter(|e| matches!(e.cambio, Cambio::Valor { .. }))
            .collect();
        assert_eq!(3, valores.len(), "{l:?}");
        assert_eq!("deshacer", valores[2].origen);
        assert_eq!("local", valores[1].origen);
        assert!(
            matches!(&valores[1].cambio, Cambio::Valor { antes: Some(Valor::Texto(a)), despues: Some(Valor::Texto(b)), .. } if a == "uno" && b == "dos")
        );
        assert!(
            l.iter()
                .any(|e| e.cambio == Cambio::Fila(QueLePaso::Borrada))
        );
        // (Restaurar aun no se apunta en el almacen: sin entrada «restaurada».)
        // «Recuperar este valor»: vuelve a poner el antes.
        let op = h::recuperar(&id, valores[1]).unwrap();
        assert_eq!(op, poner("uno"));
        let dias = h::por_dia(&l, 0);
        assert_eq!(1, dias.len());
        assert!(dias[0].1.first().unwrap().cuando >= dias[0].1.last().unwrap().cuando);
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

    #[test]
    fn los_esquemas_del_chat_mesa_no_son_colecciones() {
        use pindesk_almacen::sistema;
        let d = carpeta();
        let a: Arc<dyn AlmacenDeMensajes> = Arc::new(AlmacenJsonl::new(&d, resumidor_simple()));
        let mut r = repo(&d, a.clone());
        let id = r.crear_base("Tareas", None, None);
        let texto = a.del_chat(&chat_de(id.as_str())).unwrap()[0].texto.clone();
        // Lo que llega de un movil: el chat «Mesa» con el esquema de Tareas.
        let mut indice = pindesk_proyecto::almacen::Indice::leer(&d);
        let mut f = pindesk_proyecto::almacen::Ficha::nueva(
            sistema::NOMBRE,
            sistema::NACIO,
            sistema::APARATO,
        );
        f.id = sistema::CHAT.into();
        indice.proyectos.push(f);
        indice.guardar(&d).unwrap();
        let m = Mensaje {
            id: format!("base-{}", sistema::uid_de("tareas")),
            cuando: sistema::NACIO,
            clase: Some(Clase::MiniApp),
            texto,
            miniapp: Some("basedatos".into()),
            proyecto: Some(sistema::CHAT.into()),
            uid: Some(sistema::uid_de("tareas")),
            aparato: Some(sistema::APARATO.into()),
            ..Default::default()
        };
        anadir(a.as_ref(), sistema::CHAT, vec![m]);
        let r = repo(&d, a);
        let bases = r.bases();
        assert_eq!(bases.len(), 1);
        assert_eq!(bases[0].id, id);
        assert!(r.base(&IdBase::new(sistema::uid_de("tareas"))).is_none());
        assert!(
            pindesk_proyecto::almacen::Indice::leer(&d)
                .visibles()
                .iter()
                .all(|f| f.id != sistema::CHAT)
        );
    }
}

/// S4: los apuntes con los resumenes de la columna `sha` son los mismos que
/// calculandolos, tambien con el cuaderno tocado por detras.
#[test]
fn apuntes_desde_la_columna_sha() {
    use pindesk_proyecto::almacen::{Ficha, Indice};
    use pindesk_proyecto::vista::{DiscoPc, chats_por_ficha};
    use pindesk_sincro::disco::Disco;
    let d = carpeta();
    let mut indice = Indice::leer(&d);
    let f = Ficha::nueva("Obra", 1, "A1");
    let ficha = f.id.clone();
    indice.proyectos.push(f);
    indice.guardar(&d).unwrap();
    let doble = Arc::new(AlmacenDoble::new(
        &d,
        pindesk_almacen::resumen::resumidor_de(&d),
    ));
    let m = Migracion::new(doble.clone());
    assert!(m.asegurar_sombra());
    anadir(
        doble.as_ref(),
        &ficha,
        vec![
            msj("u1", 1, "uno"),
            msj("u2", 2, "dos ñ"),
            msj("u1", 3, "repetido"),
        ],
    );
    doble.vaciar().unwrap();
    // El reflejo va en su hilo: hasta que acaba, se aplaza.
    let mut hecho = false;
    for _ in 0..300 {
        if !matches!(m.poner_al_dia(&ficha, true).unwrap(), AlDia::Aplazado) {
            hecho = true;
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(hecho);
    let chat = chats_por_ficha(&d)[&ficha].clone();
    let guardados = doble
        .resumenes_guardados(&ficha)
        .expect("la sombra sirve la ficha");
    assert_eq!(guardados.len(), 2);
    let d2 = doble.clone();
    let con = DiscoPc::nuevo(&d).con_resumenes(Arc::new(move |f: &str| d2.resumenes_guardados(f)));
    let sin = DiscoPc::nuevo(&d);
    let a = |x: &DiscoPc| {
        x.apuntes(&chat)
            .unwrap()
            .into_iter()
            .map(|a| (a.sena, a.resumen))
            .collect::<Vec<_>>()
    };
    assert_eq!(a(&con), a(&sin));
    assert_eq!(a(&sin).len(), 2);
    // Alguien cambia una linea a mano: su huella ya no casa y se calcula.
    let ruta = doble.jsonl().ruta(&ficha);
    let texto = std::fs::read_to_string(&ruta)
        .unwrap()
        .replace("dos ñ", "DOS");
    std::fs::write(&ruta, texto).unwrap();
    let viejo = guardados.clone();
    let con = DiscoPc::nuevo(&d).con_resumenes(Arc::new(move |_: &str| Some(viejo.clone())));
    assert_eq!(a(&con), a(&sin));
}

/// La capacidad del marcador es la misma en el parser y en el saludo.
#[test]
fn marcas1_es_la_misma_en_el_marcador_y_en_el_saludo() {
    assert_eq!(
        pindesk_almacen::marcador::CAPACIDAD,
        pindesk_sincro::puerta_del_marcador::CAPACIDAD
    );
    assert!(pindesk_sincro::CAPACIDADES.contains(&pindesk_almacen::marcador::CAPACIDAD));
}
