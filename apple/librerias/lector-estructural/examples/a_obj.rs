//! Pasa la escena de un modelo a un OBJ con colores por vértice (para mirarla con cualquier visor de OBJ al probar):
//! `cargo run --release --example a_obj -- modelo.e2k salida.obj`
use std::io::Write;

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() < 3 {
        eprintln!("uso: a_obj <modelo> <salida.obj>");
        return;
    }
    let m = match lector_estructural::leer_archivo(std::path::Path::new(&a[1])) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    let e = lector_estructural::geometria::escena(&m, &Default::default());
    let mut w = std::io::BufWriter::new(std::fs::File::create(&a[2]).unwrap());
    let mut base = 1usize;
    for p in &e.piezas {
        writeln!(w, "o {}_{}", p.clase.nombre(), p.nombre.replace(' ', "_")).unwrap();
        for q in &p.puntos {
            writeln!(
                w,
                "v {} {} {} {} {} {}",
                q[0], q[1], q[2], p.color[0], p.color[1], p.color[2]
            )
            .unwrap();
        }
        for t in p.indices.chunks_exact(3) {
            writeln!(
                w,
                "f {} {} {}",
                t[0] as usize + base,
                t[1] as usize + base,
                t[2] as usize + base
            )
            .unwrap();
        }
        base += p.puntos.len();
    }
}
