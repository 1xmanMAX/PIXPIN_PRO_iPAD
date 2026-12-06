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
                coherencia(&m);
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
            Err(lector_estructural::Error::Binario { info, extension }) => {
                println!(
                    "   binario (.{extension}): {:?}",
                    info.as_ref().map(|i| (
                        i.texto(),
                        i.contenedor,
                        i.miniatura.as_ref().map(|m| m.len())
                    ))
                );
                for (k, v) in info.iter().flat_map(|i| i.datos.iter()) {
                    println!("     {k}: {}", v.replace('\n', " | "));
                }
                println!("   {:?}", t0.elapsed());
            }
            Err(e) => println!("   no se lee: {e}"),
        }
    }
}

/// Lo que se comprueba de un modelo leído: columnas verticales de piso a piso, vigas en el plano de su piso, áreas
/// cerradas y planas, las secciones que más se usan, los ejes y los apoyos.
fn coherencia(m: &lector_estructural::ModeloEstructural) {
    use lector_estructural::TipoBarra;
    use std::collections::BTreeMap;
    let cotas: Vec<f64> = m.pisos.iter().map(|p| p.cota).collect();
    let en_piso = |z: f64| cotas.iter().any(|c| (c - z).abs() < 1e-6 * (1.0 + c.abs()));
    let (mut col, mut col_ok, mut vig, mut vig_ok) = (0, 0, 0, 0);
    let mut por_seccion: BTreeMap<String, usize> = BTreeMap::new();
    let mut angulos: BTreeMap<String, usize> = BTreeMap::new();
    for b in &m.barras {
        let (p, q) = (m.nudos[b.i].p, m.nudos[b.j].p);
        match b.tipo {
            TipoBarra::Columna => {
                col += 1;
                if (p[0] - q[0]).abs() < 1e-6
                    && (p[1] - q[1]).abs() < 1e-6
                    && en_piso(p[2])
                    && en_piso(q[2])
                {
                    col_ok += 1;
                }
            }
            TipoBarra::Viga => {
                vig += 1;
                if (p[2] - q[2]).abs() < 1e-6 && en_piso(p[2]) {
                    vig_ok += 1;
                }
            }
            _ => {}
        }
        *por_seccion
            .entry(format!(
                "{:?}:{}",
                b.tipo,
                b.seccion.clone().unwrap_or("—".into())
            ))
            .or_default() += 1;
        *angulos
            .entry(format!("{:?}:{}", b.tipo, b.angulo))
            .or_default() += 1;
    }
    let cerradas = m
        .areas
        .iter()
        .filter(|a| {
            a.nudos.len() >= 3
                && lector_estructural::ficha::superficie(
                    &a.nudos.iter().map(|&i| m.nudos[i].p).collect::<Vec<_>>(),
                ) > 0.0
        })
        .count();
    println!(
        "   coherencia: columnas verticales de piso a piso {col_ok}/{col} · vigas en el plano de un piso {vig_ok}/{vig} · áreas cerradas {cerradas}/{}",
        m.areas.len()
    );
    println!(
        "   pisos: {}",
        m.pisos
            .iter()
            .map(|p| format!("{} {}", p.nombre, p.cota))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    println!(
        "   barras por tipo y sección: {}",
        por_seccion
            .iter()
            .map(|(k, v)| format!("{k} ×{v}"))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    println!(
        "   giros: {}",
        angulos
            .iter()
            .map(|(k, v)| format!("{k}° ×{v}"))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    println!(
        "   ejes: {} ({})",
        m.ejes.len(),
        m.ejes
            .iter()
            .map(|g| g.nombre.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let mut ap: BTreeMap<String, usize> = BTreeMap::new();
    for a in &m.apoyos {
        *ap.entry(a.texto()).or_default() += 1;
    }
    println!(
        "   apoyos: {}",
        ap.iter()
            .map(|(k, v)| format!("[{k}] ×{v}"))
            .collect::<Vec<_>>()
            .join(" · ")
    );
    let mut sa: BTreeMap<String, usize> = BTreeMap::new();
    for a in &m.areas {
        *sa.entry(format!(
            "{:?}:{}:{:?}",
            a.tipo,
            a.seccion.clone().unwrap_or_default(),
            a.espesor
        ))
        .or_default() += 1;
    }
    println!(
        "   áreas: {}",
        sa.iter()
            .map(|(k, v)| format!("{k} ×{v}"))
            .collect::<Vec<_>>()
            .join(" · ")
    );
}
