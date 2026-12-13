//! **OpenDocument texto y presentacion** (`.odt`, `.ott`, `.fodt`, `.odp`,
//! `.otp`, `.fodp`; Android `LectorOdf.kt`): un ZIP con XML (o, los
//! «planos», un solo XML con las imagenes en base64). Lector propio a partir
//! de la norma OASIS ODF 1.2/1.3:
//!
//! - texto: parrafos y encabezados (`text:h` y su nivel), estilos con
//!   herencia (negrita, cursiva, subrayado, tachado, tamano, color, letra,
//!   alineacion), listas (vineta o numero, por su estilo de lista y su
//!   anidamiento), tablas con celdas unidas a lo ancho y a lo alto, e
//!   imagenes (`draw:frame`/`draw:image`);
//! - presentacion: cada `draw:page` es una diapositiva; sus marcos con texto,
//!   imagenes y tablas, en su sitio; las notas.
//!
//! Un documento con contrasena lleva `manifest:encryption-data` en su
//! manifiesto: se dice y no se intenta leer. Los espacios de nombres se
//! reconocen por su prefijo de siempre (`office:`, `text:`, `draw:`…), que es
//! el que escriben LibreOffice, OpenOffice y Word.

use std::collections::HashMap;

use pindesk_docs::xml::{Hijo, Nodo};

use crate::modelo::*;
use crate::{Leido, Motivo, imagenes};

type Archivos<'a> = Box<dyn FnMut(&str) -> Option<Vec<u8>> + 'a>;

/// Lee el XML (sin DOCTYPE ni entidades declaradas: el lector de
/// `pindesk-docs`).
fn dom(b: &[u8]) -> Option<Nodo> {
    let t = String::from_utf8_lossy(b);
    pindesk_docs::xml::leer(&t)
}

/// Un `.odt`/`.odp` (ZIP).
pub(crate) fn de_zip(z: &mut crate::zipeo::Zip) -> Result<Leido, Motivo> {
    if let Some(m) = z.parte("META-INF/manifest.xml")?
        && let Some(raiz) = dom(&m)
        && !raiz.descendientes("encryption-data").is_empty()
    {
        return Err(Motivo::Cifrado);
    }
    let contenido = dom(&z.parte("content.xml")?.ok_or(Motivo::Danado)?).ok_or(Motivo::Danado)?;
    let estilos = z.parte("styles.xml")?.and_then(|b| dom(&b));
    let mime = z
        .parte("mimetype")?
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let archivos: Archivos = Box::new(move |ruta: &str| {
        if ruta.starts_with("http:") || ruta.starts_with("https:") {
            return None;
        }
        z.parte(ruta.trim_start_matches("./")).ok().flatten()
    });
    LectorOdf::nuevo(contenido, estilos, archivos).leer(&mime)
}

/// Un `.fodt`/`.fodp` (un solo XML).
pub(crate) fn plano(b: &[u8]) -> Result<Leido, Motivo> {
    let raiz = dom(b).ok_or(Motivo::Danado)?;
    if raiz.nombre != "document" || raiz.prefijo != "office" {
        return Err(Motivo::Danado);
    }
    let mime = raiz.atributo_con_prefijo("office", "mimetype").to_string();
    LectorOdf::nuevo(raiz, None, Box::new(|_: &str| None)).leer(&mime)
}

// ------------------------------------------------------------------ estilos

#[derive(Clone, Default)]
struct Props {
    negrita: Option<bool>,
    cursiva: Option<bool>,
    subrayado: Option<bool>,
    tachado: Option<bool>,
    tamano: Option<f32>,
    color: Option<u32>,
    fuente: Option<String>,
    vertical: Option<i8>,
    alineacion: Option<Alineacion>,
    nivel_esquema: Option<i32>,
    lista_estilo: Option<String>,
    relleno: Option<i64>,
    ancho: Option<f32>,
}

struct EstiloOdf {
    nombre: String,
    padre: Option<String>,
    props: Props,
    nombre_visible: String,
}

const DEFECTO: &str = "\u{0}defecto";
/// Un relleno puesto a «ninguno» a proposito (tapa el de los padres).
const SIN_RELLENO: i64 = -1;

fn clave(familia: &str, nombre: &str) -> String {
    format!("{familia}|{nombre}")
}

fn hijos<'n>(e: &'n Nodo, prefijo: &'n str, nombre: &'n str) -> impl Iterator<Item = &'n Nodo> {
    e.elementos()
        .filter(move |h| h.nombre == nombre && h.prefijo == prefijo)
}

fn hijo<'n>(e: &'n Nodo, prefijo: &str, nombre: &str) -> Option<&'n Nodo> {
    e.elementos()
        .find(|h| h.nombre == nombre && h.prefijo == prefijo)
}

fn at<'n>(e: &'n Nodo, prefijo: &str, nombre: &str) -> &'n str {
    e.atributo_con_prefijo(prefijo, nombre)
}

fn no_vacio(s: &str) -> Option<&str> {
    (!s.trim().is_empty()).then_some(s)
}

/// Una medida de ODF («2.5cm», «1in», «12pt», «25mm», «1pc», «96px») en
/// puntos.
pub(crate) fn medida(s: &str) -> Option<f32> {
    let s = s.trim_start();
    if s.is_empty() {
        return None;
    }
    let fin_num = s
        .char_indices()
        .find(|&(i, c)| !(c.is_ascii_digit() || c == '.' || (i == 0 && c == '-')))
        .map_or(s.len(), |(i, _)| i);
    let v: f32 = s[..fin_num].parse().ok()?;
    let resto = s[fin_num..].trim_start();
    let unidad: String = resto
        .chars()
        .take_while(|c| c.is_ascii_lowercase() || *c == '%')
        .collect();
    Some(match unidad.as_str() {
        "pt" | "" => v,
        "cm" => v * 72.0 / 2.54,
        "mm" => v * 72.0 / 25.4,
        "in" | "inch" => v * 72.0,
        "pc" => v * 12.0,
        "px" => v * 0.75,
        _ => return None,
    })
}

fn color(s: &str) -> Option<u32> {
    let s = s.trim().trim_start_matches('#');
    (s.len() == 6)
        .then(|| u32::from_str_radix(s, 16).ok())
        .flatten()
}

fn mezclar(abajo: &Props, arriba: &Props) -> Props {
    Props {
        negrita: arriba.negrita.or(abajo.negrita),
        cursiva: arriba.cursiva.or(abajo.cursiva),
        subrayado: arriba.subrayado.or(abajo.subrayado),
        tachado: arriba.tachado.or(abajo.tachado),
        tamano: arriba.tamano.or(abajo.tamano),
        color: arriba.color.or(abajo.color),
        fuente: arriba.fuente.clone().or_else(|| abajo.fuente.clone()),
        vertical: arriba.vertical.or(abajo.vertical),
        alineacion: arriba.alineacion.or(abajo.alineacion),
        nivel_esquema: arriba.nivel_esquema.or(abajo.nivel_esquema),
        lista_estilo: arriba
            .lista_estilo
            .clone()
            .or_else(|| abajo.lista_estilo.clone()),
        relleno: arriba.relleno.or(abajo.relleno),
        ancho: None,
    }
}

fn estilo(p: &Props) -> Estilo {
    Estilo {
        negrita: p.negrita == Some(true),
        cursiva: p.cursiva == Some(true),
        subrayado: p.subrayado == Some(true),
        tachado: p.tachado == Some(true),
        tamano: p.tamano,
        color: p.color,
        fuente: p.fuente.clone(),
        vertical: p.vertical.unwrap_or(0),
    }
}

struct LectorOdf<'a> {
    contenido: Nodo,
    estilos_xml: Option<Nodo>,
    archivo_de: Archivos<'a>,
    /// familia|nombre → estilo (los automaticos de content.xml tapan a los
    /// de styles.xml).
    estilos: HashMap<String, EstiloOdf>,
    /// Estilos de lista: nombre → por nivel, si numera.
    listas: HashMap<String, [bool; 10]>,
    fuentes: HashMap<String, String>,
}

impl<'a> LectorOdf<'a> {
    fn nuevo(contenido: Nodo, estilos_xml: Option<Nodo>, archivo_de: Archivos<'a>) -> Self {
        LectorOdf {
            contenido,
            estilos_xml,
            archivo_de,
            estilos: HashMap::new(),
            listas: HashMap::new(),
            fuentes: HashMap::new(),
        }
    }

    fn leer_estilos(&mut self, raiz: &Nodo) {
        for bloque in [
            "font-face-decls",
            "styles",
            "automatic-styles",
            "master-styles",
        ] {
            for contenedor in hijos(raiz, "office", bloque) {
                for e in contenedor.elementos() {
                    match e.nombre.as_str() {
                        "font-face" => {
                            let nombre = at(e, "style", "name");
                            let familia =
                                at(e, "svg", "font-family").trim_matches(|c| c == '\'' || c == '"');
                            self.fuentes.insert(
                                nombre.to_string(),
                                if familia.trim().is_empty() {
                                    nombre.to_string()
                                } else {
                                    familia.to_string()
                                },
                            );
                        }
                        "style" | "default-style" => {
                            // El estilo por defecto de cada familia va debajo de todos los demas.
                            let nombre = if e.nombre == "default-style" {
                                DEFECTO.to_string()
                            } else {
                                at(e, "style", "name").to_string()
                            };
                            let familia = at(e, "style", "family");
                            let mut p = Props::default();
                            if let Some(t) = hijo(e, "style", "text-properties") {
                                self.texto_props(t, &mut p);
                            }
                            if let Some(t) = hijo(e, "style", "paragraph-properties") {
                                p.alineacion = match at(t, "fo", "text-align") {
                                    "center" => Some(Alineacion::Centro),
                                    "end" | "right" => Some(Alineacion::Derecha),
                                    "justify" => Some(Alineacion::Justificada),
                                    "start" | "left" => Some(Alineacion::Izquierda),
                                    _ => None,
                                };
                            }
                            for cual in ["graphic-properties", "drawing-page-properties"] {
                                if let Some(g) = hijo(e, "style", cual) {
                                    match at(g, "draw", "fill") {
                                        "solid" => {
                                            p.relleno = Some(
                                                color(at(g, "draw", "fill-color"))
                                                    .map_or(SIN_RELLENO, i64::from),
                                            )
                                        }
                                        "none" => p.relleno = Some(SIN_RELLENO),
                                        _ => {}
                                    }
                                }
                            }
                            if let Some(c) = hijo(e, "style", "table-column-properties") {
                                p.ancho = medida(at(c, "style", "column-width"));
                            }
                            if let Ok(n) = at(e, "style", "default-outline-level").parse() {
                                p.nivel_esquema = Some(n);
                            }
                            if let Some(l) = no_vacio(at(e, "style", "list-style-name")) {
                                p.lista_estilo = Some(l.to_string());
                            }
                            let visible = no_vacio(at(e, "style", "display-name"))
                                .map_or_else(|| nombre.clone(), str::to_string);
                            self.estilos.insert(
                                clave(familia, &nombre),
                                EstiloOdf {
                                    nombre,
                                    padre: no_vacio(at(e, "style", "parent-style-name"))
                                        .map(str::to_string),
                                    props: p,
                                    nombre_visible: visible,
                                },
                            );
                        }
                        "list-style" => {
                            let mut niveles = [false; 10];
                            for n in e.elementos() {
                                let Ok(nivel) = at(n, "text", "level").parse::<usize>() else {
                                    continue;
                                };
                                if (1..=10).contains(&nivel) {
                                    niveles[nivel - 1] = n.nombre == "list-level-style-number";
                                }
                            }
                            self.listas
                                .insert(at(e, "style", "name").to_string(), niveles);
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    fn texto_props(&self, t: &Nodo, p: &mut Props) {
        match at(t, "fo", "font-weight") {
            "bold" | "600" | "700" | "800" | "900" => p.negrita = Some(true),
            "normal" | "400" => p.negrita = Some(false),
            _ => {}
        }
        match at(t, "fo", "font-style") {
            "italic" | "oblique" => p.cursiva = Some(true),
            "normal" => p.cursiva = Some(false),
            _ => {}
        }
        if let Some(s) = no_vacio(at(t, "style", "text-underline-style")) {
            p.subrayado = Some(s != "none");
        }
        if let Some(s) = no_vacio(at(t, "style", "text-line-through-style")) {
            p.tachado = Some(s != "none");
        }
        let s = at(t, "fo", "font-size");
        if s.ends_with("pt") || s.ends_with("cm") || s.ends_with("in") || s.ends_with("mm") {
            p.tamano = medida(s);
        }
        if let Some(c) = no_vacio(at(t, "fo", "color")) {
            p.color = color(c);
        }
        if let Some(f) = no_vacio(at(t, "style", "font-name")) {
            p.fuente = Some(
                self.fuentes
                    .get(f)
                    .cloned()
                    .unwrap_or_else(|| f.to_string()),
            );
        }
        if let Some(s) = no_vacio(at(t, "style", "text-position")) {
            p.vertical = Some(if s.starts_with("super") {
                1
            } else if s.starts_with("sub") || s.starts_with('-') {
                -1
            } else if s.starts_with('0') {
                0
            } else {
                1
            });
        }
    }

    /// Las propiedades de `nombre` en `familia`, con las de sus padres debajo.
    fn resuelto(&self, familia: &str, nombre: Option<&str>) -> Props {
        let mut en = Props::default();
        self.resolver(familia, nombre, &mut en, 0);
        en
    }

    fn resolver(&self, familia: &str, nombre: Option<&str>, en: &mut Props, profundidad: u32) {
        let nombre = nombre.filter(|n| !n.trim().is_empty());
        let Some(nombre) = nombre.filter(|_| profundidad <= 16) else {
            if profundidad != 0 && nombre != Some(DEFECTO) {
                self.resolver(familia, Some(DEFECTO), en, profundidad + 1);
            }
            return;
        };
        let Some(e) = self.estilos.get(&clave(familia, nombre)) else {
            if nombre != DEFECTO {
                self.resolver(familia, Some(DEFECTO), en, profundidad + 1);
            }
            return;
        };
        if nombre != DEFECTO {
            self.resolver(
                familia,
                Some(e.padre.as_deref().unwrap_or(DEFECTO)),
                en,
                profundidad + 1,
            );
        }
        let p = &e.props;
        macro_rules! encima {
            ($($c:ident),*) => { $( if p.$c.is_some() { en.$c = p.$c.clone(); } )* };
        }
        encima!(
            negrita,
            cursiva,
            subrayado,
            tachado,
            tamano,
            color,
            fuente,
            vertical,
            alineacion,
            nivel_esquema,
            lista_estilo,
            relleno,
            ancho
        );
    }

    // ---------------------------------------------------------- lectura

    fn leer(mut self, mime: &str) -> Result<Leido, Motivo> {
        if let Some(e) = self.estilos_xml.take() {
            self.leer_estilos(&e);
            self.estilos_xml = Some(e);
        }
        let contenido = std::mem::take(&mut self.contenido);
        self.leer_estilos(&contenido);
        self.cuerpo(&contenido, mime)
    }

    fn cuerpo(&mut self, contenido: &Nodo, mime: &str) -> Result<Leido, Motivo> {
        let cuerpo = hijo(contenido, "office", "body").ok_or(Motivo::Danado)?;
        if let Some(p) = hijo(cuerpo, "office", "presentation") {
            return Ok(Leido::DePresentacion(self.presentacion(p, contenido)));
        }
        if let Some(t) = hijo(cuerpo, "office", "text") {
            return Ok(Leido::DeTexto(Documento {
                bloques: self.bloques(t, &Props::default(), None, 0, false),
            }));
        }
        // Un dibujo (.odg) o una hoja no se ven aqui.
        let _ = mime;
        Err(Motivo::Danado)
    }

    /// Lo que hay en un cuerpo, una celda, una seccion o un cuadro de texto.
    /// `lista`: el estilo de lista en curso.
    fn bloques(
        &mut self,
        padre: &Nodo,
        base: &Props,
        lista: Option<&str>,
        nivel_lista: i32,
        en_lista: bool,
    ) -> Vec<Bloque> {
        let mut r = Vec::new();
        for h in padre.elementos() {
            match h.nombre.as_str() {
                "p" | "h" if h.prefijo == "text" => {
                    r.extend(self.parrafos(
                        h,
                        base,
                        if en_lista { lista } else { None },
                        nivel_lista,
                        en_lista,
                    ));
                }
                "list" if h.prefijo == "text" => {
                    let propio = no_vacio(at(h, "text", "style-name")).map(str::to_string);
                    let estilo_lista = propio.or_else(|| lista.map(str::to_string));
                    for item in h.elementos() {
                        if item.nombre != "list-item" && item.nombre != "list-header" {
                            continue;
                        }
                        r.extend(self.bloques(
                            item,
                            base,
                            estilo_lista.as_deref(),
                            nivel_lista + 1,
                            item.nombre == "list-item",
                        ));
                    }
                }
                "table" if h.prefijo == "table" => {
                    if let Some(t) = self.tabla(h, base) {
                        r.push(Bloque::Tabla(t));
                    }
                }
                "section" | "index-body" | "table-of-content" | "illustration-index"
                | "alphabetical-index" | "bibliography" | "user-index" | "object-index"
                | "table-index" | "change" => {
                    r.extend(self.bloques(h, base, lista, nivel_lista, en_lista));
                }
                "frame" if h.prefijo == "draw" => r.extend(self.parrafos_de_marco(h, base)),
                _ => {}
            }
        }
        r
    }

    /// Un parrafo y, detras, lo que traigan sus cuadros de texto anclados.
    fn parrafos(
        &mut self,
        p: &Nodo,
        base: &Props,
        lista: Option<&str>,
        nivel_lista: i32,
        en_lista: bool,
    ) -> Vec<Bloque> {
        let estilo_p = at(p, "text", "style-name");
        let props_p = mezclar(base, &self.resuelto("paragraph", Some(estilo_p)));
        let mut tramos = Vec::new();
        let mut despues = Vec::new();
        self.en_linea(p, &props_p, &mut tramos, &mut despues);
        let mut titulo = 0u8;
        if p.nombre == "h" {
            let n = at(p, "text", "outline-level")
                .parse::<i32>()
                .ok()
                .or(props_p.nivel_esquema)
                .unwrap_or(1);
            titulo = n.clamp(1, 6) as u8;
        } else if self
            .estilos
            .get(&clave("paragraph", estilo_p))
            .is_some_and(|e| self.es_titulo_por_nombre(e, 0))
        {
            titulo = 1;
        }
        let estilo_lista = lista
            .map(str::to_string)
            .or_else(|| props_p.lista_estilo.clone().filter(|_| en_lista));
        let en_l = (en_lista && titulo == 0).then(|| {
            let i = (nivel_lista - 1).clamp(0, 9) as usize;
            EnLista {
                numerada: estilo_lista
                    .as_deref()
                    .and_then(|l| self.listas.get(l))
                    .is_some_and(|n| n[i]),
                nivel: (nivel_lista - 1).clamp(0, 8) as u8,
            }
        });
        let mut r = vec![Bloque::Parrafo(Parrafo {
            tramos: compactar(tramos),
            titulo,
            alineacion: props_p.alineacion.unwrap_or_default(),
            lista: en_l,
            salto_de_pagina_antes: false,
        })];
        r.extend(despues);
        r
    }

    fn es_titulo_por_nombre(&self, e: &EstiloOdf, profundidad: u32) -> bool {
        if profundidad > 8 {
            return false;
        }
        if e.nombre_visible.eq_ignore_ascii_case("Title") || e.nombre.eq_ignore_ascii_case("Title")
        {
            return true;
        }
        e.padre
            .as_ref()
            .and_then(|p| self.estilos.get(&clave("paragraph", p)))
            .is_some_and(|p| self.es_titulo_por_nombre(p, profundidad + 1))
    }

    fn en_linea(
        &mut self,
        padre: &Nodo,
        props: &Props,
        a: &mut Vec<Tramo>,
        despues: &mut Vec<Bloque>,
    ) {
        for n in &padre.hijos {
            match n {
                Hijo::Texto(t) => {
                    // En ODF los espacios seguidos se juntan en uno (los de verdad van en `text:s`).
                    let t = juntar_espacios(t);
                    if !t.is_empty() {
                        a.push(Tramo::texto(t, estilo(props)));
                    }
                }
                Hijo::Elemento(e) => match e.nombre.as_str() {
                    "s" => {
                        let c = at(e, "text", "c")
                            .parse::<usize>()
                            .unwrap_or(1)
                            .clamp(1, 200);
                        a.push(Tramo::texto(" ".repeat(c), estilo(props)));
                    }
                    "tab" => a.push(Tramo::Tabulador),
                    "line-break" => a.push(Tramo::SaltoDeLinea),
                    "span" | "a" | "ruby" | "ruby-base" | "meta" | "date" | "time"
                    | "page-number" | "page-count" | "sequence" | "author-name" | "title"
                    | "subject" | "chapter" | "file-name" | "bookmark-ref" | "reference-ref"
                    | "sequence-ref" | "note-ref" | "variable-get" | "user-field-get"
                    | "expression" | "text-input" | "drop-down" | "hidden-text" | "placeholder"
                    | "conditional-text" => {
                        let dentro = if e.nombre == "span" {
                            mezclar(
                                props,
                                &self.resuelto("text", Some(at(e, "text", "style-name"))),
                            )
                        } else {
                            props.clone()
                        };
                        self.en_linea(e, &dentro, a, despues);
                    }
                    "frame" if e.prefijo == "draw" => {
                        if let Some(img) = self.imagen_de_marco(e) {
                            a.push(Tramo::Imagen(img));
                        } else {
                            despues.extend(self.parrafos_de_marco(e, props));
                        }
                    }
                    "note" => {
                        if let Some(c) = hijo(e, "text", "note-citation") {
                            let mut s = estilo(props);
                            s.vertical = 1;
                            a.push(Tramo::texto(c.texto(), s));
                        }
                    }
                    // Anotaciones, cambios borrados, marcadores: nada que leer.
                    _ => {}
                },
            }
        }
    }

    fn parrafos_de_marco(&mut self, marco: &Nodo, base: &Props) -> Vec<Bloque> {
        match hijo(marco, "draw", "text-box") {
            Some(caja) => self.bloques(caja, base, None, 0, false),
            None => self
                .imagen_de_marco(marco)
                .map(|i| vec![Bloque::Parrafo(Parrafo::de(vec![Tramo::Imagen(i)]))])
                .unwrap_or_default(),
        }
    }

    fn imagen_de_marco(&mut self, marco: &Nodo) -> Option<Imagen> {
        let img = hijo(marco, "draw", "image")?;
        let bytes = hijo(img, "office", "binary-data")
            .and_then(|b| base64_mime(&b.texto()))
            .or_else(|| {
                let href = at(img, "xlink", "href");
                (!href.trim().is_empty())
                    .then(|| (self.archivo_de)(href))
                    .flatten()
            })?;
        let ext = imagenes::extension(&bytes)?;
        Some(Imagen {
            extension: ext.to_string(),
            bytes,
            ancho: medida(at(marco, "svg", "width")).unwrap_or(0.0),
            alto: medida(at(marco, "svg", "height")).unwrap_or(0.0),
        })
    }

    fn tabla(&mut self, t: &Nodo, base: &Props) -> Option<Tabla> {
        let mut anchos = Vec::new();
        let mut filas_xml: Vec<&Nodo> = Vec::new();
        self.juntar(t, &mut anchos, &mut filas_xml);
        if filas_xml.is_empty() {
            return None;
        }
        // columna → (filas que quedan unidas hacia abajo, columnas que ocupa)
        let mut abajo: HashMap<i32, [i32; 2]> = HashMap::new();
        let mut filas = Vec::new();
        for fx in filas_xml.into_iter().take(5000) {
            let mut celdas = Vec::new();
            let mut col = 0i32;
            let mut saltar = 0i32;
            for c in fx.elementos() {
                if c.nombre != "table-cell" && c.nombre != "covered-table-cell" {
                    continue;
                }
                let veces = at(c, "table", "number-columns-repeated")
                    .parse::<i32>()
                    .unwrap_or(1)
                    .clamp(1, 64);
                for _ in 0..veces {
                    if c.nombre == "covered-table-cell" {
                        if saltar > 0 {
                            saltar -= 1;
                            col += 1;
                            continue;
                        }
                        if let Some(activo) = abajo.get_mut(&col)
                            && activo[0] > 0
                        {
                            celdas.push(Celda {
                                bloques: Vec::new(),
                                columnas: activo[1],
                                vertical: Union::Sigue,
                            });
                            activo[0] -= 1;
                            saltar = activo[1] - 1;
                        }
                        col += 1;
                        continue;
                    }
                    let ancho = at(c, "table", "number-columns-spanned")
                        .parse::<i32>()
                        .unwrap_or(1)
                        .clamp(1, 64);
                    let alto = at(c, "table", "number-rows-spanned")
                        .parse::<i32>()
                        .unwrap_or(1)
                        .clamp(1, 5000);
                    let union = if alto > 1 { Union::Empieza } else { Union::No };
                    if alto > 1 {
                        abajo.insert(col, [alto - 1, ancho]);
                    } else {
                        abajo.remove(&col);
                    }
                    let bloques = self.bloques(c, base, None, 0, false);
                    celdas.push(Celda {
                        bloques,
                        columnas: ancho,
                        vertical: union,
                    });
                    saltar = ancho - 1;
                    col += 1;
                }
            }
            filas.push(Fila { celdas });
        }
        let anchos = if anchos.iter().all(|&a| a > 0) {
            anchos
        } else {
            Vec::new()
        };
        Some(Tabla { filas, anchos })
    }

    fn juntar<'n>(&self, e: &'n Nodo, anchos: &mut Vec<i32>, filas: &mut Vec<&'n Nodo>) {
        for h in e.elementos() {
            match h.nombre.as_str() {
                "table-column" => {
                    let veces = at(h, "table", "number-columns-repeated")
                        .parse::<i32>()
                        .unwrap_or(1)
                        .clamp(1, 64);
                    let w = self
                        .resuelto("table-column", Some(at(h, "table", "style-name")))
                        .ancho;
                    for _ in 0..veces {
                        anchos.push((w.unwrap_or(0.0) * 20.0) as i32);
                    }
                }
                "table-columns" | "table-header-columns" | "table-column-group" => {
                    self.juntar(h, anchos, filas)
                }
                "table-row" => {
                    let veces = at(h, "table", "number-rows-repeated")
                        .parse::<i32>()
                        .unwrap_or(1)
                        .clamp(1, 64);
                    for _ in 0..veces {
                        filas.push(h);
                    }
                }
                "table-rows" | "table-header-rows" | "table-row-group" => {
                    self.juntar(h, anchos, filas)
                }
                _ => {}
            }
        }
    }

    // ---------------------------------------------------------- presentacion

    fn presentacion(&mut self, p: &Nodo, contenido: &Nodo) -> Presentacion {
        // En una presentacion el tamano lo dan la maestra y el marco: el parrafo por defecto no lo tapa.
        self.estilos.remove(&clave("paragraph", DEFECTO));
        self.estilos.remove(&clave("text", DEFECTO));
        let paginas: Vec<&Nodo> = hijos(p, "draw", "page").collect();
        let mut ancho = 28.0f32 * 72.0 / 2.54;
        let mut alto = 15.75f32 * 72.0 / 2.54;
        if let Some(pg) = paginas.first()
            && let Some((w, h)) =
                self.tamano_de_pagina(at(pg, "draw", "master-page-name"), contenido)
        {
            ancho = w;
            alto = h;
        }
        let diapositivas = paginas.iter().map(|pg| self.diapositiva(pg)).collect();
        Presentacion {
            ancho: (ancho * 12700.0) as i64,
            alto: (alto * 12700.0) as i64,
            diapositivas,
        }
    }

    fn tamano_de_pagina(&self, maestra: &str, contenido: &Nodo) -> Option<(f32, f32)> {
        let raiz = self.estilos_xml.as_ref().unwrap_or(contenido);
        let maestras: Vec<&Nodo> = hijos(raiz, "office", "master-styles")
            .flat_map(|m| hijos(m, "style", "master-page"))
            .collect();
        let m = maestras
            .iter()
            .find(|m| at(m, "style", "name") == maestra)
            .or_else(|| maestras.first())?;
        let disposicion = at(m, "style", "page-layout-name");
        let pl = hijos(raiz, "office", "automatic-styles")
            .flat_map(|a| hijos(a, "style", "page-layout"))
            .find(|pl| at(pl, "style", "name") == disposicion)?;
        let pp = hijo(pl, "style", "page-layout-properties")?;
        Some((
            medida(at(pp, "fo", "page-width"))?,
            medida(at(pp, "fo", "page-height"))?,
        ))
    }

    fn diapositiva(&mut self, pg: &Nodo) -> Diapositiva {
        let maestra = at(pg, "draw", "master-page-name").to_string();
        let mut piezas = Vec::new();
        let fondo = self
            .resuelto("drawing-page", Some(at(pg, "draw", "style-name")))
            .relleno
            .filter(|&r| r >= 0)
            .map(|r| r as u32);
        self.formas(pg, &maestra, &mut piezas);
        let mut notas = Vec::new();
        if let Some(n) = hijo(pg, "presentation", "notes") {
            for f in hijos(n, "draw", "frame") {
                if at(f, "presentation", "class") != "notes" {
                    continue;
                }
                if let Some(caja) = hijo(f, "draw", "text-box") {
                    for b in self.bloques(caja, &Props::default(), None, 0, false) {
                        if let Bloque::Parrafo(p) = b {
                            notas.push(p.texto());
                        }
                    }
                }
            }
        }
        Diapositiva {
            piezas,
            fondo,
            notas: notas.join("\n"),
        }
    }

    fn formas(&mut self, padre: &Nodo, maestra: &str, piezas: &mut Vec<Pieza>) {
        for f in padre.elementos() {
            if f.prefijo != "draw" {
                continue;
            }
            match f.nombre.as_str() {
                "g" => self.formas(f, maestra, piezas),
                "frame" | "custom-shape" | "rect" | "ellipse" | "polygon" | "path" | "caption" => {
                    if at(f, "presentation", "placeholder") == "true" {
                        continue;
                    }
                    let Some(caja) = caja_de(f) else {
                        continue;
                    };
                    let clase = at(f, "presentation", "class");
                    let base = self.props_de_forma(f, maestra, clase);
                    if f.nombre == "frame"
                        && let Some(img) = self.imagen_de_marco(f)
                    {
                        piezas.push(Pieza::Foto { caja, imagen: img });
                        continue;
                    }
                    if let Some(t) = hijo(f, "table", "table") {
                        if let Some(tabla) = self.tabla(t, &base) {
                            piezas.push(Pieza::Tabla { caja, tabla });
                        }
                        continue;
                    }
                    let texto_de = if f.nombre == "frame" {
                        hijo(f, "draw", "text-box")
                    } else {
                        Some(f)
                    };
                    let ps: Vec<Parrafo> = match texto_de {
                        Some(t) => self
                            .bloques(t, &base, None, 0, false)
                            .into_iter()
                            .filter_map(|b| match b {
                                Bloque::Parrafo(p) => Some(p),
                                Bloque::Tabla(_) => None,
                            })
                            .collect(),
                        None => Vec::new(),
                    };
                    let relleno = if f.nombre != "frame" {
                        self.resuelto("graphic", Some(at(f, "draw", "style-name")))
                            .relleno
                            .filter(|&r| r >= 0)
                            .map(|r| r as u32)
                    } else {
                        None
                    };
                    if ps.is_empty() && relleno.is_none() {
                        continue;
                    }
                    piezas.push(Pieza::Texto(CajaDeTexto {
                        caja,
                        parrafos: ps,
                        relleno,
                        borde: None,
                        es_titulo: clase == "title",
                    }));
                }
                _ => {}
            }
        }
    }

    /// Lo que trae una forma de su estilo de presentacion (el tamano de los
    /// titulos y del cuerpo de la maestra).
    fn props_de_forma(&self, f: &Nodo, maestra: &str, clase: &str) -> Props {
        let de_maestra = match clase {
            "title" => self.resuelto("presentation", Some(&format!("{maestra}-title"))),
            "subtitle" => self.resuelto("presentation", Some(&format!("{maestra}-subtitle"))),
            "outline" => self.resuelto("presentation", Some(&format!("{maestra}-outline1"))),
            _ => Props::default(),
        };
        let propio = self.resuelto("presentation", Some(at(f, "presentation", "style-name")));
        let grafico = self.resuelto("graphic", Some(at(f, "draw", "style-name")));
        let mut r = mezclar(&mezclar(&de_maestra, &propio), &grafico);
        if r.tamano.is_none() {
            r.tamano = Some(if clase == "title" { 40.0 } else { 18.0 });
        }
        r
    }
}

fn caja_de(f: &Nodo) -> Option<Caja> {
    let x = medida(at(f, "svg", "x")).unwrap_or(0.0);
    let y = medida(at(f, "svg", "y")).unwrap_or(0.0);
    let w = medida(at(f, "svg", "width"))?;
    let h = medida(at(f, "svg", "height"))?;
    Some(Caja {
        x: (x * 12700.0) as i64,
        y: (y * 12700.0) as i64,
        ancho: ((w * 12700.0) as i64).max(1),
        alto: ((h * 12700.0) as i64).max(1),
    })
}

fn juntar_espacios(t: &str) -> String {
    let mut s = String::with_capacity(t.len());
    let mut en_blanco = false;
    for c in t.chars() {
        if c.is_whitespace() {
            if !en_blanco {
                s.push(' ');
            }
            en_blanco = true;
        } else {
            s.push(c);
            en_blanco = false;
        }
    }
    s
}

fn compactar(l: Vec<Tramo>) -> Vec<Tramo> {
    let mut r: Vec<Tramo> = Vec::new();
    for t in l {
        if let (Tramo::Texto(n), Some(Tramo::Texto(u))) = (&t, r.last_mut())
            && u.estilo == n.estilo
        {
            u.texto.push_str(&n.texto);
            continue;
        }
        r.push(t);
    }
    // Sin espacio suelto al principio del parrafo (sangrias del XML).
    let varios = r.len() > 1;
    if let Some(Tramo::Texto(t)) = r.first_mut() {
        if t.texto.trim().is_empty() && varios {
            r.remove(0);
        } else {
            t.texto = t.texto.trim_start().to_string();
        }
    }
    r
}

/// Base64 «MIME»: con saltos de linea y espacios por medio.
fn base64_mime(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let limpio: String = s.chars().filter(|c| !c.is_whitespace()).collect();
    base64::engine::general_purpose::STANDARD
        .decode(limpio.as_bytes())
        .ok()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn medidas_de_odf_en_puntos() {
        assert_eq!(medida("1in"), Some(72.0));
        assert!((medida("2.54cm").unwrap() - 72.0).abs() < 0.01);
        assert_eq!(medida("12pt"), Some(12.0));
        assert_eq!(medida("-1pc"), Some(-12.0));
        // Caso negativo: lo que no es una medida.
        assert_eq!(medida(""), None);
        assert_eq!(medida("ancho"), None);
        assert_eq!(medida("3em"), None);
        assert_eq!(juntar_espacios("a \n\t b"), "a b");
    }
}
