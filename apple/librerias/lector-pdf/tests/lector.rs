//! Pruebas del lector con PDFs inventados por el escritor de `comun`.

mod comun;
use comun::*;
use pixpinpdf::Documento;

fn abrir(b: Vec<u8>) -> Documento {
    Documento::desde_bytes(b, None).expect("abre")
}

#[test]
fn una_pagina_con_texto() {
    let b = sencillo(&[linea(72.0, 700.0, 12.0, b"Hola mundo")], &Opciones::default());
    let doc = abrir(b);
    assert_eq!(doc.num_paginas(), 1);
    assert_eq!(doc.pagina(0).unwrap().tamano(), (612.0, 792.0));
    let t = doc.texto_de_pagina(0).unwrap();
    assert_eq!(t.lineas.len(), 1);
    assert_eq!(t.lineas[0].texto, "Hola mundo");
    assert_eq!(t.lineas[0].palabras.len(), 2);
    let c = t.lineas[0].caja;
    // x desde 72, base a 792-700 = 92 desde arriba; la tinta sube 0.86 em.
    assert!((c[0] - 72.0).abs() < 0.5, "{c:?}");
    assert!((c[3] - (92.0 + 0.24 * 12.0)).abs() < 0.5, "{c:?}");
    assert!((c[1] - (92.0 - 0.86 * 12.0)).abs() < 0.5, "{c:?}");
    // Ancho por las métricas de Helvetica: «Hola mundo» = 4945/1000 em más o menos.
    let ancho = c[2] - c[0];
    assert!(ancho > 50.0 && ancho < 66.0, "{ancho}");
}

#[test]
fn xref_clasica_flujo_y_paquetes_dan_lo_mismo() {
    let pags: Vec<String> = (0..5).map(|i| linea(72.0, 700.0, 12.0, &lat1(&format!("Página número {i}")))).collect();
    for op in [
        Opciones::default(),
        Opciones { xref_flujo: true, ..Default::default() },
        Opciones { paquetes: true, comprimir: true, ..Default::default() },
    ] {
        let doc = abrir(sencillo(&pags, &op));
        assert_eq!(doc.num_paginas(), 5);
        assert!(!doc.reconstruido());
        let t = doc.texto_de_pagina(3).unwrap();
        assert!(t.lineas[0].texto.contains("número 3"), "{}", t.lineas[0].texto);
    }
}

#[test]
fn winansi_con_tildes() {
    // é = 0xE9 en WinAnsi; á = 0xE1; ñ = 0xF1; € = 0x80.
    let b = sencillo(&[linea(50.0, 700.0, 10.0, b"Dise\xf1o t\xe9cnico \x80 100 \x93cita\x94")], &Opciones::default());
    let t = abrir(b).texto_de_pagina(0).unwrap();
    assert_eq!(t.lineas[0].texto, "Diseño técnico € 100 “cita”");
}

/// Fuentes de todos los tipos en una página: Differences, MacRoman, Type0 con ToUnicode, Type3.
fn con_fuentes() -> Vec<u8> {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![
        ("Type", nm("Font")),
        ("Subtype", nm("Type1")),
        ("BaseFont", nm("ABCDEF+Garamond")),
        ("FirstChar", n(1)),
        ("LastChar", n(4)),
        ("Widths", a(vec![n(500), n(550), n(560), n(250)])),
        ("Encoding", d(vec![("Type", nm("Encoding")), ("Differences", a(vec![n(1), nm("aacute"), nm("ntilde"), nm("fi"), nm("space")]))])),
    ]));
    let f2 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("TrueType")), ("BaseFont", nm("Arial,Bold")), ("Encoding", nm("MacRomanEncoding"))]));
    let cmap = b"/CIDInit /ProcSet findresource begin 12 dict begin begincmap /CMapName /Prueba def 1 begincodespacerange <0000> <FFFF> endcodespacerange 4 beginbfchar <0001> <00D1> <0002> <0061> <0003> <65E5> <0004> <672C> endbfchar 1 beginbfrange <0010> <0012> <006E> endbfrange endcmap CMapName currentdict /CMap defineresource pop end end";
    let tu = w.flujo(vec![], cmap);
    let desc = w.obj(d(vec![
        ("Type", nm("Font")),
        ("Subtype", nm("CIDFontType2")),
        ("BaseFont", nm("NotoSans")),
        ("CIDSystemInfo", d(vec![("Registry", s("Adobe")), ("Ordering", s("Identity")), ("Supplement", n(0))])),
        ("DW", n(1000)),
        ("W", a(vec![n(1), a(vec![n(700), n(500)]), n(16), n(18), n(550)])),
    ]));
    let f3 = w.obj(d(vec![
        ("Type", nm("Font")),
        ("Subtype", nm("Type0")),
        ("BaseFont", nm("NotoSans")),
        ("Encoding", nm("Identity-H")),
        ("DescendantFonts", a(vec![r(desc)])),
        ("ToUnicode", r(tu)),
    ]));
    let glifo = w.flujo(vec![], b"50 0 d0");
    let f4 = w.obj(d(vec![
        ("Type", nm("Font")),
        ("Subtype", nm("Type3")),
        ("FontMatrix", a(vec![V::F(0.01), n(0), n(0), V::F(0.01), n(0), n(0)])),
        ("FontBBox", rect(0.0, 0.0, 100.0, 100.0)),
        ("FirstChar", n(65)),
        ("LastChar", n(66)),
        ("Widths", a(vec![n(60), n(60)])),
        ("Encoding", d(vec![("Differences", a(vec![n(65), nm("Z"), nm("uni00E9")]))])),
        ("CharProcs", d(vec![("Z", r(glifo)), ("uni00E9", r(glifo))])),
        ("Resources", d(vec![])),
    ]));
    let contenido = "BT /F1 12 Tf 50 700 Td (Dise\\002o \\001rbol \\003n) Tj ET\n\
                     BT /F2 12 Tf 50 650 Td (Caf\\216 cr\\217me) Tj ET\n\
                     BT /F3 12 Tf 50 600 Td <000100020010001100120002> Tj ET\n\
                     BT /F3 12 Tf 50 580 Td <00030004> Tj ET\n\
                     BT /F4 12 Tf 50 550 Td (AB) Tj ET\n";
    let cont = w.flujo(vec![], contenido.as_bytes());
    let paginas = w.reservar();
    let pg = w.obj(d(vec![
        ("Type", nm("Page")),
        ("Parent", r(paginas)),
        ("Contents", r(cont)),
        ("Resources", d(vec![("Font", d(vec![("F1", r(f1)), ("F2", r(f2)), ("F3", r(f3)), ("F4", r(f4))]))])),
    ]));
    w.poner(paginas, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pg)])), ("Count", n(1)), ("MediaBox", rect(0.0, 0.0, 595.0, 842.0))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(paginas))]));
    w.escribir(&Opciones { comprimir: true, ..Default::default() })
}

#[test]
fn codificaciones_simples_cid_y_type3() {
    let doc = abrir(con_fuentes());
    let t = doc.texto_de_pagina(0).unwrap();
    let textos: Vec<&str> = t.lineas.iter().map(|l| l.texto.as_str()).collect();
    assert_eq!(textos, ["Diseño árbol fin", "Café crème", "Ñanopa", "日本", "Zé"], "{textos:?}");
    // Negrita por el nombre (Arial,Bold).
    assert!(t.lineas[1].negrita);
    assert!(!t.lineas[0].negrita);
    // El ancho de «Ñ» en la fuente CID es 700/1000 em: la primera palabra empieza en 50.
    assert!((t.lineas[2].caja[0] - 50.0).abs() < 0.5);
}

#[test]
fn actualizacion_incremental() {
    let mut b = sencillo(&[linea(72.0, 700.0, 12.0, b"version uno")], &Opciones::default());
    let doc = abrir(b.clone());
    let prev_ofs = {
        let p = b.windows(9).rposition(|w| w == b"startxref").unwrap();
        String::from_utf8_lossy(&b[p + 10..]).split_whitespace().next().unwrap().parse::<usize>().unwrap()
    };
    // El contenido de la página es el objeto 4 (fuente 1, páginas 2, contenido 3, página 4...): se busca.
    let pagina = doc.pagina(0).unwrap().refe.unwrap();
    let cont_num = doc.pagina(0).unwrap().diccionario().get(b"Contents").unwrap().como_ref().unwrap().num;
    let _ = pagina;
    let nuevo = linea(72.0, 700.0, 12.0, b"version dos");
    let ofs = b.len();
    b.extend_from_slice(format!("{cont_num} 0 obj\n<</Length {}>>\nstream\n{nuevo}\nendstream\nendobj\n", nuevo.len()).as_bytes());
    let total = doc.xref().entradas.len() as u32;
    let raiz = doc.trailer().get(b"Root").unwrap().como_ref().unwrap().num;
    escribir_xref(&mut b, &[(cont_num, ofs)], &[], total, vec![("Size".into(), n(total as i64)), ("Root".into(), r(raiz))], false, Some(prev_ofs));
    let doc2 = abrir(b.clone());
    assert_eq!(doc2.xref().secciones, 2);
    assert_eq!(doc2.texto_de_pagina(0).unwrap().lineas[0].texto, "version dos");
    // Y una tercera revisión con flujo de referencias.
    let prev2 = {
        let p = b.windows(9).rposition(|w| w == b"startxref").unwrap();
        String::from_utf8_lossy(&b[p + 10..]).split_whitespace().next().unwrap().parse::<usize>().unwrap()
    };
    let tres = linea(72.0, 700.0, 12.0, b"version tres");
    let ofs3 = b.len();
    b.extend_from_slice(format!("{cont_num} 0 obj\n<</Length {}>>\nstream\n{tres}\nendstream\nendobj\n", tres.len()).as_bytes());
    escribir_xref(&mut b, &[(cont_num, ofs3)], &[], total + 1, vec![("Root".into(), r(raiz))], true, Some(prev2));
    let doc3 = abrir(b);
    assert_eq!(doc3.xref().secciones, 3);
    assert_eq!(doc3.texto_de_pagina(0).unwrap().lineas[0].texto, "version tres");
}

#[test]
fn cifrados_con_la_clave_vacia() {
    let pags = vec![linea(72.0, 700.0, 12.0, b"secreto de obra")];
    for m in [Cifra::Rc4_40, Cifra::Rc4_128, Cifra::Aes128, Cifra::Aes256] {
        let mut w = Escritor::nuevo();
        let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica"))]));
        let paginas = w.reservar();
        let c = w.flujo(vec![], pags[0].as_bytes());
        let pg = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(paginas)), ("Contents", r(c)), ("Resources", d(vec![("Font", d(vec![("F1", r(f1))]))]))]));
        w.poner(paginas, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pg)])), ("Count", n(1)), ("MediaBox", rect(0.0, 0.0, 612.0, 792.0))]));
        let info = w.obj(d(vec![("Title", s("Título cifrado"))]));
        w.info = Some(info);
        w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(paginas))]));
        let b = w.escribir(&Opciones { comprimir: true, cifrado: Some((m, String::new(), "dueño".into())), ..Default::default() });
        let doc = Documento::desde_bytes(b.clone(), None).unwrap();
        assert!(doc.cifrado, "{m:?}");
        assert!(!doc.necesita_clave, "{m:?}");
        assert_eq!(doc.texto_de_pagina(0).unwrap().lineas[0].texto, "secreto de obra", "{m:?}");
        assert_eq!(doc.metadatos()[0].1, "Título cifrado", "{m:?}");
        // Con la del propietario también.
        let doc = Documento::desde_bytes(b, Some("dueño".as_bytes())).unwrap();
        assert!(!doc.necesita_clave, "{m:?}");
        assert_eq!(doc.texto_de_pagina(0).unwrap().lineas[0].texto, "secreto de obra", "{m:?}");
    }
}

#[test]
fn cifrado_con_contrasena() {
    for m in [Cifra::Rc4_128, Cifra::Aes128, Cifra::Aes256] {
        let mut w = Escritor::nuevo();
        let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica"))]));
        let paginas = w.reservar();
        let c = w.flujo(vec![], linea(72.0, 700.0, 12.0, b"privado").as_bytes());
        let pg = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(paginas)), ("Contents", r(c)), ("Resources", d(vec![("Font", d(vec![("F1", r(f1))]))]))]));
        w.poner(paginas, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pg)])), ("Count", n(1))]));
        w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(paginas))]));
        let b = w.escribir(&Opciones { cifrado: Some((m, "clave1".into(), "otra".into())), ..Default::default() });
        let sin = Documento::desde_bytes(b.clone(), None).unwrap();
        assert!(sin.necesita_clave, "{m:?}");
        assert_eq!(sin.num_paginas(), 1, "se cuentan las páginas sin la clave");
        assert!(sin.texto_de_pagina(0).is_err());
        let mal = Documento::desde_bytes(b.clone(), Some(b"nope")).unwrap();
        assert!(mal.necesita_clave);
        let bien = Documento::desde_bytes(b, Some(b"clave1")).unwrap();
        assert!(!bien.necesita_clave);
        assert_eq!(bien.texto_de_pagina(0).unwrap().lineas[0].texto, "privado", "{m:?}");
    }
}

#[test]
fn encrypt_que_no_es_un_diccionario_no_se_lee() {
    // `cifrado` sin `necesita_clave` es «abierto con la contraseña vacía» para la app: uno roto no puede decir eso.
    let b = sencillo(&[linea(72.0, 700.0, 12.0, b"lo que sea")], &Opciones::default());
    let i = b.windows(7).rposition(|w| w == b"trailer").expect("trailer");
    let mut cola = String::from_utf8_lossy(&b[i..]).into_owned();
    cola = cola.replacen("/Root", "/Encrypt 999 0 R/Root", 1);
    let mut roto = b[..i].to_vec();
    roto.extend_from_slice(cola.as_bytes());
    let doc = Documento::desde_bytes(roto, None).unwrap();
    assert!(doc.cifrado);
    assert!(doc.necesita_clave);
    assert_eq!(doc.num_paginas(), 1);
    assert!(doc.texto_de_pagina(0).is_err());
}

#[test]
fn rotos_se_reconstruyen() {
    let pags: Vec<String> = (0..3).map(|i| linea(72.0, 700.0, 12.0, format!("hoja {i}").as_bytes())).collect();
    let bien = sencillo(&pags, &Opciones::default());
    // 1. startxref que apunta mal.
    let mut b = bien.clone();
    let p = b.windows(9).rposition(|w| w == b"startxref").unwrap();
    b.truncate(p);
    b.extend_from_slice(b"startxref\n999999\n%%EOF\n");
    let doc = abrir(b);
    assert_eq!(doc.num_paginas(), 3);
    assert_eq!(doc.texto_de_pagina(2).unwrap().lineas[0].texto, "hoja 2");
    // 2. Sin tabla ni trailer (cortado antes de xref).
    let p = bien.windows(4).rposition(|w| w == b"xref").unwrap();
    let doc = abrir(bien[..p].to_vec());
    assert!(doc.reconstruido());
    assert_eq!(doc.num_paginas(), 3);
    assert_eq!(doc.texto_de_pagina(1).unwrap().lineas[0].texto, "hoja 1");
    // 3. Bytes metidos al principio: todos los desplazamientos corridos.
    let mut b = b"%PDF-1.4\n% basura basura basura basura\n".to_vec();
    b.extend_from_slice(&bien);
    let doc = abrir(b);
    assert_eq!(doc.num_paginas(), 3);
    assert_eq!(doc.texto_de_pagina(0).unwrap().lineas[0].texto, "hoja 0");
    // 4. Un /Length que miente.
    let mut b = String::from_utf8_lossy(&bien).into_owned();
    b = b.replacen("/Length ", "/Length 9", 1);
    let doc = abrir(b.into_bytes());
    assert_eq!(doc.texto_de_pagina(0).unwrap().lineas[0].texto, "hoja 0");
}

#[test]
fn no_es_un_pdf() {
    assert!(Documento::desde_bytes(b"hola, esto no es un pdf".to_vec(), None).is_err());
    assert!(Documento::desde_bytes(Vec::new(), None).is_err());
    assert!(Documento::desde_bytes(b"%PDF-1.7\n".to_vec(), None).is_err());
}

#[test]
fn herencia_giro_y_recorte() {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica"))]));
    let raiz = w.reservar();
    let medio = w.reservar();
    let c = w.flujo(vec![], linea(100.0, 700.0, 10.0, b"girada").as_bytes());
    let p1 = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(medio)), ("Contents", r(c)), ("Rotate", n(90))]));
    let p2 = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(medio)), ("CropBox", rect(50.0, 50.0, 400.0, 2000.0))]));
    let p3 = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(raiz)), ("MediaBox", rect(0.0, 0.0, 2384.0, 1684.0)), ("Rotate", n(-90))]));
    w.poner(medio, d(vec![("Type", nm("Pages")), ("Parent", r(raiz)), ("Kids", a(vec![r(p1), r(p2)])), ("Count", n(2)), ("Rotate", n(0))]));
    w.poner(
        raiz,
        d(vec![
            ("Type", nm("Pages")),
            ("Kids", a(vec![r(medio), r(p3)])),
            ("Count", n(3)),
            ("MediaBox", rect(0.0, 0.0, 595.0, 842.0)),
            ("Resources", d(vec![("Font", d(vec![("F1", r(f1))]))])),
        ]),
    );
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    let doc = abrir(w.escribir(&Opciones::default()));
    assert_eq!(doc.num_paginas(), 3);
    assert_eq!(doc.pagina(0).unwrap().tamano(), (842.0, 595.0));
    assert_eq!(doc.pagina(1).unwrap().crop, [50.0, 50.0, 400.0, 842.0]);
    assert_eq!(doc.pagina(2).unwrap().rotacion, 270);
    assert_eq!(doc.pagina(2).unwrap().tamano(), (1684.0, 2384.0));
    // En la girada 90°, el texto va de arriba abajo: (100, 700) → vista (700, 100).
    let t = doc.texto_de_pagina(0).unwrap();
    assert_eq!(t.lineas[0].texto, "girada");
    let c = t.lineas[0].caja;
    assert!(c[1] > 99.0 && c[1] < 101.0, "{c:?}");
    assert!(c[3] > c[1] + 20.0, "va hacia abajo: {c:?}");
}

#[test]
fn dos_columnas_y_guiones() {
    let mut c = String::new();
    // Título a lo ancho.
    c += "BT /F1 18 Tf 72 740 Td (Informe de la obra) Tj ET\n";
    // Columna izquierda (x=72) y derecha (x=320), mismos renglones.
    let izq = ["La primera columna", "habla del presu-", "puesto general", "de la obra."];
    let der = ["La segunda columna", "trata del plano", "de estructuras", "y sus cargas."];
    for (k, (a1, b1)) in izq.iter().zip(der.iter()).enumerate() {
        let y = 700.0 - k as f64 * 14.0;
        c += &linea(72.0, y, 11.0, a1.as_bytes());
        c += &linea(320.0, y, 11.0, b1.as_bytes());
    }
    let doc = abrir(sencillo(&[c], &Opciones::default()));
    let t = doc.texto_de_pagina(0).unwrap();
    let corrido = t.texto_corrido();
    let i_titulo = corrido.find("Informe").unwrap();
    let i_izq = corrido.find("La primera").unwrap();
    let i_der = corrido.find("La segunda").unwrap();
    let i_fin_izq = corrido.find("de la obra.").unwrap();
    assert!(i_titulo < i_izq && i_izq < i_fin_izq && i_fin_izq < i_der, "{corrido}");
    assert!(corrido.contains("presupuesto general"), "{corrido}");
}

#[test]
fn espacios_deducidos_con_tj_y_letra_espaciada() {
    let mut c = String::new();
    // Sin espacios: el hueco lo pone TJ.
    c += "BT /F1 12 Tf 72 700 Td [(Precio)-280(unitario)-3000(S/.)] TJ ET\n";
    // Letra espaciada (Tc) sin espacios entre palabras... con Tw grande.
    c += "BT /F1 12 Tf 2 Tc 72 650 Td (A C E R O) Tj ET\n";
    c += "BT /F1 12 Tf 1.5 Tc 72 600 Td [(TITULO)-900(GRANDE)] TJ ET\n";
    let t = abrir(sencillo(&[c], &Opciones::default())).texto_de_pagina(0).unwrap();
    let textos: Vec<&str> = t.lineas.iter().map(|l| l.texto.as_str()).collect();
    assert!(textos.contains(&"Precio unitario"), "{textos:?}");
    assert!(textos.contains(&"S/."), "{textos:?}");
    assert!(textos.contains(&"A C E R O"), "{textos:?}");
    assert!(textos.contains(&"TITULO GRANDE"), "{textos:?}");
}

#[test]
fn negrita_falsa_no_duplica() {
    let mut c = String::new();
    c += "BT /F1 12 Tf 72 700 Td (Total) Tj ET\n";
    c += "BT /F1 12 Tf 72.3 700 Td (Total) Tj ET\n";
    let t = abrir(sencillo(&[c], &Opciones::default())).texto_de_pagina(0).unwrap();
    assert_eq!(t.lineas[0].texto, "Total");
}

#[test]
fn indice_destinos_etiquetas_y_enlaces() {
    let mut w = Escritor::nuevo();
    let raiz = w.reservar();
    let mut kids = Vec::new();
    let mut pgs = Vec::new();
    for _ in 0..6 {
        let p = w.reservar();
        pgs.push(p);
        kids.push(r(p));
    }
    // Enlace en la hoja 0 a la 4 y a una web.
    let link1 = w.obj(d(vec![("Type", nm("Annot")), ("Subtype", nm("Link")), ("Rect", rect(72.0, 692.0, 200.0, 712.0)), ("Dest", a(vec![r(pgs[4]), nm("XYZ"), n(0), n(396), V::Nulo]))]));
    let link2 = w.obj(d(vec![("Subtype", nm("Link")), ("Rect", rect(72.0, 600.0, 200.0, 620.0)), ("A", d(vec![("S", nm("URI")), ("URI", s("https://ejemplo.invalid/a"))]))]));
    let nota = w.obj(d(vec![("Subtype", nm("Text")), ("Rect", rect(10.0, 10.0, 30.0, 30.0)), ("Contents", u16s("Revisar ñ")), ("T", s("Ana"))]));
    for (i, p) in pgs.iter().enumerate() {
        let mut v = vec![("Type", nm("Page")), ("Parent", r(raiz))];
        if i == 0 {
            v.push(("Annots", a(vec![r(link1), r(link2), r(nota)])));
        }
        w.poner(*p, d(v));
    }
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(kids)), ("Count", n(6)), ("MediaBox", rect(0.0, 0.0, 612.0, 792.0))]));
    // Índice: Capítulo 1 (hoja 0) > Sección 1.1 (destino con nombre, hoja 2) ; Capítulo 2 (GoTo, hoja 5).
    let outlines = w.reservar();
    let c1 = w.reservar();
    let s11 = w.reservar();
    let c2 = w.reservar();
    w.poner(outlines, d(vec![("Type", nm("Outlines")), ("First", r(c1)), ("Last", r(c2)), ("Count", n(3))]));
    w.poner(c1, d(vec![("Title", u16s("Capítulo 1")), ("Parent", r(outlines)), ("Next", r(c2)), ("First", r(s11)), ("Last", r(s11)), ("Count", n(1)), ("Dest", a(vec![r(pgs[0]), nm("Fit")]))]));
    w.poner(s11, d(vec![("Title", s("Sección 1.1")), ("Parent", r(c1)), ("Dest", s("sec11"))]));
    w.poner(c2, d(vec![("Title", s("Cap 2")), ("Parent", r(outlines)), ("Prev", r(c1)), ("A", d(vec![("S", nm("GoTo")), ("D", a(vec![r(pgs[5]), nm("FitH"), n(792)]))]))]));
    let dests = w.obj(d(vec![("Names", a(vec![s("sec11"), a(vec![r(pgs[2]), nm("XYZ"), n(0), n(198), n(0)])]))]));
    let etiq = d(vec![("Nums", a(vec![n(0), d(vec![("S", nm("r"))]), n(2), d(vec![("S", nm("D")), ("P", s("A-")), ("St", n(1))])]))]);
    w.raiz = w.obj(d(vec![
        ("Type", nm("Catalog")),
        ("Pages", r(raiz)),
        ("Outlines", r(outlines)),
        ("Names", d(vec![("Dests", r(dests))])),
        ("PageLabels", etiq),
    ]));
    let doc = abrir(w.escribir(&Opciones { paquetes: true, ..Default::default() }));
    let ix = doc.indice_documento();
    let t: Vec<(&str, usize, Option<usize>)> = ix.iter().map(|e| (e.titulo.as_str(), e.nivel, e.pagina)).collect();
    assert_eq!(t, [("Capítulo 1", 0, Some(0)), ("Sección 1.1", 1, Some(2)), ("Cap 2", 0, Some(5))]);
    assert!((ix[1].alto.unwrap() - 0.75).abs() < 1e-6);
    assert_eq!(ix[2].alto, Some(0.0));
    assert_eq!(doc.etiquetas().unwrap(), ["i", "ii", "A-1", "A-2", "A-3", "A-4"]);
    let e = doc.enlaces(0);
    assert_eq!(e.len(), 2);
    assert_eq!(e[0].pagina, Some(4));
    assert!((e[0].alto.unwrap() - 0.5).abs() < 1e-6);
    assert_eq!(e[1].uri.as_deref(), Some("https://ejemplo.invalid/a"));
    assert!((e[0].caja[1] - (80.0 / 792.0)).abs() < 1e-6);
    let an = doc.anotaciones(0);
    assert_eq!(an.len(), 1);
    assert_eq!(an[0].contenido, "Revisar ñ");
    assert_eq!(an[0].autor, "Ana");
}

#[test]
fn texto_marcado_con_actualtext() {
    let c = "BT /F1 12 Tf 72 700 Td /Span <</ActualText (fin)>> BDC (X) Tj EMC ( de obra) Tj ET\n".to_string();
    let t = abrir(sencillo(&[c], &Opciones::default())).texto_de_pagina(0).unwrap();
    assert_eq!(t.lineas[0].texto, "fin de obra");
}

#[test]
fn formularios_e_imagen_incrustada() {
    let mut w = Escritor::nuevo();
    let f1 = w.obj(d(vec![("Type", nm("Font")), ("Subtype", nm("Type1")), ("BaseFont", nm("Helvetica"))]));
    let form = w.reservar();
    // Un formulario que se llama a sí mismo (no debe colgarse) y escribe un texto.
    w.objs[form as usize] = Some(Cuerpo::Flujo(
        vec![
            ("Type".into(), nm("XObject")),
            ("Subtype".into(), nm("Form")),
            ("BBox".into(), rect(0.0, 0.0, 500.0, 500.0)),
            ("Matrix".into(), a(vec![n(1), n(0), n(0), n(1), n(100), n(0)])),
            ("Resources".into(), d(vec![("Font", d(vec![("F1", r(f1))])), ("XObject", d(vec![("Yo", r(form))]))])),
        ],
        b"BT /F1 10 Tf 0 500 Td (dentro del formulario) Tj ET /Yo Do".to_vec(),
    ));
    let c = w.flujo(vec![], b"q BI /W 2 /H 2 /BPC 8 /CS /G ID \x00EI\xff\x00\x11 EI Q /Fm Do BT /F1 10 Tf 72 300 Td (fuera) Tj ET");
    let paginas = w.reservar();
    let pg = w.obj(d(vec![
        ("Type", nm("Page")),
        ("Parent", r(paginas)),
        ("Contents", r(c)),
        ("Resources", d(vec![("Font", d(vec![("F1", r(f1))])), ("XObject", d(vec![("Fm", r(form))]))])),
    ]));
    w.poner(paginas, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pg)])), ("Count", n(1)), ("MediaBox", rect(0.0, 0.0, 612.0, 792.0))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(paginas))]));
    let t = abrir(w.escribir(&Opciones::default())).texto_de_pagina(0).unwrap();
    let textos: Vec<&str> = t.lineas.iter().map(|l| l.texto.as_str()).collect();
    assert_eq!(textos, ["dentro del formulario", "fuera"]);
    assert!((t.lineas[0].caja[0] - 100.0).abs() < 0.5);
}

#[test]
fn malos_no_cuelgan() {
    // /Prev en bucle.
    let mut b = sencillo(&[linea(72.0, 700.0, 12.0, b"x")], &Opciones::default());
    let p = b.windows(7).rposition(|w| w == b"trailer").unwrap();
    let sx = b.windows(9).rposition(|w| w == b"startxref").unwrap();
    let ofs: usize = String::from_utf8_lossy(&b[sx + 10..]).split_whitespace().next().unwrap().parse().unwrap();
    let cola = String::from_utf8_lossy(&b[p..]).replacen("<<", &format!("<</Prev {ofs} "), 1);
    b.truncate(p);
    b.extend_from_slice(cola.as_bytes());
    let doc = abrir(b);
    assert_eq!(doc.num_paginas(), 1);
    // Árbol de páginas con un hijo que es su abuelo.
    let mut w = Escritor::nuevo();
    let raiz = w.reservar();
    let medio = w.reservar();
    let hoja = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(medio))]));
    w.poner(medio, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(hoja), r(raiz), r(medio)])), ("Count", n(1))]));
    w.poner(raiz, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(medio), r(medio)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(raiz))]));
    assert_eq!(abrir(w.escribir(&Opciones::default())).num_paginas(), 1);
    // Listas anidadas cien mil veces.
    let mut c = "[".repeat(100_000);
    c += "BT /F1 12 Tf 72 700 Td (ok) Tj ET";
    let doc = abrir(sencillo(&[c], &Opciones::default()));
    let _ = doc.texto_de_pagina(0);
    // Una bomba de compresión: se corta en el tope.
    let ceros = vec![b' '; 40 << 20];
    let mut w = Escritor::nuevo();
    let paginas = w.reservar();
    let cont = w.flujo(vec![("Filter", nm("FlateDecode"))], &zlib(&ceros));
    let pg = w.obj(d(vec![("Type", nm("Page")), ("Parent", r(paginas)), ("Contents", r(cont))]));
    w.poner(paginas, d(vec![("Type", nm("Pages")), ("Kids", a(vec![r(pg)])), ("Count", n(1))]));
    w.raiz = w.obj(d(vec![("Type", nm("Catalog")), ("Pages", r(paginas))]));
    let b = w.escribir(&Opciones::default());
    let op = pixpinpdf::Opciones { tope_flujo: 1 << 20, ..Default::default() };
    let doc = Documento::desde(pixpinpdf::Fuente::Memoria(b), None, op).unwrap();
    assert!(matches!(doc.texto_de_pagina(0), Err(pixpinpdf::Error::Limite(_))));
}

#[test]
fn cache_acotada() {
    let pags: Vec<String> = (0..400).map(|i| linea(72.0, 700.0, 12.0, format!("hoja {i} {}", "x".repeat(2000)).as_bytes())).collect();
    let b = sencillo(&pags, &Opciones { paquetes: true, comprimir: true, ..Default::default() });
    let op = pixpinpdf::Opciones { tope_cache: 256 << 10, tope_paquetes: 64 << 10, ..Default::default() };
    let doc = Documento::desde(pixpinpdf::Fuente::Memoria(b), None, op).unwrap();
    for i in 0..doc.num_paginas() {
        let _ = doc.texto_de_pagina(i).unwrap();
    }
    assert!(doc.memoria_en_cache() <= (256 << 10) + (64 << 10), "{}", doc.memoria_en_cache());
}
