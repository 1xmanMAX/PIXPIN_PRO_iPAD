//! **Más órdenes al instante, y las que no lo son** (Android
//! `IntencionesRapidas` e `IntencionesDeMas`, 21/22-nov-2026, el banco del
//! agente), aparte de [`crate::intenciones`] para engancharlas con pocas
//! líneas:
//!
//! - **Lo mal oído del principio** ([`corregir_el_principio`]): «habre las
//!   tareas», «buelve», «a punta…», «apúntame…».
//! - **La pantalla por cómo suena** ([`pantalla_parecida`]): «abre a
//!   justes», «los guardado», «las elecciones», «ve al orario».
//! - **Dos órdenes en una** ([`dos_ordenes`]): «busca el informe y ábrelo»,
//!   «tacha X y apunta Y»: al modelo, que hace las dos.
//! - **Tachar, crear y renombrar chats, filtrar y buscar en el documento**
//!   ([`interpretar`]), como el camino rápido del chat (`pindesk-ia`
//!   `rapido.rs`, el mismo que el móvil).
//! - **Lo que no dice qué** ([`sin_decir_que`]): «apunta eso», «busca eso»,
//!   «marca la tarea como hecha»: al modelo, que pregunta.
//!
//! Todo con el texto ya llano ([`crate::texto::llano`]) salvo los nombres,
//! que se cortan del original (con sus mayúsculas y tildes).

use serde_json::{Value, json};

use crate::app::{App, Clase, Pantalla};
use crate::fonetico;
use crate::intenciones::Orden;
use crate::texto::llano;

/// Lo que nombra «eso» sin decir qué: no es una tarea ni una búsqueda.
const SIN_DECIR_QUE: &[&str] = &[
    "eso",
    "esto",
    "aquello",
    "lo",
    "la",
    "lo otro",
    "lo de antes",
    "lo que dije",
    "eso que dije",
    "that",
    "this",
    "it",
];

/// Si `t` (llano) no dice qué («eso», «lo de antes»).
pub fn sin_decir_que(t: &str) -> bool {
    SIN_DECIR_QUE.contains(&llano(t).as_str())
}

/// Las órdenes que suelen oírse mal al principio, sin tildes.
const VERBOS_DEL_PRINCIPIO: &[&str] = &[
    "abre",
    "abreme",
    "vuelve",
    "vete",
    "llevame",
    "apunta",
    "anota",
    "busca",
    "buscame",
    "tacha",
    "regresa",
    "muestrame",
    "ensename",
];

/// **El principio de lo dicho, como se quiso decir**: la orden partida («a
/// punta comprar yeso» → «apunta…»), con el «me» que no cambia nada
/// («apúntame comprar yeso» → «apunta…») o que suena igual a una orden
/// conocida (la «h» muda, la b/v: «habre», «buelve»). Lo demás, tal cual.
pub fn corregir_el_principio(texto: &str) -> String {
    let t = texto.trim();
    let mut partes = t.splitn(3, char::is_whitespace);
    let (Some(p0), p1, p2) = (partes.next(), partes.next(), partes.next()) else {
        return texto.to_string();
    };
    if let (Some(p1), Some(p2)) = (p1, p2) {
        let junta = format!("{} {}", llano(p0), llano(p1));
        if let Some(v) = [
            ("a punta", "apunta"),
            ("a nota", "anota"),
            ("a bre", "abre"),
        ]
        .iter()
        .find(|(d, _)| *d == junta)
        .map(|(_, v)| v)
        {
            return format!("{v} {p2}");
        }
    }
    let primera = llano(p0);
    let resto = &t[p0.len()..];
    if p1.is_some()
        && let Some((_, v)) = [
            ("apuntame", "apunta"),
            ("anotame", "anota"),
            ("apuntanos", "apunta"),
        ]
        .iter()
        .find(|(d, _)| *d == primera)
    {
        return format!("{v}{resto}");
    }
    if primera.chars().count() < 4
        || VERBOS_DEL_PRINCIPIO.contains(&primera.as_str())
        || !primera.chars().all(char::is_alphabetic)
    {
        return texto.to_string();
    }
    let k = fonetico::clave_de_palabra(&fonetico::normal(&primera));
    match VERBOS_DEL_PRINCIPIO
        .iter()
        .find(|v| fonetico::suenan_igual(&k, &fonetico::clave_de_palabra(v)))
    {
        Some(v) => format!("{v}{resto}"),
        None => texto.to_string(),
    }
}

/// **La pantalla que se parece a `que`** (llano, sin artículo), por cómo
/// suena: una sola por encima de 0,75 y con 0,1 de ventaja. Solo lo corto
/// (una o dos palabras): «el chat de proveedores» es un chat.
pub fn pantalla_parecida(que: &str, app: &dyn App) -> Option<Pantalla> {
    let q = llano(que);
    let q = ["el ", "la ", "los ", "las ", "mi ", "mis ", "the ", "my "]
        .iter()
        .find_map(|a| q.strip_prefix(a))
        .unwrap_or(&q)
        .to_string();
    if q.is_empty() || q.split(' ').count() > 2 || ["chat", "conversacion"].contains(&q.as_str()) {
        return None;
    }
    let mut puntos: Vec<(Pantalla, f64)> = Pantalla::TODAS
        .into_iter()
        .filter(|p| p.funcion().is_none_or(|f| app.ve(f)))
        .map(|p| {
            let m = p
                .dichos()
                .iter()
                .map(|d| fonetico::parecido(&q, d))
                .fold(0.0, f64::max);
            (p, m)
        })
        .collect();
    puntos.sort_by(|a, b| b.1.total_cmp(&a.1));
    let (p, m) = *puntos.first()?;
    if m < 0.75 {
        return None;
    }
    if puntos.get(1).is_some_and(|x| m - x.1 < 0.1) {
        return None;
    }
    Some(p)
}

/// Las órdenes que, detrás de «y», «e», una coma, «luego» o «and», empiezan
/// otra.
const OTRA_ORDEN: &[&str] = &[
    "abre",
    "abreme",
    "abrelo",
    "abrela",
    "abres",
    "ve",
    "vete",
    "llevame",
    "apunta",
    "apuntame",
    "anota",
    "anotame",
    "tacha",
    "marca",
    "inserta",
    "pon",
    "ponme",
    "busca",
    "buscame",
    "crea",
    "creame",
    "anade",
    "agrega",
    "borra",
    "quita",
    "cambia",
    "renombra",
    "recuerdame",
    "avisame",
    "manda",
    "envia",
    "vuelve",
    "cierra",
    "escribe",
    "leeme",
    "lee",
    "traduce",
    "traduceme",
    "dime",
    "resume",
    "resumeme",
    "open",
    "add",
    "go",
    "set",
    "search",
    "find",
    "remind",
    "create",
    "write",
    "close",
];

/// **Dos órdenes en una** («busca el informe y ábrelo», «pon un temporizador
/// de 10 minutos y apunta…», «abre el excel y dime cuánto suma»): al modelo,
/// que hace las dos (al instante solo se hacía la primera).
pub fn dos_ordenes(original: &str) -> bool {
    let marcado = original.replace(',', " _coma_ ");
    let w: Vec<String> = llano(&marcado)
        .split(' ')
        .filter(|p| !p.is_empty())
        .map(String::from)
        .collect();
    const UNE: &[&str] = &["y", "e", "coma", "luego", "despues", "and", "then"];
    const SALTA: &[&str] = &[
        "y", "luego", "despues", "tambien", "ademas", "then", "lo", "la", "me", "te",
    ];
    for i in 1..w.len() {
        if !UNE.contains(&w[i].as_str()) {
            continue;
        }
        let mut j = i + 1;
        while j < w.len() && SALTA.contains(&w[j].as_str()) {
            j += 1;
        }
        if j < w.len() && OTRA_ORDEN.contains(&w[j].as_str()) {
            return true;
        }
    }
    false
}

/// Lo que queda tras el prefijo más largo de `prefijos` (que acabe en
/// palabra), cortado del original.
fn tras<'a>(original: &'a str, q: &str, prefijos: &[&str]) -> Option<&'a str> {
    let n = prefijos
        .iter()
        .filter(|p| q == **p || q.starts_with(&format!("{p} ")))
        .map(|p| p.split(' ').count())
        .max()?;
    let mut resto = original.trim_start();
    for _ in 0..n {
        let i = resto.find(char::is_whitespace).unwrap_or(resto.len());
        resto = resto[i..].trim_start();
    }
    Some(resto.trim_matches(|c: char| c.is_whitespace() || ".,;:!?¿¡\"«»'".contains(c)))
}

/// `t` sin su cola `cola` (llana), si la tiene.
fn sin_cola(t: &str, colas: &[&str]) -> (String, bool) {
    let q = llano(t);
    for c in colas {
        if q.ends_with(&format!(" {c}")) {
            let n = t.split_whitespace().count() - c.split(' ').count();
            return (
                t.split_whitespace().take(n).collect::<Vec<_>>().join(" "),
                true,
            );
        }
    }
    (t.to_string(), false)
}

/// «tacha comprar cemento», «marca como hecha comprar cemento», «ya hice
/// comprar cemento», «marca comprar cemento como hecha» (como `rapido.rs`).
fn marcar(original: &str, q: &str) -> Option<Orden> {
    let explicitos = [
        "marca como hecha la tarea",
        "marca como hecha",
        "marca como completada la tarea",
        "marca como completada",
        "marca como terminada",
        "tacha la tarea",
        "tacha",
        "he terminado la tarea",
        "he terminado",
        "ya termine",
        "ya hice",
        "he hecho",
        "completa la tarea",
    ];
    let (resto, mut explicito) = match tras(original, q, &explicitos) {
        Some(r) => (r.to_string(), true),
        None => (
            tras(original, q, &["marca la tarea", "marca"])?.to_string(),
            false,
        ),
    };
    let (resto, con_fin) = sin_cola(
        &resto,
        &[
            "como hecha",
            "como hecho",
            "como completada",
            "como terminada",
            "de hecha",
            "hecha",
        ],
    );
    explicito |= con_fin;
    if !explicito {
        return None;
    }
    // «… de la lista», «… de mis tareas»: donde, no cual.
    let (resto, _) = sin_cola(&resto, &["de la lista", "de mis tareas", "de las tareas"]);
    let tarea = resto
        .trim()
        .trim_start_matches("la tarea ")
        .trim_start_matches("que ")
        .trim()
        .to_string();
    let t = llano(&tarea);
    // «Tacha la tarea», «táchala», «tacha lo del cemento»: no dice cuál.
    if t.is_empty()
        || sin_decir_que(&t)
        || [
            "la tarea",
            "tarea",
            "una",
            "una tarea",
            "esa",
            "esta",
            "como",
        ]
        .contains(&t.as_str())
        || t.starts_with("lo de")
        || tarea.chars().count() > 120
    {
        return None;
    }
    Some(Orden {
        accion: "marcar_tarea",
        args: json!({"tarea": tarea, "hecha": true}),
    })
}

/// Lo que no es un nombre de chat: «nuevo», «otro».
const SIN_NOMBRE: &[&str] = &[
    "nuevo", "nueva", "new", "otro", "otra", "another", "uno", "one",
];

/// «crea un chat llamado Obra», «nuevo chat que se llame Casa», «create a
/// chat called Pool».
fn crear_chat(original: &str, q: &str) -> Option<Orden> {
    let resto = tras(
        original,
        q,
        &[
            "crea un chat",
            "crea un chat nuevo",
            "creame un chat",
            "creame un chat nuevo",
            "crea otro chat",
            "nuevo chat",
            "chat nuevo",
            "haz un chat",
            "hazme un chat",
            "abre un chat nuevo",
            "create a chat",
            "create a new chat",
            "make a chat",
            "make a new chat",
            "new chat",
        ],
    )?;
    let r = llano(resto);
    let mut nombre = resto;
    for p in [
        "que se llame",
        "llamado",
        "llamada",
        "con el nombre de",
        "con el nombre",
        "de nombre",
        "con nombre",
        "called",
        "named",
        "titled",
        "with the name",
    ] {
        if r == p || r.starts_with(&format!("{p} ")) {
            nombre = tras(resto, &r, &[p]).unwrap_or("");
            break;
        }
    }
    let n = llano(nombre);
    // «crea un chat nuevo» no dice cómo se llama; «crea un chat para la
    // reforma del baño» dice para qué, no su nombre: el modelo pregunta o lo
    // nombra. Compartido o en la nube: al modelo.
    if n.is_empty()
        || nombre.chars().count() > 60
        || SIN_NOMBRE.contains(&n.as_str())
        || ["para", "sobre", "de", "del", "con", "for", "about", "on"]
            .iter()
            .any(|p| n == *p || n.starts_with(&format!("{p} ")))
        || n.starts_with("compartido")
        || n.starts_with("shared")
        || n.contains("en la nube")
    {
        return None;
    }
    Some(Orden {
        accion: "crear_chat",
        args: json!({"nombre": nombre}),
    })
}

/// «renombra el chat Familia a Casa», «cambia el nombre del chat X a Y»,
/// «rename the chat X to Y».
fn renombrar_chat(original: &str, q: &str) -> Option<Orden> {
    let resto = tras(
        original,
        q,
        &[
            "renombra el chat",
            "renombra este chat",
            "renombra la conversacion",
            "renombrale el chat",
            "cambia el nombre del chat",
            "cambia el nombre de este chat",
            "cambiale el nombre al chat",
            "rename the chat",
            "rename this chat",
            "change the name of the chat",
        ],
    )?;
    let este = q.contains("este chat") || q.contains("this chat");
    let w: Vec<&str> = resto.split_whitespace().collect();
    // El corte: el último «a», «como», «por», «to» o «as».
    let i = w
        .iter()
        .rposition(|p| ["a", "como", "por", "to", "as"].contains(&llano(p).as_str()))?;
    let chat = w[..i].join(" ");
    let nombre = w[i + 1..].join(" ");
    if nombre.is_empty() || (chat.is_empty() && !este) || nombre.chars().count() > 60 {
        return None;
    }
    let mut args = json!({"nombre": nombre});
    if !chat.is_empty() {
        args["chat"] = json!(chat);
    }
    Some(Orden {
        accion: "renombrar_chat",
        args,
    })
}

/// «enséñame solo los PDF», «filtra solo pdf», «show me only the PDFs».
fn filtrar(q: &str) -> Option<Orden> {
    let w: Vec<&str> = q.split(' ').collect();
    let (verbo, resto) = match w.as_slice() {
        [
            "ensename" | "muestrame" | "ensenarme" | "deja" | "dejame",
            r @ ..,
        ] => (true, r),
        ["filtra" | "filtrar" | "filter", r @ ..] => (true, r),
        ["show", "me", r @ ..] | ["show", r @ ..] => (true, r),
        _ => (false, &[][..]),
    };
    if !verbo {
        return None;
    }
    let resto: Vec<&str> = resto
        .iter()
        .copied()
        .filter(|p| {
            ![
                "solo",
                "solamente",
                "unicamente",
                "only",
                "los",
                "las",
                "el",
                "la",
                "the",
                "mis",
                "my",
            ]
            .contains(p)
        })
        .collect();
    let ext = match resto.as_slice() {
        ["pdf" | "pdfs"] => "pdf",
        ["word" | "words"] => "docx",
        ["excel" | "excels"] => "xlsx",
        ["planos"] | ["dwg"] | ["plans"] => "dwg",
        _ => return None,
    };
    Some(Orden {
        accion: "filtrar_contenido",
        args: json!({"extension": ext}),
    })
}

/// «busca penalización en el documento», «find retención in this pdf»: en
/// el documento de delante (solo si hay un lector delante).
fn buscar_en_documento(original: &str, q: &str, app: &dyn App) -> Option<Orden> {
    let resto = tras(
        original,
        q,
        &["busca", "buscar", "buscame", "search for", "search", "find"],
    )?;
    let w: Vec<&str> = resto.split_whitespace().collect();
    let n = w.len();
    if n < 4 {
        return None;
    }
    let (en, art, que) = (llano(w[n - 3]), llano(w[n - 2]), llano(w[n - 1]));
    if !["en", "in"].contains(&en.as_str())
        || !["el", "este", "esta", "la", "the", "this"].contains(&art.as_str())
        || ![
            "pdf",
            "documento",
            "document",
            "archivo",
            "libro",
            "word",
            "nota",
            "note",
            "pagina",
            "page",
            "texto",
        ]
        .contains(&que.as_str())
    {
        return None;
    }
    if app
        .ventanas()
        .first()
        .is_none_or(|v| v.clase != Clase::Lector)
    {
        return None;
    }
    let consulta = w[..n - 3].join(" ");
    let consulta = consulta
        .trim_matches(|c: char| "\"«»“”".contains(c))
        .trim_start_matches("la palabra ")
        .trim_start_matches("the word ")
        .trim();
    if consulta.is_empty() || sin_decir_que(consulta) {
        return None;
    }
    Some(Orden {
        accion: "buscar_en_documento",
        args: json!({"consulta": consulta}),
    })
}

/// «apunta en una nota pedir muestras»: una nota nueva, no una tarea.
fn nota(original: &str, q: &str) -> Option<Orden> {
    let resto = tras(
        original,
        q,
        &[
            "apunta en una nota",
            "apunta en una nota nueva",
            "anota en una nota",
            "anota en una nota nueva",
            "escribe en una nota",
            "escribe una nota",
        ],
    )?;
    let t = resto
        .trim_start_matches(|c: char| c == ':' || c == ',' || c.is_whitespace())
        .trim_start_matches("que ");
    Some(Orden {
        accion: "nota_nueva",
        args: if t.is_empty() {
            json!({})
        } else {
            json!({"texto": t})
        },
    })
}

/// **La orden de `q`** (llano; `original`: tal cual, sin cortesía) si es de
/// aquí.
pub fn interpretar(original: &str, q: &str, app: &dyn App) -> Option<Orden> {
    nota(original, q)
        .or_else(|| marcar(original, q))
        .or_else(|| crear_chat(original, q))
        .or_else(|| renombrar_chat(original, q))
        .or_else(|| filtrar(q))
        .or_else(|| buscar_en_documento(original, q, app))
}

/// Si una orden ya entendida se come lo que no es suyo: «apunta eso» (no
/// dice qué), «busca eso».
pub fn ajena(o: &Orden) -> bool {
    let arg = |k: &str| o.args.get(k).and_then(Value::as_str).unwrap_or_default();
    match o.accion {
        "anadir_tarea" => sin_decir_que(arg("texto")),
        "buscar" => sin_decir_que(arg("consulta")),
        _ => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_mal_oido_del_principio() {
        assert_eq!(corregir_el_principio("habre las tareas"), "abre las tareas");
        assert_eq!(corregir_el_principio("buelve"), "vuelve");
        assert_eq!(
            corregir_el_principio("a punta comprar yeso"),
            "apunta comprar yeso"
        );
        assert_eq!(
            corregir_el_principio("Apúntame comprar yeso"),
            "apunta comprar yeso"
        );
        assert_eq!(corregir_el_principio("abre Obra"), "abre Obra");
        assert_eq!(corregir_el_principio("busca X"), "busca X");
    }

    #[test]
    fn dos_ordenes_en_una() {
        for t in [
            "busca el informe geotécnico y ábrelo",
            "búscame el informe geotécnico y lo abres",
            "pon un temporizador de 10 minutos y apunta revisar el horno",
            "abre el excel de la cocina y dime cuánto suma",
            "abre las tareas, tacha comprar cemento",
        ] {
            assert!(dos_ordenes(t), "{t}");
        }
        for t in [
            "apunta comprar pan y leche",
            "abre el chat de Pedro y Ana",
            "busca el contrato de obra",
        ] {
            assert!(!dos_ordenes(t), "{t}");
        }
    }

    #[test]
    fn tachar_crear_y_renombrar() {
        let q = |t: &str| (t.to_string(), llano(t));
        let (o, l) = q("tacha comprar cemento de la lista");
        assert_eq!(
            marcar(&o, &l).unwrap().args,
            json!({"tarea": "comprar cemento", "hecha": true})
        );
        for t in [
            "tacha la tarea",
            "marca la tarea como hecha",
            "tacha lo del cemento",
        ] {
            let (o, l) = q(t);
            assert_eq!(marcar(&o, &l), None, "{t}");
        }
        let (o, l) = q("crea un chat que se llame Piscina Comunitaria");
        assert_eq!(
            crear_chat(&o, &l).unwrap().args,
            json!({"nombre": "Piscina Comunitaria"})
        );
        for t in [
            "crea un chat",
            "crea un chat nuevo",
            "crea un chat para la reforma del baño",
        ] {
            let (o, l) = q(t);
            assert_eq!(crear_chat(&o, &l), None, "{t}");
        }
        let (o, l) = q("cambia el nombre del chat Familia a Casa");
        assert_eq!(
            renombrar_chat(&o, &l).unwrap().args,
            json!({"chat": "Familia", "nombre": "Casa"})
        );
        assert_eq!(
            filtrar(&llano("show me only the PDFs")).unwrap().args,
            json!({"extension": "pdf"})
        );
    }
}
