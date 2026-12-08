//! **El recordatorio de llamada, directo** (Android `46c5bec7`, 6-dic-2026,
//! el usuario: «hoy requiere grabar nota de voz y mantener pulsado; hazlo
//! directo»). Desde Tareas: mantener pulsado el telefono y hablar, soltar y
//! elegir cuando con un atajo. Lo que queda es lo de siempre: una nota de voz
//! con hora (`recuerdaEn`), que a su hora suena como una llamada.
//!
//! Aqui va solo lo puro (`RecordatorioDeLlamada.atajos`/`horaDe` del movil):
//! que atajos se ofrecen y a que hora cae cada uno. Las horas son **locales**
//! (milisegundos de la pared, `pindesk_shell::entorno::ahora_local_ms`);
//! quien guarda las pasa a UTC.

/// Los atajos de «¿cuando te llamo?», en el orden en que salen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Atajo {
    En10Min,
    En1H,
    EstaTarde,
    Manana8,
    /// «Fecha y hora…»: la elige el usuario.
    Fecha,
}

impl Atajo {
    pub const TODOS: [Atajo; 5] = [
        Atajo::En10Min,
        Atajo::En1H,
        Atajo::EstaTarde,
        Atajo::Manana8,
        Atajo::Fecha,
    ];
}

/// La hora de la tarde de «Esta tarde».
pub const HORA_DE_LA_TARDE: i64 = 18;

const MINUTO: i64 = 60_000;
const HORA: i64 = 60 * MINUTO;
const DIA: i64 = 24 * HORA;

/// **Los atajos que tienen sentido ahora**: «Esta tarde» solo hasta media
/// hora antes de las 18:00 (luego ya no es «esta tarde»). «Fecha y hora…»
/// siempre, para todo lo demas.
pub fn atajos(ahora_local_ms: i64) -> Vec<Atajo> {
    Atajo::TODOS
        .into_iter()
        .filter(|&a| a != Atajo::EstaTarde || hora_de(a, ahora_local_ms).is_some())
        .collect()
}

/// La hora local de un atajo; `None` para «Fecha y hora…» (la elige el
/// usuario) o si ya no vale. Los segundos, a cero.
pub fn hora_de(a: Atajo, ahora_local_ms: i64) -> Option<i64> {
    let base = ahora_local_ms - ahora_local_ms.rem_euclid(MINUTO);
    let dia = ahora_local_ms - ahora_local_ms.rem_euclid(DIA);
    match a {
        Atajo::En10Min => Some(base + 10 * MINUTO),
        Atajo::En1H => Some(base + HORA),
        Atajo::EstaTarde => {
            let tarde = dia + HORA_DE_LA_TARDE * HORA;
            (ahora_local_ms + 30 * MINUTO < tarde).then_some(tarde)
        }
        Atajo::Manana8 => Some(dia + DIA + 8 * HORA),
        Atajo::Fecha => None,
    }
}

/// El nombre del fichero de la nota de una llamada grabada a la hora local
/// `ahora_local_ms`: `llamada-2026-12-06-1007.m4a`. Es el nombre de la nota
/// en el chat; quien «llama» se apunta aparte.
pub fn nombre_de_fichero(ahora_local_ms: i64) -> String {
    let f = crate::mini::Fecha::de_ms_locales(ahora_local_ms);
    let min = ahora_local_ms.rem_euclid(DIA) / MINUTO;
    format!(
        "llamada-{:04}-{:02}-{:02}-{:02}{:02}.m4a",
        f.anio,
        f.mes,
        f.dia,
        min / 60,
        min % 60
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// 6-dic-2026 a la hora local dada.
    fn el_6(h: i64, m: i64, s: i64) -> i64 {
        let dias = crate::mini::Fecha {
            anio: 2026,
            mes: 12,
            dia: 6,
        }
        .dias();
        dias * DIA + h * HORA + m * MINUTO + s * 1000
    }

    #[test]
    fn los_atajos_de_la_llamada_dan_su_hora() {
        let ahora = el_6(10, 7, 33);
        assert_eq!(atajos(ahora), Atajo::TODOS);
        assert_eq!(hora_de(Atajo::En10Min, ahora), Some(el_6(10, 17, 0)));
        assert_eq!(hora_de(Atajo::En1H, ahora), Some(el_6(11, 7, 0)));
        assert_eq!(hora_de(Atajo::EstaTarde, ahora), Some(el_6(18, 0, 0)));
        assert_eq!(hora_de(Atajo::Manana8, ahora), Some(el_6(24 + 8, 0, 0)));
        assert_eq!(hora_de(Atajo::Fecha, ahora), None);
    }

    #[test]
    fn a_las_cinco_y_tres_cuartos_ya_no_es_esta_tarde() {
        let ahora = el_6(17, 45, 0);
        assert!(!atajos(ahora).contains(&Atajo::EstaTarde));
        assert_eq!(hora_de(Atajo::EstaTarde, ahora), None);
        // Y a las 17:29 aun si.
        assert!(atajos(el_6(17, 29, 0)).contains(&Atajo::EstaTarde));
    }

    #[test]
    fn el_nombre_lleva_el_dia_y_la_hora() {
        assert_eq!(
            nombre_de_fichero(el_6(10, 7, 33)),
            "llamada-2026-12-06-1007.m4a"
        );
        assert_eq!(
            nombre_de_fichero(el_6(0, 0, 0)),
            "llamada-2026-12-06-0000.m4a"
        );
    }
}
