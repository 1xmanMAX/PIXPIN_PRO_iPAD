//! **La habla doble no mueve el retardo**: con el usuario hablando encima varios segundos, la medida del retardo se
//! ensucia con su voz (sale uno o dos bloques más tarde); el cancelador no debe reiniciar por eso un filtro que iba bien
//! (antes lo hacía y el eco volvía de golpe en plena habla doble). Como en el teléfono: trozos de 100 ms, 40 ms de
//! retardo al empezar.

mod comun;
use comun::*;
use eco_de_voz::{Cancelador, Config};

#[test]
fn la_habla_doble_no_reinicia_el_filtro() {
    let v = voz(11, 14.0, 190.0, -18.0);
    let eco = convolucion(&v.pcm, &sala(7, 1600, 1200, 0.2, -6.0));
    let r = ruido(5, eco.len(), -66.0);
    let u = voz(23, 4.0, 120.0, -26.0);
    let mut mic: Vec<f32> = eco.iter().zip(&r).map(|(a, b)| a + b).collect();
    for (k, x) in u.pcm.iter().enumerate() {
        mic[7 * HZ + k] += x;
    }
    let mut c = Cancelador::nuevo(Config { retardo_inicial_ms: 40, ..Config::default() }).unwrap();
    let m = a_i16(&mic);
    let rr = a_i16(&v.pcm);
    let mut out = vec![0i16; m.len()];
    let mut antes = None;
    for k in 0..m.len() / 1600 {
        let (a, b) = (k * 1600, (k + 1) * 1600);
        c.procesar(&m[a..b], Some(&rr[a..b]), &mut out[a..b]);
        if b == 7 * HZ {
            antes = Some(c.estadisticas());
        }
    }
    let (antes, despues) = (antes.unwrap(), c.estadisticas());
    eprintln!("antes de la habla doble: retardo {} ms, {} reinicios; después: {} ms, {} reinicios, ERLE {:.0} dB", antes.retardo_ms, antes.reinicios, despues.retardo_ms, despues.reinicios, despues.erle_total_db);
    assert_eq!(antes.reinicios, despues.reinicios, "reinició en la habla doble");
    assert_eq!(antes.retardo_ms, despues.retardo_ms);
    assert!(despues.erle_total_db > 25.0);
}
