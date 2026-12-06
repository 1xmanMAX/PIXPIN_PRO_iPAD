//! Saca de un PDF los flujos de imagen comprimidos con JBIG2, JPX o CCITT (ya sin los otros filtros), para el corpus
//! de la prueba diferencial (`examples/diferencial.rs`):
//!
//!   cargo run --release --example extraer -- archivo.pdf carpeta/ [prefijo] [máximo]
//!
//! Escribe `prefijo-N.jb2` (+ `.glob` con los `/JBIG2Globals`), `prefijo-N.jpx` y `prefijo-N.bin` + `.json` (CCITT).

use pixpinpdf::Documento;

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let d = Documento::abrir(&a[0], None).expect("abrir");
    let dir = &a[1];
    let pre = a.get(2).cloned().unwrap_or_else(|| "img".into());
    let max: usize = a.get(3).and_then(|x| x.parse().ok()).unwrap_or(usize::MAX);
    std::fs::create_dir_all(dir).unwrap();
    let n = d.xref().entradas.len();
    let mut hechos = 0;
    for num in 0..n as u32 {
        if hechos >= max {
            break;
        }
        let Some(o) = d.objeto(num) else { continue };
        let Some(f) = o.como_flujo() else { continue };
        let Ok(dec) = d.datos_flujo(f) else { continue };
        let Some(filtro) = dec.crudo.as_deref() else { continue };
        let base = format!("{dir}/{pre}-{num}");
        let resolver = |o: &pixpinpdf::Obj| d.resolver(o).clone();
        let (fs, ps) = pixpinpdf::xref::filtros_de(&f.dicc, &resolver);
        let parm = fs.iter().position(|x| String::from_utf8_lossy(x) == filtro).and_then(|i| ps.get(i).cloned().flatten());
        match filtro {
            "JBIG2Decode" => {
                std::fs::write(format!("{base}.jb2"), &dec.datos).unwrap();
                if let Some(g) = parm.as_ref().and_then(|p| d.get(p, b"JBIG2Globals")).and_then(|g| g.como_flujo().and_then(|gf| d.datos_flujo(gf).ok())) {
                    std::fs::write(format!("{base}.glob"), &g.datos).unwrap();
                }
            }
            "JPXDecode" => std::fs::write(format!("{base}.jpx"), &dec.datos).unwrap(),
            "CCITTFaxDecode" | "CCF" => {
                std::fs::write(format!("{base}.bin"), &dec.datos).unwrap();
                let p = parm.unwrap_or_default();
                let ent = |k: &[u8], def: i64| d.get(&p, k).and_then(|o| o.como_entero()).unwrap_or(def);
                let si = |k: &[u8], def: bool| d.get(&p, k).and_then(|o| o.como_bool()).unwrap_or(def);
                let alto = d.get(&f.dicc, b"Height").and_then(|o| o.como_entero()).unwrap_or(0);
                let j = format!(
                    "{{\"K\":{},\"Columns\":{},\"Rows\":{},\"EncodedByteAlign\":{},\"EndOfLine\":{},\"EndOfBlock\":{},\"BlackIs1\":{}}}",
                    ent(b"K", 0),
                    ent(b"Columns", 1728),
                    ent(b"Rows", alto),
                    si(b"EncodedByteAlign", false),
                    si(b"EndOfLine", false),
                    si(b"EndOfBlock", true),
                    si(b"BlackIs1", false)
                );
                std::fs::write(format!("{base}.json"), j).unwrap();
            }
            _ => continue,
        }
        hechos += 1;
    }
    println!("{}: {hechos} imágenes", a[0]);
}
