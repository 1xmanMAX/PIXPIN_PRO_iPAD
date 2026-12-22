//! **Lo que este equipo tiene danado y por eso no viaja**, para decirlo en
//! Sincronizar. Un archivo que se estropeo en el disco no se manda a nadie
//! (`ResumenesDeArchivos::danado`), y un chat con su `proyecto.json` ilegible
//! se queda aparte entero (`vista`): sin decirlo, faltaria sin mas.
//!
//! Es un estado y no un aviso: sale mientras siga danado y se va al
//! arreglarse, sin repetirse en cada vuelta.

use std::path::Path;

use crate::almacen::Indice;
use crate::cuaderno::Mensaje;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Danado {
    /// Un archivo, por su nombre, y el de su chat si se sabe.
    Archivo(String, Option<String>),
    /// El `proyecto.json` del chat de ese nombre.
    Chat(String),
}

/// Lo que hay danado ahora.
pub fn lista(raiz: &Path) -> Vec<Danado> {
    let indice = Indice::leer(raiz);
    let mut v: Vec<Danado> = crate::vista::fichas_danadas(raiz)
        .iter()
        .filter_map(|id| indice.buscar(id))
        .map(|f| Danado::Chat(f.nombre.clone()))
        .collect();
    let archivos = pindesk_sincro::resumenes::ResumenesDeArchivos::de(raiz).danados();
    v.extend(archivos.into_iter().map(|rel| {
        let chat = rel
            .strip_prefix("proyectos/")
            .and_then(|r| r.split('/').next())
            .and_then(|id| indice.buscar(id))
            .map(|f| f.nombre.clone());
        let nombre = crate::referencia_de_archivo::nombre_de(&Mensaje {
            ruta: Some(rel),
            ..Default::default()
        });
        Danado::Archivo(nombre, chat)
    }));
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::almacen::{self, Ficha};

    #[test]
    fn se_dice_mientras_siga_danado() {
        let raiz = std::env::temp_dir().join(format!("pindesk-danados-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        let f = Ficha::nueva("Obra Norte", 1, "PC01");
        Indice::anadir(&raiz, f.clone()).unwrap();
        let archivos = almacen::carpeta(&raiz, &f.id).join("archivos");
        std::fs::create_dir_all(&archivos).unwrap();
        let foto = archivos.join("foto.jpg");
        std::fs::write(&foto, vec![1u8; 90_000]).unwrap();
        assert!(lista(&raiz).is_empty());
        let r = pindesk_sincro::resumenes::ResumenesDeArchivos::de(&raiz);
        r.fingir_dano(&foto, &"0".repeat(64));
        r.verificar_muestra(8, u64::MAX, almacen_ms());
        let suyo = Danado::Archivo("foto.jpg".into(), Some("Obra Norte".into()));
        assert_eq!(lista(&raiz), std::slice::from_ref(&suyo));
        assert_eq!(lista(&raiz), [suyo], "el mismo, no otro mas");
        // Llega la copia buena.
        std::fs::remove_file(&foto).unwrap();
        std::fs::write(&foto, vec![2u8; 90_001]).unwrap();
        assert!(lista(&raiz).is_empty());
        // Y el chat entero.
        let p = almacen::carpeta(&raiz, &f.id).join("proyecto.json");
        std::fs::write(&p, b"\xff\xfe").unwrap();
        assert_eq!(lista(&raiz), [Danado::Chat("Obra Norte".into())]);
        std::fs::write(&p, b"{}").unwrap();
        assert!(lista(&raiz).is_empty());
        std::fs::remove_dir_all(&raiz).unwrap();
    }

    fn almacen_ms() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
    }
}
