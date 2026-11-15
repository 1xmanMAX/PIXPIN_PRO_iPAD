//! **Un Word o un PowerPoint con contrasena, abierto en PinDesk**, se lee de
//! su copia en claro (`pindesk_conclave::archivos`), como en Android 0.210.

use std::path::{Path, PathBuf};

use pindesk_conclave::archivos::{self, Resultado};

fn muestra(n: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../pindesk-conclave/muestras")
        .join(n)
}

#[test]
fn word_y_powerpoint_con_contrasena_se_leen_mientras_estan_abiertos() {
    let cache =
        std::env::temp_dir().join(format!("pindesk-office-conclave-{}", std::process::id()));
    for (n, tipo) in [
        ("word-agile.docx", pindesk_office::Tipo::Word),
        ("word-standard.docx", pindesk_office::Tipo::Word),
        ("powerpoint-agile.pptx", pindesk_office::Tipo::PowerPoint),
        ("powerpoint-standard.pptx", pindesk_office::Tipo::PowerPoint),
    ] {
        let ruta = muestra(n);
        assert!(
            pindesk_office::Documento::abrir(&ruta).is_err(),
            "{n}: cerrado no es un ZIP"
        );
        assert_eq!(
            archivos::abrir(&ruta, "clave", &cache),
            Resultado::Abierto,
            "{n}"
        );
        let d = pindesk_office::Documento::abrir(&ruta).expect(n);
        assert_eq!(d.tipo(), tipo, "{n}");
        assert!(archivos::cerrar(&ruta));
        assert!(
            pindesk_office::Documento::abrir(&ruta).is_err(),
            "{n}: cerrado otra vez"
        );
    }
    let _ = std::fs::remove_dir_all(&cache);
}
