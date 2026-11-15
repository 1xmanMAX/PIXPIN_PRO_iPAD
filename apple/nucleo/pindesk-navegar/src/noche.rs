//! **Día y noche para las páginas web** (Android `NocheDeLaWeb`): la luna/sol
//! del navegador, **recordada por dominio**; sin elección, sigue el tema de
//! los visores. Dos capas en la ventana: el `prefers-color-scheme` del
//! WebView2 (las páginas con tema oscuro lo usan) y el guion nocturno
//! ([`crate::guion::NOCHE_ENCENDER`]) para las que no lo tienen.

use std::collections::BTreeMap;

/// Las elecciones por dominio (`true`: de noche), en JSON en el disco.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Noche {
    pub por_dominio: BTreeMap<String, bool>,
}

fn clave(d: &str) -> String {
    let d = d.trim().to_lowercase();
    d.strip_prefix("www.").map(str::to_string).unwrap_or(d)
}

impl Noche {
    /// Si `dominio` va de noche: lo elegido para él o, si no, el tema.
    pub fn de_noche(&self, dominio: &str, tema_oscuro: bool) -> bool {
        self.por_dominio
            .get(&clave(dominio))
            .copied()
            .unwrap_or(tema_oscuro)
    }

    /// **El botón**: cambia la de `dominio` y la recuerda (si vuelve a ser la
    /// del tema, se olvida). Da cómo queda.
    pub fn cambiar(&mut self, dominio: &str, tema_oscuro: bool) -> bool {
        let nueva = !self.de_noche(dominio, tema_oscuro);
        if nueva == tema_oscuro {
            self.por_dominio.remove(&clave(dominio));
        } else {
            self.por_dominio.insert(clave(dominio), nueva);
        }
        nueva
    }

    pub fn de_json(t: &str) -> Noche {
        let por_dominio = serde_json::from_str::<serde_json::Value>(t)
            .ok()
            .and_then(|v| v.as_object().cloned())
            .map(|o| {
                o.into_iter()
                    .filter_map(|(k, v)| v.as_bool().map(|b| (k, b)))
                    .collect()
            })
            .unwrap_or_default();
        Noche { por_dominio }
    }

    pub fn a_json(&self) -> String {
        serde_json::to_string(&self.por_dominio).unwrap_or_else(|_| "{}".into())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sigue_el_tema_y_recuerda_cada_dominio() {
        let mut n = Noche::default();
        assert!(n.de_noche("iberia.com", true));
        assert!(!n.de_noche("iberia.com", false));
        // De día en iberia aunque la app esté de noche; se recuerda (con www.).
        assert!(!n.cambiar("www.iberia.com", true));
        assert!(!n.de_noche("iberia.com", true));
        assert_eq!(n.a_json(), r#"{"iberia.com":false}"#);
        assert!(n.de_noche("vueling.com", true));
        // Volver a la del tema la olvida.
        assert!(n.cambiar("iberia.com", true));
        assert!(n.por_dominio.is_empty());
        assert_eq!(Noche::de_json("no es json"), Noche::default());
    }
}
