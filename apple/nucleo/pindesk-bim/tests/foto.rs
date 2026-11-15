//! **Fotos de los modelos, sin tarjeta grafica**: un rasterizador minimo
//! (proyeccion paralela desde una esquina, profundidad por pixel, luz por la
//! normal y las aristas vivas encima) pinta la casa de `muestras` y el Revit
//! sintetico a PNG, para mirarlos. Las fotos quedan en
//! `PINDESK_BIM_FOTOS` (o en la carpeta temporal, `pindesk-bim-fotos`).

mod muestras;

use pindesk_cad::modelo3d::Modelo3d;

const ANCHO: usize = 640;
const ALTO: usize = 480;

fn normal(n: u32) -> [f32; 3] {
    let b = |k: u32| ((n >> (8 * k)) & 0xff) as u8 as i8 as f32 / 127.0;
    [b(0), b(1), b(2)]
}

fn color(c: u32) -> [f32; 4] {
    let b = |k: u32| ((c >> (8 * k)) & 0xff) as f32 / 255.0;
    [b(0), b(1), b(2), b(3)]
}

/// Pinta el modelo; devuelve los pixeles RGB y cuantos no son fondo.
fn pintar(m: &Modelo3d, rumbo: f32, altura: f32) -> (Vec<u8>, usize) {
    let (sr, cr, sa, ca) = (rumbo.sin(), rumbo.cos(), altura.sin(), altura.cos());
    // A la camara: x a la derecha, y arriba, z hacia el que mira.
    let ver = |p: [f32; 3]| -> [f32; 3] {
        let x = p[0] * cr - p[1] * sr;
        let y0 = p[0] * sr + p[1] * cr;
        [x, p[2] * ca - y0 * sa, -(p[2] * sa + y0 * ca)]
    };
    let c = m.caja;
    let esquinas: Vec<[f32; 3]> = (0..8)
        .map(|i| {
            ver([
                if i & 1 == 0 { c[0] } else { c[3] },
                if i & 2 == 0 { c[1] } else { c[4] },
                if i & 4 == 0 { c[2] } else { c[5] },
            ])
        })
        .collect();
    let (mut x0, mut x1, mut y0, mut y1) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
    for e in &esquinas {
        x0 = x0.min(e[0]);
        x1 = x1.max(e[0]);
        y0 = y0.min(e[1]);
        y1 = y1.max(e[1]);
    }
    let escala = 0.9 * (ANCHO as f32 / (x1 - x0).max(1e-6)).min(ALTO as f32 / (y1 - y0).max(1e-6));
    let a_pantalla = |p: [f32; 3]| -> [f32; 3] {
        let v = ver(p);
        [
            ANCHO as f32 / 2.0 + (v[0] - (x0 + x1) / 2.0) * escala,
            ALTO as f32 / 2.0 - (v[1] - (y0 + y1) / 2.0) * escala,
            v[2],
        ]
    };
    const FONDO: [f32; 3] = [0.925, 0.933, 0.945];
    let mut px: Vec<[f32; 3]> = vec![FONDO; ANCHO * ALTO];
    let mut prof = vec![f32::MAX; ANCHO * ALTO];
    let luz = {
        let l = [0.45f32, -0.35, 0.82];
        let n = (l[0] * l[0] + l[1] * l[1] + l[2] * l[2]).sqrt();
        [l[0] / n, l[1] / n, l[2] / n]
    };
    let mut triangulo = |idx: &[u32], opaco: bool| {
        let vs: Vec<_> = idx.iter().map(|&i| m.vertices[i as usize]).collect();
        let p: Vec<[f32; 3]> = vs.iter().map(|v| a_pantalla(v.pos)).collect();
        let n = normal(vs[0].normal);
        let col = color(vs[0].color);
        let l = (n[0] * luz[0] + n[1] * luz[1] + n[2] * luz[2]).abs();
        let tono = 0.45 + 0.55 * l;
        let rgb = [col[0] * tono, col[1] * tono, col[2] * tono];
        let alfa = if opaco { 1.0 } else { col[3].max(0.25) };
        let (bx0, bx1) = (
            p.iter()
                .map(|q| q[0])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as usize,
            p.iter()
                .map(|q| q[0])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(ANCHO as f32 - 1.0) as usize,
        );
        let (by0, by1) = (
            p.iter()
                .map(|q| q[1])
                .fold(f32::MAX, f32::min)
                .floor()
                .max(0.0) as usize,
            p.iter()
                .map(|q| q[1])
                .fold(f32::MIN, f32::max)
                .ceil()
                .min(ALTO as f32 - 1.0) as usize,
        );
        let area =
            (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area.abs() < 1e-9 {
            return;
        }
        for y in by0..=by1 {
            for x in bx0..=bx1 {
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let w0 = ((p[1][0] - fx) * (p[2][1] - fy) - (p[2][0] - fx) * (p[1][1] - fy)) / area;
                let w1 = ((p[2][0] - fx) * (p[0][1] - fy) - (p[0][0] - fx) * (p[2][1] - fy)) / area;
                let w2 = 1.0 - w0 - w1;
                if w0 < 0.0 || w1 < 0.0 || w2 < 0.0 {
                    continue;
                }
                let z = w0 * p[0][2] + w1 * p[1][2] + w2 * p[2][2];
                let k = y * ANCHO + x;
                if z < prof[k] {
                    if opaco {
                        prof[k] = z;
                        px[k] = rgb;
                    } else {
                        for c in 0..3 {
                            px[k][c] = px[k][c] * (1.0 - alfa) + rgb[c] * alfa;
                        }
                    }
                }
            }
        }
    };
    for t in m.opacos.chunks_exact(3) {
        triangulo(t, true);
    }
    for t in m.transparentes.chunks_exact(3) {
        triangulo(t, false);
    }
    // Las aristas vivas, finas y oscuras, encima de lo que se ve.
    for a in m.aristas.chunks_exact(2) {
        let (p, q) = (
            a_pantalla(m.vertices[a[0] as usize].pos),
            a_pantalla(m.vertices[a[1] as usize].pos),
        );
        let pasos = ((q[0] - p[0]).abs().max((q[1] - p[1]).abs()).ceil() as usize).max(1);
        for s in 0..=pasos {
            let t = s as f32 / pasos as f32;
            let (x, y, z) = (
                p[0] + (q[0] - p[0]) * t,
                p[1] + (q[1] - p[1]) * t,
                p[2] + (q[2] - p[2]) * t,
            );
            if x < 0.0 || y < 0.0 || x >= ANCHO as f32 || y >= ALTO as f32 {
                continue;
            }
            let k = y as usize * ANCHO + x as usize;
            if z <= prof[k] + 0.02 * (c[3] - c[0]).abs().max(1.0) {
                px[k] = [0.2, 0.2, 0.22];
            }
        }
    }
    let mut pintados = 0;
    let rgb: Vec<u8> = px
        .iter()
        .flat_map(|c| {
            let v = [
                (c[0].clamp(0.0, 1.0) * 255.0) as u8,
                (c[1].clamp(0.0, 1.0) * 255.0) as u8,
                (c[2].clamp(0.0, 1.0) * 255.0) as u8,
            ];
            if *c != FONDO {
                pintados += 1;
            }
            v
        })
        .collect();
    (rgb, pintados)
}

fn guardar(nombre: &str, rgb: &[u8]) -> std::path::PathBuf {
    let dir = std::env::var_os("PINDESK_BIM_FOTOS")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("pindesk-bim-fotos"));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join(nombre);
    let f = std::fs::File::create(&ruta).unwrap();
    let mut e = png::Encoder::new(std::io::BufWriter::new(f), ANCHO as u32, ALTO as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(rgb).unwrap();
    ruta
}

#[test]
fn pinta_la_casa_ifc() {
    let m = pindesk_bim::de_ifc(muestras::casa().as_bytes()).unwrap();
    let (rgb, pintados) = pintar(&m, 0.6, 0.55);
    let r = guardar("casa-ifc.png", &rgb);
    eprintln!("foto: {}", r.display());
    // La casa ocupa buena parte de la foto (no un punto, no la foto entera).
    let total = ANCHO * ALTO;
    assert!(
        pintados > total / 6 && pintados < total,
        "{pintados} de {total}"
    );
    // Desde el otro lado: el muro sur con el hueco de la puerta.
    let (rgb, _) = pintar(&m, 0.6 + std::f32::consts::PI, 0.35);
    let r = guardar("casa-ifc-puerta.png", &rgb);
    eprintln!("foto: {}", r.display());
    // Sin la cubierta, se ve dentro: la mesa y las ventanas.
    let mut sin_techo = m.clone();
    let techo = sin_techo
        .elementos
        .iter()
        .position(|e| e.tipo == "IfcRoof")
        .unwrap() as u32;
    let fuera = |v: &mut Vec<u32>, paso: usize| {
        let viejo = std::mem::take(v);
        *v = viejo
            .chunks_exact(paso)
            .filter(|t| sin_techo_vertice(&m, t[0]) != techo)
            .flatten()
            .copied()
            .collect();
    };
    fuera(&mut sin_techo.opacos, 3);
    fuera(&mut sin_techo.transparentes, 3);
    fuera(&mut sin_techo.aristas, 2);
    let (rgb, _) = pintar(&sin_techo, 0.6, 0.75);
    let r = guardar("casa-ifc-sin-cubierta.png", &rgb);
    eprintln!("foto: {}", r.display());
}

fn sin_techo_vertice(m: &Modelo3d, i: u32) -> u32 {
    m.vertices[i as usize].elemento
}

#[test]
fn pinta_el_revit_sintetico() {
    let r = lector_rvt::Revit::abrir_bytes(lector_rvt::sintetico::modelo_sintetico()).unwrap();
    let m = pindesk_bim::revit::a_modelo3d(&r).unwrap();
    let (rgb, pintados) = pintar(&m, 0.6, 0.9);
    let ruta = guardar("revit-sintetico.png", &rgb);
    eprintln!("foto: {}", ruta.display());
    assert!(pintados > 1000, "{pintados}");
}
