//! **Zonas horarias de las formulas** (`ZoneId` de Android, lo justo): una
//! hora con zona se pasa al dia del aparato (§12.2) y las fechas se comparan
//! por su instante.
//!
//! Sin la base de datos de IANA: desfases fijos (`+01:00`, `UTC+1`,
//! `Etc/GMT-1`) y una tabla de zonas habituales con su desfase y su regla de
//! horario de verano (la europea o la de EE. UU. desde 2007; las demas, sin
//! cambio de hora). Una zona que no esta en la tabla se trata como la del
//! aparato, igual que Android trata una zona que no conoce.

use crate::fecha::{Dia, Hora};

/// Regla de horario de verano.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Regla {
    Ninguna,
    /// Ultimo domingo de marzo a ultimo de octubre, a la 01:00 UTC.
    Europea,
    /// Segundo domingo de marzo a primero de noviembre, a las 02:00 locales.
    Eeuu,
}

/// Una zona: su nombre (`ZoneId.getId`), el desfase de invierno y la regla.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Zona {
    pub id: String,
    estandar: i64,
    regla: Regla,
}

const H: i64 = 3600;

/// (nombre, desfase en minutos, regla). Las de la regla europea y la de EE. UU.
const TABLA: &[(&str, i64, Regla)] = &[
    ("Europe/Madrid", 60, Regla::Europea),
    ("Europe/Paris", 60, Regla::Europea),
    ("Europe/Berlin", 60, Regla::Europea),
    ("Europe/Rome", 60, Regla::Europea),
    ("Europe/Amsterdam", 60, Regla::Europea),
    ("Europe/Brussels", 60, Regla::Europea),
    ("Europe/Vienna", 60, Regla::Europea),
    ("Europe/Zurich", 60, Regla::Europea),
    ("Europe/Stockholm", 60, Regla::Europea),
    ("Europe/Oslo", 60, Regla::Europea),
    ("Europe/Copenhagen", 60, Regla::Europea),
    ("Europe/Warsaw", 60, Regla::Europea),
    ("Europe/Prague", 60, Regla::Europea),
    ("Europe/Budapest", 60, Regla::Europea),
    ("Europe/Belgrade", 60, Regla::Europea),
    ("Europe/Zagreb", 60, Regla::Europea),
    ("Europe/Ljubljana", 60, Regla::Europea),
    ("Europe/Bratislava", 60, Regla::Europea),
    ("Europe/Luxembourg", 60, Regla::Europea),
    ("Europe/Monaco", 60, Regla::Europea),
    ("Europe/Andorra", 60, Regla::Europea),
    ("Europe/Malta", 60, Regla::Europea),
    ("Europe/Tirane", 60, Regla::Europea),
    ("Europe/Sarajevo", 60, Regla::Europea),
    ("Europe/Skopje", 60, Regla::Europea),
    ("Europe/Podgorica", 60, Regla::Europea),
    ("Europe/Gibraltar", 60, Regla::Europea),
    ("Africa/Ceuta", 60, Regla::Europea),
    ("CET", 60, Regla::Europea),
    ("MET", 60, Regla::Europea),
    ("Poland", 60, Regla::Europea),
    ("Europe/London", 0, Regla::Europea),
    ("Europe/Dublin", 0, Regla::Europea),
    ("Europe/Lisbon", 0, Regla::Europea),
    ("Atlantic/Canary", 0, Regla::Europea),
    ("Atlantic/Madeira", 0, Regla::Europea),
    ("Atlantic/Faroe", 0, Regla::Europea),
    ("WET", 0, Regla::Europea),
    ("Eire", 0, Regla::Europea),
    ("Portugal", 0, Regla::Europea),
    ("Europe/Athens", 120, Regla::Europea),
    ("Europe/Helsinki", 120, Regla::Europea),
    ("Europe/Kiev", 120, Regla::Europea),
    ("Europe/Kyiv", 120, Regla::Europea),
    ("Europe/Bucharest", 120, Regla::Europea),
    ("Europe/Sofia", 120, Regla::Europea),
    ("Europe/Riga", 120, Regla::Europea),
    ("Europe/Tallinn", 120, Regla::Europea),
    ("Europe/Vilnius", 120, Regla::Europea),
    ("Asia/Nicosia", 120, Regla::Europea),
    ("EET", 120, Regla::Europea),
    ("Europe/Moscow", 180, Regla::Ninguna),
    ("Europe/Minsk", 180, Regla::Ninguna),
    ("Europe/Istanbul", 180, Regla::Ninguna),
    ("Turkey", 180, Regla::Ninguna),
    ("America/New_York", -300, Regla::Eeuu),
    ("America/Detroit", -300, Regla::Eeuu),
    ("America/Toronto", -300, Regla::Eeuu),
    ("America/Montreal", -300, Regla::Eeuu),
    ("America/Chicago", -360, Regla::Eeuu),
    ("America/Winnipeg", -360, Regla::Eeuu),
    ("America/Denver", -420, Regla::Eeuu),
    ("America/Edmonton", -420, Regla::Eeuu),
    ("America/Los_Angeles", -480, Regla::Eeuu),
    ("America/Vancouver", -480, Regla::Eeuu),
    ("America/Anchorage", -540, Regla::Eeuu),
    ("America/Halifax", -240, Regla::Eeuu),
    ("EST5EDT", -300, Regla::Eeuu),
    ("CST6CDT", -360, Regla::Eeuu),
    ("MST7MDT", -420, Regla::Eeuu),
    ("PST8PDT", -480, Regla::Eeuu),
    ("America/Phoenix", -420, Regla::Ninguna),
    ("Pacific/Honolulu", -600, Regla::Ninguna),
    ("EST", -300, Regla::Ninguna),
    ("MST", -420, Regla::Ninguna),
    ("HST", -600, Regla::Ninguna),
    ("America/Mexico_City", -360, Regla::Ninguna),
    ("America/Guatemala", -360, Regla::Ninguna),
    ("America/Costa_Rica", -360, Regla::Ninguna),
    ("America/El_Salvador", -360, Regla::Ninguna),
    ("America/Tegucigalpa", -360, Regla::Ninguna),
    ("America/Managua", -360, Regla::Ninguna),
    ("America/Bogota", -300, Regla::Ninguna),
    ("America/Lima", -300, Regla::Ninguna),
    ("America/Guayaquil", -300, Regla::Ninguna),
    ("America/Panama", -300, Regla::Ninguna),
    ("America/Caracas", -240, Regla::Ninguna),
    ("America/La_Paz", -240, Regla::Ninguna),
    ("America/Santo_Domingo", -240, Regla::Ninguna),
    ("America/Puerto_Rico", -240, Regla::Ninguna),
    ("America/Santiago", -240, Regla::Ninguna),
    ("America/Sao_Paulo", -180, Regla::Ninguna),
    ("America/Buenos_Aires", -180, Regla::Ninguna),
    ("America/Argentina/Buenos_Aires", -180, Regla::Ninguna),
    ("America/Montevideo", -180, Regla::Ninguna),
    ("America/Asuncion", -180, Regla::Ninguna),
    ("Asia/Tokyo", 540, Regla::Ninguna),
    ("Japan", 540, Regla::Ninguna),
    ("Asia/Seoul", 540, Regla::Ninguna),
    ("Asia/Shanghai", 480, Regla::Ninguna),
    ("Asia/Hong_Kong", 480, Regla::Ninguna),
    ("Asia/Taipei", 480, Regla::Ninguna),
    ("Asia/Singapore", 480, Regla::Ninguna),
    ("Asia/Manila", 480, Regla::Ninguna),
    ("Asia/Kuala_Lumpur", 480, Regla::Ninguna),
    ("Australia/Perth", 480, Regla::Ninguna),
    ("Asia/Bangkok", 420, Regla::Ninguna),
    ("Asia/Jakarta", 420, Regla::Ninguna),
    ("Asia/Ho_Chi_Minh", 420, Regla::Ninguna),
    ("Asia/Dhaka", 360, Regla::Ninguna),
    ("Asia/Kathmandu", 345, Regla::Ninguna),
    ("Asia/Kolkata", 330, Regla::Ninguna),
    ("Asia/Calcutta", 330, Regla::Ninguna),
    ("Asia/Karachi", 300, Regla::Ninguna),
    ("Asia/Tashkent", 300, Regla::Ninguna),
    ("Asia/Dubai", 240, Regla::Ninguna),
    ("Asia/Tehran", 210, Regla::Ninguna),
    ("Iran", 210, Regla::Ninguna),
    ("Asia/Riyadh", 180, Regla::Ninguna),
    ("Asia/Baghdad", 180, Regla::Ninguna),
    ("Asia/Qatar", 180, Regla::Ninguna),
    ("Africa/Nairobi", 180, Regla::Ninguna),
    ("Africa/Cairo", 120, Regla::Ninguna),
    ("Egypt", 120, Regla::Ninguna),
    ("Africa/Johannesburg", 120, Regla::Ninguna),
    ("Africa/Lagos", 60, Regla::Ninguna),
    ("Africa/Algiers", 60, Regla::Ninguna),
    ("Africa/Casablanca", 60, Regla::Ninguna),
    ("Africa/Abidjan", 0, Regla::Ninguna),
    ("Australia/Brisbane", 600, Regla::Ninguna),
    ("Australia/Darwin", 570, Regla::Ninguna),
    ("Australia/Sydney", 600, Regla::Ninguna),
    ("Australia/Melbourne", 600, Regla::Ninguna),
    ("Pacific/Auckland", 720, Regla::Ninguna),
    ("Pacific/Kiritimati", 840, Regla::Ninguna),
];

/// `+h`, `+hh`, `+hh:mm`, `+hhmm`, `+hh:mm:ss`: segundos (con signo).
fn desfase(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    let signo = match b.first()? {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let cifras: String = s[1..].chars().filter(|c| *c != ':').collect();
    if cifras.is_empty() || !cifras.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n = |t: &str| t.parse::<i64>().ok();
    let (h, m, sg) = match cifras.len() {
        1 | 2 => (n(&cifras)?, 0, 0),
        4 => (n(&cifras[..2])?, n(&cifras[2..])?, 0),
        6 => (n(&cifras[..2])?, n(&cifras[2..4])?, n(&cifras[4..])?),
        _ => return None,
    };
    (h <= 18 && m < 60 && sg < 60).then_some(signo * (h * H + m * 60 + sg))
}

impl Zona {
    /// La zona de ese nombre, si se conoce.
    pub fn de(id: &str) -> Option<Zona> {
        let fija = |s: i64| Zona {
            id: id.to_string(),
            estandar: s,
            regla: Regla::Ninguna,
        };
        if matches!(
            id,
            "Z" | "UTC" | "GMT" | "UT" | "Etc/UTC" | "Etc/GMT" | "Etc/UCT" | "UCT"
        ) {
            return Some(fija(0));
        }
        if let Some(s) = desfase(id) {
            return Some(fija(s));
        }
        for p in ["UTC", "GMT", "UT"] {
            if let Some(r) = id.strip_prefix(p)
                && let Some(s) = desfase(r)
            {
                return Some(fija(s));
            }
        }
        if let Some(r) = id.strip_prefix("Etc/GMT")
            && let Some(s) = desfase(r)
        {
            // Etc/GMT+5 es UTC-5 (el signo de POSIX).
            return Some(fija(-s));
        }
        TABLA
            .iter()
            .find(|(n, _, _)| *n == id)
            .map(|(_, m, r)| Zona {
                id: id.to_string(),
                estandar: m * 60,
                regla: *r,
            })
    }

    /// UTC, para cuando no hay nada mejor.
    pub fn utc() -> Zona {
        Zona {
            id: "UTC".into(),
            estandar: 0,
            regla: Regla::Ninguna,
        }
    }

    /// Desfase en un instante (segundos desde 1970, UTC).
    pub fn desfase_en(&self, epoca: i64) -> i64 {
        let verano = match self.regla {
            Regla::Ninguna => false,
            Regla::Europea => {
                let anio = Dia::de_ordinal(epoca.div_euclid(86_400)).anio;
                let ini = ultimo_domingo(anio, 3).ordinal() * 86_400 + H;
                let fin = ultimo_domingo(anio, 10).ordinal() * 86_400 + H;
                epoca >= ini && epoca < fin
            }
            Regla::Eeuu => {
                let anio = Dia::de_ordinal((epoca + self.estandar).div_euclid(86_400)).anio;
                let ini = enesimo_domingo(anio, 3, 2).ordinal() * 86_400 + 2 * H - self.estandar;
                let fin =
                    enesimo_domingo(anio, 11, 1).ordinal() * 86_400 + 2 * H - (self.estandar + H);
                epoca >= ini && epoca < fin
            }
        };
        self.estandar + if verano { H } else { 0 }
    }

    /// Segundos desde 1970 de una hora local (`LocalDateTime.atZone(z).toEpochSecond()`):
    /// en el solape, el desfase de antes; en el hueco, la hora se corre hacia delante.
    pub fn epoca_de(&self, fecha: &Dia, hora: &Hora) -> i64 {
        let local = fecha.ordinal() * 86_400
            + i64::from(hora.hora) * H
            + i64::from(hora.minuto) * 60
            + i64::from(hora.segundo);
        let invierno = self.estandar;
        let verano = self.estandar + H;
        let vale = |o: i64| self.desfase_en(local - o) == o;
        if self.regla == Regla::Ninguna {
            return local - invierno;
        }
        match (vale(verano), vale(invierno)) {
            // Solape: el primero de los dos instantes (el desfase mayor).
            (true, _) => local - verano,
            (false, true) => local - invierno,
            // Hueco: el desfase de antes del salto (el menor).
            (false, false) => local - invierno,
        }
    }

    /// Fecha y hora locales en este instante.
    pub fn local(&self, epoca: i64) -> (Dia, Hora) {
        let l = epoca + self.desfase_en(epoca);
        let dia = Dia::de_ordinal(l.div_euclid(86_400));
        let s = l.rem_euclid(86_400);
        let hora = Hora::nueva((s / H) as u32, ((s % H) / 60) as u32, (s % 60) as u32)
            .unwrap_or(Hora::MEDIANOCHE);
        (dia, hora)
    }
}

fn ultimo_domingo(anio: i32, mes: u32) -> Dia {
    let ultimo = Dia {
        anio,
        mes,
        dia: crate::fecha::dias_del_mes(anio, mes),
    };
    // dia_de_la_semana: 1 lunes … 7 domingo.
    ultimo.mas_dias(-(i64::from(ultimo.dia_de_la_semana()) % 7))
}

fn enesimo_domingo(anio: i32, mes: u32, n: i64) -> Dia {
    let primero = Dia { anio, mes, dia: 1 };
    let hasta = (7 - i64::from(primero.dia_de_la_semana())) % 7;
    primero.mas_dias(hasta + 7 * (n - 1))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn madrid_y_nueva_york() {
        let m = Zona::de("Europe/Madrid").unwrap();
        let d = Dia::nuevo(2026, 12, 13).unwrap();
        let e = m.epoca_de(&d, &Hora::hm(10, 30));
        assert_eq!(m.desfase_en(e), 3600);
        let v = Dia::nuevo(2026, 7, 1).unwrap();
        assert_eq!(m.desfase_en(m.epoca_de(&v, &Hora::hm(12, 0))), 7200);
        let ny = Zona::de("America/New_York").unwrap();
        let e = ny.epoca_de(&Dia::nuevo(2026, 12, 10).unwrap(), &Hora::hm(23, 30));
        assert_eq!(m.local(e).0, Dia::nuevo(2026, 12, 11).unwrap());
        assert_eq!(Zona::de("Etc/GMT+5").unwrap().desfase_en(0), -5 * 3600);
        assert_eq!(Zona::de("UTC+01:00").unwrap().desfase_en(0), 3600);
        assert!(Zona::de("Marte/Olimpo").is_none());
        // Hueco de primavera: 02:30 no existe, se corre a las 03:30 (+02:00).
        let p = Dia::nuevo(2026, 3, 29).unwrap();
        let e = m.epoca_de(&p, &Hora::hm(2, 30));
        assert_eq!(m.local(e).1, Hora::hm(3, 30));
    }
}
