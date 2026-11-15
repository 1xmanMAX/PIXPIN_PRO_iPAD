//! **Los mensajes del WebSocket de PixAgent** (`/ws` de
//! `pixagent/web/server.py`) y lo que se queda de una tarea.
//!
//! Lo que se manda (JSON, un mensaje de texto cada uno):
//!
//! | `type` | Campos | Para que |
//! |---|---|---|
//! | `chat` | `text`, `attachments` (rutas del workspace), `client`, `session` | Una tarea; sin `session`, una sesion nueva |
//! | `approve` | `id`, `ok` | Contestar a un `approval_request` |
//! | `answer` | `id`, `text` | Contestar a una `question` |
//! | `cancel` | `session` | Parar la tarea |
//! | `hello` | `after` | Al reconectar: lo que se perdio desde `seq` |
//! | `ping` | | Que la conexion no se duerma |
//!
//! Lo que llega: **todos los eventos de todas las sesiones** (el servidor los
//! manda a cada cliente, y su interfaz web tambien esta mirando), cada uno
//! con su `seq`. Por eso la tarea se reconoce por su `client` en el evento
//! `session`, y desde ahi solo se mira lo de esa sesion: un permiso que pide
//! otra sesion lo contesta quien la abrio, no PinDesk.

use serde_json::{Value, json};

/// Una opcion de una pregunta del agente (`ask_user`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opcion {
    pub etiqueta: String,
    pub descripcion: String,
}

/// Lo que el agente pide permiso para hacer (`approval_request`): el
/// nombre de la herramienta (`run_shell`, `run_python`, `pixpin`…) y lo que
/// haria (la orden, el codigo), tal cual lo resume el.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Permiso {
    pub id: String,
    pub herramienta: String,
    pub resumen: String,
}

/// Una pregunta del agente (`question`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pregunta {
    pub id: String,
    pub texto: String,
    pub opciones: Vec<Opcion>,
    pub varias: bool,
}

/// Un evento del servidor, ya leido. `sesion` es la del evento (vacia si
/// no lleva).
#[derive(Debug, Clone, PartialEq)]
pub enum Evento {
    /// Una tarea empezo en `sesion`; `cliente` es el `client` que la mando.
    Sesion {
        sesion: String,
        cliente: Option<String>,
    },
    /// Un trozo del texto que va escribiendo (`text_delta`).
    Trozo { sesion: String, texto: String },
    /// Un texto entero del agente (`assistant`).
    Respuesta { sesion: String, texto: String },
    /// Empieza una herramienta (`tool_start`), con lo que se le pidio.
    Herramienta {
        sesion: String,
        nombre: String,
        entrada: Value,
    },
    /// Acabo una herramienta (`tool_end`), con lo que creo.
    Hecha {
        sesion: String,
        nombre: String,
        error: bool,
        texto: String,
        archivos: Vec<String>,
        imagenes: Vec<String>,
    },
    /// Pide permiso (`approval_request`).
    PidePermiso { sesion: String, permiso: Permiso },
    /// Pregunta algo (`question`).
    Pregunta { sesion: String, pregunta: Pregunta },
    /// Una nota de como va (`status`).
    Estado { sesion: String, texto: String },
    /// Algo salio mal (`error`).
    Fallo { sesion: String, texto: String },
    /// Acabo la tarea (`done`), con su ultimo texto.
    Hecho { sesion: String, texto: String },
    /// La respuesta a `hello` (`hello_ok`).
    HolaOk,
    /// Cualquier otro (`todos`, `turn_start`, `inbox`, `pong`…).
    Otro(String),
}

fn cadena(v: &Value, k: &str) -> String {
    v.get(k)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn lista(v: &Value, k: &str) -> Vec<String> {
    v.get(k)
        .and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

/// **Lee un evento**: su `seq` (0 si no lleva) y que es. `None` si no es
/// JSON o no tiene `type`.
pub fn leer_evento(texto: &str) -> Option<(u64, Evento)> {
    let v: Value = serde_json::from_str(texto).ok()?;
    let tipo = v.get("type")?.as_str()?;
    let seq = v.get("seq").and_then(Value::as_u64).unwrap_or(0);
    let sesion = cadena(&v, "session");
    let ev = match tipo {
        "session" => Evento::Sesion {
            sesion,
            cliente: v.get("client").and_then(Value::as_str).map(str::to_string),
        },
        "text_delta" => Evento::Trozo {
            sesion,
            texto: cadena(&v, "text"),
        },
        "assistant" => Evento::Respuesta {
            sesion,
            texto: cadena(&v, "text"),
        },
        "tool_start" => Evento::Herramienta {
            sesion,
            nombre: cadena(&v, "name"),
            entrada: v.get("input").cloned().unwrap_or(Value::Null),
        },
        "tool_end" => Evento::Hecha {
            sesion,
            nombre: cadena(&v, "name"),
            error: v.get("is_error").and_then(Value::as_bool).unwrap_or(false),
            texto: cadena(&v, "text"),
            archivos: lista(&v, "files"),
            imagenes: lista(&v, "images"),
        },
        "approval_request" => Evento::PidePermiso {
            sesion,
            permiso: Permiso {
                id: cadena(&v, "id"),
                herramienta: cadena(&v, "name"),
                resumen: cadena(&v, "summary"),
            },
        },
        "question" => Evento::Pregunta {
            sesion,
            pregunta: Pregunta {
                id: cadena(&v, "id"),
                texto: cadena(&v, "question"),
                opciones: v
                    .get("options")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .map(|o| Opcion {
                                etiqueta: cadena(o, "label"),
                                descripcion: cadena(o, "description"),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                varias: v.get("multi").and_then(Value::as_bool).unwrap_or(false),
            },
        },
        "status" => Evento::Estado {
            sesion,
            texto: cadena(&v, "text"),
        },
        "error" => Evento::Fallo {
            sesion,
            texto: cadena(&v, "text"),
        },
        "done" => Evento::Hecho {
            sesion,
            texto: cadena(&v, "text"),
        },
        "hello_ok" => Evento::HolaOk,
        otro => Evento::Otro(otro.to_string()),
    };
    Some((seq, ev))
}

// ------------------------------------------------------------ lo que se manda

/// Una tarea: el texto y los adjuntos (rutas del workspace que devolvio
/// `/api/upload`). `cliente` es el nombre con que se reconoce su evento
/// `session`.
pub fn chat(texto: &str, adjuntos: &[String], cliente: &str) -> String {
    json!({
        "type": "chat",
        "text": texto,
        "attachments": adjuntos,
        "client": cliente,
        "session": Value::Null,
    })
    .to_string()
}

pub fn aprobar(id: &str, ok: bool) -> String {
    json!({"type": "approve", "id": id, "ok": ok}).to_string()
}

/// La respuesta a una pregunta; vacia es «sin respuesta».
pub fn responder(id: &str, texto: &str) -> String {
    json!({"type": "answer", "id": id, "text": texto}).to_string()
}

pub fn cancelar(sesion: &str) -> String {
    json!({"type": "cancel", "session": sesion}).to_string()
}

pub fn hola(despues: u64) -> String {
    json!({"type": "hello", "after": despues}).to_string()
}

pub fn ping() -> String {
    json!({"type": "ping"}).to_string()
}

// ------------------------------------------------------------ lo que vuelve

/// Las carpetas del workspace que **no** son resultado: lo que se subio, la
/// bandeja de PixPin, lo de paso, las miniaturas, las sesiones, los scripts
/// de PixPin y las mini apps (una mini app es una carpeta con sus recursos;
/// su `index.html` solo no sirve fuera).
const NO_SON_RESULTADO: [&str; 7] = [
    "uploads",
    "inbox",
    ".tmp",
    ".thumbs",
    ".sessions",
    "pixpin_scripts",
    "apps",
];

/// **Si una ruta que devolvio una herramienta es un resultado** que traer
/// al chat: dentro del workspace (relativa, sin `..`), fuera de
/// [`NO_SON_RESULTADO`] y sin ser la escena reeditable de un plano o un
/// diagrama (`*.scene.json`, `*.diagram.json`) ni la imagen de paso de un pin
/// (`*.pin.png`). Es la misma regla que su biblioteca (`/api/library`).
pub fn es_resultado(rel: &str) -> bool {
    let rel = rel.trim();
    if rel.is_empty()
        || rel.starts_with('/')
        || rel.starts_with('\\')
        || rel.as_bytes().get(1) == Some(&b':')
        || rel.contains('\0')
    {
        return false;
    }
    let trozos: Vec<&str> = rel.split(['/', '\\']).collect();
    if trozos.iter().any(|t| *t == ".." || t.is_empty()) {
        return false;
    }
    if NO_SON_RESULTADO.contains(&trozos[0]) {
        return false;
    }
    let nombre = trozos.last().copied().unwrap_or_default().to_lowercase();
    !(nombre.ends_with(".scene.json")
        || nombre.ends_with(".diagram.json")
        || nombre.contains(".pin."))
}

/// Lo que se hace con un evento de la tarea.
#[derive(Debug, Clone, PartialEq)]
pub enum Paso {
    /// No es de esta tarea, o no hay que hacer nada.
    Nada,
    /// Es de esta tarea (para ensenar como va).
    Avance,
    /// Pide permiso: se pregunta a la persona y se contesta con [`aprobar`].
    Permiso(Permiso),
    /// Pregunta algo: se contesta con [`responder`].
    Pregunta(Pregunta),
    /// Acabo.
    Acabo,
}

/// **Lo que se va quedando de una tarea**: su sesion (en cuanto llega su
/// evento `session`), los ficheros que creo, los que pidio fijar en
/// pantalla, su ultimo texto y lo que fallo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Recogida {
    pub cliente: String,
    pub sesion: Option<String>,
    /// Rutas del workspace, en el orden en que salieron y sin repetir.
    pub archivos: Vec<String>,
    /// Las que el agente pidio fijar en PixPin (`pixpin` con `action: pin`):
    /// en este equipo las fija PinDesk.
    pub a_fijar: Vec<String>,
    pub texto: String,
    pub fallos: Vec<String>,
    pub acabada: bool,
}

/// Cuantos ficheros se traen como mucho de una tarea.
pub const TOPE_ARCHIVOS: usize = 24;

impl Recogida {
    pub fn nueva(cliente: &str) -> Recogida {
        Recogida {
            cliente: cliente.to_string(),
            ..Recogida::default()
        }
    }

    fn mia(&self, sesion: &str) -> bool {
        self.sesion.as_deref().is_some_and(|s| s == sesion)
    }

    fn apuntar(&mut self, rel: &str) {
        if es_resultado(rel)
            && self.archivos.len() < TOPE_ARCHIVOS
            && !self.archivos.iter().any(|a| a == rel)
        {
            self.archivos.push(rel.to_string());
        }
    }

    /// **Mira un evento** y dice que hacer.
    pub fn mirar(&mut self, ev: &Evento) -> Paso {
        if self.acabada {
            return Paso::Nada;
        }
        match ev {
            Evento::Sesion { sesion, cliente } => {
                if self.sesion.is_none() && cliente.as_deref() == Some(self.cliente.as_str()) {
                    self.sesion = Some(sesion.clone());
                    return Paso::Avance;
                }
                Paso::Nada
            }
            Evento::Trozo { sesion, .. } | Evento::Estado { sesion, .. } if self.mia(sesion) => {
                Paso::Avance
            }
            Evento::Respuesta { sesion, texto } if self.mia(sesion) => {
                if !texto.trim().is_empty() {
                    self.texto = texto.clone();
                }
                Paso::Avance
            }
            Evento::Herramienta {
                sesion,
                nombre,
                entrada,
            } if self.mia(sesion) => {
                if nombre == "pixpin"
                    && entrada.get("action").and_then(Value::as_str) == Some("pin")
                {
                    for f in entrada
                        .get("files")
                        .and_then(Value::as_array)
                        .into_iter()
                        .flatten()
                        .filter_map(Value::as_str)
                    {
                        if !self.a_fijar.iter().any(|a| a == f) {
                            self.a_fijar.push(f.to_string());
                        }
                    }
                }
                Paso::Avance
            }
            Evento::Hecha {
                sesion,
                error,
                archivos,
                imagenes,
                ..
            } if self.mia(sesion) => {
                if !error {
                    for f in archivos.iter().chain(imagenes) {
                        self.apuntar(f);
                    }
                }
                Paso::Avance
            }
            Evento::PidePermiso { sesion, permiso } if self.mia(sesion) => {
                Paso::Permiso(permiso.clone())
            }
            Evento::Pregunta { sesion, pregunta } if self.mia(sesion) => {
                Paso::Pregunta(pregunta.clone())
            }
            Evento::Fallo { sesion, texto } if self.mia(sesion) => {
                if !texto.trim().is_empty() {
                    self.fallos.push(texto.clone());
                }
                Paso::Avance
            }
            Evento::Hecho { sesion, texto } if self.mia(sesion) => {
                if !texto.trim().is_empty() {
                    self.texto = texto.clone();
                }
                // Lo que pidio fijar tambien es resultado (un PNG de paso de un
                // PDF, `*.pin.png`, se queda fuera: se fija el original).
                for f in self.a_fijar.clone() {
                    self.apuntar(&f);
                }
                self.acabada = true;
                Paso::Acabo
            }
            _ => Paso::Nada,
        }
    }
}

// ------------------------------------------------------------ en PinDesk

/// **El texto de partida de la caja que contesta una pregunta** del
/// agente: la pregunta, sus opciones numeradas y una linea `» ` donde se
/// escribe. Lo que se devuelve se lee con [`respuesta_de_la_caja`].
pub fn caja_de_pregunta(q: &Pregunta) -> String {
    let mut s = q.texto.trim().to_string();
    if !q.opciones.is_empty() {
        s.push('\n');
        for (i, o) in q.opciones.iter().enumerate() {
            s.push_str(&format!("\n{}. {}", i + 1, o.etiqueta.trim()));
            if !o.descripcion.trim().is_empty() {
                s.push_str(&format!(" — {}", o.descripcion.trim()));
            }
        }
    }
    s.push_str("\n\n» ");
    s
}

/// **Lo que se contesto en la caja**: sin el texto de partida (si sigue
/// delante), un numero de opcion pasa a su etiqueta (varios separados por
/// comas si admite varias) y lo vacio es «sin respuesta».
pub fn respuesta_de_la_caja(q: &Pregunta, partida: &str, escrito: &str) -> Option<String> {
    let escrito = escrito.replace("\r\n", "\n");
    let partida = partida.replace("\r\n", "\n");
    let resto = match escrito.strip_prefix(partida.trim_end()) {
        Some(r) => r,
        // Si se toco la pregunta, lo de despues de la ultima `»`.
        None => escrito
            .rsplit_once('»')
            .map_or(escrito.as_str(), |(_, r)| r),
    };
    let resto = resto.trim();
    if resto.is_empty() {
        return None;
    }
    let numeros: Vec<&str> = resto.split([',', ' ']).filter(|t| !t.is_empty()).collect();
    let elegidas: Option<Vec<String>> = numeros
        .iter()
        .map(|t| {
            t.parse::<usize>()
                .ok()
                .filter(|n| *n >= 1 && *n <= q.opciones.len())
                .map(|n| q.opciones[n - 1].etiqueta.clone())
        })
        .collect();
    match elegidas {
        Some(v) if !v.is_empty() && (q.varias || v.len() == 1) => Some(v.join(", ")),
        _ => Some(resto.to_string()),
    }
}

/// **El nombre con que se guarda en este equipo** un fichero del
/// workspace: el ultimo trozo de su ruta, sin lo que Windows no deja.
pub fn nombre_local(rel: &str) -> String {
    let n = rel.rsplit(['/', '\\']).next().unwrap_or_default();
    let n: String = n
        .chars()
        .map(|c| {
            if c.is_control() || "<>:\"/\\|?*".contains(c) {
                '_'
            } else {
                c
            }
        })
        .collect();
    let n = n.trim().trim_end_matches('.').trim();
    if n.is_empty() || n == "." {
        "resultado".into()
    } else {
        n.chars().take(120).collect()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn pregunta(varias: bool) -> Pregunta {
        Pregunta {
            id: "q".into(),
            texto: "¿Qué formato?".into(),
            opciones: vec![
                Opcion {
                    etiqueta: "PDF".into(),
                    descripcion: "para imprimir".into(),
                },
                Opcion {
                    etiqueta: "PNG".into(),
                    descripcion: String::new(),
                },
            ],
            varias,
        }
    }

    #[test]
    fn la_caja_de_una_pregunta_y_lo_que_se_contesta() {
        let q = pregunta(false);
        let partida = caja_de_pregunta(&q);
        assert_eq!(
            partida,
            "¿Qué formato?\n\n1. PDF — para imprimir\n2. PNG\n\n» "
        );
        assert_eq!(
            respuesta_de_la_caja(&q, &partida, &format!("{partida}2")).as_deref(),
            Some("PNG")
        );
        // Con los saltos de Windows y otra cosa escrita.
        let w = format!("{}en A3", partida.replace('\n', "\r\n"));
        assert_eq!(
            respuesta_de_la_caja(&q, &partida, &w).as_deref(),
            Some("en A3")
        );
        // Se borro la pregunta: lo escrito tal cual.
        assert_eq!(
            respuesta_de_la_caja(&q, &partida, "1").as_deref(),
            Some("PDF")
        );
        // Dos numeros sin admitir varias: el texto, no una eleccion.
        assert_eq!(
            respuesta_de_la_caja(&q, &partida, &format!("{partida}1, 2")).as_deref(),
            Some("1, 2")
        );
        let qv = pregunta(true);
        assert_eq!(
            respuesta_de_la_caja(&qv, &partida, &format!("{partida}1, 2")).as_deref(),
            Some("PDF, PNG")
        );
        // Un numero fuera de las opciones es texto.
        assert_eq!(
            respuesta_de_la_caja(&q, &partida, &format!("{partida}7")).as_deref(),
            Some("7")
        );
    }

    #[test]
    fn caso_negativo_sin_contestar() {
        let q = pregunta(false);
        let partida = caja_de_pregunta(&q);
        assert_eq!(respuesta_de_la_caja(&q, &partida, &partida), None);
        assert_eq!(respuesta_de_la_caja(&q, &partida, "   "), None);
        let sin = Pregunta {
            opciones: vec![],
            ..pregunta(false)
        };
        assert_eq!(caja_de_pregunta(&sin), "¿Qué formato?\n\n» ");
    }

    #[test]
    fn el_nombre_local_de_un_resultado() {
        assert_eq!(
            nombre_local("plans/plano con fotos.png"),
            "plano con fotos.png"
        );
        assert_eq!(nombre_local(r"outputs\sub\a.pdf"), "a.pdf");
        assert_eq!(nombre_local("outputs/a:b?.txt"), "a_b_.txt");
        assert_eq!(nombre_local("outputs/"), "resultado");
        assert_eq!(nombre_local("..."), "resultado");
    }

    fn ev(j: Value) -> Evento {
        leer_evento(&j.to_string()).unwrap().1
    }

    #[test]
    fn los_mensajes_son_los_que_espera_su_servidor() {
        let v: Value = serde_json::from_str(&chat(
            "Haz el plano",
            &["uploads/a.png".into()],
            "pindesk-1",
        ))
        .unwrap();
        assert_eq!(v["type"], "chat");
        assert_eq!(v["text"], "Haz el plano");
        assert_eq!(v["attachments"][0], "uploads/a.png");
        assert_eq!(v["client"], "pindesk-1");
        assert!(v["session"].is_null());
        let v: Value = serde_json::from_str(&aprobar("ab12", false)).unwrap();
        assert_eq!(
            (v["type"].as_str(), v["ok"].as_bool()),
            (Some("approve"), Some(false))
        );
        let v: Value = serde_json::from_str(&responder("q1", "La segunda")).unwrap();
        assert_eq!(v["text"], "La segunda");
        let v: Value = serde_json::from_str(&hola(41)).unwrap();
        assert_eq!(v["after"], 41);
        assert!(cancelar("s").contains("\"cancel\""));
        assert!(ping().contains("\"ping\""));
    }

    #[test]
    fn se_leen_los_eventos_de_su_servidor() {
        // Copiados de lo que emite `agent.py` y `server.py`.
        let (seq, e) = leer_evento(
            r#"{"type":"tool_end","id":"t1","name":"compose_plan","is_error":false,"text":"ok","seconds":1.2,"files":["plans/x.png","plans/x.scene.json"],"images":["plans/x.png"],"session":"s1","seq":7}"#,
        )
        .unwrap();
        assert_eq!(seq, 7);
        assert_eq!(
            e,
            Evento::Hecha {
                sesion: "s1".into(),
                nombre: "compose_plan".into(),
                error: false,
                texto: "ok".into(),
                archivos: vec!["plans/x.png".into(), "plans/x.scene.json".into()],
                imagenes: vec!["plans/x.png".into()],
            }
        );
        let e = ev(
            json!({"type":"approval_request","id":"a1","session":"s1","name":"run_shell","summary":"rm -rf /"}),
        );
        assert_eq!(
            e,
            Evento::PidePermiso {
                sesion: "s1".into(),
                permiso: Permiso {
                    id: "a1".into(),
                    herramienta: "run_shell".into(),
                    resumen: "rm -rf /".into()
                }
            }
        );
        let e = ev(
            json!({"type":"question","id":"q","session":"s1","question":"¿Cuál?","options":[{"label":"A","description":"la a"}],"multi":false}),
        );
        match e {
            Evento::Pregunta { pregunta, .. } => {
                assert_eq!(pregunta.texto, "¿Cuál?");
                assert_eq!(pregunta.opciones[0].etiqueta, "A");
            }
            otro => panic!("{otro:?}"),
        }
        assert_eq!(ev(json!({"type":"hello_ok","seq":3})), Evento::HolaOk);
        assert_eq!(
            ev(json!({"type":"todos","todos":[]})),
            Evento::Otro("todos".into())
        );
        assert!(leer_evento("no").is_none());
        assert!(leer_evento(r#"{"sin":"tipo"}"#).is_none());
    }

    #[test]
    fn que_es_un_resultado() {
        for si in [
            "plans/plano.png",
            "reports/informe.pdf",
            "outputs/tabla.xlsx",
            "diagrams/flujo.svg",
            "grafico.png",
            "outputs/sub/ñandú 2.pdf",
        ] {
            assert!(es_resultado(si), "{si}");
        }
        for no in [
            "",
            "uploads/2026-11-08/foto.jpg",
            "inbox/captura.png",
            ".tmp/x.png",
            "apps/calc/index.html",
            "plans/x.scene.json",
            "diagrams/d.diagram.json",
            "reports/r_p1.pin.png",
            "../fuera.txt",
            "plans/../../x",
            "/etc/passwd",
            "C:/Users/x.png",
            r"C:\Users\x.png",
            "a//b",
        ] {
            assert!(!es_resultado(no), "{no}");
        }
    }

    #[test]
    fn la_recogida_solo_mira_su_sesion() {
        let mut r = Recogida::nueva("pindesk-9");
        // Otra sesion (la interfaz web) empieza antes: no es la nuestra.
        assert_eq!(
            r.mirar(&ev(
                json!({"type":"session","session":"otra","client":"web"})
            )),
            Paso::Nada
        );
        assert_eq!(
            r.mirar(&ev(
                json!({"type":"session","session":"s1","client":"pindesk-9"})
            )),
            Paso::Avance
        );
        assert_eq!(r.sesion.as_deref(), Some("s1"));
        // Un permiso de la otra sesion NO lo contesta PinDesk.
        assert_eq!(
            r.mirar(&ev(json!({"type":"approval_request","id":"x","session":"otra","name":"run_shell","summary":"ls"}))),
            Paso::Nada
        );
        let p = r.mirar(&ev(json!({"type":"approval_request","id":"a1","session":"s1","name":"run_shell","summary":"dir"})));
        assert!(matches!(p, Paso::Permiso(ref x) if x.id == "a1" && x.herramienta == "run_shell"));
        r.mirar(&ev(json!({"type":"tool_end","session":"s1","name":"compose_plan","is_error":false,
            "files":["plans/p.png","plans/p.scene.json","uploads/foto.jpg"],"images":["plans/p.png"]})));
        // Lo que fallo no se trae.
        r.mirar(&ev(
            json!({"type":"tool_end","session":"s1","name":"create_pdf","is_error":true,
            "files":["reports/roto.pdf"],"images":[]}),
        ));
        r.mirar(&ev(
            json!({"type":"tool_end","session":"otra","name":"x","is_error":false,
            "files":["outputs/de_otro.pdf"],"images":[]}),
        ));
        // Pide fijar un PDF: PixPin no esta, lo fija PinDesk.
        r.mirar(&ev(
            json!({"type":"tool_start","session":"s1","name":"pixpin",
            "input":{"action":"pin","files":["reports/informe.pdf"]}}),
        ));
        r.mirar(&ev(
            json!({"type":"error","session":"s1","text":"No encontré PixPin."}),
        ));
        r.mirar(&ev(
            json!({"type":"assistant","session":"s1","text":"Listo: plans/p.png"}),
        ));
        assert_eq!(
            r.mirar(&ev(
                json!({"type":"done","session":"s1","text":"Listo: plans/p.png"})
            )),
            Paso::Acabo
        );
        assert_eq!(r.archivos, vec!["plans/p.png", "reports/informe.pdf"]);
        assert_eq!(r.a_fijar, vec!["reports/informe.pdf"]);
        assert_eq!(r.texto, "Listo: plans/p.png");
        assert_eq!(r.fallos, vec!["No encontré PixPin."]);
        // Acabada, ya no se mira nada.
        assert_eq!(
            r.mirar(&ev(json!({"type":"approval_request","id":"z","session":"s1","name":"run_shell","summary":"x"}))),
            Paso::Nada
        );
    }

    #[test]
    fn un_done_de_otra_sesion_no_acaba_la_nuestra() {
        let mut r = Recogida::nueva("c");
        r.mirar(&ev(json!({"type":"session","session":"s","client":"c"})));
        assert_eq!(
            r.mirar(&ev(json!({"type":"done","session":"t","text":""}))),
            Paso::Nada
        );
        assert!(!r.acabada);
        // Y antes de saber la sesion, nada es nuestro.
        let mut r = Recogida::nueva("c");
        assert_eq!(
            r.mirar(&ev(json!({"type":"done","session":"","text":""}))),
            Paso::Nada
        );
    }

    #[test]
    fn no_se_traen_mas_de_la_cuenta() {
        let mut r = Recogida::nueva("c");
        r.mirar(&ev(json!({"type":"session","session":"s","client":"c"})));
        let muchos: Vec<String> = (0..100).map(|i| format!("outputs/{i}.png")).collect();
        r.mirar(&ev(json!({"type":"tool_end","session":"s","name":"run_python","is_error":false,"files":muchos,"images":[]})));
        assert_eq!(r.archivos.len(), TOPE_ARCHIVOS);
    }
}
