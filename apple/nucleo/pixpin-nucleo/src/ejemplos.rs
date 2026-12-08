//! **El chat «Ejemplos»** (Windows 2b6d7949 y e0dbf346, Android `39b7c616`
//! y `5ccc8c2d`): recien instalado, un chat aparte de «Mensajes guardados»
//! con un ejemplo de cada cosa que PinDesk abre (PDF, Word, Excel,
//! PowerPoint, Markdown, DXF, IFC, XER, audio, video y un lienzo), el saludo,
//! las tareas y una nota en el idioma de la app. La regla y lo de disco son
//! de `pindesk_proyecto::ejemplos`; aqui solo los ficheros (dentro de la
//! libreria, unos 490 KB, los mismos de Windows) y cuando toca.
//!
//! Tiene ids, aparato y hora fijos: no se duplica con lo que llega del movil.
//! Si se borra, no vuelve (la marca `ejemplos-creados` en la raiz).

use pindesk_proyecto::almacen::Indice;
use pindesk_proyecto::ejemplos;
use pindesk_store::{resolver_idioma, Catalogo, PreferenciaIdioma};

use crate::Nucleo;

/// Los ficheros, por su ruta dentro de `ejemplos/`.
macro_rules! ficheros {
    ($($ruta:literal),* $(,)?) => {
        &[$(($ruta, include_bytes!(concat!("../recursos/ejemplos/", $ruta)) as &[u8])),*]
    };
}

const FICHEROS: &[(&str, &[u8])] = ficheros![
    "comunes/melodia.m4a",
    "comunes/pindesk-promo.mp4",
    "es/apuntes.md",
    "es/carta.docx",
    "es/casita.dxf",
    "es/casita.ifc",
    "es/cronograma.xer",
    "es/guia-rapida.pdf",
    "es/lienzo.excalidraw",
    "es/presentacion.pptx",
    "es/presupuesto.xlsx",
    "en/apuntes.md",
    "en/carta.docx",
    "en/casita.dxf",
    "en/casita.ifc",
    "en/cronograma.xer",
    "en/guia-rapida.pdf",
    "en/lienzo.excalidraw",
    "en/presentacion.pptx",
    "en/presupuesto.xlsx",
];

fn leer(ruta: &str) -> Option<Vec<u8>> {
    FICHEROS
        .iter()
        .find(|(r, _)| *r == ruta)
        .map(|(_, b)| b.to_vec())
}

#[uniffi::export]
impl Nucleo {
    /// **Crea el chat «Ejemplos» si toca** y devuelve su id para abrirlo
    /// delante: la primera vez en este Mac y recien instalado (sin mas
    /// chats que «Mensajes guardados»; quien ya usaba PinDesk y se
    /// actualiza no se encuentra un chat nuevo). La cuenta es opcional
    /// (Windows 4af61b9c), asi que no hace falta haber entrado. `locale`:
    /// el idioma de la app (`es-ES`, `en_US`…). Trabajo de disco: fuera del
    /// hilo principal.
    pub fn crear_ejemplos(&self, locale: String) -> Option<String> {
        let raiz = self.ruta();
        let recien_instalada = Indice::leer_si_esta(raiz)
            .map(|i| i.proyectos.iter().filter(|f| !f.es_guardados()).count() == 0)
            .unwrap_or(false);
        if !ejemplos::abrir_al_arrancar(false, true, ejemplos::ya_creados(raiz), recien_instalada) {
            return None;
        }
        let idioma = resolver_idioma(&locale, PreferenciaIdioma::Sistema);
        let textos = Catalogo::nuevo(idioma);
        let t = |k: &str| textos.t(k);
        match ejemplos::crear(raiz, idioma.etiqueta(), &t, &leer, crate::ahora_ms()) {
            Ok(chat) => {
                self.vaciar_caches();
                chat
            }
            Err(e) => {
                eprintln!("ejemplos: no se pudieron crear: {e}");
                None
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn estan_todos_los_ficheros_y_se_crean_una_vez() {
        for idioma in ["es", "en"] {
            for a in ejemplos::ARCHIVOS {
                assert!(leer(&a.ruta(idioma)).is_some(), "falta {}", a.ruta(idioma));
            }
            assert!(leer(&format!("{idioma}/{}", ejemplos::LIENZO)).is_some());
        }
        let r = std::env::temp_dir().join(format!("pixpin-ejemplos-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&r);
        std::fs::create_dir_all(&r).unwrap();
        let n = Nucleo::abrir(r.display().to_string(), "Mac".into()).unwrap();
        let chat = n.crear_ejemplos("es-ES".into()).expect("recien instalado: se crea");
        assert_eq!(chat, ejemplos::CHAT);
        assert!(n.chats().unwrap().iter().any(|c| c.id == chat));
        // Caso negativo: la segunda vez (o si se borro) no se abre otra vez.
        assert_eq!(n.crear_ejemplos("es-ES".into()), None);
        let _ = std::fs::remove_dir_all(&r);
    }
}
