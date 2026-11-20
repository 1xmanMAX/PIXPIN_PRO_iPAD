//! **Los terminos de la app, bien escritos en lo oido** (Android `6110c57e`,
//! `asistente/TerminosDeVoz.kt`; el dueno hablandole al agente: «abre el PDF»
//! y nunca sale «PDF»).
//!
//! Un reconocedor general (Vosk con su modelo pequeno, el de Windows, a veces
//! tambien Whisper o Qwen3-ASR) no conoce «PDF», «DWG» o «PinDesk»: escribe
//! lo que suena («pe de efe», «pedeefe», «p d f», «pidief», «pin des»). Aqui
//! se pasa **el texto final de cualquier motor** a los terminos de verdad,
//! palabra a palabra y con cuidado de no tocar el castellano normal:
//!
//! - **Siglas deletreadas** ([`SIGLAS`]): cada letra con sus nombres en
//!   espanol y en ingles, separados o pegados, y la sigla entera o nada:
//!   «pide» o «de» solos no son nada; tampoco un tramo hecho solo de palabras
//!   corrientes («se es ve»). Admite el plural («pe de efes» → «PDFs»).
//! - **3D y 2D**: «3d», «tres d», «three d» siempre; «tres de» solo tras
//!   «modelo», «vista», «visor»… y sin nada detras que lo haga castellano
//!   («tres de ellos», «el tres de mayo» se quedan).
//! - **Nombres** (PinDesk, Canvas, Revit, AutoCAD, Markdown, PowerPoint,
//!   Excel, Word, Claude, DeepSeek, Jev): por como suenan ([`clave`]) y, en
//!   los largos, con una letra de margen. Los que tambien son palabras
//!   corrientes («word», «excel») piden algo al lado que diga que se habla
//!   de la app.
//! - **Los nombres de ahora** (los chats, lo abierto: `extras` de
//!   [`corregir`], de la pista de voz): solo si lo oido suena casi igual pero
//!   esta escrito distinto («casa peres» → «Casa Pérez»), y nunca una
//!   palabra corta.
//!
//! Puro, sin expresiones regulares: las pruebas son las de Android
//! (`TerminosDeVozTest`).

use std::sync::OnceLock;

/// Lo corregido y que se cambio por que (para el registro).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Corregido {
    pub texto: String,
    pub cambios: Vec<(String, String)>,
}

/// Las siglas que se deletrean.
pub const SIGLAS: [&str; 11] = [
    "PDF", "DWG", "DXF", "IFC", "SVG", "PNG", "JPG", "HTML", "CSV", "XLSX", "OCR",
];

/// **Los nombres de cada letra** (solo las de [`SIGLAS`]), en espanol y en
/// ingles, del mas largo al mas corto.
fn nombres_de(letra: char) -> &'static [&'static str] {
    match letra {
        'p' => &["pee", "pe", "pi", "p"],
        'd' => &["dee", "de", "di", "d"],
        'f' => &["efe", "eff", "ef", "fe", "f"],
        'w' => &[
            "double you",
            "doble uve",
            "uve doble",
            "doble ve",
            "doble be",
            "dobleuve",
            "double u",
            "doble u",
            "dobleve",
            "dobleu",
            "dabliu",
            "dablio",
            "w",
        ],
        'g' => &["gue", "gee", "ge", "je", "ji", "g"],
        'x' => &["equis", "ekis", "ex", "x"],
        'i' => &["eye", "ai", "i", "y"],
        'c' => &["see", "cee", "ce", "se", "si", "c"],
        's' => &["ese", "es", "s"],
        'v' => &["uve", "vee", "ve", "vi", "be", "v"],
        'n' => &["ene", "en", "n"],
        'j' => &["jota", "jei", "yei", "jay", "j"],
        'h' => &["hache", "eitch", "ache", "eich", "h"],
        't' => &["tee", "te", "ti", "t"],
        'm' => &["eme", "em", "m"],
        'l' => &["ele", "el", "l"],
        'o' => &["ou", "oh", "o"],
        'r' => &["erre", "ere", "ar", "r"],
        _ => &[],
    }
}

/// Palabras corrientes que tambien son nombres de letra: un tramo hecho
/// **solo** de estas no es una sigla («se es ve»).
const CORRIENTES: [&str; 21] = [
    "de", "te", "se", "es", "en", "el", "y", "o", "a", "si", "ve", "ti", "ese", "be", "e", "u",
    "i", "ex", "oh", "di", "ar",
];

fn corriente(w: &str) -> bool {
    CORRIENTES.contains(&w)
}

/// Un nombre de la app y como lo escriben los reconocedores.
#[derive(Debug, Clone)]
struct Palabra {
    termino: String,
    /// Con una letra de margen si su clave es larga (7 o mas).
    difuso: bool,
    /// Lo oido (ya [`normal`]) que tambien es una palabra corriente: solo si
    /// al lado hay algo de `contexto`.
    ambiguas: &'static [&'static str],
    /// Delante de una ambigua: lo que dice que se habla de la app.
    contexto: &'static [&'static str],
    /// Delante de una ambigua: lo que dice que no («you excel»).
    no_tras: &'static [&'static str],
    claves: Vec<String>,
    palabras: usize,
}

impl Palabra {
    fn nueva(termino: &str, variantes: &[&str], difuso: bool) -> Palabra {
        let mut claves: Vec<String> = Vec::new();
        for v in variantes.iter().chain(std::iter::once(&termino)) {
            let c = clave(&normal(v));
            if !claves.contains(&c) {
                claves.push(c);
            }
        }
        Palabra {
            termino: termino.to_string(),
            difuso,
            ambiguas: &[],
            contexto: &[],
            no_tras: &[],
            claves,
            palabras: variantes
                .iter()
                .map(|v| v.matches(' ').count() + 1)
                .max()
                .unwrap_or(1),
        }
    }
}

/// Lo que se dice al lado de «Word» o «Excel» cuando se habla del programa.
const DE_ARCHIVO: &[&str] = &[
    "el",
    "un",
    "en",
    "de",
    "del",
    "documento",
    "documentos",
    "archivo",
    "archivos",
    "fichero",
    "formato",
    "abre",
    "abrir",
    "abreme",
    "exporta",
    "exportar",
    "exportalo",
    "pasa",
    "pasalo",
    "pasar",
    "como",
    "con",
    "to",
    "into",
    "open",
];

/// **Los nombres de la app**, con lo que se ha visto que escriben Vosk, el
/// del sistema y Whisper.
fn palabras_de_la_app() -> &'static [Palabra] {
    static P: OnceLock<Vec<Palabra>> = OnceLock::new();
    P.get_or_init(|| {
        let mut excel = Palabra::nueva(
            "Excel",
            &["excel", "exel", "ecsel", "eksel", "excél", "ex el"],
            false,
        );
        excel.ambiguas = &["excel"];
        excel.no_tras = &[
            "i", "you", "we", "they", "to", "will", "can", "may", "could", "should", "would",
            "might", "must",
        ];
        let mut word = Palabra::nueva(
            "Word",
            &["word", "guord", "uord", "güord", "guor", "uor"],
            false,
        );
        word.ambiguas = &["word"];
        word.contexto = DE_ARCHIVO;
        vec![
            Palabra::nueva(
                "PinDesk",
                &[
                    "pindesk",
                    "pin desk",
                    "ping desk",
                    "pin desc",
                    "pindesc",
                    "pin des",
                    "pindes",
                    "pin dex",
                    "pin desh",
                ],
                true,
            ),
            Palabra::nueva(
                "Canvas",
                &[
                    "canvas", "canva", "kanvas", "canbas", "can vas", "canvaz", "kanva",
                ],
                false,
            ),
            Palabra::nueva(
                "Revit",
                &[
                    "revit", "rebit", "re vit", "re bit", "ribit", "rivit", "revít",
                ],
                false,
            ),
            Palabra::nueva(
                "AutoCAD",
                &["autocad", "auto cad", "auto kad", "autokad", "autocat"],
                false,
            ),
            Palabra::nueva(
                "Markdown",
                &[
                    "markdown",
                    "mark down",
                    "mar daun",
                    "mark daun",
                    "markdaun",
                    "marcdaun",
                    "mardaun",
                    "marc daun",
                    "mar down",
                    "marc down",
                ],
                true,
            ),
            Palabra::nueva(
                "PowerPoint",
                &[
                    "powerpoint",
                    "power point",
                    "pauer point",
                    "pauerpoint",
                    "pawer point",
                    "paguer point",
                    "power poin",
                    "pauer poin",
                    "pauer pint",
                ],
                true,
            ),
            excel,
            word,
            Palabra::nueva(
                "Claude",
                &["claude", "clod", "claud", "clode", "clodi"],
                false,
            ),
            Palabra::nueva(
                "DeepSeek",
                &[
                    "deepseek",
                    "deep seek",
                    "dip sik",
                    "dipsik",
                    "dip seek",
                    "deep sik",
                    "dip sic",
                    "dipsic",
                    "dipseek",
                    "dib sik",
                    "deep sic",
                    "dip sick",
                ],
                true,
            ),
            Palabra::nueva("Jev", &["jev", "yev", "jeb", "yeb"], false),
            Palabra::nueva(
                "JPG",
                &[
                    "jpeg", "jota peg", "jei peg", "yei peg", "jeipeg", "yeipeg", "jotapeg",
                ],
                false,
            ),
        ]
    })
}

/// **Lo que la app quiere oir bien**, para la pista de Qwen3-ASR y de la
/// nube: las siglas, los nombres y «3D».
pub fn terminos() -> Vec<String> {
    let mut v: Vec<String> = SIGLAS.iter().map(|s| s.to_string()).collect();
    for p in palabras_de_la_app() {
        if !SIGLAS.contains(&p.termino.as_str()) {
            v.push(p.termino.clone());
        }
    }
    v.push("3D".into());
    v
}

/// Tras esto, «tres de» es «3D».
const ANTES_DE_3D: [&str; 19] = [
    "modelo",
    "modelos",
    "vista",
    "visor",
    "croquis",
    "plano",
    "planos",
    "formato",
    "archivo",
    "modo",
    "objeto",
    "pieza",
    "ver",
    "verlo",
    "en",
    "dibujo",
    "escena",
    "impresion",
    "impresora",
];

/// Tras «tres de», lo que lo hace castellano («tres de ellos», «tres de mayo»).
const TRAS_TRES_DE: [&str; 49] = [
    "los",
    "las",
    "el",
    "la",
    "lo",
    "ellos",
    "ellas",
    "mis",
    "tus",
    "sus",
    "estos",
    "estas",
    "esos",
    "esas",
    "aquellos",
    "aquellas",
    "nuestros",
    "nuestras",
    "vuestros",
    "un",
    "una",
    "cada",
    "todos",
    "todas",
    "mi",
    "tu",
    "su",
    "este",
    "esta",
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "setiembre",
    "octubre",
    "noviembre",
    "diciembre",
    "la",
    "manana",
    "tarde",
    "noche",
    "ustedes",
    "nosotros",
    "vosotros",
];

/// Lo que puede ir entre las palabras de un termino (un «p.d.f.», un «3-d»);
/// una coma o un punto y aparte, no.
fn separa(s: &str) -> bool {
    s.chars()
        .all(|c| c.is_whitespace() || c == '.' || c == '-' || c == '_')
}

/// Minusculas sin tildes («Pérez» → «perez», «güord» → «guord»).
pub fn normal(s: &str) -> String {
    crate::llamada::normalizar(s)
}

/// **Como suena** (para comparar): solo letras y cifras de `n` (ya
/// [`normal`]); «v» = «b», «z» = «s», «c» de «ce»/«ci» = «s» y las demas =
/// «k», «qu» = «k», «x» = «ks», «w» = «u», «ll» e «y» = «i», «ph» = «f», la
/// «h» muda, «gue»/«gui» = «ge»/«gi», «ge»/«gi» = «je»/«ji», «gua»/«guo» =
/// «ua»/«uo», y sin letras repetidas.
pub fn clave(n: &str) -> String {
    let s: Vec<char> = n.chars().filter(|c| c.is_alphanumeric()).collect();
    let mut b = String::with_capacity(s.len() + 2);
    let mut i = 0;
    while i < s.len() {
        let c = s[i];
        let sig = s.get(i + 1).copied();
        let tras = s.get(i + 2).copied();
        match c {
            'h' => {}
            'c' => match sig {
                Some('h') => {
                    b.push_str("ch");
                    i += 1;
                }
                Some('e' | 'i') => b.push('s'),
                _ => b.push('k'),
            },
            'q' => {
                b.push('k');
                if sig == Some('u') {
                    i += 1;
                }
            }
            'z' => b.push('s'),
            'v' => b.push('b'),
            'w' => b.push('u'),
            'x' => b.push_str("ks"),
            'y' => b.push('i'),
            'l' => {
                if sig == Some('l') {
                    b.push('i');
                    i += 1;
                } else {
                    b.push('l');
                }
            }
            'p' => {
                if sig == Some('h') {
                    b.push('f');
                    i += 1;
                } else {
                    b.push('p');
                }
            }
            'g' => {
                if sig == Some('u') && matches!(tras, Some('e' | 'i')) {
                    b.push('g');
                    i += 1;
                } else if sig == Some('u') && matches!(tras, Some('a' | 'o')) {
                    b.push('u');
                    i += 1;
                } else if matches!(sig, Some('e' | 'i')) {
                    b.push('j');
                } else {
                    b.push('g');
                }
            }
            otra => b.push(otra),
        }
        i += 1;
    }
    let mut r = String::with_capacity(b.len());
    let mut ultima = None;
    for c in b.chars() {
        if ultima != Some(c) {
            r.push(c);
        }
        ultima = Some(c);
    }
    r
}

/// Lo distintas que son dos cadenas (Levenshtein), parando en cuanto pasa
/// de `tope`.
pub fn distancia(a: &str, b: &str, tope: usize) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.len().abs_diff(b.len()) > tope {
        return tope + 1;
    }
    let mut antes: Vec<usize> = (0..=b.len()).collect();
    let mut ahora = vec![0usize; b.len() + 1];
    for i in 1..=a.len() {
        ahora[0] = i;
        let mut menor = ahora[0];
        for j in 1..=b.len() {
            let c = usize::from(a[i - 1] != b[j - 1]);
            ahora[j] = (antes[j] + 1).min(ahora[j - 1] + 1).min(antes[j - 1] + c);
            menor = menor.min(ahora[j]);
        }
        if menor > tope {
            return tope + 1;
        }
        std::mem::swap(&mut antes, &mut ahora);
    }
    antes[b.len()]
}

/// Una palabra del texto: donde esta (bytes) y [`normal`].
struct Ficha {
    desde: usize,
    hasta: usize,
    norma: String,
}

fn fichas(t: &str) -> Vec<Ficha> {
    let mut v = Vec::new();
    let mut inicio: Option<usize> = None;
    for (i, c) in t.char_indices() {
        if c.is_alphanumeric() {
            if inicio.is_none() {
                inicio = Some(i);
            }
        } else if let Some(a) = inicio.take() {
            v.push(Ficha {
                desde: a,
                hasta: i,
                norma: normal(&t[a..i]),
            });
        }
    }
    if let Some(a) = inicio {
        v.push(Ficha {
            desde: a,
            hasta: t.len(),
            norma: normal(&t[a..]),
        });
    }
    v
}

/// Lo encontrado en una posicion: cuantas palabras cubre y por que se cambian.
struct Hallazgo {
    palabras: usize,
    termino: String,
    prioridad: u8,
}

/// **Corrige `texto`**: las siglas, 3D, los nombres de la app y los de
/// `extras` (chats, documentos; de la pista de voz). Lo demas queda tal
/// cual, letra a letra.
pub fn corregir(texto: &str, extras: &[String]) -> Corregido {
    let igual = || Corregido {
        texto: texto.to_string(),
        cambios: Vec::new(),
    };
    if texto.trim().is_empty() {
        return igual();
    }
    let f = fichas(texto);
    if f.is_empty() {
        return igual();
    }
    let de_ahora: Vec<Palabra> = extras.iter().filter_map(|e| extra(e)).collect();
    let mut out = String::with_capacity(texto.len());
    let mut cambios = Vec::new();
    let mut hecho = 0;
    let mut i = 0;
    while i < f.len() {
        let Some(h) = buscar(texto, &f, i, &de_ahora) else {
            i += 1;
            continue;
        };
        let ultima = &f[i + h.palabras - 1];
        let antes = &texto[f[i].desde..ultima.hasta];
        if antes != h.termino {
            out.push_str(&texto[hecho..f[i].desde]);
            out.push_str(&h.termino);
            hecho = ultima.hasta;
            cambios.push((antes.to_string(), h.termino.clone()));
        }
        i += h.palabras;
    }
    if cambios.is_empty() {
        return igual();
    }
    out.push_str(&texto[hecho..]);
    Corregido {
        texto: out,
        cambios,
    }
}

/// Cuantas palabras seguidas desde `i` se pueden tomar juntas (sin comas ni
/// puntos y aparte entre medias), hasta `max`.
fn seguidas(t: &str, f: &[Ficha], i: usize, max: usize) -> usize {
    let mut n = 1;
    while n < max && i + n < f.len() && separa(&t[f[i + n - 1].hasta..f[i + n].desde]) {
        n += 1;
    }
    n
}

fn buscar(t: &str, f: &[Ficha], i: usize, de_ahora: &[Palabra]) -> Option<Hallazgo> {
    let alcance = seguidas(t, f, i, 7);
    let mut candidatos: Vec<Hallazgo> = Vec::with_capacity(4);
    candidatos.extend(sigla(f, i, alcance));
    candidatos.extend(tres_de(f, i, alcance));
    candidatos.extend(palabra(f, i, alcance, palabras_de_la_app(), 2, false));
    if !de_ahora.is_empty() {
        candidatos.extend(palabra(f, i, alcance, de_ahora, 3, true));
    }
    // La mas larga; a igual largo, la de antes (sigla, 3D, la app, lo de ahora).
    let mut mejor: Option<Hallazgo> = None;
    for c in candidatos {
        let gana = match &mejor {
            None => true,
            Some(m) => {
                (std::cmp::Reverse(c.palabras), c.prioridad)
                    < (std::cmp::Reverse(m.palabras), m.prioridad)
            }
        };
        if gana {
            mejor = Some(c);
        }
    }
    mejor
}

// ------------------------------------------------------------------ siglas

fn sigla(f: &[Ficha], i: usize, alcance: usize) -> Option<Hallazgo> {
    let n = alcance.min(6);
    let s = (0..n)
        .map(|k| f[i + k].norma.as_str())
        .collect::<Vec<_>>()
        .join(" ");
    let sb = s.as_bytes();
    let mut mejor: Option<Hallazgo> = None;
    for sg in SIGLAS {
        let letras: Vec<char> = sg.to_lowercase().chars().collect();
        let Some(fin) = deletrea(sb, &letras, 0, 0) else {
            continue;
        };
        let plural =
            fin < sb.len() && sb[fin] == b's' && (fin + 1 == sb.len() || sb[fin + 1] == b' ');
        let hasta = if plural { fin + 1 } else { fin };
        let cuantas = sb[..hasta].iter().filter(|&&b| b == b' ').count() + 1;
        // Un tramo solo de palabras corrientes («se es ve») no es una sigla.
        if cuantas > 1 && (0..cuantas).all(|k| corriente(&f[i + k].norma)) {
            continue;
        }
        if mejor.as_ref().is_none_or(|m| cuantas > m.palabras) {
            mejor = Some(Hallazgo {
                palabras: cuantas,
                termino: format!("{sg}{}", if plural { "s" } else { "" }),
                prioridad: 0,
            });
        }
    }
    mejor
}

/// Donde acaba la sigla deletreada en `s` desde `p` (letra `k`), en un final
/// de palabra; `None` si no cuadra.
fn deletrea(s: &[u8], sigla: &[char], k: usize, p: usize) -> Option<usize> {
    if k == sigla.len() {
        let fin_de_palabra = p == s.len()
            || s[p] == b' '
            || (s[p] == b's' && (p + 1 == s.len() || s[p + 1] == b' '));
        return fin_de_palabra.then_some(p);
    }
    // Una letra nueva empieza donde acabo la anterior o en la palabra siguiente.
    for nombre in nombres_de(sigla[k]) {
        if !s[p..].starts_with(nombre.as_bytes()) {
            continue;
        }
        let q = p + nombre.len();
        if let Some(r) = deletrea(s, sigla, k + 1, q) {
            return Some(r);
        }
        if q < s.len()
            && s[q] == b' '
            && k + 1 < sigla.len()
            && let Some(r) = deletrea(s, sigla, k + 1, q + 1)
        {
            return Some(r);
        }
    }
    None
}

// ------------------------------------------------------------------ 3D y 2D

fn tres_de(f: &[Ficha], i: usize, alcance: usize) -> Option<Hallazgo> {
    let a = f[i].norma.as_str();
    let dim = match a {
        "3d" | "2d" => {
            return Some(Hallazgo {
                palabras: 1,
                termino: a.to_uppercase(),
                prioridad: 1,
            });
        }
        "3" | "tres" | "three" | "tri" => "3D",
        "2" | "dos" | "two" => "2D",
        _ => return None,
    };
    if alcance < 2 {
        return None;
    }
    let dos = |termino: &str| Hallazgo {
        palabras: 2,
        termino: termino.to_string(),
        prioridad: 1,
    };
    let b = f[i + 1].norma.as_str();
    if b == "d" || b == "dee" || (b == "di" && matches!(a, "tri" | "three" | "two" | "3" | "2")) {
        return Some(dos(dim));
    }
    if b != "de" {
        return None;
    }
    // «tres de»: solo tras algo de 3D y sin nada castellano detras.
    let previa = f.get(i.checked_sub(1)?)?.norma.as_str();
    if !ANTES_DE_3D.contains(&previa) {
        return None;
    }
    let luego = f.get(i + 2).map(|x| x.norma.as_str());
    if let Some(l) = luego
        && (TRAS_TRES_DE.contains(&l) || l.chars().all(|c| c.is_ascii_digit()))
    {
        return None;
    }
    // «en tres de…» con algo detras es castellano casi siempre: solo al final.
    if previa == "en" && luego.is_some() {
        return None;
    }
    Some(dos(dim))
}

// ------------------------------------------------------------------ nombres

fn palabra(
    f: &[Ficha],
    i: usize,
    alcance: usize,
    lista: &[Palabra],
    prioridad: u8,
    de_ahora: bool,
) -> Option<Hallazgo> {
    let mas_larga = lista.iter().map(|p| p.palabras).max().unwrap_or(1);
    let max_n = alcance.min(mas_larga + usize::from(de_ahora)).min(5);
    for n in (1..=max_n).rev() {
        let visto: String = (0..n).map(|k| f[i + k].norma.as_str()).collect();
        let con_espacios = (0..n)
            .map(|k| f[i + k].norma.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let c = clave(&visto);
        if c.chars().count() < 2 {
            continue;
        }
        for p in lista {
            if de_ahora && n > p.palabras + 1 {
                continue;
            }
            let vale = p.claves.iter().any(|k| {
                *k == c || {
                    let (lk, lc) = (k.chars().count(), c.chars().count());
                    p.difuso
                        && lk.min(lc) >= 7
                        && distancia(k, &c, 2) <= if lk >= 12 { 2 } else { 1 }
                }
            });
            if !vale {
                continue;
            }
            if de_ahora {
                // Lo de ahora: solo si suena igual o casi pero esta escrito
                // distinto; una palabra corta, nunca.
                let escrito: String = normal(&p.termino)
                    .chars()
                    .filter(|c| c.is_alphanumeric())
                    .collect();
                if escrito == visto {
                    continue;
                }
                // Una palabra sola, solo si suena igual; y nunca solo por un plural.
                if n == 1 && (!p.claves.contains(&c) || c.chars().count() < 6 || corriente(&visto))
                {
                    continue;
                }
                if p.claves
                    .iter()
                    .any(|k| format!("{k}s") == c || format!("{c}s") == *k)
                {
                    continue;
                }
            } else if p.ambiguas.contains(&con_espacios.as_str()) {
                let previa = i
                    .checked_sub(1)
                    .and_then(|j| f.get(j))
                    .map(|x| x.norma.as_str());
                if previa.is_some_and(|x| p.no_tras.contains(&x)) {
                    continue;
                }
                if !p.contexto.is_empty() && !previa.is_some_and(|x| p.contexto.contains(&x)) {
                    continue;
                }
            }
            return Some(Hallazgo {
                palabras: n,
                termino: p.termino.clone(),
                prioridad,
            });
        }
    }
    None
}

/// Un nombre de ahora (un chat, el documento abierto) como [`Palabra`];
/// `None` si es corto o raro.
fn extra(nombre: &str) -> Option<Palabra> {
    let t = nombre.trim();
    let largo = t.chars().count();
    if !(4..=60).contains(&largo) {
        return None;
    }
    let partes = t.split(' ').filter(|p| !p.trim().is_empty()).count();
    if partes == 0 || partes > 4 {
        return None;
    }
    let c = clave(&normal(t));
    if c.chars().count() < 5 {
        return None;
    }
    // Lo que ya es un termino de la app lo corrige su regla.
    if palabras_de_la_app().iter().any(|p| p.claves.contains(&c))
        || SIGLAS.contains(&t.to_uppercase().as_str())
    {
        return None;
    }
    Some(Palabra::nueva(t, &[t], true))
}

/// Los nombres de una pista de voz («Documento «X», Presupuesto obra,
/// PinDesk…»), para [`corregir`].
pub fn nombres_de_la_pista(pista: Option<&str>) -> Vec<String> {
    pista
        .map(|p| {
            p.split(',')
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c(t: &str) -> String {
        corregir(t, &[]).texto
    }
    fn cx(t: &str, extras: &[&str]) -> String {
        let e: Vec<String> = extras.iter().map(|s| s.to_string()).collect();
        corregir(t, &e).texto
    }
    fn igual(t: &str) {
        assert_eq!(c(t), t, "no debia tocar «{t}»");
    }
    fn igual_con(t: &str, extras: &[&str]) {
        assert_eq!(cx(t, extras), t, "no debia tocar «{t}»");
    }

    #[test]
    fn el_pdf_dicho_de_todas_las_maneras() {
        for dicho in [
            "abre el pe de efe",
            "abre el pedeefe",
            "abre el p d f",
            "abre el pdf",
            "abre el pe de f",
            "abre el pidief",
            "abre el pe de fe",
            "abre el pedefe",
            "abre el pé dé éfe",
            "abre el p.d.f.",
            "abre el PDF",
            "abre el pi di ef",
            "abre el pee dee eff",
            "abre el pe d efe",
            "abre el P D F",
        ] {
            assert_eq!(c(dicho).trim_end_matches('.'), "abre el PDF", "{dicho}");
        }
        assert_eq!(c("haz algo con el pe de efe"), "haz algo con el PDF");
        assert_eq!(c("Exporta los pe de efes"), "Exporta los PDFs");
        assert_eq!(c("pe de efe, por favor."), "PDF, por favor.");
        assert_eq!(c("open the pee dee eff"), "open the PDF");
    }

    #[test]
    fn las_otras_siglas() {
        assert_eq!(c("el plano en de doble uve ge"), "el plano en DWG");
        assert_eq!(c("el plano en de uve doble ge"), "el plano en DWG");
        assert_eq!(c("el plano en dwg"), "el plano en DWG");
        assert_eq!(c("exporta a de equis efe"), "exporta a DXF");
        assert_eq!(c("el modelo i efe ce"), "el modelo IFC");
        assert_eq!(c("el modelo y efe ce"), "el modelo IFC");
        assert_eq!(c("guárdalo en ese uve ge"), "guárdalo en SVG");
        assert_eq!(c("una imagen pe ene ge"), "una imagen PNG");
        assert_eq!(c("la foto en jota pe ge"), "la foto en JPG");
        assert_eq!(c("la foto en jpeg"), "la foto en JPG");
        assert_eq!(c("la foto en jota peg"), "la foto en JPG");
        assert_eq!(c("pásalo a hache te eme ele"), "pásalo a HTML");
        assert_eq!(c("pásalo a ce ese uve"), "pásalo a CSV");
        assert_eq!(c("el equis ele ese equis"), "el XLSX");
        assert_eq!(c("léelo con o ce erre"), "léelo con OCR");
        assert_eq!(c("export to eitch tee em el"), "export to HTML");
    }

    #[test]
    fn tres_d_sin_tocar_tres_de_ellos() {
        assert_eq!(c("abre el modelo tres de"), "abre el modelo 3D");
        assert_eq!(c("la vista tres de"), "la vista 3D");
        assert_eq!(c("ver en tres de"), "ver en 3D");
        assert_eq!(c("el visor 3d"), "el visor 3D");
        assert_eq!(c("el visor 3 d"), "el visor 3D");
        assert_eq!(c("el visor tres d"), "el visor 3D");
        assert_eq!(c("open the three d model"), "open the 3D model");
        assert_eq!(c("el plano dos de"), "el plano 2D");
        for t in [
            "tres de ellos vinieron",
            "el tres de mayo",
            "dame tres de esos",
            "en tres de los planos",
            "el modelo tres de la casa",
            "son las tres de la tarde",
            "abre tres de mis chats",
        ] {
            igual(t);
        }
    }

    #[test]
    fn los_nombres_de_la_app() {
        assert_eq!(c("abre pin desk"), "abre PinDesk");
        assert_eq!(c("abre pindes"), "abre PinDesk");
        assert_eq!(c("abre el canva"), "abre el Canvas");
        assert_eq!(c("abre el kanvas"), "abre el Canvas");
        assert_eq!(c("el modelo de rebit"), "el modelo de Revit");
        assert_eq!(c("un plano de auto cad"), "un plano de AutoCAD");
        assert_eq!(c("pásalo a mar daun"), "pásalo a Markdown");
        assert_eq!(c("pásalo a mark down"), "pásalo a Markdown");
        assert_eq!(c("hazme un pauer point"), "hazme un PowerPoint");
        assert_eq!(c("hazme un power point"), "hazme un PowerPoint");
        assert_eq!(c("ábrelo en exel"), "ábrelo en Excel");
        assert_eq!(c("ábrelo en excel"), "ábrelo en Excel");
        assert_eq!(c("pregúntale a clod"), "pregúntale a Claude");
        assert_eq!(c("pregúntale a dip sik"), "pregúntale a DeepSeek");
        assert_eq!(c("abre yev"), "abre Jev");
        assert_eq!(c("pásalo a guord"), "pásalo a Word");
        assert_eq!(c("el documento en word"), "el documento en Word");
        assert_eq!(c("export it to word"), "export it to Word");
    }

    #[test]
    fn lo_normal_no_se_toca() {
        for t in [
            "pide un café",
            "pide",
            "de",
            "efe",
            "te pido que me lo pases",
            "el pide de comer",
            "pide de efe",
            "se ve bien",
            "si es verde",
            "si es ve",
            "se es ve",
            "o sea que no",
            "es verdad",
            "ese vaso",
            "y entonces fue",
            "de el a la",
            "ocre",
            "el ocre del muro",
            "dime qué hora es",
            "el pin de la tarjeta",
            "el pino de la plaza",
            "me encanta la pintura",
            "dos de cada tres",
            "auto car",
            "el autocar sale a las tres",
            "in a word",
            "a word of advice",
            "you excel at this",
            "they excel",
            "I excel",
            "the cloud is slow",
            "revisa el plano",
            "la cama es grande",
            "camba",
            "de vez en cuando",
            "pe",
            "efe ce",
            "el de la pe",
            "jefe",
            "el jefe de obra",
            "un canal de agua",
            "mark the list",
            "dip the brush",
            "la nube",
            "vale",
            "es de ese",
            "un vídeo de ti",
            "pide eso",
            "pedí de esa",
            "pide pe de",
        ] {
            igual(t);
        }
    }

    #[test]
    fn los_nombres_de_ahora_se_corrigen_solo_si_suenan_casi_igual() {
        let chats = [
            "Casa Pérez",
            "Obra Lima",
            "Tareas",
            "Presupuesto obra",
            "Mi casa",
            "Cimentación",
        ];
        assert_eq!(
            cx("abre el chat casa peres", &chats),
            "abre el chat Casa Pérez"
        );
        assert_eq!(
            cx("abre el chat kasa perez", &chats),
            "abre el chat Casa Pérez"
        );
        assert_eq!(cx("abre presupuesto ovra", &chats), "abre Presupuesto obra");
        // Escrito igual (sin tildes ni mayusculas): se deja como lo oyo.
        igual_con("abre el chat casa perez", &chats);
        igual_con("en mi casa no", &chats);
        igual_con("mira las tareas", &chats);
        // Un plural no es el nombre.
        igual_con("las tarea", &chats);
        // Palabras cortas o corrientes, nunca.
        igual_con("la obra de lima", &chats);
        igual_con("pide un café", &chats);
        // Lo que ya es de la app gana a un chat parecido.
        assert_eq!(cx("abre el pe de efe", &["Pedefe"]), "abre el PDF");
    }

    #[test]
    fn cuenta_lo_cambiado_y_deja_lo_demas_letra_a_letra() {
        let r = corregir(
            "¡Abre, por favor, el pe de efe  y el  de doble uve ge!",
            &[],
        );
        assert_eq!(r.texto, "¡Abre, por favor, el PDF  y el  DWG!");
        assert_eq!(
            r.cambios,
            vec![
                ("pe de efe".to_string(), "PDF".to_string()),
                ("de doble uve ge".to_string(), "DWG".to_string())
            ]
        );
        assert!(corregir("nada que ver", &[]).cambios.is_empty());
        assert_eq!(c(""), "");
        assert_eq!(c("   "), "   ");
        // Una coma corta el termino: «pe, de efe» no es una sigla.
        igual("pe, de efe");
    }

    #[test]
    fn como_suena() {
        assert_eq!(clave("excel"), clave("exel"));
        assert_eq!(clave("excel"), clave("ecsel"));
        assert_eq!(clave("word"), clave("guord"));
        assert_eq!(clave("canvas"), clave("kanbas"));
        assert_eq!(clave(&normal("Pérez")), "peres");
        assert_eq!(distancia("pouerpoint", "pauerpoint", 3), 1);
        assert_eq!(normal("PDF"), "pdf");
        let t = terminos();
        for x in ["PDF", "DWG", "PinDesk", "3D"] {
            assert!(t.iter().any(|y| y == x), "la pista lleva {x}");
        }
        assert_eq!(
            nombres_de_la_pista(Some("Documento «X», PinDesk, Casa de playa")),
            ["Documento «X»", "PinDesk", "Casa de playa"]
        );
    }
}
