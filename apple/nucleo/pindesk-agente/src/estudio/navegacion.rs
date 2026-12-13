//! **Ir a un sitio del documento como lo dice un estudiante** (Android
//! `NavegacionDeEstudio`, 9-dic-2026; el dueño: «búscame el ejercicio 3 del
//! tema 4», «llévame a donde habla de momentos flectores»).
//!
//! Buscar por palabras no sirve para «el ejercicio 3 del tema 4»: el «3» no
//! cuenta como palabra y «ejercicio» sale en cien páginas. Aquí:
//!
//! - [`entender`] saca de lo dicho **una referencia** ([`Referencia`]): qué
//!   se busca (ejercicio, problema, ejemplo, pregunta, figura, tabla…) con su
//!   número, y dentro de qué (tema, capítulo, unidad, lección, sección,
//!   parte) con el suyo; o **un concepto** («donde habla de momentos
//!   flectores»).
//! - [`buscar`] encuentra la página: primero **el tramo del contenedor** (de
//!   la página donde empieza «Tema 4» a la de «Tema 5»), y dentro, la primera
//!   con «Ejercicio 3» (o «3.» en un renglón tras «Ejercicios»). Un
//!   «Ejercicio 4.3» vale igual. Las páginas de índice no cuentan si hay
//!   otra.

use super::plano;

/// La acción del agente que lleva allí.
pub const IR: &str = "ir_a_lo_de_estudio";

/// **Lo que se busca**: `tipo` y `numero` (ejercicio 3) dentro de
/// `contenedor` y `numero_contenedor` (tema 4), o un `concepto`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Referencia {
    pub tipo: Option<&'static str>,
    pub numero: Option<String>,
    pub contenedor: Option<&'static str>,
    pub numero_contenedor: Option<String>,
    pub concepto: Option<String>,
}

const TIPOS: &[(&str, &[&str])] = &[
    (
        "ejercicio",
        &["ejercicio", "ejercicios", "ej", "exercise", "exercises"],
    ),
    (
        "problema",
        &["problema", "problemas", "problem", "problems"],
    ),
    ("ejemplo", &["ejemplo", "ejemplos", "example", "examples"]),
    (
        "pregunta",
        &["pregunta", "preguntas", "question", "questions"],
    ),
    ("actividad", &["actividad", "actividades", "activity"]),
    ("figura", &["figura", "fig", "figure"]),
    ("tabla", &["tabla", "table"]),
    ("teorema", &["teorema", "theorem"]),
    ("definicion", &["definicion", "definition"]),
    ("practica", &["practica", "practice"]),
];

const CONTENEDORES: &[(&str, &[&str])] = &[
    ("tema", &["tema", "topic"]),
    ("capitulo", &["capitulo", "cap", "chapter"]),
    ("unidad", &["unidad", "unit"]),
    ("leccion", &["leccion", "lesson"]),
    ("seccion", &["seccion", "section"]),
    ("parte", &["parte", "part"]),
    ("modulo", &["modulo", "module"]),
    ("bloque", &["bloque", "block"]),
];

fn con_tilde(k: &str) -> &str {
    match k {
        "capitulo" => "capítulo",
        "leccion" => "lección",
        "seccion" => "sección",
        "modulo" => "módulo",
        "definicion" => "definición",
        "practica" => "práctica",
        otro => otro,
    }
}

fn palabras_de(
    tabla: &[(&'static str, &'static [&'static str])],
    k: &str,
) -> &'static [&'static str] {
    tabla
        .iter()
        .find(|(c, _)| *c == k)
        .map(|(_, v)| *v)
        .unwrap_or(&[])
}

fn canonico(
    dicho: &str,
    tabla: &[(&'static str, &'static [&'static str])],
) -> Option<&'static str> {
    let d = dicho.trim_end_matches('.');
    tabla.iter().find(|(_, v)| v.contains(&d)).map(|(k, _)| *k)
}

impl Referencia {
    /// **Cómo se dice** («ejercicio 3 del tema 4», «momentos flectores»).
    pub fn dicha(&self) -> String {
        if let Some(c) = &self.concepto {
            return c.clone();
        }
        let cont = self.contenedor.map(|c| {
            let mut s = con_tilde(c).to_string();
            if let Some(n) = &self.numero_contenedor {
                s.push(' ');
                s.push_str(n);
            }
            s
        });
        let Some(tipo) = self.tipo else {
            return cont.unwrap_or_default();
        };
        let mut s = format!(
            "{} {}",
            con_tilde(tipo),
            self.numero.as_deref().unwrap_or("")
        )
        .trim()
        .to_string();
        if let Some(c) = cont {
            s.push_str(" del ");
            s.push_str(&c);
        }
        s
    }
}

/// Las palabras de lo dicho: minúsculas sin tildes, con los puntos y guiones
/// de los números («4.3», «2-5»), sin los demás signos.
fn fichas(t: &str) -> Vec<String> {
    plano(t)
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '.' | '-' | 'º' | '°') {
                c
            } else {
                ' '
            }
        })
        .collect::<String>()
        .split_whitespace()
        .map(|p| p.trim_matches('-').to_string())
        .filter(|p| !p.is_empty() && p != ".")
        .collect()
}

/// Un número de lo que se busca («3», «4.3», «2-5», «iv»), sin su punto final.
fn numero(p: &str) -> Option<String> {
    let p = p.trim_end_matches('.');
    if p.is_empty() {
        return None;
    }
    let arabigo = p.chars().next().is_some_and(|c| c.is_ascii_digit())
        && p.chars().last().is_some_and(|c| c.is_ascii_digit())
        && p.chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == '-')
        && !p.contains("..")
        && !p.contains("--");
    let romano = p.len() <= 6 && p.chars().all(|c| "ivxlc".contains(c));
    (arabigo || romano).then(|| p.to_string())
}

/// Los verbos con que empieza un «ir a», de varias palabras primero.
const VERBOS: &[&[&str]] = &[
    &["donde", "esta"],
    &["donde", "estan"],
    &["quiero", "ver"],
    &["take", "me"],
    &["show", "me"],
    &["buscame"],
    &["busca"],
    &["buscar"],
    &["llevame"],
    &["lleva"],
    &["ve"],
    &["vamos"],
    &["ir"],
    &["vete"],
    &["abre"],
    &["abreme"],
    &["muestrame"],
    &["muestra"],
    &["ensename"],
    &["ensena"],
    &["salta"],
    &["pasa"],
    &["find"],
    &["go"],
    &["jump"],
];

/// Si `f[i..]` empieza por alguna de `frases`: cuántas palabras ocupa.
fn empieza(f: &[String], i: usize, frases: &[&[&str]]) -> Option<usize> {
    frases
        .iter()
        .filter(|fr| f.len() >= i + fr.len() && fr.iter().enumerate().all(|(k, p)| f[i + k] == *p))
        .map(|fr| fr.len())
        .max()
}

fn saltar(f: &[String], i: usize, frases: &[&[&str]]) -> usize {
    i + empieza(f, i, frases).unwrap_or(0)
}

const A: &[&[&str]] = &[&["a", "la"], &["a"], &["al"], &["hasta"], &["to"]];
const ARTICULO: &[&[&str]] = &[&["el"], &["la"], &["los"], &["las"], &["the"]];
const DE: &[&[&str]] = &[
    &["de", "la"],
    &["en", "el"],
    &["en", "la"],
    &["del"],
    &["de"],
    &["of"],
    &["in"],
];
const NUMERO_DICHO: &[&[&str]] = &[&["numero"], &["no"], &["n"], &["nº"], &["no."], &["n."]];

/// **La referencia que dice `pedido`**, o `None` si no es un «ir a» de
/// estudio.
pub fn entender(pedido: &str) -> Option<Referencia> {
    if pedido.trim().chars().count() > 140 {
        return None;
    }
    let f = fichas(pedido);
    if f.is_empty() {
        return None;
    }
    let verbo = empieza(&f, 0, VERBOS);
    let i = verbo.unwrap_or(0);
    // «(busca) (el) ejercicio 3 (del tema 4)».
    let mut j = saltar(&f, saltar(&f, i, A), ARTICULO);
    if let Some(tipo) = f.get(j).and_then(|p| canonico(p, TIPOS)) {
        j += 1;
        j = saltar(&f, j, NUMERO_DICHO);
        let n = numero(f.get(j)?)?;
        j += 1;
        let mut cont = None;
        if j < f.len() {
            j = saltar(&f, saltar(&f, j, DE), ARTICULO);
            let c = canonico(f.get(j)?, CONTENEDORES)?;
            let m = numero(f.get(j + 1)?)?;
            j += 2;
            cont = Some((c, m));
        }
        if j != f.len() {
            return None;
        }
        // «el ejercicio 3» a secas solo con un verbo delante (si no, puede
        // ser una pregunta sobre él).
        if cont.is_none() && verbo.is_none() {
            return None;
        }
        let (contenedor, numero_contenedor) = match cont {
            Some((c, m)) => (Some(c), Some(m)),
            None => (None, None),
        };
        return Some(Referencia {
            tipo: Some(tipo),
            numero: Some(n),
            contenedor,
            numero_contenedor,
            concepto: None,
        });
    }
    verbo?;
    // «ve al tema 4», «llévame al inicio del capítulo 3».
    let k = saltar(
        &f,
        saltar(&f, saltar(&f, i, A), ARTICULO),
        &[
            &["inicio", "del"],
            &["inicio", "de"],
            &["principio", "del"],
            &["principio", "de"],
            &["start", "of"],
        ],
    );
    if k + 2 == f.len()
        && let Some(c) = canonico(&f[k], CONTENEDORES)
        && let Some(m) = numero(&f[k + 1])
    {
        return Some(Referencia {
            contenedor: Some(c),
            numero_contenedor: Some(m),
            ..Default::default()
        });
    }
    // «llévame a donde habla de momentos flectores».
    let k = saltar(&f, i, &[&["a"], &["al"], &["hasta"], &["to"]]);
    let k = k + empieza(
        &f,
        k,
        &[
            &["donde"],
            &["la", "parte", "donde"],
            &["la", "parte", "que"],
            &["la", "parte", "en", "la", "que"],
            &["la", "pagina", "donde"],
            &["la", "pagina", "que"],
            &["la", "pagina", "en", "la", "que"],
            &["lo", "que"],
            &["where"],
            &["the", "part", "where"],
        ],
    )?;
    let k = saltar(&f, k, &[&["se"]]);
    let verbos_de_hablar = [
        "habla", "hablan", "explica", "explican", "sale", "salen", "dice", "trata", "tratan",
        "menciona", "aparece", "aparecen", "ve", "ven", "estudia", "talk", "talks", "explain",
        "explains", "mention", "mentions", "cover", "covers", "is",
    ];
    if !verbos_de_hablar.contains(&f.get(k)?.as_str()) {
        return None;
    }
    let k = saltar(
        &f,
        k + 1,
        &[
            &["de", "los"],
            &["de", "las"],
            &["de", "la"],
            &["sobre", "el"],
            &["sobre", "la"],
            &["sobre", "los"],
            &["sobre", "las"],
            &["acerca", "de"],
            &["del"],
            &["de"],
            &["sobre"],
            &["about"],
            &["of"],
        ],
    );
    let resto = &f[k..];
    let c = resto.join(" ");
    let largo = c.chars().count();
    if !(3..=80).contains(&largo) {
        return None;
    }
    // El concepto como lo dijo (con sus tildes): sus últimas palabras.
    let original: Vec<&str> = pedido.split_whitespace().collect();
    let con_tildes = (original.len() >= resto.len())
        .then(|| original[original.len() - resto.len()..].join(" "))
        .map(|t| {
            t.trim_end_matches(['.', '?', '!', ' '])
                .trim_start_matches(['¿', '¡'])
                .to_string()
        })
        .filter(|t| fichas(t) == resto)
        .unwrap_or(c);
    Some(Referencia {
        concepto: Some(con_tildes),
        ..Default::default()
    })
}

// ------------------------------------------------------------------ buscar

/// **Lo hallado**: la página (desde 0), el renglón que lo nombra y si salió
/// dentro de su contenedor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hallado {
    pub pagina: usize,
    pub renglon: String,
    pub en_su_contenedor: bool,
}

/// Si el renglón (ya plano) nombra alguna de `palabras` con el número `n`
/// («Tema 4», «TEMA 4:», «Ejercicio 4.3», «Ej. nº 3»).
fn nombra(renglon: &str, palabras: &[&str], n: &str) -> bool {
    let c: Vec<char> = renglon.chars().collect();
    let num: Vec<char> = n.chars().collect();
    for i in 0..c.len() {
        if i > 0 && c[i - 1].is_alphanumeric() {
            continue;
        }
        for w in palabras {
            let wc: Vec<char> = w.chars().collect();
            if c.len() < i + wc.len() || c[i..i + wc.len()] != wc[..] {
                continue;
            }
            let mut j = i + wc.len();
            if c.get(j) == Some(&'.') {
                j += 1;
            }
            while c.get(j).is_some_and(|x| x.is_whitespace()) {
                j += 1;
            }
            // «nº», «no.», «n°» delante del número.
            if c.get(j) == Some(&'n') {
                let mut k = j + 1;
                if matches!(c.get(k), Some('o' | 'º' | '°')) {
                    k += 1;
                }
                if c.get(k) == Some(&'.') {
                    k += 1;
                }
                while c.get(k).is_some_and(|x| x.is_whitespace()) {
                    k += 1;
                }
                if c.get(k).is_some_and(|x| x.is_ascii_digit()) {
                    j = k;
                }
            }
            if c.len() < j + num.len() || c[j..j + num.len()] != num[..] {
                continue;
            }
            let fin = j + num.len();
            let sigue_cifra = c.get(fin).is_some_and(|x| x.is_ascii_digit());
            let sigue_compuesto = matches!(c.get(fin), Some('.' | '-'))
                && c.get(fin + 1).is_some_and(|x| x.is_ascii_digit());
            if !sigue_cifra && !sigue_compuesto {
                return true;
            }
        }
    }
    false
}

/// El primer renglón de `pagina` (tal cual se lee) que nombra `palabras` y
/// `n`.
fn renglon_que_nombra(pagina: &str, palabras: &[&str], n: &str) -> Option<String> {
    pagina
        .lines()
        .find(|r| nombra(&plano(r), palabras, n))
        .map(recortar)
}

fn recortar(r: &str) -> String {
    r.trim().chars().take(140).collect()
}

/// Si el renglón empieza por el número `n` («3.», «3)», «3 -»): un ejercicio
/// dentro de una lista de «Ejercicios».
fn empieza_con(renglon: &str, n: &str) -> bool {
    let Some(r) = renglon.trim_start().strip_prefix(n) else {
        return false;
    };
    let r = r.trim_start();
    let mut c = r.chars();
    matches!(c.next(), Some('.' | ')' | '-' | '–' | ':'))
        && c.next().is_some_and(char::is_whitespace)
        && c.as_str().trim_start().chars().next().is_some()
}

/// Si el renglón acaba en un número de página («Tema 3 ........ 45»).
fn acaba_en_pagina(r: &str) -> bool {
    let r = r.trim_end();
    let cifras = r.chars().rev().take_while(char::is_ascii_digit).count();
    if !(1..=4).contains(&cifras) {
        return false;
    }
    let antes: String = r.chars().rev().skip(cifras).take(2).collect();
    antes.starts_with([' ', '.', '\t', '…'])
}

/// **Si la página parece un índice** (muchos renglones que acaban en un
/// número de página, o empieza por «Índice»).
pub fn parece_indice(t: &str) -> bool {
    let renglones: Vec<&str> = t.lines().filter(|r| !r.trim().is_empty()).collect();
    let p = plano(t);
    let titulo = ["indice", "contenido", "contents", "table of contents"]
        .iter()
        .any(|x| p.trim_start().starts_with(x));
    if renglones.len() < 6 {
        let nombra_indice = crate::texto::llano(t)
            .split_whitespace()
            .any(|w| ["indice", "contenido", "contents"].contains(&w));
        return nombra_indice && renglones.iter().filter(|r| acaba_en_pagina(r)).count() >= 2;
    }
    let con_pagina = renglones.iter().filter(|r| acaba_en_pagina(r)).count();
    con_pagina * 2 >= renglones.len() || titulo
}

/// Las páginas `desde..hasta` del contenedor `cont` `n`: de su primera página
/// (que no sea índice) a la del siguiente.
fn tramo(paginas: &[String], cont: &str, n: &str) -> Option<std::ops::Range<usize>> {
    let palabras = palabras_de(CONTENEDORES, cont);
    let lo_nombra = |i: usize, n: &str| paginas[i].lines().any(|r| nombra(&plano(r), palabras, n));
    let desde = (0..paginas.len())
        .find(|&i| lo_nombra(i, n) && !parece_indice(&paginas[i]))
        .or_else(|| (0..paginas.len()).find(|&i| lo_nombra(i, n)))?;
    let hasta = n
        .parse::<u32>()
        .ok()
        .map(|x| (x + 1).to_string())
        .and_then(|s| {
            (desde + 1..paginas.len()).find(|&i| lo_nombra(i, &s) && !parece_indice(&paginas[i]))
        })
        .unwrap_or(paginas.len());
    Some(desde..hasta)
}

/// **Dónde está `r`** en las `paginas` (el texto de cada una), o `None`.
pub fn buscar(paginas: &[String], r: &Referencia) -> Option<Hallado> {
    if paginas.is_empty() {
        return None;
    }
    if let Some(c) = &r.concepto {
        return concepto(paginas, c);
    }
    let en_tramo = match (r.contenedor, &r.numero_contenedor) {
        (Some(c), Some(n)) => tramo(paginas, c, n),
        _ => None,
    };
    let (Some(tipo), Some(num)) = (r.tipo, &r.numero) else {
        let t = en_tramo?;
        let c = r.contenedor?;
        let n = r.numero_contenedor.as_deref()?;
        let renglon = renglon_que_nombra(&paginas[t.start], palabras_de(CONTENEDORES, c), n)
            .unwrap_or_default();
        return Some(Hallado {
            pagina: t.start,
            renglon,
            en_su_contenedor: true,
        });
    };
    let palabras = palabras_de(TIPOS, tipo);
    let mut numeros = vec![num.clone()];
    // «el ejercicio 3 del tema 4» también es el «Ejercicio 4.3».
    if let Some(nc) = &r.numero_contenedor
        && !num.contains('.')
    {
        numeros.push(format!("{nc}.{num}"));
        numeros.push(format!("{nc}-{num}"));
    }
    let dentro = en_tramo.is_some();
    let primera = |rango: std::ops::Range<usize>| -> Option<Hallado> {
        for i in rango.clone() {
            if parece_indice(&paginas[i]) {
                continue;
            }
            for n in &numeros {
                if let Some(renglon) = renglon_que_nombra(&paginas[i], palabras, n) {
                    return Some(Hallado {
                        pagina: i,
                        renglon,
                        en_su_contenedor: dentro,
                    });
                }
            }
        }
        // En una lista de «Ejercicios» del tramo: el renglón que empieza
        // por «3.», en esa página o en las siguientes del tramo.
        for i in rango.clone() {
            let renglones: Vec<&str> = paginas[i].lines().collect();
            let Some(t) = renglones.iter().position(|r| {
                plano(r)
                    .split(|c: char| !c.is_alphanumeric())
                    .any(|w| palabras.contains(&w))
            }) else {
                continue;
            };
            if let Some(x) = renglones[t..].iter().find(|x| empieza_con(x, num)) {
                return Some(Hallado {
                    pagina: i,
                    renglon: recortar(x),
                    en_su_contenedor: dentro,
                });
            }
            for (j, pag) in paginas.iter().enumerate().take(rango.end).skip(i + 1) {
                if let Some(x) = pag.lines().find(|x| empieza_con(x, num)) {
                    return Some(Hallado {
                        pagina: j,
                        renglon: recortar(x),
                        en_su_contenedor: dentro,
                    });
                }
            }
            break;
        }
        None
    };
    if let Some(t) = en_tramo.clone()
        && let Some(h) = primera(t)
    {
        return Some(h);
    }
    if r.contenedor.is_none() {
        return primera(0..paginas.len());
    }
    // Con contenedor y fuera de su tramo: solo el número compuesto («4.3»).
    for (i, p) in paginas.iter().enumerate() {
        if parece_indice(p) {
            continue;
        }
        for n in &numeros[1..] {
            if let Some(renglon) = renglon_que_nombra(p, palabras, n) {
                return Some(Hallado {
                    pagina: i,
                    renglon,
                    en_su_contenedor: false,
                });
            }
        }
    }
    None
}

/// Las palabras que cuentan de un concepto (sin las de relleno).
fn palabras_del_concepto(c: &str) -> Vec<String> {
    const RELLENO: &[&str] = &[
        "de", "del", "la", "las", "el", "los", "y", "en", "un", "una", "the", "of", "and", "a",
        "to", "for", "con", "por", "que",
    ];
    crate::texto::llano(c)
        .split_whitespace()
        .filter(|w| w.chars().count() >= 2 && !RELLENO.contains(w))
        .map(String::from)
        .collect()
}

/// **Un concepto**: la primera página (que no sea índice) con la frase
/// entera; si no, con todas sus palabras.
fn concepto(paginas: &[String], c: &str) -> Option<Hallado> {
    let frase = crate::texto::llano(c);
    let palabras = palabras_del_concepto(c);
    if frase.is_empty() {
        return None;
    }
    let llanas: Vec<String> = paginas
        .iter()
        .map(|p| format!(" {} ", crate::texto::llano(p)))
        .collect();
    let con_frase = |i: usize| llanas[i].contains(&format!(" {frase} "));
    let con_todas = |i: usize| {
        !palabras.is_empty()
            && palabras.iter().all(|w| {
                llanas[i]
                    .split_whitespace()
                    .any(|x| x.starts_with(w.as_str()))
            })
    };
    let elegir = |pasa: &dyn Fn(usize) -> bool| {
        (0..paginas.len())
            .find(|&i| pasa(i) && !parece_indice(&paginas[i]))
            .or_else(|| (0..paginas.len()).find(|&i| pasa(i)))
    };
    let i = elegir(&con_frase).or_else(|| elegir(&con_todas))?;
    let clave = palabras.first().cloned().unwrap_or(frase.clone());
    let renglon = paginas[i]
        .lines()
        .find(|r| crate::texto::llano(r).contains(&clave))
        .map(recortar)
        .unwrap_or_default();
    Some(Hallado {
        pagina: i,
        renglon,
        en_su_contenedor: true,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(tipo: &'static str, n: &str, c: Option<(&'static str, &str)>) -> Referencia {
        Referencia {
            tipo: Some(tipo),
            numero: Some(n.into()),
            contenedor: c.map(|x| x.0),
            numero_contenedor: c.map(|x| x.1.to_string()),
            concepto: None,
        }
    }

    #[test]
    fn se_entiende_como_lo_dice_un_estudiante() {
        assert_eq!(
            entender("Búscame el ejercicio 3 del tema 4"),
            Some(r("ejercicio", "3", Some(("tema", "4"))))
        );
        assert_eq!(
            entender("el problema 2.5 del capítulo 2"),
            Some(r("problema", "2.5", Some(("capitulo", "2"))))
        );
        assert_eq!(
            entender("llévame al ejemplo 3"),
            Some(r("ejemplo", "3", None))
        );
        assert_eq!(
            entender("go to exercise 4 of chapter 2"),
            Some(r("ejercicio", "4", Some(("capitulo", "2"))))
        );
        assert_eq!(
            entender("ve al tema 4").map(|x| x.dicha()),
            Some("tema 4".into())
        );
        let c = entender("llévame a donde habla de momentos flectores").unwrap();
        assert_eq!(c.concepto.as_deref(), Some("momentos flectores"));
        assert_eq!(
            entender("búscame el ejercicio 3 del tema 4")
                .unwrap()
                .dicha(),
            "ejercicio 3 del tema 4"
        );
        assert_eq!(entender("ve al capitulo 3").unwrap().dicha(), "capítulo 3");
        // Caso negativo: una pregunta sobre el ejercicio, otra cosa.
        assert_eq!(entender("el ejercicio 3"), None);
        assert_eq!(entender("¿cómo se resuelve el ejercicio 3?"), None);
        assert_eq!(entender("abre las tareas"), None);
        assert_eq!(entender("repasar el tema 3 mañana"), None);
    }

    fn libro() -> Vec<String> {
        [
            "Índice\nTema 1 Estática ........ 2\nTema 2 ........ 3\nTema 3 ........ 4\nTema 4 Vigas ........ 5\nTema 5 ........ 7\nAnexos ........ 9",
            "Tema 1. Estática\nEjercicio 3. Una barra…",
            "Tema 2\nTexto",
            "Tema 3\nEjercicios\n1. Calcula\n2. Halla",
            "TEMA 4: Vigas\nEl momento flector es…\nEjercicio 1. Una viga",
            "Ejercicio 2. Otra\nEjercicio 3. La viga en voladizo",
            "Tema 5\nEjercicio 3. De otro tema",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect()
    }

    #[test]
    fn salta_a_la_pagina_dentro_de_su_tema() {
        let p = libro();
        let h = buscar(&p, &entender("búscame el ejercicio 3 del tema 4").unwrap()).unwrap();
        assert_eq!(h.pagina, 5);
        assert_eq!(h.renglon, "Ejercicio 3. La viga en voladizo");
        assert!(h.en_su_contenedor);
        // Sin tema: el primero (y nunca el índice).
        let h = buscar(&p, &entender("busca el ejercicio 3").unwrap()).unwrap();
        assert_eq!(h.pagina, 1);
        // Solo el tema: su primera página, no la del índice.
        let h = buscar(&p, &entender("ve al tema 4").unwrap()).unwrap();
        assert_eq!(h.pagina, 4);
        // En una lista de «Ejercicios»: el renglón que empieza por «2.».
        let h = buscar(&p, &entender("busca el ejercicio 2 del tema 3").unwrap()).unwrap();
        assert_eq!((h.pagina, h.renglon.as_str()), (3, "2. Halla"));
        // Un concepto.
        let h = buscar(
            &p,
            &entender("llévame a donde habla del momento flector").unwrap(),
        )
        .unwrap();
        assert_eq!(h.pagina, 4);
        assert_eq!(h.renglon, "El momento flector es…");
        // Caso negativo: lo que no está.
        assert_eq!(
            buscar(&p, &entender("busca el ejercicio 9 del tema 2").unwrap()),
            None
        );
        assert!(parece_indice(&p[0]));
        assert!(!parece_indice(&p[4]));
    }

    #[test]
    fn el_numero_compuesto_vale_y_no_se_confunde() {
        let p: Vec<String> = vec!["Capítulo 4\nEjercicio 4.3 Halla x".into()];
        let h = buscar(
            &p,
            &entender("busca el ejercicio 3 del capítulo 4").unwrap(),
        )
        .unwrap();
        assert_eq!(h.renglon, "Ejercicio 4.3 Halla x");
        // «Ejercicio 3» no es «Ejercicio 31» ni «Ejercicio 3.2».
        assert!(!nombra("ejercicio 31", &["ejercicio"], "3"));
        assert!(!nombra("ejercicio 3.2", &["ejercicio"], "3"));
        assert!(nombra("ej. nº 3: suma", &["ej"], "3"));
    }
}
