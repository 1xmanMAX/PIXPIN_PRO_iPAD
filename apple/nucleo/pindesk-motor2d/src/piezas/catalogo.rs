//! **Lo que ofrece el panel de piezas** (`CatalogoDePiezas` del movil): las
//! categorias, las piezas de cada una, los campos que se rellenan en cada
//! pieza y con que texto sale de fabrica. Los textos van por su clave de los
//! `.ftl` (`piezas-…`): quien tiene el catalogo de idiomas los traduce.

use super::{ColorDePieza, Receta, TipoDePieza, tintas};

/// Una entrada del panel. `tipo` a `None`: no es una pieza con receta (la
/// nube, que se pone como su figura).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Entrada {
    Emoji,
    Nota,
    Banner,
    Bocadillo,
    Insignia,
    Sello,
    Visto,
    Marcador,
    Circulo,
    Subrayado,
    Flecha,
    Nube,
    Membrete,
    Seccion,
    Avance,
    Flujo,
    Firma,
    Tarjeta,
    /// El kit de revision: la cabecera y el acta de un toque, y despues las
    /// insignias.
    Kit,
}

impl Entrada {
    /// Todas, en el orden del movil (`CatalogoDePiezas.Entrada.entries`).
    pub const TODAS: [Entrada; 19] = [
        Entrada::Emoji,
        Entrada::Nota,
        Entrada::Banner,
        Entrada::Bocadillo,
        Entrada::Insignia,
        Entrada::Sello,
        Entrada::Visto,
        Entrada::Marcador,
        Entrada::Circulo,
        Entrada::Subrayado,
        Entrada::Flecha,
        Entrada::Nube,
        Entrada::Membrete,
        Entrada::Seccion,
        Entrada::Avance,
        Entrada::Flujo,
        Entrada::Firma,
        Entrada::Tarjeta,
        Entrada::Kit,
    ];

    /// **Su palabra en los favoritos** (`entrada` de
    /// `piezas-favoritas.json`): el nombre del movil en minusculas.
    pub fn palabra(self) -> &'static str {
        match self {
            Entrada::Emoji => "emoji",
            Entrada::Nota => "nota",
            Entrada::Banner => "banner",
            Entrada::Bocadillo => "bocadillo",
            Entrada::Insignia => "insignia",
            Entrada::Sello => "sello",
            Entrada::Visto => "visto",
            Entrada::Marcador => "marcador",
            Entrada::Circulo => "circulo",
            Entrada::Subrayado => "subrayado",
            Entrada::Flecha => "flecha",
            Entrada::Nube => "nube",
            Entrada::Membrete => "membrete",
            Entrada::Seccion => "seccion",
            Entrada::Avance => "avance",
            Entrada::Flujo => "flujo",
            Entrada::Firma => "firma",
            Entrada::Tarjeta => "tarjeta",
            Entrada::Kit => "kit",
        }
    }

    /// La de esa palabra, sin mirar mayusculas (como `equals(ignoreCase)`).
    pub fn de_palabra(palabra: &str) -> Option<Entrada> {
        Entrada::TODAS
            .into_iter()
            .find(|e| e.palabra().eq_ignore_ascii_case(palabra.trim()))
    }

    /// La primera que pone ese tipo (la cabecera, `Banner` y no el kit).
    pub fn del_tipo(tipo: TipoDePieza) -> Option<Entrada> {
        Entrada::TODAS.into_iter().find(|e| e.tipo() == Some(tipo))
    }

    /// La categoria del panel en la que sale.
    pub fn categoria(self) -> Categoria {
        Categoria::TODAS
            .into_iter()
            .find(|c| c.entradas().contains(&self))
            .unwrap_or_default()
    }

    /// La clave de su nombre en los `.ftl`.
    pub fn rotulo(self) -> &'static str {
        match self {
            Entrada::Emoji => "pieza-emoji",
            Entrada::Nota => "pieza-nota",
            Entrada::Banner => "pieza-banner",
            Entrada::Bocadillo => "pieza-bocadillo",
            Entrada::Insignia => "pieza-insignia",
            Entrada::Sello => "pieza-sello",
            Entrada::Visto => "pieza-visto",
            Entrada::Marcador => "pieza-marcador",
            Entrada::Circulo => "pieza-circulo",
            Entrada::Subrayado => "pieza-subrayado",
            Entrada::Flecha => "pieza-flecha",
            Entrada::Nube => "pieza-nube",
            Entrada::Membrete => "pieza-membrete",
            Entrada::Seccion => "pieza-seccion",
            Entrada::Avance => "pieza-avance",
            Entrada::Flujo => "pieza-flujo",
            Entrada::Firma => "pieza-firma",
            Entrada::Tarjeta => "pieza-tarjeta",
            Entrada::Kit => "pieza-kit",
        }
    }

    /// El signo que la acompana en el panel.
    pub fn signo(self) -> &'static str {
        match self {
            Entrada::Emoji => "😀",
            Entrada::Nota => "🗒️",
            Entrada::Banner => "🏷️",
            Entrada::Bocadillo => "💬",
            Entrada::Insignia => "①",
            Entrada::Sello => "🔖",
            Entrada::Visto => "✓",
            Entrada::Marcador => "▬",
            Entrada::Circulo => "◯",
            Entrada::Subrayado => "〰",
            Entrada::Flecha => "↷",
            Entrada::Nube => "☁",
            Entrada::Membrete => "▦",
            Entrada::Seccion => "⏚",
            Entrada::Avance => "▰",
            Entrada::Flujo => "⇢",
            Entrada::Firma => "✍",
            Entrada::Tarjeta => "▭",
            Entrada::Kit => "📋",
        }
    }

    pub fn tipo(self) -> Option<TipoDePieza> {
        Some(match self {
            Entrada::Emoji => TipoDePieza::Emoji,
            Entrada::Nota => TipoDePieza::Nota,
            Entrada::Banner | Entrada::Kit => TipoDePieza::Banner,
            Entrada::Bocadillo => TipoDePieza::Bocadillo,
            Entrada::Insignia => TipoDePieza::Insignia,
            Entrada::Sello => TipoDePieza::Sello,
            Entrada::Visto => TipoDePieza::Visto,
            Entrada::Marcador => TipoDePieza::Marcador,
            Entrada::Circulo => TipoDePieza::Circulo,
            Entrada::Subrayado => TipoDePieza::Subrayado,
            Entrada::Flecha => TipoDePieza::Flecha,
            Entrada::Nube => return None,
            Entrada::Membrete => TipoDePieza::Membrete,
            Entrada::Seccion => TipoDePieza::Seccion,
            Entrada::Avance => TipoDePieza::Avance,
            Entrada::Flujo => TipoDePieza::Flujo,
            Entrada::Firma => TipoDePieza::Firma,
            Entrada::Tarjeta => TipoDePieza::Tarjeta,
        })
    }
}

/// Las categorias del panel, con sus piezas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Categoria {
    #[default]
    Notas,
    Marcas,
    Plano,
    Plantillas,
    Revision,
}

impl Categoria {
    pub const TODAS: [Categoria; 5] = [
        Categoria::Notas,
        Categoria::Marcas,
        Categoria::Plano,
        Categoria::Plantillas,
        Categoria::Revision,
    ];

    pub fn rotulo(self) -> &'static str {
        match self {
            Categoria::Notas => "piezas-cat-notas",
            Categoria::Marcas => "piezas-cat-marcas",
            Categoria::Plano => "piezas-cat-plano",
            Categoria::Plantillas => "piezas-cat-plantillas",
            Categoria::Revision => "piezas-cat-revision",
        }
    }

    pub fn entradas(self) -> &'static [Entrada] {
        match self {
            Categoria::Notas => &[
                Entrada::Nota,
                Entrada::Emoji,
                Entrada::Banner,
                Entrada::Bocadillo,
            ],
            Categoria::Marcas => &[
                Entrada::Insignia,
                Entrada::Sello,
                Entrada::Visto,
                Entrada::Marcador,
                Entrada::Circulo,
                Entrada::Subrayado,
                Entrada::Flecha,
                Entrada::Nube,
            ],
            Categoria::Plano => &[Entrada::Membrete, Entrada::Seccion],
            Categoria::Plantillas => &[
                Entrada::Avance,
                Entrada::Flujo,
                Entrada::Firma,
                Entrada::Tarjeta,
            ],
            Categoria::Revision => &[Entrada::Kit],
        }
    }
}

/// **Las piezas del constructor que salen en la galeria** (Android
/// `8d047e0a`, `BibliotecaDeFiguras.cargar`: «una sola biblioteca»): las de
/// cada categoria, en su orden y sin repetir, salvo la nube (sin receta: no
/// tiene miniatura que ensenar). Un clic en una abre el constructor con ella.
pub fn para_la_galeria() -> Vec<Entrada> {
    let mut v: Vec<Entrada> = Vec::new();
    for c in Categoria::TODAS {
        for e in c.entradas() {
            if e.tipo().is_some() && !v.contains(e) {
                v.push(*e);
            }
        }
    }
    v
}

/// Un campo de texto de una pieza: su clave en la receta, la de su rotulo y
/// si es de varios renglones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Campo {
    pub clave: &'static str,
    pub rotulo: &'static str,
    pub largo: bool,
}

/// Un campo de una linea. Macros y no `const fn`: un literal se puede
/// devolver por referencia (`&'static`), una llamada no.
macro_rules! campo {
    ($c:expr, $r:expr) => {
        Campo {
            clave: $c,
            rotulo: $r,
            largo: false,
        }
    };
}

/// Un campo de varios renglones.
macro_rules! largo {
    ($c:expr, $r:expr) => {
        Campo {
            clave: $c,
            rotulo: $r,
            largo: true,
        }
    };
}

/// Los campos de texto que se rellenan en cada tipo, en su orden.
pub fn campos_de(tipo: TipoDePieza) -> &'static [Campo] {
    match tipo {
        TipoDePieza::Emoji => &[campo!("emoji", "piezas-campo-emoji")],
        TipoDePieza::Nota => &[
            campo!("emoji", "piezas-campo-emoji"),
            campo!("titulo", "piezas-campo-titulo"),
            largo!("cuerpo", "piezas-campo-texto"),
        ],
        TipoDePieza::Acta => &[
            campo!("emoji", "piezas-campo-emoji"),
            campo!("titulo", "piezas-campo-titulo"),
        ],
        TipoDePieza::Banner => &[
            campo!("emoji", "piezas-campo-emoji"),
            campo!("titulo", "piezas-campo-titulo"),
            campo!("subtitulo", "piezas-campo-subtitulo"),
            campo!("fecha", "piezas-campo-fecha"),
        ],
        TipoDePieza::Insignia => &[campo!("texto", "piezas-campo-punto")],
        TipoDePieza::Sello => &[
            campo!("texto", "piezas-campo-texto"),
            campo!("fecha", "piezas-campo-fecha"),
        ],
        TipoDePieza::Bocadillo => &[largo!("texto", "piezas-campo-texto")],
        TipoDePieza::Membrete => &[
            campo!("proyecto", "piezas-campo-proyecto"),
            campo!("codigo", "piezas-campo-codigo"),
            campo!("plano", "piezas-cat-plano"),
            campo!("lamina", "piezas-campo-lamina"),
            campo!("revision", "piezas-cat-revision"),
            campo!("escala_del_plano", "piezas-campo-escala"),
            campo!("dibujo", "piezas-campo-dibujo"),
            campo!("estado", "piezas-campo-estado"),
        ],
        TipoDePieza::Avance => &[
            campo!("titulo", "piezas-campo-titulo"),
            largo!("filas", "piezas-campo-filas"),
        ],
        TipoDePieza::Flujo => &[
            campo!("hecho", "piezas-flujo-hecho"),
            campo!("curso", "piezas-flujo-curso"),
            campo!("pendiente", "piezas-flujo-pendiente"),
            campo!("decision", "piezas-flujo-decision"),
        ],
        TipoDePieza::Firma => &[campo!("nombre", "piezas-campo-nombre")],
        TipoDePieza::Tarjeta => &[
            campo!("numero", "piezas-campo-numero"),
            campo!("titulo", "piezas-campo-titulo"),
            largo!("cuerpo", "piezas-campo-texto"),
        ],
        TipoDePieza::Seccion => &[
            campo!("profundidad", "piezas-tamano"),
            campo!("ancho", "piezas-ancho"),
            campo!("tubo", "piezas-seccion-tubo"),
            campo!("cama", "piezas-seccion-cama"),
            campo!("terreno", "piezas-seccion-terreno"),
        ],
        TipoDePieza::Circulo
        | TipoDePieza::Subrayado
        | TipoDePieza::Marcador
        | TipoDePieza::Flecha
        | TipoDePieza::Visto => &[],
    }
}

/// Si el tipo se pinta con un color de la paleta (los demas traen los suyos).
pub fn lleva_color(tipo: TipoDePieza) -> bool {
    !matches!(
        tipo,
        TipoDePieza::Emoji
            | TipoDePieza::Sello
            | TipoDePieza::Membrete
            | TipoDePieza::Flujo
            | TipoDePieza::Firma
            | TipoDePieza::Seccion
            | TipoDePieza::Visto
    )
}

/// Las plantillas de sello: la clave de su texto y su tinta.
pub const SELLOS: [(&str, &str); 4] = [
    ("piezas-sello-aprobado", tintas::VERDE),
    ("piezas-sello-revisado", tintas::AZUL),
    ("piezas-sello-demostrado", tintas::ROJO),
    ("piezas-sello-en-revision", tintas::NARANJA),
];

/// El sello de peticion de informacion: «RFI-» y su numero.
pub const SELLO_RFI: &str = "RFI-001";

/// **La receta de fabrica de `entrada`**, con sus textos traducidos por `t`
/// (clave → texto), el color y la fecha corta de hoy («21 nov»).
pub fn de_fabrica(
    entrada: Entrada,
    color: ColorDePieza,
    t: &dyn Fn(&str) -> String,
    fecha: &str,
) -> Receta {
    let tipo = entrada.tipo().unwrap_or(TipoDePieza::Circulo);
    let r = Receta::nueva(tipo, color);
    match entrada {
        Entrada::Emoji => r.con("emoji", "📌"),
        Entrada::Nota => r.con("emoji", "📌").con("titulo", t("piezas-nota-titulo")),
        Entrada::Banner => r
            .con("emoji", "📐")
            .con("titulo", t("piezas-campo-titulo"))
            .con("fecha", fecha),
        Entrada::Kit => r
            .con("emoji", "📋")
            .con("titulo", t("piezas-cat-revision"))
            .con("fecha", fecha),
        Entrada::Sello => r
            .con("texto", t("piezas-sello-aprobado"))
            .con("tinta", tintas::VERDE),
        Entrada::Bocadillo => r.con("texto", t("piezas-campo-texto")),
        Entrada::Visto => r.con("estado", "hecho"),
        Entrada::Membrete => r
            .con("emoji", "📐")
            .con("rotulo_plano", t("piezas-cat-plano").to_uppercase())
            .con("rotulo_lamina", t("piezas-campo-lamina").to_uppercase())
            .con("rotulo_revision", t("piezas-cat-revision").to_uppercase())
            .con(
                "rotulo_escala_del_plano",
                t("piezas-campo-escala").to_uppercase(),
            )
            .con("rotulo_dibujo", t("piezas-campo-dibujo").to_uppercase())
            .con("rotulo_estado", t("piezas-campo-estado").to_uppercase())
            .con("proyecto", t("piezas-campo-proyecto")),
        Entrada::Avance => r.con("filas", "A=100\nB=60\nC=20"),
        Entrada::Flujo => r
            .con("hecho", t("piezas-flujo-hecho"))
            .con("curso", t("piezas-flujo-curso"))
            .con("pendiente", t("piezas-flujo-pendiente"))
            .con("decision", t("piezas-flujo-decision"))
            .con("si", t("piezas-si"))
            .con("no", t("piezas-no")),
        Entrada::Firma => r.con("rotulo", t("pieza-firma")),
        Entrada::Tarjeta => r.con("numero", "1").con("titulo", t("piezas-campo-titulo")),
        Entrada::Seccion => r
            .con("profundidad", "1,20 m")
            .con("ancho", "0,60 m")
            .con("tubo", t("piezas-seccion-tubo"))
            .con("cama", t("piezas-seccion-cama"))
            .con("terreno", t("piezas-seccion-terreno")),
        _ => r,
    }
}

/// El acta que acompana a la cabecera del kit de revision.
pub fn acta_de_fabrica(color: ColorDePieza, t: &dyn Fn(&str) -> String) -> Receta {
    Receta::nueva(TipoDePieza::Acta, color)
        .con("emoji", "📋")
        .con("titulo", t("piezas-acta-titulo"))
        .con_n("ancho", 240.0)
        .con_n("giro", 1.5)
}

/// Las categorias del selector de emojis: obra, estudio, estados y personas.
pub const EMOJIS: [(&str, [&str; 24]); 4] = [
    (
        "piezas-emoji-obra",
        [
            "🏗️", "🧱", "🚧", "👷", "🔨", "🔧", "🪛", "⚙️", "🪜", "📐", "📏", "🧰", "🚜", "🏠",
            "🏢", "🌉", "🛣️", "💧", "⚡", "🔥", "🪵", "🪨", "🧯", "⛑️",
        ],
    ),
    (
        "piezas-emoji-estudio",
        [
            "📚", "📖", "✏️", "📝", "📌", "📎", "🔍", "💡", "🧠", "🎓", "🧮", "📊", "📈", "🔬",
            "🧪", "🗂️", "📅", "⏰", "🎯", "🏆", "⭐", "❓", "❗", "💬",
        ],
    ),
    (
        "piezas-emoji-estados",
        [
            "✅", "☑️", "✔️", "❌", "⚠️", "⛔", "🚫", "🔴", "🟠", "🟡", "🟢", "🔵", "⏳", "🔄",
            "🆗", "🆕", "🔒", "🔓", "📍", "🚩", "👀", "💯", "🔔", "⏸️",
        ],
    ),
    (
        "piezas-emoji-personas",
        [
            "👤",
            "👥",
            "🙋",
            "🙌",
            "👍",
            "👎",
            "👏",
            "🤝",
            "✍️",
            "👉",
            "👆",
            "👇",
            "🧑‍💼",
            "🧑‍🔧",
            "🧑‍🏫",
            "🧑‍🎓",
            "😀",
            "🙂",
            "🤔",
            "😅",
            "😮",
            "😴",
            "🥳",
            "💪",
        ],
    ),
];

/// Cuantos emojis recientes se recuerdan.
pub const RECIENTES: usize = 12;

/// Los recientes con `nuevo` delante, sin repetir y sin pasarse.
pub fn con_reciente(recientes: &[String], nuevo: &str) -> Vec<String> {
    std::iter::once(nuevo.to_string())
        .chain(recientes.iter().filter(|r| r.as_str() != nuevo).cloned())
        .filter(|r| !r.trim().is_empty())
        .take(RECIENTES)
        .collect()
}
