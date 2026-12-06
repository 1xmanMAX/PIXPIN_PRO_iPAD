//! **Buscar entendiendo, no letra a letra** (Android
//! `agente/BusquedaTolerante.kt`, 0.241; el dueno: «le digo "busca el paper
//! de DeepSeek que tengo en mensajes guardados"; lo transcribe como "dipsik"
//! y me dice directamente "no encuentro este paper", pero si existe»).
//!
//! En el PC `buscar` y `abrir_documento` ya perdonan erratas
//! ([`crate::nombres`]); lo que no casaba era lo oido a la española
//! («dipsik», «deep sick») ni lo dicho con relleno («el paper de … que
//! tengo en guardados»). Si eso no da nada:
//!
//! - **La consulta, sin relleno** ([`significativas`]): fuera «busca», «el»,
//!   «que tengo guardado», «en mensajes guardados»; el tipo («PDF», «paper»,
//!   «Excel») y el sitio («guardados») se quitan pero se recuerdan
//!   ([`pistas`]) y suman.
//! - **Cada palabra contra cada campo** ([`Doc`]: el nombre, el del archivo,
//!   el titulo, el cuaderno, el chat, el texto), por
//!   [`crate::fonetico::parecido`]. Dos palabras seguidas tambien juntas
//!   («deep sick» → «deepsick»).
//! - **Por puntos** ([`buscar`]) y un **veredicto** ([`decidir`]):
//!   [`Veredicto::Exacto`], [`Veredicto::Claro`] (uno muy por delante:
//!   «Entendi "dipsik": abro DeepSeek-R1.pdf»), [`Veredicto::Opciones`] («¿Quisiste
//!   decir…?») o [`Veredicto::Nada`] (y aun asi, lo ultimo de ese tipo y de
//!   ese sitio: nunca un «no lo encuentro» a secas).
//!
//! Puro: las pruebas son las de `BusquedaToleranteTest`.

use crate::fonetico::{self, clave, compacto};

/// Lo que se sabe de algo que se puede encontrar. Los textos vacios no
/// cuentan.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Doc {
    pub id: String,
    /// El nombre que se dice (el del archivo sin la extension).
    pub nombre: String,
    pub fichero: String,
    pub titulo: String,
    /// Texto del mensaje, de la nota o lo indexado (se mira solo un trozo,
    /// [`LARGO_DE_TEXTO`]).
    pub texto: String,
    /// El nombre del chat donde esta («Mensajes guardados»).
    pub chat: String,
    /// El cuaderno o los cuadernos que lo llevan dentro.
    pub cuaderno: String,
    pub cuando: i64,
    /// Si se abre en un visor (un archivo) o solo se lleva a el (una nota).
    pub abrible: bool,
}

impl Doc {
    /// Un archivo: su id, su nombre visible, el fichero, el chat y cuando.
    pub fn archivo(id: &str, nombre: &str, fichero: &str, chat: &str, cuando: i64) -> Doc {
        Doc {
            id: id.into(),
            nombre: nombre.into(),
            fichero: fichero.into(),
            chat: chat.into(),
            cuando,
            abrible: true,
            ..Doc::default()
        }
    }

    pub fn extension(&self) -> String {
        match self.fichero.rfind('.') {
            Some(i) => self.fichero[i + 1..].to_lowercase(),
            None => String::new(),
        }
    }
}

/// Un encontrado, con sus puntos (0 a 1), si casa de verdad y en que campo.
#[derive(Debug, Clone, PartialEq)]
pub struct Candidato {
    pub doc: Doc,
    pub puntos: f64,
    pub exacto: bool,
    pub campo: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Veredicto {
    /// Lo que se pidio esta escrito asi (cada palabra, en el mismo campo).
    Exacto(Vec<Candidato>),
    /// Uno muy por delante de los demas, aunque no este escrito igual.
    Claro { candidato: Candidato, oido: String },
    /// Varios parecidos: se ofrecen para elegir.
    Opciones {
        candidatos: Vec<Candidato>,
        oido: String,
    },
    /// Nada se parece; `recientes`: lo ultimo del tipo y del sitio dichos.
    Nada { recientes: Vec<Doc>, oido: String },
}

/// Lo que se mira del texto de cada uno.
pub const LARGO_DE_TEXTO: usize = 4000;
/// Lo que basta para salir entre las opciones.
pub const UMBRAL: f64 = 0.4;
/// Lo que hace falta para abrir uno sin preguntar, y lo que tiene que
/// sacar al segundo.
pub const CLARO: f64 = 0.72;
pub const VENTAJA: f64 = 0.12;
/// Cuantas opciones se ofrecen como mucho.
pub const MAX_OPCIONES: usize = 5;

/// Lo que no es nombre: verbos de buscar, articulos, «que tengo guardado».
const RELLENO: &[&str] = &[
    "busca",
    "buscar",
    "buscame",
    "buscalo",
    "buscala",
    "encuentra",
    "encuentrame",
    "encontrar",
    "abre",
    "abreme",
    "abrir",
    "abrelo",
    "abrela",
    "muestra",
    "muestrame",
    "ensena",
    "ensename",
    "dame",
    "pon",
    "ponme",
    "quiero",
    "necesito",
    "ver",
    "el",
    "la",
    "los",
    "las",
    "lo",
    "un",
    "una",
    "unos",
    "unas",
    "de",
    "del",
    "al",
    "a",
    "en",
    "y",
    "o",
    "que",
    "con",
    "por",
    "para",
    "sobre",
    "mi",
    "mis",
    "tu",
    "tus",
    "su",
    "sus",
    "este",
    "esta",
    "ese",
    "esa",
    "eso",
    "aquel",
    "aquella",
    "tengo",
    "tenia",
    "tenemos",
    "hay",
    "habia",
    "guarde",
    "guardaste",
    "guardado",
    "guardada",
    "subido",
    "subi",
    "puse",
    "me",
    "te",
    "se",
    "le",
    "les",
    "nos",
    "donde",
    "cual",
    "como",
    "llamado",
    "llamada",
    "titulado",
    "titulada",
    "dice",
    "algo",
    "porfa",
    "favor",
    "please",
    "oye",
    "hey",
    "agente",
    "find",
    "search",
    "look",
    "for",
    "open",
    "show",
    "the",
    "an",
    "of",
    "in",
    "on",
    "my",
    "to",
    "and",
    "or",
    "that",
    "this",
    "with",
    "from",
    "i",
    "have",
    "saved",
    "called",
    "named",
    "about",
    "is",
    "it",
    "where",
];

/// Lo que dice el tipo: se quita de la consulta y suma al que lo es (""
/// es «documento», sin tipo).
const DE_TIPO: &[(&str, &str)] = &[
    ("pdf", "pdf"),
    ("pdfs", "pdf"),
    ("paper", "pdf"),
    ("papers", "pdf"),
    ("articulo", "pdf"),
    ("articulos", "pdf"),
    ("libro", "pdf"),
    ("libros", "pdf"),
    ("article", "pdf"),
    ("book", "pdf"),
    ("excel", "excel"),
    ("hoja", "excel"),
    ("spreadsheet", "excel"),
    ("word", "word"),
    ("doc", "word"),
    ("docx", "word"),
    ("plano", "plano"),
    ("planos", "plano"),
    ("drawing", "plano"),
    ("dwg", "plano"),
    ("foto", "imagen"),
    ("fotos", "imagen"),
    ("imagen", "imagen"),
    ("imagenes", "imagen"),
    ("photo", "imagen"),
    ("image", "imagen"),
    ("nota", "nota"),
    ("notas", "nota"),
    ("note", "nota"),
    ("lienzo", "lienzo"),
    ("dibujo", "lienzo"),
    ("documento", ""),
    ("documentos", ""),
    ("archivo", ""),
    ("archivos", ""),
    ("fichero", ""),
    ("ficheros", ""),
    ("file", ""),
    ("files", ""),
    ("document", ""),
    ("documents", ""),
];

/// Lo que dice el sitio («en mensajes guardados», «en los chats»).
const DE_SITIO: &[&str] = &[
    "guardados",
    "guardadas",
    "mensajes",
    "mensaje",
    "chat",
    "chats",
    "saved",
    "messages",
    "cuaderno",
    "cuadernos",
    "carpeta",
];

fn tipo_de_palabra(w: &str) -> Option<&'static str> {
    DE_TIPO.iter().find(|(p, _)| *p == w).map(|(_, t)| *t)
}

/// El tipo y el sitio dichos en la consulta.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pistas {
    pub tipo: Option<&'static str>,
    pub en_guardados: bool,
}

pub fn pistas(consulta: &str) -> Pistas {
    let p = fonetico::palabras(consulta, false);
    let tipo = p
        .iter()
        .find_map(|w| tipo_de_palabra(w).filter(|t| !t.is_empty()));
    let tiene = |w: &str| p.iter().any(|x| x == w);
    Pistas {
        tipo,
        en_guardados: tiene("guardados")
            || tiene("guardadas")
            || (tiene("saved") && tiene("messages")),
    }
}

/// **Las palabras que nombran** («busca el paper de dipsik en guardados» →
/// «dipsik»). Si no queda ninguna (solo «el PDF»), las del tipo.
pub fn significativas(consulta: &str) -> Vec<String> {
    let p = fonetico::palabras(consulta, false);
    let sin: Vec<String> = p
        .iter()
        .filter(|w| {
            !RELLENO.contains(&w.as_str())
                && tipo_de_palabra(w).is_none()
                && !DE_SITIO.contains(&w.as_str())
        })
        .cloned()
        .collect();
    if !sin.is_empty() {
        return sin;
    }
    p.into_iter()
        .filter(|w| tipo_de_palabra(w).is_some() && !RELLENO.contains(&w.as_str()))
        .collect()
}

/// Una palabra, compacta y con su clave ya hechas.
struct Pieza {
    c: String,
    k: String,
}

impl Pieza {
    fn de(w: &str) -> Pieza {
        Pieza {
            c: compacto(w),
            k: clave(w),
        }
    }
}

/// Las palabras de un campo, con las de dentro de las mayusculas y cada dos
/// seguidas juntas.
fn piezas_de(campo: &str) -> Vec<Pieza> {
    if campo.trim().is_empty() {
        return Vec::new();
    }
    let mut p = fonetico::palabras(campo, true);
    let enteras = fonetico::palabras(campo, false);
    // Sin repetir con un conjunto (mirar la lista era cuadratico).
    let mut vistas: std::collections::HashSet<String> = p.iter().cloned().collect();
    for w in enteras.windows(2) {
        let j = format!("{}{}", w[0], w[1]);
        if vistas.insert(j.clone()) {
            p.push(j);
        }
    }
    p.iter().map(|w| Pieza::de(w)).collect()
}

/// Lo mejor que casa `q` con alguna pieza de un campo.
fn mejor(q: &Pieza, piezas: &[Pieza]) -> f64 {
    let mut m: f64 = 0.0;
    for p in piezas {
        m = m.max(fonetico::parecido_hecho(&q.c, &q.k, &p.c, &p.k));
        if m >= 1.0 {
            break;
        }
    }
    m
}

/// **Cuanto casa la consulta con un campo** (0 a 1) y si es exacto: la media
/// de lo que casa cada palabra (o cada dos seguidas juntas, si asi casan
/// mejor). Una palabra que no se parece a nada cuenta 0.
fn con_campo(q: &[Pieza], juntas: &[Pieza], piezas: &[Pieza]) -> (f64, bool) {
    if q.is_empty() || piezas.is_empty() {
        return (0.0, false);
    }
    let mut sueltas: Vec<f64> = q.iter().map(|x| mejor(x, piezas)).collect();
    for i in 0..q.len().saturating_sub(1) {
        // Solo contra lo que es mas largo que cada una (Android 22-nov-2026,
        // el banco): «contrato olibos» junto empieza por «contrato», pero eso
        // no hace que «olibos» case (abria el contrato de alquiler; «factura
        // abril» casaba con la de marzo).
        let largo = q[i].c.chars().count().max(q[i + 1].c.chars().count());
        let largas: Vec<&Pieza> = piezas
            .iter()
            .filter(|p| p.c.chars().count() > largo)
            .collect();
        let junta = largas.iter().fold(0.0_f64, |m, p| {
            m.max(fonetico::parecido_hecho(
                &juntas[i].c,
                &juntas[i].k,
                &p.c,
                &p.k,
            ))
        });
        let media = (sueltas[i] + sueltas[i + 1]) / 2.0;
        if junta > sueltas[i] || junta > sueltas[i + 1] {
            let m = junta.max(media);
            if m > media {
                sueltas[i] = m;
                sueltas[i + 1] = m;
            }
        }
    }
    let usadas: Vec<f64> = sueltas
        .iter()
        .map(|s| if *s < 0.45 { 0.0 } else { *s })
        .collect();
    let media = usadas.iter().sum::<f64>() / usadas.len() as f64;
    (media, usadas.iter().all(|s| *s >= 0.9))
}

const CAMPOS_DE_NOMBRE: [&str; 4] = ["nombre", "fichero", "titulo", "cuaderno"];

fn sin_ext(f: &str) -> &str {
    match f.rfind('.') {
        Some(i) => &f[..i],
        None => f,
    }
}

fn en_guardados(d: &Doc) -> bool {
    let c = fonetico::normal(&d.chat);
    c.contains("guardados") || c.contains("saved")
}

/// **Los puntos de `d`** para la consulta `q` (ya [`significativas`]) y sus
/// [`pistas`]. `None` si no se parece.
pub fn puntuar(q: &[String], pistas: &Pistas, d: &Doc) -> Option<Candidato> {
    if q.is_empty() {
        return None;
    }
    let qp: Vec<Pieza> = q.iter().map(|w| Pieza::de(w)).collect();
    let juntas: Vec<Pieza> = q
        .windows(2)
        .map(|w| Pieza::de(&format!("{}{}", w[0], w[1])))
        .collect();
    let texto: String = d.texto.chars().take(LARGO_DE_TEXTO).collect();
    let campos: [(&'static str, f64, &str); 6] = [
        ("nombre", 1.0, &d.nombre),
        ("fichero", 1.0, sin_ext(&d.fichero)),
        ("titulo", 0.95, &d.titulo),
        ("cuaderno", 0.8, &d.cuaderno),
        ("texto", 0.75, &texto),
        ("chat", 0.55, &d.chat),
    ];
    let mut mejor_puntos = 0.0;
    let mut exacto = false;
    let mut donde = "";
    for (nombre, peso, t) in campos {
        if t.trim().is_empty() {
            continue;
        }
        let (s, ex) = con_campo(&qp, &juntas, &piezas_de(t));
        let p = s * peso;
        if p > mejor_puntos {
            mejor_puntos = p;
            donde = nombre;
        }
        // Exacto es por el nombre (o el titulo, el cuaderno): una nota que
        // lo menciona en su texto no le empata.
        if ex && CAMPOS_DE_NOMBRE.contains(&nombre) {
            exacto = true;
        }
    }
    if mejor_puntos <= 0.0 {
        return None;
    }
    let mut puntos = mejor_puntos;
    if let Some(t) = pistas.tipo
        && del_tipo(d, t)
    {
        puntos += 0.05;
    }
    if pistas.en_guardados && en_guardados(d) {
        puntos += 0.03;
    }
    Some(Candidato {
        doc: d.clone(),
        puntos: puntos.min(1.1),
        exacto,
        campo: donde,
    })
}

/// Si `d` es del tipo dicho («pdf», «excel», «nota»…).
pub fn del_tipo(d: &Doc, tipo: &str) -> bool {
    let e = d.extension();
    match tipo {
        "pdf" => e == "pdf",
        "excel" => ["xlsx", "xls", "csv", "ods"].contains(&e.as_str()),
        "word" => ["docx", "doc", "odt", "rtf"].contains(&e.as_str()),
        "plano" => ["dwg", "dxf", "rvt", "ifc"].contains(&e.as_str()),
        "imagen" => ["jpg", "jpeg", "png", "webp", "heic", "gif"].contains(&e.as_str()),
        "nota" => !d.abrible,
        "lienzo" => d.abrible && d.fichero.is_empty(),
        _ => true,
    }
}

/// **Lo que se parece**, de mas a menos (a igual puntuacion, lo mas
/// nuevo), sin bajar de `minimo`.
pub fn buscar(consulta: &str, docs: &[Doc], max: usize, minimo: f64) -> Vec<Candidato> {
    let q = significativas(consulta);
    let p = pistas(consulta);
    let mut v: Vec<Candidato> = docs
        .iter()
        .filter_map(|d| puntuar(&q, &p, d))
        .filter(|c| c.puntos >= minimo)
        .collect();
    v.sort_by(|a, b| {
        b.exacto
            .cmp(&a.exacto)
            .then(b.puntos.total_cmp(&a.puntos))
            .then(b.doc.cuando.cmp(&a.doc.cuando))
    });
    v.truncate(max);
    v
}

/// **Que hacer con lo encontrado** (ver [`Veredicto`]).
pub fn decidir(consulta: &str, docs: &[Doc]) -> Veredicto {
    let oido = {
        let s = significativas(consulta).join(" ");
        if s.is_empty() {
            consulta.trim().to_string()
        } else {
            s
        }
    };
    let todos = buscar(consulta, docs, 20, 0.25);
    let exactos: Vec<Candidato> = todos.iter().filter(|c| c.exacto).cloned().collect();
    if !exactos.is_empty() {
        return Veredicto::Exacto(exactos.into_iter().take(8).collect());
    }
    let buenos: Vec<&Candidato> = todos.iter().filter(|c| c.puntos >= UMBRAL).collect();
    if let Some(primero) = buenos.first() {
        let segundo = buenos.get(1);
        if primero.puntos >= CLARO && segundo.is_none_or(|s| primero.puntos - s.puntos >= VENTAJA) {
            return Veredicto::Claro {
                candidato: (*primero).clone(),
                oido,
            };
        }
        // De 3 a 5: los buenos y, si son pocos, los que mas se acercan.
        let cuantos = todos.len().min(3).max(buenos.len().min(MAX_OPCIONES));
        let mut opciones: Vec<Candidato> = Vec::new();
        for c in buenos
            .iter()
            .copied()
            .chain(todos.iter().filter(|c| c.puntos < UMBRAL))
        {
            if !opciones.iter().any(|o| o.doc.id == c.doc.id) {
                opciones.push(c.clone());
            }
        }
        opciones.truncate(cuantos);
        return Veredicto::Opciones {
            candidatos: opciones,
            oido,
        };
    }
    if !todos.is_empty() {
        return Veredicto::Opciones {
            candidatos: todos.into_iter().take(3).collect(),
            oido,
        };
    }
    let p = pistas(consulta);
    let mut recientes: Vec<Doc> = docs
        .iter()
        .filter(|d| p.tipo.is_none_or(|t| del_tipo(d, t)) && (!p.en_guardados || en_guardados(d)))
        .cloned()
        .collect();
    recientes.sort_by_key(|d| std::cmp::Reverse(d.cuando));
    recientes.truncate(3);
    Veredicto::Nada { recientes, oido }
}

/// Lo que casa un nombre mal oido entre unos pocos ([`por_nombre`]).
#[derive(Debug, Clone, PartialEq)]
pub enum PorNombre {
    Uno(usize),
    /// Dos o tres que se acercan: hay que preguntar.
    Dudoso(Vec<usize>),
    Nada,
}

/// Lo que hace falta para tomar un nombre mal oido («los holivos» → «Obra
/// Los Olivos»).
pub const UMBRAL_NOMBRE: f64 = 0.6;

/// **El nombre que dijo, entre `nombres`**, por como suena (Android
/// `BusquedaTolerante.porNombre`, 22-nov-2026, el banco del agente:
/// «holivos», «idrología», «proveedor es», «semento»). Uno por encima de
/// [`UMBRAL_NOMBRE`] y con [`VENTAJA`] sobre el segundo se toma; si dos se
/// acercan, [`PorNombre::Dudoso`].
pub fn por_nombre(consulta: &str, nombres: &[String]) -> PorNombre {
    let q = significativas(consulta);
    if q.is_empty() || nombres.is_empty() {
        return PorNombre::Nada;
    }
    let sin_pistas = Pistas {
        tipo: None,
        en_guardados: false,
    };
    let mut puntuados: Vec<(usize, f64)> = nombres
        .iter()
        .enumerate()
        .filter_map(|(i, n)| {
            let d = Doc {
                id: i.to_string(),
                nombre: n.clone(),
                ..Doc::default()
            };
            puntuar(&q, &sin_pistas, &d).map(|c| (i, c.puntos))
        })
        .collect();
    puntuados.sort_by(|a, b| b.1.total_cmp(&a.1));
    let Some(&(i, p)) = puntuados.first().filter(|x| x.1 >= UMBRAL_NOMBRE) else {
        return PorNombre::Nada;
    };
    match puntuados.get(1) {
        Some(&(_, p2)) if p - p2 < VENTAJA => PorNombre::Dudoso(
            puntuados
                .iter()
                .filter(|x| p - x.1 < VENTAJA)
                .take(3)
                .map(|x| x.0)
                .collect(),
        ),
        _ => PorNombre::Uno(i),
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `BusquedaToleranteTest.kt`, con unos mensajes guardados de
    //! mentira.
    use super::*;

    const G: &str = "Mensajes guardados";

    fn docs() -> Vec<Doc> {
        vec![
            Doc::archivo(
                "m-ds",
                "DeepSeek-R1 Incentivizing Reasoning",
                "DeepSeek-R1 Incentivizing Reasoning.pdf",
                G,
                1_731_400_000_000,
            ),
            Doc::archivo(
                "m-gem",
                "Gemini 1.5 technical report",
                "Gemini 1.5 technical report.pdf",
                G,
                1_731_300_000_000,
            ),
            Doc::archivo(
                "m-llama",
                "Llama 3 herd of models",
                "Llama 3 herd of models.pdf",
                G,
                1_731_200_000_000,
            ),
            Doc::archivo(
                "m-etabs",
                "Modelo ETABS edificio",
                "Modelo ETABS edificio.edb",
                "Obra Juliaca",
                1_731_100_000_000,
            ),
            Doc::archivo(
                "m-presu",
                "Presupuesto obra",
                "Presupuesto obra.xlsx",
                "Obra Juliaca",
                1_731_000_000_000,
            ),
            Doc {
                id: "m-nota".into(),
                nombre: "Ideas para la tesis".into(),
                texto: "Ideas para la tesis: comparar Claude con DeepSeek en razonamiento".into(),
                chat: G.into(),
                cuando: 1_730_900_000_000,
                abrible: false,
                ..Doc::default()
            },
            Doc {
                cuaderno: "Proyecto vial".into(),
                ..Doc::archivo(
                    "m-civil",
                    "Plano Civil 3D carretera",
                    "Plano Civil 3D carretera.dwg",
                    "Carretera",
                    1_730_800_000_000,
                )
            },
        ]
    }

    fn primero(v: &Veredicto) -> Option<&Candidato> {
        match v {
            Veredicto::Claro { candidato, .. } => Some(candidato),
            Veredicto::Exacto(c) => c.first(),
            _ => None,
        }
    }

    #[test]
    fn lo_que_nombra_sin_relleno() {
        assert_eq!(
            significativas("busca el paper de dipsik que tengo guardado en mensajes guardados"),
            ["dipsik"]
        );
        assert_eq!(significativas("el paper de deep sick"), ["deep", "sick"]);
        assert_eq!(significativas("el PDF"), ["pdf"]);
        let p = pistas("busca el paper de dipsik en guardados");
        assert_eq!(p.tipo, Some("pdf"));
        assert!(p.en_guardados);
    }

    #[test]
    fn mal_transcrito_da_deepseek_el_primero_y_claro() {
        let d = docs();
        for q in [
            "dipsik",
            "deep sick",
            "dip sik",
            "el paper de dipsic",
            "busca el paper de dipsik en guardados",
            "dipsek",
            "paper deep seek",
        ] {
            let r = buscar(q, &d, 8, UMBRAL);
            assert_eq!(r[0].doc.id, "m-ds", "{q}");
            let v = decidir(q, &d);
            assert_eq!(
                primero(&v).map(|c| c.doc.id.as_str()),
                Some("m-ds"),
                "{q} → {v:?}"
            );
        }
        // «dipsik» no esta escrito: no es exacto, es claro (se dice lo
        // entendido).
        match decidir("el paper de dipsik", &d) {
            Veredicto::Claro { oido, .. } => assert_eq!(oido, "dipsik"),
            otro => panic!("{otro:?}"),
        }
    }

    #[test]
    fn escrito_bien_es_exacto_aunque_no_sea_la_frase_entera() {
        let d = docs();
        match decidir("el paper de DeepSeek que tengo guardado", &d) {
            Veredicto::Exacto(c) => assert_eq!(c[0].doc.id, "m-ds"),
            otro => panic!("{otro:?}"),
        }
        assert!(matches!(decidir("deep seek", &d), Veredicto::Exacto(_)));
    }

    #[test]
    fn otros_nombres_por_como_suenan() {
        let d = docs();
        let uno = |q: &str| buscar(q, &d, 8, UMBRAL)[0].doc.id.clone();
        assert_eq!(uno("el reporte de yemini"), "m-gem");
        assert_eq!(uno("yama tres"), "m-llama");
        assert_eq!(uno("el modelo de itabs"), "m-etabs");
        assert_eq!(uno("el plano de sivil"), "m-civil");
        // El cuaderno tambien cuenta.
        assert_eq!(uno("proyecto vial"), "m-civil");
        // El texto de una nota.
        assert!(
            buscar("ideas tesis", &d, 8, UMBRAL)
                .iter()
                .any(|c| c.doc.id == "m-nota")
        );
    }

    #[test]
    fn ordena_por_puntos_y_el_tipo_suma() {
        let r = buscar("el pdf de dipsik", &docs(), 8, UMBRAL);
        assert_eq!(r[0].doc.id, "m-ds");
        let nota = r.iter().position(|c| c.doc.id == "m-nota");
        assert!(nota.is_none_or(|i| i > 0));
        for w in r.windows(2) {
            assert!(w[0].exacto || w[0].puntos >= w[1].puntos);
        }
    }

    #[test]
    fn sin_una_clara_da_opciones_no_un_no_lo_encuentro() {
        let dos = vec![
            Doc::archivo("a", "DeepSeek-R1", "DeepSeek-R1.pdf", G, 2),
            Doc::archivo("b", "DeepSeek-V3", "DeepSeek-V3.pdf", G, 1),
            Doc::archivo("c", "Presupuesto obra", "Presupuesto obra.xlsx", G, 3),
        ];
        match decidir("dipsik", &dos) {
            Veredicto::Opciones { candidatos, .. } => {
                let mut ids: Vec<&str> = candidatos
                    .iter()
                    .take(2)
                    .map(|c| c.doc.id.as_str())
                    .collect();
                ids.sort();
                assert_eq!(ids, ["a", "b"]);
            }
            otro => panic!("{otro:?}"),
        }
        let d = docs();
        let w = decidir("el informe de gemina", &d);
        assert!(
            matches!(w, Veredicto::Opciones { .. } | Veredicto::Claro { .. }),
            "{w:?}"
        );
        match decidir("el pdf de zxqwv en guardados", &d) {
            Veredicto::Nada { recientes, .. } => {
                assert_eq!(recientes[0].id, "m-ds");
                assert!(
                    recientes
                        .iter()
                        .all(|r| r.extension() == "pdf" && r.chat == G)
                );
            }
            otro => panic!("{otro:?}"),
        }
    }

    /// Unos documentos con texto largo (palabras inventadas que se repiten).
    fn biblioteca(n: usize) -> Vec<Doc> {
        let silabas = [
            "ca", "ne", "ta", "dre", "na", "je", "plan", "o", "mu", "ro", "sis", "mo",
        ];
        let mut x: u64 = 5;
        let mut palabra = || {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (0..2 + (x >> 62) as usize)
                .map(|k| silabas[((x >> (8 * k + 8)) as usize) % silabas.len()])
                .collect::<String>()
        };
        (0..n)
            .map(|i| {
                let texto: Vec<String> = (0..600).map(|_| palabra()).collect();
                let mut d = Doc::archivo(
                    &format!("d{i}"),
                    &format!("{} {}", palabra(), palabra()),
                    &format!("{}.pdf", palabra()),
                    "Mensajes guardados",
                    i as i64,
                );
                d.texto = texto.join(" ");
                d
            })
            .collect()
    }

    /// `cargo test -p pindesk-agente busqueda_tolerante::pruebas::medida -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn medida() {
        let docs = biblioteca(100);
        let t = std::time::Instant::now();
        let n = buscar("el plano de los muros de canetas", &docs, 6, 0.0).len();
        println!("buscar en 100 documentos: {:?} ({n})", t.elapsed());
    }
}
