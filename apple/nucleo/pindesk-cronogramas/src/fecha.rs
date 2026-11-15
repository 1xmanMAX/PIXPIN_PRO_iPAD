//! **Una fecha y hora sin zona**, lo justo para un cronograma: leerla del
//! `.xer` («2026-01-05 08:00») o del XML de Project («2026-02-02T08:00:00»),
//! ordenarla, restar dias y minutos y recorrer los meses. Es el
//! `LocalDateTime` de Android sin traer una libreria de fechas.

/// Una fecha y hora local (sin zona), ordenable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Fecha {
    pub ano: i32,
    pub mes: u8,
    pub dia: u8,
    pub hora: u8,
    pub minuto: u8,
    pub segundo: u8,
}

impl Fecha {
    /// Una fecha valida, o `None`.
    pub fn nueva(ano: i32, mes: u8, dia: u8, hora: u8, minuto: u8, segundo: u8) -> Option<Fecha> {
        let ok = (1..=12).contains(&mes)
            && dia >= 1
            && dia <= dias_del_mes(ano, mes)
            && hora < 24
            && minuto < 60
            && segundo < 60;
        ok.then_some(Fecha {
            ano,
            mes,
            dia,
            hora,
            minuto,
            segundo,
        })
    }

    /// La de un `.xer`: `yyyy-MM-dd HH:mm` (lo que siga, fuera).
    pub fn de_xer(s: &str) -> Option<Fecha> {
        let s = s.trim();
        let c: Vec<char> = s.chars().take(16).collect();
        if c.len() != 16 || c[4] != '-' || c[7] != '-' || c[10] != ' ' || c[13] != ':' {
            return None;
        }
        let n = |a: usize, b: usize| -> Option<u32> {
            let t: String = c[a..b].iter().collect();
            t.chars()
                .all(|x| x.is_ascii_digit())
                .then(|| t.parse().ok())
                .flatten()
        };
        Fecha::nueva(
            n(0, 4)? as i32,
            n(5, 7)? as u8,
            n(8, 10)? as u8,
            n(11, 13)? as u8,
            n(14, 16)? as u8,
            0,
        )
    }

    /// La ISO de un XML: `yyyy-MM-ddTHH:mm[:ss]` (sin fracciones ni zona:
    /// se miran los 19 primeros caracteres, como Android).
    pub fn de_iso(s: &str) -> Option<Fecha> {
        let s: String = s.trim().chars().take(19).collect();
        let c: Vec<char> = s.chars().collect();
        if c.len() < 16 || c[4] != '-' || c[7] != '-' || c[10] != 'T' || c[13] != ':' {
            return None;
        }
        if c.len() != 16 && (c.len() != 19 || c[16] != ':') {
            return None;
        }
        let n = |a: usize, b: usize| -> Option<u32> {
            let t: String = c[a..b].iter().collect();
            t.chars()
                .all(|x| x.is_ascii_digit())
                .then(|| t.parse().ok())
                .flatten()
        };
        let segundo = if c.len() == 19 { n(17, 19)? } else { 0 };
        Fecha::nueva(
            n(0, 4)? as i32,
            n(5, 7)? as u8,
            n(8, 10)? as u8,
            n(11, 13)? as u8,
            n(14, 16)? as u8,
            segundo as u8,
        )
    }

    /// Los dias desde el 1-1-1970 (de la fecha, sin la hora).
    pub fn dias(&self) -> i64 {
        dias_civiles(self.ano, self.mes, self.dia)
    }

    /// El dia `d` desde el 1-1-1970, a las 0:00 (lo contrario de
    /// [`Fecha::dias`]).
    pub fn de_dias(d: i64) -> Fecha {
        let (ano, mes, dia) = civil_de_dias(d);
        Fecha {
            ano,
            mes,
            dia,
            hora: 0,
            minuto: 0,
            segundo: 0,
        }
    }

    /// El dia de la semana: 1 el lunes ... 7 el domingo (ISO).
    pub fn dia_de_la_semana(&self) -> u8 {
        // El 1-1-1970 fue jueves (4).
        ((self.dias() + 3).rem_euclid(7) + 1) as u8
    }

    /// El mismo dia `n` dias despues (o antes), a las 0:00.
    pub fn mas_dias(&self, n: i64) -> Fecha {
        Fecha::de_dias(self.dias() + n)
    }

    /// Los segundos desde el 1-1-1970 a las 0:00.
    pub fn segundos(&self) -> i64 {
        self.dias() * 86_400
            + self.hora as i64 * 3600
            + self.minuto as i64 * 60
            + self.segundo as i64
    }

    /// Los minutos enteros de `self` a `otra` (`ChronoUnit.MINUTES.between`).
    pub fn minutos_hasta(&self, otra: &Fecha) -> i64 {
        (otra.segundos() - self.segundos()) / 60
    }

    /// Los dias de calendario de `self` a `otra` (sin mirar la hora).
    pub fn dias_hasta(&self, otra: &Fecha) -> i64 {
        otra.dias() - self.dias()
    }

    /// El mismo dia a las 0:00.
    pub fn a_medianoche(&self) -> Fecha {
        Fecha {
            hora: 0,
            minuto: 0,
            segundo: 0,
            ..*self
        }
    }

    /// El dia 1 del mes, a las 0:00.
    pub fn primero_del_mes(&self) -> Fecha {
        Fecha {
            dia: 1,
            ..self.a_medianoche()
        }
    }

    /// El dia 1 del mes siguiente, a las 0:00.
    pub fn mes_siguiente(&self) -> Fecha {
        let (ano, mes) = if self.mes == 12 {
            (self.ano + 1, 1)
        } else {
            (self.ano, self.mes + 1)
        };
        Fecha {
            ano,
            mes,
            dia: 1,
            hora: 0,
            minuto: 0,
            segundo: 0,
        }
    }

    /// `dd/MM/yy`, como en Android.
    pub fn corta(&self) -> String {
        format!(
            "{:02}/{:02}/{:02}",
            self.dia,
            self.mes,
            self.ano.rem_euclid(100)
        )
    }
}

fn bisiesto(ano: i32) -> bool {
    (ano % 4 == 0 && ano % 100 != 0) || ano % 400 == 0
}

fn dias_del_mes(ano: i32, mes: u8) -> u8 {
    match mes {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if bisiesto(ano) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Los dias desde el 1-1-1970 (el algoritmo de Howard Hinnant).
fn dias_civiles(ano: i32, mes: u8, dia: u8) -> i64 {
    let y = ano as i64 - if mes <= 2 { 1 } else { 0 };
    let era = (if y >= 0 { y } else { y - 399 }) / 400;
    let yoe = y - era * 400;
    let m = mes as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + dia as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// El año, mes y dia del dia `z` desde el 1-1-1970 (Howard Hinnant).
fn civil_de_dias(z: i64) -> (i32, u8, u8) {
    let z = z + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    ((y + if m <= 2 { 1 } else { 0 }) as i32, m, d)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn se_leen_las_del_xer_y_las_iso() {
        let a = Fecha::de_xer("2026-01-05 08:00").unwrap();
        assert_eq!((a.ano, a.mes, a.dia, a.hora, a.minuto), (2026, 1, 5, 8, 0));
        // P6 a veces trae segundos: se miran los 16 primeros.
        assert_eq!(Fecha::de_xer("2026-01-05 08:00:00"), Some(a));
        let b = Fecha::de_iso("2026-02-02T08:00:00").unwrap();
        assert_eq!((b.mes, b.dia, b.hora), (2, 2, 8));
        assert_eq!(Fecha::de_iso("2026-02-02T08:00"), Some(b));
        assert_eq!(Fecha::de_iso("2026-02-02T08:00:00.000-05:00"), Some(b));
        // Caso negativo: lo que no es una fecha, o no existe.
        assert_eq!(Fecha::de_xer(""), None);
        assert_eq!(Fecha::de_xer("2026-02-30 08:00"), None);
        assert_eq!(Fecha::de_iso("ayer"), None);
        assert_eq!(Fecha::de_iso("2026-02-02 08:00:00"), None);
    }

    #[test]
    fn las_cuentas_de_dias_y_minutos() {
        let a = Fecha::de_xer("2026-01-05 08:00").unwrap();
        let b = Fecha::de_xer("2026-01-09 17:00").unwrap();
        assert_eq!(a.dias_hasta(&b), 4);
        assert_eq!(a.a_medianoche().minutos_hasta(&b), 4 * 1440 + 17 * 60);
        assert_eq!(Fecha::nueva(1970, 1, 1, 0, 0, 0).unwrap().dias(), 0);
        assert_eq!(Fecha::nueva(2000, 3, 1, 0, 0, 0).unwrap().dias(), 11_017);
        let dic = Fecha::nueva(2026, 12, 15, 9, 0, 0).unwrap();
        assert_eq!(
            dic.mes_siguiente(),
            Fecha::nueva(2027, 1, 1, 0, 0, 0).unwrap()
        );
        assert_eq!(dic.primero_del_mes().dia, 1);
        assert_eq!(a.corta(), "05/01/26");
        assert!(a < b);
    }

    #[test]
    fn de_dias_es_lo_contrario_de_dias_y_sabe_el_dia_de_la_semana() {
        for d in [-800_000, -1, 0, 1, 11_017, 20_514, 2_000_000] {
            assert_eq!(Fecha::de_dias(d).dias(), d, "{d}");
        }
        let f = Fecha::de_dias(Fecha::nueva(2024, 2, 29, 0, 0, 0).unwrap().dias());
        assert_eq!((f.ano, f.mes, f.dia), (2024, 2, 29));
        // El 1-1-1970 fue jueves; el 2-3-2026, lunes; el 8-3-2026, domingo.
        assert_eq!(Fecha::de_dias(0).dia_de_la_semana(), 4);
        let lunes = Fecha::nueva(2026, 3, 2, 8, 0, 0).unwrap();
        assert_eq!(lunes.dia_de_la_semana(), 1);
        assert_eq!(lunes.mas_dias(6).dia_de_la_semana(), 7);
        assert_eq!(lunes.mas_dias(6).dia, 8);
        // Caso negativo: antes de 1970 tambien (no da la vuelta).
        assert_eq!(Fecha::de_dias(-1).dia_de_la_semana(), 3);
    }
}
