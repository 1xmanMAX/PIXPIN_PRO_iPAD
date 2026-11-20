//! **Que archivo, chat o seccion dice el usuario** (Android
//! `DocumentosHallados`): por su nombre dicho como sea —sin tildes, sin la
//! extension, con una errata, con el tipo delante («el PDF del presupuesto»)
//! o con el chat («el plano de Obra Lima»)— y «el segundo», «ese», «el
//! último» de lo que se acaba de encontrar.

use crate::texto::{extension, llano, palabras, parecido, sin_extension};

/// Lo que no dice que archivo es.
const VACIAS: &[&str] = &[
    "de",
    "del",
    "la",
    "el",
    "los",
    "las",
    "lo",
    "en",
    "y",
    "mi",
    "mis",
    "que",
    "con",
    "por",
    "para",
    "un",
    "una",
    "unos",
    "unas",
    "al",
    "a",
    "ese",
    "esa",
    "este",
    "esta",
    "the",
    "of",
    "my",
    "a",
    "an",
    "in",
    "on",
    "for",
    "to",
    "this",
    "that",
    "archivo",
    "fichero",
    "documento",
    "file",
    "document",
    "llamado",
    "llamada",
    "called",
    "named",
    "se",
    "llama",
];

/// Las palabras de tipo y lo que piden ([`crate::app::tipo_de`]).
const TIPOS: &[(&[&str], &str)] = &[
    (&["pdf", "pdfs"], "pdf"),
    (
        &["excel", "xlsx", "hoja", "libro", "spreadsheet", "csv"],
        "excel",
    ),
    (&["word", "docx"], "word"),
    (
        &[
            "presentacion",
            "diapositivas",
            "powerpoint",
            "pptx",
            "slides",
        ],
        "presentacion",
    ),
    (
        &["plano", "planos", "dwg", "dxf", "cad", "plan", "drawing"],
        "plano",
    ),
    (
        &[
            "foto", "fotos", "imagen", "imagenes", "captura", "photo", "image", "picture",
        ],
        "foto",
    ),
    (&["audio", "grabacion", "recording"], "audio"),
    (&["video", "videos"], "video"),
];

/// El tipo que nombra `palabra`, si nombra uno.
pub fn tipo_dicho(palabra: &str) -> Option<&'static str> {
    TIPOS
        .iter()
        .find(|(ds, _)| ds.contains(&palabra))
        .map(|(_, t)| *t)
}

/// Lo que se compara de cada candidato.
#[derive(Debug, Clone, Copy)]
pub struct Candidato<'a> {
    pub nombre: &'a str,
    /// Lo que lo rodea (el chat de un archivo), que cuenta a medias.
    pub contexto: &'a str,
    /// Su tipo ([`crate::app::tipo_de`]), o `""`.
    pub tipo: &'a str,
    pub cuando: i64,
}

/// Como acabo la busqueda.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Eleccion {
    Uno(usize),
    /// Varios casi igual de buenos (los indices, el mejor primero).
    Varios(Vec<usize>),
    Ninguno,
}

/// **Cuanto encaja** un candidato con lo dicho (0 nada; 1 de sobra). Cada
/// palabra que dice el usuario busca la que mas se le parece en el nombre (o,
/// a medias, en el contexto); cuenta la parte de lo dicho que encaja. El nombre
/// entero igual (sin extension ni tildes) vale 2. El tipo dicho filtra.
pub fn puntuar(dicho: &str, c: &Candidato) -> f64 {
    let dicho_pal = palabras(dicho);
    let nombre_llano = llano(sin_extension(c.nombre));
    let nombre_pal: Vec<&str> = nombre_llano.split(' ').filter(|p| !p.is_empty()).collect();
    let contexto = palabras(c.contexto);
    let mut tipos = Vec::new();
    let mut pedidas = Vec::new();
    for w in &dicho_pal {
        if let Some(t) = tipo_dicho(w) {
            // «los planos de la casa» puede estar escrito en el nombre:
            // entonces es una palabra mas y no filtra.
            if nombre_pal.iter().any(|n| parecido(w, n) >= 0.85) {
                pedidas.push(w.as_str());
            } else {
                tipos.push(t);
            }
            continue;
        }
        if !VACIAS.contains(&w.as_str()) {
            pedidas.push(w.as_str());
        }
    }
    if !tipos.is_empty() && !tipos.contains(&c.tipo) {
        return 0.0;
    }
    if pedidas.is_empty() {
        // Solo el tipo («abre el PDF»): encaja poco, todos igual.
        return if tipos.is_empty() { 0.0 } else { 0.3 };
    }
    let lo_dicho = pedidas.join(" ");
    // El nombre entero, tambien con sus «de» y «la» (no se quitan del nombre).
    if lo_dicho == nombre_llano || llano(sin_extension(dicho)) == nombre_llano {
        return 2.0;
    }
    let mut suma = 0.0;
    let mut alguna_buena = false;
    for q in &pedidas {
        let en_nombre = nombre_pal
            .iter()
            .map(|n| parecido(q, n))
            .fold(0.0, f64::max);
        let en_contexto = contexto.iter().map(|n| parecido(q, n)).fold(0.0, f64::max) * 0.5;
        alguna_buena |= en_nombre >= 0.75;
        suma += en_nombre.max(en_contexto);
    }
    if !alguna_buena {
        return 0.0;
    }
    let cubierto = suma / pedidas.len() as f64;
    // Que el nombre no tenga mucho mas de lo dicho desempata un poco.
    let sobra = nombre_pal.len().saturating_sub(pedidas.len()) as f64 * 0.01;
    (cubierto - sobra).max(0.0)
}

/// Lo minimo para que un candidato cuente.
pub const MINIMO: f64 = 0.6;
/// Lo que puede quedar el segundo del primero para dudar entre los dos.
pub const EMPATE: f64 = 0.12;

/// **Elige** entre `candidatos` el que dice `dicho`.
pub fn elegir(dicho: &str, candidatos: &[Candidato]) -> Eleccion {
    let mut v: Vec<(usize, f64)> = candidatos
        .iter()
        .enumerate()
        .map(|(i, c)| (i, puntuar(dicho, c)))
        .filter(|(_, p)| *p >= MINIMO)
        .collect();
    if v.is_empty() {
        // Solo el tipo: si hay uno de ese tipo, ese; si hay varios, cuales.
        let solo_tipo: Vec<usize> = candidatos
            .iter()
            .enumerate()
            .filter(|(_, c)| puntuar(dicho, c) > 0.0)
            .map(|(i, _)| i)
            .collect();
        return match solo_tipo.as_slice() {
            [] => Eleccion::Ninguno,
            [uno] => Eleccion::Uno(*uno),
            v => match la_copia_mas_nueva(candidatos, v) {
                Some(i) => Eleccion::Uno(i),
                None => Eleccion::Varios(mas_nuevos(candidatos, solo_tipo)),
            },
        };
    }
    v.sort_by(|a, b| {
        b.1.total_cmp(&a.1)
            .then(candidatos[b.0].cuando.cmp(&candidatos[a.0].cuando))
    });
    let mejor = v[0].1;
    let cerca: Vec<usize> = v
        .iter()
        .take_while(|(_, p)| *p >= mejor - EMPATE)
        .map(|(i, _)| *i)
        .collect();
    // El nombre entero dicho tal cual gana aunque otro se le parezca.
    if mejor >= 2.0
        && cerca
            .iter()
            .filter(|i| puntuar(dicho, &candidatos[**i]) >= 2.0)
            .count()
            == 1
    {
        return Eleccion::Uno(v[0].0);
    }
    if cerca.len() == 1 {
        return Eleccion::Uno(cerca[0]);
    }
    // **Copias del mismo archivo** (Android `f0792302`: «Lins.pdf» y «Lins
    // (1).pdf», el mismo PDF guardado dos veces): no son varios, es uno; va
    // la copia mas reciente.
    if let Some(i) = la_copia_mas_nueva(candidatos, &cerca) {
        return Eleccion::Uno(i);
    }
    Eleccion::Varios(cerca)
}

/// **El nombre de un archivo sin su marca de copia**, llano y con su
/// extension: «Lins (1).PDF», «Lins - copia.pdf», «Lins - Copy (2).pdf»,
/// «Copia de Lins.pdf» y «lins.pdf» dan lo mismo. Lo que el sistema o el
/// navegador anaden al guardar otra vez el mismo archivo.
pub fn copia_de(fichero: &str) -> String {
    let ext = extension(fichero);
    // El numero entre parentesis o corchetes del final, en el nombre tal
    // cual: «Capítulo 2.pdf» no es una copia de «Capítulo.pdf».
    let mut crudo = sin_extension(fichero).trim_end();
    while let Some(sin) = crudo
        .strip_suffix(')')
        .and_then(|r| r.rsplit_once('('))
        .or_else(|| crudo.strip_suffix(']').and_then(|r| r.rsplit_once('[')))
        .filter(|(_, n)| (1..=3).contains(&n.len()) && n.chars().all(|c| c.is_ascii_digit()))
        .map(|(r, _)| r.trim_end())
    {
        crudo = sin;
    }
    let mut base = llano(crudo);
    // Delante: «copia de», «copy of».
    for p in ["copia de ", "copy of "] {
        if let Some(r) = base.strip_prefix(p) {
            base = r.to_string();
        }
    }
    // Detras: « - copia», « - Copy».
    while let Some(r) = ["copia", "copy", "kopie", "copie"]
        .iter()
        .find_map(|w| base.strip_suffix(w).and_then(|r| r.strip_suffix(' ')))
    {
        base = r.to_string();
    }
    format!("{base}.{ext}")
}

/// Si los de `cerca` son todos copias del mismo archivo (y de verdad tienen
/// nombres distintos o el mismo en otro sitio), el mas reciente.
fn la_copia_mas_nueva(candidatos: &[Candidato], cerca: &[usize]) -> Option<usize> {
    let primero = copia_de(candidatos[*cerca.first()?].nombre);
    if primero.ends_with('.') || primero.starts_with('.') {
        // Sin extension o sin nombre: no se sabe si es el mismo archivo.
        return None;
    }
    cerca
        .iter()
        .all(|i| copia_de(candidatos[*i].nombre) == primero)
        .then(|| {
            *cerca
                .iter()
                .max_by_key(|i| candidatos[**i].cuando)
                .unwrap_or(&cerca[0])
        })
}

fn mas_nuevos(c: &[Candidato], mut v: Vec<usize>) -> Vec<usize> {
    v.sort_by_key(|i| std::cmp::Reverse(c[*i].cuando));
    v
}

/// **Cual de una lista dice** «el segundo», «la tercera», «el último», «ese»,
/// «ábrelo», «the second one», «2»: su indice (desde 0), o `None` si no es
/// un ordinal. «ese»/«ábrelo» es el primero.
pub fn ordinal(dicho: &str, cuantos: usize) -> Option<Result<usize, usize>> {
    const ORDINALES: &[(&[&str], usize)] = &[
        (
            &[
                "primero", "primera", "primer", "first", "1", "1o", "1a", "uno",
            ],
            1,
        ),
        (&["segundo", "segunda", "second", "2", "2o", "2a", "dos"], 2),
        (
            &[
                "tercero", "tercera", "tercer", "third", "3", "3o", "3a", "tres",
            ],
            3,
        ),
        (&["cuarto", "cuarta", "fourth", "4", "cuatro"], 4),
        (&["quinto", "quinta", "fifth", "5", "cinco"], 5),
        (&["sexto", "sexta", "sixth", "6", "seis"], 6),
        (&["septimo", "septima", "seventh", "7", "siete"], 7),
        (&["octavo", "octava", "eighth", "8", "ocho"], 8),
    ];
    let p = palabras(dicho);
    // Lo que no es mas que «abre / el / numero / one…».
    let relleno = |w: &str| {
        matches!(
            w,
            "abre"
                | "abreme"
                | "abrir"
                | "open"
                | "el"
                | "la"
                | "lo"
                | "the"
                | "one"
                | "numero"
                | "number"
                | "de"
                | "ellos"
                | "ellas"
                | "esos"
                | "those"
                | "dale"
                | "al"
                | "pon"
                | "y"
                | "ve"
                | "go"
                | "to"
                | "pdf"
                | "chat"
                | "archivo"
                | "documento"
        )
    };
    let mut n = None;
    for w in &p {
        if let Some((_, k)) = ORDINALES.iter().find(|(ds, _)| ds.contains(&w.as_str())) {
            if n.is_some() {
                return None;
            }
            n = Some(*k);
        } else if matches!(w.as_str(), "ultimo" | "ultima" | "last") {
            if n.is_some() {
                return None;
            }
            n = Some(cuantos.max(1));
        } else if matches!(
            w.as_str(),
            "ese" | "esa" | "eso" | "este" | "esta" | "abrelo" | "abrela" | "it" | "that" | "this"
        ) {
            n = n.or(Some(1));
        } else if !relleno(w) {
            return None;
        }
    }
    let n = n?;
    Some(if n >= 1 && n <= cuantos {
        Ok(n - 1)
    } else {
        Err(cuantos)
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn c<'a>(nombre: &'a str, contexto: &'a str, cuando: i64) -> Candidato<'a> {
        Candidato {
            nombre,
            contexto,
            tipo: crate::app::tipo_de(nombre),
            cuando,
        }
    }

    fn lista() -> Vec<Candidato<'static>> {
        vec![
            c("Presupuesto obra.pdf", "Obra Lima", 1),
            c("Plano primer piso.dwg", "Obra Lima", 2),
            c("Presupuesto obra.xlsx", "Obra Lima", 3),
            c("Planos de la casa.pdf", "Casa Arequipa", 4),
            c("Factura luz.pdf", "Mensajes guardados", 5),
        ]
    }

    #[test]
    fn por_su_nombre_con_tipo_tildes_y_erratas() {
        let l = lista();
        assert_eq!(elegir("el PDF Presupuesto", &l), Eleccion::Uno(0));
        assert_eq!(elegir("presupusto obra pdf", &l), Eleccion::Uno(0));
        assert_eq!(elegir("el excel del presupuesto", &l), Eleccion::Uno(2));
        assert_eq!(elegir("Plano primer piso.dwg", &l), Eleccion::Uno(1));
        assert_eq!(elegir("planos de la casa", &l), Eleccion::Uno(3));
        assert_eq!(elegir("la factura", &l), Eleccion::Uno(4));
        // Sin tipo, el PDF y el Excel del presupuesto: cual.
        assert!(matches!(elegir("presupuesto", &l), Eleccion::Varios(v) if v.len() == 2));
        assert_eq!(elegir("el contrato de alquiler", &l), Eleccion::Ninguno);
    }

    /// **«Abre el único PDF en portugués»** (Android `f0792302`):
    /// «Técnicas de Demonstração - V. H. S. Lins» no se encontraba (la ç y la
    /// ã se quedaban, y el nombre guardado en NFD se partia), y el mismo PDF
    /// guardado dos veces no son varios.
    #[test]
    fn nombres_con_diacriticos_en_nfd_y_copias_del_mismo_archivo() {
        let nfd = "Te\u{301}cnicas de Demonstrac\u{327}a\u{303}o - V. H. S. Lins.pdf";
        let mut l = lista();
        l.push(c(nfd, "Tesis", 10));
        l.push(c(
            "Técnicas de Demonstração - V. H. S. Lins (1).pdf",
            "Tesis",
            20,
        ));
        // El nombre exacto (NFC, como lo escribe el modelo) casa con el NFD.
        assert_eq!(
            elegir("Técnicas de Demonstração - V. H. S. Lins", &l),
            Eleccion::Uno(5)
        );
        // Sin tildes, con el tipo delante o solo un trozo: las dos copias
        // empatan y va la mas reciente, sin preguntar.
        for q in [
            "Tecnicas de Demonstracao",
            "el PDF de técnicas de demonstração",
            "demonstração",
            "el pdf",
        ] {
            if q == "el pdf" {
                // Caso negativo: solo el tipo, con otros PDF distintos, pregunta.
                assert!(matches!(elegir(q, &l), Eleccion::Varios(_)), "{q}");
            } else {
                assert_eq!(elegir(q, &l), Eleccion::Uno(6), "{q}");
            }
        }
        // Solo la de NFD: tambien casa.
        l.pop();
        assert_eq!(elegir("Técnicas de Demonstração", &l), Eleccion::Uno(5));
    }

    #[test]
    fn las_marcas_de_copia() {
        let uno = copia_de("lins.pdf");
        for n in [
            "Lins (1).PDF",
            "Lins [2].pdf",
            "Lins - copia.pdf",
            "Lins - Copy (2).pdf",
            "Copia de Lins.pdf",
            "Copy of Lins (3).pdf",
            "LINS.pdf",
        ] {
            assert_eq!(copia_de(n), uno, "{n}");
        }
        // Casos negativos: otra extension, otro nombre o un numero que es
        // parte del nombre (un año, un capitulo) no son copias.
        assert_ne!(copia_de("Lins.docx"), uno);
        assert_ne!(copia_de("Lins 2.pdf"), copia_de("Lans 2.pdf"));
        assert_ne!(copia_de("Informe 2026.pdf"), copia_de("Informe.pdf"));
        assert_ne!(copia_de("Capítulo 2.pdf"), copia_de("Capítulo 1.pdf"));
        // Dos archivos distintos que no son copias siguen preguntando.
        let l = vec![
            c("Presupuesto obra (1).pdf", "", 1),
            c("Presupuesto casa.pdf", "", 2),
        ];
        assert!(matches!(elegir("presupuesto", &l), Eleccion::Varios(_)));
        let l = vec![
            c("Presupuesto obra.pdf", "", 1),
            c("Presupuesto obra (1).pdf", "", 3),
            c("Presupuesto obra - copia.pdf", "", 2),
        ];
        assert_eq!(elegir("presupuesto", &l), Eleccion::Uno(1));
    }

    #[test]
    fn los_ordinales() {
        assert_eq!(ordinal("el segundo", 3), Some(Ok(1)));
        assert_eq!(ordinal("abre la tercera", 3), Some(Ok(2)));
        assert_eq!(ordinal("el último", 3), Some(Ok(2)));
        assert_eq!(ordinal("ábrelo", 3), Some(Ok(0)));
        assert_eq!(ordinal("open the second one", 3), Some(Ok(1)));
        assert_eq!(ordinal("el quinto", 3), Some(Err(3)));
        assert_eq!(ordinal("el segundo presupuesto", 3), None);
        assert_eq!(ordinal("abre las tareas", 3), None);
    }
}
