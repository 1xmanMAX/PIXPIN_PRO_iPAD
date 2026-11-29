//! Banco de pruebas de velocidad y tamano de pdfsqueeze.
//!
//! ```sh
//! cargo run --release -p pdfsqueeze-core --example banco -- generar <carpeta>
//! cargo run --release -p pdfsqueeze-core --example banco -- medir [-p perfiles] [-j hilos] <pdf>...
//! ```
//!
//! `generar` escribe el corpus sintetico (escaneo, fotos, texto largo, mixto)
//! con `testgen`. `medir` comprime cada PDF con cada perfil (por defecto los
//! cuatro) en un grupo de rayon de `-j` hilos (por defecto 2: la mitad de los
//! nucleos de un i3, como PinDesk) e imprime, por PDF y perfil, el tiempo
//! total, el de cada etapa y el tamano de salida.

use lopdf::dictionary;
use pdfsqueeze_core::images::{ColorKind, RawImage};
use pdfsqueeze_core::testgen::{self, ImgEnc, Synth};
use pdfsqueeze_core::{Options, Profile};
use std::path::Path;
use std::time::Instant;

struct Registro;

impl log::Log for Registro {
    fn enabled(&self, _: &log::Metadata) -> bool {
        true
    }
    fn log(&self, r: &log::Record) {
        eprintln!("[{:?}] {}", std::thread::current().id(), r.args());
    }
    fn flush(&self) {}
}

fn main() {
    if std::env::var_os("BANCO_LOG").is_some() {
        let _ = log::set_logger(&Registro);
        log::set_max_level(log::LevelFilter::Debug);
    }
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("generar") if args.len() >= 2 => {
            generar(Path::new(&args[1]));
            if let Some(fotos) = args.get(2) {
                fotos_reales(
                    Path::new(fotos),
                    &Path::new(&args[1]).join("fotos-reales.pdf"),
                );
            }
        }
        Some("medir") => medir(&args[1..]),
        Some("deflate") => comparar_deflate(&args[1..]),
        Some("mrc") => {
            // La pagina de la prueba `mrc_keeps_embedded_photo_legible`.
            let img = testgen::scanned_text_with_photo(1700, 2200);
            let opts = Options::from_profile(Profile::Small);
            let t = Instant::now();
            let l =
                pdfsqueeze_core::mrc::build(&img, &opts, pdfsqueeze_core::deflate::Effort::fast());
            println!(
                "{:?} en {} ms",
                l.map(|l| (l.bg_scale, l.fg_scale, l.ssim, l.total_len())),
                t.elapsed().as_millis()
            );
        }
        _ => {
            eprintln!(
                "uso: banco generar <carpeta> | banco medir [-p perfiles] [-j hilos] <pdf>..."
            );
            std::process::exit(2);
        }
    }
}

/// Grano de foto de verdad: sin el, las fotos sinteticas son degradados
/// que cualquier JPEG deja en nada.
fn con_grano(mut img: RawImage, semilla: u64) -> RawImage {
    let mut s = semilla | 1;
    for v in img.data.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        let n = (s % 23) as i32 - 11;
        *v = (*v as i32 + n).clamp(0, 255) as u8;
    }
    img
}

fn generar(dir: &Path) {
    std::fs::create_dir_all(dir).unwrap();
    let t = Instant::now();
    // 1. Escaneo: 20 hojas A4 a 300 ppp en JPEG color q90, a pagina entera.
    let mut s = Synth::new();
    for i in 0..20 {
        let img = testgen::scanned_text_seeded(2480, 3508, i);
        s.image_page(&img, ImgEnc::Jpeg(90), 0.0, 0.0, 612.0, 792.0);
    }
    std::fs::write(dir.join("escaneo-20.pdf"), s.finish()).unwrap();
    // 2. Fotos de movil: 12 de 4000x3000 en JPEG q92, dibujadas a 540x405 pt.
    let mut s = Synth::new();
    for i in 0..12 {
        let img = con_grano(testgen::photo_seeded(4000, 3000, i), i + 1);
        s.image_page(&img, ImgEnc::Jpeg(92), 36.0, 200.0, 540.0, 405.0);
    }
    std::fs::write(dir.join("fotos-12.pdf"), s.finish()).unwrap();
    // 3. Texto largo: 240 paginas, con un grafico plano cada 20.
    let mut s = Synth::new();
    for i in 0..240 {
        if i % 20 == 0 {
            let img = testgen::flat_graphic_seeded(1200, 800, i);
            s.image_page(&img, ImgEnc::Flate, 72.0, 300.0, 450.0, 300.0);
        } else {
            s.text_page(50);
        }
    }
    std::fs::write(dir.join("texto-240.pdf"), s.finish()).unwrap();
    // 4. Mixto: fotos sin comprimir, linea en gris de 8 bits, escaneo con foto.
    let mut s = Synth::new();
    for i in 0..4 {
        let img = con_grano(testgen::photo_seeded(1600, 1200, 30 + i), 7 + i);
        s.image_page(&img, ImgEnc::Raw, 36.0, 300.0, 540.0, 405.0);
        let img = testgen::bilevel_lineart_seeded(2400, 3000, i);
        s.image_page(&img, ImgEnc::Flate, 0.0, 0.0, 612.0, 792.0);
        s.text_page(40);
    }
    let img = testgen::scanned_text_with_photo(2480, 3508);
    s.image_page(&img, ImgEnc::Jpeg(88), 0.0, 0.0, 612.0, 792.0);
    let gris = RawImage {
        cs: ColorKind::Gray,
        ..testgen::bilevel_lineart(800, 800)
    };
    s.image_page(&gris, ImgEnc::Raw, 100.0, 100.0, 300.0, 300.0);
    std::fs::write(dir.join("mixto.pdf"), s.finish()).unwrap();
    eprintln!(
        "corpus en {} ({} ms)",
        dir.display(),
        t.elapsed().as_millis()
    );
}

/// Las fotos JPEG de `dir`, tal cual (`/DCTDecode`), una por pagina a
/// 540 pt de ancho: lo que sale de un movil pegado en un informe.
fn fotos_reales(dir: &Path, destino: &Path) {
    let mut s = Synth::new();
    let mut lista: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .collect();
    lista.sort();
    for f in lista {
        let bytes = std::fs::read(&f).unwrap();
        let Ok(img) = image::load_from_memory(&bytes) else {
            continue;
        };
        let (w, h) = (img.width(), img.height());
        let d = dictionary! {
            "Type" => "XObject", "Subtype" => "Image",
            "Width" => w as i64, "Height" => h as i64,
            "ColorSpace" => "DeviceRGB", "BitsPerComponent" => 8,
            "Filter" => "DCTDecode",
        };
        s.custom_image_page(d, bytes, 540.0, 540.0 * h as f32 / w as f32);
    }
    std::fs::write(destino, s.finish()).unwrap();
}

fn medir(args: &[String]) {
    let mut perfiles = vec![
        Profile::Lossless,
        Profile::Balanced,
        Profile::Small,
        Profile::Extreme,
    ];
    let mut hilos = 2usize;
    let mut ficheros = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-p" => {
                i += 1;
                perfiles = args[i]
                    .split(',')
                    .map(|p| match p {
                        "lossless" => Profile::Lossless,
                        "balanced" => Profile::Balanced,
                        "small" => Profile::Small,
                        "extreme" => Profile::Extreme,
                        otro => panic!("perfil desconocido: {otro}"),
                    })
                    .collect();
            }
            "-j" => {
                i += 1;
                hilos = args[i].parse().unwrap();
            }
            f => ficheros.push(f.to_string()),
        }
        i += 1;
    }
    let grupo = rayon::ThreadPoolBuilder::new()
        .num_threads(hilos)
        .build()
        .unwrap();
    println!("hilos={hilos}");
    for f in &ficheros {
        let bytes = std::fs::read(f).unwrap();
        let nombre = Path::new(f).file_name().unwrap().to_string_lossy();
        for &p in &perfiles {
            let opts = Options::from_profile(p);
            let t = Instant::now();
            let r = grupo.install(|| pdfsqueeze_core::compress(&bytes, &opts));
            let ms = t.elapsed().as_millis();
            match r {
                Ok((out, rep)) => {
                    let etapas: Vec<String> = rep
                        .stages
                        .iter()
                        .map(|s| format!("{}={}", s.name, s.elapsed_ms))
                        .collect();
                    println!(
                        "{nombre:<18} {:<9} {:>7} ms  {:>9} -> {:>9} B ({:>5.1} %){}  [{}]",
                        format!("{p:?}").to_lowercase(),
                        ms,
                        bytes.len(),
                        out.len(),
                        100.0 * out.len() as f64 / bytes.len() as f64,
                        if rep.returned_original {
                            " original"
                        } else {
                            ""
                        },
                        etapas.join(" ")
                    );
                    if std::env::var_os("BANCO_IMAGENES").is_some() {
                        for d in &rep.images {
                            println!(
                                "    obj {} {}x{} {} {}B -> {} {}B ssim={:?}",
                                d.object,
                                d.width,
                                d.height,
                                d.before_filter,
                                d.before_bytes,
                                d.action,
                                d.after_bytes,
                                d.ssim
                            );
                        }
                    }
                    if let Ok(dir) = std::env::var("BANCO_SALIDA") {
                        let destino = Path::new(&dir).join(format!(
                            "{}-{}.pdf",
                            nombre.trim_end_matches(".pdf"),
                            format!("{p:?}").to_lowercase()
                        ));
                        std::fs::write(destino, &out).unwrap();
                    }
                }
                Err(e) => println!("{nombre:<18} {p:?}: error {e}"),
            }
        }
    }
}

/// Cada flujo de cada PDF, descomprimido, por cada codificador: bytes y ms.
fn comparar_deflate(ficheros: &[String]) {
    use std::io::Write;
    let niveles: [(&str, u32); 4] = [("zlib-1", 1), ("zlib-6", 6), ("zlib-9", 9), ("zlib-9b", 9)];
    for f in ficheros {
        let doc = lopdf::Document::load(f).unwrap();
        let planos: Vec<Vec<u8>> = doc
            .objects
            .values()
            .filter_map(|o| o.as_stream().ok())
            .filter(|s| s.dict.get(b"Subtype").and_then(|o| o.as_name()).ok() != Some(b"Image"))
            .filter_map(|s| s.get_plain_content().ok())
            .collect();
        let total: usize = planos.iter().map(Vec::len).sum();
        println!("{f}: {} flujos, {total} B sin comprimir", planos.len());
        for (nombre, nivel) in niveles {
            let t = Instant::now();
            let n: usize = planos
                .iter()
                .map(|p| {
                    let mut e = flate2::write::ZlibEncoder::new(
                        Vec::new(),
                        flate2::Compression::new(nivel),
                    );
                    e.write_all(p).unwrap();
                    e.finish().unwrap().len()
                })
                .sum();
            println!("  {nombre:<10} {n:>9} B {:>7} ms", t.elapsed().as_millis());
        }
        for it in [1u8, 5] {
            let t = Instant::now();
            let e = pdfsqueeze_core::deflate::Effort {
                zopfli_iterations: it,
                zopfli_max_bytes: 1 << 20,
                level: 9,
            };
            let n: usize = planos
                .iter()
                .map(|p| pdfsqueeze_core::deflate::zlib(p, e).len())
                .sum();
            println!(
                "  zopfli-{it:<3} {n:>9} B {:>7} ms",
                t.elapsed().as_millis()
            );
        }
    }
}
