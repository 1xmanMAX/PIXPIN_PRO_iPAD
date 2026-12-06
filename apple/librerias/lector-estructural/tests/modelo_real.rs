//! **Un modelo real, solo en el ordenador de quien prueba** (nunca en el repositorio): si la variable de entorno
//! `LECTOR_ESTRUCTURAL_MODELO` apunta a un archivo (un `.edb` de ETABS, un `.sdb`…), se lee y se comprueba que lo
//! leído tiene sentido; sin ella, la prueba no hace nada.
//!
//! `LECTOR_ESTRUCTURAL_MODELO=/ruta/al/modelo.edb cargo test --release --test modelo_real -- --nocapture`

use lector_estructural::*;

#[test]
fn un_modelo_real_si_se_da() {
    let Ok(ruta) = std::env::var("LECTOR_ESTRUCTURAL_MODELO") else {
        return;
    };
    let t0 = std::time::Instant::now();
    let m = leer_archivo(std::path::Path::new(&ruta)).expect("se lee");
    let leer = t0.elapsed();
    let e = geometria::escena(&m, &Default::default());
    let escena = t0.elapsed() - leer;
    let v = planos::vistas(&m);
    let vistas = t0.elapsed() - leer - escena;
    let tri: usize = e.piezas.iter().map(|p| p.indices.len() / 3).sum();
    println!(
        "nudos {} · barras {} · áreas {} · apoyos {} · pisos {} · ejes {} · secciones {} · cargas {} · piezas {} · triángulos {tri} · vistas {} · leer {leer:?} · escena {escena:?} · vistas {vistas:?}",
        m.nudos.len(),
        m.barras.len(),
        m.areas.len(),
        m.apoyos.len(),
        m.pisos.len(),
        m.ejes.len(),
        m.secciones.len(),
        m.cargas.len(),
        e.piezas.len(),
        v.len()
    );
    assert!(!m.vacio());
    // Las columnas, verticales; las vigas, horizontales; las áreas, cerradas.
    let tol = 1e-6;
    for b in &m.barras {
        let (p, q) = (m.nudos[b.i].p, m.nudos[b.j].p);
        let l = modelo::distancia(p, q);
        assert!(l > 0.0);
        match b.tipo {
            TipoBarra::Columna => assert!((q[2] - p[2]).abs() / l > 0.99, "{}", b.nombre),
            TipoBarra::Viga => assert!((q[2] - p[2]).abs() / l < 0.2, "{}", b.nombre),
            _ => {}
        }
    }
    for a in &m.areas {
        let pts: Vec<[f64; 3]> = a.nudos.iter().map(|&i| m.nudos[i].p).collect();
        assert!(ficha::superficie(&pts) > tol, "{}", a.nombre);
    }
    // Lo que se dice de cada barra que tiene sección: que exista y que se pueda dibujar.
    for b in &m.barras {
        if let Some(s) = b.seccion.as_deref() {
            assert!(m.seccion(s).is_some(), "{s}");
        }
    }
    // Rápido: menos de un segundo y medio en el ordenador para leer, hacer la escena y dibujar las vistas.
    assert!(t0.elapsed().as_secs_f64() < 1.5, "{:?}", t0.elapsed());
}
