//! **El HTTPS del asistente en el Mac**: URLSession desde Swift.
//!
//! `pindesk_ia::nube::http` habla con Claude y DeepSeek por un
//! [`pindesk_ia::nube::http::Transporte`] que pone la app (en Windows lo hace
//! WinHTTP). Aqui ese transporte es un **interfaz que implementa Swift**
//! ([`TransporteApp`]): manda el POST con URLSession (TLS, proxy y
//! certificados del sistema) y va pasando la respuesta a un
//! [`ReceptorHttp`] mientras llega. Asi Claude, DeepSeek, los reintentos y
//! «probar» son el mismo codigo que Windows, sin un TLS propio en el
//! ejecutable.
//!
//! El receptor lo llama Swift desde la cola de su `URLSession` (otro hilo):
//! cada trozo cruza por un canal al hilo del turno, que es quien lee el SSE.
//! Por eso la llamada a Swift va en un hilo aparte y el del turno espera en
//! el canal (y puede pedir parar entre trozo y trozo).
//!
//! La clave va en las cabeceras: Swift la pone en la peticion y nunca la
//! escribe en un registro.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use pindesk_ia::motor::Seguir;
use pindesk_ia::nube::http::{self, EventoHttp, Pedido, Transporte};

use crate::ErrorNucleo;

/// Una cabecera de la peticion.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct CabeceraHttp {
    pub nombre: String,
    pub valor: String,
}

/// **El HTTPS de la app**, implementado en Swift (URLSession).
#[uniffi::export(foreign)]
pub trait TransporteApp: Send + Sync {
    /// Manda un POST a `url` con `cabeceras` y `cuerpo` y **espera** a que
    /// acabe, contando la respuesta a `receptor`: primero
    /// [`ReceptorHttp::estado`], luego cada [`ReceptorHttp::datos`]. Si
    /// `datos` devuelve `false`, hay que cancelar la peticion y volver.
    /// Devuelve el error de red (sin conexion, TLS, tiempo), o `None`.
    fn enviar(
        &self,
        url: String,
        cabeceras: Vec<CabeceraHttp>,
        cuerpo: Vec<u8>,
        receptor: Arc<ReceptorHttp>,
    ) -> Option<String>;

    /// **Una peticion cualquiera** (GET, POST, PUT...) con solo las
    /// `cabeceras` dadas: las conexiones del asistente (Google Drive y su
    /// OAuth). Como `enviar`, pero con su metodo, sin `Content-Type` ni
    /// `Accept` puestos, y contando la cabecera `Location` al receptor
    /// ([`ReceptorHttp::ubicacion`]) antes de los datos.
    fn pedir(
        &self,
        metodo: String,
        url: String,
        cabeceras: Vec<CabeceraHttp>,
        cuerpo: Vec<u8>,
        receptor: Arc<ReceptorHttp>,
    ) -> Option<String>;

    /// **Un GET a una pagina de internet** (la web del asistente con
    /// DeepSeek, `nube::http::bajar_web`): sin cookies ni credenciales y
    /// **sin seguir redirecciones** (la 3xx vuelve tal cual, con su
    /// `Location` a [`ReceptorHttp::ubicacion`]); el `Content-Type` va a
    /// [`ReceptorHttp::tipo`], ambos tras `estado` y antes de los datos.
    fn bajar_web(&self, url: String, cabeceras: Vec<CabeceraHttp>, receptor: Arc<ReceptorHttp>) -> Option<String>;

    /// **Una peticion de un conector MCP** (Windows 8e7bdec3): su metodo,
    /// sus cabeceras y su cuerpo, sin cookies ni las credenciales del Mac y
    /// **sin seguir redirecciones**. Cuenta al receptor **primero cada
    /// cabecera** de la respuesta ([`ReceptorHttp::cabecera`]), luego
    /// [`ReceptorHttp::estado`] y despues los datos a medida que llegan (un
    /// flujo SSE puede no cerrarse: si `datos` devuelve `false`, se cancela).
    fn mcp(
        &self,
        metodo: String,
        url: String,
        cabeceras: Vec<CabeceraHttp>,
        cuerpo: Vec<u8>,
        receptor: Arc<ReceptorHttp>,
    ) -> Option<String>;
}

/// Lo que va llegando, de Swift al hilo del turno.
enum Llegada {
    Estado { codigo: u32, esperar: Option<Duration> },
    Datos(Vec<u8>),
    Ubicacion(String),
    Tipo(String),
    Cabecera(String, String),
    Fin(Option<String>),
}

/// **Donde Swift deja la respuesta** mientras llega.
#[derive(uniffi::Object)]
pub struct ReceptorHttp {
    tx: Mutex<Option<Sender<Llegada>>>,
    parar: AtomicBool,
}

#[uniffi::export]
impl ReceptorHttp {
    /// La cabecera: el codigo HTTP y `retry-after` en segundos (o negativo
    /// si no lo dijo).
    pub fn estado(&self, codigo: u32, reintentar_en_s: f64) {
        let esperar = (reintentar_en_s.is_finite() && reintentar_en_s >= 0.0)
            .then(|| Duration::from_secs_f64(reintentar_en_s.min(120.0)));
        self.mandar(Llegada::Estado { codigo, esperar });
    }

    /// Un trozo del cuerpo. `false`: hay que cancelar (el usuario paro o ya
    /// no hay quien lea).
    /// La cabecera `Location` de la respuesta (si la hay), tras `estado`.
    pub fn ubicacion(&self, valor: String) {
        self.mandar(Llegada::Ubicacion(valor));
    }

    /// La cabecera `Content-Type` de la respuesta (si la hay), tras `estado`.
    pub fn tipo(&self, valor: String) {
        self.mandar(Llegada::Tipo(valor));
    }

    /// Una cabecera cualquiera de la respuesta (las peticiones de los
    /// conectores, antes de `estado`).
    pub fn cabecera(&self, nombre: String, valor: String) {
        self.mandar(Llegada::Cabecera(nombre, valor));
    }

    pub fn datos(&self, trozo: Vec<u8>) -> bool {
        if self.parar.load(Ordering::Relaxed) {
            return false;
        }
        self.mandar(Llegada::Datos(trozo)) && !self.parar.load(Ordering::Relaxed)
    }
}

impl ReceptorHttp {
    fn nuevo() -> (Arc<ReceptorHttp>, Receiver<Llegada>) {
        let (tx, rx) = channel();
        (
            Arc::new(ReceptorHttp {
                tx: Mutex::new(Some(tx)),
                parar: AtomicBool::new(false),
            }),
            rx,
        )
    }

    fn mandar(&self, l: Llegada) -> bool {
        let g = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        g.as_ref().is_some_and(|tx| tx.send(l).is_ok())
    }

    fn cerrar(&self, error: Option<String>) {
        let mut g = self.tx.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = g.take() {
            let _ = tx.send(Llegada::Fin(error));
        }
    }
}

/// El adaptador al trait de `pindesk-ia`.
struct Adaptador {
    app: Arc<dyn TransporteApp>,
}

impl Transporte for Adaptador {
    fn enviar(&self, p: &Pedido, al_evento: &mut dyn FnMut(EventoHttp) -> Seguir) -> Result<(), String> {
        let (receptor, rx) = ReceptorHttp::nuevo();
        let cabeceras = p
            .cabeceras
            .iter()
            .map(|(k, v)| CabeceraHttp {
                nombre: (*k).to_string(),
                valor: v.clone(),
            })
            .collect();
        let (app, url, cuerpo, r) = (self.app.clone(), p.url.to_string(), p.cuerpo.to_vec(), receptor.clone());
        let lanzado = std::thread::Builder::new()
            .name("asistente-https".into())
            .spawn(move || {
                let error = app.enviar(url, cabeceras, cuerpo, r.clone());
                r.cerrar(error);
            });
        if let Err(e) = lanzado {
            return Err(format!("no se pudo lanzar la peticion: {e}"));
        }
        leer(&receptor, &rx, al_evento)
    }

    fn pedir(
        &self,
        metodo: &str,
        url: &str,
        cabeceras: &[(&'static str, String)],
        cuerpo: &[u8],
        al_evento: &mut dyn FnMut(EventoHttp) -> Seguir,
    ) -> Result<(), String> {
        let (receptor, rx) = ReceptorHttp::nuevo();
        let cabeceras = cabeceras
            .iter()
            .map(|(k, v)| CabeceraHttp {
                nombre: (*k).to_string(),
                valor: v.clone(),
            })
            .collect();
        let (app, metodo, url, cuerpo, r) =
            (self.app.clone(), metodo.to_string(), url.to_string(), cuerpo.to_vec(), receptor.clone());
        let lanzado = std::thread::Builder::new()
            .name("conexion-https".into())
            .spawn(move || {
                let error = app.pedir(metodo, url, cabeceras, cuerpo, r.clone());
                r.cerrar(error);
            });
        if let Err(e) = lanzado {
            return Err(format!("no se pudo lanzar la peticion: {e}"));
        }
        leer(&receptor, &rx, al_evento)
    }

    fn bajar(
        &self,
        url: &str,
        cabeceras: &[(&'static str, String)],
        al_evento: &mut dyn FnMut(EventoHttp) -> Seguir,
    ) -> Result<(), String> {
        let (receptor, rx) = ReceptorHttp::nuevo();
        let cabeceras = cabeceras
            .iter()
            .map(|(k, v)| CabeceraHttp {
                nombre: (*k).to_string(),
                valor: v.clone(),
            })
            .collect();
        let (app, url, r) = (self.app.clone(), url.to_string(), receptor.clone());
        let lanzado = std::thread::Builder::new()
            .name("web-https".into())
            .spawn(move || {
                let error = app.bajar_web(url, cabeceras, r.clone());
                r.cerrar(error);
            });
        if let Err(e) = lanzado {
            return Err(format!("no se pudo lanzar la peticion: {e}"));
        }
        leer(&receptor, &rx, al_evento)
    }
}

/// Lee lo que llega hasta el final (o hasta que `al_evento` pide parar: se
/// le dice a Swift y se sigue leyendo hasta que suelte, para no dejarle
/// escribiendo en un canal sin nadie).
fn leer(
    receptor: &ReceptorHttp,
    rx: &Receiver<Llegada>,
    al_evento: &mut dyn FnMut(EventoHttp) -> Seguir,
) -> Result<(), String> {
    let mut parado = false;
    loop {
        match rx.recv() {
            Ok(Llegada::Estado { codigo, esperar }) if !parado => {
                if al_evento(EventoHttp::Estado { codigo, esperar }) == Seguir::Parar {
                    parado = true;
                    receptor.parar.store(true, Ordering::Relaxed);
                }
            }
            Ok(Llegada::Ubicacion(u)) if !parado => {
                let _ = al_evento(EventoHttp::Ubicacion(&u));
            }
            Ok(Llegada::Tipo(t)) if !parado => {
                let _ = al_evento(EventoHttp::Tipo(&t));
            }
            Ok(Llegada::Datos(b)) if !parado => {
                if al_evento(EventoHttp::Datos(&b)) == Seguir::Parar {
                    parado = true;
                    receptor.parar.store(true, Ordering::Relaxed);
                }
            }
            Ok(Llegada::Fin(error)) => return if parado { Ok(()) } else { error.map_or(Ok(()), Err) },
            Ok(_) => {}
            // Swift solto el receptor sin cerrar (no deberia): se acabo.
            Err(_) => return Ok(()),
        }
    }
}

/// **Instala el HTTPS de la app** (una vez por proceso). Instalarlo otra vez
/// da error de argumento y se queda el primero.
/// El transporte de la app, tal cual (los conectores, que necesitan sus
/// cabeceras y leer a trozos).
static APP: std::sync::OnceLock<Arc<dyn TransporteApp>> = std::sync::OnceLock::new();

/// **La red de los conectores MCP en el Mac** (Windows 8e7bdec3,
/// `RedDeWindows`): URLSession sin redirecciones, con todas las cabeceras de
/// la respuesta y el cuerpo que se lee a medida que llega.
pub(crate) struct RedDelMac;

/// El cuerpo, leido del canal mientras llega; al soltarlo se corta.
struct CuerpoPorCanal {
    rx: Receiver<Llegada>,
    receptor: Arc<ReceptorHttp>,
    trozo: Vec<u8>,
    pos: usize,
    fin: bool,
}

impl std::io::Read for CuerpoPorCanal {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        while self.pos >= self.trozo.len() {
            if self.fin {
                return Ok(0);
            }
            match self.rx.recv() {
                Ok(Llegada::Datos(b)) => {
                    self.trozo = b;
                    self.pos = 0;
                }
                Ok(Llegada::Fin(_)) | Err(_) => self.fin = true,
                Ok(_) => {}
            }
        }
        let n = buf.len().min(self.trozo.len() - self.pos);
        buf[..n].copy_from_slice(&self.trozo[self.pos..self.pos + n]);
        self.pos += n;
        Ok(n)
    }
}

impl Drop for CuerpoPorCanal {
    fn drop(&mut self) {
        self.receptor.parar.store(true, Ordering::Relaxed);
    }
}

impl pindesk_agente::conectores::Transporte for RedDelMac {
    fn pedir(
        &self,
        p: &pindesk_agente::conectores::PeticionHttp,
    ) -> Result<pindesk_agente::conectores::RespuestaHttp, String> {
        let app = APP.get().cloned().ok_or("en el Mac la red la pone la app y aun no esta")?;
        let (receptor, rx) = ReceptorHttp::nuevo();
        let cabeceras = p
            .cabeceras
            .iter()
            .map(|(k, v)| CabeceraHttp {
                nombre: k.clone(),
                valor: v.clone(),
            })
            .collect();
        let (metodo, url, cuerpo, r) = (p.metodo.to_string(), p.url.clone(), p.cuerpo.clone(), receptor.clone());
        std::thread::Builder::new()
            .name("conector-https".into())
            .spawn(move || {
                let error = app.mcp(metodo, url, cabeceras, cuerpo, r.clone());
                r.cerrar(error);
            })
            .map_err(|e| format!("no se pudo lanzar la peticion: {e}"))?;
        let mut vistas = Vec::new();
        loop {
            match rx.recv() {
                Ok(Llegada::Cabecera(k, v)) => vistas.push((k, v)),
                Ok(Llegada::Estado { codigo, .. }) => {
                    return Ok(pindesk_agente::conectores::RespuestaHttp {
                        codigo: codigo.min(u32::from(u16::MAX)) as u16,
                        cabeceras: vistas,
                        cuerpo: Box::new(CuerpoPorCanal {
                            rx,
                            receptor,
                            trozo: Vec::new(),
                            pos: 0,
                            fin: false,
                        }),
                    });
                }
                Ok(Llegada::Fin(e)) => return Err(e.unwrap_or_else(|| "el servidor no contesto".into())),
                Ok(_) => {}
                Err(_) => return Err("el servidor no contesto".into()),
            }
        }
    }
}

#[uniffi::export]
pub fn instalar_transporte(transporte: Arc<dyn TransporteApp>) -> Result<(), ErrorNucleo> {
    let _ = APP.set(transporte.clone());
    http::instalar_transporte(Box::new(Adaptador { app: transporte })).map_err(|detalle| ErrorNucleo::Argumento { detalle })
}

/// Si ya hay HTTPS para la nube.
#[uniffi::export]
pub fn hay_transporte() -> bool {
    http::hay_transporte()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Un URLSession de mentira: contesta lo guionado desde otro hilo.
    struct Falso {
        codigo: u32,
        trozos: Vec<&'static str>,
        error: Option<&'static str>,
        cancelado: Arc<AtomicBool>,
    }

    impl TransporteApp for Falso {
        fn enviar(&self, url: String, cabeceras: Vec<CabeceraHttp>, cuerpo: Vec<u8>, r: Arc<ReceptorHttp>) -> Option<String> {
            assert!(url.starts_with("https://"));
            assert!(cabeceras.iter().any(|c| c.nombre == "x-api-key"));
            assert_eq!(cuerpo, b"{}");
            if let Some(e) = self.error {
                return Some(e.into());
            }
            r.estado(self.codigo, if self.codigo == 429 { 3.0 } else { -1.0 });
            for t in &self.trozos {
                // Como la red: los trozos no llegan todos de golpe.
                std::thread::sleep(Duration::from_millis(2));
                if !r.datos(t.as_bytes().to_vec()) {
                    self.cancelado.store(true, Ordering::Relaxed);
                    return None;
                }
            }
            None
        }

        fn pedir(&self, metodo: String, url: String, cabeceras: Vec<CabeceraHttp>, cuerpo: Vec<u8>, r: Arc<ReceptorHttp>) -> Option<String> {
            assert_eq!(metodo, "PUT");
            assert!(url.starts_with("https://"));
            assert!(cabeceras.iter().any(|c| c.nombre == "Authorization"));
            r.estado(self.codigo, -1.0);
            r.ubicacion("https://subida/1".into());
            r.datos(cuerpo);
            None
        }

        fn bajar_web(&self, url: String, cabeceras: Vec<CabeceraHttp>, r: Arc<ReceptorHttp>) -> Option<String> {
            assert!(url.starts_with("https://"));
            assert!(cabeceras.iter().any(|c| c.nombre == "User-Agent"));
            r.estado(301, -1.0);
            r.tipo("text/html".into());
            r.ubicacion("https://otra/".into());
            r.datos(b"<a>".to_vec());
            None
        }

        fn mcp(&self, metodo: String, url: String, cabeceras: Vec<CabeceraHttp>, _c: Vec<u8>, r: Arc<ReceptorHttp>) -> Option<String> {
            assert_eq!(metodo, "POST");
            assert!(url.starts_with("https://"));
            assert!(cabeceras.iter().any(|c| c.nombre == "Authorization"));
            r.cabecera("Mcp-Session-Id".into(), "s1".into());
            r.cabecera("WWW-Authenticate".into(), "Bearer x".into());
            r.estado(401, -1.0);
            r.datos(b"no".to_vec());
            r.datos(b" vale".to_vec());
            None
        }
    }

    /// Lo de los conectores: todas las cabeceras antes del codigo y el
    /// cuerpo leido a trozos.
    #[test]
    fn la_red_de_los_conectores_trae_cabeceras_y_cuerpo() {
        use std::io::Read;
        let t = Falso {
            codigo: 200,
            trozos: vec![],
            error: None,
            cancelado: Arc::new(AtomicBool::new(false)),
        };
        let _ = APP.set(Arc::new(t));
        let p = pindesk_agente::conectores::PeticionHttp {
            metodo: "POST",
            url: "https://mcp.ejemplo.org/".into(),
            cabeceras: vec![("Authorization".into(), "Bearer t".into())],
            cuerpo: b"{}".to_vec(),
        };
        let mut r = pindesk_agente::conectores::Transporte::pedir(&RedDelMac, &p).unwrap();
        assert_eq!(r.codigo, 401);
        assert_eq!(r.cabecera("mcp-session-id"), Some("s1"));
        assert_eq!(r.cabecera("www-authenticate"), Some("Bearer x"));
        let mut todo = String::new();
        r.cuerpo.read_to_string(&mut todo).unwrap();
        assert_eq!(todo, "no vale");
    }

    #[test]
    fn bajar_web_trae_el_tipo_y_la_redireccion_sin_seguirla() {
        let (t, _) = falso(200, vec![], None);
        let mut oido = Vec::new();
        let r = Transporte::bajar(&t, "https://ejemplo.org/", &[("User-Agent", "x".into())], &mut |e| {
            oido.push(match e {
                EventoHttp::Estado { codigo, .. } => codigo.to_string(),
                EventoHttp::Ubicacion(u) | EventoHttp::Tipo(u) => u.to_string(),
                EventoHttp::Datos(b) => String::from_utf8_lossy(b).into_owned(),
            });
            Seguir::Si
        });
        assert_eq!(r, Ok(()));
        assert_eq!(oido, ["301", "text/html", "https://otra/", "<a>"]);
    }

    #[test]
    fn pedir_lleva_su_metodo_y_trae_la_ubicacion() {
        let (t, _) = falso(200, vec![], None);
        let mut oido = Vec::new();
        let r = Transporte::pedir(
            &t,
            "PUT",
            "https://www.googleapis.com/upload/drive/v3/files",
            &[("Authorization", "Bearer x".into())],
            b"hola",
            &mut |e| {
                oido.push(match e {
                    EventoHttp::Estado { codigo, .. } => codigo.to_string(),
                    EventoHttp::Ubicacion(u) | EventoHttp::Tipo(u) => u.to_string(),
                    EventoHttp::Datos(b) => String::from_utf8_lossy(b).into_owned(),
                });
                Seguir::Si
            },
        );
        assert_eq!(r, Ok(()));
        assert_eq!(oido, ["200", "https://subida/1", "hola"]);
    }

    fn falso(codigo: u32, trozos: Vec<&'static str>, error: Option<&'static str>) -> (Adaptador, Arc<AtomicBool>) {
        let cancelado = Arc::new(AtomicBool::new(false));
        let app = Falso {
            codigo,
            trozos,
            error,
            cancelado: cancelado.clone(),
        };
        (Adaptador { app: Arc::new(app) }, cancelado)
    }

    fn pedido() -> Pedido<'static> {
        Pedido {
            url: "https://api.anthropic.com/v1/messages",
            cabeceras: vec![("x-api-key", "sk-ant-x".into())],
            cuerpo: b"{}",
        }
    }

    #[test]
    fn los_trozos_cruzan_en_orden_desde_otro_hilo() {
        let (t, cancelado) = falso(200, vec!["uno ", "dos ", "tres"], None);
        let mut oido = Vec::new();
        let r = t.enviar(&pedido(), &mut |e| {
            oido.push(match e {
                EventoHttp::Estado { codigo, esperar } => format!("{codigo}:{esperar:?}"),
                EventoHttp::Datos(b) => String::from_utf8_lossy(b).into_owned(),
                EventoHttp::Ubicacion(u) | EventoHttp::Tipo(u) => u.to_string(),
            });
            Seguir::Si
        });
        assert_eq!(r, Ok(()));
        assert_eq!(oido, ["200:None", "uno ", "dos ", "tres"]);
        assert!(!cancelado.load(Ordering::Relaxed));
    }

    #[test]
    fn parar_le_dice_a_swift_que_cancele() {
        let (t, cancelado) = falso(200, vec!["a"; 50], None);
        let mut n = 0;
        let r = t.enviar(&pedido(), &mut |e| {
            if matches!(e, EventoHttp::Datos(_)) {
                n += 1;
                return Seguir::Parar;
            }
            Seguir::Si
        });
        assert_eq!(r, Ok(()));
        assert_eq!(n, 1, "tras parar no llega nada mas");
        // Swift lo vio al siguiente trozo (o al primero, si fue rapido).
        assert!(cancelado.load(Ordering::Relaxed));
    }

    #[test]
    fn el_error_de_red_y_el_retry_after_llegan() {
        let (t, _) = falso(0, vec![], Some("sin conexion"));
        assert_eq!(t.enviar(&pedido(), &mut |_| Seguir::Si), Err("sin conexion".into()));
        let (t, _) = falso(429, vec!["{}"], None);
        let mut espera = None;
        let r = t.enviar(&pedido(), &mut |e| {
            if let EventoHttp::Estado { esperar, .. } = e {
                espera = esperar;
            }
            Seguir::Si
        });
        assert_eq!(r, Ok(()));
        assert_eq!(espera, Some(Duration::from_secs(3)));
    }
}
