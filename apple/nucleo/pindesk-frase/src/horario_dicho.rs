//! **Los dias y las horas de una clase, como se dicen** (Android `9407ed83`,
//! `HorarioDelAgente`): «lunes y miércoles», «de lunes a viernes», «los
//! martes», «mañana»; «8:00», «14:30», «a las 8», «8 de la tarde». Lo que no
//! se entiende es `None`: el agente pregunta, no adivina.
//!
//! Los dias van de 0 (lunes) a 6 (domingo), como en el horario del PC.

use crate::fechas::normalizar;

/// Los nombres de cada dia (es y en), por su numero.
const DIAS: [&[&str]; 7] = [
    &["lunes", "lun", "monday", "mon"],
    &["martes", "mar", "tuesday", "tue", "tues"],
    &["miercoles", "mie", "wednesday", "wed"],
    &["jueves", "jue", "thursday", "thu", "thur", "thurs"],
    &["viernes", "vie", "friday", "fri"],
    &["sabado", "sab", "saturday", "sat"],
    &["domingo", "dom", "sunday", "sun"],
];

/// El nombre corto de un dia (como lo escribe el horario).
pub const CORTOS: [&str; 7] = ["Lun", "Mar", "Mié", "Jue", "Vie", "Sáb", "Dom"];

fn palabras(t: &str) -> Vec<String> {
    normalizar(t)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(|w| w.trim_end_matches('s').to_string())
        .collect()
}

/// El dia de una palabra («lunes», «mon», «miércoles»).
fn dia_de_palabra(w: &str) -> Option<u8> {
    let w = w.trim_end_matches('s');
    DIAS.iter()
        .position(|n| n.iter().any(|x| x.trim_end_matches('s') == w))
        .map(|i| i as u8)
}

/// **Un dia dicho**: un dia de la semana, o «hoy», «mañana», «pasado
/// mañana» (con el dia de la semana de hoy, 0 lunes).
pub fn dia(t: &str, hoy: u8) -> Option<u8> {
    let n = normalizar(t.trim());
    let n = n.trim();
    match n {
        "hoy" | "today" => return Some(hoy % 7),
        "manana" | "tomorrow" => return Some((hoy + 1) % 7),
        "pasado manana" | "the day after tomorrow" => return Some((hoy + 2) % 7),
        _ => {}
    }
    let v: Vec<u8> = palabras(n)
        .iter()
        .filter_map(|w| dia_de_palabra(w))
        .collect();
    match v.as_slice() {
        [d] => Some(*d),
        _ => None,
    }
}

/// **Los dias dichos**: «lunes y miércoles», «lun, mie, vie», «de lunes a
/// viernes», «entre semana», «todos los días», «el fin de semana».
pub fn dias(t: &str, hoy: u8) -> Option<Vec<u8>> {
    let n = normalizar(t.trim());
    if n.contains("entre semana") || n.contains("weekday") || n.contains("dias laborable") {
        return Some(vec![0, 1, 2, 3, 4]);
    }
    if n.contains("fin de semana") || n.contains("weekend") {
        return Some(vec![5, 6]);
    }
    if n.contains("todos los dias") || n.contains("cada dia") || n.contains("every day") {
        return Some((0..7).collect());
    }
    let p = palabras(&n);
    // «de lunes a viernes», «lunes a jueves», «monday to friday».
    for (i, w) in p.iter().enumerate() {
        if let (Some(a), Some(sep), Some(b)) = (
            dia_de_palabra(w),
            p.get(i + 1),
            p.get(i + 2).and_then(|x| dia_de_palabra(x)),
        ) && matches!(
            sep.as_str(),
            "a" | "al" | "hasta" | "to" | "through" | "thru"
        ) && a <= b
        {
            return Some((a..=b).collect());
        }
    }
    let mut v: Vec<u8> = p.iter().filter_map(|w| dia_de_palabra(w)).collect();
    if v.is_empty()
        && let Some(d) = dia(&n, hoy)
    {
        v.push(d);
    }
    v.sort();
    v.dedup();
    (!v.is_empty()).then_some(v)
}

/// **Una hora dicha**, en minutos del dia: «8:00», «14:30», «8.30», «a las
/// 8», «8 de la tarde», «8 pm», «20h».
pub fn hora(t: &str) -> Option<u32> {
    let n = normalizar(t.trim());
    let tarde = n.contains("tarde") || n.contains("noche") || n.contains("pm");
    let digitos: String = n
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(|c| c.is_ascii_digit() || matches!(c, ':' | '.' | 'h'))
        .collect();
    let digitos = digitos.trim_end_matches(['.', 'h']);
    if digitos.is_empty() {
        return None;
    }
    let (h, m) = match digitos.split_once([':', '.', 'h']) {
        Some((h, m)) => (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?),
        None => (digitos.parse::<u32>().ok()?, 0),
    };
    if m >= 60 || h > 24 {
        return None;
    }
    let h = match h {
        1..=11 if tarde => h + 12,
        24 => 0,
        _ => h,
    };
    Some(h * 60 + m)
}

/// Unos minutos del dia como «8:05».
pub fn hhmm(minuto: u32) -> String {
    format!("{}:{:02}", minuto / 60, minuto % 60)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_dias_como_se_dicen() {
        assert_eq!(dias("lunes y miércoles", 0), Some(vec![0, 2]));
        assert_eq!(dias("de lunes a viernes", 3), Some(vec![0, 1, 2, 3, 4]));
        assert_eq!(dias("Mon, Wed and Fri", 0), Some(vec![0, 2, 4]));
        assert_eq!(dias("los martes", 0), Some(vec![1]));
        assert_eq!(dias("el fin de semana", 0), Some(vec![5, 6]));
        assert_eq!(dias("mañana", 6), Some(vec![0]));
        assert_eq!(dia("hoy", 4), Some(4));
        assert_eq!(dia("sábado", 0), Some(5));
        // Caso negativo: lo que no son dias no se adivina.
        assert_eq!(dias("cuando pueda", 0), None);
        assert_eq!(dia("lunes y martes", 0), None);
    }

    #[test]
    fn las_horas_como_se_dicen() {
        assert_eq!(hora("8:00"), Some(480));
        assert_eq!(hora("14:30"), Some(870));
        assert_eq!(hora("a las 8 de la tarde"), Some(20 * 60));
        assert_eq!(hora("8.15"), Some(495));
        assert_eq!(hora("20h"), Some(1200));
        assert_eq!(dias("mi clase de los lunes", 3), Some(vec![0]));
        assert_eq!(hhmm(495), "8:15");
        // Caso negativo.
        assert_eq!(hora("pronto"), None);
        assert_eq!(hora("25:00"), None);
        assert_eq!(hora("8:75"), None);
    }
}
