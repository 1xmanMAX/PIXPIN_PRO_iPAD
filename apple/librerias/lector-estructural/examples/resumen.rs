//! Lee los modelos que se le den y dice lo que hay en cada uno (para probar con archivos reales sin meterlos al
//! repositorio): `cargo run --release --example resumen -- modelo.e2k otro.s2k …`
fn main() {
    for ruta in std::env::args().skip(1) {
        println!("== {ruta}");
        let t0 = std::time::Instant::now();
        match lector_estructural::leer_archivo(std::path::Path::new(&ruta)) {
            Ok(m) => {
                let e = lector_estructural::geometria::escena(&m, &Default::default());
                let tri: usize = e.piezas.iter().map(|p| p.indices.len() / 3).sum();
                for (k, v) in lector_estructural::ficha::resumen(&m) {
                    println!("   {k}: {v}");
                }
                println!(
                    "   piezas: {} · triángulos: {tri} · niveles: {} · tablas: {} · {:?}",
                    e.piezas.len(),
                    e.niveles.len(),
                    m.tablas.len(),
                    t0.elapsed()
                );
                for t in m.tablas.iter().take(12) {
                    println!(
                        "     tabla «{}» ({}): {} filas",
                        t.nombre,
                        t.clase,
                        t.filas.len()
                    );
                }
                if let Some(p) = e
                    .piezas
                    .iter()
                    .find(|p| matches!(p.de, lector_estructural::geometria::De::Barra(_)))
                {
                    println!("   ficha de la primera barra:");
                    for (k, v) in lector_estructural::ficha::de_pieza(&m, p) {
                        println!("     {k}: {}", v.replace('\n', " | "));
                    }
                }
                if let Some(p) = e
                    .piezas
                    .iter()
                    .find(|p| matches!(p.de, lector_estructural::geometria::De::Area(_)))
                {
                    println!("   ficha de la primera área:");
                    for (k, v) in lector_estructural::ficha::de_pieza(&m, p)
                        .into_iter()
                        .take(9)
                    {
                        println!("     {k}: {}", v.replace('\n', " | "));
                    }
                }
            }
            Err(e) => println!("   no se lee: {e}"),
        }
    }
}
