//! Las plantas y los alzados de un modelo, en SVG (para mirarlos en el ordenador sin la app):
//! `cargo run --release --example planos -- modelo.edb carpeta/`
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (Some(ruta), Some(salida)) = (a.get(1), a.get(2)) else {
        eprintln!("planos modelo carpeta");
        return;
    };
    let t0 = std::time::Instant::now();
    let m = lector_estructural::leer_archivo(std::path::Path::new(ruta)).expect("se lee");
    let t1 = t0.elapsed();
    let v = lector_estructural::planos::vistas(&m);
    let t2 = t0.elapsed() - t1;
    std::fs::create_dir_all(salida).unwrap();
    for (k, x) in v.iter().enumerate() {
        let n = format!(
            "{salida}/{:02}-{}-{}.svg",
            k,
            x.clase,
            x.nombre.replace(['/', '\\', ' '], "_")
        );
        std::fs::write(&n, lector_estructural::planos::a_svg(x, 2400.0)).unwrap();
        let d = &x.dibujo;
        println!(
            "{n}: {} rayas, {} arcos, {} rellenos, {} textos",
            d.rayas.len(),
            d.arcos.len(),
            d.rellenos.len(),
            d.letreros.len()
        );
    }
    println!("leer {t1:?} · {} vistas en {t2:?}", v.len());
}
