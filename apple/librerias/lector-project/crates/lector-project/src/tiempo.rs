//! Fechas de calendario y horas con precision de minutos, sin zona horaria.
//!
//! Los formatos de Project guardan «la hora local del proyecto»; aqui no se convierte nada.

use std::fmt;

/// Una fecha de calendario: dias desde 1970-01-01 (puede ser negativa).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fecha(pub i32);

/// Fecha y hora, al minuto.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FechaHora {
    pub fecha: Fecha,
    /// Minutos desde medianoche, 0..1440.
    pub minuto: u16,
}

/// 1970-01-01 fue jueves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiaSemana {
    Lunes = 0,
    Martes,
    Miercoles,
    Jueves,
    Viernes,
    Sabado,
    Domingo,
}

impl Fecha {
    /// De ano, mes (1-12) y dia (1-31). `None` si no existe esa fecha.
    pub fn de_amd(a: i32, m: u32, d: u32) -> Option<Fecha> {
        if !(1..=12).contains(&m) || d < 1 || d > dias_del_mes(a, m) || !(-9999..=9999).contains(&a)
        {
            return None;
        }
        // Algoritmo de dias civiles (calendario gregoriano proleptico).
        let y = if m <= 2 { a - 1 } else { a } as i64;
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let mp = (m as i64 + 9) % 12;
        let doy = (153 * mp + 2) / 5 + d as i64 - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        Some(Fecha((era * 146_097 + doe - 719_468) as i32))
    }

    pub fn amd(self) -> (i32, u32, u32) {
        let z = self.0 as i64 + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
        let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
        let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
        (y as i32, m, d)
    }

    /// 0 = lunes ... 6 = domingo.
    pub fn dia_semana(self) -> usize {
        (self.0 as i64 + 3).rem_euclid(7) as usize
    }

    pub fn mas_dias(self, n: i32) -> Fecha {
        Fecha(self.0.saturating_add(n))
    }

    pub fn a_las(self, minuto: u16) -> FechaHora {
        FechaHora {
            fecha: self,
            minuto: minuto.min(1439),
        }
    }
}

pub fn es_bisiesto(a: i32) -> bool {
    (a % 4 == 0 && a % 100 != 0) || a % 400 == 0
}

pub fn dias_del_mes(a: i32, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if es_bisiesto(a) => 29,
        2 => 28,
        _ => 0,
    }
}

impl FechaHora {
    pub fn nueva(a: i32, m: u32, d: u32, h: u32, min: u32) -> Option<FechaHora> {
        if h > 23 || min > 59 {
            return None;
        }
        Some(FechaHora {
            fecha: Fecha::de_amd(a, m, d)?,
            minuto: (h * 60 + min) as u16,
        })
    }

    /// Minutos desde 1970-01-01 00:00, para restar instantes.
    pub fn minutos(self) -> i64 {
        self.fecha.0 as i64 * 1440 + self.minuto as i64
    }

    pub fn de_minutos(m: i64) -> FechaHora {
        FechaHora {
            fecha: Fecha(m.div_euclid(1440).clamp(i32::MIN as i64, i32::MAX as i64) as i32),
            minuto: m.rem_euclid(1440) as u16,
        }
    }
}

impl fmt::Display for Fecha {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let (a, m, d) = self.amd();
        write!(f, "{a:04}-{m:02}-{d:02}")
    }
}

impl fmt::Display for FechaHora {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}T{:02}:{:02}",
            self.fecha,
            self.minuto / 60,
            self.minuto % 60
        )
    }
}

/// `AAAA-MM-DD[Thh:mm[:ss[.fff]]][zona]` o con espacio en lugar de `T` (MSPDI y XER).
/// Los segundos y la zona se descartan.
pub fn fecha_iso(s: &str) -> Option<FechaHora> {
    let b = s.trim().as_bytes();
    let num = |desde: usize, n: usize| -> Option<u32> {
        let t = b.get(desde..desde + n)?;
        if !t.iter().all(u8::is_ascii_digit) {
            return None;
        }
        std::str::from_utf8(t).ok()?.parse().ok()
    };
    if b.len() < 10 || b[4] != b'-' || b[7] != b'-' {
        return None;
    }
    let fecha = Fecha::de_amd(num(0, 4)? as i32, num(5, 2)?, num(8, 2)?)?;
    let mut minuto = 0;
    if b.len() >= 16 && (b[10] == b'T' || b[10] == b' ') && b[13] == b':' {
        let (h, m) = (num(11, 2)?, num(14, 2)?);
        if h > 24 || m > 59 {
            return None;
        }
        minuto = (h * 60 + m).min(1439) as u16;
    }
    Some(FechaHora { fecha, minuto })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn ida_y_vuelta() {
        for d in [-1000, 0, 1, 59, 60, 365, 11_016, 20_000, 65_000] {
            let (a, m, dd) = Fecha(d).amd();
            assert_eq!(Fecha::de_amd(a, m, dd), Some(Fecha(d)));
        }
        assert_eq!(Fecha::de_amd(1970, 1, 1), Some(Fecha(0)));
        assert_eq!(Fecha(0).dia_semana(), 3); // jueves
        assert_eq!(Fecha::de_amd(2023, 2, 29), None);
        assert_eq!(
            fecha_iso("2006-08-25T08:00:00").unwrap().to_string(),
            "2006-08-25T08:00"
        );
        assert_eq!(
            fecha_iso("2019-07-04 17:30").unwrap().to_string(),
            "2019-07-04T17:30"
        );
        assert_eq!(
            fecha_iso("2019-07-04").unwrap().to_string(),
            "2019-07-04T00:00"
        );
        assert_eq!(
            fecha_iso("2019-07-04T10:11:12.5+02:00").unwrap().minuto,
            611
        );
        assert!(fecha_iso("hola").is_none());
    }
}
