//! **Entrar en un conector con OAuth 2.1** (Android `OAuthMcp.kt`,
//! `751dab1a`; la autorizacion de MCP, revision 2026-07-28), como un cliente
//! nativo de escritorio:
//!
//! 1. **[`OAuthMcp::descubrir`]**: del 401 del servidor MCP
//!    (`WWW-Authenticate: Bearer resource_metadata=…, scope=…`) o, si no lo
//!    trae, de `/.well-known/oauth-protected-resource{ruta}` y luego de la
//!    raiz (RFC 9728), se sacan el servidor de autorizacion y los permisos;
//!    de el, sus metadatos (RFC 8414 y OpenID, en el orden de la
//!    especificacion), con su `issuer` comprobado.
//! 2. **[`OAuthMcp::registrar`]**: el `client_id` puesto a mano si lo hay;
//!    si no, el registro dinamico (RFC 7591, `native`, sin secreto) o, si el
//!    servidor acepta documentos de cliente (CIMD) y la app tiene uno
//!    publicado, ese.
//! 3. **[`OAuthMcp::empezar`]**: PKCE S256 (si el servidor no dice que lo
//!    acepta, no se sigue), `state` al azar y `resource` (RFC 8707). Se abre
//!    en el navegador y **vuelve a `http://127.0.0.1:<puerto>/`** (RFC 8252,
//!    lo de una app de escritorio; en Android era `pindesk://mcp-oauth`):
//!    [`Vuelta`].
//! 4. **[`OAuthMcp::terminar`]**: se comprueban `state` e `iss` (RFC 9207)
//!    **antes** de mandar el codigo; se cambia por el token con el
//!    `code_verifier` y el `resource`. [`OAuthMcp::refrescar`] usa el
//!    `refresh_token`.
//!
//! Nada de esto escribe tokens en registros: los fallos dicen que paso
//! fallo, no lo que se mando.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use base64::Engine as _;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::cliente::{Desafio, ErrorMcp, VERSION_MODERNA};
use super::transporte::{PeticionHttp, Transporte, leer_con_tope};
use super::url::{self, Url};

/// **El documento de cliente de PinDesk** (CIMD): una direccion https con
/// su JSON. `None` hasta publicarlo en el servidor de PinDesk
/// (`docs/mcp.md`); mientras, registro dinamico.
pub const CLIENTE_CIMD: Option<&str> = None;
/// Lo pendiente caduca a los 10 minutos.
pub const CADUCA_PENDIENTE_MS: i64 = 10 * 60_000;
/// Lo mas que se espera al usuario en el navegador.
pub const ESPERA: Duration = Duration::from_secs(5 * 60);
const MAX_METADATOS: usize = 256 * 1024;

/// Ms desde 1970.
pub fn ahora_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn error(t: &str) -> ErrorMcp {
    ErrorMcp::m(t)
}

/// Lo averiguado del servidor de autorizacion de un conector.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Descubierto {
    pub recurso: String,
    pub issuer: String,
    pub autorizacion: String,
    pub token: String,
    pub registro: Option<String>,
    pub acepta_cimd: bool,
    pub con_iss: bool,
    pub scope: Option<String>,
}

/// **Un inicio de sesion a medias** (hasta que vuelve el navegador): lo que
/// hace falta para comprobar y canjear.
#[derive(Clone, PartialEq, Eq)]
pub struct Pendiente {
    pub conector: String,
    pub state: String,
    pub verificador: String,
    pub issuer: String,
    pub con_iss: bool,
    pub token: String,
    pub client_id: String,
    pub recurso: String,
    pub scope: Option<String>,
    pub redireccion: String,
    pub creado: i64,
}

impl std::fmt::Debug for Pendiente {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Pendiente({})", self.conector)
    }
}

/// **Los tokens** de un conector (se guardan cifrados). `caduca` en ms (0:
/// no se sabe).
#[derive(Clone, PartialEq, Eq)]
pub struct Tokens {
    pub acceso: String,
    pub refresco: Option<String>,
    pub caduca: i64,
    pub token: String,
    pub client_id: String,
    pub recurso: String,
    pub issuer: String,
}

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tokens(•••)")
    }
}

impl Tokens {
    /// Si ya caduco (o le falta menos de un minuto).
    pub fn caducado(&self, ahora: i64) -> bool {
        self.caduca > 0 && ahora > self.caduca - 60_000
    }

    pub fn json(&self) -> String {
        let mut o = json!({
            "acceso": self.acceso, "caduca": self.caduca, "token": self.token,
            "clientId": self.client_id, "recurso": self.recurso, "issuer": self.issuer,
        });
        if let Some(r) = &self.refresco {
            o["refresco"] = json!(r);
        }
        o.to_string()
    }

    pub fn de(t: &str) -> Option<Tokens> {
        let o: Value = serde_json::from_str(t).ok()?;
        let s = |k: &str| o.get(k).and_then(Value::as_str).map(str::to_string);
        Some(Tokens {
            acceso: s("acceso")?,
            refresco: s("refresco"),
            caduca: o.get("caduca").and_then(Value::as_i64).unwrap_or(0),
            token: s("token")?,
            client_id: s("clientId")?,
            recurso: s("recurso")?,
            issuer: s("issuer").unwrap_or_default(),
        })
    }
}

type Azar = Box<dyn Fn(&mut [u8]) + Send + Sync>;

/// **El OAuth de los conectores**, con la red de la app y su generador
/// aleatorio (en Windows, BCrypt).
pub struct OAuthMcp {
    transporte: Arc<dyn Transporte>,
    azar: Azar,
}

impl OAuthMcp {
    pub fn nuevo(
        transporte: Arc<dyn Transporte>,
        azar: impl Fn(&mut [u8]) + Send + Sync + 'static,
    ) -> OAuthMcp {
        OAuthMcp {
            transporte,
            azar: Box::new(azar),
        }
    }

    // ------------------------------------------------------------ 1. descubrir

    pub fn descubrir(&self, url_mcp: &str, desafio: &Desafio) -> Result<Descubierto, ErrorMcp> {
        let recurso = canonica(url_mcp)?;
        let mcp =
            Url::leer(url_mcp).ok_or_else(|| error("la dirección del conector no es válida"))?;
        let mut candidatas: Vec<String> = Vec::new();
        if let Some(m) = desafio.metadatos.as_deref()
            && url::segura(m)
        {
            candidatas.push(m.trim().to_string());
        }
        let ruta = mcp.ruta.trim_end_matches('/');
        if !ruta.is_empty() {
            candidatas.push(mcp.con_ruta(&format!("/.well-known/oauth-protected-resource{ruta}")));
        }
        candidatas.push(mcp.con_ruta("/.well-known/oauth-protected-resource"));
        let prm = candidatas
            .iter()
            .find_map(|c| self.leer_json(c))
            .ok_or_else(|| {
                error("el servidor no dice dónde iniciar sesión (sin metadatos del recurso)")
            })?;
        // El recurso que dicen los metadatos tiene que ser este servidor (o
        // contenerlo): si no, son de otro.
        if let Some(r) = prm.get("resource").and_then(Value::as_str) {
            let vale = canonica(r)
                .map(|c| recurso == c || recurso.starts_with(&format!("{c}/")))
                .unwrap_or(false);
            if !vale {
                return Err(error("los metadatos son de otro servidor"));
            }
        }
        let issuer = prm
            .get("authorization_servers")
            .and_then(Value::as_array)
            .and_then(|a| a.first())
            .and_then(Value::as_str)
            .ok_or_else(|| error("el servidor no dice cuál es su servidor de autorización"))?
            .to_string();
        let meta = self.metadatos_de(&issuer)?;
        let metodos: Option<Vec<&str>> = meta
            .get("code_challenge_methods_supported")
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(Value::as_str).collect());
        // Sin PKCE S256 no se sigue (la especificacion: si no lo anuncia, el
        // cliente se niega).
        if !metodos.is_some_and(|m| m.contains(&"S256")) {
            return Err(error("el servidor de autorización no anuncia PKCE S256"));
        }
        let s = |k: &str| meta.get(k).and_then(Value::as_str).map(str::to_string);
        let scope = desafio
            .scope
            .clone()
            .filter(|s| !s.trim().is_empty())
            .or_else(|| {
                prm.get("scopes_supported")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .collect::<Vec<_>>()
                            .join(" ")
                    })
                    .filter(|s| !s.trim().is_empty())
            });
        let d = Descubierto {
            recurso,
            issuer,
            autorizacion: s("authorization_endpoint")
                .ok_or_else(|| error("falta authorization_endpoint"))?,
            token: s("token_endpoint").ok_or_else(|| error("falta token_endpoint"))?,
            registro: s("registration_endpoint"),
            acepta_cimd: meta
                .get("client_id_metadata_document_supported")
                .and_then(Value::as_bool)
                == Some(true),
            con_iss: meta
                .get("authorization_response_iss_parameter_supported")
                .and_then(Value::as_bool)
                == Some(true),
            scope,
        };
        seguro(&d.autorizacion)?;
        seguro(&d.token)?;
        Ok(d)
    }

    /// **Los metadatos del servidor de autorizacion**, en el orden de la
    /// especificacion, con el `issuer` comprobado.
    pub fn metadatos_de(&self, issuer: &str) -> Result<Value, ErrorMcp> {
        let u = Url::leer(issuer)
            .ok_or_else(|| error("el servidor de autorización no es una dirección"))?;
        seguro(issuer)?;
        let ruta = u.ruta.trim_end_matches('/');
        let candidatas = if ruta.is_empty() {
            vec![
                u.con_ruta("/.well-known/oauth-authorization-server"),
                u.con_ruta("/.well-known/openid-configuration"),
            ]
        } else {
            vec![
                u.con_ruta(&format!("/.well-known/oauth-authorization-server{ruta}")),
                u.con_ruta(&format!("/.well-known/openid-configuration{ruta}")),
                u.con_ruta(&format!("{ruta}/.well-known/openid-configuration")),
            ]
        };
        for c in candidatas {
            let Some(m) = self.leer_json(&c) else {
                continue;
            };
            // Tiene que ser identico (sin normalizar): si no, se descarta (un
            // ataque de mezcla).
            if m.get("issuer").and_then(Value::as_str) != Some(issuer) {
                return Err(error(
                    "los metadatos de autorización no son de ese servidor",
                ));
            }
            return Ok(m);
        }
        Err(error(
            "no se encontraron los metadatos del servidor de autorización",
        ))
    }

    // ------------------------------------------------------------ 2. registrar

    /// **El `client_id`**: el propio si lo hay; si no, registro dinamico
    /// con `redireccion`; si no, el documento de cliente (CIMD).
    pub fn registrar(
        &self,
        d: &Descubierto,
        propio: Option<&str>,
        cimd: Option<&str>,
        redireccion: &str,
    ) -> Result<String, ErrorMcp> {
        if let Some(p) = propio.map(str::trim).filter(|p| !p.is_empty()) {
            return Ok(p.to_string());
        }
        if let Some(reg) = &d.registro {
            seguro(reg)?;
            let mut cuerpo = json!({
                "client_name": "PinDesk",
                "redirect_uris": [redireccion],
                "grant_types": ["authorization_code", "refresh_token"],
                "response_types": ["code"],
                "token_endpoint_auth_method": "none",
                "application_type": "native",
            });
            if let Some(s) = &d.scope {
                cuerpo["scope"] = json!(s);
            }
            let p = PeticionHttp {
                metodo: "POST",
                url: reg.clone(),
                cabeceras: vec![
                    ("Content-Type".into(), "application/json".into()),
                    ("Accept".into(), "application/json".into()),
                ],
                cuerpo: cuerpo.to_string().into_bytes(),
            };
            let mut r = self
                .transporte
                .pedir(&p)
                .map_err(|_| error("no se pudo registrar la app en el servidor"))?;
            if r.bien()
                && let Some(b) = leer_con_tope(r.cuerpo.as_mut(), MAX_METADATOS)
                && let Ok(o) = serde_json::from_slice::<Value>(&b)
                && let Some(id) = o.get("client_id").and_then(Value::as_str)
            {
                return Ok(id.to_string());
            }
        }
        if d.acepta_cimd
            && let Some(c) = cimd
        {
            return Ok(c.to_string());
        }
        Err(error(
            "este servidor no deja registrar la app: pon un client_id a mano",
        ))
    }

    // ------------------------------------------------------------ 3. empezar

    /// **La direccion para el navegador** y lo que se guarda hasta que
    /// vuelve (a `redireccion`, la de la [`Vuelta`]).
    pub fn empezar(
        &self,
        conector: &str,
        d: &Descubierto,
        client_id: &str,
        redireccion: &str,
    ) -> (String, Pendiente) {
        let verificador = self.aleatorio(48);
        let state = self.aleatorio(24);
        let desafio = reto(&verificador);
        let mut pares = vec![
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", redireccion),
            ("code_challenge", desafio.as_str()),
            ("code_challenge_method", "S256"),
            ("state", state.as_str()),
            ("resource", d.recurso.as_str()),
        ];
        if let Some(s) = &d.scope {
            pares.push(("scope", s));
        }
        let u = url::con_parametros(&d.autorizacion, &pares);
        let p = Pendiente {
            conector: conector.to_string(),
            state,
            verificador,
            issuer: d.issuer.clone(),
            con_iss: d.con_iss,
            token: d.token.clone(),
            client_id: client_id.to_string(),
            recurso: d.recurso.clone(),
            scope: d.scope.clone(),
            redireccion: redireccion.to_string(),
            creado: ahora_ms(),
        };
        (u, p)
    }

    // ------------------------------------------------------------ 4. terminar y refrescar

    /// **Lo que trae la vuelta del navegador** (`parametros`, los de
    /// `http://127.0.0.1:<puerto>/?…`): se comprueban `state` e `iss` y se
    /// canjea el codigo.
    pub fn terminar(
        &self,
        p: &Pendiente,
        parametros: &[(String, String)],
    ) -> Result<Tokens, ErrorMcp> {
        if ahora_ms() - p.creado > CADUCA_PENDIENTE_MS {
            return Err(error(
                "el inicio de sesión tardó demasiado: vuelve a empezar",
            ));
        }
        let v = |k: &str| url::valor(parametros, k);
        if v("state") != Some(p.state.as_str()) {
            return Err(error(
                "la vuelta del navegador no es la de este inicio de sesión",
            ));
        }
        // RFC 9207: si viene `iss`, tiene que ser el apuntado (tal cual); si
        // el servidor lo anuncia y no viene, se rechaza.
        match v("iss") {
            Some(iss) if iss != p.issuer => {
                return Err(error("la respuesta viene de otro servidor de autorización"));
            }
            None if p.con_iss => return Err(error("falta el emisor en la respuesta")),
            _ => {}
        }
        if let Some(e) = v("error") {
            return Err(ErrorMcp::m(format!("el servidor no dio permiso ({e})")));
        }
        let codigo = v("code")
            .filter(|c| !c.trim().is_empty())
            .ok_or_else(|| error("no llegó el código"))?;
        let cuerpo = url::formulario(&[
            ("grant_type", "authorization_code"),
            ("code", codigo),
            ("redirect_uri", &p.redireccion),
            ("client_id", &p.client_id),
            ("code_verifier", &p.verificador),
            ("resource", &p.recurso),
        ]);
        self.pedir_token(&p.token, cuerpo, None, &p.client_id, &p.recurso, &p.issuer)
    }

    /// **Un token nuevo con el de refresco** (`None` si no hay o el
    /// servidor no lo da).
    pub fn refrescar(&self, t: &Tokens) -> Option<Tokens> {
        let r = t.refresco.as_deref()?;
        let cuerpo = url::formulario(&[
            ("grant_type", "refresh_token"),
            ("refresh_token", r),
            ("client_id", &t.client_id),
            ("resource", &t.recurso),
        ]);
        self.pedir_token(
            &t.token,
            cuerpo,
            Some(r),
            &t.client_id,
            &t.recurso,
            &t.issuer,
        )
        .ok()
    }

    fn pedir_token(
        &self,
        endpoint: &str,
        cuerpo: String,
        refresco_de_antes: Option<&str>,
        client_id: &str,
        recurso: &str,
        issuer: &str,
    ) -> Result<Tokens, ErrorMcp> {
        seguro(endpoint)?;
        let p = PeticionHttp {
            metodo: "POST",
            url: endpoint.to_string(),
            cabeceras: vec![
                (
                    "Content-Type".into(),
                    "application/x-www-form-urlencoded".into(),
                ),
                ("Accept".into(), "application/json".into()),
            ],
            cuerpo: cuerpo.into_bytes(),
        };
        let mut r = self
            .transporte
            .pedir(&p)
            .map_err(|_| error("no se pudo conectar con el servidor de autorización"))?;
        let o: Option<Value> = leer_con_tope(r.cuerpo.as_mut(), MAX_METADATOS)
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .filter(Value::is_object);
        let Some(o) = o.clone().filter(|_| r.bien()) else {
            let e = o
                .as_ref()
                .and_then(|o| o.get("error"))
                .and_then(Value::as_str);
            return Err(ErrorMcp::m(match e {
                Some(e) => format!("el servidor no dio el token ({e})"),
                None => format!("el servidor no dio el token ({})", r.codigo),
            }));
        };
        let acceso = o
            .get("access_token")
            .and_then(Value::as_str)
            .ok_or_else(|| error("el servidor no dio el token"))?;
        if let Some(tipo) = o.get("token_type").and_then(Value::as_str)
            && !tipo.eq_ignore_ascii_case("bearer")
        {
            return Err(ErrorMcp::m(format!("tipo de token no admitido ({tipo})")));
        }
        let segundos = o.get("expires_in").and_then(Value::as_i64);
        Ok(Tokens {
            acceso: acceso.to_string(),
            refresco: o
                .get("refresh_token")
                .and_then(Value::as_str)
                .map(str::to_string)
                .or_else(|| refresco_de_antes.map(str::to_string)),
            caduca: segundos.map_or(0, |s| ahora_ms() + s * 1000),
            token: endpoint.to_string(),
            client_id: client_id.to_string(),
            recurso: recurso.to_string(),
            issuer: issuer.to_string(),
        })
    }

    // ------------------------------------------------------------ piezas

    fn leer_json(&self, u: &str) -> Option<Value> {
        let p = PeticionHttp {
            metodo: "GET",
            url: u.to_string(),
            cabeceras: vec![
                ("Accept".into(), "application/json".into()),
                ("MCP-Protocol-Version".into(), VERSION_MODERNA.into()),
            ],
            cuerpo: Vec::new(),
        };
        let mut r = self.transporte.pedir(&p).ok()?;
        if !r.bien() {
            return None;
        }
        let b = leer_con_tope(r.cuerpo.as_mut(), MAX_METADATOS)?;
        serde_json::from_slice::<Value>(&b)
            .ok()
            .filter(Value::is_object)
    }

    fn aleatorio(&self, bytes: usize) -> String {
        let mut b = vec![0u8; bytes];
        (self.azar)(&mut b);
        base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
    }
}

/// **El reto PKCE S256**: base64url(SHA-256(verificador)), sin relleno.
pub fn reto(verificador: &str) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verificador.as_bytes()))
}

/// **La direccion canonica** del servidor MCP (RFC 8707): esquema y
/// anfitrion en minusculas, sin el puerto de siempre, sin fragmento ni
/// barra final.
pub fn canonica(u: &str) -> Result<String, ErrorMcp> {
    let u = Url::leer(u).ok_or_else(|| error("la dirección del conector no es válida"))?;
    let ruta = u.ruta.trim_end_matches('/');
    Ok(format!(
        "{}{ruta}{}",
        u.origen(),
        u.consulta
            .as_ref()
            .map(|q| format!("?{q}"))
            .unwrap_or_default()
    ))
}

/// Solo https (salvo este equipo, las pruebas): un token no viaja en claro.
fn seguro(u: &str) -> Result<(), ErrorMcp> {
    match Url::leer(u) {
        None => Err(error("dirección no válida en los metadatos")),
        Some(u) if !u.segura() && !u.local() => {
            Err(error("el servidor de autorización no usa https"))
        }
        Some(_) => Ok(()),
    }
}

// ---------------------------------------------------------------- la vuelta

/// **La vuelta del navegador** a este equipo (RFC 8252): un puerto libre en
/// `127.0.0.1` (solo este equipo lo ve) que espera a
/// `http://127.0.0.1:<puerto>/?code=…&state=…`. Lo mismo que las conexiones
/// del asistente (`pindesk_ia::conexiones::oauth`), pero devuelve todos los
/// parametros: `state` e `iss` se comprueban en [`OAuthMcp::terminar`].
pub struct Vuelta {
    oyente: TcpListener,
    pub redireccion: String,
}

impl Vuelta {
    pub fn abrir() -> Result<Vuelta, String> {
        let oyente = TcpListener::bind("127.0.0.1:0")
            .map_err(|e| format!("no se pudo abrir un puerto local: {e}"))?;
        let puerto = oyente.local_addr().map_err(|e| e.to_string())?.port();
        Ok(Vuelta {
            oyente,
            redireccion: format!("http://127.0.0.1:{puerto}/"),
        })
    }

    /// **Espera la vuelta** (hasta `espera` o hasta que `parar` se
    /// encienda) y da sus parametros. Bloquea: en un hilo de fondo.
    pub fn esperar(
        &self,
        parar: &AtomicBool,
        espera: Duration,
    ) -> Result<Vec<(String, String)>, String> {
        self.oyente
            .set_nonblocking(true)
            .map_err(|e| e.to_string())?;
        let limite = Instant::now() + espera;
        loop {
            if parar.load(Ordering::Relaxed) {
                return Err("cancelado".into());
            }
            if Instant::now() > limite {
                return Err("no llegó el permiso a tiempo; vuelve a iniciar sesión".into());
            }
            match self.oyente.accept() {
                Ok((flujo, _)) => {
                    if let Some(p) = atender(flujo) {
                        return Ok(p);
                    }
                }
                Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                    std::thread::sleep(Duration::from_millis(50))
                }
                Err(e) => return Err(format!("el puerto local falló: {e}")),
            }
        }
    }
}

/// Una peticion del navegador: `None` si no era la vuelta (el favicon, otra
/// ruta).
fn atender(mut flujo: TcpStream) -> Option<Vec<(String, String)>> {
    let _ = flujo.set_nonblocking(false);
    let _ = flujo.set_read_timeout(Some(Duration::from_secs(5)));
    let mut buf = vec![0u8; 8192];
    let mut n = 0;
    while n < buf.len() {
        match flujo.read(&mut buf[n..]) {
            Ok(0) => break,
            Ok(k) => {
                n += k;
                if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let pedido = String::from_utf8_lossy(&buf[..n]);
    let ruta = pedido
        .lines()
        .next()
        .and_then(|l| l.split_whitespace().nth(1))
        .unwrap_or("/");
    let (camino, q) = ruta.split_once('?').unwrap_or((ruta, ""));
    let pares = url::consulta(q);
    let es_la_vuelta = camino == "/"
        && (url::valor(&pares, "code").is_some() || url::valor(&pares, "error").is_some());
    if !es_la_vuelta {
        let _ = flujo
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return None;
    }
    let (titulo, texto) = if url::valor(&pares, "code").is_some() {
        (
            "PinDesk",
            "Listo. Ya puedes cerrar esta pestaña y volver a PinDesk. · Done: you can close this tab and go back to PinDesk.",
        )
    } else {
        (
            "PinDesk",
            "No se dio permiso. Vuelve a PinDesk para intentarlo otra vez. · Permission was not given: go back to PinDesk to try again.",
        )
    };
    let html = format!(
        "<!doctype html><meta charset=utf-8><title>{titulo}</title>\
         <body style=\"font-family:Segoe UI,sans-serif;background:#1e1f22;color:#e8e8e8;display:grid;place-items:center;height:90vh\">\
         <div style=\"text-align:center\"><h2>{titulo}</h2><p>{texto}</p></div>"
    );
    let _ = flujo.write_all(
        format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{html}",
            html.len()
        )
        .as_bytes(),
    );
    let _ = flujo.flush();
    Some(pares)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_reto_es_el_de_la_rfc_7636() {
        // El ejemplo del apendice B de la RFC 7636.
        assert_eq!(
            reto("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(
            canonica("HTTPS://MCP.example.com:443/mcp/").unwrap(),
            "https://mcp.example.com/mcp"
        );
        assert_eq!(
            canonica("https://mcp.example.com:8443/").unwrap(),
            "https://mcp.example.com:8443"
        );
    }

    #[test]
    fn los_tokens_no_se_ven_y_se_guardan_enteros() {
        let t = Tokens {
            acceso: "acc-secreto".into(),
            refresco: Some("ref-secreto".into()),
            caduca: 0,
            token: "https://a/t".into(),
            client_id: "id".into(),
            recurso: "https://a".into(),
            issuer: "https://a".into(),
        };
        assert!(!format!("{t:?}").contains("secreto"));
        assert_eq!(Tokens::de(&t.json()), Some(t.clone()));
        assert!(!t.caducado(i64::MAX));
        let c = Tokens {
            caduca: 100_000,
            ..t
        };
        assert!(c.caducado(50_000));
        assert!(!c.caducado(10_000));
    }

    #[test]
    fn la_vuelta_del_navegador_llega_por_el_puerto_local() {
        let v = Vuelta::abrir().unwrap();
        assert!(v.redireccion.starts_with("http://127.0.0.1:"));
        let dir = v
            .redireccion
            .trim_start_matches("http://")
            .trim_end_matches('/')
            .to_string();
        let h = std::thread::spawn(move || {
            // Primero el favicon (no es la vuelta), luego la de verdad.
            for ruta in ["/favicon.ico", "/?code=c%201&state=s&iss=https%3A%2F%2Fa"] {
                let mut s = TcpStream::connect(&dir).unwrap();
                write!(s, "GET {ruta} HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
                let mut r = String::new();
                let _ = s.read_to_string(&mut r);
            }
        });
        let p = v
            .esperar(&AtomicBool::new(false), Duration::from_secs(10))
            .unwrap();
        h.join().unwrap();
        assert_eq!(url::valor(&p, "code"), Some("c 1"));
        assert_eq!(url::valor(&p, "iss"), Some("https://a"));
        let parar = AtomicBool::new(true);
        assert!(Vuelta::abrir().unwrap().esperar(&parar, ESPERA).is_err());
    }
}
