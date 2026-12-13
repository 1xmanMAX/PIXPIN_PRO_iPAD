//! **El microfono por sitio y las ventanas de inicio de sesion propias**
//! (Windows befd6f7d, Android ee125307: `pindesk_navegar::permisos`). Una
//! pagina que pide el microfono (su modo de voz) se pregunta una vez por
//! sitio; el si se recuerda en `navegador-microfono.json` (el no, solo en
//! esta sesion), y con el agente navegando, nunca. La emergente de un
//! `window.open` con medidas pedida con un toque (la de «Continuar con
//! Google») va a su propia ventana.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use pindesk_navegar::permisos::{self, Micro, Microfono};

use crate::Nucleo;

const FICHERO: &str = "navegador-microfono.json";

/// Lo decidido en esta sesion (con los «no», que no se guardan).
static MICRO: Mutex<Option<Microfono>> = Mutex::new(None);

fn fichero(raiz: &Path) -> PathBuf {
    raiz.join(FICHERO)
}

fn con_micro<T>(raiz: &Path, f: impl FnOnce(&mut Microfono) -> T) -> T {
    let mut g = MICRO.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(|| {
        std::fs::read_to_string(fichero(raiz)).map(|t| Microfono::de_json(&t)).unwrap_or_default()
    });
    f(m)
}

/// Las medidas de una ventana propia.
#[derive(Debug, Clone, Copy, uniffi::Record)]
pub struct MedidasDeVentana {
    pub ancho: u32,
    pub alto: u32,
}

#[uniffi::export]
impl Nucleo {
    /// **La pagina `url` pide el microfono**: `conceder`, `negar` o
    /// `preguntar` (entonces [`Nucleo::microfono_responder`]).
    pub fn microfono_decidir(&self, url: String, agente: bool) -> String {
        let sitio = permisos::sitio(&url);
        match con_micro(self.ruta(), |m| m.decidir(&sitio, agente)) {
            Micro::Conceder => "conceder",
            Micro::Negar => "negar",
            Micro::Preguntar => "preguntar",
        }
        .into()
    }

    /// Lo que dijo el usuario; el si se recuerda.
    pub fn microfono_responder(&self, url: String, si: bool) {
        let sitio = permisos::sitio(&url);
        let raiz = self.ruta();
        if let Some(json) = con_micro(raiz, |m| m.responder(&sitio, si).then(|| m.a_json())) {
            let _ = pindesk_sistema::duradero::escribir(&fichero(raiz), json.as_bytes());
        }
    }
}

/// El nombre del sitio para la pregunta (`{ $sitio }`).
#[uniffi::export]
pub fn sitio_para_preguntar(url: String) -> String {
    pindesk_navegar::instantanea::dominio_de(&permisos::sitio(&url))
}

/// Si la emergente va a una ventana propia.
#[uniffi::export]
pub fn emergente_en_ventana_propia(url: String, toque: bool, con_medidas: bool, agente: bool) -> bool {
    permisos::ventana_propia(&url, toque, con_medidas, agente)
}

/// Las medidas de la ventana propia (las pedidas, acotadas).
#[uniffi::export]
pub fn medidas_de_ventana_propia(ancho: Option<u32>, alto: Option<u32>) -> MedidasDeVentana {
    let (ancho, alto) = permisos::medidas_de_la_ventana(ancho.zip(alto));
    MedidasDeVentana { ancho, alto }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_micro_se_recuerda_por_sitio() {
        let dir = std::env::temp_dir().join(format!("pixpin-micro-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let n = Nucleo::abrir(dir.to_string_lossy().into(), "Mac de prueba".into()).unwrap();
        *MICRO.lock().unwrap() = None;
        let u = "https://chat.example.com/a?x=1".to_string();
        assert_eq!(n.microfono_decidir(u.clone(), false), "preguntar");
        assert_eq!(n.microfono_decidir(u.clone(), true), "negar");
        n.microfono_responder(u.clone(), true);
        assert_eq!(n.microfono_decidir("https://chat.example.com/otra".into(), false), "conceder");
        assert!(std::fs::read_to_string(dir.join(FICHERO)).unwrap().contains("chat.example.com"));
        assert!(emergente_en_ventana_propia("https://accounts.example.com".into(), true, true, false));
        assert!(!emergente_en_ventana_propia("https://accounts.example.com".into(), true, false, false));
        let m = medidas_de_ventana_propia(Some(5000), Some(10));
        assert!(m.ancho <= 1200 && m.alto >= 420);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
