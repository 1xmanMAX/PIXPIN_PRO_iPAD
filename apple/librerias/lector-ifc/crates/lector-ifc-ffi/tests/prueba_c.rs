//! Compila `tests/c/prueba.c` contra `include/lector_ifc.h` y la `staticlib`
//! (con el compilador que elige el crate `cc`) y lo corre sobre un IFC armado
//! aqui: comprueba los `sizeof`, los errores, el JSON y la geometria con una
//! forma compartida.
//!
//! Solo en Linux y macOS (en Windows habria que enlazar otras librerias del
//! sistema).

use std::path::{Path, PathBuf};
use std::process::Command;

/// Un muro con una ventana mapeada dos veces (la misma forma), en mm.
const MUESTRA: &str = "ISO-10303-21;
HEADER;FILE_DESCRIPTION(('ViewDefinition [CoordinationView]'),'2;1');
FILE_NAME('muestra.ifc','2026-11-09T00:00:00',(''),(''),'','','');
FILE_SCHEMA(('IFC4'));ENDSEC;
DATA;
#1=IFCPROJECT('0p',$,'Obra',$,$,$,$,$,#9);
#9=IFCUNITASSIGNMENT((#10));
#10=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);
#2=IFCBUILDINGSTOREY('0s',$,'Planta \\X2\\00F1\\X0\\',$,$,$,$,$,.ELEMENT.,3000.);
#3=IFCRELAGGREGATES('0r',$,$,$,#1,(#2));
#4=IFCWALL('0w',$,'Muro',$,$,#20,#30,$,$);
#5=IFCWINDOW('0v',$,'Ventana A',$,$,#20,#50,$,$,$,$,$,$);
#6=IFCWINDOW('0x',$,'Ventana B',$,$,#20,#51,$,$,$,$,$,$);
#7=IFCRELCONTAINEDINSPATIALSTRUCTURE('0c',$,$,$,(#4,#5,#6),#2);
#20=IFCLOCALPLACEMENT($,#21);
#21=IFCAXIS2PLACEMENT3D(#22,$,$);
#22=IFCCARTESIANPOINT((0.,0.,0.));
#30=IFCPRODUCTDEFINITIONSHAPE($,$,(#31));
#31=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#32));
#32=IFCEXTRUDEDAREASOLID(#33,$,#35,2500.);
#33=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,4000.,200.);
#35=IFCDIRECTION((0.,0.,1.));
#40=IFCREPRESENTATIONMAP(#21,#41);
#41=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#42));
#42=IFCEXTRUDEDAREASOLID(#43,$,#35,1000.);
#43=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,800.,60.);
#50=IFCPRODUCTDEFINITIONSHAPE($,$,(#52));
#51=IFCPRODUCTDEFINITIONSHAPE($,$,(#53));
#52=IFCSHAPEREPRESENTATION($,'Body','MappedRepresentation',(#54));
#53=IFCSHAPEREPRESENTATION($,'Body','MappedRepresentation',(#55));
#54=IFCMAPPEDITEM(#40,#56);
#55=IFCMAPPEDITEM(#40,#57);
#56=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#58,$,$);
#57=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#59,$,$);
#58=IFCCARTESIANPOINT((-1000.,0.,1000.));
#59=IFCCARTESIANPOINT((1000.,0.,1000.));
ENDSEC;
END-ISO-10303-21;
";

/// `.../target/debug/deps/prueba_c-xxxx` → `.../target/debug`.
fn dir_de_salida() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    exe.parent().unwrap().parent().unwrap().to_path_buf()
}

#[test]
fn programa_en_c() {
    if !(cfg!(target_os = "linux") || cfg!(target_os = "macos")) {
        eprintln!("saltada: solo Linux y macOS");
        return;
    }
    let salida = dir_de_salida();
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    // `cargo test` solo arma el rlib: se pide la staticlib aparte, en el mismo
    // directorio de salida.
    let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".into());
    let st = Command::new(cargo)
        .args(["build", "--lib", "-p", "lector-ifc-ffi", "-j", "2"])
        .env("CARGO_TARGET_DIR", salida.parent().unwrap())
        .current_dir(raiz)
        .status()
        .expect("no corre cargo");
    assert!(st.success(), "no se arma la staticlib");
    let lib = salida.join("liblector_ifc.a");
    assert!(lib.exists(), "no esta {}", lib.display());
    let include = raiz.join("../../include");
    let fuente = raiz.join("tests/c/prueba.c");
    let tmp = salida.join("prueba-c-ifc");
    std::fs::create_dir_all(&tmp).unwrap();
    let ifc = tmp.join("muestra.ifc");
    std::fs::write(&ifc, MUESTRA).unwrap();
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

    let out = Command::new(&exe).arg(&ifc).output().unwrap();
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
