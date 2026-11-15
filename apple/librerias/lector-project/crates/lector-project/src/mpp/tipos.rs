//! Los tipos de dato de un .mpp: fechas, horas, unidades y duraciones.

use crate::bytes::u16_en;
use crate::modelo::{Conversion, Duracion, Unidad};
use crate::tiempo::{Fecha, FechaHora};

/// Dias entre 1970-01-01 y el 31 de diciembre de 1983, el origen de las fechas de Project.
const ORIGEN: i32 = 5112;

/// Solo fecha (2 bytes): dias desde 1983-12-31. 65535 = sin valor.
pub fn fecha(dias: u16) -> Option<Fecha> {
    (dias != 0xFFFF && dias != 0).then(|| Fecha(ORIGEN + dias as i32))
}

/// Fecha y hora de 4 bytes: decimas de minuto desde medianoche y dias desde 1983-12-31.
pub fn fecha_hora(b: &[u8]) -> Option<FechaHora> {
    let hora = u16_en(b, 0)?;
    let dias = u16_en(b, 2)?;
    // El dia 1 (1-ene-1984) es el «vacio» que Project deja en muchos campos.
    if dias == 0xFFFF || dias <= 1 {
        return None;
    }
    // Dias casi cero con una hora que no es de minutos enteros: basura, no una fecha.
    if dias < 100 && hora != 0xFFFF && hora % 10 != 0 {
        return None;
    }
    let minuto = if hora == 0xFFFF {
        0
    } else {
        (hora / 10) % 1440
    };
    Some(FechaHora {
        fecha: Fecha(ORIGEN + dias as i32),
        minuto,
    })
}

/// Solo hora (2 bytes): decimas de minuto -> minutos del dia.
pub fn hora(v: u16) -> u16 {
    (v / 10) % 1440
}

/// Codigo de unidad de tiempo; `None` = «la unidad por defecto del proyecto» (codigo 21).
/// El segundo valor dice si la duracion es estimada (bit 0x20).
pub fn unidad(codigo: u16) -> (Option<Unidad>, bool) {
    let estimada = codigo & 0x20 != 0;
    let u = match codigo & 0x1F {
        3 => Unidad::Minutos,
        4 => Unidad::MinutosT,
        5 => Unidad::Horas,
        6 => Unidad::HorasT,
        7 => Unidad::Dias,
        8 => Unidad::DiasT,
        9 => Unidad::Semanas,
        10 => Unidad::SemanasT,
        11 => Unidad::Meses,
        12 => Unidad::MesesT,
        19 => Unidad::Porcentaje,
        20 => Unidad::PorcentajeT,
        21 => return (None, estimada),
        _ => Unidad::Dias,
    };
    (Some(u), estimada)
}

/// Una duracion guardada en decimas de minuto, expresada en su unidad. -1 = sin valor.
pub fn duracion(decimas: i32, u: Unidad, conv: &Conversion) -> Option<Duracion> {
    (decimas != -1).then(|| posposicion(decimas, u, conv))
}

/// Como `duracion`, pero sin valor especial: en una posposicion, -1 es un adelanto minimo.
pub fn posposicion(decimas: i32, u: Unidad, conv: &Conversion) -> Duracion {
    let d = decimas as f64;
    let valor = if u.es_porcentaje() {
        d
    } else {
        conv.desde_minutos(d / 10.0, u)
    };
    Duracion::nueva(valor, u)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn fechas() {
        assert_eq!(
            fecha_hora(&[0xC0, 0x12, 0x51, 0x20]).unwrap().to_string(),
            "2006-08-25T08:00"
        );
        for dias in [0u16, 1, 0xFFFF] {
            let b = [0xC0, 0x12, dias as u8, (dias >> 8) as u8];
            assert_eq!(fecha_hora(&b), None);
        }
        assert_eq!(fecha(1).unwrap().to_string(), "1984-01-01");
        assert_eq!(fecha_hora(&[1, 0, 50, 0]), None);
        assert_eq!(fecha_hora(&[1, 2]), None);
    }

    #[test]
    fn duraciones() {
        let c = Conversion::default();
        assert_eq!(duracion(4800, Unidad::Dias, &c).unwrap().valor, 1.0);
        assert_eq!(duracion(4800, Unidad::Horas, &c).unwrap().valor, 8.0);
        assert_eq!(duracion(14_400, Unidad::DiasT, &c).unwrap().valor, 1.0);
        assert_eq!(duracion(-1, Unidad::Dias, &c), None);
        let cero = Conversion {
            minutos_dia: 0.0,
            minutos_semana: 0.0,
            dias_mes: 0.0,
        };
        assert_eq!(duracion(4800, Unidad::Dias, &cero).unwrap().valor, 0.0);
    }

    #[test]
    fn unidades() {
        assert_eq!(unidad(7).0, Some(Unidad::Dias));
        assert_eq!(unidad(5).0, Some(Unidad::Horas));
        assert_eq!(unidad(9).0, Some(Unidad::Semanas));
        assert_eq!(unidad(39), (Some(Unidad::Dias), true));
        assert_eq!(unidad(21).0, None);
    }
}
