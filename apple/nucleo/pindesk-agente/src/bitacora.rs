//! **Lo que el agente hizo en esta sesión** (Android `BitacoraDelAgente`,
//! 21-nov-2026, el dueño: «a "¿ya lo hiciste?" que responda la verdad»):
//! cada acción con qué pidió el usuario, qué se hizo, si salió bien (o por
//! qué no), cuándo y qué ventana tenía delante. Solo en memoria (no se
//! guarda ni viaja: acaba con la app).
//!
//! - **Para el modelo, resumido** ([`Bitacora::para_el_modelo`]): las
//!   últimas, en cada pedido.
//! - **Al instante, sin modelo** ([`Bitacora::contestar`], por
//!   [`crate::intenciones`]): «¿ya lo hiciste?» → «Sí, hace un momento en
//!   Tareas: Apuntada «pan».» o «No, falló porque…»; «¿qué hiciste?» → lo de
//!   los últimos pedidos.
//!
//! Lo que solo lee (buscar, mirar) no se apunta si salió bien: no cambió
//! nada. En Windows no hay «deshazlo» del agente (Android deshace tareas,
//! aspecto y pantallas): lo pide el modelo con las acciones de siempre.

use pindesk_frase::fechas::Momento;

/// **Una acción de la sesión.** `resultado`: lo que dijo (o el motivo del
/// fallo).
#[derive(Debug, Clone, PartialEq)]
pub struct Apunte {
    pub pedido: String,
    pub accion: String,
    pub ok: bool,
    pub resultado: String,
    pub cuando: Momento,
    /// La ventana que tenía delante.
    pub pantalla: Option<String>,
    /// El usuario dijo que no (no se hizo).
    pub dijo_que_no: bool,
}

/// Qué se pregunta a la bitácora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Que {
    /// «¿Ya lo hiciste?»: lo del último pedido.
    Ultimo,
    /// «¿Qué hiciste?»: lo último hecho.
    Todo,
}

/// Cuántas se guardan, cuántas van al modelo y cuántas se cuentan.
pub const MAX: usize = 60;
pub const MAX_PARA_EL_MODELO: usize = 6;
pub const MAX_CONTADOS: usize = 3;
const LARGO_DICHO: usize = 140;
/// Lo que se le cuenta al modelo: lo de la última media hora.
pub const VALE_MINUTOS: i64 = 30;

#[derive(Debug, Clone, Default)]
pub struct Bitacora {
    apuntes: Vec<Apunte>,
}

fn minutos(m: Momento) -> i64 {
    m.dia * 1440 + i64::from(m.minuto)
}

/// Lo dicho por una acción, corto: sin «ERROR:», su primera línea y como
/// mucho [`LARGO_DICHO`] letras, sin el punto final.
fn corto(t: &str) -> String {
    let t = t.trim();
    let t = t.strip_prefix("ERROR:").unwrap_or(t).trim();
    let l = t.lines().next().unwrap_or("").trim();
    let l = if l.chars().count() > LARGO_DICHO {
        let c: String = l.chars().take(LARGO_DICHO).collect();
        format!("{}…", c.trim_end())
    } else {
        l.to_string()
    };
    l.trim_end_matches('.').to_string()
}

/// Lo dicho para el usuario: sin lo de entre paréntesis («(Proveedores)»,
/// el chat donde estaba), que alarga lo que suena.
fn dicho(t: &str) -> String {
    let c = corto(t);
    let mut s = String::new();
    let mut hondo = 0;
    for ch in c.chars() {
        match ch {
            '(' => hondo += 1,
            ')' if hondo > 0 => hondo -= 1,
            _ if hondo == 0 => s.push(ch),
            _ => {}
        }
    }
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" »", "»")
}

/// Las palabras con las que empieza un motivo que va en minúscula tras
/// «falló porque».
const EN_MINUSCULA: &[&str] = &[
    "No", "La", "El", "Los", "Las", "Hay", "Ya", "Un", "Una", "Ese", "Esa", "Eso", "Está", "Falta",
    "The", "There", "It", "That", "This", "No,",
];

/// **El motivo de un fallo, para decirlo** (22-nov-2026, el banco: «¿ya lo
/// abriste?» leía el error entero, con la lista de chats detrás): su
/// primera frase, sin la lista de lo que sí hay.
fn motivo(t: &str) -> String {
    let c = corto(t);
    let primera = crate::respuesta_corta::frases(&c)
        .into_iter()
        .next()
        .map(|f| f.trim_end_matches('.').to_string())
        .filter(|f| !f.is_empty())
        .unwrap_or(c);
    let palabra = primera.split(' ').next().unwrap_or("");
    if EN_MINUSCULA.contains(&palabra) {
        let mut ch = primera.chars();
        match ch.next() {
            Some(p) => p.to_lowercase().chain(ch).collect(),
            None => primera,
        }
    } else {
        primera
    }
}

fn mayuscula(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

fn en(p: &Option<String>, ingles: bool) -> String {
    match p.as_deref().map(str::trim).filter(|p| !p.is_empty()) {
        Some(p) if ingles => format!(" in {p}"),
        Some(p) => format!(" en {p}"),
        None => String::new(),
    }
}

impl Bitacora {
    /// **Apunta una acción** (lo hace el planificador tras cada una).
    pub fn apuntar(&mut self, a: Apunte) {
        self.apuntes.push(a);
        if self.apuntes.len() > MAX {
            self.apuntes.remove(0);
        }
    }

    pub fn todos(&self) -> &[Apunte] {
        &self.apuntes
    }

    pub fn vaciar(&mut self) {
        self.apuntes.clear();
    }

    /// Lo del último pedido con acciones (el bloque seguido del mismo
    /// pedido: el mismo pedido repetido más tarde es otro).
    fn del_ultimo_pedido(&self) -> &[Apunte] {
        let Some(ultimo) = self.apuntes.last() else {
            return &[];
        };
        let desde = self
            .apuntes
            .iter()
            .rposition(|a| a.pedido != ultimo.pedido)
            .map_or(0, |i| i + 1);
        &self.apuntes[desde..]
    }

    /// «hace un momento», «hace 5 minutos», «a las 10:42» (o en inglés).
    pub fn hace_cuanto(cuando: Momento, ahora: Momento, ingles: bool) -> String {
        let m = (minutos(ahora) - minutos(cuando)).max(0);
        if m < 2 {
            if ingles {
                "a moment ago"
            } else {
                "hace un momento"
            }
            .to_string()
        } else if m < 60 {
            if ingles {
                format!("{m} minutes ago")
            } else {
                format!("hace {m} minutos")
            }
        } else {
            format!(
                "{} {:02}:{:02}",
                if ingles { "at" } else { "a las" },
                cuando.minuto / 60,
                cuando.minuto % 60
            )
        }
    }

    /// **«¿Ya lo hiciste?»** (`Que::Ultimo`) o **«¿qué hiciste?»**
    /// (`Que::Todo`): la verdad de la bitácora, en una o dos frases.
    pub fn contestar(&self, que: Que, ingles: bool, ahora: Momento) -> String {
        let l = self.del_ultimo_pedido();
        if l.is_empty() {
            return if ingles {
                "I haven't done anything yet in this session."
            } else {
                "Todavía no he hecho nada en esta sesión."
            }
            .to_string();
        }
        if que == Que::Todo {
            let desde = self.apuntes.len().saturating_sub(MAX_CONTADOS);
            return self.apuntes[desde..]
                .iter()
                .map(|a| {
                    let estado = if a.dijo_que_no {
                        if ingles {
                            " (you said no)"
                        } else {
                            " (dijiste que no)"
                        }
                        .to_string()
                    } else if !a.ok {
                        if ingles {
                            format!(" (failed: {})", corto(&a.resultado))
                        } else {
                            format!(" (falló: {})", corto(&a.resultado))
                        }
                    } else {
                        String::new()
                    };
                    let r = dicho(&a.resultado);
                    format!(
                        "{}{}: {}{estado}.",
                        mayuscula(&Bitacora::hace_cuanto(a.cuando, ahora, ingles)),
                        en(&a.pantalla, ingles),
                        if r.is_empty() { a.accion.clone() } else { r }
                    )
                })
                .collect::<Vec<_>>()
                .join(" ");
        }
        let fallo = l.iter().find(|a| !a.ok);
        let bien = l.iter().rev().find(|a| a.ok);
        match (fallo, bien) {
            (Some(f), _) if f.dijo_que_no => if ingles {
                "No: you said no, so I didn't do it."
            } else {
                "No: me dijiste que no y no lo hice."
            }
            .to_string(),
            (Some(f), b) => {
                let antes = b.map_or(String::new(), |b| {
                    if ingles {
                        format!(" (I did get to: {})", dicho(&b.resultado))
                    } else {
                        format!(" (sí llegué a: {})", dicho(&b.resultado))
                    }
                });
                if ingles {
                    format!("No, it failed because {}{antes}.", motivo(&f.resultado))
                } else {
                    format!("No, falló porque {}{antes}.", motivo(&f.resultado))
                }
            }
            (None, Some(b)) => format!(
                "{}, {}{}: {}.",
                if ingles { "Yes" } else { "Sí" },
                Bitacora::hace_cuanto(b.cuando, ahora, ingles),
                en(&b.pantalla, ingles),
                dicho(&b.resultado)
            ),
            (None, None) => "No.".into(),
        }
    }

    /// **Lo hecho, resumido para el modelo** (una línea por acción, las
    /// últimas [`MAX_PARA_EL_MODELO`] de la última media hora), o `None`.
    pub fn para_el_modelo(&self, ahora: Momento) -> Option<String> {
        let desde = minutos(ahora) - VALE_MINUTOS;
        let l: Vec<&Apunte> = self
            .apuntes
            .iter()
            .filter(|a| minutos(a.cuando) >= desde)
            .collect();
        if l.is_empty() {
            return None;
        }
        let l = &l[l.len().saturating_sub(MAX_PARA_EL_MODELO)..];
        let lineas: Vec<String> = l
            .iter()
            .map(|a| {
                let estado = if a.dijo_que_no {
                    "el usuario dijo que no"
                } else if a.ok {
                    "ok"
                } else {
                    "falló"
                };
                let pedido: String = a.pedido.chars().take(80).collect();
                format!(
                    "- {}{} · pidió «{pedido}» · {}: {estado} · {}",
                    Bitacora::hace_cuanto(a.cuando, ahora, false),
                    en(&a.pantalla, false),
                    a.accion,
                    corto(&a.resultado)
                )
            })
            .collect();
        Some(format!(
            "Lo que hiciste en esta sesión (para «¿ya lo hiciste?», «¿qué hiciste?»; lo último al final):\n{}",
            lineas.join("\n")
        ))
    }
}

/// **Si `q` (llano) pregunta «¿ya lo hiciste?»** o «¿qué hiciste?».
pub fn pregunta_de(q: &str) -> Option<Que> {
    let q = q.trim();
    let q = q.strip_prefix("y ").unwrap_or(q);
    const VERBOS: &[&str] = &[
        "hiciste",
        "has hecho",
        "pusiste",
        "has puesto",
        "apuntaste",
        "has apuntado",
        "abriste",
        "has abierto",
        "cambiaste",
        "has cambiado",
        "mandaste",
        "has mandado",
        "guardaste",
        "has guardado",
        "borraste",
        "has borrado",
    ];
    // «(ya) lo hiciste (ya)», «ya la abriste».
    let sin_ya = q.strip_prefix("ya ").unwrap_or(q);
    for p in ["lo ", "la ", "los ", "las "] {
        if let Some(r) = sin_ya.strip_prefix(p) {
            let r = r.strip_suffix(" ya").unwrap_or(r);
            if VERBOS.contains(&r) {
                return Some(Que::Ultimo);
            }
        }
    }
    const ULTIMO: &[&str] = &[
        "hiciste",
        "hiciste ya",
        "lo hiciste",
        "hizo",
        "se hizo",
        "is it done",
        "is it done yet",
        "done yet",
        "have you done it",
        "have you done that",
        "have you done it yet",
        "have you done that yet",
    ];
    for estado in ["esta", "quedo"] {
        for h in ["hecho", "puesto", "apuntado", "listo", "guardado"] {
            if sin_ya == format!("{estado} {h}") {
                return Some(Que::Ultimo);
            }
        }
    }
    if ULTIMO.contains(&q) || ULTIMO.contains(&sin_ya) {
        return Some(Que::Ultimo);
    }
    // «did you do it (already/yet)», «did you open that».
    if let Some(r) = q.strip_prefix("did you ") {
        let r = r
            .strip_suffix(" already")
            .or_else(|| r.strip_suffix(" yet"))
            .unwrap_or(r);
        for v in ["do", "finish", "add", "open", "save", "send", "change"] {
            if r == format!("{v} it") || r == format!("{v} that") {
                return Some(Que::Ultimo);
            }
        }
    }
    const TODO: &[&str] = &[
        "que hiciste",
        "que has hecho",
        "que acabas de hacer",
        "que hiciste antes",
        "que has hecho hasta ahora",
        "que es lo que hiciste",
        "que es lo que has hecho",
        "que es lo ultimo que hiciste",
        "que es lo ultimo que has hecho",
        "what did you do",
        "what did you just do",
        "what have you done",
    ];
    if TODO.contains(&q) {
        return Some(Que::Todo);
    }
    None
}

#[cfg(test)]
mod pruebas {
    //! Las de `BitacoraTest.kt`.
    use super::*;

    fn a(min: u32) -> Momento {
        Momento {
            dia: 20_000,
            minuto: min,
        }
    }

    fn apunte(pedido: &str, accion: &str, ok: bool, r: &str, min: u32) -> Apunte {
        Apunte {
            pedido: pedido.into(),
            accion: accion.into(),
            ok,
            resultado: r.into(),
            cuando: a(min),
            pantalla: Some("Tareas".into()),
            dijo_que_no: false,
        }
    }

    #[test]
    fn ya_lo_hiciste_dice_la_verdad() {
        let mut b = Bitacora::default();
        assert_eq!(
            b.contestar(Que::Ultimo, false, a(600)),
            "Todavía no he hecho nada en esta sesión."
        );
        b.apuntar(apunte(
            "apunta pan",
            "anadir_tarea",
            true,
            "Apuntada «pan» en Compras.",
            600,
        ));
        assert_eq!(
            b.contestar(Que::Ultimo, false, a(600)),
            "Sí, hace un momento en Tareas: Apuntada «pan» en Compras."
        );
        assert_eq!(
            b.contestar(Que::Ultimo, true, a(605)),
            "Yes, 5 minutes ago in Tareas: Apuntada «pan» en Compras."
        );
        b.apuntar(apunte(
            "abre el chat Benavides",
            "abrir_chat",
            false,
            "ERROR: No hay ningun chat «Benavides». Chats: «Obra», «Casa». No hice nada.",
            610,
        ));
        assert_eq!(
            b.contestar(Que::Ultimo, false, a(611)),
            "No, falló porque no hay ningun chat «Benavides»."
        );
        let todo = b.contestar(Que::Todo, false, a(700));
        assert!(
            todo.starts_with("A las 10:00 en Tareas: Apuntada"),
            "{todo}"
        );
        assert!(todo.contains("(falló:"), "{todo}");
    }

    #[test]
    fn el_no_del_usuario_se_dice() {
        let mut b = Bitacora::default();
        let mut x = apunte("borra el chat", "borrar_chat", false, "", 10);
        x.dijo_que_no = true;
        b.apuntar(x);
        assert_eq!(
            b.contestar(Que::Ultimo, false, a(10)),
            "No: me dijiste que no y no lo hice."
        );
    }

    #[test]
    fn al_modelo_lo_de_la_ultima_media_hora() {
        let mut b = Bitacora::default();
        assert_eq!(b.para_el_modelo(a(100)), None);
        b.apuntar(apunte("viejo", "abrir_pantalla", true, "Abierto.", 10));
        b.apuntar(apunte(
            "apunta pan",
            "anadir_tarea",
            true,
            "Apuntada «pan».",
            90,
        ));
        let m = b.para_el_modelo(a(100)).unwrap();
        assert!(m.contains("pidió «apunta pan» · anadir_tarea: ok"), "{m}");
        assert!(!m.contains("viejo"), "{m}");
    }

    #[test]
    fn se_reconoce_la_pregunta() {
        for q in [
            "ya lo hiciste",
            "lo hiciste",
            "lo pusiste",
            "ya la abriste",
            "esta hecho",
            "ya esta hecho",
            "did you do it",
            "did you add it already",
            "is it done",
        ] {
            assert_eq!(pregunta_de(q), Some(Que::Ultimo), "{q}");
        }
        for q in ["que hiciste", "que has hecho", "what did you do"] {
            assert_eq!(pregunta_de(q), Some(Que::Todo), "{q}");
        }
        for q in ["abre las tareas", "lo que hiciste ayer en la obra"] {
            assert_eq!(pregunta_de(q), None, "{q}");
        }
    }
}
