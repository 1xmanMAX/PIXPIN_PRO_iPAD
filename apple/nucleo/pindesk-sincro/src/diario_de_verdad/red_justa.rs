//! **Las tandas de seguido con una red justa** y la verificacion del final
//! (27-dic-2026, `MuchasFotosConElPcTest.kt` y `VerificacionAlFinalTest.kt`
//! de Android 8668cdeb).

use super::*;
use crate::lectura_por_delante::tubo;

fn foto(p: &Par, d: &DiscoAndroid, rel: &str, bytes: usize, semilla: u64) {
    binario(d, rel, bytes, semilla);
    mensaje(
        d,
        &p.reloj,
        Nuevo {
            clase: "IMAGEN",
            ruta: Some(d.absoluta(rel)),
            ..nota(rel, "")
        },
    );
}

/// Una vuelta de `tel` a `tab` por un camino donde caben `cabe` bytes.
fn una_vuelta(p: &Par, cabe: usize, al_hito: &dyn Fn(protocolo::Hito)) -> Hecho {
    let (dirige, responde) = tubo::par(cabe);
    std::thread::scope(|h| {
        h.spawn(|| {
            let r = Respondedor {
                disco: &p.tab,
                estado: &|_| {},
                ahora: &|| p.reloj.ahora(),
                mi_puerto: 0,
                al_saludar: &|_, _| {},
                suelto: None,
            };
            let _ = r.atender_con(responde, [7u8; 32], None, &crate::CAPACIDADES);
        });
        let reloj = || p.reloj.ahora();
        let mut s = Sesion::conectar(dirige, &p.tel, false, None, reloj, 0, [3u8; 32]).unwrap();
        s.al_hito = Some(Box::new(al_hito));
        let mut hecho = Hecho::default();
        crate::vuelta::una(&mut s, None, &mut hecho, "", &reloj, &mut |_| {}).unwrap();
        hecho
    })
}

#[test]
fn muchas_fotos_en_los_dos_sentidos_no_dejan_a_nadie_esperando() {
    let p = montar("red-justa");
    p.emparejar();
    // Alternadas, para que caigan en las mismas tandas.
    for n in 0..24u64 {
        foto(&p, &p.tel, &format!("guardados/de-tel-{n}.jpg"), 60_000, n);
        foto(
            &p,
            &p.tab,
            &format!("guardados/de-tab-{n}.jpg"),
            60_000,
            100 + n,
        );
    }
    // Por el camino caben 64 KB en cada sentido.
    let hecho = una_vuelta(&p, 64 << 10, &|_| {});
    assert!(hecho.saltados.is_empty(), "{:?}", hecho.saltados);
    for n in 0..24 {
        for rel in [
            format!("guardados/de-tel-{n}.jpg"),
            format!("guardados/de-tab-{n}.jpg"),
        ] {
            let de = |d: &DiscoAndroid| std::fs::read(d.raiz().join(&rel)).ok();
            assert!(de(&p.tel).is_some() && de(&p.tel) == de(&p.tab), "{rel}");
        }
    }
}

#[test]
fn un_proyecto_borrado_mientras_se_verifica_no_vuelve() {
    for borra_quien_dirige in [true, false] {
        let p = montar(&format!("borrado-al-verificar-{borra_quien_dirige}"));
        p.emparejar();
        for c in ["obra", "otra"] {
            proyecto(&p.tel, c, c);
            mensaje(
                &p.tel,
                &p.reloj,
                Nuevo {
                    proyecto: Some(c),
                    ..nota(&format!("m-{c}"), "hola")
                },
            );
        }
        let vuelta = |borrar: bool| {
            una_vuelta(&p, 1 << 20, &|h| {
                // Con los mensajes ya pasados, antes de verificar.
                if borrar && h == protocolo::Hito::Mensajes {
                    let (d, yo) = if borra_quien_dirige {
                        (&p.tel, "id-tel")
                    } else {
                        (&p.tab, "id-tab")
                    };
                    d.borrar_chat("obra", "a mano", p.reloj.tic(), yo).unwrap();
                }
            })
        };
        vuelta(false);
        // Toca verificar, y hay algo nuevo para que se avise del hito.
        p.tel.diario().cambiar_cursores("id-tab", |mut c| {
            c.verificado -= diario::VERIFICAR_CADA_MS;
            c
        });
        mensaje(&p.tel, &p.reloj, nota("nuevo", "uno nuevo"));
        let antes = p.tel.diario().cursores("id-tab").verificado;
        vuelta(true);
        let despues = p.tel.diario().cursores("id-tab").verificado;
        assert!(despues > antes, "se verifico");
        let hay = |d: &DiscoAndroid| d.chats().unwrap().iter().any(|c| c.id == "obra");
        let quien = if borra_quien_dirige { &p.tel } else { &p.tab };
        assert!(!hay(quien), "lo borrado no vuelve");
        // Y la vuelta siguiente lo borra tambien en el otro.
        vuelta(false);
        assert!(!hay(&p.tel) && !hay(&p.tab));
        assert!(p.tab.chats().unwrap().iter().any(|c| c.id == "otra"));
    }
}

/// Paso, se corto antes de cerrar el chat y su dueno lo retoco antes de volver
/// a conectar: gana lo retocado (`RevisionSincroRapidaTest.kt`, Android
/// 744455ab).
#[test]
fn lo_que_se_retoca_entre_el_corte_y_la_reconexion_no_lo_pisa_lo_que_ya_paso() {
    let p = montar("retocado-tras-corte");
    p.emparejar();
    mensaje(&p.tab, &p.reloj, nota("n1", "primera"));
    let texto = |d: &DiscoAndroid| {
        d.leer_mensajes()
            .iter()
            .find(|m| kotlin::cadena(m, "id") == Some("n1"))
            .and_then(|m| kotlin::cadena(m, "texto").map(str::to_string))
    };
    let conectar = |cortes: &mut crate::tras_corte::Cortes, cortar: bool| {
        let enchufe = std::sync::Mutex::new(None);
        let como = Como {
            enchufe: Some(&enchufe),
            ..Como::default()
        };
        let mut pasados = Default::default();
        let r = conectado(&p.tel, &p.tab, false, None, &p.reloj, como, |s| {
            s.pasados = cortes.pasados.clone();
            let mut hecho = Hecho::default();
            let r = if cortar {
                // Los mensajes pasan y, al ir a cerrar, no hay conexion.
                let chat = disco::GENERAL;
                let prep = s.preparar(chat)?;
                s.aplicar(&prep, &mut hecho)?;
                let f: std::sync::MutexGuard<'_, Option<TcpStream>> = enchufe.lock().unwrap();
                f.as_ref().unwrap().shutdown(Shutdown::Both).unwrap();
                s.cerrar(&prep, p.reloj.ahora())
            } else {
                let ahora = || p.reloj.ahora();
                crate::vuelta::una(s, None, &mut hecho, "", &ahora, &mut |_| {}).map(|_| ())
            };
            pasados = std::mem::take(&mut s.pasados);
            r
        });
        cortes.pasados = pasados;
        r
    };
    let mut cortes = crate::tras_corte::Cortes::default();
    assert!(conectar(&mut cortes, true).is_err());
    assert_eq!(texto(&p.tel).as_deref(), Some("primera"));
    assert!(!cortes.pasados.is_empty(), "se sabe lo que paso");
    // Se retoca en la tableta con el reloj atrasado: por la fecha perderia.
    let mut m = p
        .tab
        .leer_mensajes()
        .into_iter()
        .find(|m| kotlin::cadena(m, "id") == Some("n1"))
        .unwrap()
        .a_valor();
    m["texto"] = json!("segunda");
    m["tocado"] = json!(1);
    p.tab
        .aplicar_mensajes(disco::GENERAL, &[m.to_string()], &[], p.reloj.tic())
        .unwrap();
    assert_eq!(texto(&p.tab).as_deref(), Some("segunda"));
    conectar(&mut cortes, false).unwrap();
    assert_eq!(texto(&p.tel).as_deref(), Some("segunda"));
    assert_eq!(texto(&p.tab).as_deref(), Some("segunda"));
    assert!(cortes.pasados.is_empty(), "ya esta en lo acordado");
}
