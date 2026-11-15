//! **Un Word con contrasena, abierto en PinDesk**, lo lee el visor de
//! documentos de su copia en claro (Android 0.210).

use std::path::{Path, PathBuf};

use pindesk_conclave::archivos::{self, Resultado};

fn muestra(n: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pindesk-conclave/muestras")
        .join(n)
}

#[test]
fn un_word_con_contrasena_se_lee_mientras_esta_abierto() {
    let cache = std::env::temp_dir().join(format!("pindesk-docs-conclave-{}", std::process::id()));
    let ruta = muestra("word-agile.docx");
    assert!(pindesk_docs::abrir(&ruta).is_err());
    assert_eq!(archivos::abrir(&ruta, "clave", &cache), Resultado::Abierto);
    let d = pindesk_docs::abrir(&ruta).expect("abre");
    let texto = format!("{:?}", d.bloques);
    assert!(texto.contains("PinDesk secreto 42"), "{texto}");
    assert!(archivos::cerrar(&ruta));
    let _ = std::fs::remove_dir_all(&cache);
}
