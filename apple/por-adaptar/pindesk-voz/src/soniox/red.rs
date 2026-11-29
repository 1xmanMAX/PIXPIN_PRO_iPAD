//! **La sesion de Soniox de verdad**: un WebSocket de WinHTTP (como las
//! voces de Microsoft, `crate::edge`), con la clave del usuario en
//! `Authorization: Bearer` (Android `SonioxEnStreaming.kt`, `b975f747`).
//!
//! Tres partes: [`Soniox`] abre sesiones ([`super::Transcriptor`]); cada
//! sesion tiene un hilo que conecta y luego manda (el audio llega por un
//! canal: el microfono nunca espera a la red; lo de antes de conectar se
//! guarda, hasta [`MAX_GUARDADO_MS`]) y otro que recibe y lo cuenta como
//! [`super::Evento`]. La clave no se apunta nunca: lo que se dice pasa por
//! [`super::protocolo::tapar`].

use std::collections::VecDeque;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_DEFAULT_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_ADDREQ_FLAG_REPLACE,
    WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
    WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_BUFFER_TYPE, WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE,
    WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE, WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE,
    WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest,
    WinHttpQueryHeaders, WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption,
    WinHttpSetTimeouts, WinHttpWebSocketClose, WinHttpWebSocketCompleteUpgrade,
    WinHttpWebSocketReceive, WinHttpWebSocketSend,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::protocolo::{self, Opciones};
use super::{Evento, Sesion, Transcriptor};

/// Lo mas que se guarda mientras conecta (luego se manda de golpe: Soniox
/// tolera un poco asi).
pub const MAX_GUARDADO_MS: i64 = 6_000;

/// Un asa de WinHTTP que se cierra sola.
struct Asa(*mut c_void);

// SAFETY: un asa de WinHTTP se puede usar desde cualquier hilo; WinHTTP
// admite un envio y una recepcion a la vez en el mismo WebSocket, que es lo
// unico que se hace aqui desde dos hilos.
unsafe impl Send for Asa {}
// SAFETY: lo mismo: las llamadas que se hacen a la vez son las que WinHTTP
// admite a la vez (una de mandar y una de recibir).
unsafe impl Sync for Asa {}

impl Drop for Asa {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: el asa la devolvio WinHTTP, es de este `Asa` y no se
            // ha cerrado antes.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// El WebSocket abierto, con lo que lo sostiene (se sueltan en este orden:
/// primero el WebSocket, luego su conexion y su sesion de WinHTTP).
struct Ws {
    ws: Asa,
    _conexion: Asa,
    _sesion: Asa,
}

impl std::ops::Deref for Ws {
    type Target = Asa;
    fn deref(&self) -> &Asa {
        &self.ws
    }
}

/// Lo que paso al conectar.
enum Conexion {
    Abierta(Ws),
    /// Contesto con este estado (401, 403: la clave).
    Estado(u32),
    Red(String),
}

/// **Conecta** con Soniox y sube a WebSocket, con la clave en la cabecera.
fn conectar(clave: &str) -> Conexion {
    let red = |e: windows::core::Error| Conexion::Red(format!("{:#x}", e.code().0));
    // SAFETY: las cadenas son `HSTRING` o literales vivos durante cada
    // llamada; cada asa se envuelve en `Asa` en cuanto existe, y el
    // WebSocket se devuelve con la conexion y la sesion que lo sostienen.
    unsafe {
        let ua = HSTRING::from("PinDesk");
        let mut sesion = Asa(WinHttpOpen(
            &ua,
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if sesion.0.is_null() {
            sesion = Asa(WinHttpOpen(
                &ua,
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ));
        }
        if sesion.0.is_null() {
            return red(windows::core::Error::from_thread());
        }
        // Conectar en 4 s; recibir sin tope (Soniox contesta mientras le
        // llega audio, y callado lo cierra el).
        let _ = WinHttpSetTimeouts(sesion.0, 4_000, 4_000, 10_000, 0);
        let conexion = Asa(WinHttpConnect(
            sesion.0,
            &HSTRING::from(protocolo::SERVIDOR),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if conexion.0.is_null() {
            return red(windows::core::Error::from_thread());
        }
        let peticion = Asa(WinHttpOpenRequest(
            conexion.0,
            w!("GET"),
            &HSTRING::from(protocolo::RUTA),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_OPEN_REQUEST_FLAGS(WINHTTP_FLAG_SECURE.0),
        ));
        if peticion.0.is_null() {
            return red(windows::core::Error::from_thread());
        }
        if let Err(e) =
            WinHttpSetOption(Some(peticion.0), WINHTTP_OPTION_UPGRADE_TO_WEB_SOCKET, None)
        {
            return red(e);
        }
        let cabecera: Vec<u16> = format!("Authorization: Bearer {}\r\n", clave.trim())
            .encode_utf16()
            .collect();
        if let Err(e) = WinHttpAddRequestHeaders(
            peticion.0,
            &cabecera,
            WINHTTP_ADDREQ_FLAG_ADD | WINHTTP_ADDREQ_FLAG_REPLACE,
        ) {
            return red(e);
        }
        if let Err(e) = WinHttpSendRequest(peticion.0, None, None, 0, 0, 0) {
            return red(e);
        }
        if let Err(e) = WinHttpReceiveResponse(peticion.0, std::ptr::null_mut()) {
            return red(e);
        }
        let mut n: u32 = 0;
        let mut largo = std::mem::size_of::<u32>() as u32;
        let estado = WinHttpQueryHeaders(
            peticion.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&mut n as *mut u32).cast()),
            &mut largo,
            std::ptr::null_mut(),
        )
        .map(|_| n)
        .unwrap_or(0);
        if estado != 101 {
            return Conexion::Estado(estado);
        }
        let ws = Asa(WinHttpWebSocketCompleteUpgrade(peticion.0, None));
        drop(peticion);
        if ws.0.is_null() {
            return red(windows::core::Error::from_thread());
        }
        Conexion::Abierta(Ws {
            ws,
            _conexion: conexion,
            _sesion: sesion,
        })
    }
}

/// Manda un mensaje entero (texto o binario). `false` si fallo.
fn mandar(ws: &Asa, texto: bool, datos: &[u8]) -> bool {
    let tipo = if texto {
        WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE
    } else {
        WINHTTP_WEB_SOCKET_BINARY_MESSAGE_BUFFER_TYPE
    };
    // SAFETY: el WebSocket esta vivo y el bufer es nuestro durante la
    // llamada (vacio: `None`, un mensaje sin nada).
    let r = unsafe { WinHttpWebSocketSend(ws.0, tipo, (!datos.is_empty()).then_some(datos)) };
    r == 0
}

/// Lo que llega por el WebSocket.
enum Llegado {
    Texto(String),
    Cerrado,
    Fallo(u32),
}

/// Espera el siguiente mensaje entero.
fn recibir(ws: &Asa, buf: &mut [u8]) -> Llegado {
    let mut mensaje: Vec<u8> = Vec::new();
    loop {
        let mut leidos: u32 = 0;
        let mut tipo = WINHTTP_WEB_SOCKET_BUFFER_TYPE(0);
        // SAFETY: el WebSocket esta vivo; el bufer es nuestro y se le dice
        // lo que mide.
        let r = unsafe {
            WinHttpWebSocketReceive(
                ws.0,
                buf.as_mut_ptr().cast(),
                buf.len() as u32,
                &mut leidos,
                &mut tipo,
            )
        };
        if r != 0 {
            return Llegado::Fallo(r);
        }
        mensaje.extend_from_slice(&buf[..leidos as usize]);
        match tipo {
            WINHTTP_WEB_SOCKET_BINARY_FRAGMENT_BUFFER_TYPE
            | WINHTTP_WEB_SOCKET_UTF8_FRAGMENT_BUFFER_TYPE => continue,
            WINHTTP_WEB_SOCKET_UTF8_MESSAGE_BUFFER_TYPE => {
                return Llegado::Texto(String::from_utf8_lossy(&mensaje).into_owned());
            }
            WINHTTP_WEB_SOCKET_CLOSE_BUFFER_TYPE => return Llegado::Cerrado,
            _ => mensaje.clear(),
        }
    }
}

/// Cierre normal.
fn cerrar_ws(ws: &Asa) {
    // SAFETY: WebSocket vivo; cierre normal sin motivo.
    let _ = unsafe { WinHttpWebSocketClose(ws.0, 1000, None, 0) };
}

/// **Soniox con la clave del usuario** (la de Ajustes).
pub struct Soniox {
    clave: String,
}

impl Soniox {
    pub fn con_clave(clave: &str) -> Soniox {
        Soniox {
            clave: clave.trim().to_string(),
        }
    }
}

impl Transcriptor for Soniox {
    fn nombre(&self) -> &str {
        "Soniox"
    }

    fn abrir(&self, opciones: &Opciones) -> Box<dyn Sesion> {
        Box::new(SesionDeSoniox::abrir(self.clave.clone(), opciones.clone()))
    }
}

enum Mensaje {
    Audio(Vec<u8>),
    Finalizar,
    Fin,
}

struct Comun {
    viva: AtomicBool,
    eventos: Mutex<Vec<Evento>>,
}

impl Comun {
    fn contar(&self, e: Evento) {
        if let Ok(mut v) = self.eventos.lock() {
            v.push(e);
        }
    }

    fn morir(&self, motivo: String, definitivo: bool) {
        if self.viva.swap(false, Ordering::SeqCst) {
            self.contar(Evento::Fallo { motivo, definitivo });
            self.contar(Evento::Cerrada);
        }
    }

    fn cerrada(&self) {
        if self.viva.swap(false, Ordering::SeqCst) {
            self.contar(Evento::Cerrada);
        }
    }
}

struct SesionDeSoniox {
    tx: Sender<Mensaje>,
    comun: Arc<Comun>,
    muestras: AtomicI64,
    hz: u32,
}

impl SesionDeSoniox {
    fn abrir(clave: String, opciones: Opciones) -> SesionDeSoniox {
        let (tx, rx) = channel();
        let comun = Arc::new(Comun {
            viva: AtomicBool::new(true),
            eventos: Mutex::new(Vec::new()),
        });
        let c = Arc::clone(&comun);
        let hz = opciones.hz.max(1);
        let lanzado = std::thread::Builder::new()
            .name("soniox-mandar".into())
            .spawn(move || mandar_todo(clave, opciones, rx, c));
        if lanzado.is_err() {
            comun.morir("no se pudo lanzar el hilo".into(), false);
        }
        SesionDeSoniox {
            tx,
            comun,
            muestras: AtomicI64::new(0),
            hz,
        }
    }
}

/// El hilo que conecta, manda la configuracion, lo guardado y luego el audio
/// segun llega.
fn mandar_todo(clave: String, opciones: Opciones, rx: Receiver<Mensaje>, comun: Arc<Comun>) {
    let t0 = Instant::now();
    let ws = match conectar(&clave) {
        Conexion::Abierta(ws) => Arc::new(ws),
        Conexion::Estado(e) => {
            comun.morir(format!("Soniox: contesto {e}"), matches!(e, 401..=403));
            return;
        }
        Conexion::Red(e) => {
            comun.morir(format!("Soniox: sin conexion ({e})"), false);
            return;
        }
    };
    let conf = protocolo::configuracion(&opciones, protocolo::MODELO, Some(&clave));
    if !mandar(&ws, true, conf.as_bytes()) {
        comun.morir("Soniox: no se pudo mandar la configuracion".into(), false);
        return;
    }
    // Lo que se guardo mientras conectaba (lo mas viejo fuera si sobra).
    let tope = (MAX_GUARDADO_MS * i64::from(opciones.hz) / 1000 * 2) as usize;
    let mut guardado: VecDeque<Vec<u8>> = VecDeque::new();
    let mut bytes = 0usize;
    let mut finalizar = false;
    let mut fin = false;
    while let Ok(m) = rx.try_recv() {
        match m {
            Mensaje::Audio(b) => {
                bytes += b.len();
                guardado.push_back(b);
                while bytes > tope {
                    match guardado.pop_front() {
                        Some(v) => bytes -= v.len(),
                        None => break,
                    }
                }
            }
            Mensaje::Finalizar => finalizar = true,
            Mensaje::Fin => fin = true,
        }
    }
    for b in guardado {
        if !mandar(&ws, false, &b) {
            comun.morir("Soniox: se corto al mandar".into(), false);
            return;
        }
    }
    if finalizar {
        let _ = mandar(&ws, true, protocolo::FINALIZAR.as_bytes());
    }
    tracing::info!(ms = t0.elapsed().as_millis() as u64, "Soniox: conectado");
    comun.contar(Evento::Abierta);
    // El que recibe.
    let w = Arc::clone(&ws);
    let c = Arc::clone(&comun);
    let k = clave.clone();
    let _ = std::thread::Builder::new()
        .name("soniox-recibir".into())
        .spawn(move || recibir_todo(&w, &c, &k));
    if fin {
        let _ = mandar(&ws, true, &[]);
        cerrar_ws(&ws);
        return;
    }
    loop {
        match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(Mensaje::Audio(b)) => {
                if !mandar(&ws, false, &b) {
                    comun.morir("Soniox: se corto al mandar".into(), false);
                    return;
                }
            }
            Ok(Mensaje::Finalizar) => {
                let _ = mandar(&ws, true, protocolo::FINALIZAR.as_bytes());
            }
            Ok(Mensaje::Fin) | Err(RecvTimeoutError::Disconnected) => {
                // Un mensaje de texto vacio acaba el audio; luego se cierra.
                let _ = mandar(&ws, true, &[]);
                cerrar_ws(&ws);
                comun.cerrada();
                return;
            }
            Err(RecvTimeoutError::Timeout) => {
                if !comun.viva.load(Ordering::SeqCst) {
                    cerrar_ws(&ws);
                    return;
                }
            }
        }
    }
}

/// El hilo que recibe lo que dice Soniox.
fn recibir_todo(ws: &Ws, comun: &Comun, clave: &str) {
    let mut buf = vec![0u8; 64 * 1024];
    loop {
        match recibir(ws, &mut buf) {
            Llegado::Texto(t) => {
                let r = protocolo::leer(&t);
                if let Some(e) = r.error {
                    let linea = protocolo::tapar(
                        &format!(
                            "Soniox: error {}{}: {}",
                            e.tipo,
                            e.codigo.map(|c| format!(" ({c})")).unwrap_or_default(),
                            e.mensaje
                        ),
                        clave,
                    );
                    tracing::info!("{linea}");
                    comun.morir(
                        protocolo::tapar(&format!("Soniox: {}", e.tipo), clave),
                        e.definitivo(),
                    );
                    cerrar_ws(ws);
                    return;
                }
                if !r.trozos.is_empty() {
                    comun.contar(Evento::Trozos(r.trozos));
                }
                if r.fin_de_frase {
                    comun.contar(Evento::FinDeFrase);
                }
                if r.finalizado {
                    comun.contar(Evento::Finalizado);
                }
                if r.acabada {
                    comun.cerrada();
                    return;
                }
            }
            Llegado::Cerrado => {
                comun.cerrada();
                return;
            }
            Llegado::Fallo(e) => {
                if comun.viva.load(Ordering::SeqCst) {
                    comun.morir(format!("Soniox: sin conexion ({e})"), false);
                }
                return;
            }
        }
    }
}

impl Sesion for SesionDeSoniox {
    fn pcm(&mut self, pcm: &[i16]) {
        if pcm.is_empty() || !self.comun.viva.load(Ordering::SeqCst) {
            return;
        }
        self.muestras.fetch_add(pcm.len() as i64, Ordering::Relaxed);
        let _ = self.tx.send(Mensaje::Audio(protocolo::bytes(pcm)));
    }

    fn finalizar(&mut self) {
        let _ = self.tx.send(Mensaje::Finalizar);
    }

    fn cerrar(&mut self) {
        let _ = self.tx.send(Mensaje::Fin);
        self.comun.viva.store(false, Ordering::SeqCst);
    }

    fn viva(&self) -> bool {
        self.comun.viva.load(Ordering::SeqCst)
    }

    fn ms_de_audio(&self) -> i64 {
        self.muestras.load(Ordering::Relaxed) * 1000 / i64::from(self.hz)
    }

    fn eventos(&mut self) -> Vec<Evento> {
        self.comun
            .eventos
            .lock()
            .map(|mut v| std::mem::take(&mut *v))
            .unwrap_or_default()
    }
}

impl Drop for SesionDeSoniox {
    fn drop(&mut self) {
        self.cerrar();
    }
}

/// Lo que dice [`probar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prueba {
    Vale,
    NoVale,
    SinRed,
}

/// **Prueba una clave** (bloquea: en un hilo de fondo; como mucho unos 8 s):
/// abre el WebSocket de Soniox, manda la configuracion, medio segundo de
/// silencio y el fin, y mira si contesta bien (`finished`) o con un error de
/// clave. La clave no se apunta en ningun sitio.
pub fn probar(clave: &str) -> Prueba {
    let k = clave.trim();
    if k.is_empty() {
        return Prueba::NoVale;
    }
    let ws = match conectar(k) {
        Conexion::Abierta(ws) => ws,
        Conexion::Estado(401..=403) => return Prueba::NoVale,
        Conexion::Estado(_) | Conexion::Red(_) => return Prueba::SinRed,
    };
    let o = Opciones {
        fin_de_frase: false,
        ..Opciones::default()
    };
    let conf = protocolo::configuracion(&o, protocolo::MODELO, Some(k));
    if !mandar(&ws, true, conf.as_bytes())
        || !mandar(&ws, false, &[0u8; 16_000])
        || !mandar(&ws, true, &[])
    {
        return Prueba::SinRed;
    }
    let ws = Arc::new(ws);
    let (tx, rx) = channel();
    let w = Arc::clone(&ws);
    let _ = std::thread::Builder::new()
        .name("soniox-probar".into())
        .spawn(move || {
            let mut buf = vec![0u8; 16 * 1024];
            loop {
                let r = match recibir(&w, &mut buf) {
                    Llegado::Texto(t) => {
                        let l = protocolo::leer(&t);
                        match l.error {
                            Some(e)
                                if e.definitivo()
                                    || e.tipo.contains("auth")
                                    || e.tipo.contains("key") =>
                            {
                                Prueba::NoVale
                            }
                            Some(_) => Prueba::SinRed,
                            None if l.acabada => Prueba::Vale,
                            None => continue,
                        }
                    }
                    // Cerrar sin error ni «finished»: no la acepto.
                    Llegado::Cerrado => Prueba::NoVale,
                    Llegado::Fallo(_) => Prueba::SinRed,
                };
                let _ = tx.send(r);
                return;
            }
        });
    let r = rx
        .recv_timeout(Duration::from_secs(8))
        .unwrap_or(Prueba::SinRed);
    cerrar_ws(&ws);
    r
}
