//! `cargo bench -p lector-ifc`: cuanto tarda cada fase con un edificio
//! sintetico (plantas de muros extruidos con huecos, ventanas mapeadas y
//! b-reps), en un hilo y en todos. Sin dependencias: mide con `Instant` y da
//! la mejor de varias vueltas.
//!
//! `LIFC_BENCH_ARCHIVO=obra.ifc cargo bench -p lector-ifc` mide ademas un
//! archivo real.

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use lector_ifc::{Modelo, Opciones};

/// Un edificio de `plantas` plantas con `muros` muros por planta.
fn edificio(plantas: usize, muros: usize) -> String {
    let mut s = String::from(
        "ISO-10303-21;\nHEADER;\nFILE_DESCRIPTION((''),'2;1');\nFILE_NAME('bench.ifc','',(''),(''),'','','');\n\
         FILE_SCHEMA(('IFC4'));\nENDSEC;\nDATA;\n\
         #1=IFCPROJECT('p',$,'Bench',$,$,$,$,$,#2);\n#2=IFCUNITASSIGNMENT((#3));\n\
         #3=IFCSIUNIT(*,.LENGTHUNIT.,.MILLI.,.METRE.);\n#4=IFCCARTESIANPOINT((0.,0.,0.));\n\
         #5=IFCDIRECTION((0.,0.,1.));\n#6=IFCAXIS2PLACEMENT3D(#4,$,$);\n#7=IFCLOCALPLACEMENT($,#6);\n\
         #8=IFCBUILDING('b',$,'Edificio',$,$,#7,$,$,.ELEMENT.,$,$,$);\n#9=IFCRELAGGREGATES('a',$,$,$,#1,(#8));\n\
         #10=IFCREPRESENTATIONMAP(#6,#11);\n#11=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#12));\n\
         #12=IFCEXTRUDEDAREASOLID(#13,$,#5,1200.);\n#13=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,900.,60.);\n",
    );
    let mut id = 100usize;
    let mut sig = || {
        id += 1;
        id
    };
    let mut plantas_ids = Vec::new();
    for p in 0..plantas {
        let (st, pl, ax, pt) = (sig(), sig(), sig(), sig());
        plantas_ids.push(st);
        let _ = writeln!(s, "#{pt}=IFCCARTESIANPOINT((0.,0.,{}.));", p * 3000);
        let _ = writeln!(s, "#{ax}=IFCAXIS2PLACEMENT3D(#{pt},$,$);");
        let _ = writeln!(s, "#{pl}=IFCLOCALPLACEMENT(#7,#{ax});");
        let _ = writeln!(
            s,
            "#{st}=IFCBUILDINGSTOREY('s{p}',$,'Planta {p}',$,$,#{pl},$,$,.ELEMENT.,{}.);",
            p * 3000
        );
        let mut contenido = Vec::new();
        for m in 0..muros {
            let (w, wl, wa, wp, ws, wr, we, wf, ps) = (
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
            );
            let x = (m % 40) * 6000;
            let y = (m / 40) * 6000;
            let _ = writeln!(s, "#{wp}=IFCCARTESIANPOINT(({x}.,{y}.,0.));");
            let _ = writeln!(s, "#{wa}=IFCAXIS2PLACEMENT3D(#{wp},$,$);");
            let _ = writeln!(s, "#{wl}=IFCLOCALPLACEMENT(#{pl},#{wa});");
            let _ = writeln!(
                s,
                "#{wf}=IFCRECTANGLEPROFILEDEF(.AREA.,$,#{ps},5000.,200.);"
            );
            let _ = writeln!(s, "#{ps}=IFCAXIS2PLACEMENT2D(#{wp},$);");
            let _ = writeln!(s, "#{we}=IFCEXTRUDEDAREASOLID(#{wf},$,#5,2800.);");
            let _ = writeln!(
                s,
                "#{wr}=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#{we}));"
            );
            let _ = writeln!(s, "#{ws}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{wr}));");
            let _ = writeln!(s, "#{w}=IFCWALL('w{p}_{m}',$,'Muro',$,$,#{wl},#{ws},$,$);");
            contenido.push(w);
            // Un hueco con su ventana mapeada.
            let (o, ol, oa, op, os, or, oe, of, rv) = (
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
                sig(),
            );
            let _ = writeln!(s, "#{op}=IFCCARTESIANPOINT(({}.,{}.,900.));", x + 2000, y);
            let _ = writeln!(s, "#{oa}=IFCAXIS2PLACEMENT3D(#{op},$,$);");
            let _ = writeln!(s, "#{ol}=IFCLOCALPLACEMENT(#{pl},#{oa});");
            let _ = writeln!(s, "#{of}=IFCRECTANGLEPROFILEDEF(.AREA.,$,$,900.,400.);");
            let _ = writeln!(s, "#{oe}=IFCEXTRUDEDAREASOLID(#{of},$,#5,1200.);");
            let _ = writeln!(
                s,
                "#{or}=IFCSHAPEREPRESENTATION($,'Body','SweptSolid',(#{oe}));"
            );
            let _ = writeln!(s, "#{os}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{or}));");
            let _ = writeln!(
                s,
                "#{o}=IFCOPENINGELEMENT('o{p}_{m}',$,$,$,$,#{ol},#{os},$,$);"
            );
            let _ = writeln!(s, "#{rv}=IFCRELVOIDSELEMENT('v{p}_{m}',$,$,$,#{w},#{o});");
            let (v, vs, vr, vm, vo) = (sig(), sig(), sig(), sig(), sig());
            let _ = writeln!(s, "#{vo}=IFCCARTESIANTRANSFORMATIONOPERATOR3D($,$,#4,$,$);");
            let _ = writeln!(s, "#{vm}=IFCMAPPEDITEM(#10,#{vo});");
            let _ = writeln!(
                s,
                "#{vr}=IFCSHAPEREPRESENTATION($,'Body','MappedRepresentation',(#{vm}));"
            );
            let _ = writeln!(s, "#{vs}=IFCPRODUCTDEFINITIONSHAPE($,$,(#{vr}));");
            let _ = writeln!(
                s,
                "#{v}=IFCWINDOW('v{p}_{m}',$,'Ventana',$,$,#{ol},#{vs},$,$,$,$,$,$);"
            );
            contenido.push(v);
            // Un pset por muro.
            let (ps1, pv, rp) = (sig(), sig(), sig());
            let _ = writeln!(
                s,
                "#{pv}=IFCPROPERTYSINGLEVALUE('IsExternal',$,IFCBOOLEAN(.T.),$);"
            );
            let _ = writeln!(
                s,
                "#{ps1}=IFCPROPERTYSET('ps{p}_{m}',$,'Pset_WallCommon',$,(#{pv}));"
            );
            let _ = writeln!(
                s,
                "#{rp}=IFCRELDEFINESBYPROPERTIES('rp{p}_{m}',$,$,$,(#{w}),#{ps1});"
            );
        }
        let lista: Vec<String> = contenido.iter().map(|i| format!("#{i}")).collect();
        let r = sig();
        let _ = writeln!(
            s,
            "#{r}=IFCRELCONTAINEDINSPATIALSTRUCTURE('c{p}',$,$,$,({}),#{st});",
            lista.join(",")
        );
    }
    let lista: Vec<String> = plantas_ids.iter().map(|i| format!("#{i}")).collect();
    let r = sig();
    let _ = writeln!(
        s,
        "#{r}=IFCRELAGGREGATES('ap',$,$,$,#8,({}));",
        lista.join(",")
    );
    s.push_str("ENDSEC;\nEND-ISO-10303-21;\n");
    s
}

fn mejor<T>(vueltas: usize, mut f: impl FnMut() -> T) -> Duration {
    (0..vueltas)
        .map(|_| {
            let t = Instant::now();
            std::hint::black_box(f());
            t.elapsed()
        })
        .min()
        .unwrap_or_default()
}

fn medir(nombre: &str, bytes: &[u8]) {
    let mb = bytes.len() as f64 / 1e6;
    let ms = |d: Duration| d.as_secs_f64() * 1000.0;
    let abrir = mejor(5, || {
        Modelo::abrir_archivo(bytes)
            .map(|m| m.num_entidades())
            .unwrap_or(0)
    });
    let Ok(m) = Modelo::abrir_archivo(bytes) else {
        println!("{nombre}: no se abre");
        return;
    };
    let estructura = mejor(3, || m.estructura().plantas.len());
    let propiedades = mejor(3, || {
        m.ids_de_tipo("IFCWALL")
            .take(2000)
            .map(|id| m.propiedades(id).len())
            .sum::<usize>()
    });
    let uno = Opciones {
        hilos: 1,
        ..Opciones::default()
    };
    let todos = Opciones::default();
    let mut tris = 0;
    let g1 = mejor(3, || {
        tris = m.geometria(&uno, |_| {}).triangulos;
    });
    let gn = mejor(3, || m.geometria(&todos, |_| {}).triangulos);
    println!(
        "{nombre}: {mb:.1} MB, {} entidades\n  abrir {:.1} ms ({:.0} MB/s)  estructura {:.1} ms  psets(2000) {:.1} ms\n  \
         geometria {:.1} ms en 1 hilo, {:.1} ms en todos ({} triangulos)",
        m.num_entidades(),
        ms(abrir),
        mb / abrir.as_secs_f64().max(1e-9),
        ms(estructura),
        ms(propiedades),
        ms(g1),
        ms(gn),
        tris
    );
}

fn main() {
    // `cargo test` corre los bench con `--bench`; sin argumentos, igual.
    for (plantas, muros) in [(4, 50), (20, 400)] {
        let s = edificio(plantas, muros);
        medir(
            &format!("sintetico {plantas} plantas x {muros} muros"),
            s.as_bytes(),
        );
    }
    if let Some(r) = std::env::var_os("LIFC_BENCH_ARCHIVO") {
        match std::fs::read(&r) {
            Ok(b) => medir(&r.to_string_lossy(), &b),
            Err(e) => println!("{}: {e}", r.to_string_lossy()),
        }
    }
}
