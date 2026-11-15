//! **«Navegar»: el navegador del agente** (Windows 3fc1764e y aff6737a,
//! Android 0.221-0.222). El asistente abre paginas, las lee, pulsa,
//! escribe, elige, desplaza, vuelve, envia formularios, marca y mira una
//! captura (`pindesk_ia::navegar`), sobre una ventana del navegador que en
//! el Mac es WebKit (Swift la pone con [`poner_navegador`]). Lo puro es
//! `pindesk_navegar` (la foto de la pagina, las reglas de seguridad: nunca
//! escribe una contrasena ni una tarjeta, pregunta antes de comprar o de
//! mandar datos, solo http/https publicas). Lo delicado se pregunta.

use std::sync::{Arc, Mutex};
use std::time::Instant;

use pindesk_ia::acciones::AccionApp;
use pindesk_ia::navegar as h;
use pindesk_navegar::acciones::{Acciones, Fachada};
use pindesk_navegar::encargo::Encargo;
use pindesk_navegar::navegante::{self, Entorno, Sesion};
use serde_json::Value;

/// **El navegador del Mac** (una ventana con WebKit). Se llama desde el
/// hilo del turno: Swift lo pasa a su hilo principal y espera.
#[uniffi::export(foreign)]
pub trait NavegadorMac: Send + Sync {
    /// La direccion de ahora.
    fn url(&self) -> Option<String>;
    /// Abre `url` y espera a que cargue; el motivo si no se pudo.
    fn abrir(&self, url: String) -> Option<String>;
    /// Corre un guion y da lo que devolvio (JSON).
    fn guion(&self, js: String) -> Option<String>;
    /// Tras una accion, espera a que cargue si empezo a navegar.
    fn esperar(&self);
    /// La pagina de antes; `false` si no habia.
    fn atras(&self) -> bool;
    /// Una captura de lo que se ve (JPEG).
    fn captura(&self) -> Option<Vec<u8>>;
    /// Lo que hace el agente sobre la pagina (la burbuja).
    fn burbuja(&self, texto: String);
}

static NAVEGADOR: Mutex<Option<Arc<dyn NavegadorMac>>> = Mutex::new(None);
static SESION: Mutex<Option<Sesion>> = Mutex::new(None);

/// Swift pone su navegador al arrancar.
#[uniffi::export]
pub fn poner_navegador(n: Arc<dyn NavegadorMac>) {
    if let Ok(mut g) = NAVEGADOR.lock() {
        *g = Some(n);
    }
}

fn navegador() -> Option<Arc<dyn NavegadorMac>> {
    NAVEGADOR.lock().ok()?.clone()
}

struct Fachadita(Arc<dyn NavegadorMac>);

impl Fachada for Fachadita {
    fn url(&self) -> Option<String> {
        self.0.url()
    }
    fn abrir(&self, url: &str) -> Result<(), String> {
        match self.0.abrir(url.to_string()) {
            None => Ok(()),
            Some(e) => Err(e),
        }
    }
    fn guion(&self, js: &str) -> Option<String> {
        self.0.guion(js.to_string())
    }
    fn esperar_tras_accion(&self) {
        self.0.esperar()
    }
    fn atras(&self) -> bool {
        self.0.atras()
    }
    fn captura(&self) -> Option<Vec<u8>> {
        self.0.captura()
    }
}

/// Solo direcciones publicas http/https (nada de este Mac ni de la red de
/// casa), como la web del asistente.
fn comprobar(u: &str) -> Result<String, String> {
    use std::net::ToSocketAddrs;
    let url = pindesk_paginas::direccion::leer(u)?;
    let ips: Vec<std::net::IpAddr> = (url.servidor.as_str(), url.puerto)
        .to_socket_addrs()
        .map(|v| v.map(|a| a.ip()).collect())
        .map_err(|_| format!("no se encontró el servidor «{}» (¿hay internet?)", url.servidor))?;
    pindesk_paginas::direccion::comprobar_ips(&url.servidor, &ips)?;
    Ok(url.texto())
}

fn texto<'a>(v: &'a Value, k: &str) -> Option<&'a str> {
    v.get(k).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty())
}

fn entero(v: &Value, k: &str) -> Option<i64> {
    v.get(k).and_then(|x| {
        x.as_i64()
            .or_else(|| x.as_str().and_then(|s| s.trim().trim_matches(['[', ']']).parse().ok()))
    })
}

/// **Hace una herramienta del navegador** (en el hilo del turno).
/// `confirmar`: preguntar al usuario lo delicado. Da el texto para el
/// modelo.
pub(crate) fn hacer(a: &AccionApp, confirmar: &dyn Fn(&str) -> bool, desfase_ms: i64) -> Result<String, String> {
    let n = navegador().ok_or("el navegador del agente no esta abierto en este Mac")?;
    let f = Fachadita(Arc::clone(&n));
    let mut acc = Acciones::nuevas(&f, confirmar, &comprobar);
    let p = &a.pedido;
    let id = || entero(p, "id").ok_or_else(|| "falta el número del elemento (id)".to_string());
    match a.herramienta {
        h::NAVEGAR => {
            let objetivo = texto(p, "objetivo").ok_or("falta el objetivo")?.to_string();
            let seguir = p.get("seguir").and_then(Value::as_bool) == Some(true);
            let ahora = pindesk_frase::fechas::Momento::de_ms_locales(crate::ahora_ms() + desfase_ms);
            let mut g = SESION.lock().unwrap_or_else(|e| e.into_inner());
            let mut ses = match g.take() {
                Some(s) if seguir => s,
                _ => Sesion {
                    encargo: Encargo::leer(&objetivo, p, &Encargo::de_reglas(&objetivo, ahora)),
                    ..Default::default()
                },
            };
            let t0 = Instant::now();
            let reloj = move || t0.elapsed().as_millis() as u64;
            let paso = |t: &str| n.burbuja(t.to_string());
            let detener = || false;
            let ent = Entorno {
                jev: None,
                al_paso: &paso,
                parar: &detener,
                reloj: &reloj,
            };
            let r = navegante::navegar(&mut ses, seguir, &mut acc, &ent);
            n.burbuja(format!("✓ {}", r.en_corto()));
            *g = Some(ses);
            Ok(format!("{}\n(Tardó {}.)", r.texto, r.en_corto()))
        }
        h::ABRIR => {
            let r = acc.abrir_url(texto(p, "url").ok_or("falta la dirección (url)")?);
            r.map(|t| acc.con_foto(t))
        }
        h::LEER => acc.leer(entero(p, "desde").unwrap_or(0).max(0) as usize),
        h::PULSAR => acc.pulsar(id()?).map(|t| acc.con_foto(t)),
        h::ESCRIBIR => {
            let t = p.get("texto").and_then(Value::as_str).unwrap_or("").to_string();
            let enviar = p.get("enviar").and_then(Value::as_bool) == Some(true);
            acc.escribir(id()?, &t, enviar).map(|t| acc.con_foto(t))
        }
        h::ELEGIR => acc.elegir(id()?, texto(p, "opcion").unwrap_or("")).map(|t| acc.con_foto(t)),
        h::DESPLAZAR => {
            let abajo = texto(p, "direccion") != Some("arriba");
            acc.desplazar(abajo, entero(p, "veces").unwrap_or(1).clamp(1, 5) as u32)
                .map(|t| acc.con_foto(t))
        }
        h::VOLVER => acc.volver().map(|t| acc.con_foto(t)),
        h::ENVIAR => acc.enviar_formulario(id()?).map(|t| acc.con_foto(t)),
        h::MARCAR => acc.marcar(id()?, texto(p, "nota").unwrap_or("")),
        h::VER => {
            // La captura aun no le llega al modelo desde el Mac: su foto en
            // texto, que es lo que lee.
            let p = acc.mirar_o_la_ultima();
            Ok(match p {
                Some(p) => p.para_el_modelo(6000),
                None => "la pagina no contesta".into(),
            })
        }
        otra => Err(format!("«{otra}» no es una herramienta del navegador")),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_numeros_llegan_como_numero_o_como_texto() {
        let v = serde_json::json!({"id": 12, "otro": "[7]", "malo": "x"});
        assert_eq!(entero(&v, "id"), Some(12));
        assert_eq!(entero(&v, "otro"), Some(7));
        assert_eq!(entero(&v, "malo"), None);
    }
}
