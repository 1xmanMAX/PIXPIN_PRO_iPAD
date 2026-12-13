//! **Fechas y horas locales**, lo que el nucleo usa de `java.time`:
//! `LocalDate` ([`Dia`]), `LocalTime` ([`Hora`]) y la comprobacion de que una
//! zona IANA tiene buena pinta ([`zona_valida`]). Sin base de datos de zonas
//! horarias: las fechas de las colecciones se guardan locales, con la zona
//! solo como etiqueta (§3).

use std::cmp::Ordering;
use std::fmt;

/// Un dia del calendario gregoriano proleptico (`LocalDate`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Dia {
    pub anio: i32,
    pub mes: u32,
    pub dia: u32,
}

fn es_bisiesto(a: i64) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

/// Dias del mes `m` (1-12) del anio `a`.
pub fn dias_del_mes(a: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if es_bisiesto(i64::from(a)) => 29,
        2 => 28,
        _ => 0,
    }
}

impl Dia {
    /// `LocalDate.of`: `None` si la fecha no existe.
    pub fn nuevo(anio: i32, mes: u32, dia: u32) -> Option<Dia> {
        if !(1..=12).contains(&mes) || dia == 0 || dia > dias_del_mes(anio, mes) {
            return None;
        }
        if !(-999_999_999..=999_999_999).contains(&anio) {
            return None;
        }
        Some(Dia { anio, mes, dia })
    }

    /// Dias desde el 1-ene-1970 (Howard Hinnant, `days_from_civil`).
    pub fn ordinal(&self) -> i64 {
        let y = i64::from(self.anio) - i64::from(self.mes <= 2);
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let m = i64::from(self.mes);
        let mp = (m + 9) % 12;
        let doy = (153 * mp + 2) / 5 + i64::from(self.dia) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146_097 + doe - 719_468
    }

    /// El dia `n` desde el 1-ene-1970.
    pub fn de_ordinal(n: i64) -> Dia {
        let z = n + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z - era * 146_097;
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        Dia {
            anio: (y + i64::from(m <= 2)) as i32,
            mes: m as u32,
            dia: d as u32,
        }
    }

    pub fn mas_dias(&self, n: i64) -> Dia {
        Dia::de_ordinal(self.ordinal() + n)
    }

    /// Dias de `self` a `otro` (`ChronoUnit.DAYS.between`).
    pub fn dias_hasta(&self, otro: &Dia) -> i64 {
        otro.ordinal() - self.ordinal()
    }

    /// Dia de la semana: 1 lunes ... 7 domingo (`DayOfWeek.getValue`).
    pub fn dia_de_la_semana(&self) -> u32 {
        // El 1-ene-1970 fue jueves (4).
        ((self.ordinal() + 3).rem_euclid(7) + 1) as u32
    }

    /// `LocalDate.parse` (ISO): `aaaa-mm-dd`, con signo si el anio no
    /// tiene cuatro cifras.
    pub fn leer(s: &str) -> Option<Dia> {
        let b = s.as_bytes();
        let (signo, resto) = match b.first()? {
            b'+' => (1, &s[1..]),
            b'-' => (-1, &s[1..]),
            _ => (0, s),
        };
        let partes: Vec<&str> = resto.split('-').collect();
        if partes.len() != 3 {
            return None;
        }
        let (a, m, d) = (partes[0], partes[1], partes[2]);
        let solo_cifras = |t: &str| !t.is_empty() && t.bytes().all(|c| c.is_ascii_digit());
        if !solo_cifras(a) || !solo_cifras(m) || !solo_cifras(d) || m.len() != 2 || d.len() != 2 {
            return None;
        }
        // Sin signo, exactamente cuatro cifras; con signo, de cuatro a nueve.
        if (signo == 0 && a.len() != 4) || (signo != 0 && !(4..=9).contains(&a.len())) {
            return None;
        }
        if signo == 1 && a.len() == 4 {
            return None;
        }
        let mut anio: i32 = a.parse().ok()?;
        if signo == -1 {
            anio = -anio;
        }
        Dia::nuevo(anio, m.parse().ok()?, d.parse().ok()?)
    }
}

impl fmt::Display for Dia {
    /// Como `LocalDate.toString`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let a = self.anio;
        if a.unsigned_abs() < 10_000 {
            if a < 0 {
                write!(f, "-{:04}", a.unsigned_abs())?;
            } else {
                write!(f, "{a:04}")?;
            }
        } else if a > 9999 {
            write!(f, "+{a}")?;
        } else {
            write!(f, "{a}")?;
        }
        write!(f, "-{:02}-{:02}", self.mes, self.dia)
    }
}

/// Una hora del dia (`LocalTime`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hora {
    pub hora: u32,
    pub minuto: u32,
    pub segundo: u32,
    pub nanos: u32,
}

impl Hora {
    pub const MEDIANOCHE: Hora = Hora {
        hora: 0,
        minuto: 0,
        segundo: 0,
        nanos: 0,
    };
    pub const MEDIODIA: Hora = Hora {
        hora: 12,
        minuto: 0,
        segundo: 0,
        nanos: 0,
    };

    pub fn nueva(hora: u32, minuto: u32, segundo: u32) -> Option<Hora> {
        (hora < 24 && minuto < 60 && segundo < 60).then_some(Hora {
            hora,
            minuto,
            segundo,
            nanos: 0,
        })
    }

    /// `hm(10, 0)`: para las pruebas y las muestras.
    pub fn hm(hora: u32, minuto: u32) -> Hora {
        Hora::nueva(hora, minuto, 0).unwrap_or(Hora::MEDIANOCHE)
    }

    pub fn sin_nanos(&self) -> Hora {
        Hora { nanos: 0, ..*self }
    }

    /// `LocalTime.parse` (ISO): `HH:mm`, `HH:mm:ss` o `HH:mm:ss.nnnnnnnnn`.
    pub fn leer(s: &str) -> Option<Hora> {
        let dos = |t: &str| {
            (t.len() == 2 && t.bytes().all(|c| c.is_ascii_digit()))
                .then(|| t.parse::<u32>().ok())
                .flatten()
        };
        let mut partes = s.splitn(3, ':');
        let h = dos(partes.next()?)?;
        let m = dos(partes.next()?)?;
        let (seg, nanos) = match partes.next() {
            None => (0, 0),
            Some(r) => {
                let (sg, fr) = match r.split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (r, None),
                };
                let sg = dos(sg)?;
                let nanos = match fr {
                    None => 0,
                    Some(f) => {
                        if f.is_empty() || f.len() > 9 || !f.bytes().all(|c| c.is_ascii_digit()) {
                            return None;
                        }
                        format!("{f:0<9}").parse().ok()?
                    }
                };
                (sg, nanos)
            }
        };
        let mut hora = Hora::nueva(h, m, seg)?;
        hora.nanos = nanos;
        Some(hora)
    }
}

/// Un momento: un dia y, si lleva, la hora local y su zona IANA (la zona es
/// solo una etiqueta: no cambia como se pinta ni como se ordena, §3).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Instante {
    pub fecha: Dia,
    pub hora: Option<Hora>,
    pub zona: Option<String>,
}

impl Instante {
    /// Todo el dia.
    pub fn dia(fecha: Dia) -> Instante {
        Instante {
            fecha,
            hora: None,
            zona: None,
        }
    }

    pub fn con_hora(fecha: Dia, hora: Hora, zona: Option<&str>) -> Instante {
        Instante {
            fecha,
            hora: Some(hora),
            zona: zona.map(str::to_string),
        }
    }

    pub fn todo_el_dia(&self) -> bool {
        self.hora.is_none()
    }
}

impl PartialOrd for Instante {
    fn partial_cmp(&self, otro: &Self) -> Option<Ordering> {
        Some(self.cmp(otro))
    }
}

impl Ord for Instante {
    /// Por fecha y hora locales (todo el dia = 00:00) y, de desempate, la
    /// zona, como `Instante.compareTo` en Android.
    fn cmp(&self, otro: &Self) -> Ordering {
        self.fecha
            .cmp(&otro.fecha)
            .then_with(|| {
                self.hora
                    .unwrap_or(Hora::MEDIANOCHE)
                    .cmp(&otro.hora.unwrap_or(Hora::MEDIANOCHE))
            })
            .then_with(|| {
                crate::json::comparar_utf16(
                    self.zona.as_deref().unwrap_or(""),
                    otro.zona.as_deref().unwrap_or(""),
                )
            })
    }
}

/// Las zonas de primer nivel de la base de datos IANA.
const AREAS: [&str; 11] = [
    "Africa",
    "America",
    "Antarctica",
    "Arctic",
    "Asia",
    "Atlantic",
    "Australia",
    "Europe",
    "Indian",
    "Pacific",
    "Etc",
];

/// Zonas de un solo nombre que `ZoneId.of` acepta.
const SUELTAS: [&str; 24] = [
    "UTC", "GMT", "UT", "Z", "CET", "EET", "MET", "WET", "EST", "MST", "HST", "EST5EDT", "CST6CDT",
    "MST7MDT", "PST8PDT", "Cuba", "Egypt", "Eire", "Iran", "Israel", "Japan", "Poland", "Portugal",
    "Turkey",
];

fn desfase_valido(s: &str) -> bool {
    // +h, +hh, +hh:mm, +hhmm, +hh:mm:ss, +hhmmss (como ZoneOffset.of), hasta 18 h.
    let b = s.as_bytes();
    if b.len() < 2 || (b[0] != b'+' && b[0] != b'-') {
        return false;
    }
    let r = &s[1..];
    let cifras: String = r.chars().filter(|c| *c != ':').collect();
    if !cifras.bytes().all(|c| c.is_ascii_digit()) {
        return false;
    }
    let formas_validas = matches!(r.len(), 1 | 2 | 4 | 5 | 6 | 8);
    if !formas_validas {
        return false;
    }
    let (h, m, sg) = match cifras.len() {
        1 | 2 => (cifras.parse::<u32>().unwrap_or(99), 0, 0),
        4 => (
            cifras[..2].parse().unwrap_or(99),
            cifras[2..].parse().unwrap_or(99),
            0,
        ),
        6 => (
            cifras[..2].parse().unwrap_or(99),
            cifras[2..4].parse().unwrap_or(99),
            cifras[4..].parse().unwrap_or(99),
        ),
        _ => return false,
    };
    m < 60 && sg < 60 && (h < 18 || (h == 18 && m == 0 && sg == 0))
}

/// **¿Vale como zona?** Lo que `ZoneId.of` acepta, sin la base de datos: un
/// desfase (`+01:00`, `UTC+1`), una de las zonas sueltas (`UTC`, `CET`…) o
/// `Area/Lugar` con un area de IANA (`Europe/Madrid`; `Marte/Olimpo` no).
/// Un lugar inventado dentro de un area buena se acepta: se guarda como
/// etiqueta y no cambia la hora local.
pub fn zona_valida(z: &str) -> bool {
    if z.is_empty() {
        return false;
    }
    if desfase_valido(z) || SUELTAS.contains(&z) {
        return true;
    }
    for p in ["UTC", "GMT", "UT"] {
        if let Some(r) = z.strip_prefix(p)
            && desfase_valido(r)
        {
            return true;
        }
    }
    let sintaxis = z.bytes().next().is_some_and(|c| c.is_ascii_alphabetic())
        && z.bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"~/._+-".contains(&c));
    if !sintaxis {
        return false;
    }
    match z.split_once('/') {
        Some((area, lugar)) => AREAS.contains(&area) && !lugar.is_empty() && !lugar.ends_with('/'),
        None => false,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dias_y_semanas() {
        let d = Dia::nuevo(2026, 12, 8).unwrap();
        assert_eq!(d.to_string(), "2026-12-08");
        assert_eq!(d.dia_de_la_semana(), 2); // martes
        assert_eq!(Dia::de_ordinal(d.ordinal()), d);
        assert_eq!(d.mas_dias(30).to_string(), "2027-01-07");
        assert_eq!(Dia::leer("2026-02-29"), None);
        assert_eq!(Dia::leer("2024-02-29"), Dia::nuevo(2024, 2, 29));
        assert_eq!(Dia::leer("26-12-08"), None);
        assert_eq!(Hora::leer("09:30:05"), Hora::nueva(9, 30, 5));
        assert_eq!(Hora::leer("9:30"), None);
        assert!(zona_valida("Europe/Madrid"));
        assert!(zona_valida("America/Argentina/Buenos_Aires"));
        assert!(zona_valida("UTC+01:00"));
        assert!(!zona_valida("Marte/Olimpo"));
        assert!(!zona_valida(""));
    }
}
