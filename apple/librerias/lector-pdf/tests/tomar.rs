//! **Tomar del PDF** (`dibujo::tomar`): tocar una fórmula hecha de glifos y reglas elige su grupo entero y no lo de al
//! lado; una gráfica de trazados con sus rótulos; una imagen entera; el lazo y el rectángulo; y lo exportado (SVG, PDF
//! de una página, PNG transparente, la imagen original y el texto) conserva lo que se ve: el PDF exportado, vuelto a
//! pintar, cae a menos de un píxel de la región de la página. Todos los PDF son inventados aquí.

mod comun;
use comun::*;
use pixpinpdf::dibujo::tomar::{self, Clase, Opciones, Tipo};
use pixpinpdf::dibujo::dibujar_con;
use pixpinpdf::Documento;

const ALTO: f64 = 300.0;

/// Una página de 400×300: arriba a la izquierda una fórmula ((a+b)/(2c) = x, con fuentes de TeX y una regla de
/// fracción), a su derecha un renglón de texto y debajo una frase; abajo a la izquierda una gráfica (fondo blanco,
/// ejes, marcas, una curva azul y rótulos) con su pie; abajo a la derecha una imagen de 4×3.
fn muestra() -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("CMR10"))]));
    let f2 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("CMMI10"))]));
    let f3 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica"))]));
    let mut px = Vec::new();
    for k in 0..12u8 {
        px.extend_from_slice(&[k * 20, 255 - k * 20, (k % 3) * 120]);
    }
    let im = w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(4)), ("Height", n(3)), ("ColorSpace", nm("DeviceRGB")), ("BitsPerComponent", n(8))], &px);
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
    let cont = w.flujo(vec![], c.as_bytes());
    let raiz = w.reservar();
    let p = w.obj(d(vec![
        ("Type", nm("Page")),
        ("Parent", r(raiz)),
        ("Contents", r(cont)),
        ("MediaBox", rect(0.0, 0.0, 400.0, ALTO)),
        ("Resources", d(vec![("Font", d(vec![("F1", r(f1)), ("F2", r(f2)), ("F3", r(f3))])), ("XObject", d(vec![("Im1", r(im))]))])),
    ]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&comun::Opciones::default())
}

/// Un escaneado: una hoja de 200×200 que es toda una imagen gris de 8×8.
fn escaneado() -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let px: Vec<u8> = (0..64).map(|k| (k * 4) as u8).collect();
    let im = w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(8)), ("Height", n(8)), ("ColorSpace", nm("DeviceGray")), ("BitsPerComponent", n(8))], &px);
    let cont = w.flujo(vec![], b"q 200 0 0 200 0 0 cm /I Do Q");
    let raiz = w.reservar();
    let p = w.obj(d(vec![
        ("Type", nm("Page")),
        ("Parent", r(raiz)),
        ("Contents", r(cont)),
        ("MediaBox", rect(0.0, 0.0, 200.0, 200.0)),
        ("Resources", d(vec![("XObject", d(vec![("I", r(im))]))])),
    ]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&comun::Opciones::default())
}

fn doc() -> Documento {
    Documento::desde_bytes(muestra(), None).expect("abre")
}

/// Un punto del PDF (y hacia arriba) en la vista.
fn v(x: f64, y: f64) -> (f64, f64) {
    (x, ALTO - y)
}

/// Los textos de las letras elegidas.
fn letras(p: &tomar::Pagina, s: &tomar::Seleccion) -> String {
    let mut t = String::new();
    let mut vistos = std::collections::HashSet::new();
    for &o in &s.ordenes {
        if let Some(e) = p.elemento_de_orden(o) {
            if let (Some(g), Some(k)) = (p.glifo(e), e.glifo) {
                if vistos.insert(k) {
                    t.push_str(g.texto.as_deref().unwrap_or("?"));
                }
            }
        }
    }
    t
}

fn clases(p: &tomar::Pagina, s: &tomar::Seleccion, c: Clase) -> usize {
    s.ordenes.iter().filter(|&&o| p.elemento_de_orden(o).map(|e| e.clase == c).unwrap_or(false)).count()
}

#[test]
fn la_lista_sabe_de_que_letra_es_cada_glifo() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let a = p.elementos.iter().find(|e| p.glifo(e).map(|g| g.texto.as_deref() == Some("a")).unwrap_or(false)).expect("la a");
    let g = p.glifo(a).unwrap();
    assert!(g.fuente.contains("CMMI10"));
    assert!((g.tam - 12.0).abs() < 0.01, "cuerpo {}", g.tam);
    assert!((g.origen[0] - 50.0).abs() < 0.01 && (g.origen[1] as f64 - (ALTO - 245.0)).abs() < 0.01, "origen {:?}", g.origen);
    assert!(tomar::fuente_matematica("ABCDEF+CMMI10") && tomar::fuente_matematica("CambriaMath") && !tomar::fuente_matematica("Helvetica"));
}

#[test]
fn tocar_una_formula_elige_la_formula_entera_y_nada_de_al_lado() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    for (x, y, que) in [(53.0, 247.0, "la a"), (63.0, 240.3, "la barra de fracción"), (94.0, 239.0, "la x")] {
        let (vx, vy) = v(x, y);
        let s = tomar::agrupar(&p, 0, vx, vy, 3.0, 1).unwrap_or_else(|| panic!("nada al tocar {que}"));
        let t = letras(&p, &s);
        assert_eq!(s.tipo, Tipo::Formula, "{que}: {t}");
        for c in ["a", "+", "b", "2", "c", "=", "x"] {
            assert!(t.contains(c), "{que}: falta «{c}» en «{t}»");
        }
        assert_eq!(t.chars().count(), 7, "{que}: solo la fórmula, no «{t}»");
        assert_eq!(clases(&p, &s, Clase::Trazado), 1, "{que}: la barra");
        // Nada del renglón de la derecha ni de la frase de debajo.
        assert!(s.caja[2] < 110.0 && s.caja[3] < ALTO - 215.0, "{que}: caja {:?}", s.caja);
    }
}

#[test]
fn ampliar_y_reducir_el_grupo() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(53.0, 247.0);
    let solo = tomar::agrupar(&p, 0, vx, vy, 3.0, 0).unwrap();
    assert_eq!(letras(&p, &solo), "a");
    let grupo = tomar::agrupar(&p, 0, vx, vy, 3.0, 1).unwrap();
    let bloque = tomar::agrupar(&p, 0, vx, vy, 3.0, 3).unwrap();
    assert!(bloque.ordenes.len() > grupo.ordenes.len() && grupo.ordenes.len() > solo.ordenes.len());
}

#[test]
fn tocar_un_renglon_de_texto_elige_el_renglon() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(203.0, 240.0);
    let s = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    assert_eq!(s.tipo, Tipo::Texto);
    assert_eq!(letras(&p, &s), "Textonormaldeprueba");
}

#[test]
fn tocar_la_curva_elige_la_grafica_con_sus_rotulos() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    // Sobre la curva (en x = 100 pasa por y = 110).
    let (vx, vy) = v(100.0, 110.0);
    let s = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    assert_eq!(s.tipo, Tipo::Grafica, "{:?}", s);
    // Ejes (2), marcas (5), curva (1) y el fondo blanco de dentro.
    assert!(clases(&p, &s, Clase::Trazado) >= 8, "trazados: {}", clases(&p, &s, Clase::Trazado));
    let t = letras(&p, &s);
    for c in ["1", "2", "3", "x", "y"] {
        assert!(t.contains(c), "falta el rótulo «{c}» en «{t}»");
    }
    assert!(!t.contains("Figura"), "el pie no: «{t}»");
    assert_eq!(clases(&p, &s, Clase::Imagen), 0);
    assert!(s.caja[1] > ALTO - 175.0, "nada de la fórmula: {:?}", s.caja);
}

#[test]
fn tocar_una_imagen_la_elige_entera_y_da_su_original() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(300.0, 90.0);
    let s = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    assert_eq!(s.tipo, Tipo::Imagen);
    assert_eq!(s.ordenes.len(), 1);
    let (bytes, mime, w, h) = tomar::original(&d, 0, s.ordenes[0]).unwrap();
    assert_eq!((mime, w, h), ("image/png", 4, 3));
    let (pw, ph, rgba) = leer_png(&bytes);
    assert_eq!((pw, ph), (4, 3));
    // La primera muestra (arriba a la izquierda) y la última.
    assert_eq!(&rgba[0..3], &[0, 255, 0]);
    assert_eq!(&rgba[rgba.len() - 4..rgba.len() - 1], &[220, 35, 240]);
    assert!(tomar::seleccion_json(&p, &s).contains("\"img\":"));
}

#[test]
fn el_punto_mira_la_forma_y_no_solo_la_caja() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    // Dentro de la caja de la curva pero lejos de ella (encima del valle): no la toca.
    let (vx, vy) = v(130.0, 140.0);
    let curva = p.elementos.iter().position(|e| e.trazo.map(|c| c[2] > 0.9 && c[0] < 0.1).unwrap_or(false)).expect("la curva azul") as u32;
    assert!(!tomar::en_punto(&p, vx, vy, 1.0).contains(&curva));
    let (vx, vy) = v(100.0, 110.0);
    assert!(tomar::en_punto(&p, vx, vy, 1.0).contains(&curva));
}

#[test]
fn rectangulo_y_lazo() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (x0, y0) = v(44.0, 262.0);
    let (x1, y1) = v(104.0, 222.0);
    let s = tomar::en_region(&p, 0, &[[x0, y0], [x1, y0], [x1, y1], [x0, y1]]);
    assert_eq!(letras(&p, &s).chars().count(), 7, "{}", letras(&p, &s));
    assert_eq!(s.tipo, Tipo::Formula);
    assert!(s.recorte.is_none());
    // Un lazo (un hexágono) alrededor de la gráfica: no entra la imagen ni la fórmula.
    let lazo: Vec<[f64; 2]> = [(20.0, 170.0), (200.0, 170.0), (210.0, 110.0), (200.0, 45.0), (20.0, 45.0), (10.0, 110.0)].iter().map(|&(x, y)| { let q = v(x, y); [q.0, q.1] }).collect();
    let s = tomar::en_region(&p, 0, &lazo);
    assert_eq!(clases(&p, &s, Clase::Imagen), 0);
    assert!(letras(&p, &s).contains('x') && !letras(&p, &s).contains('a'));
    assert!(clases(&p, &s, Clase::Trazado) >= 7);
}

#[test]
fn el_texto_sale_en_orden_de_lectura() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(53.0, 247.0);
    let s = tomar::agrupar(&p, 0, vx, vy, 3.0, 1).unwrap();
    let t = tomar::texto(&d, 0, &s.ordenes, None).unwrap();
    let renglones: Vec<&str> = t.lines().collect();
    assert_eq!(renglones.first().copied(), Some("a+b"), "{t:?}");
    assert_eq!(renglones.last().copied(), Some("2c"), "{t:?}");
    let (vx, vy) = v(203.0, 240.0);
    let s = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    assert_eq!(tomar::texto(&d, 0, &s.ordenes, None).unwrap(), "Texto normal de prueba");
}

// ---- Fidelidad de lo exportado

/// Lo pintado de `doc` (página 0) en la caja de la vista `c`, a `s` px/pt, sin fondo: el alfa.
fn alfa_de(doc: &Documento, c: [f64; 4], s: f64, ancho: u32, alto: u32) -> Vec<u8> {
    let mut b = vec![0u8; ancho as usize * alto as usize * 4];
    dibujar_con(doc, 0, [s, 0.0, 0.0, s, -c[0] * s, -c[1] * s], ancho, alto, &mut b, None, None, false).unwrap();
    b.chunks_exact(4).map(|p| p[3]).collect()
}

/// La mayor distancia (en píxeles, Chebyshev, hasta 4) de un píxel con tinta de una a la tinta más cercana de la otra.
fn distancia(a: &[u8], b: &[u8], w: usize, h: usize) -> usize {
    let tinta = |v: &[u8], x: usize, y: usize| v[y * w + x] >= 128;
    let mut peor = 0;
    for (p, q) in [(a, b), (b, a)] {
        for y in 0..h {
            for x in 0..w {
                if !tinta(p, x, y) {
                    continue;
                }
                let mut r = 0;
                'busca: loop {
                    if r > 4 {
                        break;
                    }
                    for yy in y.saturating_sub(r)..=(y + r).min(h - 1) {
                        for xx in x.saturating_sub(r)..=(x + r).min(w - 1) {
                            if tinta(q, xx, yy) {
                                break 'busca;
                            }
                        }
                    }
                    r += 1;
                }
                peor = peor.max(r);
            }
        }
    }
    peor
}

fn comprobar_pdf(d: &Documento, ordenes: &[u32], que: &str, texto: bool) {
    let op = Opciones { texto, ..Default::default() };
    let c = tomar::caja_exportada(d, 0, ordenes, None, &op).unwrap();
    let pdf = tomar::pdf(d, 0, ordenes, None, &op).unwrap();
    let otro = Documento::desde_bytes(pdf, None).expect("el PDF exportado se abre");
    let (w, h) = otro.pagina(0).unwrap().tamano();
    assert!((w - (c[2] - c[0])).abs() < 0.01 && (h - (c[3] - c[1])).abs() < 0.01, "{que}: la página mide la selección");
    let s = 4.0;
    let (pw, ph) = (((c[2] - c[0]) * s).ceil() as u32, ((c[3] - c[1]) * s).ceil() as u32);
    let original = alfa_de(d, c, s, pw, ph);
    let exportado = {
        let mut b = vec![0u8; pw as usize * ph as usize * 4];
        dibujar_con(&otro, 0, [s, 0.0, 0.0, s, 0.0, 0.0], pw, ph, &mut b, None, None, false).unwrap();
        b.chunks_exact(4).map(|p| p[3]).collect::<Vec<u8>>()
    };
    let tinta = original.iter().filter(|&&v| v >= 128).count();
    assert!(tinta > 50, "{que}: hay algo que comparar ({tinta})");
    let dist = distancia(&original, &exportado, pw as usize, ph as usize);
    assert!(dist <= 1, "{que}: el PDF exportado se aparta {dist} px de la página");
    if texto {
        let t = otro.texto_de_pagina(0).unwrap().texto_corrido();
        assert!(!t.trim().is_empty(), "{que}: el texto invisible se puede copiar");
    }
}

#[test]
fn el_pdf_exportado_es_la_misma_region_a_menos_de_un_pixel() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(53.0, 247.0);
    let f = tomar::agrupar(&p, 0, vx, vy, 3.0, 1).unwrap();
    comprobar_pdf(&d, &f.ordenes, "fórmula", false);
    comprobar_pdf(&d, &f.ordenes, "fórmula con texto", true);
    let (vx, vy) = v(100.0, 110.0);
    let g = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    comprobar_pdf(&d, &g.ordenes, "gráfica", false);
    let (vx, vy) = v(300.0, 90.0);
    let i = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    comprobar_pdf(&d, &i.ordenes, "imagen", false);
}

#[test]
fn el_png_es_transparente_y_a_la_escala_pedida() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(53.0, 247.0);
    let f = tomar::agrupar(&p, 0, vx, vy, 3.0, 1).unwrap();
    let c = tomar::caja_exportada(&d, 0, &f.ordenes, None, &Opciones::default()).unwrap();
    for s in [1.0, 8.0] {
        let (w, h, png) = tomar::png(&d, 0, &f.ordenes, None, s, &Opciones::default()).unwrap();
        assert_eq!((w, h), (((c[2] - c[0]) * s).ceil() as u32, ((c[3] - c[1]) * s).ceil() as u32));
        let (pw, ph, rgba) = leer_png(&png);
        assert_eq!((pw, ph), (w, h));
        assert_eq!(rgba[3], 0, "la esquina es transparente");
        assert!(rgba.chunks_exact(4).any(|q| q[3] > 200 && q[0] < 60), "con tinta negra");
    }
    // Recoloreada a blanco: la tinta es blanca.
    let blanco = Opciones { color: Some([1.0, 1.0, 1.0]), ..Default::default() };
    let (_, _, png) = tomar::png(&d, 0, &f.ordenes, None, 4.0, &blanco).unwrap();
    let (_, _, rgba) = leer_png(&png);
    assert!(rgba.chunks_exact(4).filter(|q| q[3] > 200).all(|q| q[0] > 240 && q[1] > 240 && q[2] > 240));
}

#[test]
fn quitar_el_fondo_blanco_y_grosor_minimo() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(100.0, 110.0);
    let g = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    // Con el fondo blanco de la gráfica, el centro del área es blanco opaco; sin él, transparente.
    let c = tomar::caja_exportada(&d, 0, &g.ordenes, None, &Opciones::default()).unwrap();
    let centro = |rgba: &[u8], w: u32, s: f64| {
        let (x, y) = (((60.0 - c[0]) * s) as usize, ((ALTO - 130.0 - c[1]) * s) as usize);
        rgba[(y * w as usize + x) * 4 + 3]
    };
    let (w, _, png) = tomar::png(&d, 0, &g.ordenes, None, 2.0, &Opciones::default()).unwrap();
    let (_, _, rgba) = leer_png(&png);
    assert_eq!(centro(&rgba, w, 2.0), 255);
    let sin = Opciones { sin_blanco: true, ..Default::default() };
    let (w, _, png) = tomar::png(&d, 0, &g.ordenes, None, 2.0, &sin).unwrap();
    let (_, _, rgba) = leer_png(&png);
    assert_eq!(centro(&rgba, w, 2.0), 0);
    let svg = tomar::svg(&d, 0, &g.ordenes, None, &sin).unwrap();
    assert!(!svg.contains("fill=\"#ffffff\""));
    // Grosor mínimo de 2 pt: los ejes de 0,5 pt salen con 2.
    let gordo = Opciones { grosor_min: 2.0, ..Default::default() };
    let svg = tomar::svg(&d, 0, &g.ordenes, None, &gordo).unwrap();
    assert!(svg.contains("stroke-width=\"2\""), "{svg}");
}

#[test]
fn el_svg_es_propio_y_entero() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (vx, vy) = v(53.0, 247.0);
    let f = tomar::agrupar(&p, 0, vx, vy, 3.0, 1).unwrap();
    let svg = tomar::svg(&d, 0, &f.ordenes, None, &Opciones { texto: true, ..Default::default() }).unwrap();
    assert!(svg.starts_with("<?xml") && svg.trim_end().ends_with("</svg>"));
    assert!(svg.contains("data-pindesk=\"tomar-1\"") && svg.contains("viewBox="));
    assert_eq!(svg.matches("<path").count(), f.ordenes.len(), "un camino por orden");
    assert!(svg.contains(">a</text>") && svg.contains(">=</text>"));
    // Ningún número con coma decimal.
    assert!(!svg.contains(",5") && !svg.contains("NaN"));
    // La imagen, incrustada en PNG.
    let (vx, vy) = v(300.0, 90.0);
    let i = tomar::agrupar(&p, 0, vx, vy, 2.0, 1).unwrap();
    let svg = tomar::svg(&d, 0, &i.ordenes, None, &Opciones::default()).unwrap();
    assert!(svg.contains("<image") && svg.contains("data:image/png;base64,"));
}

#[test]
fn en_un_escaneado_se_recorta_como_imagen() {
    let d = Documento::desde_bytes(escaneado(), None).unwrap();
    let p = tomar::elementos(&d, 0).unwrap();
    assert!(p.escaneada);
    let s = tomar::agrupar(&p, 0, 100.0, 100.0, 2.0, 1).unwrap();
    assert!(s.escaneada && s.tipo == Tipo::Imagen);
    let r = [[50.0, 50.0], [150.0, 50.0], [150.0, 100.0], [50.0, 100.0]];
    let s = tomar::en_region(&p, 0, &r);
    assert!(s.recorte.is_some() && s.tipo == Tipo::Imagen);
    let (w, h, _) = tomar::png(&d, 0, &s.ordenes, s.recorte.as_deref(), 1.0, &Opciones::default()).unwrap();
    assert_eq!((w, h), (101, 51), "el recorte (con medio punto de margen)");
    assert!(tomar::seleccion_json(&p, &s).contains("\"e\":true"));
    let svg = tomar::svg(&d, 0, &s.ordenes, s.recorte.as_deref(), &Opciones::default()).unwrap();
    assert!(svg.contains("clip-path=\"url(#sel)\""));
}

#[test]
fn la_consulta_da_el_detalle_de_cada_elemento() {
    let d = doc();
    let p = tomar::elementos(&d, 0).unwrap();
    let (x0, y0) = v(44.0, 262.0);
    let (x1, y1) = v(104.0, 222.0);
    let j = tomar::elementos_json(&p, [x0, y0, x1, y1], 100);
    assert!(j.contains("\"f\":\"CMMI10\"") && j.contains("\"u\":\"a\"") && j.contains("\"m\":true"), "{j}");
    assert!(j.contains("\"k\":\"t\""), "la barra");
}

/// Un PNG de 8 bits (RGB o RGBA, sin entrelazar) a RGBA: lo justo para leer lo que escribe `tomar`.
fn leer_png(b: &[u8]) -> (u32, u32, Vec<u8>) {
    assert_eq!(&b[..8], &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);
    let mut i = 8;
    let (mut w, mut h, mut tipo) = (0u32, 0u32, 0u8);
    let mut z = Vec::new();
    while i + 8 <= b.len() {
        let largo = u32::from_be_bytes(b[i..i + 4].try_into().unwrap()) as usize;
        let t = &b[i + 4..i + 8];
        let datos = &b[i + 8..i + 8 + largo];
        match t {
            b"IHDR" => {
                w = u32::from_be_bytes(datos[0..4].try_into().unwrap());
                h = u32::from_be_bytes(datos[4..8].try_into().unwrap());
                tipo = datos[9];
            }
            b"IDAT" => z.extend_from_slice(datos),
            _ => {}
        }
        i += 12 + largo;
    }
    let z = miniz_oxide::inflate::decompress_to_vec_zlib(&z).unwrap();
    // Gris (0), gris con alfa (4), RGB (2) o RGBA (6).
    let n = match tipo {
        0 => 1,
        4 => 2,
        2 => 3,
        _ => 4,
    };
    let crudo = desfiltrar_png(&z, w as usize * n, n);
    let mut out = Vec::new();
    for p in crudo.chunks_exact(n) {
        out.extend_from_slice(&match n {
            1 => [p[0], p[0], p[0], 255],
            2 => [p[0], p[0], p[0], p[1]],
            3 => [p[0], p[1], p[2], 255],
            _ => [p[0], p[1], p[2], p[3]],
        });
    }
    assert_eq!(out.len(), (w * h * 4) as usize);
    (w, h, out)
}

/// Deshace los filtros de fila de PNG (W3C PNG §9.2), escrito aparte del codificador para comprobarlo.
fn desfiltrar_png(z: &[u8], ancho: usize, bpp: usize) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::with_capacity(z.len());
    for (f, fila) in z.chunks_exact(ancho + 1).enumerate() {
        let tipo = fila[0];
        assert!(tipo <= 4, "filtro {tipo}");
        let base = out.len();
        for i in 0..ancho {
            let x = fila[1 + i];
            let a = if i >= bpp { out[base + i - bpp] } else { 0 };
            let b = if f > 0 { out[base - ancho + i] } else { 0 };
            let c = if f > 0 && i >= bpp { out[base - ancho + i - bpp] } else { 0 };
            let pred = match tipo {
                0 => 0,
                1 => a,
                2 => b,
                3 => ((a as u16 + b as u16) / 2) as u8,
                _ => {
                    let p = a as i16 + b as i16 - c as i16;
                    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
                    if pa <= pb && pa <= pc {
                        a
                    } else if pb <= pc {
                        b
                    } else {
                        c
                    }
                }
            };
            out.push(x.wrapping_add(pred));
        }
    }
    out
}

/// Un degradado con ruido: los filtros tienen que dejarlo idéntico y más pequeño que sin filtro.
#[test]
fn los_filtros_de_png_van_y_vuelven_y_encogen() {
    let (w, h) = (97usize, 61usize);
    let mut px = Vec::with_capacity(w * h * 4);
    let mut s = 12345u32;
    for y in 0..h {
        for x in 0..w {
            s = s.wrapping_mul(1_103_515_245).wrapping_add(12345);
            let ruido = ((s >> 16) & 3) as u8;
            let a = if (x + y) % 17 == 0 { 128 } else { 255 };
            px.extend_from_slice(&[(x * 2) as u8 + ruido, (y * 4) as u8, ((x + y) % 256) as u8, a]);
        }
    }
    for bpp in [1usize, 2, 3, 4] {
        let crudo: Vec<u8> = px.chunks_exact(4).flat_map(|p| p[..bpp].to_vec()).collect();
        let f = tomar::filtrar_filas_png(&crudo, w * bpp, bpp);
        assert_eq!(f.len(), (w * bpp + 1) * h);
        assert_eq!(desfiltrar_png(&f, w * bpp, bpp), crudo, "bpp {bpp}");
        let sin: Vec<u8> = crudo.chunks_exact(w * bpp).flat_map(|r| std::iter::once(0).chain(r.iter().copied())).collect();
        let (con, sin) = (miniz_oxide::deflate::compress_to_vec_zlib(&f, 6).len(), miniz_oxide::deflate::compress_to_vec_zlib(&sin, 6).len());
        assert!(con < sin, "bpp {bpp}: con filtros {con}, sin {sin}");
    }
    // El PNG entero, en RGBA no premultiplicado: lo leído es lo escrito.
    let png = tomar::codificar_png(w as u32, h as u32, &px, false);
    let (lw, lh, leido) = leer_png(&png);
    assert_eq!((lw, lh), (w as u32, h as u32));
    assert_eq!(leido, px);
    // Gris opaco: sale de tipo 0 (un byte por píxel).
    let gris: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let g = (i % 251) as u8;
            [g, g, g, 255]
        })
        .collect();
    let png = tomar::codificar_png(w as u32, h as u32, &gris, false);
    assert_eq!(png[25], 0, "tipo de color gris");
    assert_eq!(leer_png(&png).2, gris);
}
