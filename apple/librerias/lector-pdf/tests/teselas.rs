//! **Las teselas** (dic-2026): que encajan sin costuras con la página entera (con el índice espacial en las teselas y el
//! recorrido entero en la página), que el lote en paralelo da lo mismo que una a una, que la cancelación para, y **que
//! el texto no se mueve** entre la hoja base y las teselas de cualquier nivel (centroides de las palabras, < 0,5 px de
//! pantalla). PDFs inventados aquí.

mod comun;
use comun::*;
use pixpinpdf::dibujo::teselas::{self, Tesela};
use pixpinpdf::dibujo::{dibujar_con, dibujar_pagina};
use pixpinpdf::Documento;

fn pdf(contenido: &str, ancho: f64, alto: f64, extra: impl FnOnce(&mut Escritor) -> Vec<(&'static str, V)>) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica")), ("Encoding", nm("WinAnsiEncoding"))]));
    let mas = extra(&mut w);
    let cont = w.flujo(vec![], contenido.as_bytes());
    let raiz = w.reservar();
    let mut res = vec![("Font", d(vec![("F1", r(f1))]))];
    res.extend(mas);
    let p = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, ancho, alto)), ("Resources", d(res))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(&Opciones::default())
}

/// Una página cargada: 3 000 rayas y cuadros (para que haya índice), texto, un recorte y un grupo con transparencia
/// que también tiene muchas órdenes dentro.
fn cargada() -> Vec<u8> {
    let mut az = Azar(99);
    let mut c = String::from("0.3 w\n");
    for k in 0..3000 {
        let x = az.hasta(3900) as f64 / 10.0;
        let y = az.hasta(2900) as f64 / 10.0;
        if k % 3 == 0 {
            c.push_str(&format!("{:.2} {:.2} {:.2} rg {x} {y} 3 2 re f\n", az.hasta(100) as f64 / 100.0, 0.3, 0.6));
        } else {
            c.push_str(&format!("{x} {y} m {} {} l S\n", x + az.hasta(80) as f64 / 10.0 - 4.0, y + az.hasta(80) as f64 / 10.0 - 4.0));
        }
    }
    c.push_str("q 50 50 m 350 60 l 300 250 l h W n 0 0 1 rg 0 0 400 300 re f Q\n");
    c.push_str("/G Do\n0 g\n");
    for k in 0..20 {
        c.push_str(&linea(13.37 + k as f64 * 0.31, 280.0 - k as f64 * 13.1, 9.0, b"Texto de prueba 0123 Hamburgo"));
    }
    let mut dentro = String::from("/H gs\n");
    for _ in 0..800 {
        let x = az.hasta(3800) as f64 / 10.0;
        let y = az.hasta(2800) as f64 / 10.0;
        dentro.push_str(&format!("1 0 0 rg {x} {y} 4 4 re f\n"));
    }
    pdf(&c, 400.0, 300.0, move |w| {
        let g = w.flujo(
            vec![
                ("Type", nm("XObject")),
                ("Subtype", nm("Form")),
                ("BBox", rect(0.0, 0.0, 400.0, 300.0)),
                ("Group", d(vec![("S", nm("Transparency"))])),
                ("Resources", d(vec![("ExtGState", d(vec![("H", d(vec![("ca", V::F(0.5))]))]))])),
            ],
            dentro.as_bytes(),
        );
        vec![("XObject", d(vec![("G", r(g))]))]
    })
}

/// Las teselas que cubren `caja` (puntos) a `escala`, cosidas: (x0, y0 en píxeles del nivel, ancho, alto, RGBA).
fn mosaico(doc: &Documento, escala: f64, lado: u32, caja: [f64; 4]) -> (i64, i64, usize, usize, Vec<u8>) {
    let (pw, ph) = doc.pagina(0).unwrap().tamano();
    let ts = teselas::cubren(caja, pw, ph, escala, lado);
    let (x0, y0) = (ts.iter().map(|t| t.x).min().unwrap(), ts.iter().map(|t| t.y).min().unwrap());
    let (x1, y1) = (ts.iter().map(|t| t.x).max().unwrap(), ts.iter().map(|t| t.y).max().unwrap());
    let (w, h) = (((x1 - x0 + 1) * lado as i64) as usize, ((y1 - y0 + 1) * lado as i64) as usize);
    let mut todo = vec![0u8; w * h * 4];
    let mut t = vec![0u8; (lado * lado * 4) as usize];
    for te in &ts {
        teselas::pintar_tesela(doc, 0, escala, lado, *te, &mut t, Some([255; 4]), None).unwrap();
        let (ox, oy) = (((te.x - x0) * lado as i64) as usize, ((te.y - y0) * lado as i64) as usize);
        for fila in 0..lado as usize {
            let d0 = ((oy + fila) * w + ox) * 4;
            todo[d0..d0 + lado as usize * 4].copy_from_slice(&t[fila * lado as usize * 4..(fila + 1) * lado as usize * 4]);
        }
    }
    (x0 * lado as i64, y0 * lado as i64, w, h, todo)
}

#[test]
fn las_teselas_cosidas_son_la_pagina_entera() {
    let doc = Documento::desde_bytes(cargada(), None).unwrap();
    assert!(doc.lista_de_dibujo(0).unwrap().ordenes.len() > 3000);
    for escala in [1.0, 2.37, 4.0] {
        // La página entera con las mismas letras que las teselas (las finas son otra calidad, no otra geometría).
        let (pw, ph) = ((400.0f64 * escala).round() as u32, (300.0f64 * escala).round() as u32);
        let mut pag = vec![0u8; (pw * ph * 4) as usize];
        dibujar_con(&doc, 0, [escala, 0.0, 0.0, escala, 0.0, 0.0], pw, ph, &mut pag, Some([255; 4]), None, false).unwrap();
        let (x0, y0, w, h, m) = mosaico(&doc, escala, 128, [0.0, 0.0, 400.0, 300.0]);
        assert_eq!((x0, y0), (0, 0));
        let (mut distintos, mut suma, mut cuenta) = (0u64, 0u64, 0u64);
        for y in 0..(ph as usize).min(h) {
            for x in 0..(pw as usize).min(w) {
                for c in 0..3 {
                    let a = pag[(y * pw as usize + x) * 4 + c] as i32;
                    let b = m[(y * w + x) * 4 + c] as i32;
                    if (a - b).abs() > 30 {
                        distintos += 1;
                    }
                    suma += (a - b).unsigned_abs() as u64;
                    cuenta += 1;
                }
            }
        }
        let media = suma as f64 / cuenta as f64;
        // Lo mismo salvo algún píxel suelto de una raya fina de un píxel (su antialias redondea distinto según dónde
        // empieza la tesela): ni costuras ni nada movido.
        assert!(media < 0.05 && (distintos as f64) < cuenta as f64 * 1e-4, "a {escala}: media {media}, {distintos} distintos de {cuenta}");
    }
}

#[test]
fn el_lote_en_paralelo_es_lo_mismo_que_una_a_una() {
    let doc = Documento::desde_bytes(cargada(), None).unwrap();
    let escala = 3.1;
    let ts = teselas::cubren([0.0, 0.0, 400.0, 300.0], 400.0, 300.0, escala, 256);
    let n = 256 * 256 * 4;
    let mut lote = vec![0u8; ts.len() * n];
    let inf = teselas::pintar_lote_con_hilos(&doc, 0, escala, 256, &ts, &mut lote, Some([255; 4]), None, 3).unwrap();
    assert_eq!(inf.len(), ts.len());
    let mut una = vec![0u8; n];
    for (k, t) in ts.iter().enumerate() {
        teselas::pintar_tesela(&doc, 0, escala, 256, *t, &mut una, Some([255; 4]), None).unwrap();
        assert!(una == lote[k * n..(k + 1) * n], "tesela {t:?}");
    }
    // Un destino corto es un error, no un pánico.
    assert!(teselas::pintar_lote(&doc, 0, escala, 256, &ts, &mut vec![0u8; n], None, None).is_err());
    assert!(teselas::pintar_tesela(&doc, 0, f64::NAN, 256, Tesela { x: 0, y: 0 }, &mut una, None, None).is_err());
}

#[test]
fn cancelar_un_lote_lo_para() {
    let doc = Documento::desde_bytes(cargada(), None).unwrap();
    let ts = teselas::cubren([0.0, 0.0, 400.0, 300.0], 400.0, 300.0, 6.0, 256);
    let mut lote = vec![0u8; ts.len() * 256 * 256 * 4];
    let c = std::sync::atomic::AtomicBool::new(true);
    let inf = teselas::pintar_lote(&doc, 0, 6.0, 256, &ts, &mut lote, None, Some(&c)).unwrap();
    assert!(inf.iter().all(|i| i.cancelado));
}

/// El centroide de la tinta (sobre blanco) de `v` (`w` de ancho) dentro de `[x0, y0, x1, y1)` (píxeles), en píxeles.
fn centroide(v: &[u8], w: usize, r: [usize; 4]) -> (f64, f64) {
    let (mut sx, mut sy, mut s) = (0.0, 0.0, 0.0);
    for y in r[1]..r[3] {
        for x in r[0]..r[2] {
            let o = (y * w + x) * 4;
            let tinta = 765.0 - (v[o] as f64 + v[o + 1] as f64 + v[o + 2] as f64);
            sx += tinta * (x as f64 + 0.5);
            sy += tinta * (y as f64 + 0.5);
            s += tinta;
        }
    }
    assert!(s > 0.0, "sin tinta");
    (sx / s, sy / s)
}

/// **El texto no se mueve entre la hoja base y las teselas** (el punto 1 del pedido): seis palabras en posiciones con
/// fracciones raras; la hoja base a 1,37 px por punto (un teléfono a 1×) y las teselas de cada nivel de la pirámide
/// (√2, 2, 2√2, 4…). La distancia entre centroides de cada palabra, en píxeles de pantalla a ese aumento, < 0,5. Y entre
/// niveles seguidos (lo que se ve al pasar de uno a otro), también. Antes del supermuestreo de los glifos: hasta 1,9 px a ×8.
#[test]
fn el_texto_no_se_mueve_entre_la_hoja_y_las_teselas() {
    let palabras: Vec<(f64, f64, &str)> = vec![(17.31, 170.77, "Hamburgo"), (120.48, 170.77, "kilo"), (33.93, 121.06, "PinDesk"), (151.11, 88.52, "cota"), (61.7, 40.33, "zapata"), (201.06, 23.9, "123,45")];
    let mut c = String::from("0 g\n");
    for (x, y, p) in &palabras {
        c.push_str(&linea(*x, *y, 11.0, p.as_bytes()));
    }
    let doc = Documento::desde_bytes(pdf(&c, 300.0, 200.0, |_| vec![]), None).unwrap();
    let s0 = 1.37;
    let (bw, _bh, base, _) = dibujar_pagina(&doc, 0, s0).unwrap();
    // La caja de cada palabra en la vista (puntos desde arriba): de su base hacia arriba 11 pt, con margen.
    let cajas: Vec<[f64; 4]> = palabras.iter().map(|(x, y, p)| [x - 3.0, 200.0 - y - 12.0, x + p.len() as f64 * 7.0 + 3.0, 200.0 - y + 4.0]).collect();
    let centro_en = |escala: f64, (ox, oy, w, v): (i64, i64, usize, &[u8]), caja: [f64; 4]| -> (f64, f64) {
        let r = [
            ((caja[0] * escala).floor() as i64 - ox).max(0) as usize,
            ((caja[1] * escala).floor() as i64 - oy).max(0) as usize,
            ((caja[2] * escala).ceil() as i64 - ox) as usize,
            ((caja[3] * escala).ceil() as i64 - oy) as usize,
        ];
        let (cx, cy) = centroide(v, w, r);
        ((cx + ox as f64) / escala, (cy + oy as f64) / escala)
    };
    let mut peor = 0.0f64;
    let mut peor_entre = 0.0f64;
    let mut antes: Option<Vec<(f64, f64)>> = None;
    for nivel in 1..=6 {
        let s1 = s0 * teselas::factor(nivel);
        let mut ahora = Vec::new();
        for caja in &cajas {
            let b = centro_en(s0, (0, 0, bw as usize, &base), *caja);
            let (ox, oy, w, _h, m) = mosaico(&doc, s1, 256, *caja);
            let t = centro_en(s1, (ox, oy, w, &m), *caja);
            // En píxeles de la pantalla a este aumento (la base se ve estirada a s1).
            let dist = ((b.0 - t.0).powi(2) + (b.1 - t.1).powi(2)).sqrt() * s1;
            peor = peor.max(dist);
            ahora.push(t);
        }
        if let Some(a) = &antes {
            for (p, q) in a.iter().zip(&ahora) {
                peor_entre = peor_entre.max(((p.0 - q.0).powi(2) + (p.1 - q.1).powi(2)).sqrt() * s1);
            }
        }
        antes = Some(ahora);
        eprintln!("nivel {nivel} (×{:.2}): peor desplazamiento hoja→tesela {peor:.3} px, entre niveles {peor_entre:.3} px", teselas::factor(nivel));
    }
    assert!(peor < 0.5, "la hoja base y las teselas no coinciden: {peor:.3} px de pantalla");
    assert!(peor_entre < 0.5, "entre niveles seguidos: {peor_entre:.3} px de pantalla");
}

#[test]
fn las_coordenadas_de_la_rejilla_son_exactas() {
    // La tesela (x, y) es justo `dibujar` con la traslación entera: lo mismo que pintarla a mano.
    let doc = Documento::desde_bytes(cargada(), None).unwrap();
    let mut a = vec![0u8; 64 * 64 * 4];
    let mut b = vec![0u8; 64 * 64 * 4];
    teselas::pintar_tesela(&doc, 0, 2.5, 64, Tesela { x: 3, y: 2 }, &mut a, Some([255; 4]), None).unwrap();
    dibujar_con(&doc, 0, [2.5, 0.0, 0.0, 2.5, -192.0, -128.0], 64, 64, &mut b, Some([255; 4]), None, false).unwrap();
    assert!(a == b);
    assert_eq!(teselas::caja(2.5, 64, Tesela { x: 3, y: 2 }), [76.8, 51.2, 102.4, 76.8]);
}

#[cfg(feature = "c")]
#[test]
fn la_interfaz_c() {
    use pixpinpdf::capi::*;
    let dir = std::env::temp_dir().join(format!("pixpinpdf-capi-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let ruta = dir.join("c.pdf");
    std::fs::write(&ruta, cargada()).unwrap();
    let r = std::ffi::CString::new(ruta.to_str().unwrap()).unwrap();
    unsafe {
        let d = pxpdf_abrir(r.as_ptr(), std::ptr::null());
        assert!(!d.is_null());
        assert_eq!(pxpdf_paginas(d), 1);
        let (mut w, mut h) = (0.0, 0.0);
        assert_eq!(pxpdf_tamano(d, 0, &mut w, &mut h), 0);
        assert_eq!((w, h), (400.0, 300.0));
        assert_eq!(pxpdf_tamano(d, 7, &mut w, &mut h), -1);
        let mut t = vec![0u8; 128 * 128 * 4];
        assert!(pxpdf_tesela(d, 0, 2.0, 128, 1, 1, t.as_mut_ptr(), 0xFFFF_FFFF, 0) >= 0);
        let mut lote = vec![0u8; 2 * 128 * 128 * 4];
        let (xs, ys) = ([1i64, 0], [1i64, 0]);
        assert!(pxpdf_teselas(d, 0, 2.0, 128, 2, xs.as_ptr(), ys.as_ptr(), lote.as_mut_ptr(), 0xFFFF_FFFF, 0, 2) >= 0);
        assert!(t[..] == lote[..128 * 128 * 4]);
        assert_eq!(pxpdf_nivel_para(4.0, 1.0, 20), 4);
        assert!(pxpdf_memoria(d) > 0);
        // Mal llamada: -1 y el porqué.
        assert_eq!(pxpdf_tesela(d, 0, 2.0, 0, 0, 0, t.as_mut_ptr(), 0, 0), -1);
        let mut buf = [0i8; 128];
        assert!(pxpdf_ultimo_error(buf.as_mut_ptr(), buf.len()) > 0);
        pxpdf_cerrar(d);
        assert!(pxpdf_abrir(std::ffi::CString::new("/no/existe.pdf").unwrap().as_ptr(), std::ptr::null()).is_null());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

