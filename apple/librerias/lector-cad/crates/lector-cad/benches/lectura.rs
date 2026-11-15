//! Tiempos de lectura, teselado, niveles de detalle y modelo 3D (sin
//! dependencias: la mediana de varias pasadas).
//!
//! ```sh
//! cargo bench -p lector-cad                                  # un DXF sintetico grande
//! LECTOR_CAD_MUESTRAS=/ruta/planos cargo bench -p lector-cad  # y los planos de una carpeta
//! ```
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use lector_cad::teselar::{teselar, Niveles, OpcionesTeselado};
use lector_cad::{leer, Opciones};

fn mediana(mut f: impl FnMut(), veces: usize) -> Duration {
    let mut t: Vec<Duration> = (0..veces)
        .map(|_| {
            let i = Instant::now();
            f();
            i.elapsed()
        })
        .collect();
    t.sort();
    t[t.len() / 2]
}

/// Un plano DXF de `n` entidades de varios tipos (y un bloque que se inserta).
fn dxf_sintetico(n: usize) -> String {
    let mut s = String::with_capacity(n * 120);
    s.push_str("0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n6\n0\nENDSEC\n");
    s.push_str("0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n");
    for c in 0..20 {
        let _ = write!(
            s,
            "0\nLAYER\n2\nCAPA{c}\n70\n0\n62\n{}\n6\nContinuous\n",
            c % 255 + 1
        );
    }
    s.push_str("0\nENDTAB\n0\nENDSEC\n0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nPUERTA\n70\n0\n10\n0\n20\n0\n30\n0\n");
    s.push_str("0\nLINE\n8\n0\n10\n0\n20\n0\n30\n0\n11\n0.9\n21\n0\n31\n0\n0\nARC\n8\n0\n10\n0\n20\n0\n30\n0\n40\n0.9\n50\n0\n51\n90\n");
    s.push_str("0\nENDBLK\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n");
    for i in 0..n {
        let (x, y) = (
            (i % 1000) as f64 * 3.0 + 500_000.0,
            (i / 1000) as f64 * 3.0 + 8_000_000.0,
        );
        let capa = i % 20;
        match i % 6 {
            0 => {
                let _ = write!(
                    s,
                    "0\nLINE\n8\nCAPA{capa}\n10\n{x}\n20\n{y}\n30\n0\n11\n{}\n21\n{}\n31\n0\n",
                    x + 2.0,
                    y + 1.0
                );
            }
            1 => {
                let _ = write!(
                    s,
                    "0\nCIRCLE\n8\nCAPA{capa}\n10\n{x}\n20\n{y}\n30\n0\n40\n1.2\n"
                );
            }
            2 => {
                let _ = write!(
                    s,
                    "0\nARC\n8\nCAPA{capa}\n10\n{x}\n20\n{y}\n30\n0\n40\n1\n50\n10\n51\n200\n"
                );
            }
            3 => {
                let _ = write!(
                    s,
                    "0\nLWPOLYLINE\n8\nCAPA{capa}\n90\n4\n70\n1\n10\n{x}\n20\n{y}\n42\n0.3\n10\n{}\n20\n{y}\n10\n{}\n20\n{}\n10\n{x}\n20\n{}\n",
                    x + 2.0,
                    x + 2.0,
                    y + 2.0,
                    y + 2.0
                );
            }
            4 => {
                let _ = write!(
                    s,
                    "0\nTEXT\n8\nCAPA{capa}\n10\n{x}\n20\n{y}\n30\n0\n40\n0.5\n1\nTexto {i}\n"
                );
            }
            _ => {
                let _ = write!(
                    s,
                    "0\nINSERT\n8\nCAPA{capa}\n2\nPUERTA\n10\n{x}\n20\n{y}\n30\n0\n50\n30\n"
                );
            }
        }
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

fn medir(nombre: &str, datos: &[u8], veces: usize) {
    let o = Opciones::default();
    let d = match leer(datos, &o) {
        Ok(d) => d,
        Err(e) => {
            println!("{nombre}: {e}");
            return;
        }
    };
    let t_leer = mediana(
        || {
            let _ = leer(datos, &o).unwrap();
        },
        veces,
    );
    let sin_cajas = Opciones {
        cajas: false,
        ..Default::default()
    };
    let t_sin = mediana(
        || {
            let _ = leer(datos, &sin_cajas).unwrap();
        },
        veces,
    );
    let ot = OpcionesTeselado::default();
    let t = teselar(&d, &ot);
    let t_tes = mediana(
        || {
            let _ = teselar(&d, &ot);
        },
        veces,
    );
    let puntos = t.puntos();
    let ti = Instant::now();
    let niveles = Niveles::nuevo(t, 4);
    let t_niv = ti.elapsed();
    let mb = datos.len() as f64 / 1e6;
    println!(
        "{nombre}: {mb:.2} MB, {} entidades | leer {:.1} ms ({:.0} MB/s; sin cajas {:.1} ms) | teselar {:.1} ms, {puntos} puntos | 4 niveles {:.1} ms: {}",
        d.modelo().len(),
        t_leer.as_secs_f64() * 1e3,
        mb / t_leer.as_secs_f64(),
        t_sin.as_secs_f64() * 1e3,
        t_tes.as_secs_f64() * 1e3,
        t_niv.as_secs_f64() * 1e3,
        niveles
            .niveles
            .iter()
            .map(|n| n.puntos().to_string())
            .collect::<Vec<_>>()
            .join(" / ")
    );
}

/// Un DXF 2000 con `n` cilindros 3DSOLID (SAT 4.0 cifrado en los pares 1)
/// de radios distintos.
fn dxf_solidos(n: usize) -> String {
    let mut s = String::from(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n0\nENDSEC\n0\nSECTION\n2\nENTITIES\n",
    );
    for i in 0..n {
        let r = 1.0 + (i % 7) as f64 * 0.37;
        let h = 3.0 + (i % 5) as f64;
        let (x, y) = ((i % 50) as f64 * 10.0, (i / 50) as f64 * 10.0);
        let sat = format!(
            "400 0 1 0\n7 bancos 8 ACIS 4.0 24 Mon Jan 01 00:00:00 2026\n1 1e-06 1e-10\n\
body $-1 $1 $-1 $-1 #\nlump $-1 $-1 $2 $0 #\nshell $-1 $-1 $-1 $3 $-1 $1 #\n\
face $-1 $4 $6 $2 $-1 $9 forward single #\nface $-1 $5 $7 $2 $-1 $10 forward single #\n\
face $-1 $-1 $8 $2 $-1 $11 forward single #\nloop $-1 $-1 $12 $3 #\nloop $-1 $-1 $13 $4 #\n\
loop $-1 $16 $14 $5 #\nplane-surface $-1 {x} {y} 0 0 0 -1 1 0 0 forward_v I I I I #\n\
plane-surface $-1 {x} {y} {h} 0 0 1 1 0 0 forward_v I I I I #\n\
cone-surface $-1 {x} {y} 0 0 0 1 {r} 0 0 1 I I 0 1 {r} forward I I I I #\n\
coedge $-1 $12 $12 $14 $17 reversed $6 $-1 #\ncoedge $-1 $13 $13 $15 $18 forward $7 $-1 #\n\
coedge $-1 $14 $14 $12 $17 forward $8 $-1 #\ncoedge $-1 $15 $15 $13 $18 reversed $16 $-1 #\n\
loop $-1 $-1 $15 $5 #\nedge $-1 $19 $19 $12 $21 forward #\nedge $-1 $20 $20 $13 $22 forward #\n\
vertex $-1 $17 $23 #\nvertex $-1 $18 $24 #\nellipse-curve $-1 {x} {y} 0 0 0 1 {r} 0 0 1 I I #\n\
ellipse-curve $-1 {x} {y} {h} 0 0 1 {r} 0 0 1 I I #\npoint $-1 {} {y} 0 #\npoint $-1 {} {y} {h} #\n\
End-of-ACIS-data",
            x + r,
            x + r
        );
        s.push_str("0\n3DSOLID\n8\n0\n100\nAcDbEntity\n100\nAcDbModelerGeometry\n70\n1\n");
        for l in sat.lines() {
            let c = lector_cad::acis::descifrar_sat(l.as_bytes());
            let _ = write!(s, "1\n{}\n", String::from_utf8_lossy(&c));
        }
    }
    s.push_str("0\nENDSEC\n0\nEOF\n");
    s
}

/// El modelo 3D en cada nivel de detalle.
fn medir_3d(nombre: &str, datos: &[u8], veces: usize) {
    let Ok(d) = leer(datos, &Opciones::default()) else {
        return;
    };
    let mut r = Vec::new();
    for nivel in 0..4 {
        let o = lector_cad::tres_d::Opciones3d::nivel(nivel);
        let m = lector_cad::tres_d::modelo(&d, &o);
        if m.mallas.is_empty() {
            return;
        }
        let t = mediana(
            || {
                let _ = lector_cad::tres_d::modelo(&d, &o);
            },
            veces,
        );
        let tris = m.triangulos();
        r.push(format!(
            "nivel {nivel}: {tris} triangulos en {:.1} ms ({:.0} mil/s)",
            t.as_secs_f64() * 1e3,
            tris as f64 / t.as_secs_f64() / 1e3
        ));
    }
    println!("{nombre} 3D | {}", r.join(" | "));
}

fn main() {
    // `cargo bench` pasa `--bench`; con `cargo test --benches` se hace poco.
    let rapido = std::env::args().any(|a| a == "--test");
    let n = if rapido { 2_000 } else { 200_000 };
    let veces = if rapido { 1 } else { 5 };
    let dxf = dxf_sintetico(n);
    medir("DXF sintetico ASCII", dxf.as_bytes(), veces);
    let solidos = dxf_solidos(if rapido { 20 } else { 2_000 });
    medir_3d("DXF con cilindros 3DSOLID", solidos.as_bytes(), veces);
    if let Ok(dir) = std::env::var("LECTOR_CAD_MUESTRAS") {
        let mut v: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .collect();
        v.sort();
        for p in v {
            if let Ok(datos) = std::fs::read(&p) {
                let nombre = p.file_name().unwrap().to_string_lossy().into_owned();
                medir(&nombre, &datos, veces);
                medir_3d(&nombre, &datos, veces);
            }
        }
    }
}
