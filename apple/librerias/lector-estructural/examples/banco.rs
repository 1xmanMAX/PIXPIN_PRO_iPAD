//! **Banco de medida** de los modelos grandes (en el ordenador, no en el teléfono): genera modelos inventados de
//! decenas de miles de barras y áreas en cada formato (texto de SAP2000, `.e2k` de ETABS y los binarios de SAP2000 y
//! ETABS) y mide cuánto tarda leerlos y hacer su escena 3D. Con rutas, mide también esos archivos.
//!
//! `cargo run --release --example banco [-- archivo…]`
use lector_estructural as le;
use std::time::Instant;

/// Un pórtico de `nx × ny` vanos y `pisos` pisos, en tablas de SAP2000.
fn s2k(nx: usize, ny: usize, pisos: usize) -> String {
    let mut t = String::with_capacity(64 << 20);
    t.push_str("TABLE:  \"PROGRAM CONTROL\"\n   ProgramName=SAP2000   Version=24.0.0   CurrUnits=\"KN, m, C\"\n");
    t.push_str("TABLE:  \"JOINT COORDINATES\"\n");
    let id = |i: usize, j: usize, k: usize| (k * (ny + 1) + j) * (nx + 1) + i + 1;
    for k in 0..=pisos {
        for j in 0..=ny {
            for i in 0..=nx {
                t.push_str(&format!(
                    "   Joint={}   CoordSys=GLOBAL   CoordType=Cartesian   XorR={}   Y={}   Z={}   SpecialJt=No\n",
                    id(i, j, k),
                    i * 6,
                    j * 5,
                    k * 3
                ));
            }
        }
    }
    t.push_str("TABLE:  \"CONNECTIVITY - FRAME\"\n");
    let mut n = 0;
    let mut secciones = String::from("TABLE:  \"FRAME SECTION ASSIGNMENTS\"\n");
    for k in 0..pisos {
        for j in 0..=ny {
            for i in 0..=nx {
                n += 1;
                t.push_str(&format!(
                    "   Frame={n}   JointI={}   JointJ={}   IsCurved=No\n",
                    id(i, j, k),
                    id(i, j, k + 1)
                ));
                secciones.push_str(&format!("   Frame={n}   SectionType=Rectangular   AutoSelect=N.A.   AnalSect=C50   MatProp=Default\n"));
                if i < nx {
                    n += 1;
                    t.push_str(&format!(
                        "   Frame={n}   JointI={}   JointJ={}   IsCurved=No\n",
                        id(i, j, k + 1),
                        id(i + 1, j, k + 1)
                    ));
                    secciones.push_str(&format!("   Frame={n}   SectionType=Rectangular   AutoSelect=N.A.   AnalSect=V30   MatProp=Default\n"));
                }
            }
        }
    }
    t.push_str("TABLE:  \"CONNECTIVITY - AREA\"\n");
    let mut a = 0;
    for k in 1..=pisos {
        for j in 0..ny {
            for i in 0..nx {
                a += 1;
                t.push_str(&format!(
                    "   Area={a}   NumJoints=4   Joint1={}   Joint2={}   Joint3={}   Joint4={}\n",
                    id(i, j, k),
                    id(i + 1, j, k),
                    id(i + 1, j + 1, k),
                    id(i, j + 1, k)
                ));
            }
        }
    }
    t.push_str(&secciones);
    t.push_str("TABLE:  \"FRAME SECTION PROPERTIES 01 - GENERAL\"\n   SectionName=C50   Material=4000Psi   Shape=Rectangular   t3=0.5   t2=0.5\n   SectionName=V30   Material=4000Psi   Shape=Rectangular   t3=0.6   t2=0.3\n");
    t.push_str("END TABLE DATA\n");
    t
}

/// Lo mismo en un `.e2k` de ETABS (una planta repetida en cada piso).
fn e2k(nx: usize, ny: usize, pisos: usize) -> String {
    let mut t = String::with_capacity(32 << 20);
    t.push_str("$ PROGRAM INFORMATION\n  PROGRAM  \"ETABS\"  VERSION \"22.0.0\"\n$ CONTROLS\n  UNITS  \"KN\"  \"M\"  \"C\"\n$ STORIES - IN SEQUENCE FROM TOP\n");
    for k in (1..=pisos).rev() {
        t.push_str(&format!("  STORY \"P{k}\"  HEIGHT 3\n"));
    }
    t.push_str("  STORY \"Base\"  ELEV 0\n$ FRAME SECTIONS\n  FRAMESECTION  \"C50\"  MATERIAL \"H\"  SHAPE \"Concrete Rectangular\"  D 0.5 B 0.5\n$ POINT COORDINATES\n");
    let id = |i: usize, j: usize| j * (nx + 1) + i + 1;
    for j in 0..=ny {
        for i in 0..=nx {
            t.push_str(&format!("  POINT \"{}\"  {} {}\n", id(i, j), i * 6, j * 5));
        }
    }
    t.push_str("$ LINE CONNECTIVITIES\n");
    let mut asign = String::from("$ LINE ASSIGNS\n");
    let mut n = 0;
    for j in 0..=ny {
        for i in 0..=nx {
            n += 1;
            t.push_str(&format!(
                "  LINE  \"C{n}\"  COLUMN  \"{}\"  \"{}\"  1\n",
                id(i, j),
                id(i, j)
            ));
            if i < nx {
                t.push_str(&format!(
                    "  LINE  \"B{n}\"  BEAM  \"{}\"  \"{}\"  0\n",
                    id(i, j),
                    id(i + 1, j)
                ));
            }
        }
    }
    for k in 1..=pisos {
        let mut n = 0;
        for _j in 0..=ny {
            for i in 0..=nx {
                n += 1;
                asign.push_str(&format!(
                    "  LINEASSIGN  \"C{n}\"  \"P{k}\"  SECTION \"C50\"\n"
                ));
                if i < nx {
                    asign.push_str(&format!(
                        "  LINEASSIGN  \"B{n}\"  \"P{k}\"  SECTION \"C50\"\n"
                    ));
                }
            }
        }
    }
    t.push_str(&asign);
    t
}

fn medir(nombre: &str, b: &[u8], archivo: &str) {
    let t0 = Instant::now();
    let r = le::leer_bytes(b, archivo);
    let t1 = t0.elapsed();
    match r {
        Ok(m) => {
            let t2 = Instant::now();
            let e = le::geometria::escena(&m, &Default::default());
            let t3 = t2.elapsed();
            let tri: usize = e.piezas.iter().map(|p| p.indices.len() / 3).sum();
            println!(
                "{nombre:<34} {:>7.1} MB · {:>7} nudos · {:>7} barras · {:>6} áreas · leer {:>8.1?} · escena {:>8.1?} ({} piezas, {tri} triángulos)",
                b.len() as f64 / 1e6,
                m.nudos.len(),
                m.barras.len(),
                m.areas.len(),
                t1,
                t3,
                e.piezas.len()
            );
        }
        Err(e) => println!(
            "{nombre:<34} {:>7.1} MB · {t1:?} · {e}",
            b.len() as f64 / 1e6
        ),
    }
}

fn main() {
    let rutas: Vec<String> = std::env::args().skip(1).collect();
    // `--escribir carpeta`: deja los modelos inventados en archivos (para mirarlos con otras herramientas).
    if rutas.first().map(String::as_str) == Some("--escribir") {
        let d = std::path::Path::new(rutas.get(1).map(String::as_str).unwrap_or("."));
        let _ = std::fs::write(d.join("banco.s2k"), s2k(40, 40, 20));
        let _ = std::fs::write(d.join("banco.e2k"), e2k(40, 40, 20));
        let _ = std::fs::write(
            d.join("banco.sdb"),
            le::csi_binario::sintetico::sap2000(40, 40, 20, 6),
        );
        let _ = std::fs::write(
            d.join("banco.edb"),
            le::csi_binario::sintetico::etabs(1000, 60),
        );
        return;
    }
    if !rutas.is_empty() {
        for r in rutas {
            match std::fs::read(&r) {
                Ok(b) => medir(r.rsplit(['/', '\\']).next().unwrap_or(&r), &b, &r),
                Err(e) => println!("{r}: {e}"),
            }
        }
        return;
    }
    for (nx, ny, p) in [(20, 20, 10), (40, 40, 20), (60, 60, 30)] {
        let t = s2k(nx, ny, p);
        let t0 = Instant::now();
        let ts = le::csi_tablas::tablas(&t);
        println!(
            "   (solo partir en tablas: {:?}, {} tablas)",
            t0.elapsed(),
            ts.len()
        );
        medir(
            &format!("SAP2000 .s2k {nx}×{ny}×{p}"),
            t.as_bytes(),
            "banco.s2k",
        );
    }
    for (nx, ny, p) in [(20, 20, 10), (40, 40, 20), (60, 60, 30)] {
        let t = e2k(nx, ny, p);
        medir(
            &format!("ETABS .e2k {nx}×{ny}×{p}"),
            t.as_bytes(),
            "banco.e2k",
        );
    }
    for (nx, ny, p) in [(20, 20, 10), (40, 40, 20), (60, 60, 30)] {
        let b = le::csi_binario::sintetico::sap2000(nx, ny, p, 6);
        medir(&format!("SAP2000 .sdb {nx}×{ny}×{p}"), &b, "banco.sdb");
    }
    for (nx, p) in [(200, 50), (1000, 60)] {
        let b = le::csi_binario::sintetico::etabs(nx, p);
        medir(&format!("ETABS .edb {nx}×{p}"), &b, "banco.edb");
    }
}
