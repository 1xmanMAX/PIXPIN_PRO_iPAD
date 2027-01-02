//! **El asistente con modelos de la nube**: Claude (Sonnet u Opus 5.5 segun
//! la tarea, [`calidad`]) o DeepSeek V4.1 Flash, con la clave del usuario o
//! la cuenta de PinDesk.
//!
//! Pedido del usuario (13-oct-2026): poder cambiar del modelo local a la API
//! de Claude o de DeepSeek (y el 27-oct-2026, quitar el local: solo la nube), con los modelos ya elegidos (solo se le pide la
//! clave), con instrucciones optimizadas para cada uno, que puedan usar todo
//! lo de la app y que fallen poco gracias a buenas instrucciones y entorno.
//!
//! ## Como encaja
//!
//! [`MotorNube`] implementa el [`Motor`] comun: el bucle del
//! agente (`agente::turno`), el catalogo de herramientas, su validacion y el
//! chat no cambian. Cada proveedor tiene su **adaptador** ([`claude`],
//! [`deepseek`]) que traduce la peticion comun y lee su streaming, y las
//! instrucciones salen de un solo componente con variables
//! ([`instrucciones`]).
//!
//! ## Fallar poco y fallar bien
//!
//! - Herramientas estrictas en Claude; reglas + ejemplo en DeepSeek; y en
//!   los dos la validacion de `herramientas::validar` antes de ejecutar,
//!   con el reintento corto del agente si una llamada viene mal.
//! - 429, 5xx, «saturado» y cortes de red: hasta dos reintentos con espera
//!   (respetando `retry-after`), **solo si aun no se enseno nada** (no se
//!   duplica texto en la burbuja).
//! - Clave mala, sin saldo, peticion rechazada: un [`ErrorIa::Nube`] con un
//!   aviso en espanol que dice que hacer. Desde el 27-oct-2026 no hay modelo
//!   local de respaldo: el asistente contesta solo con la nube.
//! - Una respuesta cortada por `max_tokens` con una herramienta a medias no
//!   se ejecuta: vuelve al agente como llamada rota (que pide repetirla mas
//!   corta). Un rechazo (`refusal`) no ejecuta nada y se dice.
//!
//! Las claves: [`claves`] (DPAPI, fichero propio, nunca en el TOML).

pub mod calidad;
pub mod claude;
pub mod claves;
pub mod dsml;
pub mod deepseek;
pub mod http;
pub mod instrucciones;
pub mod vision;

#[cfg(test)]
mod pruebas;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use serde_json::Value;

use crate::ErrorIa;
use crate::motor::{Fin, Motor, Peticion, Respuesta, Seguir, Trozo};
use crate::sse::Acumulador;

/// A quien se le pregunta.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Proveedor {
    Claude,
    DeepSeek,
}

impl Proveedor {
    pub const TODOS: [Proveedor; 2] = [Proveedor::Claude, Proveedor::DeepSeek];

    /// Como se guarda en los ajustes (`[asistente] motor`) y en el nombre
    /// del fichero de la clave.
    pub fn id(self) -> &'static str {
        match self {
            Proveedor::Claude => "claude",
            Proveedor::DeepSeek => "deepseek",
        }
    }

    pub fn por_id(id: &str) -> Option<Proveedor> {
        Proveedor::TODOS.into_iter().find(|p| p.id() == id.trim())
    }

    /// El nombre que ve el usuario.
    pub fn nombre(self) -> &'static str {
        match self {
            // El modelo de cada vuelta lo elige `calidad` (12-nov-2026).
            Proveedor::Claude => "Claude",
            Proveedor::DeepSeek => "DeepSeek V4.1 Flash",
        }
    }

    /// El id exacto del modelo en su API.
    pub fn modelo(self) -> &'static str {
        match self {
            Proveedor::Claude => claude::MODELO,
            Proveedor::DeepSeek => deepseek::MODELO,
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Proveedor::Claude => claude::URL,
            Proveedor::DeepSeek => deepseek::URL,
        }
    }

    /// Donde se saca la clave.
    pub fn pagina_de_claves(self) -> &'static str {
        match self {
            Proveedor::Claude => "https://platform.claude.com/settings/keys",
            Proveedor::DeepSeek => "https://platform.deepseek.com/api_keys",
        }
    }

    fn max_tokens(self) -> u32 {
        match self {
            Proveedor::Claude => claude::MAX_TOKENS,
            Proveedor::DeepSeek => deepseek::MAX_TOKENS,
        }
    }

    fn cabeceras(self, clave: &str) -> Vec<(&'static str, String)> {
        match self {
            Proveedor::Claude => claude::cabeceras(clave),
            Proveedor::DeepSeek => deepseek::cabeceras(clave),
        }
    }
}

// ---------------------------------------------------------------------------
// Como acaba cada peticion (el puntito del estado de las IA)

/// **Quien quiere saber como acaba cada peticion** (1-nov-2026): la app,
/// para los puntitos del estado de Claude y DeepSeek junto al boton de
/// sincronizar (`pindesk_ui::estado_ia`). `Some(codigo)` si el servidor
/// contesto (2xx incluido); `None` si no se llego a hablar con el.
static AL_CONTESTAR: OnceLock<fn(Proveedor, Option<u32>)> = OnceLock::new();

/// Apunta a quien avisar de cada desenlace. Solo cuenta la primera vez.
pub fn al_contestar(f: fn(Proveedor, Option<u32>)) {
    let _ = AL_CONTESTAR.set(f);
}

fn avisar(p: Proveedor, codigo: Option<u32>) {
    if let Some(f) = AL_CONTESTAR.get() {
        f(p, codigo);
    }
}

/// El desenlace de lo que dijo la capa HTTP, para [`avisar`].
fn desenlace<T>(r: &Result<T, http::Fallo>) -> Option<u32> {
    match r {
        Ok(_) => Some(200),
        Err(http::Fallo::Http { codigo, cuerpo, .. }) => Some(codigo_del_estado(*codigo, cuerpo)),
        Err(http::Fallo::Red(_)) => None,
    }
}

/// El codigo que cuenta para el estado: Claude dice «sin saldo» con un 400
/// («credit balance is too low»), que para el puntito es un 402.
pub fn codigo_del_estado(codigo: u32, cuerpo: &str) -> u32 {
    let bajo = cuerpo.to_lowercase();
    if bajo.contains("credit balance") || bajo.contains("insufficient balance") {
        402
    } else {
        codigo
    }
}

/// La lista de modelos de cada API: un `GET` que no gasta tokens.
pub fn url_de_modelos(p: Proveedor) -> &'static str {
    match p {
        Proveedor::Claude => claude::URL_MODELOS,
        Proveedor::DeepSeek => deepseek::URL_MODELOS,
    }
}

/// **Comprueba la clave sin gastar** (la lista de modelos) y avisa del
/// desenlace como una peticion mas. Devuelve lo mismo que avisa. Bloquea:
/// desde un hilo de fondo.
pub fn comprobar(p: Proveedor, clave: &str) -> Option<u32> {
    comprobar_en(p, clave, url_de_modelos(p))
}

pub fn comprobar_en(p: Proveedor, clave: &str, url: &str) -> Option<u32> {
    let r = http::pedir("GET", url, &p.cabeceras(clave.trim()), &[], 256 * 1024);
    if let Err(http::Fallo::Red(d)) = &r {
        tracing::debug!(%d, "estado de las IA: sin conexion con {}", p.nombre());
    }
    let codigo = match &r {
        // `pedir` da los 2xx como `Ok` con su codigo.
        Ok(c) => Some(c.codigo),
        otro => desenlace(otro),
    };
    avisar(p, codigo);
    codigo
}

/// Lo que se suma al tope de la respuesta para que el modelo pueda pensar.
pub const RESERVA_PENSAR: u32 = 8_192;

/// La API no admitio el modo estricto: mientras dure la app, sin el.
static ESTRICTO_APAGADO: AtomicBool = AtomicBool::new(false);

/// Cuanto se espera antes de cada reintento (si el servidor no dice otra
/// cosa con `retry-after`).
pub const ESPERAS: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(4)];

/// Lo mas que se espera por un `retry-after`: mas que esto y es mejor
/// decirselo al usuario.
const ESPERA_MAXIMA: Duration = Duration::from_secs(20);

/// Lo que se hace tras un intento fallido.
enum Intento {
    /// Algo pasajero (429, 5xx, red): otra vez tras esperar.
    Reintentar {
        error: ErrorIa,
        esperar: Option<Duration>,
    },
    /// Se cambio un ajuste de la peticion (sin pensar): otra
    /// vez ya.
    Cambiar(ErrorIa),
    /// No tiene arreglo aqui.
    Fallo(ErrorIa),
}

/// **El aviso para el usuario** de un codigo HTTP, y si vale la pena
/// reintentar.
pub fn clasificar(p: Proveedor, codigo: u32, cuerpo: &str) -> (String, bool) {
    let detalle = serde_json::from_str::<Value>(cuerpo)
        .ok()
        .and_then(|v| {
            v.pointer("/error/message")
                .or_else(|| v.get("message"))
                .and_then(Value::as_str)
                .map(str::to_string)
        })
        .unwrap_or_else(|| cuerpo.chars().take(160).collect());
    let bajo = detalle.to_lowercase();
    let n = p.nombre();
    // Lo que contesta el servidor de PinDesk (`servidor/pindesk`) cuando se
    // pregunta con la sesion de la cuenta.
    match bajo.as_str() {
        "cupo_de_hoy_agotado" => {
            return (
                "Ya hiciste hoy todas las preguntas del asistente de tu cuenta. Manana tienes mas, o pon tu propia clave en Ajustes → Asistente.".into(),
                false,
            );
        }
        "asistente_no_disponible" | "cuenta_bloqueada" => {
            return (
                "El asistente no esta disponible con tu cuenta. Mira tu plan en Ajustes → Cuenta, o pon tu propia clave en Ajustes → Asistente.".into(),
                false,
            );
        }
        "sin_sesion" => {
            return (
                "La sesion de tu cuenta caduco: vuelve a entrar en Ajustes → Cuenta.".into(),
                false,
            );
        }
        "sin_clave_de_claude" => {
            return (
                "El servidor de PinDesk aun no tiene el asistente listo. Prueba mas tarde o pon tu propia clave en Ajustes → Asistente.".into(),
                false,
            );
        }
        _ => {}
    }
    let sin_saldo =
        codigo == 402 || bajo.contains("credit balance") || bajo.contains("insufficient balance");
    match codigo {
        _ if sin_saldo => (
            format!(
                "Tu cuenta de {n} no tiene saldo. Recargala en su web o vuelve al asistente local en Ajustes → Asistente."
            ),
            false,
        ),
        401 => (
            format!(
                "{n} no acepta la clave: esta mal copiada o se revoco. Pega otra en Ajustes → Asistente."
            ),
            false,
        ),
        403 => (
            format!(
                "La clave de {n} no tiene permiso para usar este modelo. Revisa tu cuenta o usa otra clave."
            ),
            false,
        ),
        404 => (
            format!("{n} ya no ofrece el modelo que usa PinDesk. Actualiza PinDesk."),
            false,
        ),
        413 => (
            format!("La peticion es demasiado grande para {n}; prueba con una foto mas pequena."),
            false,
        ),
        429 => (
            format!("Demasiadas peticiones seguidas a {n}; espera un momento y vuelve a pedirlo."),
            true,
        ),
        500 | 502 | 503 | 504 | 529 => (
            format!("{n} esta saturado o fallo; vuelve a intentarlo en un rato."),
            true,
        ),
        _ => {
            tracing::warn!(codigo, %detalle, "asistente: la nube rechazo la peticion");
            (
                format!(
                    "{n} no acepto la peticion. Prueba a pedirlo de otra forma o vuelve al asistente local en Ajustes → Asistente."
                ),
                false,
            )
        }
    }
}

/// **El motor de la nube.** Uno por proveedor y clave; se puede compartir
/// entre hilos (cada `completar` es una peticion HTTP independiente).
pub struct MotorNube {
    proveedor: Proveedor,
    clave: String,
    url: String,
    /// Lo que la API pide que se le devuelva y el `Mensaje` comun no lleva:
    /// los bloques de Claude (pensamiento firmado incluido) o el
    /// `reasoning_content` de DeepSeek, por id de la primera llamada.
    memoria: Mutex<HashMap<String, Value>>,
    /// Si piensa (Claude adaptativo, DeepSeek `thinking`). Lo apaga un turno
    /// simple ([`MotorNube::pensando`]) y, en DeepSeek, que pida un
    /// razonamiento que no hay.
    pensar: AtomicBool,
    esperas: Vec<Duration>,
    /// Sin pensar y con el menor esfuerzo: para preguntas cortas de una
    /// vuelta (el LaTeX de un recorte, `hoja::vision`), donde pensar solo
    /// anade segundos.
    ligero: bool,
    /// Otro modelo del mismo proveedor (el critico de respaldo,
    /// [`claude::MODELO_CRITICO`]); `None`: el de siempre.
    modelo: Option<&'static str>,
    /// **Por el servidor de PinDesk** (7-nov-2026, [`MotorNube::por_el_servidor`]):
    /// `clave` es la sesion de la cuenta y va como `Authorization: Bearer`;
    /// el servidor pone su clave de Claude y cuenta el cupo del dia.
    por_el_servidor: bool,
    /// DeepSeek en modo estricto ([`deepseek::estrictas`]): el agente.
    estricto: bool,
    /// **La calidad** ([`calidad::Ruta`], 12-nov-2026): con Claude, el modelo
    /// y el esfuerzo de cada vuelta; manda sobre `modelo`.
    ruta: Option<std::sync::Arc<calidad::Ruta>>,
    /// El modelo que contesto la ultima vuelta (lo dice `message_start`).
    servido: Mutex<Option<String>>,
    /// A quien decirselo cuando cambia (la pastilla del chat).
    al_servir: Option<AlServir>,
    /// **Las peticiones que el servidor cuenta como una** (11-nov-2026, la
    /// llamada con IA, Android v0.206.0): por el servidor, va en
    /// `x-pindesk-grupo` y solo la primera del grupo gasta cupo. Con una
    /// clave propia no se manda.
    grupo: Option<String>,
    /// **Solo las imagenes de lo ultimo mirado** (DeepSeek, la pildora;
    /// Android `sistemaPropio`): las vueltas siguientes no vuelven a mandar
    /// las capturas de antes ([`vision::con_imagen`]).
    solo_la_ultima_imagen: bool,
}

/// A quien avisar del modelo que contesto ([`MotorNube::al_servir`]).
pub type AlServir = std::sync::Arc<dyn Fn(&str) + Send + Sync>;

/// **La web, apagada** en este proceso: la cuenta de Claude contesto que no
/// la tiene activada (400 «Web search is not enabled for this
/// organization»). Desde entonces las peticiones van sin ella.
static WEB_APAGADA: AtomicBool = AtomicBool::new(false);

/// Si el asistente puede usar la web (la cuenta no la rechazo).
pub fn web_disponible() -> bool {
    !WEB_APAGADA.load(Ordering::Relaxed)
}

/// **Si un 400 de Claude dice que la busqueda o la lectura web no estan
/// habilitadas** para la organizacion de la clave (Consola de Claude →
/// Capabilities; `Nube.webApagadaEnLaCuenta` de Android v0.203). Entonces
/// toda peticion con esas herramientas da 400, hasta un «hola»: se repite
/// sin ellas. Que hable de la web no basta (un `web_search` mal pedido no
/// es una cuenta sin web): tiene que decir que no esta habilitada.
pub fn web_apagada_en_la_cuenta(cuerpo: &str) -> bool {
    let b = cuerpo.to_lowercase();
    let de_la_web = ["web search", "web_search", "web fetch", "web_fetch"]
        .iter()
        .any(|p| b.contains(p));
    de_la_web
        && ["not enabled", "disabled", "not available", "not allowed"]
            .iter()
            .any(|p| b.contains(p))
}

/// **El motivo de un rechazo, para el registro** (Android v0.203 y el
/// servidor): `tipo: mensaje` del error de la API, o el principio del
/// cuerpo; 300 letras como mucho. Al usuario no se le ensena (puede traer
/// trozos tecnicos) y nunca lleva lo que se pregunto: es la respuesta.
pub fn motivo_del_rechazo(cuerpo: &str) -> String {
    let error = serde_json::from_str::<Value>(cuerpo)
        .ok()
        .and_then(|v| v.get("error").cloned());
    let motivo = match error {
        Some(e) if e.get("message").is_some() => format!(
            "{}: {}",
            e.get("type").and_then(Value::as_str).unwrap_or("error"),
            e.get("message").and_then(Value::as_str).unwrap_or("")
        ),
        Some(Value::String(e)) => e,
        _ => cuerpo.to_string(),
    };
    motivo.chars().take(300).collect()
}

/// Quita del cuerpo de Claude las herramientas de la web (y `tools` si se
/// queda vacio, que la API no lo admite).
fn sin_la_web(c: &mut Value) {
    let Some(tools) = c.get_mut("tools").and_then(Value::as_array_mut) else {
        return;
    };
    tools.retain(|t| {
        !t.get("type")
            .and_then(Value::as_str)
            .is_some_and(|x| x.starts_with("web_"))
    });
    if tools.is_empty()
        && let Some(m) = c.as_object_mut()
    {
        m.remove("tools");
        m.remove("tool_choice");
    }
}

impl std::fmt::Debug for MotorNube {
    // A mano: la clave nunca sale por `{:?}` (ni a un registro).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MotorNube")
            .field("proveedor", &self.proveedor)
            .field("clave", &claves::enmascarar(&self.clave))
            .field("url", &self.url)
            .field("modelo", &self.modelo)
            .field("por_el_servidor", &self.por_el_servidor)
            .finish()
    }
}

impl MotorNube {
    pub fn nuevo(proveedor: Proveedor, clave: impl Into<String>) -> MotorNube {
        MotorNube {
            proveedor,
            clave: clave.into().trim().to_string(),
            url: proveedor.url().to_string(),
            memoria: Mutex::new(HashMap::new()),
            pensar: AtomicBool::new(true),
            esperas: ESPERAS.to_vec(),
            ligero: false,
            modelo: None,
            por_el_servidor: false,
            estricto: false,
            ruta: None,
            servido: Mutex::new(None),
            al_servir: None,
            grupo: None,
            solo_la_ultima_imagen: false,
        }
    }

    /// **Con la calidad de las respuestas** ([`calidad::Ruta`]): con Claude,
    /// cada vuelta elige su modelo y su esfuerzo. Con DeepSeek no hace nada.
    pub fn con_calidad(mut self, ruta: std::sync::Arc<calidad::Ruta>) -> MotorNube {
        self.ruta = Some(ruta);
        self
    }

    /// A quien avisar del modelo que contesto de verdad (el respaldo, o el
    /// que puso el servidor de PinDesk).
    pub fn al_servir(mut self, f: AlServir) -> MotorNube {
        self.al_servir = Some(f);
        self
    }

    /// El modelo que contesto la ultima vuelta, si ya hubo una.
    pub fn servido(&self) -> Option<String> {
        self.servido.lock().ok().and_then(|s| s.clone())
    }

    /// **Claude por el servidor de PinDesk** (`servidor/pindesk`, como el
    /// asistente de Android con la cuenta): `POST <servidor>/v1/messages`,
    /// igual que la API de Anthropic, con la sesion de la cuenta en vez de
    /// una clave propia. El servidor elige el modelo de su lista, pone el
    /// tope de la respuesta y cuenta el cupo del dia.
    pub fn por_el_servidor(servidor: &str, sesion: impl Into<String>) -> MotorNube {
        let mut m = MotorNube::nuevo(Proveedor::Claude, sesion);
        m.url = format!("{}/v1/messages", servidor.trim_end_matches('/'));
        m.por_el_servidor = true;
        m
    }

    /// Si pregunta por el servidor de PinDesk (y no con una clave propia).
    pub fn es_por_el_servidor(&self) -> bool {
        self.por_el_servidor
    }

    fn cabeceras(&self) -> Vec<(&'static str, String)> {
        if self.por_el_servidor {
            let mut c = vec![
                ("Authorization", format!("Bearer {}", self.clave)),
                ("anthropic-version", claude::VERSION_API.to_string()),
            ];
            if let Some(g) = &self.grupo {
                c.push(("x-pindesk-grupo", g.clone()));
            }
            c
        } else {
            self.proveedor.cabeceras(&self.clave)
        }
    }

    /// **En un grupo** (la llamada con IA): por el servidor, todas sus
    /// peticiones cuentan un uso del cupo (`x-pindesk-grupo`). El servidor
    /// solo acepta `[A-Za-z0-9:_-]{8,80}`; otro se ignora.
    pub fn con_grupo(mut self, grupo: impl Into<String>) -> MotorNube {
        let g = grupo.into();
        let vale = (8..=80).contains(&g.len())
            && g.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b':' | b'_' | b'-'));
        self.grupo = vale.then_some(g);
        self
    }

    /// Otra direccion (el servidor falso de las pruebas).
    pub fn con_url(mut self, url: impl Into<String>) -> MotorNube {
        self.url = url.into();
        self
    }

    /// Otras esperas entre reintentos (las pruebas no esperan segundos).
    pub fn con_esperas(mut self, esperas: Vec<Duration>) -> MotorNube {
        self.esperas = esperas;
        self
    }

    /// **Sin pensar** este turno (`crate::complejidad`: la tarea es simple),
    /// con el esfuerzo de siempre. `pensar: false` es eso; `true` lo deja
    /// como esta.
    pub fn pensando(self, pensar: bool) -> MotorNube {
        if !pensar {
            self.pensar.store(false, Ordering::Relaxed);
        }
        self
    }

    /// **Que las acciones salgan con la forma exacta de su esquema** (DeepSeek;
    /// Claude ya lo hace bien solo).
    pub fn estricto(mut self) -> MotorNube {
        self.estricto = true;
        self
    }

    /// **Ligero**: sin pensar y con el menor esfuerzo (ver `ligero`).
    pub fn ligero(mut self) -> MotorNube {
        self.ligero = true;
        self.pensar = AtomicBool::new(false);
        self
    }

    /// **Otro modelo** del mismo proveedor y con la misma clave (el critico
    /// de respaldo de la revision: [`claude::MODELO_CRITICO`]).
    pub fn con_modelo(mut self, modelo: &'static str) -> MotorNube {
        self.modelo = Some(modelo);
        self
    }

    /// **Ligero con las imagenes** (DeepSeek, la pildora): solo van las de lo
    /// ultimo mirado; las de antes, una nota ([`vision::IMAGEN_ANTERIOR`]).
    pub fn solo_la_ultima_imagen(mut self) -> MotorNube {
        self.solo_la_ultima_imagen = true;
        self
    }

    pub fn proveedor(&self) -> Proveedor {
        self.proveedor
    }

    /// Si es el flash de DeepSeek (el que ve; V4 Pro no).
    fn es_el_flash(&self) -> bool {
        self.proveedor == Proveedor::DeepSeek && self.modelo.is_none_or(|m| m == deepseek::MODELO)
    }

    /// El modelo fuerte del mismo proveedor: Sonnet con Claude, V4 Pro con
    /// DeepSeek (el del jefe y del critico).
    pub fn modelo_fuerte(p: Proveedor) -> &'static str {
        match p {
            Proveedor::Claude => claude::MODELO_CRITICO,
            Proveedor::DeepSeek => deepseek::MODELO_PRO,
        }
    }

    /// **Este mismo motor con el modelo fuerte** (crear una miniapp, un PDF o
    /// un plano, 7-nov-2026): la misma conexion, clave y forma de pensar;
    /// solo cambia el modelo.
    pub fn fuerte(&self) -> MotorNube {
        MotorNube {
            proveedor: self.proveedor,
            clave: self.clave.clone(),
            url: self.url.clone(),
            memoria: Mutex::new(HashMap::new()),
            pensar: AtomicBool::new(self.pensar.load(Ordering::Relaxed)),
            esperas: self.esperas.clone(),
            ligero: self.ligero,
            modelo: Some(MotorNube::modelo_fuerte(self.proveedor)),
            // Por el servidor sigue por el servidor (alli se decide el modelo).
            por_el_servidor: self.por_el_servidor,
            estricto: self.estricto,
            // Con la calidad, la ruta sigue mandando (sube a Opus al crear).
            ruta: self.ruta.clone(),
            servido: Mutex::new(None),
            al_servir: self.al_servir.clone(),
            grupo: self.grupo.clone(),
            solo_la_ultima_imagen: self.solo_la_ultima_imagen,
        }
    }

    fn cuerpo(&self, p: &Peticion) -> Value {
        let memoria = self.memoria.lock().map(|m| m.clone()).unwrap_or_default();
        // El tope del agente (`agente::tope_de_tokens`) es para la RESPUESTA;
        // en la nube el pensamiento cuenta dentro del mismo `max_tokens`, asi
        // que se le suma su reserva. Las listas acotadas (`agente::con_topes`)
        // llegan ya en las herramientas de la peticion.
        // Sin pensar no hace falta sitio para el pensamiento.
        let pensar = self.pensar.load(Ordering::Relaxed);
        // **El modelo y el esfuerzo de esta vuelta** (Claude): los de la ruta
        // de calidad o, sin ella, los de siempre. Ligero baja el esfuerzo,
        // salvo en el modo Maxima.
        let (modelo, esfuerzo) = match &self.ruta {
            Some(r) if self.proveedor == Proveedor::Claude => {
                let e = r.para(p);
                let bajo = self.ligero && r.modo != calidad::Modo::Maxima;
                (e.modelo, if bajo { "low" } else { e.esfuerzo })
            }
            _ => (
                self.modelo.unwrap_or(claude::MODELO),
                if self.ligero { "low" } else { claude::ESFUERZO },
            ),
        };
        // Opus/Sonnet 5.5 piensan siempre: su reserva va aunque no se ensene.
        let piensa_igual = self.proveedor == Proveedor::Claude && calidad::con_respaldo(modelo);
        let reserva = if self.ligero || (!pensar && !piensa_igual) {
            0
        } else {
            RESERVA_PENSAR
        };
        let max = p
            .max_tokens
            .saturating_add(reserva)
            .min(self.proveedor.max_tokens());
        let mut c = match self.proveedor {
            Proveedor::Claude => {
                claude::cuerpo_con(p, &memoria, max, modelo, esfuerzo, pensar && !self.ligero)
            }
            Proveedor::DeepSeek if self.es_el_flash() => deepseek::cuerpo_con(
                p,
                &memoria,
                pensar,
                max,
                vision::actual(),
                self.solo_la_ultima_imagen,
            ),
            // Otro modelo de DeepSeek (V4 Pro): como antes de la vision del
            // flash, los resultados de herramienta solo con su texto.
            Proveedor::DeepSeek => {
                let mut solo_texto = p.clone();
                solo_texto.mensajes = vision::sin_las_de_los_resultados(&p.mensajes);
                deepseek::cuerpo_con(&solo_texto, &memoria, pensar, max, vision::actual(), false)
            }
        };
        if self.proveedor == Proveedor::Claude && !web_disponible() {
            sin_la_web(&mut c);
        }
        if self.proveedor == Proveedor::DeepSeek
            && let Some(m) = self.modelo
        {
            c["model"] = Value::String(m.into());
        }
        if self.estricto
            && self.proveedor == Proveedor::DeepSeek
            && !self.por_el_servidor
            && !ESTRICTO_APAGADO.load(Ordering::Relaxed)
            && !p.herramientas.is_empty()
            && let Some(h) = deepseek::estrictas(&p.herramientas)
        {
            c["tools"] = Value::Array(h);
        }
        // El agente piensa poco: lo justo para encadenar pasos (su guia,
        // mirada el 1-ene-2027: `low`, `high` o `max`).
        if self.estricto && c.get("reasoning_effort").is_some() {
            c["reasoning_effort"] = Value::from("low");
        }
        c
    }

    /// **Que la nube tenga ya leido lo fijo** (las instrucciones y las
    /// herramientas de `p`) y la conexion abierta, antes de la primera
    /// pregunta. No escribe nada, asi que no contesta ni cobra respuesta. Con
    /// DeepSeek (que recuerda solo) y por el servidor, solo abre la conexion.
    pub fn calentar(&self, p: &Peticion) {
        if self.proveedor != Proveedor::Claude || self.por_el_servidor {
            if !self.por_el_servidor {
                comprobar(self.proveedor, &self.clave);
            }
            return;
        }
        let mut c = self.cuerpo(p);
        c["max_tokens"] = Value::from(0);
        // Sin ella no se admite `stream`.
        if let Some(o) = c.as_object_mut() {
            o.remove("stream");
        }
        // Lo que se recuerda acaba en las instrucciones, no en el relleno.
        if let Some(b) = c.pointer_mut("/messages/0/content/0").and_then(Value::as_object_mut) {
            b.remove("cache_control");
        }
        let Ok(cuerpo) = serde_json::to_vec(&c) else { return };
        let mut cabeceras = self.cabeceras();
        let betas = claude::betas_de(&c);
        if !betas.is_empty() {
            cabeceras.push(("anthropic-beta", betas.join(",")));
        }
        let pedido = http::Pedido { url: &self.url, cabeceras, cuerpo: &cuerpo };
        if let Err(e) = http::enviar(&pedido, &mut |_| Seguir::Si) {
            tracing::debug!(?e, "asistente: no se pudo preparar la conversacion");
        }
    }

    fn recordar(&self, id: &str, v: Value) {
        if let Ok(mut m) = self.memoria.lock() {
            // Una conversacion larga no hace crecer esto sin fin: lo viejo ya
            // no se reenvia (el chat solo manda texto de los turnos de antes).
            if m.len() > 256 {
                m.clear();
            }
            m.insert(id.to_string(), v);
        }
    }

    fn nube(&self, m: impl Into<String>) -> ErrorIa {
        ErrorIa::Nube(m.into())
    }

    /// Un intento: una peticion HTTP entera.
    fn una_vez(
        &self,
        p: &Peticion,
        al_trozo: &mut dyn FnMut(&Trozo) -> Seguir,
        emitido: &mut bool,
    ) -> Result<Respuesta, Intento> {
        // El escalon de las imagenes de DeepSeek con que va, y si lleva alguna
        // (solo el flash baja de escalon si las rechaza).
        let escalon = vision::actual();
        let imagenes = if self.es_el_flash() && escalon != vision::Vision::Sin {
            vision::imagenes(&p.mensajes, self.solo_la_ultima_imagen)
        } else {
            (false, false)
        };
        let json = self.cuerpo(p);
        let cuerpo = serde_json::to_vec(&json)
            .map_err(|e| Intento::Fallo(ErrorIa::Protocolo(e.to_string())))?;
        let mut grabacion = Grabacion::nueva(self.proveedor, &cuerpo);
        let mut cabeceras = self.cabeceras();
        if self.proveedor == Proveedor::Claude {
            let betas = claude::betas_de(&json);
            if !betas.is_empty() {
                cabeceras.push(("anthropic-beta", betas.join(",")));
            }
        }
        let estricta = json.pointer("/tools/0/function/strict").is_some();
        let pedido = http::Pedido {
            url: if estricta && self.url == deepseek::URL { deepseek::URL_ESTRICTA } else { &self.url },
            cabeceras,
            cuerpo: &cuerpo,
        };
        let n = self.proveedor.nombre();
        match self.proveedor {
            Proveedor::Claude => {
                let mut lector = claude::Lector::nuevo();
                let mut roto: Option<ErrorIa> = None;
                let r = http::enviar(&pedido, &mut |b| match lector.meter(grabacion.pasar(b)) {
                    Ok(trozos) => {
                        for t in trozos {
                            *emitido = true;
                            if al_trozo(&t) == Seguir::Parar {
                                return Seguir::Parar;
                            }
                        }
                        Seguir::Si
                    }
                    Err(e) => {
                        roto = Some(e);
                        Seguir::Parar
                    }
                });
                let cortado = self.resultado_http(r, escalon, imagenes)?;
                if let Some(e) = roto {
                    return Err(Intento::Fallo(e));
                }
                if let Some(e) = lector.error.clone() {
                    // `overloaded_error` y `api_error` a mitad del flujo son
                    // pasajeros; lo demas, no.
                    let pasajero = matches!(
                        e.tipo.as_str(),
                        "overloaded_error" | "api_error" | "rate_limit_error"
                    );
                    tracing::warn!(tipo = %e.tipo, mensaje = %e.mensaje, "asistente: error a mitad del flujo");
                    let error = self.nube(format!(
                        "{n} fallo a mitad de la respuesta; vuelve a pedirlo."
                    ));
                    return Err(if pasajero {
                        Intento::Reintentar {
                            error,
                            esperar: None,
                        }
                    } else {
                        Intento::Fallo(error)
                    });
                }
                if !cortado && !lector.acabado {
                    return Err(Intento::Reintentar {
                        error: self.nube(format!(
                            "La respuesta de {n} llego cortada; vuelve a pedirlo."
                        )),
                        esperar: None,
                    });
                }
                let salida = lector.acabar(cortado);
                if let Some(m) = &salida.modelo {
                    let nuevo = self
                        .servido
                        .lock()
                        .map(|mut s| {
                            let nuevo = s.as_deref() != Some(m.as_str());
                            *s = Some(m.clone());
                            nuevo
                        })
                        .unwrap_or(false);
                    if nuevo && let Some(f) = &self.al_servir {
                        f(m);
                    }
                }
                let mut r = salida.respuesta;
                match salida.motivo.as_deref() {
                    Some("refusal") => {
                        // Nada de lo que pidio se ejecuta: un rechazo puede
                        // cortar una llamada a medias.
                        let aviso = format!(
                            "{}{n} no quiso hacer esto{}. Prueba a pedirlo de otra forma.",
                            if r.texto.is_empty() { "" } else { "\n\n" },
                            salida
                                .categoria
                                .map(|_| " (su filtro de seguridad lo paro)".to_string())
                                .unwrap_or_default()
                        );
                        let _ = al_trozo(&Trozo::Texto(aviso.clone()));
                        r.texto.push_str(&aviso);
                        r.llamadas.clear();
                        r.fin = Fin::Natural;
                        return Ok(r);
                    }
                    Some("max_tokens") if !r.llamadas.is_empty() => {
                        // El agente lo trata como llamada rota y pide repetirla
                        // mas corta (ver `agente::llamada_rota`).
                        return Err(Intento::Fallo(ErrorIa::Protocolo(
                            "la tool call salio cortada por max_tokens: JSON incompleto".into(),
                        )));
                    }
                    _ => {}
                }
                if r.fin != Fin::Cortado
                    && let Some(primera) = r.llamadas.first()
                {
                    self.recordar(&primera.id, Value::Array(salida.bloques));
                }
                Ok(r)
            }
            Proveedor::DeepSeek => {
                let mut acum = Acumulador::nuevo();
                let mut roto: Option<ErrorIa> = None;
                let mut filtro = dsml::Filtro::default();
                let r = http::enviar(&pedido, &mut |b| match acum.meter(grabacion.pasar(b)) {
                    Ok(trozos) => {
                        for t in trozos {
                            // Una llamada escrita como texto no se ensena.
                            let t = match t {
                                Trozo::Texto(x) => match filtro.pasar(&x) {
                                    x if x.is_empty() => continue,
                                    x => Trozo::Texto(x),
                                },
                                t => t,
                            };
                            *emitido = true;
                            if al_trozo(&t) == Seguir::Parar {
                                return Seguir::Parar;
                            }
                        }
                        Seguir::Si
                    }
                    Err(e) => {
                        roto = Some(e);
                        Seguir::Parar
                    }
                });
                // No le gusto algun esquema (o ya no esta la beta): se repite
                // como siempre, y se recuerda.
                if estricta
                    && let Err(http::Fallo::Http { codigo: 400 | 404 | 422, cuerpo, .. }) = &r
                    && !(imagenes.0 && vision::imagen_rechazada(cuerpo))
                {
                    tracing::warn!(motivo = %motivo_del_rechazo(cuerpo), "asistente: {n} no admitio el modo estricto; se sigue sin el");
                    ESTRICTO_APAGADO.store(true, Ordering::Relaxed);
                    return Err(Intento::Cambiar(self.nube("No se pudo contestar; vuelve a pedirlo.")));
                }
                let cortado = self.resultado_http(r, escalon, imagenes)?;
                if let Some(e) = roto {
                    tracing::warn!(%e, "asistente: error a mitad del flujo");
                    let error = self.nube(format!(
                        "{n} fallo a mitad de la respuesta; vuelve a pedirlo."
                    ));
                    return Err(Intento::Reintentar {
                        error,
                        esperar: None,
                    });
                }
                if !cortado && !acum.acabado() && !*emitido {
                    return Err(Intento::Reintentar {
                        error: self.nube(format!(
                            "La respuesta de {n} llego vacia; vuelve a pedirlo."
                        )),
                        esperar: None,
                    });
                }
                let mut r = acum.respuesta(cortado);
                let resto = filtro.acabar();
                if !resto.is_empty() {
                    let _ = al_trozo(&Trozo::Texto(resto));
                }
                let visible = dsml::sin_marcas(&r.texto).len();
                let escrita = visible < r.texto.trim_end().len();
                if escrita {
                    let escritas = if cortado { Vec::new() } else { dsml::llamadas(&r.texto) };
                    tracing::warn!(cuantas = escritas.len(), "asistente: {n} escribio las llamadas en vez de hacerlas");
                    r.texto.truncate(visible);
                    if r.llamadas.is_empty() && !escritas.is_empty() {
                        for l in &escritas {
                            let _ = al_trozo(&Trozo::Llamando { nombre: l.nombre.clone() });
                        }
                        r.llamadas = escritas;
                        r.fin = Fin::Herramientas;
                    } else if r.texto.is_empty() && r.llamadas.is_empty() && !cortado {
                        // Solo habia una llamada rota: otra vez.
                        return Err(Intento::Reintentar {
                            error: self.nube(format!("La respuesta de {n} llego rota; vuelve a pedirlo.")),
                            esperar: None,
                        });
                    }
                }
                if estricta || escrita {
                    for l in &mut r.llamadas {
                        if let Some(h) = p.herramientas.iter().find(|h| h.nombre == l.nombre) {
                            l.argumentos = deepseek::sin_vacios(&l.argumentos, &h.parametros);
                        }
                    }
                }
                if r.fin != Fin::Cortado
                    && self.pensar.load(Ordering::Relaxed)
                    && let Some(primera) = r.llamadas.first()
                {
                    self.recordar(&primera.id, Value::String(r.pensamiento.clone()));
                }
                Ok(r)
            }
        }
    }

    /// Lo que dijo la capa HTTP, ya como intento. `escalon` e `imagenes` (si
    /// la peticion llevaba imagenes, y si alguna en un resultado): para que
    /// un 400 de DeepSeek que las rechaza baje un escalon y se repita.
    fn resultado_http(
        &self,
        r: Result<bool, http::Fallo>,
        escalon: vision::Vision,
        imagenes: (bool, bool),
    ) -> Result<bool, Intento> {
        let n = self.proveedor.nombre();
        // El puntito del estado de las IA: lo que contesto el servidor.
        avisar(self.proveedor, desenlace(&r));
        match r {
            Ok(cortado) => Ok(cortado),
            Err(http::Fallo::Red(d)) => Err(Intento::Reintentar {
                error: {
                    tracing::warn!(%d, "asistente: sin conexion con la nube");
                    self.nube(format!("No hay conexion con {n}. Mira la red o vuelve al asistente local en Ajustes → Asistente."))
                },
                esperar: None,
            }),
            Err(http::Fallo::Http {
                codigo,
                cuerpo,
                esperar,
            }) => {
                let bajo = cuerpo.to_lowercase();
                if codigo == 400
                    && self.proveedor == Proveedor::Claude
                    && web_apagada_en_la_cuenta(&cuerpo)
                    && !WEB_APAGADA.swap(true, Ordering::Relaxed)
                {
                    // La cuenta no tiene la web activada (Consola de Claude →
                    // Capabilities): se sigue sin ella, sin romper el chat, y
                    // se recuerda mientras dure la app.
                    tracing::warn!(
                        motivo = %motivo_del_rechazo(&cuerpo),
                        "asistente: la cuenta de {n} no tiene la web activada; se sigue sin la web"
                    );
                    return Err(Intento::Cambiar(
                        self.nube(clasificar(self.proveedor, codigo, &cuerpo).0),
                    ));
                }
                // **DeepSeek no admitio las imagenes** (Android `0ed8ffc8`):
                // con las de un resultado, primero en un mensaje del usuario;
                // si no, sin ellas (y lo que se mira vuelve al OCR). Se
                // recuerda mientras dure la app.
                if codigo == 400
                    && self.proveedor == Proveedor::DeepSeek
                    && imagenes.0
                    && vision::imagen_rechazada(&cuerpo)
                {
                    let queda = vision::bajar_a(escalon.siguiente(imagenes.1));
                    tracing::warn!(
                        ?escalon,
                        ?queda,
                        motivo = %motivo_del_rechazo(&cuerpo),
                        "asistente: {n} no admitio las imagenes; se sigue con menos"
                    );
                    return Err(Intento::Cambiar(
                        self.nube(clasificar(self.proveedor, codigo, &cuerpo).0),
                    ));
                }
                if codigo == 400
                    && self.proveedor == Proveedor::DeepSeek
                    && bajo.contains("reasoning")
                    && self.pensar.swap(false, Ordering::Relaxed)
                {
                    tracing::warn!(
                        "asistente: {n} pidio un razonamiento que no habia; se sigue sin pensar"
                    );
                    return Err(Intento::Cambiar(
                        self.nube(clasificar(self.proveedor, codigo, &cuerpo).0),
                    ));
                }
                let (aviso, pasajero) = clasificar(self.proveedor, codigo, &cuerpo);
                // El motivo, al registro (al usuario va el aviso en palabras).
                tracing::warn!(
                    codigo,
                    motivo = %motivo_del_rechazo(&cuerpo),
                    "asistente: {n} contesto con error"
                );
                let error = self.nube(aviso);
                Err(if pasajero {
                    Intento::Reintentar { error, esperar }
                } else {
                    Intento::Fallo(error)
                })
            }
        }
    }
}

impl Motor for MotorNube {
    fn catalogo_completo(&self) -> bool {
        true
    }

    fn para_crear(&self) -> Option<std::sync::Arc<dyn Motor>> {
        Some(std::sync::Arc::new(self.fuerte()))
    }

    fn a_la_vez(&self) -> usize {
        match self.proveedor() {
            Proveedor::Claude => 8,
            Proveedor::DeepSeek => 3,
        }
    }

    /// Claude Haiku 5.5, Sonnet y DeepSeek V4.1 Flash ven imagenes;
    /// DeepSeek V4 Pro (el jefe con DeepSeek) no. El flash, mientras su API
    /// las admita ([`vision::ve`]): si las rechazo, lo que se mira va en
    /// texto (OCR y datos).
    fn ve_imagenes(&self) -> bool {
        match self.proveedor {
            Proveedor::Claude => true,
            Proveedor::DeepSeek => self.es_el_flash() && vision::ve(),
        }
    }

    fn completar(
        &self,
        p: &Peticion,
        al_trozo: &mut dyn FnMut(&Trozo) -> Seguir,
    ) -> Result<Respuesta, ErrorIa> {
        if self.clave.is_empty() {
            return Err(ErrorIa::Nube(format!(
                "Falta la clave de {}: pegala en Ajustes → Asistente.",
                self.proveedor.nombre()
            )));
        }
        let mut reintentos = 0;
        let mut cambios = 0;
        loop {
            let mut emitido = false;
            match self.una_vez(p, al_trozo, &mut emitido) {
                Ok(r) => return Ok(r),
                Err(Intento::Fallo(e)) => return Err(e),
                Err(Intento::Cambiar(e)) => {
                    // Hasta tres: sin la web o sin pensar, y los dos escalones
                    // de las imagenes de DeepSeek.
                    if emitido || cambios >= 3 {
                        return Err(e);
                    }
                    cambios += 1;
                }
                Err(Intento::Reintentar { error, esperar }) => {
                    // Con algo ya en la burbuja no se repite: saldria doble.
                    if emitido || reintentos >= self.esperas.len() {
                        return Err(error);
                    }
                    let espera = esperar.unwrap_or(self.esperas[reintentos]);
                    if espera > ESPERA_MAXIMA {
                        return Err(error);
                    }
                    reintentos += 1;
                    std::thread::sleep(espera);
                }
            }
        }
    }
}

/// **Grabar lo que va y viene**, para diagnosticar: con `PINDESK_IA_GRABAR=<carpeta>`
/// cada peticion deja su cuerpo JSON (`*-peticion.json`) y la respuesta SSE
/// cruda (`*-respuesta.sse`). Las cabeceras (la clave) NUNCA se graban.
/// Sin la variable no hace nada.
struct Grabacion {
    respuesta: Option<std::fs::File>,
}

impl Grabacion {
    fn nueva(p: Proveedor, cuerpo: &[u8]) -> Grabacion {
        let Some(dir) = std::env::var_os("PINDESK_IA_GRABAR").map(std::path::PathBuf::from) else {
            return Grabacion { respuesta: None };
        };
        let _ = std::fs::create_dir_all(&dir);
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, Ordering::SeqCst);
        let base = dir.join(format!("{}-{}-{n:03}", p.id(), std::process::id()));
        let _ = std::fs::write(base.with_extension("peticion.json"), cuerpo);
        Grabacion {
            respuesta: std::fs::File::create(base.with_extension("respuesta.sse")).ok(),
        }
    }

    /// Apunta `b` y lo devuelve, para leerlo a la vez.
    fn pasar<'a>(&mut self, b: &'a [u8]) -> &'a [u8] {
        if let Some(f) = &mut self.respuesta {
            use std::io::Write;
            let _ = f.write_all(b);
        }
        b
    }
}

/// **«Probar»**: una llamada minima con la clave. `Ok` con una frase para
/// ensenar; `Err` con el aviso de que paso.
pub fn probar(p: Proveedor, clave: &str) -> Result<String, String> {
    probar_en(p, clave, p.url())
}

pub fn probar_en(p: Proveedor, clave: &str, url: &str) -> Result<String, String> {
    let clave = clave.trim();
    if clave.is_empty() {
        return Err("escribe la clave primero".into());
    }
    let cuerpo = match p {
        Proveedor::Claude => claude::cuerpo_de_prueba(),
        Proveedor::DeepSeek => deepseek::cuerpo_de_prueba(),
    };
    let cuerpo = serde_json::to_vec(&cuerpo).map_err(|e| e.to_string())?;
    let pedido = http::Pedido {
        url,
        cabeceras: p.cabeceras(clave),
        cuerpo: &cuerpo,
    };
    let mut respuesta = Vec::new();
    let r = http::enviar(&pedido, &mut |b| {
        respuesta.extend_from_slice(b);
        if respuesta.len() > 64 * 1024 {
            Seguir::Parar
        } else {
            Seguir::Si
        }
    });
    avisar(p, desenlace(&r));
    match r {
        Ok(_) => {
            let v: Value = serde_json::from_slice(&respuesta)
                .map_err(|_| format!("{} contesto algo que no se entiende", p.nombre()))?;
            let modelo = v.get("model").and_then(Value::as_str).unwrap_or(p.modelo());
            Ok(format!(
                "la clave funciona: {} ({modelo}) contesto.",
                p.nombre()
            ))
        }
        Err(http::Fallo::Red(d)) => {
            tracing::warn!(%d, "asistente: sin conexion al probar la clave");
            Err(format!("no hay conexion con {}", p.nombre()))
        }
        Err(http::Fallo::Http { codigo, cuerpo, .. }) => Err(clasificar(p, codigo, &cuerpo).0),
    }
}

/// El grupo de la llamada con IA (`x-pindesk-grupo`).
#[cfg(test)]
mod pruebas_grupo {
    use super::*;

    fn grupo_de(m: &MotorNube) -> Option<String> {
        m.cabeceras()
            .into_iter()
            .find(|(k, _)| *k == "x-pindesk-grupo")
            .map(|(_, v)| v)
    }

    #[test]
    fn el_grupo_va_solo_por_el_servidor_y_si_vale() {
        let m = MotorNube::por_el_servidor("https://api.ejemplo.com", "sesion")
            .con_grupo("llamada-abc123def456");
        assert_eq!(grupo_de(&m).as_deref(), Some("llamada-abc123def456"));
        // El fuerte de la ejecucion lo lleva tambien (con su «:hacer»).
        let f = MotorNube::por_el_servidor("https://api.ejemplo.com", "sesion")
            .con_grupo("llamada-abc123def456:hacer")
            .fuerte();
        assert_eq!(grupo_de(&f).as_deref(), Some("llamada-abc123def456:hacer"));
        // Casos negativos: con clave propia no se manda; uno que el
        // servidor no acepta, tampoco.
        let propia =
            MotorNube::nuevo(Proveedor::Claude, "sk-ant-x").con_grupo("llamada-abc123def456");
        assert_eq!(grupo_de(&propia), None);
        let corto = MotorNube::por_el_servidor("https://api.ejemplo.com", "s").con_grupo("x");
        assert_eq!(grupo_de(&corto), None);
        let raro = MotorNube::por_el_servidor("https://api.ejemplo.com", "s")
            .con_grupo("llamada con espacios");
        assert_eq!(grupo_de(&raro), None);
    }
}
