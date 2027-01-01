//! **Lo que se escribe, como se dice.** El motor ya lee numeros, dinero, fechas
//! y horas; aqui va lo que no sabe y la IA escribe a menudo en una obra:
//! `f'c = 210 kg/cm²`, `km 102+350`, `5/8"`, `capítulo IV`, `plano_v2.dwg`,
//! siglas que se deletrean y las marcas de formato.
//!
//! Cada letra del texto nuevo recuerda de donde salio, para poder senalar en el
//! original la palabra que suena.

use regex::{Captures, Regex};
use std::sync::OnceLock;

pub struct Preparado {
    pub texto: String,
    /// Por cada byte de `texto`, el trozo del original del que sale.
    de: Vec<(u32, u32)>,
}

impl Preparado {
    fn nuevo(t: &str) -> Self {
        let mut de = Vec::with_capacity(t.len());
        for (i, c) in t.char_indices() {
            let fin = (i + c.len_utf8()) as u32;
            de.extend(std::iter::repeat_n((i as u32, fin), c.len_utf8()));
        }
        Preparado { texto: t.into(), de }
    }

    /// El trozo del original al que corresponde `ini..fin`.
    pub fn origen(&self, ini: usize, fin: usize) -> Option<(usize, usize)> {
        let t = self.de.get(ini..fin.min(self.de.len())).filter(|t| !t.is_empty())?;
        Some((t.iter().map(|x| x.0).min()? as usize, t.iter().map(|x| x.1).max()? as usize))
    }

    fn cambiar(&mut self, re: &Regex, mut por: impl FnMut(&Captures) -> Option<String>) {
        let mut t = String::with_capacity(self.texto.len());
        let mut de = Vec::with_capacity(self.de.len());
        let mut ultimo = 0;
        let mut alguno = false;
        for c in re.captures_iter(&self.texto) {
            let Some(nuevo) = por(&c) else { continue };
            let m = c.get(0).unwrap();
            t.push_str(&self.texto[ultimo..m.start()]);
            de.extend_from_slice(&self.de[ultimo..m.start()]);
            let o = self.origen(m.start(), m.end()).map_or((0, 0), |(a, b)| (a as u32, b as u32));
            de.extend(std::iter::repeat_n(o, nuevo.len()));
            t.push_str(&nuevo);
            ultimo = m.end();
            alguno = true;
        }
        if alguno {
            t.push_str(&self.texto[ultimo..]);
            de.extend_from_slice(&self.de[ultimo..]);
            (self.texto, self.de) = (t, de);
        }
    }
}

macro_rules! re {
    ($r:expr) => {{
        static R: OnceLock<Regex> = OnceLock::new();
        R.get_or_init(|| Regex::new($r).unwrap())
    }};
}

const LETRAS: [(char, &str); 27] = [
    ('a', "a"), ('b', "be"), ('c', "ce"), ('d', "de"), ('e', "e"), ('f', "efe"), ('g', "ge"), ('h', "hache"), ('i', "i"), ('j', "jota"),
    ('k', "ka"), ('l', "ele"), ('m', "eme"), ('n', "ene"), ('ñ', "eñe"), ('o', "o"), ('p', "pe"), ('q', "cu"), ('r', "erre"), ('s', "ese"),
    ('t', "te"), ('u', "u"), ('v', "uve"), ('w', "doble uve"), ('x', "equis"), ('y', "ye"), ('z', "zeta"),
];

fn deletrear(s: &str) -> String {
    s.to_lowercase().chars().map(|c| LETRAS.iter().find(|l| l.0 == c).map_or(String::new(), |l| l.1.into())).collect::<Vec<_>>().join(" ")
}

/// Si una sigla se lee como palabra («SUNAT», «BIM») o letra a letra («IGV»).
fn se_lee(s: &str) -> bool {
    let v: Vec<char> = s.to_lowercase().chars().collect();
    let vocal = |c: char| "aeiouáéíóú".contains(c);
    if v.len() < 3 || !v.iter().any(|&c| vocal(c)) {
        return false;
    }
    let mut i = 0;
    while i < v.len() {
        let j = (i..v.len()).find(|&j| vocal(v[j])).unwrap_or(v.len());
        let grupo: String = v[i..j].iter().collect();
        let junto = |g: &str| matches!(g, "bl" | "br" | "cl" | "cr" | "dr" | "fl" | "fr" | "gl" | "gr" | "pl" | "pr" | "tr" | "ch" | "ll");
        let bien = match grupo.chars().count() {
            0 | 1 => true,
            _ if j == v.len() => false,
            2 => i > 0 || junto(&grupo),
            _ => false,
        };
        if !bien {
            return false;
        }
        i = (j..v.len()).find(|&j| !vocal(v[j])).unwrap_or(v.len());
    }
    true
}

fn romano(s: &str) -> Option<u32> {
    let v: Vec<u32> = s
        .chars()
        .map(|c| match c {
            'I' => 1,
            'V' => 5,
            'X' => 10,
            'L' => 50,
            'C' => 100,
            _ => 0,
        })
        .collect();
    let n: i64 = v.iter().enumerate().map(|(i, &x)| if v.get(i + 1).is_some_and(|&y| y > x) { -(x as i64) } else { x as i64 }).sum();
    (n > 0 && !v.contains(&0)).then_some(n as u32)
}

fn unidad(u: &str) -> Option<&'static str> {
    Some(match u.replace('²', "2").replace('³', "3").replace('·', "-").replace('*', "-").as_str() {
        "kg/cm2" => "kilogramos por centímetro cuadrado",
        "kg/m2" => "kilogramos por metro cuadrado",
        "kg/m3" => "kilogramos por metro cúbico",
        "kg/m" => "kilogramos por metro",
        "kgf" => "kilogramos fuerza",
        "t/m2" | "tn/m2" => "toneladas por metro cuadrado",
        "t/m3" | "tn/m3" => "toneladas por metro cúbico",
        "t/m" | "tn/m" => "toneladas por metro",
        "t-m" | "tn-m" => "toneladas metro",
        "t" | "tn" | "ton" => "toneladas",
        "kN" => "kilonewtons",
        "kN/m" => "kilonewtons por metro",
        "kN/m2" => "kilonewtons por metro cuadrado",
        "kN/m3" => "kilonewtons por metro cúbico",
        "kN-m" => "kilonewtons metro",
        "N/mm2" => "newtons por milímetro cuadrado",
        "MPa" => "megapascales",
        "GPa" => "gigapascales",
        "kPa" => "kilopascales",
        "m/s" => "metros por segundo",
        "m3/s" => "metros cúbicos por segundo",
        "L/s" | "l/s" => "litros por segundo",
        "cm2" => "centímetros cuadrados",
        "cm3" => "centímetros cúbicos",
        "mm2" => "milímetros cuadrados",
        "m2" => "metros cuadrados",
        "m3" => "metros cúbicos",
        "ha" => "hectáreas",
        "HP" | "hp" => "caballos",
        _ => return None,
    })
}

/// Las pulgadas de las varillas: «5/8» → «cinco octavos».
fn fraccion(a: &str, b: &str) -> Option<String> {
    if (a, b) == ("1", "2") {
        return Some("media".into());
    }
    let de = match b {
        "4" => "cuarto",
        "8" => "octavo",
        "16" => "dieciseisavo",
        _ => return None,
    };
    Some(if a == "1" { format!("un {de}") } else { format!("{a} {de}s") })
}

fn formato(p: &mut Preparado) {
    // Un enlace con nombre, su nombre.
    p.cambiar(re!(r"\[([^\]\n]+)\]\((?:https?|mailto)[^)\s]*\)"), |c| Some(c[1].into()));
    p.cambiar(re!(r"(?m)^[ \t]*(?:#{1,6}[ \t]+|>[ \t]?|[-*•][ \t]+(?:\[[ xX]\][ \t]+)?)"), |_| Some(String::new()));
    p.cambiar(re!(r"\*\*|__|`+|~~"), |_| Some(String::new()));
    p.cambiar(re!(r"(^|[\s(¿¡])\*([^*\n]+)\*"), |c| Some(format!("{}{}", &c[1], &c[2])));
    p.cambiar(re!(r"\s*(?:→|⇒|=>|->)\s*"), |_| Some(", ".into()));
    p.cambiar(re!(r"(?m)^[ \t]*\|?[ \t:|-]{3,}\|?[ \t]*$"), |_| Some(String::new()));
    p.cambiar(re!(r"[ \t]*\|[ \t]*"), |_| Some(", ".into()));
}

fn espanol(p: &mut Preparado) {
    p.cambiar(re!(r"S/\.\s?"), |_| Some("S/ ".into()));
    p.cambiar(re!(r"(\d)\s?m\s?\.?\s?s\.?\s?n\.?\s?m\b\.?"), |c| Some(format!("{} metros sobre el nivel del mar", &c[1])));
    p.cambiar(re!(r"\b(?:f|F)\s?['’´]\s?c\b"), |_| Some("efe prima ce".into()));
    p.cambiar(re!(r"\b(?:f|F)\s?['’´]?\s?y\b"), |_| Some("efe ye".into()));
    p.cambiar(re!(r"(\d+)°\s?(\d+)['’′]\s?(\d+(?:[.,]\d+)?)(?:[\x22”″]|'')"), |c| Some(format!("{} grados, {} minutos, {} segundos", &c[1], &c[2].trim_start_matches('0'), &c[3].trim_start_matches('0'))));
    p.cambiar(re!(r"(?:(\d+)\s+)?(\d{1,2})/(\d{1,2})\s?(?:[\x22”″]|'')"), |c| {
        let f = fraccion(&c[2], &c[3])?;
        Some(match c.get(1) {
            Some(n) if &c[2] == "1" && &c[3] == "2" => format!("{} pulgadas y media", n.as_str()),
            Some(n) => format!("{} pulgadas y {f}", n.as_str()),
            None => if f == "media" { "media pulgada".into() } else { format!("{f} de pulgada") },
        })
    });
    p.cambiar(re!(r"(\d)\s?(?:[\x22”″]|'')([\s,.;:)]|$)"), |c| Some(format!("{} pulgadas{}", &c[1], &c[2])));
    p.cambiar(re!(r"(?:^|(\s))@\s*(\d)"), |c| Some(format!(" cada {}", &c[2])));
    p.cambiar(re!(r"[Øø∅Φφ]\s?(\d)"), |c| Some(format!("diámetro {}", &c[1])));
    p.cambiar(re!(r"(\d\s?(?:mm|cm|m|km|[”″\x22])?)\s?[x×X]\s?(\d)"), |c| Some(format!("{} por {}", c[1].trim_end(), &c[2])));
    p.cambiar(re!(r"(\d)\s?([A-Za-z][A-Za-z]{0,3}[²³23]?(?:[/·*-][A-Za-z]{1,3}[²³23]?)?)(^|[^\w²³/·]|$)"), |c| Some(format!("{} {}{}", &c[1], unidad(&c[2])?, &c[3])));
    p.cambiar(re!(r"(?i)\bkm\s?(\d+)\s?\+\s?(\d+)"), |c| Some(format!("kilómetro {} más {}", &c[1], &c[2])));
    p.cambiar(re!(r"(?i)\b(el|del|al|en)\s+km\s(\d)"), |c| Some(format!("{} kilómetro {}", &c[1], &c[2])));
    p.cambiar(re!(r"(\d)\+(\d)"), |c| Some(format!("{} más {}", &c[1], &c[2])));
    p.cambiar(re!(r"\b[Nn](?:°|º|\.º|\.°|ro\.|\.o)\s?(\d)"), |c| Some(format!("número {}", &c[1])));
    p.cambiar(re!(r"√\s?"), |_| Some("raíz de ".into()));
    p.cambiar(re!(r"π"), |_| Some("pi".into()));
    p.cambiar(
        re!(r"(?i)\b(cap[ií]tulo|cap\.|siglo|fase|tomo|t[ií]tulo|parte|secci[oó]n|anexo|etapa|nivel|zona|volumen|libro|acto|tipo|grupo|unidad|art[ií]culo|apartado|clase|regi[oó]n|luis|felipe|carlos|alfonso|fernando|enrique|pablo|benedicto|p[ií]o)\s+([IVXLC]+)\b"),
        |c| {
            let n = romano(&c[2]).filter(|_| c[2].chars().all(char::is_uppercase))?;
            Some(format!("{} {n}", &c[1]))
        },
    );
    p.cambiar(re!(r"\b([A-Z]{1,3})-(\d+)\b"), |c| Some(format!("{} {}", if se_lee(&c[1]) { c[1].to_string() } else { deletrear(&c[1]) }, &c[2])));
    p.cambiar(re!(r"(?i)\b(ejes?|punto|bloque|tipo|zona|aula|secci[oó]n|grupo|plan|opci[oó]n|nave|torre|lote|manzana|viga|columna|letra|vitamina)\s+([B-DF-HJ-NP-TV-XZ])\b"), |c| {
        c[2].chars().all(char::is_uppercase).then(|| format!("{} {}", &c[1], deletrear(&c[2])))
    });
    // Un fichero: «plano_v2.dwg».
    p.cambiar(re!(r"([\w-]+)\.(dwg|dxf|pdf|ifc|csv|xlsx|docx|pptx|xls|doc|ppt|txt|jpg|png|html|zip|rvt|kml|kmz|mp3|mp4)\b"), |c| {
        let ext = if matches!(&c[2], "doc" | "zip") { c[2].to_string() } else { deletrear(c[2].trim_end_matches(char::is_numeric)) };
        let num = c[2].chars().filter(char::is_ascii_digit).collect::<String>();
        let nombre = re!(r"([a-záéíóúñ])(\d)").replace_all(&c[1].replace(['_', '-'], " "), "$1 $2").into_owned();
        Some(format!("{nombre} punto {ext}{}{num}", if num.is_empty() { "" } else { " " }))
    });
    p.cambiar(re!(r"\b[A-ZÑ]{2,5}\b"), |c| (!se_lee(&c[0]) && romano(&c[0]).is_none()).then(|| deletrear(&c[0])));
}

pub fn preparar(texto: &str, idioma: &str) -> Preparado {
    let mut p = Preparado::nuevo(texto);
    formato(&mut p);
    match idioma {
        "es" => espanol(&mut p),
        "en" => p.cambiar(re!(r"\bf\s?['’´]\s?c\b"), |_| Some("F prime C".into())),
        _ => {}
    }
    p
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lo_de_la_obra_se_dice() {
        for (a, b) in [
            ("f'c = 210 kg/cm²", "efe prima ce = 210 kilogramos por centímetro cuadrado"),
            ("6 varillas de 5/8\" @ 20 cm", "6 varillas de 5 octavos de pulgada cada 20 cm"),
            ("un tubo de 2 1/2\" y otro de 4\".", "un tubo de 2 pulgadas y media y otro de 4 pulgadas."),
            ("en el km 102+350.", "en el kilómetro 102 más 350."),
            ("El capítulo IV y el siglo XXI, no el CIVIL", "El capítulo 4 y el siglo 21, no el CIVIL"),
            ("un 18 % de IGV en el PDF de la SUNAT", "un 18 % de i ge uve en el pe de efe de la SUNAT"),
            ("el eje B y la viga V-12", "el eje be y la viga uve 12"),
            ("**Ojo:** usa `plano_v2.dwg`", "Ojo: usa plano v 2 punto de doble uve ge"),
            ("# Plan\n- Uno\n- Dos", "Plan\nUno\nDos"),
            ("3,812.408 m s. n. m.", "3,812.408 metros sobre el nivel del mar"),
            ("0.30 x 0.60 m, 36.5 m², 3 t y 5 kN·m", "0.30 por 0.60 m, 36.5 metros cuadrados, 3 toneladas y 5 kilonewtons metro"),
            ("S/. 1,200 y N° 5, Ø12 mm", "S/ 1,200 y número 5, diámetro 12 mm"),
            ("12°03'45\" S", "12 grados, 3 minutos, 45 segundos S"),
            ("mide 4.25 m y pesa 3 kg", "mide 4.25 m y pesa 3 kg"),
            ("La IA lee 2 a 3 tareas", "La i a lee 2 a 3 tareas"),
        ] {
            assert_eq!(preparar(a, "es").texto, b);
        }
    }

    #[test]
    fn cada_palabra_sabe_de_donde_sale() {
        let t = "Con **f'c** = 210 kg/cm² y más";
        let p = preparar(t, "es");
        let de = |x: &str| {
            let i = p.texto.find(x).unwrap();
            p.origen(i, i + x.len()).map(|(a, b)| t[a..b].trim())
        };
        assert_eq!(de("efe prima"), Some("f'c"));
        assert_eq!(de("centímetro"), Some("0 kg/cm²"));
        assert_eq!(de("más"), Some("más"));
    }
}
