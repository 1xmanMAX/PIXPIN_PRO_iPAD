//! **Banco del dibujo por GPU** (fase 1, dic-2026; ver docs/gpu.md): las páginas inventadas de `examples/teselas.rs`
//! (plano A1 de 120 000 trazos, A4 de texto, A4 con foto) y lo que se ve en un teléfono a 2×, 4× y 8×, en teselas de
//! 256 px, pintado: con el pintor de siempre (1 hilo), con vello_cpu (la traducción, 1 hilo) y, si hay GPU, con
//! vello_hybrid. Para cada uno, ms por tesela (mejor de `veces`), cuántas teselas no se pueden traducir y cuántas
//! están **en blanco** (solo papel: la app las comparte en vez de guardar 256 KB por cada una).
//!
//!   cargo run --release --example gpu --features "vello-cpu gpu" [-- veces=3 software]
//!
//! `software`: acepta un adaptador de software (lavapipe) si no hay GPU; sus tiempos son de la CPU, no de una GPU.

#[path = "teselas.rs"]
#[allow(dead_code)]
mod banco;

use pixpinpdf::dibujo::teselas::{self, Tesela};
use pixpinpdf::{gpu, Documento};
use std::time::Instant;

const LADO: u32 = 256;
const PANTALLA: (f64, f64) = (1080.0, 2400.0);

fn vistas(pw: f64, ph: f64, zoom: f64) -> (f64, Vec<Tesela>) {
    let escala = PANTALLA.0 / pw * zoom;
    let (cx, cy) = (pw * escala / 2.0, ph * escala / 2.0);
    let caja = [(cx - PANTALLA.0 / 2.0) / escala, ((cy - PANTALLA.1 / 2.0).max(0.0)) / escala, (cx + PANTALLA.0 / 2.0) / escala, ((cy + PANTALLA.1 / 2.0).min(ph * escala)) / escala];
    (escala, teselas::cubren(caja, pw, ph, escala, LADO))
}

/// La memoria del proceso (VmRSS, en MB) en Linux; 0 en otros.
fn rss_mb() -> f64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with("VmRSS:")).and_then(|l| l.split_whitespace().nth(1)?.parse::<f64>().ok()))
        .map(|kb| kb / 1024.0)
        .unwrap_or(0.0)
}

fn mejor(veces: usize, mut f: impl FnMut() -> f64) -> f64 {
    (0..veces).map(|_| f()).fold(f64::MAX, f64::min)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let veces = args.iter().find_map(|a| a.strip_prefix("veces=")?.parse().ok()).unwrap_or(3usize);
    let software = args.iter().any(|a| a == "software");
    let rss0 = rss_mb();
    let t0 = Instant::now();
    let e = gpu::preparar(0, software, true);
    let arranque = t0.elapsed().as_secs_f64() * 1e3;
    println!("RAM del proceso: {rss0:.1} MB antes de la GPU, {:.1} MB con ella arrancada", rss_mb());
    let hay_gpu = matches!(e, gpu::Estado::Listo(_));
    match &e {
        gpu::Estado::Listo(d) => println!("GPU: {d} (arranque y sombreadores: {arranque:.0} ms)"),
        otro => println!("Sin GPU: {otro:?}"),
    }
    let n = (LADO * LADO * 4) as usize;
    let mut buf = vec![0u8; n];
    println!("\n| Página | Zoom | Teselas | En blanco | No traducibles | Pintor (ms/tesela) | vello_cpu (ms/tesela) | GPU (ms/tesela) | GPU: CPU al traducir (ms/tesela) |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (nombre, bytes) in [("Plano A1", banco::plano()), ("A4 de texto", banco::texto()), ("A4 con foto", banco::foto())] {
        let doc = Documento::desde_bytes(bytes, None).unwrap();
        let (pw, ph) = doc.pagina(0).unwrap().tamano();
        doc.lista_de_dibujo(0).unwrap();
        for zoom in [2.0, 4.0, 8.0] {
            let (escala, ts) = vistas(pw, ph, zoom);
            // Calentar las cachés (glifos, índice) para medir lo de «caliente».
            for t in &ts {
                teselas::pintar_tesela(&doc, 0, escala, LADO, *t, &mut buf, Some([255; 4]), None).unwrap();
            }
            let mut blancas = 0;
            for t in &ts {
                let inf = teselas::pintar_tesela(&doc, 0, escala, LADO, *t, &mut buf, Some([255; 4]), None).unwrap();
                if inf.pintadas == 0 && buf.chunks_exact(4).all(|p| p == [255, 255, 255, 255]) {
                    blancas += 1;
                }
            }
            let cpu = mejor(veces, || {
                let t = Instant::now();
                for te in &ts {
                    teselas::pintar_tesela(&doc, 0, escala, LADO, *te, &mut buf, Some([255; 4]), None).unwrap();
                }
                t.elapsed().as_secs_f64() * 1e3 / ts.len() as f64
            });
            let mut no = 0;
            for te in &ts {
                if gpu::pintar_tesela_vello_cpu(&doc, 0, escala, LADO, *te, &mut buf, Some([255; 4])).unwrap().is_err() {
                    no += 1;
                }
            }
            let vcpu = mejor(veces, || {
                let t = Instant::now();
                for te in &ts {
                    let _ = gpu::pintar_tesela_vello_cpu(&doc, 0, escala, LADO, *te, &mut buf, Some([255; 4])).unwrap();
                }
                t.elapsed().as_secs_f64() * 1e3 / ts.len() as f64
            });
            let (g, gt) = if hay_gpu {
                let mut gt = 0.0;
                let g = mejor(veces, || {
                    gpu::reiniciar_medidas();
                    let t = Instant::now();
                    for te in &ts {
                        gpu::pintar_tesela(&doc, 0, escala, LADO, *te, &mut buf, Some([255; 4]), None).unwrap();
                    }
                    let m = gpu::medidas();
                    gt = m.ns_traducir as f64 / 1e6 / m.teselas_gpu.max(1) as f64;
                    t.elapsed().as_secs_f64() * 1e3 / ts.len() as f64
                });
                (format!("{g:.2}"), format!("{gt:.2}"))
            } else {
                ("—".into(), "—".into())
            };
            println!("| {nombre} | {zoom}× | {} | {blancas} | {no} | {cpu:.2} | {vcpu:.2} | {g} | {gt} |", ts.len());
        }
    }
    if hay_gpu {
        println!("\nMemoria de la GPU reservada por wgpu: {:?} bytes; RAM del proceso al final: {:.1} MB", gpu::memoria_gpu(), rss_mb());
    }
}
