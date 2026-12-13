//! **Lo que se hace al instante, sin preguntar al modelo** (Android
//! `IntencionesRapidas`, 14-nov-2026, el dueño: «que las acciones sean
//! rápidas»): las ordenes mas comunes, en español y en ingles, pasan a su
//! accion en microsegundos.
//!
//! - «abre el PDF Presupuesto», «abre el chat Obra Lima», «abre las tareas»,
//!   «ve a Ajustes de voz», «open my gallery»;
//! - «busca planos de la casa», «el segundo», «ábrelo», «cierra»;
//! - «crea una tarea mañana a las 9 llamar a Juan», «recuérdame…», «nota
//!   nueva…», «¿qué tengo pendiente?», «pon un temporizador de 10 minutos»,
//!   «ve a la página 12», «captura la pantalla».
//!
//! **Si duda no hace nada** (contesta el modelo): dos ordenes en una, algo
//! largo, un «abre X» que no es ni pantalla ni chat ni archivo conocido. Y
//! **nunca lo que borra**: eso pasa siempre por el modelo y su pregunta.

use pindesk_frase::fechas;
use serde_json::{Value, json};

use crate::app::App;
use crate::ejecutar::{Agente, elegir_chat, pantalla_dicha, seccion_dicha};
use crate::nombres::{self, Candidato, Eleccion};
use crate::registro as r;
use crate::texto::llano;

/// Una orden entendida.
#[derive(Debug, Clone, PartialEq)]
pub struct Orden {
    pub accion: &'static str,
    pub args: Value,
}

fn orden(accion: &'static str, args: Value) -> Option<Orden> {
    Some(Orden { accion, args })
}

/// Lo mas largo que se toma por orden comun.
const LARGO_MAXIMO: usize = 160;

/// La cortesia de delante («oye», «por favor», «can you»).
const DELANTE: &[&str] = &[
    "oye",
    "hey",
    "agente",
    "por favor",
    "porfa",
    "please",
    "can you",
    "could you",
    "puedes",
    "podrias",
];
/// Y la de detras.
const DETRAS: &[&str] = &["por favor", "porfa", "please", "gracias", "thanks"];

/// `q` (llano) sin la cortesia de delante y de detras, y cuantas palabras se
/// quitaron delante.
fn sin_cortesia(q: &str) -> (String, usize) {
    let mut q = q.trim().to_string();
    let mut delante = 0;
    while let Some(p) = DELANTE.iter().find(|p| q.starts_with(&format!("{p} "))) {
        delante += p.split(' ').count();
        q = q[p.len()..].trim_start().to_string();
    }
    while let Some(s) = DETRAS.iter().find(|s| q.ends_with(&format!(" {s}"))) {
        q = q[..q.len() - s.len()].trim_end().to_string();
    }
    (q, delante)
}

/// `t` sin sus `n` primeras palabras.
fn saltar(t: &str, n: usize) -> &str {
    let mut t = t.trim_start();
    for _ in 0..n {
        let i = t.find(char::is_whitespace).unwrap_or(t.len());
        t = t[i..].trim_start();
    }
    t
}

/// El original sin signos ni cortesia al final.
fn sin_cola(t: &str) -> &str {
    let mut t = t.trim_end_matches(|c: char| ".!?¡¿,;".contains(c) || c.is_whitespace());
    while let Some(s) = DETRAS.iter().find(|s| llano(t).ends_with(&format!(" {s}"))) {
        for _ in 0..s.split(' ').count() {
            let i = t.trim_end().rfind(char::is_whitespace).unwrap_or(0);
            t = &t[..i];
        }
        t = t.trim_end_matches(|c: char| ".!?¡¿,;".contains(c) || c.is_whitespace());
    }
    t
}

/// Lo que queda tras el prefijo mas largo de `prefijos` (que acabe en
/// palabra), del texto ORIGINAL (con sus mayusculas y tildes).
fn tras<'a>(original: &'a str, q: &str, prefijos: &[&str]) -> Option<&'a str> {
    let mut mejor: Option<usize> = None;
    for p in prefijos {
        if q == *p || q.starts_with(&format!("{p} ")) {
            mejor = Some(mejor.map_or(p.len(), |m| m.max(p.len())));
        }
    }
    let n = mejor?;
    // Cuantas palabras tiene el prefijo; se cortan otras tantas del original.
    let palabras = q[..n].split(' ').count();
    let mut resto = original.trim_start();
    for _ in 0..palabras {
        let i = resto.find(char::is_whitespace).unwrap_or(resto.len());
        resto = resto[i..].trim_start();
    }
    Some(resto.trim_matches(|c: char| c.is_whitespace() || ".,;:!?¿¡\"«»'".contains(c)))
}

/// Si hay dos ordenes en una («abre X y luego busca Y»).
fn dos_ordenes(q: &str) -> bool {
    [
        " y luego ",
        " y despues ",
        " luego ",
        " despues ",
        " and then ",
        " then ",
        " y tambien ",
        " ademas ",
    ]
    .iter()
    .any(|c| q.contains(c))
}

/// **La orden de `texto`**, si es de las que se hacen al instante.
pub fn interpretar(texto: &str, app: &dyn App, agente: &Agente) -> Option<Orden> {
    // Lo mal oido del principio (Android 22-nov-2026: «habre las tareas»,
    // «a punta…»).
    let texto = crate::intenciones_de_mas::corregir_el_principio(texto);
    // «… y llámame», «… y avísame antes» (Android `86b6da0d`): el nivel de
    // aviso de una tarea, aparte; sin el, la tarea se entiende como siempre.
    // Detras de otra cosa que no es una tarea, al modelo.
    let (texto, nivel) = pindesk_frase::avisos::separar_nivel(&texto);
    let mut o = entender(&texto, app, agente)?;
    if let Some(n) = nivel {
        if o.accion != "anadir_tarea" {
            return None;
        }
        o.args["nivel"] = json!(n.nombre());
    }
    // «Apunta eso», «busca eso»: no dice que; el modelo pregunta.
    (!crate::intenciones_de_mas::ajena(&o)).then_some(o)
}

fn entender(texto: &str, app: &dyn App, agente: &Agente) -> Option<Orden> {
    let original = texto.trim();
    if original.is_empty() || original.chars().count() > LARGO_MAXIMO {
        return None;
    }
    let pregunta = original.ends_with('?') || original.starts_with('¿');
    let (q, delante) = sin_cortesia(&llano(original));
    // El original sin la cortesia, para cortar los nombres tal cual.
    let original = sin_cola(saltar(original, delante));
    if q.is_empty()
        || dos_ordenes(&format!(" {q} "))
        || crate::intenciones_de_mas::dos_ordenes(original)
    {
        return None;
    }

    // --- «El segundo», «ábrelo», «ese» (de lo que se acaba de encontrar).
    if !agente.hallados.is_empty() && nombres::ordinal(&q, agente.hallados.len()).is_some() {
        return orden(r::ABRIR_ENCONTRADO, json!({"cual": q}));
    }

    // --- «Abre ChatGPT» (Android `ee125307`): su web en el navegador; no si
    // hay un chat que se llama asi (ese es de la app).
    if let Some(a) = pindesk_frase::asistentes_web::abrir_dicho(original)
        && !app
            .chats()
            .iter()
            .any(|c| llano(&c.nombre) == llano(a.nombre))
    {
        return orden(r::ABRIR_WEB, json!({"sitio": a.nombre}));
    }

    // --- Tachar, una nota, crear o renombrar un chat, filtrar y buscar en
    // el documento de delante (Android `IntencionesRapidas`, 22-nov-2026).
    if let Some(o) = crate::intenciones_de_mas::interpretar(original, &q, app) {
        return Some(o);
    }

    // --- «¿Ya lo hiciste?», «¿qué hiciste?» (Android `IntencionesDeMas`,
    // `BitacoraDelAgente`): la verdad de lo hecho, sin modelo.
    if let Some(que) = crate::bitacora::pregunta_de(&q) {
        let idioma = crate::respuesta_corta::idioma_de(original, "es");
        return orden(
            r::LO_HECHO,
            json!({"que": if que == crate::bitacora::Que::Todo { "todo" } else { "ultimo" }, "idioma": idioma}),
        );
    }

    // --- Consultar las tareas (lo unico que vale con «?» delante).
    if [
        "que tengo pendiente",
        "que tengo que hacer",
        "que tareas tengo",
        "mis tareas pendientes",
        "tareas pendientes",
        "que me queda por hacer",
        "que me falta por hacer",
        "que me falta",
        "que me queda pendiente",
        "que tareas tengo pendientes",
        "what do i need to do",
        "what are my tasks",
        "what do i have to do",
        "what s pending",
        "whats pending",
        "what is pending",
        "my pending tasks",
    ]
    .contains(&q.as_str())
    {
        return orden("consultar_tareas", json!({}));
    }
    if pregunta {
        return None;
    }

    // --- Cerrar.
    if let Some(resto) = tras(
        original,
        &q,
        &["cierra", "cierrame", "cerrar", "close", "quita"],
    ) {
        let rq = llano(resto);
        // «Quita la tarea…» es borrar: al modelo.
        if q.starts_with("quita") && !rq.contains("ventana") && !rq.is_empty() {
            return None;
        }
        // «Cierra los pines» pregunta: al modelo.
        if rq.contains("pines") || rq.contains("pins") {
            return None;
        }
        let cual = rq
            .trim_start_matches("la ventana de ")
            .trim_start_matches("la ventana del ")
            .trim_start_matches("el ")
            .trim_start_matches("la ")
            .trim_start_matches("los ")
            .trim_start_matches("the ")
            .to_string();
        return orden(
            r::CERRAR,
            if cual.is_empty() {
                json!({})
            } else {
                json!({"cual": cual})
            },
        );
    }

    // --- Buscar.
    if let Some(resto) = tras(
        original,
        &q,
        &[
            "busca",
            "buscar",
            "buscame",
            "encuentra",
            "encuentrame",
            "search",
            "search for",
            "find",
            "look for",
        ],
    ) {
        let mut consulta = resto.to_string();
        // «… en los chats / en mis documentos»: donde se busca, no lo buscado.
        for cola in [
            " en los chats",
            " en mis chats",
            " en los mensajes",
            " en mis documentos",
            " en mis archivos",
            " en los archivos",
            " in my chats",
            " in the chats",
            " in my files",
            " in my documents",
        ] {
            if llano(&consulta).ends_with(cola.trim_start()) {
                let n = cola.split_whitespace().count();
                for _ in 0..n {
                    let i = consulta.trim_end().rfind(char::is_whitespace).unwrap_or(0);
                    consulta.truncate(i);
                }
            }
        }
        let c = llano(&consulta);
        // «Busca en internet…», «busca en el PDF…», «busca vuelos a…»: otra cosa.
        if c.is_empty()
            || c.starts_with("en ")
            || c.contains(" en el ")
            || c.contains(" en este ")
            || c.contains(" en la web")
            || c.contains(" en internet")
            || c.contains("google")
            || c.contains(" en esta ")
            || c.contains(" in the ")
            || c.contains(" in this ")
            || c.contains(" on the ")
        {
            return None;
        }
        return orden(r::BUSCAR, json!({"consulta": consulta.trim()}));
    }

    // --- Ajustes en una seccion: «ve a Ajustes de voz», «open voice settings».
    if let Some(o) = ajuste(&q, app) {
        return Some(o);
    }

    // --- Ir a una pagina del documento de delante.
    for p in [
        "ve a la pagina ",
        "ir a la pagina ",
        "llevame a la pagina ",
        "pasa a la pagina ",
        "go to page ",
        "pagina ",
    ] {
        if let Some(n) = q.strip_prefix(p).and_then(|n| n.trim().parse::<u32>().ok()) {
            return orden(r::IR_A_PAGINA, json!({"pagina": n}));
        }
    }

    // --- Abrir.
    if let Some(resto) = tras(
        original,
        &q,
        &[
            "abre",
            "abreme",
            "abrir",
            "ve a",
            "ve al",
            "vete a",
            "ir a",
            "ir al",
            "llevame a",
            "llevame al",
            "muestrame",
            "ensename",
            "open",
            "go to",
            "show me",
            "take me to",
        ],
    ) {
        return abrir(resto, app);
    }

    // --- Tareas y recordatorios.
    if let Some(o) = tarea(original, &q, app) {
        return Some(o);
    }

    // --- Una nota nueva.
    if let Some(resto) = tras(
        original,
        &q,
        &[
            "nota nueva",
            "crea una nota",
            "nueva nota",
            "haz una nota",
            "new note",
            "create a note",
            "take a note",
        ],
    ) {
        let t = resto.trim_start_matches(|c: char| c == ':' || c == ',' || c.is_whitespace());
        let t = t
            .strip_prefix("que diga ")
            .or_else(|| t.strip_prefix("con "))
            .or_else(|| t.strip_prefix("saying "))
            .unwrap_or(t);
        return orden(
            "nota_nueva",
            if t.is_empty() {
                json!({})
            } else {
                json!({"texto": t})
            },
        );
    }

    // --- Temporizador: «pon un temporizador de 10 minutos», «set a timer for 5 minutes».
    if let Some(o) = temporizador(&q) {
        return Some(o);
    }

    // --- Capturar.
    if [
        "captura",
        "captura la pantalla",
        "haz una captura",
        "haz una captura de pantalla",
        "pantallazo",
        "haz un pantallazo",
        "take a screenshot",
        "screenshot",
    ]
    .contains(&q.as_str())
    {
        return orden("capturar_pantalla", json!({}));
    }
    None
}

/// Las palabras de tipo que dicen «es un archivo».
const DE_ARCHIVO: &[&str] = &[
    "pdf",
    "documento",
    "archivo",
    "fichero",
    "excel",
    "word",
    "plano",
    "foto",
    "imagen",
    "presentacion",
    "powerpoint",
    "file",
    "document",
    "audio",
    "video",
];

/// «abre X»: una pantalla, un chat o un archivo; si no esta claro, al modelo.
fn abrir(resto: &str, app: &dyn App) -> Option<Orden> {
    let q = llano(resto);
    if q.is_empty() {
        return None;
    }
    // «abre un lienzo nuevo», «abre una nota nueva»: crear, no abrir.
    if q.contains("nuevo") || q.contains("nueva") || q.contains(" new ") || q.starts_with("new ") {
        return None;
    }
    // «llévame al final del documento»: un sitio del documento, no uno.
    if [
        "final",
        "al final",
        "el final",
        "principio",
        "al principio",
        "el principio",
    ]
    .iter()
    .any(|p| q == *p || q.starts_with(&format!("{p} ")))
    {
        return None;
    }
    // Una pantalla («las tareas», «my gallery», «la configuración»).
    let sin_art = q
        .trim_start_matches("mis ")
        .trim_start_matches("mi ")
        .trim_start_matches("my ");
    if let Some(p) = pantalla_dicha(&q)
        .or_else(|| pantalla_dicha(sin_art))
        .or_else(|| crate::intenciones_de_mas::pantalla_parecida(&q, app))
    {
        return orden(r::ABRIR_PANTALLA, json!({"pantalla": p.nombre()}));
    }
    // Una seccion de Ajustes dicha por su nombre entero («abre mi cuenta»).
    let sin_articulo = ["el ", "la ", "los ", "las "]
        .iter()
        .find_map(|a| sin_art.strip_prefix(a))
        .unwrap_or(sin_art);
    if let Some(s) = app
        .secciones()
        .into_iter()
        .find(|s| s.id == sin_articulo || llano(&s.titulo) == sin_articulo)
    {
        // La de una funcion oculta en esta edicion: que lo diga el modelo.
        if crate::ejecutar::funcion_de_seccion(&s.id).is_some_and(|f| !app.ve(f)) {
            return None;
        }
        return orden(r::ABRIR_AJUSTE, json!({"seccion": s.id}));
    }
    let palabras: Vec<&str> = q.split(' ').collect();
    // «el chat Obra Lima», «the chat X».
    let tras_chat = [
        "el chat ",
        "chat ",
        "the chat ",
        "el proyecto ",
        "proyecto ",
        "la conversacion ",
    ]
    .iter()
    .find_map(|p| {
        q.starts_with(p)
            .then(|| p.split(' ').filter(|w| !w.is_empty()).count())
    });
    if let Some(n) = tras_chat {
        let nombre: String = resto
            .split_whitespace()
            .skip(n)
            .collect::<Vec<_>>()
            .join(" ");
        let nombre = nombre
            .trim_start_matches("de ")
            .trim_start_matches("llamado ")
            .trim();
        if nombre.is_empty() {
            return orden(r::ABRIR_PANTALLA, json!({"pantalla": "chats"}));
        }
        return orden(r::ABRIR_CHAT, json!({"nombre": nombre}));
    }
    // «el PDF Presupuesto», «el documento de la tesis»: un archivo seguro.
    let tipo_dicho = palabras.iter().take(3).any(|w| DE_ARCHIVO.contains(w));
    // El nombre sin el articulo de delante («el PDF X» → «PDF X»).
    let mut nombre = resto.trim();
    for a in [
        "el ", "la ", "los ", "las ", "mi ", "mis ", "the ", "my ", "El ", "La ", "Los ", "Las ",
        "Mi ", "Mis ", "The ", "My ",
    ] {
        if let Some(r) = nombre.strip_prefix(a) {
            nombre = r.trim_start();
            break;
        }
    }
    if tipo_dicho {
        return orden(r::ABRIR_DOCUMENTO, json!({"nombre": nombre}));
    }
    // Si no, lo que encaje sin dudas: un chat o un archivo.
    let chats = app.chats();
    let chat = elegir_chat(nombre, &chats);
    let archivos = app.archivos();
    let c: Vec<Candidato> = archivos
        .iter()
        .map(|a| Candidato {
            nombre: &a.nombre,
            contexto: &a.chat,
            tipo: a.tipo(),
            cuando: a.cuando,
        })
        .collect();
    let archivo = nombres::elegir(nombre, &c);
    // El nombre entero de un chat gana a un archivo que se le parezca.
    let chat_exacto = match chat {
        Eleccion::Uno(i) => {
            nombres::puntuar(
                nombre,
                &Candidato {
                    nombre: &chats[i].nombre,
                    contexto: "",
                    tipo: "",
                    cuando: 0,
                },
            ) >= 2.0
        }
        _ => false,
    };
    match (chat, archivo) {
        (Eleccion::Uno(i), _) if chat_exacto => {
            orden(r::ABRIR_CHAT, json!({"nombre": chats[i].nombre}))
        }
        (Eleccion::Uno(i), Eleccion::Ninguno) => {
            orden(r::ABRIR_CHAT, json!({"nombre": chats[i].nombre}))
        }
        // Varios archivos sin decir el tipo: el modelo elige o pregunta
        // (Android: «si duda, no hace nada»).
        (Eleccion::Ninguno, Eleccion::Uno(_)) => {
            orden(r::ABRIR_DOCUMENTO, json!({"nombre": nombre}))
        }
        // Un chat y un archivo con el mismo nombre, o nada: el modelo.
        _ => None,
    }
}

/// «ve a Ajustes de voz», «abre los ajustes de la cuenta», «open voice
/// settings», «configuración de voz».
fn ajuste(q: &str, app: &dyn App) -> Option<Orden> {
    let verbos = [
        "abre ",
        "abreme ",
        "ve a ",
        "ir a ",
        "llevame a ",
        "muestrame ",
        "open ",
        "go to ",
        "show me ",
        "",
    ];
    let mut resto = None;
    for v in verbos {
        let Some(r) = q.strip_prefix(v) else { continue };
        let r = r
            .trim_start_matches("los ")
            .trim_start_matches("las ")
            .trim_start_matches("la ")
            .trim_start_matches("el ")
            .trim_start_matches("the ")
            .trim_start_matches("my ")
            .trim_start_matches("mis ");
        for a in [
            "ajustes de ",
            "ajustes del ",
            "configuracion de ",
            "configuracion del ",
            "preferencias de ",
            "opciones de ",
        ] {
            if let Some(s) = r.strip_prefix(a) {
                resto = Some(s.to_string());
            }
        }
        if resto.is_none() && !v.is_empty() {
            for s in [" settings", " preferences"] {
                if let Some(x) = r.strip_suffix(s) {
                    resto = Some(x.to_string());
                }
            }
            if let Some(x) = r.strip_prefix("settings ") {
                resto = Some(x.trim_start_matches("for ").to_string());
            }
        }
        if resto.is_some() {
            break;
        }
    }
    let s = resto?;
    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    // Que sea una seccion de verdad; si no, que lo vea el modelo.
    seccion_dicha(s, &app.secciones())?;
    orden(r::ABRIR_AJUSTE, json!({"seccion": s}))
}

/// «crea una tarea mañana a las 9 llamar a Juan», «apunta comprar pan para
/// el viernes», «recuérdame llamar a Ana mañana a las 10», «remind me to call
/// John tomorrow».
fn tarea(original: &str, q: &str, app: &dyn App) -> Option<Orden> {
    let resto = tras(
        original,
        q,
        &[
            "crea una tarea",
            "crear una tarea",
            "crea tarea",
            "nueva tarea",
            "tarea nueva",
            "anade una tarea",
            "anade la tarea",
            "agrega una tarea",
            "agrega la tarea",
            "pon una tarea",
            "apunta",
            "apuntame",
            "anota",
            "anotame",
            "recuerdame",
            "recordarme",
            "avisame",
            "create a task",
            "add a task",
            "new task",
            "remind me to",
            "remind me",
        ],
    )?;
    let mut t = resto
        .trim_start_matches(|c: char| c == ':' || c == ',' || c.is_whitespace())
        .to_string();
    for p in ["que ", "de ", "para ", "to "] {
        if llano(&t).starts_with(p.trim_end())
            && t.len() > p.len()
            && llano(&t[..p.len()]) == p.trim_end()
        {
            t = t[p.len()..].trim_start().to_string();
            break;
        }
    }
    if llano(&t).is_empty() || t.chars().count() > 120 {
        return None;
    }
    // «… en la lista Compras»: al modelo (resuelve la lista).
    let lt = llano(&t);
    if lt.contains(" en la lista") || lt.contains(" a la lista") || lt.contains(" in the list") {
        return None;
    }
    let ahora = app.ahora();
    // La fecha al final («… mañana a las 10»)…
    if let Ok((cabeza, Some(_))) = fechas::separar(&t, ahora) {
        let fecha = t[cabeza.len()..].trim().to_string();
        let cabeza = cabeza.trim().to_string();
        if !cabeza.is_empty() {
            return orden(
                "anadir_tarea",
                json!({"texto": capitalizar(&cabeza), "fecha": fecha}),
            );
        }
    }
    // …o al principio («mañana a las 9 llamar a Juan»): la mas larga que sea fecha entera.
    let palabras: Vec<&str> = t.split_whitespace().collect();
    for i in (1..palabras.len()).rev() {
        let cabeza = palabras[..i].join(" ");
        let cabeza_sin = cabeza
            .strip_prefix("para ")
            .or_else(|| cabeza.strip_prefix("el "))
            .unwrap_or(&cabeza);
        if fechas::interpretar(cabeza_sin, ahora).is_ok()
            || fechas::interpretar(&cabeza, ahora).is_ok()
        {
            let cola = palabras[i..].join(" ");
            let cola = cola
                .strip_prefix("que ")
                .or_else(|| cola.strip_prefix("para "))
                .unwrap_or(&cola);
            return orden(
                "anadir_tarea",
                json!({"texto": capitalizar(cola), "fecha": cabeza}),
            );
        }
    }
    // Una fecha dicha que no se entiende: que la vea el modelo.
    if lt.contains(" manana")
        || lt.contains(" a las ")
        || lt.contains(" tomorrow")
        || lt.contains(" at ")
    {
        return None;
    }
    orden("anadir_tarea", json!({"texto": capitalizar(&t)}))
}

fn capitalizar(t: &str) -> String {
    let mut c = t.trim().chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// «pon un temporizador de 10 minutos», «temporizador de una hora», «set a
/// timer for 5 minutes».
fn temporizador(q: &str) -> Option<Orden> {
    let es = ["temporizador", "cuenta atras", "timer", "countdown"];
    if !es.iter().any(|e| q.contains(e)) {
        return None;
    }
    let palabras: Vec<&str> = q.split(' ').collect();
    let numero = |w: &str| -> Option<u32> {
        w.parse().ok().or(match w {
            "un" | "una" | "uno" | "a" | "an" | "one" => Some(1),
            "dos" | "two" => Some(2),
            "tres" | "three" => Some(3),
            "cinco" | "five" => Some(5),
            "diez" | "ten" => Some(10),
            "quince" | "fifteen" => Some(15),
            "veinte" | "twenty" => Some(20),
            "treinta" | "thirty" => Some(30),
            _ => None,
        })
    };
    for (i, w) in palabras.iter().enumerate() {
        let Some(&unidad) = palabras.get(i + 1) else {
            continue;
        };
        let Some(n) = numero(w) else { continue };
        let minutos = match unidad {
            "minuto" | "minutos" | "min" | "minute" | "minutes" | "mins" => n,
            // «una hora y media», «dos horas y media», «an hour and a half».
            "hora" | "horas" | "hour" | "hours" => {
                let y_media = palabras.get(i + 2..i + 4) == Some(&["y", "media"][..])
                    || palabras.get(i + 2..i + 5) == Some(&["and", "a", "half"][..]);
                n * 60 + if y_media { 30 } else { 0 }
            }
            _ => continue,
        };
        return orden(r::TEMPORIZADOR, json!({"minutos": minutos}));
    }
    // «de hora y media», «media hora», «un cuarto de hora».
    let t = format!(" {q} ");
    for (dicho, minutos) in [
        (" de hora y media ", 90),
        (" media hora ", 30),
        (" cuarto de hora ", 15),
        (" half an hour ", 30),
    ] {
        if t.contains(dicho) {
            return orden(r::TEMPORIZADOR, json!({"minutos": minutos}));
        }
    }
    None
}
