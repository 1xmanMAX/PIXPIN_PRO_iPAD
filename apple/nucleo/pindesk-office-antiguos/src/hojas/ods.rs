//! **OpenDocument hoja de calculo** (`.ods`, `.ots`, `.fods`; Android
//! `LectorOds.kt`) a [`LibroPlano`]. Lector propio a partir de la norma OASIS
//! ODF 1.2/1.3, de tiron (el lector de XML de `pindesk-hojas`, sin
//! entidades externas ni DOCTYPE):
//!
//! - las hojas (`table:table`) con sus celdas: numeros, textos, fechas y
//!   horas (como numero de serie con su formato), porcentajes, monedas,
//!   valores logicos y errores; las formulas **con su ultimo valor** y su
//!   texto pasado a Excel;
//! - las celdas unidas, las repetidas, los anchos de columna, los altos de
//!   fila y lo oculto;
//! - los estilos de celda con herencia (letra, negrita, cursiva, subrayado,
//!   tachado, color, tamano, relleno, bordes, alineacion, ajuste) y los de
//!   numero (`number:date-style`, `number-style`, `percentage-style`…) como
//!   codigos de formato de Excel.
//!
//! El `.ods` y el `.ots` son un ZIP (`content.xml` y `styles.xml`); el
//! `.fods`, un solo XML con todo. Los espacios de nombres se reconocen por su
//! prefijo de siempre (`table:`, `office:`, `style:`…), el que escriben
//! LibreOffice, OpenOffice y Excel.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use pindesk_hojas::xml::{Evento, Paso, desescapar, siguiente};

use super::serie_de_fecha;
use super::{CeldaDeHoja, ColorDeHoja, EstiloDeHoja, HojaPlana, Letra, LibroPlano, Rango, Valor};
use crate::Motivo;

/// Mas celdas que esto no caben en memoria con holgura: se dice que es
/// demasiado grande.
pub const MAX_CELDAS: usize = 1_000_000;

/// `estilos`: `styles.xml` (`None` en un `.fods`, que lo trae todo en
/// `contenido`).
pub(crate) fn leer(contenido: &[u8], estilos: Option<&[u8]>) -> Result<LibroPlano, Motivo> {
    let mut l = LectorOds::default();
    // Sin styles.xml (o roto) se lee igual, con los estilos de content.xml.
    if let Some(e) = estilos {
        let _ = l.recorrer(e);
    }
    l.recorrer(contenido)?;
    if l.hojas.is_empty() && !l.vio_hoja {
        return Err(Motivo::Danado);
    }
    let letra_por_defecto = l.estilo(None).letra.clone().unwrap_or_default();
    Ok(LibroPlano {
        hojas: std::mem::take(&mut l.hojas),
        de1904: false,
        letra_por_defecto,
    })
}

// ------------------------------------------------------------------ estilos

#[derive(Clone, Default)]
struct EstiloOds {
    padre: Option<String>,
    datos: Option<String>,
    negrita: Option<bool>,
    cursiva: Option<bool>,
    subrayado: Option<bool>,
    tachado: Option<bool>,
    color: Option<u32>,
    tamano: Option<f64>,
    fuente: Option<String>,
    /// `Some(None)`: sin relleno a proposito (tapa el de los padres).
    relleno: Option<Option<u32>>,
    bordes: Option<u8>,
    ajustar: Option<bool>,
    horizontal: Option<&'static str>,
    vertical: Option<&'static str>,
}

struct Columna {
    desde: u32,
    hasta: u32,
    estilo: Option<String>,
    celdas: Option<String>,
    oculta: bool,
}

#[derive(Default)]
struct LectorOds {
    estilos_de_celda: HashMap<String, EstiloOds>,
    por_defecto: EstiloOds,
    fuentes: HashMap<String, String>,
    formatos: HashMap<String, String>,
    anchos_de_columna: HashMap<String, f64>,
    altos_de_fila: HashMap<String, f64>,
    tablas_ocultas: HashSet<String>,
    resueltos: HashMap<Option<String>, Arc<EstiloDeHoja>>,
    hojas: Vec<HojaPlana>,
    vio_hoja: bool,
    total_de_celdas: usize,
}

/// `""` vacio = nada (como el `takeIf { it.isNotEmpty() }` de Android).
fn alineacion(s: Option<&'static str>) -> Option<&'static str> {
    s.filter(|s| !s.is_empty())
}

impl LectorOds {
    fn estilo(&mut self, nombre: Option<&str>) -> Arc<EstiloDeHoja> {
        let clave = nombre.map(str::to_string);
        if let Some(e) = self.resueltos.get(&clave) {
            return e.clone();
        }
        let mut cadena: Vec<&EstiloOds> = Vec::new();
        let mut n = nombre.unwrap_or("Default").to_string();
        let mut vistos = HashSet::new();
        while vistos.insert(n.clone()) && cadena.len() < 20 {
            let Some(e) = self.estilos_de_celda.get(&n) else {
                break;
            };
            cadena.push(e);
            match &e.padre {
                Some(p) => n = p.clone(),
                None => break,
            }
        }
        if nombre.is_some()
            && !vistos.contains("Default")
            && let Some(d) = self.estilos_de_celda.get("Default")
        {
            cadena.push(d);
        }
        cadena.push(&self.por_defecto);
        macro_rules! primero {
            ($campo:ident) => {
                cadena.iter().find_map(|e| e.$campo.clone())
            };
        }
        let letra = Letra {
            nombre: primero!(fuente),
            tamano: primero!(tamano),
            negrita: primero!(negrita).unwrap_or(false),
            cursiva: primero!(cursiva).unwrap_or(false),
            subrayado: primero!(subrayado).unwrap_or(false),
            tachado: primero!(tachado).unwrap_or(false),
            color: primero!(color).map(ColorDeHoja::de_rgb),
        };
        let e = EstiloDeHoja {
            letra: Some(letra),
            relleno: primero!(relleno).flatten().map(ColorDeHoja::de_rgb),
            bordes: primero!(bordes).unwrap_or(0),
            horizontal: alineacion(primero!(horizontal)),
            vertical: alineacion(primero!(vertical)),
            ajustar: primero!(ajustar).unwrap_or(false),
            formato: primero!(datos).and_then(|d| self.formatos.get(&d).cloned()),
        };
        let e = Arc::new(e);
        self.resueltos.insert(clave, e.clone());
        e
    }

    fn recorrer(&mut self, d: &[u8]) -> Result<(), Motivo> {
        let mut m = Manejador::default();
        let mut pos = 0usize;
        let mut pila: Vec<(Vec<u8>, Vec<u8>)> = Vec::new();
        let mut alguno = false;
        loop {
            match siguiente(d, &mut pos, true) {
                Paso::Fin | Paso::Incompleto => break,
                Paso::Evento(Evento::Abre {
                    nombre,
                    attrs,
                    vacia,
                }) => {
                    alguno = true;
                    let prefijo = prefijo_de(d, nombre);
                    let at = Atributos::de(attrs);
                    m.abre(self, prefijo, nombre, &at)?;
                    if vacia {
                        m.cierra(self, prefijo, nombre)?;
                    } else {
                        if pila.len() > 10_000 {
                            return Err(Motivo::Danado);
                        }
                        pila.push((prefijo.to_vec(), nombre.to_vec()));
                    }
                }
                Paso::Evento(Evento::Cierra { nombre }) => {
                    let prefijo = prefijo_de(d, nombre);
                    match pila.pop() {
                        Some((p, n)) if p == prefijo && n == nombre => {}
                        _ => return Err(Motivo::Danado),
                    }
                    m.cierra(self, prefijo, nombre)?;
                }
                Paso::Evento(Evento::Texto(t)) => {
                    if !pila.is_empty() {
                        m.texto(&desescapar(t));
                    }
                }
                Paso::Evento(Evento::Cdata(t)) => m.texto(&String::from_utf8_lossy(t)),
            }
        }
        // Cortado a la mitad o sin nada: no es un XML entero.
        if !pila.is_empty() || !alguno {
            return Err(Motivo::Danado);
        }
        Ok(())
    }
}

/// El prefijo de espacio de nombres de un nombre de etiqueta que el lector
/// de tiron da ya sin el (`table` de `table:table-cell`): esta justo delante
/// en el mismo texto.
fn prefijo_de<'a>(d: &'a [u8], nombre: &[u8]) -> &'a [u8] {
    let off = (nombre.as_ptr() as usize).wrapping_sub(d.as_ptr() as usize);
    if off == 0 || off > d.len() || d[off - 1] != b':' {
        return &[];
    }
    let fin = off - 1;
    let mut i = fin;
    while i > 0 && !matches!(d[i - 1], b'<' | b'/') && !d[i - 1].is_ascii_whitespace() {
        i -= 1;
    }
    &d[i..fin]
}

/// Los atributos de una etiqueta con su nombre entero (`office:value-type`
/// y `calcext:value-type` son distintos).
struct Atributos<'a> {
    todos: Vec<(&'a [u8], &'a [u8])>,
}

impl<'a> Atributos<'a> {
    fn de(d: &'a [u8]) -> Self {
        let mut todos = Vec::new();
        let mut i = 0;
        loop {
            while i < d.len() && d[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= d.len() {
                break;
            }
            let ini = i;
            while i < d.len() && d[i] != b'=' && !d[i].is_ascii_whitespace() {
                i += 1;
            }
            let nombre = &d[ini..i];
            while i < d.len() && d[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= d.len() || d[i] != b'=' {
                break;
            }
            i += 1;
            while i < d.len() && d[i].is_ascii_whitespace() {
                i += 1;
            }
            if i >= d.len() || (d[i] != b'"' && d[i] != b'\'') {
                break;
            }
            let q = d[i];
            i += 1;
            let vi = i;
            while i < d.len() && d[i] != q {
                i += 1;
            }
            todos.push((nombre, &d[vi..i.min(d.len())]));
            i = (i + 1).min(d.len());
        }
        Atributos { todos }
    }

    /// El valor (desescapado) de `prefijo:nombre`.
    fn a(&self, nombre: &str) -> Option<String> {
        self.todos
            .iter()
            .find(|(n, _)| *n == nombre.as_bytes())
            .map(|(_, v)| desescapar(v).into_owned())
    }

    fn entero(&self, nombre: &str) -> Option<i64> {
        self.a(nombre)?.trim().parse().ok()
    }
}

fn medida(s: Option<&str>) -> Option<f64> {
    let s = s?.trim();
    let fin = s
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && c == '-')))
        .map_or(s.len(), |(i, _)| i);
    let v: f64 = s[..fin].parse().ok()?;
    Some(match s[fin..].trim() {
        "cm" => v * 72.0 / 2.54,
        "mm" => v * 72.0 / 25.4,
        "in" => v * 72.0,
        "pc" => v * 12.0,
        "px" => v * 0.75,
        "pt" | "" => v,
        _ => return None,
    })
}

fn color(s: &str) -> Option<u32> {
    let t = s.trim();
    let t = t.strip_prefix('#').unwrap_or(t);
    if t.len() != 6 {
        return None;
    }
    u32::from_str_radix(t, 16).ok()
}

/// Un borde que se ve: `0.06pt solid #000000` si; `none` o de ancho cero no.
fn hay_borde(s: Option<&str>) -> Option<bool> {
    let t = s?.trim();
    if t.is_empty() {
        return None;
    }
    if t.split_whitespace().any(|p| p == "none" || p == "hidden") {
        return Some(false);
    }
    // El ancho, si va delante: «0pt» o «0.00in» no se ve; «0.74pt» si.
    let primero = t.split_whitespace().next().unwrap_or("");
    let fin = primero
        .find(|c: char| !(c.is_ascii_digit() || c == '.'))
        .unwrap_or(primero.len());
    let resto = &primero[fin..];
    if fin > 0
        && resto.chars().all(|c| c.is_ascii_lowercase())
        && let Ok(v) = primero[..fin].parse::<f64>()
    {
        return Some(v > 0.0);
    }
    Some(true)
}

/// Los colores con nombre de los formatos de numero de Excel.
fn color_de_formato(c: &str) -> Option<&'static str> {
    Some(match c.to_lowercase().as_str() {
        "#ff0000" => "Red",
        "#0000ff" => "Blue",
        "#00ff00" => "Green",
        "#000000" => "Black",
        "#ffffff" => "White",
        "#00ffff" => "Cyan",
        "#ff00ff" => "Magenta",
        "#ffff00" => "Yellow",
        _ => return None,
    })
}

/// Un ancho en puntos a caracteres de Excel (Calibri 11: 7 pixeles por
/// caracter mas 5 de margen, a 96 ppp).
pub(crate) fn puntos_a_caracteres(pt: f64) -> f64 {
    let c = (((pt * 96.0 / 72.0) - 5.0) / 7.0).clamp(0.5, 255.0);
    (c * 100.0).round() / 100.0
}

const ESTILOS_DE_NUMERO: &[&[u8]] = &[
    b"number-style",
    b"date-style",
    b"time-style",
    b"percentage-style",
    b"currency-style",
    b"text-style",
    b"boolean-style",
];

#[derive(Default)]
struct Manejador {
    // Estilos.
    estilo_actual: Option<String>,
    /// El estilo de celda que se esta leyendo: la clave en
    /// `estilos_de_celda`, o `None` con `actual_es_defecto`.
    actual_es_defecto: bool,
    familia_actual: String,
    formato_actual: Option<String>,
    nombre_de_formato: String,
    texto_de_formato: Option<String>,
    en_tiempo_largo: bool,
    /// `style:map` con `value()>=0`: el estilo de los positivos (el propio es
    /// el de los negativos).
    positivo: Option<String>,
    /// `[Red]` y compania: el color de los numeros de este formato.
    color_de_formato: Option<&'static str>,

    // Hoja.
    en_hoja: bool,
    nombre_de_hoja: String,
    oculta_hoja: bool,
    celdas: Vec<CeldaDeHoja>,
    columnas: Vec<Columna>,
    unidas: Vec<Rango>,
    altos: std::collections::BTreeMap<u32, f64>,
    filas_ocultas: std::collections::BTreeSet<u32>,
    fila: u32,
    col: u32,
    repite_fila: u32,
    estilo_de_fila: Option<String>,
    de_la_fila: Vec<CeldaDeHoja>,

    // Celda.
    en_celda: bool,
    cubierta: bool,
    repite_col: u32,
    tipo: Option<String>,
    tipo_calc: Option<String>,
    valor: Option<String>,
    fecha: Option<String>,
    hora: Option<String>,
    logico: Option<String>,
    cadena: Option<String>,
    formula: Option<String>,
    estilo_de_celda: Option<String>,
    ancho_unida: i64,
    alto_unida: i64,
    texto: String,
    parrafos: u32,
    en_p: u32,
    en_nota: u32,
}

impl Manejador {
    /// El estilo de celda en curso, para cambiarlo.
    fn actual<'l>(&self, l: &'l mut LectorOds) -> Option<&'l mut EstiloOds> {
        if self.actual_es_defecto {
            return Some(&mut l.por_defecto);
        }
        self.estilo_actual
            .as_ref()
            .and_then(|n| l.estilos_de_celda.get_mut(n))
    }

    fn texto(&mut self, t: &str) {
        if self.en_nota > 0 {
            return;
        }
        if self.en_celda && self.en_p > 0 {
            self.texto.push_str(t);
        } else if let Some(f) = &mut self.texto_de_formato {
            f.push_str(t);
        }
    }

    fn abre(
        &mut self,
        l: &mut LectorOds,
        prefijo: &[u8],
        local: &[u8],
        at: &Atributos,
    ) -> Result<(), Motivo> {
        if self.en_nota > 0 {
            self.en_nota += 1;
            return Ok(());
        }
        match prefijo {
            b"style" => self.de_estilo(l, local, at),
            b"number" => self.numero(local, at),
            b"table" => self.tabla(l, local, at),
            b"text" if self.en_celda => match local {
                b"p" | b"h" => {
                    self.en_p += 1;
                    if self.parrafos > 0 {
                        self.texto.push('\n');
                    }
                    self.parrafos += 1;
                }
                b"s" if self.en_p > 0 => {
                    let n = at.entero("text:c").unwrap_or(1).clamp(1, 100) as usize;
                    self.texto.push_str(&" ".repeat(n));
                }
                b"tab" if self.en_p > 0 => self.texto.push('\t'),
                b"line-break" if self.en_p > 0 => self.texto.push('\n'),
                _ => {}
            },
            b"office" if self.en_celda && local == b"annotation" => self.en_nota = 1,
            _ => {}
        }
        Ok(())
    }

    fn de_estilo(&mut self, l: &mut LectorOds, local: &[u8], at: &Atributos) {
        match local {
            b"font-face" => {
                if let Some(n) = at.a("style:name") {
                    let familia = at.a("svg:font-family").unwrap_or_else(|| n.clone());
                    l.fuentes
                        .insert(n, familia.trim_matches(['\'', '"']).to_string());
                }
            }
            b"style" | b"default-style" => {
                self.familia_actual = at.a("style:family").unwrap_or_default();
                let nombre = at.a("style:name");
                self.estilo_actual = None;
                self.actual_es_defecto = false;
                if self.familia_actual == "table-cell" {
                    let e = EstiloOds {
                        padre: at.a("style:parent-style-name"),
                        datos: at.a("style:data-style-name"),
                        ..Default::default()
                    };
                    if local == b"default-style" {
                        l.por_defecto = e;
                        self.actual_es_defecto = true;
                    } else if let Some(n) = &nombre {
                        l.estilos_de_celda.insert(n.clone(), e);
                        self.estilo_actual = Some(n.clone());
                    }
                    l.resueltos.clear();
                }
                self.nombre_de_formato = nombre.unwrap_or_default();
            }
            b"text-properties" => {
                if self.formato_actual.is_some() {
                    if let Some(c) = at.a("fo:color") {
                        self.color_de_formato = color_de_formato(&c);
                    }
                } else if let Some(e) = self.actual(l) {
                    let fuentes_nombre = at.a("style:font-name");
                    if let Some(v) = at.a("fo:font-weight") {
                        e.negrita = Some(v == "bold" || v.parse::<i32>().unwrap_or(400) >= 600);
                    }
                    if let Some(v) = at.a("fo:font-style") {
                        e.cursiva = Some(v == "italic" || v == "oblique");
                    }
                    if let Some(v) = at.a("style:text-underline-style") {
                        e.subrayado = Some(v != "none");
                    }
                    if let Some(v) = at.a("style:text-line-through-style") {
                        e.tachado = Some(v != "none");
                    }
                    if let Some(c) = at.a("fo:color").as_deref().and_then(color) {
                        e.color = Some(c);
                    }
                    if let Some(s) = at.a("fo:font-size")
                        && !s.ends_with('%')
                        && let Some(m) = medida(Some(&s))
                    {
                        e.tamano = Some(m);
                    }
                    let fuente = match fuentes_nombre {
                        Some(n) => Some(n),
                        None => at
                            .a("fo:font-family")
                            .map(|f| f.trim_matches(['\'', '"']).to_string()),
                    };
                    if let Some(f) = fuente {
                        // El nombre de `style:font-name` se traduce con las `font-face`.
                        e.fuente = Some(f);
                    }
                }
                // La traduccion de la fuente, fuera del prestamo del estilo.
                if self.formato_actual.is_none()
                    && let Some(n) = at.a("style:font-name")
                    && let Some(real) = l.fuentes.get(&n).cloned()
                    && let Some(e) = self.actual(l)
                {
                    e.fuente = Some(real);
                }
            }
            b"table-cell-properties" => {
                if let Some(e) = self.actual(l) {
                    if let Some(v) = at.a("fo:background-color") {
                        e.relleno = Some(if v == "transparent" { None } else { color(&v) });
                    }
                    if let Some(v) = at.a("fo:wrap-option") {
                        e.ajustar = Some(v == "wrap");
                    }
                    if let Some(v) = at.a("style:vertical-align") {
                        e.vertical = Some(match v.as_str() {
                            "top" => "top",
                            "middle" => "center",
                            _ => "",
                        });
                    }
                    let mut m = 0u8;
                    let mut visto = false;
                    if let Some(b) = hay_borde(at.a("fo:border").as_deref()) {
                        visto = true;
                        if b {
                            m = 15;
                        }
                    }
                    for (lado, bit) in [("left", 1u8), ("right", 2), ("top", 4), ("bottom", 8)] {
                        if let Some(b) = hay_borde(at.a(&format!("fo:border-{lado}")).as_deref()) {
                            visto = true;
                            m = if b { m | bit } else { m & !bit };
                        }
                    }
                    if visto {
                        e.bordes = Some(m);
                    }
                    if at.a("style:text-align-source").as_deref() == Some("value-type") {
                        e.horizontal = Some("");
                    }
                }
            }
            b"paragraph-properties" => {
                if let Some(e) = self.actual(l)
                    && e.horizontal.is_none()
                    && let Some(v) = at.a("fo:text-align")
                {
                    e.horizontal = Some(match v.as_str() {
                        "center" => "center",
                        "end" | "right" => "right",
                        "justify" => "justify",
                        "start" | "left" => "left",
                        _ => "",
                    });
                }
            }
            b"table-column-properties" => {
                if self.familia_actual == "table-column"
                    && let Some(m) = medida(at.a("style:column-width").as_deref())
                {
                    l.anchos_de_columna
                        .insert(self.nombre_de_formato.clone(), m);
                }
            }
            // Un alto «optimo» es el que sale solo: no se fija (el texto ajustado crece).
            b"table-row-properties" => {
                if self.familia_actual == "table-row"
                    && at.a("style:use-optimal-row-height").as_deref() != Some("true")
                    && let Some(m) = medida(at.a("style:row-height").as_deref())
                {
                    l.altos_de_fila
                        .insert(self.nombre_de_formato.clone(), (m * 100.0).round() / 100.0);
                }
            }
            b"map" => {
                if self.formato_actual.is_some()
                    && at.a("style:condition").unwrap_or_default().contains('>')
                {
                    self.positivo = at.a("style:apply-style-name");
                }
            }
            b"table-properties"
                if self.familia_actual == "table"
                    && at.a("table:display").as_deref() == Some("false") =>
            {
                l.tablas_ocultas.insert(self.nombre_de_formato.clone());
            }
            _ => {}
        }
    }

    fn cierra(&mut self, l: &mut LectorOds, prefijo: &[u8], local: &[u8]) -> Result<(), Motivo> {
        if self.en_nota > 0 {
            self.en_nota -= 1;
            return Ok(());
        }
        match prefijo {
            b"style" if local == b"style" || local == b"default-style" => {
                self.estilo_actual = None;
                self.actual_es_defecto = false;
                self.familia_actual.clear();
            }
            b"number" => self.fin_numero(l, local),
            b"text" if self.en_celda && (local == b"p" || local == b"h") && self.en_p > 0 => {
                self.en_p -= 1
            }
            b"table" => self.fin_tabla(l, local)?,
            _ => {}
        }
        Ok(())
    }

    // ---------------------------------------------------------- formatos de numero

    fn numero(&mut self, local: &[u8], at: &Atributos) {
        let largo = at.a("number:style").as_deref() == Some("long");
        if ESTILOS_DE_NUMERO.contains(&local) {
            self.formato_actual = Some(String::new());
            self.nombre_de_formato = at.a("style:name").unwrap_or_default();
            self.en_tiempo_largo = at.a("number:truncate-on-overflow").as_deref() == Some("false");
            self.positivo = None;
            self.color_de_formato = None;
            return;
        }
        let tiempo_largo = self.en_tiempo_largo;
        let Some(f) = &mut self.formato_actual else {
            return;
        };
        match local {
            b"number" => {
                let decimales = at.entero("number:decimal-places").unwrap_or(0);
                let enteros = at.entero("number:min-integer-digits").unwrap_or(1);
                let miles = at.a("number:grouping").as_deref() == Some("true");
                if miles {
                    let ceros = "0".repeat(enteros.clamp(1, 15) as usize);
                    f.push_str("#,##");
                    f.push_str(if ceros.len() > 1 { &ceros } else { "0" });
                } else {
                    let ceros = "0".repeat(enteros.clamp(0, 15) as usize);
                    f.push_str(if ceros.is_empty() { "#" } else { &ceros });
                }
                if decimales > 0 {
                    f.push('.');
                    f.push_str(&"0".repeat(decimales.min(15) as usize));
                }
            }
            b"scientific-number" => {
                let d = at.entero("number:decimal-places").unwrap_or(2).clamp(0, 15) as usize;
                f.push_str("0.");
                f.push_str(&"0".repeat(d));
                f.push_str("E+00");
            }
            b"fraction" => f.push_str("# ?/?"),
            b"day" => f.push_str(if largo { "dd" } else { "d" }),
            b"month" => f.push_str(if at.a("number:textual").as_deref() == Some("true") {
                if largo { "mmmm" } else { "mmm" }
            } else if largo {
                "mm"
            } else {
                "m"
            }),
            b"year" => f.push_str(if largo { "yyyy" } else { "yy" }),
            b"day-of-week" => f.push_str(if largo { "dddd" } else { "ddd" }),
            b"hours" => f.push_str(if tiempo_largo {
                "[h]"
            } else if largo {
                "hh"
            } else {
                "h"
            }),
            b"minutes" => f.push_str(if largo { "mm" } else { "m" }),
            b"seconds" => {
                f.push_str(if largo { "ss" } else { "s" });
                let d = at.entero("number:decimal-places").unwrap_or(0);
                if d > 0 {
                    f.push('.');
                    f.push_str(&"0".repeat(d.min(6) as usize));
                }
            }
            b"am-pm" => f.push_str("AM/PM"),
            b"text-content" => f.push('@'),
            b"text" | b"currency-symbol" => self.texto_de_formato = Some(String::new()),
            _ => {}
        }
    }

    fn fin_numero(&mut self, l: &mut LectorOds, local: &[u8]) {
        match local {
            b"text" | b"currency-symbol" => {
                let Some(t) = self.texto_de_formato.take() else {
                    return;
                };
                let Some(f) = &mut self.formato_actual else {
                    return;
                };
                if t.is_empty() {
                } else if local == b"text" && t.chars().all(|c| " -/:.,%()".contains(c)) {
                    f.push_str(&t);
                } else {
                    f.push('"');
                    f.push_str(&t.replace('"', ""));
                    f.push('"');
                }
            }
            _ if ESTILOS_DE_NUMERO.contains(&local) => {
                let mut propio = self.formato_actual.take().unwrap_or_default();
                if let Some(c) = self.color_de_formato
                    && !propio.trim().is_empty()
                {
                    propio = format!("[{c}]{propio}");
                }
                let pos = self
                    .positivo
                    .as_ref()
                    .and_then(|p| l.formatos.get(p))
                    .cloned();
                let final_ = match pos {
                    Some(p) if !propio.trim().is_empty() => format!("{p};{propio}"),
                    Some(p) => p,
                    None => propio,
                };
                if !final_.trim().is_empty() {
                    l.formatos
                        .insert(std::mem::take(&mut self.nombre_de_formato), final_);
                }
            }
            _ => {}
        }
    }

    // ---------------------------------------------------------- tablas

    fn tabla(&mut self, l: &mut LectorOds, local: &[u8], at: &Atributos) {
        match local {
            b"table" => {
                self.en_hoja = true;
                l.vio_hoja = true;
                self.nombre_de_hoja = at
                    .a("table:name")
                    .unwrap_or_else(|| format!("Hoja{}", l.hojas.len() + 1));
                self.oculta_hoja = at
                    .a("table:style-name")
                    .is_some_and(|s| l.tablas_ocultas.contains(&s));
                self.celdas.clear();
                self.columnas.clear();
                self.unidas.clear();
                self.altos.clear();
                self.filas_ocultas.clear();
                self.fila = 0;
            }
            b"table-column" if self.en_hoja => {
                let n = at
                    .entero("table:number-columns-repeated")
                    .unwrap_or(1)
                    .max(1);
                let desde = self.columnas.last().map_or(0, |c| c.hasta + 1);
                if desde > 16383 {
                    return;
                }
                let hasta = (i64::from(desde) + n - 1).min(16383) as u32;
                let vis = at.a("table:visibility");
                self.columnas.push(Columna {
                    desde,
                    hasta,
                    estilo: at.a("table:style-name"),
                    celdas: at.a("table:default-cell-style-name"),
                    oculta: matches!(vis.as_deref(), Some("collapse" | "filter")),
                });
            }
            b"table-row" if self.en_hoja => {
                self.repite_fila = at
                    .entero("table:number-rows-repeated")
                    .unwrap_or(1)
                    .clamp(1, 1_048_576) as u32;
                self.estilo_de_fila = at.a("table:default-cell-style-name");
                self.col = 0;
                self.de_la_fila.clear();
                if self.repite_fila <= 100 {
                    if let Some(h) = at
                        .a("table:style-name")
                        .and_then(|s| l.altos_de_fila.get(&s).copied())
                    {
                        for k in 0..self.repite_fila {
                            self.altos.insert(self.fila.saturating_add(k), h);
                        }
                    }
                    if matches!(
                        at.a("table:visibility").as_deref(),
                        Some("collapse" | "filter")
                    ) {
                        for k in 0..self.repite_fila {
                            self.filas_ocultas.insert(self.fila.saturating_add(k));
                        }
                    }
                }
            }
            b"table-cell" | b"covered-table-cell" if self.en_hoja => {
                self.en_celda = true;
                self.cubierta = local == b"covered-table-cell";
                self.repite_col = at
                    .entero("table:number-columns-repeated")
                    .unwrap_or(1)
                    .clamp(1, 16384) as u32;
                self.tipo = at.a("office:value-type");
                self.tipo_calc = at.a("calcext:value-type");
                self.valor = at.a("office:value");
                self.fecha = at.a("office:date-value");
                self.hora = at.a("office:time-value");
                self.logico = at.a("office:boolean-value");
                self.cadena = at.a("office:string-value");
                self.formula = at.a("table:formula");
                self.estilo_de_celda = at.a("table:style-name");
                self.ancho_unida = at.entero("table:number-columns-spanned").unwrap_or(1);
                self.alto_unida = at.entero("table:number-rows-spanned").unwrap_or(1);
                self.texto.clear();
                self.parrafos = 0;
                self.en_p = 0;
            }
            _ => {}
        }
    }

    fn columna_de(&self, c: u32) -> Option<&Columna> {
        // Pocas columnas con estilo: una busqueda binaria basta.
        let i = self.columnas.partition_point(|x| x.hasta < c);
        self.columnas.get(i).filter(|x| x.desde <= c)
    }

    fn valor_de_celda(&self) -> Option<Valor> {
        let t = &self.texto;
        let como_texto = || (!t.is_empty()).then(|| Valor::Texto(t.clone()));
        if self.tipo_calc.as_deref() == Some("error") {
            return Some(Valor::Error(if t.is_empty() {
                "#VALUE!".to_string()
            } else {
                t.clone()
            }));
        }
        match self.tipo.as_deref() {
            Some("float" | "percentage" | "currency") => self
                .valor
                .as_deref()
                .and_then(|v| v.trim().parse::<f64>().ok())
                .map(Valor::Numero)
                .or_else(como_texto),
            Some("date") => self
                .fecha
                .as_deref()
                .and_then(serie_de_fecha::de_iso)
                .map(Valor::Numero)
                .or_else(como_texto),
            Some("time") => self
                .hora
                .as_deref()
                .and_then(serie_de_fecha::de_duracion)
                .map(Valor::Numero)
                .or_else(como_texto),
            Some("boolean") => Some(Valor::Logico(matches!(
                self.logico.as_deref(),
                Some("true" | "1")
            ))),
            Some("string") => Some(Valor::Texto(
                self.cadena.clone().unwrap_or_else(|| t.clone()),
            )),
            _ => como_texto(),
        }
    }

    /// El formato que se pone si el estilo no trae ninguno: una fecha sin
    /// formato no puede verse como 46095.
    fn formato_de_tipo(&self) -> Option<&'static str> {
        match self.tipo.as_deref() {
            Some("date") => {
                let f = self.fecha.as_deref().unwrap_or("");
                Some(if f.contains('T') && !f.ends_with("T00:00:00") {
                    "m/d/yy h:mm"
                } else {
                    "mm-dd-yy"
                })
            }
            Some("time") => Some("[h]:mm:ss"),
            Some("percentage") => Some("0.00%"),
            Some("currency") => Some("#,##0.00"),
            _ => None,
        }
    }

    fn fin_tabla(&mut self, l: &mut LectorOds, local: &[u8]) -> Result<(), Motivo> {
        match local {
            b"table-cell" | b"covered-table-cell" if self.en_hoja && self.en_celda => {
                self.en_celda = false;
                let v = if self.cubierta {
                    None
                } else {
                    self.valor_de_celda()
                };
                let nombre = self
                    .estilo_de_celda
                    .clone()
                    .or_else(|| self.estilo_de_fila.clone())
                    .or_else(|| self.columna_de(self.col).and_then(|c| c.celdas.clone()));
                let mut est = l.estilo(nombre.as_deref());
                if est.formato.is_none()
                    && let Some(f) = self.formato_de_tipo()
                {
                    let mut e = (*est).clone();
                    e.formato = Some(f.to_string());
                    est = Arc::new(e);
                }
                let con_algo = v.is_some() || est.relleno.is_some() || est.bordes != 0;
                if !self.cubierta
                    && (self.ancho_unida > 1 || self.alto_unida > 1)
                    && self.repite_col == 1
                {
                    let fila1 = (i64::from(self.fila) + self.alto_unida.max(1) - 1).min(1_048_575);
                    let col1 = (i64::from(self.col) + self.ancho_unida.max(1) - 1).min(16383);
                    self.unidas.push(Rango {
                        fila0: self.fila,
                        col0: self.col,
                        fila1: fila1 as u32,
                        col1: col1 as u32,
                    });
                }
                if con_algo && self.col < 16384 {
                    // Una celda vacia con relleno repetida por toda la fila no se copia mil veces.
                    let veces = if v.is_none() && self.repite_col > 64 {
                        0
                    } else {
                        self.repite_col.min(16384 - self.col)
                    };
                    let f = self.formula.as_deref().and_then(formula_a_excel);
                    let valor = v.unwrap_or(Valor::Vacia);
                    for k in 0..veces {
                        self.de_la_fila.push(CeldaDeHoja {
                            fila: self.fila,
                            col: self.col + k,
                            valor: valor.clone(),
                            estilo: est.clone(),
                            formula: f.clone(),
                        });
                    }
                }
                self.col = self.col.saturating_add(self.repite_col);
            }
            b"table-row" if self.en_hoja => {
                // Una fila repetida con algo dentro se copia (hasta un tope); las vacias solo avanzan.
                let veces = if self.de_la_fila.is_empty() {
                    1
                } else {
                    let tope = if self.de_la_fila.iter().any(|c| c.valor != Valor::Vacia) {
                        10_000
                    } else {
                        100
                    };
                    self.repite_fila.min(tope)
                };
                for k in 0..veces {
                    if self.fila + k >= 1_048_576 {
                        break;
                    }
                    for c in &self.de_la_fila {
                        let mut c = c.clone();
                        c.fila = self.fila + k;
                        self.celdas.push(c);
                    }
                    l.total_de_celdas += self.de_la_fila.len();
                    if l.total_de_celdas > MAX_CELDAS {
                        return Err(Motivo::Grande);
                    }
                }
                self.fila =
                    (u64::from(self.fila) + u64::from(self.repite_fila)).min(1_048_576) as u32;
            }
            b"table" if self.en_hoja => {
                self.en_hoja = false;
                let max_col = self.celdas.iter().map(|c| c.col).max().unwrap_or(0) + 1;
                let mut anchos = std::collections::BTreeMap::new();
                let mut ocultas = std::collections::BTreeSet::new();
                for c in &self.columnas {
                    if c.desde > max_col {
                        break;
                    }
                    let ancho = c
                        .estilo
                        .as_ref()
                        .and_then(|e| l.anchos_de_columna.get(e).copied());
                    for k in c.desde..=c.hasta.min(max_col) {
                        if let Some(a) = ancho {
                            anchos.insert(k, puntos_a_caracteres(a));
                        }
                        if c.oculta {
                            ocultas.insert(k);
                        }
                    }
                }
                l.hojas.push(HojaPlana {
                    nombre: std::mem::take(&mut self.nombre_de_hoja),
                    celdas: std::mem::take(&mut self.celdas),
                    anchos,
                    altos: std::mem::take(&mut self.altos),
                    unidas: std::mem::take(&mut self.unidas),
                    ocultas,
                    filas_ocultas: std::mem::take(&mut self.filas_ocultas),
                    ancho_por_defecto: None,
                    oculta: self.oculta_hoja,
                });
            }
            _ => {}
        }
        Ok(())
    }
}

/// **Una formula de OpenDocument en sintaxis de Excel**
/// (`of:=SUM([.D2:.D3])` → `SUM(D2:D3)`, `[$Notas.B2]` → `Notas!B2`, `;` →
/// `,`). Solo informa: lo que se ve es el ultimo valor guardado.
pub fn formula_a_excel(f: &str) -> Option<String> {
    let i = f.find('=')?;
    let cuerpo = &f[i + 1..];
    let mut sb = String::new();
    let mut en_cadena = false;
    let mut k = 0;
    while k < cuerpo.len() {
        let Some(c) = cuerpo[k..].chars().next() else {
            break;
        };
        match c {
            '"' => {
                en_cadena = !en_cadena;
                sb.push(c);
            }
            _ if en_cadena => sb.push(c),
            '[' => match cuerpo[k..].find(']') {
                None => {
                    sb.push_str(&cuerpo[k..]);
                    break;
                }
                Some(fin) => {
                    sb.push_str(&referencia(&cuerpo[k + 1..k + fin]));
                    k += fin;
                }
            },
            ';' => sb.push(','),
            _ => sb.push(c),
        }
        k += c.len_utf8();
    }
    Some(sb)
}

fn referencia(r: &str) -> String {
    let mut hoja_anterior: Option<String> = None;
    r.split(':')
        .map(|p0| {
            let p = p0.trim();
            let Some(punto) = p.rfind('.') else {
                return p.to_string();
            };
            let hoja = p[..punto].trim_start_matches('$');
            let celda = &p[punto + 1..];
            if hoja.is_empty() || hoja_anterior.as_deref() == Some(hoja) {
                celda.to_string()
            } else {
                hoja_anterior = Some(hoja.to_string());
                let limpia = hoja.trim_matches('\'');
                let nombre = if limpia.chars().all(|c| c.is_alphanumeric() || c == '_') {
                    limpia.to_string()
                } else {
                    format!("'{}'", limpia.replace('\'', "''"))
                };
                format!("{nombre}!{celda}")
            }
        })
        .collect::<Vec<_>>()
        .join(":")
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn prefijos_y_medidas() {
        let d = b"<table:table-cell office:value='1'/>";
        let mut pos = 0;
        let Paso::Evento(Evento::Abre { nombre, attrs, .. }) = siguiente(d, &mut pos, true) else {
            panic!("tenia que abrir");
        };
        assert_eq!(nombre, b"table-cell");
        assert_eq!(prefijo_de(d, nombre), b"table");
        assert_eq!(Atributos::de(attrs).a("office:value").as_deref(), Some("1"));
        assert_eq!(Atributos::de(attrs).a("calcext:value"), None);
        assert!((medida(Some("2.54cm")).unwrap() - 72.0).abs() < 1e-9);
        assert_eq!(medida(Some("10em")), None);
        assert_eq!(hay_borde(Some("0.06pt solid #000000")), Some(true));
        assert_eq!(hay_borde(Some("0pt solid #000000")), Some(false));
        assert_eq!(hay_borde(Some("none")), Some(false));
        assert_eq!(hay_borde(None), None);
    }
}
