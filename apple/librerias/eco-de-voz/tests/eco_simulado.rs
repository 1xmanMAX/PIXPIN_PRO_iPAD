//! **El cancelador con eco simulado**: la voz del agente (sintética) por una sala de mentira (retardo, camino directo,
//! reverberación), con ruido y, a ratos, la voz del usuario encima. Se mide el ERLE (cuánto baja el eco) y que la voz
//! del usuario sobreviva. Los números medidos se imprimen (`cargo test --release -- --nocapture`).

mod comun;

use comun::*;
use eco_de_voz::{Cancelador, Config, Supresion};

/// El retardo de la salida y la entrada del aparato, más el aire (100 ms).
const RETARDO: usize = 1600;

struct Escena {
    referencia: Vec<f32>,
    eco: Vec<f32>,
    cercana: Voz,
    ruido: Vec<f32>,
}

impl Escena {
    fn mic(&self) -> Vec<f32> {
        (0..self.eco.len()).map(|i| self.eco[i] + self.cercana.pcm.get(i).copied().unwrap_or(0.0) + self.ruido[i]).collect()
    }
}

/// El agente habla `segundos`; el usuario, entre `desde` y `hasta` (s), si se pide.
fn escena(segundos: f32, usuario: Option<(f32, f32)>, retardo: usize, eco_db: f32, alinealidad: bool) -> Escena {
    let agente = voz(11, segundos, 190.0, -18.0);
    let n = agente.pcm.len();
    let h = sala(7, retardo, 1800, 0.25, eco_db);
    let altavoz: Vec<f32> = if alinealidad {
        // El altavoz pequeño de un teléfono: se satura un poco con lo fuerte.
        agente.pcm.iter().map(|&v| (2.5 * v).tanh() / 2.5).collect()
    } else {
        agente.pcm.clone()
    };
    let eco = convolucion(&altavoz, &h);
    let mut cercana = Voz { pcm: vec![0.0; n], activa: vec![false; n] };
    if let Some((a, b)) = usuario {
        let u = voz(23, b - a, 120.0, -26.0);
        let i0 = (a * HZ as f32) as usize;
        for (k, (&v, &on)) in u.pcm.iter().zip(&u.activa).enumerate() {
            if i0 + k < n {
                cercana.pcm[i0 + k] = v;
                cercana.activa[i0 + k] = on;
            }
        }
    }
    Escena { referencia: agente.pcm, eco, cercana, ruido: ruido(5, n, -66.0) }
}

/// El ERLE (dB) de `limpio` frente a `mic` en `desde..hasta` s, donde suena el eco y el usuario calla.
fn erle(e: &Escena, mic: &[f32], limpio: &[f32], desde: f32, hasta: f32) -> f64 {
    let a = (desde * HZ as f32) as usize;
    let b = (hasta * HZ as f32) as usize;
    // Las muestras con eco de verdad (la envolvente del eco por encima del ruido) y sin el usuario.
    let suena: Vec<bool> = {
        let w = 160;
        let mut s = vec![false; e.eco.len()];
        for t in (0..e.eco.len()).step_by(w) {
            let en: f32 = e.eco[t..(t + w).min(e.eco.len())].iter().map(|v| v * v).sum::<f32>() / w as f32;
            let on = en > 1e-5 && !e.cercana.activa[t..(t + w).min(e.eco.len())].iter().any(|&v| v);
            s[t..(t + w).min(e.eco.len())].iter_mut().for_each(|v| *v = on);
        }
        s
    };
    db(energia(mic, a, b, |i| suena[i]), energia(limpio, a, b, |i| suena[i]))
}

#[test]
fn erle_con_solo_el_agente_hablando() {
    let e = escena(14.0, None, RETARDO, -6.0, false);
    let mic = e.mic();
    let mut c = Cancelador::nuevo(Config::default()).unwrap();
    let limpio = procesar(&mut c, &mic, &e.referencia, 1600);
    let s = c.estadisticas();
    let medido = erle(&e, &mic, &limpio, 4.0, 14.0);
    eprintln!("solo eco: ERLE medido {medido:.1} dB · el suyo: lineal {:.1} dB, total {:.1} dB · retardo {} ms (medido: {}) · fuga {:.4} · copias {} reinicios {}",
        s.erle_db, s.erle_total_db, s.retardo_ms, s.retardo_medido, s.fuga, s.copias, s.reinicios);
    assert!(s.retardo_medido, "no midió el retardo");
    assert!(medido > 30.0, "el eco solo baja {medido:.1} dB");
    // Lo que dice de sí mismo (de los últimos bloques) también lo ve.
    assert!(s.erle_total_db > 25.0 && s.erle_db > 20.0, "dice {} y {}", s.erle_db, s.erle_total_db);
}

#[test]
fn erle_solo_con_el_filtro_lineal() {
    let e = escena(14.0, None, RETARDO, -6.0, false);
    let mic = e.mic();
    let mut c = Cancelador::nuevo(Config { supresion: Supresion::Ninguna, ruido: false, ..Config::default() }).unwrap();
    let limpio = procesar(&mut c, &mic, &e.referencia, 1600);
    let medido = erle(&e, &mic, &limpio, 4.0, 14.0);
    eprintln!("filtro lineal solo: ERLE {medido:.1} dB (el suyo {:.1} dB)", c.estadisticas().erle_db);
    assert!(medido > 22.0, "el filtro lineal solo quita {medido:.1} dB");
}

#[test]
fn la_voz_del_usuario_sobrevive_a_la_habla_doble() {
    // El agente habla 16 s; el usuario le habla encima de 7 a 12 s (más bajo que el eco: el peor caso).
    let e = escena(16.0, Some((7.0, 12.0)), RETARDO, -6.0, false);
    let mic = e.mic();
    let mut c = Cancelador::nuevo(Config::default()).unwrap();
    let limpio = procesar(&mut c, &mic, &e.referencia, 1600);
    let a = 7 * HZ;
    let b = 12 * HZ;
    let on = |i: usize| e.cercana.activa[i];
    let cercana = energia(&e.cercana.pcm, a, b, on);
    let salida = energia(&limpio, a, b, on);
    // Lo que no es la voz del usuario en la salida (eco que queda y lo que el supresor le quitó).
    let resto: f64 = (a..b).filter(|&i| on(i)).map(|i| ((limpio[i] - e.cercana.pcm[i]) as f64).powi(2)).sum();
    let antes: f64 = (a..b).filter(|&i| on(i)).map(|i| ((mic[i] - e.cercana.pcm[i]) as f64).powi(2)).sum();
    let nivel = db(salida, cercana);
    let snr_antes = db(cercana, antes);
    let snr_despues = db(cercana, resto);
    // Y el eco, después de la habla doble (el filtro no se estropeó).
    let erle_despues = erle(&e, &mic, &limpio, 12.5, 16.0);
    eprintln!("habla doble: la voz del usuario sale a {nivel:.1} dB de la suya; voz/resto {snr_antes:.1} dB → {snr_despues:.1} dB; ERLE tras la habla doble {erle_despues:.1} dB");
    assert!(nivel > -4.0 && nivel < 2.0, "la voz del usuario cambia {nivel:.1} dB");
    assert!(snr_despues > snr_antes + 15.0, "solo mejora de {snr_antes:.1} a {snr_despues:.1} dB");
    assert!(snr_despues > 8.0);
    assert!(erle_despues > 25.0, "tras la habla doble el eco solo baja {erle_despues:.1} dB");
}

#[test]
fn mide_un_retardo_largo() {
    // 350 ms (un Bluetooth o un PC con mucho búfer).
    let e = escena(12.0, None, 5600, -6.0, false);
    let mic = e.mic();
    let mut c = Cancelador::nuevo(Config::default()).unwrap();
    let limpio = procesar(&mut c, &mic, &e.referencia, 1600);
    let s = c.estadisticas();
    let medido = erle(&e, &mic, &limpio, 5.0, 12.0);
    eprintln!("retardo de 350 ms: usa {} ms (medido: {}), ERLE {medido:.1} dB", s.retardo_ms, s.retardo_medido);
    assert!(s.retardo_medido);
    // El retardo que usa deja el comienzo del eco dentro del filtro (con su margen de dos bloques).
    assert!(s.retardo_ms > 300.0 && s.retardo_ms <= 350.0, "usa {} ms", s.retardo_ms);
    assert!(medido > 25.0, "ERLE {medido:.1}");
}

#[test]
fn con_el_altavoz_saturado_el_supresor_lo_quita() {
    let e = escena(14.0, None, RETARDO, -3.0, true);
    let mic = e.mic();
    let mut suave = Cancelador::nuevo(Config::default()).unwrap();
    let limpio = procesar(&mut suave, &mic, &e.referencia, 1600);
    let con_suave = erle(&e, &mic, &limpio, 4.0, 14.0);
    let mut fuerte = Cancelador::nuevo(Config { supresion: Supresion::Fuerte, ..Config::default() }).unwrap();
    let limpio = procesar(&mut fuerte, &mic, &e.referencia, 1600);
    let con_fuerte = erle(&e, &mic, &limpio, 4.0, 14.0);
    let mut lineal = Cancelador::nuevo(Config { supresion: Supresion::Ninguna, ruido: false, ..Config::default() }).unwrap();
    let limpio = procesar(&mut lineal, &mic, &e.referencia, 1600);
    let solo_lineal = erle(&e, &mic, &limpio, 4.0, 14.0);
    eprintln!("altavoz saturado: ERLE solo el filtro {solo_lineal:.1} dB, con el supresor suave {con_suave:.1} dB, fuerte {con_fuerte:.1} dB");
    assert!(con_suave > solo_lineal + 3.0, "el supresor no quita nada: {solo_lineal:.1} → {con_suave:.1}");
    assert!(con_suave > 20.0, "ERLE {con_suave:.1}");
    assert!(con_fuerte > 25.0, "ERLE {con_fuerte:.1}");
}

#[test]
fn sin_referencia_la_voz_pasa_tal_cual() {
    let u = voz(31, 6.0, 140.0, -24.0);
    let n = u.pcm.len();
    let r = ruido(3, n, -70.0);
    let mic: Vec<f32> = (0..n).map(|i| u.pcm[i] + r[i]).collect();
    let mut c = Cancelador::nuevo(Config::default()).unwrap();
    let limpio = procesar(&mut c, &mic, &vec![0.0; n], 1600);
    let on = |i: usize| u.activa[i];
    let nivel = db(energia(&limpio, HZ, n, on), energia(&u.pcm, HZ, n, on));
    let resto: f64 = (HZ..n).filter(|&i| on(i)).map(|i| ((limpio[i] - u.pcm[i]) as f64).powi(2)).sum();
    let snr = db(energia(&u.pcm, HZ, n, on), resto);
    eprintln!("sin referencia: la voz sale a {nivel:.1} dB, voz/diferencia {snr:.1} dB; eco activo: {}", c.estadisticas().eco_activo);
    assert!(nivel.abs() < 2.0);
    assert!(snr > 15.0);
    assert!(!c.estadisticas().eco_activo);
}

#[test]
fn cambia_la_sala_a_media_sesion() {
    // Diez segundos en una sala y diez en otra (se mueve el teléfono, se cambia de habitación).
    let a = escena(10.0, None, RETARDO, -6.0, false);
    let agente = voz(41, 10.0, 200.0, -18.0);
    let h2 = sala(99, 2400, 1800, 0.35, -4.0);
    let eco2 = convolucion(&agente.pcm, &h2);
    let r2 = ruido(6, eco2.len(), -66.0);
    let mut referencia = a.referencia.clone();
    referencia.extend_from_slice(&agente.pcm);
    let mut mic = a.mic();
    mic.extend((0..eco2.len()).map(|i| eco2[i] + r2[i]));
    let e = Escena {
        referencia: referencia.clone(),
        eco: [a.eco.clone(), eco2].concat(),
        cercana: Voz { pcm: vec![0.0; mic.len()], activa: vec![false; mic.len()] },
        ruido: vec![0.0; mic.len()],
    };
    let mut c = Cancelador::nuevo(Config::default()).unwrap();
    let limpio = procesar(&mut c, &mic, &referencia, 1600);
    let medido = erle(&e, &mic, &limpio, 15.0, 20.0);
    eprintln!("otra sala: ERLE a los 5 s {medido:.1} dB, retardo {} ms", c.estadisticas().retardo_ms);
    assert!(medido > 20.0, "ERLE {medido:.1}");
}

#[test]
fn nada_raro_lo_rompe() {
    let mut c = Cancelador::nuevo(Config { agc: true, ..Config::default() }).unwrap();
    let mut a = Azar::nuevo(77);
    let mut salida = vec![0i16; 1000];
    for vuelta in 0..200 {
        let n = 1 + (a.u() * 999.0) as usize;
        let mic: Vec<i16> = (0..n).map(|_| if vuelta % 3 == 0 { i16::MAX } else { (a.normal() * 9000.0) as i16 }).collect();
        let r: Vec<i16> = (0..n).map(|_| if vuelta % 5 == 0 { i16::MIN } else { (a.normal() * 12000.0) as i16 }).collect();
        c.procesar(&mic, if vuelta % 7 == 0 { None } else { Some(&r) }, &mut salida[..n]);
        let s = c.estadisticas();
        assert!(s.erle_db.is_finite() && s.fuga.is_finite() && s.voz_cercana.is_finite());
    }
    assert!(Cancelador::nuevo(Config { hercios: 48_000, ..Config::default() }).is_err());
}

#[test]
fn la_latencia_es_la_que_dice() {
    let mut c = Cancelador::nuevo(Config { supresion: Supresion::Ninguna, ruido: false, ..Config::default() }).unwrap();
    let mut mic = vec![0i16; 4000];
    mic[1000] = 20000;
    let mut salida = vec![0i16; 4000];
    c.procesar(&mic, None, &mut salida);
    let pico = salida.iter().enumerate().max_by_key(|(_, v)| v.unsigned_abs()).unwrap().0;
    assert_eq!(pico, 1000 + c.latencia_muestras());
}

/// **Interrumpir mientras habla**: con el filtro ya aprendido, la «voz cercana» que da el cancelador casi nunca salta
/// con solo su eco, y salta enseguida cuando el usuario empieza a hablarle encima.
#[test]
fn ve_al_usuario_hablando_encima_y_no_a_su_eco() {
    let e = escena(16.0, Some((7.0, 12.0)), RETARDO, -6.0, false);
    let mic = a_i16(&e.mic());
    let r = a_i16(&e.referencia);
    let mut c = Cancelador::nuevo(Config::default()).unwrap();
    let b = eco_de_voz::BLOQUE;
    let mut salida = vec![0i16; b];
    let lat = c.latencia_muestras();
    let (mut falsas, mut con_eco) = (0, 0);
    let (mut vistas, mut con_usuario) = (0, 0);
    let mut primera: Option<usize> = None;
    let inicio_usuario = e.cercana.activa.iter().position(|&v| v).unwrap();
    for (k, (m, rr)) in mic.chunks(b).zip(r.chunks(b)).enumerate() {
        c.procesar(m, Some(rr), &mut salida[..m.len()]);
        let s = c.estadisticas();
        // Lo que acaba de medir es del bloque que entró; su salida, de hace `lat` muestras.
        let t0 = k * b;
        if t0 < 4 * HZ || t0 + b > e.eco.len() {
            continue;
        }
        let usuario = e.cercana.activa[t0..t0 + b].iter().filter(|&&v| v).count() > b / 2;
        let eco = e.eco[t0..t0 + b].iter().map(|v| v * v).sum::<f32>() / b as f32 > 1e-5;
        if usuario {
            con_usuario += 1;
            if s.voz_cercana > 0.5 {
                vistas += 1;
                primera.get_or_insert(t0);
            }
        } else if eco && !e.cercana.activa[t0.saturating_sub(HZ / 4)..t0 + b].iter().any(|&v| v) {
            con_eco += 1;
            if s.voz_cercana > 0.5 {
                falsas += 1;
            }
        }
    }
    let _ = lat;
    let tarda = primera.map(|p| (p as f64 - inicio_usuario as f64) * 1000.0 / HZ as f64);
    eprintln!("voz cercana: con solo su eco salta en {falsas} de {con_eco} bloques; con el usuario, en {vistas} de {con_usuario}; la primera, a {tarda:?} ms de empezar");
    assert!((falsas as f64) < 0.03 * con_eco as f64, "salta con su eco {falsas} de {con_eco}");
    assert!((vistas as f64) > 0.6 * con_usuario as f64, "solo ve al usuario {vistas} de {con_usuario}");
    assert!(tarda.unwrap() < 150.0);
}

/// **Cabe en tiempo real** con mucho margen (en el teléfono va unas cinco veces más lento que aquí).
#[test]
fn va_mucho_mas_rapido_que_el_tiempo_real() {
    let e = escena(10.0, Some((4.0, 7.0)), RETARDO, -6.0, false);
    let mic = e.mic();
    let mut c = Cancelador::nuevo(Config { agc: true, ..Config::default() }).unwrap();
    let t = std::time::Instant::now();
    let _ = procesar(&mut c, &mic, &e.referencia, 1600);
    let s = t.elapsed().as_secs_f64() / 10.0;
    eprintln!("cada segundo de audio: {:.1} ms", s * 1000.0);
    if !cfg!(debug_assertions) {
        assert!(s < 0.1, "tarda {s:.3} s por segundo de audio");
    }
}

/// **Lo mismo en trozos de 100 ms** (como lo lee el teléfono): la voz cercana de cada trozo es la media de sus bloques;
/// con solo su eco nunca pasa de 0,5 dos trozos seguidos, y con el usuario sí, enseguida.
#[test]
fn en_trozos_de_100_ms_su_eco_no_parece_el_usuario() {
    let e = escena(16.0, Some((9.0, 13.0)), RETARDO, -6.0, false);
    let mic = a_i16(&e.mic());
    let r = a_i16(&e.referencia);
    // Como en Android: sin restar el ruido (solo se mide).
    let mut c = Cancelador::nuevo(Config { retardo_inicial_ms: 40, ruido: false, ..Config::default() }).unwrap();
    let mut salida = vec![0i16; 1600];
    let (mut seguidas, mut falsas) = (0, 0);
    let mut primera: Option<usize> = None;
    let inicio = e.cercana.activa.iter().position(|&v| v).unwrap();
    for (k, (m, rr)) in mic.chunks(1600).zip(r.chunks(1600)).enumerate() {
        c.procesar(m, Some(rr), &mut salida[..m.len()]);
        let t = (k + 1) * 1600;
        let v = c.estadisticas().voz_cercana;
        if t < 4 * HZ {
            continue;
        }
        if t <= inicio {
            seguidas = if v > 0.5 { seguidas + 1 } else { 0 };
            if seguidas >= 2 {
                falsas += 1;
            }
        } else if v > 0.5 && primera.is_none() {
            primera = Some(t - inicio);
        }
    }
    eprintln!("en trozos de 100 ms: dos seguidos con solo su eco {falsas} veces; el usuario, visto a {:?} ms", primera.map(|p| p * 1000 / HZ));
    assert_eq!(falsas, 0);
    assert!(primera.unwrap() * 1000 / HZ < 300);
}
