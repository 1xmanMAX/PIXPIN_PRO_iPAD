//! **Programadas** (Windows 0.25.13, `pindesk_proyecto::programadas`): lo
//! que va a sonar, en secciones: primero las vencidas y luego cada dia (Hoy,
//! Mañana, «Martes 15 dic»…), de la mas temprana a la mas tarde. El Mac lo
//! ensena en la campana de Tareas.

use pindesk_proyecto::programadas::{self, Grupo, Programada, Tipo};

/// Una fila que poner en su seccion: su hora en milisegundos **locales** y
/// su texto (para ordenar las de la misma hora).
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct FilaProgramada {
    pub hora_local: i64,
    pub texto: String,
}

/// Una seccion: `grupo` es "vencidas", "hoy", "manana" o "dia" (con `dias`
/// desde el 1-ene-1970 y `semana`, 0 lunes … 6 domingo); `filas`, los
/// sitios de las filas dadas, en orden.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SeccionProgramada {
    pub grupo: String,
    pub dias: i64,
    pub semana: u8,
    pub dia_del_mes: u8,
    pub mes: u8,
    pub filas: Vec<u32>,
}

/// **Las secciones de Programadas** de `filas` a `ahora_local`.
#[uniffi::export]
pub fn programadas_en_secciones(filas: Vec<FilaProgramada>, ahora_local: i64) -> Vec<SeccionProgramada> {
    let todas = filas
        .into_iter()
        .enumerate()
        .map(|(i, f)| Programada {
            lista: 0,
            indice: i,
            crudo: String::new(),
            texto: f.texto,
            hora: f.hora_local,
            tipo: Tipo::Recordatorio,
            subtarea: false,
        })
        .collect();
    programadas::secciones(todas, ahora_local)
        .into_iter()
        .map(|s| {
            let (grupo, dias) = match s.grupo {
                Grupo::Vencidas => ("vencidas", ahora_local.div_euclid(86_400_000)),
                Grupo::Hoy => ("hoy", ahora_local.div_euclid(86_400_000)),
                Grupo::Manana => ("manana", ahora_local.div_euclid(86_400_000) + 1),
                Grupo::OtroDia(d) => ("dia", d),
            };
            let f = pindesk_proyecto::mini::Fecha::de_dias(dias);
            SeccionProgramada {
                grupo: grupo.into(),
                dias,
                semana: programadas::dia_de_la_semana(dias) as u8,
                dia_del_mes: f.dia,
                mes: f.mes,
                filas: s.filas.iter().map(|p| p.indice as u32).collect(),
            }
        })
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const DIA: i64 = 86_400_000;

    #[test]
    fn vencidas_hoy_manana_y_otro_dia() {
        // El 8-dic-2026 (martes) a las 12:00, en ms locales.
        let hoy = pindesk_proyecto::mini::Fecha { anio: 2026, mes: 12, dia: 8 }.dias();
        let ahora = hoy * DIA + 12 * 3_600_000;
        let filas = vec![
            FilaProgramada { hora_local: ahora + 3 * DIA, texto: "viernes".into() },
            FilaProgramada { hora_local: ahora - 60_000, texto: "vencida".into() },
            FilaProgramada { hora_local: ahora + DIA, texto: "manana".into() },
            FilaProgramada { hora_local: ahora + 60_000, texto: "b".into() },
            FilaProgramada { hora_local: ahora + 60_000, texto: "a".into() },
        ];
        let s = programadas_en_secciones(filas, ahora);
        let grupos: Vec<&str> = s.iter().map(|s| s.grupo.as_str()).collect();
        assert_eq!(grupos, ["vencidas", "hoy", "manana", "dia"]);
        assert_eq!(s[1].filas, [4, 3]);
        assert_eq!(s[3].semana, 4);
        assert_eq!((s[3].dia_del_mes, s[3].mes), (11, 12));
    }
}
