//! **Banco de rendimiento de abrir, cargar y mover** (dic-2026, ver docs/rendimiento.md): lo que hace el lector del
//! teléfono con un PDF grande, medido de punta a punta en el ordenador, con PDFs **inventados** por
//! `herramientas/generar-banco-rendimiento.py` (nunca archivos de nadie).
//!
//!   python3 -I herramientas/generar-banco-rendimiento.py <carpeta>
//!   cargo run --release --example rendimiento -- <carpeta> [veces=3]
//!
//! Cada PDF se mide en **un proceso aparte** (el pico de RAM y las asignaciones son solo suyos) y con el archivo
//! **fuera de la caché del sistema** (`dd iflag=nocache`), como al abrirlo por primera vez en el teléfono:
//!
//! - **abrir**: `Documento::abrir` + las medidas de todas las páginas (lo que pide la app: `geometria`);
//! - **primera nítida**: desde antes de abrir hasta tener la hoja base de la página 1 a 1080 px (letras finas);
//! - **hojas al desplazar**: la hoja base de las páginas 2..=13, en frío, ms por hoja;
//! - **teselas**: lo que se ve de un teléfono de 1080×2400 a 2× y 4× en teselas de 256 px, en un hilo, ms por tesela
//!   (en frío: justo después de la hoja base; en caliente: al volver);
//! - **RAM**: el pico del proceso (VmHWM) y el del montón de Rust (contado aquí con un asignador que cuenta);
//! - **asignaciones**: cuántas y cuántos MB pidió todo lo anterior;
//! - **disco**: bytes que de verdad se leyeron del almacenamiento (`read_bytes` de /proc/self/io).
//!
//! Calidad: `-- --volcar <carpeta> <salida>` guarda la hoja base y las teselas en bruto, y
//! `-- --comparar <salida antes> <salida después>` dice cuánto difieren (los umbrales de tests/gpu.rs).
//!
//! Solo Linux (usa /proc). El resultado sale en una línea `R nombre clave=valor…` por PDF para las tablas.

use pixpinpdf::dibujo::{self, teselas};
use pixpinpdf::Documento;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::Instant;

struct Contador;
static ASIG: AtomicUsize = AtomicUsize::new(0);
static BYTES: AtomicUsize = AtomicUsize::new(0);
static VIVO: AtomicUsize = AtomicUsize::new(0);
static PICO: AtomicUsize = AtomicUsize::new(0);

unsafe impl GlobalAlloc for Contador {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        ASIG.fetch_add(1, Relaxed);
        BYTES.fetch_add(l.size(), Relaxed);
        let v = VIVO.fetch_add(l.size(), Relaxed) + l.size();
        PICO.fetch_max(v, Relaxed);
        System.alloc(l)
    }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        VIVO.fetch_sub(l.size(), Relaxed);
        System.dealloc(p, l)
    }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 {
        ASIG.fetch_add(1, Relaxed);
        BYTES.fetch_add(n, Relaxed);
        if n > l.size() {
            let v = VIVO.fetch_add(n - l.size(), Relaxed) + n - l.size();
            PICO.fetch_max(v, Relaxed);
        } else {
            VIVO.fetch_sub(l.size() - n, Relaxed);
        }
        System.realloc(p, l, n)
    }
}

#[global_allocator]
static A: Contador = Contador;

fn proc_campo(archivo: &str, campo: &str) -> u64 {
    std::fs::read_to_string(archivo)
        .ok()
        .and_then(|s| s.lines().find(|l| l.starts_with(campo)).and_then(|l| l.split_whitespace().nth(1).and_then(|v| v.parse().ok())))
        .unwrap_or(0)
}

fn leido() -> u64 {
    proc_campo("/proc/self/io", "read_bytes:")
}

fn ms(t: Instant) -> f64 {
    t.elapsed().as_secs_f64() * 1000.0
}

const LADO: u32 = 256;
const PANTALLA: (f64, f64) = (1080.0, 2400.0);

/// Las teselas de lo que se ve, centrado en la página, a `zoom` sobre el ancho de la hoja base.
fn vistas(pw: f64, ph: f64, zoom: f64) -> (f64, Vec<teselas::Tesela>) {
    let escala = PANTALLA.0 / pw * zoom;
    // En puntos de la vista: la pantalla mide 1080/escala × 2400/escala puntos.
    let (cx, cy, mw, mh) = (pw / 2.0, ph / 2.0, PANTALLA.0 / escala / 2.0, PANTALLA.1 / escala / 2.0);
    let caja = [cx - mw, (cy - mh).max(0.0), cx + mw, (cy + mh).min(ph)];
    (escala, teselas::cubren(caja, pw, ph, escala, LADO))
}

fn pintar(d: &Documento, p: usize, escala: f64, ts: &[teselas::Tesela]) -> f64 {
    let mut v = vec![0u8; (LADO * LADO * 4) as usize];
    let t = Instant::now();
    for &k in ts {
        teselas::pintar_tesela(d, p, escala, LADO, k, &mut v, Some([255; 4]), None).expect("tesela");
    }
    ms(t)
}

fn hoja_base(d: &Documento, p: usize) -> f64 {
    let (pw, _) = d.pagina(p).unwrap().tamano();
    let t = Instant::now();
    dibujo::dibujar_pagina(d, p, PANTALLA.0 / pw).expect("hoja");
    ms(t)
}

/// Mide un PDF (en este proceso). Devuelve la línea `R …`.
fn medir(ruta: &str) -> String {
    // Fuera de la caché del sistema: como recién descargado o tras reiniciar el teléfono.
    let _ = std::process::Command::new("sync").status();
    let _ = std::process::Command::new("dd").args([&format!("if={ruta}"), "iflag=nocache", "count=0"]).stderr(std::process::Stdio::null()).status();
    let (a0, b0, r0) = (ASIG.load(Relaxed), BYTES.load(Relaxed), leido());
    let t0 = Instant::now();
    let d = Documento::abrir(ruta, None).expect("abre");
    let geo: usize = d.paginas().len(); // = json::geometria: el árbol de páginas entero
    let abrir = ms(t0);
    let r_abrir = leido() - r0;
    let a_abrir = ASIG.load(Relaxed) - a0;
    PICO.store(VIVO.load(Relaxed), Relaxed);
    let t = Instant::now();
    let l = d.lista_de_dibujo(0).expect("lista");
    let lista = ms(t);
    let ordenes = l.ordenes.len();
    drop(l);
    // El pico del montón al interpretar la página 1 y lo que queda guardado (la lista y lo demás de la caché).
    let (pico_lista, vivo_lista) = (PICO.load(Relaxed), VIVO.load(Relaxed));
    PICO.store(VIVO.load(Relaxed), Relaxed);
    hoja_base(&d, 0);
    let pico_hoja = PICO.load(Relaxed);
    let primera = ms(t0);
    let r_primera = leido() - r0;
    // Desplazar: las 12 hojas siguientes (o las que haya), en frío.
    let siguientes: Vec<usize> = (1..geo.min(13)).collect();
    let t = Instant::now();
    for &p in &siguientes {
        hoja_base(&d, p);
    }
    let por_hoja = if siguientes.is_empty() { 0.0 } else { ms(t) / siguientes.len() as f64 };
    // Ampliar la página 1: lo que se ve a 2× y 4× (frío: recién pintada la hoja base; caliente: al volver).
    let (pw, ph) = d.pagina(0).unwrap().tamano();
    let mut teselas_txt = String::new();
    for zoom in [2.0, 4.0] {
        let (escala, ts) = vistas(pw, ph, zoom);
        let frio = pintar(&d, 0, escala, &ts);
        let caliente = pintar(&d, 0, escala, &ts);
        teselas_txt += &format!(
            " t{zoom}x_n={} t{zoom}x_frio={:.3} t{zoom}x_caliente={:.3}",
            ts.len(),
            frio / ts.len() as f64,
            caliente / ts.len() as f64
        );
    }
    let total = ms(t0);
    let pico_resto = PICO.load(Relaxed);
    let hwm = proc_campo("/proc/self/status", "VmHWM:");
    format!(
        "R {} paginas={geo} ordenes={ordenes} abrir_ms={abrir:.2} abrir_asig={a_abrir} abrir_disco_kb={} lista_ms={lista:.1} primera_ms={primera:.1} primera_disco_kb={} hoja_ms={por_hoja:.1}{teselas_txt} total_ms={total:.0} disco_kb={} asig={} asig_mb={:.1} monton_lista_mb={:.1} monton_guardado_mb={:.1} monton_hoja_mb={:.1} monton_pico_mb={:.1} rss_pico_mb={:.1}",
        std::path::Path::new(ruta).file_stem().unwrap().to_string_lossy(),
        r_abrir / 1024,
        r_primera / 1024,
        (leido() - r0) / 1024,
        ASIG.load(Relaxed) - a0,
        (BYTES.load(Relaxed) - b0) as f64 / 1e6,
        pico_lista as f64 / 1e6,
        vivo_lista as f64 / 1e6,
        pico_hoja as f64 / 1e6,
        pico_resto.max(pico_hoja).max(pico_lista) as f64 / 1e6,
        hwm as f64 / 1024.0,
    )
}

/// **La referencia de calidad**: la hoja base de las páginas 1 y 2 (letras finas) y lo que se ve a 2× y 4× de la 1, en
/// bruto (RGBA), para comparar el pintor de antes con el de después (`--comparar`).
fn volcar(dir: &str, salida: &str) {
    std::fs::create_dir_all(salida).unwrap();
    for nombre in ["plano", "texto", "escaneado", "fuentes"] {
        let d = Documento::abrir(&format!("{dir}/{nombre}.pdf"), None).expect("abre");
        for p in 0..2.min(d.num_paginas()) {
            let (pw, _) = d.pagina(p).unwrap().tamano();
            let (_, _, v, _) = dibujo::dibujar_pagina(&d, p, PANTALLA.0 / pw).unwrap();
            std::fs::write(format!("{salida}/{nombre}-hoja{p}.rgba"), v).unwrap();
        }
        let (pw, ph) = d.pagina(0).unwrap().tamano();
        for zoom in [2.0, 4.0] {
            let (escala, ts) = vistas(pw, ph, zoom);
            let mut todo = Vec::new();
            let mut v = vec![0u8; (LADO * LADO * 4) as usize];
            for &k in &ts {
                teselas::pintar_tesela(&d, 0, escala, LADO, k, &mut v, Some([255; 4]), None).unwrap();
                todo.extend_from_slice(&v);
            }
            std::fs::write(format!("{salida}/{nombre}-{zoom}x.rgba"), todo).unwrap();
        }
    }
}

/// Diferencia media por canal, máxima y % de canales que difieren más de 16 y de 64, archivo a archivo.
fn comparar(a: &str, b: &str) -> bool {
    let mut bien = true;
    let mut nombres: Vec<_> = std::fs::read_dir(a).unwrap().filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().to_string())).collect();
    nombres.sort();
    for n in nombres {
        let (x, y) = (std::fs::read(format!("{a}/{n}")).unwrap(), std::fs::read(format!("{b}/{n}")).unwrap_or_default());
        if x.len() != y.len() {
            println!("{n}: tamaños distintos");
            bien = false;
            continue;
        }
        let (mut suma, mut max, mut m16, mut m64) = (0u64, 0u8, 0usize, 0usize);
        for (p, q) in x.iter().zip(&y) {
            let dd = p.abs_diff(*q);
            suma += dd as u64;
            max = max.max(dd);
            m16 += (dd > 16) as usize;
            m64 += (dd > 64) as usize;
        }
        let media = suma as f64 / x.len() as f64;
        let (p16, p64) = (m16 as f64 * 100.0 / x.len() as f64, m64 as f64 * 100.0 / x.len() as f64);
        // Los mismos umbrales que tests/gpu.rs: media ≤ 1,5 y canales > 64 ≤ 1 %.
        let ok = media <= 1.5 && p64 <= 1.0;
        bien &= ok;
        println!("{n}: media {media:.3}, máx {max}, >16 {p16:.3} %, >64 {p64:.3} % {}", if ok { "" } else { "  <-- PEOR" });
    }
    bien
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("--uno") => {
            println!("{}", medir(&args[2]));
            return;
        }
        Some("--volcar") => return volcar(&args[2], &args[3]),
        Some("--comparar") => {
            if !comparar(&args[2], &args[3]) {
                std::process::exit(1);
            }
            return;
        }
        _ => {}
    }
    let dir = args.get(1).expect("uso: rendimiento <carpeta con los PDFs del banco> [veces]");
    let veces: usize = args.get(2).and_then(|v| v.parse().ok()).unwrap_or(3);
    let yo = std::env::current_exe().unwrap();
    for nombre in ["plano", "texto", "escaneado", "fuentes"] {
        let ruta = format!("{dir}/{nombre}.pdf");
        if !std::path::Path::new(&ruta).exists() {
            eprintln!("falta {ruta}");
            continue;
        }
        // La mediana de `veces` procesos (cada uno, en frío).
        let mut filas: Vec<Vec<(String, f64)>> = Vec::new();
        let mut cabeza = String::new();
        for _ in 0..veces {
            let s = std::process::Command::new(&yo).args(["--uno", &ruta]).output().expect("proceso");
            let linea = String::from_utf8_lossy(&s.stdout).lines().find(|l| l.starts_with("R ")).unwrap_or("").to_string();
            let mut it = linea.split_whitespace().skip(1);
            cabeza = it.next().unwrap_or("").to_string();
            filas.push(it.filter_map(|kv| kv.split_once('=').map(|(k, v)| (k.to_string(), v.parse().unwrap_or(f64::NAN)))).collect());
        }
        let mut out = format!("R {cabeza}");
        if let Some(f0) = filas.first() {
            for (i, (k, _)) in f0.iter().enumerate() {
                let mut v: Vec<f64> = filas.iter().filter_map(|f| f.get(i).map(|x| x.1)).collect();
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                out += &format!(" {k}={}", v[v.len() / 2]);
            }
        }
        println!("{out}");
    }
}
