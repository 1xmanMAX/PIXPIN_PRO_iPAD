//! **El dibujo de las páginas**: colores y posiciones de lo que se pinta, recortes, texto, imágenes, transparencia,
//! giro, cifrado, cancelación, nitidez al ampliar, y un fuzzing corto propio (mutaciones de PDFs con dibujo) en el que
//! nada puede entrar en pánico ni tardar de más.

mod comun;
use comun::*;
use pixpinpdf::dibujo::{dibujar, dibujar_pagina};
use pixpinpdf::Documento;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::AtomicBool;
use std::time::{Duration, Instant};

/// Un documento de una página de 200×200 con el contenido y los recursos dados.
fn uno(contenido: &str, recursos: Vec<(&str, V)>, extra: impl FnOnce(&mut Escritor) -> Vec<(&'static str, V)>, op: &Opciones) -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let mas = extra(&mut w);
    let cont = w.flujo(vec![], contenido.as_bytes());
    let raiz = w.reservar();
    let mut pd = vec![("Type", nm("Page")), ("Parent", r(raiz)), ("Contents", r(cont)), ("MediaBox", rect(0.0, 0.0, 200.0, 200.0))];
    if !mas.iter().any(|(k, _)| *k == "Resources") {
        pd.push(("Resources", d(recursos)));
    }
    pd.extend(mas);
    let p = w.obj(d(pd));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(p)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    w.escribir(op)
}

fn px(v: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let o = ((y * w + x) * 4) as usize;
    [v[o], v[o + 1], v[o + 2], v[o + 3]]
}

fn cerca(a: [u8; 4], b: [u8; 3], tol: i32) -> bool {
    (0..3).all(|i| (a[i] as i32 - b[i] as i32).abs() <= tol)
}

fn pintar(pdf: Vec<u8>, escala: f64) -> (u32, u32, Vec<u8>, pixpinpdf::dibujo::Informe) {
    let doc = Documento::desde_bytes(pdf, None).expect("abre");
    dibujar_pagina(&doc, 0, escala).expect("pinta")
}

#[test]
fn relleno_trazo_y_recorte() {
    // Rojo abajo a la izquierda (en la vista: abajo), azul recortado a un círculo, línea verde de grosor 0.
    let c = "1 0 0 rg 0 0 100 100 re f q 150 150 m 150 172 172 190 190 190 c 190 150 l h W n 0 0 1 rg 100 100 100 100 re f Q 0 1 0 RG 0 w 0 199.5 m 200 199.5 l S";
    let (w, h, v, _) = pintar(uno(c, vec![], |_| vec![], &Opciones::default()), 1.0);
    assert_eq!((w, h), (200, 200));
    assert!(cerca(px(&v, w, 50, 150), [255, 0, 0], 2), "rojo abajo");
    assert!(cerca(px(&v, w, 150, 50), [255, 255, 255], 2), "lo de fuera del recorte no se pinta");
    assert!(cerca(px(&v, w, 185, 20), [0, 0, 255], 2), "dentro del recorte, azul");
    // La línea de grosor 0 en y=199,5 (fila 0 de la vista), un píxel lleno.
    assert!(cerca(px(&v, w, 100, 0), [0, 255, 0], 2), "línea fina: {:?}", px(&v, w, 100, 0));
}

#[test]
fn par_impar_y_no_cero() {
    // Dos cuadrados uno dentro de otro, en el mismo sentido: con f* el de dentro queda hueco, con f no.
    let c = "0 g 10 10 80 80 re 30 30 40 40 re f* 110 10 80 80 re 130 30 40 40 re f";
    let (w, _, v, _) = pintar(uno(c, vec![], |_| vec![], &Opciones::default()), 1.0);
    assert!(cerca(px(&v, w, 50, 150), [255, 255, 255], 2));
    assert!(cerca(px(&v, w, 150, 150), [0, 0, 0], 2));
    assert!(cerca(px(&v, w, 15, 150), [0, 0, 0], 2));
}

#[test]
fn texto_con_fuente_estandar_y_colores() {
    let c = "BT /F1 40 Tf 0 0 1 rg 10 80 Td (HHHH) Tj ET 0.8 0.1 0.9 0 k 0 0 20 20 re f";
    let (w, _, v, inf) = pintar(uno(c, vec![("Font", d(vec![("F1", d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica"))]))]))], |_| vec![], &Opciones::default()), 1.0);
    // Hay tinta azul donde va la H (el palo izquierdo, a la altura de la línea base + 10).
    let mut azules = 0;
    for y in 85..115 {
        for x in 10..120 {
            if cerca(px(&v, w, x, y), [0, 0, 255], 40) {
                azules += 1;
            }
        }
    }
    assert!(azules > 300, "glifos pintados: {azules}");
    assert_eq!(inf.avisos & pixpinpdf::dibujo::lista::aviso::FUENTE, 0, "Helvetica tiene sustituta");
    // CMYK sin el negro: un verde.
    let p = px(&v, w, 10, 190);
    assert!(p[1] > p[0] && p[1] > p[2], "{p:?}");
}

#[test]
fn imagen_mascara_y_transparencia() {
    let datos: Vec<u8> = (0..4 * 4).flat_map(|i| if i % 2 == 0 { [255u8, 0, 0] } else { [0, 255, 0] }).collect();
    let estencil = [0x0Fu8, 0x0F, 0xF0, 0xF0];
    let c = "q 100 0 0 100 0 100 cm /Im Do Q 0 0 1 rg q 100 0 0 100 100 100 cm /St Do Q /A gs 1 0 0 rg 0 0 200 100 re f";
    let pdf = uno(
        c,
        vec![],
        |w| {
            let im = w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(4)), ("Height", n(4)), ("ColorSpace", nm("DeviceRGB")), ("BitsPerComponent", n(8))], &datos);
            let st = w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(8)), ("Height", n(4)), ("ImageMask", V::B(true))], &estencil);
            vec![("Resources", d(vec![("XObject", d(vec![("Im", r(im)), ("St", r(st))])), ("ExtGState", d(vec![("A", d(vec![("ca", V::F(0.5))]))]))]))]
        },
        &Opciones::default(),
    );
    let (w, _, v, _) = pintar(pdf, 1.0);
    // La imagen: primer píxel (arriba a la izquierda) rojo, el segundo verde; cada uno de 25 puntos.
    assert!(cerca(px(&v, w, 12, 12), [255, 0, 0], 2), "{:?}", px(&v, w, 12, 12));
    assert!(cerca(px(&v, w, 37, 12), [0, 255, 0], 2));
    // El esténcil: la fila de arriba pinta la mitad izquierda (0 pinta) de azul.
    assert!(cerca(px(&v, w, 110, 10), [0, 0, 255], 2));
    assert!(cerca(px(&v, w, 190, 10), [255, 255, 255], 2));
    // Rojo al 50 % sobre blanco.
    assert!(cerca(px(&v, w, 100, 150), [255, 128, 128], 3), "{:?}", px(&v, w, 100, 150));
}

#[test]
fn pagina_girada_y_recortada() {
    let c = "1 0 0 rg 0 0 50 50 re f";
    let pdf = uno(c, vec![], |_| vec![("Rotate", n(90)), ("CropBox", rect(0.0, 0.0, 200.0, 100.0))], &Opciones::default());
    let (w, h, v, _) = pintar(pdf, 1.0);
    assert_eq!((w, h), (100, 200));
    // Girada 90° a la derecha: la esquina de abajo a la izquierda pasa arriba a la izquierda.
    assert!(cerca(px(&v, w, 10, 10), [255, 0, 0], 2), "{:?}", px(&v, w, 10, 10));
    assert!(cerca(px(&v, w, 90, 190), [255, 255, 255], 2));
}

#[test]
fn cifrado_con_y_sin_clave() {
    let c = "0 0 1 rg 0 0 200 200 re f";
    let pdf = uno(c, vec![], |_| vec![], &Opciones { comprimir: true, cifrado: Some((Cifra::Aes256, "secreto".into(), "dueno".into())), ..Default::default() });
    let sin = Documento::desde_bytes(pdf.clone(), None).unwrap();
    assert!(dibujar_pagina(&sin, 0, 1.0).is_err(), "sin la contraseña no se pinta");
    let con = Documento::desde_bytes(pdf, Some(b"secreto")).unwrap();
    let (w, _, v, _) = dibujar_pagina(&con, 0, 1.0).unwrap();
    assert!(cerca(px(&v, w, 100, 100), [0, 0, 255], 2));
}

#[test]
fn nitida_al_ampliar_y_por_teselas() {
    // Una tesela de 256×256 de la esquina de arriba a la izquierda a 16 aumentos: el borde de un cuadrado de 1 punto
    // cae en su sitio exacto (16 píxeles) y sin borrón.
    let c = "0 g 0 199 1 1 re f";
    let doc = Documento::desde_bytes(uno(c, vec![], |_| vec![], &Opciones::default()), None).unwrap();
    let mut v = vec![0u8; 256 * 256 * 4];
    dibujar(&doc, 0, [16.0, 0.0, 0.0, 16.0, 0.0, 0.0], 256, 256, &mut v, Some([255, 255, 255, 255]), None).unwrap();
    assert!(cerca(px(&v, 256, 15, 15), [0, 0, 0], 1));
    assert!(cerca(px(&v, 256, 16, 15), [255, 255, 255], 1));
    assert!(cerca(px(&v, 256, 15, 16), [255, 255, 255], 1));
    // Y desplazada: la tesela de al lado no tiene nada.
    dibujar(&doc, 0, [16.0, 0.0, 0.0, 16.0, -256.0, 0.0], 256, 256, &mut v, Some([255, 255, 255, 255]), None).unwrap();
    assert!(v.chunks(4).all(|p| p[0] == 255));
}

#[test]
fn cancelar_y_plano_pesado() {
    // Muchas líneas: se interpreta una vez y luego cada tesela salta lo que no le toca.
    let mut c = String::from("0.2 w ");
    let mut az = Azar(42);
    for _ in 0..60_000 {
        let (x, y) = (az.hasta(200) as f64, az.hasta(200) as f64);
        c += &format!("{x} {y} m {} {} l S ", x + 3.0, y + 2.0);
    }
    let doc = Documento::desde_bytes(uno(&c, vec![], |_| vec![], &Opciones { comprimir: true, ..Default::default() }), None).unwrap();
    let t = Instant::now();
    let l = doc.lista_de_dibujo(0).unwrap();
    assert_eq!(l.ordenes.len(), 60_000);
    let t_lista = t.elapsed();
    let t = Instant::now();
    let mut v = vec![0u8; 256 * 256 * 4];
    dibujar(&doc, 0, [8.0, 0.0, 0.0, 8.0, 0.0, 0.0], 256, 256, &mut v, Some([255, 255, 255, 255]), None).unwrap();
    let t_tesela = t.elapsed();
    eprintln!("60.000 líneas: lista {t_lista:?}, una tesela a 8× {t_tesela:?}");
    let cancelada = AtomicBool::new(true);
    let i = dibujar(&doc, 0, [8.0, 0.0, 0.0, 8.0, 0.0, 0.0], 256, 256, &mut v, None, Some(&cancelada)).unwrap();
    assert!(i.cancelado);
    assert!(i.pintadas < 1000, "parar enseguida: {}", i.pintadas);
    // Con un tope duro de memoria de lista (1 MB), se queda con lo que cabe y avisa: no se cuelga ni revienta.
    let doc2 = Documento::desde_bytes(uno(&c, vec![], |_| vec![], &Opciones { comprimir: true, ..Default::default() }), None).unwrap();
    doc2.dibujo_topes_de_pagina(30_000, 1 << 20);
    let l2 = doc2.lista_de_dibujo(0).unwrap();
    assert!(l2.ordenes.len() < 60_000 && l2.avisos & pixpinpdf::dibujo::lista::aviso::LIMITE != 0, "{}", l2.ordenes.len());
}

#[test]
fn type1_incrustada_y_type3() {
    let t3 = "BT /T 50 Tf 1 0 0 rg 20 50 Td (A) Tj ET";
    let pdf = uno(
        t3,
        vec![],
        |w| {
            let g = w.flujo(vec![], b"1000 0 0 0 1000 1000 d1 0 0 1000 1000 re f");
            let f = w.obj(d(vec![
                ("Type", nm("Font")),
                ("Subtype", nm("Type3")),
                ("FontBBox", rect(0.0, 0.0, 1000.0, 1000.0)),
                ("FontMatrix", a(vec![V::F(0.001), n(0), n(0), V::F(0.001), n(0), n(0)])),
                ("CharProcs", d(vec![("cuadro", r(g))])),
                ("Encoding", d(vec![("Differences", a(vec![n(65), nm("cuadro")]))])),
                ("FirstChar", n(65)),
                ("LastChar", n(65)),
                ("Widths", a(vec![n(1000)])),
            ]));
            vec![("Resources", d(vec![("Font", d(vec![("T", r(f))]))]))]
        },
        &Opciones::default(),
    );
    let (w, _, v, _) = pintar(pdf, 1.0);
    // El glifo es un cuadrado de 50 puntos en (20, 50): con d1, del color de relleno (rojo).
    assert!(cerca(px(&v, w, 45, 125), [255, 0, 0], 2), "{:?}", px(&v, w, 45, 125));
    assert!(cerca(px(&v, w, 80, 125), [255, 255, 255], 2));
}

fn semillas() -> Vec<Vec<u8>> {
    let c = "q 1 0 0 rg 10 10 80 80 re f 0 0 1 RG 3 w [4 2] 0 d 0 0 m 200 200 l S Q \
             q 50 50 m 100 150 l 150 50 l h W* n 0 1 0 rg 0 0 200 200 re f Q \
             BT /F1 18 Tf 2 Tr 20 170 Td (Hola) Tj 7 Tr (x) Tj ET 0.5 g 0 0 50 50 re f \
             /A gs /Sh sh q 40 0 0 40 120 120 cm /Im Do Q BI /W 2 /H 2 /CS /G /BPC 8 ID \x00\x7f\x7f\x00 EI";
    let datos: Vec<u8> = (0..16 * 3).map(|i| (i * 7) as u8).collect();
    let construir = |w: &mut Escritor| -> Vec<(&'static str, V)> {
        let im = w.flujo(vec![("Type", nm("XObject")), ("Subtype", nm("Image")), ("Width", n(4)), ("Height", n(4)), ("ColorSpace", nm("DeviceRGB")), ("BitsPerComponent", n(8))], &datos);
        let f = d(vec![("FunctionType", n(2)), ("Domain", a(vec![n(0), n(1)])), ("C0", a(vec![n(1), n(0), n(0)])), ("C1", a(vec![n(0), n(0), n(1)])), ("N", n(1))]);
        let sh = d(vec![("ShadingType", n(3)), ("ColorSpace", nm("DeviceRGB")), ("Coords", a(vec![n(100), n(100), n(0), n(100), n(100), n(80)])), ("Function", f), ("Extend", a(vec![V::B(true), V::B(false)]))]);
        let fuente = d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Times-Bold"))]);
        vec![(
            "Resources",
            d(vec![
                ("XObject", d(vec![("Im", r(im))])),
                ("Shading", d(vec![("Sh", sh)])),
                ("Font", d(vec![("F1", fuente)])),
                ("ExtGState", d(vec![("A", d(vec![("ca", V::F(0.5)), ("BM", nm("Multiply"))]))])),
            ]),
        )]
    };
    vec![uno(c, vec![], construir, &Opciones::default()), uno(c, vec![], construir, &Opciones { comprimir: true, ..Default::default() })]
}

fn mutar(b: &[u8], az: &mut Azar) -> Vec<u8> {
    let mut v = b.to_vec();
    for _ in 0..1 + az.hasta(6) {
        if v.is_empty() {
            break;
        }
        let p = az.hasta(v.len());
        match az.hasta(6) {
            0 => v[p] = az.sig() as u8,
            1 => v.truncate(p.max(v.len() / 2)),
            2 => {
                let cosas: [&[u8]; 10] = [b"q ", b"Q ", b" re W n ", b" 1e30 ", b" -0 ", b" cm ", b"/Sh sh ", b" 99999 w ", b"[0 0] 0 d ", b" BT /F1 1e9 Tf (x) Tj ET "];
                let c = cosas[az.hasta(cosas.len())];
                v.splice(p..p, c.iter().copied());
            }
            3 => v.splice(p..p, b"99999999999".iter().copied()).for_each(drop),
            4 => {
                let q = az.hasta(v.len());
                let (a0, b0) = (p.min(q), p.max(q).min(p.min(q) + 64));
                let trozo = v[a0..b0].to_vec();
                v.splice(p..p, trozo);
            }
            _ => v[p] = b"0123456789.- "[az.hasta(13)],
        }
    }
    v
}

#[test]
fn mutaciones_sin_panico_al_dibujar() {
    let vueltas: usize = std::env::var("LECTOR_PDF_FUZZ").ok().and_then(|v| v.parse().ok()).unwrap_or(1500);
    let mut semillas = semillas();
    // Con `LECTOR_PDF_CORPUS=<carpeta>` también se estropean esos PDFs (p. ej. los de herramientas/generar-corpus.py,
    // con fuentes incrustadas, imágenes y sombreados de todas las clases).
    if let Ok(dir) = std::env::var("LECTOR_PDF_CORPUS") {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            if e.path().extension().map(|x| x == "pdf").unwrap_or(false) && e.metadata().map(|m| m.len() < 2_000_000).unwrap_or(false) {
                semillas.push(std::fs::read(e.path()).unwrap());
            }
        }
    }
    let mut az = Azar(0x9E3779B97F4A7C15);
    let mut panicos = 0;
    let mut lenta = Duration::ZERO;
    let t0 = Instant::now();
    for k in 0..vueltas {
        let m = mutar(&semillas[k % semillas.len()], &mut az);
        let t = Instant::now();
        let r = catch_unwind(AssertUnwindSafe(|| {
            let Ok(doc) = Documento::desde_bytes(m.clone(), None) else { return };
            for i in 0..doc.num_paginas().min(3) {
                let _ = dibujar_pagina(&doc, i, 0.5);
                let mut v = vec![0u8; 64 * 64 * 4];
                let _ = dibujar(&doc, i, [7.0, 0.0, 0.0, 7.0, 300.0, 300.0], 64, 64, &mut v, None, None);
            }
        }));
        if r.is_err() {
            panicos += 1;
            let ruta = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("fallo-dibujo-{panicos}.pdf"));
            let _ = std::fs::write(&ruta, &m);
            eprintln!("pánico: {}", ruta.display());
        }
        lenta = lenta.max(t.elapsed());
    }
    eprintln!("{vueltas} mutaciones dibujadas en {:?}; la más lenta {:?}; pánicos {panicos}", t0.elapsed(), lenta);
    assert_eq!(panicos, 0);
    assert!(lenta < Duration::from_secs(5), "{lenta:?}");
}

/// Grupos de transparencia no aislados, aislados y de borrado (11.4.7, 11.6.6).
#[test]
fn grupos_aislados_no_aislados_y_de_borrado() {
    // Fondo gris; encima un formulario-grupo con opacidad 0,5 (gs /M) que dentro pinta un rojo en Multiply.
    let pagina = |grupo: Vec<(&'static str, V)>, dentro: &'static str| {
        uno(
            "0.5 g 0 0 200 200 re f /M gs /G Do",
            vec![],
            move |w: &mut Escritor| {
                let g = w.flujo(
                    vec![("Type", nm("XObject")), ("Subtype", nm("Form")), ("BBox", rect(0.0, 0.0, 200.0, 200.0)), ("Group", d(grupo)), ("Resources", d(vec![("ExtGState", d(vec![("X", d(vec![("BM", nm("Multiply"))])), ("H", d(vec![("ca", V::F(0.5))]))]))]))],
                    dentro.as_bytes(),
                );
                vec![("Resources", d(vec![("XObject", d(vec![("G", r(g))])), ("ExtGState", d(vec![("M", d(vec![("ca", V::F(0.5)), ("CA", V::F(0.5))]))]))]))]
            },
            &Opciones::default(),
        )
    };
    let color = |b: Vec<u8>, x: u32, y: u32| {
        let doc = Documento::desde_bytes(b, None).unwrap();
        let (w, _, v, _) = dibujar_pagina(&doc, 0, 1.0).unwrap();
        px(&v, w, x, y)
    };
    let mul = "/X gs 1 0 0 rg 50 50 100 100 re f";
    // No aislado (lo por defecto): el rojo multiplica al gris de debajo (128, 0, 0) y luego el grupo a la mitad.
    let no = color(pagina(vec![("S", nm("Transparency"))], mul), 100, 100);
    assert!(cerca(no, [128, 64, 64], 3), "no aislado: {no:?}");
    // Aislado: dentro no hay nada que multiplicar (rojo puro) y a la mitad sobre el gris.
    let si = color(pagina(vec![("S", nm("Transparency")), ("I", V::B(true))], mul), 100, 100);
    assert!(cerca(si, [191, 64, 64], 3), "aislado: {si:?}");
    // De borrado: dos cuadros al 50 %; donde se pisan solo cuenta el segundo (azul).
    let dos = "/H gs 1 0 0 rg 20 20 100 100 re f 0 0 1 rg 80 80 100 100 re f";
    let borrado = |k: bool| {
        let b = uno(
            "/G Do",
            vec![],
            move |w: &mut Escritor| {
                let g = w.flujo(
                    vec![
                        ("Type", nm("XObject")),
                        ("Subtype", nm("Form")),
                        ("BBox", rect(0.0, 0.0, 200.0, 200.0)),
                        ("Group", d(vec![("S", nm("Transparency")), ("I", V::B(true)), ("K", V::B(k))])),
                        ("Resources", d(vec![("ExtGState", d(vec![("H", d(vec![("ca", V::F(0.5))]))]))])),
                    ],
                    dos.as_bytes(),
                );
                vec![("Resources", d(vec![("XObject", d(vec![("G", r(g))]))]))]
            },
            &Opciones::default(),
        );
        color(b, 100, 100)
    };
    assert!(cerca(borrado(true), [128, 128, 255], 3), "borrado: {:?}", borrado(true));
    // Sin borrado, el azul al 50 % encima del rojo al 50 %.
    assert!(cerca(borrado(false), [128, 64, 191], 3), "normal: {:?}", borrado(false));
}

/// Anotaciones sin `/AP` y campos de formulario sin apariencia: se dibujan como lo haría un visor.
#[test]
fn anotaciones_y_campos_sin_apariencia() {
    let b = uno(
        "",
        vec![],
        |w: &mut Escritor| {
            let cuadro = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Square")), ("Rect", rect(10.0, 10.0, 60.0, 60.0)), ("C", a(vec![n(1), n(0), n(0)])), ("IC", a(vec![n(0), n(0), n(1)])), ("BS", d(vec![("W", n(4))]))]));
            let resalte = w.obj(d(vec![
                ("Type", nm("Annot")),
                ("Subtype", nm("Highlight")),
                ("Rect", rect(100.0, 150.0, 180.0, 170.0)),
                ("C", a(vec![n(1), n(1), n(0)])),
                ("QuadPoints", a(vec![n(100), n(170), n(180), n(170), n(100), n(150), n(180), n(150)])),
            ]));
            let campo = w.obj(d(vec![
                ("Type", nm("Annot")),
                ("Subtype", nm("Widget")),
                ("FT", nm("Tx")),
                ("T", s("nombre")),
                ("V", s("HOLA")),
                ("DA", s("/Helv 14 Tf 0 0 1 rg")),
                ("Rect", rect(100.0, 80.0, 190.0, 110.0)),
            ]));
            let casilla = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Widget")), ("FT", nm("Btn")), ("T", s("ok")), ("V", nm("Yes")), ("AS", nm("Yes")), ("DA", s("0 g")), ("Rect", rect(20.0, 120.0, 50.0, 150.0))]));
            vec![("Annots", a(vec![r(cuadro), r(resalte), r(campo), r(casilla)]))]
        },
        &Opciones::default(),
    );
    let doc = Documento::desde_bytes(b, None).unwrap();
    let (w, _, v, _) = dibujar_pagina(&doc, 0, 1.0).unwrap();
    // Cuadro: borde rojo de 4 y dentro azul (y arriba-abajo: la página mide 200; (35, 35) en PDF es (35, 165) en la vista).
    assert!(cerca(px(&v, w, 35, 165), [0, 0, 255], 3), "{:?}", px(&v, w, 35, 165));
    assert!(cerca(px(&v, w, 11, 165), [255, 0, 0], 3), "{:?}", px(&v, w, 11, 165));
    // Resalte amarillo (multiplicado sobre blanco: amarillo).
    assert!(cerca(px(&v, w, 140, 40), [255, 255, 0], 3), "{:?}", px(&v, w, 140, 40));
    // El valor del campo: hay tinta azul dentro de su caja.
    let mut azul = 0;
    for y in 90..120u32 {
        for x in 100..190u32 {
            let p = px(&v, w, x, y);
            if p[2] > 150 && p[0] < 100 && p[1] < 100 {
                azul += 1;
            }
        }
    }
    assert!(azul > 20, "sin texto del campo ({azul})");
    // La casilla marcada: tinta negra dentro.
    let mut negro = 0;
    for y in 50..80u32 {
        for x in 20..50u32 {
            if px(&v, w, x, y)[0] < 80 {
                negro += 1;
            }
        }
    }
    assert!(negro > 10, "casilla sin marca ({negro})");
}
