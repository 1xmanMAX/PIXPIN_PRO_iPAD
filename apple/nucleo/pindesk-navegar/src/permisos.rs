//! **El micrófono y las ventanas de inicio de sesión** del navegador
//! (Android `AsistentesEnLaWeb`, ee125307 y 086aa6c4; el dueño: «que pueda
//! hablar con ChatGPT, DeepSeek, Qwen o Claude en el navegador, también con
//! la voz»). Las reglas, sin ventanas:
//!
//! - **Micrófono** ([`Microfono::decidir`]): se pregunta la primera vez por
//!   sitio y se recuerda el sí (en el disco); el no, solo hasta cerrar el
//!   navegador. Nunca mientras navega el agente. La cámara se niega siempre
//!   (eso lo hace el navegador).
//! - **Ventanas emergentes** ([`ventana_propia`]): el «Continuar con
//!   Microsoft / Apple…» de un inicio de sesión abre una ventana con medidas
//!   (`window.open(…, "width=…")`) que luego vuelve a su página y se cierra
//!   sola. Va a una ventana propia solo si la pidió un toque del usuario y no
//!   navega el agente; lo demás, en la misma vista, como siempre.
//!   Google no deja entrar dentro de una app: eso sigue con su aviso
//!   (`anuncios::es_login_de_google`).

use std::collections::BTreeSet;

use serde_json::{Value, json};

/// Qué hacer cuando una página pide el micrófono.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Micro {
    Conceder,
    Preguntar,
    Negar,
}

/// **Lo decidido sobre el micrófono**, por sitio.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Microfono {
    /// Los sitios a los que se dijo que sí (se guardan).
    pub permitidos: BTreeSet<String>,
    /// Los que se dijo que no en esta sesión (no se guardan).
    negados: BTreeSet<String>,
}

impl Microfono {
    /// **La decisión** para `sitio` ([`sitio`] de su dirección).
    pub fn decidir(&self, sitio: &str, agente: bool) -> Micro {
        if agente || sitio.is_empty() || self.negados.contains(sitio) {
            Micro::Negar
        } else if self.permitidos.contains(sitio) {
            Micro::Conceder
        } else {
            Micro::Preguntar
        }
    }

    /// Lo que dijo el usuario. Devuelve si hay que guardar.
    pub fn responder(&mut self, sitio: &str, si: bool) -> bool {
        if sitio.is_empty() {
            return false;
        }
        if si {
            self.negados.remove(sitio);
            self.permitidos.insert(sitio.to_string())
        } else {
            self.negados.insert(sitio.to_string());
            false
        }
    }

    pub fn de_json(t: &str) -> Microfono {
        let v: Value = serde_json::from_str(t).unwrap_or(Value::Null);
        let permitidos = v
            .get("permitidos")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(sitio)
                    .filter(|s| !s.is_empty())
                    .collect()
            })
            .unwrap_or_default();
        Microfono {
            permitidos,
            negados: BTreeSet::new(),
        }
    }

    pub fn a_json(&self) -> String {
        json!({ "permitidos": self.permitidos }).to_string()
    }
}

/// **El sitio** de una dirección: `https://servidor[:puerto]`, en
/// minúsculas; vacío si no es `http(s)`.
pub fn sitio(url: &str) -> String {
    let u = url.trim();
    let Some((esquema, resto)) = u.split_once("://") else {
        return String::new();
    };
    let esquema = esquema.to_ascii_lowercase();
    if esquema != "https" && esquema != "http" {
        return String::new();
    }
    let servidor = resto.split(['/', '?', '#']).next().unwrap_or("");
    let servidor = servidor.rsplit_once('@').map_or(servidor, |(_, s)| s);
    if servidor.is_empty() {
        return String::new();
    }
    format!("{esquema}://{}", servidor.to_ascii_lowercase())
}

/// **¿La ventana emergente va a una ventana propia?** Solo la de un
/// `window.open` con medidas (la de un inicio de sesión), pedida con un
/// toque del usuario y sin el agente navegando.
pub fn ventana_propia(url: &str, toque: bool, con_medidas: bool, agente: bool) -> bool {
    // `about:blank`: muchas la abren en blanco y luego le ponen la dirección.
    toque && con_medidas && !agente && (!sitio(url).is_empty() || url == "about:blank")
}

/// Las medidas de la ventana propia: las pedidas, entre un mínimo y un
/// máximo razonables (en píxeles lógicos).
pub fn medidas_de_la_ventana(pedidas: Option<(u32, u32)>) -> (u32, u32) {
    let (a, l) = pedidas.unwrap_or((520, 680));
    (a.clamp(360, 1200), l.clamp(420, 900))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn el_micro_se_pregunta_una_vez_por_sitio() {
        let mut m = Microfono::default();
        let chat = sitio("https://Chat.DeepSeek.com/a/chat?x=1");
        assert_eq!(chat, "https://chat.deepseek.com");
        assert_eq!(m.decidir(&chat, false), Micro::Preguntar);
        assert!(m.responder(&chat, true));
        assert_eq!(m.decidir(&chat, false), Micro::Conceder);
        // Con el agente navegando, nunca.
        assert_eq!(m.decidir(&chat, true), Micro::Negar);
        // El no se recuerda en la sesión, pero no se guarda.
        let otro = sitio("https://claude.ai/new");
        assert!(!m.responder(&otro, false));
        assert_eq!(m.decidir(&otro, false), Micro::Negar);
        let guardado = Microfono::de_json(&m.a_json());
        assert_eq!(guardado.decidir(&chat, false), Micro::Conceder);
        assert_eq!(guardado.decidir(&otro, false), Micro::Preguntar);
        // Lo que no es una web, no.
        assert_eq!(m.decidir(&sitio("file:///C:/a.html"), false), Micro::Negar);
        assert_eq!(Microfono::de_json("basura"), Microfono::default());
    }

    #[test]
    fn el_sitio_de_una_direccion() {
        assert_eq!(sitio("http://a.es:8080/x"), "http://a.es:8080");
        assert_eq!(sitio("https://usuario@b.es/"), "https://b.es");
        assert_eq!(sitio("javascript:alert(1)"), "");
        assert_eq!(sitio("https://"), "");
    }

    #[test]
    fn solo_las_emergentes_de_un_toque_van_a_su_ventana() {
        let login = "https://login.microsoftonline.com/common/oauth2";
        assert!(ventana_propia(login, true, true, false));
        assert!(!ventana_propia(login, false, true, false));
        assert!(!ventana_propia(login, true, false, false));
        assert!(!ventana_propia(login, true, true, true));
        assert!(ventana_propia("about:blank", true, true, false));
        assert!(!ventana_propia("file:///C:/x", true, true, false));
        assert_eq!(medidas_de_la_ventana(None), (520, 680));
        assert_eq!(medidas_de_la_ventana(Some((10, 5000))), (360, 900));
    }
}
