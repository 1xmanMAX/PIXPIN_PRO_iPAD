//! Compila `tests/c/prueba.c` contra `include/lector_cad.h` y la `staticlib`
//! (con el compilador que elige el crate `cc`) y lo corre sobre un DXF
//! armado aqui.
//!
//! Solo en Linux y macOS (en Windows habria que enlazar otras librerias del sistema).

use std::path::{Path, PathBuf};
use std::process::Command;

const MUESTRA: &str = "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1015\n9\n$INSUNITS\n70\n6\n\
9\n$EXTMIN\n10\n0.0\n20\n0.0\n30\n0.0\n9\n$EXTMAX\n10\n10.0\n20\n10.0\n30\n0.0\n0\nENDSEC\n\
0\nSECTION\n2\nTABLES\n0\nTABLE\n2\nLAYER\n0\nLAYER\n2\n0\n70\n0\n62\n7\n6\nContinuous\n\
0\nLAYER\n2\nMUROS\n70\n0\n62\n-1\n6\nContinuous\n370\n50\n0\nENDTAB\n0\nENDSEC\n\
0\nSECTION\n2\nBLOCKS\n0\nBLOCK\n8\n0\n2\nPUERTA\n70\n0\n10\n0.0\n20\n0.0\n30\n0.0\n\
0\nLINE\n8\n0\n10\n0.0\n20\n0.0\n30\n0.0\n11\n1.0\n21\n0.0\n31\n0.0\n0\nENDBLK\n8\n0\n0\nENDSEC\n\
0\nSECTION\n2\nENTITIES\n0\nLINE\n5\n1A\n8\nMUROS\n10\n0.0\n20\n0.0\n30\n0.0\n11\n10.0\n21\n10.0\n31\n0.0\n\
0\nCIRCLE\n8\n0\n10\n5.0\n20\n5.0\n30\n0.0\n40\n2.0\n39\n3.0\n\
0\nINSERT\n8\n0\n2\nPUERTA\n10\n2.0\n20\n2.0\n30\n0.0\n0\nENDSEC\n0\nEOF\n";

/// `.../target/debug/deps/prueba_c-xxxx` -> `.../target/debug`.
fn dir_de_salida() -> PathBuf {
    let exe = std::env::current_exe().expect("exe");
    exe.parent()
        .and_then(Path::parent)
        .expect("dir")
        .to_path_buf()
}

#[test]
fn programa_en_c() {
    if !(cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
        eprintln!("saltada: solo Linux y macOS");
        return;
    }
    let salida = dir_de_salida();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    // `cargo test` solo arma el rlib: se pide la staticlib aparte, en el mismo directorio de salida.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut build = Command::new(cargo);
    build
        .args(["build", "--lib", "-p", "lector-cad-ffi"])
        .env("CARGO_TARGET_DIR", salida.parent().expect("target"))
        .current_dir(raiz);
    if salida.ends_with("release") {
        build.arg("--release");
    }
    let st = build.status().expect("no corre cargo");
    assert!(st.success(), "no se arma la staticlib");
    let lib = salida.join("liblector_cad.a");
    assert!(lib.exists(), "no esta {}", lib.display());
    let include = raiz.join("../../include");
    let fuente = raiz.join("tests/c/prueba.c");
    let tmp = salida.join("prueba-c");
    std::fs::create_dir_all(&tmp).expect("tmp");
    let dxf = tmp.join("muestra.dxf");
    std::fs::write(&dxf, MUESTRA).expect("dxf");
    let exe = tmp.join("prueba");

    let triple = format!(
        "{}-{}",
        std::env::consts::ARCH,
        if cfg!(target_os = "macos") {
            "apple-darwin"
        } else {
            "unknown-linux-gnu"
        }
    );
    let compilador = cc::Build::new()
        .opt_level(0)
        .target(&triple)
        .host(&triple)
        .cargo_metadata(false)
        .warnings(true)
        .get_compiler();
    let mut cmd = compilador.to_command();
    cmd.arg("-std=c99")
        .arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg("-I")
        .arg(&include)
        .arg(&fuente)
        .arg(&lib)
        .arg("-o")
        .arg(&exe);
    if cfg!(target_os = "linux") {
        cmd.args(["-lpthread", "-ldl", "-lm"]);
    } else {
        cmd.args(["-framework", "CoreFoundation", "-lm"]);
    }
    let st = cmd.status().expect("no corre el compilador de C");
    assert!(st.success(), "no compila el programa en C: {cmd:?}");

    let out = Command::new(&exe).arg(&dxf).output().expect("corre");
    let texto = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    eprintln!("{texto}");
    assert_eq!(
        out.status.code(),
        Some(0),
        "el programa en C fallo:\n{texto}"
    );
}
