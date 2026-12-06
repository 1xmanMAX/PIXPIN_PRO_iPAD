//! La búsqueda, el índice en disco y un documento de miles de páginas.

mod comun;
use comun::*;
use pixpinpdf::Documento;
use std::path::PathBuf;
use std::time::Instant;

fn dir(nombre: &str) -> PathBuf {
    let d = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(nombre);
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn sin_mayusculas_ni_tildes_y_con_cajas() {
    let mut c = String::new();
    c += &linea(72.0, 700.0, 12.0, &lat1("La TUBERÍA del sótano"));
    c += &linea(72.0, 680.0, 12.0, &lat1("revisar la tuberia y el presu-"));
    c += &linea(72.0, 666.0, 12.0, &lat1("puesto de Ñandú."));
    let doc = Documento::desde_bytes(sencillo(&[c], &Opciones::default()), None).unwrap();
    let r = doc.buscar("tubería", None, 1, 100).unwrap();
    assert_eq!(r.len(), 2);
    assert_eq!(r[0].pagina, 0);
    assert_eq!(r[0].renglon, "La TUBERÍA del sótano");
    // La caja de «TUBERÍA» y no la del renglón entero.
    let c0 = r[0].cajas[0];
    let renglon = &doc.texto_de_pagina(0).unwrap().lineas[0];
    let (w, _) = doc.pagina(0).unwrap().tamano();
    assert!(c0[0] as f64 > renglon.caja[0] / w + 0.01, "{c0:?}");
    assert!((c0[2] - c0[0]) as f64 * w > 40.0 && ((c0[2] - c0[0]) as f64 * w) < 80.0, "{c0:?}");
    // Partida con guion entre dos renglones: un acierto con dos cajas.
    let r = doc.buscar("PRESUPUESTO DE ñandu", None, 1, 100).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].cajas.len(), 2);
    assert!(doc.buscar("no aparece", None, 1, 100).unwrap().is_empty());
    assert!(doc.buscar("   ", None, 1, 100).unwrap().is_empty());
}

#[test]
fn indice_en_disco() {
    let b = grande(60, 20, (41, "Código ZX-41 de la partida"), &Opciones { comprimir: true, ..Default::default() });
    let d = dir("indice");
    let doc = Documento::desde_bytes(b.clone(), None).unwrap();
    let r = doc.buscar("codigo zx-41", Some(&d), 2, 10).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].pagina, 41);
    let ix = doc.indexar(Some(&d), 2).unwrap();
    assert!(!ix.desde_disco);
    let archivos: Vec<_> = std::fs::read_dir(&d).unwrap().flatten().collect();
    assert_eq!(archivos.len(), 1);
    // Otra vez, como si se abriera otro día: sale del disco y da lo mismo.
    let doc2 = Documento::desde_bytes(b.clone(), None).unwrap();
    let ix2 = doc2.indexar(Some(&d), 2).unwrap();
    assert!(ix2.desde_disco);
    let r2 = doc2.buscar("codigo zx-41", Some(&d), 2, 10).unwrap();
    assert_eq!(r2[0].pagina, 41);
    assert_eq!(r2[0].cajas, r[0].cajas);
    assert_eq!(doc2.texto_de_pagina(7).unwrap().texto_corrido(), doc.extraer_pagina(7).unwrap().texto_corrido());
    // Otro archivo (un byte cambiado al final) no usa ese índice.
    let mut b3 = b;
    let k = b3.len() - 2;
    b3[k] = b'\n';
    let doc3 = Documento::desde_bytes(b3, None).unwrap();
    assert!(!doc3.indexar(Some(&d), 2).unwrap().desde_disco);
    // Un índice estropeado se ignora (y se rehace).
    for e in std::fs::read_dir(&d).unwrap().flatten() {
        std::fs::write(e.path(), b"PXPDFIX1 basura").unwrap();
    }
    let doc4 = Documento::desde_bytes(grande(60, 20, (41, "Código ZX-41 de la partida"), &Opciones { comprimir: true, ..Default::default() }), None).unwrap();
    assert_eq!(doc4.buscar("zx-41", Some(&d), 1, 10).unwrap().len(), 1);
}

#[test]
fn tres_mil_paginas() {
    let t = Instant::now();
    let b = grande(3000, 40, (2500, "la cláusula penal Q-77"), &Opciones { paquetes: true, comprimir: true, ..Default::default() });
    let generar = t.elapsed();
    let t = Instant::now();
    let doc = Documento::desde_bytes(b, None).unwrap();
    let abrir = t.elapsed();
    let t = Instant::now();
    assert_eq!(doc.num_paginas(), 3000);
    let contar = t.elapsed();
    assert!(doc.paginas().iter().all(|p| p.tamano() == (595.0, 842.0)));
    let t = Instant::now();
    let tx = doc.texto_de_pagina(1234).unwrap();
    let una = t.elapsed();
    assert_eq!(tx.lineas[0].texto, "Hoja 1235 de 3000");
    let d = dir("grande");
    let t = Instant::now();
    let r = doc.buscar("CLAUSULA PENAL q-77", Some(&d), 4, 100).unwrap();
    let primera = t.elapsed();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].pagina, 2500);
    let t = Instant::now();
    let r = doc.buscar("zapata", Some(&d), 4, 1_000_000).unwrap();
    let segunda = t.elapsed();
    assert!(r.len() > 1000);
    eprintln!(
        "3000 páginas: generar {generar:?}, abrir {abrir:?}, contar y medir {contar:?}, una página {una:?}, primera búsqueda (indexar) {primera:?}, segunda {segunda:?}, palabras {}",
        doc.indexar(None, 1).unwrap().palabras()
    );
    assert!(segunda.as_millis() < 500, "{segunda:?}");
}

/// Un escaneado (páginas sin texto, como las de una foto): el OCR de quien llama se guarda por página, y desde ahí la
/// página tiene texto para todo (renglones, índice, búsqueda), también en otro `Documento` del mismo archivo.
#[test]
fn escaneado_con_capa_de_ocr() {
    use pixpinpdf::ocr::{poner_carpeta, RenglonOcr};
    let d = dir("ocr");
    std::fs::create_dir_all(&d).unwrap();
    poner_carpeta(Some(&d));
    // Tres páginas: una con texto propio y dos «escaneadas» (solo un rectángulo).
    let pags = vec![linea(72.0, 700.0, 12.0, &lat1("Portada con texto")), "0 0 1 rg 10 10 500 700 re f".to_string(), "0 0 1 rg 10 10 500 700 re f".to_string()];
    let bytes = sencillo(&pags, &Opciones::default());
    let ruta = d.join("escaneado.pdf");
    std::fs::write(&ruta, &bytes).unwrap();
    let doc = Documento::abrir(ruta.to_str().unwrap(), None).unwrap();
    assert_eq!(doc.paginas_sin_texto(), vec![1, 2]);
    assert!(doc.buscar("cimentación", Some(&d), 1, 100).unwrap().is_empty());
    let r = vec![
        RenglonOcr { palabras: vec![("Estudio".into(), [0.1, 0.1, 0.25, 0.13]), ("de".into(), [0.26, 0.1, 0.3, 0.13]), ("cimentación".into(), [0.31, 0.1, 0.5, 0.13])] },
        RenglonOcr { palabras: vec![("Zapata".into(), [0.1, 0.2, 0.2, 0.23]), ("Z-3".into(), [0.21, 0.2, 0.3, 0.23])] },
    ];
    doc.poner_ocr(2, &r).unwrap();
    assert_eq!(doc.paginas_sin_texto(), vec![1]);
    let t = doc.texto_de_pagina(2).unwrap();
    assert_eq!(t.lineas.len(), 2);
    assert_eq!(t.lineas[0].texto, "Estudio de cimentación");
    // Las cajas, en puntos de lo que se ve.
    let (w, h) = doc.pagina(2).unwrap().tamano();
    assert!((t.lineas[0].palabras[2].caja[0] - 0.31 * w).abs() < 0.01 && (t.lineas[0].caja[3] - 0.13 * h).abs() < 0.01);
    // La búsqueda la encuentra (sin tildes) con su caja, y el índice del disco se rehace.
    let a = doc.buscar("cimentacion", Some(&d), 1, 100).unwrap();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].pagina, 2);
    assert!((a[0].cajas[0][0] - 0.31).abs() < 0.01, "{:?}", a[0].cajas);
    // Otro Documento del mismo archivo (como el del dibujo en la app) lo ve, y otro día también.
    let otro = Documento::abrir(ruta.to_str().unwrap(), None).unwrap();
    assert_eq!(otro.texto_de_pagina(2).unwrap().lineas[1].texto, "Zapata Z-3");
    assert_eq!(otro.buscar("z-3", Some(&d), 1, 100).unwrap().len(), 1);
    assert_eq!(otro.paginas_sin_texto(), vec![1]);
    poner_carpeta(None);
}
