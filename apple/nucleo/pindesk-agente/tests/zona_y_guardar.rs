//! **«Marcar zona» y «guárdalo» con la imagen** (Android `7a3dddd5`,
//! `35d3c340` y `8bf2ffc1`, 0.280-0.282), por el turno de verdad: la zona
//! marcada va al modelo como adjunto y, sin decirlo, con lo que se guarde;
//! la captura de delante solo si se pide «con la imagen»; y a un chat
//! compartido se pide preguntar antes.

use std::cell::RefCell;
use std::collections::VecDeque;

use pindesk_agente::app::{App, Archivo, Chat, Peticion, Seccion, Ventana};
use pindesk_agente::planificador::{self, Mensaje, Modelo, Opciones, Respuesta};
use pindesk_agente::registro::Herramienta;
use pindesk_agente::{Agente, Dicho, Pildora};
use pindesk_frase::fechas::{Momento, dias_de};
use serde_json::{Value, json};

#[derive(Default)]
struct AppDeEstudio {
    pedidas: Vec<Peticion>,
    /// Un chat mas (para «abre Claude» con un chat que se llama asi).
    otro_chat: Option<&'static str>,
    imagenes: Vec<(Vec<u8>, String)>,
}

impl App for AppDeEstudio {
    fn ve(&self, _f: &str) -> bool {
        true
    }
    fn manejar(&self) -> bool {
        true
    }
    fn archivos(&self) -> Vec<Archivo> {
        Vec::new()
    }
    fn chats(&self) -> Vec<Chat> {
        let mut v = vec![Chat {
            id: "c1".into(),
            nombre: "Física".into(),
            cuando: 0,
        }];
        if let Some(n) = self.otro_chat {
            v.push(Chat {
                id: "c2".into(),
                nombre: n.into(),
                cuando: 0,
            });
        }
        v
    }
    fn ventanas(&self) -> Vec<Ventana> {
        Vec::new()
    }
    fn secciones(&self) -> Vec<Seccion> {
        Vec::new()
    }
    fn esquema(&self, _h: &str) -> Option<Value> {
        Some(json!({"descripcion": "", "parametros": {"type": "object", "properties": {}}}))
    }
    fn ahora(&self) -> Momento {
        Momento {
            dia: dias_de(2026, 12, 10),
            minuto: 600,
        }
    }
    fn guardar_imagen(&mut self, bytes: &[u8], mime: &str) -> Result<String, String> {
        self.imagenes.push((bytes.to_vec(), mime.to_string()));
        Ok(format!("/tmp/agente/imagen-{}.jpg", self.imagenes.len()))
    }
    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        self.pedidas.push(p);
        Ok("Escrito.".into())
    }
}

/// Lo que llevo adjunto cada vuelta.
type Adjunto = Option<(Vec<u8>, String)>;

struct Guion {
    r: RefCell<VecDeque<Respuesta>>,
    vistos: RefCell<Vec<Adjunto>>,
}

impl Modelo for Guion {
    fn completar(
        &self,
        _s: &str,
        m: &[Mensaje],
        _h: &[Herramienta],
        _al: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        self.vistos
            .borrow_mut()
            .push(m.last().and_then(|u| u.adjunto.clone()));
        Ok(self.r.borrow_mut().pop_front().unwrap_or_default())
    }
}

fn dice(t: &str) -> Respuesta {
    Respuesta {
        texto: t.into(),
        llamadas: Vec::new(),
    }
}

struct Si;
impl Pildora for Si {
    fn confirmar(&mut self, _p: &Dicho) -> bool {
        true
    }
}

const JPEG: &[u8] = &[0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3];

/// Lo que se mando a `nota_en_chat`.
fn nota(app: &AppDeEstudio) -> Value {
    app.pedidas
        .iter()
        .find_map(|p| match p {
            Peticion::Herramienta { nombre, args, .. } if nombre == "nota_en_chat" => {
                Some(args.clone())
            }
            _ => None,
        })
        .expect("se escribio en un chat")
}

fn turno(
    agente: &mut Agente,
    app: &mut AppDeEstudio,
    modelo: &Guion,
    historial: &mut Vec<Mensaje>,
    pedido: &str,
    o: &Opciones,
) {
    planificador::turno(agente, app, Some(modelo), &mut Si, historial, pedido, o);
}

#[test]
fn la_zona_marcada_va_al_modelo_y_con_lo_guardado_sin_decirlo() {
    let modelo = Guion {
        r: RefCell::new(vec![dice("Es la ley de Hooke: F = k·x.")].into()),
        vistos: RefCell::default(),
    };
    let mut agente = Agente::nuevo();
    let mut app = AppDeEstudio::default();
    let mut h = Vec::new();
    let zona = Opciones {
        adjunto: Some((JPEG.to_vec(), "image/jpeg".into())),
        zona: true,
        ve_imagenes: true,
        ..Opciones::default()
    };
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "¿qué es esto?",
        &zona,
    );
    // El modelo vio solo la zona.
    assert_eq!(
        modelo.vistos.borrow()[0]
            .as_ref()
            .map(|(b, _)| b.as_slice()),
        Some(JPEG)
    );
    // «Guárdalo en Física»: al instante, con la zona y preguntando si es
    // compartido.
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "guárdalo en el chat de Física",
        &Opciones::default(),
    );
    let a = nota(&app);
    assert_eq!(a["chat"], "Física");
    assert_eq!(a["preguntar_si_compartido"], true);
    assert_eq!(a["imagenes"], json!(["/tmp/agente/imagen-1.jpg"]));
    assert_eq!(app.imagenes[0].0, JPEG);
    assert!(a["texto"].as_str().unwrap().contains("Hooke"));
}

#[test]
fn la_captura_de_delante_solo_va_si_se_pide_con_la_imagen() {
    let modelo = Guion {
        r: RefCell::new(vec![dice("Es una viga biapoyada."), dice("Otra vez.")].into()),
        vistos: RefCell::default(),
    };
    let captura = Opciones {
        adjunto: Some((JPEG.to_vec(), "image/jpeg".into())),
        zona: false,
        ve_imagenes: true,
        ..Opciones::default()
    };
    // Caso negativo: sin decir «con la imagen», la captura no va.
    let mut agente = Agente::nuevo();
    let mut app = AppDeEstudio::default();
    let mut h = Vec::new();
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "¿qué ves?",
        &captura,
    );
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "guárdalo",
        &Opciones::default(),
    );
    let a = nota(&app);
    assert!(a.get("imagenes").is_none(), "{a}");
    assert!(app.imagenes.is_empty());
    // Pedida, si.
    let mut app = AppDeEstudio::default();
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "¿y ahora?",
        &captura,
    );
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "guárdalo con la imagen",
        &Opciones::default(),
    );
    assert_eq!(nota(&app)["imagenes"], json!(["/tmp/agente/imagen-1.jpg"]));
}

#[test]
fn abre_chatgpt_abre_su_web_al_instante() {
    let modelo = Guion {
        r: RefCell::new(VecDeque::new()),
        vistos: RefCell::default(),
    };
    let mut agente = Agente::nuevo();
    let mut app = AppDeEstudio::default();
    let mut h = Vec::new();
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "Abre ChatGPT",
        &Opciones::default(),
    );
    assert_eq!(
        app.pedidas,
        vec![Peticion::AbrirWeb {
            url: "https://chatgpt.com/".into(),
            nombre: "ChatGPT".into()
        }]
    );
    // Sin modelo: fue al instante.
    assert!(modelo.vistos.borrow().is_empty());
    // Caso negativo: con un chat que se llama «Claude», «abre Claude» es
    // ese chat, no la web.
    let mut app = AppDeEstudio {
        otro_chat: Some("Claude"),
        ..AppDeEstudio::default()
    };
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "abre Claude",
        &Opciones::default(),
    );
    assert!(
        !app.pedidas
            .iter()
            .any(|p| matches!(p, Peticion::AbrirWeb { .. })),
        "{:?}",
        app.pedidas
    );
}

#[test]
fn el_modelo_puede_abrir_una_direccion() {
    let modelo = Guion {
        r: RefCell::new(
            vec![
                Respuesta {
                    texto: String::new(),
                    llamadas: vec![pindesk_agente::Llamada {
                        id: "w1".into(),
                        nombre: "abrir_web".into(),
                        argumentos: json!({"sitio": "chat.qwen.ai"}).to_string(),
                    }],
                },
                dice("Listo."),
            ]
            .into(),
        ),
        vistos: RefCell::default(),
    };
    let mut agente = Agente::nuevo();
    let mut app = AppDeEstudio::default();
    let mut h = Vec::new();
    let o = Opciones {
        rapido: false,
        ..Opciones::default()
    };
    turno(
        &mut agente,
        &mut app,
        &modelo,
        &mut h,
        "llévame a la web de qwen para chatear",
        &o,
    );
    assert!(
        app.pedidas.contains(&Peticion::AbrirWeb {
            url: "https://chat.qwen.ai/".into(),
            nombre: "Qwen".into()
        }),
        "{:?}",
        app.pedidas
    );
}
