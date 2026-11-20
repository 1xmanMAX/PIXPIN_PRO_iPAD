//! **La respuesta en trozos para la voz, segun llega** (Android `1bd0915e`,
//! `agente/TroceoDeVoz.kt`; el dueno: «que no espere a la frase entera: en
//! cuanto lleguen las primeras palabras, que empiece a leer, y luego trozo a
//! trozo sin parar»).
//!
//! - **El primero, corto**: en cuanto hay [`PRIMERO_MIN_PALABRAS`] palabras y
//!   una coma (o fin de frase), o como mucho [`PRIMERO_MAX_PALABRAS`]. Asi la
//!   voz empieza con lo primero que llega del modelo.
//! - **Los siguientes, mas largos** ([`LUEGO_MIN_PALABRAS`] a
//!   [`LUEGO_MAX_PALABRAS`]), para que suene natural.
//! - **Donde se corta**, de mejor a peor: el fin de una frase siempre; una
//!   coma, «;», «:» o una raya pasado el minimo; y, llegado al maximo sin
//!   nada de eso, antes de una conjuncion o entre dos palabras cualesquiera
//!   que no sean un articulo, una preposicion o un numero.
//! - **Lo que no se parte**: numeros («3,5», «1.000», «10:30»), abreviaturas
//!   («Sr.», «p. ej.», «etc.»), las direcciones, los marcadores de lista
//!   («1.») y el markdown abierto (un enlace `[…](…)`, un `codigo`). El
//!   markdown se quita para decirlo.
//!
//! Puro: [`TroceoDeVoz::meter`] con cada trozo del modelo y
//! [`TroceoDeVoz::acabar`] al final. Las pruebas son las de Android
//! (`TroceoDeVozTest`).

/// El primer trozo: de 5 a 8 palabras.
pub const PRIMERO_MIN_PALABRAS: usize = 5;
pub const PRIMERO_MAX_PALABRAS: usize = 8;
/// Los siguientes: de 8 a 14 palabras (unas diez).
pub const LUEGO_MIN_PALABRAS: usize = 8;
pub const LUEGO_MAX_PALABRAS: usize = 14;
/// Pasado el maximo sin ningun sitio bueno, cuantas palabras mas se esperan
/// antes de cortar donde sea.
pub const DE_MAS_SIN_SITIO: usize = 3;

/// Un trozo para decir; `acaba_frase` si acaba en fin de frase (ahi se
/// puede parar de hablar sin dejarla a medias).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trozo {
    pub texto: String,
    pub acaba_frase: bool,
}

/// **El troceo**.
#[derive(Debug, Clone, Default)]
pub struct TroceoDeVoz {
    llegado: String,
    dados: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Sitio {
    No,
    Palabra,
    Conjuncion,
    Clausula,
    Frase,
}

struct PalabraDe<'a> {
    desde: usize,
    hasta: usize,
    texto: &'a str,
    tras: &'a str,
    entera: bool,
}

const CIERRES: &[char] = &['"', '\'', '»', '”', '’', ')', ']', '*', '_', '`'];

const ABREVIATURAS: &[&str] = &[
    "sr", "sra", "srta", "dr", "dra", "etc", "ej", "pág", "pag", "págs", "núm", "num", "aprox",
    "tel", "av", "avda", "ud", "uds", "vd", "vds", "dña", "dn", "lic", "ing", "prof", "arq", "cap",
    "fig", "vol", "art", "admón", "mr", "mrs", "ms", "st", "vs", "approx", "jr", "inc", "ltd",
    "dept",
];
/// Las abreviaturas que, al acabar, suelen cerrar una lista: como una coma.
const COMO_COMA: [&str; 1] = ["etc"];

/// Las que van delante de lo que sigue: antes de ellas se corta bien.
const CONJUNCIONES: &[&str] = &[
    "y", "e", "o", "u", "pero", "aunque", "porque", "pues", "que", "cuando", "donde", "mientras",
    "sino", "entonces", "así", "asi", "luego", "después", "despues", "además", "ademas", "si",
    "and", "but", "or", "so", "because", "which", "that", "when", "while", "then", "although",
    "if", "where",
];

/// Tras ellas no se corta: un articulo, una preposicion, un posesivo… se
/// quedarian colgando (mas las conjunciones).
const NO_SE_CORTA_TRAS: &[&str] = &[
    "el", "la", "los", "las", "un", "una", "unos", "unas", "lo", "al", "del", "de", "a", "en",
    "con", "por", "para", "sin", "sobre", "entre", "hasta", "desde", "hacia", "según", "segun",
    "mi", "mis", "tu", "tus", "su", "sus", "nuestro", "nuestra", "este", "esta", "ese", "esa",
    "aquel", "aquella", "muy", "más", "mas", "menos", "tan", "no", "se", "me", "te", "le", "les",
    "nos", "os", "ya", "the", "an", "of", "to", "in", "on", "at", "for", "with", "from", "by",
    "my", "your", "his", "her", "its", "our", "their", "this", "these", "those", "very", "more",
    "not", "is", "are", "was", "be", "will", "can", "i", "you", "we", "it",
];

fn normal(w: &str) -> String {
    w.trim_matches(|c: char| !c.is_alphanumeric())
        .to_lowercase()
}

fn es_conjuncion(w: &str) -> bool {
    CONJUNCIONES.contains(&w)
}

fn no_se_corta_tras(w: &str) -> bool {
    NO_SE_CORTA_TRAS.contains(&w) || es_conjuncion(w)
}

/// «1.», «12)» al principio de una linea.
fn marca_de_lista(w: &str) -> bool {
    let cifras = w.chars().take_while(char::is_ascii_digit).count();
    (1..=3).contains(&cifras) && matches!(&w[cifras..], "." | ")")
}

fn es_abreviatura(w: &str) -> bool {
    let sin_punto = w
        .trim_end_matches('.')
        .trim_start_matches(|c: char| !c.is_alphanumeric());
    if sin_punto.is_empty() {
        return false;
    }
    // «e.g.», «i.e.», «p.ej.», «EE.UU.»: con puntos dentro y trozos cortos.
    if sin_punto.contains('.') {
        return sin_punto.chars().any(char::is_alphabetic)
            && sin_punto.split('.').all(|p| p.chars().count() <= 3);
    }
    let l = sin_punto.to_lowercase();
    if ABREVIATURAS.contains(&l.as_str()) {
        return true;
    }
    // Una letra suelta («J. Smith», «p. ej.»), salvo las que son palabra.
    let mut cs = l.chars();
    matches!((cs.next(), cs.next()), (Some(c), None) if c.is_alphabetic() && !"yoaeui".contains(c))
}

/// **El trozo, para decirlo**: sin markdown ni las marcas de turno.
pub fn limpio(t: &str) -> String {
    let dicho = crate::agente::para_decir(t);
    dicho
        .replace(['●', '◐', '○'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

impl TroceoDeVoz {
    pub fn nuevo() -> TroceoDeVoz {
        TroceoDeVoz::default()
    }

    /// Los trozos ya dados.
    pub fn dados(&self) -> usize {
        self.dados
    }

    /// **Llega texto del modelo**: los trozos que ya se pueden decir.
    pub fn meter(&mut self, t: &str) -> Vec<Trozo> {
        if t.is_empty() {
            return Vec::new();
        }
        self.llegado.push_str(t);
        self.sacar(false)
    }

    /// **Acabo la respuesta**: lo que quedaba, en trozos.
    pub fn acabar(&mut self) -> Vec<Trozo> {
        let mut salida = self.sacar(true);
        let resto = limpio(&std::mem::take(&mut self.llegado));
        if !resto.trim().is_empty() {
            salida.push(Trozo {
                texto: resto,
                acaba_frase: true,
            });
            self.dados += 1;
        }
        salida
    }

    fn sacar(&mut self, al_final: bool) -> Vec<Trozo> {
        let mut salida = Vec::new();
        loop {
            let (min, max) = if self.dados == 0 {
                (PRIMERO_MIN_PALABRAS, PRIMERO_MAX_PALABRAS)
            } else {
                (LUEGO_MIN_PALABRAS, LUEGO_MAX_PALABRAS)
            };
            let Some((hasta, acaba_frase)) = corte(&self.llegado, min, max, al_final) else {
                break;
            };
            let texto = limpio(&self.llegado[..hasta]);
            self.llegado.drain(..hasta);
            if !texto.trim().is_empty() {
                salida.push(Trozo { texto, acaba_frase });
                self.dados += 1;
            }
        }
        salida
    }
}

fn palabras_de(t: &str, al_final: bool) -> Vec<PalabraDe<'_>> {
    let mut v = Vec::new();
    let n = t.len();
    let mut i = 0;
    let blanco_en = |i: usize| t[i..].chars().next().is_some_and(char::is_whitespace);
    let avanza = |i: usize| i + t[i..].chars().next().map_or(1, char::len_utf8);
    while i < n {
        while i < n && blanco_en(i) {
            i = avanza(i);
        }
        if i >= n {
            break;
        }
        let desde = i;
        while i < n && !blanco_en(i) {
            i = avanza(i);
        }
        let hasta = i;
        while i < n && blanco_en(i) {
            i = avanza(i);
        }
        let tras = &t[hasta..i];
        v.push(PalabraDe {
            desde,
            hasta,
            texto: &t[desde..hasta],
            tras,
            entera: !tras.is_empty() || al_final,
        });
    }
    v
}

fn es_primera_de_linea(t: &str, desde: usize) -> bool {
    let antes = t[..desde].trim_end_matches([' ', '\t']);
    antes.is_empty() || antes.ends_with('\n')
}

fn sitio_tras(
    p: &PalabraDe<'_>,
    siguiente: Option<&PalabraDe<'_>>,
    primera_de_linea: bool,
) -> Sitio {
    let w = p.texto;
    if primera_de_linea && marca_de_lista(w) {
        return Sitio::No;
    }
    if w.chars().all(|c| "-*+#>".contains(c)) {
        return Sitio::No;
    }
    if p.tras.contains('\n') {
        return Sitio::Frase;
    }
    let sin_cierre = w.trim_end_matches(CIERRES);
    let Some(ultima) = sin_cierre.chars().last() else {
        return Sitio::Palabra;
    };
    if ".!?…".contains(ultima) {
        if ultima == '.' && es_abreviatura(sin_cierre) {
            let l = sin_cierre.to_lowercase();
            return if COMO_COMA.contains(&l.trim_end_matches('.')) {
                Sitio::Clausula
            } else {
                Sitio::No
            };
        }
        return Sitio::Frase;
    }
    if ",;:".contains(ultima) || w == "—" || w == "–" {
        return Sitio::Clausula;
    }
    if let Some(s) = siguiente
        && es_conjuncion(&normal(s.texto))
    {
        return Sitio::Conjuncion;
    }
    let nw = normal(w);
    if nw.is_empty()
        || no_se_corta_tras(&nw)
        || w.chars().any(|c| c.is_ascii_digit())
        || nw.chars().count() == 1
    {
        return Sitio::No;
    }
    // Sin saber aun la de detras, no; antes de un numero tampoco.
    match siguiente {
        None => Sitio::No,
        Some(s) if s.texto.chars().next().is_some_and(|c| c.is_ascii_digit()) => Sitio::No,
        _ => Sitio::Palabra,
    }
}

/// **Donde cortar** en `t` (hasta ahi es el trozo) y si acaba frase, o
/// `None` si aun no se sabe.
fn corte(t: &str, min: usize, max: usize, al_final: bool) -> Option<(usize, bool)> {
    let palabras = palabras_de(t, al_final);
    if palabras.is_empty() {
        return None;
    }
    let mut en_codigo = false;
    let mut corchetes: i64 = 0;
    let mut en_direccion = false;
    let mut sitios: Vec<(usize, Sitio, usize)> = Vec::new();
    for (i, p) in palabras.iter().enumerate() {
        if !p.entera {
            break;
        }
        // El markdown que deja algo abierto: no se corta dentro.
        en_codigo ^= p.texto.matches('`').count() % 2 == 1;
        corchetes = (corchetes + p.texto.matches('[').count() as i64
            - p.texto.matches(']').count() as i64)
            .max(0);
        if p.texto.contains("](") {
            en_direccion = true;
        }
        if en_direccion {
            let despues = p.texto.split_once("](").map_or(p.texto, |x| x.1);
            if despues.contains(')') {
                en_direccion = false;
            }
        }
        let n = i + 1;
        let siguiente = palabras.get(i + 1).filter(|s| s.entera || al_final);
        let sitio = if en_codigo || corchetes > 0 || en_direccion {
            Sitio::No
        } else {
            sitio_tras(p, siguiente, es_primera_de_linea(t, p.desde))
        };
        let hasta = p.hasta;
        if sitio == Sitio::Frase {
            return Some((hasta, true));
        }
        if sitio == Sitio::Clausula && n >= min {
            return Some((hasta, false));
        }
        sitios.push((n, sitio, hasta));
        // Al maximo sin saber aun la palabra de detras: se espera a ella.
        if n >= max && siguiente.is_none() && !al_final && n < max + DE_MAS_SIN_SITIO {
            return None;
        }
        if n >= max {
            let tramo = sitios.iter().filter(|s| s.0 >= min);
            let mejor = tramo
                .clone()
                .rev()
                .find(|s| s.1 == Sitio::Conjuncion)
                .or_else(|| tramo.rev().find(|s| s.1 == Sitio::Palabra));
            if let Some(m) = mejor {
                return Some((m.2, false));
            }
            if n >= max + DE_MAS_SIN_SITIO && sitio != Sitio::No {
                return Some((hasta, false));
            }
            if n >= max + 2 * DE_MAS_SIN_SITIO {
                return Some((hasta, false));
            }
        }
    }
    None
}

/// **Lo que se retiene de la primera vuelta antes de empezar a decirlo**
/// (Android: de 100 a 36 letras, unas seis palabras): lo justo para ver que
/// no es lo de antes de una herramienta. Si lo parece, 100, como antes.
pub const RETENER_LETRAS: usize = 36;
pub const RETENER_LETRAS_SI_LO_PARECE: usize = 100;

/// Si lo primero que escribe suena a lo de antes de una herramienta («voy a
/// abrir…», «let me check…») o a hablar consigo mismo («mmm», «espera»).
pub fn parece_antes_de_herramienta(t: &str) -> bool {
    let s = t
        .trim_start()
        .trim_start_matches(['¡', '¿'])
        .trim_start()
        .to_lowercase();
    // Lo que acaba en una palabra entera (detras, ni letra ni cifra).
    let entera = |resto: &str| !resto.chars().next().is_some_and(char::is_alphanumeric);
    const FIJOS: &[&str] = &[
        "voy a",
        "vamos a",
        "dejame",
        "déjame",
        "un momento",
        "un segundo",
        "primero",
        "ahora voy",
        "ahora abro",
        "ahora busco",
        "ahora miro",
        "ahora lo",
        "buscando",
        "abriendo",
        "mirando",
        "leyendo",
        "no,",
        "espera",
        "perdon",
        "perdón",
        "lo intento",
        "wait",
        "actually",
        "a ver",
        "let me",
        "i'll",
        "ill",
        "i will",
        "first",
        "one moment",
        "looking",
        "opening",
        "searching",
        "vale voy",
        "vale lo",
        "vale abro",
        "vale busco",
        "ok let",
        "okay let",
    ];
    for f in FIJOS {
        if let Some(resto) = s.strip_prefix(f)
            && (f.ends_with(',') || entera(resto))
        {
            return true;
        }
    }
    // «vale, voy…», «ok, lo…», «okey i…».
    for (a, bs) in [
        ("vale", &["voy", "lo", "abro", "busco"][..]),
        ("ok", &["voy", "lo", "let", "i"][..]),
        ("okay", &["voy", "lo", "let", "i"][..]),
        ("okey", &["voy", "lo", "let", "i"][..]),
    ] {
        if let Some(r) = s.strip_prefix(a) {
            let r = r.strip_prefix(',').unwrap_or(r);
            if let Some(r) = r.strip_prefix(' ')
                && bs.iter().any(|b| r.strip_prefix(b).is_some_and(entera))
            {
                return true;
            }
        }
    }
    // «mmm», «mh», «hmm», «eh».
    let primera: String = s.chars().take_while(|c| c.is_alphabetic()).collect();
    let solo = |p: &str, a: char, b: char| {
        let mut cs = p.chars().peekable();
        let mut n = 0;
        while cs.peek() == Some(&a) {
            cs.next();
            n += 1;
        }
        n > 0 && cs.all(|c| c == b)
    };
    !primera.is_empty()
        && (solo(&primera, 'm', 'h')
            || (primera.starts_with('h')
                && solo(primera.trim_start_matches('h'), 'm', 'm')
                && primera.contains('m'))
            || (primera.starts_with('e')
                && primera.len() > 1
                && primera[1..].chars().all(|c| c == 'h')))
}

/// Hasta cuantas letras se retiene lo primero de `t`.
pub fn retener_hasta(t: &str) -> usize {
    if parece_antes_de_herramienta(t) {
        RETENER_LETRAS_SI_LO_PARECE
    } else {
        RETENER_LETRAS
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Mete `texto` como llega del modelo (a trozos de `paso` letras).
    fn trocear(texto: &str, paso: usize) -> (Vec<String>, Vec<String>) {
        let mut t = TroceoDeVoz::nuevo();
        let mut antes = Vec::new();
        let letras: Vec<char> = texto.chars().collect();
        for c in letras.chunks(paso) {
            let s: String = c.iter().collect();
            antes.extend(t.meter(&s).into_iter().map(|x| x.texto));
        }
        (antes, t.acabar().into_iter().map(|x| x.texto).collect())
    }

    fn palabras(t: &str) -> usize {
        t.split_whitespace()
            .filter(|w| w.chars().any(char::is_alphanumeric))
            .count()
    }

    fn todo(r: &(Vec<String>, Vec<String>)) -> String {
        r.0.iter()
            .chain(&r.1)
            .cloned()
            .collect::<Vec<_>>()
            .join(" ")
    }

    #[test]
    fn el_primero_sale_en_cuanto_hay_cinco_palabras_y_una_coma() {
        let mut t = TroceoDeVoz::nuevo();
        assert!(t.meter("Claro, ya abrí el ").is_empty());
        assert!(t.meter("documento").is_empty());
        let primero = t.meter(" del contrato, y te ");
        assert_eq!(
            primero.iter().map(|x| x.texto.as_str()).collect::<Vec<_>>(),
            ["Claro, ya abrí el documento del contrato,"]
        );
        assert!(!primero[0].acaba_frase);
    }

    #[test]
    fn una_frase_corta_sale_entera_al_momento() {
        let mut t = TroceoDeVoz::nuevo();
        let r = t.meter("Hecho. Ahora");
        assert_eq!(r[0].texto, "Hecho.");
        assert_eq!(r.len(), 1);
        assert!(r[0].acaba_frase);
        assert_eq!(t.acabar()[0].texto, "Ahora");
    }

    #[test]
    fn sin_comas_el_primero_no_pasa_de_ocho_palabras_y_no_corta_tras_un_articulo() {
        let texto = "He encontrado tres documentos que hablan del presupuesto de la obra nueva en los chats de esta semana";
        let r = trocear(texto, 3);
        let primero = &r.0[0];
        assert!((5..=8).contains(&palabras(primero)), "{primero}");
        assert_eq!(
            primero,
            "He encontrado tres documentos que hablan del presupuesto"
        );
        assert_eq!(todo(&r), texto);
    }

    #[test]
    fn los_siguientes_van_de_unas_diez_palabras() {
        let texto = "Te resumo el documento. El contrato fija la entrega para el quince de marzo y una penalización del dos por ciento \
            por cada semana de retraso que se acumule hasta un máximo del diez por ciento del total pactado entre las partes \
            firmantes del acuerdo.";
        let r = trocear(texto, 3);
        let trozos: Vec<String> = r.0.iter().chain(&r.1).cloned().collect();
        assert_eq!(trozos[0], "Te resumo el documento.");
        for t in &trozos[1..trozos.len() - 1] {
            assert!(
                (3..=LUEGO_MAX_PALABRAS + DE_MAS_SIN_SITIO).contains(&palabras(t)),
                "«{t}» ({})",
                palabras(t)
            );
        }
        assert_eq!(trozos.join(" "), texto);
    }

    #[test]
    fn en_ingles_igual() {
        let r = trocear(
            "Sure, I opened the budget spreadsheet for you and highlighted the totals that changed since last week.",
            3,
        );
        let trozos: Vec<String> = r.0.iter().chain(&r.1).cloned().collect();
        assert_eq!(
            trozos[0].split(" and").next().unwrap(),
            "Sure, I opened the budget spreadsheet for you"
        );
        assert!((5..=8).contains(&palabras(&trozos[0])), "{}", trozos[0]);
        assert!(trozos.last().unwrap().ends_with("week."));
    }

    #[test]
    fn no_parte_numeros_abreviaturas_ni_direcciones() {
        let mut t = TroceoDeVoz::nuevo();
        let mut dichos = Vec::new();
        let texto = "El Sr. García pagó 1.250,50 euros el 3.5 de marzo a las 10:30, p. ej. en www.pindesk.com. Luego ";
        let letras: Vec<char> = texto.chars().collect();
        for c in letras.chunks(2) {
            dichos.extend(
                t.meter(&c.iter().collect::<String>())
                    .into_iter()
                    .map(|x| x.texto),
            );
        }
        dichos.extend(t.acabar().into_iter().map(|x| x.texto));
        let junto = dichos.join(" | ");
        assert!(!junto.contains("Sr. |"), "{junto}");
        assert!(
            !junto.contains("p. |") && !junto.contains("ej. |"),
            "{junto}"
        );
        for x in ["1.250,50", "3.5", "10:30", "www.pindesk.com"] {
            assert!(dichos.iter().any(|d| d.contains(x)), "{junto}");
        }
        assert!(dichos[0].starts_with("El Sr. García"), "{junto}");
    }

    #[test]
    fn un_numero_no_se_queda_colgado() {
        let r = trocear(
            "Tienes una reunión mañana a las 5 de la tarde con el equipo de obra en la oficina central",
            3,
        );
        let p = &r.0[0];
        assert!(
            !(p.ends_with(" las") || p.ends_with(" a") || p.ends_with(" 5") || p.ends_with(" de")),
            "{p}"
        );
    }

    #[test]
    fn el_markdown_se_quita_y_no_se_parte_un_enlace() {
        let texto = "**Listo**: abrí [el informe de la obra nueva del lunes](https://pindesk.com/x) y marqué `tres` filas.";
        let r = trocear(texto, 4);
        let trozos: Vec<String> = r.0.iter().chain(&r.1).cloned().collect();
        let junto = trozos.join(" ");
        assert!(
            !junto.contains('*')
                && !junto.contains("](")
                && !junto.contains("https")
                && !junto.contains('`'),
            "{junto}"
        );
        assert!(
            trozos
                .iter()
                .any(|t| t.contains("el informe de la obra nueva del lunes")),
            "{junto}"
        );
    }

    #[test]
    fn las_listas_se_dicen_por_lineas_sin_el_numero_suelto() {
        let r = trocear(
            "Tienes tres tareas:\n1. Comprar pan\n2. Llamar a Juan\n3. Revisar el plano\n",
            3,
        );
        let trozos: Vec<String> = r.0.iter().chain(&r.1).cloned().collect();
        assert!(
            !trozos.iter().any(|t| t
                .trim_end_matches(['.', ')'])
                .chars()
                .all(|c| c.is_ascii_digit())),
            "{trozos:?}"
        );
        assert!(
            trozos.iter().any(|t| t.contains("Comprar pan")),
            "{trozos:?}"
        );
        assert_eq!(trozos[0], "Tienes tres tareas:");
    }

    #[test]
    fn una_respuesta_muy_corta_sale_al_acabar() {
        let mut t = TroceoDeVoz::nuevo();
        assert!(t.meter("Vale").is_empty());
        assert_eq!(t.acabar()[0].texto, "Vale");
        assert!(TroceoDeVoz::nuevo().acabar().is_empty());
        let r = trocear("Sí.", 3);
        assert_eq!(todo(&r), "Sí.");
    }

    #[test]
    fn una_frase_larga_sin_comas_ni_conjunciones_se_corta_igual() {
        let texto = (0..30)
            .map(|i| {
                format!(
                    "palabra{}{}",
                    (b'a' + (i % 26) as u8) as char,
                    (b'a' + (i / 26) as u8) as char
                )
            })
            .collect::<Vec<_>>()
            .join(" ")
            + ".";
        let r = trocear(&texto, 3);
        let trozos: Vec<String> = r.0.iter().chain(&r.1).cloned().collect();
        assert!(trozos.len() >= 3);
        assert!(palabras(&trozos[0]) <= PRIMERO_MAX_PALABRAS);
        assert_eq!(trozos.join(" "), texto);
    }

    #[test]
    fn lo_primero_se_dice_tras_unas_seis_palabras_salvo_si_suena_a_herramienta() {
        assert_eq!(retener_hasta("Tienes tres tareas para hoy"), RETENER_LETRAS);
        const { assert!(RETENER_LETRAS <= 40) };
        for t in [
            "Voy a abrir el documento",
            "Déjame mirar",
            "Let me check that",
            "I'll open it",
            "Un momento, busco",
            "Mmm, a ver",
            "Hmm",
            "Vale, voy",
            "Okay, let me see",
        ] {
            assert_eq!(retener_hasta(t), RETENER_LETRAS_SI_LO_PARECE, "{t}");
        }
        assert_eq!(retener_hasta("Mañana tienes clase"), RETENER_LETRAS);
        assert_eq!(retener_hasta("Primeros pasos"), RETENER_LETRAS);
        assert_eq!(retener_hasta("Ella dijo que sí"), RETENER_LETRAS);
    }
}
