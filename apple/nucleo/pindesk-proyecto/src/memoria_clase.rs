//! **La memoria de una clase o reunion grabada** (12-nov-2026, puerto de
//! `guardados/MemoriaDeLaClase.kt` y `ApuntesEnPdf.kt` de Android v0.206,
//! commits fe3a42a8 y 6d7eaf69). El usuario: «una capa de memoria como los
//! sistemas que contestan preguntas sobre videos largos».
//!
//! De la transcripcion con sus minutos (`[m:ss] …`, la de siempre) sale un
//! **resumen por niveles**, cada uno con sus minutos:
//!
//! 1. **Tramos** de unos [`TRAMO_MS`] (o [`TRAMO_LETRAS`] letras), sin
//!    partir un parrafo: titulo, resumen y puntos con su minuto.
//! 2. **Secciones** de [`TRAMOS_POR_SECCION`] tramos seguidos, hechas con
//!    los resumenes de sus tramos.
//! 3. **La clase entera**, hecha con las secciones.
//!
//! **Por partes y sin repetir** ([`pendientes`]): cada resumen guarda la
//! huella del texto que resumio; si la transcripcion cambia, solo se rehace
//! lo que cambio y lo de encima. Cada paso se guarda en cuanto llega
//! ([`construir`]): sin red a la mitad, lo hecho queda.
//!
//! **Preguntar** ([`pedido_de_pregunta`]): la memoria y la transcripcion
//! (con `cache_control`, para que la segunda pregunta lea de la cache de
//! Claude) y la pregunta al final; la respuesta cita los minutos `[m:ss]`
//! ([`minutos_de`]).
//!
//! **Los apuntes** ([`apuntes_html`]): el resumen de la clase con sus puntos
//! y cada seccion con su tramo de minutos, su captura de la clase y sus
//! puntos, en HTML para papel (la app lo pasa a PDF).
//!
//! Todo va por el servidor de PinDesk (`POST /v1/memoria`, su propio cupo;
//! la clave esta alli). Logica pura: las pruebas usan un Claude de mentira.
//! Los mismos JSON que Android (`version: 1`).

use serde_json::{Value, json};

pub const VERSION: i64 = 1;
pub const TRAMO_MS: i64 = 6 * 60_000;
pub const TRAMO_LETRAS: usize = 9_000;
pub const TRAMOS_POR_SECCION: usize = 4;
/// Hasta tantas letras de transcripcion van enteras al preguntar; mas, solo
/// los tramos que vienen a cuento.
pub const LETRAS_AL_PREGUNTAR: usize = 500_000;
pub const TOKENS_RESUMEN: u32 = 1_500;
pub const TOKENS_RESPUESTA: u32 = 1_500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Linea {
    pub ms: i64,
    pub texto: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Punto {
    pub ms: i64,
    pub texto: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resumen {
    pub desde_ms: i64,
    pub hasta_ms: i64,
    pub titulo: String,
    pub resumen: String,
    pub puntos: Vec<Punto>,
    pub huella: String,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Memoria {
    pub tramos: Vec<Resumen>,
    pub secciones: Vec<Resumen>,
    pub clase: Option<Resumen>,
}

impl Memoria {
    pub fn vacia(&self) -> bool {
        self.tramos.is_empty() && self.clase.is_none()
    }
}

// ---------------------------------------------------------------------------
// Los minutos

/// `1:23`, `12:05`, `1:02:09` (como `Transcriptor.marcaDeTiempo`).
pub fn marca(ms: i64) -> String {
    let s = ms.max(0) / 1000;
    let (h, m, seg) = (s / 3600, (s % 3600) / 60, s % 60);
    if h > 0 {
        format!("{h}:{m:02}:{seg:02}")
    } else {
        format!("{m}:{seg:02}")
    }
}

/// `12:34` o `1:02:09` → milisegundos.
pub fn leer_minuto(t: &str) -> Option<i64> {
    let p: Vec<i64> = t
        .trim()
        .split(':')
        .map(|x| {
            (!x.is_empty() && x.bytes().all(|b| b.is_ascii_digit()))
                .then(|| x.parse().ok())
                .flatten()
        })
        .collect::<Option<_>>()?;
    match p.as_slice() {
        [m, s] if *s < 60 => Some((m * 60 + s) * 1000),
        [h, m, s] if *m < 60 && *s < 60 => Some((h * 3600 + m * 60 + s) * 1000),
        _ => None,
    }
}

/// El minuto con que empieza una linea (`[m:ss] texto`) y lo demas.
fn con_marca(l: &str) -> Option<(i64, &str)> {
    let r = l.trim_start().strip_prefix('[')?;
    let (dentro, despues) = r.split_once(']')?;
    Some((leer_minuto(dentro)?, despues.trim_start()))
}

/// **Las lineas con su minuto**; las que no lo traen, con el de la
/// anterior. Las vacias, fuera.
pub fn lineas(transcripcion: &str) -> Vec<Linea> {
    let mut ultimo = 0;
    transcripcion
        .lines()
        .filter_map(|l| {
            let (ms, t) = match con_marca(l) {
                Some((ms, t)) => (ms, t),
                None => (ultimo, l),
            };
            let t = t.trim();
            if t.is_empty() {
                return None;
            }
            ultimo = ms;
            Some(Linea {
                ms,
                texto: t.to_string(),
            })
        })
        .collect()
}

/// **Los tramos**: seguidos, de hasta [`TRAMO_MS`] o [`TRAMO_LETRAS`] (lo
/// que llegue antes), sin partir un parrafo.
pub fn tramos(lineas: &[Linea]) -> Vec<Vec<Linea>> {
    let mut r: Vec<Vec<Linea>> = Vec::new();
    let mut actual: Vec<Linea> = Vec::new();
    let mut letras = 0;
    for l in lineas {
        if let Some(primera) = actual.first()
            && (l.ms - primera.ms >= TRAMO_MS || letras + l.texto.chars().count() > TRAMO_LETRAS)
        {
            r.push(std::mem::take(&mut actual));
            letras = 0;
        }
        letras += l.texto.chars().count();
        actual.push(l.clone());
    }
    if !actual.is_empty() {
        r.push(actual);
    }
    r
}

/// Una huella corta de un texto (FNV-1a de 64 bits, en hex).
pub fn huella(texto: &str) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in texto.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{h:016x}")
}

fn huella_de(t: &[Linea]) -> String {
    huella(
        &t.iter()
            .map(|l| format!("{} {}", l.ms, l.texto))
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

fn huella_de_hijos(h: &[Resumen]) -> String {
    huella(
        &h.iter()
            .map(|r| r.huella.as_str())
            .collect::<Vec<_>>()
            .join(","),
    )
}

// ---------------------------------------------------------------------------
// Que falta

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Paso {
    Tramo {
        i: usize,
        lineas: Vec<Linea>,
        hasta_ms: i64,
    },
    Seccion(usize),
    Clase,
}

/// Las secciones: grupos de [`TRAMOS_POR_SECCION`] tramos seguidos.
pub fn grupos(n: usize) -> Vec<std::ops::Range<usize>> {
    (0..n)
        .step_by(TRAMOS_POR_SECCION)
        .map(|i| i..(i + TRAMOS_POR_SECCION).min(n))
        .collect()
}

/// **Lo que hay que (re)hacer**, en orden: los tramos cambiados o nuevos;
/// luego, si algo cambio, sus secciones y la clase.
pub fn pendientes(m: &Memoria, lineas: &[Linea], duracion_ms: i64) -> Vec<Paso> {
    let ts = tramos(lineas);
    let mut pasos = Vec::new();
    for (i, t) in ts.iter().enumerate() {
        let hasta = ts
            .get(i + 1)
            .and_then(|s| s.first())
            .map_or_else(|| duracion_ms.max(t.last().map_or(0, |l| l.ms)), |l| l.ms);
        if m.tramos.get(i).map(|r| r.huella.as_str()) != Some(huella_de(t).as_str()) {
            pasos.push(Paso::Tramo {
                i,
                lineas: t.clone(),
                hasta_ms: hasta,
            });
        }
    }
    let g = grupos(ts.len());
    let nuevos: Vec<usize> = pasos
        .iter()
        .filter_map(|p| match p {
            Paso::Tramo { i, .. } => Some(*i),
            _ => None,
        })
        .collect();
    let ultimo = g.last().map(|r| r.end);
    for (j, r) in g.iter().enumerate() {
        if r.clone().any(|i| nuevos.contains(&i))
            || m.secciones.get(j).is_none()
            || (m.tramos.len() != ts.len() && Some(r.end) == ultimo)
        {
            pasos.push(Paso::Seccion(j));
        }
    }
    if (!pasos.is_empty() || m.clase.is_none() || m.secciones.len() != g.len()) && !ts.is_empty() {
        pasos.push(Paso::Clase);
    }
    pasos.dedup();
    pasos
}

// ---------------------------------------------------------------------------
// Lo que se pide

const FORMATO: &str = "Contesta SOLO con un objeto JSON, sin Markdown: \
{\"titulo\": \"5-8 palabras\", \"resumen\": \"3-6 frases\", \"puntos\": [{\"min\": \"m:ss\", \"texto\": \"una idea concreta\"}]}. \
De 3 a 8 puntos, cada uno con el minuto exacto (de los que aparecen) donde se dice; definiciones, formulas, ejemplos, \
fechas, tareas y avisos de examen primero. En el idioma de la clase. Sin inventar nada que no se diga.";

fn sistema(titulo: &str) -> String {
    format!("Resumes una clase o reunion grabada («{titulo}») para estudiarla despues. {FORMATO}")
}

fn lineas_con_minutos(l: &[Linea]) -> String {
    l.iter()
        .map(|l| format!("[{}] {}", marca(l.ms), l.texto))
        .collect::<Vec<_>>()
        .join("\n")
}

fn resumen_con_minutos(r: &Resumen) -> String {
    let mut s = format!(
        "[{}–{}] {}: {}",
        marca(r.desde_ms),
        marca(r.hasta_ms),
        r.titulo,
        r.resumen
    );
    for p in &r.puntos {
        s.push_str(&format!("\n  [{}] {}", marca(p.ms), p.texto));
    }
    s
}

fn pedido(sistema: String, texto: String, max_tokens: u32) -> Value {
    json!({
        "max_tokens": max_tokens,
        "system": sistema,
        // Resumir no necesita pensar mucho: mas barato y mas rapido.
        "output_config": {"effort": "low"},
        "messages": [{"role": "user", "content": texto}],
    })
}

pub fn pedido_de_tramo(
    titulo: &str,
    lineas: &[Linea],
    hasta_ms: i64,
    anterior: Option<&Resumen>,
) -> Value {
    let antes = anterior
        .map(|a| {
            format!(
                "Lo anterior (para seguir el hilo, no lo repitas): {}. {}\n\n",
                a.titulo, a.resumen
            )
        })
        .unwrap_or_default();
    pedido(
        sistema(titulo),
        format!(
            "{antes}El tramo {}–{} de la transcripcion:\n\n{}",
            marca(lineas.first().map_or(0, |l| l.ms)),
            marca(hasta_ms),
            lineas_con_minutos(lineas)
        ),
        TOKENS_RESUMEN,
    )
}

pub fn pedido_de_seccion(titulo: &str, hijos: &[Resumen]) -> Value {
    pedido(
        sistema(titulo),
        format!(
            "Junta estos resumenes seguidos en el de una seccion (usa sus minutos):\n\n{}",
            hijos
                .iter()
                .map(resumen_con_minutos)
                .collect::<Vec<_>>()
                .join("\n\n")
        ),
        TOKENS_RESUMEN,
    )
}

pub fn pedido_de_clase(titulo: &str, secciones: &[Resumen]) -> Value {
    pedido(
        format!(
            "{} Para la clase entera: el resumen de 5-8 frases y los 6-10 puntos mas importantes.",
            sistema(titulo)
        ),
        format!(
            "Las secciones de la clase:\n\n{}",
            secciones
                .iter()
                .map(resumen_con_minutos)
                .collect::<Vec<_>>()
                .join("\n\n")
        ),
        TOKENS_RESUMEN + 500,
    )
}

/// La memoria en texto (para preguntar, y para el asistente).
pub fn en_texto(m: &Memoria) -> String {
    let mut s = String::new();
    if let Some(c) = &m.clase {
        s.push_str("CLASE ENTERA\n");
        s.push_str(&resumen_con_minutos(c));
        s.push_str("\n\n");
    }
    let unir = |v: &[Resumen]| {
        v.iter()
            .map(resumen_con_minutos)
            .collect::<Vec<_>>()
            .join("\n\n")
    };
    if !m.secciones.is_empty() {
        s.push_str("SECCIONES\n");
        s.push_str(&unir(&m.secciones));
        s.push_str("\n\n");
    }
    if !m.tramos.is_empty() {
        s.push_str("TRAMOS\n");
        s.push_str(&unir(&m.tramos));
    }
    s.trim().to_string()
}

fn palabras(t: &str) -> std::collections::HashSet<String> {
    let llano: String = t
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' => 'a',
            'é' => 'e',
            'í' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            'ñ' => 'n',
            o => o,
        })
        .collect();
    llano
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().count() > 3)
        .map(str::to_string)
        .collect()
}

/// Los tramos que comparten mas palabras con la pregunta (y sus vecinos),
/// hasta `letras`.
fn tramos_parecidos(ts: &[Vec<Linea>], pregunta: &str, letras: usize) -> String {
    let q = palabras(pregunta);
    let mut orden: Vec<usize> = (0..ts.len()).collect();
    let cuenta = |i: usize| {
        palabras(
            &ts[i]
                .iter()
                .map(|l| l.texto.as_str())
                .collect::<Vec<_>>()
                .join(" "),
        )
        .intersection(&q)
        .count()
    };
    orden.sort_by_key(|i| std::cmp::Reverse(cuenta(*i)));
    let mut elegidos = std::collections::BTreeSet::new();
    let mut n = 0;
    for i in orden {
        for k in [Some(i), i.checked_sub(1), Some(i + 1)]
            .into_iter()
            .flatten()
        {
            if k >= ts.len() || elegidos.contains(&k) {
                continue;
            }
            let largo = lineas_con_minutos(&ts[k]).len();
            if n + largo > letras {
                continue;
            }
            elegidos.insert(k);
            n += largo;
        }
    }
    elegidos
        .into_iter()
        .map(|k| lineas_con_minutos(&ts[k]))
        .collect::<Vec<_>>()
        .join("\n\n[…]\n\n")
}

/// **La pregunta**: el bloque grande (memoria + transcripcion) con
/// `cache_control` y la pregunta aparte, al final.
pub fn pedido_de_pregunta(titulo: &str, m: &Memoria, lineas: &[Linea], pregunta: &str) -> Value {
    let todo = lineas_con_minutos(lineas);
    let enorme = todo.len() > LETRAS_AL_PREGUNTAR;
    let transcripcion = if enorme {
        tramos_parecidos(&tramos(lineas), pregunta, LETRAS_AL_PREGUNTAR)
    } else {
        todo
    };
    let memoria = en_texto(m);
    let grande = format!(
        "La memoria de la clase «{titulo}» (resumenes con minutos):\n\n{}\n\nLa transcripcion{}:\n\n{transcripcion}",
        if memoria.is_empty() {
            "(aun sin resumir)"
        } else {
            &memoria
        },
        if enorme {
            " (solo los tramos que vienen a cuento)"
        } else {
            ""
        }
    );
    json!({
        "max_tokens": TOKENS_RESPUESTA + 2_000,
        "system": "Contestas preguntas sobre una clase o reunion grabada, solo con lo que se dijo en ella. \
    Cita SIEMPRE el minuto o minutos exactos entre corchetes, como [12:34], justo despues de lo que afirmas. \
    Si no se dijo, dilo y propone el minuto mas cercano al tema. Breve: 2-6 frases o una lista corta. En el idioma de la pregunta.",
        "output_config": {"effort": "low"},
        "messages": [{"role": "user", "content": [
            {"type": "text", "text": grande, "cache_control": {"type": "ephemeral"}},
            {"type": "text", "text": format!("Pregunta: {pregunta}")},
        ]}],
    })
}

/// Los minutos citados en una respuesta (`[12:34]`, `[1:02:09]`,
/// `[12:34–15:00]`), en orden y sin repetir.
pub fn minutos_de(texto: &str) -> Vec<i64> {
    let mut v = Vec::new();
    let mut resto = texto;
    while let Some(i) = resto.find('[') {
        resto = &resto[i + 1..];
        let Some(j) = resto.find(']') else { break };
        let dentro = &resto[..j];
        let primero = dentro.split(['–', '-']).next().unwrap_or("");
        if let Some(ms) = leer_minuto(primero)
            && !v.contains(&ms)
        {
            v.push(ms);
        }
        resto = &resto[j + 1..];
    }
    v
}

// ---------------------------------------------------------------------------
// Lo que vuelve

/// El texto de una respuesta de `/v1/messages` (los bloques de texto).
pub fn texto_de(respuesta: &str) -> String {
    serde_json::from_str::<Value>(respuesta)
        .ok()
        .and_then(|v| v.get("content").and_then(Value::as_array).cloned())
        .map(|c| {
            c.iter()
                .filter(|b| b.get("type").and_then(Value::as_str) == Some("text"))
                .filter_map(|b| b.get("text").and_then(Value::as_str))
                .collect::<String>()
        })
        .unwrap_or_default()
}

/// **El resumen que devolvio el modelo** (JSON, aunque venga con ```json
/// alrededor o con texto de mas).
pub fn leer_resumen(texto: &str, desde_ms: i64, hasta_ms: i64, huella: &str) -> Option<Resumen> {
    let (i, j) = (texto.find('{')?, texto.rfind('}')?);
    if j <= i {
        return None;
    }
    let o: Value = serde_json::from_str(&texto[i..=j]).ok()?;
    let s = |k: &str| {
        o.get(k)
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string()
    };
    let puntos: Vec<Punto> = o
        .get("puntos")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|p| {
            let t = p.get("texto").and_then(Value::as_str)?.trim();
            if t.is_empty() {
                return None;
            }
            let ms = p
                .get("min")
                .and_then(Value::as_str)
                .and_then(leer_minuto)
                .unwrap_or(desde_ms);
            Some(Punto {
                ms: ms.clamp(desde_ms, desde_ms.max(hasta_ms)),
                texto: t.chars().take(400).collect(),
            })
        })
        .take(12)
        .collect();
    let resumen = s("resumen");
    if resumen.is_empty() && puntos.is_empty() {
        return None;
    }
    let titulo = s("titulo");
    Some(Resumen {
        desde_ms,
        hasta_ms,
        titulo: if titulo.is_empty() {
            marca(desde_ms)
        } else {
            titulo.chars().take(120).collect()
        },
        resumen: resumen.chars().take(2_000).collect(),
        puntos,
        huella: huella.to_string(),
    })
}

// ---------------------------------------------------------------------------
// Hacerla

/// Como acabo [`construir`]. `sin_red`: se quedo a medias por la red o el
/// servidor (se puede reintentar).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fin {
    pub memoria: Memoria,
    pub hechos: usize,
    pub faltan: usize,
    pub sin_red: bool,
    pub error: Option<String>,
}

/// Lo que dice quien contesta: el texto, o el fallo y si se puede
/// reintentar (`definitivo`: la funcion cerrada, sin sesion).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fallo {
    pub mensaje: String,
    pub definitivo: bool,
}

/// **Hace lo que falta**, paso a paso. `preguntar`: el `/v1/memoria` del
/// servidor (el texto de la respuesta); `guardar`: despues de cada paso;
/// `al_avance`: (hechos, total).
#[allow(clippy::too_many_arguments)]
pub fn construir(
    titulo: &str,
    m0: &Memoria,
    lineas: &[Linea],
    duracion_ms: i64,
    preguntar: &mut dyn FnMut(&Value) -> Result<String, Fallo>,
    guardar: &mut dyn FnMut(&Memoria),
    al_avance: &mut dyn FnMut(usize, usize),
    parar: &dyn Fn() -> bool,
) -> Fin {
    let ts = tramos(lineas);
    let pasos = pendientes(m0, lineas, duracion_ms);
    // Lo que sobra (la transcripcion se acorto) fuera desde ya.
    let mut m = m0.clone();
    m.tramos.truncate(ts.len());
    m.secciones.truncate(grupos(ts.len()).len());
    let mut hechos = 0;
    for p in &pasos {
        if parar() {
            return Fin {
                memoria: m,
                hechos,
                faltan: pasos.len() - hechos,
                sin_red: true,
                error: None,
            };
        }
        al_avance(hechos, pasos.len());
        let (cuerpo, desde, hasta, h) = match p {
            Paso::Tramo {
                i,
                lineas,
                hasta_ms,
            } => (
                pedido_de_tramo(
                    titulo,
                    lineas,
                    *hasta_ms,
                    i.checked_sub(1).and_then(|k| m.tramos.get(k)),
                ),
                lineas.first().map_or(0, |l| l.ms),
                *hasta_ms,
                huella_de(lineas),
            ),
            Paso::Seccion(j) => {
                let hijos: Vec<Resumen> = grupos(ts.len())[*j]
                    .clone()
                    .filter_map(|k| m.tramos.get(k).cloned())
                    .collect();
                let (Some(a), Some(b)) = (hijos.first(), hijos.last()) else {
                    hechos += 1;
                    continue;
                };
                (
                    pedido_de_seccion(titulo, &hijos),
                    a.desde_ms,
                    b.hasta_ms,
                    huella_de_hijos(&hijos),
                )
            }
            Paso::Clase => {
                let (Some(a), Some(b)) = (m.secciones.first(), m.secciones.last()) else {
                    hechos += 1;
                    continue;
                };
                (
                    pedido_de_clase(titulo, &m.secciones),
                    a.desde_ms,
                    b.hasta_ms,
                    huella_de_hijos(&m.secciones),
                )
            }
        };
        let texto = match preguntar(&cuerpo) {
            Ok(t) => t,
            Err(e) => {
                return Fin {
                    memoria: m,
                    hechos,
                    faltan: pasos.len() - hechos,
                    sin_red: !e.definitivo,
                    error: Some(e.mensaje),
                };
            }
        };
        // Sin un JSON que se entienda, un resumen minimo con el texto: mejor
        // que repetirlo sin fin.
        let r = leer_resumen(&texto, desde, hasta, &h).unwrap_or_else(|| Resumen {
            desde_ms: desde,
            hasta_ms: hasta,
            titulo: marca(desde),
            resumen: texto.trim().chars().take(1_500).collect(),
            puntos: Vec::new(),
            huella: h.clone(),
        });
        let poner = |v: &mut Vec<Resumen>, k: usize, r: Resumen| {
            while v.len() <= k {
                v.push(r.clone());
            }
            v[k] = r;
        };
        match p {
            Paso::Tramo { i, .. } => poner(&mut m.tramos, *i, r),
            Paso::Seccion(j) => poner(&mut m.secciones, *j, r),
            Paso::Clase => m.clase = Some(r),
        }
        guardar(&m);
        hechos += 1;
    }
    al_avance(hechos, pasos.len());
    Fin {
        memoria: m,
        hechos,
        faltan: 0,
        sin_red: false,
        error: None,
    }
}

// ---------------------------------------------------------------------------
// Guardarla (el mismo JSON que Android)

fn resumen_a_json(r: &Resumen) -> Value {
    json!({
        "desde": r.desde_ms, "hasta": r.hasta_ms, "titulo": r.titulo, "resumen": r.resumen, "huella": r.huella,
        "puntos": r.puntos.iter().map(|p| json!({"ms": p.ms, "texto": p.texto})).collect::<Vec<_>>(),
    })
}

fn resumen_de(v: &Value) -> Option<Resumen> {
    let s = |k: &str| v.get(k).and_then(Value::as_str).unwrap_or("").to_string();
    Some(Resumen {
        desde_ms: v.get("desde")?.as_i64()?,
        hasta_ms: v.get("hasta")?.as_i64()?,
        titulo: s("titulo"),
        resumen: s("resumen"),
        puntos: v
            .get("puntos")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|p| {
                Some(Punto {
                    ms: p.get("ms")?.as_i64()?,
                    texto: p
                        .get("texto")
                        .and_then(Value::as_str)
                        .unwrap_or("")
                        .to_string(),
                })
            })
            .collect(),
        huella: s("huella"),
    })
}

pub fn a_json(m: &Memoria) -> String {
    let mut v = json!({
        "version": VERSION,
        "tramos": m.tramos.iter().map(resumen_a_json).collect::<Vec<_>>(),
        "secciones": m.secciones.iter().map(resumen_a_json).collect::<Vec<_>>(),
    });
    if let Some(c) = &m.clase {
        v["clase"] = resumen_a_json(c);
    }
    v.to_string()
}

pub fn de_json(s: &str) -> Memoria {
    let Ok(v) = serde_json::from_str::<Value>(s) else {
        return Memoria::default();
    };
    if v.get("version").and_then(Value::as_i64) != Some(VERSION) {
        return Memoria::default();
    }
    let lista = |k: &str| -> Vec<Resumen> {
        v.get(k)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(resumen_de)
            .collect()
    };
    Memoria {
        tramos: lista("tramos"),
        secciones: lista("secciones"),
        clase: v.get("clase").and_then(resumen_de),
    }
}

// ---------------------------------------------------------------------------
// Los apuntes

fn escapar(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// La captura de la clase mas cerca del centro de `[desde, hasta]` (y
/// dentro).
pub fn captura_del_tramo<T>(capturas: &[(i64, T)], desde: i64, hasta: i64) -> Option<&T> {
    let medio = (desde + hasta) / 2;
    capturas
        .iter()
        .filter(|(ms, _)| (desde..=desde.max(hasta)).contains(ms))
        .min_by_key(|(ms, _)| (ms - medio).abs())
        .map(|(_, c)| c)
}

/// Los textos fijos de los apuntes, en el idioma del usuario.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextosApuntes {
    /// «Apuntes de la clase · 1:02:09 · hechos con PinDesk».
    pub subtitulo: String,
    /// «Resumen de la clase».
    pub resumen: String,
}

/// **Los apuntes en HTML para papel**: el titulo y la duracion, el resumen
/// de la clase con sus puntos, y cada seccion (o tramo, si aun no hay
/// secciones) con su tramo de minutos, su captura (`imagen(ms_desde,
/// ms_hasta)`: un `src` ya hecho, `data:` o `file:`) y sus puntos.
pub fn apuntes_html(
    titulo: &str,
    m: &Memoria,
    textos: &TextosApuntes,
    imagen: &dyn Fn(i64, i64) -> Option<String>,
) -> String {
    let puntos = |v: &[Punto]| {
        v.iter()
            .map(|p| {
                format!(
                    "<li><span class=\"min\">[{}]</span> {}</li>",
                    marca(p.ms),
                    escapar(&p.texto)
                )
            })
            .collect::<String>()
    };
    let mut s = String::from(
        "<!doctype html><html><head><meta charset=\"utf-8\"><style>\
@page { margin: 18mm } body { font-family: 'Segoe UI', Arial, sans-serif; color: #1c1c22; font-size: 10.5pt; line-height: 1.45 }\
h1 { font-size: 20pt; margin: 0 0 2pt } .sub, .tramo { color: #6e6e7a; font-size: 9.5pt } h2 { font-size: 14pt; margin: 14pt 0 4pt }\
h3 { font-size: 12.5pt; margin: 14pt 0 0 } .tramo { color: #1e5ac8; font-weight: 600; margin-bottom: 4pt }\
ul { padding-left: 0; list-style: none } li { margin: 3pt 0 } .min { color: #1e5ac8; font-weight: 600; margin-right: 6pt }\
img { display: block; max-width: 100%; max-height: 300px; margin: 6pt auto; border-radius: 4px } .seccion { page-break-inside: avoid }\
</style></head><body>",
    );
    s.push_str(&format!(
        "<h1>{}</h1><div class=\"sub\">{}</div>",
        escapar(titulo),
        escapar(&textos.subtitulo)
    ));
    if let Some(c) = &m.clase {
        s.push_str(&format!(
            "<h2>{}</h2><p>{}</p><ul>{}</ul>",
            escapar(&textos.resumen),
            escapar(&c.resumen),
            puntos(&c.puntos)
        ));
    }
    let partes = if m.secciones.is_empty() {
        &m.tramos
    } else {
        &m.secciones
    };
    for p in partes {
        s.push_str(&format!(
            "<div class=\"seccion\"><h3>{}</h3><div class=\"tramo\">{} – {}</div>",
            escapar(&p.titulo),
            marca(p.desde_ms),
            marca(p.hasta_ms)
        ));
        if let Some(src) = imagen(p.desde_ms, p.hasta_ms) {
            s.push_str(&format!("<img src=\"{}\">", escapar(&src)));
        }
        s.push_str(&format!(
            "<p>{}</p><ul>{}</ul></div>",
            escapar(&p.resumen),
            puntos(&p.puntos)
        ));
    }
    s.push_str("</body></html>");
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn transcripcion(minutos: i64) -> String {
        (0..minutos)
            .map(|m| {
                format!(
                    "[{}] En el minuto {m} se explica el tema {}.",
                    marca(m * 60_000),
                    m / 6
                )
            })
            .collect::<Vec<_>>()
            .join("\n\n")
    }

    #[test]
    fn los_minutos_van_y_vuelven() {
        assert_eq!(marca(83_000), "1:23");
        assert_eq!(marca(3_729_000), "1:02:09");
        assert_eq!(leer_minuto("1:23"), Some(83_000));
        assert_eq!(leer_minuto("1:02:09"), Some(3_729_000));
        assert_eq!(leer_minuto("1:75"), None);
        assert_eq!(leer_minuto("a:b"), None);
        assert_eq!(
            minutos_de("Se dijo en [12:34] y luego [1:02:09]; otra vez [12:34–15:00] y [nada]."),
            vec![754_000, 3_729_000]
        );
        let l = lineas("[0:05] hola\nsin marca\n\n[1:00] adios");
        assert_eq!(l.len(), 3);
        assert_eq!((l[1].ms, l[1].texto.as_str()), (5_000, "sin marca"));
    }

    #[test]
    fn los_tramos_y_lo_que_falta() {
        let l = lineas(&transcripcion(30));
        let ts = tramos(&l);
        assert_eq!(ts.len(), 5, "tramos de 6 minutos");
        assert_eq!(grupos(5), vec![0..4, 4..5]);
        let p = pendientes(&Memoria::default(), &l, 30 * 60_000);
        assert_eq!(
            p.iter().filter(|x| matches!(x, Paso::Tramo { .. })).count(),
            5
        );
        assert_eq!(
            p.iter().filter(|x| matches!(x, Paso::Seccion(_))).count(),
            2
        );
        assert_eq!(p.last(), Some(&Paso::Clase));
    }

    /// Un Claude de mentira: contesta cada pedido con un resumen JSON.
    fn claude(pedidos: &mut Vec<Value>) -> impl FnMut(&Value) -> Result<String, Fallo> + '_ {
        move |c: &Value| {
            pedidos.push(c.clone());
            Ok(r#"Aqui va: ```json {"titulo": "El tema", "resumen": "Se explica el tema.", "puntos": [{"min": "0:30", "texto": "Una idea"}]} ```"#.into())
        }
    }

    #[test]
    fn construir_hace_solo_lo_que_falta() {
        let l = lineas(&transcripcion(30));
        let mut pedidos = Vec::new();
        let mut guardados = 0;
        let fin = construir(
            "Fisica",
            &Memoria::default(),
            &l,
            30 * 60_000,
            &mut claude(&mut pedidos),
            &mut |_| guardados += 1,
            &mut |_, _| {},
            &|| false,
        );
        assert_eq!((fin.hechos, fin.faltan, fin.sin_red), (8, 0, false));
        assert_eq!(pedidos.len(), 8);
        assert_eq!(guardados, 8);
        let m = fin.memoria;
        assert_eq!((m.tramos.len(), m.secciones.len()), (5, 2));
        assert_eq!(m.clase.as_ref().unwrap().titulo, "El tema");
        assert_eq!(m.tramos[0].puntos[0].ms, 30_000);
        // Ida y vuelta por el JSON de Android, y otra vez: nada que hacer.
        let m = de_json(&a_json(&m));
        assert!(pendientes(&m, &l, 30 * 60_000).is_empty());
        // Crece la clase: el tramo nuevo, su seccion y la clase.
        let l2 = lineas(&transcripcion(37));
        let p = pendientes(&m, &l2, 37 * 60_000);
        assert!(
            p.contains(&Paso::Seccion(1)) && p.contains(&Paso::Clase),
            "{p:?}"
        );
        assert!(!p.contains(&Paso::Seccion(0)));
        // Sin red a mitad: lo hecho queda, y dice que se puede reintentar.
        let fin = construir(
            "Fisica",
            &Memoria::default(),
            &l,
            30 * 60_000,
            &mut |_| {
                Err(Fallo {
                    mensaje: "sin red".into(),
                    definitivo: false,
                })
            },
            &mut |_| {},
            &mut |_, _| {},
            &|| false,
        );
        assert!(fin.sin_red && fin.faltan == 8 && fin.error.as_deref() == Some("sin red"));
    }

    #[test]
    fn preguntar_lleva_la_cache_y_la_pregunta_al_final() {
        let l = lineas(&transcripcion(12));
        let c = pedido_de_pregunta("Fisica", &Memoria::default(), &l, "¿que dijo del examen?");
        let partes = c["messages"][0]["content"].as_array().unwrap();
        assert_eq!(partes[0]["cache_control"]["type"], "ephemeral");
        assert!(
            partes[0]["text"]
                .as_str()
                .unwrap()
                .contains("[11:00] En el minuto 11")
        );
        assert_eq!(partes[1]["text"], "Pregunta: ¿que dijo del examen?");
        assert!(c["system"].as_str().unwrap().contains("[12:34]"));
        assert_eq!(
            texto_de(
                r#"{"content":[{"type":"thinking","thinking":"x"},{"type":"text","text":"Hola [1:00]"}]}"#
            ),
            "Hola [1:00]"
        );
    }

    #[test]
    fn los_apuntes_llevan_cada_seccion_con_su_captura() {
        let r = |d: i64, h: i64, t: &str| Resumen {
            desde_ms: d,
            hasta_ms: h,
            titulo: t.into(),
            resumen: "Lo que se dijo <bien>.".into(),
            puntos: vec![Punto {
                ms: d + 1000,
                texto: "Un punto".into(),
            }],
            huella: String::new(),
        };
        let m = Memoria {
            tramos: vec![r(0, 60_000, "T1")],
            secciones: vec![
                r(0, 360_000, "Seccion uno"),
                r(360_000, 720_000, "Seccion dos"),
            ],
            clase: Some(r(0, 720_000, "Clase")),
        };
        let capturas = vec![(200_000, "a.jpg"), (500_000, "b.jpg"), (900_000, "c.jpg")];
        assert_eq!(
            captura_del_tramo(&capturas, 360_000, 720_000),
            Some(&"b.jpg")
        );
        assert_eq!(captura_del_tramo(&capturas, 0, 100_000), None);
        let textos = TextosApuntes {
            subtitulo: "Apuntes de la clase · 12:00".into(),
            resumen: "Resumen de la clase".into(),
        };
        let h = apuntes_html("Física", &m, &textos, &|d, h| {
            captura_del_tramo(&capturas, d, h).map(|f| format!("file:///{f}"))
        });
        assert!(h.contains("<h1>Física</h1>") && h.contains("Resumen de la clase"));
        assert!(h.contains("Seccion dos") && h.contains("6:00 – 12:00"));
        assert!(h.contains("file:///b.jpg") && !h.contains("c.jpg"));
        assert!(h.contains("[0:01]") && h.contains("&lt;bien&gt;"));
        assert!(!h.contains(">T1<"), "con secciones, no van los tramos");
    }
}
