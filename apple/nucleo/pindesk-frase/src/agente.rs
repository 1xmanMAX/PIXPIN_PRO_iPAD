//! **El agente de la pantalla y el del chat** (Android `d4e17f85`): lo que
//! se entiende de lo que pide el usuario a la pildora y de lo que contesta.
//!
//! - **Lo que contesta, para leerlo y para oirlo** ([`lineas`], [`plano`],
//!   [`para_decir`], Android `TextoDelAgente`): en la hoja se pinta el
//!   Markdown (titulos, viñetas, negritas); en la voz y en el bocadillo va
//!   sin un solo `*`, `#` ni la direccion de un enlace.
//! - **«Tradúceme esta página»** ([`es_traducir_pagina`], [`idioma_de`],
//!   Android `TraducirPagina`): al instante, sin preguntar al modelo de la
//!   barra.
//! - **Lo largo, al chat** ([`es_para_el_chat`], Android
//!   `ModeloDelAgente.esParaElChat`): un informe que redactar, comparar
//!   varios documentos, investigar; la pildora es el compañero rapido.
//! - **«Ábrelo», «el segundo», «ese PDF»** ([`elegir_hallado`], Android
//!   `DocumentosHallados`): cual de los documentos que se acaban de
//!   encontrar.

use crate::fechas::normalizar;

// ------------------------------------------------------------------ el texto

/// Que es un renglon de lo que contesta.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tipo {
    Normal,
    /// Un titulo (`#`, `##`…), con su nivel.
    Titulo(u8),
    /// Una viñeta (`- `, `* `, `+ `).
    Vineta,
    /// Un renglon numerado (`1. `), con su numero.
    Numero(u32),
    /// Una cita (`> `).
    Cita,
    /// Codigo (entre ```), tal cual.
    Codigo,
}

/// Un renglon ya sin marcas, con lo que era.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linea {
    pub texto: String,
    pub tipo: Tipo,
    /// Si el renglon entero iba en negrita (`**asi**`).
    pub negrita: bool,
}

/// **Las marcas de dentro de un renglon fuera**: negritas, cursivas,
/// tachados, codigo y enlaces (`[texto](direccion)` → texto).
pub fn sin_marcas(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let c: Vec<char> = t.chars().collect();
    let mut i = 0;
    while i < c.len() {
        // Un enlace: se queda su texto.
        if c[i] == '['
            && let Some(f) = c[i + 1..].iter().position(|&x| x == ']').map(|p| i + 1 + p)
            && c.get(f + 1) == Some(&'(')
            && let Some(g) = c[f + 2..].iter().position(|&x| x == ')').map(|p| f + 2 + p)
            && !c[f + 2..g].contains(&' ')
        {
            s.extend(&c[i + 1..f]);
            i = g + 1;
            continue;
        }
        match c[i] {
            '*' | '`' => {}
            '_' if c.get(i + 1) == Some(&'_') => i += 1,
            '~' if c.get(i + 1) == Some(&'~') => i += 1,
            x => s.push(x),
        }
        i += 1;
    }
    s.split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Si una linea es la de debajo de la cabecera de una tabla (`|---|:-:|`).
fn es_separador_de_tabla(l: &str) -> bool {
    let t = l.trim();
    !t.is_empty() && t.contains('-') && t.chars().all(|c| matches!(c, '|' | '-' | ':' | ' '))
}

/// **Los renglones de lo que contesta**, sin marcas y con lo que era cada
/// uno (para pintarlo en la hoja).
pub fn lineas(md: &str) -> Vec<Linea> {
    let mut v = Vec::new();
    let mut en_codigo = false;
    for l in md.lines() {
        let t = l.trim_end();
        if t.trim_start().starts_with("```") {
            en_codigo = !en_codigo;
            continue;
        }
        if en_codigo {
            v.push(Linea {
                texto: t.to_string(),
                tipo: Tipo::Codigo,
                negrita: false,
            });
            continue;
        }
        let s = t.trim_start();
        if s.is_empty()
            || es_separador_de_tabla(s)
            || s.chars().all(|c| c == '-' || c == '*') && s.len() >= 3
        {
            continue;
        }
        let (tipo, resto) = if let Some(r) = s.strip_prefix('#') {
            let n = 1 + r.chars().take_while(|&c| c == '#').count();
            let r = r.trim_start_matches('#');
            if r.starts_with(' ') {
                (Tipo::Titulo(n.min(6) as u8), r.trim_start())
            } else {
                (Tipo::Normal, s)
            }
        } else if let Some(r) = s
            .strip_prefix("- ")
            .or_else(|| s.strip_prefix("* "))
            .or_else(|| s.strip_prefix("+ "))
        {
            (Tipo::Vineta, r)
        } else if let Some(r) = s.strip_prefix('>') {
            (Tipo::Cita, r.trim_start())
        } else {
            let digitos: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
            let resto = &s[digitos.len()..];
            match (
                digitos.parse::<u32>(),
                resto
                    .strip_prefix(". ")
                    .or_else(|| resto.strip_prefix(") ")),
            ) {
                (Ok(n), Some(r)) if digitos.len() <= 3 => (Tipo::Numero(n), r),
                _ => (Tipo::Normal, s),
            }
        };
        let negrita = resto.starts_with("**") && resto.ends_with("**") && resto.len() > 4;
        // Una fila de tabla: sus celdas, separadas por comas.
        let resto = if resto.starts_with('|') {
            resto
                .trim_matches('|')
                .split('|')
                .map(str::trim)
                .filter(|c| !c.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        } else {
            resto.to_string()
        };
        let texto = sin_marcas(&resto);
        if texto.is_empty() {
            continue;
        }
        v.push(Linea {
            texto,
            tipo,
            negrita,
        });
    }
    v
}

/// Si trae Markdown que se veria crudo.
pub fn tiene_marcas(t: &str) -> bool {
    let ls = lineas(t);
    ls.iter().any(|l| l.tipo != Tipo::Normal || l.negrita)
        || t.contains("**")
        || t.contains('`')
        || t.contains("](")
}

/// **El texto sin marcas**, un renglon por parrafo, viñeta o fila.
pub fn plano(md: &str) -> String {
    lineas(md)
        .into_iter()
        .map(|l| match l.tipo {
            Tipo::Numero(n) => format!("{n}. {}", l.texto),
            _ => l.texto,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// **Para la voz**: sin marcas y en una tira, cada renglon acabado en punto
/// para que la voz haga la pausa. Un trozo suelto de un solo renglon, tal
/// cual (no se le pone un punto que cortaria la frase).
pub fn para_decir(md: &str) -> String {
    let p = plano(md);
    let ls: Vec<&str> = p.lines().collect();
    if ls.len() <= 1 {
        return p.trim().to_string();
    }
    ls.iter()
        .map(|l| {
            let t = l.trim();
            if t.ends_with(['.', '!', '?', ':', ';', '…', ',']) {
                t.to_string()
            } else {
                format!("{t}.")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// **Un trozo de lo que va llegando, para la voz**: fuera los `*`, `` ` ``,
/// `~~` y los `#` de los titulos, sin tocar los espacios (un trozo puede
/// acabar o empezar en medio de una frase, o partir un `**` en dos).
pub fn trozo_sin_marcas(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut al_empezar_renglon = true;
    for c in t.chars() {
        match c {
            '*' | '`' | '~' => {}
            '#' if al_empezar_renglon => {}
            x => {
                al_empezar_renglon = x == '\n' || (al_empezar_renglon && x == ' ');
                s.push(x);
            }
        }
    }
    s
}

/// **Para el bocadillo** (una tira): sin marcas.
pub fn para_el_bocadillo(md: &str) -> String {
    plano(md).replace('\n', " ")
}

// ------------------------------------------------------------- traducir

/// Los idiomas que se reconocen al decirlos («al inglés», «to French»),
/// con como se le dicen al modelo.
const IDIOMAS: &[(&[&str], &str)] = &[
    (&["ingles", "english"], "inglés"),
    (&["espanol", "castellano", "spanish"], "español"),
    (&["frances", "french"], "francés"),
    (&["aleman", "german"], "alemán"),
    (&["italiano", "italian"], "italiano"),
    (&["portugues", "portuguese"], "portugués"),
    (&["catalan"], "catalán"),
    (&["chino", "chinese", "mandarin"], "chino"),
    (&["japones", "japanese"], "japonés"),
    (&["coreano", "korean"], "coreano"),
    (&["ruso", "russian"], "ruso"),
    (&["arabe", "arabic"], "árabe"),
    (&["neerlandes", "holandes", "dutch"], "neerlandés"),
    (&["quechua"], "quechua"),
    (&["aimara", "aymara"], "aimara"),
    (&["turco", "turkish"], "turco"),
    (&["polaco", "polish"], "polaco"),
    (&["hindi"], "hindi"),
    (&["indonesio", "indonesian"], "indonesio"),
];

fn palabras(t: &str) -> Vec<String> {
    normalizar(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// **El idioma al que traducir** lo dicho en `pedido` («al inglés», «to
/// Spanish»); si no lo dice, el del pedido (en ingles, al ingles).
pub fn idioma_de(pedido: &str) -> &'static str {
    let p = palabras(pedido);
    for (i, w) in p.iter().enumerate() {
        if !matches!(w.as_str(), "al" | "a" | "en" | "to" | "into" | "in") {
            continue;
        }
        let siguiente = p.get(i + 1).filter(|x| *x != "el").or_else(|| p.get(i + 2));
        if let Some(s) = siguiente
            && let Some((_, n)) = IDIOMAS.iter().find(|(ds, _)| ds.contains(&s.as_str()))
        {
            return n;
        }
    }
    if p.first()
        .is_some_and(|w| w == "translate" || w == "please" || w == "can")
    {
        "inglés"
    } else {
        "español"
    }
}

/// **Si es «tradúceme esta página»**: corto, sin otra orden detras, y de lo
/// que se ve (la pagina, la pantalla, esto).
pub fn es_traducir_pagina(pedido: &str) -> bool {
    // «Tradúceme esta sección», «translate this highlighted part»: solo un
    // trozo, no la pagina (Android 0.241, `texto_acotado`).
    if crate::secciones::pide_un_trozo(pedido) {
        return false;
    }
    let n = normalizar(pedido.trim());
    if n.chars().count() > 90
        || n.contains("y luego")
        || n.contains("y despues")
        || n.contains("and then")
    {
        return false;
    }
    let p = palabras(&n);
    let Some(i) = p
        .iter()
        .position(|w| w.starts_with("traduc") || w.starts_with("traduz") || w == "translate")
    else {
        return false;
    };
    // Lo de delante: cortesia («oye», «por favor», «can you»).
    if p[..i].iter().any(|w| {
        !matches!(
            w.as_str(),
            "oye"
                | "por"
                | "favor"
                | "porfa"
                | "please"
                | "can"
                | "you"
                | "could"
                | "me"
                | "puedes"
                | "podrias"
        )
    }) {
        return false;
    }
    let resto = &p[i + 1..];
    let que = [
        "pagina",
        "hoja",
        "pantalla",
        "esto",
        "texto",
        "documento",
        "page",
        "screen",
        "this",
        "text",
        "ves",
        "veo",
    ];
    resto.is_empty()
        || resto.iter().any(|w| que.contains(&w.as_str()))
        || p[i].starts_with("traducemel")
        || resto.iter().all(|w| {
            matches!(w.as_str(), "al" | "a" | "en" | "to" | "into" | "el")
                || IDIOMAS.iter().any(|(ds, _)| ds.contains(&w.as_str()))
        })
}

// ------------------------------------------------------------- al chat

/// Lo que se crea (un informe, un documento…).
const OBRAS: &[&str] = &[
    "informe",
    "reporte",
    "memoria",
    "ensayo",
    "articulo",
    "propuesta",
    "presupuesto",
    "contrato",
    "documento",
    "word",
    "pdf",
    "presentacion",
    "diapositivas",
    "excel",
    "miniapp",
    "aplicacion",
    "report",
    "essay",
    "proposal",
    "document",
    "presentation",
    "deck",
    "spreadsheet",
    "contract",
    "budget",
];
const CREAR: &[&str] = &[
    "redact", "escrib", "haz", "hazme", "hace", "prepar", "genera", "elabora", "crea", "write",
    "draft", "prepare", "generate", "create", "make",
];
const VARIOS: &[&str] = &[
    "documentos",
    "pdfs",
    "pdf",
    "archivos",
    "contratos",
    "presupuestos",
    "ofertas",
    "informes",
    "planos",
    "excels",
    "hojas",
    "documents",
    "files",
    "contracts",
    "reports",
    "quotes",
];

/// **Si el pedido es para el agente del chat**: crear un informe o un
/// documento, comparar o revisar varios documentos, investigar. Traducir y
/// explicar lo que se ve nunca: eso lo hace la pildora.
pub fn es_para_el_chat(pedido: &str) -> bool {
    let p = palabras(pedido);
    if p.is_empty()
        || p.iter().any(|w| {
            w.starts_with("tradu")
                || w.starts_with("translat")
                || w.starts_with("explic")
                || w.starts_with("explain")
        })
    {
        return false;
    }
    for (i, w) in p.iter().enumerate() {
        let cerca = &p[i + 1..(i + 5).min(p.len())];
        // «redáctame un informe», «haz una presentación».
        if CREAR.iter().any(|c| w.starts_with(c))
            && cerca.iter().any(|x| OBRAS.contains(&x.as_str()))
            && cerca.iter().take(3).any(|x| {
                matches!(
                    x.as_str(),
                    "un" | "una" | "el" | "la" | "a" | "an" | "the" | "me"
                )
            })
        {
            return true;
        }
        // «compara estos tres presupuestos», «revisa todos los contratos».
        if (w.starts_with("compar")
            || w.starts_with("analiz")
            || w.starts_with("analys")
            || w.starts_with("revis")
            || w.starts_with("resum"))
            && cerca.iter().any(|x| VARIOS.contains(&x.as_str()))
            && cerca.iter().any(|x| {
                matches!(
                    x.as_str(),
                    "los"
                        | "las"
                        | "estos"
                        | "estas"
                        | "esos"
                        | "esas"
                        | "varios"
                        | "varias"
                        | "todos"
                        | "todas"
                        | "dos"
                        | "tres"
                        | "mis"
                        | "these"
                        | "those"
                        | "my"
                        | "all"
                        | "two"
                        | "three"
                        | "several"
                )
            })
            && cerca.iter().any(|x| x.ends_with('s'))
        {
            return true;
        }
        // «investiga sobre…», «research how…».
        if (w.starts_with("investiga") || w == "research")
            && cerca.first().is_some_and(|x| {
                matches!(
                    x.as_str(),
                    "sobre"
                        | "acerca"
                        | "que"
                        | "como"
                        | "cual"
                        | "a"
                        | "about"
                        | "on"
                        | "how"
                        | "what"
                        | "which"
                        | "the"
                )
            })
        {
            return true;
        }
    }
    false
}

// ------------------------------------------------------------- hallados

/// Un documento que se acaba de encontrar (lo dijo una busqueda o el mapa).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hallado {
    pub nombre: String,
    /// pdf, word, excel, plano… (`mapa::tipo_de`).
    pub tipo: String,
}

/// Los ordinales dichos, desde 1.
const ORDINALES: &[(&[&str], usize)] = &[
    (
        &[
            "primero", "primera", "primer", "first", "1", "1o", "1a", "uno",
        ],
        1,
    ),
    (&["segundo", "segunda", "second", "2", "2o", "2a", "dos"], 2),
    (
        &[
            "tercero", "tercera", "tercer", "third", "3", "3o", "3a", "tres",
        ],
        3,
    ),
    (&["cuarto", "cuarta", "fourth", "4", "cuatro"], 4),
    (&["quinto", "quinta", "fifth", "5", "cinco"], 5),
];

/// Como se dice cada tipo.
const TIPOS: &[(&[&str], &str)] = &[
    (&["pdf", "pdfs"], "pdf"),
    (&["word", "docx", "doc"], "word"),
    (&["excel", "xlsx", "hoja", "spreadsheet"], "excel"),
    (
        &["powerpoint", "pptx", "presentacion", "diapositivas"],
        "powerpoint",
    ),
    (&["plano", "dwg", "dxf", "drawing", "plan"], "plano"),
    (&["modelo", "revit", "ifc", "model"], "modelo"),
    (&["foto", "imagen", "image", "photo", "picture"], "imagen"),
    (&["lienzo", "canvas"], "lienzo"),
    (&["audio", "nota de voz", "voz"], "voz"),
];

/// **Cual de los encontrados dice `dicho`** («ábrelo», «el segundo», «ese
/// PDF», «el último», su nombre). `Err` con lo que hay que preguntar.
pub fn elegir_hallado(hallados: &[Hallado], dicho: &str) -> Result<usize, String> {
    if hallados.is_empty() {
        return Err("no hay nada encontrado ahora: busca primero el documento".into());
    }
    let p = palabras(dicho);
    if p.iter()
        .any(|w| matches!(w.as_str(), "ultimo" | "ultima" | "last"))
    {
        return Ok(hallados.len() - 1);
    }
    for (ds, n) in ORDINALES {
        if p.iter().any(|w| ds.contains(&w.as_str())) {
            return if *n <= hallados.len() {
                Ok(n - 1)
            } else {
                Err(format!("solo hay {} encontrados", hallados.len()))
            };
        }
    }
    // Por su nombre: el que mas palabras comparte.
    let nombre_pal = |h: &Hallado| palabras(&h.nombre);
    let mut mejor: Option<(usize, usize)> = None;
    for (i, h) in hallados.iter().enumerate() {
        let n = nombre_pal(h);
        let k = p
            .iter()
            .filter(|w| {
                w.chars().count() >= 3 && n.iter().any(|x| x == *w || x.starts_with(w.as_str()))
            })
            .count();
        if k > 0 && mejor.is_none_or(|(_, m)| k > m) {
            mejor = Some((i, k));
        }
    }
    // Por su tipo: «ese PDF», «el Excel».
    let tipo = TIPOS
        .iter()
        .find(|(ds, _)| p.iter().any(|w| ds.contains(&w.as_str())))
        .map(|(_, t)| *t);
    if let Some(t) = tipo {
        let de_tipo: Vec<usize> = (0..hallados.len())
            .filter(|i| hallados[*i].tipo == t)
            .collect();
        match (de_tipo.as_slice(), mejor) {
            (_, Some((i, _))) if hallados[i].tipo == t => return Ok(i),
            ([uno], _) => return Ok(*uno),
            ([], _) => return Err(format!("no hay ningún {t} entre los encontrados")),
            (varios, _) => {
                return Err(format!(
                    "hay {} de tipo {t}: {}; ¿cuál?",
                    varios.len(),
                    varios
                        .iter()
                        .map(|i| format!("«{}»", hallados[*i].nombre))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
            }
        }
    }
    if let Some((i, _)) = mejor {
        return Ok(i);
    }
    if hallados.len() == 1 {
        return Ok(0);
    }
    Err(format!(
        "¿cuál? {}",
        hallados
            .iter()
            .enumerate()
            .take(6)
            .map(|(i, h)| format!("{}. «{}»", i + 1, h.nombre))
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_markdown_se_pinta_y_no_se_oye() {
        let md = "## Resumen\n\nEl plano tiene **3 pisos** y [un enlace](https://x.y).\n\n- Planta baja\n- Primera\n1. Uno\n\n| a | b |\n|---|---|\n| 1 | 2 |";
        let ls = lineas(md);
        assert_eq!(
            ls[0],
            Linea {
                texto: "Resumen".into(),
                tipo: Tipo::Titulo(2),
                negrita: false
            }
        );
        assert_eq!(ls[1].texto, "El plano tiene 3 pisos y un enlace.");
        assert_eq!(ls[2].tipo, Tipo::Vineta);
        assert_eq!(ls[4].tipo, Tipo::Numero(1));
        assert_eq!(ls[6].texto, "1, 2");
        assert!(tiene_marcas(md));
        let d = para_decir(md);
        assert!(
            !d.contains('*') && !d.contains('#') && !d.contains("https"),
            "{d}"
        );
        assert!(d.starts_with("Resumen. El plano tiene 3 pisos"), "{d}");
        // Un trozo suelto, sin punto añadido; y un texto sin marcas, igual.
        assert_eq!(para_decir("**hola** que"), "hola que");
        assert!(!tiene_marcas("Hecho: abrí las tareas."));
        assert_eq!(para_el_bocadillo("- a\n- b"), "a b");
        assert_eq!(trozo_sin_marcas(" los **3 pi"), " los 3 pi");
        assert_eq!(trozo_sin_marcas("sos** y\n## Fin #1"), "sos y\n Fin #1");
    }

    #[test]
    fn traducir_la_pagina_al_instante() {
        for si in [
            "tradúceme esta página",
            "traduce esto al inglés",
            "translate this page",
            "por favor traduce la pantalla",
            "traducemela",
            "traduce al francés",
        ] {
            assert!(es_traducir_pagina(si), "{si}");
        }
        for no in [
            "traduce la página y luego mándala a Ana",
            "busca cómo se traduce casa",
            "abre las tareas",
            "traduce el documento de la obra que me mandaron ayer por correo electrónico y resúmelo en cinco puntos",
        ] {
            assert!(!es_traducir_pagina(no), "{no}");
        }
        assert_eq!(idioma_de("traduce esto al inglés"), "inglés");
        assert_eq!(idioma_de("translate this page to Spanish"), "español");
        assert_eq!(idioma_de("translate this page"), "inglés");
        assert_eq!(idioma_de("tradúceme esta página"), "español");
        assert_eq!(idioma_de("traduce al el francés"), "francés");
    }

    #[test]
    fn lo_largo_va_al_chat() {
        for si in [
            "redáctame un informe de la obra",
            "haz una presentación sobre el proyecto",
            "compara estos tres presupuestos",
            "revisa todos los contratos del chat",
            "investiga sobre paneles solares",
            "write me a report about sales",
        ] {
            assert!(es_para_el_chat(si), "{si}");
        }
        for no in [
            "abre las tareas",
            "traduce esta página",
            "explícame este plano",
            "crea un chat llamado Obra",
            "resume este documento",
        ] {
            assert!(!es_para_el_chat(no), "{no}");
        }
    }

    #[test]
    fn el_hallado_que_se_dice() {
        let h = |n: &str, t: &str| Hallado {
            nombre: n.into(),
            tipo: t.into(),
        };
        let v = vec![
            h("Memoria.docx", "word"),
            h("Planos obra.pdf", "pdf"),
            h("Presupuesto.xlsx", "excel"),
        ];
        assert_eq!(elegir_hallado(&v, "el segundo"), Ok(1));
        assert_eq!(elegir_hallado(&v, "ese pdf"), Ok(1));
        assert_eq!(elegir_hallado(&v, "abre el último"), Ok(2));
        assert_eq!(elegir_hallado(&v, "la memoria"), Ok(0));
        assert_eq!(elegir_hallado(&v[..1], "ábrelo"), Ok(0));
        // Casos negativos: lo dudoso se pregunta.
        assert!(
            elegir_hallado(&v, "ábrelo")
                .unwrap_err()
                .starts_with("¿cuál?")
        );
        assert!(elegir_hallado(&v, "el quinto").is_err());
        assert!(elegir_hallado(&v, "el plano").is_err());
        assert!(elegir_hallado(&[], "ábrelo").is_err());
    }
}
