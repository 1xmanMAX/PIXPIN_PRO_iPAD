//! **Prueba diferencial de los decodificadores propios** frente a los `hayro-*` (cajas negras) y frente a la
//! referencia que trae cada caso, en un corpus de casos sueltos:
//!
//!   cargo run --release --features hayro --example diferencial -- ccitt  carpeta/   (caso.bin + caso.json [+ caso.ref])
//!   cargo run --release --features hayro --example diferencial -- jbig2  carpeta/   (caso.jb2 [+ caso.glob] [+ caso.ref])
//!   cargo run --release --features hayro --example diferencial -- jpx    carpeta/   (caso.jp2/.j2k [+ caso.ref])
//!
//! `.ref`: para CCITT y JBIG2, los bits (1 = negro) en filas empaquetadas; para JPX, las muestras de 8 bits
//! entrelazadas (como las da `decodificar`). Imprime por caso: píxeles distintos de nuestro frente a la referencia y
//! frente a hayro, y los tiempos; al final, el resumen. Sin `--features hayro`, solo frente a la referencia.

use std::collections::HashMap;
use std::time::Instant;

fn json_plano(s: &str) -> HashMap<String, String> {
    let mut m = HashMap::new();
    for par in s.trim().trim_start_matches('{').trim_end_matches('}').split(',') {
        let mut it = par.splitn(2, ':');
        if let (Some(k), Some(v)) = (it.next(), it.next()) {
            m.insert(k.trim().trim_matches('"').to_string(), v.trim().trim_matches('"').to_string());
        }
    }
    m
}

fn distintos(a: &[u8], b: &[u8], ancho_bits: usize, filas: usize) -> usize {
    // Bits distintos en las `filas` primeras filas (los de relleno del final de cada fila no cuentan).
    let bf = ancho_bits.div_ceil(8);
    let mut d = 0;
    for y in 0..filas {
        for x in 0..ancho_bits {
            let o = y * bf + x / 8;
            let m = 0x80u8 >> (x % 8);
            let va = a.get(o).map(|v| v & m != 0);
            let vb = b.get(o).map(|v| v & m != 0);
            if va != vb {
                d += 1;
            }
        }
    }
    d
}

#[cfg(feature = "hayro")]
fn hayro_ccitt(datos: &[u8], p: &pixpinpdf::codecs::ccitt::Parametros) -> Option<Vec<u8>> {
    struct S {
        col: u32,
        d: Vec<u8>,
    }
    impl hayro_ccitt::Decoder for S {
        fn push_row(&mut self, cambios: &[u32]) {
            let bf = (self.col as usize).div_ceil(8);
            let base = self.d.len();
            self.d.resize(base + bf, 0);
            let mut i = 0;
            while i < cambios.len() {
                let a = cambios[i].min(self.col);
                let z = cambios.get(i + 1).copied().unwrap_or(self.col).min(self.col);
                for x in a..z {
                    self.d[base + (x / 8) as usize] |= 0x80 >> (x % 8);
                }
                i += 2;
            }
        }
    }
    let modo = if p.k < 0 {
        hayro_ccitt::EncodingMode::Group4
    } else if p.k == 0 {
        hayro_ccitt::EncodingMode::Group3_1D
    } else {
        hayro_ccitt::EncodingMode::Group3_2D
    };
    let a = hayro_ccitt::DecodeSettings {
        columns: p.columnas,
        rows: p.filas,
        end_of_block: p.fin_de_bloque,
        end_of_line: p.fin_de_linea,
        rows_are_byte_aligned: p.alineado,
        encoding: modo,
        strict: false,
    };
    let mut ctx = hayro_ccitt::DecoderContext::new(a);
    let mut s = S { col: p.columnas, d: Vec::new() };
    let _ = hayro_ccitt::decode(datos, &mut s, &mut ctx);
    Some(s.d)
}

#[cfg(feature = "hayro")]
fn hayro_jbig2(datos: &[u8], globales: Option<&[u8]>) -> Option<(u32, u32, Vec<u8>)> {
    struct S {
        w: u32,
        fila: Vec<u8>,
        x: u32,
        d: Vec<u8>,
    }
    impl S {
        fn poner(&mut self, negro: bool) {
            if self.x < self.w && negro {
                self.fila[(self.x / 8) as usize] |= 0x80 >> (self.x % 8);
            }
            self.x += 1;
        }
    }
    impl hayro_jbig2::Decoder for S {
        fn push_pixel(&mut self, black: bool) {
            self.poner(black);
        }
        fn push_pixel_chunk(&mut self, black: bool, n: u32) {
            for _ in 0..n * 8 {
                self.poner(black);
            }
        }
        fn next_line(&mut self) {
            self.d.extend_from_slice(&self.fila);
            self.fila.iter_mut().for_each(|b| *b = 0);
            self.x = 0;
        }
    }
    let a = hayro_jbig2::DecodeSettings::default();
    let g = match globales {
        Some(g) => Some(hayro_jbig2::Globals::new(g, &a).ok()?),
        None => None,
    };
    let p = hayro_jbig2::Page::new_embedded(datos, g.as_ref(), &a).ok()?;
    let (w, h) = (p.width(), p.height());
    let mut s = S { w, fila: vec![0; (w as usize).div_ceil(8)], x: 0, d: Vec::new() };
    p.decode(&mut s).ok()?;
    Some((w, h, s.d))
}

fn jbig2(carpeta: &str, r: &mut Resumen) {
    let mut nombres: Vec<_> = std::fs::read_dir(carpeta).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "jb2").unwrap_or(false)).collect();
    nombres.sort();
    for ruta in nombres {
        let datos = std::fs::read(&ruta).unwrap();
        let glob = std::fs::read(ruta.with_extension("glob")).ok();
        let veces = (400_000 / (datos.len() + 1000)).clamp(1, 20);
        let t = Instant::now();
        let mut s = None;
        for _ in 0..veces {
            s = pixpinpdf::codecs::jbig2::decodificar_pdf(&datos, glob.as_deref());
        }
        let t_n = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
        r.t_nuestro += t_n;
        r.casos += 1;
        let mut linea = format!("{:44} {:8} B nuestro {:8.2} ms", ruta.file_name().unwrap().to_string_lossy(), datos.len(), t_n);
        match &s {
            Some((m, e)) => linea += &format!(" {}×{} err {e}", m.w, m.h),
            None => linea += " NADA",
        }
        if let (Ok(rf), Some((m, _))) = (std::fs::read(ruta.with_extension("ref")), &s) {
            let d = distintos(&m.d, &rf, m.w as usize, m.h as usize);
            r.con_ref += 1;
            if d == 0 {
                r.iguales_ref += 1;
            }
            linea += &format!(" | ref: {d}");
        }
        #[cfg(feature = "hayro")]
        {
            let t = Instant::now();
            let mut h = None;
            for _ in 0..veces {
                h = hayro_jbig2(&datos, glob.as_deref());
            }
            let t_h = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
            r.t_hayro += t_h;
            match (&h, &s) {
                (Some((w, hh, hd)), Some((m, _))) => {
                    r.con_hayro += 1;
                    let d = if *w == m.w && *hh == m.h { distintos(&m.d, hd, m.w as usize, m.h as usize) } else { usize::MAX };
                    if d == 0 {
                        r.iguales_hayro += 1;
                    }
                    linea += &format!(" | hayro {t_h:8.2} ms {w}×{hh}: {d} distintos");
                }
                (Some(_), None) => {
                    r.con_hayro += 1;
                    linea += " | hayro sí, nuestro no";
                }
                (None, _) => linea += " | hayro no",
            }
        }
        println!("{linea}");
    }
}

struct Resumen {
    casos: usize,
    iguales_ref: usize,
    con_ref: usize,
    iguales_hayro: usize,
    con_hayro: usize,
    t_nuestro: f64,
    t_hayro: f64,
}

fn ccitt(carpeta: &str, r: &mut Resumen) {
    use pixpinpdf::codecs::ccitt::{decodificar, Parametros};
    let mut nombres: Vec<_> = std::fs::read_dir(carpeta).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|x| x == "bin").unwrap_or(false)).collect();
    nombres.sort();
    for ruta in nombres {
        let datos = std::fs::read(&ruta).unwrap();
        let j = json_plano(&std::fs::read_to_string(ruta.with_extension("json")).unwrap_or_default());
        let num = |k: &str, d: i64| j.get(k).and_then(|v| v.parse::<i64>().ok()).unwrap_or(d);
        let si = |k: &str, d: bool| j.get(k).map(|v| v == "true").unwrap_or(d);
        let p = Parametros {
            k: num("K", 0) as i32,
            columnas: num("Columns", 1728) as u32,
            filas: num("Rows", 0) as u32,
            alineado: si("EncodedByteAlign", false),
            fin_de_linea: si("EndOfLine", false),
            fin_de_bloque: si("EndOfBlock", true),
            negro_es_1: true,
            ..Default::default()
        };
        let t = Instant::now();
        let mut n = 0;
        let mut s = decodificar(&datos, &p);
        let veces = (2_000_000 / (datos.len() + 1000)).clamp(1, 50);
        for _ in 1..veces {
            s = decodificar(&datos, &p);
            n += 1;
        }
        let t_n = t.elapsed().as_secs_f64() * 1000.0 / (n + 1) as f64;
        r.t_nuestro += t_n;
        r.casos += 1;
        let filas = p.filas as usize;
        let mut linea = format!("{:48} {:6} B nuestro {:7.3} ms err {}", ruta.file_name().unwrap().to_string_lossy(), datos.len(), t_n, s.errores);
        if let Ok(rf) = std::fs::read(ruta.with_extension("ref")) {
            let d = distintos(&s.datos, &rf, p.columnas as usize, filas);
            r.con_ref += 1;
            if d == 0 {
                r.iguales_ref += 1;
            }
            linea += &format!(" | ref: {d} distintos");
        }
        #[cfg(feature = "hayro")]
        {
            let t = Instant::now();
            let mut h = hayro_ccitt(&datos, &p);
            for _ in 1..veces {
                h = hayro_ccitt(&datos, &p);
            }
            let t_h = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
            r.t_hayro += t_h;
            if let Some(h) = h {
                let d = distintos(&s.datos, &h, p.columnas as usize, filas.max(h.len() / (p.columnas as usize).div_ceil(8)));
                r.con_hayro += 1;
                if d == 0 {
                    r.iguales_hayro += 1;
                }
                linea += &format!(" | hayro {t_h:7.3} ms: {d} distintos");
            }
        }
        println!("{linea}");
    }
}

/// Lo nuestro de un JPX: (ancho, alto, canales con alfa al final, muestras de 8 bits entrelazadas).
fn jpx_nuestro(d: &[u8]) -> Option<(u32, u32, usize, Vec<u8>)> {
    let im = pixpinpdf::codecs::jpx::decodificar(d, &pixpinpdf::codecs::jpx::Opciones { max_pixeles: u64::MAX, ..Default::default() }).ok()?;
    let n = im.n + im.alfa.is_some() as usize;
    let mut v = Vec::with_capacity(im.w as usize * im.h as usize * n);
    for i in 0..(im.w * im.h) as usize {
        v.extend_from_slice(&im.datos[i * im.n..(i + 1) * im.n]);
        if let Some(a) = &im.alfa {
            v.push(a[i]);
        }
    }
    Some((im.w, im.h, n, v))
}

#[cfg(feature = "hayro")]
fn jpx_hayro(d: &[u8]) -> Option<(u32, u32, usize, Vec<u8>)> {
    let a = hayro_jpeg2000::DecodeSettings::default();
    let img = hayro_jpeg2000::Image::new(d, &a).ok()?;
    let (w, h) = (img.width(), img.height());
    let n = img.color_space().num_channels() as usize + img.has_alpha() as usize;
    let mut ctx = hayro_jpeg2000::DecoderContext::default();
    let dec = img.decode(&mut ctx).ok()?;
    Some((w, h, n, dec.data_u8()))
}

/// (máximo, media) de la diferencia absoluta de dos listas de muestras.
fn dif(a: &[u8], b: &[u8]) -> (u32, f64) {
    let n = a.len().min(b.len()).max(1);
    let mut m = 0u32;
    let mut s = 0u64;
    for (x, y) in a.iter().zip(b) {
        let d = (*x as i32 - *y as i32).unsigned_abs();
        m = m.max(d);
        s += d as u64;
    }
    if a.len() != b.len() {
        m = 999;
    }
    (m, s as f64 / n as f64)
}

fn jpx(carpeta: &str, r: &mut Resumen) {
    let mut nombres: Vec<_> = std::fs::read_dir(carpeta)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.extension().map(|x| x == "jp2" || x == "j2k" || x == "jpx").unwrap_or(false))
        .collect();
    nombres.sort();
    let tol: u32 = std::env::var("JPX_TOL").ok().and_then(|x| x.parse().ok()).unwrap_or(1);
    for ruta in nombres {
        let datos = std::fs::read(&ruta).unwrap();
        let veces = (300_000 / (datos.len() + 1000)).clamp(1, 10);
        let t = Instant::now();
        let mut s = None;
        for _ in 0..veces {
            s = jpx_nuestro(&datos);
        }
        let t_n = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
        r.t_nuestro += t_n;
        r.casos += 1;
        let mut linea = format!("{:44} {:8} B nuestro {:8.2} ms", ruta.file_name().unwrap().to_string_lossy(), datos.len(), t_n);
        match &s {
            Some((w, h, n, _)) => linea += &format!(" {w}×{h}×{n}"),
            None => linea += " NADA",
        }
        if let (Ok(mut rf), Some((_, _, _, v))) = (std::fs::read(ruta.with_extension("ref")), &s) {
            let j = json_plano(&std::fs::read_to_string(ruta.with_extension("json")).unwrap_or_default());
            if j.get("modo").map(|m| m == "I;16").unwrap_or(false) {
                rf = rf.chunks_exact(2).map(|c| c[0]).collect();
            }
            let (m, media) = dif(v, &rf);
            r.con_ref += 1;
            if m <= tol {
                r.iguales_ref += 1;
            }
            linea += &format!(" | ref: máx {m} media {media:.3}");
        }
        #[cfg(feature = "hayro")]
        {
            let t = Instant::now();
            let mut h = None;
            for _ in 0..veces {
                h = jpx_hayro(&datos);
            }
            let t_h = t.elapsed().as_secs_f64() * 1000.0 / veces as f64;
            r.t_hayro += t_h;
            match (&h, &s) {
                (Some((w, hh, n, hd)), Some((_, _, _, v))) => {
                    r.con_hayro += 1;
                    let (m, media) = dif(v, hd);
                    if m <= tol {
                        r.iguales_hayro += 1;
                    }
                    linea += &format!(" | hayro {t_h:8.2} ms {w}×{hh}×{n}: máx {m} media {media:.3}");
                }
                (Some(_), None) => {
                    r.con_hayro += 1;
                    linea += " | hayro sí, nuestro no";
                }
                (None, _) => linea += " | hayro no",
            }
        }
        println!("{linea}");
    }
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut r = Resumen { casos: 0, iguales_ref: 0, con_ref: 0, iguales_hayro: 0, con_hayro: 0, t_nuestro: 0.0, t_hayro: 0.0 };
    match a.first().map(|s| s.as_str()) {
        Some("ccitt") => ccitt(&a[1], &mut r),
        Some("jbig2") => jbig2(&a[1], &mut r),
        Some("jpx") => jpx(&a[1], &mut r),
        Some("jbig2-archivo") => {
            let d = std::fs::read(&a[1]).unwrap();
            for pag in 1..=a.get(2).and_then(|x| x.parse().ok()).unwrap_or(1u32) {
                match pixpinpdf::codecs::jbig2::decodificar_archivo_pagina(&d, pag) {
                    Some((m, e)) => {
                        println!("página {pag}: {}×{} ({e} errores)", m.w, m.h);
                        for y in 0..m.h as i64 {
                            println!("{}", (0..m.w as i64).map(|x| if m.px(x, y) == 1 { '#' } else { '.' }).collect::<String>());
                        }
                    }
                    None => println!("página {pag}: nada"),
                }
            }
            return;
        }
        _ => {
            eprintln!("uso: diferencial ccitt|jbig2|jpx carpeta");
            return;
        }
    }
    println!(
        "\n{} casos | iguales a la referencia: {}/{} | iguales a hayro: {}/{} | tiempo total nuestro {:.1} ms, hayro {:.1} ms",
        r.casos, r.iguales_ref, r.con_ref, r.iguales_hayro, r.con_hayro, r.t_nuestro, r.t_hayro
    );
}
