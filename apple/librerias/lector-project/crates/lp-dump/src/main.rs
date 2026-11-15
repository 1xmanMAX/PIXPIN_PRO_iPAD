//! lp-dump: vuelca un cronograma como JSON, lo compara con resultados de referencia y mide tiempos.
//!
//! ```text
//! lp-dump <archivo>                        el proyecto entero en JSON
//! lp-dump --cronograma <archivo>           el resumen que consume el visor de la app
//! lp-dump comparar <oraculo.json> [filtro] aciertos por formato y grupo de campos
//! lp-dump comparar-cronograma <carpeta-de-referencia> <carpeta-de-muestras> [filtro]
//! lp-dump tiempos <carpeta>                tiempo de lectura de cada archivo de una carpeta
//! ```

/// Como `println!`, pero sin panico si la salida se cierra antes (`lp-dump ... | head`).
macro_rules! di {
    ($($a:tt)*) => {{
        use std::io::Write;
        let _ = writeln!(std::io::stdout(), $($a)*);
    }};
}

mod comparar;

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let r = match args.first().map(String::as_str) {
        Some("comparar") if args.len() >= 2 => {
            comparar::con_oraculo(&args[1], args.get(2).map(String::as_str))
        }
        Some("comparar-cronograma") if args.len() >= 3 => {
            comparar::cronogramas(&args[1], &args[2], args.get(3).map(String::as_str))
        }
        Some("tiempos") if args.len() >= 2 => tiempos(Path::new(&args[1])),
        Some("--cronograma") if args.len() >= 2 => volcar(&args[1], true),
        Some(a) if !a.starts_with('-') => volcar(a, false),
        _ => {
            eprintln!("uso: lp-dump <archivo> | --cronograma <archivo> | comparar <oraculo.json> [filtro] | comparar-cronograma <ref> <muestras> [filtro] | tiempos <carpeta>");
            return ExitCode::from(2);
        }
    };
    match r {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

fn volcar(ruta: &str, cronograma: bool) -> Result<(), String> {
    let bytes = std::fs::read(ruta).map_err(|e| format!("{ruta}: {e}"))?;
    let p = lector_project::leer(&bytes, Some(ruta)).map_err(|e| e.to_string())?;
    di!(
        "{}",
        if cronograma {
            lector_project::cronograma::a_json(&p)
        } else {
            lector_project::json::a_json(&p)
        }
    );
    Ok(())
}

/// Todos los archivos legibles (por extension) bajo una carpeta, en orden.
pub fn archivos(raiz: &Path) -> Vec<PathBuf> {
    let mut salida = Vec::new();
    let mut pila = vec![raiz.to_path_buf()];
    while let Some(d) = pila.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() {
                pila.push(p);
            } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| {
                matches!(
                    x.to_ascii_lowercase().as_str(),
                    "mpp" | "mpt" | "mpx" | "xml" | "xer"
                )
            }) {
                salida.push(p);
            }
        }
    }
    salida.sort();
    salida
}

fn tiempos(raiz: &Path) -> Result<(), String> {
    let lista = archivos(raiz);
    let mut por_formato: std::collections::BTreeMap<String, (usize, f64, usize, f64, String)> =
        Default::default();
    let (mut total, mut bytes_total, mut errores) = (0.0f64, 0usize, 0usize);
    for f in &lista {
        let Ok(b) = std::fs::read(f) else { continue };
        let t = Instant::now();
        let r = lector_project::leer(&b, f.to_str());
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        let clave = match &r {
            Ok(p) => p.propiedades.origen.texto().to_string(),
            Err(_) => {
                errores += 1;
                "(error)".to_string()
            }
        };
        let e = por_formato
            .entry(clave)
            .or_insert((0, 0.0, 0, 0.0, String::new()));
        e.0 += 1;
        e.1 += ms;
        e.2 += b.len();
        if ms > e.3 {
            e.3 = ms;
            e.4 = f.display().to_string();
        }
        total += ms;
        bytes_total += b.len();
    }
    di!(
        "{} archivos, {:.1} MB, {:.0} ms en total ({} con error)",
        lista.len(),
        bytes_total as f64 / 1e6,
        total,
        errores
    );
    for (k, (n, ms, bytes, peor, cual)) in por_formato {
        di!("  {k:8} {n:4} archivos  {ms:8.1} ms  media {:6.2} ms  {:6.1} MB/s  peor {peor:.1} ms ({cual})", ms / n as f64, bytes as f64 / 1e6 / (ms / 1000.0).max(1e-9));
    }
    Ok(())
}
