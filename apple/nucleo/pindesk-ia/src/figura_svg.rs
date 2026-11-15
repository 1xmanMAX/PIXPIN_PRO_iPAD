//! **`crear_figura_svg`: una figura hecha por el asistente en SVG**
//! (13-nov-2026, puerto de `ia/FiguraSvg.kt` de Android 0.213, b27d4f3b):
//! iconos, simbolos (de arquitectura, electricos, de senaletica), esquemas e
//! ilustraciones que el modelo escribe enteros en SVG y que entran al lienzo
//! como figuras editables, donde diga (`caja`) o en lo que se ve.
//!
//! Es [`crate::svg`] (el lector de `dibujar_svg`, con sus topes de bytes,
//! nodos y puntos) con tres cosas mas:
//!
//! - **Mas estricta con lo que llega**: lo que `dibujar_svg` ignora en
//!   silencio (scripts, `foreignObject`, imagenes, manejadores `on…`,
//!   `javascript:`, referencias fuera del propio SVG, DTD y entidades) aqui
//!   **se rechaza** con un motivo ([`rechazo`]), para que el modelo lo
//!   reescriba limpio: una figura que se guarda y viaja no puede llevar nada
//!   de eso.
//! - **`guardar_como`**: ademas, a «Mías» con ese nombre (como subir un SVG
//!   en la ventana de las figuras, `svg::figura_de_svg`), para volver a
//!   ponerla con `figuras_guardadas`.
//! - **`reemplazar`**: para corregirla tras mirarla (`ver_lienzo`), quita
//!   la figura anterior hecha con esta herramienta en este turno y pone la
//!   nueva, en vez de dejar dos.
//!
//! La llamada es un [`crate::herramientas::Llamada::Svg`] con su
//! [`Figura`]: se dibuja por el mismo camino que `dibujar_svg`.

use serde_json::{Map, Value, json};

use crate::herramientas::{ErrorHerramienta, Herramienta};
use crate::svg::{MAX_BYTES, MAX_FIGURAS};

pub const NOMBRE: &str = "crear_figura_svg";
/// Lo mas largo de un nombre en «Mías».
pub const MAX_NOMBRE: usize = 80;

/// Lo de `crear_figura_svg` que no es el dibujo: el SVG tal cual (para
/// «Mías»), el nombre con que guardarla y si sustituye la anterior.
#[derive(Debug, Clone, PartialEq)]
pub struct Figura {
    pub svg: String,
    pub guardar_como: Option<String>,
    pub reemplazar: bool,
}

fn mal(m: impl Into<String>) -> ErrorHerramienta {
    ErrorHerramienta::Parametro(m.into())
}

pub fn herramienta() -> Herramienta {
    Herramienta {
        nombre: NOMBRE.into(),
        descripcion: format!(
            "Crea una figura en el lienzo escribiendo un SVG completo: iconos, simbolos (de arquitectura, electricos, de \
             senaletica), esquemas o ilustraciones. Sale como figuras del lienzo, editables. Pon viewBox; solo formas \
             (path, rect, circle, ellipse, line, polyline, polygon, text, g); nada de script, image, foreignObject, \
             on...= ni enlaces fuera del SVG (se rechaza); hasta {} KB y {} figuras. «caja» [x, y, ancho, alto] en el \
             lienzo 800x600 (omitir: centrado en lo que se ve). «guardar_como» la guarda ademas en «Mias» con ese nombre \
             para reutilizarla. Mira lo dibujado con ver_lienzo y, si hay que corregir, vuelve a llamar con el SVG \
             entero corregido y «reemplazar»: true (una o dos veces como mucho).",
            MAX_BYTES / 1000,
            MAX_FIGURAS
        ),
        parametros: json!({
            "type": "object",
            "required": ["svg"],
            "properties": {
                "svg": {"type": "string", "maxLength": MAX_BYTES, "description": "el SVG entero, de <svg> a </svg>, con viewBox"},
                "caja": {"type": "array", "items": {"type": "number"}, "description": "[x, y, ancho, alto] del lienzo 800x600 donde encajarla sin deformarla; omitir para el centro de lo que se ve"},
                "guardar_como": {"type": "string", "maxLength": MAX_NOMBRE, "description": "nombre para guardarla tambien en «Mias» (omitir: solo al lienzo)"},
                "reemplazar": {"type": "boolean", "description": "true para corregir: quita la figura anterior de crear_figura_svg de este turno y pone esta"}
            }
        }),
    }
}

/// Lo que viene detras de `i` saltando espacios.
fn tras_espacios(b: &[u8], mut i: usize) -> usize {
    while i < b.len() && b[i].is_ascii_whitespace() {
        i += 1;
    }
    i
}

/// Si en `bajo` (ya en minusculas) hay una etiqueta `<nombre` (con prefijo
/// `x:` o sin el) de alguna de `nombres`.
fn hay_etiqueta(bajo: &str, nombres: &[&str]) -> bool {
    let b = bajo.as_bytes();
    for (i, _) in bajo.match_indices('<') {
        let mut j = tras_espacios(b, i + 1);
        let inicio = j;
        while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'-') {
            j += 1;
        }
        // Un prefijo de espacio de nombres: «svg:script».
        let nombre_desde = if j < b.len() && b[j] == b':' {
            let d = j + 1;
            j = d;
            while j < b.len() && (b[j].is_ascii_alphanumeric() || b[j] == b'_' || b[j] == b'-') {
                j += 1;
            }
            d
        } else {
            inicio
        };
        let nombre = &bajo[nombre_desde..j];
        if nombres.contains(&nombre) {
            return true;
        }
    }
    false
}

/// Un atributo `on…=` (un manejador de eventos).
fn hay_manejador(bajo: &str) -> bool {
    let b = bajo.as_bytes();
    for (i, _) in bajo.match_indices("on") {
        if i == 0 || !b[i - 1].is_ascii_whitespace() {
            continue;
        }
        let mut j = i + 2;
        let letras = j;
        while j < b.len() && b[j].is_ascii_alphanumeric() {
            j += 1;
        }
        if j == letras {
            continue;
        }
        let k = tras_espacios(b, j);
        if k < b.len() && b[k] == b'=' {
            return true;
        }
    }
    false
}

/// Un `href="…"` que no apunta a un `#id` del propio SVG.
fn href_de_fuera(bajo: &str) -> bool {
    let b = bajo.as_bytes();
    for (i, _) in bajo.match_indices("href") {
        let j = tras_espacios(b, i + 4);
        if j >= b.len() || b[j] != b'=' {
            continue;
        }
        let k = tras_espacios(b, j + 1);
        if k >= b.len() || (b[k] != b'"' && b[k] != b'\'') {
            continue;
        }
        let v = tras_espacios(b, k + 1);
        if v < b.len() && b[v] != b'#' && b[v] != b[k] {
            return true;
        }
    }
    false
}

/// Un `url(…)` que no apunta a un `#id` del propio SVG.
fn url_de_fuera(bajo: &str) -> bool {
    let b = bajo.as_bytes();
    for (i, _) in bajo.match_indices("url(") {
        let mut j = tras_espacios(b, i + 4);
        if j < b.len() && (b[j] == b'"' || b[j] == b'\'') {
            j = tras_espacios(b, j + 1);
        }
        if j < b.len() && b[j] != b'#' && b[j] != b')' {
            return true;
        }
    }
    false
}

/// **El motivo por el que `svg` no vale**, o `None` si se puede leer.
pub fn rechazo(svg: &str) -> Option<String> {
    if svg.len() > MAX_BYTES {
        return Some(format!("el SVG pasa de {} KB", MAX_BYTES / 1000));
    }
    let bajo = svg.to_lowercase();
    if !hay_etiqueta(&bajo, &["svg"]) {
        return Some("falta la etiqueta <svg>".into());
    }
    let motivo = if bajo.contains("<!doctype") || bajo.contains("<!entity") || {
        let b = bajo.as_bytes();
        bajo.match_indices("<!").any(|(i, _)| {
            let j = tras_espacios(b, i + 2);
            bajo[j..].starts_with("doctype") || bajo[j..].starts_with("entity")
        })
    } {
        "sin DOCTYPE ni ENTITY"
    } else if hay_etiqueta(&bajo, &["script"]) {
        "sin <script>"
    } else if hay_etiqueta(&bajo, &["foreignobject"]) {
        "sin <foreignObject>"
    } else if hay_etiqueta(
        &bajo,
        &["image", "iframe", "embed", "object", "audio", "video"],
    ) {
        "sin imagenes ni contenido incrustado"
    } else if hay_manejador(&bajo) {
        "sin manejadores on...="
    } else if bajo
        .replace(char::is_whitespace, "")
        .contains("javascript:")
    {
        "sin javascript:"
    } else if bajo.contains("@import") {
        "sin @import"
    } else if href_de_fuera(&bajo) {
        "los href solo a «#id» del mismo SVG"
    } else if url_de_fuera(&bajo) {
        "url(...) solo a «#id» del mismo SVG"
    } else {
        return None;
    };
    Some(motivo.into())
}

/// El nombre para «Mías»: sin controles ni barras, recortado.
fn nombre_limpio(n: &str) -> Option<String> {
    let limpio: String = n
        .chars()
        .map(|c| {
            if c.is_control() || c == '/' || c == '\\' {
                ' '
            } else {
                c
            }
        })
        .collect();
    let limpio: String = limpio.trim().chars().take(MAX_NOMBRE).collect();
    let limpio = limpio.trim().to_string();
    (!limpio.is_empty()).then_some(limpio)
}

/// **Valida la llamada**: el SVG limpio y leido (`svg::validar`), con lo de
/// guardar y reemplazar.
pub fn validar(
    args: &Map<String, Value>,
    avisos: &mut Vec<String>,
) -> Result<crate::svg::Svg, ErrorHerramienta> {
    let svg = match args.get("svg") {
        Some(Value::String(s)) => s.clone(),
        _ => return Err(mal("falta «svg» (la figura en SVG, de <svg> a </svg>)")),
    };
    if let Some(m) = rechazo(&svg) {
        return Err(mal(format!(
            "SVG rechazado: {m}. Escribelo de nuevo solo con formas"
        )));
    }
    let guardar_como = match args.get("guardar_como") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => nombre_limpio(s),
        Some(_) => return Err(mal("«guardar_como» tiene que ser un texto")),
    };
    let reemplazar = match args.get("reemplazar") {
        Some(Value::Bool(b)) => *b,
        Some(Value::String(s)) => s.trim() == "true",
        _ => false,
    };
    // Solo lo que entiende el lector de siempre: svg y caja (el trazo, liso).
    let para_svg: Map<String, Value> = args
        .iter()
        .filter(|(k, _)| *k == "svg" || *k == "caja")
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    let mut dibujo = crate::svg::validar(&para_svg, avisos)?;
    if dibujo.piezas.is_empty() {
        return Err(mal("el SVG no tiene ninguna forma que dibujar"));
    }
    dibujo.figura = Some(Figura {
        svg,
        guardar_como,
        reemplazar,
    });
    Ok(dibujo)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::herramientas::{Llamada, catalogo};
    use crate::motor::LlamadaCruda;

    const PUERTA: &str = "<svg viewBox='0 0 100 100'><rect x='10' y='10' width='80' height='8' fill='#333'/><path d='M10 18 A72 72 0 0 1 82 90' fill='none' stroke='#333' stroke-width='2'/><line x1='10' y1='18' x2='10' y2='90' stroke='#333'/></svg>";

    fn cruda(args: Value) -> LlamadaCruda {
        LlamadaCruda {
            id: "1".into(),
            nombre: NOMBRE.into(),
            argumentos: args.to_string(),
        }
    }

    #[test]
    fn esta_en_el_catalogo_y_lo_sucio_se_rechaza_con_su_motivo() {
        assert!(catalogo().iter().any(|h| h.nombre == NOMBRE));
        let malos = [
            "<svg viewBox='0 0 10 10'><script>alert(1)</script><rect width='5' height='5'/></svg>",
            "<svg viewBox='0 0 10 10'><rect width='5' height='5' onload='x()'/></svg>",
            "<svg viewBox='0 0 10 10'><image href='http://malo.example/x.png' width='5' height='5'/></svg>",
            "<svg viewBox='0 0 10 10'><use href='http://malo.example/a.svg#b'/></svg>",
            "<svg viewBox='0 0 10 10'><rect width='5' height='5' fill='url(http://malo.example/p)'/></svg>",
            "<!DOCTYPE svg [<!ENTITY a 'x'>]><svg viewBox='0 0 10 10'><text>&a;</text></svg>",
            "<svg viewBox='0 0 10 10'><foreignObject><div/></foreignObject></svg>",
            "<svg viewBox='0 0 10 10'><a href='javascript:x()'><rect width='5' height='5'/></a></svg>",
            "<svg viewBox='0 0 10 10'><svg:script/></svg>",
            "<rect width='5' height='5'/>",
        ];
        for m in malos {
            assert!(rechazo(m).is_some(), "tenia que rechazarse: {m}");
            assert!(
                crate::herramientas::validar(&cruda(json!({"svg": m})), &catalogo()).is_err(),
                "paso: {m}"
            );
        }
        let enorme = format!(
            "<svg viewBox='0 0 10 10'>{}</svg>",
            "<rect width='5' height='5'/>".repeat(10_000)
        );
        assert!(rechazo(&enorme).is_some());
        // Lo propio si: un degradado, un `use` a su #id y un texto con «on».
        assert_eq!(
            rechazo(
                "<svg viewBox='0 0 10 10'><defs><linearGradient id='g'/></defs><rect id='r' fill='url(#g)' width='5' height='5'/><use href='#r'/><text>one</text></svg>"
            ),
            None
        );
    }

    #[test]
    fn la_llamada_lleva_el_svg_el_nombre_y_si_reemplaza() {
        let v = crate::herramientas::validar(
            &cruda(json!({"svg": PUERTA, "guardar_como": "Puerta/90\n", "reemplazar": true})),
            &catalogo(),
        )
        .unwrap();
        assert_eq!(v.llamada.nombre(), NOMBRE);
        assert!(v.llamada.dibuja());
        let Llamada::Svg(s) = &v.llamada else {
            panic!("no es un SVG")
        };
        let f = s.figura.as_ref().unwrap();
        assert_eq!(f.guardar_como.as_deref(), Some("Puerta 90"));
        assert!(f.reemplazar);
        assert_eq!(f.svg, PUERTA);
        assert!(!s.piezas.is_empty());
        // Caso negativo: dibujar_svg no lleva figura.
        let d = crate::herramientas::validar(
            &LlamadaCruda {
                id: "2".into(),
                nombre: crate::svg::NOMBRE.into(),
                argumentos: json!({"svg": PUERTA}).to_string(),
            },
            &catalogo(),
        )
        .unwrap();
        assert_eq!(d.llamada.nombre(), crate::svg::NOMBRE);
        // Un SVG sin formas no sirve.
        assert!(
            crate::herramientas::validar(
                &cruda(json!({"svg": "<svg viewBox='0 0 10 10'><g/></svg>"})),
                &catalogo()
            )
            .is_err()
        );
    }
}
