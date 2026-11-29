//! **Las direcciones de los conectores**, partidas a mano (sin un crate de
//! URL): lo justo para el cliente MCP y su OAuth. Solo `https://` y
//! `http://`; con usuario y contrasena dentro (`https://a@b/`), no vale (es
//! un truco para enganar a la vista).

/// Una direccion partida. `ruta` y `consulta` van tal cual (ya
/// codificadas).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Url {
    /// En minusculas: `https` o `http`.
    pub esquema: String,
    /// En minusculas.
    pub anfitrion: String,
    /// Solo si se escribio.
    pub puerto: Option<u16>,
    /// Empieza por `/` o esta vacia.
    pub ruta: String,
    pub consulta: Option<String>,
}

/// Los anfitriones de este equipo (las pruebas; la vuelta del OAuth).
pub const LOCALES: [&str; 2] = ["localhost", "127.0.0.1"];

impl Url {
    /// **Parte** `esquema://anfitrion[:puerto][/ruta][?consulta][#…]`.
    pub fn leer(t: &str) -> Option<Url> {
        let t = t.trim();
        let (esquema, resto) = t.split_once("://")?;
        let esquema = esquema.to_ascii_lowercase();
        if esquema != "https" && esquema != "http" {
            return None;
        }
        let resto = resto.split('#').next().unwrap_or_default();
        let fin = resto.find(['/', '?']).unwrap_or(resto.len());
        let (autoridad, cola) = resto.split_at(fin);
        if autoridad.contains('@') || autoridad.is_empty() {
            return None;
        }
        let (anfitrion, puerto) = if let Some(r) = autoridad.strip_prefix('[') {
            // IPv6: [::1]:8080
            let (h, p) = r.split_once(']')?;
            let p = match p.strip_prefix(':') {
                Some(p) => Some(p.parse::<u16>().ok()?),
                None if p.is_empty() => None,
                None => return None,
            };
            (format!("[{}]", h.to_ascii_lowercase()), p)
        } else {
            match autoridad.rsplit_once(':') {
                Some((h, p)) => (h.to_ascii_lowercase(), Some(p.parse::<u16>().ok()?)),
                None => (autoridad.to_ascii_lowercase(), None),
            }
        };
        if anfitrion.is_empty()
            || anfitrion
                .chars()
                .any(|c| c.is_whitespace() || c.is_control() || c == '\\')
        {
            return None;
        }
        let (ruta, consulta) = match cola.split_once('?') {
            Some((r, q)) => (r.to_string(), Some(q.to_string())),
            None => (cola.to_string(), None),
        };
        if ruta.chars().any(|c| c.is_whitespace() || c.is_control()) {
            return None;
        }
        Some(Url {
            esquema,
            anfitrion,
            puerto,
            ruta,
            consulta: consulta.filter(|q| !q.is_empty()),
        })
    }

    pub fn segura(&self) -> bool {
        self.esquema == "https"
    }

    /// Si es de este equipo (`localhost`, `127.0.0.1`).
    pub fn local(&self) -> bool {
        LOCALES.contains(&self.anfitrion.as_str())
    }

    fn puerto_de_fabrica(&self) -> u16 {
        if self.segura() { 443 } else { 80 }
    }

    /// `esquema://anfitrion[:puerto]`, sin el puerto si es el de siempre.
    pub fn origen(&self) -> String {
        match self.puerto {
            Some(p) if p != self.puerto_de_fabrica() => {
                format!("{}://{}:{p}", self.esquema, self.anfitrion)
            }
            _ => format!("{}://{}", self.esquema, self.anfitrion),
        }
    }

    /// El origen con otra ruta (sin consulta).
    pub fn con_ruta(&self, ruta: &str) -> String {
        format!("{}{ruta}", self.origen())
    }
}

/// Si `t` es una direccion que puede llevar un secreto: `https://`, o
/// `http://` solo hacia este equipo.
pub fn segura(t: &str) -> bool {
    Url::leer(t).is_some_and(|u| u.segura() || u.local())
}

/// **Escapa** para una consulta o un formulario (RFC 3986: lo que no es
/// letra, cifra o `-._~`, en `%XX`).
pub fn escapar(s: &str) -> String {
    let mut o = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{b:02X}"));
        }
    }
    o
}

/// Deshace [`escapar`] (y `+` como espacio, el de los formularios).
pub fn desescapar(s: &str) -> String {
    let b = s.as_bytes();
    let mut o = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'+' {
            o.push(b' ');
        } else if b[i] == b'%'
            && let Some(x) = b
                .get(i + 1..i + 3)
                .and_then(|h| std::str::from_utf8(h).ok())
                .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            o.push(x);
            i += 3;
            continue;
        } else {
            o.push(b[i]);
        }
        i += 1;
    }
    String::from_utf8_lossy(&o).into_owned()
}

/// `a=1&b=2`, escapado.
pub fn formulario(pares: &[(&str, &str)]) -> String {
    pares
        .iter()
        .map(|(k, v)| format!("{}={}", escapar(k), escapar(v)))
        .collect::<Vec<_>>()
        .join("&")
}

/// Los pares de una consulta (`a=1&b=2`), desescapados.
pub fn consulta(q: &str) -> Vec<(String, String)> {
    q.split('&')
        .filter(|p| !p.is_empty())
        .map(|p| {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            (desescapar(k), desescapar(v))
        })
        .collect()
}

/// El valor de `k` en unos pares.
pub fn valor<'a>(pares: &'a [(String, String)], k: &str) -> Option<&'a str> {
    pares.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str())
}

/// `base` con mas parametros en la consulta.
pub fn con_parametros(base: &str, pares: &[(&str, &str)]) -> String {
    let sep = if base.contains('?') { '&' } else { '?' };
    format!("{base}{sep}{}", formulario(pares))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn partir_direcciones() {
        let u = Url::leer("HTTPS://MCP.example.com:443/mcp/?a=1#x").unwrap();
        assert_eq!(u.esquema, "https");
        assert_eq!(u.anfitrion, "mcp.example.com");
        assert_eq!(u.puerto, Some(443));
        assert_eq!(u.ruta, "/mcp/");
        assert_eq!(u.consulta.as_deref(), Some("a=1"));
        assert_eq!(u.origen(), "https://mcp.example.com");
        assert_eq!(
            Url::leer("http://127.0.0.1:5000").unwrap().origen(),
            "http://127.0.0.1:5000"
        );
        assert!(Url::leer("ftp://x/").is_none());
        assert!(Url::leer("https://usuario@malo.example/").is_none());
        assert!(Url::leer("https:///a").is_none());
        assert!(segura("https://a.example/mcp"));
        assert!(segura("http://localhost:1/mcp"));
        assert!(!segura("http://a.example/mcp"));
    }

    #[test]
    fn escapar_y_leer_una_consulta() {
        let f = formulario(&[("redirect_uri", "http://127.0.0.1:5/"), ("q", "a b+ñ")]);
        assert_eq!(
            f,
            "redirect_uri=http%3A%2F%2F127.0.0.1%3A5%2F&q=a%20b%2B%C3%B1"
        );
        let p = consulta(&f);
        assert_eq!(valor(&p, "redirect_uri"), Some("http://127.0.0.1:5/"));
        assert_eq!(valor(&p, "q"), Some("a b+ñ"));
        assert_eq!(desescapar("100%"), "100%");
        assert_eq!(desescapar("a+b%2"), "a b%2");
    }
}
