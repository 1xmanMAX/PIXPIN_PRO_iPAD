//! **La cuenta de PinDesk en el Mac** (Windows `pindesk-cuenta`, 7-nov-2026,
//! docs/licencias.md; Android `cuenta/Cuenta.kt`): el mismo servidor, las
//! mismas reglas (`pindesk_licencia`) y la misma cuenta en todos los
//! aparatos.
//!
//! - Entrar con correo (un codigo de 6 cifras, `POST /v1/correo/codigo` y
//!   `/v1/correo/entrar`) y, si la compilacion trae el cliente de Google,
//!   con Google (OAuth de escritorio: el navegador, PKCE y la vuelta a
//!   `127.0.0.1`, y `POST /v1/entrar`).
//! - Lo nuevo del servidor (`GET /v1/estado`, o `/v1/catalogo` sin cuenta)
//!   al arrancar y cada 6 horas: el catalogo y la licencia FIRMADOS, que
//!   deciden que se ve y que es de Pro en la edicion restringida
//!   ([`crate::edicion`]).
//! - Lo guardado va cifrado con la llave del Llavero del Mac ([`BovedaMac`],
//!   que pone Swift: AES-GCM con una llave que solo vive en el Llavero), en
//!   la carpeta local de la app, nunca en la que se sincroniza. Salir solo
//!   quita eso: nunca un dato del usuario.
//!
//! Lo que va dentro del ejecutable, puesto al compilar (no son secretos; los
//! nombres de Windows y Android): `SERVIDOR_PINDESK`, `FIRMA_PUBLICA`,
//! `GOOGLE_CLIENTE_ESCRITORIO`, `GOOGLE_SECRETO_ESCRITORIO` y `PAGINA_PRO`.
//! Sin servidor ni firma la app va sola con el catalogo de fabrica, como
//! Windows y Android sin servidor: nada se rompe.
//!
//! Todo lo que habla con el servidor es bloqueante: Swift lo llama fuera del
//! hilo principal.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use pindesk_ia::conexiones::guardado::Cliente;
use pindesk_ia::conexiones::{Servicio, oauth};
use pindesk_ia::nube::http::{self, Fallo as FalloHttp};
use pindesk_licencia::correo::{self, Envio, Espera, FalloCodigo, FalloEnvio};
use pindesk_licencia::documentos::error_de;
use pindesk_licencia::{Disponible, Guardado, Plan, Publica, Respuesta, guardado};
use serde_json::Value;

use crate::textos::CatalogoDeTextos;

// ------------------------------------------------------------- lo compilado

fn no_vacio(v: Option<&'static str>) -> Option<&'static str> {
    v.map(str::trim).filter(|s| !s.is_empty())
}

/// La direccion del servidor, sin la `/` final. Solo `https://`.
fn servidor() -> Option<&'static str> {
    no_vacio(option_env!("SERVIDOR_PINDESK"))
        .map(|u| u.trim_end_matches('/'))
        .filter(|u| u.starts_with("https://"))
}

fn cliente_google() -> Option<(&'static str, &'static str)> {
    Some((
        no_vacio(option_env!("GOOGLE_CLIENTE_ESCRITORIO"))?,
        no_vacio(option_env!("GOOGLE_SECRETO_ESCRITORIO")).unwrap_or(""),
    ))
}

fn publica() -> Option<&'static Publica> {
    static K: OnceLock<Option<Publica>> = OnceLock::new();
    K.get_or_init(|| no_vacio(option_env!("FIRMA_PUBLICA")).and_then(Publica::de_base64))
        .as_ref()
}

fn pagina_pro() -> Option<&'static str> {
    no_vacio(option_env!("PAGINA_PRO")).filter(|u| u.starts_with("https://"))
}

/// Si esta compilacion habla con el servidor (direccion y clave publica).
fn configurado() -> bool {
    servidor().is_some() && publica().is_some()
}

// ------------------------------------------------------------- la boveda

/// **La boveda del Mac**: cifra y descifra con la llave del Llavero (la pone
/// Swift al arrancar, antes de nada de la cuenta).
#[uniffi::export(with_foreign)]
pub trait BovedaMac: Send + Sync {
    fn cifrar(&self, claro: Vec<u8>) -> Option<Vec<u8>>;
    fn descifrar(&self, cifrado: Vec<u8>) -> Option<Vec<u8>>;
}

struct ConBoveda(Arc<dyn BovedaMac>);

impl pindesk_licencia::Boveda for ConBoveda {
    fn cifrar(&self, claro: &[u8]) -> Result<Vec<u8>, String> {
        self.0
            .cifrar(claro.to_vec())
            .ok_or_else(|| "el Llavero no cifro".into())
    }
    fn descifrar(&self, cifrado: &[u8]) -> Result<Vec<u8>, String> {
        self.0
            .descifrar(cifrado.to_vec())
            .ok_or_else(|| "el Llavero no descifro".into())
    }
}

// ------------------------------------------------------------- el estado

struct Global {
    carpeta: Option<PathBuf>,
    boveda: Option<Arc<dyn BovedaMac>>,
    g: Guardado,
    d: Disponible,
    entrando: bool,
    actualizando: bool,
    nueva: bool,
    aviso: Option<String>,
}

static GLOBAL: Mutex<Option<Global>> = Mutex::new(None);
static NOVEDADES: AtomicU64 = AtomicU64::new(0);
static PARAR: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn ahora_ms() -> i64 {
    crate::ahora_ms()
}

fn disponible_de(g: &Guardado) -> Disponible {
    pindesk_licencia::disponible_de(crate::edicion::edicion(), g, publica())
}

fn con<R>(f: impl FnOnce(&mut Global) -> R) -> R {
    let mut l = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    let x = l.get_or_insert_with(|| {
        let g = Guardado::default();
        Global {
            d: disponible_de(&g),
            carpeta: None,
            boveda: None,
            g,
            entrando: false,
            actualizando: false,
            nueva: false,
            aviso: None,
        }
    });
    f(x)
}

fn guardar(x: &mut Global) {
    x.d = disponible_de(&x.g);
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    if let (Some(c), Some(b)) = (&x.carpeta, &x.boveda)
        && let Err(e) = guardado::guardar(c, &x.g, &ConBoveda(b.clone()))
    {
        eprintln!("PinDesk cuenta: no se pudo guardar: {e}");
    }
}

/// **Lo disponible ahora** (para [`crate::edicion`]): con lo guardado y la
/// licencia firmada, o el catalogo de fabrica.
pub(crate) fn con_disponible<R>(f: impl FnOnce(&Disponible) -> R) -> R {
    con(|x| f(&x.d))
}

/// **Al arrancar** (Swift, antes de nada de la cuenta): la carpeta local de
/// la app (la de `Application Support`, no la que se sincroniza) y la
/// boveda del Llavero. Lee lo guardado.
#[uniffi::export]
pub fn cuenta_arrancar(carpeta: String, boveda: Arc<dyn BovedaMac>) {
    let carpeta = PathBuf::from(carpeta);
    let g = guardado::leer(&carpeta, &ConBoveda(boveda.clone()));
    con(|x| {
        x.carpeta = Some(carpeta);
        x.boveda = Some(boveda);
        x.g = g;
        x.d = disponible_de(&x.g);
    });
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}

/// Sube cuando cambia algo de la cuenta (quien la ensena repinta).
#[uniffi::export]
pub fn cuenta_novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

/// **Lo que ensena Ajustes › Cuenta.**
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct FichaCuenta {
    /// Si esta compilacion habla con el servidor.
    pub configurada: bool,
    /// Si se puede entrar con Google.
    pub con_google: bool,
    /// Si hay que entrar antes de usar PinDesk (con servidor y sin sesion).
    pub falta_entrar: bool,
    /// La edicion completa: todo abierto, sin Pro.
    pub completa: bool,
    pub correo: Option<String>,
    pub nombre: Option<String>,
    /// `gratis`, `prueba` o `pro` (de la licencia al dia).
    pub plan: String,
    /// Hasta cuando (ms), si la licencia lo dice.
    pub hasta: Option<i64>,
    pub cupo_total: Option<i64>,
    pub cupo_quedan: Option<i64>,
    pub entrando: bool,
    pub actualizando: bool,
    /// Lo que paso la ultima vez (ya en el idioma de la app).
    pub aviso: Option<String>,
    /// La cuenta se acaba de crear (sus 30 dias de prueba empiezan).
    pub nueva: bool,
    /// Las funciones que ahora son de Pro (su nombre, o su id).
    pub de_pro: Vec<String>,
    /// La ultima vez que contesto el servidor (ms; 0: nunca).
    pub comprobado: i64,
    /// Si hay pagina de «Como tener Pro».
    pub con_pagina_pro: bool,
}

/// **Entrar es opcional** (Windows `pindesk_cuenta::CUENTA_OBLIGATORIA`,
/// 8-dic-2026): PinDesk abre directo y la cuenta se pide con el boton
/// «Iniciar sesión» de la barra del chat o en Ajustes › Cuenta. Con `true`
/// vuelve la ventana de entrar antes de nada.
pub const CUENTA_OBLIGATORIA: bool = false;

/// **Lo que ensena la pastilla de la barra del chat** (Windows 882481cc,
/// `pindesk_ui::cuenta_en_la_barra::boton`): `iniciar`, `entrando` o
/// `cuenta`; `None` sin servidor en la compilacion (no se ve nada).
#[uniffi::export]
pub fn cuenta_en_la_barra(configurada: bool, con_cuenta: bool, entrando: bool) -> Option<String> {
    use pindesk_ui::cuenta_en_la_barra::{Boton, boton};
    boton(configurada, con_cuenta, entrando).map(|b| {
        match b {
            Boton::IniciarSesion => "iniciar",
            Boton::Entrando => "entrando",
            Boton::Cuenta => "cuenta",
        }
        .to_string()
    })
}

/// La letra del circulo de la cuenta (la primera letra o cifra, en
/// mayuscula); `None` si no hay ninguna.
#[uniffi::export]
pub fn cuenta_inicial(nombre: String) -> Option<String> {
    pindesk_ui::cuenta_en_la_barra::inicial(&nombre)
}

#[uniffi::export]
pub fn cuenta_ficha() -> FichaCuenta {
    let t = ahora_ms();
    let completa = crate::edicion::edicion() == pindesk_licencia::Edicion::Completa;
    con(|x| {
        let dentro = x.g.con_cuenta();
        let licencia = x.d.licencia_vigente(t);
        FichaCuenta {
            configurada: configurado(),
            con_google: configurado() && cliente_google().is_some(),
            falta_entrar: CUENTA_OBLIGATORIA && configurado() && !dentro,
            completa,
            correo: x
                .g
                .cuenta
                .as_ref()
                .filter(|_| dentro)
                .map(|c| c.email.clone()),
            nombre: x
                .g
                .cuenta
                .as_ref()
                .filter(|_| dentro)
                .and_then(|c| c.nombre.clone()),
            plan: match licencia.map(|l| l.plan) {
                Some(Plan::Pro) => "pro",
                Some(Plan::Prueba) => "prueba",
                _ => "gratis",
            }
            .into(),
            hasta: licencia.and_then(|l| l.hasta),
            cupo_total: x.g.cupo.filter(|_| dentro).map(|c| c.total),
            cupo_quedan: x.g.cupo.filter(|_| dentro).map(|c| c.quedan),
            entrando: x.entrando,
            actualizando: x.actualizando,
            aviso: x.aviso.clone(),
            nueva: x.nueva,
            de_pro: x
                .d
                .de_pro()
                .into_iter()
                .map(|(id, n)| n.unwrap_or(id))
                .collect(),
            comprobado: x.g.comprobado,
            con_pagina_pro: pagina_pro().is_some(),
        }
    })
}

// ------------------------------------------------------------- la red

#[derive(Debug, Clone)]
enum Fallo {
    SinSesion,
    Bloqueada,
    SinRed(String),
    Otro(String),
}

fn de_http(f: FalloHttp) -> Fallo {
    match f {
        FalloHttp::Red(e) => Fallo::SinRed(e),
        FalloHttp::Http { codigo: 401, .. } => Fallo::SinSesion,
        FalloHttp::Http { codigo: 403, .. } => Fallo::Bloqueada,
        FalloHttp::Http { codigo, cuerpo, .. } => Fallo::Otro(format!(
            "{codigo}: {}",
            error_de(&cuerpo).unwrap_or_else(|| cuerpo.chars().take(160).collect())
        )),
    }
}

const LIMITE: usize = 512 * 1024;

fn base() -> Result<&'static str, Fallo> {
    servidor().ok_or_else(|| Fallo::Otro("sin servidor de PinDesk".into()))
}

fn get(ruta: &str, sesion: Option<&str>) -> Result<Vec<u8>, Fallo> {
    let mut cab = vec![("Accept", "application/json".to_string())];
    if let Some(s) = sesion {
        cab.push(("Authorization", format!("Bearer {s}")));
    }
    http::pedir("GET", &format!("{}{ruta}", base()?), &cab, &[], LIMITE)
        .map(|r| r.cuerpo)
        .map_err(de_http)
}

fn post_json(ruta: &str, cuerpo: &Value) -> Result<Vec<u8>, FalloHttp> {
    let base = servidor().ok_or_else(|| FalloHttp::Red("sin servidor de PinDesk".into()))?;
    http::pedir(
        "POST",
        &format!("{base}{ruta}"),
        &[
            ("Content-Type", "application/json".to_string()),
            ("Accept", "application/json".to_string()),
        ],
        cuerpo.to_string().as_bytes(),
        LIMITE,
    )
    .map(|r| r.cuerpo)
}

fn abrir_navegador(url: &str) -> Result<(), String> {
    if !url.starts_with("https://") {
        return Err("direccion no segura".into());
    }
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|e| format!("no se pudo abrir el navegador: {e}"))
        .and_then(|s| {
            if s.success() {
                Ok(())
            } else {
                Err("no se pudo abrir el navegador".into())
            }
        })
}

/// Mete lo que contesto el servidor: solo lo que trae una firma buena.
fn recibir(x: &mut Global, r: Respuesta) {
    let k = publica();
    let bueno = |doc: &Option<Value>| {
        doc.as_ref()
            .filter(|d| k.is_some_and(|k| k.comprobar(d).is_some()))
            .cloned()
    };
    if let Some(c) = bueno(&r.catalogo) {
        x.g.catalogo = Some(c);
    }
    if let Some(l) = bueno(&r.licencia) {
        x.g.licencia = Some(l);
    }
    if let Some(s) = r.sesion {
        x.g.sesion = Some(s);
    }
    if let Some(c) = r.cuenta {
        x.g.cuenta = Some(c);
    }
    if let Some(c) = r.cupo {
        x.g.cupo = Some(c);
    }
    x.g.comprobado = ahora_ms();
    guardar(x);
}

fn texto(t: &CatalogoDeTextos, clave: &str) -> String {
    t.t(clave.into())
}

fn texto_con(t: &CatalogoDeTextos, clave: &str, k: &str, v: String) -> String {
    t.con_argumentos(clave.into(), HashMap::from([(k.to_string(), v)]))
}

/// «42 s», «12 min», «3 h».
fn texto_de_espera(segundos: u32, t: &CatalogoDeTextos) -> String {
    let (clave, n) = match correo::espera(segundos) {
        Espera::Segundos(n) => ("cuenta-correo-s", n),
        Espera::Minutos(n) => ("cuenta-correo-min", n),
        Espera::Horas(n) => ("cuenta-correo-h", n),
    };
    texto_con(t, clave, "n", n.to_string())
}

/// **Como fue pedir el codigo.**
#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct EnvioDelCodigo {
    /// Se mando: a escribir el codigo.
    pub mandado: bool,
    /// Lo que se dice (ya en el idioma de la app).
    pub texto: String,
    /// Cuando se puede pedir otro (segundos), si se sabe.
    pub reenviar_en: Option<u32>,
}

/// **Pide el codigo para entrar con `direccion`** (bloqueante).
#[uniffi::export]
pub fn cuenta_pedir_codigo(direccion: String, textos: Arc<CatalogoDeTextos>) -> EnvioDelCodigo {
    let direccion = correo::normalizar(&direccion);
    let t = textos.as_ref();
    if !configurado() {
        return EnvioDelCodigo {
            mandado: false,
            texto: texto(t, "cuenta-correo-sin-servidor"),
            reenviar_en: None,
        };
    }
    if !correo::valido(&direccion) {
        return EnvioDelCodigo {
            mandado: false,
            texto: texto(t, "cuenta-correo-mal-correo"),
            reenviar_en: None,
        };
    }
    let envio = match post_json(
        "/v1/correo/codigo",
        &serde_json::json!({ "correo": direccion }),
    ) {
        Ok(c) => {
            let v: Option<Value> = serde_json::from_slice(&c).ok();
            let en = v
                .as_ref()
                .and_then(|v| v.get("reenviarEn")?.as_u64())
                .map(|n| n.min(3600) as u32);
            correo::envio_de(200, None, en)
        }
        Err(FalloHttp::Red(_)) => Envio::Fallo {
            que: FalloEnvio::SinRed,
            reenviar_en: None,
        },
        Err(FalloHttp::Http { codigo, cuerpo, .. }) => {
            let v: Option<Value> = serde_json::from_str(&cuerpo).ok();
            let error = v
                .as_ref()
                .and_then(|v| v.get("error")?.as_str().map(str::to_string));
            let en = v
                .as_ref()
                .and_then(|v| v.get("reenviarEn")?.as_u64())
                .map(|n| n.min(3600) as u32);
            correo::envio_de(codigo, error.as_deref(), en)
        }
    };
    let reenviar_en = envio.reenviar_en();
    let mandado = envio.a_escribir_el_codigo();
    let texto = match &envio {
        Envio::Enviado { .. } => texto_con(t, "cuenta-correo-mandado", "correo", direccion.clone()),
        Envio::Fallo { que, reenviar_en } => match que {
            FalloEnvio::SinCorreoEnElServidor => texto(t, "cuenta-correo-sin-servidor"),
            FalloEnvio::NoValido => texto(t, "cuenta-correo-mal-correo"),
            FalloEnvio::Espera => texto_con(
                t,
                "cuenta-correo-ya-mandado",
                "espera",
                texto_de_espera(reenviar_en.unwrap_or(60), t),
            ),
            FalloEnvio::Demasiados => texto(t, "cuenta-correo-demasiados"),
            FalloEnvio::NoSalio => texto(t, "cuenta-correo-no-salio"),
            FalloEnvio::SinRed => texto(t, "cuenta-correo-sin-red"),
            FalloEnvio::Otro(c) => texto_con(t, "cuenta-correo-otro-http", "codigo", c.to_string()),
        },
    };
    EnvioDelCodigo {
        mandado,
        texto,
        reenviar_en,
    }
}

/// **Entra con el codigo del correo** (bloqueante). `None`: dentro; si no,
/// por que no (en el idioma de la app).
#[uniffi::export]
pub fn cuenta_entrar_con_codigo(
    direccion: String,
    codigo: String,
    textos: Arc<CatalogoDeTextos>,
) -> Option<String> {
    let direccion = correo::normalizar(&direccion);
    let codigo = correo::limpiar_codigo(&codigo);
    let t = textos.as_ref();
    let fallo = |f: FalloCodigo| -> String {
        match f {
            FalloCodigo::SinCorreoEnElServidor => texto(t, "cuenta-correo-sin-servidor"),
            FalloCodigo::Incorrecto { quedan: Some(1) } => texto(t, "cuenta-correo-queda-uno"),
            FalloCodigo::Incorrecto { quedan: Some(n) } => {
                texto_con(t, "cuenta-correo-quedan", "n", n.to_string())
            }
            FalloCodigo::Incorrecto { quedan: None } => texto(t, "cuenta-correo-incorrecto"),
            FalloCodigo::Caducado => texto(t, "cuenta-correo-caducado"),
            FalloCodigo::DemasiadosFallos => texto(t, "cuenta-correo-muchos-fallos"),
            FalloCodigo::Demasiados => texto(t, "cuenta-correo-demasiados"),
            FalloCodigo::SeisCifras => texto(t, "cuenta-correo-seis"),
            FalloCodigo::Bloqueada => texto(t, "cuenta-bloqueada"),
            FalloCodigo::SinRed => texto(t, "cuenta-correo-sin-red"),
            FalloCodigo::Otro(c) => {
                texto_con(t, "cuenta-correo-otro-http", "codigo", c.to_string())
            }
        }
    };
    if codigo.len() != 6 {
        return Some(fallo(FalloCodigo::SeisCifras));
    }
    if !configurado() {
        return Some(fallo(FalloCodigo::SinCorreoEnElServidor));
    }
    con(|x| {
        x.entrando = true;
        x.aviso = None;
    });
    let cuerpo = serde_json::json!({ "correo": direccion, "codigo": codigo });
    let r = match post_json("/v1/correo/entrar", &cuerpo) {
        Ok(c) => Respuesta::de(&c).map_err(|_| FalloCodigo::Otro(200)),
        Err(FalloHttp::Red(_)) => Err(FalloCodigo::SinRed),
        Err(FalloHttp::Http { codigo, cuerpo, .. }) => {
            let v: Option<Value> = serde_json::from_str(&cuerpo).ok();
            let error = v
                .as_ref()
                .and_then(|v| v.get("error")?.as_str().map(str::to_string));
            let quedan = v
                .as_ref()
                .and_then(|v| v.get("quedan")?.as_u64())
                .map(|n| n.min(u32::MAX as u64) as u32);
            Err(correo::fallo_al_entrar(codigo, error.as_deref(), quedan))
        }
    };
    con(|x| {
        x.entrando = false;
        match r {
            Ok(r) if r.sesion.is_some() => {
                x.nueva = r.nueva;
                recibir(x, r);
                None
            }
            Ok(_) => Some(fallo(FalloCodigo::Otro(200))),
            Err(e) => {
                if e == FalloCodigo::Bloqueada {
                    x.aviso = Some(texto(t, "cuenta-bloqueada"));
                }
                NOVEDADES.fetch_add(1, Ordering::SeqCst);
                Some(fallo(e))
            }
        }
    })
}

const GOOGLE: Servicio = Servicio {
    id: "pindesk_cuenta",
    nombre: "PinDesk",
    autorizar: "https://accounts.google.com/o/oauth2/v2/auth",
    token: "https://oauth2.googleapis.com/token",
    revocar: "",
    api: "",
    subida: "",
    alcances: &["openid", "email", "profile"],
    extra_autorizar: &[("prompt", "select_account")],
    consola: "console.cloud.google.com",
};

/// **Entrar con Google** (bloqueante: espera la vuelta del navegador, 5 min
/// como mucho). `None`: dentro, o cancelado; si no, por que no.
#[uniffi::export]
pub fn cuenta_entrar_con_google(textos: Arc<CatalogoDeTextos>) -> Option<String> {
    let t = textos.as_ref();
    let Some((id, secreto)) = cliente_google().filter(|_| configurado()) else {
        return Some(texto(t, "ajustes2-cuenta-sin-configurar"));
    };
    let parar = Arc::new(AtomicBool::new(false));
    if let Some(antes) = PARAR
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .replace(parar.clone())
    {
        antes.store(true, Ordering::SeqCst);
    }
    con(|x| {
        x.entrando = true;
        x.aviso = None;
    });
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    let cliente = Cliente {
        id: id.into(),
        secreto: secreto.into(),
    };
    let r = (|| -> Result<Respuesta, Fallo> {
        let v = oauth::autorizar_valor(
            &GOOGLE,
            &GOOGLE.extremos(),
            &cliente,
            &abrir_navegador,
            &parar,
            oauth::ESPERA,
        )
        .map_err(Fallo::Otro)?;
        let id_token = v
            .get("id_token")
            .and_then(Value::as_str)
            .filter(|t| !t.is_empty())
            .ok_or_else(|| Fallo::Otro("Google no dio el id_token".into()))?;
        let cuerpo = serde_json::json!({ "idToken": id_token }).to_string();
        let r = http::pedir(
            "POST",
            &format!("{}/v1/entrar", base()?),
            &[
                ("Content-Type", "application/json".to_string()),
                ("Accept", "application/json".to_string()),
            ],
            cuerpo.as_bytes(),
            LIMITE,
        )
        .map_err(|f| match de_http(f) {
            Fallo::SinSesion => Fallo::Otro("token_no_valido".into()),
            otro => otro,
        })?;
        Respuesta::de(&r.cuerpo).map_err(Fallo::Otro)
    })();
    let salida = con(|x| {
        x.entrando = false;
        let aviso = match r {
            Ok(r) if r.sesion.is_some() => {
                x.nueva = r.nueva;
                recibir(x, r);
                None
            }
            Ok(_) => Some(texto_con(t, "cuenta-fallo", "motivo", "sin sesion".into())),
            Err(Fallo::Bloqueada) => Some(texto(t, "cuenta-bloqueada")),
            Err(Fallo::SinRed(_)) => Some(texto(t, "ajustes2-cuenta-sin-red")),
            Err(Fallo::Otro(e)) if e == "cancelado" => None,
            Err(Fallo::SinSesion) => Some(texto(t, "ajustes2-cuenta-sesion-caducada")),
            Err(Fallo::Otro(e)) => Some(texto_con(t, "cuenta-fallo", "motivo", e)),
        };
        x.aviso = aviso.clone();
        aviso
    });
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    salida
}

/// Corta una espera al navegador en curso.
#[uniffi::export]
pub fn cuenta_cancelar_entrar() {
    if let Some(p) = PARAR.lock().unwrap_or_else(|e| e.into_inner()).take() {
        p.store(true, Ordering::SeqCst);
    }
}

/// **Pregunta al servidor lo de ahora** (bloqueante): con sesion, licencia,
/// catalogo y cupo; sin ella, solo el catalogo. Al arrancar y cada 6 horas
/// (Swift), y con «Comprobar».
#[uniffi::export]
pub fn cuenta_actualizar(textos: Arc<CatalogoDeTextos>) {
    if !configurado() || con(|x| std::mem::replace(&mut x.actualizando, true)) {
        return;
    }
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
    let t = textos.as_ref();
    let sesion = con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty());
    let r = match &sesion {
        Some(s) => get("/v1/estado", Some(s)).and_then(|b| Respuesta::de(&b).map_err(Fallo::Otro)),
        None => get("/v1/catalogo", None)
            .and_then(|b| {
                serde_json::from_slice::<Value>(&b).map_err(|e| Fallo::Otro(e.to_string()))
            })
            .map(|c| Respuesta {
                catalogo: Some(c),
                ..Default::default()
            }),
    };
    let otra_vez = con(|x| {
        x.actualizando = false;
        match r {
            Ok(r) => {
                x.aviso = None;
                recibir(x, r);
                false
            }
            Err(Fallo::SinSesion) if sesion.is_some() => {
                // La sesion ya no vale: fuera la sesion y la licencia, a
                // gratis. Ningun dato del usuario se toca.
                x.g = x.g.sin_cuenta();
                guardar(x);
                x.aviso = Some(texto(t, "ajustes2-cuenta-sesion-caducada"));
                true
            }
            Err(Fallo::Bloqueada) => {
                x.aviso = Some(texto(t, "cuenta-bloqueada"));
                false
            }
            Err(Fallo::SinRed(_)) => {
                x.aviso = Some(texto(t, "ajustes2-cuenta-sin-red"));
                false
            }
            Err(e) => {
                let m = match e {
                    Fallo::Otro(m) => m,
                    Fallo::SinSesion => "sin_sesion".into(),
                    Fallo::Bloqueada => "cuenta_bloqueada".into(),
                    Fallo::SinRed(m) => m,
                };
                x.aviso = Some(texto_con(t, "cuenta-fallo", "motivo", m));
                false
            }
        }
    });
    if otra_vez
        && let Ok(c) = get("/v1/catalogo", None).and_then(|b| {
            serde_json::from_slice::<Value>(&b).map_err(|e| Fallo::Otro(e.to_string()))
        })
    {
        con(|x| {
            recibir(
                x,
                Respuesta {
                    catalogo: Some(c),
                    ..Default::default()
                },
            )
        });
    }
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}

/// **Salir de la cuenta** en este Mac: se quitan la sesion, la cuenta y la
/// licencia (vuelve a lo gratis). No se toca ningun dato del usuario.
#[uniffi::export]
pub fn cuenta_salir() {
    cuenta_cancelar_entrar();
    con(|x| {
        x.g = x.g.sin_cuenta();
        x.nueva = false;
        x.aviso = None;
        guardar(x);
    });
}

/// **«Borrar mi cuenta»** (Windows 93f5dd00, Android `BorrarCuenta`): con
/// lo escrito (`escrito`, que tiene que ser la palabra de `textos`), pide al
/// servidor que borre la cuenta (`DELETE /v1/cuenta`) y cierra la sesion en
/// este Mac. Lo del Mac no se toca. Devuelve lo que decir.
#[uniffi::export]
pub fn cuenta_borrar(escrito: String, textos: Arc<CatalogoDeTextos>) -> String {
    use pindesk_licencia::borrar_cuenta as b;
    let t = textos.catalogo();
    if !b::confirma(&escrito, &t.t("cuenta-borrar-palabra")) {
        return t.t("cuenta-borrar-no-coincide");
    }
    let Some(sesion) = con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty()) else {
        cuenta_salir();
        return t.t("cuenta-borrar-hecho");
    };
    let Ok(base) = base() else {
        return t.t("cuenta-borrar-sin-conexion");
    };
    let cab = [
        ("Accept", "application/json".to_string()),
        ("Authorization", format!("Bearer {sesion}")),
    ];
    match http::pedir("DELETE", &format!("{base}{}", b::RUTA), &cab, &[], LIMITE) {
        Ok(r) => match b::resultado_de(r.codigo) {
            b::Resultado::Borrada => {
                cuenta_salir();
                t.t("cuenta-borrar-hecho")
            }
            _ => t.t("cuenta-borrar-sin-conexion"),
        },
        Err(_) => t.t("cuenta-borrar-sin-conexion"),
    }
}

/// **«Como tener Pro»**: la pagina, con el idioma (`es`, `en`…) como
/// `?lang=`. `None` si esta compilacion no la trae.
#[uniffi::export]
pub fn cuenta_pagina_pro(idioma: String) -> Option<String> {
    let base = pagina_pro()?;
    let lang: String = idioma
        .chars()
        .take_while(|c| c.is_ascii_alphabetic())
        .collect();
    let sep = if base.contains('?') { '&' } else { '?' };
    Some(format!("{base}{sep}lang={}", lang.to_ascii_lowercase()))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    struct Xor;
    impl BovedaMac for Xor {
        fn cifrar(&self, claro: Vec<u8>) -> Option<Vec<u8>> {
            Some(claro.iter().map(|b| b ^ 0x5A).collect())
        }
        fn descifrar(&self, cifrado: Vec<u8>) -> Option<Vec<u8>> {
            self.cifrar(cifrado)
        }
    }

    #[test]
    fn sin_servidor_no_se_pide_nada_y_salir_no_rompe() {
        let dir = std::env::temp_dir().join(format!("pindesk-mac-cuenta-{}", std::process::id()));
        cuenta_arrancar(dir.to_string_lossy().into(), Arc::new(Xor));
        let f = cuenta_ficha();
        assert!(!f.configurada);
        assert!(!f.falta_entrar);
        assert_eq!(f.plan, "gratis");
        assert!(f.correo.is_none());
        let t = CatalogoDeTextos::nuevo("sistema".into(), "es_ES".into());
        let e = cuenta_pedir_codigo("a@b.com".into(), t.clone());
        assert!(!e.mandado);
        assert!(!e.texto.is_empty());
        assert!(cuenta_entrar_con_codigo("a@b.com".into(), "12".into(), t.clone()).is_some());
        cuenta_salir();
        assert!(cuenta_pagina_pro("es".into()).is_none() || pagina_pro().is_some());
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// **La sesion para el asistente** (`servidor`, `sesion`; Windows
/// `asistente_por_el_servidor`): con servidor, con la cuenta y con el
/// asistente abierto. Sin clave propia, Claude va por el servidor de PinDesk,
/// que vuelve a mirar el plan, el catalogo y el cupo en cada pregunta.
pub(crate) fn asistente_por_el_servidor() -> Option<(&'static str, String)> {
    if cfg!(test) || !configurado() {
        return None;
    }
    let s = servidor()?;
    let ahora = ahora_ms();
    let abierto =
        con(|x| x.d.todo_abierto() || x.d.puede(pindesk_licencia::funciones::ASISTENTE, ahora));
    if !abierto {
        return None;
    }
    let sesion = con(|x| x.g.sesion.clone()).filter(|s| !s.is_empty())?;
    Some((s, sesion))
}

/// Si la funcion `id` del catalogo esta abierta en este Mac (sin la
/// cuenta configurada, todo abierto: la edicion completa).
pub(crate) fn puede_funcion(id: &str) -> bool {
    if cfg!(test) || !configurado() {
        return true;
    }
    let ahora = ahora_ms();
    con(|x| x.d.todo_abierto() || x.d.puede(id, ahora))
}

/// Claude por el servidor de PinDesk, si se puede (ver
/// [`asistente_por_el_servidor`]).
pub(crate) fn motor_por_el_servidor() -> Option<pindesk_ia::nube::MotorNube> {
    let (s, sesion) = asistente_por_el_servidor()?;
    Some(pindesk_ia::nube::MotorNube::por_el_servidor(s, sesion))
}
