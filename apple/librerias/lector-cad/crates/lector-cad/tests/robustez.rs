//! **Ficheros no confiables**: miles de planos rotos a proposito (bytes
//! cambiados, cortados, repetidos, insertados) no pueden hacer caer la
//! libreria: o se leen o dan un error. Se corre con las comprobaciones de
//! desborde activas (el perfil de pruebas las tiene).
//!
//! Las de la carpeta (`#[ignore]`) leen los planos de `LECTOR_CAD_MUESTRAS`:
//!
//! ```sh
//! LECTOR_CAD_MUESTRAS=/ruta/planos cargo test --release -p lector-cad --test robustez -- --ignored --nocapture
//! ```
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::indexing_slicing)]

use std::panic::{catch_unwind, AssertUnwindSafe};

use lector_cad::teselar::{teselar, Niveles, OpcionesTeselado};
use lector_cad::{leer, Error, Limites, Opciones};

/// Generador sencillo y repetible (xorshift64*).
struct Azar(u64);
impl Azar {
    fn sig(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn hasta(&mut self, n: usize) -> usize {
        if n == 0 {
            0
        } else {
            (self.sig() % n as u64) as usize
        }
    }
}

/// Un plano roto de una de varias maneras.
fn mutar(base: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut v = base.to_vec();
    let veces = 1 + az.hasta(8);
    for _ in 0..veces {
        if v.is_empty() {
            break;
        }
        match az.hasta(7) {
            0 => {
                let i = az.hasta(v.len());
                v[i] = az.sig() as u8;
            }
            1 => {
                let i = az.hasta(v.len());
                v[i] ^= 1 << az.hasta(8);
            }
            2 => {
                let n = az.hasta(v.len());
                v.truncate(n);
            }
            3 => {
                let i = az.hasta(v.len());
                let n = az.hasta(64).min(v.len() - i);
                let trozo = v[i..i + n].to_vec();
                let j = az.hasta(v.len());
                v.splice(j..j, trozo);
            }
            4 => {
                let i = az.hasta(v.len());
                let n = az.hasta(32).min(v.len() - i);
                v.drain(i..i + n);
            }
            5 => {
                // Valores extremos en sitios al azar (tamanos, cuentas).
                let i = az.hasta(v.len());
                let extremos = [0x00u8, 0xff, 0x7f, 0x80];
                for k in 0..4.min(v.len() - i) {
                    v[i + k] = extremos[az.hasta(4)];
                }
            }
            _ => {
                let i = az.hasta(v.len());
                let n = az.hasta(16);
                for _ in 0..n {
                    v.insert(i, az.sig() as u8);
                }
            }
        }
    }
    v
}

/// Lee (y si sale, trocea y hace niveles) sin que nada pueda caerse.
fn veces() -> usize {
    std::env::var("LECTOR_CAD_FUZZ")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(3000)
}

fn probar(datos: &[u8]) -> Result<(), String> {
    // Con LECTOR_CAD_TRAZA se guarda cada caso antes de probarlo: si algo se
    // cuelga, el ultimo fichero es el culpable.
    if std::env::var("LECTOR_CAD_TRAZA").is_ok() {
        let _ = std::fs::write(std::env::temp_dir().join("lcad-actual.bin"), datos);
    }
    let t = std::time::Instant::now();
    let r = probar_en(datos);
    if t.elapsed().as_millis() > 300 {
        eprintln!(
            "LENTO {} ms ({} bytes, guardado en lcad-lento.bin)",
            t.elapsed().as_millis(),
            datos.len()
        );
        let _ = std::fs::write(std::env::temp_dir().join("lcad-lento.bin"), datos);
    }
    r
}

fn probar_en(datos: &[u8]) -> Result<(), String> {
    let o = Opciones {
        limites: Limites {
            max_descomprimido: 64 << 20,
            max_objetos: 2_000_000,
            max_vertices: 1_000_000,
            ..Default::default()
        },
        ..Default::default()
    };
    let r = catch_unwind(AssertUnwindSafe(|| {
        if let Ok(d) = leer(datos, &o) {
            let t = teselar(
                &d,
                &OpcionesTeselado {
                    max_puntos: 2_000_000,
                    max_desplegadas: 200_000,
                    ..Default::default()
                },
            );
            let _ = Niveles::nuevo(t, 3);
            // Y su modelo 3D (solidos ACIS, MESH, espesores), con tope.
            let m = lector_cad::tres_d::modelo(
                &d,
                &lector_cad::tres_d::Opciones3d {
                    max_triangulos: 300_000,
                    ..lector_cad::tres_d::Opciones3d::nivel(1)
                },
            );
            let _ = lector_cad::tres_d::empaquetar(&m);
        }
    }));
    r.map_err(|e| {
        e.downcast_ref::<String>()
            .cloned()
            .or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_default()
    })
}

const DXF: &str = "999\nplano de prueba\n0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n4\n\
9\n$EXTMIN\n10\n0.0\n20\n0.0\n30\n0.0\n9\n$EXTMAX\n10\n100.0\n20\n50.0\n30\n0.0\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\n0\n70\n0\n62\n7\n6\nContinuous\n\
0\nLAYER\n2\nCOTAS\n70\n1\n62\n3\n420\n65280\n6\nDASHED\n370\n25\n0\nENDTAB\n\
0\nTABLE\n2\nSTYLE\n0\nSTYLE\n2\nArial\n3\narial.ttf\n40\n0.0\n41\n1.0\n1001\nACAD\n1000\nArial\n0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n2\nB1\n70\n2\n10\n0\n20\n0\n30\n0\n0\nCIRCLE\n8\n0\n10\n0\n20\n0\n30\n0\n40\n1\n\
0\nATTDEF\n8\n0\n10\n0\n20\n0\n30\n0\n40\n1\n1\n\n2\nTAG\n3\nValor?\n70\n0\n0\nINSERT\n2\nB1\n10\n1\n20\n1\n30\n0\n0\nENDBLK\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n\
0\nLWPOLYLINE\n8\n0\n90\n4\n70\n1\n10\n0\n20\n0\n42\n0.5\n10\n10\n20\n0\n10\n10\n20\n10\n10\n0\n20\n10\n\
0\nPOLYLINE\n8\n0\n66\n1\n70\n0\n10\n0\n20\n0\n30\n0\n0\nVERTEX\n8\n0\n10\n1\n20\n1\n30\n0\n42\n1\n0\nVERTEX\n8\n0\n10\n5\n20\n1\n30\n0\n0\nSEQEND\n\
0\nARC\n8\nCOTAS\n10\n5\n20\n5\n30\n0\n40\n3\n50\n0\n51\n90\n\
0\nELLIPSE\n8\n0\n10\n0\n20\n0\n30\n0\n11\n4\n21\n0\n31\n0\n40\n0.5\n41\n0\n42\n6.283\n\
0\nSPLINE\n8\n0\n70\n8\n71\n3\n72\n8\n73\n4\n40\n0\n40\n0\n40\n0\n40\n0\n40\n1\n40\n1\n40\n1\n40\n1\n10\n0\n20\n0\n30\n0\n10\n1\n20\n2\n30\n0\n10\n3\n20\n2\n30\n0\n10\n4\n20\n0\n30\n0\n\
0\nTEXT\n8\n0\n10\n1\n20\n1\n30\n0\n40\n2.5\n1\nHola %%c10\n7\nArial\n72\n1\n11\n5\n21\n1\n31\n0\n\
0\nMTEXT\n8\n0\n10\n1\n20\n20\n30\n0\n40\n2\n41\n30\n71\n1\n3\n{\\fArial|b1;Primera}\n1\n\\PSegunda\n\
0\nINSERT\n8\nCOTAS\n66\n1\n2\nB1\n10\n50\n20\n20\n30\n0\n41\n2\n42\n2\n50\n45\n70\n2\n71\n3\n44\n10\n45\n10\n\
0\nATTRIB\n8\n0\n10\n50\n20\n20\n30\n0\n40\n1\n1\nA1\n2\nTAG\n70\n0\n0\nSEQEND\n\
0\nHATCH\n8\n0\n10\n0\n20\n0\n30\n0\n2\nANSI31\n70\n0\n71\n0\n91\n2\n92\n2\n72\n1\n73\n1\n93\n3\n10\n0\n20\n0\n42\n0\n10\n10\n20\n0\n42\n0\n10\n5\n20\n8\n42\n0.3\n97\n0\n\
92\n1\n93\n2\n72\n1\n10\n20\n20\n0\n11\n30\n21\n0\n72\n2\n10\n25\n20\n0\n40\n5\n50\n0\n51\n180\n73\n1\n97\n0\n75\n0\n76\n1\n52\n0\n41\n1\n77\n0\n78\n1\n53\n45\n43\n0\n44\n0\n45\n-0.7\n46\n0.7\n79\n2\n49\n1\n49\n-0.5\n98\n0\n\
0\nSOLID\n8\n0\n10\n0\n20\n0\n30\n0\n11\n1\n21\n0\n31\n0\n12\n0\n22\n1\n32\n0\n13\n1\n23\n1\n33\n0\n\
0\nDIMENSION\n8\n0\n2\n*D1\n10\n0\n20\n0\n30\n0\n70\n0\n42\n10\n\
0\nLEADER\n8\n0\n71\n1\n76\n2\n10\n0\n20\n0\n30\n0\n10\n5\n20\n5\n30\n0\n\
0\nVIEWPORT\n8\n0\n67\n1\n10\n100\n20\n100\n30\n0\n40\n200\n41\n150\n69\n2\n12\n50\n22\n25\n45\n50\n\
0\nPOINT\n8\n0\n10\n3\n20\n3\n30\n0\n0\nENDSEC\n0\nEOF\n";

#[test]
fn el_dxf_de_prueba_se_lee_entero() {
    let con_cajas = Opciones {
        cajas: true,
        ..Default::default()
    };
    let d = leer(DXF.as_bytes(), &con_cajas).expect("se lee");
    let tipos: Vec<_> = d.cuenta_por_tipo();
    let n = |t: &str| tipos.iter().find(|(x, _)| x == t).map_or(0, |x| x.1);
    assert_eq!(n("LWPOLYLINE"), 1);
    assert_eq!(n("POLYLINE"), 1);
    assert_eq!(n("INSERT"), 1);
    assert_eq!(n("HATCH"), 1);
    assert_eq!(n("TEXT"), 1);
    assert_eq!(n("MTEXT"), 1);
    assert_eq!(d.cabecera.insunits, 4);
    let cotas = d.capa("COTAS").unwrap();
    assert!(cotas.congelada);
    assert_eq!(cotas.color, lector_cad::Color::Rgb(0x00ff00));
    assert_eq!(cotas.grosor, 25);
    let estilo = d.estilo("Arial").unwrap();
    assert!(estilo.es_ttf);
    assert_eq!(estilo.familia_ttf.as_deref(), Some("Arial"));
    // El VIEWPORT de 67 = 1 va al papel.
    assert_eq!(d.bloque("*Paper_Space").unwrap().entidades.len(), 1);
    // El INSERT con atributos (MINSERT 2 x 3) y su caja.
    let modelo = &d.bloques[d.indice_modelo().unwrap()];
    let i_ins = modelo
        .entidades
        .iter()
        .position(|e| e.tipo() == "INSERT")
        .unwrap();
    match &modelo.entidades[i_ins].forma {
        lector_cad::Forma::Insercion(i) => {
            assert_eq!(i.atributos.len(), 1);
            assert_eq!((i.filas, i.columnas), (3, 2));
        }
        _ => unreachable!(),
    }
    assert!(modelo.caja(i_ins).is_some());
    // Todas las entidades con geometria tienen caja.
    assert_eq!(modelo.cajas.len(), modelo.entidades.len());
    for (i, e) in modelo.entidades.iter().enumerate() {
        if !matches!(e.tipo(), "DIMENSION") {
            assert!(modelo.caja(i).is_some(), "{} sin caja", e.tipo());
        }
    }
    let t = teselar(&d, &OpcionesTeselado::default());
    assert!(t.trazos.len() > 10);
    // TEXT y MTEXT: el ATTRIB es de un INSERT en una capa congelada.
    assert_eq!(t.textos.len(), 2);
    assert!(t
        .trazos
        .iter()
        .any(|x| x.clase == lector_cad::teselar::Clase::Trama));
}

#[test]
fn dxf_mutado_no_revienta() {
    let mut az = Azar(0x5EED_CAD0_0001);
    for i in 0..veces() {
        let v = mutar(DXF.as_bytes(), &mut az);
        if let Err(p) = probar(&v) {
            panic!("panico con la mutacion {i}: {p}");
        }
    }
}

/// El mismo DXF en binario (codigos de 2 bytes y valores segun su tipo).
fn dxf_binario() -> Vec<u8> {
    let mut v = b"AutoCAD Binary DXF\r\n\x1a\0".to_vec();
    let mut l = DXF.lines();
    while let (Some(c), Some(val)) = (l.next(), l.next()) {
        let c: i32 = c.trim().parse().unwrap();
        v.extend_from_slice(&(c as u16).to_le_bytes());
        match c {
            10..=59 | 110..=149 | 210..=239 | 460..=469 | 1010..=1059 => {
                v.extend_from_slice(&val.trim().parse::<f64>().unwrap_or(0.0).to_le_bytes())
            }
            60..=79 | 170..=179 | 270..=289 | 370..=389 | 400..=409 | 1060..=1070 => {
                v.extend_from_slice(&(val.trim().parse::<i16>().unwrap_or(0)).to_le_bytes())
            }
            90..=99 | 420..=429 | 440..=459 | 1071 => {
                v.extend_from_slice(&(val.trim().parse::<i32>().unwrap_or(0)).to_le_bytes())
            }
            290..=299 => v.push(val.trim().parse::<u8>().unwrap_or(0)),
            _ => {
                v.extend_from_slice(val.as_bytes());
                v.push(0);
            }
        }
    }
    v
}

#[test]
fn dxf_binario_igual_que_el_ascii() {
    let a = leer(DXF.as_bytes(), &Opciones::default()).unwrap();
    let b = leer(&dxf_binario(), &Opciones::default()).unwrap();
    assert_eq!(b.formato, lector_cad::Formato::DxfBinario);
    assert_eq!(a.cuenta_por_tipo(), b.cuenta_por_tipo());
    assert_eq!(a.capas.len(), b.capas.len());
}

#[test]
fn dxf_binario_mutado_no_revienta() {
    let base = dxf_binario();
    let mut az = Azar(0xB1A2_0000_0002);
    for i in 0..veces() {
        let v = mutar(&base, &mut az);
        if let Err(p) = probar(&v) {
            panic!("panico con la mutacion {i}: {p}");
        }
    }
}

#[test]
fn cabeceras_dwg_al_azar_no_revientan() {
    let mut az = Azar(0xD3C0_0003);
    for version in [
        "AC1012", "AC1014", "AC1015", "AC1018", "AC1021", "AC1024", "AC1027", "AC1032",
    ] {
        for _ in 0..400 {
            let n = 64 + az.hasta(8192);
            let mut v: Vec<u8> = (0..n).map(|_| az.sig() as u8).collect();
            v[..6].copy_from_slice(version.as_bytes());
            // A veces, una cabecera de 2004 que pasa el primer filtro.
            if version >= "AC1018" && version != "AC1021" && az.hasta(2) == 0 && v.len() > 0xEC {
                let mask = secuencia(0x6c);
                for (k, b) in b"AcFssFcAJMB".iter().enumerate() {
                    v[0x80 + k] = b ^ mask[k];
                }
                v[0x18..0x1C].copy_from_slice(&0u32.to_le_bytes());
            }
            if let Err(p) = probar(&v) {
                panic!("panico con {version}: {p}");
            }
        }
    }
}

fn secuencia(n: usize) -> Vec<u8> {
    let mut s: u32 = 1;
    (0..n)
        .map(|_| {
            s = s.wrapping_mul(0x343fd).wrapping_add(0x269ec3);
            (s >> 16) as u8
        })
        .collect()
}

#[test]
fn errores_claros() {
    let o = Opciones::default();
    assert_eq!(leer(b"", &o).unwrap_err(), Error::FormatoDesconocido);
    assert_eq!(
        leer(b"hola mundo", &o).unwrap_err(),
        Error::FormatoDesconocido
    );
    let mut v = vec![0u8; 0x200];
    v[..6].copy_from_slice(b"AC1009");
    assert!(matches!(leer(&v, &o).unwrap_err(), Error::VersionNoSoportada(m) if m.contains("R12")));
    v[..6].copy_from_slice(b"AC1040");
    assert!(matches!(
        leer(&v, &o).unwrap_err(),
        Error::VersionNoSoportada(_)
    ));
    // 2004 con contrasena: la cabecera valida y el bit de cifrado.
    v[..6].copy_from_slice(b"AC1018");
    let mask = secuencia(0x6c);
    for (k, b) in b"AcFssFcAJMB".iter().enumerate() {
        v[0x80 + k] = b ^ mask[k];
    }
    v[0x18] = 1;
    assert_eq!(leer(&v, &o).unwrap_err(), Error::Cifrado);
    // 2007 con contrasena.
    v[..6].copy_from_slice(b"AC1021");
    assert_eq!(leer(&v, &o).unwrap_err(), Error::Cifrado);
    // Un fichero que pasa del limite.
    let poco = Opciones {
        limites: Limites {
            max_bytes: 10,
            ..Default::default()
        },
        ..Default::default()
    };
    assert_eq!(
        leer(DXF.as_bytes(), &poco).unwrap_err(),
        Error::Limite("tamano del fichero")
    );
    // Los mensajes son para el usuario, en espanol.
    assert!(Error::Cifrado.to_string().contains("contrasena"));
}

/// Los planos de una carpeta (`LECTOR_CAD_MUESTRAS`).
fn muestras() -> Vec<std::path::PathBuf> {
    let Ok(dir) = std::env::var("LECTOR_CAD_MUESTRAS") else {
        eprintln!("sin LECTOR_CAD_MUESTRAS: nada que hacer");
        return Vec::new();
    };
    let mut v: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("dwg") || e.eq_ignore_ascii_case("dxf"))
        })
        .collect();
    v.sort();
    v
}

#[test]
#[ignore = "lee los planos de LECTOR_CAD_MUESTRAS"]
fn lee_la_carpeta() {
    let mut fallos = 0;
    for p in muestras() {
        let t = std::time::Instant::now();
        let datos = std::fs::read(&p).unwrap();
        let r = catch_unwind(AssertUnwindSafe(|| leer(&datos, &Opciones::default())));
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        match r {
            Ok(Ok(d)) => {
                let tes = teselar(&d, &OpcionesTeselado::default());
                println!(
                    "{}: {} {} entidades, {} capas, {} avisos, {ms:.1} ms, {} trazos",
                    p.display(),
                    d.version.nombre(),
                    d.modelo().len(),
                    d.capas.len(),
                    d.avisos.len(),
                    tes.trazos.len()
                );
            }
            Ok(Err(e)) => println!("{}: ERROR {e}", p.display()),
            Err(_) => {
                fallos += 1;
                println!("{}: PANICO", p.display());
            }
        }
    }
    assert_eq!(fallos, 0, "hubo panicos");
}

#[test]
#[ignore = "muta los planos de LECTOR_CAD_MUESTRAS (LECTOR_CAD_MUTACIONES por plano)"]
fn muestras_mutadas() {
    let veces: usize = std::env::var("LECTOR_CAD_MUTACIONES")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(200);
    let mut az = Azar(0x1234_5678_9ABC);
    for p in muestras() {
        let base = std::fs::read(&p).unwrap();
        for i in 0..veces {
            let v = mutar(&base, &mut az);
            if let Err(e) = probar(&v) {
                panic!("panico en {} (mutacion {i}): {e}", p.display());
            }
        }
        println!("{}: {veces} mutaciones sin caerse", p.display());
    }
}

/// Sin las cajas de las entidades la tolerancia automatica del teselado es
/// la misma (antes caia a 0,01 unidades) y el teselado tambien.
#[test]
fn sin_cajas_se_tesela_igual() {
    let con = leer(
        DXF.as_bytes(),
        &Opciones {
            cajas: true,
            ..Default::default()
        },
    )
    .unwrap();
    let sin = leer(DXF.as_bytes(), &Opciones::default()).unwrap();
    assert!(sin.bloques.iter().all(|b| b.cajas.is_empty()));
    let o = lector_cad::teselar::OpcionesTeselado::default();
    let (a, b) = (
        lector_cad::teselar::teselar(&con, &o),
        lector_cad::teselar::teselar(&sin, &o),
    );
    assert!(a.tolerancia != 0.01 && a.tolerancia > 0.0);
    assert_eq!(a, b);
}

/// Con hilos o sin ellos, el mismo plano (los DWG de LECTOR_CAD_MUESTRAS).
#[test]
#[ignore = "lee los planos de LECTOR_CAD_MUESTRAS"]
fn con_hilos_sale_lo_mismo() {
    for p in muestras() {
        let datos = std::fs::read(&p).unwrap();
        let con = |hilos| {
            leer(
                &datos,
                &Opciones {
                    hilos,
                    cajas: true,
                    ..Default::default()
                },
            )
        };
        let (Ok(uno), Ok(cuatro)) = (con(1), con(4)) else {
            continue;
        };
        assert!(uno == cuatro, "{}", p.display());
        println!("{}: igual", p.display());
    }
}
