//! **Un Excel con contrasena, abierto en PinDesk**, se lee de su copia en
//! claro (`pindesk_conclave::archivos`), como en Android 0.210: con las
//! muestras de `pindesk-conclave` (Agile, Standard y el `.xls` con RC4).

use std::path::{Path, PathBuf};

use pindesk_conclave::archivos::{self, Resultado};
use pindesk_hojas::{Libro, Regional};

fn muestra(n: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pindesk-conclave/muestras")
        .join(n)
}

fn tiene_el_texto(libro: &Libro) -> bool {
    // En un `.xlsx`, en sus textos compartidos; en un `.xls`, en sus celdas.
    (0..libro.textos.len() as u32).any(|i| libro.textos.texto(i).contains("PinDesk secreto 42"))
        || (0..libro.hojas.len()).any(|i| {
            let h = libro.abrir_hoja(i);
            h.celdas
                .iter()
                .any(|c| libro.texto_crudo(&h, c).contains("PinDesk secreto 42"))
        })
}

#[test]
fn un_excel_con_contrasena_se_lee_mientras_esta_abierto() {
    let cache = std::env::temp_dir().join(format!("pindesk-hojas-conclave-{}", std::process::id()));
    for n in [
        "excel-agile.xlsx",
        "excel-standard.xlsx",
        "excel-antiguo.xls",
    ] {
        let ruta = muestra(n);
        let antes = Libro::abrir(&ruta, Regional::default());
        assert!(
            antes.as_ref().map_or(true, |l| !tiene_el_texto(l)),
            "{n}: cerrado no deberia leerse"
        );
        assert_eq!(
            archivos::abrir(&ruta, "clave", &cache),
            Resultado::Abierto,
            "{n}"
        );
        let libro = Libro::abrir(&ruta, Regional::default()).expect(n);
        assert!(!libro.hojas.is_empty(), "{n}");
        assert!(tiene_el_texto(&libro), "{n}: no sale el texto");
        assert!(archivos::cerrar(&ruta));
    }
    let _ = std::fs::remove_dir_all(&cache);
}
