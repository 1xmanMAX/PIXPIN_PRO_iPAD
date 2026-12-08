//! **Banco del procesador** (dic-2026, docs/procesadores.md): lo mismo que mide «Medir este teléfono» en la app, pero
//! desde la terminal (el PC, o un binario de arm64 con qemu o en un teléfono con `adb shell`):
//!
//!   cargo run --release --example procesador [-- rondas=5]
//!
//! 1. Las funciones de la CPU detectadas al ejecutar.
//! 2. Los bucles calientes del pintor, antes (píxel a píxel con saltos) y ahora (sin saltos, vectorizados).
//! 3. ms por tesela de 256 px de lo que se ve de un teléfono de 1080×2400 a 2× y 4×, en las tres muestras inventadas
//!    ([pixpinpdf::banco]), en frío (documento nuevo con la lista hecha) y en caliente, con 1 hilo y con los de la
//!    máquina, sueltos o fijados a unos núcleos (la mitad de abajo, para ver lo que cuesta la afinidad).
//! 4. El lado de la tesela: 128, 256 y 512 px, en ms por megapíxel.

use pixpinpdf::banco::{self, Muestra};
use pixpinpdf::procesador;
use pixpinpdf::Documento;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

const PANTALLA: (f64, f64) = (1080.0, 2400.0);

/// Las teselas de lo que se ve, centrado en la página, a `zoom` sobre el ancho de la hoja.
fn vistas(pw: f64, ph: f64, zoom: f64, lado: u32) -> (f64, Vec<(i64, i64)>) {
    let escala = PANTALLA.0 / pw * zoom;
    let (cx, cy) = (pw * escala / 2.0, ph * escala / 2.0);
    let (x0, x1) = (cx - PANTALLA.0 / 2.0, cx + PANTALLA.0 / 2.0);
    let (y0, y1) = ((cy - PANTALLA.1 / 2.0).max(0.0), (cy + PANTALLA.1 / 2.0).min(ph * escala));
    let l = lado as f64;
    let mut v = Vec::new();
    for ty in (y0 / l).floor() as i64..=((y1 - 1.0) / l).floor() as i64 {
        for tx in (x0 / l).floor() as i64..=((x1 - 1.0) / l).floor() as i64 {
            v.push((tx, ty));
        }
    }
    (escala, v)
}

/// Pinta `ts` en `hilos` hilos (cada uno toma la siguiente, como el despachador de la app); `cpus`: a qué núcleos se
/// fija cada hilo. Devuelve ms en total.
fn pintar(d: &Documento, escala: f64, lado: u32, ts: &[(i64, i64)], hilos: usize, cpus: Option<&[usize]>) -> f64 {
    let t = Instant::now();
    let siguiente = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..hilos {
            s.spawn(|| {
                if let Some(c) = cpus {
                    procesador::fijar_hilo(c);
                }
                let mut v = vec![0u8; (lado * lado * 4) as usize];
                loop {
                    let k = siguiente.fetch_add(1, Ordering::Relaxed);
                    let Some(&(x, y)) = ts.get(k) else { break };
                    let _ = pixpinpdf::dibujo::teselas::pintar_tesela(
                        d,
                        0,
                        escala,
                        lado,
                        pixpinpdf::dibujo::teselas::Tesela { x, y },
                        &mut v,
                        Some([255; 4]),
                        None,
                    );
                }
            });
        }
    });
    t.elapsed().as_secs_f64() * 1000.0
}

fn nuevo(pdf: &[u8]) -> Documento {
    let d = Documento::desde_bytes(pdf.to_vec(), None).expect("abre");
    d.lista_de_dibujo(0).expect("lista");
    d
}

fn main() {
    let rondas: usize = std::env::args().nth(1).and_then(|v| v.parse().ok()).unwrap_or(5);
    let f = procesador::funciones();
    let nucleos = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    println!("CPU: {} · {nucleos} núcleos · arquitectura {}", procesador::texto(f), std::env::consts::ARCH);

    println!("\n== Bucles calientes (ns por tesela de 256 px, mejor de varias)");
    for n in procesador::medir_nucleos(400) {
        println!("  {:<20} antes {:>8} ns · ahora {:>8} ns · ×{:.2}", n.nombre, n.antes_ns, n.ahora_ns, n.antes_ns as f64 / n.ahora_ns.max(1) as f64);
    }

    let mitad: Vec<usize> = (0..nucleos.div_ceil(2)).collect();
    println!("\n== ms por tesela de 256 px (lo que se ve de 1080×2400; mejor de {rondas})");
    for m in Muestra::TODAS {
        let pdf = banco::pdf(m);
        let d0 = nuevo(&pdf);
        let (pw, ph) = d0.pagina(0).unwrap().tamano();
        for zoom in [2.0, 4.0] {
            let (escala, ts) = vistas(pw, ph, zoom, 256);
            let n = ts.len() as f64;
            let mut frio = f64::MAX;
            let mut caliente = f64::MAX;
            let mut todos = f64::MAX;
            let mut fijados = f64::MAX;
            for _ in 0..rondas {
                let d = nuevo(&pdf);
                frio = frio.min(pintar(&d, escala, 256, &ts, 1, None));
                caliente = caliente.min(pintar(&d, escala, 256, &ts, 1, None));
                todos = todos.min(pintar(&d, escala, 256, &ts, nucleos, None));
                fijados = fijados.min(pintar(&d, escala, 256, &ts, mitad.len(), Some(&mitad)));
            }
            println!(
                "  {:<6} {zoom}× {:>3} teselas | 1 hilo: frío {:.3} · caliente {:.3} | {nucleos} hilos sueltos {:.3} | {} fijados a {:?} {:.3}",
                m.nombre(),
                ts.len(),
                frio / n,
                caliente / n,
                todos / n,
                mitad.len(),
                mitad,
                fijados / n
            );
        }
    }

    println!("\n== Lado de la tesela (ms por megapíxel, 1 hilo, en caliente; 4× sobre la hoja)");
    for m in Muestra::TODAS {
        let pdf = banco::pdf(m);
        let d = nuevo(&pdf);
        let (pw, ph) = d.pagina(0).unwrap().tamano();
        let mut linea = format!("  {:<6}", m.nombre());
        for lado in [128u32, 256, 512] {
            let (escala, ts) = vistas(pw, ph, 4.0, lado);
            pintar(&d, escala, lado, &ts, 1, None);
            let mut mejor = f64::MAX;
            for _ in 0..rondas {
                mejor = mejor.min(pintar(&d, escala, lado, &ts, 1, None));
            }
            let mpx = ts.len() as f64 * (lado * lado) as f64 / 1e6;
            linea += &format!(" | {lado}: {:.2} ms/MPx ({:.3} ms/tesela)", mejor / mpx, mejor / ts.len() as f64);
        }
        println!("{linea}");
    }
}
