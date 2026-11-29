//! **Un conector**: un servidor MCP remoto que el usuario anadio en Ajustes
//! › Asistente › Conectores (Android `Conector`, `751dab1a`).
//!
//! - `auth`: sin nada, una cabecera con token (`cabecera`, de fabrica
//!   `Authorization`) u OAuth. **El secreto no esta aqui**: va cifrado
//!   aparte (en Windows, con DPAPI, como la clave de Soniox).
//! - `herramientas`: las de su ultimo `tools/list`; `apagadas`, las que el
//!   usuario quito (las nuevas llegan encendidas, y todas las que no solo
//!   leen se confirman antes).
//! - `client_id`: el de OAuth puesto a mano, para los servidores que no
//!   dejan registrarse solo.

use std::collections::BTreeSet;

use serde_json::{Value, json};

use super::cliente::{Credencial, HerramientaMcp};

/// Como entra.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    Ninguna,
    Cabecera,
    OAuth,
}

impl Auth {
    pub const TODAS: [Auth; 3] = [Auth::Ninguna, Auth::OAuth, Auth::Cabecera];

    /// Como se guarda (lo mismo que Android).
    pub fn nombre(self) -> &'static str {
        match self {
            Auth::Ninguna => "NINGUNA",
            Auth::Cabecera => "CABECERA",
            Auth::OAuth => "OAUTH",
        }
    }

    pub fn de(t: &str) -> Auth {
        match t {
            "CABECERA" => Auth::Cabecera,
            "OAUTH" => Auth::OAuth,
            _ => Auth::Ninguna,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Conector {
    pub id: String,
    pub nombre: String,
    pub url: String,
    pub auth: Auth,
    pub cabecera: String,
    pub client_id: Option<String>,
    pub herramientas: Vec<HerramientaMcp>,
    pub apagadas: BTreeSet<String>,
    /// Cuando se probo por ultima vez (ms).
    pub probado: i64,
}

impl Conector {
    pub fn nuevo(id: &str, nombre: &str, url: &str) -> Conector {
        Conector {
            id: id.to_string(),
            nombre: nombre.to_string(),
            url: url.trim().to_string(),
            auth: Auth::Ninguna,
            cabecera: "Authorization".into(),
            client_id: None,
            herramientas: Vec::new(),
            apagadas: BTreeSet::new(),
            probado: 0,
        }
    }

    /// Las encendidas.
    pub fn activas(&self) -> impl Iterator<Item = &HerramientaMcp> {
        self.herramientas
            .iter()
            .filter(|h| !self.apagadas.contains(&h.nombre))
    }

    pub fn json(&self) -> Value {
        let herramientas: Vec<Value> = self
            .herramientas
            .iter()
            .map(|h| {
                let mut o = json!({
                    "nombre": h.nombre, "descripcion": h.descripcion, "esquema": h.esquema,
                    "cabeceras": h.cabeceras.iter().map(|(c, n)| json!({"camino": c, "cabecera": n})).collect::<Vec<_>>(),
                });
                if let Some(t) = &h.titulo {
                    o["titulo"] = json!(t);
                }
                if let Some(s) = h.solo_lee {
                    o["soloLee"] = json!(s);
                }
                if let Some(d) = h.destructiva {
                    o["destructiva"] = json!(d);
                }
                o
            })
            .collect();
        let mut o = json!({
            "id": self.id, "nombre": self.nombre, "url": self.url, "auth": self.auth.nombre(),
            "cabecera": self.cabecera, "probado": self.probado,
            "apagadas": self.apagadas, "herramientas": herramientas,
        });
        if let Some(c) = &self.client_id {
            o["clientId"] = json!(c);
        }
        o
    }

    pub fn de(o: &Value) -> Option<Conector> {
        let s = |o: &Value, k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        let herramientas = o
            .get("herramientas")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|h| {
                        Some(HerramientaMcp {
                            nombre: s(h, "nombre")?,
                            titulo: s(h, "titulo"),
                            descripcion: s(h, "descripcion").unwrap_or_default(),
                            esquema: h
                                .get("esquema")
                                .filter(|e| e.is_object())
                                .cloned()
                                .unwrap_or_else(|| json!({})),
                            solo_lee: h.get("soloLee").and_then(Value::as_bool),
                            destructiva: h.get("destructiva").and_then(Value::as_bool),
                            cabeceras: h
                                .get("cabeceras")
                                .and_then(Value::as_array)
                                .map(|cs| {
                                    cs.iter()
                                        .filter_map(|c| {
                                            let camino = c
                                                .get("camino")?
                                                .as_array()?
                                                .iter()
                                                .filter_map(Value::as_str)
                                                .map(str::to_string)
                                                .collect();
                                            Some((camino, s(c, "cabecera")?))
                                        })
                                        .collect()
                                })
                                .unwrap_or_default(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        Some(Conector {
            id: s(o, "id")?,
            nombre: s(o, "nombre")?,
            url: s(o, "url")?,
            auth: Auth::de(&s(o, "auth").unwrap_or_default()),
            cabecera: s(o, "cabecera").unwrap_or_else(|| "Authorization".into()),
            client_id: s(o, "clientId"),
            herramientas,
            apagadas: o
                .get("apagadas")
                .and_then(Value::as_array)
                .map(|a| {
                    a.iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default(),
            probado: o.get("probado").and_then(Value::as_i64).unwrap_or(0),
        })
    }
}

/// La lista entera, para su fichero.
pub fn lista_a_json(l: &[Conector]) -> String {
    Value::Array(l.iter().map(Conector::json).collect()).to_string()
}

/// La lista de su fichero (lo roto se deja fuera).
pub fn lista_de_json(t: &str) -> Vec<Conector> {
    serde_json::from_str::<Value>(t)
        .ok()
        .and_then(|v| {
            v.as_array()
                .map(|a| a.iter().filter_map(Conector::de).collect())
        })
        .unwrap_or_default()
}

/// **`Authorization` con un token suelto lleva `Bearer` delante** (si el
/// usuario no puso ya el esquema).
pub fn valor_de_cabecera(cabecera: &str, token: &str) -> Credencial {
    let t = token.trim();
    let cabecera = cabecera.trim();
    let valor = if cabecera.eq_ignore_ascii_case("Authorization") && !t.contains(' ') {
        format!("Bearer {t}")
    } else {
        t.to_string()
    };
    Credencial {
        cabecera: if cabecera.is_empty() {
            "Authorization".into()
        } else {
            cabecera.to_string()
        },
        valor,
    }
}

/// **Lo escrito en la caja del token**: el token suelto (va en
/// `Authorization`) o `Cabecera: valor` (`X-Api-Key: abc`). Da la cabecera y
/// el token.
pub fn cabecera_y_token(escrito: &str) -> (String, String) {
    let t = escrito.trim();
    if let Some((k, v)) = t.split_once(": ") {
        let k = k.trim();
        let es_nombre = !k.is_empty()
            && k.len() <= 64
            && k.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if es_nombre && !v.trim().is_empty() {
            return (k.to_string(), v.trim().to_string());
        }
    }
    ("Authorization".into(), t.to_string())
}

/// **Un nombre para un conector** sacado de su direccion
/// (`https://mcp.notion.com/mcp` → «Notion»), para no pedirlo: se puede
/// cambiar escribiendo `Nombre https://…`.
pub fn nombre_de(url: &str) -> String {
    let Some(u) = super::url::Url::leer(url) else {
        return "Conector".into();
    };
    let partes: Vec<&str> = u
        .anfitrion
        .split('.')
        .filter(|p| !p.is_empty() && !matches!(*p, "www" | "mcp" | "api" | "app"))
        .collect();
    let base = match partes.len() {
        0 => u.anfitrion.as_str(),
        1 => partes[0],
        // El dominio sin su terminacion: notion.com → notion.
        n => partes[n - 2],
    };
    let mut c = base.chars();
    match c.next() {
        Some(p) => p.to_uppercase().collect::<String>() + c.as_str(),
        None => "Conector".into(),
    }
}

/// Lo escrito en «Añadir conector»: `https://…` o `Nombre https://…`. Da el
/// nombre y la direccion (`None` si no hay direccion).
pub fn nombre_y_url(escrito: &str) -> Option<(String, String)> {
    let t = escrito.trim();
    let i = t.to_ascii_lowercase().find("http")?;
    let (nombre, url) = t.split_at(i);
    let url = url.split_whitespace().next()?.to_string();
    let nombre = nombre.trim();
    Some((
        if nombre.is_empty() {
            nombre_de(&url)
        } else {
            nombre.to_string()
        },
        url,
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_guarda_y_se_lee_igual() {
        let mut c = Conector::nuevo("c1", "Notion", "https://n.example/mcp");
        c.auth = Auth::OAuth;
        c.client_id = Some("abc".into());
        c.apagadas.insert("b".into());
        c.herramientas = vec![HerramientaMcp {
            nombre: "b".into(),
            titulo: Some("Borrar".into()),
            descripcion: "Borra.".into(),
            esquema: json!({"type": "object"}),
            solo_lee: Some(false),
            destructiva: Some(true),
            cabeceras: vec![(vec!["r".into()], "R".into())],
        }];
        assert_eq!(Conector::de(&c.json()), Some(c.clone()));
        assert_eq!(c.activas().count(), 0);
        assert_eq!(
            lista_de_json(&lista_a_json(std::slice::from_ref(&c))),
            vec![c]
        );
        assert!(lista_de_json("roto").is_empty());
    }

    #[test]
    fn la_cabecera_del_token() {
        assert_eq!(valor_de_cabecera("Authorization", "x").valor, "Bearer x");
        assert_eq!(
            valor_de_cabecera("Authorization", "Token abc").valor,
            "Token abc"
        );
        assert_eq!(valor_de_cabecera("X-Api-Key", "abc").valor, "abc");
        assert_eq!(
            cabecera_y_token("X-Api-Key: abc"),
            ("X-Api-Key".to_string(), "abc".to_string())
        );
        assert_eq!(
            cabecera_y_token(" tok:123 "),
            ("Authorization".to_string(), "tok:123".to_string())
        );
        assert_eq!(
            cabecera_y_token("Bearer abc"),
            ("Authorization".to_string(), "Bearer abc".to_string())
        );
    }

    #[test]
    fn el_nombre_sale_de_la_direccion() {
        assert_eq!(nombre_de("https://mcp.notion.com/mcp"), "Notion");
        assert_eq!(
            nombre_de("https://api.githubcopilot.com/mcp/"),
            "Githubcopilot"
        );
        assert_eq!(nombre_de("https://localhost:3000/mcp"), "Localhost");
        assert_eq!(
            nombre_y_url("Mi Drive https://drive.example.com/mcp"),
            Some(("Mi Drive".into(), "https://drive.example.com/mcp".into()))
        );
        assert_eq!(
            nombre_y_url("https://mcp.linear.app/mcp"),
            Some(("Linear".into(), "https://mcp.linear.app/mcp".into()))
        );
        assert_eq!(nombre_y_url("sin direccion"), None);
    }
}
