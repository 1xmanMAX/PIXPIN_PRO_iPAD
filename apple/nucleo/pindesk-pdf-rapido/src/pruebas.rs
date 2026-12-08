//! Las pruebas de `PdfRapidoTest` de Android (`f5ab4412`), con PDFs
//! inventados aqui.

use super::*;

/// El estado de los abiertos y el interruptor son de todo el proceso: las
/// pruebas que los tocan van de una en una.
static EN_FILA: Mutex<()> = Mutex::new(());

fn en_fila() -> std::sync::MutexGuard<'static, ()> {
    EN_FILA.lock().unwrap_or_else(|e| e.into_inner())
}

fn carpeta(nombre: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "pindesk-pdf-rapido-{}-{nombre}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Un PDF minimo con `hojas` hojas de texto (Helvetica, WinAnsi), la
/// segunda girada, y un indice con un marcador a media altura de la ultima.
/// En el texto, `\NNN` es un octal del PDF (`\361` = «ñ»).
fn pdf(hojas: &[&str]) -> Vec<u8> {
    let n = hojas.len();
    let mut objs: Vec<String> = vec![
        "<</Type/Catalog/Pages 2 0 R/Outlines 3 0 R>>".into(),
        format!(
            "<</Type/Pages/Kids[{}]/Count {n}/MediaBox[0 0 595 842]/Resources<</Font<</F1 5 0 R>>>>>>",
            (0..n)
                .map(|i| format!("{} 0 R", 6 + 2 * i))
                .collect::<Vec<_>>()
                .join(" ")
        ),
        "<</Type/Outlines/First 4 0 R/Last 4 0 R/Count 1>>".into(),
        format!(
            "<</Title(Cap\\355tulo uno)/Parent 3 0 R/Dest[{} 0 R/XYZ 0 421 0]>>",
            6 + 2 * (n - 1)
        ),
        "<</Type/Font/Subtype/Type1/BaseFont/Helvetica/Encoding/WinAnsiEncoding>>".into(),
    ];
    for (i, t) in hojas.iter().enumerate() {
        objs.push(format!(
            "<</Type/Page/Parent 2 0 R/Contents {} 0 R{}>>",
            7 + 2 * i,
            if i == 1 { "/Rotate 90" } else { "" }
        ));
        let c = t
            .lines()
            .enumerate()
            .map(|(k, l)| format!("BT /F1 12 Tf 72 {} Td ({l}) Tj ET", 760 - 16 * k))
            .collect::<Vec<_>>()
            .join("\n");
        objs.push(format!("<</Length {}>>\nstream\n{c}\nendstream", c.len()));
    }
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut ofs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        ofs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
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

fn escrito(dir: &Path, nombre: &str, hojas: &[&str]) -> PathBuf {
    let r = dir.join(nombre);
    std::fs::write(&r, pdf(hojas)).unwrap();
    r
}

#[test]
fn apagado_todo_da_none_y_se_sigue_como_antes() {
    let _f = en_fila();
    let d = carpeta("apagado");
    let f = escrito(&d, "hola.pdf", &["Hola"]);
    desactivar(true);
    assert!(!disponible());
    assert!(abierto(&f).is_none());
    assert!(paginas(&f).is_none());
    assert!(medidas(&f).is_none());
    assert!(marcadores(&f, 10).is_none());
    assert!(textos(&f, 10).is_none());
    assert!(palabras(&f, 1).is_none());
    desactivar(false);
    // Encendido otra vez, se lee.
    assert_eq!(paginas(&f), Some(1));
    cerrar_todos();
}

#[test]
fn un_archivo_que_no_esta_o_no_es_pdf_tampoco() {
    let _f = en_fila();
    let d = carpeta("basura");
    assert!(abierto(&d.join("no-esta.pdf")).is_none());
    let basura = d.join("basura.pdf");
    std::fs::write(&basura, "esto no es un pdf de ninguna manera").unwrap();
    assert!(paginas(&basura).is_none());
    // Medio PDF (cortado): tampoco revienta.
    let medio = d.join("medio.pdf");
    let b = pdf(&["Hola"]);
    std::fs::write(&medio, &b[..b.len() / 3]).unwrap();
    let _ = paginas(&medio);
    cerrar_todos();
}

#[test]
fn los_hilos_segun_la_memoria() {
    assert_eq!(hilos_para(2_048, false, 8), 1);
    assert_eq!(hilos_para(8_000, true, 8), 1);
    assert_eq!(hilos_para(4_096, false, 8), 2);
    assert_eq!(hilos_para(12_000, false, 8), 4);
    assert_eq!(hilos_para(12_000, false, 2), 2);
    // Sin saber la memoria (0), por los nucleos.
    assert_eq!(hilos_para(0, false, 1), 1);
    assert!(hilos_del_equipo(16_000) >= 1);
}

#[test]
fn la_busqueda_rapida_manda_y_si_no_hay_se_sigue_con_la_capa() {
    let uno = [Acierto {
        pagina: 4,
        renglon: "rapido: presupuesto".into(),
        cajas: vec![[0.1, 0.1, 0.2, 0.2]],
    }];
    assert!(manda_la_rapida(Some(&uno), false));
    assert!(
        manda_la_rapida(Some(&[]), true),
        "con texto, «no esta» vale"
    );
    // Casos negativos: sin la rapida, o un escaneo sin aciertos: hoja a hoja.
    assert!(!manda_la_rapida(None, true));
    assert!(!manda_la_rapida(Some(&[]), false));
}

#[test]
fn las_letras_de_una_hoja_reparten_la_caja_de_su_palabra() {
    let h = Hoja {
        ancho: 595.0,
        alto: 842.0,
        renglones: vec![
            Renglon {
                texto: "Hola mundo".into(),
                caja: [0.1, 0.1, 0.3, 0.12],
                letra: 0.014,
                negrita: true,
                palabras: vec![
                    ("Hola".into(), [0.1, 0.1, 0.18, 0.12]),
                    ("mundo".into(), [0.2, 0.1, 0.3, 0.12]),
                ],
                parrafo: 0,
            },
            Renglon {
                texto: "fin".into(),
                caja: [0.1, 0.2, 0.13, 0.22],
                letra: 0.014,
                negrita: false,
                palabras: vec![("fin".into(), [0.1, 0.2, 0.13, 0.22])],
                parrafo: 1,
            },
        ],
    };
    let (t, c) = h.letras();
    assert_eq!(t, "Hola mundo\nfin");
    assert_eq!(t.chars().count(), c.len());
    assert!(
        c[4].is_none() && c[10].is_none(),
        "el blanco y el salto, sin caja"
    );
    let m = c[5].unwrap();
    assert!((m[0] - 0.2).abs() < 1e-6 && (m[2] - 0.22).abs() < 1e-6);
    let o = c[9].unwrap();
    assert!(
        (o[2] - 0.3).abs() < 1e-6,
        "la ultima letra acaba donde su palabra"
    );
}

#[test]
fn cuenta_mide_lee_y_busca() {
    let _f = en_fila();
    cerrar_todos();
    let d = carpeta("lee");
    let f = escrito(
        &d,
        "prueba.pdf",
        &[
            "Primera hoja\nEl dise\\361o del presu-\npuesto general",
            "Segunda, girada",
            "Tercera hoja\nCap\\355tulo final",
        ],
    );
    assert_eq!(paginas(&f), Some(3));
    let m = medidas(&f).unwrap();
    let dip = |p: f32| p * 96.0 / 72.0;
    assert!((m[0].0 - dip(595.0)).abs() < 0.01 && (m[0].1 - dip(842.0)).abs() < 0.01);
    assert!(
        (m[1].0 - dip(842.0)).abs() < 0.01,
        "la girada, ancho y alto cambiados"
    );
    let doc = abierto(&f).unwrap();
    let g = doc.geometria();
    assert_eq!((g[1].ancho, g[1].alto, g[1].giro), (842.0, 595.0, 90));
    let h = doc.hoja(0).unwrap();
    assert_eq!(
        h.renglones
            .iter()
            .map(|r| r.texto.as_str())
            .collect::<Vec<_>>(),
        ["Primera hoja", "El diseño del presu-", "puesto general"]
    );
    assert!((0.11..=0.13).contains(&h.renglones[0].caja[0]));
    assert_eq!(h.renglones[0].palabras[0].0, "Primera");
    assert!(doc.texto(0).unwrap().contains("presupuesto general"));
    assert!(doc.hoja(3).is_none(), "fuera de rango");
    // Buscar: sin mayusculas ni tildes, con la palabra partida unida, y el
    // indice en el disco (uno por documento).
    let ix = d.join("indices");
    let a = doc.buscar("DISEÑO", Some(&ix), 2, MAX_ACIERTOS).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].pagina, 0);
    assert!(!a[0].cajas.is_empty());
    assert_eq!(
        doc.buscar("presupuesto general", Some(&ix), 2, 10)
            .unwrap()
            .len(),
        1
    );
    assert_eq!(
        doc.buscar("capitulo", Some(&ix), 2, 10).unwrap()[0].pagina,
        2
    );
    assert!(doc.buscar("zapata", Some(&ix), 2, 10).unwrap().is_empty());
    assert_eq!(std::fs::read_dir(&ix).unwrap().count(), 1);
    assert!(doc.palabras(Some(&ix), 2).unwrap() > 5);
    // El marcador: su titulo, la ultima hoja y a media altura.
    let mk = marcadores(&f, 10).unwrap();
    assert_eq!(mk.len(), 1);
    assert_eq!(mk[0].titulo, "Capítulo uno");
    assert_eq!(mk[0].pagina, 2);
    assert!((mk[0].alto - 0.5).abs() < 1e-6);
    assert_eq!(
        textos(&f, 10).unwrap(),
        [
            "Primera hoja\nEl diseño del presupuesto general",
            "Segunda, girada",
            "Tercera hoja\nCapítulo final"
        ]
    );
    assert_eq!(textos(&f, 1).unwrap().len(), 1);
    assert!(palabras(&f, 1).is_some());
    // Si el archivo cambia, se abre otra vez (no se usa lo de antes).
    std::fs::write(&f, pdf(&["Otra cosa"])).unwrap();
    let t = std::fs::metadata(&f).unwrap().modified().unwrap() + Duration::from_secs(5);
    std::fs::File::options()
        .write(true)
        .open(&f)
        .unwrap()
        .set_modified(t)
        .unwrap();
    assert_eq!(paginas(&f), Some(1));
    cerrar_todos();
}

#[test]
fn la_segunda_busqueda_sale_del_indice_en_disco() {
    let _f = en_fila();
    cerrar_todos();
    let d = carpeta("indice");
    let hojas: Vec<String> = (0..40)
        .map(|i| format!("Hoja {i} de la memoria\nla zapata corrida {i}"))
        .collect();
    let refs: Vec<&str> = hojas.iter().map(String::as_str).collect();
    let f = escrito(&d, "largo.pdf", &refs);
    let ix = d.join("indices");
    let a = abierto(&f)
        .unwrap()
        .buscar("zapata", Some(&ix), 2, 100)
        .unwrap();
    assert_eq!(a.len(), 40, "en todas las hojas");
    // Cerrado (como tras reiniciar): el indice se lee del disco, sin leer
    // las hojas (el progreso no se mueve).
    cerrar_todos();
    let doc = abierto(&f).unwrap();
    let b = doc.buscar("ZAPATA", Some(&ix), 2, 100).unwrap();
    assert_eq!(b, a);
    assert_eq!(doc.progreso(), 0);
    cerrar_todos();
}

#[test]
fn soltar_cierra_lo_abierto_de_esa_ruta() {
    let _f = en_fila();
    cerrar_todos();
    let d = carpeta("soltar");
    let f = escrito(&d, "a.pdf", &["Hola"]);
    let primero = abierto(&f).unwrap();
    assert!(Arc::ptr_eq(&primero, &abierto(&f).unwrap()), "el mismo");
    soltar(&f);
    assert!(
        !Arc::ptr_eq(&primero, &abierto(&f).unwrap()),
        "otro, abierto de nuevo"
    );
    // No mas de ABIERTOS a la vez.
    for i in 0..ABIERTOS + 2 {
        let g = escrito(&d, &format!("{i}.pdf"), &["Hola"]);
        abierto(&g).unwrap();
    }
    assert_eq!(abiertos().len(), ABIERTOS);
    cerrar_todos();
}

// ---------------------------------------------------------------------------
// El dibujo con el motor propio (Android `PdfDibujoTest`, `44f5afd6`)

/// Un PDF de una hoja de 200x100 puntos con `contenido` (Helvetica como F1).
fn pdf_dibujo(contenido: &str) -> Vec<u8> {
    let objs = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_string(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R/Resources<</Font<</F1<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>>>>>>>".to_string(),
        format!("<</Length {}>>\nstream\n{contenido}\nendstream", contenido.len()),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut ofs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        ofs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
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

fn dibujo_en(dir: &Path, nombre: &str, contenido: &str) -> PathBuf {
    let r = dir.join(nombre);
    std::fs::write(&r, pdf_dibujo(contenido)).unwrap();
    r
}

fn px(img: &dibujo::Imagen, x: u32, y: u32) -> [u8; 4] {
    let i = (y as usize * img.ancho as usize + x as usize) * 4;
    [
        img.rgba[i],
        img.rgba[i + 1],
        img.rgba[i + 2],
        img.rgba[i + 3],
    ]
}

fn cerca(c: [u8; 4], r: u8, g: u8, b: u8) -> bool {
    c[0].abs_diff(r) <= 3 && c[1].abs_diff(g) <= 3 && c[2].abs_diff(b) <= 3 && c[3] == 255
}

fn politica_ligera() -> dibujo::Politica {
    dibujo::Politica {
        ligero: true,
        ..Default::default()
    }
}

fn politica_baja() -> dibujo::Politica {
    dibujo::Politica {
        gama: dibujo::Gama::Baja,
        ..Default::default()
    }
}

fn politica_baja_nitida() -> dibujo::Politica {
    dibujo::Politica {
        gama: dibujo::Gama::Baja,
        nitido_elegido: true,
        ..Default::default()
    }
}

#[test]
fn el_presupuesto_segun_la_gama() {
    use dibujo::{Gama, presupuesto};
    assert!(presupuesto(Gama::Alta) > presupuesto(Gama::Media));
    assert!(presupuesto(Gama::Media) > presupuesto(Gama::Baja));
    let p = dibujo::Politica::default();
    assert!(!p.pesada(presupuesto(Gama::Media)));
    assert!(p.pesada(presupuesto(Gama::Media) + 1));
    // Nitido elegido a mano: ninguna pasa a ligera por pesada.
    assert!(!politica_baja_nitida().pesada(10_000_000));
    // El alto de una hoja entera, de su proporcion y nunca cero.
    assert_eq!(dibujo::alto_para(400, 200.0, 100.0), Some(200));
    assert_eq!(dibujo::alto_para(1000, 595.0, 842.0), Some(1415));
    assert_eq!(dibujo::alto_para(10, 1000.0, 1.0), Some(1));
    assert_eq!(dibujo::alto_para(0, 200.0, 100.0), None);
    assert_eq!(dibujo::alto_para(10, 0.0, 100.0), None);
    assert_eq!(dibujo::franjas(100, 4), 1);
    assert_eq!(dibujo::franjas(600, 4), 8);
    assert_eq!(dibujo::franjas(600, 1), 1);
}

#[test]
fn lo_pintado_se_guarda_con_tope_y_fuera_lo_menos_usado() {
    use dibujo::{Clave, Guardadas, Imagen};
    let img = |n: usize| {
        Arc::new(Imagen {
            ancho: 1,
            alto: 1,
            rgba: vec![0; n],
        })
    };
    let k = |h: usize| Clave::de(h, 10, 10, [0.0, 0.0, 1.0, 1.0]);
    let mut g = Guardadas::nueva(100);
    g.poner(k(0), img(40));
    g.poner(k(1), img(40));
    assert!(
        g.tomar(&k(0)).is_some(),
        "la 0 se usa: la 1 es la mas vieja"
    );
    g.poner(k(2), img(40));
    assert_eq!(g.len(), 2);
    assert!(g.tomar(&k(1)).is_none());
    assert!(g.tomar(&k(0)).is_some() && g.tomar(&k(2)).is_some());
    assert_eq!(g.bytes(), 80);
    // Otra del mismo sitio sustituye (no suma dos veces).
    g.poner(k(2), img(10));
    assert_eq!(g.bytes(), 50);
    // Mas grande que todo el tope: no se guarda (caso negativo).
    g.poner(k(3), img(101));
    assert!(g.tomar(&k(3)).is_none());
    // El trozo cuenta en la clave (otro aumento, otro dibujo).
    assert_ne!(
        Clave::de(0, 10, 10, [0.0, 0.0, 0.5, 0.5]),
        Clave::de(0, 10, 10, [0.0, 0.0, 1.0, 1.0])
    );
    g.vaciar();
    assert!(g.is_empty() && g.bytes() == 0);
}

#[test]
fn pinta_la_hoja_y_un_trozo_nitido() {
    let _f = en_fila();
    cerrar_todos();
    dibujo::fijar_politica(dibujo::Politica::default);
    let d = carpeta("dibujo");
    let f = dibujo_en(
        &d,
        "dibujo.pdf",
        "1 0 0 rg 0 0 100 100 re f 0 0 1 rg 199 99 1 1 re f BT /F1 30 Tf 0 g 110 40 Td (Hi) Tj ET",
    );
    let doc = abierto(&f).unwrap();
    assert!(doc.usar_propio(0).is_ok());
    let b = doc.dibujar_hoja(0, 400).unwrap();
    assert_eq!((b.ancho, b.alto), (400, 200));
    assert!(cerca(px(&b, 50, 100), 255, 0, 0), "{:?}", px(&b, 50, 100));
    // El cuadradito azul de 1 punto arriba a la derecha, a 16 aumentos:
    // 16x16 pixeles exactos.
    let t = doc
        .dibujar_trozo(0, [184.0 / 200.0, 0.0, 0.08, 0.16], 256, 256, 1)
        .unwrap();
    assert!(cerca(px(&t, 250, 5), 0, 0, 255), "{:?}", px(&t, 250, 5));
    assert!(cerca(px(&t, 239, 5), 255, 255, 255), "{:?}", px(&t, 239, 5));
    assert!(
        cerca(px(&t, 250, 17), 255, 255, 255),
        "{:?}",
        px(&t, 250, 17)
    );
    // **Muy de cerca** (el lector acerca hasta 24, Android 0.267): el mismo
    // punto azul a 256 pixeles por punto llena el trozo entero, con el borde
    // justo donde acaba, sin estirar nada.
    let cerca_del_todo = doc
        .dibujar_trozo(0, [199.0 / 200.0, 0.0, 0.005, 0.01], 256, 256, 1)
        .unwrap();
    for (x, y) in [(2, 2), (128, 128), (253, 253)] {
        assert!(
            cerca(px(&cerca_del_todo, x, y), 0, 0, 255),
            "{:?}",
            px(&cerca_del_todo, x, y)
        );
    }
    // Caso negativo: el punto de al lado, blanco entero.
    let al_lado = doc
        .dibujar_trozo(0, [198.0 / 200.0, 0.0, 0.004, 0.01], 256, 256, 1)
        .unwrap();
    assert!(cerca(px(&al_lado, 128, 128), 255, 255, 255));
    // Hay tinta negra de las letras.
    let hoja = doc.dibujar_hoja(0, 200).unwrap();
    let mut negras = 0;
    for y in 0..hoja.alto {
        for x in 100..hoja.ancho {
            if px(&hoja, x, y)[0] < 80 {
                negras += 1;
            }
        }
    }
    assert!(negras > 50, "letras: {negras}");
    // La segunda vez, de lo guardado (la misma imagen).
    assert!(Arc::ptr_eq(&b, &doc.dibujar_hoja(0, 400).unwrap()));
    assert!(doc.memoria_de_dibujos() > 0);
    doc.soltar_dibujos();
    assert_eq!(doc.memoria_de_dibujos(), 0);
    // Tamanos que no valen (casos negativos).
    assert_eq!(
        doc.dibujar_trozo(0, [0.0, 0.0, 0.0, 1.0], 10, 10, 1).err(),
        Some(dibujo::NoDibuja::Tamano)
    );
    assert_eq!(
        doc.dibujar_trozo(0, [0.0, 0.0, 1.0, 1.0], 20_000, 20_000, 1)
            .err(),
        Some(dibujo::NoDibuja::Tamano)
    );
    assert!(doc.dibujar_hoja(5, 100).is_err(), "no hay hoja 6");
    cerrar_todos();
}

#[test]
fn el_modo_ligero_devuelve_el_dibujo_a_windows() {
    let _f = en_fila();
    cerrar_todos();
    let d = carpeta("ligero");
    let f = dibujo_en(&d, "ligero.pdf", "1 0 0 rg 0 0 100 100 re f");
    let doc = abierto(&f).unwrap();
    dibujo::fijar_politica(politica_ligera);
    assert!(dibujo::ligero());
    assert_eq!(doc.usar_propio(0), Err(dibujo::NoDibuja::Ligero));
    assert_eq!(
        doc.dibujar_hoja(0, 100).err(),
        Some(dibujo::NoDibuja::Ligero)
    );
    // El texto sigue siendo del lector propio.
    assert!(doc.hoja(0).is_some());
    dibujo::fijar_politica(dibujo::Politica::default);
    assert!(!dibujo::ligero());
    assert!(doc.dibujar_hoja(0, 100).is_ok());
    // Apagado el lector propio, tampoco pinta.
    desactivar(true);
    assert_eq!(doc.usar_propio(0), Err(dibujo::NoDibuja::Ligero));
    desactivar(false);
    cerrar_todos();
}

#[test]
fn una_hoja_pesada_pasa_a_ligera_en_automatico() {
    let _f = en_fila();
    cerrar_todos();
    // 130 000 rayas: mas que el presupuesto de la gama baja.
    let mut c = String::new();
    for k in 0..130_000 {
        c.push_str(&format!(
            "{} {} m {} {} l S\n",
            k % 200,
            k % 100,
            k % 200 + 1,
            k % 100
        ));
    }
    let d = carpeta("pesada");
    let f = dibujo_en(&d, "pesada.pdf", &c);
    let doc = abierto(&f).unwrap();
    assert_eq!(doc.ordenes(0), Some(130_000));
    dibujo::fijar_politica(politica_baja);
    assert_eq!(doc.usar_propio(0), Err(dibujo::NoDibuja::Pesada(130_000)));
    // Nitido elegido a mano: se pinta igual.
    dibujo::fijar_politica(politica_baja_nitida);
    assert!(doc.usar_propio(0).is_ok());
    // En la media cabe (caso negativo).
    dibujo::fijar_politica(dibujo::Politica::default);
    assert!(doc.usar_propio(0).is_ok());
    cerrar_todos();
}

#[test]
fn por_franjas_en_varios_hilos_sale_lo_mismo() {
    let _f = en_fila();
    cerrar_todos();
    dibujo::fijar_politica(dibujo::Politica::default);
    let d = carpeta("franjas");
    let f = dibujo_en(
        &d,
        "franjas.pdf",
        "0 0 1 rg 0 0 200 50 re f 1 0 0 rg 0 50 200 50 re f 0 g 0.3 w 0 0 m 200 100 l S",
    );
    let doc = abierto(&f).unwrap();
    let una = doc
        .dibujar_trozo(0, [0.0, 0.0, 1.0, 1.0], 400, 600, 1)
        .unwrap();
    doc.soltar_dibujos();
    let varias = doc
        .dibujar_trozo(0, [0.0, 0.0, 1.0, 1.0], 400, 600, 4)
        .unwrap();
    assert!(!Arc::ptr_eq(&una, &varias));
    assert_eq!(una.rgba, varias.rgba, "las franjas casan al pixel");
    assert!(cerca(px(&varias, 10, 10), 255, 0, 0));
    assert!(cerca(px(&varias, 10, 590), 0, 0, 255));
    cerrar_todos();
}

#[test]
fn una_hoja_con_una_imagen_que_no_se_entiende_va_con_windows_y_se_recuerda() {
    let _f = en_fila();
    cerrar_todos();
    dibujo::fijar_politica(dibujo::Politica::default);
    // Una imagen JPEG 2000 con datos basura dentro de la hoja.
    let objs = [
        "<</Type/Catalog/Pages 2 0 R>>".to_string(),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_string(),
        "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R/Resources<</XObject<</I1 5 0 R>>>>>>".to_string(),
        "<</Length 29>>\nstream\nq 200 0 0 100 0 0 cm /I1 Do Q\nendstream".to_string(),
        "<</Type/XObject/Subtype/Image/Width 8/Height 8/BitsPerComponent 8/ColorSpace/DeviceRGB/Filter/JPXDecode/Length 16>>\nstream\nesto no es jpx!!\nendstream".to_string(),
    ];
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut ofs = Vec::new();
    for (i, o) in objs.iter().enumerate() {
        ofs.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n{o}\nendobj\n", i + 1).as_bytes());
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
    let d = carpeta("jpx-malo");
    let f = d.join("malo.pdf");
    std::fs::write(&f, out).unwrap();
    let doc = abierto(&f).unwrap();
    match doc.dibujar_hoja(0, 200) {
        Err(dibujo::NoDibuja::NoCubre(a)) => assert!(a & dibujo::AVISOS_PARA_WINDOWS != 0),
        otro => panic!(
            "tenia que ir con Windows: {:?}",
            otro.map(|i| (i.ancho, i.alto))
        ),
    }
    // Se recuerda: la siguiente vez, directo a Windows.
    assert_eq!(doc.usar_propio(0), Err(dibujo::NoDibuja::NoCubre(0)));
    cerrar_todos();
}

// ---------------------------------------------------------------------------
// Los escaneados: la capa de OCR (Android `17fd5876`, `899b9c13`)

#[test]
fn las_lineas_del_ocr_pasan_a_palabras_con_fracciones() {
    use ocr::{LineaLeida, PalabraLeida};
    let p = |x: f32, y: f32, ancho: f32, alto: f32, t: &str| PalabraLeida {
        x,
        y,
        ancho,
        alto,
        texto: t.into(),
    };
    let lineas = [
        LineaLeida {
            x: 10.0,
            y: 20.0,
            ancho: 100.0,
            alto: 10.0,
            texto: "Hola mundo".into(),
            palabras: vec![
                p(10.0, 20.0, 40.0, 10.0, "Hola"),
                p(60.0, 20.0, 50.0, 10.0, "mundo"),
            ],
        },
        // Sin palabras: la linea entera es una.
        LineaLeida {
            x: 0.0,
            y: 100.0,
            ancho: 200.0,
            alto: 20.0,
            texto: "Zapata Z-3".into(),
            palabras: vec![],
        },
        // Vacia: fuera (caso negativo).
        LineaLeida {
            x: 0.0,
            y: 150.0,
            ancho: 200.0,
            alto: 20.0,
            texto: "   ".into(),
            palabras: vec![p(0.0, 150.0, 10.0, 10.0, " ")],
        },
    ];
    let r = ocr::a_renglones(&lineas, 200, 400);
    assert_eq!(r.len(), 2);
    let textos: Vec<&str> = r
        .iter()
        .flat_map(|l| l.palabras.iter().map(|(t, _)| t.as_str()))
        .collect();
    assert_eq!(textos, ["Hola", "mundo", "Zapata Z-3"]);
    assert_eq!(r[0].palabras.len(), 2);
    let c = r[0].palabras[0].1;
    for (a, b) in c.iter().zip([0.05, 0.05, 0.25, 0.075]) {
        assert!((a - b).abs() < 1e-6, "{c:?}");
    }
}

#[test]
fn un_escaneado_con_ocr_se_busca_y_otro_documento_lo_ve() {
    let _f = en_fila();
    cerrar_todos();
    let d = carpeta("ocr");
    ocr::poner_carpeta(Some(&d.join("pdf-ocr")));
    // Tres hojas: la segunda «escaneada» (sin texto).
    let f = escrito(&d, "escaneado.pdf", &["Primera hoja", "", "Tercera hoja"]);
    let doc = abierto(&f).unwrap();
    let ix = d.join("ix");
    assert_eq!(doc.sin_texto(Some(&ix), 1), Some(vec![1]));
    assert!(
        doc.buscar("cimentacion", Some(&ix), 1, 10)
            .unwrap()
            .is_empty()
    );
    let p = |x: f32, ancho: f32, t: &str| ocr::PalabraLeida {
        x,
        y: 100.0,
        ancho,
        alto: 30.0,
        texto: t.into(),
    };
    let leido = [ocr::LineaLeida {
        x: 100.0,
        y: 100.0,
        ancho: 300.0,
        alto: 30.0,
        texto: "Estudio de cimentación".into(),
        palabras: vec![
            p(100.0, 90.0, "Estudio"),
            p(200.0, 30.0, "de"),
            p(240.0, 160.0, "cimentación"),
        ],
    }];
    assert!(doc.poner_ocr(1, &leido, 1000, 1414));
    assert_eq!(doc.sin_texto(Some(&ix), 1), Some(vec![]));
    assert_eq!(doc.con_ocr(), vec![1]);
    let h = doc.hoja(1).unwrap();
    assert_eq!(h.renglones.len(), 1);
    assert_eq!(h.renglones[0].texto, "Estudio de cimentación");
    // La busqueda la encuentra (sin mayusculas ni tildes) con su caja.
    let a = doc.buscar("CIMENTACION", Some(&ix), 1, 10).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].pagina, 1);
    assert!((a[0].cajas[0][0] - 0.24).abs() < 0.01, "{:?}", a[0].cajas);
    // Otro documento del mismo archivo (como tras reiniciar) lo ve del disco.
    cerrar_todos();
    let otro = abierto(&f).unwrap();
    assert!(!Arc::ptr_eq(&doc, &otro));
    assert_eq!(otro.sin_texto(Some(&ix), 1), Some(vec![]));
    assert!(otro.texto(1).unwrap().contains("cimentación"));
    // Fuera de rango o sin imagen: no (casos negativos).
    assert!(!otro.poner_ocr(9, &leido, 1000, 1414));
    assert!(!otro.poner_ocr(0, &leido, 0, 1414));
    ocr::poner_carpeta(None);
    cerrar_todos();
}

// ---------------------------------------------------------------------------
// Solo contrasena de propietario (Android `PdfSoloPropietarioTest`, `4bb94442`)

fn muestra_de_conclave(n: &str) -> Vec<u8> {
    std::fs::read(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../pindesk-conclave/muestras")
            .join(n),
    )
    .unwrap()
}

#[test]
fn uno_con_solo_contrasena_de_propietario_se_lee_como_uno_plano() {
    let _f = en_fila();
    cerrar_todos();
    let d = carpeta("propietario");
    let propietario = d.join("propietario.pdf");
    let usuario = d.join("usuario.pdf");
    let plano = d.join("plano.pdf");
    std::fs::write(
        &propietario,
        muestra_de_conclave("pdf-solo-propietario.pdf"),
    )
    .unwrap();
    std::fs::write(&usuario, muestra_de_conclave("pdf-rc4-128.pdf")).unwrap();
    std::fs::write(&plano, muestra_de_conclave("pdf-plano.pdf")).unwrap();
    let p = abierto(&propietario).unwrap();
    assert!(p.cifrado() && p.abre_sin_clave() && p.se_lee());
    assert!(
        textos(&propietario, 10)
            .unwrap()
            .join("\n")
            .contains("secreto 42")
    );
    let u = abierto(&usuario).unwrap();
    assert!(u.necesita_clave() && !u.abre_sin_clave() && !u.se_lee());
    assert!(textos(&usuario, 10).is_none(), "el que pide contrasena, no");
    let l = abierto(&plano).unwrap();
    assert!(!l.cifrado() && !l.abre_sin_clave() && l.se_lee());
    // La busqueda con su indice en disco.
    let ix = d.join("indices");
    assert_eq!(p.buscar("secreto", Some(&ix), 1, 10).unwrap().len(), 1);
    assert_eq!(std::fs::read_dir(&ix).unwrap().count(), 1);
    assert!(u.buscar("secreto", Some(&ix), 1, 10).is_none());
    // Y se dibuja con el motor propio; el que pide contrasena, no.
    dibujo::fijar_politica(dibujo::Politica::default);
    assert!(p.dibujar_hoja(0, 300).is_ok());
    assert_eq!(u.dibujar_hoja(0, 300).err(), Some(dibujo::NoDibuja::Clave));
    cerrar_todos();
}

// ---------------------------------------------------------------------------
// Las teselas (Android `bbbecf36`, `TeselasEnPantallaTest`)

#[test]
fn las_teselas_caen_justo_donde_la_hoja_y_las_pintan_los_hilos() {
    use teselas::{Clave, LADO, Pintores};
    let _f = en_fila();
    cerrar_todos();
    dibujo::fijar_politica(dibujo::Politica::default);
    let d = carpeta("teselas");
    // Una hoja de 200x100 puntos: medio rojo a la izquierda y un punto azul
    // de 1 punto arriba a la derecha.
    let f = dibujo_en(
        &d,
        "teselas.pdf",
        "1 0 0 rg 0 0 100 100 re f 0 0 1 rg 199 99 1 1 re f",
    );
    let doc = abierto(&f).unwrap();
    assert_eq!(doc.proporcion(0), Some(0.5));
    // Referencia de 400 px y nivel 2 (x2): la hoja mide 800x400 px, 4x2
    // teselas de 256.
    assert_eq!(teselas::rejilla(400.0, 200.0, 2), (4, 2));
    let clave = |x, y| Clave {
        hoja: 0,
        nivel: 2,
        x,
        y,
        ancho: 400,
    };
    // El punto azul: pixeles 796..800 x 0..4 de la hoja, en la tesela (3, 0)
    // de 768 a 1024: sus pixeles 28..32, exactos.
    let t = doc.pintar_tesela(&clave(3, 0), None).unwrap();
    assert_eq!((t.ancho, t.alto), (LADO, LADO));
    assert!(cerca(px(&t, 30, 2), 0, 0, 255), "{:?}", px(&t, 30, 2));
    assert!(cerca(px(&t, 26, 2), 255, 255, 255), "{:?}", px(&t, 26, 2));
    assert!(cerca(px(&t, 30, 6), 255, 255, 255), "{:?}", px(&t, 30, 6));
    // Fuera de la hoja, papel.
    assert!(cerca(px(&t, 100, 100), 255, 255, 255));
    // Lo mismo que el trozo de la hoja de antes, pixel a pixel en lo rojo y
    // en su borde (400 px de la hoja, en la tesela (1, 0)).
    let t = doc.pintar_tesela(&clave(1, 0), None).unwrap();
    assert!(cerca(px(&t, 400 - 256 - 2, 50), 255, 0, 0));
    assert!(cerca(px(&t, 400 - 256 + 1, 50), 255, 255, 255));
    // Cancelada antes de empezar: nada.
    let ya = std::sync::atomic::AtomicBool::new(true);
    assert_eq!(
        doc.pintar_tesela(&clave(0, 0), Some(&ya)).err(),
        Some(dibujo::NoDibuja::Cancelado)
    );
    // Casos negativos: un nivel que no hay y una hoja que no hay.
    assert!(
        doc.pintar_tesela(
            &Clave {
                nivel: 99,
                ..clave(0, 0)
            },
            None
        )
        .is_err()
    );
    assert!(
        doc.pintar_tesela(
            &Clave {
                hoja: 4,
                ..clave(0, 0)
            },
            None
        )
        .is_err()
    );

    // **Los hilos**: el plan entero llega, cada una una vez.
    let (tx, rx) = std::sync::mpsc::channel();
    let ruta = f.clone();
    let p = Pintores::nuevo(
        2,
        || {},
        move |k, c| abierto(&ruta).map(|d| d.pintar_tesela(k, Some(c))),
        move |k, r| {
            let _ = tx.send((k, r));
        },
    );
    assert_eq!(p.hilos(), 2);
    let plan: Vec<Clave> = (0..2)
        .flat_map(|y| (0..4).map(move |x| clave(x, y)))
        .collect();
    p.pedir(&plan, |_| false);
    let mut llegadas = Vec::new();
    while llegadas.len() < plan.len() {
        let (k, r) = rx
            .recv_timeout(std::time::Duration::from_secs(20))
            .expect("llegan todas");
        assert!(r.is_ok(), "{k:?}: {:?}", r.err());
        llegadas.push(k);
    }
    llegadas.sort();
    let mut esperadas = plan.clone();
    esperadas.sort();
    assert_eq!(llegadas, esperadas);
    // Lo ya guardado no se vuelve a pedir.
    p.pedir(&plan, |_| true);
    assert!(
        rx.recv_timeout(std::time::Duration::from_millis(300))
            .is_err()
    );
    let (pedidas, _, planes, quedan) = p.medidas();
    assert_eq!((pedidas, planes, quedan), (8, 2, 0));
    drop(p);
    cerrar_todos();
}
