//! **Cada palabra dicha, con su tiempo** (Android `17eb6e82`,
//! `guardados/Palabras.kt` y `AlinearPalabras.kt`).
//!
//! - [`Palabra`]: de que milisegundo del audio a cual, que se dijo y cuanta
//!   seguridad tenia el motor. Vosk da el tiempo de cada palabra de verdad
//!   ([`de_vosk`]); a lo de Whisper, Qwen3-ASR o el servidor se le pone
//!   **casandolo con una pasada de Vosk** ([`alinear`], Needleman-Wunsch
//!   sobre palabras normalizadas) o, si no la hay, repartiendo el tiempo de
//!   su tanda (y entonces son *aproximadas*).
//! - [`Guardadas`]: lo que se guarda al lado del audio,
//!   `<audio>.palabras.json`, compacto y leido con manga ancha; el formato es
//!   el del movil (`{"v":1,"aprox":false,"motor":"vosk","palabras":[[desde,
//!   hasta,"texto",conf],…]}`), para que viaje igual.
//! - [`indice_en`]: que palabra suena en un milisegundo (busqueda binaria),
//!   para encenderla al sonar.
//!
//! Las pruebas son las de Android (`PalabrasTest`, `AlinearPalabrasTest`).

use std::path::{Path, PathBuf};

use crate::tiempos::Segmento;

/// **Una palabra dicha, con su tiempo.**
#[derive(Debug, Clone, PartialEq)]
pub struct Palabra {
    pub desde_ms: i64,
    pub hasta_ms: i64,
    pub texto: String,
    /// De 0 a 1; `None` si el motor no lo dice o el tiempo es repartido.
    pub conf: Option<f32>,
}

impl Palabra {
    pub fn nueva(desde_ms: i64, hasta_ms: i64, texto: &str, conf: Option<f32>) -> Palabra {
        Palabra {
            desde_ms,
            hasta_ms: hasta_ms.max(desde_ms),
            texto: texto.to_string(),
            conf,
        }
    }

    /// La misma palabra corrida `ms`.
    pub fn corrida(&self, ms: i64) -> Palabra {
        Palabra {
            desde_ms: self.desde_ms + ms,
            hasta_ms: self.hasta_ms + ms,
            ..self.clone()
        }
    }
}

pub const VERSION: i64 = 1;
pub const SUFIJO: &str = ".palabras.json";

/// Lo guardado: las palabras, si su tiempo es **aproximado** y que motor dio
/// el texto («vosk», «whisper», «qwen3», «nube»…).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Guardadas {
    pub palabras: Vec<Palabra>,
    pub aproximadas: bool,
    pub motor: String,
}

/// A JSON, compacto, con las claves en el orden del movil.
pub fn a_json(g: &Guardadas) -> String {
    let cadena = |t: &str| serde_json::to_string(t).unwrap_or_else(|_| "\"\"".into());
    let palabras: Vec<String> = g
        .palabras
        .iter()
        .map(|p| {
            // Dos decimales bastan: es para saber que palabra dudo el motor.
            let conf = p.conf.map_or_else(
                || "null".to_string(),
                |c| serde_json::json!((f64::from(c) * 100.0).round() / 100.0).to_string(),
            );
            format!(
                "[{},{},{},{conf}]",
                p.desde_ms,
                p.hasta_ms,
                cadena(&p.texto)
            )
        })
        .collect();
    let motor = if g.motor.is_empty() {
        String::new()
    } else {
        format!(",\"motor\":{}", cadena(&g.motor))
    };
    format!(
        "{{\"v\":{VERSION},\"aprox\":{}{motor},\"palabras\":[{}]}}",
        g.aproximadas,
        palabras.join(",")
    )
}

/// Lo de [`a_json`], o `None` si no se entiende. Las palabras sin tiempo o
/// sin texto se saltan; se ordenan por su principio.
pub fn de_json(texto: &str) -> Option<Guardadas> {
    let v: serde_json::Value = serde_json::from_str(texto).ok()?;
    let o = v.as_object()?;
    let lista = o.get("palabras")?.as_array()?;
    let mut palabras: Vec<Palabra> = lista
        .iter()
        .filter_map(|e| {
            let a = e.as_array()?;
            let desde = a.first()?.as_i64()?;
            let hasta = a.get(1).and_then(|x| x.as_i64()).unwrap_or(desde);
            let t = a.get(2)?.as_str()?.trim();
            if t.is_empty() {
                return None;
            }
            let conf = a.get(3).and_then(|x| x.as_f64()).map(|c| c as f32);
            Some(Palabra::nueva(desde, hasta, t, conf))
        })
        .collect();
    palabras.sort_by_key(|p| p.desde_ms);
    Some(Guardadas {
        palabras,
        aproximadas: o.get("aprox").and_then(|x| x.as_bool()).unwrap_or(false),
        motor: o
            .get("motor")
            .and_then(|x| x.as_str())
            .unwrap_or_default()
            .to_string(),
    })
}

/// El archivo de las palabras de `audio`: al lado, con [`SUFIJO`].
pub fn archivo_de(audio: &Path) -> PathBuf {
    let mut s = audio.as_os_str().to_owned();
    s.push(SUFIJO);
    PathBuf::from(s)
}

/// Guarda las palabras de `audio` (a un temporal y luego en su sitio). Sin
/// palabras, se borra el que hubiera: una transcripcion nueva sin tiempos no
/// puede quedarse con los de la anterior.
pub fn guardar(audio: &Path, g: Option<&Guardadas>) -> std::io::Result<()> {
    let f = archivo_de(audio);
    match g.filter(|g| !g.palabras.is_empty()) {
        None => match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
            _ => Ok(()),
        },
        Some(g) => {
            let mut tmp = f.clone().into_os_string();
            tmp.push(".nuevo");
            let tmp = PathBuf::from(tmp);
            std::fs::write(&tmp, a_json(g))?;
            std::fs::rename(&tmp, &f)
        }
    }
}

/// Las palabras de `audio`, o `None` si no hay (o no se entienden).
pub fn leer(audio: &Path) -> Option<Guardadas> {
    de_json(&std::fs::read_to_string(archivo_de(audio)).ok()?)
}

/// Lo que se deja encendida una palabra despues de acabar: los huecos cortos
/// entre palabras no apagan nada.
pub const HOLGURA_MS: i64 = 350;

/// **Que palabra suena en `ms`**: la ultima que empezo en o antes de `ms`
/// (busqueda binaria), si aun no ha acabado (mas `holgura_ms`).
pub fn indice_en(palabras: &[Palabra], ms: i64, holgura_ms: i64) -> Option<usize> {
    let i = palabras.partition_point(|p| p.desde_ms <= ms);
    let i = i.checked_sub(1)?;
    (ms <= palabras[i].hasta_ms + holgura_ms).then_some(i)
}

/// **De UTF-16 a bytes**: la palabra que SAPI dice que suena (`pos` y
/// `largo` en unidades UTF-16 de `texto`) como rango de bytes de `texto`.
pub fn rango_utf16(texto: &str, pos: usize, largo: usize) -> Option<std::ops::Range<usize>> {
    let mut u = 0usize;
    let mut desde = None;
    for (i, c) in texto.char_indices() {
        if u == pos {
            desde = Some(i);
        }
        if let Some(d) = desde
            && u >= pos + largo
        {
            return (i > d).then_some(d..i);
        }
        u += c.len_utf16();
    }
    let d = desde.or((u == pos).then_some(texto.len()))?;
    (u >= pos + largo && texto.len() > d).then_some(d..texto.len())
}

/// **La palabra que suena, con lo de alrededor** para una linea de
/// karaoke: lo de antes (cortado por delante), la palabra y lo de despues
/// (cortado por detras), sin pasar de `letras` a cada lado.
pub fn alrededor(
    texto: &str,
    r: std::ops::Range<usize>,
    letras: usize,
) -> (String, String, String) {
    let r = r.start.min(texto.len())..r.end.min(texto.len());
    let antes: Vec<char> = texto[..r.start].chars().collect();
    let despues: Vec<char> = texto[r.end..].chars().collect();
    let mut a: String = antes[antes.len().saturating_sub(letras)..].iter().collect();
    if antes.len() > letras {
        let corte = a.find(' ').map_or(0, |i| i + 1);
        a = format!("…{}", &a[corte..]);
    }
    let mut d: String = despues[..despues.len().min(letras)].iter().collect();
    if despues.len() > letras {
        let corte = d.rfind(' ').unwrap_or(d.len());
        d = format!("{}…", &d[..corte]);
    }
    (a, texto[r].to_string(), d)
}

/// **Las palabras de un resultado de Vosk** (`{"result":[{"word","start",
/// "end","conf"}]}`), con su seguridad (sin ella, 1).
pub fn de_vosk(json: &str) -> Vec<Palabra> {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return Vec::new();
    };
    v.get("result")
        .and_then(|r| r.as_array())
        .map(|a| {
            a.iter()
                .filter_map(|p| {
                    let w = p.get("word")?.as_str()?.trim();
                    if w.is_empty() {
                        return None;
                    }
                    let s = (p.get("start")?.as_f64()? * 1000.0).round() as i64;
                    let e = p
                        .get("end")
                        .and_then(|x| x.as_f64())
                        .map_or(s, |x| (x * 1000.0).round() as i64);
                    let c = p.get("conf").and_then(|x| x.as_f64()).unwrap_or(1.0) as f32;
                    Some(Palabra::nueva(s, e, w, Some(c)))
                })
                .collect()
        })
        .unwrap_or_default()
}

/// **Una pasada de Vosk** sobre un audio entero (16 kHz, mono): cada
/// palabra con su tiempo de verdad, para casar con ella el texto bueno
/// ([`de_tandas`]). Los tiempos de Vosk cuentan desde que se creo el
/// reconocedor: hay que darle uno nuevo.
pub fn pasada<R: crate::vosk_vivo::Reconocedor>(r: &mut R, pcm: &[i16]) -> Vec<Palabra> {
    let mut v = Vec::new();
    for t in pcm.chunks(1_600) {
        if r.comer(t) {
            v.extend(de_vosk(&r.resultado()));
        }
    }
    v.extend(de_vosk(&r.acabar()));
    v
}

// ---------------------------------------------------------------- alinear

/// Mas de esto (palabras del texto × de Vosk) no se alinea con la tabla
/// entera: se casa por delante.
pub const TOPE_DE_TABLA: u64 = 4_000_000;
/// Lo menos que se le da a una palabra repartida.
pub const MINIMO_POR_PALABRA_MS: i64 = 60;
const MIRAR_POR_DELANTE: usize = 8;

/// «¿Qué?» → «que»; «PDF,» → «pdf»; «año» → «ano».
pub fn normalizar(palabra: &str) -> String {
    crate::llamada::normalizar(palabra)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Una palabra de un texto: lo escrito y de que byte a cual.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ficha {
    pub texto: String,
    pub inicio: usize,
    pub fin: usize,
}

/// Las palabras de `texto` (separadas por blancos) desde el byte `desde`.
pub fn fichas(texto: &str, desde: usize) -> Vec<Ficha> {
    let mut v = Vec::new();
    let mut a: Option<usize> = None;
    let desde = desde.min(texto.len());
    for (i, c) in texto[desde..].char_indices() {
        let i = i + desde;
        if c.is_whitespace() {
            if let Some(x) = a.take() {
                v.push(Ficha {
                    texto: texto[x..i].to_string(),
                    inicio: x,
                    fin: i,
                });
            }
        } else if a.is_none() {
            a = Some(i);
        }
    }
    if let Some(x) = a {
        v.push(Ficha {
            texto: texto[x..].to_string(),
            inicio: x,
            fin: texto.len(),
        });
    }
    v
}

/// El resultado: una palabra por cada una del texto, en orden, y cuantas
/// casaron de verdad con Vosk.
#[derive(Debug, Clone, PartialEq)]
pub struct Alineado {
    pub palabras: Vec<Palabra>,
    pub casadas: usize,
}

/// **Pone tiempo a `texto`** (sus palabras, en orden) con `referencia` (las
/// de Vosk de ese tramo). Lo que queda fuera de toda pareja se reparte entre
/// `desde_ms` y `hasta_ms`. El tiempo nunca va hacia atras.
pub fn alinear(texto: &[String], referencia: &[Palabra], desde_ms: i64, hasta_ms: i64) -> Alineado {
    if texto.is_empty() {
        return Alineado {
            palabras: Vec::new(),
            casadas: 0,
        };
    }
    if referencia.is_empty() {
        return Alineado {
            palabras: repartir(texto, desde_ms, hasta_ms),
            casadas: 0,
        };
    }
    let a: Vec<String> = texto.iter().map(|t| normalizar(t)).collect();
    let b: Vec<String> = referencia.iter().map(|p| normalizar(&p.texto)).collect();
    let (pareja, casadas) = if (a.len() as u64) * (b.len() as u64) <= TOPE_DE_TABLA {
        tabla(&a, &b)
    } else {
        casar_por_delante(&a, &b)
    };
    Alineado {
        palabras: rellenar(texto, referencia, &pareja, desde_ms, hasta_ms),
        casadas,
    }
}

fn casan(x: &str, y: &str) -> bool {
    (x == y && !x.is_empty()) || parecidas(x, y) || mismo_numero(x, y)
}

/// Los numeros del 0 al 20 dichos con letra, en los idiomas de las notas
/// que mas se usan. Whisper y Qwen3-ASR escriben «1, 2, 3» y Vosk oye
/// «uno dos tres»: sin esto no casaba ninguno y la nota salia aproximada
/// (21-nov-2026, el dueno probo con «Hola, probando uno dos tres»).
const NUMEROS: [&[&str]; 21] = [
    &["cero", "zero", "zéro", "null"],
    &["uno", "una", "un", "one", "um", "uma", "eins", "ein"],
    &["dos", "two", "dois", "duas", "due", "deux", "zwei"],
    &["tres", "three", "três", "tre", "trois", "drei"],
    &["cuatro", "four", "quatro", "quattro", "quatre", "vier"],
    &["cinco", "five", "cinque", "cinq", "funf", "fünf"],
    &["seis", "six", "sei", "sechs"],
    &["siete", "seven", "sete", "sette", "sept", "sieben"],
    &["ocho", "eight", "oito", "otto", "huit", "acht"],
    &["nueve", "nine", "nove", "neuf", "neun"],
    &["diez", "ten", "dez", "dieci", "dix", "zehn"],
    &["once", "eleven", "onze", "undici", "elf"],
    &[
        "doce", "twelve", "doze", "dodici", "douze", "zwolf", "zwölf",
    ],
    &[
        "trece", "thirteen", "treze", "tredici", "treize", "dreizehn",
    ],
    &[
        "catorce",
        "fourteen",
        "catorze",
        "quatorze",
        "quattordici",
        "vierzehn",
    ],
    &[
        "quince",
        "fifteen",
        "quinze",
        "quindici",
        "funfzehn",
        "fünfzehn",
    ],
    &[
        "dieciseis",
        "dieciséis",
        "sixteen",
        "dezesseis",
        "sedici",
        "seize",
        "sechzehn",
    ],
    &[
        "diecisiete",
        "seventeen",
        "dezessete",
        "diciassette",
        "siebzehn",
    ],
    &["dieciocho", "eighteen", "dezoito", "diciotto", "achtzehn"],
    &[
        "diecinueve",
        "nineteen",
        "dezenove",
        "diciannove",
        "neunzehn",
    ],
    &["veinte", "twenty", "vinte", "venti", "vingt", "zwanzig"],
];

/// Si una palabra (ya normalizada) es un numero en cifras y la otra el
/// mismo dicho con letra: «3» y «tres».
fn mismo_numero(x: &str, y: &str) -> bool {
    let con_letra = |cifras: &str, letra: &str| {
        cifras
            .parse::<usize>()
            .ok()
            .and_then(|n| NUMEROS.get(n))
            .is_some_and(|ws| ws.iter().any(|w| normalizar(w) == letra))
    };
    con_letra(x, y) || con_letra(y, x)
}

/// La alineacion de edicion entera (Needleman-Wunsch): 0 si casan, 1 si se
/// parecen, 2 si se cambia una por otra y 2 por cada una que sobra.
fn tabla(a: &[String], b: &[String]) -> (Vec<Option<usize>>, usize) {
    let (n, m) = (a.len(), b.len());
    let ancho = m + 1;
    // 0: diagonal, 1: arriba (sobra en a), 2: izquierda (sobra en b).
    let mut desde = vec![0u8; (n + 1) * ancho];
    let mut antes: Vec<u32> = (0..=m as u32).map(|j| j * 2).collect();
    let mut ahora = vec![0u32; ancho];
    for d in desde.iter_mut().take(ancho).skip(1) {
        *d = 2;
    }
    for i in 1..=n {
        ahora[0] = i as u32 * 2;
        desde[i * ancho] = 1;
        for j in 1..=m {
            let cambio = if (a[i - 1] == b[j - 1] && !a[i - 1].is_empty())
                || mismo_numero(&a[i - 1], &b[j - 1])
            {
                0
            } else if parecidas(&a[i - 1], &b[j - 1]) {
                1
            } else {
                2
            };
            let mut mejor = antes[j - 1] + cambio;
            let mut d = 0u8;
            if antes[j] + 2 < mejor {
                mejor = antes[j] + 2;
                d = 1;
            }
            if ahora[j - 1] + 2 < mejor {
                mejor = ahora[j - 1] + 2;
                d = 2;
            }
            ahora[j] = mejor;
            desde[i * ancho + j] = d;
        }
        std::mem::swap(&mut antes, &mut ahora);
    }
    let mut pareja = vec![None; n];
    let mut casadas = 0;
    let (mut i, mut j) = (n, m);
    while i > 0 && j > 0 {
        match desde[i * ancho + j] {
            0 => {
                pareja[i - 1] = Some(j - 1);
                if casan(&a[i - 1], &b[j - 1]) {
                    casadas += 1;
                }
                i -= 1;
                j -= 1;
            }
            1 => i -= 1,
            _ => j -= 1,
        }
    }
    (pareja, casadas)
}

/// Para textos enormes: cada palabra busca su pareja en las siguientes de
/// `b`; si la encuentra, se salta lo de en medio. Lineal.
fn casar_por_delante(a: &[String], b: &[String]) -> (Vec<Option<usize>>, usize) {
    let mut pareja = vec![None; a.len()];
    let (mut j, mut casadas) = (0, 0);
    for (i, x) in a.iter().enumerate() {
        if x.is_empty() {
            continue;
        }
        let tope = b.len().min(j + MIRAR_POR_DELANTE);
        if let Some(k) = (j..tope).find(|&k| casan(x, &b[k])) {
            pareja[i] = Some(k);
            j = k + 1;
            casadas += 1;
        }
    }
    (pareja, casadas)
}

/// Si dos palabras normalizadas se parecen lo bastante para ser la misma mal
/// escrita: como mucho un tercio de letras distintas, o una empieza por la
/// otra con tres letras o mas.
pub fn parecidas(x: &str, y: &str) -> bool {
    if x.is_empty() || y.is_empty() {
        return false;
    }
    if x == y {
        return true;
    }
    let (lx, ly) = (x.chars().count(), y.chars().count());
    let corta = lx.min(ly);
    if corta >= 3 && (x.starts_with(y) || y.starts_with(x)) {
        return true;
    }
    let largo = lx.max(ly);
    if largo - corta > largo / 3 {
        return false;
    }
    distancia(x, y) * 3 <= largo
}

/// La distancia de edicion (Levenshtein) entre dos palabras.
pub fn distancia(x: &str, y: &str) -> usize {
    let x: Vec<char> = x.chars().collect();
    let y: Vec<char> = y.chars().collect();
    let mut antes: Vec<usize> = (0..=y.len()).collect();
    let mut ahora = vec![0; y.len() + 1];
    for i in 1..=x.len() {
        ahora[0] = i;
        for j in 1..=y.len() {
            let c = usize::from(x[i - 1] != y[j - 1]);
            ahora[j] = (antes[j - 1] + c).min(antes[j] + 1).min(ahora[j - 1] + 1);
        }
        std::mem::swap(&mut antes, &mut ahora);
    }
    antes[y.len()]
}

/// Las palabras con pareja se quedan su tiempo; las rachas sin pareja se
/// reparten el hueco entre la anterior y la siguiente (o comparten el de su
/// vecina si no cabe).
fn rellenar(
    texto: &[String],
    referencia: &[Palabra],
    pareja: &[Option<usize>],
    desde_ms: i64,
    hasta_ms: i64,
) -> Vec<Palabra> {
    let n = texto.len();
    let mut a = vec![0i64; n];
    let mut z = vec![0i64; n];
    let mut conf: Vec<Option<f32>> = vec![None; n];
    let mut puesto = vec![false; n];
    let mut ultimo = i64::MIN;
    for i in 0..n {
        let Some(k) = pareja[i] else { continue };
        let r = &referencia[k];
        let ini = r.desde_ms.max(ultimo);
        a[i] = ini;
        z[i] = r.hasta_ms.max(ini);
        conf[i] = r.conf;
        ultimo = a[i];
        puesto[i] = true;
    }
    let mut i = 0;
    while i < n {
        if puesto[i] {
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && !puesto[j] {
            j += 1;
        }
        let previa = i.checked_sub(1);
        let siguiente = (j < n).then_some(j);
        let desde = match previa {
            Some(p) => z[p],
            None => desde_ms.min(siguiente.map_or(desde_ms, |s| a[s])),
        };
        let hasta = siguiente.map_or(hasta_ms.max(desde), |s| a[s]);
        let (mut ini, mut fin_excl, mut de, mut hasta2) = (i, j, desde, hasta);
        if hasta - desde < MINIMO_POR_PALABRA_MS * (j - i) as i64 {
            if let Some(p) = previa {
                ini = p;
                de = a[p];
            } else if let Some(s) = siguiente {
                fin_excl = j + 1;
                hasta2 = z[s];
            }
        }
        let repartidas = repartir(&texto[ini..fin_excl], de, hasta2.max(de));
        for (q, p) in repartidas.into_iter().enumerate() {
            let idx = ini + q;
            a[idx] = p.desde_ms;
            z[idx] = p.hasta_ms;
            if (i..j).contains(&idx) {
                conf[idx] = None;
            }
        }
        i = j;
    }
    for k in 1..n {
        if a[k] < a[k - 1] {
            a[k] = a[k - 1];
        }
    }
    (0..n)
        .map(|k| Palabra {
            desde_ms: a[k],
            hasta_ms: z[k].max(a[k]),
            texto: texto[k].clone(),
            conf: conf[k],
        })
        .collect()
}

/// **El tiempo de `desde_ms` a `hasta_ms` repartido** entre `texto` segun lo
/// largas que son.
pub fn repartir(texto: &[String], desde_ms: i64, hasta_ms: i64) -> Vec<Palabra> {
    if texto.is_empty() {
        return Vec::new();
    }
    let pesos: Vec<i64> = texto
        .iter()
        .map(|t| t.chars().count().max(1) as i64)
        .collect();
    let total: i64 = pesos.iter().sum();
    let dura = (hasta_ms - desde_ms).max(0);
    let mut hechas = 0i64;
    texto
        .iter()
        .zip(&pesos)
        .map(|(p, peso)| {
            let ini = desde_ms + dura * hechas / total;
            hechas += peso;
            let fin = desde_ms + dura * hechas / total;
            Palabra {
                desde_ms: ini,
                hasta_ms: fin,
                texto: p.clone(),
                conf: None,
            }
        })
        .collect()
}

fn mitad(p: &Palabra) -> i64 {
    (p.desde_ms + p.hasta_ms) / 2
}

/// **Las palabras de una transcripcion por tandas** (Whisper, Qwen3-ASR, el
/// servidor): cada tanda se casa con las palabras de Vosk de su tramo. Sin
/// `vosk`, el tiempo de cada tanda repartido. **Aproximadas** si no habia
/// Vosk o si caso menos de la mitad.
///
/// **De que tanda es cada palabra de Vosk** (21-nov-2026): de la mas
/// cercana, partiendo por la mitad del hueco entre dos tandas; lo de antes
/// de la primera es de la primera y lo de despues de la ultima, de la
/// ultima. Antes era de la tanda en la que caia su mitad, y lo que caia
/// fuera de todas se perdia: Whisper suele poner el principio de una tanda
/// unas decimas tarde, y el «Hola» de «Hola, probando uno dos tres» se
/// quedaba sin su tiempo de Vosk (repartido despues de cuando se dijo),
/// igual que lo dicho en el hueco entre dos tandas o tras una ultima tanda
/// sin final.
pub fn de_tandas(tandas: &[Segmento], vosk: Option<&[Palabra]>, motor: &str) -> Guardadas {
    let ordenadas: Option<Vec<Palabra>> = vosk.map(|v| {
        let mut v = v.to_vec();
        v.sort_by_key(|p| p.desde_ms);
        v
    });
    // Las tandas con algo que decir, con sus palabras y su final.
    let con_texto: Vec<(Vec<String>, i64, i64)> = tandas
        .iter()
        .enumerate()
        .filter_map(|(t, s)| {
            let palabras: Vec<String> = fichas(&s.texto, 0).into_iter().map(|f| f.texto).collect();
            if palabras.is_empty() {
                return None;
            }
            let fin = if s.hasta_ms > s.desde_ms {
                s.hasta_ms
            } else {
                tandas
                    .get(t + 1)
                    .map_or(s.desde_ms + palabras.len() as i64 * 400, |x| x.desde_ms)
            };
            Some((palabras, s.desde_ms, fin.max(s.desde_ms)))
        })
        .collect();
    let mut salida: Vec<Palabra> = Vec::new();
    let mut casadas = 0;
    let mut k = 0;
    for (n, (palabras, desde, fin)) in con_texto.iter().enumerate() {
        let mut suyas = Vec::new();
        if let Some(o) = &ordenadas {
            // Hasta la mitad del hueco con la siguiente; la ultima, todo.
            let corte = con_texto
                .get(n + 1)
                .map_or(i64::MAX, |(_, siguiente, _)| *fin + (*siguiente - *fin) / 2);
            while k < o.len() && mitad(&o[k]) < corte {
                suyas.push(o[k].clone());
                k += 1;
            }
        }
        let r = alinear(palabras, &suyas, *desde, *fin);
        casadas += r.casadas;
        salida.extend(r.palabras);
    }
    // El tiempo nunca va hacia atras, tampoco de una tanda a la siguiente.
    for i in 1..salida.len() {
        if salida[i].desde_ms < salida[i - 1].desde_ms {
            let d = salida[i - 1].desde_ms;
            salida[i].desde_ms = d;
            salida[i].hasta_ms = salida[i].hasta_ms.max(d);
        }
    }
    let aproximadas = ordenadas.is_none() || salida.is_empty() || casadas * 2 < salida.len();
    Guardadas {
        palabras: salida,
        aproximadas,
        motor: motor.to_string(),
    }
}

/// Una palabra del texto que se ensena: de que byte a cual y su tiempo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EnElTexto {
    pub inicio: usize,
    pub fin: usize,
    pub desde_ms: i64,
    pub hasta_ms: i64,
}

/// **Las palabras de un parrafo de la transcripcion**, con su sitio en el
/// texto y su tiempo: se toman las de `desde_ms` a `hasta_ms` (con un
/// segundo de margen: el `[m:ss]` va en segundos enteros) y se casan con las
/// del texto. El nombre de quien habla delante (`**Ana:** `) no cuenta.
pub fn en_el_texto(
    texto: &str,
    palabras: &[Palabra],
    desde_ms: i64,
    hasta_ms: i64,
) -> Vec<EnElTexto> {
    if palabras.is_empty() || texto.trim().is_empty() {
        return Vec::new();
    }
    let margen = 1_000;
    let tramo: Vec<Palabra> = palabras
        .iter()
        .filter(|p| p.desde_ms >= desde_ms - margen && p.desde_ms < hasta_ms.saturating_add(margen))
        .cloned()
        .collect();
    if tramo.is_empty() {
        return Vec::new();
    }
    let salto = nombre_delante(texto);
    let f = fichas(texto, salto);
    if f.is_empty() {
        return Vec::new();
    }
    let desde = (desde_ms - margen).max(tramo[0].desde_ms);
    let mas_tarde = tramo.iter().map(|p| p.hasta_ms).max().unwrap_or(desde);
    let hasta = if hasta_ms == i64::MAX {
        mas_tarde
    } else {
        (hasta_ms + margen).min(mas_tarde)
    };
    let textos: Vec<String> = f.iter().map(|x| x.texto.clone()).collect();
    let al = alinear(&textos, &tramo, desde, hasta.max(desde)).palabras;
    f.iter()
        .zip(al)
        .map(|(x, p)| EnElTexto {
            inicio: x.inicio,
            fin: x.fin,
            desde_ms: p.desde_ms,
            hasta_ms: p.hasta_ms,
        })
        .collect()
}

/// **Las palabras de cada parrafo de una transcripcion** con su tiempo
/// (`palabrasDeLasLineas` de `EstudiarClaseActivity.kt` y la burbuja de
/// `MensajesActivity.kt`, 17-nov-2026): las de `palabras` que caen entre el
/// minuto de cada parrafo y el del siguiente con minuto, casadas con su
/// texto ([`en_el_texto`]). Un parrafo sin minuto no lleva ninguna.
pub fn de_los_parrafos(
    parrafos: &[(Option<i64>, &str)],
    palabras: &[Palabra],
) -> Vec<Vec<EnElTexto>> {
    parrafos
        .iter()
        .enumerate()
        .map(|(i, (ms, texto))| {
            let Some(ms) = ms else {
                return Vec::new();
            };
            let siguiente = parrafos[i + 1..]
                .iter()
                .find_map(|(m, _)| *m)
                .unwrap_or(i64::MAX);
            en_el_texto(texto, palabras, *ms, siguiente)
        })
        .collect()
}

/// **La palabra que contiene el byte `letra`** del texto (o la que acaba
/// justo ahi), o `None` (`palabraEn` de `PalabrasAlSonar.kt`): para llevar
/// el audio a la palabra pulsada.
pub fn palabra_en(palabras: &[EnElTexto], letra: usize) -> Option<&EnElTexto> {
    let i = palabras.partition_point(|p| p.fin < letra);
    palabras.get(i).filter(|p| p.inicio <= letra)
}

/// **Que palabra de un parrafo suena en `ms`** ([`indice_en`] sobre lo de
/// [`en_el_texto`]).
pub fn suena_en(palabras: &[EnElTexto], ms: i64) -> Option<usize> {
    let i = palabras.partition_point(|p| p.desde_ms <= ms);
    let i = i.checked_sub(1)?;
    (ms <= palabras[i].hasta_ms + HOLGURA_MS).then_some(i)
}

/// De un byte de `texto` a su posicion en unidades UTF-16 (lo que cuenta
/// DirectWrite).
pub fn utf16_de(texto: &str, byte: usize) -> usize {
    texto[..byte.min(texto.len())]
        .chars()
        .map(char::len_utf16)
        .sum()
}

/// Lo contrario de [`utf16_de`]: el byte de `texto` en la unidad UTF-16
/// `u` (la letra pulsada que da DirectWrite).
pub fn byte_de_utf16(texto: &str, u: usize) -> usize {
    let mut cuenta = 0;
    for (i, c) in texto.char_indices() {
        if cuenta >= u {
            return i;
        }
        cuenta += c.len_utf16();
    }
    texto.len()
}

/// Donde acaba `**Nombre:** ` al principio del texto (0 si no hay).
fn nombre_delante(texto: &str) -> usize {
    let t = texto.trim_start();
    let blanco = texto.len() - t.len();
    let Some(resto) = t.strip_prefix("**") else {
        return 0;
    };
    let Some(cierre) = resto.find("**") else {
        return 0;
    };
    let nombre = &resto[..cierre];
    if nombre.is_empty() || nombre.chars().count() > 80 || nombre.contains(['*', '\n']) {
        return 0;
    }
    let tras = &resto[cierre + 2..];
    let sin_blancos = tras.trim_start();
    blanco + 2 + cierre + 2 + (tras.len() - sin_blancos.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(a: i64, b: i64, t: &str, c: Option<f32>) -> Palabra {
        Palabra::nueva(a, b, t, c)
    }
    fn tres() -> Vec<Palabra> {
        vec![
            p(0, 400, "hola", Some(0.91)),
            p(450, 700, "qué", None),
            p(800, 1200, "tal", Some(1.0)),
        ]
    }
    /// Las palabras de Vosk: cada una 300 ms con 100 de hueco.
    fn vosk(desde: i64, w: &[&str]) -> Vec<Palabra> {
        w.iter()
            .enumerate()
            .map(|(i, x)| {
                let a = desde + i as i64 * 400;
                p(a, a + 300, x, Some(0.9))
            })
            .collect()
    }
    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn ida_y_vuelta_por_el_json() {
        let g = Guardadas {
            palabras: tres(),
            aproximadas: false,
            motor: "vosk".into(),
        };
        assert_eq!(de_json(&a_json(&g)).unwrap(), g);
    }

    #[test]
    fn el_json_es_compacto_y_lleva_la_version() {
        let g = Guardadas {
            palabras: tres()[..1].to_vec(),
            aproximadas: true,
            motor: String::new(),
        };
        assert_eq!(
            a_json(&g),
            r#"{"v":1,"aprox":true,"palabras":[[0,400,"hola",0.91]]}"#
        );
    }

    #[test]
    fn se_lee_con_manga_ancha() {
        let j = r#"{"v":7,"nuevo":{"x":1},"palabras":[[900,1000,"c"],[0,100,"a",null],[50,"b"],"basura",[200,300,"   "],[300,null,"d",0.5]]}"#;
        let g = de_json(j).unwrap();
        assert_eq!(
            g.palabras
                .iter()
                .map(|x| x.texto.as_str())
                .collect::<Vec<_>>(),
            ["a", "d", "c"]
        );
        assert_eq!(g.palabras[1].hasta_ms, 300);
        assert_eq!(g.palabras[0].conf, None);
        assert!(!g.aproximadas);
        assert_eq!(g.motor, "");
        assert!(de_json("no es json").is_none());
        assert!(de_json(r#"{"v":1}"#).is_none());
        assert!(de_json("[1,2,3]").is_none());
    }

    #[test]
    fn al_lado_del_audio_y_sin_palabras_se_borra() {
        let dir = std::env::temp_dir().join(format!("pindesk-palabras-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let audio = dir.join("voz-1.m4a");
        std::fs::write(&audio, "x").unwrap();
        assert_eq!(
            archivo_de(&audio).file_name().unwrap(),
            "voz-1.m4a.palabras.json"
        );
        assert!(leer(&audio).is_none());
        let g = Guardadas {
            palabras: tres(),
            aproximadas: false,
            motor: "vosk".into(),
        };
        guardar(&audio, Some(&g)).unwrap();
        assert_eq!(leer(&audio).unwrap().palabras, tres());
        guardar(&audio, None).unwrap();
        assert!(!archivo_de(&audio).exists());
        assert!(leer(&audio).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Un Vosk de mentira: cierra una frase cada segundo con una palabra.
    struct DeMentira(usize);
    impl crate::vosk_vivo::Reconocedor for DeMentira {
        fn comer(&mut self, m: &[i16]) -> bool {
            self.0 += m.len();
            self.0 % 16_000 == 0
        }
        fn resultado(&mut self) -> String {
            let s = (self.0 / 16_000) as f64;
            format!(
                r#"{{"text":"x","result":[{{"word":"p{s}","start":{},"end":{}}}]}}"#,
                s - 1.0,
                s - 0.5
            )
        }
        fn parcial(&mut self) -> String {
            String::new()
        }
        fn acabar(&mut self) -> String {
            r#"{"text":""}"#.to_string()
        }
    }

    #[test]
    fn una_pasada_de_vosk_da_cada_palabra_con_su_tiempo() {
        let v = pasada(&mut DeMentira(0), &vec![0i16; 16_000 * 3]);
        assert_eq!(
            v.iter().map(|p| p.desde_ms).collect::<Vec<_>>(),
            [0, 1000, 2000]
        );
        assert!(v.iter().all(|p| p.hasta_ms == p.desde_ms + 500));
    }

    #[test]
    fn la_palabra_de_sapi_en_utf16() {
        let t = "Hola, ¿qué tal? 😀 bien";
        assert_eq!(&t[rango_utf16(t, 0, 4).unwrap()], "Hola");
        assert_eq!(&t[rango_utf16(t, 7, 3).unwrap()], "qué");
        // El emoji cuenta dos en UTF-16.
        let bien = t.encode_utf16().count() - 4;
        assert_eq!(&t[rango_utf16(t, bien, 4).unwrap()], "bien");
        assert!(rango_utf16(t, 500, 3).is_none());
        assert!(rango_utf16(t, 0, 0).is_none());
        let (a, p, d) = alrededor(t, rango_utf16(t, 7, 3).unwrap(), 40);
        assert_eq!(
            (a.as_str(), p.as_str(), d.as_str()),
            ("Hola, ¿", "qué", " tal? 😀 bien")
        );
        let largo = "uno dos tres cuatro cinco seis siete ocho";
        let r = largo.find("cinco").unwrap();
        let (a, p, d) = alrededor(largo, r..r + 5, 10);
        assert_eq!(p, "cinco");
        assert!(a.starts_with('…') && d.ends_with('…'), "{a}|{d}");
    }

    #[test]
    fn vosk_deja_cada_palabra_con_su_seguridad() {
        let v = de_vosk(
            r#"{"text":"hola mundo","result":[{"word":"hola","start":0.5,"end":0.9,"conf":0.75},{"word":"mundo","start":1.0,"end":1.4}]}"#,
        );
        assert_eq!(
            v,
            [
                p(500, 900, "hola", Some(0.75)),
                p(1000, 1400, "mundo", Some(1.0))
            ]
        );
        assert!(de_vosk("roto").is_empty());
    }

    #[test]
    fn la_palabra_que_suena_por_busqueda_binaria() {
        let t = tres();
        let h = HOLGURA_MS;
        assert_eq!(indice_en(&t, -5, h), None);
        assert_eq!(indice_en(&t, 0, h), Some(0));
        assert_eq!(indice_en(&t, 399, h), Some(0));
        assert_eq!(indice_en(&t, 420, h), Some(0));
        assert_eq!(indice_en(&t, 450, h), Some(1));
        assert_eq!(indice_en(&t, 1200, h), Some(2));
        assert_eq!(indice_en(&t, 1200 + h, h), Some(2));
        assert_eq!(indice_en(&t, 1200 + h + 1, h), None);
        assert_eq!(indice_en(&[], 100, h), None);
    }

    #[test]
    fn la_busqueda_binaria_da_lo_mismo_que_mirar_una_a_una() {
        let mut azar = 7u64;
        let mut r = |n: i64| {
            azar = azar
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((azar >> 33) as i64).rem_euclid(n)
        };
        let mut t = 0;
        let ps: Vec<Palabra> = (0..500)
            .map(|_| {
                let a = t + r(900);
                let b = a + 50 + r(500);
                t = b;
                p(a, b, "p", None)
            })
            .collect();
        let mut ms = 0;
        while ms <= t + 2000 {
            let i = ps.iter().rposition(|x| x.desde_ms <= ms);
            let esperado = i.filter(|&i| ms <= ps[i].hasta_ms + HOLGURA_MS);
            assert_eq!(indice_en(&ps, ms, HOLGURA_MS), esperado, "ms={ms}");
            ms += 37;
        }
    }

    #[test]
    fn las_palabras_de_un_parrafo_caen_en_su_sitio_del_texto() {
        let todas = vec![
            p(13_500, 13_900, "antes", None),
            p(15_000, 15_300, "hola", None),
            p(15_400, 15_800, "que", None),
            p(15_900, 16_300, "tal", None),
            p(30_200, 30_500, "luego", None),
        ];
        let texto = "**Ana:** Hola, ¿qué tal?";
        let e = en_el_texto(texto, &todas, 15_000, 30_000);
        assert_eq!(
            e.iter()
                .map(|x| &texto[x.inicio..x.fin])
                .collect::<Vec<_>>(),
            ["Hola,", "¿qué", "tal?"]
        );
        assert_eq!(
            e.iter().map(|x| x.desde_ms).collect::<Vec<_>>(),
            [15_000, 15_400, 15_900]
        );
        assert!(en_el_texto(texto, &todas, 60_000, 75_000).is_empty());
    }

    /// `PalabrasEnLaPantallaDeEstudiarTest`: cada renglon con sus palabras y
    /// su tiempo, la palabra pulsada y la que suena.
    #[test]
    fn cada_renglon_con_sus_palabras_y_su_tiempo() {
        let todas = vec![
            p(0, 400, "hola", None),
            p(450, 700, "qué", None),
            p(800, 1_200, "tal", None),
            p(2_000, 2_300, "abre", None),
            p(2_350, 2_450, "el", None),
            p(2_500, 3_000, "PDF", None),
        ];
        let lineas = [
            (Some(0), "Hola qué tal"),
            (None, ""),
            (Some(2_000), "abre el PDF"),
        ];
        let p = de_los_parrafos(&lineas, &todas);
        assert_eq!(p[0].len(), 3);
        assert_eq!(p[1].len(), 0);
        assert_eq!(
            p[2].iter().map(|x| x.desde_ms).collect::<Vec<_>>(),
            [2_000, 2_350, 2_500]
        );
        // Pulsar la letra 9 («PDF») lleva a su milisegundo.
        assert_eq!(palabra_en(&p[2], 9).unwrap().desde_ms, 2_500);
        // Sonando a los 2 400 ms, se enciende «el».
        assert_eq!(suena_en(&p[2], 2_400), Some(1));
        // Casos negativos: entre palabras nada pulsado; en un silencio largo
        // tras la ultima, nada encendido.
        assert!(palabra_en(&p[2], 4).is_some(), "el final de «abre» cuenta");
        assert!(palabra_en(&p[0], 50).is_none());
        assert_eq!(suena_en(&p[2], 3_000 + HOLGURA_MS + 1), None);
        assert_eq!(suena_en(&p[2], 1_000), None, "antes de la primera");
    }

    #[test]
    fn la_palabra_pulsada_en_la_letra_de_en_medio() {
        let todas = vec![
            p(15_000, 15_300, "hola", None),
            p(15_400, 15_800, "que", None),
            p(15_900, 16_300, "tal", None),
        ];
        let texto = "**Ana:** Hola, ¿qué tal?";
        let e = en_el_texto(texto, &todas, 15_000, 30_000);
        let que = texto.find("qué").unwrap();
        assert_eq!(palabra_en(&e, que + 1).unwrap().desde_ms, 15_400);
        assert!(
            palabra_en(&e, 2).is_none(),
            "el nombre no es una palabra dicha"
        );
        // Y la ida y vuelta a UTF-16, con letras de dos bytes delante.
        let u = utf16_de(texto, que);
        assert_eq!(byte_de_utf16(texto, u), que);
        assert_eq!(utf16_de(texto, texto.len()), texto.encode_utf16().count());
    }

    #[test]
    fn normalizar_quita_mayusculas_tildes_y_signos() {
        assert_eq!(normalizar("¿Qué?"), "que");
        assert_eq!(normalizar("PDF,"), "pdf");
        assert_eq!(normalizar("año"), "ano");
        assert_eq!(normalizar("—"), "");
        assert_eq!(normalizar("1500."), "1500");
    }

    #[test]
    fn lo_que_casa_se_queda_el_tiempo_de_vosk() {
        let r = alinear(
            &s(&["Hola,", "¿qué", "tal", "estás?"]),
            &vosk(1000, &["hola", "que", "tal", "estas"]),
            1000,
            2600,
        );
        assert_eq!(r.casadas, 4);
        assert_eq!(
            r.palabras.iter().map(|x| x.desde_ms).collect::<Vec<_>>(),
            [1000, 1400, 1800, 2200]
        );
        assert_eq!(
            r.palabras.iter().map(|x| x.hasta_ms).collect::<Vec<_>>(),
            [1300, 1700, 2100, 2500]
        );
        assert!(r.palabras.iter().all(|x| x.conf == Some(0.9)));
    }

    #[test]
    fn una_palabra_cambiada_se_queda_el_sitio_de_la_que_cambia() {
        let r = alinear(
            &s(&["abre", "el", "PDF", "ahora"]),
            &vosk(0, &["abre", "el", "pe", "de", "efe", "ahora"]),
            0,
            2400,
        );
        let t: Vec<i64> = r.palabras.iter().map(|x| x.desde_ms).collect();
        assert_eq!((t[0], t[1], t[3]), (0, 400, 2000));
        assert!(
            (800..=1700).contains(&r.palabras[2].desde_ms),
            "{:?}",
            r.palabras[2]
        );
    }

    #[test]
    fn lo_que_sobra_se_reparte_en_el_hueco_por_su_largo() {
        let referencia = vec![p(0, 300, "uno", None), p(1400, 1700, "cuatro", None)];
        let r = alinear(&s(&["uno", "dos", "tres", "cuatro"]), &referencia, 0, 1700);
        assert_eq!(r.casadas, 2);
        let (dos, tres) = (&r.palabras[1], &r.palabras[2]);
        assert_eq!(dos.desde_ms, 300);
        assert!(dos.hasta_ms <= tres.desde_ms);
        assert_eq!(tres.hasta_ms, 1400);
        assert!(tres.hasta_ms - tres.desde_ms > dos.hasta_ms - dos.desde_ms);
        assert_eq!(dos.conf, None);
    }

    #[test]
    fn sin_hueco_lo_que_sobra_comparte_con_su_vecina() {
        let referencia = vec![p(0, 300, "a", None), p(300, 600, "d", None)];
        let t = alinear(&s(&["a", "b", "c", "d"]), &referencia, 0, 600).palabras;
        assert_eq!(t[0].desde_ms, 0);
        assert!(t.windows(2).all(|w| w[0].desde_ms <= w[1].desde_ms));
        assert!(t[1].hasta_ms > t[1].desde_ms);
        assert_eq!(t[3].desde_ms, 300);
    }

    #[test]
    fn sin_vosk_todo_repartido_en_la_tanda() {
        let r = alinear(&s(&["aa", "bbbb", "cc"]), &[], 1000, 1800);
        assert_eq!(r.casadas, 0);
        assert_eq!(
            r.palabras.iter().map(|x| x.desde_ms).collect::<Vec<_>>(),
            [1000, 1200, 1600]
        );
        assert_eq!(r.palabras.last().unwrap().hasta_ms, 1800);
    }

    #[test]
    fn parecidas_y_distancia() {
        assert!(parecidas("gracias", "gracia"));
        assert!(parecidas("transcripcion", "transcricion"));
        assert!(!parecidas("casa", "perro"));
        assert!(!parecidas("", "a"));
        assert_eq!(distancia("kitten", "sitting"), 3);
    }

    #[test]
    fn por_tandas_cada_una_con_las_palabras_de_vosk_que_caen_en_ella() {
        let tandas = [
            Segmento::entre(0, 2000, "Hola, ¿qué tal?"),
            Segmento::entre(2000, 4000, "Muy bien, gracias."),
        ];
        let mut referencia = vosk(100, &["hola", "que", "tal"]);
        referencia.extend(vosk(2100, &["muy", "bien", "gracias"]));
        let g = de_tandas(&tandas, Some(&referencia), "whisper");
        assert!(!g.aproximadas);
        assert_eq!(g.motor, "whisper");
        assert_eq!(
            g.palabras
                .iter()
                .map(|x| x.texto.as_str())
                .collect::<Vec<_>>(),
            ["Hola,", "¿qué", "tal?", "Muy", "bien,", "gracias."]
        );
        assert_eq!(
            g.palabras.iter().map(|x| x.desde_ms).collect::<Vec<_>>(),
            [100, 500, 900, 2100, 2500, 2900]
        );
    }

    /// Lo que oye Vosk de «Hola, probando uno dos tres» (el dueno,
    /// 21-nov-2026), con su tiempo de verdad.
    fn hola_probando() -> Vec<Palabra> {
        vec![
            p(320, 700, "hola", Some(0.98)),
            p(900, 1500, "probando", Some(0.95)),
            p(1700, 1950, "uno", Some(0.9)),
            p(2100, 2350, "dos", Some(0.9)),
            p(2500, 2850, "tres", Some(0.9)),
        ]
    }

    fn tiempos(g: &Guardadas) -> Vec<(i64, i64)> {
        g.palabras
            .iter()
            .map(|x| (x.desde_ms, x.hasta_ms))
            .collect()
    }

    const DE_VOSK: [(i64, i64); 5] = [
        (320, 700),
        (900, 1500),
        (1700, 1950),
        (2100, 2350),
        (2500, 2850),
    ];

    #[test]
    fn hola_probando_con_la_tanda_empezada_tarde_cada_palabra_lleva_su_tiempo_de_vosk() {
        // Whisper pone el principio de la tanda unas decimas tarde: la mitad
        // del «hola» de Vosk (510) cae antes. Antes se perdia y «Hola,» salia
        // a los 600, despues de haberlo dicho.
        let tandas = [Segmento::entre(600, 3200, "Hola, probando uno dos tres.")];
        let g = de_tandas(&tandas, Some(&hola_probando()), "whisper");
        assert_eq!(tiempos(&g), DE_VOSK);
        assert!(!g.aproximadas);
    }

    #[test]
    fn hola_probando_en_cifras_casa_con_los_numeros_que_oye_vosk() {
        // Whisper y Qwen3-ASR lo escriben en cifras; Vosk oye «uno dos tres».
        for texto in ["Hola, probando 1, 2, 3.", "Hola, probando 1 2 3"] {
            let tandas = [Segmento::entre(0, 3200, texto)];
            let g = de_tandas(&tandas, Some(&hola_probando()), "qwen3");
            assert_eq!(tiempos(&g), DE_VOSK, "{texto}");
            assert!(!g.aproximadas, "{texto}: casan todas, no es aproximado");
            assert!(g.palabras.iter().all(|x| x.conf.is_some()), "{texto}");
        }
        // Caso negativo: un numero que no es el que se oyo no casa.
        assert!(mismo_numero("3", "tres") && mismo_numero("tres", "3"));
        assert!(mismo_numero("2", "two") && mismo_numero("10", "diez"));
        assert!(!mismo_numero("3", "dos") && !mismo_numero("tres", "tres"));
        assert!(!mismo_numero("123", "tres") && !mismo_numero("", "cero"));
    }

    #[test]
    fn hola_probando_partido_en_dos_tandas_no_pierde_lo_dicho_en_el_hueco() {
        // Dos tandas con un hueco en medio en el que cae «probando» (y una
        // ultima sin final): antes no era de ninguna y salia repartido.
        let tandas = [
            Segmento::entre(0, 800, "Hola,"),
            Segmento::nuevo(1600, "probando uno dos tres."),
        ];
        let g = de_tandas(&tandas, Some(&hola_probando()), "whisper");
        assert_eq!(
            g.palabras
                .iter()
                .map(|x| x.texto.as_str())
                .collect::<Vec<_>>(),
            ["Hola,", "probando", "uno", "dos", "tres."]
        );
        assert_eq!(tiempos(&g), DE_VOSK);
        assert!(!g.aproximadas);
        for w in g.palabras.windows(2) {
            assert!(w[1].desde_ms >= w[0].desde_ms, "{w:?}");
        }
    }

    #[test]
    fn por_tandas_sin_vosk_sale_aproximado_y_dentro_de_cada_tanda() {
        let tandas = [
            Segmento::entre(0, 2000, "uno dos"),
            Segmento::entre(5000, 9000, "tres cuatro cinco"),
        ];
        let g = de_tandas(&tandas, None, "qwen3");
        assert!(g.aproximadas);
        assert_eq!(g.palabras.len(), 5);
        assert!(
            g.palabras[..2]
                .iter()
                .all(|x| (0..=2000).contains(&x.desde_ms) && x.hasta_ms <= 2000)
        );
        assert!(
            g.palabras[2..]
                .iter()
                .all(|x| (5000..=9000).contains(&x.desde_ms) && x.hasta_ms <= 9000)
        );
    }

    #[test]
    fn con_otro_idioma_casi_nada_casa_y_sale_aproximado() {
        let tandas = [Segmento::entre(0, 3000, "The quick brown fox jumps")];
        let g = de_tandas(
            &tandas,
            Some(&vosk(0, &["de", "kuik", "braun", "focs", "yamps", "over"])),
            "whisper",
        );
        assert!(g.aproximadas);
        assert_eq!(g.palabras.len(), 5);
    }

    #[test]
    fn al_azar_nunca_rompe_ni_va_hacia_atras() {
        let mut azar = 42u64;
        let mut r = |n: i64| {
            azar = azar
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            ((azar >> 33) as i64).rem_euclid(n.max(1))
        };
        let vocab = [
            "el", "la", "casa", "perro", "gato", "pdf", "hola", "que", "tal", "bien", "mal", "uno",
            "dos",
        ];
        for _ in 0..300 {
            let n = r(30) as usize;
            let m = r(30) as usize;
            let texto: Vec<String> = (0..n)
                .map(|_| {
                    let w = vocab[r(vocab.len() as i64) as usize];
                    if r(5) == 0 {
                        format!("{w},")
                    } else {
                        w.to_string()
                    }
                })
                .collect();
            let mut t = r(500);
            let referencia: Vec<Palabra> = (0..m)
                .map(|_| {
                    let a = t + r(300);
                    let b = a + r(400);
                    t = b;
                    p(a, b, vocab[r(vocab.len() as i64) as usize], None)
                })
                .collect();
            let hasta = t + r(1000);
            let a = alinear(&texto, &referencia, 0, hasta);
            assert_eq!(a.palabras.len(), n);
            assert_eq!(
                a.palabras
                    .iter()
                    .map(|x| x.texto.clone())
                    .collect::<Vec<_>>(),
                texto
            );
            assert!(a.casadas <= n.min(m));
            for x in &a.palabras {
                assert!(x.hasta_ms >= x.desde_ms, "{x:?}");
            }
            for w in a.palabras.windows(2) {
                assert!(w[1].desde_ms >= w[0].desde_ms, "{w:?}");
            }
        }
    }

    #[test]
    fn un_texto_enorme_se_casa_por_delante_sin_tabla() {
        let n = 2_500usize;
        let palabras: Vec<String> = (0..n).map(|i| format!("p{}", i % 50)).collect();
        let referencia: Vec<Palabra> = palabras
            .iter()
            .enumerate()
            .map(|(i, w)| p(i as i64 * 300, i as i64 * 300 + 250, w, None))
            .collect();
        assert!((n as u64) * (n as u64) > TOPE_DE_TABLA);
        let a = alinear(&palabras, &referencia, 0, n as i64 * 300);
        assert_eq!(a.casadas, n);
        assert_eq!(
            a.palabras.iter().map(|x| x.desde_ms).collect::<Vec<_>>(),
            referencia.iter().map(|x| x.desde_ms).collect::<Vec<_>>()
        );
    }
}
