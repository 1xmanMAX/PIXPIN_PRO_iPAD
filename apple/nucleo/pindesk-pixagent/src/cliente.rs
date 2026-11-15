//! **Hablar con el PixAgent abierto**: si esta, subir los adjuntos, mandar
//! la tarea, contestar sus permisos y preguntas (lo que diga la persona,
//! por el [`Oyente`]), y bajar lo que hizo.
//!
//! Todo bloquea: quien lo usa lo pone en su hilo. Si el WebSocket se corta
//! a mitad (PixAgent no se para por eso: la tarea sigue en su hilo), se
//! vuelve a conectar y se pide lo perdido con `hello` y el ultimo `seq`,
//! como hace su interfaz web.

use std::time::{Duration, Instant};

use serde_json::Value;

use crate::config::{Config, Permisos};
use crate::http::{self, Fallo};
use crate::protocolo::{self, Evento, Paso, Permiso, Pregunta, Recogida};
use crate::ws::{Recibido, WebSocket};

/// Lo que dice `GET /api/status`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Estado {
    pub version: String,
    pub permisos: Permisos,
    pub workspace: String,
    /// Si tiene la clave de Anthropic puesta (sin ella, la tarea falla con
    /// «Falta o no es valida la clave de API»).
    pub con_clave: bool,
}

impl Estado {
    pub fn de_json(texto: &str) -> Option<Estado> {
        let v: Value = serde_json::from_str(texto).ok()?;
        // Lo minimo para saber que es PixAgent y no otro servidor del puerto.
        v.get("workspace")?.as_str()?;
        Some(Estado {
            version: v
                .get("version")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            permisos: Permisos::de_texto(
                v.get("permission_mode")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            workspace: v
                .get("workspace")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            con_clave: v
                .get("api_key")
                .and_then(|k| k.get("configured"))
                .and_then(Value::as_bool)
                .unwrap_or(true),
        })
    }
}

/// Quien decide lo que el agente pregunta. **Nunca contesta solo**: cada
/// permiso lo ve la persona.
pub trait Oyente {
    /// El agente pide permiso (una shell, Python con `ask`…). `true` deja.
    fn permiso(&mut self, p: &Permiso) -> bool;
    /// El agente pregunta algo; `None` es «sin respuesta».
    fn pregunta(&mut self, _q: &Pregunta) -> Option<String> {
        None
    }
    /// Un evento de la tarea (para ensenar como va).
    fn avance(&mut self, _ev: &Evento) {}
    /// Si la persona quiere pararla (se mira entre evento y evento).
    fn cancelar(&mut self) -> bool {
        false
    }
}

/// Lo que dejo una tarea.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resultado {
    pub sesion: String,
    /// Su ultimo texto.
    pub texto: String,
    /// Lo que creo, rutas de su workspace.
    pub archivos: Vec<String>,
    /// Lo que pidio fijar en pantalla.
    pub a_fijar: Vec<String>,
    /// Lo que salio mal por el camino (sin clave de API, un tope…).
    pub fallos: Vec<String>,
    pub cancelada: bool,
}

/// Cuanto se espera como mucho a una tarea entera (un informe de muchas
/// paginas tarda; mas que esto, algo se quedo colgado).
pub const TOPE_TAREA: Duration = Duration::from_secs(2 * 60 * 60);

/// El PixAgent de una direccion.
#[derive(Debug, Clone)]
pub struct Cliente {
    pub anfitrion: String,
    pub puerto: u16,
    pub token: Option<String>,
    /// Para conectar y para las peticiones cortas.
    pub espera: Duration,
    /// Cada cuanto se le da un toque al WebSocket si no llega nada.
    pub latido: Duration,
}

impl Cliente {
    pub fn de_config(c: &Config) -> Cliente {
        Cliente {
            anfitrion: c.anfitrion_para_conectar(),
            puerto: c.puerto,
            token: c.token_a_mandar().map(str::to_string),
            espera: Duration::from_secs(3),
            latido: Duration::from_secs(20),
        }
    }

    fn pedir(
        &self,
        metodo: &str,
        ruta: &str,
        tipo: Option<&str>,
        cuerpo: &[u8],
        espera: Duration,
    ) -> Result<http::Respuesta, Fallo> {
        let r = http::pedir(
            &self.anfitrion,
            self.puerto,
            self.token.as_deref(),
            metodo,
            ruta,
            tipo,
            cuerpo,
            espera,
        )?;
        match r.estado {
            200..=299 => Ok(r),
            401 => Err(Fallo::Respuesta(
                "PixAgent pide su token (está abierto con --lan o --remote)".into(),
            )),
            e => Err(Fallo::Respuesta(format!("PixAgent contestó {e}: {}", {
                let t = r.texto();
                t.chars().take(200).collect::<String>()
            }))),
        }
    }

    /// **Si esta abierto**, con su version y su modo de permisos.
    pub fn estado(&self) -> Result<Estado, Fallo> {
        let r = self.pedir("GET", "/api/status", None, b"", self.espera)?;
        Estado::de_json(&r.texto())
            .ok_or_else(|| Fallo::Respuesta("lo que contesta en ese puerto no es PixAgent".into()))
    }

    /// **Sube los adjuntos** (`nombre`, bytes) y devuelve sus rutas del
    /// workspace (`uploads/<dia>/<nombre>`).
    pub fn subir(&self, ficheros: &[(String, Vec<u8>)]) -> Result<Vec<String>, Fallo> {
        if ficheros.is_empty() {
            return Ok(Vec::new());
        }
        let az = crate::azar();
        let separador: String = format!(
            "----PinDesk{}",
            az.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        let (tipo, cuerpo) = http::multipart(&separador, ficheros);
        let r = self.pedir(
            "POST",
            "/api/upload",
            Some(&tipo),
            &cuerpo,
            self.espera.max(Duration::from_secs(60)),
        )?;
        let v: Value = serde_json::from_str(&r.texto())
            .map_err(|e| Fallo::Respuesta(format!("/api/upload: {e}")))?;
        let rutas: Vec<String> = v
            .get("files")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        if rutas.len() != ficheros.len() {
            return Err(Fallo::Respuesta(format!(
                "se subieron {} de {} adjuntos",
                rutas.len(),
                ficheros.len()
            )));
        }
        Ok(rutas)
    }

    /// **Baja un fichero de su workspace** (`/files/<ruta>`).
    pub fn bajar(&self, rel: &str) -> Result<Vec<u8>, Fallo> {
        if !protocolo::es_resultado(rel) {
            return Err(Fallo::Respuesta(format!(
                "{rel} no es un resultado del workspace"
            )));
        }
        let ruta = format!("/files/{}", http::codificar_ruta(rel));
        Ok(self
            .pedir(
                "GET",
                &ruta,
                None,
                b"",
                self.espera.max(Duration::from_secs(120)),
            )?
            .cuerpo)
    }

    fn abrir_ws(&self) -> Result<WebSocket, Fallo> {
        let ruta = match &self.token {
            Some(t) => format!("/ws?token={}", http::codificar(t)),
            None => "/ws".into(),
        };
        let ws = WebSocket::conectar(&self.anfitrion, self.puerto, &ruta, self.espera)?;
        // Despues del saludo, cada recibir espera un latido.
        ws.poner_espera(self.latido)?;
        Ok(ws)
    }

    /// **Hace una tarea**: `texto` con los `adjuntos` ya subidos. Vuelve
    /// cuando acaba (su `done`), con lo que dejo.
    pub fn tarea(
        &self,
        texto: &str,
        adjuntos: &[String],
        oyente: &mut dyn Oyente,
    ) -> Result<Resultado, Fallo> {
        let az = crate::azar();
        let cliente = format!(
            "pindesk-{}",
            az[..6]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>()
        );
        let mut ws = self.abrir_ws()?;
        ws.enviar(&protocolo::chat(texto, adjuntos, &cliente))?;
        let mut r = Recogida::nueva(&cliente);
        let mut ultimo_seq = 0u64;
        let mut cortes = 0u32;
        let mut cancelada = false;
        let mut cancelada_en: Option<Instant> = None;
        let empezo = Instant::now();
        loop {
            if empezo.elapsed() > TOPE_TAREA {
                return Err(Fallo::Red("la tarea no acabó en dos horas".into()));
            }
            if !cancelada && oyente.cancelar() {
                cancelada = true;
                cancelada_en = Some(Instant::now());
                if let Some(s) = &r.sesion {
                    let _ = ws.enviar(&protocolo::cancelar(s));
                }
            }
            // Cancelada y sin `done` en un minuto (la herramienta en marcha no
            // se para a mitad): se deja de esperar.
            if cancelada_en.is_some_and(|c| c.elapsed() > Duration::from_secs(60)) {
                break;
            }
            let llegado = match ws.recibir() {
                Ok(Recibido::Texto(t)) => t,
                Ok(Recibido::Nada) => {
                    if ws.enviar(&protocolo::ping()).is_ok() {
                        continue;
                    }
                    String::new()
                }
                Ok(Recibido::Cerrado) | Err(_) => String::new(),
            };
            if llegado.is_empty() {
                // Cortado. Sin saber aun su sesion no se repite la tarea (se
                // haria dos veces): se dice.
                if r.sesion.is_none() || cortes >= 5 {
                    return Err(Fallo::Red("se cortó la conexión con PixAgent".into()));
                }
                cortes += 1;
                std::thread::sleep(Duration::from_millis(500 * u64::from(cortes)));
                ws = self.abrir_ws()?;
                ws.enviar(&protocolo::hola(ultimo_seq))?;
                continue;
            }
            let Some((seq, ev)) = protocolo::leer_evento(&llegado) else {
                continue;
            };
            ultimo_seq = ultimo_seq.max(seq);
            match r.mirar(&ev) {
                Paso::Nada => {}
                Paso::Avance => oyente.avance(&ev),
                Paso::Permiso(p) => {
                    let ok = !cancelada && oyente.permiso(&p);
                    ws.enviar(&protocolo::aprobar(&p.id, ok))?;
                }
                Paso::Pregunta(q) => {
                    let a = if cancelada { None } else { oyente.pregunta(&q) };
                    ws.enviar(&protocolo::responder(&q.id, a.as_deref().unwrap_or("")))?;
                }
                Paso::Acabo => break,
            }
        }
        ws.cerrar();
        Ok(Resultado {
            sesion: r.sesion.unwrap_or_default(),
            texto: r.texto,
            archivos: r.archivos,
            a_fijar: r.a_fijar,
            fallos: r.fallos,
            cancelada,
        })
    }
}

#[cfg(test)]
mod pruebas;
