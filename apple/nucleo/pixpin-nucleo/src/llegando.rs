//! **Las fotos de la sincro por trozos mientras llegan** (Windows f10f2759,
//! `pindesk_sincro::trozos::en_pantalla`): una foto del chat que aun no esta
//! en este aparato se ensena con la previa de su manifiesto y «Llegando
//! (40 %)» encima; mirarla le dice a la sincronizacion «pasala delante».

use std::path::Path;

use pindesk_proyecto::vista;
use pindesk_sincro::trozos::en_pantalla;

use crate::Nucleo;

/// Lo que se sabe de un archivo que aun no llego.
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct ArchivoLlegando {
    /// La previa JPEG del manifiesto (vacia si no vino ninguna).
    pub previa: Vec<u8>,
    /// Cuanto ha llegado, de 0 a 1; negativo si aun no ha empezado.
    pub fraccion: f32,
}

fn de(l: en_pantalla::Llegando) -> Option<ArchivoLlegando> {
    l.algo().then(|| ArchivoLlegando {
        fraccion: l.fraccion().unwrap_or(-1.0),
        previa: l.previa.unwrap_or_default(),
    })
}

#[uniffi::export]
impl Nucleo {
    /// **La foto `ruta` (de este aparato) que aun no esta**: su previa y
    /// cuanto ha llegado. Con `pedir`, ademas, que la sincronizacion la
    /// pase delante. `None` si no hay nada de ella (o no es de un chat).
    pub fn archivo_llegando(&self, ruta: String, pedir: bool) -> Option<ArchivoLlegando> {
        let raiz = self.ruta();
        // Lo normal: nada a medias; no se busca su ruta portatil.
        if !en_pantalla::hay_algo(raiz) {
            return None;
        }
        let portatil = vista::portatil_de_ruta(raiz, Path::new(&ruta))?;
        let rel = en_pantalla::rel_de_portatil(&portatil)?;
        de(if pedir { en_pantalla::pedir(raiz, rel) } else { en_pantalla::mirar(raiz, rel) })
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_nada_a_medias_no_hay_nada_que_ensenar() {
        let raiz = std::env::temp_dir().join(format!("pixpin-llegando-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let n = Nucleo::abrir(raiz.to_string_lossy().into_owned(), "Mac de prueba".into()).unwrap();
        assert!(n.archivo_llegando(raiz.join("x.jpg").to_string_lossy().into_owned(), true).is_none());
        assert!(de(en_pantalla::Llegando::default()).is_none());
        let l = de(en_pantalla::Llegando { previa: Some(vec![1, 2]), hueco: None }).unwrap();
        assert_eq!((l.previa.len(), l.fraccion), (2, -1.0));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
