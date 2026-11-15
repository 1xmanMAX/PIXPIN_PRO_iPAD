//! Los PDF con contrasena de `muestras/` (los de Android: `ConClaveTest.kt` y
//! `PdfDeHerramientasTest.kt`). Cada esquema se descifra con la buena y con
//! la de propietario, y da `None` —sin lanzar— con una mala.

use std::io::Read;
use std::path::PathBuf;

use super::sintaxis::{Archivo, Valor, en, nombre};
use super::*;

fn muestra(n: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("muestras")
        .join(n);
    std::fs::read(&p).unwrap_or_else(|_| panic!("falta {}", p.display()))
}

const TEXTO: &str = "PinDesk secreto 42";

/// Una cadena de texto de PDF: UTF-16 con su marca, o PDFDocEncoding
/// (≈ Latin-1).
fn texto_pdf(b: &[u8]) -> String {
    if b.starts_with(&[0xFE, 0xFF]) {
        let u: Vec<u16> = b[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        String::from_utf16_lossy(&u)
    } else {
        b.iter().map(|&c| c as char).collect()
    }
}

fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

/// Flate a secas: un flujo mal descifrado no infla.
fn inflar(datos: &[u8]) -> Option<Vec<u8>> {
    let mut z = flate2::read::ZlibDecoder::new(datos);
    let mut out = Vec::new();
    match z.read_to_end(&mut out) {
        Ok(_) => Some(out),
        Err(_) if !out.is_empty() => Some(out),
        Err(_) => None,
    }
}

fn filtros(a: &Archivo, d: &sintaxis::Dicc) -> Vec<Vec<u8>> {
    match a.resolver(en(d, "Filter")) {
        Some(Valor::Nombre(n)) => vec![n],
        Some(Valor::Lista(l)) => l
            .iter()
            .filter_map(|v| match a.resolver(Some(v)) {
                Some(Valor::Nombre(n)) => Some(n),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

/// ASCII85 (reportlab lo pone delante de Flate).
fn a85(datos: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut grupo: Vec<u32> = Vec::new();
    for &c in datos {
        match c {
            b'~' => break,
            b'z' if grupo.is_empty() => out.extend_from_slice(&[0; 4]),
            b'!'..=b'u' => {
                grupo.push((c - b'!') as u32);
                if grupo.len() == 5 {
                    let v = grupo
                        .iter()
                        .fold(0u32, |acc, &d| acc.wrapping_mul(85).wrapping_add(d));
                    out.extend_from_slice(&v.to_be_bytes());
                    grupo.clear();
                }
            }
            _ if super::sintaxis::es_blanco(c) => {}
            _ => return None,
        }
    }
    if !grupo.is_empty() {
        let n = grupo.len();
        grupo.resize(5, 84);
        let v = grupo
            .iter()
            .fold(0u32, |acc, &d| acc.wrapping_mul(85).wrapping_add(d));
        out.extend_from_slice(&v.to_be_bytes()[..n - 1]);
    }
    Some(out)
}

/// Los datos de un flujo con sus filtros (Flate y ASCII85); `None` si uno
/// no se deshace, que con un flujo mal descifrado es lo que pasa.
fn deshacer(a: &Archivo, d: &sintaxis::Dicc, datos: &[u8]) -> Option<Vec<u8>> {
    let mut v = datos.to_vec();
    for f in filtros(a, d) {
        v = match f.as_slice() {
            b"FlateDecode" | b"Fl" => inflar(&v)?,
            b"ASCII85Decode" | b"A85" => a85(&v)?,
            _ => return Some(v),
        };
    }
    Some(v)
}

fn datos_de(a: &Archivo, v: &Valor) -> Vec<u8> {
    match v {
        Valor::Flujo(d, datos) => deshacer(a, d, datos).unwrap_or_default(),
        _ => Vec::new(),
    }
}

fn contenido(a: &Archivo, pagina: u32) -> String {
    let Some(d) = a.dicc_de(Some(&Valor::Ref(pagina, 0))) else {
        return String::new();
    };
    let flujos: Vec<Valor> = match a.resolver(en(&d, "Contents")) {
        Some(f @ Valor::Flujo(..)) => vec![f],
        Some(Valor::Lista(l)) => l.iter().filter_map(|v| a.resolver(Some(v))).collect(),
        _ => Vec::new(),
    };
    flujos
        .iter()
        .map(|f| latin1(&datos_de(a, f)))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Lo descifrado esta bien de verdad: sin cifrar, con sus paginas, con cada
/// flujo comprimido inflandose (una clave mala da basura que no infla), con
/// el titulo y el XMP en claro y, si la hoja lleva el texto tal cual, con el
/// texto.
fn comprobar(
    nombre_caso: &str,
    claro: Option<Vec<u8>>,
    paginas: usize,
    texto: bool,
) -> Vec<String> {
    let mut mal = Vec::new();
    let Some(claro) = claro else {
        return vec![format!("{nombre_caso}: no abre")];
    };
    let Some(a) = Archivo::leer(&claro) else {
        return vec![format!("{nombre_caso}: lo descifrado no se lee")];
    };
    if a.cifrado() {
        mal.push(format!("{nombre_caso}: sigue cifrado"));
    }
    if examinar(&claro) != Estado::Plano {
        mal.push(format!("{nombre_caso}: no se examina como plano"));
    }
    let hojas = a.paginas();
    if hojas.len() != paginas {
        mal.push(format!(
            "{nombre_caso}: {} paginas, no {paginas}",
            hojas.len()
        ));
    }
    let mut vistos = 0;
    for &n in a.indice.keys() {
        let Some(Valor::Flujo(d, datos)) = a.objeto(n) else {
            continue;
        };
        if !filtros(&a, &d).iter().any(|f| f == b"FlateDecode") {
            continue;
        }
        vistos += 1;
        if deshacer(&a, &d, &datos).is_none() {
            mal.push(format!(
                "{nombre_caso}: el flujo {n} no se infla (mal descifrado)"
            ));
        }
    }
    if vistos == 0 {
        mal.push(format!(
            "{nombre_caso}: ningun flujo comprimido que comprobar"
        ));
    }
    if let Some(info) = a.dicc_de(en(&a.trailer, "Info"))
        && let Some(Valor::Cadena(t)) = a.resolver(en(&info, "Title"))
    {
        let t = texto_pdf(&t);
        if !t.contains("Prueba con clave") {
            mal.push(format!("{nombre_caso}: el titulo sale «{t}»"));
        }
    }
    if let Some(raiz) = a.raiz()
        && let Some(m @ Valor::Flujo(..)) = a.resolver(en(&raiz, "Metadata"))
    {
        let xmp = String::from_utf8_lossy(&datos_de(&a, &m)).into_owned();
        if !xmp.contains("x:xmpmeta") && !xmp.contains("x:xapmeta") {
            mal.push(format!("{nombre_caso}: el XMP no sale en claro"));
        }
    }
    if texto {
        let todo: String = hojas
            .iter()
            .map(|&h| contenido(&a, h))
            .collect::<Vec<_>>()
            .join("\n");
        if !todo.contains(TEXTO) {
            mal.push(format!("{nombre_caso}: el texto no sale"));
        }
    }
    mal
}

/// Descifrado: ya no esta cifrado, se lee, y el texto de la pagina y el
/// titulo salen en claro.
fn comprobar_basico(claro: Option<Vec<u8>>) {
    let claro = claro.expect("no abrio");
    let a = Archivo::leer(&claro).expect("el PDF descifrado no se lee");
    assert!(!a.cifrado());
    assert_eq!(a.paginas().len(), 1);
    assert!(contenido(&a, a.paginas()[0]).contains(TEXTO));
    let info = a.dicc_de(en(&a.trailer, "Info")).expect("sin Info");
    let Some(Valor::Cadena(t)) = a.resolver(en(&info, "Title")) else {
        panic!("sin titulo");
    };
    assert!(latin1(&t).contains("Prueba con clave"));
    assert_eq!(examinar(&claro), Estado::Plano);
}

fn pdf(n: &str, clave: &str) {
    let b = muestra(n);
    assert_eq!(examinar(&b), Estado::PideClave, "{n}");
    assert_eq!(descifrar(&b, "mala"), Ok(None), "{n}: abrio con una mala");
    assert_eq!(descifrar(&b, ""), Ok(None));
    comprobar_basico(descifrar(&b, clave).unwrap());
    // Con la de propietario abre igual.
    comprobar_basico(descifrar(&b, "duenyo").unwrap());
}

#[test]
fn pdf_rc4_de_40_bits() {
    pdf("pdf-rc4-40.pdf", "clave");
}

#[test]
fn pdf_rc4_de_128_bits() {
    pdf("pdf-rc4-128.pdf", "clave");
}

#[test]
fn pdf_aes_128() {
    pdf("pdf-aes-128.pdf", "clave");
}

#[test]
fn pdf_aes_256_revision_5() {
    pdf("pdf-aes-256-r5.pdf", "clave");
}

#[test]
fn pdf_aes_256_revision_6_con_unicode() {
    pdf("pdf-aes-256-r6.pdf", "contraseña€");
}

#[test]
fn pdf_con_indice_comprimido_y_objetos_empaquetados() {
    let b = muestra("pdf-rc4-objstm.pdf");
    assert_eq!(examinar(&b), Estado::PideClave);
    assert_eq!(descifrar(&b, "mala"), Ok(None));
    comprobar_basico(descifrar(&b, "clave").unwrap());
    comprobar_basico(descifrar(&b, "duenyo").unwrap());
}

#[test]
fn pdf_con_solo_contrasena_de_propietario_abre_sin_preguntar() {
    let b = muestra("pdf-solo-propietario.pdf");
    assert_eq!(examinar(&b), Estado::AbreSolo);
    comprobar_basico(descifrar(&b, "").unwrap());
}

#[test]
fn pdf_sin_cifrar_no_se_toca() {
    assert_eq!(examinar(&muestra("pdf-plano.pdf")), Estado::Plano);
    assert_eq!(examinar(b"no es un pdf"), Estado::Plano);
    assert_eq!(
        descifrar(&muestra("pdf-plano.pdf"), "x"),
        Err(NoSePuede("El PDF no está cifrado".into()))
    );
}

// ---------------------------------------------------------------- La matriz de herramientas

struct Caso {
    archivo: String,
    clave: String,
    solo_propietario: bool,
    texto: bool,
    paginas: usize,
    nota: String,
}

/// `ñ` y `\U0001f600`, como los escribe Python.
fn desescapar(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < c.len() {
        if c[i] == '\\' && i + 1 < c.len() && (c[i + 1] == 'u' || c[i + 1] == 'U') {
            let n = if c[i + 1] == 'u' { 4 } else { 8 };
            let h: String = c[i + 2..i + 2 + n].iter().collect();
            out.push(char::from_u32(u32::from_str_radix(&h, 16).unwrap()).unwrap());
            i += 2 + n;
        } else {
            out.push(c[i]);
            i += 1;
        }
    }
    out
}

fn casos() -> Vec<Caso> {
    String::from_utf8(muestra("herramientas/manifiesto.tsv"))
        .unwrap()
        .lines()
        .filter(|l| !l.trim().is_empty() && !l.starts_with('#'))
        .map(|l| {
            let c: Vec<&str> = l.split('\t').collect();
            Caso {
                archivo: c[0].into(),
                clave: desescapar(c[1]),
                solo_propietario: c[2] == "true",
                texto: c[3] == "true",
                paginas: c[4].parse().unwrap(),
                nota: c[5].into(),
            }
        })
        .collect()
}

/// **Los PDF con contrasena que hacen las herramientas de verdad**: qpdf,
/// pypdf, fpdf2, reportlab, LibreOffice, PDFBox e iText 5 —RC4 de 40 y 128,
/// AES-128, AES-256 R5 y R6, con y sin `/EncryptMetadata false`, indices
/// comprimidos, objetos empaquetados, linealizados, revisiones
/// incrementales, contrasenas con ñ, € y emoji (y lo que SASLprep cambia), y
/// los que solo tienen contrasena de propietario.
#[test]
fn toda_la_matriz_de_herramientas_se_abre() {
    let casos = casos();
    assert!(casos.len() >= 50, "faltan casos");
    let mut mal: Vec<String> = Vec::new();
    for c in &casos {
        let b = muestra(&format!("herramientas/{}", c.archivo));
        let esperado = if c.solo_propietario {
            Estado::AbreSolo
        } else {
            Estado::PideClave
        };
        let estado = examinar(&b);
        if estado != esperado {
            mal.push(format!(
                "{}: {estado:?}, no {esperado:?} ({})",
                c.archivo, c.nota
            ));
            continue;
        }
        if descifrar(&b, "mala") != Ok(None) {
            mal.push(format!("{}: abre con una mala", c.archivo));
        }
        if !c.solo_propietario && descifrar(&b, "") != Ok(None) {
            mal.push(format!("{}: abre sin contrasena", c.archivo));
        }
        mal.extend(comprobar(
            &format!("{} (usuario)", c.archivo),
            descifrar(&b, &c.clave).ok().flatten(),
            c.paginas,
            c.texto,
        ));
        mal.extend(comprobar(
            &format!("{} (propietario)", c.archivo),
            descifrar(&b, "duenyo").ok().flatten(),
            c.paginas,
            c.texto,
        ));
    }
    assert!(mal.is_empty(), "Fallan {}:\n{}", mal.len(), mal.join("\n"));
}

/// **Remendados**: lo que los visores abren sin quejarse y el lector
/// estricto no. Algo delante del `%PDF-` —todos los desplazamientos
/// movidos— y un `startxref` que no apunta a nada: se rehace el indice, se
/// pide la contrasena y se descifra entero, tambien con objetos empaquetados.
#[test]
fn los_remendados_tambien_piden_y_se_abren() {
    let casos = casos();
    let mut mal: Vec<String> = Vec::new();
    for n in [
        "qpdf-aes-128.pdf",
        "qpdf-aes-256-r6-objstm.pdf",
        "pdfbox-aes-256-r6.pdf",
        "itext5-aes-128-comprimido.pdf",
        "libreoffice.pdf",
        "qpdf-aes-128-lineal-objstm.pdf",
        "qpdf-aes-128-incremental.pdf",
        "qpdf-aes-128-solo-propietario.pdf",
    ] {
        let c = casos.iter().find(|c| c.archivo == n).unwrap();
        let original = muestra(&format!("herramientas/{n}"));
        let mut delante = b"Content-Type: application/pdf\r\n\r\n".to_vec();
        delante.extend_from_slice(&original);
        let mut sin_startxref = original.clone();
        let i = sin_startxref
            .windows(9)
            .rposition(|w| w == b"startxref")
            .unwrap();
        for k in i + 10..(i + 14).min(sin_startxref.len()) {
            if sin_startxref[k].is_ascii_digit() {
                sin_startxref[k] = b'9';
            }
        }
        for (como, b) in [
            ("con algo delante", delante),
            ("con el startxref mal", sin_startxref),
        ] {
            let nombre_caso = format!("{n} ({como})");
            if !es_pdf(&b[..b.len().min(1024)]) {
                mal.push(format!("{nombre_caso}: no parece un PDF"));
                continue;
            }
            let esperado = if c.solo_propietario {
                Estado::AbreSolo
            } else {
                Estado::PideClave
            };
            let estado = examinar(&b);
            if estado != esperado {
                mal.push(format!("{nombre_caso}: {estado:?}"));
                continue;
            }
            if !c.solo_propietario && descifrar(&b, "mala") != Ok(None) {
                mal.push(format!("{nombre_caso}: abre con una mala"));
            }
            mal.extend(comprobar(
                &nombre_caso,
                descifrar(&b, &c.clave).ok().flatten(),
                c.paginas,
                c.texto,
            ));
        }
    }
    assert!(mal.is_empty(), "Fallan {}:\n{}", mal.len(), mal.join("\n"));
}

/// Lo que no es un PDF cifrado no pasa por aqui: uno plano, aunque diga
/// «/Encrypt» en el texto, sigue plano.
#[test]
fn uno_plano_que_nombra_encrypt_sigue_siendo_plano() {
    let mut con_la_palabra = muestra("pdf-plano.pdf");
    con_la_palabra.extend_from_slice(b"\n% /Encrypt en un comentario\n");
    assert_eq!(examinar(&con_la_palabra), Estado::Plano);
    assert_eq!(
        examinar(&muestra("herramientas/_base-reportlab.pdf")),
        Estado::Plano
    );
}

#[test]
fn el_esquema_se_describe_sin_la_contrasena() {
    let d = describir(&muestra("herramientas/qpdf-aes-256-r6.pdf"));
    assert!(d.contains("R6") && d.contains("Aesv3"), "{d}");
    assert!(!d.contains("clave"));
    assert_eq!(describir(&muestra("pdf-plano.pdf")), "sin cifrar");
}

#[test]
fn un_certificado_no_es_una_contrasena() {
    // El manejador de clave publica: /Filter /Adobe.PubSec.
    let pdf = b"%PDF-1.7\n1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n\
2 0 obj\n<< /Type /Pages /Kids [] /Count 0 >>\nendobj\n\
3 0 obj\n<< /Filter /Adobe.PubSec /V 4 /R 4 >>\nendobj\n\
trailer\n<< /Root 1 0 R /Encrypt 3 0 R /Size 4 >>\n%%EOF\n";
    assert_eq!(examinar(pdf), Estado::NoSePuede);
    assert_eq!(porque(pdf), crate::Porque::Certificado);
    let e = descifrar(pdf, "x").unwrap_err();
    assert_eq!(e.porque(), crate::Porque::Certificado);
}

#[test]
fn sasl_prep_quita_lo_que_no_se_ve_y_normaliza() {
    assert_eq!(sasl_prep("pa\u{00A0}s\u{00AD}s"), "pa ss");
    assert_eq!(sasl_prep("\u{216B}"), "XII");
    assert_eq!(sasl_prep("cafe\u{0301}"), "café");
}

#[test]
fn las_formas_de_la_contrasena() {
    // El € en PDFDocEncoding es 0xA0; en Windows-1252, 0x80.
    assert_eq!(pdf_doc("€"), Some(vec![0xA0]));
    assert_eq!(cp1252("€"), Some(vec![0x80]));
    assert_eq!(super::latin1("ñ"), Some(vec![0xF1]));
    assert_eq!(super::latin1("€"), None);
    assert_eq!(pdf_doc("😀"), None);
    let _ = nombre(None);
}
