//! **Los nombres del usuario, bien escritos en lo oido** (Android
//! `agente/VocabularioDeVoz.kt` y `VocabularioDelUsuario.kt`, 0.241; el
//! dueno: «digo DeepSeek y escribe "dipsik", como en español»).
//!
//! Con **el vocabulario del usuario** (los nombres de sus archivos y chats,
//! [`de_nombres`]) y una base de terminos tecnicos ([`base`]), con la clave
//! fonetica español ↔ ingles ([`crate::fonetico::clave`]):
//!
//! - Una, dos o tres palabras seguidas que **suenan como un termino**
//!   («dipsik», «deep sick», «yemini», «chat yipiti», «sap dos mil») se
//!   cambian por el; los cambios se dan para el modelo
//!   ([`nota_para_el_modelo`]).
//! - **El castellano normal no se toca**: nunca una palabra corriente sola
//!   ([`COMUNES`]: «llama a Juan» sigue igual), ni un tramo hecho solo de
//!   corrientes («de pie se»); una palabra suelta, solo si su clave es larga
//!   (5 o mas) o es una forma conocida del termino. Las siglas (GPT, BIM)
//!   tambien por como se deletrean («yipiti»).
//! - Con una letra de margen en la clave si es larga (6 o mas; dos si pasa
//!   de 10), y la primera letra igual.
//!
//! Puro; las pruebas son las de `VocabularioDeVozTest`.

use std::collections::HashSet;

use crate::fonetico::{self, clave, compacto, normal};

/// Un termino y las formas en que se dice (ademas de el mismo).
#[derive(Debug, Clone)]
pub struct Termino {
    pub texto: String,
    /// Con letras de margen en la clave (los de la base); los del usuario,
    /// solo si suenan igual.
    pub difuso: bool,
    palabras: usize,
    compacto: String,
    claves: HashSet<String>,
    formas_normales: HashSet<String>,
    claves_de_formas: HashSet<String>,
}

impl Termino {
    pub fn nuevo(texto: &str, formas: &[&str], difuso: bool) -> Termino {
        let mut claves = claves_de(texto);
        for f in formas {
            claves.insert(clave(f));
        }
        claves.retain(|k| k.chars().count() >= 3);
        Termino {
            texto: texto.to_string(),
            difuso,
            palabras: fonetico::palabras(texto, false).len().max(1),
            compacto: compacto(texto),
            claves,
            formas_normales: formas.iter().map(|f| normal(f)).collect(),
            claves_de_formas: formas.iter().map(|f| clave(f)).collect(),
        }
    }

    /// Un nombre del usuario (solo si suena igual).
    pub fn del_usuario(texto: &str) -> Termino {
        Termino::nuevo(texto, &[], false)
    }

    /// Como se escribe, sin tildes, mayusculas ni espacios.
    pub fn compacto(&self) -> &str {
        &self.compacto
    }

    /// Si `w` (ya [`normal`]) es una de las formas conocidas en que se dice.
    pub fn es_forma(&self, w: &str) -> bool {
        self.formas_normales.contains(w)
    }
}

/// La clave de `t` y, si lleva siglas («ChatGPT», «GPT-4»), tambien con cada
/// sigla deletreada.
fn claves_de(t: &str) -> HashSet<String> {
    let trozos: Vec<String> = fonetico::trozos_brutos(t)
        .iter()
        .flat_map(|w| fonetico::partir_por_mayusculas(w))
        .collect();
    let mut claves = vec![String::new()];
    for w in &trozos {
        let mut alternativas = vec![fonetico::clave_de_palabra(&normal(w))];
        if fonetico::es_sigla(w) {
            for d in fonetico::deletreos(w) {
                let k = clave(&d);
                if !alternativas.contains(&k) {
                    alternativas.push(k);
                }
            }
        }
        claves = claves
            .iter()
            .flat_map(|k| alternativas.iter().map(move |a| format!("{k}{a}")))
            .take(16)
            .collect();
    }
    let mut r: HashSet<String> = claves
        .iter()
        .map(|k| {
            let mut s = String::new();
            for c in k.chars() {
                if !s.ends_with(c) {
                    s.push(c);
                }
            }
            s
        })
        .collect();
    r.insert(clave(t));
    r
}

/// **La base de terminos tecnicos** (los que mas salen mal en la voz).
pub fn base() -> &'static [Termino] {
    static BASE: std::sync::OnceLock<Vec<Termino>> = std::sync::OnceLock::new();
    BASE.get_or_init(|| {
        let t = |x: &str, f: &[&str]| Termino::nuevo(x, f, true);
        vec![
            t(
                "DeepSeek",
                &[
                    "dipsik",
                    "dipsic",
                    "deep sick",
                    "deep seek",
                    "dip sik",
                    "dip seek",
                    "deep sik",
                    "dibsik",
                    "dip sick",
                ],
            ),
            t(
                "ChatGPT",
                &[
                    "chat yipiti",
                    "chat jipiti",
                    "chat ge pe te",
                    "chatyipiti",
                    "chat gepete",
                    "chat gpt",
                ],
            ),
            t(
                "GPT",
                &["yipiti", "jipiti", "ge pe te", "gepete", "yi pi ti"],
            ),
            t(
                "OpenAI",
                &["open ai", "open ei ai", "openai", "open eiai", "oupen ai"],
            ),
            t("Claude", &["clod", "claud", "clode", "clodi"]),
            t(
                "Anthropic",
                &["antropic", "anthropic", "antrópic", "andropic"],
            ),
            t(
                "Gemini",
                &["yemini", "jemini", "llemini", "gemini", "yeminai"],
            ),
            t("Llama", &["yama", "yamma", "llama tres"]),
            t("Mistral", &["mistral", "mistrall"]),
            t("Copilot", &["copilot", "co pilot", "copailot", "copailo"]),
            t("Whisper", &["guisper", "uisper", "wisper", "güisper"]),
            t("Qwen", &["kuen", "cuen", "quen", "qwen", "kwen"]),
            t("Python", &["paiton", "pyton", "paizon", "pai ton"]),
            t(
                "JavaScript",
                &["yava script", "java escript", "yavascript", "javascrip"],
            ),
            t(
                "GitHub",
                &[
                    "git jab", "guit jab", "guitjab", "github", "git hub", "guit hub",
                ],
            ),
            t(
                "Civil 3D",
                &[
                    "civil tres de",
                    "civil 3 d",
                    "civil three d",
                    "sivil tres de",
                    "civil tri di",
                ],
            ),
            t(
                "AutoCAD",
                &["auto cad", "autocad", "auto kad", "autocat", "oto cad"],
            ),
            t("Revit", &["rebit", "ribit", "re vit", "rivit"]),
            t("ETABS", &["e tabs", "itabs", "etabs", "e taps", "i tabs"]),
            t(
                "SAP2000",
                &[
                    "sap dos mil",
                    "sap 2000",
                    "sap two thousand",
                    "sap dosmil",
                    "sab dos mil",
                ],
            ),
            t("SAFE", &["seif"]),
            t("STAAD", &["stad", "estad pro", "staad pro", "estad"]),
            t(
                "OpenSees",
                &["open sis", "open sees", "opensis", "oupen sis"],
            ),
            t("Tekla", &["tecla structures", "tekla"]),
            t(
                "ArchiCAD",
                &["archi cad", "arqui cad", "arquicad", "archicad"],
            ),
            t(
                "SketchUp",
                &[
                    "esquechap",
                    "sketch up",
                    "squetchap",
                    "esketchup",
                    "skechap",
                ],
            ),
            t("Navisworks", &["navis works", "nabisguorks", "navisguorks"]),
            t("Dynamo", &["dainamo"]),
            t("BIM", &["bim"]),
            t("PinDesk", &["pin desk", "pindes", "pin des", "ping desk"]),
            t("PowerPoint", &["pauer point", "power point", "pauerpoint"]),
            t("Notion", &["noushon", "nochon", "noshon"]),
            t("Obsidian", &["obsidian", "obsidiam"]),
            t("Zotero", &["sotero", "zotero"]),
            t("Anki", &["anki"]),
            t("WhatsApp", &["guasap", "wasap", "whatsapp", "guatsap"]),
            t("YouTube", &["yutub", "you tube", "iutub"]),
            t("LaTeX", &["leitek", "latek", "lei tek", "la tek"]),
            t("Overleaf", &["overlif", "ouverlif", "over leaf"]),
            t("arXiv", &["arcaiv", "ar xiv", "arkaiv"]),
            t("MATLAB", &["mat lab", "matlab"]),
            t("Excel", &["exel", "ecsel", "eksel"]),
        ]
    })
}

/// **Palabras corrientes** (español e ingles) que nunca se cambian solas,
/// aunque suenen a un termino.
pub const COMUNES: &[&str] = &[
    "a", "al", "algo", "alli", "aqui", "asi", "ayer", "bien", "bueno", "busca", "buscar", "cada",
    "casa", "claro", "como", "con", "cual", "cuando", "de", "del", "dice", "dime", "dip", "donde",
    "dos", "el", "ella", "en", "entre", "era", "es", "esa", "ese", "eso", "esta", "este", "esto",
    "fue", "gente", "ha", "hay", "hoy", "la", "lama", "las", "le", "les", "llama", "llamas", "lo",
    "los", "luego", "mas", "me", "mi", "mil", "mis", "muy", "nada", "no", "nos", "nota", "o",
    "otra", "otro", "para", "pero", "pie", "poco", "por", "pues", "que", "quien", "se", "sea",
    "si", "sin", "sobre", "son", "su", "sus", "tabla", "tambien", "te", "tecla", "teclas", "tiene",
    "todo", "tres", "tu", "un", "una", "uno", "y", "ya", "yo", "safe", "seis", "dame", "pon",
    "abre", "mira", "ver", "word", "cloud", "lamas", "piton", "pitones", "the", "and", "or", "of",
    "to", "in", "on", "is", "it", "my", "you", "we", "deep", "sick", "seek", "open", "chat", "pin",
    "power", "point", "auto", "civil", "sap", "mat", "lab", "over", "note", "notes", "archive",
    "free", "desk", "git", "hub", "tube", "obra", "obras", "plano", "planos", "paper", "papel",
    "libro", "mama", "papa", "dia", "dias", "anoche", "manana", "tarde", "noche", "rebote",
    "rebotes", "rival", "nube", "nubes",
];

fn comun(w: &str) -> bool {
    COMUNES.contains(&w)
}

/// Lo oido ya corregido: el texto y los cambios (lo oido → el termino).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Corregido {
    pub texto: String,
    pub cambios: Vec<(String, String)>,
}

/// **La nota para el modelo** de unos cambios: lo que se oyo y como se
/// corrigio, para que sepa que un nombre puede venir mal transcrito.
pub fn nota_para_el_modelo(cambios: &[(String, String)]) -> Option<String> {
    if cambios.is_empty() {
        return None;
    }
    let lista: Vec<String> = cambios
        .iter()
        .map(|(a, b)| format!("«{a}» → «{b}»"))
        .collect();
    Some(format!(
        "Lo oído por voz se corrigió: {}. Los nombres propios pueden venir mal transcritos: si no cuadra, piensa a qué se parece.",
        lista.join(", ")
    ))
}

/// Una palabra del texto: donde esta (en bytes) y [`normal`].
struct Ficha {
    desde: usize,
    hasta: usize,
    norma: String,
}

fn fichas(t: &str) -> Vec<Ficha> {
    let mut v = Vec::new();
    let mut desde = None;
    for (i, c) in t.char_indices() {
        if c.is_alphanumeric() {
            desde.get_or_insert(i);
        } else if let Some(d) = desde.take() {
            v.push(Ficha {
                desde: d,
                hasta: i,
                norma: normal(&t[d..i]),
            });
        }
    }
    if let Some(d) = desde {
        v.push(Ficha {
            desde: d,
            hasta: t.len(),
            norma: normal(&t[d..]),
        });
    }
    v
}

/// Lo que puede ir entre dos palabras de un termino (un espacio, un guion);
/// una coma o un punto, no.
fn separa(s: &str) -> bool {
    s.chars().all(|c| c == ' ' || c == '-' || c == '_')
}

/// **Corrige `texto`** con `terminos` (ver la cabecera). Lo que no suena a
/// ninguno queda tal cual, letra a letra.
pub fn corregir(texto: &str, terminos: &[Termino]) -> Corregido {
    let igual = || Corregido {
        texto: texto.to_string(),
        cambios: Vec::new(),
    };
    if texto.trim().is_empty() || terminos.is_empty() {
        return igual();
    }
    let f = fichas(texto);
    let mut out = String::new();
    let mut cambios = Vec::new();
    let mut hecho = 0;
    let mut i = 0;
    while i < f.len() {
        let Some((n, t)) = buscar(texto, &f, i, terminos) else {
            i += 1;
            continue;
        };
        let ultima = &f[i + n - 1];
        let antes = &texto[f[i].desde..ultima.hasta];
        if antes != t.texto {
            out.push_str(&texto[hecho..f[i].desde]);
            out.push_str(&t.texto);
            hecho = ultima.hasta;
            cambios.push((antes.to_string(), t.texto.clone()));
        }
        i += n;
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

/// El termino que empieza en la palabra `i` (y cuantas palabras toma).
fn buscar<'a>(
    t: &str,
    f: &[Ficha],
    i: usize,
    terminos: &'a [Termino],
) -> Option<(usize, &'a Termino)> {
    let mut alcance = 1;
    while alcance < 3
        && i + alcance < f.len()
        && separa(&t[f[i + alcance - 1].hasta..f[i + alcance].desde])
    {
        alcance += 1;
    }
    for n in (1..=alcance).rev() {
        let trozo: Vec<&str> = (0..n).map(|k| f[i + k].norma.as_str()).collect();
        let junto = trozo.join(" ");
        // Lo que es una forma conocida de un termino vale siempre.
        if !terminos.iter().any(|x| x.formas_normales.contains(&junto)) {
            // Un tramo solo de palabras corrientes no es un nombre.
            if trozo.iter().all(|w| comun(w) || w.chars().count() <= 2) {
                continue;
            }
            // Ni uno que empieza o acaba en una corriente corta: «de dipsik»
            // toma «dipsik», no «de dipsik».
            if n > 1
                && [trozo[0], trozo[n - 1]]
                    .iter()
                    .any(|w| w.chars().count() <= 3 && (comun(w) || w.chars().count() <= 2))
            {
                continue;
            }
        }
        let compactado: String = trozo.concat();
        let k = clave(&junto);
        if k.chars().count() < 3 {
            continue;
        }
        let mut elegido: Option<&Termino> = None;
        let mut mejor = usize::MAX;
        let mut bien_escrito = false;
        for tm in terminos {
            if n > tm.palabras + 2 {
                continue;
            }
            // Ya esta bien escrito (quiza con otras mayusculas): una palabra
            // suelta se deja; varias se juntan.
            if compactado == tm.compacto && (n == 1 || n == tm.palabras) {
                if n == 1 {
                    bien_escrito = true;
                    break;
                }
                continue;
            }
            let d = distancia_a(&k, tm, n);
            if d < mejor {
                mejor = d;
                elegido = Some(tm);
            }
        }
        if bien_escrito {
            return None;
        }
        if let Some(tm) = elegido
            && mejor != usize::MAX
        {
            return Some((n, tm));
        }
    }
    None
}

/// Lo lejos que esta la clave `k` (de `n` palabras) de `tm`; `usize::MAX`
/// si no vale.
fn distancia_a(k: &str, tm: &Termino, n: usize) -> usize {
    let mut mejor = usize::MAX;
    let kl = k.chars().count();
    let k0 = k.chars().next();
    for c in &tm.claves {
        let cl = c.chars().count();
        // La primera letra, igual siempre.
        if c.is_empty() || k0 != c.chars().next() || kl.abs_diff(cl) > 2 {
            continue;
        }
        if fonetico::suenan_igual(k, c) {
            // Una palabra suelta que suena igual: si es corta, solo si es una
            // forma conocida.
            if n == 1 && kl < 5 && !tm.claves_de_formas.contains(c) {
                continue;
            }
            return 0;
        }
        if !tm.difuso {
            continue;
        }
        // Un plural no es otro nombre.
        if format!("{k}s") == *c || format!("{c}s") == k {
            continue;
        }
        let largo = kl.min(cl);
        let tope = if largo >= 10 {
            2
        } else if largo >= 6 {
            1
        } else {
            0
        };
        if tope == 0 {
            continue;
        }
        let d = fonetico::distancia_de_claves(k, c, tope);
        if d <= tope && d < mejor {
            mejor = d;
        }
    }
    mejor
}

/// Cuantos nombres del usuario se guardan como mucho.
pub const MAX_DEL_USUARIO: usize = 400;

/// **Los terminos de unos nombres** (sus archivos, chats): de cada uno, las
/// palabras que no son corrientes y tienen algo propio (mayusculas dentro,
/// cifras, o 5 letras o mas: «DeepSeek», «R1», «Juliaca») y el nombre
/// entero si es corto (de 2 a 3 palabras, con alguna asi: «Casa Pérez»).
/// Sin repetir, sin pasar de [`MAX_DEL_USUARIO`].
pub fn de_nombres<S: AsRef<str>>(nombres: &[S]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let empuja = |out: &mut Vec<String>, s: String| {
        if !out.contains(&s) {
            out.push(s);
        }
    };
    let de_base: HashSet<&str> = base().iter().map(|t| t.compacto.as_str()).collect();
    for n0 in nombres {
        if out.len() >= MAX_DEL_USUARIO {
            break;
        }
        let n = n0.as_ref().replace('_', " ");
        let n = n.trim();
        let brutas: Vec<&str> = n
            .split([' ', '-', '.', ',', '(', ')', '[', ']', '·'])
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .collect();
        let propias: Vec<&str> = brutas
            .iter()
            .copied()
            .filter(|w| {
                let norma = normal(w);
                let cs: Vec<char> = w.chars().collect();
                !norma.is_empty()
                    && !comun(&norma)
                    && norma.chars().any(char::is_alphabetic)
                    && (cs.iter().skip(1).any(|c| c.is_uppercase())
                        || (cs.iter().any(|c| c.is_numeric()) && cs.len() >= 3)
                        || norma.chars().count() >= 5)
                    && !de_base.contains(compacto(w).as_str())
                    && cs.len() <= 30
            })
            .collect();
        for p in &propias {
            empuja(&mut out, p.to_string());
        }
        if (2..=3).contains(&brutas.len()) && !propias.is_empty() && n.chars().count() <= 40 {
            empuja(&mut out, brutas.join(" "));
        }
    }
    out.truncate(MAX_DEL_USUARIO);
    out
}

/// **Los terminos de ahora**: los nombres del usuario (`de_nombres`) y la
/// base.
pub fn terminos<S: AsRef<str>>(nombres_del_usuario: &[S]) -> Vec<Termino> {
    de_nombres(nombres_del_usuario)
        .iter()
        .map(|n| Termino::del_usuario(n))
        .chain(base().iter().cloned())
        .collect()
}

#[cfg(test)]
mod pruebas {
    //! Las de `VocabularioDeVozTest.kt`.
    use super::*;

    fn corregido(t: &str) -> String {
        corregir(t, base()).texto
    }

    #[test]
    fn los_terminos_tecnicos_mal_transcritos() {
        for (oido, bien) in [
            (
                "busca el paper de dipsik en guardados",
                "busca el paper de DeepSeek en guardados",
            ),
            ("busca el paper de deep sick", "busca el paper de DeepSeek"),
            ("el paper de dip sik", "el paper de DeepSeek"),
            ("el paper de dipsic", "el paper de DeepSeek"),
            ("abre el informe de yemini", "abre el informe de Gemini"),
            ("pregúntale a chat yipiti", "pregúntale a ChatGPT"),
            ("el modelo de sap dos mil", "el modelo de SAP2000"),
            ("el plano de civil tres de", "el plano de Civil 3D"),
            ("exporta a itabs", "exporta a ETABS"),
            ("abre guit jab", "abre GitHub"),
            ("pásalo a paiton", "pásalo a Python"),
            ("el script de yava script", "el script de JavaScript"),
            ("lo dijo clod", "lo dijo Claude"),
        ] {
            assert_eq!(corregido(oido), bien, "{oido}");
        }
        let c = corregir("busca el paper de dipsik", base());
        assert_eq!(c.cambios, [("dipsik".to_string(), "DeepSeek".to_string())]);
    }

    #[test]
    fn el_castellano_normal_no_se_toca() {
        for f in [
            "llama a mamá esta tarde",
            "la llama del fuego",
            "de pie se quedó",
            "es un problema muy profundo, deep learning",
            "dice que sí",
            "el pitón es una serpiente",
            "la tecla de borrar",
            "pon el plano en la mesa",
            "está claro",
            "civil y penal",
            "en la nube",
            "ya mini",
            "dos mil euros",
            "el agua es muy deep",
            "la casa de Pedro",
            "busca la factura de la luz",
            "word",
            "abre el excel",
            "ponlo en seis",
            "open the door",
            "a deep sleep",
        ] {
            assert_eq!(corregido(f), f, "{f}");
        }
    }

    #[test]
    fn lo_bien_escrito_queda_y_el_espacio_se_junta() {
        assert_eq!(corregido("abre DeepSeek"), "abre DeepSeek");
        assert_eq!(corregido("abre deep seek"), "abre DeepSeek");
        assert!(corregir("abre DeepSeek", base()).cambios.is_empty());
    }

    #[test]
    fn los_nombres_del_usuario() {
        let nombres = de_nombres(&[
            "DeepSeek-R1 Incentivizing Reasoning",
            "Cimentación Juliaca",
            "Casa Pérez",
            "foto",
            "Presupuesto obra (1)",
        ]);
        assert!(nombres.iter().any(|n| n == "Incentivizing"), "{nombres:?}");
        assert!(nombres.iter().any(|n| n == "Juliaca"), "{nombres:?}");
        assert!(nombres.iter().any(|n| n == "Casa Pérez"), "{nombres:?}");
        assert!(
            !nombres
                .iter()
                .any(|n| n.eq_ignore_ascii_case("DeepSeek") || n == "foto")
        );
        let t: Vec<Termino> = nombres
            .iter()
            .map(|n| Termino::del_usuario(n))
            .chain(base().iter().cloned())
            .collect();
        assert_eq!(
            corregir("el plano de juliaka", &t).texto,
            "el plano de Juliaca"
        );
        assert_eq!(
            corregir("la obra de casa peres", &t).texto,
            "la obra de Casa Pérez"
        );
        assert_eq!(corregir("los presupuestos", &t).texto, "los presupuestos");
    }

    #[test]
    fn la_nota_para_el_modelo() {
        let c = corregir("busca el paper de dipsik", base());
        let nota = nota_para_el_modelo(&c.cambios).expect("nota");
        assert!(nota.contains("«dipsik» → «DeepSeek»"), "{nota}");
        assert_eq!(nota_para_el_modelo(&[]), None);
    }
}
