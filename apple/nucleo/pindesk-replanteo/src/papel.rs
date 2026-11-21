//! **Que es cada punto** por su descripcion (o su nombre): la estacion, el
//! punto atras, uno de replanteo u otro (Android 0.238, `PapelDelPunto.kt`).
//! Decide su icono en el plano y, la primera vez, la estacion y el punto
//! atras de las cuentas (el usuario los cambia a mano). El color va por el
//! codigo: los del mismo codigo, del mismo color.

use crate::puntos::Punto;
use crate::texto;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    Estacion,
    Atras,
    Replanteo,
    Otro,
}

fn limpio(s: &str) -> String {
    texto::limpio(s, |c| {
        c.is_ascii_lowercase() || c.is_ascii_digit() || c == ' '
    })
}

/// `^(palabra1|palabra2...)( ?\d.*)?$`.
fn palabra_y_numero(s: &str, palabras: &[&str]) -> bool {
    palabras.iter().any(|w| {
        let Some(resto) = s.strip_prefix(w) else {
            return false;
        };
        if resto.is_empty() {
            return true;
        }
        let resto = resto.strip_prefix(' ').unwrap_or(resto);
        resto.starts_with(|c: char| c.is_ascii_digit())
    })
}

const DE_ESTACION: &[&str] = &[
    "est",
    "esta",
    "estac",
    "estacion",
    "station",
    "stn",
    "sta",
    "setup",
    "base",
    "instrumento",
];
const DE_ATRAS: &[&str] = &[
    "bs",
    "backsight",
    "back sight",
    "atras",
    "pto atras",
    "punto atras",
    "puntoatras",
    "ptoatras",
    "ref",
    "referencia",
    "vis atras",
    "visual atras",
    "orientacion",
];
const DE_REPLANTEO: &[&str] = &[
    "replanteo",
    "replantear",
    "rep",
    "stake",
    "stakeout",
    "so",
    "sp",
    "trazo",
    "eje",
    "marca",
];

/// El papel de `p` por su descripcion; si no dice nada, por su nombre
/// (`EST-1`, `BS`).
pub fn de(p: &Punto) -> Papel {
    let d = limpio(&p.descripcion).replace("  ", " ");
    let pegada = d.replace(' ', "");
    if palabra_y_numero(&d, DE_ESTACION) || pegada.starts_with("estacion") {
        return Papel::Estacion;
    }
    if palabra_y_numero(&d, DE_ATRAS) || pegada.contains("atras") || pegada.starts_with("backsight")
    {
        return Papel::Atras;
    }
    if palabra_y_numero(&d, DE_REPLANTEO) || pegada.starts_with("replante") {
        return Papel::Replanteo;
    }
    let n = limpio(&p.nombre.replace(['-', '_'], " "));
    if d.is_empty() || d == n {
        if palabra_y_numero(&n, &["est", "estacion", "station", "stn"]) {
            return Papel::Estacion;
        }
        if palabra_y_numero(&n, &["bs", "atras", "backsight"]) {
            return Papel::Atras;
        }
    }
    Papel::Otro
}

/// La estacion de `puntos` por su descripcion (la primera), si la hay.
pub fn estacion(puntos: &[Punto]) -> Option<&Punto> {
    puntos.iter().find(|p| de(p) == Papel::Estacion)
}

/// El punto atras por su descripcion (el primero que no sea `estacion`).
pub fn atras<'a>(puntos: &'a [Punto], estacion: Option<&Punto>) -> Option<&'a Punto> {
    puntos
        .iter()
        .find(|p| Some(*p) != estacion && de(p) == Papel::Atras)
}

/// El color de una descripcion (de 0 a `n` - 1); los mismos codigos, el
/// mismo color (el `hashCode` de Java, como en el movil).
pub fn color(descripcion: &str, n: i32) -> i32 {
    let c = limpio(descripcion);
    let c = c.trim_end_matches(|x: char| x.is_ascii_digit() || x == ' ');
    if c.is_empty() || n <= 0 {
        return 0;
    }
    texto::hash_java(c).rem_euclid(n)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn p(n: &str, d: &str) -> Punto {
        Punto {
            nombre: n.into(),
            norte: 0.0,
            este: 0.0,
            cota: None,
            descripcion: d.into(),
            texto_norte: "0".into(),
            texto_este: "0".into(),
            texto_cota: None,
            linea: 1,
            tomado: false,
        }
    }

    #[test]
    fn el_papel_por_la_descripcion_o_el_nombre() {
        assert_eq!(de(&p("ST1", "EST")), Papel::Estacion);
        assert_eq!(de(&p("A", "Estación 2")), Papel::Estacion);
        assert_eq!(de(&p("REF", "BS")), Papel::Atras);
        assert_eq!(de(&p("R", "Punto atrás")), Papel::Atras);
        assert_eq!(de(&p("A1", "Replanteo")), Papel::Replanteo);
        assert_eq!(de(&p("EST-1", "")), Papel::Estacion);
        assert_eq!(de(&p("BS", "")), Papel::Atras);
        // Caso negativo: lo que no dice nada es otro.
        assert_eq!(de(&p("P7", "Borde")), Papel::Otro);
        assert_eq!(de(&p("ESTE", "")), Papel::Otro);
        let ps = [p("A1", "Replanteo"), p("ST1", "EST"), p("REF", "BS")];
        assert_eq!(estacion(&ps).map(|x| x.nombre.as_str()), Some("ST1"));
        assert_eq!(
            atras(&ps, estacion(&ps)).map(|x| x.nombre.as_str()),
            Some("REF")
        );
    }

    #[test]
    fn el_mismo_codigo_el_mismo_color() {
        assert_eq!(color("Borde 1", 8), color("borde", 8));
        assert_eq!(color("", 8), 0);
        assert!((0..8).contains(&color("Eje", 8)));
    }
}
