//! **El bloqueador de anuncios del navegador** (Android 0.282 `80168dd6`,
//! `BloqueoDeAnuncios`): encendido de serie, con su boton en la barra para
//! **permitir los anuncios en este sitio** (recordado por dominio).
//!
//! Tres capas, como en Android:
//! 1. **Por dominios** ([`Anuncios::bloquea`]): lo que la pagina pide a un
//!    dominio de anuncios o de rastreo de una **lista propia** y corta
//!    (`datos/anuncios.txt`, sin copiar listas publicas) se contesta vacio
//!    (204) en el WebView2 (`WebResourceRequested`), sin salir a la red.
//!    Nunca la pagina principal ni lo del propio sitio.
//! 2. **Huecos por CSS** ([`GUION_HUECOS`]): se esconden los marcos tipicos
//!    de AdSense y Ad Manager que quedan vacios.
//! 3. **YouTube** ([`GUION_YOUTUBE`]): sus anuncios vienen del mismo dominio
//!    que los videos; se pulsa «Omitir», se lleva al final el que no se
//!    puede omitir y se esconden banners y tarjetas. Si YouTube cambia sus
//!    clases deja de funcionar hasta ajustarlo; lo cosido en el video no se
//!    puede quitar.
//!
//! Y [`es_login_de_google`] (Android `086aa6c4`): el inicio de sesion de
//! Google, **solo** en `accounts.google.<pais>` exacto.

use std::collections::BTreeSet;

use crate::instantanea::dominio_de;

/// La lista propia, metida en el programa.
const LISTA: &str = include_str!("datos/anuncios.txt");

/// Lo de un dominio sin `www.`, en minusculas.
fn sitio(d: &str) -> String {
    let d = d.trim().trim_end_matches('.').to_lowercase();
    d.strip_prefix("www.").map(str::to_string).unwrap_or(d)
}

/// Las lineas de la lista: un dominio por linea; `#` es comentario.
pub fn leer(texto: &str) -> BTreeSet<String> {
    texto
        .lines()
        .map(|l| {
            l.split('#')
                .next()
                .unwrap_or("")
                .trim()
                .trim_start_matches('.')
                .to_lowercase()
        })
        .filter(|l| !l.is_empty() && l.contains('.') && !l.contains(' '))
        .collect()
}

/// Si `host` es de la lista o un subdominio de uno de ella.
pub fn en_la_lista(host: &str, lista: &BTreeSet<String>) -> bool {
    let mut h = host.trim().trim_end_matches('.').to_lowercase();
    loop {
        if lista.contains(&h) {
            return true;
        }
        let Some(i) = h.find('.') else { return false };
        if !h[i + 1..].contains('.') {
            return false;
        }
        h = h[i + 1..].to_string();
    }
}

/// **El bloqueador**: la lista, si esta encendido y los sitios con los
/// anuncios permitidos (en JSON en el disco).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Anuncios {
    pub encendido: bool,
    pub permitidos: BTreeSet<String>,
    lista: BTreeSet<String>,
}

impl Default for Anuncios {
    fn default() -> Anuncios {
        Anuncios {
            encendido: true,
            permitidos: BTreeSet::new(),
            lista: leer(LISTA),
        }
    }
}

impl Anuncios {
    /// **Si se bloquea** la peticion a `recurso` desde la pagina `pagina`.
    /// No: apagado, el sitio con los anuncios permitidos, la pagina misma
    /// (`principal`) o lo del propio sitio.
    pub fn bloquea(&self, recurso: &str, pagina: &str, principal: bool) -> bool {
        if !self.encendido || principal {
            return false;
        }
        let h = sitio(&dominio_de(recurso));
        if h.is_empty() {
            return false;
        }
        let s = sitio(&dominio_de(pagina));
        if !s.is_empty() {
            if self.permitidos.contains(&s) {
                return false;
            }
            if h == s || h.ends_with(&format!(".{s}")) {
                return false;
            }
        }
        en_la_lista(&h, &self.lista)
    }

    /// Si en `dominio` se quitan los anuncios.
    pub fn activo_en(&self, dominio: &str) -> bool {
        self.encendido && !self.permitidos.contains(&sitio(dominio))
    }

    /// **El boton**: permite o vuelve a quitar los anuncios en `dominio`.
    /// Da si quedan quitados.
    pub fn cambiar(&mut self, dominio: &str) -> bool {
        let s = sitio(dominio);
        if s.is_empty() {
            return self.encendido;
        }
        if !self.permitidos.remove(&s) {
            self.permitidos.insert(s.clone());
        }
        self.activo_en(&s)
    }

    /// Los guiones que van en una pagina de `dominio` ya cargada.
    pub fn guiones(&self, dominio: &str) -> Vec<&'static str> {
        if !self.activo_en(dominio) {
            return Vec::new();
        }
        let mut v = vec![GUION_HUECOS];
        if es_youtube(dominio) {
            v.push(GUION_YOUTUBE);
        }
        v
    }

    pub fn de_json(t: &str) -> Anuncios {
        let v = serde_json::from_str::<serde_json::Value>(t).unwrap_or_default();
        Anuncios {
            encendido: v
                .get("encendido")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(true),
            permitidos: v
                .get("permitidos")
                .and_then(serde_json::Value::as_array)
                .map(|a| a.iter().filter_map(|x| x.as_str()).map(sitio).collect())
                .unwrap_or_default(),
            ..Anuncios::default()
        }
    }

    pub fn a_json(&self) -> String {
        serde_json::json!({"encendido": self.encendido, "permitidos": self.permitidos}).to_string()
    }
}

/// Si `dominio` es YouTube.
pub fn es_youtube(dominio: &str) -> bool {
    let d = sitio(dominio);
    d == "youtube.com" || d.ends_with(".youtube.com")
}

/// **¿Es el inicio de sesion de Google?** Solo `accounts.google.com`,
/// `accounts.google.<pais>`, `accounts.google.co.<pais>` y
/// `accounts.google.com.<pais>`, por `https`: `accounts.google.com.ejemplo.org`
/// no lo es.
pub fn es_login_de_google(url: &str) -> bool {
    let u = url.trim().to_ascii_lowercase();
    let Some(resto) = u.strip_prefix("https://") else {
        return false;
    };
    let host = resto.split(['/', '?', '#']).next().unwrap_or("");
    let host = host.split(':').next().unwrap_or("");
    let Some(pais) = host.strip_prefix("accounts.google.") else {
        return false;
    };
    let dos = |p: &str| p.len() == 2 && p.bytes().all(|b| b.is_ascii_lowercase());
    pais == "com"
        || dos(pais)
        || pais.strip_prefix("co.").is_some_and(dos)
        || pais.strip_prefix("com.").is_some_and(dos)
}

/// Los huecos tipicos de anuncios, escondidos (selectores conservadores:
/// solo los de las redes de anuncios).
pub const GUION_HUECOS: &str = r#"(function(){
  if (document.getElementById('pd-sin-anuncios')) return;
  var s = document.createElement('style'); s.id = 'pd-sin-anuncios';
  s.textContent = 'ins.adsbygoogle,[id^="google_ads_iframe"],[id^="div-gpt-ad"],iframe[src*="doubleclick.net"],iframe[src*="googlesyndication.com"],iframe[src*="amazon-adsystem.com"],[data-ad-slot],[data-google-query-id]{display:none!important}';
  (document.head || document.documentElement).appendChild(s);
})();"#;

/// Lo que quita los anuncios puestos: el estilo de [`GUION_HUECOS`].
pub const GUION_QUITAR_HUECOS: &str =
    "(function(){var s=document.getElementById('pd-sin-anuncios');if(s)s.remove();})();";

/// YouTube: «Omitir» solo, el anuncio no omitible al final, y fuera banners
/// y tarjetas de anuncio.
pub const GUION_YOUTUBE: &str = r#"(function(){
  if (window.__pdYtSinAnuncios) return;
  Object.defineProperty(window, '__pdYtSinAnuncios', { value: true });
  var s = document.createElement('style');
  s.textContent = '.ytp-ad-overlay-container,.ytp-ad-image-overlay,ytd-ad-slot-renderer,ytd-promoted-sparkles-web-renderer,ytd-banner-promo-renderer,ytd-companion-slot-renderer,ytd-in-feed-ad-layout-renderer,ad-slot-renderer,#masthead-ad,#player-ads{display:none!important}';
  (document.head || document.documentElement).appendChild(s);
  setInterval(function(){
    try {
      var b = document.querySelector('.ytp-ad-skip-button,.ytp-ad-skip-button-modern,.ytp-skip-ad-button,.ytp-ad-skip-button-container button');
      if (b) b.click();
      var p = document.querySelector('.html5-video-player.ad-showing,.ad-showing');
      var v = document.querySelector('.html5-video-player video, video');
      if (p && v && isFinite(v.duration) && v.duration > 0 && v.currentTime < v.duration - 0.3) v.currentTime = v.duration - 0.1;
    } catch (e) {}
  }, 400);
})();"#;

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_lista_se_lee_con_sus_comentarios() {
        let l = leer("# nada\ndoubleclick.net\n  .criteo.com # redes\nno es\nlocalhost\n");
        assert_eq!(l.len(), 2);
        assert!(en_la_lista("stats.g.doubleclick.net", &l));
        assert!(en_la_lista("criteo.com", &l));
        // Caso negativo: un dominio que solo acaba igual no es subdominio.
        assert!(!en_la_lista("nodoubleclick.net", &l));
        assert!(!en_la_lista("net", &l));
        // La propia, metida en el programa.
        assert!(Anuncios::default().lista.contains("googlesyndication.com"));
    }

    #[test]
    fn bloquea_lo_de_fuera_y_nunca_la_pagina_ni_su_sitio() {
        let mut a = Anuncios::default();
        let p = "https://www.elpais.com/noticia";
        assert!(a.bloquea(
            "https://securepubads.g.doubleclick.net/tag/js/gpt.js",
            p,
            false
        ));
        // La pagina principal, lo del sitio y lo que no esta en la lista: no.
        assert!(!a.bloquea("https://ad.doubleclick.net/x", p, true));
        assert!(!a.bloquea("https://static.elpais.com/a.js", p, false));
        assert!(!a.bloquea("https://cdn.jsdelivr.net/x.js", p, false));
        // En el propio sitio de anuncios, lo suyo pasa.
        assert!(!a.bloquea(
            "https://www.criteo.com/logo.png",
            "https://criteo.com/",
            false
        ));
        // Permitidos en este sitio: pasan, y el boton los vuelve a quitar.
        assert!(!a.cambiar("www.elpais.com"));
        assert!(!a.bloquea("https://ad.doubleclick.net/x", p, false));
        assert!(a.guiones("elpais.com").is_empty());
        assert_eq!(
            Anuncios::de_json(&a.a_json()).permitidos,
            a.permitidos,
            "se recuerda"
        );
        assert!(a.cambiar("elpais.com"));
        assert!(a.bloquea("https://ad.doubleclick.net/x", p, false));
        // Apagado del todo: nada.
        a.encendido = false;
        assert!(!a.bloquea("https://ad.doubleclick.net/x", p, false));
    }

    #[test]
    fn youtube_lleva_su_guion() {
        let a = Anuncios::default();
        assert_eq!(a.guiones("www.youtube.com").len(), 2);
        assert_eq!(a.guiones("m.youtube.com").len(), 2);
        assert_eq!(a.guiones("elpais.com"), vec![GUION_HUECOS]);
        assert!(!es_youtube("notyoutube.com"));
        assert!(Anuncios::de_json("roto").encendido);
    }

    #[test]
    fn el_login_de_google_solo_en_su_dominio_exacto() {
        for u in [
            "https://accounts.google.com/signin/v2/identifier",
            "https://accounts.google.es/ServiceLogin",
            "https://accounts.google.co.uk/",
            "https://accounts.google.com.pe/o/oauth2/auth?x=1",
            "HTTPS://ACCOUNTS.GOOGLE.COM:443/",
        ] {
            assert!(es_login_de_google(u), "{u}");
        }
        // Casos negativos: dominios que lo imitan, http, otros de Google.
        for u in [
            "https://accounts.google.com.ejemplo.org/",
            "https://accounts.google.evil/",
            "https://accounts.googleusercontent.com/",
            "http://accounts.google.com/",
            "https://mail.google.com/",
            "https://ejemplo.org/?u=https://accounts.google.com/",
        ] {
            assert!(!es_login_de_google(u), "{u}");
        }
    }
}
