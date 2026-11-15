//! Compila `tests/c/prueba.c` contra `include/lector_project.h` y la `staticlib`, y lo corre sobre
//! un MPX armado aqui. Solo en Linux y macOS, y solo si hay compilador de C (`cc`).

use std::path::{Path, PathBuf};
use std::process::Command;

const MUESTRA: &str = "MPX,Microsoft Project for Windows,4.0,ANSI\r\n20,Standard,0,1,1,1,1,1,0\r\n41,1,40,49\r\n50,Ana,1,1\r\n61,1,3,90,98,50,51,40\r\n70,Obra,1,1,1,07/01/03,09/01/03,3d\r\n75,1,1,24h,,,,,,,07/01/03,09/01/03,,1\r\n";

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
    if Command::new("cc").arg("--version").output().is_err() {
        eprintln!("saltada: no hay compilador de C");
        return;
    }
    let salida = dir_de_salida();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    // `cargo test` solo arma el rlib: se pide la staticlib aparte, en el mismo directorio de salida.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let mut build = Command::new(cargo);
    build
        .args(["build", "--lib", "-p", "lector-project-ffi"])
        .env("CARGO_TARGET_DIR", salida.parent().expect("target"))
        .current_dir(raiz);
    if salida.ends_with("release") {
        build.arg("--release");
    }
    assert!(
        build.status().expect("no corre cargo").success(),
        "no se arma la staticlib"
    );
    let lib = salida.join("liblector_project.a");
    assert!(lib.exists(), "no esta {}", lib.display());
    let tmp = salida.join("prueba-c");
    std::fs::create_dir_all(&tmp).expect("tmp");
    let muestra = tmp.join("muestra.mpx");
    std::fs::write(&muestra, MUESTRA).expect("muestra");
    let exe = tmp.join("prueba");
    let mut cc = Command::new("cc");
    cc.arg("-Wall")
        .arg("-Wextra")
        .arg("-Werror")
        .arg("-I")
        .arg(raiz.join("../../include"))
        .arg(raiz.join("tests/c/prueba.c"))
        .arg(&lib)
        .arg("-o")
        .arg(&exe);
    if cfg!(target_os = "linux") {
        cc.args(["-lpthread", "-ldl", "-lm"]);
    }
    let r = cc.output().expect("no corre cc");
    assert!(
        r.status.success(),
        "no compila: {}",
        String::from_utf8_lossy(&r.stderr)
    );
    let r = Command::new(&exe)
        .arg(&muestra)
        .output()
        .expect("no corre la prueba");
    let texto = String::from_utf8_lossy(&r.stdout);
    assert!(r.status.success(), "fallo: {texto}");
    assert!(
        texto.contains("formato 3 origen MPX tareas 1 recursos 1 asignaciones 1 calendarios 1"),
        "{texto}"
    );
    assert!(texto.contains("\"nombre\":\"Obra\""), "{texto}");
    assert!(texto.contains("\"dias\":3.0"), "{texto}");
    assert!(texto.contains("de una vez si"), "{texto}");
    assert!(texto.contains("basura rechazada 1"), "{texto}");
}
