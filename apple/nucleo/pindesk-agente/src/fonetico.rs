//! **Cuanto se parecen dos nombres, tambien por como suenan** (Android
//! `agente/ParecidoFonetico.kt`, 0.241; el dueno: «le digo "busca el paper
//! de DeepSeek que tengo en mensajes guardados", lo entiende como "dipsik" y
//! me dice que no lo encuentra, pero si existe; esta buscando literalmente,
//! sin entender»).
//!
//! El nucleo compartido de la busqueda tolerante
//! ([`crate::busqueda_tolerante`]) y del vocabulario de la voz
//! ([`crate::vocabulario`]):
//!
//! - [`normal`]: minusculas, sin tildes, lo que no es letra ni cifra hecho
//!   espacio. [`compacto`]: ademas sin espacios («deep seek» = «deepseek» =
//!   «Deep-Seek»). [`palabras`] parte tambien las mayusculas de dentro
//!   («DeepSeek» → «deep», «seek») y el paso de letras a cifras («R1»,
//!   «SAP2000»).
//! - [`clave`]: **la clave fonetica español ↔ ingles**, para los nombres
//!   tecnicos en ingles dichos o escritos «a la española»: «ee», «ea» e «i» →
//!   i; «oo» → u; «au» → o; «ck», «k», «c» (de «ca», «co», «cu»), «q» → k;
//!   «c» de «ce»/«ci», «z» y «s» → s; «ph» → f; «sh» y «ch» → ch; «th» → t;
//!   «w», «wh» y «gu» (de «gua»/«guo») → u; «ll», la «y» ante vocal, la «j» y
//!   la «g» de «ge»/«gi» → y; la «y» del final → i; «v» → b; «x» → ks; la «h»
//!   muda; y sin letras repetidas. Al comparar ([`suenan_igual`]) no cuenta
//!   la «e» muda del final («Claude» = «clod»). Asi «dipsik», «deep sick»,
//!   «dip sik» y «DeepSeek» dan todos «dipsik».
//! - [`deletreos`]: una sigla («GPT») dicha letra a letra en ingles y en
//!   español («yipiti», «yepete»).
//! - [`distancia`] (Levenshtein con tope) y [`dice`] (los trigramas en
//!   comun), para lo que se parece sin ser igual.
//! - [`parecido`]: todo junto, de 0 a 1.
//!
//! Puro; las pruebas son las de `ParecidoFoneticoTest`.

use std::collections::HashSet;

/// **Minusculas sin tildes**, con lo que no es letra ni cifra hecho un
/// espacio, y sin espacios de mas.
pub fn normal(s: &str) -> String {
    let mut b = String::with_capacity(s.len());
    let mut espacio = true;
    let minus: String = s.chars().flat_map(char::to_lowercase).collect();
    for c in crate::texto::sin_marcas(&minus) {
        let l = match c {
            'ß' => 's',
            'ø' => 'o',
            'æ' => 'a',
            'œ' => 'o',
            'ł' => 'l',
            otra => otra,
        };
        if l.is_alphanumeric() {
            b.push(l);
            espacio = false;
        } else if !espacio {
            b.push(' ');
            espacio = true;
        }
    }
    b.trim_end().to_string()
}

/// [`normal`] sin espacios: «Deep Seek» = «deep-seek» = «deepseek».
pub fn compacto(s: &str) -> String {
    normal(s).replace(' ', "")
}

/// **Las palabras de `s`**, ya [`normal`]. Con `partir_mayusculas`, tambien
/// los trozos de dentro de una palabra con mayusculas o cifras
/// («DeepSeek-R1» → «deepseek», «r1», «deep», «seek»), sin repetir.
pub fn palabras(s: &str, partir_mayusculas: bool) -> Vec<String> {
    let enteras: Vec<String> = normal(s)
        .split(' ')
        .filter(|w| !w.is_empty())
        .map(String::from)
        .collect();
    if !partir_mayusculas {
        return enteras;
    }
    // Sin repetir con un conjunto: en un texto de miles de letras, mirar la
    // lista por cada palabra era cuadratico.
    let mut out: Vec<String> = Vec::with_capacity(enteras.len());
    let mut vistas: HashSet<String> = HashSet::with_capacity(enteras.len());
    for w in enteras {
        if vistas.insert(w.clone()) {
            out.push(w);
        }
    }
    for bruta in trozos_brutos(s) {
        let partes = partir_por_mayusculas(&bruta);
        if partes.len() > 1 {
            for p in partes {
                let n = normal(&p);
                if !n.is_empty() && vistas.insert(n.clone()) {
                    out.push(n);
                }
            }
        }
    }
    out
}

/// Las palabras tal cual se escribieron (con sus mayusculas), separadas por
/// lo que no es letra ni cifra.
pub(crate) fn trozos_brutos(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut b = String::new();
    for c in s.chars() {
        if c.is_alphanumeric() {
            b.push(c);
        } else if !b.is_empty() {
            v.push(std::mem::take(&mut b));
        }
    }
    if !b.is_empty() {
        v.push(b);
    }
    v
}

/// «DeepSeek» → «Deep», «Seek»; «SAP2000» → «SAP», «2000»; «ChatGPT» →
/// «Chat», «GPT»; «GPTModel» → «GPT», «Model».
pub fn partir_por_mayusculas(w: &str) -> Vec<String> {
    let c: Vec<char> = w.chars().collect();
    if c.len() < 3 {
        return vec![w.to_string()];
    }
    let mut v = Vec::new();
    let mut desde = 0;
    for i in 1..c.len() {
        let (a, x) = (c[i - 1], c[i]);
        let sig = c.get(i + 1).copied();
        let corte = (a.is_lowercase() && x.is_uppercase())
            || (a.is_alphabetic() && x.is_numeric())
            || (a.is_numeric() && x.is_alphabetic())
            // «GPTModel»: la ultima mayuscula de una sigla empieza la palabra
            // siguiente.
            || (a.is_uppercase() && x.is_uppercase() && sig.is_some_and(char::is_lowercase));
        if corte {
            v.push(c[desde..i].iter().collect::<String>());
            desde = i;
        }
    }
    v.push(c[desde..].iter().collect::<String>());
    v.retain(|s| !s.is_empty());
    v
}

fn vocal(c: Option<char>) -> bool {
    c.is_some_and(|c| "aeiou".contains(c))
}

/// Sin letras repetidas seguidas.
fn sin_repetidas(k: &str) -> String {
    let mut r = String::with_capacity(k.len());
    let mut antes = None;
    for c in k.chars() {
        if antes != Some(c) {
            r.push(c);
        }
        antes = Some(c);
    }
    r
}

/// **La clave fonetica de una palabra** ya [`normal`] (sin espacios). Ver
/// la cabecera.
pub fn clave_de_palabra(w0: &str) -> String {
    let w: Vec<char> = w0.chars().filter(|c| c.is_alphanumeric()).collect();
    if w.is_empty() {
        return String::new();
    }
    let mut b = String::with_capacity(w.len() + 2);
    let mut i = 0;
    while i < w.len() {
        let c = w[i];
        let sig = w.get(i + 1).copied();
        let tras = w.get(i + 2).copied();
        match c {
            'h' => {}
            'p' => {
                if sig == Some('h') {
                    b.push('f');
                    i += 1;
                } else {
                    b.push('p');
                }
            }
            's' => {
                if sig == Some('h') {
                    b.push('C');
                    i += 1;
                } else {
                    b.push('s');
                }
            }
            't' => {
                b.push('t');
                if sig == Some('h') {
                    i += 1;
                }
            }
            'w' => {
                b.push('u');
                if sig == Some('h') {
                    i += 1;
                }
            }
            'c' => match sig {
                Some('h') => {
                    b.push('C');
                    i += 1;
                }
                Some('k') => {
                    b.push('k');
                    i += 1;
                }
                Some('e' | 'i' | 'y') => b.push('s'),
                _ => b.push('k'),
            },
            'q' => {
                b.push('k');
                if sig == Some('u') && matches!(tras, Some('e' | 'i')) {
                    i += 1;
                }
            }
            'k' => b.push('k'),
            'g' => {
                if sig == Some('u') && matches!(tras, Some('e' | 'i')) {
                    b.push('g');
                    i += 1;
                } else if sig == Some('u') && matches!(tras, Some('a' | 'o')) && i == 0 {
                    b.push('u');
                    i += 1;
                } else if matches!(sig, Some('e' | 'i' | 'y')) {
                    b.push('Y');
                } else {
                    b.push('g');
                }
            }
            'j' => b.push('Y'),
            'l' => {
                if sig == Some('l') {
                    b.push('Y');
                    i += 1;
                } else {
                    b.push('l');
                }
            }
            'y' => {
                if sig.is_none() {
                    b.push('i');
                } else if vocal(sig) {
                    b.push('Y');
                } else {
                    b.push('i');
                }
            }
            'v' => b.push('b'),
            'z' => b.push('s'),
            'x' => {
                if i == 0 {
                    b.push('s');
                } else {
                    b.push_str("ks");
                }
            }
            'e' => {
                if matches!(sig, Some('e' | 'a')) {
                    b.push('i');
                    i += 1;
                } else {
                    b.push('e');
                }
            }
            'o' => {
                if sig == Some('o') {
                    b.push('u');
                    i += 1;
                } else {
                    b.push('o');
                }
            }
            'a' => {
                if sig == Some('u') {
                    b.push('o');
                    i += 1;
                } else {
                    b.push('a');
                }
            }
            otra => b.push(otra),
        }
        i += 1;
    }
    sin_repetidas(&b)
}

/// **La clave fonetica de `s` entera** (palabra a palabra y pegadas):
/// «deep sick» = «DeepSeek» = «dipsik».
pub fn clave(s: &str) -> String {
    let k: String = palabras(s, false)
        .iter()
        .map(|w| clave_de_palabra(w))
        .collect();
    // Lo pegado vuelve a quitar las repetidas de la union («dip» + «pik»).
    sin_repetidas(&k)
}

/// La clave sin la «e» muda del final («Claude» → «klode» → «klod»).
pub fn sin_e_final(k: &str) -> String {
    sin_e_final_en(k).to_string()
}

/// [`sin_e_final`] sin copiar: un trozo de `k` (la «e» es de un byte).
fn sin_e_final_en(k: &str) -> &str {
    let mut atras = k.chars().rev();
    let (ultima, penultima) = (atras.next(), atras.next());
    if ultima == Some('e') && !vocal(penultima) && k.chars().nth(3).is_some() {
        &k[..k.len() - 1]
    } else {
        k
    }
}

/// Si dos claves suenan igual: iguales, o iguales sin la «e» muda del final
/// («klode» y «klod»), de 3 o mas.
pub fn suenan_igual(ka: &str, kb: &str) -> bool {
    ka.chars().count().min(kb.chars().count()) >= 3
        && (ka == kb || sin_e_final_en(ka) == sin_e_final_en(kb))
}

/// La [`distancia`] entre dos claves, la menor con o sin la «e» muda del
/// final.
pub fn distancia_de_claves(ka: &str, kb: &str, tope: usize) -> usize {
    let d = distancia(ka, kb, tope);
    if d == 0 {
        return 0;
    }
    let (sa, sb) = (sin_e_final_en(ka), sin_e_final_en(kb));
    // Sin «e» muda en ninguna, la segunda cuenta seria la misma: no se repite
    // (Android 0.261, 63d4f82d).
    if sa.len() == ka.len() && sb.len() == kb.len() {
        return d;
    }
    d.min(distancia(sa, sb, tope))
}

/// Como se dice cada letra en ingles, escrito a la española.
fn letra_en(c: char) -> &'static str {
    match c {
        'a' => "ei",
        'b' => "bi",
        'c' => "si",
        'd' => "di",
        'e' => "i",
        'f' => "ef",
        'g' => "yi",
        'h' => "eich",
        'i' => "ai",
        'j' => "yei",
        'k' => "kei",
        'l' => "el",
        'm' => "em",
        'n' => "en",
        'o' => "ou",
        'p' => "pi",
        'q' => "kiu",
        'r' => "ar",
        's' => "es",
        't' => "ti",
        'u' => "iu",
        'v' => "bi",
        'w' => "dabliu",
        'x' => "eks",
        'y' => "uai",
        _ => "si",
    }
}

/// Y en español.
fn letra_es(c: char) -> &'static str {
    match c {
        'a' => "a",
        'b' => "be",
        'c' => "se",
        'd' => "de",
        'e' => "e",
        'f' => "efe",
        'g' => "je",
        'h' => "ache",
        'i' => "i",
        'j' => "jota",
        'k' => "ka",
        'l' => "ele",
        'm' => "eme",
        'n' => "ene",
        'o' => "o",
        'p' => "pe",
        'q' => "ku",
        'r' => "erre",
        's' => "ese",
        't' => "te",
        'u' => "u",
        'v' => "ube",
        'w' => "dobleube",
        'x' => "ekis",
        'y' => "ye",
        _ => "seta",
    }
}

/// Si `w` (tal cual) parece una sigla que se deletrea: 2 a 5 letras, todas
/// mayusculas, o sin ninguna vocal.
pub fn es_sigla(w: &str) -> bool {
    let n = w.chars().count();
    if !(2..=5).contains(&n) || !w.chars().all(char::is_alphabetic) {
        return false;
    }
    w.chars().all(char::is_uppercase) || !w.to_lowercase().chars().any(|c| "aeiouy".contains(c))
}

/// **`sigla` dicha letra a letra**, en ingles y en español («GPT» →
/// «yipiti», «jepete»).
pub fn deletreos(sigla: &str) -> Vec<String> {
    let s = compacto(sigla);
    if s.is_empty() || !s.chars().all(|c| c.is_ascii_lowercase()) {
        return Vec::new();
    }
    vec![
        s.chars().map(letra_en).collect(),
        s.chars().map(letra_es).collect(),
    ]
}

/// **Lo distintas que son `a` y `b`** (Levenshtein), parando en cuanto pasa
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
            let cambio = usize::from(a[i - 1] != b[j - 1]);
            ahora[j] = (antes[j] + 1)
                .min(ahora[j - 1] + 1)
                .min(antes[j - 1] + cambio);
            menor = menor.min(ahora[j]);
        }
        if menor > tope {
            return tope + 1;
        }
        std::mem::swap(&mut antes, &mut ahora);
    }
    antes[b.len()]
}

/// Los trigramas de `s` (ya compacto), con un borde a cada lado: «abc» →
/// « ab», «abc», «bc ».
pub fn trigramas(s: &str) -> HashSet<String> {
    if s.is_empty() {
        return HashSet::new();
    }
    let p: Vec<char> = format!(" {s} ").chars().collect();
    p.windows(3).map(|w| w.iter().collect()).collect()
}

/// **Los trigramas en comun** (Dice: 2·|A∩B| / (|A|+|B|)), de 0 a 1.
///
/// Lo mismo que con [`trigramas`], sin un conjunto de cadenas por palabra
/// comparada (Android 0.261, 63d4f82d): cada trigrama es un numero (tres
/// letras de 21 bits); ordenados y sin repetir, los comunes se cuentan de
/// una pasada.
pub fn dice(a: &str, b: &str) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let (ta, tb) = (trigramas_en_numeros(a), trigramas_en_numeros(b));
    let (mut i, mut j, mut comunes) = (0, 0, 0usize);
    while i < ta.len() && j < tb.len() {
        match ta[i].cmp(&tb[j]) {
            std::cmp::Ordering::Equal => {
                comunes += 1;
                i += 1;
                j += 1;
            }
            std::cmp::Ordering::Less => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    2.0 * comunes as f64 / (ta.len() + tb.len()) as f64
}

/// Los [`trigramas`] de `s` (no vacio) como numeros, ordenados y sin repetir.
fn trigramas_en_numeros(s: &str) -> Vec<u64> {
    let c: Vec<u64> = s.chars().map(|c| u64::from(u32::from(c))).collect();
    let borde = u64::from(u32::from(' '));
    let letra = |k: usize| c.get(k).copied().unwrap_or(borde);
    let mut v: Vec<u64> = (0..c.len())
        .map(|i| {
            let antes = if i == 0 { borde } else { c[i - 1] };
            (antes << 42) | (c[i] << 21) | letra(i + 1)
        })
        .collect();
    v.sort_unstable();
    v.dedup();
    v
}

/// **Cuanto se parecen dos palabras o nombres cortos** (de 0 a 1): 1
/// iguales ([`compacto`]); 0,9 si uno empieza por el otro (de 4 letras o
/// mas); 0,88 si suenan igual ([`clave`]); 0,75 o 0,62 si suenan casi igual
/// (una o dos letras de la clave, segun lo larga); si no, por los trigramas
/// de la clave.
pub fn parecido(a: &str, b: &str) -> f64 {
    parecido_hecho(&compacto(a), &clave(a), &compacto(b), &clave(b))
}

/// [`parecido`] con lo [`compacto`] y la [`clave`] de cada uno ya hechos
/// (para buscar en muchos sin rehacerlos).
pub fn parecido_hecho(ca: &str, ka: &str, cb: &str, kb: &str) -> f64 {
    if ca.is_empty() || cb.is_empty() {
        return 0.0;
    }
    if ca == cb {
        return 1.0;
    }
    let corta = ca.chars().count().min(cb.chars().count());
    if corta >= 4 && (ca.starts_with(cb) || cb.starts_with(ca)) {
        return 0.9;
    }
    if ka.is_empty() || kb.is_empty() {
        return 0.0;
    }
    if suenan_igual(ka, kb) {
        return 0.88;
    }
    let (la, lb) = (ka.chars().count(), kb.chars().count());
    let k = la.min(lb);
    if la.abs_diff(lb) > 3 {
        return 0.0;
    }
    let d = distancia_de_claves(ka, kb, 2);
    if d <= 1 && k >= 4 {
        return 0.75;
    }
    if d <= 2 && k >= 7 {
        return 0.62;
    }
    if k < 4 {
        return 0.0;
    }
    let t = dice(ka, kb);
    if t >= 0.45 { 0.6 * t } else { 0.0 }
}

#[cfg(test)]
mod pruebas {
    //! Las de `ParecidoFoneticoTest.kt`.
    use super::*;

    fn suena(a: &str, b: &str) -> bool {
        suenan_igual(&clave(a), &clave(b))
    }

    #[test]
    fn normal_y_compacto() {
        assert_eq!(normal("DeepSeek-R1.pdf"), "deepseek r1 pdf");
        assert_eq!(normal("  Cimentación   PILOTES!! "), "cimentacion pilotes");
        assert_eq!(compacto("Deep Seek"), "deepseek");
        assert_eq!(compacto("deep-seek"), "deepseek");
        assert_eq!(
            normal("Técnicas de Demonstração"),
            "tecnicas de demonstracao"
        );
        assert_eq!(normal("Straße"), "strase");
    }

    #[test]
    fn palabras_partidas_por_mayusculas_y_cifras() {
        assert_eq!(partir_por_mayusculas("DeepSeek"), ["Deep", "Seek"]);
        assert_eq!(partir_por_mayusculas("SAP2000"), ["SAP", "2000"]);
        assert_eq!(partir_por_mayusculas("ChatGPT"), ["Chat", "GPT"]);
        assert_eq!(partir_por_mayusculas("GPTModel"), ["GPT", "Model"]);
        let p = palabras("DeepSeek-R1 paper", true);
        for w in ["deepseek", "r1", "paper", "deep", "seek"] {
            assert!(p.iter().any(|x| x == w), "{p:?}");
        }
    }

    #[test]
    fn deepseek_como_lo_escribe_un_reconocedor_en_espanol() {
        let k = clave("DeepSeek");
        assert_eq!(k, "dipsik");
        for oido in [
            "dipsik",
            "dipsic",
            "deep sick",
            "dip sik",
            "deep sik",
            "dip seek",
            "deep seek",
            "Dipsik",
            "DIP SIC",
        ] {
            assert_eq!(clave(oido), k, "{oido}");
        }
    }

    #[test]
    fn nombres_tecnicos_en_ingles_dichos_en_espanol() {
        for (a, b) in [
            ("yemini", "Gemini"),
            ("jemini", "Gemini"),
            ("llama", "yama"),
            ("Claude", "clod"),
            ("Claude", "claud"),
            ("guord", "Word"),
            ("Phyton", "fiton"),
            ("Python", "piton"),
            ("revit", "rebit"),
            ("chat", "shat"),
            ("Thomas", "tomas"),
            ("whisper", "uisper"),
            ("quick", "kik"),
            ("canvas", "kanbas"),
            ("zotero", "sotero"),
            ("happy", "api"),
            ("google", "gugle"),
            ("sik", "seek"),
            ("bim", "BIM"),
        ] {
            assert!(suena(a, b), "{a} ~ {b}: {} {}", clave(a), clave(b));
        }
    }

    #[test]
    fn lo_distinto_no_suena_igual() {
        assert!(!suena("dipsik", "deep learning"));
        assert!(!suena("casa", "cosa"));
        assert!(!suena("Gemini", "Germany"));
        assert!(!suena("clase", "Claude"));
        assert!(!suena("pero", "perros"));
    }

    #[test]
    fn siglas_deletreadas() {
        assert!(es_sigla("GPT"));
        assert!(es_sigla("BIM"));
        assert!(!es_sigla("Revit"));
        let d = deletreos("GPT");
        assert_eq!(clave(&d[0]), clave("yipiti"));
        assert!(suena(&d[1], "jepete"));
    }

    #[test]
    fn distancia_y_trigramas() {
        assert_eq!(distancia("abc", "abc", 3), 0);
        assert_eq!(distancia("itabs", "etabs", 3), 1);
        assert_eq!(distancia("a", "abcdefgh", 2), 3);
        assert!((dice("deepseek", "deepseek") - 1.0).abs() < 1e-9);
        assert!(dice("deepseek", "deepsek") > 0.6);
        assert!(dice("deepseek", "presupuesto") < 0.2);
    }

    #[test]
    fn parecido_de_cero_a_uno() {
        assert!((parecido("Deep Seek", "deepseek") - 1.0).abs() < 1e-9);
        assert!((parecido("deep", "deepseek") - 0.9).abs() < 1e-9);
        assert!((parecido("dipsik", "DeepSeek") - 0.88).abs() < 1e-9);
        assert!(parecido("itabs", "ETABS") >= 0.75);
        assert!(parecido("dipsek", "DeepSeek") >= 0.75);
        assert_eq!(parecido("factura", "DeepSeek"), 0.0);
        assert_eq!(parecido("", "DeepSeek"), 0.0);
    }

    // ---------------------------------------------- lo de antes de optimizar

    fn dice_de_antes(a: &str, b: &str) -> f64 {
        let (ta, tb) = (trigramas(a), trigramas(b));
        if ta.is_empty() || tb.is_empty() {
            return 0.0;
        }
        2.0 * ta.iter().filter(|t| tb.contains(*t)).count() as f64 / (ta.len() + tb.len()) as f64
    }

    fn sin_e_final_de_antes(k: &str) -> String {
        let c: Vec<char> = k.chars().collect();
        if c.len() >= 4 && c[c.len() - 1] == 'e' && !vocal(Some(c[c.len() - 2])) {
            c[..c.len() - 1].iter().collect()
        } else {
            k.to_string()
        }
    }

    fn distancia_de_claves_de_antes(ka: &str, kb: &str, tope: usize) -> usize {
        distancia(ka, kb, tope).min(distancia(
            &sin_e_final_de_antes(ka),
            &sin_e_final_de_antes(kb),
            tope,
        ))
    }

    /// Palabras al azar de pocas letras (para que se repitan trigramas),
    /// con alguna tilde, la «e» del final y letras de fuera del plano basico.
    fn palabras_al_azar(n: usize) -> Vec<String> {
        let letras = ['a', 'e', 'k', 's', 'd', 'p', 'i', 'é', 'ñ', ' ', '😀', 'e'];
        let mut x: u64 = 99;
        (0..n)
            .map(|_| {
                x = x
                    .wrapping_mul(6_364_136_223_846_793_005)
                    .wrapping_add(1_442_695_040_888_963_407);
                let largo = (x >> 60) as usize;
                (0..largo)
                    .map(|k| letras[((x >> (k * 4 % 56)) & 0xff) as usize % letras.len()])
                    .collect()
            })
            .collect()
    }

    #[test]
    fn dice_y_la_distancia_de_claves_dan_lo_mismo_que_antes() {
        let p = palabras_al_azar(400);
        for a in &p {
            assert_eq!(sin_e_final(a), sin_e_final_de_antes(a), "{a}");
            for b in p.iter().take(120) {
                assert_eq!(
                    dice(a, b).to_bits(),
                    dice_de_antes(a, b).to_bits(),
                    "{a} / {b}"
                );
                for tope in [0, 1, 2, 5] {
                    assert_eq!(
                        distancia_de_claves(a, b, tope),
                        distancia_de_claves_de_antes(a, b, tope),
                        "{a} / {b} / {tope}"
                    );
                }
            }
        }
        for (a, b) in [
            ("klode", "klod"),
            ("dipsike", "dipsik"),
            ("", "x"),
            ("abc", ""),
        ] {
            assert_eq!(dice(a, b).to_bits(), dice_de_antes(a, b).to_bits());
            assert_eq!(
                distancia_de_claves(a, b, 2),
                distancia_de_claves_de_antes(a, b, 2)
            );
        }
    }

    /// `cargo test -p pindesk-agente fonetico::pruebas::medida -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn medida() {
        let p: Vec<String> = palabras_al_azar(300)
            .into_iter()
            .map(|w| compacto(&w))
            .collect();
        let t = std::time::Instant::now();
        let mut s = 0.0;
        for a in &p {
            for b in &p {
                s += dice_de_antes(a, b);
            }
        }
        let antes = t.elapsed();
        let t = std::time::Instant::now();
        for a in &p {
            for b in &p {
                s += dice(a, b);
            }
        }
        let ahora = t.elapsed();
        println!("dice 300x300: antes {antes:?}, ahora {ahora:?} ({s})");
    }
}
