//! **El texto de un documento con su estructura: bloques, titulos y
//! secciones** (Android `agente/Secciones.kt`, 0.241; el dueno: «le digo
//! tradúceme esta sección, que empieza desde la mitad de la página, y no
//! puede: me traduce toda la página»).
//!
//! De los renglones que ya da el visor ([`Pieza`]: la capa de texto del PDF
//! o el OCR de un escaneo, con su caja y su letra) se sacan:
//!
//! - **Los bloques en orden de lectura** ([`estructura`]): parrafos y
//!   titulos, con su caja y su pagina.
//! - **Los titulos** ([`nivel_de`]): por su numeracion («3.2 Métodos» es de
//!   nivel 2, «Capítulo 4» de nivel 1) si va en negrita o en letra mayor; por
//!   el tamaño de la letra frente al cuerpo; y un renglon corto en negrita,
//!   solo, como el nivel mas bajo. Los pies («Figura 3.», «Tabla 2») no son
//!   titulos.
//! - **Una seccion** ([`seccion_desde`]): de su titulo al siguiente del mismo
//!   nivel o mayor, aunque cruce paginas.
//! - Buscarla por su nombre o su numero ([`buscar_seccion`]), por donde esta
//!   en la hoja ([`por_posicion`]: «la que empieza a la mitad», «desde la
//!   mitad hasta el final») y el parrafo N ([`parrafo`]).
//!
//! Puro; las pruebas son las de `SeccionesTest` que no piden un visor.

use crate::fechas::normalizar;
use crate::localizar::Pieza;

/// **Un bloque**: un parrafo o un titulo (`nivel` 1 el mayor; `None` si es
/// cuerpo), con su `numero` («3.2») si lo lleva, su caja `[x0, y0, x1, y1]`
/// en fracciones de su hoja, su pagina (desde 1) y sus renglones.
#[derive(Debug, Clone, PartialEq)]
pub struct Bloque {
    pub texto: String,
    pub caja: [f32; 4],
    pub pagina: u32,
    pub nivel: Option<u8>,
    pub numero: Option<String>,
    pub renglones: Vec<Pieza>,
}

impl Bloque {
    pub fn es_titulo(&self) -> bool {
        self.nivel.is_some()
    }
}

/// **Un trozo acotado**: sus bloques (en orden), que es (para el modelo),
/// su titulo y si se cerro (se encontro donde acaba; si no, sigue en
/// paginas que no se leyeron).
#[derive(Debug, Clone, PartialEq)]
pub struct Tramo {
    pub bloques: Vec<Bloque>,
    pub que: String,
    pub titulo: Option<String>,
    pub cerrado: bool,
}

impl Tramo {
    fn nuevo(bloques: Vec<Bloque>, que: impl Into<String>) -> Tramo {
        Tramo {
            bloques,
            que: que.into(),
            titulo: None,
            cerrado: true,
        }
    }

    /// La primera y la ultima pagina que toca.
    pub fn paginas(&self) -> Option<(u32, u32)> {
        let min = self.bloques.iter().map(|b| b.pagina).min()?;
        let max = self.bloques.iter().map(|b| b.pagina).max()?;
        Some((min, max))
    }
}

/// Como se acota desde una posicion.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alcance {
    Seccion,
    HastaFinDePagina,
    Parrafo,
}

impl Alcance {
    pub fn de(t: &str) -> Alcance {
        match normalizar(t.trim()).as_str() {
            "hasta_fin_de_pagina" | "hasta el final" | "pagina" => Alcance::HastaFinDePagina,
            "parrafo" => Alcance::Parrafo,
            _ => Alcance::Seccion,
        }
    }
}

// ------------------------------------------------------------ los titulos

fn es_romano(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| "IVXLC".contains(c))
}

fn es_romano_min(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| "ivxlc".contains(c))
}

/// «3.2 Métodos» → («3.2», «Métodos»): de 1 a 5 numeros de hasta 3 cifras
/// con puntos, un punto opcional, un blanco y una letra.
fn numerado(s: &str) -> Option<(String, &str)> {
    let fin = s.find(char::is_whitespace)?;
    let (num, resto) = s.split_at(fin);
    let num = num.strip_suffix('.').unwrap_or(num);
    let partes: Vec<&str> = num.split('.').collect();
    if partes.is_empty()
        || partes.len() > 5
        || partes
            .iter()
            .any(|p| p.is_empty() || p.len() > 3 || !p.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    let resto = resto.trim_start();
    resto
        .chars()
        .next()
        .filter(|c| c.is_alphabetic())
        .map(|_| (num.to_string(), resto))
}

/// «IV. Resultados» o «II) Métodos».
fn romano(s: &str) -> Option<String> {
    let i = s.find(['.', ')'])?;
    let (r, resto) = s.split_at(i);
    if !(1..=6).contains(&r.len()) || !es_romano(r) {
        return None;
    }
    let resto = &resto[1..];
    if !resto.starts_with(char::is_whitespace) {
        return None;
    }
    resto
        .trim_start()
        .chars()
        .next()
        .filter(|c| c.is_alphabetic())
        .map(|_| r.to_string())
}

const PALABRAS_DE_TITULO: &[&str] = &[
    "capitulo", "chapter", "seccion", "section", "parte", "part", "anexo", "annex", "apendice",
    "appendix", "tema", "unidad", "unit", "leccion", "lesson", "titulo",
];

/// «Capítulo 4», «Section III», «Anexo B» → «4», «III», «B».
fn de_palabra(s: &str) -> Option<String> {
    let mut it = s.splitn(2, char::is_whitespace);
    let w = normalizar(it.next()?);
    if !PALABRAS_DE_TITULO.contains(&w.as_str()) {
        return None;
    }
    let resto = it.next()?.trim_start();
    let tok: String = resto
        .chars()
        .take_while(|c| c.is_alphanumeric() || *c == '.')
        .collect();
    let tok_sin = tok.trim_end_matches('.');
    let vale = tok_sin.chars().next().is_some_and(|c| c.is_ascii_digit())
        && tok_sin.chars().all(|c| c.is_ascii_digit() || c == '.')
        || es_romano(tok_sin)
        || es_romano_min(tok_sin)
        || (tok_sin.chars().count() == 1 && tok_sin.chars().all(char::is_uppercase));
    vale.then(|| tok_sin.to_string())
}

/// **El numero de un titulo** («3.2», «IV», «Capítulo 4» → «4»), o `None`.
pub fn numero_de(t: &str) -> Option<String> {
    let s = t.trim();
    numerado(s)
        .map(|(n, _)| n)
        .or_else(|| romano(s))
        .or_else(|| de_palabra(s))
}

/// Si es un pie («Figura 3», «Tabla 2»).
fn es_pie(t: &str) -> bool {
    let n = normalizar(t);
    [
        "figura", "fig.", "tabla", "table", "cuadro", "grafico", "imagen", "image", "fuente",
        "source", "nota", "note",
    ]
    .iter()
    .any(|p| {
        n.strip_prefix(p).is_some_and(|r| {
            r.trim_start()
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit())
        })
    })
}

/// Si `t` esta casi todo en mayusculas («MEMORIA DESCRIPTIVA»).
fn mayusculas(t: &str) -> bool {
    let letras: Vec<char> = t.chars().filter(|c| c.is_alphabetic()).collect();
    letras.len() >= 3
        && letras.iter().filter(|c| c.is_uppercase()).count() as f32 >= letras.len() as f32 * 0.85
}

/// **El nivel de titulo de un renglon** `p` en un texto cuya letra de
/// cuerpo es `cuerpo` (`None`: es cuerpo).
pub fn nivel_de(p: &Pieza, cuerpo: f32) -> Option<u8> {
    let t = p.texto.trim();
    if t.is_empty() || t.chars().count() > 140 || es_pie(t) {
        return None;
    }
    let razon = p.tam / cuerpo.max(1e-9);
    let grande = razon >= 1.12;
    let destaca = p.negrita || grande || mayusculas(t);
    let primera = t.split_whitespace().next().unwrap_or("");
    let num_con_punto = {
        let s = primera.strip_suffix('.').unwrap_or("");
        !s.is_empty()
            && s.split('.')
                .all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
    };
    let acaba_como_frase = t.ends_with(['.', ',', ';']) && !num_con_punto;
    let palabras = t.split_whitespace().count();
    if let Some((n, _)) = numerado(t)
        && destaca
        && !acaba_como_frase
        && palabras <= 16
    {
        return Some(n.split('.').count().clamp(1, 5) as u8);
    }
    if romano(t).is_some() && destaca && !acaba_como_frase {
        return Some(1);
    }
    if de_palabra(t).is_some() && (destaca || t.chars().count() <= 60) && !acaba_como_frase {
        return Some(1);
    }
    if acaba_como_frase || palabras > 18 {
        return None;
    }
    if razon >= 1.6 {
        Some(1)
    } else if razon >= 1.3 {
        Some(2)
    } else if grande {
        Some(3)
    } else if (p.negrita || mayusculas(t)) && t.chars().count() <= 90 {
        Some(4)
    } else {
        None
    }
}

// ------------------------------------------------------------ los bloques

fn caja(p: &Pieza) -> [f32; 4] {
    [
        p.caja[0],
        p.caja[1],
        p.caja[0] + p.caja[2],
        p.caja[1] + p.caja[3],
    ]
}

fn union(c: &[[f32; 4]]) -> [f32; 4] {
    c.iter()
        .fold([f32::MAX, f32::MAX, f32::MIN, f32::MIN], |u, k| {
            [
                u[0].min(k[0]),
                u[1].min(k[1]),
                u[2].max(k[2]),
                u[3].max(k[3]),
            ]
        })
}

fn mediana(mut v: Vec<f32>) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f32::total_cmp);
    v[v.len() / 2]
}

/// «presu- puesto» de un final de renglon, junto.
fn sin_guiones(t: &str) -> String {
    let c: Vec<char> = t.chars().collect();
    let mut s = String::with_capacity(t.len());
    let mut i = 0;
    while i < c.len() {
        if c[i] == '-'
            && i > 0
            && c[i - 1].is_alphabetic()
            && c.get(i + 1) == Some(&' ')
            && c.get(i + 2).is_some_and(|x| x.is_lowercase())
        {
            i += 2;
            continue;
        }
        s.push(c[i]);
        i += 1;
    }
    s
}

/// **Los bloques de `piezas`** (los renglones de una o varias hojas, en
/// orden de lectura). La letra del cuerpo es la mediana de todos, para que
/// el nivel de un titulo no cambie de una hoja a otra.
pub fn estructura(piezas: &[Pieza]) -> Vec<Bloque> {
    let piezas: Vec<&Pieza> = piezas
        .iter()
        .filter(|p| !p.texto.trim().is_empty())
        .collect();
    let cuerpo = mediana(piezas.iter().map(|p| p.tam).collect()).max(1e-9);
    let mut sale: Vec<Bloque> = Vec::new();
    let mut actual: Vec<&Pieza> = Vec::new();
    let mut nivel: Option<u8> = None;
    let cerrar = |actual: &mut Vec<&Pieza>, nivel: Option<u8>, sale: &mut Vec<Bloque>| {
        if actual.is_empty() {
            return;
        }
        let texto = sin_guiones(
            &actual
                .iter()
                .map(|p| p.texto.trim())
                .collect::<Vec<_>>()
                .join(" "),
        );
        let cajas: Vec<[f32; 4]> = actual.iter().map(|p| caja(p)).collect();
        sale.push(Bloque {
            numero: nivel.and_then(|_| numero_de(&texto)),
            texto,
            caja: union(&cajas),
            pagina: actual[0].pagina,
            nivel,
            renglones: actual.iter().map(|p| (*p).clone()).collect(),
        });
        actual.clear();
    };
    for r in piezas {
        let n = nivel_de(r, cuerpo);
        let nuevo = match actual.last() {
            None => true,
            Some(_) if n != nivel => true,
            Some(u) if r.pagina != u.pagina => true,
            // Un titulo numerado nuevo, aunque vaya pegado al anterior.
            Some(_) if n.is_some() && numero_de(&r.texto).is_some() => true,
            Some(u) => {
                let (rc, uc) = (caja(r), caja(u));
                let letra = r.caja[3].max(u.caja[3]).max(1e-9);
                let hueco = rc[1] - uc[3];
                let subio = rc[1] < uc[1] - 0.5 * letra;
                let solapa = rc[0] <= uc[2] + letra && rc[2] >= uc[0] - letra;
                let otra_letra = (r.caja[3] - u.caja[3]).abs() > 0.25 * letra;
                let x1 = actual
                    .iter()
                    .map(|p| p.caja[0] + p.caja[2])
                    .fold(f32::MIN, f32::max);
                // El ultimo renglon de un parrafo: acaba en punto y no llega
                // al margen (o el siguiente entra sangrado).
                let fin_de_parrafo = n.is_none()
                    && u.texto.trim_end().ends_with(['.', ':', '!', '?'])
                    && (uc[2] < x1 - 2.5 * letra || rc[0] > uc[0] + 0.8 * letra);
                hueco > 0.9 * letra || subio || !solapa || otra_letra || fin_de_parrafo
            }
        };
        if nuevo {
            cerrar(&mut actual, nivel, &mut sale);
            nivel = n;
        }
        actual.push(r);
    }
    cerrar(&mut actual, nivel, &mut sale);
    sale
}

// ------------------------------------------------------------ las secciones

/// **La seccion del titulo `i`** de `b`: el y lo que va detras hasta el
/// siguiente titulo de su nivel o mayor (o el final de lo leido: entonces no
/// esta cerrada).
pub fn seccion_desde(b: &[Bloque], i: usize) -> Tramo {
    let t = &b[i];
    let Some(nivel) = t.nivel else {
        return Tramo::nuevo(vec![t.clone()], "el párrafo");
    };
    let mut j = i + 1;
    while j < b.len() && b[j].nivel.is_none_or(|n| n > nivel) {
        j += 1;
    }
    let corto: String = t.texto.chars().take(80).collect();
    Tramo {
        bloques: b[i..j].to_vec(),
        que: format!("la sección «{corto}»"),
        titulo: Some(t.texto.clone()),
        cerrado: j < b.len(),
    }
}

/// Lo que sobra delante del nombre de una seccion («la sección que se llama»).
fn sin_sobra(q: &str) -> String {
    let mut p: Vec<&str> = q.split_whitespace().collect();
    let quitar = |p: &mut Vec<&str>, set: &[&str]| {
        if p.first().is_some_and(|w| set.contains(w)) {
            p.remove(0);
        }
    };
    quitar(&mut p, &["la", "el", "los", "las", "the"]);
    quitar(
        &mut p,
        &[
            "seccion",
            "secciones",
            "apartado",
            "capitulo",
            "section",
            "chapter",
            "punto",
            "parte",
            "part",
            "tema",
            "subseccion",
            "subsection",
            "epigrafe",
            "titulo",
            "heading",
        ],
    );
    quitar(&mut p, &["numero", "number", "no", "n"]);
    if p.len() >= 3 && p[0] == "que" && p[1] == "se" && p[2] == "llama" {
        p.drain(..3);
    } else if p.len() >= 2 && p[0] == "que" && p[1] == "dice" {
        p.drain(..2);
    } else {
        quitar(
            &mut p,
            &[
                "llamada", "llamado", "titulada", "titulado", "de", "sobre", "called", "named",
                "titled", "about", "on",
            ],
        );
    }
    p.join(" ")
}

/// Las palabras normalizadas, sin signos.
fn palabras(t: &str) -> Vec<String> {
    normalizar(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect()
}

/// **El titulo de la seccion `consulta`** en `b`: por su numero («3.2»,
/// «sección 4», «capítulo IV») o por su nombre («Metodología», sin mirar
/// tildes). El indice del titulo, o `None`.
pub fn buscar_seccion(b: &[Bloque], consulta: &str) -> Option<usize> {
    let q = sin_sobra(&normalizar(consulta.trim()));
    let q = q.trim();
    if q.is_empty() {
        return None;
    }
    // Por su numero: «3.2», «3.2.», «IV».
    let num = q.strip_suffix('.').unwrap_or(q);
    let es_num = num
        .split('.')
        .all(|x| !x.is_empty() && x.chars().all(|c| c.is_ascii_digit()))
        || es_romano_min(num);
    if es_num {
        let igual = |k: &Bloque| {
            k.numero
                .as_deref()
                .is_some_and(|n| n.eq_ignore_ascii_case(num))
        };
        if let Some(i) = b.iter().position(|k| k.es_titulo() && igual(k)) {
            return Some(i);
        }
        // Un numero sin su titulo detectado (en letra normal): el renglon
        // que empieza por el.
        if let Some(i) = b.iter().position(|k| {
            k.texto.chars().count() <= 140
                && numero_de(&k.texto).is_some_and(|n| n.eq_ignore_ascii_case(num))
        }) {
            return Some(i);
        }
        if num.chars().all(|c| c.is_ascii_digit() || c == '.') {
            return None;
        }
    }
    // Por su nombre: las palabras de lo pedido que estan en el titulo.
    let qp = palabras(q);
    let mut mejor: Option<(usize, f32)> = None;
    for (i, k) in b.iter().enumerate().filter(|(_, k)| k.es_titulo()) {
        let tp = palabras(&k.texto);
        let dentro = qp.iter().filter(|w| tp.contains(w)).count();
        let s = dentro as f32 / qp.len() as f32;
        if s >= 0.6 && mejor.is_none_or(|(_, m)| s > m) {
            mejor = Some((i, s));
        }
    }
    mejor.map(|(i, _)| i)
}

/// **Lo que dice una posicion**: «mitad» 0,5, «abajo» 0,6, «arriba» 0; o un
/// numero de 0 a 1 (o de 0 a 100).
pub fn posicion(t: &str) -> Option<f32> {
    let s = normalizar(t.trim());
    if s.is_empty() {
        return None;
    }
    let numero: String = s
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == ',')
        .collect();
    if let Ok(v) = numero.replace(',', ".").parse::<f32>() {
        return Some(if v > 1.0 { v / 100.0 } else { v }.clamp(0.0, 1.0));
    }
    let w = palabras(&s);
    let hay = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    if hay(&[
        "mitad", "medio", "centro", "middle", "half", "halfway", "center", "centre",
    ]) {
        Some(0.5)
    } else if hay(&[
        "abajo", "inferior", "debajo", "final", "bottom", "lower", "end",
    ]) {
        Some(0.6)
    } else if hay(&[
        "arriba",
        "superior",
        "principio",
        "inicio",
        "comienzo",
        "top",
        "upper",
        "beginning",
        "start",
    ]) {
        Some(0.0)
    } else if hay(&["tercio", "third"]) {
        Some(0.33)
    } else if hay(&["cuarto", "quarter"]) {
        Some(0.25)
    } else {
        None
    }
}

/// «la mitad de la página», «el 40 % de la página».
fn donde(y: f32) -> String {
    if y <= 0.05 {
        "el principio de la página".into()
    } else if (y - 0.5).abs() < 0.05 {
        "la mitad de la página".into()
    } else if y >= 0.55 {
        "la parte de abajo de la página".into()
    } else {
        format!("el {} % de la página", (y * 100.0) as u32)
    }
}

/// **Lo que empieza a la altura `y`** (fraccion de la hoja) de la hoja
/// `pagina`: con [`Alcance::Seccion`], la seccion cuyo titulo esta mas
/// cerca de esa altura (de un poco por encima a un tercio de hoja por
/// debajo); si no hay ninguno, desde esa altura hasta el siguiente titulo;
/// con [`Alcance::HastaFinDePagina`], de esa altura al final de la hoja;
/// con [`Alcance::Parrafo`], el parrafo de esa altura.
pub fn por_posicion(b: &[Bloque], pagina: u32, y: f32, alcance: Alcance) -> Option<Tramo> {
    let en_hoja: Vec<usize> = (0..b.len()).filter(|k| b[*k].pagina == pagina).collect();
    let ultimo = *en_hoja.last()?;
    let dicho = donde(y);
    let desde_aqui = || {
        en_hoja
            .iter()
            .copied()
            .find(|k| (b[*k].caja[1] + b[*k].caja[3]) / 2.0 >= y - 0.02)
            .unwrap_or(ultimo)
    };
    match alcance {
        Alcance::HastaFinDePagina => {
            let i = desde_aqui();
            Some(Tramo::nuevo(
                en_hoja
                    .iter()
                    .filter(|k| **k >= i)
                    .map(|k| b[*k].clone())
                    .collect(),
                format!("desde {dicho} hasta el final de la página"),
            ))
        }
        Alcance::Parrafo => {
            let i = en_hoja
                .iter()
                .copied()
                .find(|k| b[*k].caja[3] >= y)
                .unwrap_or(ultimo);
            Some(Tramo::nuevo(
                vec![b[i].clone()],
                format!("el párrafo de {dicho}"),
            ))
        }
        Alcance::Seccion => {
            let titulo = en_hoja
                .iter()
                .copied()
                .filter(|k| b[*k].es_titulo())
                .map(|k| (k, b[k].caja[1]))
                .filter(|(_, f)| *f >= y - 0.08 && *f <= y + 0.35)
                .min_by(|a, c| {
                    let d = |f: f32| (f - y).abs() + if f < y { 0.04 } else { 0.0 };
                    d(a.1).total_cmp(&d(c.1))
                })
                .map(|(k, _)| k);
            if let Some(t) = titulo {
                let mut s = seccion_desde(b, t);
                s.que = format!("{} (la que empieza en {dicho})", s.que);
                return Some(s);
            }
            // Ningun titulo ahi: desde esa altura, hasta el siguiente titulo
            // del nivel que manda (o cualquiera).
            let i = desde_aqui();
            let manda = (0..=i)
                .rev()
                .find(|k| b[*k].es_titulo())
                .and_then(|k| b[k].nivel);
            let mut j = i;
            while j < b.len()
                && (j == i
                    || !b[j].es_titulo()
                    || manda.is_some_and(|m| b[j].nivel.is_some_and(|n| n > m)))
            {
                if manda.is_none() && b[j].pagina != pagina {
                    break;
                }
                j += 1;
            }
            Some(Tramo {
                bloques: b[i..j].to_vec(),
                que: format!(
                    "desde {dicho}{}",
                    if manda.is_none() {
                        " hasta el final de la página"
                    } else {
                        " hasta la sección siguiente"
                    }
                ),
                titulo: None,
                cerrado: j < b.len() || manda.is_none(),
            })
        }
    }
}

/// **El parrafo `n`** de la hoja `pagina` (1 el primero, -1 el ultimo), sin
/// contar los titulos.
pub fn parrafo(b: &[Bloque], pagina: u32, n: i32) -> Option<Tramo> {
    let ps: Vec<&Bloque> = b
        .iter()
        .filter(|k| k.pagina == pagina && !k.es_titulo())
        .collect();
    let p = if n > 0 {
        ps.get(n as usize - 1)
    } else {
        ps.len()
            .checked_sub(n.unsigned_abs() as usize)
            .and_then(|i| ps.get(i))
    }?;
    let dicho = match n {
        1 => "el primer párrafo".to_string(),
        -1 => "el último párrafo".to_string(),
        _ => format!("el párrafo {n}"),
    };
    Some(Tramo::nuevo(
        vec![(*p).clone()],
        format!("{dicho} de la página {pagina}"),
    ))
}

/// **Los bloques dichos por su id** («B3», «B3-B5», «B2, B7»).
pub fn de_bloques(b: &[Bloque], dicho: &str) -> Option<Tramo> {
    let mut v: Vec<Bloque> = Vec::new();
    for parte in dicho.split([',', ' ']).filter(|p| !p.trim().is_empty()) {
        let parte = parte.trim().trim_start_matches(['B', 'b']);
        let (a, z) = match parte.split_once('-') {
            Some((a, z)) => (a, z.trim_start_matches(['B', 'b'])),
            None => (parte, parte),
        };
        let (Ok(a), Ok(z)) = (a.parse::<usize>(), z.parse::<usize>()) else {
            continue;
        };
        for k in a.max(1)..=z.min(b.len()) {
            v.push(b[k - 1].clone());
        }
    }
    (!v.is_empty()).then(|| Tramo::nuevo(v, format!("los bloques {}", dicho.trim())))
}

// ------------------------------------------------------------ decirlo

/// **El texto de `t`**: los titulos con «## » y los parrafos separados por
/// una linea; con `con_paginas`, «[pág. N]».
pub fn texto(t: &Tramo, con_paginas: bool) -> String {
    let mut s = String::new();
    let mut pagina = 0;
    for b in &t.bloques {
        if con_paginas && b.pagina != pagina {
            if !s.is_empty() {
                s.push('\n');
            }
            s.push_str(&format!("[pág. {}]\n", b.pagina));
        }
        pagina = b.pagina;
        if !s.is_empty() && !s.ends_with("]\n") {
            s.push('\n');
        }
        if let Some(n) = b.nivel {
            s.push_str(&"#".repeat(usize::from(n.clamp(1, 3)) + 1));
            s.push(' ');
        }
        s.push_str(b.texto.trim());
        s.push('\n');
    }
    s.trim().to_string()
}

/// «de la página 4 a la 5» o «página 4», o vacio.
pub fn paginas_dichas(t: &Tramo) -> String {
    match t.paginas() {
        Some((a, z)) if a == z => format!("página {a}"),
        Some((a, z)) => format!("de la página {a} a la {z}"),
        None => String::new(),
    }
}

/// **La estructura para el modelo**: un bloque por linea con su id («B3»),
/// si es titulo (y su nivel), la pagina, su caja en fracciones de la hoja y
/// el principio de su texto.
pub fn dicha(b: &[Bloque], max: usize) -> String {
    let mut s = String::from(
        "Bloques en orden de lectura (id, tipo, página, caja [x0, y0, x1, y1] en fracciones de la hoja, texto):\n",
    );
    for (k, bl) in b.iter().take(max).enumerate() {
        let tipo = match bl.nivel {
            Some(n) => format!("título h{n}"),
            None => "párrafo".into(),
        };
        let c = bl.caja;
        let corto = if bl.es_titulo() { 100 } else { 70 };
        let t: String = bl.texto.replace('\n', " ").chars().take(corto).collect();
        let mas = if !bl.es_titulo() && bl.texto.chars().count() > 70 {
            format!("…» ({} letras)", bl.texto.chars().count())
        } else {
            "»".into()
        };
        s.push_str(&format!(
            "B{} {tipo} pág. {} [{:.2}, {:.2}, {:.2}, {:.2}] «{t}{mas}\n",
            k + 1,
            bl.pagina,
            c[0],
            c[1],
            c[2],
            c[3]
        ));
    }
    if b.len() > max {
        s.push_str(&format!("[… {} bloques más]\n", b.len() - max));
    }
    if b.is_empty() {
        s.push_str("(sin texto)\n");
    }
    s.trim_end().to_string()
}

/// **Si lo pedido es solo un trozo** (una seccion, un parrafo, lo marcado,
/// lo seleccionado, lo que se ve, desde la mitad): entonces no es
/// «traducir la pagina» entera.
pub fn pide_un_trozo(pedido: &str) -> bool {
    let w = palabras(pedido);
    let hay = |l: &[&str]| w.iter().any(|x| l.contains(&x.as_str()));
    let empieza = |l: &[&str]| w.iter().any(|x| l.iter().any(|p| x.starts_with(p)));
    let n = normalizar(pedido);
    hay(&[
        "rectangulo",
        "recuadro",
        "marco",
        "circulo",
        "elipse",
        "ovalo",
        "rombo",
        "marcador",
        "fosforito",
        "marque",
        "marcado",
        "marcada",
        "rectangle",
        "box",
        "circle",
        "ellipse",
        "frame",
        "circled",
        "drew",
        "drawn",
        "marked",
    ]) || empieza(&[
        "subray",
        "resalt",
        "encerr",
        "rode",
        "dibuj",
        "underlin",
        "highlight",
    ]) || hay(&[
        "seccion",
        "apartado",
        "capitulo",
        "subseccion",
        "epigrafe",
        "section",
        "chapter",
        "subsection",
    ]) || hay(&[
        "seleccion",
        "seleccionado",
        "seleccionada",
        "selection",
        "selected",
    ]) || hay(&["parrafo", "paragraph"])
        || hay(&["mitad", "half", "middle"])
        || n.contains("lo que veo")
        || n.contains("lo que estoy viendo")
        || n.contains("lo que se ve")
        || n.contains("what i see")
        || n.contains("on the screen")
}

#[cfg(test)]
mod pruebas {
    //! Las de `SeccionesTest.kt` que no piden un visor: un PDF de dos hojas
    //! hecho a mano, con sus renglones.
    use super::*;

    fn r(t: &str, pagina: u32, y: f32, tam: f32, negrita: bool) -> Pieza {
        let alto = tam / 1000.0;
        Pieza {
            texto: t.into(),
            pagina,
            caja: [0.1, y, 0.8, alto],
            tam,
            negrita,
            letras: Vec::new(),
        }
    }

    /// Dos hojas: un titulo, «1 Introducción», su parrafo, «2 Métodos» a la
    /// mitad de la primera, «2.1 Datos», su parrafo que cruza a la segunda,
    /// y «3 Resultados» en la segunda.
    fn documento() -> Vec<Pieza> {
        let c = 12.0;
        let l = 0.014;
        vec![
            r("Estudio de suelos en Juliaca", 1, 0.05, 22.0, true),
            r("1 Introducción", 1, 0.12, 15.0, true),
            r(
                "El terreno de la obra es una llanura de arcillas",
                1,
                0.12 + 0.03,
                c,
                false,
            ),
            r(
                "blandas con el nivel freático muy alto.",
                1,
                0.15 + l,
                c,
                false,
            ),
            r("2 Métodos", 1, 0.5, 15.0, true),
            r(
                "Se hicieron seis calicatas y dos sondeos con",
                1,
                0.53,
                c,
                false,
            ),
            r("ensayos de penetración estándar.", 1, 0.53 + l, c, false),
            r("2.1 Datos", 1, 0.62, 13.5, true),
            r(
                "Las muestras se llevaron al laboratorio de la",
                1,
                0.65,
                c,
                false,
            ),
            r(
                "universidad y se ensayaron en una semana",
                1,
                0.65 + l,
                c,
                false,
            ),
            r(
                "con los resultados que siguen en la tabla.",
                2,
                0.05,
                c,
                false,
            ),
            r("3 Resultados", 2, 0.2, 15.0, true),
            r("La capacidad portante es de 0,8 kg/cm2.", 2, 0.23, c, false),
        ]
    }

    #[test]
    fn los_titulos_por_su_numero_y_su_letra() {
        assert_eq!(numero_de("3.2 Métodos").as_deref(), Some("3.2"));
        assert_eq!(numero_de("IV. Resultados").as_deref(), Some("IV"));
        assert_eq!(numero_de("Capítulo 4 La obra").as_deref(), Some("4"));
        assert_eq!(numero_de("Anexo B planos").as_deref(), Some("B"));
        assert_eq!(numero_de("La obra empezó en 2020"), None);
        let b = estructura(&documento());
        let titulos: Vec<(&str, Option<u8>)> = b
            .iter()
            .filter(|k| k.es_titulo())
            .map(|k| (k.texto.as_str(), k.nivel))
            .collect();
        assert_eq!(
            titulos,
            [
                ("Estudio de suelos en Juliaca", Some(1)),
                ("1 Introducción", Some(1)),
                ("2 Métodos", Some(1)),
                ("2.1 Datos", Some(2)),
                ("3 Resultados", Some(1)),
            ]
        );
        // Los renglones de un parrafo van juntos.
        assert!(b.iter().any(|k| k.texto
            == "El terreno de la obra es una llanura de arcillas blandas con el nivel freático muy alto."));
        // Un pie no es un titulo.
        let pie = r("Figura 3 El corte", 1, 0.3, 12.0, true);
        assert_eq!(nivel_de(&pie, 12.0), None);
    }

    #[test]
    fn la_seccion_hasta_la_siguiente_de_su_nivel_aunque_cruce_paginas() {
        let b = estructura(&documento());
        let i = buscar_seccion(&b, "la sección 2").expect("la 2");
        let s = seccion_desde(&b, i);
        assert_eq!(s.titulo.as_deref(), Some("2 Métodos"));
        let t = texto(&s, true);
        assert!(t.contains("## 2 Métodos"), "{t}");
        assert!(t.contains("### 2.1 Datos"), "{t}");
        assert!(t.contains("con los resultados que siguen"), "{t}");
        assert!(!t.contains("Resultados\n"), "{t}");
        assert!(t.contains("[pág. 2]"), "{t}");
        assert_eq!(paginas_dichas(&s), "de la página 1 a la 2");
        assert!(s.cerrado);
        // Por su nombre, sin tildes; y la subseccion por su numero.
        assert_eq!(buscar_seccion(&b, "metodos"), Some(i));
        let d = buscar_seccion(&b, "2.1").unwrap();
        assert_eq!(b[d].texto, "2.1 Datos");
        assert_eq!(buscar_seccion(&b, "la sección 9"), None);
        // La ultima no se cierra: puede seguir en hojas sin leer.
        let ultima = buscar_seccion(&b, "resultados").unwrap();
        assert!(!seccion_desde(&b, ultima).cerrado);
    }

    #[test]
    fn lo_que_empieza_a_media_pagina_y_el_parrafo_n() {
        let b = estructura(&documento());
        assert_eq!(posicion("desde la mitad"), Some(0.5));
        assert_eq!(posicion("40 %"), Some(0.4));
        assert_eq!(posicion("la de abajo"), Some(0.6));
        let s = por_posicion(&b, 1, 0.5, Alcance::Seccion).unwrap();
        assert_eq!(s.titulo.as_deref(), Some("2 Métodos"));
        let h = por_posicion(&b, 1, 0.5, Alcance::HastaFinDePagina).unwrap();
        assert!(h.bloques.iter().all(|k| k.pagina == 1));
        assert_eq!(h.bloques[0].texto, "2 Métodos");
        let p = parrafo(&b, 1, 1).unwrap();
        assert!(p.bloques[0].texto.starts_with("El terreno"));
        let u = parrafo(&b, 2, -1).unwrap();
        assert!(u.bloques[0].texto.starts_with("La capacidad"));
        assert!(parrafo(&b, 1, 9).is_none());
        let ids = de_bloques(&b, "B1-B2").unwrap();
        assert_eq!(ids.bloques.len(), 2);
        let d = dicha(&b, 140);
        assert!(d.contains("B1 título h1 pág. 1"), "{d}");
    }

    #[test]
    fn pedir_un_trozo_no_es_traducir_la_pagina() {
        for q in [
            "tradúceme esta sección",
            "translate this section",
            "tradúceme desde la mitad",
            "traduce el segundo párrafo",
            "traduce lo que subrayé",
            "translate the highlighted part",
            "traduce lo seleccionado",
        ] {
            assert!(pide_un_trozo(q), "{q}");
        }
        for q in [
            "tradúceme esta página",
            "translate this page",
            "traduce esto",
        ] {
            assert!(!pide_un_trozo(q), "{q}");
        }
    }
}
