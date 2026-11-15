//! Compila `tests/c/prueba.c` contra `include/lector_rvt.h` y la
//! `staticlib`, y lo corre sobre el Revit sintetico. Solo en Linux y macOS
//! (en Windows habria que enlazar otras librerias del sistema). Si no hay
//! compilador de C (`$CC` o `cc`), la prueba se salta.

#![cfg(unix)]

use std::path::PathBuf;
use std::process::Command;

fn carpeta_del_target() -> PathBuf {
    // target/<perfil>/deps/prueba_c-xxxx → target/<perfil>
    let exe = std::env::current_exe().expect("ruta de la prueba");
    exe.parent()
        .and_then(|p| p.parent())
        .expect("carpeta del perfil")
        .to_path_buf()
}

#[test]
fn programa_en_c() {
    let raiz = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let libreria = raiz.join("../..");
    // `cargo test` la deja en deps/; `cargo build`, un nivel arriba.
    let perfil = carpeta_del_target();
    let estatica = [
        perfil.join("deps/liblector_rvt.a"),
        perfil.join("liblector_rvt.a"),
    ]
    .into_iter()
    .find(|p| p.exists())
    .expect("falta liblector_rvt.a");
    let tmp = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let muestra = tmp.join("sintetico.rfa");
    std::fs::write(&muestra, nucleo::sintetico::revit_sintetico()).unwrap();
    let modelo = tmp.join("modelo.rvt");
    std::fs::write(&modelo, nucleo::sintetico::modelo_sintetico()).unwrap();
    let exe = tmp.join("prueba_c");
    let cc = std::env::var("CC").unwrap_or_else(|_| "cc".into());
    let mut c = Command::new(&cc);
    c.arg("-std=c99")
        .arg("-Wall")
        .arg("-Werror")
        .arg("-I")
        .arg(libreria.join("include"))
        .arg(raiz.join("tests/c/prueba.c"))
        .arg(&estatica)
        .arg("-o")
        .arg(&exe);
    if cfg!(target_os = "linux") {
        c.args(["-lpthread", "-ldl", "-lm"]);
    }
    let Ok(salida) = c.output() else {
        eprintln!("sin compilador de C ({cc}): prueba saltada");
        return;
    };
    assert!(
        salida.status.success(),
        "no compilo:\n{}",
        String::from_utf8_lossy(&salida.stderr)
    );
    let r = Command::new(&exe)
        .arg(&muestra)
        .arg(&modelo)
        .output()
        .unwrap();
    assert!(
        r.status.success(),
        "el programa fallo ({:?}):\n{}",
        r.status.code(),
        String::from_utf8_lossy(&r.stderr)
    );
}
