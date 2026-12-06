//! El ejemplo de `docs/integracion.md` (lo que usaría el PC), para que compile siempre:
//!
//!   cargo run --release --no-default-features --features paralelo --example pc -- archivo.pdf

use pixpinpdf::{dibujo, ocr, Documento};
use std::path::Path;

fn main() -> Result<(), pixpinpdf::Error> {
    let ruta = std::env::args().nth(1).expect("archivo.pdf");
    let doc = Documento::abrir(&ruta, None)?;
    let n = doc.num_paginas();
    let (ancho, alto) = doc.pagina(0).map(|p| p.tamano()).unwrap_or((0.0, 0.0));
    println!("{n} páginas; la primera, {ancho:.0}×{alto:.0} pt");
    let t = doc.texto_de_pagina(0)?;
    for l in t.lineas.iter().take(5) {
        println!("  {} {:?}", l.texto, l.caja);
    }
    let dir = std::env::temp_dir().join("lector-pdf-ejemplo");
    let aciertos = doc.buscar("el", Some(&dir), 4, 20)?;
    println!("{} aciertos de «el»", aciertos.len());
    doc.dibujo_topes_de_pagina(30_000, 512 << 20);
    let (w, h, _rgba, inf) = dibujo::dibujar_pagina(&doc, 0, 2.0)?;
    println!("página 1 a 2×: {w}×{h}, {} órdenes, avisos {}", inf.ordenes, inf.avisos);
    let mut tesela = vec![0u8; 512 * 512 * 4];
    dibujo::dibujar(&doc, 0, [8.0, 0.0, 0.0, 8.0, 0.0, 0.0], 512, 512, &mut tesela, Some([255; 4]), None)?;
    ocr::poner_carpeta(Some(Path::new(&dir)));
    println!("páginas sin texto (para el OCR): {:?}", doc.paginas_sin_texto());
    Ok(())
}
