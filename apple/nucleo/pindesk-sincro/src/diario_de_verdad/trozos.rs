//! **La sincronizacion por trozos, de verdad** (`trozos1`, 10-dic-2026):
//! dos «aparatos» por un socket con el protocolo y el cifrado de verdad,
//! como `SincroPorTrozosTest.kt` de Android. Ida y vuelta, reanudar tras un
//! corte en los dos sentidos, trozos estropeados, sin sitio, la cola y lo
//! urgente, las previas y un aparato sin trozos.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::*;
use crate::protocolo::gancho_de_trozos as gancho;
use crate::trozos;

/// Lo que dice saber un aparato de antes de los trozos.
fn sin_trozos() -> Vec<&'static str> {
    crate::CAPACIDADES
        .iter()
        .copied()
        .filter(|c| *c != crate::TROZOS)
        .collect()
}

fn adjunto(p: &Par, d: &DiscoAndroid, id: &str, rel: &str, bytes: usize, semilla: u64) -> Vec<u8> {
    let datos = binario(d, rel, bytes, semilla);
    mensaje(
        d,
        &p.reloj,
        Nuevo {
            clase: "ARCHIVO",
            ruta: Some(d.absoluta(rel)),
            ..nota(id, "")
        },
    );
    datos
}

/// Lo hecho, lo enviado y la bitacora de los trozos.
type Oida = (Hecho, u64, Vec<String>);

/// Una vuelta de `desde` a `hacia`, con lo que oyo quien responde y la
/// bitacora de los trozos.
fn vuelta_oyendo(
    p: &Par,
    desde: &DiscoAndroid,
    hacia: &DiscoAndroid,
    como: Como<'_>,
) -> (Resultado<Oida>, Vec<String>) {
    conectado_oyendo(desde, hacia, false, None, &p.reloj, como, |s| {
        let mut hecho = Hecho::default();
        crate::vuelta::una(s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {})?;
        Ok((hecho, s.enviados(), s.bitacora_de_trozos().to_vec()))
    })
}

fn oyo(oido: &[String], t: &str) -> bool {
    oido.iter()
        .any(|x| x.split_whitespace().next() == Some(t) || x.starts_with(t))
}

#[test]
fn ida_y_vuelta_por_trozos_en_los_dos_sentidos() {
    let p = montar("trozos-ida-vuelta");
    p.emparejar();
    let video = adjunto(&p, &p.tel, "v1", "guardados/ida.mp4", 1_500_000, 3);
    let foto = adjunto(&p, &p.tel, "f1", "guardados/ida.jpg", 70_000, 4);
    let (r, oido) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    let (hecho, _, bitacora) = r.unwrap();
    assert!(hecho.saltados.is_empty(), "{:?}", hecho.saltados);
    assert_eq!(
        std::fs::read(p.tab.raiz().join("guardados/ida.mp4")).unwrap(),
        video
    );
    assert_eq!(
        std::fs::read(p.tab.raiz().join("guardados/ida.jpg")).unwrap(),
        foto
    );
    assert!(
        oyo(&oido, trozos::PON) && oyo(&oido, trozos::VAN) && oyo(&oido, trozos::FIN),
        "{oido:?}"
    );
    assert!(!oido.iter().any(|x| x.starts_with("pon ")), "{oido:?}");
    // Primero todos los manifiestos y luego los originales.
    let ultimo_manifiesto = bitacora
        .iter()
        .rposition(|x| x.ends_with(" manifiesto"))
        .unwrap();
    let primer_trozo = bitacora.iter().position(|x| x.contains(" trozo ")).unwrap();
    assert!(ultimo_manifiesto < primer_trozo, "{bitacora:?}");
    // Nada a medias se queda en disco.
    assert!(trozos::hueco(&p.tab.raiz(), "guardados/ida.mp4").is_none());

    // Y al reves: lo nuevo de la tableta se trae.
    let vuelta = adjunto(&p, &p.tab, "v2", "guardados/vuelta.mp4", 900_000, 5);
    let (r, oido) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    r.unwrap();
    assert_eq!(
        std::fs::read(p.tel.raiz().join("guardados/vuelta.mp4")).unwrap(),
        vuelta
    );
    assert!(
        oyo(&oido, trozos::DAME) && oyo(&oido, trozos::PIDE),
        "{oido:?}"
    );
    assert!(!oido.iter().any(|x| x.starts_with("dame ")), "{oido:?}");
    // Y una vuelta mas no mueve nada.
    let (r, oido) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    r.unwrap();
    assert!(!oido.iter().any(|x| x.starts_with("trozos_")), "{oido:?}");
}

#[test]
fn con_un_movil_sin_trozos_todo_va_como_siempre() {
    let p = montar("trozos-de-antes");
    p.emparejar();
    let antes = sin_trozos();
    for (n, como) in [
        Como {
            caps_responde: &antes,
            ..Como::default()
        },
        Como {
            caps_dirige: &antes,
            ..Como::default()
        },
    ]
    .into_iter()
    .enumerate()
    {
        let rel = format!("guardados/antes-{n}.mp4");
        let video = adjunto(&p, &p.tel, &format!("v{n}"), &rel, 800_000, 6 + n as u64);
        let (r, oido) = vuelta_oyendo(&p, &p.tel, &p.tab, como);
        r.unwrap();
        assert!(!oido.iter().any(|x| x.starts_with("trozos_")), "{oido:?}");
        assert!(oido.iter().any(|x| x.starts_with("pon ")), "{oido:?}");
        assert_eq!(std::fs::read(p.tab.raiz().join(&rel)).unwrap(), video);
    }
}

#[test]
fn cortada_a_mitad_se_reanuda_desde_los_trozos_confirmados_al_mandar() {
    let p = montar("trozos-reanudar-mandar");
    p.emparejar();
    let datos = adjunto(&p, &p.tel, "v1", "guardados/corte.mp4", 4 << 20, 7);
    let cortada = p.vuelta_de(
        &p.tel,
        &p.tab,
        Como {
            cortar_dirige_tras: Some((5 << 20) / 2),
            ..Como::default()
        },
    );
    assert!(cortada.is_err(), "tenia que cortarse");
    assert!(!p.tab.raiz().join("guardados/corte.mp4").exists());
    let h = trozos::hueco(&p.tab.raiz(), "guardados/corte.mp4").expect("algo a medias");
    assert!(h.confirmados > 0 && h.confirmados < h.trozos, "{h:?}");
    let v = p.vuelta();
    assert_eq!(
        std::fs::read(p.tab.raiz().join("guardados/corte.mp4")).unwrap(),
        datos
    );
    assert!(
        v.hecho.ahorrados >= h.llegados,
        "{} < {}",
        v.hecho.ahorrados,
        h.llegados
    );
    assert!(
        v.enviados < (4 << 20) - h.llegados as u64 / 2,
        "{}",
        v.enviados
    );
    assert!(trozos::hueco(&p.tab.raiz(), "guardados/corte.mp4").is_none());
}

/// Con la ventana ya crecida, un corte a mitad de ella no tira lo llegado:
/// quien recibe confirma los trozos enteros que tenia, en los dos sentidos.
#[test]
fn un_corte_a_mitad_de_una_ventana_grande_no_pierde_lo_llegado() {
    let p = montar("trozos-ventana-grande");
    p.emparejar();
    // Ventanas de 2, 4, 8 y 16 MB: a los 25 va por la ultima, que empieza
    // en 14.
    let corte = Some(25u64 << 20);
    let ida = adjunto(&p, &p.tel, "v1", "guardados/gi.mp4", 32 << 20, 11);
    let como = Como {
        cortar_dirige_tras: corte,
        ..Como::default()
    };
    assert!(p.vuelta_de(&p.tel, &p.tab, como).is_err());
    let h = trozos::hueco(&p.tab.raiz(), "guardados/gi.mp4").expect("algo a medias");
    assert!(h.llegados >= 24 << 20, "{h:?}");
    p.vuelta();
    assert!(std::fs::read(p.tab.raiz().join("guardados/gi.mp4")).unwrap() == ida);

    let vuelta = adjunto(&p, &p.tab, "v2", "guardados/gv.mp4", 32 << 20, 12);
    let como = Como {
        cortar_responde_tras: corte,
        ..Como::default()
    };
    assert!(p.vuelta_de(&p.tel, &p.tab, como).is_err());
    let h = trozos::hueco(&p.tel.raiz(), "guardados/gv.mp4").expect("algo a medias");
    assert!(h.llegados >= 24 << 20, "{h:?}");
    p.vuelta();
    assert!(std::fs::read(p.tel.raiz().join("guardados/gv.mp4")).unwrap() == vuelta);
}

#[test]
fn cortada_a_mitad_se_reanuda_desde_los_trozos_confirmados_al_traer() {
    let p = montar("trozos-reanudar-traer");
    p.emparejar();
    let datos = adjunto(&p, &p.tab, "v1", "guardados/corte.m4a", 4 << 20, 8);
    let cortada = p.vuelta_de(
        &p.tel,
        &p.tab,
        Como {
            cortar_responde_tras: Some((5 << 20) / 2),
            ..Como::default()
        },
    );
    assert!(cortada.is_err(), "tenia que cortarse");
    let h = trozos::hueco(&p.tel.raiz(), "guardados/corte.m4a").expect("algo a medias");
    assert!(h.confirmados > 0 && h.confirmados < h.trozos, "{h:?}");
    let v = p.vuelta();
    assert_eq!(
        std::fs::read(p.tel.raiz().join("guardados/corte.m4a")).unwrap(),
        datos
    );
    assert!(v.hecho.ahorrados >= h.llegados);
    assert!(v.bytes < (4 << 20) - h.llegados as u64 / 2, "{}", v.bytes);
}

#[test]
fn un_trozo_estropeado_se_repite_solo_el_y_si_sigue_mal_se_deja() {
    let p = montar("trozos-hash");
    p.emparejar();
    // Mandar: el trozo 1 sale estropeado la primera vez.
    let datos = adjunto(&p, &p.tel, "v1", "guardados/hash-ida.mp4", 1_600_000, 9);
    let veces = Arc::new(AtomicUsize::new(0));
    let v2 = veces.clone();
    gancho::poner(
        "guardados/hash-ida.mp4",
        Box::new(move |i, d| {
            if i == 1 && v2.fetch_add(1, Ordering::SeqCst) == 0 {
                d[10] ^= 0xff;
            }
        }),
    );
    let (r, _) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    gancho::quitar("guardados/hash-ida.mp4");
    let (hecho, _, bitacora) = r.unwrap();
    assert!(hecho.saltados.is_empty());
    assert!(
        bitacora
            .iter()
            .any(|x| x == "guardados/hash-ida.mp4 malo 1"),
        "{bitacora:?}"
    );
    assert_eq!(
        bitacora.iter().filter(|x| x.ends_with(" trozo 0")).count(),
        1,
        "{bitacora:?}"
    );
    assert_eq!(
        std::fs::read(p.tab.raiz().join("guardados/hash-ida.mp4")).unwrap(),
        datos
    );

    // Traer: el trozo 2 llega siempre mal: tras los reintentos se deja.
    adjunto(&p, &p.tab, "v2", "guardados/hash-vuelta.mp4", 1_600_000, 10);
    gancho::poner(
        "guardados/hash-vuelta.mp4",
        Box::new(|i, d| {
            if i == 2 {
                d[0] ^= 1;
            }
        }),
    );
    let (r, _) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    gancho::quitar("guardados/hash-vuelta.mp4");
    let (hecho, _, bitacora) = r.unwrap();
    assert_eq!(hecho.saltados.len(), 1, "{:?}", hecho.saltados);
    let malos = bitacora
        .iter()
        .filter(|x| *x == "guardados/hash-vuelta.mp4 malo 2")
        .count();
    assert_eq!(malos, 4, "{bitacora:?}");
    assert!(!p.tel.raiz().join("guardados/hash-vuelta.mp4").exists());
    // Lo bueno se queda para la vuelta siguiente, que ya lo trae entero.
    let h = trozos::hueco(&p.tel.raiz(), "guardados/hash-vuelta.mp4").unwrap();
    assert_eq!(h.confirmados, h.trozos - 1);
    let (r, _) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    let (hecho, _, bitacora) = r.unwrap();
    assert!(hecho.saltados.is_empty());
    assert_eq!(
        bitacora.iter().filter(|x| x.contains(" trozo ")).count(),
        1,
        "{bitacora:?}"
    );
    assert!(p.tel.raiz().join("guardados/hash-vuelta.mp4").exists());
}

#[test]
fn sin_sitio_al_traer_se_dice_y_no_se_pide_y_la_previa_ya_esta() {
    let p = montar("trozos-sin-sitio");
    p.emparejar();
    trozos::previas::poner_hacedor(Some(Box::new(|_, rel| {
        rel.ends_with("con-previa.jpg").then(|| b"PREVIA".to_vec())
    })));
    let foto = adjunto(&p, &p.tab, "f1", "guardados/con-previa.jpg", 300_000, 11);
    disco::fingir_espacio(&p.tel.raiz(), Some(1));
    let (r, oido) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    disco::fingir_espacio(&p.tel.raiz(), None);
    let (hecho, _, bitacora) = r.unwrap();
    assert!(hecho.sin_espacio);
    assert_eq!(hecho.saltados.len(), 1);
    assert!(
        bitacora
            .iter()
            .any(|x| x == "guardados/con-previa.jpg sin sitio"),
        "{bitacora:?}"
    );
    assert!(
        oyo(&oido, trozos::DAME) && !oyo(&oido, trozos::PIDE),
        "{oido:?}"
    );
    // La previa llego con el manifiesto, antes que el original.
    assert_eq!(
        trozos::previas::de(&p.tel.raiz(), "guardados/con-previa.jpg").as_deref(),
        Some(&b"PREVIA"[..])
    );
    // Con sitio, llega el original y la previa se va.
    p.vuelta();
    trozos::previas::poner_hacedor(None);
    assert_eq!(
        std::fs::read(p.tel.raiz().join("guardados/con-previa.jpg")).unwrap(),
        foto
    );
    assert!(trozos::previas::de(&p.tel.raiz(), "guardados/con-previa.jpg").is_none());

    // Y sin sitio alli al mandar: saltado, sin descuadrar nada.
    adjunto(
        &p,
        &p.tel,
        "f2",
        "guardados/sin-sitio-alli.jpg",
        300_000,
        12,
    );
    disco::fingir_espacio(&p.tab.raiz(), Some(1));
    let (r, oido) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    disco::fingir_espacio(&p.tab.raiz(), None);
    let (hecho, _, _) = r.unwrap();
    assert_eq!(hecho.saltados.len(), 1);
    assert!(
        oyo(&oido, trozos::PON) && !oyo(&oido, trozos::VAN),
        "{oido:?}"
    );
    assert!(!p.tab.raiz().join("guardados/sin-sitio-alli.jpg").exists());
    p.vuelta();
    assert!(p.tab.raiz().join("guardados/sin-sitio-alli.jpg").exists());
}

#[test]
fn lo_pequeno_adelanta_a_lo_grande_y_lo_pedido_pasa_delante() {
    let p = montar("trozos-prioridad");
    p.emparejar();
    let grande = adjunto(&p, &p.tel, "g1", "guardados/prio-grande.mp4", 21 << 20, 13);
    adjunto(&p, &p.tel, "a1", "guardados/prio-a.jpg", 1_200_000, 14);
    adjunto(&p, &p.tel, "b1", "guardados/prio-b.jpg", 1_200_000, 15);
    // Alguien esta mirando la b: que pase delante de la a.
    trozos::urgencias::pedir("guardados/prio-b.jpg");
    let (r, _) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    let (_, _, bitacora) = r.unwrap();
    let acabado = |rel: &str| {
        bitacora
            .iter()
            .position(|x| *x == format!("{rel} acabado"))
            .unwrap_or_else(|| panic!("{rel}: {bitacora:?}"))
    };
    assert!(
        acabado("guardados/prio-b.jpg") < acabado("guardados/prio-a.jpg"),
        "{bitacora:?}"
    );
    assert!(
        acabado("guardados/prio-a.jpg") < acabado("guardados/prio-grande.mp4"),
        "{bitacora:?}"
    );
    assert!(bitacora.iter().any(|x| x == "guardados/prio-b.jpg urgente"));
    assert_eq!(
        std::fs::read(p.tab.raiz().join("guardados/prio-grande.mp4")).unwrap(),
        grande
    );
}

#[test]
fn lo_que_una_pantalla_pide_a_mitad_de_las_fotos_no_espera_a_todas() {
    let p = montar("trozos-urgente-a-mitad");
    p.emparejar();
    for n in 0..60 {
        let rel = format!("guardados/mitad-{n}.jpg");
        adjunto(&p, &p.tab, &format!("m{n}"), &rel, 200_000, 200 + n);
    }
    let video = "guardados/mitad-clase.mp4";
    let datos = adjunto(&p, &p.tab, "clase", video, 3_000_000, 300);
    // Se abre cuando sale una de las primeras fotos.
    let alguna = Arc::new(AtomicUsize::new(0));
    for n in 0..60 {
        let cuantas = alguna.clone();
        gancho::poner(
            &format!("guardados/mitad-{n}.jpg"),
            Box::new(move |_, _| {
                if cuantas.fetch_add(1, Ordering::SeqCst) == 4 {
                    trozos::urgencias::pedir("guardados/mitad-clase.mp4");
                }
            }),
        );
    }
    let (r, _) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    for n in 0..60 {
        gancho::quitar(&format!("guardados/mitad-{n}.jpg"));
    }
    let (hecho, _, bitacora) = r.unwrap();
    assert!(hecho.saltados.is_empty(), "{:?}", hecho.saltados);
    let acabados: Vec<&String> = bitacora
        .iter()
        .filter(|x| x.ends_with(" acabado"))
        .collect();
    let donde = acabados.iter().position(|x| x.starts_with(video)).unwrap();
    assert_eq!(acabados.len(), 61);
    assert!((4..40).contains(&donde), "{donde}: {bitacora:?}");
    assert_eq!(std::fs::read(p.tel.raiz().join(video)).unwrap(), datos);
}

/// **Un archivo que corta la conexion no tumba la vuelta**
/// ([`crate::tras_corte`], 27-dic-2026): se vuelve a conectar, se aparta y
/// lo demas llega entero. Es el bucle de `Nucleo::vuelta_con`.
#[test]
fn un_archivo_que_corta_se_aparta_y_llega_lo_demas() {
    let p = montar("trozos-tras-corte");
    p.emparejar();
    adjunto(&p, &p.tab, "a1", "guardados/corta.jpg", 70_000, 5);
    let bueno = adjunto(&p, &p.tab, "b1", "guardados/pasa.jpg", 90_000, 6);
    let enchufe: Arc<std::sync::Mutex<Option<std::net::TcpStream>>> = Arc::default();
    let e = enchufe.clone();
    gancho::poner(
        "guardados/corta.jpg",
        Box::new(move |_, _| {
            if let Some(f) = e.lock().unwrap().as_ref() {
                let _ = f.shutdown(std::net::Shutdown::Both);
            }
        }),
    );
    let mut cortes = crate::tras_corte::Cortes::default();
    let mut conexiones = 0;
    let fin = loop {
        conexiones += 1;
        let en_curso = std::cell::RefCell::new(crate::tras_corte::EnCurso::default());
        let como = Como { enchufe: Some(&enchufe), ..Como::default() };
        let r = conectado(&p.tel, &p.tab, false, None, &p.reloj, como, |s| {
            s.apartado = cortes.apartado.clone();
            s.de_uno_en_uno = cortes.hubo();
            let mut hecho = Hecho::default();
            let r = crate::vuelta::una(s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {});
            *en_curso.borrow_mut() = s.en_curso.clone();
            r.map(|_| ())
        });
        match r {
            Err(e) if e.es_corte() && cortes.apuntar(&en_curso.borrow()) => continue,
            r => break r,
        }
    };
    gancho::quitar("guardados/corta.jpg");
    fin.unwrap();
    // Corta, corta otra vez y a la tercera va. El primer corte llega con
    // varias peticiones por delante, y segun el sistema se le achaca a la de
    // al lado: entonces hace falta una mas.
    assert!((3..=4).contains(&conexiones), "{conexiones} conexiones");
    assert_eq!(std::fs::read(p.tel.raiz().join("guardados/pasa.jpg")).unwrap(), bueno);
    assert!(!p.tel.raiz().join("guardados/corta.jpg").exists());
    let aviso = cortes.aviso("Tableta", &|c| c.into()).unwrap();
    assert!(aviso.contains("corta.jpg") && !aviso.contains("pasa.jpg"), "{aviso}");
    // Y cuando el otro ya puede, en la vuelta siguiente llega.
    let (r, _) = vuelta_oyendo(&p, &p.tel, &p.tab, Como::default());
    r.unwrap();
    assert!(p.tel.raiz().join("guardados/corta.jpg").exists());
}
