//! **Lo que el visor de puntos pide por fotograma, medido** (nov-2026, el
//! dueño: «el visor de los puntos del levantamiento en un plano se ve muy
//! lagueado»). Es el banco de `RendimientoDelVisorDePuntosTest.kt` de
//! Android: un levantamiento de Civil 3D sin estacion ni punto atras en la
//! descripcion (lo peor: cada `cuenta` los buscaba entre todos), con
//! codigos de vereda, el filtro por categoria y el color por cota puestos.
//!
//! `cargo test -p pindesk-replanteo --release rendimiento -- --ignored --nocapture`

use std::time::Instant;

use crate::avance::Avance;
use crate::estado::{Estado, Filtro};

/// Un levantamiento de `n` puntos en PNEZD, con codigos de vereda y otros.
pub(crate) fn levantamiento(n: usize) -> String {
    const CODIGOS: [&str; 10] = [
        "TN", "BC1", "BC2", "CA", "MU", "PO", "VE", "EJ", "ARBOL", "POSTE",
    ];
    let lado = (n as f64).sqrt().ceil() as usize;
    let mut t = String::with_capacity(n * 40);
    for i in 0..n {
        let (x, y) = ((i % lado) as f64 * 2.5, (i / lado) as f64 * 2.5);
        let z = 100.0 + (x * 0.01).sin() * 3.0 + y * 0.002;
        let c = CODIGOS[(i * 7 + i / 13) % CODIGOS.len()];
        t.push_str(&format!(
            "{},{:.3},{:.3},{:.3},{}\n",
            i + 1,
            5000.0 + y,
            3000.0 + x,
            z,
            c
        ));
    }
    t
}

pub(crate) fn estado_de(n: usize) -> Estado {
    Estado::nuevo(levantamiento(n), Avance::default(), "pc", || 1_000)
}

/// Lo que el plano, el pie y la lista miran en un fotograma; devuelve una
/// suma de control para comparar.
pub(crate) fn un_fotograma(e: &Estado) -> u64 {
    let mut s = 0u64;
    s += (e.total() + e.hechos()) as u64;
    for f in Filtro::TODOS {
        s += e.cuantos(f) as u64;
    }
    s += u64::from(e.estacion().is_some()) + u64::from(e.atras().is_some());
    s += e.unidos().len() as u64;
    for _ in 0..2 {
        for l in e.lineas().iter() {
            s += u64::from(e.se_ve_linea(l)) + l.puntos.len() as u64;
        }
    }
    for p in e.puntos() {
        if e.se_ve(p) {
            s += 1;
        }
        let estilo = e.estilo(p);
        s += estilo.simbolo as u64;
        s += e.color_de_paleta(p) as u64;
        s += u64::from(e.avance.hecho(&p.nombre));
        if let (Some(z), Some((z0, z1))) = (p.cota, e.rango_de_cotas()) {
            s += ((z - z0) / (z1 - z0 + 1e-9) * 10.0) as u64;
        }
    }
    for p in e.de_la_lista().iter().take(16) {
        s += u64::from(e.cuenta(p));
    }
    s
}

#[test]
#[ignore = "banco: se corre a mano con --ignored --nocapture"]
fn rendimiento_del_visor_de_puntos() {
    let tamanos: Vec<usize> = std::env::var("PUNTOS_BANCO")
        .ok()
        .map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect())
        .unwrap_or_else(|| vec![1_000, 3_000, 5_000, 20_000, 50_000]);
    for n in tamanos {
        let t0 = Instant::now();
        let mut e = estado_de(n);
        let abrir = t0.elapsed();
        let claves = e.categorias();
        e.poner_filtro(Some(claves.iter().take(3).cloned().collect()), false);
        e.color_por_cota = true;
        // Uno de calentamiento y luego la media de unos cuantos.
        let control = un_fotograma(&e);
        let veces = if n <= 5_000 { 5 } else { 3 };
        let t = Instant::now();
        for _ in 0..veces {
            assert_eq!(un_fotograma(&e), control);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / f64::from(veces);
        println!(
            "{n:>6} puntos: abrir {:>8.1} ms, un fotograma {ms:>9.2} ms (control {control})",
            abrir.as_secs_f64() * 1000.0
        );
    }
}

#[test]
#[ignore = "banco"]
fn que_cuesta_abrir() {
    let n: usize = std::env::var("PUNTOS_BANCO")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5000);
    let texto = levantamiento(n);
    let t = Instant::now();
    let l = crate::puntos::leer(&texto, None);
    println!("leer {:?}", t.elapsed());
    let ps = l.puntos;
    let t = Instant::now();
    let j = crate::reglas::para_archivo(&ps);
    println!("reglas {:?}", t.elapsed());
    let t = Instant::now();
    let _ = crate::leyenda::de(&ps, &j);
    println!("leyenda {:?}", t.elapsed());
    let t = Instant::now();
    let _ = crate::reglas::lineas(&ps, &j);
    println!("lineas de reglas {:?}", t.elapsed());
    let t = Instant::now();
    let _ = crate::conjunto::caja(&ps, false);
    println!("caja {:?}", t.elapsed());
    let t = Instant::now();
    let _ = crate::vereda::analizar(&ps, &j, &crate::vereda::Parametros::default(), 3);
    println!("vereda {:?}", t.elapsed());
    let t = Instant::now();
    let _ = crate::puntos::decimales(&ps);
    println!("decimales {:?}", t.elapsed());
}

/// **Lo recordado es lo de siempre** tras cada cambio (Android:
/// «equivalencia con lo calculado de nuevo tras cambiar avance, tomados,
/// estacion, filtro, banda, uniones, lineas y ejes»).
#[test]
fn lo_recordado_es_lo_que_se_calcularia_de_nuevo() {
    use crate::avance::Union;
    // Con estacion y punto atras en la descripcion, dos que se llaman igual
    // y codigos de vereda (lineas por reglas y bordes con eje).
    let mut texto = String::from(
        "ST1,5000.000,3000.000,250.000,EST\nREF,5000.000,3020.000,250.500,BS\n\
         ST1,5001.000,3001.000,250.000,EST\n",
    );
    texto.push_str(&levantamiento(300));
    let mut e = Estado::nuevo(texto, Avance::default(), "pc", || 1_000);
    e.comprobar_lo_recordado();
    let nombres: Vec<String> = e.puntos().iter().map(|p| p.nombre.clone()).collect();
    e.marcar(&nombres[5], true);
    e.comprobar_lo_recordado();
    e.alternar(&nombres[5]);
    e.marcar(&nombres[9], true);
    e.comprobar_lo_recordado();
    e.poner_estacion(Some(nombres[20].clone()));
    e.comprobar_lo_recordado();
    e.poner_atras(None, false);
    e.comprobar_lo_recordado();
    e.poner_atras(Some(nombres[30].clone()), false);
    e.comprobar_lo_recordado();
    e.poner_atras(None, true);
    e.poner_estacion(None);
    e.comprobar_lo_recordado();
    let claves = e.categorias();
    e.poner_filtro(Some(claves.iter().take(2).cloned().collect()), true);
    e.comprobar_lo_recordado();
    e.solo_categoria(&claves[3]);
    e.comprobar_lo_recordado();
    e.poner_banda(Some(4.0));
    e.girar_seccion(30.0);
    e.comprobar_lo_recordado();
    e.poner_union(Union::Archivo);
    e.comprobar_lo_recordado();
    e.poner_union(Union::Toques);
    e.tocar(Some(&nombres[1]));
    e.tocar(Some(&nombres[2]));
    e.comprobar_lo_recordado();
    // Las lineas: una a mano, por codigo y borrarla.
    e.empezar_linea();
    e.comprobar_lo_recordado();
    for n in &nombres[40..44] {
        e.tocar(Some(n));
        e.comprobar_lo_recordado();
    }
    e.deshacer_en_linea();
    e.terminar_linea(true);
    e.comprobar_lo_recordado();
    e.poner_por_codigo("MU", true, false);
    e.comprobar_lo_recordado();
    let id = e.lineas()[0].id.clone();
    e.borrar_linea(&id);
    e.comprobar_lo_recordado();
    // Los tomados: meterlos, uno que se llama como otro, borrarlo y deshacer.
    let mut nuevos = e.puntos()[100..110].to_vec();
    for (k, p) in nuevos.iter_mut().enumerate() {
        p.nombre = format!("T{k}");
        p.este += 0.5;
    }
    e.anadir_tomados(&nuevos);
    e.comprobar_lo_recordado();
    e.borrar_tomado("T3");
    e.comprobar_lo_recordado();
    e.deshacer();
    e.comprobar_lo_recordado();
    e.cambiar_ejes();
    e.comprobar_lo_recordado();
    e.quitar_filtro();
    e.color_por_cota = true;
    e.comprobar_lo_recordado();
    // Lo que llega de otro aparato.
    let otro = e.avance.clone().marcar(&nombres[50], true, 9_999, "otro");
    assert!(e.al_llegar(&otro));
    e.comprobar_lo_recordado();
    // Y el fotograma no cambia nada.
    let control = un_fotograma(&e);
    assert_eq!(un_fotograma(&e), control);
}
