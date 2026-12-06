//! **Una orden a la IA que se hace de fondo y siempre acaba** (Android
//! `a5de7b91`, `OrdenSinPreguntas`; el menu rapido: «crea una tarea para
//! mañana a las 9, llámame y recuérdamelo», sin conversacion).
//!
//! Es el turno de siempre ([`crate::planificador::turno`]) con las
//! instrucciones del modo **sin preguntas** ([`SIN_PREGUNTAS`]: decide lo
//! razonable, no pide confirmaciones, acaba con el resultado) y, por si aun
//! asi contesta con una pregunta, un **posprocesado**: si lo ultimo que dice
//! es una pregunta ([`es_pregunta`]), se le contesta [`DECIDE_TU`] (otra
//! pasada con lo hablado) hasta `max_pasadas` veces; si sigue preguntando, se
//! quita la pregunta y queda lo dicho, o la frase de `sin_conclusion` si no
//! habia nada mas. **Nunca acaba en una pregunta.**
//!
//! Lo que borra, manda o comparte no se hace: no hay a quien preguntar
//! ([`SinNadie`] dice que no a todo). El resultado lo guarda la app en
//! «Mensajes guardados».

use crate::Dicho;
use crate::app::App;
use crate::ejecutar::{Agente, Pildora};
use crate::planificador::{self, Mensaje, Modelo, Motivo, Opciones};

/// **Las instrucciones del modo sin preguntas** (las de Android, con el
/// nivel de aviso de `86b6da0d` dicho como lo hace el PC: el parametro
/// `nivel` de `anadir_tarea`).
pub const SIN_PREGUNTAS: &str = "MODO SIN PREGUNTAS (esto manda sobre todo lo anterior): esta orden te llega de fondo, desde el menú rápido del PC, y nadie va a contestarte. NO hagas ninguna pregunta ni pidas confirmación. Si falta un dato, decide tú lo más razonable con lo que sabes (la fecha y la hora de ahora, la memoria, lo habitual: «por la tarde» son las 17:00, sin día es hoy o, si esa hora ya pasó, mañana) y hazlo. Lo que borra, manda o comparte no se puede confirmar ahora: no lo hagas y dilo. Acaba SIEMPRE con el resultado en una a tres frases, en el idioma de la orden: qué hiciste y qué supusiste («Supuse las 17:00 de hoy.»). Tu respuesta se guarda en el chat «Mensajes guardados»: nada de «¿algo más?» ni preguntas al final. Si pide que le llamen («llámame») o que le avisen antes, apunta la tarea con su hora y ponle el nivel de aviso en anadir_tarea (nivel «llamada», o «escalonado» si quiere avisos antes); si no lo pide, no pongas nivel.";

/// Lo que se le contesta cuando pregunta.
pub const DECIDE_TU: &str = "No puedo contestarte: estoy ocupado y no hay nadie para responder. Decide tú lo más razonable con lo que sabes, hazlo con las herramientas y acaba con el resultado en una a tres frases, diciendo qué supusiste. No preguntes nada.";

/// La pildora de una orden de fondo: **nadie contesta**, asi que lo que hay
/// que confirmar es un no.
pub struct SinNadie;

impl Pildora for SinNadie {
    fn confirmar(&mut self, _pregunta: &Dicho) -> bool {
        false
    }
}

/// **Como acabo**: lo que se guarda, lo hecho, cuantas pasadas y si hubo que
/// quitar una pregunta.
#[derive(Debug, Clone, PartialEq)]
pub struct Resultado {
    /// Lo que dijo el modelo, ya sin pregunta al final (vacio si solo hubo
    /// `avisos`).
    pub texto: String,
    /// Lo que dijo el agente (lo hecho al instante, un fallo): la app lo
    /// traduce.
    pub avisos: Vec<Dicho>,
    pub hechas: Vec<String>,
    pub pasadas: usize,
    pub forzada: bool,
    pub motivo: Motivo,
}

/// Los signos de pregunta de los alfabetos de la app.
const PREGUNTAS: [char; 3] = ['?', '？', '؟'];
/// Lo que puede ir detras del signo (cierres de comillas y parentesis).
const CIERRES: [char; 7] = [')', '»', '"', '\'', '”', '’', ']'];

/// **Si `t` acaba en una pregunta**: su ultima frase lleva «?» (tambien los
/// de otros alfabetos), aunque detras vaya un cierre.
pub fn es_pregunta(t: &str) -> bool {
    let s = t.trim_end_matches(|c: char| c.is_whitespace() || CIERRES.contains(&c));
    s.chars().last().is_some_and(|c| PREGUNTAS.contains(&c))
}

/// Las frases de un texto (cortado tras `.`, `!`, `?`, `…` y un espacio).
fn frases(t: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut actual = String::new();
    let mut tras_fin = false;
    for c in t.trim().chars() {
        if tras_fin && c.is_whitespace() {
            v.push(std::mem::take(&mut actual).trim().to_string());
            tras_fin = false;
            continue;
        }
        actual.push(c);
        tras_fin = matches!(c, '.' | '!' | '…') || PREGUNTAS.contains(&c);
    }
    if !actual.trim().is_empty() {
        v.push(actual.trim().to_string());
    }
    v.retain(|f| !f.is_empty());
    v
}

/// `t` sin las preguntas del final («Creé la tarea. ¿Quieres que la mueva?»
/// → «Creé la tarea.»).
pub fn sin_pregunta_final(t: &str) -> String {
    let mut f = frases(t);
    while f.last().is_some_and(|x| es_pregunta(x)) {
        f.pop();
    }
    f.join(" ")
}

/// Lo que queda si el texto aun acabara en «?»: el signo cambiado por un
/// punto.
fn sin_signo(t: &str) -> String {
    let s = t.trim_end_matches(|c: char| c.is_whitespace() || CIERRES.contains(&c));
    let corte = s.trim_end_matches(PREGUNTAS);
    format!("{corte}.")
}

/// **Hace la orden** hasta el final. `base`: las opciones del turno (la nota
/// con la hora de ahora, por ejemplo); se le anaden las instrucciones del
/// modo. `sin_conclusion` dice que no se pudo decidir, con lo que pregunto
/// (o la orden, si no dijo nada), en el idioma de la app.
pub fn hacer(
    agente: &mut Agente,
    app: &mut dyn App,
    modelo: Option<&dyn Modelo>,
    orden: &str,
    base: &Opciones,
    max_pasadas: usize,
    sin_conclusion: &dyn Fn(&str) -> String,
) -> Resultado {
    let mut o = base.clone();
    o.entera = true;
    o.nota = Some(match base.nota.as_deref().map(str::trim) {
        Some(n) if !n.is_empty() => format!("{n}\n\n{SIN_PREGUNTAS}"),
        _ => SIN_PREGUNTAS.to_string(),
    });
    let mut historial: Vec<Mensaje> = Vec::new();
    let mut f = planificador::turno(
        agente,
        app,
        modelo,
        &mut SinNadie,
        &mut historial,
        orden,
        &o,
    );
    let mut hechas = f.hechas.clone();
    let mut pasadas = 1;
    // «Decide tú» no es una orden de las de al instante, y lleva lo mismo.
    let otra = Opciones {
        rapido: false,
        adjunto: None,
        captura: None,
        ..o.clone()
    };
    while f.motivo == Motivo::Listo && es_pregunta(&f.texto) && pasadas <= max_pasadas {
        f = planificador::turno(
            agente,
            app,
            modelo,
            &mut SinNadie,
            &mut historial,
            DECIDE_TU,
            &otra,
        );
        hechas.extend(f.hechas.iter().cloned());
        pasadas += 1;
    }
    let mut texto = f.texto.trim().to_string();
    let mut forzada = false;
    if es_pregunta(&texto) {
        forzada = true;
        let sin = sin_pregunta_final(&texto);
        texto = if sin.is_empty() {
            sin_conclusion(&texto)
        } else {
            sin
        };
    }
    if texto.is_empty() && f.avisos.is_empty() {
        texto = sin_conclusion(orden);
    }
    // Lo prometido, pase lo que pase: lo guardado no acaba en «?».
    if es_pregunta(&texto) {
        texto = sin_signo(&texto);
    }
    let mut vistas = Vec::new();
    hechas.retain(|h| {
        let nueva = !vistas.contains(h);
        if nueva {
            vistas.push(h.clone());
        }
        nueva
    });
    Resultado {
        texto,
        avisos: f.avisos,
        hechas,
        pasadas,
        forzada,
        motivo: f.motivo,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_las_preguntas_en_varios_alfabetos_y_quita_solo_las_del_final() {
        assert!(es_pregunta("¿A qué hora?"));
        assert!(es_pregunta("Listo. Want me to move it?"));
        assert!(es_pregunta("何時ですか？"));
        assert!(es_pregunta("في أي ساعة؟"));
        assert!(es_pregunta("¿Te lo pongo a las 5? »"));
        assert!(!es_pregunta("Apunté la tarea (¿la del banco?) para hoy."));
        assert!(!es_pregunta(""));
        assert_eq!(
            sin_pregunta_final("Creé la tarea. ¿Quieres que la mueva? ¿Algo más?"),
            "Creé la tarea."
        );
        assert_eq!(sin_signo("¿Lo pongo mañana? »"), "¿Lo pongo mañana.");
    }
}
