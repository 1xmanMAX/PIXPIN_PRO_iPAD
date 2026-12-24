//! **⌥ + arrastrar saca el original** (Windows `arrastrar_original.rs`): si
//! el visor ensena una copia leida en nombre de otro fichero (el PDF de las
//! paginas de un Word antiguo, el documento con clave, la obra), sale ese
//! otro (`pindesk_proyecto::anotado::original_de`); si ya no esta, la copia.

use std::path::Path;

/// El fichero que sale al arrastrar lo que ensena `ruta`.
#[uniffi::export]
pub fn original_para_arrastrar(ruta: String) -> String {
    pindesk_proyecto::anotado::original_de(Path::new(&ruta))
        .filter(|o| o.is_file())
        .map(|o| o.display().to_string())
        .unwrap_or(ruta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sale_el_original_en_cuyo_nombre_se_lee_la_copia_y_si_no_la_copia() {
        let dir = std::env::temp_dir().join(format!("pixpin-arrastrar-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (copia, original) = (dir.join("copia.pdf"), dir.join("informe.doc"));
        std::fs::write(&copia, b"pdf").unwrap();
        std::fs::write(&original, b"doc").unwrap();
        let c = copia.display().to_string();
        assert_eq!(original_para_arrastrar(c.clone()), c, "sin suplir, la propia");
        pindesk_proyecto::anotado::suplir(&copia, &original);
        assert_eq!(original_para_arrastrar(c.clone()), original.display().to_string());
        // Caso negativo: si el original ya no esta, sale la copia.
        std::fs::remove_file(&original).unwrap();
        assert_eq!(original_para_arrastrar(c.clone()), c);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
