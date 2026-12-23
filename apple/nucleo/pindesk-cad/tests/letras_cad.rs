//! **Los textos de un plano caen en su sitio sin las letras de Windows** (el
//! usuario en el iPhone, 23-dic-2026: «no estan tan alineados»):
//! `letras-cad.dxf` es un cajetin con cada texto centrado en una casilla a la
//! medida de su letra. Lo hace `herramientas/muestras-formatos.py`, que
//! tambien lo pone en las capturas.

use pindesk_cad::modelo::{GLIFO_DE_RAYAS, Modelo};

/// La caja de lo dibujado de las letras cuyo centro cae entre `y0` e `y1`.
fn caja_entre(m: &Modelo, y0: f64, y1: f64) -> Option<(f64, f64, f64, f64)> {
    let mut c: Option<(f64, f64, f64, f64)> = None;
    for l in &m.letras {
        let y = l.pos[1] as f64 + m.origen[1];
        if y < y0 || y > y1 {
            continue;
        }
        let g = m.glifos[l.glifo as usize];
        let (d, n) = (g[0] as usize, (g[1] & !GLIFO_DE_RAYAS) as usize);
        for p in &m.malla_letras[d..d + n] {
            let x = (l.pos[0] + l.m[0] * p[0] + l.m[1] * p[1]) as f64 + m.origen[0];
            let y = (l.pos[1] + l.m[2] * p[0] + l.m[3] * p[1]) as f64 + m.origen[1];
            let k = c.get_or_insert((x, y, x, y));
            *k = (k.0.min(x), k.1.min(y), k.2.max(x), k.3.max(y));
        }
    }
    c
}

#[test]
fn cada_texto_llena_su_casilla_y_queda_en_medio() {
    let ruta = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/muestras/letras-cad.dxf");
    let (m, _) = pindesk_cad::convertir::convertir_fichero(&ruta).unwrap();
    // Para verlo: PINDESK_VER_LETRAS=<fichero> escribe lo que se pinta.
    if let Ok(f) = std::env::var("PINDESK_VER_LETRAS") {
        let mut s = String::new();
        for l in &m.letras {
            let g = m.glifos[l.glifo as usize];
            let rayas = g[1] & GLIFO_DE_RAYAS != 0;
            s += if rayas { "R" } else { "T" };
            for p in &m.malla_letras[g[0] as usize..(g[0] + (g[1] & !GLIFO_DE_RAYAS)) as usize] {
                s += &format!(
                    " {:.4} {:.4}",
                    (l.pos[0] + l.m[0] * p[0] + l.m[1] * p[1]) as f64 + m.origen[0],
                    (l.pos[1] + l.m[2] * p[0] + l.m[3] * p[1]) as f64 + m.origen[1]
                );
            }
            s += "\n";
        }
        std::fs::write(f, s).unwrap();
    }
    for (i, (nombre, ancho)) in [("Arial", 12.25), ("Arial Narrow", 10.04), ("Times", 9.41), ("Calibri", 8.86), ("romans.shx", 13.48)]
        .into_iter()
        .enumerate()
    {
        let y = 14.0 - i as f64 * 2.4;
        let (x0, y0, x1, y1) = caja_entre(&m, y - 0.95, y + 0.95).unwrap_or_else(|| panic!("{nombre}: no se pinta"));
        println!("{nombre}: ancho {:.2} (casilla {ancho}), centro {:.2} {:.2}", x1 - x0, (x0 + x1) / 2.0, (y0 + y1) / 2.0);
        assert!(((x1 - x0) / ancho - 1.0).abs() < 0.04, "{nombre}: mide {} y no {ancho}", x1 - x0);
        assert!(((x0 + x1) / 2.0 - 7.0).abs() < 0.12, "{nombre}: descentrado en x");
        assert!(((y0 + y1) / 2.0 - y).abs() < 0.15, "{nombre}: descentrado en y");
    }
    // El MTEXT: izquierda, centro y derecha de una caja de 0,8 a 13,2.
    let paso = 0.8 * 5.0 / 3.0 * 1.2;
    let fila = |k: f64| caja_entre(&m, 2.2 - 0.8 - k * paso - 0.1, 2.2 - 0.8 - k * paso + 0.1).unwrap();
    let (a, b, c) = (fila(0.0), fila(1.0), fila(2.0));
    assert!((a.0 - 0.8).abs() < 0.15, "a la izquierda: {a:?}");
    assert!(((b.0 + b.2) / 2.0 - 7.0).abs() < 0.12, "en medio: {b:?}");
    // En negrita de verdad: con Liberation Sans Bold mide 5,1; con la estrecha, 3,7.
    assert!(b.2 - b.0 > 4.2, "«Centrado» va en Arial negrita: {b:?}");
    assert!((c.2 - 13.2).abs() < 0.15, "a la derecha: {c:?}");
}
