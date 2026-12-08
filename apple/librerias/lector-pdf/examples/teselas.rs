//! **Banco de las teselas** (dic-2026): lo que hace el lector al ampliar, con PDFs **inventados aquí** (ningún archivo de
//! nadie): un plano A1 con 120 000 trazos finos y 3 000 rótulos, una hoja A4 de texto denso y una hoja con una foto.
//!
//!   cargo run --release --example teselas [-- veces=3]
//!
//! Para cada uno: interpretar la página (lista de dibujo, en frío), y pintar **lo que se ve** en un teléfono de
//! 1080×2400 a 2×, 4× y 8× (sobre el ancho de la hoja) en teselas de 256 px: una a una con `dibujar` (lo de siempre) y,
//! si está, en lote con `dibujo::teselas` (índice espacial + rayon). Primero con la caché de glifos fría y luego
//! caliente (lo que pasa al volver a una zona). Y el desplazamiento medido entre la hoja base y una tesela (centroide
//! de una letra), en píxeles de pantalla.

#[path = "../tests/comun/mod.rs"]
mod comun;

use comun::*;
use pixpinpdf::Documento;
use std::time::Instant;

fn doc_de(contenido: String, ancho: f64, alto: f64, extra: impl FnOnce(&mut Escritor) -> Vec<(&'static str, V)>) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let mas = extra(&mut w);
    let cont = w.flujo(vec![], contenido.as_bytes());
    let raiz = w.reservar();
    let mut res = vec![("Font", d(vec![("F1", r(f1))]))];
    res.extend(mas);
    let p = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, ancho, alto)), ("Resources", d(res))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&Opciones { comprimir: true, ..Default::default() })
}

/// Un plano A1 apaisado: rejilla, 120 000 trazos cortos en todas direcciones y 3 000 rótulos.
pub fn plano() -> Vec<u8> {
    let (w, h) = (2384.0, 1684.0);
    let mut az = Azar(0x5eed_1234_9876_abcd);
    let mut c = String::with_capacity(8 << 20);
    c.push_str("0.2 w 0 0 0 RG\n");
    for i in 0..=120 {
        let x = i as f64 * w / 120.0;
        c.push_str(&format!("{x:.2} 0 m {x:.2} {h} l S\n"));
    }
    for i in 0..=80 {
        let y = i as f64 * h / 80.0;
        c.push_str(&format!("0 {y:.2} m {w} {y:.2} l S\n"));
    }
    c.push_str("0.35 w 0.1 0.1 0.5 RG\n");
    for _ in 0..120_000 {
        let x = (az.hasta(23_800) as f64) / 10.0;
        let y = (az.hasta(16_800) as f64) / 10.0;
        let dx = (az.hasta(400) as f64 - 200.0) / 10.0;
        let dy = (az.hasta(400) as f64 - 200.0) / 10.0;
        c.push_str(&format!("{x:.1} {y:.1} m {:.1} {:.1} l S\n", x + dx, y + dy));
    }
    c.push_str("0 g\n");
    for _ in 0..3_000 {
        let x = (az.hasta(23_000) as f64) / 10.0;
        let y = (az.hasta(16_700) as f64) / 10.0;
        let p = PALABRAS[az.hasta(PALABRAS.len())];
        c.push_str(&linea(x, y, 4.0 + az.hasta(4) as f64, format!("{p} {}", az.hasta(999)).as_bytes()));
    }
    doc_de(c, w, h, |_| vec![])
}

/// Un A4 de texto denso: 70 renglones de 9 puntos.
pub fn texto() -> Vec<u8> {
    let mut az = Azar(42);
    let mut c = String::new();
    for k in 0..70 {
        let mut s = String::new();
        while s.len() < 105 {
            s.push_str(PALABRAS[az.hasta(PALABRAS.len())]);
            s.push(' ');
        }
        c.push_str(&linea(40.0, 800.0 - k as f64 * 11.0, 9.0, s.as_bytes()));
    }
    doc_de(c, 595.0, 842.0, |_| vec![])
}

/// Un A4 con una foto de 1600×1200 (degradado con ruido, Flate) a toda la hoja y un pie de foto.
pub fn foto() -> Vec<u8> {
    let (iw, ih) = (1600usize, 1200usize);
    let mut px = Vec::with_capacity(iw * ih * 3);
    let mut az = Azar(7);
    for y in 0..ih {
        for x in 0..iw {
            let r = (x * 255 / iw) as u8;
            let g = (y * 255 / ih) as u8;
            let b = (az.hasta(64) + 96) as u8;
            px.extend_from_slice(&[r, g, b]);
        }
    }
    let c = format!("q 555 0 0 416 20 380 cm /Im1 Do Q\n{}", linea(20.0, 360.0, 10.0, b"Foto inventada para el banco"));
    doc_de(c, 595.0, 842.0, move |w| {
        let im = w.flujo(
            vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(iw as i64)), ("Height", n(ih as i64)), ("ColorSpace", nm("DeviceRGB")), ("BitsPerComponent", n(8)), ("Filter", nm("FlateDecode"))],
            &zlib(&px),
        );
        vec![("XObject", d(vec![("Im1", r(im))]))]
    })
}

const LADO: u32 = 256;
const PANTALLA: (f64, f64) = (1080.0, 2400.0);

/// Las teselas de lo que se ve, centrado en la página, a `zoom` sobre el ancho de la hoja: (nivel de escala, lista).
fn vistas(pw: f64, ph: f64, zoom: f64) -> (f64, Vec<(i64, i64)>) {
    let escala = PANTALLA.0 / pw * zoom; // píxeles por punto
    let (cx, cy) = (pw * escala / 2.0, ph * escala / 2.0);
    let (x0, x1) = (cx - PANTALLA.0 / 2.0, cx + PANTALLA.0 / 2.0);
    let (y0, y1) = ((cy - PANTALLA.1 / 2.0).max(0.0), (cy + PANTALLA.1 / 2.0).min(ph * escala));
    let l = LADO as f64;
    let mut v = Vec::new();
    for ty in (y0 / l).floor() as i64..=((y1 - 1.0) / l).floor() as i64 {
        for tx in (x0 / l).floor() as i64..=((x1 - 1.0) / l).floor() as i64 {
            v.push((tx, ty));
        }
    }
    (escala, v)
}

fn una_a_una(d: &Documento, escala: f64, ts: &[(i64, i64)], hilos: usize) -> f64 {
    let t = Instant::now();
    let siguiente = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..hilos {
            s.spawn(|| {
                let mut v = vec![0u8; (LADO * LADO * 4) as usize];
                loop {
                    let k = siguiente.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(&(tx, ty)) = ts.get(k) else { break };
                    let disp = [escala, 0.0, 0.0, escala, -(tx as f64 * LADO as f64), -(ty as f64 * LADO as f64)];
                    let _ = pixpinpdf::dibujo::dibujar_con(d, 0, disp, LADO, LADO, &mut v, Some([255; 4]), None, false);
                }
            });
        }
    });
    t.elapsed().as_secs_f64() * 1000.0
}

#[cfg(feature = "paralelo")]
fn en_lote(d: &Documento, escala: f64, ts: &[(i64, i64)]) -> Option<f64> {
    let pedido: Vec<pixpinpdf::dibujo::teselas::Tesela> = ts.iter().map(|&(x, y)| pixpinpdf::dibujo::teselas::Tesela { x, y }).collect();
    let mut buf = vec![0u8; pedido.len() * (LADO * LADO * 4) as usize];
    let t = Instant::now();
    pixpinpdf::dibujo::teselas::pintar_lote(d, 0, escala, LADO, &pedido, &mut buf, Some([255; 4]), None).ok()?;
    Some(t.elapsed().as_secs_f64() * 1000.0)
}

fn main() {
    let veces: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(3);
    for (nombre, pdf) in [("plano A1 (120 000 trazos + 3 000 rótulos)", plano()), ("A4 de texto denso", texto()), ("A4 con foto 1600×1200", foto())] {
        println!("== {nombre}: {} KB", pdf.len() / 1024);
        let d = Documento::desde_bytes(pdf.clone(), None).expect("abre");
        let t = Instant::now();
        let l = d.lista_de_dibujo(0).expect("lista");
        println!("  interpretar (lista): {:.1} ms, {} órdenes, {:.1} MB", t.elapsed().as_secs_f64() * 1000.0, l.ordenes.len(), l.memoria as f64 / 1e6);
        let (pw, ph) = d.pagina(0).unwrap().tamano();
        // La hoja base del teléfono (1080 px de ancho, letras finas), en frío: documento nuevo con la lista hecha.
        let mut base = f64::MAX;
        for _ in 0..veces {
            let d2 = Documento::desde_bytes(pdf.clone(), None).unwrap();
            d2.lista_de_dibujo(0).unwrap();
            let t = Instant::now();
            let _ = pixpinpdf::dibujo::dibujar_pagina(&d2, 0, PANTALLA.0 / pw);
            base = base.min(t.elapsed().as_secs_f64() * 1000.0);
        }
        println!("  hoja base a 1080 px, en frío: {base:.1} ms");
        for zoom in [2.0, 4.0, 8.0] {
            let (escala, ts) = vistas(pw, ph, zoom);
            // En frío: documento nuevo con la lista ya hecha (los glifos y las imágenes sin rasterizar).
            let mut frio = f64::MAX;
            let mut caliente = f64::MAX;
            let mut caliente4 = f64::MAX;
            for _ in 0..veces {
                let d2 = Documento::desde_bytes(pdf.clone(), None).unwrap();
                d2.lista_de_dibujo(0).unwrap();
                frio = frio.min(una_a_una(&d2, escala, &ts, 1));
                caliente = caliente.min(una_a_una(&d2, escala, &ts, 1));
                caliente4 = caliente4.min(una_a_una(&d2, escala, &ts, 4));
            }
            print!(
                "  {zoom}×: {} teselas de {LADO} | una a una, 1 hilo: frío {frio:.1} ms, caliente {caliente:.1} ms ({:.2} ms/tesela) | 4 hilos caliente {caliente4:.1} ms",
                ts.len(),
                caliente / ts.len() as f64
            );
            #[cfg(feature = "paralelo")]
            {
                let mut lote = f64::MAX;
                for _ in 0..veces {
                    let d2 = Documento::desde_bytes(pdf.clone(), None).unwrap();
                    d2.lista_de_dibujo(0).unwrap();
                    lote = lote.min(en_lote(&d2, escala, &ts).unwrap_or(f64::NAN));
                }
                print!(" | lote (rayon, frío) {lote:.1} ms");
            }
            println!();
        }
    }
}
