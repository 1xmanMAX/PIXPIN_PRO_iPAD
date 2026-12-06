//! **La orden a la IA en modo sin preguntas** (Android `OrdenRapidaTest`,
//! `a5de7b91` y `86b6da0d`): con un modelo de mentira que primero pregunta,
//! se le obliga a decidir y concluir, lo pedido se hace (con su nivel de
//! aviso), lo que borra no se hace sin nadie que lo confirme y nunca acaba en
//! una pregunta.

use std::cell::RefCell;
use std::collections::VecDeque;

use pindesk_agente::Agente;
use pindesk_agente::app::{App, Archivo, Chat, Peticion, Seccion, Ventana};
use pindesk_agente::planificador::{Llamada, Mensaje, Modelo, Motivo, Opciones, Respuesta, Rol};
use pindesk_agente::registro::Herramienta;
use pindesk_agente::sin_preguntas::{self, DECIDE_TU, SIN_PREGUNTAS, es_pregunta};
use pindesk_frase::fechas::{Momento, dias_de};
use serde_json::{Value, json};

#[derive(Default)]
struct AppDeTareas {
    tareas: Vec<Value>,
    borradas: Vec<Value>,
}

impl App for AppDeTareas {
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
            dia: dias_de(2026, 11, 29),
            minuto: 600,
        }
    }
    fn hacer(&mut self, p: Peticion) -> Result<String, String> {
        match p {
            Peticion::Herramienta { nombre, args, .. } if nombre == "anadir_tarea" => {
                let t = args["texto"].as_str().unwrap_or_default().to_string();
                self.tareas.push(args);
                Ok(format!("Apuntada «{t}»."))
            }
            Peticion::Herramienta { nombre, args, .. } if nombre == "borrar_lista" => {
                self.borradas.push(args);
                Ok("Borrada.".into())
            }
            _ => Ok(String::new()),
        }
    }
}

/// Un guion que apunta lo que le llega en cada vuelta.
struct Guion {
    r: RefCell<VecDeque<Respuesta>>,
    recibido: RefCell<Vec<(String, Vec<Mensaje>)>>,
}

impl Guion {
    fn nuevo(r: Vec<Respuesta>) -> Guion {
        Guion {
            r: RefCell::new(r.into()),
            recibido: RefCell::default(),
        }
    }
}

impl Modelo for Guion {
    fn completar(
        &self,
        s: &str,
        m: &[Mensaje],
        _h: &[Herramienta],
        _al: &mut dyn FnMut(&str),
    ) -> Result<Respuesta, String> {
        self.recibido.borrow_mut().push((s.to_string(), m.to_vec()));
        Ok(self.r.borrow_mut().pop_front().unwrap_or_default())
    }
}

fn llama(n: &str, a: Value) -> Respuesta {
    Respuesta {
        texto: String::new(),
        llamadas: vec![Llamada {
            id: format!("c-{n}"),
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

fn sin_conclusion(p: &str) -> String {
    format!(
        "No pude decidirlo sin ti: {}.",
        p.trim()
            .trim_start_matches('¿')
            .trim_end_matches(['?', '？', '؟'])
    )
}

fn orden(
    app: &mut AppDeTareas,
    m: &Guion,
    pedido: &str,
    pasadas: usize,
) -> sin_preguntas::Resultado {
    sin_preguntas::hacer(
        &mut Agente::nuevo(),
        app,
        Some(m),
        pedido,
        // Sin lo de al instante: lo que se prueba es el modelo.
        &Opciones {
            rapido: false,
            ..Opciones::default()
        },
        pasadas,
        &sin_conclusion,
    )
}

#[test]
fn si_primero_pregunta_se_le_obliga_a_decidir_y_concluye_con_el_nivel() {
    let mut app = AppDeTareas::default();
    let m = Guion::nuevo(vec![
        dice("¿A qué hora quieres que te lo recuerde?"),
        llama(
            "anadir_tarea",
            json!({"texto": "llamar al banco", "fecha": "hoy a las 17:00", "nivel": "llamada"}),
        ),
        dice(
            "Apunté «llamar al banco» hoy a las 17:00 y te llamará. Supuse las 17:00 porque no dijiste la hora.",
        ),
    ]);
    let r = orden(
        &mut app,
        &m,
        "crea una tarea para llamar al banco, llámame y recuérdamelo",
        2,
    );
    assert_eq!(r.pasadas, 2);
    assert!(!r.forzada);
    assert!(!es_pregunta(&r.texto));
    assert!(r.texto.contains("Supuse las 17:00"), "{}", r.texto);
    assert_eq!(r.hechas, ["anadir_tarea"]);
    assert_eq!(app.tareas.len(), 1);
    assert_eq!(app.tareas[0]["fecha"], "hoy a las 17:00");
    assert_eq!(app.tareas[0]["nivel"], "llamada");
    // Las instrucciones del modo iban con la orden desde la primera vuelta…
    let rec = m.recibido.borrow();
    let primero = rec[0].1.iter().find(|x| x.rol == Rol::Usuario).unwrap();
    assert!(primero.texto.contains("MODO SIN PREGUNTAS"));
    assert!(SIN_PREGUNTAS.contains("nivel"));
    // …y la segunda pasada le contesto «decide tu y concluye».
    assert!(
        rec[1]
            .1
            .iter()
            .any(|x| x.rol == Rol::Usuario && x.texto.starts_with(DECIDE_TU))
    );
}

#[test]
fn si_sigue_preguntando_se_quita_la_pregunta_y_nunca_acaba_en_una() {
    let mut app = AppDeTareas::default();
    let m = Guion::nuevo(vec![
        dice("¿Para qué día?"),
        dice("¿Seguro que no me dices el día?"),
        dice("No tengo el día. ¿Lo pongo para mañana?"),
    ]);
    let r = orden(&mut app, &m, "apunta lo del dentista", 2);
    assert_eq!(r.pasadas, 3);
    assert!(r.forzada);
    assert_eq!(r.texto, "No tengo el día.");
    // Y si solo era una pregunta, queda dicho que no se pudo decidir.
    let m = Guion::nuevo(vec![
        dice("¿Qué lista?"),
        dice("¿Qué lista?"),
        dice("¿Qué lista?"),
    ]);
    let solo = orden(&mut app, &m, "muévelo", 2);
    assert!(solo.forzada);
    assert!(!es_pregunta(&solo.texto), "{}", solo.texto);
    assert!(
        solo.texto.starts_with("No pude decidirlo"),
        "{}",
        solo.texto
    );
}

#[test]
fn lo_que_borra_no_se_hace_sin_nadie_que_lo_confirme() {
    let mut app = AppDeTareas::default();
    let m = Guion::nuevo(vec![
        llama("borrar_lista", json!({"lista": "Compra"})),
        dice("No borré la lista «Compra»: eso hay que confirmarlo y ahora no se puede."),
    ]);
    let r = orden(&mut app, &m, "borra la lista de la compra", 2);
    assert!(app.borradas.is_empty());
    assert_eq!(r.motivo, Motivo::Listo);
    assert!(!es_pregunta(&r.texto));
    assert!(r.hechas.is_empty());
}
