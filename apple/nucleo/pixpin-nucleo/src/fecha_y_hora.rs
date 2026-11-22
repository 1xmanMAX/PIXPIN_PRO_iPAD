//! **La hoja de elegir día y hora en el Mac** (Windows fee52fc5,
//! `hoja_fecha.rs`; Android 0.242 `ui/fecha`): Swift solo pinta lo que sale
//! de aquí. Las cuentas son las de `pindesk_ui::fecha_y_hora` (los atajos y
//! a qué momento va cada uno, el calendario del mes desde el primer día de
//! la semana de cada idioma, las horas frecuentes que aún sirven y el
//! resumen en vivo «Mañana, dom 22, a las 9:00»).
//!
//! Todo va en **hora local, en milisegundos** (lo que Swift saca de
//! `Date` más el desfase de su zona).

use std::sync::Arc;

use pindesk_store::idioma::Catalogo;
use pindesk_ui::fecha_y_hora as fy;

use crate::textos::CatalogoDeTextos;

/// Un atajo de la fila de arriba: su texto y a qué momento va.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct AtajoDeFecha {
    pub titulo: String,
    pub momento: i64,
}

/// Un día del calendario.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct DiaDeLaHoja {
    /// Días desde el 1-1-1970.
    pub dia: i64,
    pub numero: u32,
    pub hoy: bool,
    pub elegido: bool,
    /// Si se puede elegir (no ha pasado).
    pub elegible: bool,
}

/// Una semana del calendario: siete huecos, `None` los de fuera del mes.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct SemanaDeLaHoja {
    pub dias: Vec<Option<DiaDeLaHoja>>,
}

/// **Todo lo que pinta la hoja** para `momento` con el mes `anio`/`mes`
/// a la vista.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct VistaDeLaHoja {
    pub atajos: Vec<AtajoDeFecha>,
    /// «noviembre 2026».
    pub titulo_del_mes: String,
    pub anio: i32,
    pub mes: u32,
    /// Las iniciales de los días, desde el primero de la semana del idioma.
    pub dias_de_la_semana: Vec<String>,
    pub semanas: Vec<SemanaDeLaHoja>,
    pub hay_mes_anterior: bool,
    /// Las horas frecuentes que aún sirven el día elegido.
    pub horas: Vec<u32>,
    pub hora: u32,
    pub minuto: u32,
    /// «Mañana, dom 22, a las 9:00».
    pub resumen: String,
    /// Si el momento elegido no ha pasado.
    pub vale: bool,
}

fn patron(t: &Catalogo, clave: &str, huecos: &[&str]) -> String {
    let mut a = fluent_bundle::FluentArgs::new();
    for h in huecos {
        a.set(*h, format!("{{{h}}}"));
    }
    t.t_args(clave, &a)
}

fn textos_de(t: &Catalogo) -> fy::Textos {
    let semana = |prefijo: &str| std::array::from_fn(|i| t.t(&format!("{prefijo}{i}")));
    fy::Textos {
        hoy: t.t("fecha-hoy"),
        manana: t.t("fecha-manana"),
        con_relativo: patron(t, "fecha-resumen-relativo", &["relativo", "dia", "hora"]),
        sin_relativo: patron(t, "fecha-resumen", &["dia", "hora"]),
        dia: patron(t, "fecha-dia", &["semana", "numero"]),
        dia_y_mes: patron(t, "fecha-dia-mes", &["semana", "numero", "mes"]),
        semana_corta: semana("tareas-dia-"),
        semana_larga: semana("galeria-dia-"),
        meses: std::array::from_fn(|i| t.t(&format!("fecha-mes-{}", i + 1))),
    }
}

/// El primer día de la semana del calendario en cada idioma (0 lunes, 6
/// domingo), como Windows.
fn primer_dia(etiqueta: &str) -> u8 {
    match etiqueta {
        "en-US" | "pt-BR" | "ja-JP" | "ko-KR" | "zh-CN" | "hi-IN" | "id-ID" | "ar-SA" => 6,
        _ => 0,
    }
}

/// **El momento con que se abre la hoja**: el que traía (si sirve) o el
/// siguiente cuarto de hora.
#[uniffi::export]
pub fn fecha_inicio(inicial: Option<i64>, ahora: i64) -> i64 {
    fy::inicio(inicial, ahora)
}

/// El momento con otro día (la misma hora).
#[uniffi::export]
pub fn fecha_con_dia(momento: i64, dia: i64) -> i64 {
    fy::con_dia(momento, dia)
}

/// El momento con otra hora (el mismo día).
#[uniffi::export]
pub fn fecha_con_hora(momento: i64, hora: u32, minuto: u32) -> i64 {
    fy::con_hora(momento, hora, minuto)
}

/// **Lo escrito en la caja de la hoja, a un momento** (Windows 72a39366):
/// «10 min», «2 h», «18:30», «mañana a las 9»…; `None` si no se entiende o
/// ya paso.
#[uniffi::export]
pub fn fecha_escrita(texto: String, ahora: i64) -> Option<i64> {
    fy::escrito(&texto, ahora).or_else(|| {
        let m = pindesk_frase::fechas::interpretar(&texto, pindesk_frase::fechas::Momento::de_ms_locales(ahora)).ok()?;
        let ms = (m.dia * 1440 + i64::from(m.minuto)) * fy::MINUTO_MS;
        fy::vale(ms, ahora).then_some(ms)
    })
}

/// **La hoja de `momento`** con el mes `anio`/`mes` a la vista (0 en los
/// dos: el del momento), en el idioma de `textos`.
#[uniffi::export]
pub fn vista_de_la_hoja_de_fecha(
    momento: i64,
    anio: i32,
    mes: u32,
    ahora: i64,
    textos: Arc<CatalogoDeTextos>,
) -> VistaDeLaHoja {
    let t = textos.catalogo();
    let tx = textos_de(t);
    let primero = primer_dia(&textos.etiqueta());
    let m = if mes == 0 {
        fy::Mes::de(momento)
    } else {
        fy::Mes::de_dia(fy::dia_de(anio, mes.clamp(1, 12), 1))
    };
    let (a, me, _) = fy::fecha_de(m.primero());
    let hoy = fy::dia_del(ahora);
    let elegido = fy::dia_del(momento);
    let semanas = fy::semanas_del_mes(m, primero)
        .into_iter()
        .map(|s| SemanaDeLaHoja {
            dias: s
                .into_iter()
                .map(|d| {
                    d.map(|d| DiaDeLaHoja {
                        dia: d,
                        numero: fy::fecha_de(d).2,
                        hoy: d == hoy,
                        elegido: d == elegido,
                        elegible: fy::dia_elegible(d, ahora),
                    })
                })
                .collect(),
        })
        .collect();
    let minuto = fy::minuto_del_dia(momento);
    VistaDeLaHoja {
        atajos: fy::atajos(ahora)
            .into_iter()
            .map(|(k, ms)| AtajoDeFecha { titulo: t.t(k.clave()), momento: ms })
            .collect(),
        titulo_del_mes: format!("{} {a}", t.t(&format!("fecha-mes-{me}"))),
        anio: a,
        mes: me,
        dias_de_la_semana: fy::dias_de_la_semana(primero)
            .into_iter()
            .map(|d| tx.semana_corta[usize::from(d)].clone())
            .collect(),
        semanas,
        hay_mes_anterior: fy::hay_mes_anterior(m, ahora),
        horas: fy::horas_frecuentes(elegido, ahora),
        hora: minuto / 60,
        minuto: minuto % 60,
        resumen: fy::resumen(momento, ahora, &tx),
        vale: fy::vale(momento, ahora),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_hoja_dice_el_resumen_y_el_calendario_en_su_idioma() {
        // Sábado 21-nov-2026, 10:00 (hora local).
        let ahora = fy::en(fy::dia_de(2026, 11, 21), 10, 0);
        let manana = fy::en(fy::dia_de(2026, 11, 22), 9, 0);
        let es = CatalogoDeTextos::nuevo("es-ES".into(), "es_ES".into());
        let v = vista_de_la_hoja_de_fecha(manana, 0, 0, ahora, es);
        assert_eq!(v.resumen, "Mañana, dom 22, a las 9:00");
        assert!(v.vale);
        assert_eq!((v.anio, v.mes, v.hora, v.minuto), (2026, 11, 9, 0));
        assert_eq!(v.dias_de_la_semana[0], "lun");
        assert!(!v.atajos.is_empty());
        // Lo escrito: «10 min» desde las 10:00, y lo que no se entiende, nada.
        assert_eq!(fecha_escrita("10 min".into(), ahora), Some(fy::en(fy::dia_de(2026, 11, 21), 10, 10)));
        assert_eq!(fecha_escrita("patata".into(), ahora), None);
        let dias: Vec<&DiaDeLaHoja> = v.semanas.iter().flat_map(|s| s.dias.iter().flatten()).collect();
        assert_eq!(dias.len(), 30);
        assert!(dias.iter().any(|d| d.hoy && d.numero == 21));
        assert!(dias.iter().any(|d| d.elegido && d.numero == 22));
        // Caso negativo: lo que ya paso no se elige ni vale.
        assert!(!dias.iter().find(|d| d.numero == 20).unwrap().elegible);
        let antes = fy::en(fy::dia_de(2026, 11, 20), 9, 0);
        assert!(!vista_de_la_hoja_de_fecha(antes, 0, 0, ahora, CatalogoDeTextos::nuevo("es-ES".into(), "es_ES".into())).vale);
        // En inglés la semana empieza en domingo.
        let en = CatalogoDeTextos::nuevo("en-US".into(), "en_US".into());
        let v = vista_de_la_hoja_de_fecha(manana, 2026, 12, ahora, en);
        assert_eq!(v.mes, 12);
        assert_eq!(v.semanas[0].dias.len(), 7);
        assert_eq!(fecha_con_hora(fecha_con_dia(manana, fy::dia_de(2026, 11, 25)), 18, 30),
                   fy::en(fy::dia_de(2026, 11, 25), 18, 30));
    }
}
