//! **Respuestas cortas al actuar y «¿ya lo hiciste?»** (Android
//! `RespuestaCortaTest`, `BitacoraTest`, 21-nov-2026), por el turno de
//! verdad: tras una accion que se ve, «Listo.» y menos sitio para el modelo;
//! lo que falla se detalla; y lo hecho se cuenta al instante.

use std::cell::RefCell;
use std::collections::VecDeque;

use pindesk_agente::app::{App, Archivo, Chat, Peticion, Seccion, Ventana};
use pindesk_agente::planificador::{
    self, Llamada, MAX_TOKENS, MAX_TOKENS_TRAS_ACTUAR, Mensaje, Modelo, Motivo, Opciones, Respuesta,
};
use pindesk_agente::registro::Herramienta;
use pindesk_agente::{Agente, Dicho, Pildora};
use pindesk_frase::fechas::{Momento, dias_de};
use serde_json::{Value, json};

struct AppMinima {
    falla: bool,
}

impl App for AppMinima {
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
        Vec::new()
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
            dia: dias_de(2026, 11, 23),
            minuto: 600,
        }
    }
    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        match p {
            Peticion::Herramienta { .. } if self.falla => Err("no hay sitio en el disco".into()),
            Peticion::Herramienta { args, .. } => Ok(format!(
                "Apuntada «{}» en la lista Compras para mañana a las 10:00 (te avisará a esa hora).",
                args["texto"].as_str().unwrap_or_default()
            )),
            _ => Ok(String::new()),
        }
    }
}

struct Guion {
    r: RefCell<VecDeque<Respuesta>>,
    topes: RefCell<Vec<u32>>,
    pedidos: RefCell<usize>,
}

impl Guion {
    fn nuevo(r: Vec<Respuesta>) -> Guion {
        Guion {
            r: RefCell::new(r.into()),
            topes: RefCell::default(),
            pedidos: RefCell::new(0),
        }
    }
}

impl Modelo for Guion {
    fn poner_tope(&self, t: u32) {
        self.topes.borrow_mut().push(t);
    }
    fn completar(
        &self,
        _s: &str,
        _m: &[Mensaje],
        _h: &[Herramienta],
        _al: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        *self.pedidos.borrow_mut() += 1;
        Ok(self.r.borrow_mut().pop_front().unwrap_or_default())
    }
}

fn llama(n: &str, a: Value) -> Respuesta {
    Respuesta {
        texto: String::new(),
        llamadas: vec![Llamada {
            id: "c1".into(),
            nombre: n.into(),
            argumentos: a.to_string(),
        }],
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

fn sin_rapido() -> Opciones {
    Opciones {
        rapido: false,
        ..Opciones::default()
    }
}

#[test]
fn tras_actuar_listo_y_menos_sitio() {
    let mut app = AppMinima { falla: false };
    let mut agente = Agente::nuevo();
    let mut h = Vec::new();
    let m = Guion::nuevo(vec![
        llama("anadir_tarea", json!({"texto": "comprar pan"})),
        dice(
            "¡Claro! He apuntado la tarea «comprar pan» en tu lista Compras para mañana a las 10:00, y te avisaré a esa hora. ¿Algo más?",
        ),
    ]);
    let f = planificador::turno(
        &mut agente,
        &mut app,
        Some(&m),
        &mut Si,
        &mut h,
        "apunta comprar pan para mañana a las 10",
        &sin_rapido(),
    );
    assert_eq!(f.texto, "Listo.");
    assert_eq!(*m.topes.borrow(), vec![MAX_TOKENS, MAX_TOKENS_TRAS_ACTUAR]);
    assert_eq!(f.detalle.len(), 1);
    assert!(f.detalle[0].ok);
    // «¿Ya lo hiciste?», al instante y con la verdad.
    let f = planificador::turno(
        &mut agente,
        &mut app,
        Some(&m),
        &mut Si,
        &mut h,
        "¿ya lo hiciste?",
        &Opciones::default(),
    );
    assert_eq!(f.motivo, Motivo::Rapido);
    let t = f.avisos[0].arg("texto").unwrap_or_default().to_string();
    assert!(t.starts_with("Sí, hace un momento"), "{t}");
    assert!(t.contains("comprar pan"), "{t}");
    assert_eq!(*m.pedidos.borrow(), 2);
}

#[test]
fn si_falla_se_detalla_y_se_dice_que_no() {
    let mut app = AppMinima { falla: true };
    let mut agente = Agente::nuevo();
    let mut h = Vec::new();
    let m = Guion::nuevo(vec![
        llama("anadir_tarea", json!({"texto": "pan"})),
        dice("No pude guardarlo porque no queda sitio en el disco. ¿Lo intento en otra lista?"),
    ]);
    let f = planificador::turno(
        &mut agente,
        &mut app,
        Some(&m),
        &mut Si,
        &mut h,
        "apunta pan",
        &sin_rapido(),
    );
    assert!(f.texto.contains("disco"), "{}", f.texto);
    let f = planificador::turno(
        &mut agente,
        &mut app,
        None,
        &mut Si,
        &mut h,
        "¿lo apuntaste?",
        &Opciones::default(),
    );
    let t = f.avisos[0].arg("texto").unwrap_or_default().to_string();
    assert!(t.starts_with("No, falló porque"), "{t}");
}

#[test]
fn lo_que_solo_lee_se_contesta_entero() {
    let mut app = AppMinima { falla: false };
    let mut agente = Agente::nuevo();
    let mut h = Vec::new();
    let largo = "Tienes dos tareas pendientes: comprar pan y llamar a Juan por lo de la obra.";
    let m = Guion::nuevo(vec![llama("consultar_tareas", json!({})), dice(largo)]);
    let f = planificador::turno(
        &mut agente,
        &mut app,
        Some(&m),
        &mut Si,
        &mut h,
        "dime qué me queda y de qué",
        &sin_rapido(),
    );
    assert_eq!(f.texto, largo);
}

#[test]
fn las_instrucciones_piden_listo_sin_preambulo() {
    let s = planificador::sistema(&AppMinima { falla: false });
    assert!(s.contains("«Listo.»") && s.contains("preámbulo") && s.contains("lo_que_hice"));
}
