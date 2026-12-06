//! **Banco de pruebas en el ordenador**: mide abrir, contar, medir, sacar el texto y buscar en un PDF largo.
//!
//!   cargo run --release --example banco -- [ruta.pdf] [hilos]
//!
//! Sin ruta, genera uno inventado de 2400 páginas (con el escritor de las pruebas) y lo deja en BANCO_SALIDA (por
//! defecto `banco-2400.pdf` aquí) para comparar con lo de Kotlin. Los índices van junto al PDF, en `banco-indices/`.

#[path = "../tests/comun/mod.rs"]
mod comun;

use pixpinpdf::Documento;
use std::time::Instant;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let hilos: usize = args.get(2).and_then(|h| h.parse().ok()).unwrap_or(4);
    let ruta = match args.get(1) {
        Some(r) => r.clone(),
        None => {
            let salida = std::env::var("BANCO_SALIDA").unwrap_or_else(|_| "banco-2400.pdf".into());
            let t = Instant::now();
            let b = comun::grande(
                2400,
                45,
                (2222, "cláusula de penalidad por demora Q-2222"),
                &comun::Opciones { paquetes: true, comprimir: true, ..Default::default() },
            );
            std::fs::write(&salida, &b).expect("escribir");
            eprintln!("generado {salida}: {} bytes en {:?}", b.len(), t.elapsed());
            salida
        }
    };
    let dir = std::path::Path::new(&ruta).parent().unwrap_or(std::path::Path::new(".")).join("banco-indices");
    let _ = std::fs::remove_dir_all(&dir);

    let t = Instant::now();
    let doc = Documento::abrir(&ruta, None).expect("abre");
    let abrir = t.elapsed();
    let t = Instant::now();
    let n = doc.num_paginas();
    let contar = t.elapsed();
    let t = Instant::now();
    let g = pixpinpdf::json::geometria(&doc);
    let medir = t.elapsed();
    let t = Instant::now();
    let p0 = doc.texto_de_pagina(n / 2).expect("texto");
    let una = t.elapsed();
    let t = Instant::now();
    let ix = doc.indice_documento();
    let indice = t.elapsed();
    println!("archivo: {ruta}");
    println!("páginas: {n} ({} números de geometría), renglones en la del medio: {}, elementos del índice: {}", g.len(), p0.lineas.len(), ix.len());
    println!("abrir (mmap + xref):            {abrir:>12.2?}");
    println!("contar páginas (árbol):         {contar:>12.2?}");
    println!("tamaños de todas:               {medir:>12.2?}");
    println!("texto de una página:            {una:>12.2?}");
    println!("índice (outline):               {indice:>12.2?}");

    // Texto de todas, con un hilo.
    let d1 = Documento::abrir(&ruta, None).unwrap();
    let t = Instant::now();
    let mut chars = 0usize;
    for i in 0..n {
        chars += d1.extraer_pagina(i).map(|t| t.texto_corrido().len()).unwrap_or(0);
    }
    let todo1 = t.elapsed();
    println!("texto de todas, 1 hilo:         {todo1:>12.2?}  ({chars} bytes de texto)");
    // De ello, cuánto es leer el contenido (descomprimir e interpretar) y cuánto componer renglones.
    let (mut ti, mut tc) = (std::time::Duration::ZERO, std::time::Duration::ZERO);
    for i in 0..n {
        let p = d1.pagina(i).unwrap();
        let t = Instant::now();
        let g = pixpinpdf::texto::interprete::glifos_de_pagina(&d1, p).unwrap_or_default();
        ti += t.elapsed();
        let t = Instant::now();
        let (w, h) = p.tamano();
        let _ = pixpinpdf::texto::diseno::componer(&g, w, h);
        tc += t.elapsed();
    }
    println!("  de ello, intérprete {ti:.2?} y composición {tc:.2?}");

    let t = Instant::now();
    let r = doc.buscar("CLAUSULA de penalidad", Some(&dir), hilos, 1000).unwrap();
    let primera = t.elapsed();
    println!("1.ª búsqueda ({hilos} hilos, indexa): {primera:>12.2?}  → {} aciertos, página {:?}", r.len(), r.first().map(|a| a.pagina + 1));
    let t = Instant::now();
    let r = doc.buscar("zapata", Some(&dir), hilos, 1_000_000).unwrap();
    let segunda = t.elapsed();
    println!("2.ª búsqueda (en memoria):      {segunda:>12.2?}  → {} aciertos", r.len());
    let t = Instant::now();
    let doc2 = Documento::abrir(&ruta, None).unwrap();
    let r = doc2.buscar("cláusula", Some(&dir), hilos, 1000).unwrap();
    let disco = t.elapsed();
    println!("otro día (abrir + índice disco): {disco:>11.2?}  → {} aciertos", r.len());
    let tam: u64 = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.metadata().unwrap().len()).sum();
    println!("índice en disco: {} KB; caché de objetos: {} KB", tam / 1024, doc.memoria_en_cache() / 1024);
}
