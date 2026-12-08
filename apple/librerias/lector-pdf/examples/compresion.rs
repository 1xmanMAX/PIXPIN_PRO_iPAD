//! **Banco de la compresión de «Tomar»** (dic-2026, `docs/compresion.md`): lo que pesa exportar a PNG y a PDF lo elegido
//! de páginas **inventadas aquí** (ningún archivo de nadie): texto denso, una gráfica vectorial, una foto sintética, una
//! captura de interfaz y un escaneado en gris.
//!
//!   cargo run --release --example compresion -- <caso> [carpeta]
//!
//! Casos: `texto`, `grafica`, `foto`, `captura`, `gris`. Imprime una línea con bytes y milisegundos del PNG (a 2 px/pt) y
//! del PDF, y el pico de memoria del proceso (VmHWM); con `carpeta`, deja ahí los archivos para compararlos.

#[path = "../tests/comun/mod.rs"]
mod comun;

use comun::*;
use pixpinpdf::dibujo::tomar;
use pixpinpdf::Documento;
use std::time::Instant;

fn doc_de(contenido: String, ancho: f64, alto: f64, xobjs: Vec<(&'static str, u32)>, w: &mut Escritor) -> Vec<u8> {
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let cont = w.flujo(vec![], contenido.as_bytes());
    let raiz = w.reservar();
    let mut res = vec![("Font", d(vec![("F1", r(f1))]))];
    if !xobjs.is_empty() {
        res.push(("XObject", d(xobjs.into_iter().map(|(k, v)| (k, r(v))).collect())));
    }
    let p = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, ancho, alto)), ("Resources", d(res))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&Opciones { comprimir: true, ..Default::default() })
}

fn imagen(w: &mut Escritor, ancho: usize, alto: usize, gris: bool, px: &[u8]) -> u32 {
    let cs = if gris { "DeviceGray" } else { "DeviceRGB" };
    w.flujo(
        vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(ancho as i64)), ("Height", n(alto as i64)), ("ColorSpace", nm(cs)), ("BitsPerComponent", n(8))],
        px,
    )
}

fn caso(nombre: &str) -> Vec<u8> {
    let mut az = Azar(0x5eed_c0de_1234_5678);
    let mut w = Escritor::nuevo();
    match nombre {
        "texto" => {
            let mut c = String::from("0 g\n");
            for k in 0..60 {
                let mut t = String::new();
                for _ in 0..12 {
                    t.push_str(PALABRAS[az.hasta(PALABRAS.len())]);
                    t.push(' ');
                }
                c.push_str(&linea(50.0, 800.0 - k as f64 * 12.5, 9.5, t.as_bytes()));
            }
            doc_de(c, 595.0, 842.0, vec![], &mut w)
        }
        "grafica" => {
            let mut c = String::from("0.6 w 0 0 0 RG\n60 60 m 540 60 l S 60 60 m 60 400 l S\n");
            for i in 0..12 {
                let x = 60.0 + i as f64 * 40.0;
                c.push_str(&format!("{x} 57 m {x} 63 l S\n"));
                c.push_str(&linea(x - 4.0, 45.0, 8.0, format!("{}", i * 10).as_bytes()));
            }
            for (k, col) in ["0.9 0.2 0.2", "0.2 0.5 0.9", "0.1 0.7 0.3"].iter().enumerate() {
                c.push_str(&format!("1.5 w {col} RG 60 {} m\n", 100 + k * 60));
                for i in 1..120 {
                    let x = 60.0 + i as f64 * 4.0;
                    let y = 100.0 + k as f64 * 60.0 + 40.0 * ((i as f64) / (8.0 + k as f64)).sin() + az.hasta(10) as f64;
                    c.push_str(&format!("{x:.1} {y:.1} l\n"));
                }
                c.push_str("S\n");
                c.push_str(&format!("{col} rg {} 360 30 20 re f\n", 380 + k * 50));
            }
            doc_de(c, 600.0, 440.0, vec![], &mut w)
        }
        "foto" => {
            let (iw, ih) = (900usize, 600usize);
            let mut px = Vec::with_capacity(iw * ih * 3);
            for y in 0..ih {
                for x in 0..iw {
                    let f = (x as f64 / 90.0).sin() * (y as f64 / 70.0).cos();
                    let r = 120.0 + 80.0 * f + az.hasta(12) as f64;
                    let g = 100.0 + 60.0 * (x as f64 / iw as f64) + az.hasta(12) as f64;
                    let b = 140.0 - 70.0 * f + az.hasta(12) as f64;
                    px.extend_from_slice(&[r.clamp(0.0, 255.0) as u8, g.clamp(0.0, 255.0) as u8, b.clamp(0.0, 255.0) as u8]);
                }
            }
            let im = imagen(&mut w, iw, ih, false, &px);
            doc_de("q 450 0 0 300 20 20 cm /Im1 Do Q".into(), 490.0, 340.0, vec![("Im1", im)], &mut w)
        }
        "captura" => {
            // Una pantalla de 540×960: barras, tarjetas de colores planos y renglones de «texto» de píxeles.
            let (iw, ih) = (540usize, 960usize);
            let mut px = vec![245u8; iw * ih * 3];
            let pon = |x0: usize, y0: usize, x1: usize, y1: usize, c: [u8; 3], px: &mut Vec<u8>| {
                for y in y0..y1.min(ih) {
                    for x in x0..x1.min(iw) {
                        px[(y * iw + x) * 3..(y * iw + x) * 3 + 3].copy_from_slice(&c);
                    }
                }
            };
            pon(0, 0, iw, 80, [33, 99, 180], &mut px);
            for k in 0..8 {
                let y = 100 + k * 105;
                pon(20, y, 520, y + 90, [255, 255, 255], &mut px);
                pon(30, y + 10, 100, y + 80, [[220, 60, 60], [60, 160, 90], [240, 180, 40]][k % 3], &mut px);
                for l in 0..4 {
                    let yl = y + 15 + l * 17;
                    let mut x = 115;
                    while x < 500 {
                        let largo = 8 + az.hasta(30);
                        pon(x, yl, x + largo, yl + 9, [60, 60, 60], &mut px);
                        x += largo + 6;
                    }
                }
            }
            let im = imagen(&mut w, iw, ih, false, &px);
            doc_de("q 270 0 0 480 10 10 cm /Im1 Do Q".into(), 290.0, 500.0, vec![("Im1", im)], &mut w)
        }
        "gris" => {
            // Un escaneado: papel casi blanco con grano, renglones oscuros.
            let (iw, ih) = (850usize, 1100usize);
            let mut px = Vec::with_capacity(iw * ih);
            for y in 0..ih {
                let renglon = (y % 28) < 9 && y > 80 && y < 1020;
                for x in 0..iw {
                    let tinta = renglon && x > 70 && x < 780 && (x / 7 + y / 3) % 5 != 0;
                    px.push(if tinta { 40 + az.hasta(40) as u8 } else { 228 + az.hasta(20) as u8 });
                }
            }
            let im = imagen(&mut w, iw, ih, true, &px);
            doc_de("q 425 0 0 550 10 10 cm /Im1 Do Q".into(), 445.0, 570.0, vec![("Im1", im)], &mut w)
        }
        _ => panic!("caso desconocido: {nombre}"),
    }
}

fn pico_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()))
        .unwrap_or(0)
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let nombre = args.get(1).map(String::as_str).unwrap_or("texto");
    let carpeta = args.get(2);
    let bytes = caso(nombre);
    let doc = Documento::desde_bytes(bytes, None).expect("abre");
    let p = tomar::elementos(&doc, 0).expect("elementos");
    let todo = [[-1.0e5, -1.0e5], [1.0e5, -1.0e5], [1.0e5, 1.0e5], [-1.0e5, 1.0e5]];
    let sel = tomar::en_region(&p, 0, &todo);
    let op = tomar::Opciones::default();
    // Una vuelta en frío para que la lista de dibujo y los glifos ya estén.
    let _ = tomar::rgba(&doc, 0, &sel.ordenes, None, 2.0, &op).expect("rgba");
    let antes = pico_kb();
    let veces = 5;
    let (mut png, mut pdf) = (Vec::new(), Vec::new());
    let t = Instant::now();
    for _ in 0..veces {
        png = tomar::png(&doc, 0, &sel.ordenes, None, 2.0, &op).expect("png").2;
    }
    let ms_png = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
    let t = Instant::now();
    for _ in 0..veces {
        pdf = tomar::pdf(&doc, 0, &sel.ordenes, None, &op).expect("pdf");
    }
    let ms_pdf = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
    println!("{nombre}\tpng {} B {ms_png:.1} ms\tpdf {} B {ms_pdf:.1} ms\tpico {} KB (antes de exportar {antes} KB)", png.len(), pdf.len(), pico_kb());
    if let Some(c) = carpeta {
        std::fs::create_dir_all(c).unwrap();
        std::fs::write(format!("{c}/{nombre}.png"), &png).unwrap();
        std::fs::write(format!("{c}/{nombre}.pdf"), &pdf).unwrap();
    }
}
