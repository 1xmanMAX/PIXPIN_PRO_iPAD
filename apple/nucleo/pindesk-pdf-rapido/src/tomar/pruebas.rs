//! Las pruebas de `TomarDelPdfTest.kt` de Android (`94caf066`) que no son de
//! la pantalla, con la hoja inventada de `librerias/lector-pdf/tests/tomar.rs`:
//! tocar una formula elige la formula entera y no el renglon de al lado; el
//! SVG y el PDF que salen dibujan lo mismo que el motor a menos de un pixel;
//! la formula se guarda en «Mias» como figura vectorial, sin repetirse.

use super::*;
use pindesk_motor2d::figuras_propias::{libreria, vectorial};

/// La hoja de 400x300 de las pruebas de la libreria: formula, renglon,
/// frase, grafica e imagen.
fn muestra() -> Vec<u8> {
    let px: Vec<u8> = (0..36u32)
        .map(|k| {
            let i = k / 3;
            match k % 3 {
                0 => (i * 20) as u8,
                1 => (255 - i * 20) as u8,
                _ => ((i % 3) * 120) as u8,
            }
        })
        .collect();
    let c = "\
BT /F2 12 Tf 50 245 Td (a) Tj ET
BT /F1 12 Tf 58 245 Td (+) Tj ET
BT /F2 12 Tf 67 245 Td (b) Tj ET
48 240 30 0.6 re f
BT /F1 12 Tf 55 228 Td (2) Tj ET
BT /F2 12 Tf 61 228 Td (c) Tj ET
BT /F1 12 Tf 82 237 Td (=) Tj ET
BT /F2 12 Tf 92 237 Td (x) Tj ET
BT /F3 10 Tf 200 237 Td (Texto normal de prueba) Tj ET
BT /F1 10 Tf 40 205 Td (Esta frase larga sigue) Tj ET
1 1 1 rg 40 60 140 100 re f
0 g 0.5 w 0 0 0 RG
40 60 m 180 60 l S
40 60 m 40 160 l S
80 57 m 80 63 l S 120 57 m 120 63 l S 160 57 m 160 63 l S
37 100 m 43 100 l S 37 140 m 43 140 l S
q 0 0 1 RG 1 w 40 110 m 60 150 80 150 100 110 c 120 70 140 70 160 110 c S Q
BT /F3 8 Tf 78 49 Td (1) Tj ET
BT /F3 8 Tf 118 49 Td (2) Tj ET
BT /F3 8 Tf 158 49 Td (3) Tj ET
BT /F3 8 Tf 184 57 Td (x) Tj ET
BT /F3 8 Tf 37 163 Td (y) Tj ET
BT /F3 8 Tf 40 30 Td (Figura de prueba con su pie largo) Tj ET
q 80 0 0 60 250 60 cm /Im1 Do Q
";
    let mut objs: Vec<Vec<u8>> = vec![
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        b"<</Type/Pages/Kids[3 0 R]/Count 1>>".to_vec(),
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 400 300]/Contents 4 0 R/Resources<</Font<</F1 5 0 R/F2 6 0 R/F3 7 0 R>>/XObject<</Im1 8 0 R>>>>>>".to_vec(),
        format!("<</Length {}>>\nstream\n{c}\nendstream", c.len()).into_bytes(),
        b"<</Type/Font/Subtype/Type1/BaseFont/CMR10>>".to_vec(),
        b"<</Type/Font/Subtype/Type1/BaseFont/CMMI10>>".to_vec(),
        b"<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>".to_vec(),
    ];
    let mut im = format!(
        "<</Type/XObject/Subtype/Image/Width 4/Height 3/ColorSpace/DeviceRGB/BitsPerComponent 8/Length {}>>\nstream\n",
        px.len()
    )
    .into_bytes();
    im.extend_from_slice(&px);
    im.extend_from_slice(b"\nendstream");
    objs.push(im);
    escribir_pdf(&objs)
}

/// Un escaneado: una hoja de 200x200 que es toda una imagen gris de 8x8.
fn escaneado() -> Vec<u8> {
    let px: Vec<u8> = (0..64u32).map(|k| (k * 4) as u8).collect();
    let c = "q 200 0 0 200 0 0 cm /I Do Q";
    let mut im = format!(
        "<</Type/XObject/Subtype/Image/Width 8/Height 8/ColorSpace/DeviceGray/BitsPerComponent 8/Length {}>>\nstream\n",
        px.len()
    )
    .into_bytes();
    im.extend_from_slice(&px);
    im.extend_from_slice(b"\nendstream");
    escribir_pdf(&[
        b"<</Type/Catalog/Pages 2 0 R>>".to_vec(),
        b"<</Type/Pages/Kids[3 0 R]/Count 1>>".to_vec(),
        b"<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 200]/Contents 4 0 R/Resources<</XObject<</I 5 0 R>>>>>>".to_vec(),
        format!("<</Length {}>>\nstream\n{c}\nendstream", c.len()).into_bytes(),
        im,
    ])
}

fn escribir_pdf(objs: &[Vec<u8>]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut ofs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        ofs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let x = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f\r\n", objs.len() + 1).as_bytes());
    for o in ofs {
        out.extend_from_slice(format!("{o:010} 00000 n\r\n").as_bytes());
    }
    out.extend_from_slice(
        format!(
            "trailer\n<</Size {}/Root 1 0 R>>\nstartxref\n{x}\n%%EOF\n",
            objs.len() + 1
        )
        .as_bytes(),
    );
    out
}

fn carpeta(nombre: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("pindesk-tomar-{}-{nombre}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn abrir(dir: &std::path::Path, nombre: &str, bytes: &[u8]) -> Documento {
    let r = dir.join(nombre);
    std::fs::write(&r, bytes).unwrap();
    Documento::abrir(&r, false).expect("abre")
}

/// Tocar (x, y) en puntos de la vista (desde arriba) de la muestra.
fn tocar(d: &Documento, x: f64, y: f64, nivel: i32) -> Option<Seleccion> {
    d.tomar_tocar(0, x / 400.0, y / 300.0, 4.0, nivel)
}

/// Ancho y alto de un PNG (de su IHDR).
fn medida_png(b: &[u8]) -> (u32, u32) {
    assert!(b.starts_with(b"\x89PNG"));
    let n = |k: usize| u32::from_be_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
    (n(16), n(20))
}

#[test]
fn tocar_una_formula_elige_la_formula_entera_y_no_lo_de_al_lado() {
    let dir = carpeta("formula");
    let d = abrir(&dir, "tomar.pdf", &muestra());
    assert_eq!(d.tomar_medida(0), Some((400.0, 300.0)));
    // Desde la «b» de arriba, la regla de fraccion y la «x» de la derecha:
    // siempre la misma formula.
    let desde_b = tocar(&d, 70.0, 51.0, 1).expect("la b");
    for (x, y) in [(70.0, 51.0), (60.0, 59.7), (95.0, 60.0)] {
        let s = tocar(&d, x, y, 1).unwrap();
        assert_eq!(s.tipo, Tipo::Formula, "desde ({x}, {y})");
        assert_eq!(s.nivel, 1);
        let c = s.caja_pt();
        assert!(
            (44.0..=50.0).contains(&c[0]),
            "empieza en la regla: {}",
            c[0]
        );
        assert!((96.0..=110.0).contains(&c[2]), "llega a la x: {}", c[2]);
        assert!(c[2] < 190.0, "no coge el renglon de al lado");
        assert!(c[3] < 86.0, "no coge la frase de debajo: {}", c[3]);
        assert!(c[1] > 35.0);
        assert_eq!(
            s.ordenes, desde_b.ordenes,
            "las mismas piezas desde cualquier sitio"
        );
        assert_eq!(s.piezas.len(), s.ordenes.len());
        assert!(s.piezas.iter().any(|p| p.clase == 't'), "la barra");
    }
    assert_eq!(que_guardar(&desde_b, &Opciones::default()), QueGuardar::Svg);
    // El renglon de al lado es texto, y no lleva la formula.
    let t = tocar(&d, 220.0, 60.0, 1).unwrap();
    assert_eq!(t.tipo, Tipo::Texto);
    assert!(t.caja_pt()[0] >= 195.0);
    assert_eq!(d.tomar_texto(&t).unwrap().trim(), "Texto normal de prueba");
    // Nivel 0: solo la letra.
    assert_eq!(tocar(&d, 70.0, 51.0, 0).unwrap().ordenes.len(), 1);
    // La imagen, con su resolucion original y su original.
    let im = tocar(&d, 290.0, 210.0, 1).unwrap();
    assert_eq!(im.tipo, Tipo::Imagen);
    assert_eq!(im.imagen_medida, (4, 3));
    let (b, ext) = d.tomar_original(&im).unwrap();
    assert_eq!(ext, "png");
    assert_eq!(medida_png(&b), (4, 3));
    assert_eq!(que_guardar(&im, &Opciones::default()), QueGuardar::Original);
    let recoloreada = Opciones {
        color: Some([0.0, 0.0, 0.0]),
        ..Opciones::default()
    };
    assert_eq!(que_guardar(&im, &recoloreada), QueGuardar::Svg);
    // Lejos de todo, nada.
    assert!(tocar(&d, 395.0, 295.0, 1).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

/// La «tinta» (0–255) de un pixel RGBA sin premultiplicar puesto sobre
/// blanco.
fn tinta(p: &[u8]) -> i32 {
    let a = p[3] as f64 / 255.0;
    let lum = 0.299 * p[0] as f64 + 0.587 * p[1] as f64 + 0.114 * p[2] as f64;
    (255.0 - (255.0 * (1.0 - a) + lum * a)) as i32
}

/// Lo que pinta `b` a menos de un pixel de lo que pinta `a`: cada pixel con
/// tinta clara de uno tiene uno con algo de tinta a un pixel o menos en el
/// otro. Devuelve los que no.
fn fuera(a: (u32, u32, &[u8]), b: (u32, u32, &[u8])) -> Vec<String> {
    assert!(
        a.0.abs_diff(b.0) <= 1 && a.1.abs_diff(b.1) <= 1,
        "medidas: {}x{} y {}x{}",
        a.0,
        a.1,
        b.0,
        b.1
    );
    let (w, h) = (a.0.min(b.0) as i64, a.1.min(b.1) as i64);
    let mut malos = Vec::new();
    for (p, q, nombre) in [(a, b, "a→b"), (b, a, "b→a")] {
        let en = |m: (u32, u32, &[u8]), x: i64, y: i64| {
            let i = ((y * m.0 as i64 + x) * 4) as usize;
            tinta(&m.2[i..i + 4])
        };
        let mut fuerte = 0;
        for y in 0..h {
            for x in 0..w {
                if en(p, x, y) < 160 {
                    continue;
                }
                fuerte += 1;
                let hay = (-1..=1).any(|dy| {
                    (-1..=1).any(|dx| {
                        let (xx, yy) = (x + dx, y + dy);
                        (0..w).contains(&xx) && (0..h).contains(&yy) && en(q, xx, yy) >= 40
                    })
                });
                if !hay && malos.len() < 20 {
                    malos.push(format!("{nombre} ({x}, {y})"));
                }
            }
        }
        assert!(fuerte > 20, "{nombre}: sin tinta");
    }
    malos
}

#[test]
fn el_svg_y_el_pdf_conservan_la_geometria_a_menos_de_un_pixel() {
    let dir = carpeta("fidelidad");
    let d = abrir(&dir, "tomar.pdf", &muestra());
    let escala = 3.0;
    for (nombre, (x, y)) in [("formula", (70.0, 51.0)), ("grafica", (100.0, 190.0))] {
        let s = tocar(&d, x, y, 1).unwrap();
        let (w, h, motor) = d.tomar_rgba(&s, &Opciones::default(), escala).unwrap();
        let png = d
            .tomar_exportar(&s, Formato::Png, &Opciones::default(), escala)
            .unwrap();
        assert_eq!(medida_png(&png), (w, h));
        // El SVG, leido y pintado como la figura vectorial de «Mias».
        let svg = d
            .tomar_exportar(&s, Formato::Svg, &Opciones::default(), 1.0)
            .unwrap();
        let dib = vectorial::leer(std::str::from_utf8(&svg).unwrap())
            .unwrap_or_else(|| panic!("{nombre}: el SVG no se lee"));
        assert!(dib.propio);
        let (vw, vh, vista) = vectorial::rasterizar(&dib, w, &|_| None).unwrap();
        let mal = fuera((w, h, &motor), (vw, vh, &vista));
        assert!(mal.is_empty(), "{nombre}, SVG: {mal:?}");
        // El PDF de una hoja, pintado por el motor a la misma escala.
        let pdf = d
            .tomar_exportar(&s, Formato::Pdf, &Opciones::default(), 1.0)
            .unwrap();
        let otro = abrir(&dir, &format!("tomado-{nombre}.pdf"), &pdf);
        let (pw, ph) = otro.tamano_pt(0).unwrap();
        let (hw, hh) = ((pw * escala).ceil() as u32, (ph * escala).ceil() as u32);
        let mut hoja = vec![0u8; (hw * hh * 4) as usize];
        otro.pintar(
            0,
            [escala, 0.0, 0.0, escala, 0.0, 0.0],
            hw,
            hh,
            &mut hoja,
            None,
        )
        .unwrap_or_else(|e| panic!("{nombre}: el PDF no se pinta: {e:?}"));
        let mal = fuera((w, h, &motor), (hw, hh, &hoja));
        assert!(mal.is_empty(), "{nombre}, PDF: {mal:?}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn la_formula_tomada_se_ve_nitida_a_8_aumentos_y_se_guarda_en_mias() {
    let dir = carpeta("mias");
    let d = abrir(&dir, "tomar.pdf", &muestra());
    let s = tocar(&d, 70.0, 51.0, 1).unwrap();
    let svg = d
        .tomar_exportar(&s, Formato::Svg, &Opciones::default(), 1.0)
        .unwrap();
    let dib = vectorial::leer(std::str::from_utf8(&svg).unwrap()).unwrap();
    let k = 8.0;
    let (w, _, px) =
        vectorial::rasterizar(&dib, (dib.ancho * k).round() as u32, &|_| None).unwrap();
    // La regla de la fraccion (0,6 pt, de y = 59,4 a 60 en la vista) en
    // x = 50: casi 5 px de tinta llena y como mucho un pixel a medias por
    // borde.
    let col = ((50.0 - dib.x0) * k) as u32;
    let (y0, y1) = (((56.0 - dib.y0) * k) as u32, ((64.0 - dib.y0) * k) as u32);
    let alfa = |y: u32| px[((y * w + col) * 4 + 3) as usize];
    let llenos = (y0..=y1).filter(|y| alfa(*y) > 230).count();
    let a_medias = (y0..=y1).filter(|y| (25..=230).contains(&alfa(*y))).count();
    assert!((4..=5).contains(&llenos), "llenos: {llenos}");
    assert!(a_medias <= 2, "a medias: {a_medias}");
    // Guardada en «Mias», vectorial, con su proporcion; la misma otra vez no
    // se repite.
    let mias = dir.join("figuras-propias");
    let (f, nueva) = libreria::guardar_svg(&mias, &svg, 1_790_000_000_000).unwrap();
    assert!(nueva && f.vectorial());
    let (mw, mh) = dib.medida_de_diseno();
    assert!(((mw as f64 / mh as f64) - dib.ancho / dib.alto).abs() < 0.05);
    let (_, nueva) = libreria::guardar_svg(&mias, &svg, 1_790_000_000_001).unwrap();
    assert!(!nueva);
    assert_eq!(
        libreria::todas(&mias)
            .iter()
            .filter(|f| f.vectorial())
            .count(),
        1
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn rectangulo_lazo_y_escaneado() {
    let dir = carpeta("region");
    let d = abrir(&dir, "tomar.pdf", &muestra());
    // Un rectangulo alrededor de la formula: la formula y nada mas.
    let r = d
        .tomar_region(
            0,
            &rectangulo((44.0 / 400.0, 35.0 / 300.0), (105.0 / 400.0, 80.0 / 300.0)),
        )
        .unwrap();
    assert_eq!(r.nivel, -1);
    assert_eq!(r.tipo, Tipo::Formula);
    assert_eq!(
        rectangulo((0.5, 0.5), (0.1, 0.2)),
        [(0.1, 0.2), (0.5, 0.2), (0.5, 0.5), (0.1, 0.5)]
    );
    assert!(d.tomar_region(0, &[(0.0, 0.0), (0.1, 0.1)]).is_none());
    // Un escaneado: se recorta como imagen con el lazo, y a «Mias» va el
    // recorte en PNG.
    let e = abrir(&dir, "escaneado.pdf", &escaneado());
    let s = e
        .tomar_region(0, &[(0.1, 0.1), (0.6, 0.1), (0.4, 0.5)])
        .unwrap();
    assert!(s.escaneada);
    assert!(s.recorte.is_some());
    assert_eq!(
        que_guardar(&s, &Opciones::default()),
        QueGuardar::PngRecortado
    );
    let png = e
        .tomar_exportar(&s, Formato::Png, &Opciones::default(), escala_png(&s))
        .unwrap();
    assert!(png.starts_with(b"\x89PNG"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn la_escala_del_png_y_el_nombre_del_fichero() {
    let s = |w: f64, h: f64| Seleccion {
        pagina: 0,
        tipo: Tipo::Dibujo,
        nivel: 1,
        escaneada: false,
        ancho_pt: 1000.0,
        alto_pt: 1000.0,
        caja: [0.0, 0.0, w / 1000.0, h / 1000.0],
        ordenes: vec![1],
        piezas: Vec::new(),
        imagen: None,
        imagen_medida: (0, 0),
        recorte: None,
    };
    assert_eq!(escala_png(&s(100.0, 50.0)), 4.0);
    assert_eq!(escala_png(&s(2048.0, 10.0)), 2.0);
    assert_eq!(escala_png(&s(1e6, 1.0)), 0.25);
    assert_eq!(
        nombre_de_fichero("Apuntes: tema/1.pdf", 1_234_567, "svg"),
        "Apuntes tema1-34567.svg"
    );
    assert_eq!(nombre_de_fichero("...", 5, "png"), "PinDesk-5.png");
    assert!(es_jpeg(&[0xFF, 0xD8, 0xFF, 0xE0, 0]));
    assert_eq!(
        Formato::TODOS.map(Formato::extension),
        ["svg", "pdf", "png"]
    );
}
