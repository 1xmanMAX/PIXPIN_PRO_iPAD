//! **Fuzzing corto por mutación** (sin cargo-fuzz, que pide la cadena nightly): se estropean PDFs de prueba de mil
//! maneras (bytes cambiados, cortes, trozos metidos o repetidos, números tocados) y se hace con cada uno todo lo que
//! hace la app. Nada puede entrar en pánico ni tardar de más. `LECTOR_PDF_FUZZ=n` sube las vueltas.

mod comun;
use comun::*;
use pixpinpdf::Documento;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::{Duration, Instant};

fn semillas() -> Vec<Vec<u8>> {
    let pags: Vec<String> = (0..4)
        .map(|i| {
            let mut c = linea(72.0, 700.0, 12.0, &lat1(&format!("Página {i} con texto")));
            c += "BT /F1 10 Tf 72 600 Td [(Uno)-300(dos)] TJ 0 -14 Td (tres) ' ET q 1 0 0 1 10 10 cm Q";
            c
        })
        .collect();
    vec![
        sencillo(&pags, &Opciones::default()),
        sencillo(&pags, &Opciones { paquetes: true, comprimir: true, ..Default::default() }),
        sencillo(&pags, &Opciones { xref_flujo: true, comprimir: true, cifrado: Some((Cifra::Aes128, String::new(), "x".into())), ..Default::default() }),
        sencillo(&pags, &Opciones { comprimir: true, cifrado: Some((Cifra::Rc4_128, String::new(), "x".into())), ..Default::default() }),
        grande(15, 6, (3, "aguja"), &Opciones { paquetes: true, comprimir: true, ..Default::default() }),
    ]
}

fn mutar(b: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut v = b.to_vec();
    let veces = 1 + az.hasta(6);
    for _ in 0..veces {
        if v.is_empty() {
            break;
        }
        let p = az.hasta(v.len());
        match az.hasta(8) {
            0 => v[p] = az.sig() as u8,
            1 => v.truncate(p),
            2 => {
                let junk: Vec<u8> = (0..az.hasta(64)).map(|_| az.sig() as u8).collect();
                v.splice(p..p, junk);
            }
            3 => {
                let l = az.hasta(200).min(v.len() - p);
                let trozo = v[p..p + l].to_vec();
                let q = az.hasta(v.len());
                v.splice(q..q, trozo);
            }
            4 => {
                // Un dígito por otro (desplazamientos, largos, números de objeto).
                if let Some(k) = v[p..].iter().position(|c| c.is_ascii_digit()) {
                    v[p + k] = b'0' + az.hasta(10) as u8;
                }
            }
            5 => {
                let l = az.hasta(100).min(v.len() - p);
                v.drain(p..p + l);
            }
            6 => {
                let cosas: [&[u8]; 8] = [b"<<", b">>", b"[", b"]", b"(", b"stream", b"endobj", b" 0 R"];
                let c = cosas[az.hasta(cosas.len())];
                v.splice(p..p, c.iter().copied());
            }
            _ => {
                // Un número enorme.
                v.splice(p..p, b"99999999999".iter().copied());
            }
        }
    }
    v
}

fn ejercitar(b: Vec<u8>) {
    let Ok(doc) = Documento::desde_bytes(b, None) else { return };
    let n = doc.num_paginas().min(30);
    let _ = doc.etiquetas();
    let _ = doc.indice_documento();
    let _ = doc.metadatos();
    let _ = pixpinpdf::json::info(&doc);
    for i in 0..n {
        let _ = doc.pagina(i).map(|p| p.tamano());
        let _ = doc.enlaces(i);
        let _ = doc.anotaciones(i);
        if let Ok(t) = doc.texto_de_pagina(i) {
            let _ = t.texto_corrido();
            let _ = pixpinpdf::json::renglones(&t);
        }
    }
    let _ = doc.buscar("texto dos", None, 1, 100);
}

#[test]
fn mutaciones_sin_panico() {
    let vueltas: usize = std::env::var("LECTOR_PDF_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(2500);
    let semillas = semillas();
    let mut az = Azar(0xD1B54A32D192ED03);
    let mut fallos = Vec::new();
    let mut lenta = Duration::ZERO;
    let t0 = Instant::now();
    for k in 0..vueltas {
        let s = &semillas[k % semillas.len()];
        let m = mutar(s, &mut az);
        let t = Instant::now();
        if catch_unwind(AssertUnwindSafe(|| ejercitar(m.clone()))).is_err() {
            fallos.push(m);
        }
        lenta = lenta.max(t.elapsed());
    }
    eprintln!("{vueltas} mutaciones en {:?}; la más lenta {:?}; pánicos {}", t0.elapsed(), lenta, fallos.len());
    if let Some(f) = fallos.first() {
        let ruta = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("fallo-fuzz.pdf");
        let _ = std::fs::write(&ruta, f);
        panic!("{} pánicos; el primero en {}", fallos.len(), ruta.display());
    }
    assert!(lenta < Duration::from_secs(5), "{lenta:?}");
}
