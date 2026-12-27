//! **Cuanto tarda una vuelta con una red de verdad**: los dos «aparatos» por
//! un intermediario que retrasa cada sentido. No es de la bateria:
//! `cargo test --release --lib medir_la_vuelta -- --ignored --nocapture`.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::{Duration, Instant};

use super::*;

/// Un intermediario hacia `puerto` que entrega cada cosa `retraso` despues.
fn intermediario(puerto: u16, retraso: Duration) -> u16 {
    let l = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let mio = l.local_addr().unwrap().port();
    std::thread::spawn(move || {
        let (a, _) = l.accept().unwrap();
        let b = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        for (mut de, mut hacia) in [
            (a.try_clone().unwrap(), b.try_clone().unwrap()),
            (b, a),
        ] {
            de.set_nodelay(true).unwrap();
            let (tx, rx) = std::sync::mpsc::sync_channel::<(Instant, Vec<u8>)>(256);
            std::thread::spawn(move || {
                let mut buf = vec![0u8; 64 << 10];
                while let Ok(n) = de.read(&mut buf) {
                    if n == 0 || tx.send((Instant::now() + retraso, buf[..n].to_vec())).is_err() {
                        break;
                    }
                }
            });
            std::thread::spawn(move || {
                for (cuando, d) in rx {
                    std::thread::sleep(cuando.saturating_duration_since(Instant::now()));
                    if hacia.write_all(&d).is_err() {
                        break;
                    }
                }
                let _ = hacia.shutdown(std::net::Shutdown::Both);
            });
        }
    });
    mio
}

/// Una vuelta de `tel` a `tab`, con lo que tardo hasta cada hito.
fn vuelta(p: &Par, retraso: Duration, de_uno_en_uno: bool) -> (f64, Vec<(protocolo::Hito, f64)>, String) {
    let escucha = TcpListener::bind(("127.0.0.1", 0)).unwrap();
    let puerto = intermediario(escucha.local_addr().unwrap().port(), retraso);
    std::thread::scope(|h| {
        h.spawn(|| {
            let (flujo, _) = escucha.accept().unwrap();
            flujo.set_nodelay(true).unwrap();
            let r = Respondedor {
                disco: &p.tab,
                estado: &|_| {},
                ahora: &|| p.reloj.ahora(),
                mi_puerto: 0,
                al_saludar: &|_, _| {},
                suelto: None,
            };
            r.atender_con(flujo, [7u8; 32], None, &crate::CAPACIDADES).unwrap();
        });
        let t = Instant::now();
        let flujo = TcpStream::connect(("127.0.0.1", puerto)).unwrap();
        flujo.set_nodelay(true).unwrap();
        let hitos = std::cell::RefCell::new(Vec::new());
        let mut s =
            Sesion::conectar(flujo, &p.tel, false, None, || p.reloj.ahora(), 0, [3u8; 32]).unwrap();
        s.de_uno_en_uno = de_uno_en_uno;
        let hs = &hitos;
        s.al_hito = Some(Box::new(move |h| hs.borrow_mut().push((h, t.elapsed().as_secs_f64()))));
        let mut hecho = Hecho::default();
        crate::vuelta::una(&mut s, None, &mut hecho, "", &|| p.reloj.ahora(), &mut |_| {}).unwrap();
        let tardo = t.elapsed().as_secs_f64();
        let fases: Vec<String> = crate::medidas::Fase::TODAS
            .iter()
            .map(|f| format!("{} {}", f.clave(), s.medidas.ms(*f)))
            .collect();
        drop(s);
        (tardo, hitos.into_inner(), fases.join(" · "))
    })
}

#[test]
#[ignore = "es para medir"]
fn medir_la_vuelta() {
    let retraso = Duration::from_millis(
        std::env::var("RETRASO").ok().and_then(|x| x.parse().ok()).unwrap_or(5),
    );
    for de_uno_en_uno in [true, false] {
        let p = montar(&format!("medir-{de_uno_en_uno}"));
        p.emparejar();
        for c in 0..27 {
            let id = format!("c{c}");
            proyecto(&p.tab, &id, &format!("Chat {c}"));
            for m in 0..12 {
                let (mid, texto) = (format!("m{c}-{m}"), format!("mensaje {m}"));
                mensaje(&p.tab, &p.reloj, Nuevo { proyecto: Some(&id), ..nota(&mid, &texto) });
            }
            if c == 20 {
                mensaje(
                    &p.tab,
                    &p.reloj,
                    Nuevo {
                        clase: "MINIAPP",
                        proyecto: Some(&id),
                        miniapp: Some("tareas"),
                        ..nota("tareas", "Obra\n- [ ] cemento")
                    },
                );
            }
        }
        for f in 0..300 {
            let (id, rel) = (format!("f{f}"), format!("guardados/foto{f}.jpg"));
            binario(&p.tab, &rel, 60_000, f);
            mensaje(
                &p.tab,
                &p.reloj,
                Nuevo {
                    clase: "IMAGEN",
                    ruta: Some(p.tab.absoluta(&rel)),
                    ..nota(&id, "")
                },
            );
        }
        for que in ["primera", "sin cambios"] {
            let (t, hitos, fases) = vuelta(&p, retraso, de_uno_en_uno);
            println!("== {} · {que}: {t:.2} s · {hitos:.2?} · {fases}", if de_uno_en_uno { "de una en una" } else { "seguidas" });
        }
        p.tel.diario().cambiar_cursores("id-tab", |mut c| {
            c.verificado -= diario::VERIFICAR_CADA_MS;
            c
        });
        mensaje(&p.tab, &p.reloj, nota("nuevo", "uno nuevo"));
        let (t, hitos, fases) = vuelta(&p, retraso, de_uno_en_uno);
        println!("== uno nuevo y verificar: {t:.2} s · {hitos:.2?} · {fases}");
    }
}
