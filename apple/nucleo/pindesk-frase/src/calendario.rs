//! **La fecha y la hora de ahora, para navegar** (Android 0.222,
//! `agente/web/Calendario.kt`, 14-nov-2026; el dueno: «busca un billete de
//! avion para mañana a las 5:40»).
//!
//! «mañana», «el viernes», «dentro de 3 dias», «el 20/11», «2026-12-01» o «a
//! las 5:40 de la tarde» se convierten en un dia y una hora de verdad **en
//! codigo** (la guia de TypeSafe: Jev lee las fechas como texto; la
//! aritmetica, en codigo). El navegador del agente (`pindesk-navegar`) lo
//! usa para el encargo y para ordenar las fichas por la hora pedida; y las
//! fechas del agente ([`crate::fechas::interpretar`]) lo reusan para las
//! fechas con numeros que no entienden solas (Android `670b0811`), como
//! «tomorrow at 9:30» o «20/11 at 17:40».
//!
//! Lo que cambia respecto a [`crate::fechas`]: esto es **tolerante** (saca la
//! fecha de una frase cualquiera, «un vuelo a Barcelona el viernes») y
//! entiende tambien ingles; una hora sin «de la tarde» ni «am/pm» queda
//! **ambigua**, con su otra lectura ([`Momento::otra_hora`]). Sin reloj
//! propio: quien llama da el «ahora» local.

use crate::fechas::{self, dia_de_la_semana, dias_de, existe, fecha_de, normalizar};

/// Lo que se saco de lo dicho.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Momento {
    /// El dia (dias desde 1970-01-01, como [`fechas::Momento::dia`]).
    pub dia: Option<i64>,
    /// La hora, en minutos desde medianoche.
    pub minuto: Option<u32>,
    /// La hora podia ser de mañana o de tarde («a las 5:40»).
    pub hora_ambigua: bool,
    /// **Toda la frase era la fecha** (con sus palabras de relleno): lo que
    /// pide [`crate::fechas::interpretar`] para reusarlo sin dejar de ser
    /// estricto.
    pub entero: bool,
}

impl Momento {
    /// La otra lectura de una hora ambigua («5:40» → 17:40), o `None`.
    pub fn otra_hora(&self) -> Option<u32> {
        self.minuto
            .filter(|m| self.hora_ambigua && *m < 12 * 60)
            .map(|m| m + 12 * 60)
    }

    /// La fecha en ISO («2026-11-15»), si la hay.
    pub fn fecha_iso(&self) -> Option<String> {
        self.dia.map(iso)
    }

    /// La hora como «17:40», si la hay.
    pub fn hora_texto(&self) -> Option<String> {
        self.minuto.map(hhmm)
    }
}

const MESES_CORTOS: [&str; 12] = [
    "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sep", "oct", "nov", "dic",
];
const MESES: [&str; 12] = [
    "enero",
    "febrero",
    "marzo",
    "abril",
    "mayo",
    "junio",
    "julio",
    "agosto",
    "septiembre",
    "octubre",
    "noviembre",
    "diciembre",
];
const DIAS_ES: [&str; 7] = [
    "lunes",
    "martes",
    "miercoles",
    "jueves",
    "viernes",
    "sabado",
    "domingo",
];
const DIAS_EN: [&str; 7] = [
    "monday",
    "tuesday",
    "wednesday",
    "thursday",
    "friday",
    "saturday",
    "sunday",
];
const DIAS_CON_TILDE: [&str; 7] = [
    "lunes",
    "martes",
    "miércoles",
    "jueves",
    "viernes",
    "sábado",
    "domingo",
];

/// Una fecha en corto y sin dudas: «15-nov-2026».
pub fn fecha_corta(dia: i64) -> String {
    let (y, m, d) = fecha_de(dia);
    format!("{d}-{}-{y}", MESES_CORTOS[(m - 1) as usize])
}

/// La fecha en ISO: «2026-11-15».
pub fn iso(dia: i64) -> String {
    let (y, m, d) = fecha_de(dia);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Una hora como «17:40».
pub fn hhmm(minuto: u32) -> String {
    format!("{:02}:{:02}", minuto / 60, minuto % 60)
}

/// **La linea de ahora** para el modelo: «Ahora: sábado 14-nov-2026, 10:32
/// (Europe/Madrid)». `zona`: el nombre de la zona horaria (vacio, sin
/// parentesis).
pub fn linea_de_ahora(ahora: fechas::Momento, zona: &str) -> String {
    let dia = DIAS_CON_TILDE[dia_de_la_semana(ahora.dia) as usize];
    let mut s = format!(
        "Ahora: {dia} {}, {}",
        fecha_corta(ahora.dia),
        hhmm(ahora.minuto)
    );
    if !zona.trim().is_empty() {
        s.push_str(&format!(" ({})", zona.trim()));
    }
    s
}

/// Las palabras que no cambian nada (para [`Momento::entero`]).
fn relleno(p: &str) -> bool {
    matches!(
        p,
        "el" | "la"
            | "las"
            | "los"
            | "de"
            | "del"
            | "a"
            | "al"
            | "para"
            | "en"
            | "y"
            | "the"
            | "on"
            | "at"
            | "in"
            | "for"
            | "this"
            | "sobre"
            | "hacia"
            | "este"
            | "esta"
            | "dia"
    )
}

/// Los trozos de la frase, en minusculas y sin tildes. Se quedan dentro de
/// un trozo `:`, `/`, `.` y `-` entre cifras («17:40», «20/11», «2026-12-01»);
/// «5:40pm» y «5pm» se parten («5:40», «pm»), y «p.m.» es «pm».
fn trozos(texto: &str) -> Vec<String> {
    let t = normalizar(texto);
    let mut v: Vec<String> = Vec::new();
    for crudo in t.split(|c: char| {
        c.is_whitespace()
            || matches!(
                c,
                ',' | ';' | '(' | ')' | '¿' | '?' | '¡' | '!' | '«' | '»' | '"'
            )
    }) {
        let p = crudo.trim_matches(|c: char| !c.is_alphanumeric());
        if p.is_empty() {
            continue;
        }
        match p {
            "p.m" | "p.m." => {
                v.push("pm".into());
                continue;
            }
            "a.m" | "a.m." => {
                v.push("am".into());
                continue;
            }
            _ => {}
        }
        // «5:40pm», «5pm», «17h40»: la cifra y su marca.
        if let Some(n) = p.strip_suffix("pm").or_else(|| p.strip_suffix("am"))
            && !n.is_empty()
            && n.chars()
                .all(|c| c.is_ascii_digit() || c == ':' || c == '.')
        {
            v.push(n.to_string());
            v.push(p[n.len()..].to_string());
            continue;
        }
        v.push(p.to_string());
    }
    v
}

/// Una hora escrita «17:40», «5:40», «17h40» (y «5.40» solo si `con_punto`):
/// (hora, minuto).
fn hora_de(p: &str, con_punto: bool) -> Option<(u32, u32)> {
    let sep = p
        .find([':', 'h'])
        .or_else(|| con_punto.then(|| p.find('.')).flatten())?;
    let (h, m) = (&p[..sep], &p[sep + 1..]);
    if h.is_empty() || h.len() > 2 || m.len() != 2 {
        return None;
    }
    let h: u32 = h.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    (h < 24 && m < 60).then_some((h, m))
}

/// «2026-12-01»: (año, mes, dia).
fn iso_de(p: &str) -> Option<(i64, i64, i64)> {
    let n: Vec<&str> = p.split('-').collect();
    if n.len() != 3 || n[0].len() != 4 || !n[0].starts_with("20") {
        return None;
    }
    let (y, m, d) = (n[0].parse().ok()?, n[1].parse().ok()?, n[2].parse().ok()?);
    existe(y, m, d).then_some((y, m, d))
}

/// «20/11», «20-11-2026», «20.11.26»: (dia, mes, año si lo lleva).
fn barras_de(p: &str) -> Option<(i64, i64, Option<i64>)> {
    let sep = p.find(['/', '.', '-'])?;
    let c = p.as_bytes()[sep] as char;
    let n: Vec<&str> = p.split(c).collect();
    let num = |s: &str| {
        (!s.is_empty() && s.len() <= 2)
            .then(|| s.parse::<i64>().ok())
            .flatten()
    };
    match n.as_slice() {
        [d, m] => Some((num(d)?, num(m)?, None)),
        [d, m, y] if (2..=4).contains(&y.len()) => Some((num(d)?, num(m)?, Some(y.parse().ok()?))),
        _ => None,
    }
}

/// Un dia y un mes sin año: este año, o el que viene si ya paso.
fn con_anio(hoy: i64, mes: i64, dia: i64, anio: Option<i64>) -> Option<i64> {
    if !(1..=12).contains(&mes) || !(1..=31).contains(&dia) {
        return None;
    }
    let este = fecha_de(hoy).0;
    let a = match anio {
        None => este,
        Some(a) if a < 100 => 2000 + a,
        Some(a) => a,
    };
    if !existe(a, mes, dia) {
        return None;
    }
    let d = dias_de(a, mes, dia);
    if anio.is_none() && d < hoy {
        let siguiente = a + 1;
        return existe(siguiente, mes, dia).then(|| dias_de(siguiente, mes, dia));
    }
    Some(d)
}

/// La frase partida, con lo que ya se uso de ella.
struct Frase {
    p: Vec<String>,
    usado: Vec<bool>,
}

impl Frase {
    fn nueva(texto: &str) -> Frase {
        let p = trozos(texto);
        let usado = vec![false; p.len()];
        Frase { p, usado }
    }

    fn get(&self, i: usize) -> Option<&str> {
        self.p.get(i).map(String::as_str)
    }

    /// Donde empieza la secuencia `s` (sin usar), o `None`.
    fn buscar(&self, s: &[&str]) -> Option<usize> {
        if s.is_empty() || self.p.len() < s.len() {
            return None;
        }
        (0..=self.p.len() - s.len()).find(|&i| {
            s.iter()
                .enumerate()
                .all(|(k, x)| self.p[i + k] == *x && !self.usado[i + k])
        })
    }

    /// Busca y marca la primera de `frases` que este.
    fn tomar(&mut self, frases: &[&[&str]]) -> bool {
        for f in frases {
            if let Some(i) = self.buscar(f) {
                for k in 0..f.len() {
                    self.usado[i + k] = true;
                }
                return true;
            }
        }
        false
    }

    /// Si esta alguna de `frases` (sin marcarla).
    fn hay(&self, frases: &[&[&str]]) -> bool {
        frases.iter().any(|f| self.buscar(f).is_some())
    }

    fn marcar(&mut self, i: usize) {
        if let Some(u) = self.usado.get_mut(i) {
            *u = true;
        }
    }

    fn entera(&self) -> bool {
        !self.p.is_empty()
            && self
                .p
                .iter()
                .zip(&self.usado)
                .all(|(p, u)| *u || relleno(p))
    }
}

const TARDE: &[&[&str]] = &[
    &["de", "la", "tarde"],
    &["de", "la", "noche"],
    &["por", "la", "tarde"],
    &["por", "la", "noche"],
    &["esta", "tarde"],
    &["esta", "noche"],
    &["pm"],
    &["evening"],
    &["tonight"],
    &["in", "the", "afternoon"],
    &["in", "the", "evening"],
];
const TEMPRANO: &[&[&str]] = &[
    &["de", "la", "manana"],
    &["por", "la", "manana"],
    &["de", "la", "madrugada"],
    &["am"],
    &["in", "the", "morning"],
    &["morning"],
];

/// **Lo que se dijo**, resuelto contra `ahora` (el momento local de ahora).
pub fn resolver(texto: &str, ahora: fechas::Momento) -> Momento {
    let mut f = Frase::nueva(texto);
    let hoy = ahora.dia;

    // --- La hora, primero: asi «20/11 a las 9:30» no se confunde.
    let tarde = f.hay(TARDE);
    let temprano = f.hay(TEMPRANO);
    let mut minuto = None;
    let mut ambigua = false;
    for i in 0..f.p.len() {
        // «5.40» es hora solo con su marca o tras «a las» / «at».
        let marca: Option<&'static str> = match f.get(i + 1) {
            Some("am") => Some("am"),
            Some("pm") => Some("pm"),
            _ => None,
        };
        let tras_las = i >= 1 && matches!(f.get(i - 1), Some("las" | "at"));
        let Some((mut h, m)) = hora_de(&f.p[i], marca.is_some() || tras_las) else {
            continue;
        };
        f.marcar(i);
        let es_tarde = marca == Some("pm") || (marca.is_none() && tarde);
        let es_temprano = marca == Some("am") || (marca.is_none() && temprano);
        if es_tarde && h < 12 {
            h += 12;
        }
        if marca == Some("am") && h == 12 {
            h = 0;
        }
        if marca.is_some() {
            f.marcar(i + 1);
        }
        ambigua = !es_tarde && !es_temprano && (1..=11).contains(&h);
        minuto = Some(h * 60 + m);
        break;
    }
    if minuto.is_none() {
        // «a las 5», «at 5 pm» (sin minutos).
        for i in 0..f.p.len() {
            let es_a_las = i >= 1 && f.p[i] == "las" && f.p[i - 1] == "a";
            let es_at = f.p[i] == "at";
            if !(es_a_las || es_at) {
                continue;
            }
            let Some(n) = f
                .get(i + 1)
                .filter(|n| n.len() <= 2)
                .and_then(|n| n.parse::<u32>().ok())
            else {
                continue;
            };
            if n > 23 {
                continue;
            }
            let marca: Option<&'static str> = match f.get(i + 2) {
                Some("am") => Some("am"),
                Some("pm") => Some("pm"),
                _ => None,
            };
            let es_tarde = marca == Some("pm") || tarde;
            let mut h = n;
            if es_tarde && h < 12 {
                h += 12;
            }
            if marca == Some("am") && h == 12 {
                h = 0;
            }
            f.marcar(i);
            f.marcar(i + 1);
            if es_a_las {
                f.marcar(i - 1);
            }
            if marca.is_some() {
                f.marcar(i + 2);
            }
            ambigua = !es_tarde && !temprano && (1..=11).contains(&h);
            minuto = Some(h * 60);
            break;
        }
    }
    if minuto.is_some() {
        // Las franjas ya contaron: forman parte de la hora.
        f.tomar(TARDE);
        f.tomar(TEMPRANO);
    }

    // --- El dia, en el orden de Android.
    let mut dia = None;
    if f.tomar(&[&["pasado", "manana"], &["day", "after", "tomorrow"]]) {
        dia = Some(hoy + 2);
    }
    if dia.is_none() {
        // «mañana» como dia, no «por la mañana» ni «de la mañana».
        let i = (0..f.p.len()).find(|&i| {
            (f.p[i] == "manana" || f.p[i] == "tomorrow")
                && !f.usado[i]
                && !(i >= 1 && f.p[i - 1] == "la")
        });
        if let Some(i) = i {
            f.marcar(i);
            dia = Some(hoy + 1);
        }
    }
    if dia.is_none() {
        // «dentro de 3 dias», «en 3 dias», «in 3 days».
        for i in 0..f.p.len() {
            let (n, unidad, desde) = match (f.get(i), f.get(i + 1), f.get(i + 2), f.get(i + 3)) {
                (Some("dentro"), Some("de"), Some(n), Some(u)) => (n, u, i),
                (Some("en" | "in"), Some(n), Some(u), _) => (n, u, i),
                _ => continue,
            };
            let Ok(n) = n.parse::<i64>() else { continue };
            if !matches!(unidad, "dias" | "dia" | "days" | "day") || n > 999 {
                continue;
            }
            let fin = if f.p[desde] == "dentro" {
                desde + 3
            } else {
                desde + 2
            };
            for k in desde..=fin {
                f.marcar(k);
            }
            dia = Some(hoy + n);
            break;
        }
    }
    if dia.is_none() {
        for i in 0..f.p.len() {
            if f.usado[i] {
                continue;
            }
            if let Some((y, m, d)) = iso_de(&f.p[i]) {
                f.marcar(i);
                dia = Some(dias_de(y, m, d));
                break;
            }
        }
    }
    if dia.is_none() {
        // «el 20 de noviembre» (y «de 2027»).
        for i in 0..f.p.len() {
            let (Some(d), Some("de"), Some(mes)) = (f.get(i), f.get(i + 1), f.get(i + 2)) else {
                continue;
            };
            let mes = if mes == "setiembre" {
                "septiembre"
            } else {
                mes
            };
            let (Ok(d), Some(m)) = (d.parse::<i64>(), MESES.iter().position(|x| *x == mes)) else {
                continue;
            };
            let anio = match (f.get(i + 3), f.get(i + 4)) {
                (Some("de"), Some(y)) if y.len() == 4 => y.parse::<i64>().ok(),
                _ => None,
            };
            if let Some(x) = con_anio(hoy, m as i64 + 1, d, anio) {
                for k in i..i + 3 {
                    f.marcar(k);
                }
                if anio.is_some() {
                    f.marcar(i + 3);
                    f.marcar(i + 4);
                }
                dia = Some(x);
                break;
            }
        }
    }
    if dia.is_none() {
        for i in 0..f.p.len() {
            if f.usado[i] {
                continue;
            }
            if let Some((d, m, y)) = barras_de(&f.p[i])
                && let Some(x) = con_anio(hoy, m, d, y)
            {
                f.marcar(i);
                dia = Some(x);
                break;
            }
        }
    }
    if dia.is_none() {
        // «el viernes» → el proximo viernes (hoy no: «el sabado», dicho en
        // sabado, es el de la semana que viene).
        let cual = (0..f.p.len()).find_map(|i| {
            let p = f.p[i].as_str();
            DIAS_ES
                .iter()
                .position(|d| *d == p)
                .or_else(|| DIAS_EN.iter().position(|d| *d == p))
                .map(|d| (i, d as i64))
        });
        if let Some((i, d)) = cual {
            f.marcar(i);
            let mut x = hoy + 1;
            while dia_de_la_semana(x) != d {
                x += 1;
            }
            dia = Some(x);
        }
    }
    if dia.is_none()
        && f.tomar(&[
            &["la", "semana", "que", "viene"],
            &["la", "proxima", "semana"],
            &["next", "week"],
        ])
    {
        dia = Some(hoy + 7);
    }
    if dia.is_none()
        && f.tomar(&[
            &["hoy"],
            &["today"],
            &["tonight"],
            &["esta", "noche"],
            &["esta", "tarde"],
        ])
    {
        dia = Some(hoy);
    }
    // «esta tarde» sin hora tambien es de hoy (ya tomada como franja).
    if dia.is_none() && minuto.is_some() && f.hay(&[&["hoy"], &["today"]]) {
        f.tomar(&[&["hoy"], &["today"]]);
        dia = Some(hoy);
    }
    let entero = (dia.is_some() || minuto.is_some()) && f.entera();
    Momento {
        dia,
        minuto,
        hora_ambigua: ambigua,
        entero,
    }
}

/// Las horas («17:40») que aparecen en un texto, en orden y en minutos.
pub fn horas_en(texto: &str) -> Vec<u32> {
    let mut v = Vec::new();
    let b = texto.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b':' && i >= 1 && b[i - 1].is_ascii_digit() {
            // La cifra (o las dos) de antes y las dos de despues.
            let ini = if i >= 2 && b[i - 2].is_ascii_digit() {
                i - 2
            } else {
                i - 1
            };
            let antes_ok = ini == 0 || !b[ini - 1].is_ascii_alphanumeric();
            let despues = b.get(i + 1..i + 3);
            let tras_ok = b.get(i + 3).is_none_or(|c| !c.is_ascii_alphanumeric());
            if antes_ok
                && tras_ok
                && let Some(d) = despues
                && d.iter().all(u8::is_ascii_digit)
            {
                let h: u32 = texto[ini..i].parse().unwrap_or(99);
                let m: u32 = texto[i + 1..i + 3].parse().unwrap_or(99);
                if h < 24 && m < 60 {
                    v.push(h * 60 + m);
                }
            }
        }
        i += 1;
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// Sabado 14-nov-2026, 10:32 (el reloj fijo de las pruebas de Android).
    fn ahora() -> fechas::Momento {
        fechas::Momento {
            dia: dias_de(2026, 11, 14),
            minuto: 10 * 60 + 32,
        }
    }

    fn r(t: &str) -> Momento {
        resolver(t, ahora())
    }

    fn d(y: i64, m: i64, dd: i64) -> Option<i64> {
        Some(dias_de(y, m, dd))
    }

    #[test]
    fn la_linea_de_ahora() {
        assert_eq!(
            linea_de_ahora(ahora(), "Europe/Madrid"),
            "Ahora: sábado 14-nov-2026, 10:32 (Europe/Madrid)"
        );
        assert_eq!(fecha_corta(dias_de(2026, 11, 15)), "15-nov-2026");
    }

    #[test]
    fn manana_a_las_540_es_ambigua_y_tiene_su_otra_lectura() {
        let m = r("un billete de avión para mañana a las 5:40");
        assert_eq!(m.dia, d(2026, 11, 15));
        assert_eq!(m.minuto, Some(5 * 60 + 40));
        assert!(m.hora_ambigua);
        assert_eq!(m.otra_hora(), Some(17 * 60 + 40));
        assert_eq!(m.fecha_iso().as_deref(), Some("2026-11-15"));
        assert!(!m.entero, "lleva mas cosas que la fecha");
    }

    #[test]
    fn por_la_manana_no_es_un_dia() {
        let m = r("un vuelo el viernes por la mañana a las 9:15");
        assert_eq!(m.dia, d(2026, 11, 20));
        assert_eq!(m.minuto, Some(9 * 60 + 15));
        assert!(!m.hora_ambigua);
    }

    #[test]
    fn relativas_y_absolutas() {
        assert_eq!(r("pasado mañana a las 17:40").dia, d(2026, 11, 16));
        assert_eq!(r("pasado mañana a las 17:40").minuto, Some(17 * 60 + 40));
        assert_eq!(r("dentro de 3 días").dia, d(2026, 11, 17));
        assert_eq!(r("el 20/11").dia, d(2026, 11, 20));
        assert_eq!(r("el 5 de enero").dia, d(2027, 1, 5));
        assert_eq!(r("2026-12-01").dia, d(2026, 12, 1));
        assert_eq!(r("el sábado").dia, d(2026, 11, 21));
        assert_eq!(r("hoy").dia, d(2026, 11, 14));
        assert_eq!(r("tomorrow at 5:40 pm").dia, d(2026, 11, 15));
        assert_eq!(r("tomorrow at 5:40 pm").minuto, Some(17 * 60 + 40));
        assert_eq!(r("a las 5 de la tarde").minuto, Some(17 * 60));
        assert!(!r("a las 5 de la tarde").hora_ambigua);
        assert_eq!(r("una gráfica RTX").dia, None);
        assert_eq!(r("una gráfica RTX").minuto, None);
        // Caso negativo: un mes que no existe no es una fecha.
        assert_eq!(r("el 31/02").dia, None);
    }

    #[test]
    fn sabe_si_la_frase_entera_es_la_fecha() {
        assert!(r("el 20/11 a las 9:30").entero);
        assert!(r("tomorrow at 9:30").entero);
        assert!(!r("llama a Juan el 20/11").entero);
    }

    #[test]
    fn las_horas_de_un_texto() {
        assert_eq!(
            horas_en("sale 07:10 y 17:40"),
            vec![7 * 60 + 10, 17 * 60 + 40]
        );
        assert_eq!(horas_en("Desde €59 a las 7:10"), vec![7 * 60 + 10]);
        // Caso negativo: «123:45» no es una hora.
        assert!(horas_en("ref 123:45").is_empty());
    }
}
