//! Los Office con contrasena de `muestras/` (`ConClaveTest.kt` y
//! `XlsConClaveTest.kt` de Android): Agile y Standard de Word, Excel y
//! PowerPoint; el Excel antiguo con RC4, RC4 CryptoAPI de 40 y 128 bits y
//! la contrasena de fabrica `VelvetSweatshop`.

use std::io::Read;
use std::path::PathBuf;

use super::*;
use crate::cripto::sha256;

fn muestra(n: &str) -> Vec<u8> {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("muestras")
        .join(n);
    std::fs::read(&p).unwrap_or_else(|_| panic!("falta {}", p.display()))
}

const TEXTO: &str = "PinDesk secreto 42";

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Lo que da msoffcrypto-tool al descifrar cada uno: el ZIP original, byte a
/// byte.
fn zip_esperado(n: &str) -> &'static str {
    match n.split('-').next().unwrap() {
        "word" => "de2d1edba35241b16464e0d47007892009bf4524e56055e64366eac17eabdd87",
        "excel" => "6fc34c4e6203131660641ab7a5f005191afbf123d6611773785358906200eafd",
        "powerpoint" => "0c758595cd74967801c9a211e26495a8d331bf3bfd97e00723112f738abf13de",
        otro => panic!("{otro}"),
    }
}

fn office(n: &str) {
    let b = muestra(n);
    assert_eq!(examinar(&b), Estado::PideClave, "{n}");
    assert_eq!(descifrar(&b, "mala"), Ok(None));
    assert_eq!(descifrar(&b, ""), Ok(None));
    let claro = descifrar(&b, "clave").unwrap().expect("no abrio");
    assert_eq!(&claro[..2], b"PK");
    assert_eq!(hex(&sha256(&[&claro])), zip_esperado(n), "{n}");
    // Y dentro esta el texto.
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&claro)).unwrap();
    let mut visto = false;
    for i in 0..zip.len() {
        let mut f = zip.by_index(i).unwrap();
        let mut s = Vec::new();
        f.read_to_end(&mut s).unwrap();
        if String::from_utf8_lossy(&s).contains(TEXTO) {
            visto = true;
        }
    }
    assert!(visto, "no esta el texto en el ZIP de {n}");
    assert_eq!(examinar(&claro), Estado::Plano);
}

#[test]
fn word_agile() {
    office("word-agile.docx");
}

#[test]
fn excel_agile() {
    office("excel-agile.xlsx");
}

#[test]
fn powerpoint_agile() {
    office("powerpoint-agile.pptx");
}

#[test]
fn word_standard() {
    office("word-standard.docx");
}

#[test]
fn excel_standard() {
    office("excel-standard.xlsx");
}

#[test]
fn powerpoint_standard() {
    office("powerpoint-standard.pptx");
}

#[test]
fn xls_rc4() {
    let b = muestra("excel-antiguo.xls");
    assert_eq!(examinar(&b), Estado::PideClave);
    assert_eq!(descifrar(&b, "mala"), Ok(None));
    let claro = descifrar(&b, "clave").unwrap().unwrap();
    assert_eq!(b.len(), claro.len());
    assert_eq!(examinar(&claro), Estado::Plano);
    // El libro, igual que el que da msoffcrypto-tool salvo el FilePass.
    let mio = CompuestoOle::leer(&claro)
        .unwrap()
        .flujo("Workbook")
        .unwrap();
    let suyo_b = muestra("excel-antiguo-claro-msoffcrypto.xls");
    let suyo = CompuestoOle::leer(&suyo_b)
        .unwrap()
        .flujo("Workbook")
        .unwrap();
    assert_eq!(suyo.len(), mio.len());
    let pase = (0..mio.len() - 1)
        .find(|&i| mio[i] == 0xE2 && mio[i + 1] == 0)
        .unwrap();
    let largo = le16(&mio, pase + 2) as usize;
    for i in 0..mio.len() {
        if !(pase..pase + 4 + largo).contains(&i) {
            assert_eq!(suyo[i], mio[i], "byte {i}");
        }
    }
    assert!(mio.windows(TEXTO.len()).any(|w| w == TEXTO.as_bytes()));
}

#[test]
fn lo_que_no_es_de_office_no_se_toca() {
    assert_eq!(examinar(b"PK\x03\x04 un zip"), Estado::Plano);
    assert_eq!(examinar(&[]), Estado::Plano);
    // Un compuesto roto (solo la firma) no lanza.
    let mut roto = ole::FIRMA.to_vec();
    roto.extend_from_slice(&[0u8; 600]);
    assert_eq!(examinar(&roto), Estado::Plano);
}

// ---------------------------------------------------------------- Excel antiguo: el cifrador de la prueba

/// El cifrador de la prueba, escrito aparte desde [MS-XLS] 2.2.10 y
/// [MS-OFFCRYPTO] 2.3.5/2.3.6; antes de fiarse de el se comprueba que
/// **rehace byte a byte** el libro que cifro LibreOffice.
fn clave_basica(pw: &str, sal: &[u8]) -> impl Fn(u32) -> Vec<u8> {
    let h0 = copia(&md5(&[&utf16le(pw)]), 5);
    let mut b = Vec::new();
    for _ in 0..16 {
        b.extend_from_slice(&h0);
        b.extend_from_slice(sal);
    }
    let h1 = copia(&md5(&[&b]), 5);
    move |bloque| md5(&[&h1, &bloque.to_le_bytes()])
}

fn clave_crypto_api(pw: &str, sal: &[u8], bits: u32) -> impl Fn(u32) -> Vec<u8> {
    let h0 = sha1(&[sal, &utf16le(pw)]);
    move |bloque| {
        let h = sha1(&[&h0, &bloque.to_le_bytes()]);
        if bits == 40 {
            copia(&h[..5], 16)
        } else {
            copia(&h, (bits / 8) as usize)
        }
    }
}

fn cifrar_libro(claro: &[u8], clave: &impl Fn(u32) -> Vec<u8>) -> Vec<u8> {
    let mut out = claro.to_vec();
    let mut p = 0;
    while p + 4 <= claro.len() {
        let id = le16(claro, p);
        let largo = le16(claro, p + 2) as usize;
        if !EXENTOS.contains(&id) {
            let desde = p + 4 + if id == 0x0085 { 4 } else { 0 };
            for q in desde..claro.len().min(p + 4 + largo) {
                let flujo = rc4(&clave((q / 1024) as u32), &vec![0u8; q % 1024 + 1]);
                out[q] = claro[q] ^ flujo[q % 1024];
            }
        }
        p += 4 + largo;
    }
    out
}

fn registro(id: u16, datos: &[u8]) -> Vec<u8> {
    let mut v = id.to_le_bytes().to_vec();
    v.extend_from_slice(&(datos.len() as u16).to_le_bytes());
    v.extend_from_slice(datos);
    v
}

fn file_pass_basico(pw: &str, sal: &[u8], verificador: &[u8]) -> Vec<u8> {
    let cifrado = rc4(
        &clave_basica(pw, sal)(0),
        &[verificador, &md5(&[verificador])].concat(),
    );
    registro(0x002F, &[&[1, 0, 1, 0, 1, 0][..], sal, &cifrado].concat())
}

fn file_pass_crypto_api(pw: &str, sal: &[u8], verificador: &[u8], bits: u32) -> Vec<u8> {
    let csp = utf16le("Microsoft Base Cryptographic Provider v1.0\u{0}");
    let le = |v: u32| v.to_le_bytes().to_vec();
    let cabecera = [
        le(4),
        le(0),
        le(0x6801),
        le(0x8004),
        le(bits),
        le(1),
        le(0),
        le(0),
        csp,
    ]
    .concat();
    let cifrado = rc4(
        &clave_crypto_api(pw, sal, bits)(0),
        &[verificador, &sha1(&[verificador])].concat(),
    );
    let datos = [
        vec![1, 0, 2, 0, 2, 0],
        le(4),
        le(cabecera.len() as u32),
        cabecera,
        le(16),
        sal.to_vec(),
        cifrado[..16].to_vec(),
        le(20),
        cifrado[16..36].to_vec(),
    ]
    .concat();
    registro(0x002F, &datos)
}

/// Un libro BIFF8 de mentira de `largo` bytes (para meterlo en el compuesto
/// de la prueba sin moverlo): BOF, FilePass, una hoja con su posicion, un
/// texto y relleno que cruza varios bloques de 1024.
fn libro(file_pass: &[u8], largo: usize) -> Vec<u8> {
    let mut b = registro(0x0809, &[&[0u8, 6, 5, 0][..], &[0u8; 12]].concat());
    b.extend_from_slice(file_pass);
    b.extend(registro(
        0x0085,
        &[&0x1234u32.to_le_bytes()[..], &[0, 0, 4, 0], b"Hoja"].concat(),
    ));
    b.extend(registro(0x00FC, TEXTO.as_bytes()));
    let mut i = 0usize;
    while b.len() + 4 + 300 + 4 <= largo {
        let relleno: Vec<u8> = (0..300)
            .map(|k| {
                let v = ((k + i) % 251) as u8;
                i += 1;
                v
            })
            .collect();
        b.extend(registro(0x0204, &relleno));
    }
    b.extend(registro(0x000A, &[]));
    let falta = largo as isize - b.len() as isize - 4;
    if falta >= 0 {
        b.extend(registro(0x00E2, &vec![0u8; falta as usize]));
    }
    assert_eq!(b.len(), largo);
    b
}

fn sal() -> Vec<u8> {
    (0..16u8)
        .map(|i| i.wrapping_mul(7).wrapping_add(3))
        .collect()
}

fn verificador() -> Vec<u8> {
    (0..16u8)
        .map(|i| i.wrapping_mul(13).wrapping_add(1))
        .collect()
}

#[test]
fn el_cifrador_de_la_prueba_rehace_el_de_libreoffice() {
    let b = muestra("excel-antiguo.xls");
    let suyo = CompuestoOle::leer(&b).unwrap().flujo("Workbook").unwrap();
    let abierto = descifrar(&b, "clave").unwrap().unwrap();
    let mut claro = CompuestoOle::leer(&abierto)
        .unwrap()
        .flujo("Workbook")
        .unwrap();
    // El FilePass vuelve a ser FilePass (lo de dentro no se cifra), y se
    // cifra de nuevo con su sal.
    let mut p = 0;
    while le16(&claro, p) != 0x00E2 {
        p += 4 + le16(&claro, p + 2) as usize;
    }
    claro[p] = 0x2F;
    claro[p + 1] = 0;
    let sal_de_lo = claro[p + 10..p + 26].to_vec();
    assert_eq!(
        suyo,
        cifrar_libro(&claro, &clave_basica("clave", &sal_de_lo))
    );
}

fn probar(file_pass: Vec<u8>, clave: impl Fn(u32) -> Vec<u8>, pw: &str, abre_solo: bool) {
    let base = muestra("excel-antiguo.xls");
    let ole = CompuestoOle::leer(&base).unwrap();
    let largo = ole.flujo("Workbook").unwrap().len();
    let claro = libro(&file_pass, largo);
    let bytes = ole
        .con_flujo("Workbook", &cifrar_libro(&claro, &clave))
        .unwrap();
    assert_eq!(
        examinar(&bytes),
        if abre_solo {
            Estado::AbreSolo
        } else {
            Estado::PideClave
        }
    );
    if !abre_solo {
        assert_eq!(descifrar(&bytes, "mala"), Ok(None));
    }
    let abierto = descifrar(&bytes, if abre_solo { "" } else { pw })
        .unwrap()
        .expect("no abrio");
    let mio = CompuestoOle::leer(&abierto)
        .unwrap()
        .flujo("Workbook")
        .unwrap();
    let mut esperado = claro.clone();
    let p = 4 + le16(&esperado, 2) as usize;
    esperado[p] = 0xE2;
    esperado[p + 1] = 0;
    assert_eq!(esperado, mio);
    assert_eq!(examinar(&abierto), Estado::Plano);
}

#[test]
fn rc4_crypto_api_de_128_bits() {
    probar(
        file_pass_crypto_api("clave", &sal(), &verificador(), 128),
        clave_crypto_api("clave", &sal(), 128),
        "clave",
        false,
    );
}

#[test]
fn rc4_crypto_api_de_40_bits() {
    probar(
        file_pass_crypto_api("clave", &sal(), &verificador(), 40),
        clave_crypto_api("clave", &sal(), 40),
        "clave",
        false,
    );
}

#[test]
fn con_la_contrasena_de_fabrica_de_excel_abre_sin_preguntar() {
    probar(
        file_pass_basico("VelvetSweatshop", &sal(), &verificador()),
        clave_basica("VelvetSweatshop", &sal()),
        "",
        true,
    );
}

#[test]
fn crypto_api_con_la_de_fabrica_tambien() {
    probar(
        file_pass_crypto_api("VelvetSweatshop", &sal(), &verificador(), 128),
        clave_crypto_api("VelvetSweatshop", &sal(), 128),
        "",
        true,
    );
}
