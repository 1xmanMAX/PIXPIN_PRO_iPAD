//! **Los conectores del Mac** (Windows 8e7bdec3, Android `Conectores.kt`
//! `751dab1a`; `docs/mcp.md`): la lista de servidores MCP del usuario, sus
//! clientes, el inicio de sesion con OAuth y lo que pinta Ajustes ›
//! Asistente › Conectores. Lo puro (el cliente, el OAuth, las acciones) es
//! `pindesk_agente::conectores`, el mismo de Windows y del movil.
//!
//! - **Donde**: la lista (nombre, direccion, herramientas) en
//!   `<datos>/conectores/lista.json`, fuera de los proyectos que viajan; el
//!   secreto de cada uno (el token de la cabecera o los de OAuth) **en el
//!   Llavero** ([`crate::llavero`], servicio [`SERVICIO`]), nunca en claro.
//! - **La red**: URLSession sin seguir redirecciones ni mandar las
//!   credenciales del Mac ([`crate::asistente::transporte::RedDelMac`]).
//! - **OAuth**: [`conector_iniciar_sesion`] abre el navegador y espera la
//!   vuelta a `http://127.0.0.1:<puerto>/` (RFC 8252) en su hilo.
//! - **El agente**: [`acciones`] y [`usar`] (desde `agente_mac`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use pindesk_agente::conectores::acciones::{self as ac, AccionDeConector};
use pindesk_agente::conectores::oauth::{self, OAuthMcp, Tokens, Vuelta};
use pindesk_agente::conectores::{
    Auth, ClienteMcp, Conector, Credencial, Desafio, ErrorMcp, ResultadoMcp, Transporte, cliente, conector,
};
use serde_json::Value;

use crate::textos::CatalogoDeTextos;

/// El servicio del Llavero de los secretos de los conectores.
pub const SERVICIO: &str = "PinDesk.conectores";

fn red() -> Arc<dyn Transporte> {
    Arc::new(crate::asistente::transporte::RedDelMac)
}

fn azar(b: &mut [u8]) {
    let a = pindesk_ia::conexiones::oauth::aleatorio(b.len());
    b.copy_from_slice(&a);
}

fn oauth() -> OAuthMcp {
    OAuthMcp::nuevo(red(), azar)
}

/// Como acabo lo ultimo de un conector.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Estado {
    Probando,
    Vale(usize),
    PideSesion,
    Esperando,
    Fallo(String),
}

#[derive(Default)]
struct Todo {
    raiz: Option<PathBuf>,
    cargados: bool,
    lista: Vec<Conector>,
    clientes: HashMap<String, Arc<Mutex<ClienteMcp>>>,
    estados: HashMap<String, Estado>,
    espera: Option<Arc<AtomicBool>>,
    aviso_de_anadir: Option<&'static str>,
}

static TODO: LazyLock<Mutex<Todo>> = LazyLock::new(Mutex::default);
static NOVEDADES: AtomicU64 = AtomicU64::new(0);

fn con<R>(f: impl FnOnce(&mut Todo) -> R) -> R {
    let mut g = TODO.lock().unwrap_or_else(|e| e.into_inner());
    if !g.cargados && g.raiz.is_some() {
        g.lista = leer_lista(g.raiz.as_deref());
        g.cargados = true;
    }
    f(&mut g)
}

fn avisar() {
    NOVEDADES.fetch_add(1, Ordering::SeqCst);
}

// ------------------------------------------------------------------ el disco

fn fichero(raiz: Option<&std::path::Path>) -> Option<PathBuf> {
    Some(raiz?.join("conectores").join("lista.json"))
}

fn leer_lista(raiz: Option<&std::path::Path>) -> Vec<Conector> {
    fichero(raiz)
        .and_then(|f| std::fs::read_to_string(f).ok())
        .map(|t| conector::lista_de_json(&t))
        .unwrap_or_default()
}

fn escribir_lista(t: &Todo) {
    let Some(f) = fichero(t.raiz.as_deref()) else { return };
    let r = (|| -> std::io::Result<()> {
        if let Some(d) = f.parent() {
            std::fs::create_dir_all(d)?;
        }
        let tmp = f.with_extension("json.parte");
        std::fs::write(&tmp, conector::lista_a_json(&t.lista))?;
        std::fs::rename(&tmp, &f)
    })();
    if let Err(e) = r {
        eprintln!("PinDesk: conectores: no se pudo guardar la lista: {e}");
    }
}

fn cuenta(id: &str) -> String {
    let id: String = id.chars().filter(char::is_ascii_alphanumeric).collect();
    format!("conector-{id}")
}

fn leer_secreto(id: &str) -> Option<String> {
    crate::llavero::llavero_app()?
        .leer(SERVICIO.into(), cuenta(id))
        .filter(|s| !s.trim().is_empty())
}

fn guardar_secreto(id: &str, claro: &str) -> Result<(), String> {
    let l = crate::llavero::llavero_app().ok_or("sin el Llavero del Mac")?;
    l.guardar(SERVICIO.into(), cuenta(id), claro.into()).map_err(|e| e.to_string())
}

fn borrar_secreto(id: &str) {
    if let Some(l) = crate::llavero::llavero_app() {
        let _ = l.borrar(SERVICIO.into(), cuenta(id));
    }
}

fn buscar(id: &str) -> Option<Conector> {
    con(|t| t.lista.iter().find(|c| c.id == id).cloned())
}

fn estado(id: &str) -> Option<Estado> {
    con(|t| t.estados.get(id).cloned())
}

fn poner_estado(id: &str, e: Option<Estado>) {
    con(|t| match e {
        Some(e) => {
            t.estados.insert(id.to_string(), e);
        }
        None => {
            t.estados.remove(id);
        }
    });
}

fn cambiar(id: &str, f: impl FnOnce(&mut Conector)) {
    con(|t| {
        let Some(c) = t.lista.iter_mut().find(|c| c.id == id) else { return };
        let antes = (c.url.clone(), c.auth, c.cabecera.clone());
        f(c);
        if antes != (c.url.clone(), c.auth, c.cabecera.clone()) {
            t.clientes.remove(id);
        }
        escribir_lista(t);
    });
}

fn id_nuevo() -> String {
    pindesk_ia::conexiones::oauth::aleatorio(6)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

// ------------------------------------------------------------------ los clientes

fn credencial(id: &str, auth: Auth, cabecera: &str) -> Option<Credencial> {
    match auth {
        Auth::Ninguna => None,
        Auth::Cabecera => leer_secreto(id).map(|t| conector::valor_de_cabecera(cabecera, &t)),
        Auth::OAuth => {
            let t = Tokens::de(&leer_secreto(id)?)?;
            let vale = if t.caducado(oauth::ahora_ms()) {
                let nuevo = oauth().refrescar(&t)?;
                if let Err(e) = guardar_secreto(id, &nuevo.json()) {
                    eprintln!("PinDesk: conectores: el token renovado no se guardo: {e}");
                }
                nuevo
            } else {
                t
            };
            Some(Credencial {
                cabecera: "Authorization".into(),
                valor: format!("Bearer {}", vale.acceso),
            })
        }
    }
}

fn cliente_de(c: &Conector) -> Result<Arc<Mutex<ClienteMcp>>, ErrorMcp> {
    if let Some(x) = con(|t| t.clientes.get(&c.id).cloned()) {
        return Ok(x);
    }
    let (id, auth, cabecera) = (c.id.clone(), c.auth, c.cabecera.clone());
    let mut cli = ClienteMcp::nuevo(&c.url, red(), false)?
        .con_version(env!("CARGO_PKG_VERSION"))
        .con_credencial(move || credencial(&id, auth, &cabecera));
    cli.conocer(&c.herramientas);
    let x = Arc::new(Mutex::new(cli));
    con(|t| t.clientes.insert(c.id.clone(), x.clone()));
    Ok(x)
}

fn probar(id: &str) {
    poner_estado(id, Some(Estado::Probando));
    avisar();
    let id = id.to_string();
    let lanzado = std::thread::Builder::new().name("conector-probar".into()).spawn(move || {
        probar_aqui(&id);
        avisar();
    });
    if lanzado.is_err() {
        avisar();
    }
}

fn probar_aqui(id: &str) {
    let Some(c) = buscar(id) else { return };
    let r = cliente_de(&c).and_then(|x| {
        let mut g = x.lock().unwrap_or_else(|e| e.into_inner());
        g.herramientas()
    });
    let e = match r {
        Ok(hs) => {
            let n = hs.len();
            cambiar(id, |c| {
                c.herramientas = hs;
                c.probado = oauth::ahora_ms();
            });
            Estado::Vale(n)
        }
        Err(ErrorMcp::FaltaPermiso { .. }) => {
            if c.auth == Auth::Ninguna {
                cambiar(id, |c| c.auth = Auth::OAuth);
            }
            Estado::PideSesion
        }
        Err(e) => Estado::Fallo(e.to_string()),
    };
    poner_estado(id, Some(e));
}

fn abrir_navegador(url: &str) -> Result<(), String> {
    if !pindesk_agente::conectores::url::segura(url) {
        return Err("la página de permiso no es segura".into());
    }
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .status()
        .map_err(|e| format!("no se pudo abrir el navegador: {e}"))
        .and_then(|s| if s.success() { Ok(()) } else { Err("no se pudo abrir el navegador".into()) })
}

fn sesion_aqui(id: &str, parar: &AtomicBool) -> Result<(), String> {
    let c = buscar(id).ok_or("el conector ya no existe")?;
    let desafio = match ClienteMcp::nuevo(&c.url, red(), false)
        .map_err(|e| e.to_string())?
        .herramientas()
    {
        Err(ErrorMcp::FaltaPermiso { desafio, .. }) => desafio,
        _ => Desafio::default(),
    };
    let o = oauth();
    let vuelta = Vuelta::abrir()?;
    let d = o.descubrir(&c.url, &desafio).map_err(|e| e.to_string())?;
    let client_id = o
        .registrar(&d, c.client_id.as_deref(), oauth::CLIENTE_CIMD, &vuelta.redireccion)
        .map_err(|e| e.to_string())?;
    let (url, pendiente) = o.empezar(&c.id, &d, &client_id, &vuelta.redireccion);
    abrir_navegador(&url)?;
    let parametros = vuelta.esperar(parar, oauth::ESPERA)?;
    let tokens = o.terminar(&pendiente, &parametros).map_err(|e| e.to_string())?;
    guardar_secreto(id, &tokens.json())?;
    cambiar(id, |c| c.auth = Auth::OAuth);
    con(|t| t.clientes.remove(id));
    Ok(())
}

// ------------------------------------------------------------------ el agente

/// **Las acciones del agente** de los conectores de este Mac.
pub(crate) fn acciones() -> Vec<AccionDeConector> {
    if !crate::cuenta::puede_funcion(ac::FUNCION) {
        return Vec::new();
    }
    ac::acciones(&con(|t| t.lista.clone()))
}

/// **Usa una herramienta** de un conector (el agente ya pregunto).
pub(crate) fn usar(a: &AccionDeConector, args: &Value) -> Result<ResultadoMcp, ErrorMcp> {
    let c = buscar(&a.conector_id).ok_or_else(|| ErrorMcp::m("el conector ya no existe"))?;
    let x = cliente_de(&c)?;
    let r = x
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .llamar(&a.herramienta.nombre, args, cliente::MAX_TEXTO);
    if let Err(ErrorMcp::FaltaPermiso { .. }) = &r {
        poner_estado(&c.id, Some(Estado::PideSesion));
        avisar();
    }
    r
}

// ------------------------------------------------------------------ para Swift

/// Una herramienta de un conector, para su casilla en Ajustes.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct HerramientaDeConector {
    pub nombre: String,
    pub descripcion: String,
    pub encendida: bool,
    /// `conectores-solo-lee`, `conectores-pregunta` o `conectores-destructiva`.
    pub tipo: String,
}

/// Un conector, como lo pinta Ajustes › Asistente › Conectores.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct ConectorDelMac {
    pub id: String,
    pub nombre: String,
    pub url: String,
    /// `ninguna`, `oauth` o `cabecera`.
    pub auth: String,
    pub client_id: Option<String>,
    /// La linea de debajo: la direccion y como fue lo ultimo.
    pub estado: String,
    pub pide_sesion: bool,
    pub ocupado: bool,
    pub token_tapado: Option<String>,
    pub herramientas: Vec<HerramientaDeConector>,
}

fn tipo_de(h: &pindesk_agente::conectores::HerramientaMcp) -> &'static str {
    if h.solo_lee == Some(true) {
        "conectores-solo-lee"
    } else if h.destructiva == Some(true) {
        "conectores-destructiva"
    } else {
        "conectores-pregunta"
    }
}

fn estado_texto(c: &Conector, t: &pindesk_store::idioma::Catalogo) -> String {
    let mut args = fluent_bundle::FluentArgs::new();
    let e = match estado(&c.id) {
        Some(Estado::Probando) => t.t("conectores-probando"),
        Some(Estado::Esperando) => t.t("conectores-esperando"),
        Some(Estado::PideSesion) => t.t("conectores-pide-sesion"),
        Some(Estado::Vale(n)) => {
            args.set("n", n);
            t.t_args("conectores-vale", &args)
        }
        Some(Estado::Fallo(m)) => {
            args.set("motivo", m);
            t.t_args("conectores-fallo", &args)
        }
        None if c.probado > 0 => {
            args.set("n", c.herramientas.len());
            t.t_args("conectores-vale", &args)
        }
        None => String::new(),
    };
    if e.is_empty() { c.url.clone() } else { format!("{} · {e}", c.url) }
}

/// **Empieza los conectores** con la carpeta de datos de la app (una vez,
/// al arrancar).
#[uniffi::export]
pub fn conectores_arrancar(raiz: String) {
    let mut g = TODO.lock().unwrap_or_else(|e| e.into_inner());
    if g.raiz.is_none() {
        g.raiz = Some(PathBuf::from(raiz));
        g.cargados = false;
    }
}

/// Sube cuando cambia algo: Ajustes repinta.
#[uniffi::export]
pub fn conectores_novedades() -> u64 {
    NOVEDADES.load(Ordering::SeqCst)
}

/// **Los conectores** de este Mac, para Ajustes.
#[uniffi::export]
pub fn conectores_lista(textos: Arc<CatalogoDeTextos>) -> Vec<ConectorDelMac> {
    let t = textos.catalogo();
    con(|x| x.lista.clone())
        .into_iter()
        .map(|c| {
            let e = estado(&c.id);
            let hay = leer_secreto(&c.id).is_some();
            ConectorDelMac {
                estado: estado_texto(&c, t),
                pide_sesion: c.auth == Auth::OAuth && (matches!(e, Some(Estado::PideSesion)) || !hay),
                ocupado: matches!(e, Some(Estado::Probando | Estado::Esperando)),
                token_tapado: (c.auth == Auth::Cabecera)
                    .then(|| leer_secreto(&c.id).map(|s| pindesk_ia::nube::claves::enmascarar(&s)))
                    .flatten(),
                herramientas: c
                    .herramientas
                    .iter()
                    .map(|h| HerramientaDeConector {
                        nombre: h.nombre.clone(),
                        descripcion: h.descripcion.clone(),
                        encendida: !c.apagadas.contains(&h.nombre),
                        tipo: tipo_de(h).into(),
                    })
                    .collect(),
                auth: c.auth.nombre().into(),
                client_id: c.client_id.clone(),
                id: c.id,
                nombre: c.nombre,
                url: c.url,
            }
        })
        .collect()
}

/// **Anade** un conector (`https://…` o `Nombre https://…`) y lo prueba.
/// `None` si valio; si no, la clave del aviso (`conectores-solo-https`).
#[uniffi::export]
pub fn conectores_anadir(escrito: String) -> Option<String> {
    let r = (|| {
        let (nombre, url) = conector::nombre_y_url(&escrito).ok_or("conectores-solo-https")?;
        if !pindesk_agente::conectores::url::Url::leer(&url).is_some_and(|u| u.segura()) {
            return Err("conectores-solo-https");
        }
        let c = Conector::nuevo(&id_nuevo(), &nombre, &url);
        let id = c.id.clone();
        con(|t| {
            t.lista.push(c);
            escribir_lista(t);
        });
        probar(&id);
        Ok(())
    })();
    con(|t| t.aviso_de_anadir = r.err());
    avisar();
    r.err().map(str::to_string)
}

/// **Quita** un conector y su secreto.
#[uniffi::export]
pub fn conectores_quitar(id: String) {
    borrar_secreto(&id);
    con(|t| {
        if let Some(p) = t.espera.take() {
            p.store(true, Ordering::SeqCst);
        }
        t.clientes.remove(&id);
        t.estados.remove(&id);
        t.lista.retain(|c| c.id != id);
        escribir_lista(t);
    });
    avisar();
}

/// **Enciende o apaga** una herramienta.
#[uniffi::export]
pub fn conectores_encender(id: String, herramienta: String, si: bool) {
    cambiar(&id, |c| {
        if si {
            c.apagadas.remove(&herramienta);
        } else {
            c.apagadas.insert(herramienta);
        }
    });
    avisar();
}

/// **Como entra**: `ninguna`, `oauth` o `cabecera`.
#[uniffi::export]
pub fn conectores_poner_auth(id: String, auth: String) {
    let auth = Auth::de(&auth);
    if buscar(&id).map(|c| c.auth) == Some(auth) {
        return;
    }
    borrar_secreto(&id);
    cambiar(&id, |c| c.auth = auth);
    poner_estado(&id, None);
    avisar();
}

/// **El token de la cabecera** (suelto o `Cabecera: valor`): al Llavero, y
/// se prueba. Vacio: se prueba el que hay.
#[uniffi::export]
pub fn conectores_guardar_token(id: String, escrito: String) {
    if !escrito.trim().is_empty() {
        let (cabecera, token) = conector::cabecera_y_token(&escrito);
        if let Err(e) = guardar_secreto(&id, &token) {
            poner_estado(&id, Some(Estado::Fallo(e)));
            avisar();
            return;
        }
        cambiar(&id, |c| {
            c.auth = Auth::Cabecera;
            c.cabecera = cabecera;
        });
        con(|t| t.clientes.remove(&id));
    }
    probar(&id);
}

/// El `client_id` de OAuth puesto a mano (vacio: se quita).
#[uniffi::export]
pub fn conectores_guardar_client_id(id: String, escrito: String) {
    let v = escrito.trim().to_string();
    cambiar(&id, |c| c.client_id = (!v.is_empty()).then_some(v));
    avisar();
}

/// **Prueba** la conexion y guarda sus herramientas, en su hilo.
#[uniffi::export]
pub fn conectores_probar(id: String) {
    probar(&id);
}

/// **Inicia sesion con OAuth**: abre el navegador y espera la vuelta, en su
/// hilo; guarda los tokens en el Llavero y prueba.
#[uniffi::export]
pub fn conectores_iniciar_sesion(id: String) {
    let parar = Arc::new(AtomicBool::new(false));
    con(|t| {
        if let Some(antes) = t.espera.replace(parar.clone()) {
            antes.store(true, Ordering::SeqCst);
        }
    });
    poner_estado(&id, Some(Estado::Esperando));
    avisar();
    let lanzado = std::thread::Builder::new().name("conector-oauth".into()).spawn(move || {
        match sesion_aqui(&id, &parar) {
            Ok(()) => probar_aqui(&id),
            Err(e) if e == "cancelado" => poner_estado(&id, None),
            Err(e) => poner_estado(&id, Some(Estado::Fallo(e))),
        }
        avisar();
    });
    if lanzado.is_err() {
        avisar();
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn solo_https_y_sin_disco_no_se_guarda_nada() {
        assert_eq!(conectores_anadir("http://inseguro.example/mcp".into()).as_deref(), Some("conectores-solo-https"));
        assert_eq!(conectores_anadir("sin direccion".into()).as_deref(), Some("conectores-solo-https"));
        assert!(leer_secreto("x").is_none());
        assert_eq!(cuenta("ab-12/../x"), "conector-ab12x");
    }
}
