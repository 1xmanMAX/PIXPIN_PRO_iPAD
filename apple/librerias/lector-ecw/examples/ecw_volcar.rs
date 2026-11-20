//! Herramienta de línea de comandos para mirar un ECW y medir el lector:
//!
//! ```text
//! cargo run --release --example ecw_volcar -- info    ARCHIVO.ecw
//! cargo run --release --example ecw_volcar -- nivel   ARCHIVO.ecw MAXLADO SALIDA.ppm
//! cargo run --release --example ecw_volcar -- ventana ARCHIVO.ecw X0 Y0 ANCHO ALTO SALIDA.ppm
//! ```
//!
//! `nivel` escribe la resolución más grande cuyo lado mayor no pasa de MAXLADO; `ventana`, una ventana de la
//! resolución completa. La salida es PPM (RGB, sin el alfa).

use lector_ecw::{Ecw, Opciones};
use std::time::Instant;

fn ppm(ruta: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut o = format!("P6\n{w} {h}\n255\n").into_bytes();
    for p in rgba.chunks_exact(4) {
        o.extend_from_slice(&p[..3]);
    }
    std::fs::write(ruta, o).expect("no se pudo escribir la salida");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("uso: ecw_volcar info|nivel|ventana ARCHIVO.ecw …");
        std::process::exit(2);
    }
    let t = Instant::now();
    let mut e = match Ecw::abrir(&a[2]) {
        Ok(e) => e,
        Err(err) => {
            eprintln!("{err}");
            std::process::exit(1);
        }
    };
    let abierto = t.elapsed();
    let i = e.info().clone();
    let n = |k: usize| {
        a.get(k)
            .and_then(|s| s.parse::<u32>().ok())
            .expect("número")
    };
    match a[1].as_str() {
        "info" => {
            println!(
                "versión {} color {:?} bandas {} niveles {} bloque {}×{} escala {}",
                i.version,
                i.color,
                i.bandas,
                i.niveles.len(),
                i.bloque_ancho,
                i.bloque_alto,
                i.escala
            );
            println!(
                "tamaño {}×{}, {} bloques; resoluciones {:?}",
                i.ancho,
                i.alto,
                i.bloques,
                i.resoluciones()
            );
            let g = &i.georreferencia;
            println!(
                "unidades {} celda {} {} datum {:?} proyección {:?} epsg {:?} útil {}",
                g.unidades.nombre(),
                g.celda_x,
                g.celda_y,
                g.datum,
                g.proyeccion,
                g.epsg(),
                g.es_util()
            );
            println!("abierto en {abierto:?}");
        }
        "nivel" => {
            let r = e.resolucion_hasta(n(3));
            let (w, h) = i.tam_resolucion(r);
            let t = Instant::now();
            let px = e
                .leer_rgba(r, 0, 0, w, h, &Opciones::default())
                .expect("leer");
            println!(
                "resolución {r}: {w}×{h} en {:?} ({} bloques leídos)",
                t.elapsed(),
                e.bloques_leidos
            );
            ppm(&a[4], w, h, &px);
        }
        "ventana" => {
            let r = i.niveles.len();
            let t = Instant::now();
            let px = e
                .leer_rgba(r, n(3), n(4), n(5), n(6), &Opciones::default())
                .expect("leer");
            println!(
                "ventana {}×{} en {:?} ({} bloques leídos)",
                n(5),
                n(6),
                t.elapsed(),
                e.bloques_leidos
            );
            ppm(&a[7], n(5), n(6), &px);
        }
        o => eprintln!("orden desconocida: {o}"),
    }
}
