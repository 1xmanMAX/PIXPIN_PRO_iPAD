//! **El cliente MCP de PinDesk** (Android `ClienteMcp.kt`, `751dab1a`):
//! habla JSON-RPC con un servidor remoto por **Streamable HTTP**, sin el SDK
//! oficial (ver `docs/mcp.md`: lo que hace falta del cliente cabe aqui, con
//! la red de la app).
//!
//! **Las dos epocas del protocolo** (especificacion 2026-07-28, «Backward
//! Compatibility»):
//!
//! - **La de ahora** ([`VERSION_MODERNA`]): sin sesion ni `initialize`; cada
//!   peticion lleva en `params._meta` la version, quien es el cliente y lo
//!   que sabe hacer, y en cabeceras `MCP-Protocol-Version`, `Mcp-Method` y
//!   `Mcp-Name` (y las `Mcp-Param-*` de las propiedades con `x-mcp-header`).
//! - **La de antes** ([`VERSION_ANTIGUA`] y anteriores): `initialize` →
//!   `notifications/initialized`, con la sesion en `Mcp-Session-Id`. La
//!   mayoria de los servidores de hoy son de esta.
//!
//! Se prueba primero la de ahora; si el servidor contesta 4xx **sin** un
//! error JSON-RPC de los modernos, es de la de antes y se sigue con ella (se
//! recuerda para este servidor). El transporte viejo HTTP+SSE (2024-11-05,
//! obsoleto) no se habla: lo dice el error.
//!
//! **Seguro por diseno**: la respuesta se corta a [`MAX_BYTES`] (un servidor
//! no puede llenar la memoria), la credencial nunca va en la URL ni en un
//! mensaje de error, y solo se aceptan direcciones `https://` (salvo
//! `localhost` en las pruebas).

use std::io::{BufRead, BufReader, Read};
use std::sync::Arc;

use base64::Engine as _;
use serde_json::{Map, Value, json};

use super::transporte::{PeticionHttp, RespuestaHttp, Transporte, leer_con_tope};
use super::url::Url;

/// La version de ahora del protocolo (la de la especificacion que se siguio).
pub const VERSION_MODERNA: &str = "2026-07-28";
/// La ultima de antes (con `initialize`)…
pub const VERSION_ANTIGUA: &str = "2025-11-25";
/// …y las que se aceptan si el servidor propone otra.
pub const VERSIONES_ANTIGUAS: [&str; 3] = ["2025-11-25", "2025-06-18", "2025-03-26"];
pub const CLIENTE: &str = "PinDesk";
/// Lo mas que se lee de una respuesta (2 MB).
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
/// Lo mas que va al modelo del resultado de una herramienta (letras).
pub const MAX_TEXTO: usize = 12_000;
pub const MAX_PAGINAS: usize = 10;
pub const ERROR_VERSION: i64 = -32022;
/// Los errores que solo da un servidor de ahora (version, cabeceras,
/// capacidad, metodo).
pub const ERRORES_MODERNOS: [i64; 4] = [-32022, -32020, -32021, -32601];
/// Lo que contesta un servidor de antes a una peticion sin `initialize`.
const ERRORES_DE_SIN_INICIAR: [i64; 4] = [-32600, -32000, -32001, -32002];
const CON_NOMBRE: [&str; 3] = ["tools/call", "resources/read", "prompts/get"];

/// **Lo que se manda en cada peticion para entrar**: la cabecera (de
/// fabrica `Authorization`) y su valor (`Bearer …`). `Debug` nunca lo
/// ensena.
#[derive(Clone, PartialEq, Eq)]
pub struct Credencial {
    pub cabecera: String,
    pub valor: String,
}

impl std::fmt::Debug for Credencial {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Credencial({}: •••)", self.cabecera)
    }
}

/// **El `WWW-Authenticate` de un 401** (RFC 6750 / RFC 9728): de donde leer
/// los metadatos y que permisos pide.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Desafio {
    pub metadatos: Option<String>,
    pub scope: Option<String>,
    pub error: Option<String>,
}

impl Desafio {
    /// Lee `Bearer resource_metadata="…", scope="…"`.
    pub fn de(cabecera: Option<&str>) -> Desafio {
        let Some(c) = cabecera.filter(|c| !c.trim().is_empty()) else {
            return Desafio::default();
        };
        let mut d = Desafio::default();
        for (k, v) in parametros_de_desafio(c) {
            match k.as_str() {
                "resource_metadata" => d.metadatos = Some(v),
                "scope" => d.scope = Some(v),
                "error" => d.error = Some(v),
                _ => {}
            }
        }
        d
    }
}

/// Los `clave=valor` (o `clave="valor"`, con `\"` dentro) de un desafio.
fn parametros_de_desafio(c: &str) -> Vec<(String, String)> {
    let b: Vec<char> = c.chars().collect();
    let mut i = 0;
    let mut v = Vec::new();
    while i < b.len() {
        if !(b[i].is_ascii_alphabetic() || b[i] == '_') {
            i += 1;
            continue;
        }
        let ini = i;
        while i < b.len() && (b[i].is_ascii_alphabetic() || b[i] == '_') {
            i += 1;
        }
        let clave: String = b[ini..i].iter().collect::<String>().to_ascii_lowercase();
        let mut j = i;
        while j < b.len() && b[j].is_whitespace() {
            j += 1;
        }
        if j >= b.len() || b[j] != '=' {
            continue;
        }
        j += 1;
        while j < b.len() && b[j].is_whitespace() {
            j += 1;
        }
        let mut valor = String::new();
        if j < b.len() && b[j] == '"' {
            j += 1;
            while j < b.len() && b[j] != '"' {
                if b[j] == '\\' && j + 1 < b.len() {
                    j += 1;
                }
                valor.push(b[j]);
                j += 1;
            }
            j += 1;
        } else {
            while j < b.len() && !b[j].is_whitespace() && b[j] != ',' {
                valor.push(b[j]);
                j += 1;
            }
        }
        v.push((clave, valor));
        i = j;
    }
    v
}

/// **Un fallo hablando con un servidor MCP**: el mensaje es para el usuario
/// y el modelo (sin la credencial ni la URL entera).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ErrorMcp {
    Mensaje(String),
    /// **El servidor pide entrar** (401, o 403 con `insufficient_scope`):
    /// su desafio, para empezar el OAuth ([`super::oauth::OAuthMcp::descubrir`]).
    FaltaPermiso {
        desafio: Desafio,
        prohibido: bool,
    },
}

impl ErrorMcp {
    pub fn m(t: impl Into<String>) -> ErrorMcp {
        ErrorMcp::Mensaje(t.into())
    }
}

impl std::fmt::Display for ErrorMcp {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ErrorMcp::Mensaje(m) => f.write_str(m),
            ErrorMcp::FaltaPermiso {
                prohibido: true, ..
            } => f.write_str("el servidor no deja hacer eso con este permiso"),
            ErrorMcp::FaltaPermiso { .. } => f.write_str("el servidor pide iniciar sesión"),
        }
    }
}

impl std::error::Error for ErrorMcp {}

/// **Una herramienta de un servidor MCP** tal como la da `tools/list`: su
/// nombre, lo que dice que hace y su esquema, y las anotaciones de solo
/// leer o destructiva (`None` si no las trae: entonces se pregunta
/// siempre). `cabeceras`: las propiedades marcadas con `x-mcp-header` (su
/// camino dentro de los argumentos y el nombre de la cabecera).
#[derive(Debug, Clone, PartialEq)]
pub struct HerramientaMcp {
    pub nombre: String,
    pub titulo: Option<String>,
    pub descripcion: String,
    pub esquema: Value,
    pub solo_lee: Option<bool>,
    pub destructiva: Option<bool>,
    pub cabeceras: Vec<(Vec<String>, String)>,
}

/// **Lo que devolvio `tools/call`**, pasado a texto; `es_error`: el
/// servidor dijo que la herramienta fallo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResultadoMcp {
    pub texto: String,
    pub es_error: bool,
}

/// En que epoca habla un servidor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Epoca {
    Moderna,
    Antigua,
}

type DaCredencial = Box<dyn Fn() -> Option<Credencial> + Send + Sync>;

/// **El cliente de un conector**: uno por conector (recuerda la epoca del
/// servidor, la sesion y las herramientas leidas).
pub struct ClienteMcp {
    url: String,
    transporte: Arc<dyn Transporte>,
    credencial: DaCredencial,
    max_bytes: usize,
    version: String,
    pub epoca: Option<Epoca>,
    sesion: Option<String>,
    version_antigua: String,
    iniciado: bool,
    ids: u64,
    conocidas: Vec<HerramientaMcp>,
    /// El nombre y la version que dio el servidor (en la de antes, al
    /// iniciar).
    pub servidor: Option<String>,
}

enum Intento {
    Hecho(Value),
    Antigua(Option<Vec<String>>),
}

impl ClienteMcp {
    /// Un cliente para `url`. Solo `https://` (o `http://` hacia este
    /// equipo con `permitir_http`, las pruebas).
    pub fn nuevo(
        url: &str,
        transporte: Arc<dyn Transporte>,
        permitir_http: bool,
    ) -> Result<ClienteMcp, ErrorMcp> {
        let u =
            Url::leer(url).ok_or_else(|| ErrorMcp::m("la dirección del conector no es válida"))?;
        if !(u.segura() || (permitir_http && u.local())) {
            return Err(ErrorMcp::m(
                "la dirección del conector tiene que empezar por https://",
            ));
        }
        Ok(ClienteMcp {
            url: url.trim().to_string(),
            transporte,
            credencial: Box::new(|| None),
            max_bytes: MAX_BYTES,
            version: "1".into(),
            epoca: None,
            sesion: None,
            version_antigua: VERSION_ANTIGUA.into(),
            iniciado: false,
            ids: 0,
            conocidas: Vec::new(),
            servidor: None,
        })
    }

    /// Lo que se manda para entrar (se pide en cada peticion: un token de
    /// OAuth se refresca solo).
    pub fn con_credencial(
        mut self,
        f: impl Fn() -> Option<Credencial> + Send + Sync + 'static,
    ) -> ClienteMcp {
        self.credencial = Box::new(f);
        self
    }

    pub fn con_tope(mut self, max_bytes: usize) -> ClienteMcp {
        self.max_bytes = max_bytes;
        self
    }

    /// La version de la app (en `clientInfo`).
    pub fn con_version(mut self, v: &str) -> ClienteMcp {
        self.version = v.to_string();
        self
    }

    pub fn url(&self) -> &str {
        &self.url
    }

    // ------------------------------------------------------------ lo que se pide

    /// **Todas sus herramientas** (`tools/list`, con sus paginas: como mucho
    /// [`MAX_PAGINAS`]). Las mal hechas se dejan fuera.
    pub fn herramientas(&mut self) -> Result<Vec<HerramientaMcp>, ErrorMcp> {
        let mut todas: Vec<HerramientaMcp> = Vec::new();
        let mut cursor: Option<String> = None;
        let mut paginas = 0;
        loop {
            let mut p = Map::new();
            if let Some(c) = &cursor {
                p.insert("cursor".into(), json!(c));
            }
            let r = self.pedir("tools/list", p, &[])?;
            let Value::Object(r) = r else {
                return Err(ErrorMcp::m("el servidor no dio la lista de herramientas"));
            };
            if let Some(Value::Array(ts)) = r.get("tools") {
                for t in ts {
                    if let Some(h) = leer_herramienta(t)
                        && !todas.iter().any(|x| x.nombre == h.nombre)
                    {
                        todas.push(h);
                    }
                }
            }
            cursor = r
                .get("nextCursor")
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty())
                .map(str::to_string);
            paginas += 1;
            if cursor.is_none() || paginas >= MAX_PAGINAS {
                break;
            }
        }
        self.conocidas = todas.clone();
        Ok(todas)
    }

    /// Que se sepa ya cuales son sus herramientas (las guardadas), para las
    /// cabeceras `x-mcp-header` sin pedir `tools/list` otra vez.
    pub fn conocer(&mut self, hs: &[HerramientaMcp]) {
        if self.conocidas.is_empty() {
            self.conocidas = hs.to_vec();
        }
    }

    /// **Usa la herramienta `nombre`** con `argumentos` (`tools/call`) y da
    /// su resultado en texto (cortado a `max_texto`).
    pub fn llamar(
        &mut self,
        nombre: &str,
        argumentos: &Value,
        max_texto: usize,
    ) -> Result<ResultadoMcp, ErrorMcp> {
        let args = match argumentos {
            Value::Object(_) => argumentos.clone(),
            _ => json!({}),
        };
        let mut p = Map::new();
        p.insert("name".into(), json!(nombre));
        p.insert("arguments".into(), args.clone());
        let extra: Vec<(String, String)> = self
            .conocidas
            .iter()
            .find(|h| h.nombre == nombre)
            .map(|h| {
                h.cabeceras
                    .iter()
                    .filter_map(|(camino, cab)| {
                        valor_en(&args, camino)
                            .map(|v| (format!("Mcp-Param-{cab}"), codificar_cabecera(&v)))
                    })
                    .collect()
            })
            .unwrap_or_default();
        let r = self.pedir("tools/call", p, &extra)?;
        let Value::Object(_) = &r else {
            return Err(ErrorMcp::m("el servidor no devolvió nada"));
        };
        // Pide algo mas para seguir (un formulario, una muestra del modelo):
        // eso no lo hace la app aun.
        if r.get("resultType").and_then(Value::as_str) == Some("input_required") {
            return Err(ErrorMcp::m(
                "el servidor pide datos que el agente aún no sabe dar (input_required)",
            ));
        }
        Ok(ResultadoMcp {
            texto: texto_de(&r, max_texto),
            es_error: r.get("isError").and_then(Value::as_bool) == Some(true),
        })
    }

    // ------------------------------------------------------------ el transporte

    /// **Una peticion JSON-RPC** en la epoca del servidor (la averigua la
    /// primera vez). Da su `result`.
    pub fn pedir(
        &mut self,
        metodo: &str,
        params: Map<String, Value>,
        extra: &[(String, String)],
    ) -> Result<Value, ErrorMcp> {
        if self.epoca != Some(Epoca::Antigua) {
            match self.moderna(metodo, &params, extra)? {
                Intento::Hecho(r) => {
                    self.epoca = Some(Epoca::Moderna);
                    return Ok(r);
                }
                Intento::Antigua(versiones) => {
                    self.epoca = Some(Epoca::Antigua);
                    if let Some(v) = versiones
                        .unwrap_or_default()
                        .into_iter()
                        .find(|v| VERSIONES_ANTIGUAS.contains(&v.as_str()))
                    {
                        self.version_antigua = v;
                    }
                }
            }
        }
        self.antigua(metodo, params, true)
    }

    fn nuevo_id(&mut self) -> u64 {
        self.ids += 1;
        self.ids
    }

    fn moderna(
        &mut self,
        metodo: &str,
        params: &Map<String, Value>,
        extra: &[(String, String)],
    ) -> Result<Intento, ErrorMcp> {
        let id = self.nuevo_id();
        let mut con_meta = params.clone();
        con_meta.insert("_meta".into(), self.meta());
        let cuerpo = json!({"jsonrpc": "2.0", "id": id, "method": metodo, "params": con_meta});
        let nombre = params
            .get("name")
            .or_else(|| params.get("uri"))
            .and_then(Value::as_str);
        let mut cabeceras = vec![
            (
                "MCP-Protocol-Version".to_string(),
                VERSION_MODERNA.to_string(),
            ),
            ("Mcp-Method".to_string(), metodo.to_string()),
        ];
        if let Some(n) = nombre
            && CON_NOMBRE.contains(&metodo)
        {
            cabeceras.push(("Mcp-Name".into(), codificar_cabecera(n)));
        }
        cabeceras.extend(extra.iter().cloned());
        let mut r = self.enviar(&cuerpo, cabeceras)?;
        if r.codigo == 401 || r.codigo == 403 {
            return Err(no_autorizado(&r));
        }
        if r.bien() {
            let msg = self.leer_mensaje(&mut r, id)?;
            if let Some((codigo, texto, datos)) = error_de(&msg) {
                if codigo == ERROR_VERSION {
                    let vale = soportadas(datos.as_ref());
                    if vale
                        .iter()
                        .any(|v| VERSIONES_ANTIGUAS.contains(&v.as_str()))
                    {
                        return Ok(Intento::Antigua(Some(vale)));
                    }
                    return Err(ErrorMcp::m(format!(
                        "el servidor habla otra versión de MCP ({})",
                        vale.join(", ")
                    )));
                }
                // La primera vez, un error de los de antes («no iniciado»,
                // «sin sesion»): es de la de antes.
                if self.epoca.is_none()
                    && !ERRORES_MODERNOS.contains(&codigo)
                    && ERRORES_DE_SIN_INICIAR.contains(&codigo)
                {
                    return Ok(Intento::Antigua(None));
                }
                return Err(ErrorMcp::m(texto));
            }
            return Ok(Intento::Hecho(
                msg.get("result").cloned().unwrap_or(Value::Null),
            ));
        }
        if matches!(r.codigo, 400 | 404 | 405) {
            let texto = leer_con_tope(r.cuerpo.as_mut(), self.max_bytes).unwrap_or_default();
            let msg: Option<Value> = serde_json::from_slice(&texto).ok();
            // Un error de los modernos: el servidor es de ahora (se corrige,
            // no se cambia de epoca).
            if let Some((codigo, texto, datos)) = msg.as_ref().and_then(error_de)
                && ERRORES_MODERNOS.contains(&codigo)
            {
                if codigo == ERROR_VERSION {
                    let vale = soportadas(datos.as_ref());
                    if vale
                        .iter()
                        .any(|v| VERSIONES_ANTIGUAS.contains(&v.as_str()))
                    {
                        return Ok(Intento::Antigua(Some(vale)));
                    }
                    return Err(ErrorMcp::m(format!(
                        "el servidor habla otra versión de MCP ({})",
                        vale.join(", ")
                    )));
                }
                return Err(ErrorMcp::m(texto));
            }
            return Ok(Intento::Antigua(None));
        }
        Err(ErrorMcp::m(format!("el servidor contestó {}", r.codigo)))
    }

    fn antigua(
        &mut self,
        metodo: &str,
        params: Map<String, Value>,
        reintentar: bool,
    ) -> Result<Value, ErrorMcp> {
        if !self.iniciado {
            self.iniciar()?;
        }
        let id = self.nuevo_id();
        let cuerpo = json!({"jsonrpc": "2.0", "id": id, "method": metodo, "params": params});
        let cab = self.cabeceras_antiguas();
        let mut r = self.enviar(&cuerpo, cab)?;
        if r.codigo == 401 || r.codigo == 403 {
            return Err(no_autorizado(&r));
        }
        // La sesion caduco (404 con su id): se empieza otra, una vez.
        if r.codigo == 404 && self.sesion.is_some() && reintentar {
            self.iniciado = false;
            self.sesion = None;
            return self.antigua(metodo, params, false);
        }
        if !r.bien() {
            return Err(ErrorMcp::m(if matches!(r.codigo, 404 | 405) {
                "esa dirección no es un servidor MCP (Streamable HTTP)".to_string()
            } else {
                format!("el servidor contestó {}", r.codigo)
            }));
        }
        let msg = self.leer_mensaje(&mut r, id)?;
        if let Some((_, texto, _)) = error_de(&msg) {
            return Err(ErrorMcp::m(texto));
        }
        Ok(msg.get("result").cloned().unwrap_or(Value::Null))
    }

    /// `initialize` y `notifications/initialized` (la de antes): guarda la
    /// sesion y la version acordada.
    fn iniciar(&mut self) -> Result<(), ErrorMcp> {
        let id = self.nuevo_id();
        let cuerpo = json!({
            "jsonrpc": "2.0", "id": id, "method": "initialize",
            "params": {
                "protocolVersion": self.version_antigua,
                "capabilities": {},
                "clientInfo": {"name": CLIENTE, "version": self.version},
            }
        });
        let cab = vec![(
            "MCP-Protocol-Version".to_string(),
            self.version_antigua.clone(),
        )];
        let mut r = self.enviar(&cuerpo, cab)?;
        if r.codigo == 401 || r.codigo == 403 {
            return Err(no_autorizado(&r));
        }
        if !r.bien() {
            return Err(ErrorMcp::m(if matches!(r.codigo, 404 | 405) {
                "esa dirección no es un servidor MCP (Streamable HTTP)".to_string()
            } else {
                format!("el servidor contestó {} al empezar", r.codigo)
            }));
        }
        self.sesion = r
            .cabecera("Mcp-Session-Id")
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.bytes().all(|b| (0x21..=0x7e).contains(&b)))
            .map(str::to_string);
        let msg = self.leer_mensaje(&mut r, id)?;
        if let Some((_, texto, _)) = error_de(&msg) {
            return Err(ErrorMcp::m(texto));
        }
        let Some(res) = msg.get("result").filter(|r| r.is_object()) else {
            return Err(ErrorMcp::m("el servidor no contestó a initialize"));
        };
        if let Some(v) = res.get("protocolVersion").and_then(Value::as_str) {
            if !VERSIONES_ANTIGUAS.contains(&v) {
                return Err(ErrorMcp::m(format!(
                    "el servidor habla una versión de MCP que la app no conoce ({v})"
                )));
            }
            self.version_antigua = v.to_string();
        }
        self.servidor = res.get("serverInfo").and_then(|s| {
            let partes: Vec<&str> = ["name", "version"]
                .iter()
                .filter_map(|k| s.get(*k).and_then(Value::as_str))
                .collect();
            let t = partes.join(" ");
            (!t.trim().is_empty()).then_some(t)
        });
        let aviso = json!({"jsonrpc": "2.0", "method": "notifications/initialized"});
        let cab = self.cabeceras_antiguas();
        let r = self.enviar(&aviso, cab)?;
        if r.codigo == 401 || r.codigo == 403 {
            return Err(no_autorizado(&r));
        }
        self.iniciado = true;
        Ok(())
    }

    fn cabeceras_antiguas(&self) -> Vec<(String, String)> {
        let mut v = vec![(
            "MCP-Protocol-Version".to_string(),
            self.version_antigua.clone(),
        )];
        if let Some(s) = &self.sesion {
            v.push(("Mcp-Session-Id".into(), s.clone()));
        }
        v
    }

    fn enviar(
        &self,
        cuerpo: &Value,
        cabeceras: Vec<(String, String)>,
    ) -> Result<RespuestaHttp, ErrorMcp> {
        let mut cab = vec![
            ("Content-Type".to_string(), "application/json".to_string()),
            (
                "Accept".to_string(),
                "application/json, text/event-stream".to_string(),
            ),
        ];
        cab.extend(cabeceras);
        if let Some(c) = (self.credencial)() {
            cab.push((c.cabecera, c.valor));
        }
        let p = PeticionHttp {
            metodo: "POST",
            url: self.url.clone(),
            cabeceras: cab,
            cuerpo: cuerpo.to_string().into_bytes(),
        };
        // Sin la URL ni nada de la peticion: solo que paso.
        self.transporte
            .pedir(&p)
            .map_err(|e| ErrorMcp::m(format!("no se pudo conectar con el servidor ({e})")))
    }

    /// **La respuesta a la peticion `id`**: un JSON o un flujo SSE
    /// (`text/event-stream`), del que se toma el mensaje con ese id y
    /// `result` o `error` (los avisos de progreso de antes se saltan).
    fn leer_mensaje(&self, r: &mut RespuestaHttp, id: u64) -> Result<Value, ErrorMcp> {
        let tipo = r
            .cabecera("Content-Type")
            .unwrap_or_default()
            .to_ascii_lowercase();
        if tipo.starts_with("text/event-stream") {
            return self.leer_sse(r, id);
        }
        let texto =
            leer_con_tope(r.cuerpo.as_mut(), self.max_bytes).ok_or_else(|| self.grande())?;
        let el: Value = serde_json::from_slice(&texto)
            .map_err(|_| ErrorMcp::m("el servidor no contestó en JSON"))?;
        let obj = match el {
            Value::Object(_) => Some(el),
            // Algunos de antes contestan con una tanda (un array): la de
            // este id.
            Value::Array(a) => a
                .into_iter()
                .find(|m| m.is_object() && m.get("id").and_then(id_de) == Some(id)),
            _ => None,
        };
        obj.ok_or_else(|| ErrorMcp::m("el servidor contestó algo que no es JSON-RPC"))
    }

    fn grande(&self) -> ErrorMcp {
        ErrorMcp::m(format!(
            "la respuesta del servidor pasa de {} MB",
            (self.max_bytes / 1024 / 1024).max(1)
        ))
    }

    fn leer_sse(&self, r: &mut RespuestaHttp, id: u64) -> Result<Value, ErrorMcp> {
        let mut lector = BufReader::new(r.cuerpo.as_mut());
        let mut leidos = 0usize;
        let mut datos = String::new();
        let es_la_suya = |m: &Value| {
            m.get("id").and_then(id_de) == Some(id)
                && (m.get("result").is_some() || m.get("error").is_some())
        };
        let mut linea = Vec::new();
        loop {
            linea.clear();
            // Una linea de mas del tope tambien es pasarse.
            let n = (&mut lector)
                .take((self.max_bytes - leidos.min(self.max_bytes) + 1) as u64)
                .read_until(b'\n', &mut linea)
                .unwrap_or(0);
            if n == 0 {
                break;
            }
            leidos += n;
            if leidos > self.max_bytes {
                return Err(self.grande());
            }
            let t = String::from_utf8_lossy(&linea);
            let t = t.trim_end_matches(['\n', '\r']);
            if t.is_empty() {
                if !datos.is_empty() {
                    let m: Option<Value> = serde_json::from_str(&datos).ok();
                    datos.clear();
                    if let Some(m) = m
                        && m.is_object()
                        && es_la_suya(&m)
                    {
                        return Ok(m);
                    }
                }
                continue;
            }
            if t.starts_with(':') {
                continue;
            }
            if let Some(d) = t.strip_prefix("data:") {
                if !datos.is_empty() {
                    datos.push('\n');
                }
                datos.push_str(d.strip_prefix(' ').unwrap_or(d));
            }
        }
        if !datos.is_empty()
            && let Ok(m) = serde_json::from_str::<Value>(&datos)
            && m.get("id").and_then(id_de) == Some(id)
        {
            return Ok(m);
        }
        Err(ErrorMcp::m("el servidor cerró sin contestar"))
    }

    fn meta(&self) -> Value {
        json!({
            "io.modelcontextprotocol/protocolVersion": VERSION_MODERNA,
            "io.modelcontextprotocol/clientInfo": {"name": CLIENTE, "version": self.version},
            "io.modelcontextprotocol/clientCapabilities": {},
        })
    }
}

fn no_autorizado(r: &RespuestaHttp) -> ErrorMcp {
    ErrorMcp::FaltaPermiso {
        desafio: Desafio::de(r.cabecera("WWW-Authenticate")),
        prohibido: r.codigo == 403,
    }
}

fn id_de(e: &Value) -> Option<u64> {
    match e {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn error_de(msg: &Value) -> Option<(i64, String, Option<Value>)> {
    let e = msg.get("error").filter(|e| e.is_object())?;
    let codigo = e.get("code").and_then(Value::as_i64).unwrap_or(0);
    let texto = e
        .get("message")
        .and_then(Value::as_str)
        .map(|t| t.chars().take(300).collect::<String>())
        .filter(|t| !t.trim().is_empty())
        .unwrap_or_else(|| format!("error {codigo}"));
    Some((codigo, texto, e.get("data").cloned()))
}

fn soportadas(datos: Option<&Value>) -> Vec<String> {
    datos
        .and_then(|d| d.get("supported"))
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn leer_herramienta(t: &Value) -> Option<HerramientaMcp> {
    let t = t.as_object()?;
    let nombre = t
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|n| !n.is_empty() && n.chars().count() <= 128)?
        .to_string();
    let esquema = t
        .get("inputSchema")
        .filter(|e| e.is_object())
        .cloned()
        .unwrap_or_else(|| json!({"type": "object"}));
    // `x-mcp-header` mal puesto: la herramienta entera fuera (lo manda la
    // especificacion), las demas siguen.
    let cabeceras = cabeceras_de(&esquema).ok()?;
    let notas = t.get("annotations").filter(|n| n.is_object());
    let texto = |v: Option<&Value>| v.and_then(Value::as_str).map(str::to_string);
    Some(HerramientaMcp {
        nombre,
        titulo: texto(t.get("title")).or_else(|| texto(notas.and_then(|n| n.get("title")))),
        descripcion: texto(t.get("description")).unwrap_or_default(),
        esquema,
        solo_lee: notas
            .and_then(|n| n.get("readOnlyHint"))
            .and_then(Value::as_bool),
        destructiva: notas
            .and_then(|n| n.get("destructiveHint"))
            .and_then(Value::as_bool),
        cabeceras,
    })
}

/// **Un valor para una cabecera** (`Mcp-Name`, `Mcp-Param-*`): tal cual si
/// es ASCII visible sin espacios a los lados; si no (o si ya parece
/// codificado), `=?base64?…?=`.
pub fn codificar_cabecera(v: &str) -> String {
    let limpio = !v.is_empty()
        && v == v.trim()
        && v.chars().all(|c| (' '..='~').contains(&c) || c == '\t')
        && !(v.starts_with("=?base64?") && v.ends_with("?="));
    if limpio {
        v.to_string()
    } else {
        format!(
            "=?base64?{}?=",
            base64::engine::general_purpose::STANDARD.encode(v.as_bytes())
        )
    }
}

fn es_token_de_cabecera(n: &str) -> bool {
    !n.is_empty()
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"!#$%&'*+.^_`|~-".contains(&b))
}

/// **Las propiedades con `x-mcp-header`** de `esquema`: solo por cadenas de
/// `properties` (nada dentro de `items`, `oneOf`, `$ref`…), con nombre de
/// cabecera valido, sin repetir y en tipos simples. `Err` si alguna no vale.
pub fn cabeceras_de(esquema: &Value) -> Result<Vec<(Vec<String>, String)>, String> {
    fn recorrer(
        o: &Map<String, Value>,
        camino: &[String],
        alcanzable: bool,
        salida: &mut Vec<(Vec<String>, String)>,
    ) -> Result<(), String> {
        if let Some(v) = o.get("x-mcp-header") {
            let n = v.as_str();
            let vale = alcanzable && !camino.is_empty() && n.is_some_and(es_token_de_cabecera);
            if !vale {
                return Err("x-mcp-header no válido".into());
            }
            let tipo = o.get("type").and_then(Value::as_str);
            if !matches!(tipo, Some("string" | "integer" | "boolean")) {
                return Err("x-mcp-header en un tipo no simple".into());
            }
            salida.push((camino.to_vec(), n.unwrap_or_default().to_string()));
        }
        for (k, v) in o {
            if k == "properties" {
                if let Value::Object(props) = v {
                    for (p, s) in props {
                        if let Value::Object(s) = s {
                            let mut c = camino.to_vec();
                            c.push(p.clone());
                            recorrer(s, &c, alcanzable, salida)?;
                        }
                    }
                }
            } else {
                match v {
                    Value::Object(x) => recorrer(x, camino, false, salida)?,
                    Value::Array(a) => {
                        for x in a {
                            if let Value::Object(x) = x {
                                recorrer(x, camino, false, salida)?;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }
    let mut salida = Vec::new();
    if let Value::Object(o) = esquema {
        recorrer(o, &[], true, &mut salida)?;
    }
    let mut vistos = std::collections::HashSet::new();
    if !salida
        .iter()
        .all(|(_, n)| vistos.insert(n.to_ascii_lowercase()))
    {
        return Err("x-mcp-header repetido".into());
    }
    Ok(salida)
}

fn valor_en(args: &Value, camino: &[String]) -> Option<String> {
    let mut el = args;
    for p in camino {
        el = el.as_object()?.get(p)?;
    }
    match el {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

/// **El resultado de una herramienta en texto**: los textos tal cual; una
/// imagen o un audio, solo su tipo; un recurso, su texto; un enlace, su
/// nombre y direccion. Sin nada de eso, el `structuredContent` en JSON.
pub fn texto_de(r: &Value, max: usize) -> String {
    let s = |o: &Value, k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    };
    let mut partes: Vec<String> = Vec::new();
    if let Some(Value::Array(c)) = r.get("content") {
        for o in c.iter().filter(|o| o.is_object()) {
            match o.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(t) = o.get("text").and_then(Value::as_str) {
                        partes.push(t.to_string());
                    }
                }
                Some("image") => partes.push(format!("[imagen {}]", s(o, "mimeType"))),
                Some("audio") => partes.push(format!("[audio {}]", s(o, "mimeType"))),
                Some("resource_link") => {
                    partes.push(format!("[enlace: {} {}]", s(o, "name"), s(o, "uri")))
                }
                Some("resource") => {
                    if let Some(res) = o.get("resource").filter(|r| r.is_object()) {
                        partes.push(match res.get("text").and_then(Value::as_str) {
                            Some(t) => t.to_string(),
                            None => format!("[recurso {}]", s(res, "uri")),
                        });
                    }
                }
                _ => {}
            }
        }
    }
    if partes.is_empty()
        && let Some(sc) = r.get("structuredContent").filter(|v| !v.is_null())
    {
        partes.push(sc.to_string());
    }
    let t = partes.join("\n");
    let t = t.trim();
    let t = if t.is_empty() { "(sin contenido)" } else { t };
    if t.chars().count() <= max {
        t.to_string()
    } else {
        let corto: String = t.chars().take(max).collect();
        format!(
            "{}… [cortado: el resultado pasaba de {max} letras]",
            corto.trim_end()
        )
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_desafio_se_lee() {
        let d = Desafio::de(Some(
            r#"Bearer resource_metadata="https://a.example/.well-known/oauth-protected-resource/mcp", scope="files:read files:write", error=invalid_token"#,
        ));
        assert_eq!(
            d.metadatos.as_deref(),
            Some("https://a.example/.well-known/oauth-protected-resource/mcp")
        );
        assert_eq!(d.scope.as_deref(), Some("files:read files:write"));
        assert_eq!(d.error.as_deref(), Some("invalid_token"));
        assert_eq!(Desafio::de(None), Desafio::default());
        assert_eq!(
            Desafio::de(Some(r#"Bearer scope="a \"b\"""#))
                .scope
                .as_deref(),
            Some(r#"a "b""#)
        );
    }

    #[test]
    fn el_resultado_se_corta_y_pasa_a_texto() {
        let r: Value = serde_json::from_str(&format!(
            r#"{{"content":[{{"type":"text","text":"{}"}},{{"type":"image","data":"AAA","mimeType":"image/png"}},{{"type":"resource_link","uri":"file:///a","name":"a"}}]}}"#,
            "x".repeat(50)
        ))
        .unwrap();
        let t = texto_de(&r, 30);
        assert!(t.starts_with(&"x".repeat(30)));
        assert!(t.contains("cortado"));
        let entero = texto_de(&r, 1000);
        assert!(entero.contains("[imagen image/png]") && entero.contains("[enlace: a file:///a]"));
        let r: Value =
            serde_json::from_str(r#"{"content":[],"structuredContent":{"a":1}}"#).unwrap();
        assert_eq!(texto_de(&r, 100), r#"{"a":1}"#);
        assert_eq!(texto_de(&json!({}), 100), "(sin contenido)");
    }

    #[test]
    fn x_mcp_header_bien_y_mal_puesto() {
        let bueno = json!({"type":"object","properties":{"region":{"type":"string","x-mcp-header":"Region"},"q":{"type":"string"}}});
        assert_eq!(
            cabeceras_de(&bueno).unwrap(),
            vec![(vec!["region".to_string()], "Region".to_string())]
        );
        let malo = json!({"type":"object","properties":{"l":{"type":"array","items":{"type":"string","x-mcp-header":"L"}}}});
        assert!(cabeceras_de(&malo).is_err());
        let objeto =
            json!({"type":"object","properties":{"o":{"type":"object","x-mcp-header":"O"}}});
        assert!(cabeceras_de(&objeto).is_err());
        let repetida = json!({"type":"object","properties":{"a":{"type":"string","x-mcp-header":"R"},"b":{"type":"string","x-mcp-header":"r"}}});
        assert!(cabeceras_de(&repetida).is_err());
        assert_eq!(
            codificar_cabecera("Hello, 世界"),
            "=?base64?SGVsbG8sIOS4lueVjA==?="
        );
        assert_eq!(codificar_cabecera("us-west1"), "us-west1");
        assert_eq!(codificar_cabecera(" a"), "=?base64?IGE=?=");
    }

    #[test]
    fn la_credencial_no_se_ve_al_escribirla() {
        let c = Credencial {
            cabecera: "Authorization".into(),
            valor: "Bearer secreto-que-no-sale".into(),
        };
        assert!(!format!("{c:?}").contains("secreto"));
        let p = PeticionHttp {
            metodo: "POST",
            url: "https://a.example/mcp".into(),
            cabeceras: vec![("Authorization".into(), "Bearer secreto".into())],
            cuerpo: Vec::new(),
        };
        assert!(!format!("{p:?}").contains("secreto"));
        assert_eq!(p.cabecera("authorization"), Some("Bearer secreto"));
    }
}
