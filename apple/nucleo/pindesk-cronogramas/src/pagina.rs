//! **Las paginas**, rehechas como las de Android v0.199/v0.200
//! (`CronogramaDeObra.html`, `Presupuesto.html` y `TemaDePagina`): el
//! cronograma (lo que importa de la obra arriba y debajo el plan, con los
//! nombres quietos mientras la Gantt corre de lado), la de un original de
//! Project que no se deja leer ([`no_se_lee`]) y el presupuesto (las cifras,
//! los capitulos con su parte y las partidas, que se despliegan con
//! `<details>`). Las abre el visor de paginas, con su riel, la luna/sol,
//! exportar e imprimir.
//!
//! **Con su dia y su noche** ([`hoja_de_temas`]): los dos juegos de colores
//! en variables de CSS, para el HTML y el SVG; la noche con la clase
//! [`CLASE_NOCHE`] o con el esquema de color del navegador (la luna/sol del
//! visor), y al imprimir, al pasar a PDF ([`para_pdf`]) y al compartir
//! ([`de_dia`]), siempre de dia. Lo unico con guion es alejar el cronograma
//! y pasar a [`CLASE_ANOTADA`] al anotar ([`ALEJAR`]).
//!
//! Los rotulos los pone quien llama ([`Textos`]): en la app, el catalogo de
//! idiomas; las claves estan en [`CLAVES`].

use crate::cronograma::{Proyecto, Relacion, Tarea};
use crate::fecha::Fecha;
use crate::presupuesto::{Nodo, Presupuesto, TipoLinea};

/// Los rotulos de las paginas, por clave (las de [`CLAVES`]).
pub trait Textos {
    /// El texto de `clave`.
    fn t(&self, clave: &str) -> String;
    /// El texto de `clave` con `{ $variable }` puesto a `valor`.
    fn con(&self, clave: &str, variable: &str, valor: &str) -> String;
    /// La etiqueta del idioma para `<html lang>`.
    fn etiqueta(&self) -> String {
        "es".into()
    }
    /// El texto de `clave` con varias variables (`{ $nombre }`, `{ $fecha }`).
    /// De fabrica las sustituye en el texto de [`Textos::t`]; la app lo hace
    /// con Fluent.
    fn con_varios(&self, clave: &str, variables: &[(&str, &str)]) -> String {
        let mut s = self.t(clave);
        for (k, v) in variables {
            s = s
                .replace(&format!("{{ ${k} }}"), v)
                .replace(&format!("{{${k}}}"), v);
        }
        s
    }
}

/// Todas las claves que usan las paginas y los avisos (todas en los catalogos
/// de `pindesk-store`; lo comprueba una prueba).
pub const CLAVES: &[&str] = &[
    "obra-actividades",
    "obra-inicio",
    "obra-fin",
    "obra-dias",
    "obra-plazo",
    "obra-avance-fisico",
    "obra-criticas",
    "obra-col-edt",
    "obra-col-nombre",
    "obra-col-duracion",
    "obra-col-comienzo",
    "obra-col-predecesoras",
    "obra-dia",
    "obra-dias-semana",
    "obra-rel-cc",
    "obra-rel-ff",
    "obra-rel-cf",
    "obra-ley-avance",
    "obra-ley-critica",
    "obra-ley-resumen",
    "obra-ley-hito",
    "obra-ley-tarea",
    "obra-ley-no-laborable",
    "obra-ley-hoy",
    "obra-meses",
    "obra-presupuesto",
    "obra-certificacion",
    "obra-certificacion-numero",
    "obra-hecho-con",
    "obra-partidas",
    "obra-total",
    "obra-valorizado",
    "obra-col-item",
    "obra-col-descripcion",
    "obra-col-unidad",
    "obra-col-metrado",
    "obra-col-precio-unitario",
    "obra-col-parcial",
    "obra-medicion",
    "obra-med-unidades",
    "obra-med-largo",
    "obra-med-ancho",
    "obra-med-alto",
    "obra-recurso",
    "obra-cantidad",
    "obra-precio",
    "obra-subtotal",
    "obra-subtotal-acumulado",
    "obra-descuadre",
    "obra-error-titulo",
    "obra-error-leer",
    "obra-error-xer-sin-tareas",
    "obra-error-xml-ilegible",
    "obra-error-xml-sin-tareas",
    "obra-error-mpp",
    "obra-error-bc3-sin-raiz",
    // Los originales de Project (la libreria `lector-project`).
    "obra-mpp-no-se-lee",
    "obra-mpp-contrasena",
    "obra-mpp-version",
    "obra-mpp-sin-tareas",
    "obra-mpp-danado",
    "obra-mpp-fallo",
    "obra-mpp-abrir-con",
    "obra-mpp-detalle",
    // La pagina rehecha (Android v0.199/v0.200).
    "obra-ante-cronograma",
    "obra-ley-fase",
    "obra-k-ponderado",
    "obra-k-sin-avance",
    "obra-k-previsto",
    "obra-k-atraso",
    "obra-k-previsto-titulo",
    "obra-k-sin-avance-archivo",
    "obra-k-de-actividad",
    "obra-k-de-actividades",
    "obra-k-hitos",
    "obra-k-proximo",
    "obra-k-hitos-pasados",
    "obra-k-en-el-plan",
    "obra-k-por-empezar",
    "obra-k-empieza-en",
    "obra-k-terminado",
    "obra-k-acabo-hace",
    "obra-k-fuera-de-plazo",
    "obra-k-vencio-hace",
    "obra-k-plazo-acabado",
    "obra-k-hace",
    "obra-k-dia-de",
    "obra-k-ultimo-dia",
    "obra-k-quedan",
    "obra-k-fases",
    "obra-k-hitos-n",
    "obra-k-fases-n",
    "obra-k-al",
    "obra-k-valorizado",
    "obra-k-certificado",
    "obra-k-total",
    "obra-k-costo-directo",
    "obra-k-capitulos",
    "obra-k-mayor",
    "obra-k-partidas",
    "obra-k-con-medicion",
    "obra-por-capitulos",
    "obra-pie-presupuesto",
    "obra-k-una-actividad",
    "obra-k-un-hito",
    "obra-k-una-fase",
];

/// Para meter un texto en HTML (tambien en un atributo).
pub fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `v` con `dec` decimales y los miles separados por `sep` (el `%,.Nf` de
/// Android con `Locale.ROOT`).
pub fn agrupado(v: f64, dec: usize, sep: &str) -> String {
    let s = format!("{:.*}", dec, v.abs());
    let (entera, decimales) = match s.split_once('.') {
        Some((a, b)) => (a.to_string(), Some(b.to_string())),
        None => (s, None),
    };
    let mut con = String::new();
    for (i, c) in entera.chars().enumerate() {
        if i > 0 && (entera.len() - i) % 3 == 0 {
            con.push_str(sep);
        }
        con.push(c);
    }
    let signo = if v < 0.0 && s_no_es_cero(&con, decimales.as_deref()) {
        "-"
    } else {
        ""
    };
    match decimales {
        Some(d) => format!("{signo}{con}.{d}"),
        None => format!("{signo}{con}"),
    }
}

fn s_no_es_cero(entera: &str, dec: Option<&str>) -> bool {
    entera
        .chars()
        .chain(dec.unwrap_or("").chars())
        .any(|c| ('1'..='9').contains(&c))
}

fn corta(f: Option<Fecha>) -> String {
    f.map(|f| f.corta()).unwrap_or_default()
}

/// Un numero del cronograma: miles con espacio.
fn num(v: Option<f64>, dec: usize) -> String {
    v.map(|v| agrupado(v, dec, " ")).unwrap_or_default()
}

/// Las predecesoras como se leen: «A1000, A1010 CC» (la fin-comienzo no se
/// escribe).
pub fn predecesoras(tarea: &Tarea, t: &dyn Textos) -> String {
    tarea
        .predecesoras
        .iter()
        .map(|p| {
            let rel = match p.relacion {
                Some(Relacion::ComienzoComienzo) => Some("obra-rel-cc"),
                Some(Relacion::FinFin) => Some("obra-rel-ff"),
                Some(Relacion::ComienzoFin) => Some("obra-rel-cf"),
                Some(Relacion::FinComienzo) | None => None,
            };
            match rel {
                Some(k) => format!("{} {}", p.codigo, t.t(k)),
                None => p.codigo.clone(),
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

// ----------------------------------------------------------------- el dia y la noche

/// **Lo que va en el `<head>` de una pagina con su dia y su noche** (Android
/// v0.199, `TemaDePagina.MARCA`): que sabe ser clara y oscura y que el visor
/// la deje elegir a ella, sin ponerle su papel ni su letra.
pub const MARCA: &str = r#"<meta name="color-scheme" content="light dark"><meta name="pixpin-tema" content="dia-noche">"#;

/// La clase de `<html>` que la pone de noche (la luna/sol del visor la
/// pone ademas por el esquema de color del WebView2).
pub const CLASE_NOCHE: &str = "noche";
/// La que la deja de dia aunque el sistema o el navegador vayan de noche: la
/// que se exporta y la que se imprime.
pub const CLASE_DIA: &str = "dia";
/// **La de una pagina que ya se anota** (Android `TemaDePagina.CLASE_ANOTADA`):
/// lo anotado va en coordenadas del documento, asi que lo que iba pegado al
/// borde (los nombres, la escala, la cabeza) se suelta y el dibujo es uno
/// solo, sin lo de pantalla estrecha.
pub const CLASE_ANOTADA: &str = "anotada";

/// Si `html` es una pagina con su propio dia y noche ([`MARCA`]).
pub fn tiene_tema(html: &str) -> bool {
    html.contains(r#"name="pixpin-tema""#)
}

/// `html` con estas clases en su `<html>` (las que tuviera, fuera).
fn con_clases(html: &str, clases: &str) -> String {
    let Some(i) = html.find("<html") else {
        return html.to_string();
    };
    let Some(f) = html[i..].find('>').map(|f| i + f) else {
        return html.to_string();
    };
    let etiqueta = &html[i..f];
    let sin = match etiqueta.find(" class=\"") {
        Some(c) => {
            let resto = &etiqueta[c + 8..];
            let fin = resto.find('"').map_or(etiqueta.len(), |k| c + 8 + k + 1);
            format!("{}{}", &etiqueta[..c], &etiqueta[fin..])
        }
        None => etiqueta.to_string(),
    };
    let nueva = if clases.is_empty() {
        sin
    } else {
        format!("{sin} class=\"{clases}\"")
    };
    format!("{}{nueva}{}", &html[..i], &html[f..])
}

/// **La pagina para compartirla** (Android `TemaDePagina.paraCompartir`): de
/// dia, venga de donde venga quien la abra.
pub fn de_dia(html: &str) -> String {
    if tiene_tema(html) {
        con_clases(html, CLASE_DIA)
    } else {
        html.to_string()
    }
}

/// Lo que mide a lo ancho el plan de un cronograma (`data-ancho`), o nada.
pub fn ancho_del_plan(html: &str) -> Option<u32> {
    let i = html.find("data-ancho=\"")? + 12;
    html[i..].split('"').next()?.parse().ok()
}

/// Los px CSS que caben a lo ancho en un A3 apaisado con 15 mm de margen
/// (390 mm), con algo de holgura (Android `ANCHO_A3_APAISADO`).
pub const ANCHO_A3_APAISADO: u32 = 1440;
/// Y en un A4 de pie (180 mm): el ancho al que la pagina se encoge sola.
pub const ANCHO_A4: u32 = 680;

/// **La pagina para pasarla a PDF** (Android: «al proyecto, un cronograma
/// sale en A3 apaisado»): de dia y, si es un cronograma, en A3 apaisado con
/// el plan entero encogido a lo ancho de la hoja (`--zp`). Lo demas, de dia.
pub fn para_pdf(html: &str) -> String {
    let html = de_dia(html);
    let Some(ancho) = ancho_del_plan(&html) else {
        return html;
    };
    let zp = (ANCHO_A3_APAISADO as f64 * 100.0 / ancho.max(1) as f64).min(100.0);
    let estilo = format!(
        "<style>@page{{size:A3 landscape;margin:15mm}}html{{--zp:{}%}}</style></head>",
        f1(zp)
    );
    html.replacen("</head>", &estilo, 1)
}

/// **Las variables de los dos juegos** (Android `TemaDePagina.hoja`): el de
/// dia en `html`; el de noche con la clase [`CLASE_NOCHE`] o, si no lleva
/// [`CLASE_DIA`], con el sistema de noche (la luna/sol del visor de Windows
/// cambia el esquema de color del WebView2: cambia al momento, sin recargar
/// y sin guion); al imprimir, siempre el de dia.
pub fn hoja_de_temas(dia: &[(&str, &str)], noche: &[(&str, &str)]) -> String {
    let vars = |m: &[(&str, &str)]| {
        m.iter()
            .map(|(k, v)| format!("--{k}:{v}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    debug_assert_eq!(
        dia.iter().map(|x| x.0).collect::<Vec<_>>(),
        noche.iter().map(|x| x.0).collect::<Vec<_>>(),
        "los dos juegos llevan las mismas variables"
    );
    let (d, n) = (vars(dia), vars(noche));
    format!(
        "html{{{d};color-scheme:light}}@media (prefers-color-scheme:dark){{html:not(.{CLASE_DIA}){{{n};color-scheme:dark}}}}html.{CLASE_NOCHE}{{{n};color-scheme:dark}}@media print{{html:root{{{d};color-scheme:light}}}}"
    )
}

/// **Lo comun de las dos paginas** (Android `TemaDePagina.BASE_DIA`): el
/// papel, la tinta y sus dos grises, las rayas, el panel de las tarjetas, la
/// cabecera de las tablas, el azul, el rojo y las franjas de las fases. De
/// noche el papel es un azul muy hondo (no negro) y la tinta no llega a
/// blanco.
pub const BASE_DIA: &[(&str, &str)] = &[
    ("papel", "#ffffff"),
    ("panel", "#f4f6f9"),
    ("cab", "#f8f9fb"),
    ("tinta", "#161a20"),
    ("suave", "#566071"),
    ("tenue", "#8a93a3"),
    ("linea", "#e5e8ee"),
    ("borde", "#cdd3dc"),
    ("acento", "#2f6bea"),
    ("rojo", "#d93a40"),
    ("aviso", "#b45309"),
    ("fase0", "#e9eef6"),
    ("fase1", "#f4f6fa"),
];
pub const BASE_NOCHE: &[(&str, &str)] = &[
    ("papel", "#0f1217"),
    ("panel", "#181c23"),
    ("cab", "#14181e"),
    ("tinta", "#e7eaf0"),
    ("suave", "#a2aab8"),
    ("tenue", "#707988"),
    ("linea", "#242932"),
    ("borde", "#363d49"),
    ("acento", "#7ba6ff"),
    ("rojo", "#ff6e73"),
    ("aviso", "#f2b25c"),
    ("fase0", "#1b212c"),
    ("fase1", "#151a22"),
];

/// **Los colores propios del cronograma**, encima de los comunes (Android
/// `CronogramaDeObra.DIA`/`NOCHE`): la barra y lo hecho, lo critico, la fase,
/// el hito, los dias libres (translucidos: la franja de la fase se ve
/// debajo), las rayas, hoy, los vinculos y la sombra de la columna quieta.
pub const CRONO_DIA: &[(&str, &str)] = &[
    ("barra", "#5b8df0"),
    ("hecho", "#1d49b4"),
    ("cri", "#ee6a6e"),
    ("cri-hecho", "#a51d24"),
    ("resumen", "#39414f"),
    ("hito", "#161a20"),
    ("libre", "rgba(108,122,148,.11)"),
    ("raya", "#eff1f5"),
    ("raya2", "#dfe3ea"),
    ("hoy", "#e8590c"),
    ("sobre-hoy", "#ffffff"),
    ("flecha", "#8b96a8"),
    ("sombra", "rgba(22,26,32,.16)"),
];
pub const CRONO_NOCHE: &[(&str, &str)] = &[
    ("barra", "#3e6fd8"),
    ("hecho", "#b3ccff"),
    ("cri", "#d9484e"),
    ("cri-hecho", "#ffc4c6"),
    ("resumen", "#a4adbc"),
    ("hito", "#e7eaf0"),
    ("libre", "rgba(160,176,206,.07)"),
    ("raya", "#191d24"),
    ("raya2", "#262c36"),
    ("hoy", "#ff9d45"),
    ("sobre-hoy", "#1a1206"),
    ("flecha", "#78839a"),
    ("sombra", "rgba(0,0,0,.55)"),
];

/// **El estilo de color «Aurora»** (Android 0.220, `pindesk_ui::aurora`):
/// las mismas variables de [`BASE_DIA`] y [`CRONO_DIA`] con sus colores, de
/// dia (el papel `#EFF6FA`, no blanco; las tarjetas blancas encima) y de noche
/// (sin negro: el papel `#141D21` y los paneles un escalon mas arriba). Solo
/// en pantalla: lo que se imprime, se pasa a PDF o se comparte sale con el
/// juego de siempre ([`hoja_aurora`]).
pub const AURORA_BASE_DIA: &[(&str, &str)] = &[
    ("papel", "#eff6fa"),
    ("panel", "#ffffff"),
    ("cab", "#e8eff2"),
    ("tinta", "#182125"),
    ("suave", "#3b4e57"),
    ("tenue", "#5f737c"),
    ("linea", "#c0d5df"),
    ("borde", "#afc4ce"),
    ("acento", "#006561"),
    ("rojo", "#b12a2f"),
    ("aviso", "#7c5000"),
    ("fase0", "#e1e8eb"),
    ("fase1", "#e8eff2"),
];
pub const AURORA_BASE_NOCHE: &[(&str, &str)] = &[
    ("papel", "#141d21"),
    ("panel", "#1e272b"),
    ("cab", "#263034"),
    ("tinta", "#deeaf0"),
    ("suave", "#b5cad4"),
    ("tenue", "#8a9ea8"),
    ("linea", "#313b3f"),
    ("borde", "#495c65"),
    ("acento", "#3cdbd5"),
    ("rojo", "#ffb4ab"),
    ("aviso", "#feb958"),
    ("fase0", "#263034"),
    ("fase1", "#1e272b"),
];
pub const AURORA_CRONO_DIA: &[(&str, &str)] = &[
    ("barra", "#5fb0ab"),
    ("hecho", "#006561"),
    ("cri", "#e07a7c"),
    ("cri-hecho", "#b12a2f"),
    ("resumen", "#3b4e57"),
    ("hito", "#182125"),
    ("libre", "rgba(95,115,124,.11)"),
    ("raya", "#e8eff2"),
    ("raya2", "#d4dbde"),
    ("hoy", "#e8590c"),
    ("sobre-hoy", "#ffffff"),
    ("flecha", "#5f737c"),
    ("sombra", "rgba(24,33,37,.16)"),
];
pub const AURORA_CRONO_NOCHE: &[(&str, &str)] = &[
    ("barra", "#00807b"),
    ("hecho", "#a1f1ec"),
    ("cri", "#d9484e"),
    ("cri-hecho", "#ffdad6"),
    ("resumen", "#b5cad4"),
    ("hito", "#deeaf0"),
    ("libre", "rgba(181,202,212,.07)"),
    ("raya", "#1e272b"),
    ("raya2", "#313b3f"),
    ("hoy", "#feb958"),
    ("sobre-hoy", "#442b00"),
    ("flecha", "#8a9ea8"),
    ("sombra", "rgba(10,21,25,.55)"),
];

/// **La hoja de Aurora** para poner encima de la de una pagina con su dia y
/// su noche ([`MARCA`]): las variables de [`AURORA_BASE_DIA`] y compania con
/// mas peso que las de [`hoja_de_temas`] (`html:root`), y las mismas reglas
/// (la clase [`CLASE_NOCHE`], el esquema del navegador salvo con
/// [`CLASE_DIA`]). Solo `@media screen`: al imprimir manda la de siempre.
pub fn hoja_aurora() -> String {
    let vars = |a: &[(&str, &str)], b: &[(&str, &str)]| {
        a.iter()
            .chain(b)
            .map(|(k, v)| format!("--{k}:{v}"))
            .collect::<Vec<_>>()
            .join(";")
    };
    let d = vars(AURORA_BASE_DIA, AURORA_CRONO_DIA);
    let n = vars(AURORA_BASE_NOCHE, AURORA_CRONO_NOCHE);
    format!(
        "@media screen{{html:root{{{d}}}html:root.{CLASE_NOCHE}{{{n}}}}}@media screen and (prefers-color-scheme:dark){{html:root:not(.{CLASE_DIA}){{{n}}}}}"
    )
}

fn juntos(
    a: &[(&'static str, &'static str)],
    b: &[(&'static str, &'static str)],
) -> Vec<(&'static str, &'static str)> {
    a.iter().chain(b).copied().collect()
}

/// Lo comun de la hoja de las dos paginas (Android `TemaDePagina.COMUN`): la
/// letra, el antetitulo, el titulo y las tarjetas de las cifras, que van de
/// dos en dos **segun lo ancha que sea la cabeza, no la ventana**
/// (`@container`): anotada, la cabeza no se recoloca bajo lo anotado.
pub const COMUN: &str = r#"*{box-sizing:border-box}html,body{background:var(--papel)}
body{font:13px/1.35 "Segoe UI Variable Text","Segoe UI",system-ui,sans-serif;margin:0;padding:18px 16px 28px;color:var(--tinta);-webkit-text-size-adjust:100%;text-size-adjust:100%;font-variant-numeric:tabular-nums}
.ante{margin:0 0 4px;font-size:11px;letter-spacing:.06em;text-transform:uppercase;color:var(--acento)}
h1{font-size:21px;line-height:1.2;margin:0 0 14px;letter-spacing:-.01em;text-wrap:balance}
.kpis{display:grid;grid-template-columns:repeat(auto-fit,minmax(148px,1fr));gap:8px;max-width:980px;margin:0 0 14px}
.k{background:var(--panel);border:1px solid var(--linea);border-radius:12px;padding:10px 12px;min-width:0}
.k .e{display:block;font-size:10.5px;letter-spacing:.06em;text-transform:uppercase;color:var(--suave)}
.k b{display:block;font-size:19px;line-height:1.25;margin-top:2px;letter-spacing:-.01em}
.k .d{display:block;font-size:11.5px;color:var(--suave);margin-top:1px;overflow-wrap:anywhere}
.k .d.av{color:var(--aviso)}
.cabeza{container-type:inline-size}
@container (max-width:448px){.kpis{grid-template-columns:1fr 1fr;gap:6px}.k{padding:8px 10px;border-radius:10px}.k:first-child,.k:last-child:nth-child(even){grid-column:1/-1}.k b{font-size:17px}h1{font-size:19px;margin-bottom:10px}}
@media print{*{-webkit-print-color-adjust:exact;print-color-adjust:exact}body{padding:0}}
"#;

// ----------------------------------------------------------------- el cronograma

/// Las medidas de la pagina, en px CSS (Android v0.199, `CronogramaDeObra`):
/// las filas miden lo mismo en los nombres, en los datos y en la Gantt.
const ALTO_FILA: usize = 28;
const ALTO_LINEA: usize = 16;
const ALTO_CABECERA: usize = 48;
/// El piso de arriba de la escala; el de abajo, el resto.
const PISO: usize = 22;
/// Lo mas que ocupa un nombre: los muy largos de verdad se leen enteros.
const LINEAS: usize = 6;
/// **La columna de los nombres**, la que se queda quieta mientras la Gantt
/// corre de lado: estrecha a proposito, con el numero de fila.
const ANCHO_NOMBRE: f64 = 224.0;
const ANCHO_NUM: usize = 30;
const SANGRIA: f64 = 8.0;
/// De sangria; mas hondo ya no se sangra.
const NIVELES: usize = 6;
/// Lo que mide una letra corriente del nombre (a 12,5 px), medido con una
/// letra ancha: mejor una fila holgada que un nombre cortado.
const PX_LETRA: f64 = 7.3;
/// Lo que miden juntas las columnas de los datos: 78 + 72 + 72 + 72 + 104 + 62.
const ANCHO_DATOS: usize = 460;
/// **Lo que mide la cabeza en el visor** (las cifras, las fases, la
/// leyenda): fijo, como lo demas, para que al acercar no se recoloque al
/// ancho de la ventana; si el plan es mas estrecho, lo del plan.
const ANCHO_CABEZA: usize = 980;

/// Lo que ocupa el numero de fila: con mil filas o mas tiene una cifra mas.
fn ancho_del_numero(filas: usize) -> usize {
    ANCHO_NUM
        + if filas >= 10_000 {
            16
        } else if filas >= 1000 {
            8
        } else {
            0
        }
}

/// Lo que mide una letra contra una corriente.
fn ancho_de(c: char) -> f64 {
    match c {
        ' ' => 0.48,
        'i' | 'j' | 'l' | 'I' | '.' | ',' | ':' | ';' | '\'' | '|' | '!' => 0.5,
        't' | 'f' | 'r' | '(' | ')' | '[' | ']' | '/' | '-' | '·' => 0.66,
        'm' | 'w' => 1.46,
        'M' | 'W' | '@' | '%' => 1.63,
        c if c.is_uppercase() => 1.17,
        _ => 1.0,
    }
}

/// **Cuantas lineas ocupa el nombre** (hasta [`LINEAS`]): fija el alto de la
/// fila en los nombres, en los datos y en la Gantt a la vez.
pub fn lineas_del_nombre(nombre: &str, nivel: usize) -> usize {
    lineas_con_letra(nombre, nivel, false)
}

/// Lo mismo, sabiendo si va en negrita (las fases: caben menos).
pub fn lineas_con_letra(nombre: &str, nivel: usize, negrita: bool) -> usize {
    let cabe = (ANCHO_NOMBRE - ANCHO_NUM as f64 - 10.0 - SANGRIA * nivel.min(NIVELES) as f64)
        / PX_LETRA
        / if negrita { 1.04 } else { 1.0 };
    let mut lineas = 1;
    let mut largo = 0.0;
    for p in nombre.split_whitespace() {
        let a: f64 = p.chars().map(ancho_de).sum();
        if largo == 0.0 {
            largo = a;
        } else if largo + 0.48 + a <= cabe {
            largo += 0.48 + a;
        } else {
            lineas += 1;
            largo = a;
        }
        while largo > cabe {
            lineas += 1;
            largo -= cabe;
        }
    }
    lineas.clamp(1, LINEAS)
}

/// **La escala de la Gantt**, como el zoom de Project: por dias, por
/// semanas o por meses, segun lo largo del plan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escala {
    Dias,
    Semanas,
    Meses,
}

impl Escala {
    /// Para un plan de `dias` dias de calendario.
    pub fn para(dias: i64) -> Escala {
        if dias <= 150 {
            Escala::Dias
        } else if dias <= 560 {
            Escala::Semanas
        } else {
            Escala::Meses
        }
    }

    /// Los px de un dia.
    pub fn px_dia(self) -> f64 {
        match self {
            Escala::Dias => 24.0,
            Escala::Semanas => 8.0,
            Escala::Meses => 2.5,
        }
    }
}

fn f1(x: f64) -> String {
    format!("{x:.1}")
}

/// Un numero del SVG, sin decimales de mas: miles de filas son muchos
/// numeros.
fn n(v: f64) -> String {
    let r = (v * 10.0).round() / 10.0;
    if r == r.trunc() {
        format!("{}", r as i64)
    } else {
        format!("{r:.1}")
    }
}

/// Una parte de 0 a 1, con tres decimales.
fn n3(v: f64) -> String {
    let r = (v * 1000.0).round() / 1000.0;
    let s = format!("{r:.3}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// La relacion como se dibuja (la que falta es fin-comienzo).
fn rel(r: Option<Relacion>) -> Relacion {
    r.unwrap_or(Relacion::FinComienzo)
}

/// Un camino en angulos rectos con los codos redondeados: `p` son los
/// puntos x,y seguidos.
fn codos(sb: &mut String, p: &[f64]) {
    let k = p.len() / 2;
    if k < 2 {
        return;
    }
    sb.push_str(&format!("M{},{}", n(p[0]), n(p[1])));
    for i in 1..k {
        let (x, y) = (p[2 * i], p[2 * i + 1]);
        if i == k - 1 {
            sb.push_str(&format!("L{},{}", n(x), n(y)));
            break;
        }
        let (ax, ay) = (p[2 * i - 2] - x, p[2 * i - 1] - y);
        let (bx, by) = (p[2 * i + 2] - x, p[2 * i + 3] - y);
        let (la, lb) = (ax.hypot(ay), bx.hypot(by));
        let r = 4.0_f64.min(la / 2.0).min(lb / 2.0);
        if r < 1.0 {
            sb.push_str(&format!("L{},{}", n(x), n(y)));
            continue;
        }
        sb.push_str(&format!(
            "L{},{}Q{},{} {},{}",
            n(x + ax / la * r),
            n(y + ay / la * r),
            n(x),
            n(y),
            n(x + bx / lb * r),
            n(y + by / lb * r)
        ));
    }
}

/// La punta de una flecha en el ultimo tramo de `p`.
fn punta(sb: &mut String, p: &[f64]) {
    let k = p.len();
    if k < 4 {
        return;
    }
    let (tx, ty) = (p[k - 2], p[k - 1]);
    let (dx, dy) = (tx - p[k - 4], ty - p[k - 3]);
    let l = dx.hypot(dy);
    if l <= 0.0 {
        return;
    }
    let (ux, uy) = (dx / l, dy / l);
    let (bx, by) = (tx - ux * 6.0, ty - uy * 6.0);
    sb.push_str(&format!(
        "M{},{}L{},{}L{},{}z",
        n(tx),
        n(ty),
        n(bx - uy * 3.2),
        n(by + ux * 3.2),
        n(bx + uy * 3.2),
        n(by - ux * 3.2)
    ));
}

/// **La pagina del cronograma** con la raya de hoy (la fecha del equipo).
pub fn cronograma(p: &Proyecto, t: &dyn Textos) -> String {
    let hoy = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()
        .map(|d| Fecha::de_dias((d.as_secs() / 86_400) as i64));
    cronograma_con_hoy(p, t, hoy)
}

/// **La pagina del cronograma** (Android v0.199/v0.200, `CronogramaDeObra.html`,
/// rehecha: la de antes copiaba el Project de 2010). Arriba lo que importa de
/// la obra: el plazo, el avance contra lo previsto a hoy, la ruta critica, el
/// proximo hito, por que dia va y las fases de un vistazo. Debajo el plan en
/// tres columnas con las filas del mismo alto: **los nombres** (con su numero
/// de fila y sangrados por fase), que se quedan quietos mientras lo demas
/// corre de lado; **los datos** (EDT, duracion, comienzo, fin, predecesoras,
/// avance); y **la Gantt**, con su escala de dos pisos que se queda arriba
/// al bajar, los dias no laborables, las barras con su fecha y su avance, las
/// fases en barra fina, los hitos en rombo, la ruta critica en rojo, los
/// vinculos (que no pisan las fechas) y la raya de hoy.
///
/// Con sus dos juegos de colores ([`hoja_de_temas`]), ligera con miles de
/// filas (sin estilos por fila: el alto y la sangria van por clase, y el
/// fondo y los vinculos en unos pocos trazos) y, al imprimir, el plan de una
/// pieza y encogido al ancho de la hoja. El unico guion es el de alejar
/// ([`ALEJAR`]); sin el, la pagina se ve igual.
pub fn cronograma_con_hoy(p: &Proyecto, t: &dyn Textos, hoy: Option<Fecha>) -> String {
    let ini = p.inicio();
    let fin = p.fin();
    let dias = match (ini, fin) {
        (Some(a), Some(b)) => a.dias_hasta(&b).max(0) + 1,
        _ => 1,
    };
    let escala = Escala::para(dias);
    let px = escala.px_dia();
    // La Gantt empieza el lunes de la semana del inicio (o el dia 1 del mes)
    // y acaba con sitio para los rotulos.
    let base = ini
        .or(hoy)
        .unwrap_or_else(|| Fecha::de_dias(0))
        .a_medianoche();
    let d0 = match escala {
        Escala::Meses => base.primero_del_mes(),
        _ => base.mas_dias(1 - base.dia_de_la_semana() as i64),
    };
    let d_n = fin.unwrap_or(d0).a_medianoche().mas_dias(match escala {
        Escala::Dias => 7,
        Escala::Semanas => 21,
        Escala::Meses => 45,
    });
    let n_dias = d0.dias_hasta(&d_n).max(0) + 1;
    let ancho = (n_dias as f64 * px) as usize;
    let x = |f: Fecha| d0.minutos_hasta(&f) as f64 / 1440.0 * px;
    let x_dia = |f: Fecha| d0.dias_hasta(&f) as f64 * px;
    // El fin de una tarea es «el 2 dic a las 18:00»: en la escala por dias,
    // la barra cubre el dia entero.
    let x_fin = |f: Fecha| {
        if escala == Escala::Dias && (f.hora, f.minuto, f.segundo) != (0, 0, 0) {
            x(f.a_medianoche().mas_dias(1))
        } else {
            x(f)
        }
    };
    let x_ini = |f: Fecha| {
        if escala == Escala::Dias {
            x(f.a_medianoche())
        } else {
            x(f)
        }
    };
    let libre = |d: i64| match &p.libres {
        Some(l) => l.binary_search(&d).is_ok(),
        None => Fecha::de_dias(d).dia_de_la_semana() >= 6,
    };
    let meses = t.t("obra-meses");
    let meses: Vec<&str> = meses.split_whitespace().collect();
    let mes = |m: u8| {
        meses
            .get(m as usize - 1)
            .map_or_else(|| m.to_string(), |s| s.to_string())
    };
    let corta_f = |f: Fecha| format!("{} {}", f.dia, mes(f.mes));
    let larga_f = |f: Fecha| format!("{} {} {}", f.dia, mes(f.mes), f.ano);
    let letras = t.t("obra-dias-semana");
    let letras: Vec<&str> = letras.split_whitespace().collect();
    let n_dias_txt = |v: i64| {
        if v == 1 {
            t.con("obra-dia", "n", &v.to_string())
        } else {
            t.con("obra-dias", "n", &v.to_string())
        }
    };

    // Las filas: sus lineas (por el nombre), su alto y donde empieza cada una.
    let tareas = &p.tareas;
    let lineas: Vec<usize> = tareas
        .iter()
        .map(|x| lineas_con_letra(&x.nombre, x.nivel, x.resumen))
        .collect();
    let mut ys = vec![0usize; tareas.len() + 1];
    for i in 0..tareas.len() {
        ys[i + 1] = ys[i] + ALTO_FILA + (lineas[i] - 1) * ALTO_LINEA;
    }
    let alto_total = ys[tareas.len()];
    let fila_de: std::collections::HashMap<&str, usize> = tareas
        .iter()
        .enumerate()
        .map(|(i, x)| (x.id.as_str(), i))
        .collect();
    // De cada fila, lo que ocupa su figura: de donde a donde, a que altura y
    // cuanto sube y baja del centro.
    let mut xa = vec![0.0; tareas.len()];
    let mut xb = vec![0.0; tareas.len()];
    let mut ym = vec![0.0; tareas.len()];
    let mut sube = vec![0.0; tareas.len()];
    let mut baja = vec![0.0; tareas.len()];
    for (i, ta) in tareas.iter().enumerate() {
        ym[i] = (ys[i] + ys[i + 1]) as f64 / 2.0;
        let (a, b) = match (ta.inicio, ta.fin.or(ta.inicio)) {
            (Some(a), Some(b)) => (a, b),
            _ => continue,
        };
        if ta.hito {
            xa[i] = x(a);
            xb[i] = xa[i];
            sube[i] = 7.0;
            baja[i] = 7.0;
        } else if ta.resumen {
            xa[i] = x_ini(a);
            xb[i] = x_fin(b).max(xa[i] + 2.0);
            sube[i] = 3.0;
            baja[i] = 6.0;
        } else {
            xa[i] = x_ini(a);
            xb[i] = x_fin(b).max(xa[i] + 3.0);
            sube[i] = 6.0;
            baja[i] = 6.0;
        }
    }

    // ---- La escala (se queda arriba al bajar) ----
    let mut rotulos = String::new();
    let mut libres_arriba = String::new();
    let mut celda_hoy = String::new();
    let mut fuertes = String::new();
    let mut finas = String::new();
    let rotulo = |s: &mut String, xr: f64, yr: usize, texto: &str, clase: &str, centrado: bool| {
        s.push_str(&format!(
            r#"<text x="{}" y="{yr}" class="{clase}"{}>{}</text>"#,
            n(xr),
            if centrado {
                r#" text-anchor="middle""#
            } else {
                ""
            },
            esc(texto)
        ));
    };
    // ---- El fondo de la Gantt: pocas figuras, por muchas filas que haya ----
    let mut rayas1 = String::new();
    let mut rayas2 = String::new();
    match escala {
        Escala::Dias => {
            for i in 0..n_dias {
                let d = d0.mas_dias(i);
                let xi = i as f64 * px;
                if d.dia_de_la_semana() == 1 {
                    fuertes.push_str(&format!("M{},0V{ALTO_CABECERA}", n(xi)));
                    rayas2.push_str(&format!("M{},0V{alto_total}", n(xi)));
                    rotulo(&mut rotulos, xi + 7.0, 15, &larga_f(d), "e1", false);
                } else {
                    finas.push_str(&format!("M{},{PISO}V{ALTO_CABECERA}", n(xi)));
                    rayas1.push_str(&format!("M{},0V{alto_total}", n(xi)));
                }
                let es_hoy = hoy.is_some_and(|h| h.dias() == d.dias());
                if libre(d.dias()) {
                    libres_arriba.push_str(&format!(
                        "M{},{PISO}h{}V{ALTO_CABECERA}h-{}z",
                        n(xi),
                        n(px),
                        n(px)
                    ));
                }
                if es_hoy {
                    celda_hoy = format!(
                        r#"<rect x="{}" y="{}" width="{}" height="14" rx="7" class="hoy-f"/>"#,
                        n(xi + 3.0),
                        PISO + 11,
                        n(px - 6.0)
                    );
                }
                let letra = letras
                    .get(d.dia_de_la_semana() as usize - 1)
                    .copied()
                    .unwrap_or("");
                rotulo(&mut rotulos, xi + px / 2.0, PISO + 10, letra, "e3", true);
                let clase = if es_hoy {
                    "e2 hoy-t"
                } else if libre(d.dias()) {
                    "e2 l"
                } else {
                    "e2"
                };
                rotulo(
                    &mut rotulos,
                    xi + px / 2.0,
                    PISO + 22,
                    &d.dia.to_string(),
                    clase,
                    true,
                );
            }
        }
        Escala::Semanas => {
            let mut m = d0.primero_del_mes();
            while m <= d_n {
                let sig = m.mes_siguiente();
                let a = x_dia(m).max(0.0);
                let b = x_dia(sig).min(ancho as f64);
                if x_dia(m) >= 0.0 {
                    fuertes.push_str(&format!("M{},0V{ALTO_CABECERA}", n(a)));
                    rayas2.push_str(&format!("M{},0V{alto_total}", n(a)));
                }
                if b - a >= 110.0 {
                    rotulo(
                        &mut rotulos,
                        a + 7.0,
                        15,
                        &format!("{} {}", mes(m.mes), m.ano),
                        "e1",
                        false,
                    );
                } else if b - a >= 30.0 {
                    rotulo(&mut rotulos, a + 7.0, 15, &mes(m.mes), "e1", false);
                }
                m = sig;
            }
            let mut d = d0;
            while d <= d_n {
                let xi = x_dia(d);
                if d.dia != 1 {
                    finas.push_str(&format!("M{},{PISO}V{ALTO_CABECERA}", n(xi)));
                    rayas1.push_str(&format!("M{},0V{alto_total}", n(xi)));
                }
                rotulo(
                    &mut rotulos,
                    xi + 5.0,
                    PISO + 17,
                    &d.dia.to_string(),
                    "e2",
                    false,
                );
                d = d.mas_dias(7);
            }
        }
        Escala::Meses => {
            let mut y = Fecha::nueva(d0.ano, 1, 1, 0, 0, 0).unwrap_or(d0);
            while y <= d_n {
                let sig = Fecha::nueva(y.ano + 1, 1, 1, 0, 0, 0).unwrap_or(d_n.mas_dias(1));
                let a = x_dia(y).max(0.0);
                let b = x_dia(sig).min(ancho as f64);
                if x_dia(y) >= 0.0 {
                    fuertes.push_str(&format!("M{},0V{ALTO_CABECERA}", n(a)));
                    rayas2.push_str(&format!("M{},0V{alto_total}", n(a)));
                }
                if b - a >= 34.0 {
                    rotulo(&mut rotulos, a + 7.0, 15, &y.ano.to_string(), "e1", false);
                }
                y = sig;
            }
            let mut m = d0;
            while m <= d_n {
                let sig = m.mes_siguiente();
                let (a, b) = (x_dia(m), x_dia(sig));
                if m.mes != 1 {
                    finas.push_str(&format!("M{},{PISO}V{ALTO_CABECERA}", n(a)));
                    rayas1.push_str(&format!("M{},0V{alto_total}", n(a)));
                }
                rotulo(
                    &mut rotulos,
                    (a + b) / 2.0,
                    PISO + 17,
                    &mes(m.mes),
                    "e2",
                    true,
                );
                m = sig;
            }
        }
    }
    let mut regla = format!(
        r#"<svg class="regla" width="{ancho}" height="{ALTO_CABECERA}" viewBox="0 0 {ancho} {ALTO_CABECERA}" xmlns="http://www.w3.org/2000/svg"><rect width="{ancho}" height="{ALTO_CABECERA}" class="ce"/>"#
    );
    if !libres_arriba.is_empty() {
        regla.push_str(&format!(r#"<path d="{libres_arriba}" class="nl"/>"#));
    }
    regla.push_str(&format!(
        r#"<path d="M0,{PISO}H{ancho}{finas}" class="g1"/>"#
    ));
    if !fuertes.is_empty() {
        regla.push_str(&format!(r#"<path d="{fuertes}" class="g2"/>"#));
    }
    regla.push_str(&celda_hoy);
    regla.push_str(&rotulos);
    let hoy_dentro = hoy.filter(|h| d0.dias() <= h.dias() && h.dias() <= d_n.dias());
    let x_hoy = hoy_dentro.map_or(0.0, |h| x(h.a_medianoche()) + px.min(24.0) / 2.0);
    let x_hoy = if escala == Escala::Dias {
        x_hoy
    } else {
        hoy_dentro.map_or(0.0, |h| x(h.a_medianoche()) + 0.5 * px)
    };
    if hoy_dentro.is_some() {
        let xr = x_hoy.clamp(17.0, (ancho as f64 - 17.0).max(17.0));
        regla.push_str(&format!(
            r#"<rect x="{}" y="4" width="32" height="15" rx="7.5" class="hoy-f"/><text x="{}" y="15" class="hoy-t e4" text-anchor="middle">{}</text>"#,
            n(xr - 16.0),
            n(xr),
            esc(&t.t("obra-ley-hoy"))
        ));
    }
    regla.push_str("</svg>");

    let mut svg = format!(
        r#"<svg class="gantt" width="{ancho}" height="{alto_total}" viewBox="0 0 {ancho} {alto_total}" xmlns="http://www.w3.org/2000/svg">"#
    );
    // Las franjas de las fases, debajo de todo.
    for nivel in 0..=1 {
        let mut f = String::new();
        for (i, ta) in tareas.iter().enumerate() {
            if ta.resumen && ta.nivel == nivel {
                f.push_str(&format!("M0,{}H{ancho}V{}H0z", ys[i], ys[i + 1]));
            }
        }
        if !f.is_empty() {
            svg.push_str(&format!(r#"<path d="{f}" class="f{nivel}"/>"#));
        }
    }
    // Los dias no laborables, juntando los seguidos (un sabado y su domingo
    // son una sola figura). Por meses no: serian rayas de 2,5 px.
    if escala != Escala::Meses {
        let mut f = String::new();
        let mut i = 0;
        while i < n_dias {
            if !libre(d0.dias() + i) {
                i += 1;
                continue;
            }
            let mut j = i;
            while j + 1 < n_dias && libre(d0.dias() + j + 1) {
                j += 1;
            }
            let w = (j - i + 1) as f64 * px;
            f.push_str(&format!(
                "M{},0h{}V{alto_total}h-{}z",
                n(i as f64 * px),
                n(w),
                n(w)
            ));
            i = j + 1;
        }
        if !f.is_empty() {
            svg.push_str(&format!(r#"<path d="{f}" class="nl"/>"#));
        }
    }
    if !rayas1.is_empty() {
        svg.push_str(&format!(r#"<path d="{rayas1}" class="g1"/>"#));
    }
    // Las rayas de las filas (medio pixel arriba: caen sobre el borde de la
    // fila de los nombres).
    let mut filas = String::new();
    for i in 0..tareas.len() {
        filas.push_str(&format!("M0,{}H{ancho}", f1(ys[i + 1] as f64 - 0.5)));
    }
    svg.push_str(&format!(r#"<path d="{filas}" class="rf"/>"#));
    if !rayas2.is_empty() {
        svg.push_str(&format!(r#"<path d="{rayas2}" class="g2"/>"#));
    }
    if hoy_dentro.is_some() {
        svg.push_str(&format!(
            r#"<path d="M{},0V{alto_total}" class="hoy"/>"#,
            n(x_hoy)
        ));
    }

    // Los vinculos, debajo de las barras: dos trazos (lo normal y lo critico)
    // y sus puntas, no uno por flecha. Salen **por debajo del final** de la
    // predecesora (o por arriba, si la sucesora esta mas arriba) y entran por
    // la izquierda de la sucesora: asi no pasan por encima de la fecha que
    // cada barra lleva a su derecha.
    let mut lineas_v = [String::new(), String::new()];
    let mut puntas_v = [String::new(), String::new()];
    for (j, b) in tareas.iter().enumerate() {
        for v in &b.predecesoras {
            let Some(&i) = fila_de.get(v.id.as_str()) else {
                continue;
            };
            let a = &tareas[i];
            if i == j || a.inicio.is_none() || b.inicio.is_none() {
                continue;
            }
            let k = usize::from(a.critica && b.critica);
            let (ya, yb) = (ym[i], ym[j]);
            let abajo = yb > ya;
            let tipo = rel(v.relacion);
            let sale_del_inicio =
                matches!(tipo, Relacion::ComienzoComienzo | Relacion::ComienzoFin);
            let llega_al_fin = matches!(tipo, Relacion::FinFin | Relacion::ComienzoFin);
            let medio = (xa[i] + xb[i]) / 2.0;
            let sx = if a.hito {
                xa[i]
            } else if sale_del_inicio {
                (xa[i] + 5.0).min(medio)
            } else if llega_al_fin {
                (xb[i] - 5.0).max(medio)
            } else {
                let lo = (xa[i] + 3.0).min(medio);
                let hi = (xb[i] - 4.0).max(medio);
                (xa[j] - if b.hito { 16.0 } else { 9.0 }).clamp(lo.min(hi), hi.max(lo))
            };
            let sy = if abajo { ya + baja[i] } else { ya - sube[i] };
            let y_medio = if abajo { ys[i + 1] } else { ys[i] } as f64;
            let camino: Vec<f64> = if llega_al_fin {
                let ex = xb[j] + if b.hito { 7.0 } else { 0.0 };
                let xv = sx.max(ex + 10.0);
                if xv == sx {
                    vec![sx, sy, sx, yb, ex + 1.0, yb]
                } else {
                    vec![sx, sy, sx, y_medio, xv, y_medio, xv, yb, ex + 1.0, yb]
                }
            } else {
                let ex = xa[j] - if b.hito { 7.0 } else { 0.0 };
                if ex >= sx + 7.0 {
                    vec![sx, sy, sx, yb, ex - 1.0, yb]
                } else {
                    vec![
                        sx,
                        sy,
                        sx,
                        y_medio,
                        ex - 10.0,
                        y_medio,
                        ex - 10.0,
                        yb,
                        ex - 1.0,
                        yb,
                    ]
                }
            };
            codos(&mut lineas_v[k], &camino);
            punta(&mut puntas_v[k], &camino);
        }
    }
    for k in 0..2 {
        if !lineas_v[k].is_empty() {
            let c = if k == 1 { " c" } else { "" };
            svg.push_str(&format!(
                r#"<path d="{}" class="fl{c}"/><path d="{}" class="pf{c}"/>"#,
                lineas_v[k], puntas_v[k]
            ));
        }
    }

    // Las barras, con sus fechas (si la escala deja sitio) y su avance.
    let con_fechas = escala != Escala::Meses;
    for (i, ta) in tareas.iter().enumerate() {
        let Some(t_ini) = ta.inicio else {
            continue;
        };
        let (a, b, y) = (xa[i], xb[i], ym[i]);
        let c = if ta.critica { " c" } else { "" };
        if ta.hito {
            svg.push_str(&format!(
                r#"<path d="M{},{}l7,7l-7,7l-7,-7z" class="hi{c}"/><text x="{}" y="{}" class="fe hf">{}</text>"#,
                n(a),
                n(y - 7.0),
                n(a + 12.0),
                n(y + 4.0),
                esc(&corta_f(t_ini))
            ));
        } else if ta.resumen {
            if b - a < 8.0 {
                svg.push_str(&format!(
                    r#"<rect x="{}" y="{}" width="{}" height="6" rx="1" class="rs"/>"#,
                    n(a),
                    n(y - 3.0),
                    n(b - a)
                ));
            } else {
                svg.push_str(&format!(
                    r#"<path d="M{},{}H{}V{}h-3V{}H{}V{}h-3z" class="rs"/>"#,
                    n(a),
                    n(y - 3.0),
                    n(b),
                    n(y + 6.0),
                    n(y + 3.0),
                    n(a + 3.0),
                    n(y + 6.0)
                ));
            }
        } else {
            svg.push_str(&format!(
                r#"<rect x="{}" y="{}" width="{}" height="12" rx="3" class="b{c}"/>"#,
                n(a),
                n(y - 6.0),
                n(b - a)
            ));
            let av = ta.avance.unwrap_or(0.0).clamp(0.0, 100.0);
            if av > 0.0 {
                svg.push_str(&format!(
                    r#"<rect x="{}" y="{}" width="{}" height="12" rx="3" class="h{c}"/>"#,
                    n(a),
                    n(y - 6.0),
                    n(((b - a) * av / 100.0).max(3.0_f64.min(b - a)))
                ));
            }
            let mut al_lado = Vec::new();
            if con_fechas && let Some(f) = ta.fin {
                al_lado.push(corta_f(f));
            }
            if av > 0.0 {
                al_lado.push(format!("{}%", num(Some(av), 0)));
            }
            if !al_lado.is_empty() {
                svg.push_str(&format!(
                    r#"<text x="{}" y="{}" class="fe">{}</text>"#,
                    n(b + 5.0),
                    n(y + 4.0),
                    esc(&al_lado.join(" · "))
                ));
            }
        }
    }
    svg.push_str("</svg>");

    // ---- Los nombres y los datos, fila por fila con el alto de la Gantt ----
    let mut nombres = format!(
        r#"<div class="th"><i>#</i><span>{}</span></div>"#,
        esc(&t.t("obra-col-nombre"))
    );
    let mut datos = format!(
        r#"<div class="th"><span class="c-e">{}</span><span class="c-d">{}</span><span class="c-f">{}</span><span class="c-f">{}</span><span class="c-p">{}</span><span class="c-a">{}</span></div>"#,
        esc(&t.t("obra-col-edt")),
        esc(&t.t("obra-col-duracion")),
        esc(&t.t("obra-col-comienzo")),
        esc(&t.t("obra-fin")),
        esc(&t.t("obra-col-predecesoras")),
        esc(&t.t("obra-ley-avance")),
    );
    for (i, ta) in tareas.iter().enumerate() {
        let mut clase = format!("f l{}", lineas[i]);
        if ta.resumen {
            clase.push_str(&format!(" s n{}", ta.nivel.min(2)));
        }
        if ta.critica && !ta.resumen {
            clase.push_str(" c");
        }
        let dur = ta
            .duracion_dias
            .map(|d| {
                let v = num(Some(d), if d % 1.0 == 0.0 { 0 } else { 1 });
                if d == 1.0 {
                    t.con("obra-dia", "n", &v)
                } else {
                    t.con("obra-dias", "n", &v)
                }
            })
            .unwrap_or_default();
        nombres.push_str(&format!(
            r#"<div class="{clase} g{}" tabindex="0"><i>{}</i><span class="t">{}</span></div>"#,
            ta.nivel.min(NIVELES),
            i + 1,
            esc(ta.nombre.trim())
        ));
        datos.push_str(&format!(
            r#"<div class="{clase}"><span class="c-e">{}</span><span class="c-d">{}</span><span class="c-f">{}</span><span class="c-f">{}</span><span class="c-p">{}</span>"#,
            esc(&ta.codigo),
            esc(&dur),
            corta(ta.inicio),
            corta(ta.fin),
            esc(&predecesoras(ta, t)),
        ));
        // La barrita bajo el porcentaje, solo donde hay algo hecho: con todo
        // a cero seria una raya en cada fila.
        match ta.avance {
            Some(a) if a > 0.0 => datos.push_str(&format!(
                r#"<span class="c-a" style="--p:{}">{}%</span></div>"#,
                n3(a.clamp(0.0, 100.0) / 100.0),
                num(Some(a), 0)
            )),
            Some(a) => datos.push_str(&format!(
                r#"<span class="c-a">{}%</span></div>"#,
                num(Some(a), 0)
            )),
            None => datos.push_str(r#"<span class="c-a"></span></div>"#),
        }
    }

    // ---- Lo que importa de la obra ----
    let actividades = tareas.iter().filter(|x| !x.resumen && !x.hito).count();
    let hitos: Vec<&Tarea> = tareas.iter().filter(|x| x.hito && !x.resumen).collect();
    let con_peso: Vec<&Tarea> = tareas
        .iter()
        .filter(|x| !x.resumen && x.duracion_dias.is_some_and(|d| d > 0.0))
        .collect();
    let con_avance: Vec<&&Tarea> = con_peso.iter().filter(|x| x.avance.is_some()).collect();
    let peso = |v: &[&&Tarea]| v.iter().filter_map(|x| x.duracion_dias).sum::<f64>();
    let avance = (!con_avance.is_empty()).then(|| {
        con_avance
            .iter()
            .map(|x| x.avance.unwrap_or(0.0) * x.duracion_dias.unwrap_or(0.0))
            .sum::<f64>()
            / peso(&con_avance)
    });
    // Lo previsto a hoy: de cada tarea, la parte de su plazo ya pasada al
    // acabar el dia, pesada por su duracion.
    let previsto = match hoy {
        Some(h) if !con_peso.is_empty() => {
            let corte = h.a_medianoche().mas_dias(1);
            let total: f64 = con_peso.iter().filter_map(|x| x.duracion_dias).sum();
            let hecho: f64 = con_peso
                .iter()
                .map(|x| {
                    let parte = match (x.inicio, x.fin) {
                        (Some(a), Some(b)) if corte > a => {
                            if corte >= b {
                                1.0
                            } else {
                                a.minutos_hasta(&corte) as f64 / a.minutos_hasta(&b).max(1) as f64
                            }
                        }
                        _ => 0.0,
                    };
                    parte * x.duracion_dias.unwrap_or(0.0)
                })
                .sum();
            Some(hecho / total * 100.0)
        }
        _ => None,
    };
    let criticas = tareas.iter().filter(|x| x.critica && !x.resumen).count();
    let mut k = String::new();
    let tarjeta = |k: &mut String,
                   etiqueta: &str,
                   valor: &str,
                   detalle: &str,
                   aviso: bool,
                   extra: &str| {
        k.push_str(&format!(
            r#"<div class="k"><span class="e">{}</span><b>{}</b>{extra}<span class="d{}">{}</span></div>"#,
            esc(etiqueta),
            esc(valor),
            if aviso { " av" } else { "" },
            esc(detalle)
        ));
    };
    if let (Some(a), Some(b)) = (ini, fin) {
        tarjeta(
            &mut k,
            &t.t("obra-plazo"),
            &n_dias_txt(dias),
            &format!("{} → {}", larga_f(a), larga_f(b)),
            false,
            "",
        );
    }
    // Un plan al que nunca se le apunto avance (todo a cero) no esta
    // «atrasado»: no se sabe. Solo se compara con lo previsto, y se avisa,
    // cuando el archivo trae algo hecho.
    let seguido = avance.is_some_and(|a| a > 0.0);
    let pct = |v: f64| format!("{}%", num(Some(v), 0));
    if let Some(av) = avance {
        let atraso = seguido && previsto.is_some_and(|p| av < p - 0.5);
        let barra = format!(
            r#"<i class="pb" style="--p:{}{}"{}></i>"#,
            n3(av / 100.0),
            previsto.map_or(String::new(), |q| format!(";--q:{}", n3(q / 100.0))),
            if previsto.is_some() { " data-q" } else { "" }
        );
        let detalle = match previsto {
            None if seguido => t.t("obra-k-ponderado"),
            None => t.t("obra-k-sin-avance"),
            Some(q) if atraso => format!(
                "{} · {}",
                t.con("obra-k-previsto", "p", &pct(q)),
                t.con("obra-k-atraso", "pts", &num(Some(q - av), 0))
            ),
            Some(q) if seguido => t.con("obra-k-previsto", "p", &pct(q)),
            Some(q) => format!(
                "{} · {}",
                t.t("obra-k-sin-avance"),
                t.con("obra-k-previsto", "p", &pct(q))
            ),
        };
        tarjeta(
            &mut k,
            &t.t("obra-ley-avance"),
            &format!("{}%", num(Some(av), if av % 1.0 == 0.0 { 0 } else { 1 })),
            &detalle,
            atraso,
            &barra,
        );
    } else if let Some(q) = previsto {
        tarjeta(
            &mut k,
            &t.t("obra-k-previsto-titulo"),
            &pct(q),
            &t.t("obra-k-sin-avance-archivo"),
            false,
            "",
        );
    }
    let cuantas = actividades + hitos.len();
    tarjeta(
        &mut k,
        &t.t("obra-ley-critica"),
        &criticas.to_string(),
        &if cuantas == 1 {
            t.con("obra-k-de-actividad", "n", "1")
        } else {
            t.con("obra-k-de-actividades", "n", &cuantas.to_string())
        },
        false,
        "",
    );
    if !hitos.is_empty() {
        let proximo = hoy.and_then(|h| {
            hitos
                .iter()
                .filter(|x| x.inicio.is_some_and(|i| i.dias() >= h.dias()))
                .min_by_key(|x| x.inicio.map(|i| i.segundos()))
        });
        let detalle = match (proximo, hoy) {
            (Some(pr), _) => t.con_varios(
                "obra-k-proximo",
                &[
                    ("nombre", pr.nombre.trim()),
                    ("fecha", &pr.inicio.map(corta_f).unwrap_or_default()),
                ],
            ),
            (None, Some(_)) => t.t("obra-k-hitos-pasados"),
            (None, None) => t.t("obra-k-en-el-plan"),
        };
        tarjeta(
            &mut k,
            &t.t("obra-k-hitos"),
            &hitos.len().to_string(),
            &detalle,
            false,
            "",
        );
    }
    if let (Some(h), Some(a), Some(b)) = (hoy, ini, fin) {
        let rotulo_hoy = t.t("obra-ley-hoy");
        if h.dias() < a.dias() {
            tarjeta(
                &mut k,
                &rotulo_hoy,
                &t.t("obra-k-por-empezar"),
                &t.con(
                    "obra-k-empieza-en",
                    "dias",
                    &n_dias_txt(a.dias() - h.dias()),
                ),
                false,
                "",
            );
        } else if h.dias() > b.dias() {
            let hace = n_dias_txt(h.dias() - b.dias());
            if avance.is_some_and(|v| v >= 99.95) {
                tarjeta(
                    &mut k,
                    &rotulo_hoy,
                    &t.t("obra-k-terminado"),
                    &t.con("obra-k-acabo-hace", "dias", &hace),
                    false,
                    "",
                );
            } else if seguido {
                tarjeta(
                    &mut k,
                    &rotulo_hoy,
                    &t.t("obra-k-fuera-de-plazo"),
                    &t.con("obra-k-vencio-hace", "dias", &hace),
                    true,
                    "",
                );
            } else {
                tarjeta(
                    &mut k,
                    &rotulo_hoy,
                    &t.t("obra-k-plazo-acabado"),
                    &t.con("obra-k-hace", "dias", &hace),
                    false,
                    "",
                );
            }
        } else {
            let quedan = b.dias() - h.dias();
            tarjeta(
                &mut k,
                &rotulo_hoy,
                &t.con_varios(
                    "obra-k-dia-de",
                    &[
                        ("n", &(h.dias() - a.dias() + 1).to_string()),
                        ("total", &dias.to_string()),
                    ],
                ),
                &if quedan == 0 {
                    t.t("obra-k-ultimo-dia")
                } else {
                    t.con("obra-k-quedan", "dias", &n_dias_txt(quedan))
                },
                false,
                "",
            );
        }
    }
    // **Las fases, de un vistazo**: la obra entera en el ancho de la ventana.
    // Las del primer nivel que tenga mas de una (muchos planes cuelgan todo
    // de una sola raiz).
    let fases: Vec<&Tarea> = (0..=3)
        .map(|nivel| {
            tareas
                .iter()
                .filter(|x| x.resumen && x.nivel == nivel && x.inicio.is_some() && x.fin.is_some())
                .collect::<Vec<_>>()
        })
        .find(|v| v.len() >= 2)
        .unwrap_or_default();
    let mut vistazo = String::new();
    if let (Some(a), Some(b)) = (ini, fin) {
        let total = a.minutos_hasta(&b) as f64;
        if (2..=16).contains(&fases.len()) && total > 0.0 {
            let parte = |f: Fecha| (a.minutos_hasta(&f) as f64 / total).clamp(0.0, 1.0);
            let de_hoy = hoy
                .map(|h| Fecha {
                    hora: 12,
                    ..h.a_medianoche()
                })
                .filter(|h| *h >= a && *h <= b)
                .map(parte);
            vistazo.push_str(&format!(
                r#"<div class="fases"{}><div class="fz-t"><span class="e">{}</span><span><span>{}</span><span>{}</span></span></div>"#,
                de_hoy.map_or(String::new(), |h| format!(r#" style="--h:{}" data-h"#, n3(h))),
                esc(&t.t("obra-k-fases")),
                esc(&corta_f(a)),
                esc(&corta_f(b))
            ));
            for f in &fases {
                let hecho = f.avance.unwrap_or(0.0).clamp(0.0, 100.0) / 100.0;
                vistazo.push_str(&format!(
                    r#"<div class="fz{}"><span>{}</span><em><i style="--a:{};--b:{};--p:{}"></i></em></div>"#,
                    if f.critica { " c" } else { "" },
                    esc(f.nombre.trim()),
                    n3(f.inicio.map_or(0.0, parte)),
                    n3(f.fin.map_or(0.0, parte)),
                    n3(hecho)
                ));
            }
            vistazo.push_str("</div>");
        }
    }
    // Al imprimir, el plan entero encogido al ancho de la hoja (el visor
    // puede dar otro con `--zp`): mejor pequeno y completo que cortado. Y de
    // una pieza (`inline-flex`): si no, al partir en hojas la tabla y la
    // Gantt se reparten cada una por su lado y dejan de casar.
    let num_ancho = ancho_del_numero(tareas.len());
    let ancho_del_plan = ANCHO_NOMBRE as usize - ANCHO_NUM + num_ancho + ANCHO_DATOS + ancho + 2;
    let al_imprimir = n((ANCHO_A4 as f64 / ancho_del_plan as f64).min(1.0) * 100.0);
    let fases_n = tareas.iter().filter(|x| x.resumen).count();
    let cuenta = |v: usize, una: &str, varias: &str| {
        if v == 1 {
            t.t(una)
        } else {
            t.con(varias, "n", &v.to_string())
        }
    };
    let mut pie = vec![cuenta(
        actividades,
        "obra-k-una-actividad",
        "obra-actividades",
    )];
    if !hitos.is_empty() {
        pie.push(cuenta(hitos.len(), "obra-k-un-hito", "obra-k-hitos-n"));
    }
    pie.push(cuenta(fases_n, "obra-k-una-fase", "obra-k-fases-n"));
    if let Some(h) = hoy {
        pie.push(t.con("obra-k-al", "fecha", &larga_f(h)));
    }
    let estilo_num = if num_ancho == ANCHO_NUM {
        String::new()
    } else {
        format!(r#" style="--num:{num_ancho}px""#)
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">{MARCA}
<title>{titulo}</title><style>{temas}
{COMUN}{HOJA_CRONOGRAMA}
@media print{{.crono{{width:auto}}.cabeza{{position:static;width:auto}}.cabeza,.nom,.th,.regla{{transform:none!important}}.nom,.th,.regla{{position:static}}.nom{{box-shadow:none}}.plan{{display:inline-flex;vertical-align:top;zoom:var(--zp,{al_imprimir}%)}}
html.anotada .plan{{zoom:1}}html.anotada body{{zoom:var(--zp,{al_imprimir}%)}}}}
</style></head><body><div class="crono" style="--cab:{cab}px">
<div class="cabeza"><p class="ante">{ante}</p><h1>{titulo}</h1>
<div class="kpis">{k}</div>{vistazo}
<div class="ley"><span><i class="m mb"></i>{l_tarea}</span><span><i class="m mc"></i>{l_cri}</span><span><i class="m mh"></i>{l_av}</span><span><i class="m mr"></i>{l_fase}</span><span><i class="m md"></i>{l_hito}</span><span><i class="m ml"></i>{l_lib}</span><span><i class="m my"></i>{l_hoy}</span></div></div>
<figure class="plan" data-ancho="{ancho_del_plan}"{estilo_num}><div class="nom">{nombres}</div><div class="dat">{datos}</div><div class="gan">{regla}{svg}</div></figure>
<p class="pie">{pie}</p>
</div><script>{ALEJAR}</script></body></html>"#,
        lang = esc(&t.etiqueta()),
        titulo = esc(&p.nombre),
        temas = hoja_de_temas(
            &juntos(BASE_DIA, CRONO_DIA),
            &juntos(BASE_NOCHE, CRONO_NOCHE)
        ),
        ante = esc(&t.con("obra-ante-cronograma", "origen", p.origen.rotulo())),
        l_tarea = esc(&t.t("obra-ley-tarea")),
        l_cri = esc(&t.t("obra-ley-critica")),
        l_av = esc(&t.t("obra-ley-avance")),
        l_fase = esc(&t.t("obra-ley-fase")),
        l_hito = esc(&t.t("obra-ley-hito")),
        l_lib = esc(&t.t("obra-ley-no-laborable")),
        l_hoy = esc(&t.t("obra-ley-hoy")),
        pie = esc(&pie.join(" · ")),
        cab = ancho_del_plan.min(ANCHO_CABEZA),
    )
}

/// **Alejar y acercar el cronograma** (Android v0.200, «no puedo alejar, no
/// puedo ver todo el cronograma»), con lo de Windows: el pellizco del panel
/// tactil y Ctrl+rueda llegan a la pagina como una rueda con Ctrl, y los dos
/// dedos de una pantalla tactil como toques. Fuera del visor de PinDesk (un
/// navegador, sin `chrome.webview`) no se toca nada: el zoom de siempre.
///
/// **En el visor** (22-nov-2026), con las cuentas de [`crate::vista`] (las
/// mismas constantes; una prueba lo vigila): la pagina pasa a `fija` (todo
/// con medidas fijas en pixeles CSS, la cabeza tambien: ni se recoloca ni
/// cambia de alto al acercar) y el zoom es una **transformacion** de lo ya
/// maquetado: mientras dura el gesto solo cambian la escala y el
/// desplazamiento de `.crono` y de la capa de la tinta, alrededor del raton
/// o de los dedos (la rueda suave, el pellizco en el acto). Quieto
/// [`crate::vista::QUIETO_MS`], se confirma una vez: el zoom del navegador
/// (`{"pixpin_crono":"zoom","z":…}`, el que el riel ya sigue; las letras
/// vuelven nitidas) y, por debajo del 25 %, el resto como escala de la capa
/// (`lejos`: entonces nada pegado). Lo mas lejos, la obra entera centrada;
/// lo desplazado no deja hueco. La pagina pregunta el zoom de ahora con
/// `{"pixpin_crono":"hola"}` y el visor contesta con `cronoVisor(z)`. Lo que
/// la capa transforma lo cuenta en `window.__pixpinZoomPropio` (`k`, `x`,
/// `y`: documento a lo pintado), que el riel lee para la tinta.
///
/// Y **lo anotado**: en cuanto la pagina tiene tinta o marcos del riel
/// (`#pixpin-riel-capa`), pasa a [`CLASE_ANOTADA`] (nada pegado: lo anotado
/// va en coordenadas del documento). El visor la pasa antes, al pulsar el
/// lapiz o los marcos, con `cronoAnotar()`: la primera vez, sin recargar.
pub const ALEJAR: &str = r#"(function(){var d=document.documentElement,W=window.chrome&&window.chrome.webview,dedos=null,cen=null,V=null;
function anotar(){if(!d.classList.contains('anotada'))d.classList.add('anotada')}
window.cronoAnotar=anotar;
function mirar(){var c=document.getElementById('pixpin-riel-capa');if(c&&c.querySelector('svg *'))anotar();if(V)V(c)}
new MutationObserver(mirar).observe(d,{childList:true,subtree:true});mirar();
var C=document.querySelector('.crono');if(!W||!C)return;
d.classList.add('fija');
var PM=1.25,GP=0.5,MP=1.15,PXM=100,ZMAX=5,ZNAV=0.25,SUAVE=70,QUIETO=180;
function factor(dy,mu){if(!isFinite(dy)||dy===0)return[1,false];if(mu)return[Math.pow(PM,-dy/PXM),false];return[pellizco(Math.exp(-dy/PXM)),true]}
function pellizco(f){if(!(f>0)||!isFinite(f))return 1;return Math.min(MP,Math.max(1/MP,Math.pow(f,GP)))}
function minimo(vw,vh,cw,ch){function e(v,c){return v>0&&c>0?v/c:1}return Math.max(1e-3,Math.min(1,e(vw,cw),e(vh,ch)))}
function acotar(s,m){m=m>0?Math.min(m,ZMAX):ZNAV;return isFinite(s)?Math.min(ZMAX,Math.max(m,s)):m}
function repartir(s){var z=Math.min(ZMAX,Math.max(ZNAV,s));return[z,s/z]}
function encajar(x,t,v){if(!isFinite(x+t+v))return 0;return t<=v?(v-t)/2:Math.min(0,Math.max(v-t,x))}
function paso(a,b,dt){if(!(a>0)||!(b>0))return b;var f=Math.log(b/a);if(Math.abs(f)<2e-3)return b;return a*Math.exp(f*(1-Math.exp(-Math.max(0,dt)/SUAVE)))}
var zw=1,dpi=devicePixelRatio||1,dprV=dpi,Z={k:1,x:0,y:0},cw=0,ch=0,lx=0,ly=0,capa=null,P=null,pend=null,quieto=0,espera=0;
function medir(){var b=getComputedStyle(document.body);lx=C.offsetLeft;ly=C.offsetTop;cw=lx+C.offsetWidth+(parseFloat(b.paddingRight)||0);ch=ly+C.offsetHeight+(parseFloat(b.paddingBottom)||0)}
function poner(e,M,ox,oy){e.style.transformOrigin='0 0';e.style.transform=Math.abs(M.k-1)<1e-6&&Math.abs(M.x)<0.01&&Math.abs(M.y)<0.01?'':'translate('+(M.x+(M.k-1)*ox)+'px,'+(M.y+(M.k-1)*oy)+'px) scale('+M.k+')'}
function aplicar(M){poner(C,M,lx,ly);if(capa)poner(capa,M,parseFloat(capa.style.left)||0,parseFloat(capa.style.top)||0);window.__pixpinZoomPropio=M}
function previa(){if(!P)return Z;var sx=scrollX,sy=scrollY;return{k:P.k*Z.k,x:P.k*(Z.x-sx)+P.tx+sx,y:P.k*(Z.y-sy)+P.ty+sy}}
V=function(c){if(c&&c!==capa){capa=c;aplicar(previa())}};
function minimoAhora(){return minimo(innerWidth*zw,innerHeight*zw,cw,ch)}
function empezar(){if(!P){P={k:1,tx:0,ty:0,dest:null,ax:0,ay:0,t:0,raf:0};d.classList.add('mueve')}}
function mover(nk,cx,cy,dx,dy){var s=zw*Z.k;nk=acotar(s*nk,minimoAhora())/s;var f=nk/P.k;P.tx=cx+(P.tx-cx)*f+(dx||0);P.ty=cy+(P.ty-cy)*f+(dy||0);P.k=nk;
var sx=scrollX,sy=scrollY,t=P.k*Z.k,x0=P.k*(Z.x-sx)+P.tx,y0=P.k*(Z.y-sy)+P.ty;P.tx+=encajar(x0,t*cw,d.clientWidth)-x0;P.ty+=encajar(y0,t*ch,d.clientHeight)-y0;aplicar(previa())}
function cuadro(t){if(!P)return;P.raf=0;if(P.dest==null)return;var dt=Math.min(64,t-P.t);P.t=t;mover(paso(P.k,P.dest,dt),P.ax,P.ay);if(Math.abs(P.k/P.dest-1)>1e-6)P.raf=requestAnimationFrame(cuadro);else P.dest=null}
function esperar(){quieto=performance.now();clearTimeout(espera);espera=setTimeout(asentarse,QUIETO)}
function asentarse(){if(!P||pend)return;if(P.raf||performance.now()-quieto<QUIETO-5){clearTimeout(espera);espera=setTimeout(asentarse,QUIETO);return}var M=previa();fijar(zw*M.k,M.x-scrollX,M.y-scrollY)}
function fijar(sN,x0,y0){var r=repartir(sN),f=devicePixelRatio||1;pend={s:sN,z:r[0],x:x0*f,y:y0*f};clearTimeout(espera);
if(Math.abs(r[0]-zw)>1e-4){try{W.postMessage(JSON.stringify({pixpin_crono:'zoom',z:r[0]}))}catch(_){}espera=setTimeout(asentar,600)}else asentar()}
function asentar(){clearTimeout(espera);var q=pend;if(!q)return;pend=null;var f=devicePixelRatio||1,za=f/dpi;
if(Math.abs(za-q.z)<0.02*q.z){zw=q.z;dpi=f/q.z}else zw=za;
var res=Math.min(1,q.s/zw),lejos=res<0.999;d.classList.toggle('lejos',lejos);
C.style.marginRight=lejos?(-(1-res)*C.offsetWidth)+'px':'';C.style.marginBottom=lejos?(-(1-res)*C.offsetHeight)+'px':'';
P=null;d.classList.remove('mueve');
var vw=d.clientWidth,vh=d.clientHeight,ww=res*cw,hh=res*ch,x=encajar(q.x/f,ww,vw),y=encajar(q.y/f,hh,vh);
Z={k:res,x:ww<=vw?x:0,y:hh<=vh?y:0};aplicar(Z);
scrollTo({left:ww<=vw?0:-x,top:hh<=vh?0:-y,behavior:'instant'});document.dispatchEvent(new Event('scroll'))}
function reencajar(){if(P||pend)return;var s=zw*Z.k,sN=acotar(s,minimoAhora()),k=sN/s,cx=d.clientWidth/2,cy=d.clientHeight/2,x0=Z.x-scrollX,y0=Z.y-scrollY;fijar(sN,cx+(x0-cx)*k,cy+(y0-cy)*k)}
function hola(){try{W.postMessage(JSON.stringify({pixpin_crono:'hola'}))}catch(_){}}
window.cronoVisor=function(z){if(!(z>0))return;zw=z;dpi=(devicePixelRatio||1)/z;reencajar()};
addEventListener('resize',function(){var f=devicePixelRatio||1,otro=Math.abs(f-dprV)>1e-6;dprV=f;if(pend){if(otro)asentar();return}if(otro){zw=f/dpi;hola()}reencajar()});
addEventListener('wheel',function(e){if(!e.ctrlKey)return;e.preventDefault();if(pend)return;var w=e.wheelDeltaY||0,mu=e.deltaMode===1||(w!==0&&w%120===0&&Math.abs(e.deltaY)>=20);
var dy=e.deltaMode===1?e.deltaY*PXM/3:mu?-w*PXM/120:e.deltaY,r=factor(dy,mu);if(r[0]===1)return;empezar();
if(r[1]){P.dest=null;mover(P.k*r[0],e.clientX,e.clientY)}else{var s=zw*Z.k;P.dest=acotar((P.dest||P.k)*s*r[0],minimoAhora())/s;P.ax=e.clientX;P.ay=e.clientY;if(!P.raf){P.t=performance.now();P.raf=requestAnimationFrame(cuadro)}}esperar()},{passive:false});
function separados(t){return Math.hypot(t[0].clientX-t[1].clientX,t[0].clientY-t[1].clientY)}
function centro(t){return[(t[0].clientX+t[1].clientX)/2,(t[0].clientY+t[1].clientY)/2]}
addEventListener('touchstart',function(e){if(e.touches.length===2){dedos=separados(e.touches);cen=centro(e.touches)}},{passive:true});
addEventListener('touchmove',function(e){if(e.touches.length!==2||!dedos)return;e.preventDefault();if(pend)return;var l=separados(e.touches),c=centro(e.touches);if(l>0){empezar();P.dest=null;mover(P.k*l/dedos,c[0],c[1],c[0]-cen[0],c[1]-cen[1]);dedos=l;cen=c;esperar()}},{passive:false});
addEventListener('touchend',function(e){if(e.touches.length<2){dedos=null;cen=null}},{passive:true});
medir();if(window.ResizeObserver)new ResizeObserver(function(){medir();reencajar()}).observe(C);
if(document.fonts&&document.fonts.ready)document.fonts.ready.then(function(){medir();reencajar()});
hola();reencajar()})()"#;

/// **La hoja del cronograma** (Android `CronogramaDeObra.HOJA`): ni un
/// color fijo, todos por variables.
const HOJA_CRONOGRAMA: &str = r#".crono{width:max-content;min-width:100%}
.cabeza{position:sticky;left:16px;width:calc(100vw - 32px);max-width:980px}
.fases{max-width:980px;margin:0 0 14px;padding:10px 12px 8px;border:1px solid var(--linea);border-radius:12px;background:var(--panel)}
.fz,.fz-t{display:grid;grid-template-columns:minmax(0,34%) 1fr;gap:10px;align-items:center}
.fz-t{font-size:10.5px;color:var(--suave);margin-bottom:4px}.fz-t .e{letter-spacing:.06em;text-transform:uppercase}.fz-t>span:last-child{display:flex;justify-content:space-between}
.fz{height:20px;font-size:11.5px}.fz>span{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}
.fz em{display:flex;align-items:center;height:100%;box-shadow:inset 1px 0 var(--borde),inset -1px 0 var(--borde)}
.fases[data-h] .fz em{background:linear-gradient(var(--hoy),var(--hoy)) calc(100%*var(--h)) 0/1.5px 100% no-repeat}
.fz i{display:block;height:8px;border-radius:4px;min-width:3px;margin-left:calc(100%*var(--a));width:calc(100%*(var(--b) - var(--a)));background:linear-gradient(var(--hecho),var(--hecho)) 0 0/calc(100%*var(--p)) 100% no-repeat var(--barra)}
.fz.c i{background:linear-gradient(var(--cri-hecho),var(--cri-hecho)) 0 0/calc(100%*var(--p)) 100% no-repeat var(--cri)}
.ley{display:flex;flex-wrap:wrap;gap:4px 14px;margin:0 0 10px;font-size:11.5px;color:var(--suave)}
.ley span{display:inline-flex;align-items:center;gap:6px;white-space:nowrap}
.m{display:inline-block;width:18px;height:10px;border-radius:3px;flex:none}
.mb{background:var(--barra)}.mc{background:var(--cri)}.mh{background:linear-gradient(90deg,var(--hecho) 55%,var(--barra) 0)}
.mr{height:5px;border-radius:1px;background:var(--resumen)}.md{width:9px;height:9px;border-radius:1px;transform:rotate(45deg);background:var(--hito);margin:0 3px}
.ml{background:var(--libre);border:1px solid var(--linea)}.my{width:2px;height:13px;border-radius:1px;background:var(--hoy);margin:0 4px}
.pb{display:block;position:relative;height:5px;border-radius:3px;margin:6px 0 5px;background:linear-gradient(var(--acento),var(--acento)) 0 0/calc(100%*var(--p)) 100% no-repeat var(--linea)}
.pb[data-q]::after{content:"";position:absolute;top:-3px;bottom:-3px;width:2px;border-radius:1px;background:var(--tinta);left:calc(100%*var(--q) - 1px)}
.plan{display:flex;align-items:flex-start;width:max-content;margin:0;border:1px solid var(--borde);border-radius:10px;background:var(--papel)}
.nom{position:sticky;left:0;z-index:3;flex:none;width:calc(194px + var(--num,30px));background:var(--papel);border-right:1px solid var(--borde);border-radius:9px 0 0 9px;box-shadow:6px 0 12px -8px var(--sombra)}
.dat{flex:none;width:460px;border-right:1px solid var(--borde)}.gan{flex:none;line-height:0}
.th{position:sticky;top:0;z-index:2;display:flex;align-items:flex-end;height:48px;padding-bottom:7px;background:var(--cab);color:var(--suave);font-size:11px;font-weight:500;border-bottom:1px solid var(--borde)}
.nom .th{border-radius:9px 0 0 0}
.f{display:flex;align-items:center;border-bottom:1px solid var(--linea);overflow:hidden}
.l1{height:28px}.l2{height:44px}.l3{height:60px}.l4{height:76px}.l5{height:92px}.l6{height:108px}
.nom .f{background:var(--papel);outline:0}.s{font-weight:650}.n0,.nom .n0{background:var(--fase0)}.n1,.nom .n1{background:var(--fase1)}
.nom i{flex:none;width:var(--num,30px);padding-right:7px;text-align:right;font-style:normal;font-weight:400;font-size:10.5px;color:var(--tenue)}
.t{display:-webkit-box;-webkit-box-orient:vertical;overflow:hidden;min-width:0;padding-right:8px;font-size:12.5px;line-height:16px;overflow-wrap:anywhere}
.l1 .t{-webkit-line-clamp:1}.l2 .t{-webkit-line-clamp:2}.l3 .t{-webkit-line-clamp:3}.l4 .t{-webkit-line-clamp:4}.l5 .t{-webkit-line-clamp:5}.l6 .t{-webkit-line-clamp:6}
.g1 .t{margin-left:8px}.g2 .t{margin-left:16px}.g3 .t{margin-left:24px}.g4 .t{margin-left:32px}.g5 .t{margin-left:40px}.g6 .t{margin-left:48px}
.nom .c{box-shadow:inset 3px 0 var(--rojo)}
.dat span{flex:none;padding:0 8px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis}.dat .f span{font-size:12px}
.c-e{width:78px;color:var(--suave)}.c-d{width:72px;text-align:right}.c-f{width:72px;text-align:right}
.dat .c-p{width:104px;color:var(--suave)}.dat .f .c-p{font-size:11px;line-height:13px;white-space:normal;overflow-wrap:anywhere;max-height:100%}
.c-a{width:62px;text-align:right}.dat .f .c-a[style]{align-self:stretch;display:flex;align-items:center;justify-content:flex-end;background:linear-gradient(var(--acento),var(--acento)) 8px calc(100% - 4px)/calc((100% - 16px)*var(--p)) 2px no-repeat,linear-gradient(var(--linea),var(--linea)) 8px calc(100% - 4px)/calc(100% - 16px) 2px no-repeat}
.regla{position:sticky;top:0;z-index:2;display:block;border-radius:0 9px 0 0}.gantt{display:block;border-radius:0 0 9px 0}
svg text{font-size:10.5px;fill:var(--suave)}
.ce{fill:var(--cab)}.nl{fill:var(--libre)}.f0{fill:var(--fase0)}.f1{fill:var(--fase1)}
.g1,.g2,.rf,.hoy,.fl{fill:none;shape-rendering:crispEdges}.g1{stroke:var(--raya)}.g2{stroke:var(--raya2)}.rf{stroke:var(--linea)}
.regla .g1{stroke:var(--linea)}.regla .g2{stroke:var(--borde)}
.e1{font-size:11px;font-weight:600;fill:var(--tinta)}.e2{font-size:11px;fill:var(--tinta)}.e2.l{fill:var(--tenue)}.e3{font-size:9px;fill:var(--tenue)}.e4{font-size:10px;font-weight:700}
.hoy{stroke:var(--hoy);stroke-width:1.5}.hoy-f{fill:var(--hoy)}svg text.hoy-t{fill:var(--sobre-hoy);font-weight:700}
.fl{stroke:var(--flecha);stroke-width:1.2;shape-rendering:auto;stroke-linejoin:round}.fl.c{stroke:var(--rojo)}.pf{fill:var(--flecha)}.pf.c{fill:var(--rojo)}
.b{fill:var(--barra)}.b.c{fill:var(--cri)}.h{fill:var(--hecho)}.h.c{fill:var(--cri-hecho)}.rs{fill:var(--resumen)}.hi{fill:var(--hito)}.hi.c{fill:var(--rojo)}
.fe{fill:var(--tinta)}.fe.hf{font-weight:700}
.pie{margin:10px 0 0;font-size:11.5px;color:var(--tenue)}
@media (max-width:520px){html:not(.anotada):not(.fija) .nom{width:calc(130px + var(--num,30px))}html:not(.anotada):not(.fija) .nom i{width:calc(var(--num,30px) - 4px);padding-right:6px}html:not(.anotada):not(.fija) .dat{order:3;border-right:0;border-left:1px solid var(--borde)}
html:not(.anotada):not(.fija) .g1 .t{margin-left:4px}html:not(.anotada):not(.fija) .g2 .t{margin-left:8px}html:not(.anotada):not(.fija) .g3 .t{margin-left:12px}html:not(.anotada):not(.fija) .g4 .t{margin-left:16px}html:not(.anotada):not(.fija) .g5 .t{margin-left:20px}html:not(.anotada):not(.fija) .g6 .t{margin-left:24px}
html:not(.anotada):not(.fija) .nom .f:focus{position:relative;z-index:1;width:calc(194px + var(--num,30px));box-shadow:0 0 0 1px var(--borde),8px 0 14px -6px var(--sombra)}}
html.anotada .cabeza,html.anotada .nom,html.anotada .th,html.anotada .regla{position:static}html.anotada .nom{box-shadow:none}
html.anotada .crono,html.anotada .cabeza{width:auto}
html.fija .crono{width:max-content;min-width:0}html.fija .cabeza{width:var(--cab,980px);max-width:none}
html.fija.lejos .cabeza,html.fija.lejos .nom,html.fija.lejos .th,html.fija.lejos .regla{position:static}html.fija.lejos .nom{box-shadow:none}
html.fija.mueve .crono{will-change:transform}
@media print{html.fija .crono{transform:none!important;margin:0!important}}"#;

/// **La pagina de un original de Project que no se deja leer** (con
/// contrasena, de una version que la libreria no conoce, danado...): el
/// porque en palabras del usuario (la clave de [`crate::lector_project::Fallo::clave`]),
/// como abrirlo con su programa («Abrir con…», el nombre en la barra del
/// visor) y, plegado, lo que dijo la libreria tal cual.
pub fn no_se_lee(nombre: &str, codigo: i32, mensaje: &str, t: &dyn Textos) -> String {
    let clave = crate::lector_project::Fallo::clave(codigo);
    let detalle = if mensaje.trim().is_empty() {
        String::new()
    } else {
        format!(
            r#"<details><summary>{}</summary><p class="det">{}</p></details>"#,
            esc(&t.t("obra-mpp-detalle")),
            esc(mensaje.trim())
        )
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light dark"><title>{nombre}</title><style>
body{{font:15px/1.5 "Segoe UI",system-ui,sans-serif;margin:0;padding:40px 24px;color:#1d1d22;background:#fff}}
.caja{{max-width:560px;margin:0 auto;background:#f6f7fa;border-radius:16px;padding:24px 28px}}
h1{{font-size:20px;margin:0 0 4px}} .arch{{color:#6b6b76;font-size:13px;margin-bottom:16px;word-break:break-all}}
.por{{font-size:16px;margin:0 0 14px}} .como{{background:#eef3ff;border-radius:10px;padding:10px 14px;margin:0 0 14px}}
summary{{cursor:pointer;color:#6b6b76;font-size:13px}} .det{{font-family:Consolas,monospace;font-size:12px;color:#4a4a55;white-space:pre-wrap}}
@media (prefers-color-scheme:dark){{body{{color:#e4e2e6;background:#1e1e20}} .caja{{background:#2a2b30}} .arch,summary{{color:#9a9aa2}}
.como{{background:#232a40}} .det{{color:#b8b8c0}}}}
</style></head><body><div class="caja">
<h1>{titulo}</h1><div class="arch">{nombre}</div>
<p class="por">{por}</p>
<p class="como">{como}</p>
{detalle}
</div></body></html>"#,
        lang = esc(&t.etiqueta()),
        nombre = esc(nombre),
        titulo = esc(&t.t("obra-mpp-no-se-lee")),
        por = esc(&t.t(clave)),
        como = esc(&t.t("obra-mpp-abrir-con")),
    )
}

/// **La hoja del presupuesto** (Android v0.199, `Presupuesto.HOJA`): de la
/// misma casa que la del cronograma y ni un color fijo. En una ventana
/// estrecha (sin anotar), cada partida en una ficha.
const HOJA_PRESUPUESTO: &str = r#"h2{font-size:10.5px;letter-spacing:.06em;text-transform:uppercase;font-weight:600;color:var(--suave);margin:18px 0 8px}
.tot b{font-size:24px}
.crs{max-width:980px;border:1px solid var(--linea);border-radius:12px;overflow:hidden}
.cr{display:grid;grid-template-columns:1fr auto auto;gap:2px 12px;align-items:baseline;padding:8px 12px 9px;border-bottom:1px solid var(--linea)}.cr:last-child{border-bottom:0}
.cr span{min-width:0}.cr em{font-style:normal;font-size:11.5px;color:var(--suave)}.cr b{min-width:84px;text-align:right}
.cr i{grid-column:1/-1;height:4px;border-radius:2px;margin-top:4px;background:linear-gradient(var(--acento),var(--acento)) 0 0/calc(100%*var(--p)) 100% no-repeat var(--linea)}
table{border-collapse:collapse;width:100%}
.par{border:1px solid var(--borde)}
.par>thead th{position:sticky;top:0;z-index:1;background:var(--cab);color:var(--suave);text-align:left;font-size:11px;font-weight:500;padding:9px 8px 8px;box-shadow:inset 0 -1px var(--borde)}
th.r,td.r{text-align:right;white-space:nowrap}
td{padding:7px 8px;border-bottom:1px solid var(--linea);vertical-align:top}
td.cod{color:var(--suave);font-size:11.5px;white-space:nowrap}
tr.cap td{font-weight:650;background:var(--fase1)}tr.cap.n0 td{background:var(--fase0)}
.des{overflow-wrap:anywhere}
.g1 .des{padding-left:18px}.g2 .des{padding-left:28px}.g3 .des{padding-left:38px}.g4 .des{padding-left:48px}.g5 .des{padding-left:58px}.g6 .des{padding-left:68px}
summary{cursor:pointer}summary::marker{color:var(--tenue)}details[open]>summary{font-weight:600}
.txt{color:var(--suave);font-size:12px;margin:6px 0}
table.med{margin:8px 0 4px;font-size:11.5px;background:var(--panel);border-radius:8px}
table.med th{text-align:left;font-weight:500;color:var(--suave);padding:5px 8px;border-bottom:1px solid var(--linea)}
table.med td{padding:4px 8px}table.med tr:last-child td{border-bottom:0}
table.med th:not(:first-child),table.med td:not(:first-child){text-align:right;white-space:nowrap}
.pie{margin:10px 0 0;font-size:11.5px;color:var(--tenue)}
@media (max-width:560px){html:not(.anotada) .par>thead{display:none}html:not(.anotada) .par,html:not(.anotada) .par>tbody{display:block}html:not(.anotada) .par>tbody>tr{display:flex;flex-wrap:wrap;align-items:baseline;gap:3px 6px;padding:9px 10px;border-bottom:1px solid var(--linea)}html:not(.anotada) .par>tbody>tr:last-child{border-bottom:0}html:not(.anotada) .par>tbody>tr>td{display:block;padding:0;border:0}html:not(.anotada) .par>tbody>tr.cap{background:var(--fase1)}html:not(.anotada) .par>tbody>tr.cap.n0{background:var(--fase0)}html:not(.anotada) tr.cap td,html:not(.anotada) tr.cap.n0 td{background:none}html:not(.anotada) .par td.cod{order:1}html:not(.anotada) .par td.des{order:2;flex:1 1 60%;padding-left:0}html:not(.anotada) .par tr.cap td.des{flex-basis:50%}html:not(.anotada) .par>tbody>tr::after{content:"";order:3;flex:0 0 100%}html:not(.anotada) .par>tbody>tr.cap::after{display:none}html:not(.anotada) .par td.q{order:4}html:not(.anotada) .par td.u{order:5}html:not(.anotada) .par td.p{order:6}html:not(.anotada) .par td.p::before{content:"× "}html:not(.anotada) .par td.q,html:not(.anotada) .par td.u,html:not(.anotada) .par td.p{font-size:12px;color:var(--suave)}html:not(.anotada) .par td.t{order:7;margin-left:auto;font-weight:650}}
@media print{.par>thead th{position:static}details>summary{list-style:none}}
html.anotada .par>thead th{position:static}"#;

/// La pagina se pasa a anotada en cuanto lleva tinta o marcos del riel (ver
/// [`ALEJAR`]); el presupuesto no se aleja: es una tabla que se lee bajando.
const ANOTAR: &str = r#"(function(){var d=document.documentElement;function anotar(){d.classList.add('anotada')}window.cronoAnotar=anotar;
function mirar(){var c=document.getElementById('pixpin-riel-capa');if(c&&c.querySelector('svg *'))anotar()}
new MutationObserver(mirar).observe(d,{childList:true,subtree:true});mirar()})()"#;

/// Un importe del presupuesto: miles con coma y dos decimales.
fn m(v: Option<f64>, dec: usize) -> String {
    v.map(|v| agrupado(v, dec, ",")).unwrap_or_default()
}

fn fila_presupuesto(s: &mut String, nd: &Nodo, nivel: usize, calculado: &str, t: &dyn Textos) {
    // El numero que imprimio el programa (la etiqueta de ~M), si lo trae; si
    // no, uno por orden.
    let numero = nd
        .medicion
        .as_ref()
        .map(|m| m.etiqueta.trim())
        .filter(|e| !e.is_empty())
        .unwrap_or(calculado);
    let numero_html = esc(numero);
    let g = nivel.min(6);
    if nd.es_capitulo {
        s.push_str(&format!(
            r#"<tr class="cap n{nivel} g{g}"><td class="cod">{numero_html}</td><td class="des" colspan="4">{}</td><td class="r t">{}</td></tr>"#,
            esc(&nd.resumen),
            m(Some(nd.importe()), 2)
        ));
        for (i, h) in nd.hijos.iter().enumerate() {
            let sub = if numero.is_empty() {
                format!("{}", i + 1)
            } else {
                format!("{numero}.{:02}", i + 1)
            };
            fila_presupuesto(s, h, nivel + 1, &sub, t);
        }
        return;
    }
    let mut detalle = String::new();
    if !nd.texto.trim().is_empty() {
        detalle.push_str(&format!(r#"<p class="txt">{}</p>"#, esc(&nd.texto)));
    }
    if let Some(ls) = nd
        .medicion
        .as_ref()
        .map(|x| &x.lineas)
        .filter(|l| !l.is_empty())
    {
        detalle.push_str(&format!(
            r#"<table class="med"><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>"#,
            esc(&t.t("obra-medicion")),
            esc(&t.t("obra-med-unidades")),
            esc(&t.t("obra-med-largo")),
            esc(&t.t("obra-med-ancho")),
            esc(&t.t("obra-med-alto")),
            esc(&t.t("obra-col-parcial")),
        ));
        for l in ls {
            let comentario = match l.tipo {
                TipoLinea::Subtotal => format!("<i>{}</i>", esc(&t.t("obra-subtotal"))),
                TipoLinea::SubtotalAcumulado => {
                    format!("<i>{}</i>", esc(&t.t("obra-subtotal-acumulado")))
                }
                TipoLinea::Normal | TipoLinea::Formula => esc(&l.comentario),
            };
            detalle.push_str(&format!(
                "<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                comentario,
                m(l.unidades, 2),
                m(l.largo, 2),
                m(l.ancho, 2),
                m(l.alto, 2),
                m(l.parcial, 2)
            ));
        }
        detalle.push_str("</table>");
    }
    if !nd.hijos.is_empty() {
        detalle.push_str(&format!(
            r#"<table class="med"><tr><th>{}</th><th>{}</th><th>{}</th><th>{}</th><th>{}</th></tr>"#,
            esc(&t.t("obra-recurso")),
            esc(&t.t("obra-med-unidades")),
            esc(&t.t("obra-cantidad")),
            esc(&t.t("obra-precio")),
            esc(&t.t("obra-col-parcial")),
        ));
        for h in &nd.hijos {
            detalle.push_str(&format!(
                "<tr><td>{} · {}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
                esc(&h.codigo),
                esc(&h.resumen),
                esc(&h.unidad),
                m(Some(h.cantidad), 4),
                m(Some(h.precio), 2),
                m(Some(h.importe()), 2)
            ));
        }
        detalle.push_str("</table>");
    }
    let desc = if detalle.is_empty() {
        esc(&nd.resumen)
    } else {
        format!(
            "<details><summary>{}</summary>{detalle}</details>",
            esc(&nd.resumen)
        )
    };
    s.push_str(&format!(
        r#"<tr class="g{g}"><td class="cod">{numero_html}</td><td class="des">{desc}</td><td class="u">{}</td><td class="r q">{}</td><td class="r p">{}</td><td class="r t">{}</td></tr>"#,
        esc(&nd.unidad),
        m(Some(nd.cantidad), 2),
        m(Some(nd.precio), 2),
        m(Some(nd.importe()), 2)
    ));
}

/// **La pagina del presupuesto** (Android v0.199, `Presupuesto.html`): la
/// misma casa que el cronograma, con sus dos juegos de colores. Arriba las
/// cifras (el total, los capitulos con el mayor, las partidas); despues cada
/// capitulo con su parte del total; y la tabla de partidas, que se
/// despliegan con `<details>` (la medicion y los recursos).
pub fn presupuesto(o: &Presupuesto, t: &dyn Textos) -> String {
    let mut s = String::new();
    for (i, h) in o.raiz.hijos.iter().enumerate() {
        fila_presupuesto(&mut s, h, 0, &format!("{:02}", i + 1), t);
    }
    let total = o.raiz.importe();
    let capitulos: Vec<&Nodo> = o.raiz.hijos.iter().filter(|c| c.es_capitulo).collect();
    let pct = |c: &Nodo| {
        if total > 0.0 {
            c.importe() / total * 100.0
        } else {
            0.0
        }
    };
    let resumen: String = capitulos
        .iter()
        .map(|c| {
            format!(
                r#"<div class="cr"><span>{}</span><em>{:.1}%</em><b>{}</b><i style="--p:{}"></i></div>"#,
                esc(&c.resumen),
                pct(c),
                m(Some(c.importe()), 2),
                n3(pct(c) / 100.0)
            )
        })
        .collect();
    let mut k = String::new();
    let (rotulo_total, detalle_total) = if o.certificacion {
        (t.t("obra-k-valorizado"), t.t("obra-k-certificado"))
    } else {
        (t.t("obra-k-total"), t.t("obra-k-costo-directo"))
    };
    k.push_str(&format!(
        r#"<div class="k tot"><span class="e">{}</span><b>{}</b><span class="d">{}</span>"#,
        esc(&rotulo_total),
        m(Some(total), 2),
        esc(&detalle_total)
    ));
    // Si el total no cuadra con el que trae el archivo, se dice.
    if o.descuadre() {
        k.push_str(&format!(
            r#"<span class="d av">{}</span>"#,
            esc(&t.con("obra-descuadre", "total", &m(o.total_del_archivo, 2)))
        ));
    }
    k.push_str("</div>");
    if let Some(mayor) = capitulos
        .iter()
        .max_by(|a, b| a.importe().total_cmp(&b.importe()))
    {
        k.push_str(&format!(
            r#"<div class="k"><span class="e">{}</span><b>{}</b><span class="d">{}</span></div>"#,
            esc(&t.t("obra-k-capitulos")),
            capitulos.len(),
            esc(&t.con_varios(
                "obra-k-mayor",
                &[
                    ("nombre", mayor.resumen.trim()),
                    ("pct", &format!("{:.0}%", pct(mayor))),
                ]
            ))
        ));
    }
    k.push_str(&format!(
        r#"<div class="k"><span class="e">{}</span><b>{}</b><span class="d">{}</span></div>"#,
        esc(&t.t("obra-k-partidas")),
        o.partidas,
        esc(&t.t("obra-k-con-medicion"))
    ));
    let clase = if o.certificacion && !o.numero_certificacion.trim().is_empty() {
        t.con(
            "obra-certificacion-numero",
            "n",
            o.numero_certificacion.trim(),
        )
    } else if o.certificacion {
        t.t("obra-certificacion")
    } else {
        t.t("obra-presupuesto")
    };
    let hecho_con = if o.programa.trim().is_empty() {
        String::new()
    } else {
        format!(" · {}", t.con("obra-hecho-con", "programa", &o.programa))
    };
    let por_capitulos = if resumen.is_empty() {
        String::new()
    } else {
        format!(
            r#"<h2>{}</h2><div class="crs">{resumen}</div>"#,
            esc(&t.t("obra-por-capitulos"))
        )
    };
    format!(
        r#"<!doctype html><html lang="{lang}"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">{MARCA}
<title>{titulo}</title><style>{temas}
{COMUN}{HOJA_PRESUPUESTO}
</style></head><body>
<div class="cabeza"><p class="ante">{ante}</p><h1>{titulo}</h1>
<div class="kpis">{k}</div></div>
{por_capitulos}
<h2>{r_partidas}</h2>
<table class="par"><thead><tr><th>{c_item}</th><th>{c_desc}</th><th>{c_und}</th><th class="r">{c_met}</th><th class="r">{c_pu}</th><th class="r">{c_par}</th></tr></thead><tbody>{s}</tbody></table>
<p class="pie">{pie}</p>
<script>{ANOTAR}</script></body></html>"#,
        lang = esc(&t.etiqueta()),
        titulo = esc(&o.titulo),
        temas = hoja_de_temas(BASE_DIA, BASE_NOCHE),
        ante = esc(&format!("{clase} · BC3{hecho_con}")),
        r_partidas = esc(&t.t("obra-k-partidas")),
        c_item = esc(&t.t("obra-col-item")),
        c_desc = esc(&t.t("obra-col-descripcion")),
        c_und = esc(&t.t("obra-col-unidad")),
        c_met = esc(&t.t("obra-col-metrado")),
        c_pu = esc(&t.t("obra-col-precio-unitario")),
        c_par = esc(&t.t("obra-col-parcial")),
        pie = esc(&t.con("obra-pie-presupuesto", "n", &o.partidas.to_string())),
    )
}
