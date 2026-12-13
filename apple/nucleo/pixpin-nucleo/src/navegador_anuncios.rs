//! **Sin anuncios en el navegador** (Windows 0b005076, Android 0.282:
//! `pindesk_navegar::anuncios`). WebKit no deja contestar cada peticion como
//! el WebView2; en el Mac la lista propia va como **reglas de bloqueo de
//! contenido** (`WKContentRuleList`): lo de terceros de esos dominios no se
//! carga, nunca la pagina ni lo del propio sitio, y los sitios con los
//! anuncios permitidos van en `unless-top-url`. Lo permitido se recuerda en
//! `navegador-anuncios.json`. Ademas los guiones de los huecos y de YouTube,
//! y el aviso del inicio de sesion de Google.

use std::path::{Path, PathBuf};

use pindesk_navegar::anuncios::{self, Anuncios};

use crate::Nucleo;

const FICHERO: &str = "navegador-anuncios.json";
const LISTA: &str = include_str!("../../pindesk-navegar/src/datos/anuncios.txt");

fn fichero(raiz: &Path) -> PathBuf {
    raiz.join(FICHERO)
}

fn leer(raiz: &Path) -> Anuncios {
    std::fs::read_to_string(fichero(raiz)).map(|t| Anuncios::de_json(&t)).unwrap_or_default()
}

fn escapar(d: &str) -> String {
    d.chars()
        .flat_map(|c| if c.is_ascii_alphanumeric() || c == '-' { vec![c] } else { vec!['\\', c] })
        .collect()
}

/// Las reglas de WebKit para `a` (vacias, `[]`, si esta apagado).
pub fn reglas(a: &Anuncios) -> String {
    if !a.encendido {
        return "[]".into();
    }
    let permitidos: Vec<String> = a
        .permitidos
        .iter()
        .map(|s| format!("^https?://([^/]*\\.)?{}[:/]", escapar(s)))
        .collect();
    let reglas: Vec<serde_json::Value> = anuncios::leer(LISTA)
        .iter()
        .map(|d| {
            let mut trigger = serde_json::json!({
                "url-filter": format!("^https?://([^/]*\\.)?{}[:/]", escapar(d)),
                "load-type": ["third-party"],
            });
            if !permitidos.is_empty() {
                trigger["unless-top-url"] = serde_json::json!(permitidos);
            }
            serde_json::json!({"trigger": trigger, "action": {"type": "block"}})
        })
        .collect();
    serde_json::Value::Array(reglas).to_string()
}

#[uniffi::export]
impl Nucleo {
    /// Las reglas de bloqueo para `WKContentRuleListStore` (JSON).
    pub fn anuncios_reglas(&self) -> String {
        reglas(&leer(self.ruta()))
    }

    /// Si en `dominio` se quitan los anuncios (el ojo de la barra).
    pub fn anuncios_activos_en(&self, dominio: String) -> bool {
        leer(self.ruta()).activo_en(&dominio)
    }

    /// **El ojo**: permite o vuelve a quitar los anuncios en `dominio` y lo
    /// recuerda. Da si quedan quitados.
    pub fn anuncios_cambiar(&self, dominio: String) -> bool {
        let raiz = self.ruta();
        let mut a = leer(raiz);
        let quitados = a.cambiar(&dominio);
        let _ = pindesk_sistema::duradero::escribir(&fichero(raiz), a.a_json().as_bytes());
        quitados
    }

    /// Los guiones que van en una pagina de `dominio` ya cargada (los huecos
    /// de los anuncios y, en YouTube, saltarlos).
    pub fn anuncios_guiones(&self, dominio: String) -> Vec<String> {
        leer(self.ruta()).guiones(&dominio).into_iter().map(str::to_string).collect()
    }
}

/// Si `url` es el inicio de sesion de Google (que puede no dejar entrar en
/// una vista web: se avisa).
#[uniffi::export]
pub fn es_login_de_google(url: String) -> bool {
    anuncios::es_login_de_google(&url)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_reglas_salen_de_la_lista_y_respetan_lo_permitido() {
        let mut a = Anuncios::default();
        let r: serde_json::Value = serde_json::from_str(&reglas(&a)).unwrap();
        let n = r.as_array().unwrap().len();
        assert!(n > 10, "la lista propia");
        assert!(r[0]["trigger"].get("unless-top-url").is_none());
        assert!(!a.cambiar("www.ejemplo.com"));
        let r: serde_json::Value = serde_json::from_str(&reglas(&a)).unwrap();
        assert_eq!(r.as_array().unwrap().len(), n);
        assert!(r[0]["trigger"]["unless-top-url"][0].as_str().unwrap().contains("ejemplo\\.com"));
        a.encendido = false;
        assert_eq!(reglas(&a), "[]");
        assert!(es_login_de_google("https://accounts.google.com/signin".into()));
        assert!(!es_login_de_google("https://accounts.google.com.ejemplo.org/".into()));
    }

    #[test]
    fn lo_permitido_se_recuerda() {
        let raiz = std::env::temp_dir().join(format!("pixpin-anuncios-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&raiz);
        std::fs::create_dir_all(&raiz).unwrap();
        let n = Nucleo::abrir(raiz.to_string_lossy().into_owned(), "Mac de prueba".into()).unwrap();
        assert!(n.anuncios_activos_en("ejemplo.com".into()));
        assert!(!n.anuncios_cambiar("ejemplo.com".into()));
        assert!(!n.anuncios_activos_en("www.ejemplo.com".into()));
        assert!(n.anuncios_guiones("ejemplo.com".into()).is_empty());
        assert!(!n.anuncios_guiones("youtube.com".into()).is_empty());
        assert!(n.anuncios_cambiar("ejemplo.com".into()));
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
