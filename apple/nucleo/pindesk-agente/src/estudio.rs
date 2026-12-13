//! **El modo Estudio del agente** (Android 0.280-0.282, `agente/estudio/`,
//! `7a3dddd5`, `8bf2ffc1`; el dueño: «que el asistente sea un compañero de
//! estudio: le pregunto por lo que estoy viendo y me contesta rápido, corto y
//! claro, como un compañero que ya pasó el curso y está a mi lado»).
//!
//! - **Cuándo va** ([`Estudio::activo_en`]): de serie con un visor delante
//!   (el lector de PDF, Word, hojas, la web; la nota y el lienzo), y el
//!   usuario lo enciende o lo apaga diciéndolo («modo estudio», «quita el
//!   modo estudio»: [`alternar_dicho`]); en el móvil es un interruptor de la
//!   hoja del agente.
//! - **Cómo habla** ([`instrucciones`]): la persona «Estudio», corta de
//!   serie y larga solo con «explícame más» ([`pide_mas`]); con «hazme 5
//!   preguntas de repaso», las preguntas ([`pide_repaso`]).
//! - **Lo que recuerda** ([`Estudio::tema_de`]): el tema o el curso que dijo
//!   el usuario, **por documento**, mientras dure la sesión
//!   ([`tema_dicho`]; tras preguntarlo el agente, la respuesta corta es el
//!   tema).
//! - **Ir a lo de estudio** ([`navegacion`]): «búscame el ejercicio 3 del
//!   tema 4», «llévame a donde habla de momentos flectores».
//! - **Guardar, mandar y apuntar** ([`intenciones`]): «guárdalo», «mándale
//!   esto a Física», «apunta esto en mis notas de Cálculo», al instante.
//!
//! Todo puro: se prueba en Linux sin ventanas.

pub mod intenciones;
pub mod navegacion;

use crate::app::{Clase, Ventana};

/// Lo que puede escribir el modelo en una respuesta de estudio: corta…
pub const MAX_TOKENS_CORTO: u32 = 450;
/// …y con «explícame más».
pub const MAX_TOKENS_MAS: u32 = 1200;
/// Una respuesta de hasta tantas palabras, tras preguntar el tema, es el tema.
const PALABRAS_DE_UNA_RESPUESTA: usize = 6;
const MAX_TEMA: usize = 80;
const MAX_DOCUMENTOS: usize = 40;

/// **Minúsculas y sin tildes, con los signos** (para buscar en el texto de
/// una página sin perder los «4.3» ni los finales de renglón).
pub fn plano(t: &str) -> String {
    crate::texto::sin_marcas(t)
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// `t` con espacios a los lados, para buscar frases enteras en lo llano.
fn rodeado(t: &str) -> String {
    format!(" {} ", crate::texto::llano(t))
}

/// Si lo llano `q` (con [`rodeado`]) dice alguna de `frases` entera.
fn dice(q: &str, frases: &[&str]) -> bool {
    frases.iter().any(|f| q.contains(&format!(" {f} ")))
}

/// Si alguna palabra de lo llano empieza por alguna de `raices`.
fn alguna_empieza(q: &str, raices: &[&str]) -> bool {
    q.split_whitespace()
        .any(|p| raices.iter().any(|r| p.starts_with(r)))
}

/// **El modo Estudio de la sesión**: lo elegido y los temas por documento.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Estudio {
    /// Lo que eligió el usuario: `Some` manda; `None`, lo de serie.
    pub elegido: Option<bool>,
    /// El documento en el que el agente acaba de preguntar el tema.
    pub esperando_tema_en: Option<String>,
    temas: Vec<(String, String)>,
}

/// **La clave de un documento**: su ruta o, si no se sabe, el título de su
/// ventana.
pub fn clave_de(v: &Ventana) -> String {
    v.documento.clone().unwrap_or_else(|| v.titulo.clone())
}

/// Si con una ventana de esta clase delante va de serie: los visores, la
/// nota y el lienzo.
pub fn de_serie(clase: Option<Clase>) -> bool {
    matches!(clase, Some(Clase::Lector | Clase::Nota | Clase::Lienzo))
}

impl Estudio {
    /// **Si va** con esta ventana delante (`None`: ninguna de PinDesk).
    pub fn activo_en(&self, clase: Option<Clase>) -> bool {
        self.elegido.unwrap_or_else(|| de_serie(clase))
    }

    /// El interruptor: de lo que hay ahora a lo contrario. Devuelve cómo queda.
    pub fn alternar(&mut self, clase: Option<Clase>) -> bool {
        let nuevo = !self.activo_en(clase);
        self.elegido = Some(nuevo);
        nuevo
    }

    pub fn tema_de(&self, clave: &str) -> Option<&str> {
        self.temas
            .iter()
            .find(|(k, _)| k == clave)
            .map(|(_, t)| t.as_str())
    }

    /// Apunta el tema de un documento (los de una sesión larga: los últimos).
    pub fn apuntar_tema(&mut self, clave: &str, tema: &str) {
        let tema: String = tema
            .trim()
            .trim_end_matches(['.', '!', '?'])
            .chars()
            .take(MAX_TEMA)
            .collect();
        if tema.is_empty() {
            return;
        }
        self.temas.retain(|(k, _)| k != clave);
        self.temas.push((clave.to_string(), tema));
        while self.temas.len() > MAX_DOCUMENTOS {
            self.temas.remove(0);
        }
    }

    /// **La nota del tema** para el modelo, o `None` si aún no lo dijo.
    pub fn nota_del_tema(&self, clave: Option<&str>) -> Option<String> {
        let t = self.tema_de(clave?)?;
        Some(format!(
            "Tema o curso de este documento (te lo dijo el usuario): {t}."
        ))
    }

    /// **Lo de cada pedido**: si dice el tema (o contesta a la pregunta del
    /// tema), se apunta para `clave`.
    pub fn oir(&mut self, clave: Option<&str>, pedido: &str) {
        let Some(clave) = clave else { return };
        let esperando = self.esperando_tema_en.as_deref() == Some(clave);
        if let Some(t) = tema_dicho(pedido, esperando) {
            self.apuntar_tema(clave, &t);
        }
        self.esperando_tema_en = None;
    }

    /// **Lo de cada respuesta**: si pregunta el tema, la próxima respuesta
    /// corta lo será.
    pub fn contesto(&mut self, clave: Option<&str>, respuesta: &str) {
        if let Some(c) = clave
            && pregunta_el_tema(respuesta)
        {
            self.esperando_tema_en = Some(c.to_string());
        }
    }
}

// ------------------------------------------------------------------ el tema

/// Lo que no es un tema aunque lo parezca («es de la página 3», «es de aquí»).
fn no_es_tema(t: &str) -> bool {
    let q = crate::texto::llano(t);
    let primera = q.split_whitespace().next().unwrap_or("");
    primera.chars().all(|c| c.is_ascii_digit())
        || [
            "aqui", "ahi", "eso", "esto", "arriba", "abajo", "antes", "ahora", "hoy", "ayer",
            "manana", "nuevo", "verdad",
        ]
        .contains(&primera)
        || q.starts_with("la pagina")
        || q.starts_with("lo de")
}

/// Las letras de `t` en minúsculas, una por una (el mismo número de letras,
/// para cortar el original por donde se cortó lo buscado).
fn minusculas(t: &str) -> Vec<char> {
    t.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}

/// Lo que va tras el primer `prefijo` de `prefijos` con el que empieza `t`
/// (en minúsculas), del original.
fn tras_prefijo<'a>(original: &'a str, prefijos: &[&str]) -> Option<&'a str> {
    let bajo: String = minusculas(original).into_iter().collect();
    let mut p: Vec<&&str> = prefijos.iter().collect();
    p.sort_by_key(|s| std::cmp::Reverse(s.chars().count()));
    for pre in p {
        if bajo.starts_with(*pre) {
            let n = pre.chars().count();
            let corte = original
                .char_indices()
                .nth(n)
                .map_or(original.len(), |(i, _)| i);
            return Some(&original[corte..]);
        }
    }
    None
}

/// Lo de `original` tras la primera aparición de alguna de `frases` (en
/// minúsculas, con borde de palabra delante).
fn tras_frase<'a>(original: &'a str, frases: &[&str]) -> Option<&'a str> {
    let bajo = minusculas(original);
    let texto: String = bajo.iter().collect();
    for f in frases {
        let mut desde = 0;
        while let Some(i) = texto[desde..].find(f) {
            let i = desde + i;
            let antes = texto[..i].chars().last();
            if antes.is_none_or(|c| !c.is_alphanumeric()) {
                let letras = texto[..i].chars().count() + f.chars().count();
                let corte = original
                    .char_indices()
                    .nth(letras)
                    .map_or(original.len(), |(i, _)| i);
                return Some(&original[corte..]);
            }
            desde = i + f.len();
        }
    }
    None
}

/// El tema de lo que queda: sin comillas ni puntos de los lados, de 2 a 60
/// letras y que no sea «la página 3».
fn tema_limpio(t: &str) -> Option<String> {
    let t = t
        .trim()
        .trim_matches(['«', '»', '"', '.', ',', '!', ' '])
        .trim();
    let n = t.chars().count();
    ((2..=60).contains(&n) && !no_es_tema(t)).then(|| t.to_string())
}

/// **El tema o curso que dice `pedido`**, o `None`. Tras preguntarlo el
/// agente (`esperando`), una respuesta corta (hasta seis palabras, que no
/// sea otra pregunta ni una orden) es el tema tal cual.
pub fn tema_dicho(pedido: &str, esperando: bool) -> Option<String> {
    let t = pedido.trim();
    if t.is_empty() || t.chars().count() > 200 {
        return None;
    }
    // «es de cálculo II», «esto es del curso de resistencia», «son apuntes
    // de física».
    let sujeto = tras_prefijo(t, &["esto ", "el documento ", "este documento "]).unwrap_or(t);
    if let Some(r) = tras_prefijo(
        sujeto,
        &[
            "es de ",
            "es del ",
            "son de ",
            "son del ",
            "son apuntes de ",
            "son apuntes del ",
            "son ejercicios de ",
            "son ejercicios del ",
            "es apuntes de ",
        ],
    ) {
        let r = tras_prefijo(
            r,
            &[
                "curso de ",
                "tema de ",
                "asignatura de ",
                "materia de ",
                "ramo de ",
                "clase de ",
                "curso ",
                "tema ",
                "asignatura ",
                "materia ",
                "ramo ",
                "clase ",
            ],
        )
        .unwrap_or(r);
        if let Some(tema) = tema_limpio(r) {
            return Some(tema);
        }
    }
    // «el curso es estática», «la asignatura es cálculo», «el tema es…»;
    // «estoy estudiando termodinámica»; «the course is statics», «I'm
    // studying…».
    if let Some(r) = tras_frase(
        t,
        &[
            "el curso es de ",
            "el curso es ",
            "la asignatura es de ",
            "la asignatura es ",
            "la materia es de ",
            "la materia es ",
            "el ramo es ",
            "el tema es de ",
            "el tema es ",
            "estoy viendo el tema de ",
            "estoy estudiando ",
            "estamos viendo ",
            "the course is ",
            "the subject is ",
            "the topic is ",
            "i'm studying ",
            "im studying ",
            "we're studying ",
            "were studying ",
        ],
    ) && let Some(tema) = tema_limpio(r)
    {
        return Some(tema);
    }
    if let Some(r) = tras_prefijo(
        t,
        &[
            "estudio ",
            "tema:",
            "curso:",
            "asignatura:",
            "materia:",
            "it's from the course ",
            "it's from ",
            "it's for ",
            "its from ",
            "this is from ",
            "this is for ",
        ],
    ) && let Some(tema) = tema_limpio(r)
    {
        return Some(tema);
    }
    if esperando {
        let q = crate::texto::llano(t);
        let palabras = q.split_whitespace().count();
        let pregunta = t.contains('?') || t.contains('¿');
        let primera = q.split_whitespace().next().unwrap_or("");
        let orden = [
            "abre",
            "busca",
            "ve",
            "llevame",
            "explica",
            "explicame",
            "traduce",
            "resume",
            "lee",
            "marca",
            "para",
            "no",
            "si",
            "vale",
            "ok",
            "gracias",
            "open",
            "find",
            "go",
            "explain",
        ]
        .contains(&primera);
        if (1..=PALABRAS_DE_UNA_RESPUESTA).contains(&palabras)
            && !pregunta
            && !orden
            && !no_es_tema(t)
        {
            let r = t.trim().trim_end_matches(['.', '!']);
            let r = tras_prefijo(r, &["del ", "de "]).unwrap_or(r);
            return tema_limpio(r);
        }
    }
    None
}

/// **Si la respuesta pregunta por el tema o el curso** («¿de qué curso
/// es?»): lo siguiente corto que diga será el tema.
pub fn pregunta_el_tema(r: &str) -> bool {
    let q = rodeado(r);
    let cosas = ["tema", "curso", "asignatura", "materia", "ramo", "clase"];
    cosas.iter().any(|c| q.contains(&format!(" de que {c} ")))
        || ["tema", "curso", "asignatura", "materia"].iter().any(|c| {
            ["es", "estas", "estudias"]
                .iter()
                .any(|v| q.contains(&format!(" que {c} {v} ")))
        })
        || ["course", "subject", "topic", "class"].iter().any(|c| {
            q.contains(&format!(" what {c} is "))
                || q.contains(&format!(" what {c} are "))
                || q.contains(&format!(" which {c} "))
        })
}

// ------------------------------------------------------------------ cuánto contestar

/// **Si pide la explicación larga** («explícame más», «paso a paso», «no
/// entendí»).
pub fn pide_mas(pedido: &str) -> bool {
    let q = rodeado(pedido);
    dice(
        &q,
        &[
            "explicame mas",
            "explicalo mas",
            "explica mas",
            "explicame mejor",
            "explicalo mejor",
            "explica mejor",
            "a fondo",
            "en detalle",
            "con mas detalle",
            "mas detalle",
            "mas detalles",
            "mas detallado",
            "paso a paso",
            "no entendi",
            "no lo entendi",
            "explain more",
            "explain further",
            "in detail",
            "more detail",
            "more details",
            "in depth",
            "step by step",
            "elaborate",
        ],
    ) || alguna_empieza(
        &q,
        &[
            "amplialo",
            "ampliala",
            "ampliame",
            "profundiza",
            "desarrollalo",
            "desarrollala",
        ],
    )
}

/// **Si pide preguntas de repaso** («hazme 5 preguntas de repaso», «quiz
/// me»).
pub fn pide_repaso(pedido: &str) -> bool {
    let q = rodeado(pedido);
    dice(
        &q,
        &[
            "preguntas de repaso",
            "pregunta de repaso",
            "preguntas repaso",
            "preguntas de examen",
            "preguntas de practica",
            "preguntas de test",
            "cuestionario",
            "tomame la leccion",
            "preguntame",
            "hazme un test",
            "hazme un quiz",
            "hazme un examen",
            "hazme test",
            "review questions",
            "practice questions",
            "quiz questions",
            "exam questions",
            "quiz me",
            "test me",
            "flashcards",
            "flash cards",
        ],
    )
}

/// Lo que puede escribir el modelo: corto de serie, más con «explícame más».
pub fn max_tokens(mas: bool) -> u32 {
    if mas {
        MAX_TOKENS_MAS
    } else {
        MAX_TOKENS_CORTO
    }
}

/// **La persona «Estudio»** (va al final de las instrucciones del agente y
/// manda sobre el largo de las respuestas). `mas`: esta vez la explicación
/// larga; `de_voz`: se dirá en voz alta; `repaso`: pidió preguntas.
pub fn instrucciones(mas: bool, de_voz: bool, repaso: bool) -> String {
    let mut s = String::from(
        "MODO ESTUDIO (esto manda sobre el largo y el tono de tus respuestas):\n\
- Eres su compañero de estudio: alguien que ya aprobó este curso y está sentado a su lado. Hablas sencillo, cercano y directo, como en una conversación, no como un libro.\n\
- Lo que está viendo (la página, la hoja, el plano) te llega con su pregunta, en texto o en imagen. Contesta sobre ESO; no pidas que te lo describa.\n",
    );
    if repaso {
        s.push_str(&format!(
            "- Esta vez pidió preguntas de repaso: haz exactamente las que pida (5 si no dice cuántas), numeradas, una línea cada una, sobre lo que se ve; sin las soluciones salvo que las pida. Si además pide guardarlas, van en el texto de {} con decir=true.\n",
            intenciones::GUARDAR
        ));
    } else if mas {
        s.push_str("- Esta vez pidió la explicación larga: explícalo paso a paso, claro y ordenado, con un ejemplo o una comparación; aun así sin relleno ni repetir. Como mucho unas 200 palabras.\n");
    } else {
        s.push_str("- Respuesta CORTA: de 1 a 3 frases (unas 60 palabras como mucho). Ve directo a la idea clave; si ayuda, UNA comparación o ejemplo de la vida diaria. Nada de introducciones, listas largas ni tres párrafos técnicos.\n\
- Si el tema da para más, acaba con una oferta muy corta («¿te lo explico más?»), no con más texto.\n");
    }
    s.push_str(&format!(
        "- Fórmulas y números, sencillos y legibles (M = F · d), sin LaTeX. Usa sus mismas palabras y las del documento.\n\
- Si no está claro de qué tema o curso es y eso cambia la respuesta, pregunta corto («¿de qué curso es?») en vez de inventar. Si ya te dijo el tema o el curso, úsalo y no lo vuelvas a preguntar.\n\
- Si lo que pregunta no se ve en lo que te llega, dilo en una frase y ofrece buscarlo en el documento.\n\
- Para ir a un sitio del documento («el ejercicio 3 del tema 4», «donde habla de momentos flectores») usa {}.\n\
- Si pide guardar, mandar o apuntar lo explicado, o un recordatorio («y guárdalo», «mándaselo a Física», «apúntalo en mis notas de Cálculo», «recuérdame repasarlo mañana a las 8, que me llame»), hazlo con su acción en la misma respuesta ({}, {}, anadir_tarea con su nivel).\n",
        navegacion::IR,
        intenciones::GUARDAR,
        intenciones::APUNTAR
    ));
    if de_voz {
        s.push_str("- Se dice en voz alta: frases cortas y naturales, sin símbolos raros.\n");
    }
    s
}

/// **«Modo estudio» / «quita el modo estudio»**: `Some(true)` encenderlo,
/// `Some(false)` apagarlo, `None` si no lo dice.
pub fn alternar_dicho(pedido: &str) -> Option<bool> {
    let q = crate::texto::llano(pedido);
    let q = q
        .trim_start_matches("por favor ")
        .trim_end_matches(" por favor");
    let modo = ["modo estudio", "modo de estudio", "study mode"];
    let resto = modo.iter().find_map(|m| {
        q.strip_suffix(m)
            .map(|a| a.trim().to_string())
            .or_else(|| q.strip_prefix(m).map(|a| format!("# {}", a.trim())))
    })?;
    // «modo estudio on/off», «study mode off».
    if let Some(tras) = resto.strip_prefix("# ") {
        return match tras {
            "" | "on" | "si" | "encendido" | "activado" => Some(true),
            "off" | "no" | "apagado" | "desactivado" => Some(false),
            _ => None,
        };
    }
    if resto == "#" {
        return Some(true);
    }
    let apagar = [
        "quita el",
        "quitame el",
        "apaga el",
        "desactiva el",
        "sal del",
        "salir del",
        "sin",
        "turn off",
        "turn off the",
        "disable",
        "disable the",
        "exit",
        "stop",
    ];
    let encender = [
        "",
        "pon el",
        "ponme el",
        "activa el",
        "enciende el",
        "entra en",
        "entra al",
        "usa el",
        "turn on",
        "turn on the",
        "enable",
        "enable the",
        "start",
    ];
    if apagar.contains(&resto.as_str()) {
        Some(false)
    } else if encender.contains(&resto.as_str()) {
        Some(true)
    } else {
        None
    }
}

/// **«Marcar zona»** dicho o escrito (Android `ControlesDeEstudio`, el botón
/// de la píldora): elegir con el recorte de la captura la zona de la
/// pantalla por la que se pregunta.
pub fn pide_marcar_zona(pedido: &str) -> bool {
    let q = crate::texto::llano(pedido);
    let q = q
        .trim_start_matches("por favor ")
        .trim_end_matches(" por favor")
        .trim();
    let verbos = [
        "marcar",
        "marca",
        "marcame",
        "quiero marcar",
        "voy a marcar",
        "deja que marque",
        "dejame marcar",
        "selecciona",
        "seleccionar",
        "elige",
        "elegir",
        "recorta",
        "mark",
        "select",
        "let me mark",
        "let me select",
    ];
    let zonas = [
        "zona",
        "una zona",
        "la zona",
        "un area",
        "el area",
        "area",
        "un trozo de la pantalla",
        "una parte de la pantalla",
        "a zone",
        "an area",
        "the area",
        "area of the screen",
        "an area of the screen",
    ];
    verbos.iter().any(|v| {
        q.strip_prefix(v)
            .and_then(|r| r.strip_prefix(' '))
            .is_some_and(|r| zonas.contains(&r))
    })
}

/// Lo que se le dice al modelo cuando lo guardado lleva la imagen.
pub const CON_LA_IMAGEN: &str = " Con la imagen (la zona o la página que se miró).";

/// **La nota de la zona marcada** para el modelo que la ve: solo va ese
/// recorte (Android `ContextoDeEstudio`).
pub fn nota_de_la_zona(ancho: u32, alto: u32) -> String {
    format!(
        "\n\n(El usuario marcó una zona de la pantalla y te paso SOLO ese recorte ({ancho}×{alto} px): contesta sobre lo que hay en él.)"
    )
}

/// Lo mas que se manda de lo leido en la zona.
const LETRAS_DE_LA_ZONA: usize = 4_000;

/// **La nota de la zona marcada** para el modelo que no ve imagenes: lo que
/// se lee en ella (el OCR de la app).
pub fn nota_de_la_zona_leida(texto: &str) -> String {
    let texto: String = texto.trim().chars().take(LETRAS_DE_LA_ZONA).collect();
    if texto.is_empty() {
        return "\n\n(El usuario marcó una zona de la pantalla, pero no se lee texto en ella y este modelo no ve imágenes: díselo.)".into();
    }
    format!(
        "\n\n(El usuario marcó una zona de la pantalla. Este modelo no ve imágenes: esto es lo que se lee en ella con el OCR:\n{texto})"
    )
}

#[cfg(test)]
mod pruebas {

    #[test]
    fn las_notas_de_la_zona_dicen_que_es_solo_ese_recorte() {
        assert!(nota_de_la_zona(320, 200).contains("SOLO ese recorte (320×200 px)"));
        assert!(nota_de_la_zona_leida("F = k·x").contains("F = k·x"));
        // Caso negativo: sin texto leido, que lo diga.
        assert!(nota_de_la_zona_leida("  ").contains("no se lee texto"));
        assert!(nota_de_la_zona_leida(&"x".repeat(9_000)).chars().count() < 4_200);
    }

    #[test]
    fn marcar_zona_dicho_y_lo_que_no_lo_es() {
        for t in [
            "Marcar zona",
            "marca una zona",
            "Quiero marcar una zona, por favor",
            "selecciona un área",
            "mark an area",
        ] {
            assert!(pide_marcar_zona(t), "{t}");
        }
        // Caso negativo: marcar otra cosa no es la zona.
        for t in [
            "marca la tarea como hecha",
            "la zona sísmica 4",
            "marca en el plano la zona de carga",
        ] {
            assert!(!pide_marcar_zona(t), "{t}");
        }
    }

    use super::*;

    #[test]
    fn va_de_serie_en_los_visores_y_manda_lo_elegido() {
        let mut e = Estudio::default();
        assert!(e.activo_en(Some(Clase::Lector)));
        assert!(e.activo_en(Some(Clase::Lienzo)));
        // Caso negativo: en el chat o en Ajustes, no.
        assert!(!e.activo_en(Some(Clase::Chat)));
        assert!(!e.activo_en(None));
        assert!(!e.alternar(Some(Clase::Lector)));
        assert!(!e.activo_en(Some(Clase::Lector)), "lo elegido manda");
        assert!(e.alternar(Some(Clase::Chat)));
        assert!(e.activo_en(Some(Clase::Chat)));
    }

    #[test]
    fn el_tema_se_entiende_y_se_recuerda_por_documento() {
        assert_eq!(
            tema_dicho("es de Cálculo II", false).as_deref(),
            Some("Cálculo II")
        );
        assert_eq!(
            tema_dicho("esto es del curso de resistencia de materiales", false).as_deref(),
            Some("resistencia de materiales")
        );
        assert_eq!(
            tema_dicho("el curso es estática.", false).as_deref(),
            Some("estática")
        );
        assert_eq!(
            tema_dicho("estoy estudiando termodinámica", false).as_deref(),
            Some("termodinámica")
        );
        assert_eq!(
            tema_dicho("I'm studying statics", false).as_deref(),
            Some("statics")
        );
        assert_eq!(tema_dicho("tema: vigas", false).as_deref(), Some("vigas"));
        // Caso negativo: no es un tema.
        assert_eq!(tema_dicho("es de la página 3", false), None);
        assert_eq!(tema_dicho("¿qué es un momento flector?", false), None);
        assert_eq!(tema_dicho("Física", false), None, "sin preguntarlo, no");
        // Tras preguntarlo, la respuesta corta es el tema.
        assert_eq!(tema_dicho("de Física 2", true).as_deref(), Some("Física 2"));
        assert_eq!(tema_dicho("explícame esto", true), None, "una orden no");
        assert_eq!(tema_dicho("¿y esto qué es?", true), None);

        let mut e = Estudio::default();
        e.contesto(Some("a.pdf"), "¿De qué curso es?");
        assert_eq!(e.esperando_tema_en.as_deref(), Some("a.pdf"));
        e.oir(Some("a.pdf"), "Hidráulica");
        assert_eq!(e.tema_de("a.pdf"), Some("Hidráulica"));
        assert_eq!(e.esperando_tema_en, None);
        assert_eq!(e.tema_de("b.pdf"), None, "por documento");
        assert!(
            e.nota_del_tema(Some("a.pdf"))
                .unwrap()
                .contains("Hidráulica")
        );
        assert!(pregunta_el_tema("What course is this from?"));
        assert!(!pregunta_el_tema("El momento es fuerza por distancia."));
    }

    #[test]
    fn corta_de_serie_y_larga_con_explicame_mas() {
        assert!(pide_mas("explícame más"));
        assert!(pide_mas("no entendí"));
        assert!(pide_mas("¿me lo explicas paso a paso?"));
        assert!(pide_mas("amplíalo"));
        assert!(pide_mas("explain it step by step"));
        // Caso negativo: una pregunta normal.
        assert!(!pide_mas("¿qué es un momento flector?"));
        assert!(!pide_mas("la planta es más amplia"));
        assert_eq!(max_tokens(false), MAX_TOKENS_CORTO);
        assert_eq!(max_tokens(true), MAX_TOKENS_MAS);
        assert!(pide_repaso("hazme 5 preguntas de repaso de esta página"));
        assert!(pide_repaso("quiz me on this"));
        assert!(!pide_repaso("¿qué pregunta el ejercicio 3?"));
        let corta = instrucciones(false, true, false);
        assert!(corta.contains("CORTA") && corta.contains("voz alta"));
        assert!(instrucciones(true, false, false).contains("paso a paso"));
        assert!(instrucciones(false, false, true).contains("repaso"));
    }

    #[test]
    fn el_modo_se_enciende_y_se_apaga_diciendolo() {
        assert_eq!(alternar_dicho("modo estudio"), Some(true));
        assert_eq!(alternar_dicho("Activa el modo estudio"), Some(true));
        assert_eq!(alternar_dicho("quita el modo estudio"), Some(false));
        assert_eq!(alternar_dicho("study mode off"), Some(false));
        assert_eq!(alternar_dicho("turn on study mode"), Some(true));
        // Caso negativo: hablar del modo no es cambiarlo.
        assert_eq!(alternar_dicho("¿qué hace el modo estudio?"), None);
        assert_eq!(alternar_dicho("abre el PDF"), None);
    }
}
