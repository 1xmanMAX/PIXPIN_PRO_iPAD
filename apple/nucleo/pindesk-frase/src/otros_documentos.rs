//! **«Si no esta en el plano, mira en otro sitio»** (Android `a1642fd5`,
//! `OtrosDocumentos`, 14-nov-2026: «si el agente no encuentra algo en un
//! plano, que pueda moverse por la app»).
//!
//! Cuando lo que se pregunta de un plano o un documento no esta en el, la
//! respuesta suele estar al lado: en **los otros documentos del mismo chat**
//! (las especificaciones en PDF, la memoria en Word, otro plano). [`buscar`]
//! los ordena por lo que se parecen a la pregunta, lee primero unos pocos
//! ([`LOTE`]) y, **antes de leer muchos mas, pregunta** (`confirmar`). Da los
//! trozos donde esta **con su documento y su pagina**, para que el agente
//! conteste citando; si no aparece en ninguno, lo dice.
//!
//! Sin chat conocido, pregunta antes de mirar en todos. Sin disco: el texto
//! de cada documento lo da quien llama.

use crate::mapa::{Documento, palabras};

/// Cuantos se leen antes de preguntar si se sigue.
pub const LOTE: usize = 3;
/// Cuantos trozos se dan como mucho.
pub const MAX_HALLAZGOS: usize = 4;
/// Los tipos que se pueden leer sin abrirlos, en orden de preferencia.
pub const LEGIBLES: &[&str] = &["pdf", "word", "texto", "nota", "web", "excel", "powerpoint"];

/// Las palabras de pregunta que no sirven para buscar.
const VACIAS: &[&str] = &[
    "cual",
    "cuales",
    "como",
    "donde",
    "cuando",
    "cuanto",
    "cuanta",
    "cuantos",
    "cuantas",
    "que",
    "quien",
    "esta",
    "este",
    "estan",
    "hay",
    "tiene",
    "tienen",
    "son",
    "sea",
    "plano",
    "modelo",
    "documento",
    "dice",
    "pone",
    "what",
    "which",
    "where",
    "how",
    "many",
    "much",
    "the",
    "this",
    "that",
    "plan",
    "model",
    "does",
    "have",
    "has",
    "segun",
    "dime",
];

/// **Lo que hace falta de fuera**: el texto de un documento (con «[pág. N]»
/// delante de cada pagina si es un PDF) o `None` si no se puede leer.
pub trait Fuente {
    fn texto(&self, d: &Documento) -> Option<String>;
}

/// Un trozo donde esta: de que documento, de que pagina y que dice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hallazgo {
    pub documento: String,
    pub chat: Option<String>,
    pub pagina: Option<u32>,
    pub trozo: String,
    pub puntos: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resultado {
    pub hallazgos: Vec<Hallazgo>,
    pub mirados: Vec<String>,
    /// Lo que se le dice al modelo.
    pub texto: String,
}

fn parecido(a: &str, b: &str) -> bool {
    let quitar = |s: &str| {
        let n = crate::fechas::normalizar(s.trim());
        match n.rsplit_once('.') {
            Some((x, _)) => x.to_string(),
            None => n,
        }
    };
    let (x, y) = (quitar(a), quitar(b));
    !x.is_empty() && (y.contains(&x) || x.contains(&y))
}

/// La pagina de una marca «[pág. N]» al principio de un trozo.
fn pagina_de(t: &str) -> Option<u32> {
    let i = t.find("[pág. ")?;
    let resto = &t[i + "[pág. ".len()..];
    let fin = resto.find(']')?;
    resto[..fin].trim().parse().ok()
}

fn sin_marcas_de_pagina(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut resto = t;
    while let Some(i) = resto.find("[pág. ") {
        s.push_str(&resto[..i]);
        match resto[i..].find(']') {
            Some(f) => resto = &resto[i + f + 1..],
            None => {
                resto = "";
            }
        }
    }
    s.push_str(resto);
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn recortar(t: &str, n: usize) -> String {
    if t.chars().count() <= n {
        return t.to_string();
    }
    let c: String = t.chars().take(n - 1).collect();
    format!("{}…", c.trim_end())
}

/// Las claves que casan con `w` (igual, o las cinco primeras letras).
fn casa(k: &str, w: &str) -> bool {
    k == w || (k.chars().count() >= 5 && w.starts_with(&k.chars().take(5).collect::<String>()))
}

/// Los trozos de `texto` con mas palabras de la pregunta (por parrafos,
/// contando la pagina).
fn buscar_en(d: &Documento, texto: &str, claves: &[String]) -> Vec<Hallazgo> {
    let minimo = if claves.len() <= 2 {
        claves.len()
    } else {
        claves.len().div_ceil(2)
    }
    .max(1);
    let mut r = Vec::new();
    let mut pagina: Option<u32> = None;
    // Los parrafos: separados por una linea en blanco o por una marca de
    // pagina al principio de una linea.
    let mut parrafos: Vec<String> = Vec::new();
    let mut actual = String::new();
    for linea in texto.lines() {
        let nueva_pagina = linea.trim_start().starts_with("[pág. ");
        if (linea.trim().is_empty() || nueva_pagina) && !actual.trim().is_empty() {
            parrafos.push(std::mem::take(&mut actual));
        }
        if !linea.trim().is_empty() {
            actual.push_str(linea);
            actual.push('\n');
        }
    }
    if !actual.trim().is_empty() {
        parrafos.push(actual);
    }
    for p in parrafos {
        if let Some(n) = pagina_de(&p) {
            pagina = Some(n);
        }
        let limpio = sin_marcas_de_pagina(&p);
        if limpio.is_empty() {
            continue;
        }
        // Un parrafo largo (una pagina sin lineas en blanco): de tres en
        // tres renglones.
        let piezas: Vec<String> = if limpio.chars().count() > 600 {
            let renglones: Vec<String> = p
                .lines()
                .map(sin_marcas_de_pagina)
                .filter(|l| !l.is_empty())
                .collect();
            renglones
                .chunks(2)
                .enumerate()
                .map(|(i, _)| renglones[i * 2..(i * 2 + 3).min(renglones.len())].join(" "))
                .collect()
        } else {
            vec![limpio]
        };
        for pieza in piezas {
            let w = palabras(&pieza);
            let hits = claves
                .iter()
                .filter(|k| w.iter().any(|x| casa(k, x)))
                .count();
            if hits >= minimo {
                r.push(Hallazgo {
                    documento: d.nombre.clone(),
                    chat: d.chat.clone(),
                    pagina,
                    trozo: recortar(&pieza, 320),
                    puntos: hits as i64 * 10 - pieza.chars().count() as i64 / 200,
                });
            }
        }
    }
    r
}

/// **Las preguntas al usuario**, en su idioma (las pone la app).
pub struct Preguntas<'a> {
    /// Sin chat conocido: ¿busco en todos tus documentos (n)?
    pub todos: &'a dyn Fn(usize) -> String,
    /// No esta en estos (sus nombres, ya entre comillas y con comas): ¿miro
    /// en los otros n (del chat, si se sabe)?
    pub seguir: &'a dyn Fn(&str, usize, Option<&str>) -> String,
}

/// Las de serie, en español (las pruebas).
pub fn en_espanol() -> Preguntas<'static> {
    Preguntas {
        todos: &|n| {
            format!("No sé de qué chat es este documento. ¿Busco en todos tus documentos ({n})?")
        },
        seguir: &|mirados, quedan, chat| {
            format!(
                "No está en {mirados}. ¿Miro en {}{}?",
                if quedan == 1 {
                    "el otro documento".to_string()
                } else {
                    format!("los otros {quedan} documentos")
                },
                chat.map(|c| format!(" del chat «{c}»")).unwrap_or_default()
            )
        },
    }
}

/// **Busca `pregunta` en los otros documentos** del chat del documento
/// `actual` (el que se esta viendo, por su nombre) o del chat `chat`.
/// `confirmar` hace la pregunta al usuario (las de `preguntas`); `avisar`
/// dice en que documento busca.
#[allow(clippy::too_many_arguments)] // lo que hace falta para buscar
pub fn buscar(
    documentos: &[Documento],
    fuente: &dyn Fuente,
    pregunta: &str,
    actual: Option<&str>,
    chat: Option<&str>,
    preguntas: &Preguntas,
    confirmar: &dyn Fn(&str) -> bool,
    avisar: &dyn Fn(&str),
) -> Resultado {
    let mut claves: Vec<String> = Vec::new();
    for w in palabras(pregunta) {
        if w.chars().count() >= 3 && !VACIAS.contains(&w.as_str()) && !claves.contains(&w) {
            claves.push(w);
        }
    }
    let nada = |t: &str| Resultado {
        hallazgos: Vec::new(),
        mirados: Vec::new(),
        texto: t.to_string(),
    };
    if claves.is_empty() {
        return nada("No sé qué buscar: di qué dato falta.");
    }
    let del_actual = actual.and_then(|a| {
        documentos
            .iter()
            .find(|d| d.nombre.eq_ignore_ascii_case(a))
            .or_else(|| documentos.iter().find(|d| parecido(a, &d.nombre)))
    });
    let el_chat: Option<String> = chat
        .map(str::to_string)
        .or_else(|| del_actual.and_then(|d| d.chat.clone()));
    let mut candidatos: Vec<&Documento> = documentos
        .iter()
        .filter(|d| del_actual.is_none_or(|a| a.nombre != d.nombre))
        .filter(|d| LEGIBLES.contains(&d.tipo.as_str()))
        .collect();
    match &el_chat {
        Some(c) => candidatos.retain(|d| {
            d.chat
                .as_deref()
                .is_some_and(|x| crate::fechas::normalizar(x) == crate::fechas::normalizar(c))
        }),
        None if !candidatos.is_empty() && !confirmar(&(preguntas.todos)(candidatos.len())) => {
            return nada(
                "El usuario no quiso que mirara en todos los documentos: pregúntale dónde está.",
            );
        }
        None => {}
    }
    if candidatos.is_empty() {
        return nada(&format!(
            "No hay otros documentos que leer{}. Dilo y pregunta al usuario dónde puede estar.",
            el_chat
                .as_ref()
                .map(|c| format!(" en el chat «{c}»"))
                .unwrap_or_default()
        ));
    }
    // Primero los que mas pintan: por el nombre y por el tipo.
    let por_nombre = |d: &Documento| {
        palabras(&d.nombre)
            .iter()
            .filter(|w| claves.iter().any(|k| casa(k, w)))
            .count()
    };
    candidatos.sort_by(|a, b| {
        por_nombre(b)
            .cmp(&por_nombre(a))
            .then(
                LEGIBLES
                    .iter()
                    .position(|t| *t == a.tipo)
                    .cmp(&LEGIBLES.iter().position(|t| *t == b.tipo)),
            )
            .then(b.cuando.cmp(&a.cuando))
    });
    let mut mirados: Vec<String> = Vec::new();
    let mut hallazgos: Vec<Hallazgo> = Vec::new();
    for (i, d) in candidatos.iter().enumerate() {
        if i > 0 && i % LOTE == 0 {
            if !hallazgos.is_empty() {
                break;
            }
            let quedan = candidatos.len() - i;
            let lista: Vec<String> = mirados.iter().map(|m| format!("«{m}»")).collect();
            if !confirmar(&(preguntas.seguir)(
                &lista.join(", "),
                quedan,
                el_chat.as_deref(),
            )) {
                break;
            }
        }
        avisar(&d.nombre);
        let Some(t) = fuente.texto(d) else {
            continue;
        };
        mirados.push(d.nombre.clone());
        hallazgos.extend(buscar_en(d, &t, &claves));
    }
    hallazgos.sort_by_key(|h| std::cmp::Reverse(h.puntos));
    hallazgos.truncate(MAX_HALLAZGOS);
    let lista: Vec<String> = mirados.iter().map(|m| format!("«{m}»")).collect();
    let texto = if hallazgos.is_empty() {
        format!(
            "No lo encontré en {}{}. Dilo así y pregunta al usuario dónde puede estar; no lo inventes.",
            if mirados.is_empty() {
                "ningún documento legible".to_string()
            } else {
                lista.join(", ")
            },
            el_chat
                .as_ref()
                .map(|c| format!(" (chat «{c}»)"))
                .unwrap_or_default()
        )
    } else {
        let mut s = String::from(
            "Encontrado (contesta con esto y di de dónde lo sacaste: el documento y la página):\n",
        );
        for h in &hallazgos {
            s.push_str(&format!("- «{}»", h.documento));
            if let Some(p) = h.pagina {
                s.push_str(&format!(", pág. {p}"));
            }
            if let Some(c) = &h.chat {
                s.push_str(&format!(" (chat «{c}»)"));
            }
            s.push_str(&format!(": «{}»\n", h.trozo));
        }
        s.push_str(&format!(
            "Mirados: {}. Para enseñarlo, ábrelo con abrir_por_nombre.",
            lista.join(", ")
        ));
        s
    };
    Resultado {
        hallazgos,
        mirados,
        texto: texto.trim_end().to_string(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;

    struct Textos(HashMap<String, String>, RefCell<Vec<String>>);

    impl Fuente for Textos {
        fn texto(&self, d: &Documento) -> Option<String> {
            self.1.borrow_mut().push(d.nombre.clone());
            self.0.get(&d.nombre).cloned()
        }
    }

    fn doc(nombre: &str, tipo: &str, chat: &str) -> Documento {
        Documento {
            nombre: nombre.into(),
            tipo: tipo.into(),
            chat: Some(chat.into()),
            cuando: 1,
            ruta: None,
        }
    }

    #[test]
    fn encuentra_en_otro_documento_del_chat_con_su_pagina() {
        let docs = vec![
            doc("Plano estructuras.dwg", "plano", "Obra"),
            doc("Especificaciones.pdf", "pdf", "Obra"),
            doc("Recetas.pdf", "pdf", "Casa"),
        ];
        let f = Textos(
            HashMap::from([
                (
                    "Especificaciones.pdf".into(),
                    "[pág. 1]\nGeneralidades del proyecto.\n\n[pág. 4]\nEl hormigón de la losa tendrá una resistencia f'c = 210 kg/cm2.".into(),
                ),
                ("Recetas.pdf".into(), "La losa de chocolate y su resistencia.".into()),
            ]),
            RefCell::default(),
        );
        let r = buscar(
            &docs,
            &f,
            "¿Cuál es la resistencia del hormigón de la losa?",
            Some("Plano estructuras.dwg"),
            None,
            &en_espanol(),
            &|_| panic!("no hace falta preguntar"),
            &|_| {},
        );
        assert_eq!(r.hallazgos.len(), 1, "{}", r.texto);
        assert_eq!(r.hallazgos[0].pagina, Some(4));
        assert!(
            r.texto.contains("«Especificaciones.pdf», pág. 4"),
            "{}",
            r.texto
        );
        // Caso negativo: el de otro chat ni se lee.
        assert_eq!(*f.1.borrow(), vec!["Especificaciones.pdf".to_string()]);
    }

    #[test]
    fn sin_chat_pregunta_y_si_dice_que_no_no_mira() {
        let docs = vec![doc("A.pdf", "pdf", "Obra")];
        let f = Textos(HashMap::new(), RefCell::default());
        let r = buscar(
            &docs,
            &f,
            "resistencia losa",
            None,
            None,
            &en_espanol(),
            &|_| false,
            &|_| {},
        );
        assert!(r.texto.contains("no quiso"));
        assert!(f.1.borrow().is_empty());
        let vacia = buscar(
            &docs,
            &f,
            "¿qué hay?",
            None,
            None,
            &en_espanol(),
            &|_| true,
            &|_| {},
        );
        assert!(vacia.texto.contains("No sé qué buscar"));
    }

    #[test]
    fn pregunta_antes_de_seguir_con_mas_de_un_lote() {
        let docs: Vec<Documento> = (0..5)
            .map(|i| doc(&format!("Doc {i}.pdf"), "pdf", "Obra"))
            .collect();
        let f = Textos(
            docs.iter()
                .map(|d| (d.nombre.clone(), "nada que ver aqui".to_string()))
                .collect(),
            RefCell::default(),
        );
        let preguntas = RefCell::new(0);
        let r = buscar(
            &docs,
            &f,
            "resistencia hormigon",
            None,
            Some("Obra"),
            &en_espanol(),
            &|q| {
                assert!(q.contains("los otros 2 documentos del chat «Obra»"), "{q}");
                *preguntas.borrow_mut() += 1;
                false
            },
            &|_| {},
        );
        assert_eq!(*preguntas.borrow(), 1);
        assert_eq!(r.mirados.len(), LOTE);
        assert!(r.texto.starts_with("No lo encontré"));
    }
}
