//! Pinta páginas de un PDF a PPM (P6, como `pdftoppm`) y mide.
//!
//!   cargo run --release --example dibujar -- archivo.pdf salida_prefijo [ppp=72] [paginas: 1-3 | todas] [--clave x]
//!   cargo run --release --example dibujar -- --banco archivo.pdf [veces=3]   (tiempos a 1×, 2× y 4×, y memoria)
//!
//! Los PPM salen sobre blanco (RGB), como `pdftoppm -r ppp`.

use pixpinpdf::Documento;
use std::io::Write;
use std::time::Instant;

fn ppm(ruta: &str, w: u32, h: u32, rgba: &[u8]) {
    let mut f = std::io::BufWriter::new(std::fs::File::create(ruta).expect("crear"));
    write!(f, "P6\n{} {}\n255\n", w, h).unwrap();
    let mut fila = Vec::with_capacity(w as usize * 3);
    for y in 0..h as usize {
        fila.clear();
        for x in 0..w as usize {
            let o = (y * w as usize + x) * 4;
            fila.extend_from_slice(&rgba[o..o + 3]);
        }
        f.write_all(&fila).unwrap();
    }
}

/// La memoria residente máxima del proceso (VmHWM), en KB.
fn pico_kb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmHWM")).and_then(|l| l.split_whitespace().nth(1).and_then(|x| x.parse().ok())))
        .unwrap_or(0)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if a.first().map(|s| s == "--banco").unwrap_or(false) {
        let ruta = &a[1];
        let veces: usize = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(3);
        let d = Documento::abrir(ruta, None).expect("abrir");
        let n = d.num_paginas();
        println!("{ruta}: {n} páginas");
        for i in 0..n.min(8) {
            let t = Instant::now();
            let l = d.lista_de_dibujo(i).expect("lista");
            let t_lista = t.elapsed().as_secs_f64() * 1000.0;
            print!("  p{} lista {:.1} ms ({} órdenes, {:.1} MB)", i + 1, t_lista, l.ordenes.len(), l.memoria as f64 / 1e6);
            for esc in [1.0, 2.0, 4.0] {
                let mut mejor = f64::MAX;
                for _ in 0..veces {
                    let t = Instant::now();
                    let _ = pixpinpdf::dibujo::dibujar_pagina(&d, i, esc).expect("dibujar");
                    mejor = mejor.min(t.elapsed().as_secs_f64() * 1000.0);
                }
                print!(" | {}×: {:.1} ms", esc, mejor);
            }
            println!();
            // Como el lector: la página a 4× en teselas de 512 px, en 1 y en 4 hilos (la lista ya hecha).
            for hilos in [1usize, 4] {
                let p = d.pagina(i).unwrap();
                let (w, h) = p.tamano();
                let (pw, ph) = ((w * 4.0).ceil() as u32, (h * 4.0).ceil() as u32);
                let teselas: Vec<(u32, u32)> = (0..ph.div_ceil(512)).flat_map(|ty| (0..pw.div_ceil(512)).map(move |tx| (tx, ty))).collect();
                let t = Instant::now();
                let siguiente = std::sync::atomic::AtomicUsize::new(0);
                std::thread::scope(|s| {
                    for _ in 0..hilos {
                        s.spawn(|| {
                            let mut v = vec![0u8; 512 * 512 * 4];
                            loop {
                                let k = siguiente.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                                let Some(&(tx, ty)) = teselas.get(k) else { break };
                                let disp = [4.0, 0.0, 0.0, 4.0, -(tx as f64 * 512.0), -(ty as f64 * 512.0)];
                                let _ = pixpinpdf::dibujo::dibujar(&d, i, disp, 512, 512, &mut v, Some([255, 255, 255, 255]), None);
                            }
                        });
                    }
                });
                println!("      4× en {} teselas de 512 px con {} hilo(s): {:.1} ms", teselas.len(), hilos, t.elapsed().as_secs_f64() * 1000.0);
            }
            // Y en frío: lista + pintar a 1×, documento recién abierto.
            let d2 = Documento::abrir(ruta, None).expect("abrir");
            let t = Instant::now();
            let _ = pixpinpdf::dibujo::dibujar_pagina(&d2, i, 1.0);
            println!("      en frío (abrir ya hecho, interpretar + pintar 1×): {:.1} ms", t.elapsed().as_secs_f64() * 1000.0);
        }
        println!("  memoria del proceso (pico): {:.1} MB; caché del dibujo: {:.1} MB", pico_kb() as f64 / 1024.0, d.dibujo_memoria() as f64 / 1e6);
        return;
    }
    if a.first().map(|s| s == "--texto").unwrap_or(false) {
        // --texto archivo.pdf carpeta-del-indice palabra: abrir, contar, texto de todas, buscar (1.ª y 2.ª vez).
        let (ruta, dir, q) = (&a[1], std::path::PathBuf::from(&a[2]), &a[3]);
        let t = Instant::now();
        let d = Documento::abrir(ruta, None).expect("abrir");
        let t_abrir = t.elapsed();
        let t = Instant::now();
        let n = d.num_paginas();
        let t_contar = t.elapsed();
        let t = Instant::now();
        let mut con_texto = 0;
        let mut letras = 0usize;
        for i in 0..n {
            if let Ok(tx) = d.texto_de_pagina(i) {
                let c = tx.texto_corrido().chars().filter(|c| !c.is_whitespace()).count();
                letras += c;
                if c > 20 {
                    con_texto += 1;
                }
            }
        }
        let t_texto = t.elapsed();
        let t = Instant::now();
        let r1 = d.buscar(q, Some(&dir), 4, 2000).map(|v| v.len()).unwrap_or(0);
        let t1 = t.elapsed();
        let t = Instant::now();
        let r2 = d.buscar(q, Some(&dir), 4, 2000).map(|v| v.len()).unwrap_or(0);
        let t2 = t.elapsed();
        println!(
            "{n} páginas: abrir {:?}, contar {:?}, texto de todas (1 hilo) {:?}: {con_texto} con texto, {letras} letras; buscar 1.ª {:?} ({r1} aciertos), 2.ª {:?} ({r2})",
            t_abrir, t_contar, t_texto, t1, t2
        );
        return;
    }
    let ruta = &a[0];
    let prefijo = &a[1];
    let ppp: f64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(72.0);
    let clave = a.iter().position(|x| x == "--clave").and_then(|i| a.get(i + 1)).cloned();
    let d = Documento::abrir(ruta, clave.as_deref().map(str::as_bytes)).expect("abrir");
    let n = d.num_paginas();
    let (ini, fin) = match a.get(3).map(|s| s.as_str()) {
        Some("todas") | None => (0, n),
        Some(r) => {
            let mut p = r.split('-');
            let x: usize = p.next().and_then(|v| v.parse().ok()).unwrap_or(1);
            let y: usize = p.next().and_then(|v| v.parse().ok()).unwrap_or(x);
            (x.saturating_sub(1), y.min(n))
        }
    };
    for i in ini..fin {
        let t = Instant::now();
        match pixpinpdf::dibujo::dibujar_pagina(&d, i, ppp / 72.0) {
            Ok((w, h, v, inf)) => {
                let digitos = n.to_string().len();
                ppm(&format!("{}-{:0width$}.ppm", prefijo, i + 1, width = digitos), w, h, &v);
                eprintln!("p{} {}x{} {:.1} ms órdenes={} avisos={}", i + 1, w, h, t.elapsed().as_secs_f64() * 1000.0, inf.ordenes, inf.avisos);
            }
            Err(e) => eprintln!("p{}: {}", i + 1, e),
        }
    }
}
