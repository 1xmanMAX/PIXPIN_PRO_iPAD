//! **Lo que decide la hoja de elegir dia y hora** (Android 0.242,
//! `ui/fecha/FechaYHora.kt`, 21-nov-2026). El usuario, de los selectores del
//! sistema al pedir que una tarea le llame: «el orden de los pasos esta bien;
//! lo que quiero es una interfaz mucho mejor en general».
//!
//! La hoja del PC (`apps/pindesk/src/hoja_fecha.rs`) solo pinta lo que sale de
//! aqui: los atajos y a que momento va cada uno, las semanas del mes del
//! calendario, las horas frecuentes que aun sirven, el resumen que se lee en
//! vivo («Mañana, dom 22, a las 9:00») y como se mueven las dos ruedas con la
//! rueda del raton y con el teclado ([`Hoja`]). Aparte para probarlo con un
//! reloj fijo.
//!
//! Todo va en **hora local, en milisegundos** (los de
//! `pindesk_shell::entorno::ahora_local_ms` y los de `recordatorios`): es la
//! que el usuario piensa y la que guardan las tareas (`⏰`). Los dias son
//! dias desde el 1-1-1970 ([`dia_de`]) y la semana empieza en lunes (0).

/// Un minuto, una hora y un dia, en milisegundos.
pub const MINUTO_MS: i64 = 60_000;
pub const HORA_MS: i64 = 60 * MINUTO_MS;
pub const DIA_MS: i64 = 24 * HORA_MS;

/// La hora de «esta tarde»: la misma que el atajo de los recordatorios del
/// chat («Esta tarde (18:00)»).
pub const HORA_DE_LA_TARDE: u32 = 18;

/// La hora de «mañana» y de «el lunes»: la de empezar el dia.
pub const HORA_DE_LA_MANANA: u32 = 9;

/// «Esta tarde» deja de ofrecerse media hora antes: a las 17:45 nadie la
/// elige para dentro de un cuarto de hora.
pub const MARGEN_DE_LA_TARDE_MIN: i64 = 30;

/// Las horas que mas se eligen, como chips encima de las ruedas.
pub const HORAS_FRECUENTES: [u32; 6] = [8, 9, 12, 15, 18, 20];

/// Los minutos de la rueda van de cinco en cinco. Un minuto suelto (el de
/// «En 15 min» a las 10:47) se respeta hasta que se mueve la rueda.
pub const PASO_DE_MINUTOS: u32 = 5;

/// **Los atajos**: lo que uno contesta de verdad a «¿cuando?». El orden es
/// el de la fila.
///
/// Los de «dentro de un rato» van primero y son mas (21-nov-2026, el dueno:
/// «mejorar la interfaz para poner la hora de una tarea, por ejemplo que me
/// llame en 10 minutos»): 5, 10, 15 y 30 minutos y una hora. El movil solo
/// trae 15 minutos y una hora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Atajo {
    En5Min,
    En10Min,
    En15Min,
    En30Min,
    En1Hora,
    EstaTarde,
    Manana,
    ElLunes,
}

impl Atajo {
    pub const TODOS: [Atajo; 8] = [
        Atajo::En5Min,
        Atajo::En10Min,
        Atajo::En15Min,
        Atajo::En30Min,
        Atajo::En1Hora,
        Atajo::EstaTarde,
        Atajo::Manana,
        Atajo::ElLunes,
    ];

    /// La clave de su texto en el catalogo.
    pub fn clave(self) -> &'static str {
        match self {
            Atajo::En5Min => "fecha-atajo-5-min",
            Atajo::En10Min => "fecha-atajo-10-min",
            Atajo::En15Min => "fecha-atajo-15-min",
            Atajo::En30Min => "fecha-atajo-30-min",
            Atajo::En1Hora => "fecha-atajo-1-hora",
            Atajo::EstaTarde => "fecha-atajo-esta-tarde",
            Atajo::Manana => "fecha-atajo-manana",
            Atajo::ElLunes => "fecha-atajo-lunes",
        }
    }

    /// Los minutos desde ahora de los de «dentro de un rato»; `None` los de
    /// una hora del dia. La hoja los pone en su propia fila, la primera.
    pub fn minutos(self) -> Option<i64> {
        match self {
            Atajo::En5Min => Some(5),
            Atajo::En10Min => Some(10),
            Atajo::En15Min => Some(15),
            Atajo::En30Min => Some(30),
            Atajo::En1Hora => Some(60),
            Atajo::EstaTarde | Atajo::Manana | Atajo::ElLunes => None,
        }
    }
}

// ------------------------------------------------------------ el calendario

/// El dia (desde el 1-1-1970) de una fecha civil. El de Howard Hinnant.
pub fn dia_de(anio: i32, mes: u32, dia: u32) -> i64 {
    let y = i64::from(anio) - i64::from(mes <= 2);
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = i64::from(mes);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(dia) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// La fecha civil `(año, mes, dia)` de un dia desde el 1-1-1970.
pub fn fecha_de(dia: i64) -> (i32, u32, u32) {
    let z = dia + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y as i32, m, d)
}

/// El dia de la semana, 0 el lunes y 6 el domingo (el 1-1-1970 fue jueves).
pub fn dia_de_la_semana(dia: i64) -> u8 {
    (dia + 3).rem_euclid(7) as u8
}

/// Cuantos dias tiene un mes.
pub fn dias_del_mes(anio: i32, mes: u32) -> u32 {
    match mes {
        2 if (anio % 4 == 0 && anio % 100 != 0) || anio % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Un mes del calendario.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mes {
    pub anio: i32,
    /// De 1 a 12.
    pub mes: u32,
}

impl Mes {
    /// El mes de un dia.
    pub fn de_dia(dia: i64) -> Mes {
        let (anio, mes, _) = fecha_de(dia);
        Mes { anio, mes }
    }

    /// El mes de un momento (ms locales).
    pub fn de(ms: i64) -> Mes {
        Mes::de_dia(dia_del(ms))
    }

    pub fn siguiente(self) -> Mes {
        if self.mes == 12 {
            Mes {
                anio: self.anio + 1,
                mes: 1,
            }
        } else {
            Mes {
                mes: self.mes + 1,
                ..self
            }
        }
    }

    pub fn anterior(self) -> Mes {
        if self.mes == 1 {
            Mes {
                anio: self.anio - 1,
                mes: 12,
            }
        } else {
            Mes {
                mes: self.mes - 1,
                ..self
            }
        }
    }

    /// El dia 1 del mes.
    pub fn primero(self) -> i64 {
        dia_de(self.anio, self.mes, 1)
    }

    pub fn dias(self) -> u32 {
        dias_del_mes(self.anio, self.mes)
    }
}

/// El dia de un momento.
pub fn dia_del(ms: i64) -> i64 {
    ms.div_euclid(DIA_MS)
}

/// El minuto del dia (0..1440) de un momento.
pub fn minuto_del_dia(ms: i64) -> u32 {
    (ms.rem_euclid(DIA_MS) / MINUTO_MS) as u32
}

/// El momento de un dia a una hora.
pub fn en(dia: i64, hora: u32, minuto: u32) -> i64 {
    dia * DIA_MS + i64::from(hora.min(23)) * HORA_MS + i64::from(minuto.min(59)) * MINUTO_MS
}

/// **Las semanas de un mes**, de `primer_dia` (0 lunes, 6 domingo) a su
/// vispera: cada una con sus siete casillas, `None` las de fuera del mes.
/// Entre cuatro y seis semanas, segun caiga.
pub fn semanas_del_mes(mes: Mes, primer_dia: u8) -> Vec<[Option<i64>; 7]> {
    let uno = mes.primero();
    let huecos = (i64::from(dia_de_la_semana(uno)) - i64::from(primer_dia)).rem_euclid(7) as usize;
    let mut celdas: Vec<Option<i64>> = vec![None; huecos];
    celdas.extend((0..i64::from(mes.dias())).map(|d| Some(uno + d)));
    while celdas.len() % 7 != 0 {
        celdas.push(None);
    }
    celdas
        .chunks(7)
        .map(|c| [c[0], c[1], c[2], c[3], c[4], c[5], c[6]])
        .collect()
}

/// Los dias de la semana en el orden del calendario, desde `primer_dia`.
pub fn dias_de_la_semana(primer_dia: u8) -> [u8; 7] {
    let mut v = [0u8; 7];
    for (k, d) in v.iter_mut().enumerate() {
        *d = ((usize::from(primer_dia) + k) % 7) as u8;
    }
    v
}

// --------------------------------------------------------------- las cuentas

/// Lo que cuenta de «ahora»: sin segundos, que ni se ven ni se eligen.
pub fn minuto(ms: i64) -> i64 {
    ms - ms.rem_euclid(MINUTO_MS)
}

/// El momento de un atajo, o `None` si ahora no tiene sentido: «esta tarde»
/// cuando ya casi es (o fue) la tarde, y «el lunes» cuando el lunes es
/// mañana (seria el mismo boton dos veces).
pub fn momento_de(a: Atajo, ahora: i64) -> Option<i64> {
    let ya = minuto(ahora);
    let hoy = dia_del(ya);
    match a {
        Atajo::En5Min | Atajo::En10Min | Atajo::En15Min | Atajo::En30Min | Atajo::En1Hora => {
            a.minutos().map(|n| ya + n * MINUTO_MS)
        }
        Atajo::EstaTarde => {
            let tarde = en(hoy, HORA_DE_LA_TARDE, 0);
            (ya + MARGEN_DE_LA_TARDE_MIN * MINUTO_MS < tarde).then_some(tarde)
        }
        Atajo::Manana => Some(en(hoy + 1, HORA_DE_LA_MANANA, 0)),
        Atajo::ElLunes => {
            // El lunes que viene: si hoy es lunes, el de la semana que viene.
            let faltan = match dia_de_la_semana(hoy) {
                0 => 7,
                d => 7 - i64::from(d),
            };
            (faltan != 1).then(|| en(hoy + faltan, HORA_DE_LA_MANANA, 0))
        }
    }
}

/// Los atajos que se ofrecen ahora, con su momento, en el orden de la fila.
pub fn atajos(ahora: i64) -> Vec<(Atajo, i64)> {
    Atajo::TODOS
        .into_iter()
        .filter_map(|a| momento_de(a, ahora).map(|m| (a, m)))
        .collect()
}

/// **Donde empieza la hoja**: en la hora que ya tenia si aun no paso; si no,
/// en la proxima hora en punto (nadie pide un recordatorio para ahora mismo).
pub fn inicio(inicial: Option<i64>, ahora: i64) -> i64 {
    match inicial.map(minuto) {
        Some(m) if m > ahora => m,
        _ => {
            let siguiente = minuto(ahora) + HORA_MS;
            siguiente - siguiente.rem_euclid(HORA_MS)
        }
    }
}

/// **La hora que propone la tarea del menu rapido** (Android `28ca0568`,
/// `TareaDelMenu.horaPropuesta`): la proxima en punto con al menos media
/// hora por delante (las 10:00 a las 9:20; las 11:00 a las 9:40).
pub fn hora_propuesta(ahora: i64) -> i64 {
    let mas = minuto(ahora) + 30 * MINUTO_MS;
    mas - mas.rem_euclid(HORA_MS) + HORA_MS
}

/// Los dias de la rueda del dia de la tarea del menu rapido: de hoy a dos
/// meses (el 0 es hoy).
pub const DIAS_DE_RUEDA: i64 = 60;

/// Una hora que ya paso, al dia siguiente a la misma hora; si aun asi no
/// vale, dentro de un minuto.
pub fn al_futuro(hora: i64, ahora: i64) -> i64 {
    if hora > ahora {
        hora
    } else if hora + DIA_MS > ahora {
        hora + DIA_MS
    } else {
        minuto(ahora) + MINUTO_MS
    }
}

/// Si `momento` se puede elegir: tiene que ser despues de `ahora` (un
/// recordatorio en el pasado no suena).
pub fn vale(momento: i64, ahora: i64) -> bool {
    momento > ahora
}

/// El mismo momento en otro `dia`, con la misma hora: al cambiar el dia, la
/// hora elegida no se pierde.
pub fn con_dia(momento: i64, dia: i64) -> i64 {
    dia * DIA_MS + momento.rem_euclid(DIA_MS)
}

/// El mismo momento a otra hora del mismo dia.
pub fn con_hora(momento: i64, hora: u32, minuto: u32) -> i64 {
    en(dia_del(momento), hora, minuto)
}

/// Las horas frecuentes que aun sirven en `dia`: hoy, solo las que no han
/// pasado.
pub fn horas_frecuentes(dia: i64, ahora: i64) -> Vec<u32> {
    HORAS_FRECUENTES
        .into_iter()
        .filter(|&h| vale(en(dia, h, 0), ahora))
        .collect()
}

/// Si se puede elegir `dia` en el calendario: hoy o despues.
pub fn dia_elegible(dia: i64, ahora: i64) -> bool {
    dia >= dia_del(ahora)
}

/// Si se puede ir al mes anterior: no a uno que ya paso entero.
pub fn hay_mes_anterior(mes: Mes, ahora: i64) -> bool {
    mes > Mes::de(ahora)
}

// ------------------------------------------------------------ lo escrito

/// Lo mas lejos que se acepta escribir: un año.
const TOPE_ESCRITO_MS: i64 = 366 * DIA_MS;

/// Minusculas y sin tildes de las letras latinas: «10 MINUTOS», «en 2 días».
fn sin_tildes(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ş' => 's',
            otro => otro,
        })
        .collect()
}

/// Las palabras que no cambian nada: «en», «dentro de», «in», «dans»,
/// «через», «後»… en los catorce idiomas.
fn es_relleno(p: &str) -> bool {
    matches!(
        p,
        "en" | "dentro"
            | "de"
            | "in"
            | "dans"
            | "em"
            | "tra"
            | "fra"
            | "через"
            | "after"
            | "later"
            | "sonra"
            | "icinde"
            | "बाद"
            | "में"
            | "lagi"
            | "dalam"
            | "后"
            | "後"
            | "후"
            | "뒤"
            | "بعد"
            | "خلال"
            | "y"
            | "and"
            | "et"
            | "e"
            | "und"
            | "и"
            | "ve"
            | "dan"
            | "a"
            | "las"
            | "at"
            | "um"
            | "alle"
            | "as"
            | "the"
    )
}

/// Los minutos de una unidad escrita («min», «horas», «Stunden», «分»…).
fn unidad(p: &str) -> Option<i64> {
    const MIN: &[&str] = &[
        "m",
        "min",
        "mins",
        "minuto",
        "minutos",
        "minute",
        "minutes",
        "minuten",
        "minuti",
        "minutas",
        "mnt",
        "dk",
        "dakika",
        "мин",
        "минута",
        "минуты",
        "минут",
        "menit",
        "मिनट",
        "دقيقة",
        "دقائق",
        "دقيقه",
        "분",
    ];
    const HORA: &[&str] = &[
        "h",
        "hr",
        "hrs",
        "hora",
        "horas",
        "hour",
        "hours",
        "heure",
        "heures",
        "stunde",
        "stunden",
        "std",
        "ora",
        "ore",
        "saat",
        "ч",
        "час",
        "часа",
        "часов",
        "jam",
        "घंटा",
        "घंटे",
        "ساعة",
        "ساعات",
        "시간",
    ];
    const DIA: &[&str] = &[
        "d",
        "dia",
        "dias",
        "day",
        "days",
        "jour",
        "jours",
        "tag",
        "tage",
        "tagen",
        "giorno",
        "giorni",
        "gun",
        "день",
        "дня",
        "дней",
        "hari",
        "दिन",
        "يوم",
        "أيام",
        "일",
    ];
    if MIN.contains(&p) || p.starts_with('分') {
        Some(1)
    } else if HORA.contains(&p)
        || ["時間", "小时", "小時", "个小时", "個小時"]
            .iter()
            .any(|u| p.starts_with(u))
    {
        Some(60)
    } else if DIA.contains(&p) || p.starts_with('日') || p.starts_with('天') {
        Some(1440)
    } else {
        None
    }
}

/// «un», «una», «an», «one»… delante de una unidad: uno.
fn es_uno(p: &str) -> bool {
    matches!(
        p,
        "un" | "una" | "uno" | "an" | "one" | "une" | "ein" | "eine" | "einen" | "uma" | "bir"
    )
}

/// **Lo que se escribe en la hoja** (21-nov-2026, el dueno: «que me llame en
/// 10 minutos»): «10», «10 min», «en 10 minutos», «in 2 hours», «1 h 30»,
/// «1h30», «2 días», «10分後» o una hora del reloj, «18:30» o «a las
/// 18:30» (hoy, o mañana si ya paso). Un numero solo son minutos: es lo que
/// se escribe para «dentro de un rato». En hora local, como todo aqui.
///
/// `None` si no se entiende entero, si es ahora mismo o el pasado, o si va
/// a mas de un año: lo que no se entiende no se adivina (la app prueba
/// luego con las frases de `pindesk_frase`, «mañana a las 10»).
pub fn escrito(texto: &str, ahora: i64) -> Option<i64> {
    let ya = minuto(ahora);
    let limpio = sin_tildes(texto.trim());
    if limpio.is_empty() {
        return None;
    }
    // Trozos: numeros y palabras, partiendo tambien entre cifra y letra
    // («10min», «1h30», «10分»). Los dos puntos van con su numero.
    let mut trozos: Vec<String> = Vec::new();
    let mut actual = String::new();
    let mut de_cifras = false;
    for c in limpio.chars() {
        let cifra = c.is_ascii_digit() || c == ':';
        if c.is_whitespace() || c == ',' {
            if !actual.is_empty() {
                trozos.push(std::mem::take(&mut actual));
            }
            continue;
        }
        if !actual.is_empty() && cifra != de_cifras {
            trozos.push(std::mem::take(&mut actual));
        }
        de_cifras = cifra;
        actual.push(c);
    }
    if !actual.is_empty() {
        trozos.push(actual);
    }
    let trozos: Vec<&str> = trozos
        .iter()
        .map(String::as_str)
        .filter(|p| !es_relleno(p))
        .collect();
    // Una hora del reloj: «18:30».
    if let [reloj] = trozos.as_slice()
        && let Some((h, m)) = reloj.split_once(':')
    {
        let (h, m) = (h.parse::<u32>().ok()?, m.parse::<u32>().ok()?);
        if h > 23 || m > 59 || reloj.len() > 5 {
            return None;
        }
        return Some(al_futuro(en(dia_del(ya), h, m), ya));
    }
    // Una duracion: pares de numero y unidad; un numero suelto al final va
    // en la unidad de debajo de la de antes («1 h 30»), y solo, en minutos.
    let mut total: i64 = 0;
    let mut ultima: Option<i64> = None;
    let mut i = 0;
    while i < trozos.len() {
        let p = trozos[i];
        let n = if es_uno(p) {
            1
        } else if p.bytes().all(|b| b.is_ascii_digit()) && p.len() <= 6 {
            p.parse::<i64>().ok()?
        } else {
            return None;
        };
        let u = match trozos.get(i + 1).and_then(|u| unidad(u)) {
            Some(u) => {
                i += 2;
                u
            }
            None if es_uno(p) => return None,
            None => {
                i += 1;
                match ultima {
                    None => 1,
                    Some(1440) => 60,
                    Some(60) => 1,
                    Some(_) => return None,
                }
            }
        };
        // De mayor a menor: «30 min 1 h» no es una forma de decirlo.
        if ultima.is_some_and(|antes| u >= antes) {
            return None;
        }
        ultima = Some(u);
        total = total.checked_add(n.checked_mul(u)?)?;
    }
    let m = ya.checked_add(total.checked_mul(MINUTO_MS)?)?;
    (ultima.is_some() && total > 0 && m - ya <= TOPE_ESCRITO_MS).then_some(m)
}

// --------------------------------------------------------------- los textos

/// **Las piezas de los textos**, del catalogo (los 14 idiomas). Los patrones
/// llevan sus huecos con nombre, en el orden de cada idioma: `{relativo}`,
/// `{dia}`, `{hora}`, `{semana}`, `{numero}` y `{mes}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Textos {
    pub hoy: String,
    pub manana: String,
    /// «{relativo}, {dia}, a las {hora}»: «Mañana», «dom 22», «9:00».
    pub con_relativo: String,
    /// «{dia}, a las {hora}»: «Lunes 23», «9:00».
    pub sin_relativo: String,
    /// «{semana} {numero}»: el dia de la semana y el numero («dom 22»).
    pub dia: String,
    /// «{semana} {numero} {mes}»: con el mes, si no es el de hoy («mar 1 dic»).
    pub dia_y_mes: String,
    /// Los dias de la semana cortos y largos, de lunes a domingo.
    pub semana_corta: [String; 7],
    pub semana_larga: [String; 7],
    /// Los meses cortos, de enero a diciembre.
    pub meses: [String; 12],
}

impl Default for Textos {
    /// Los de español, los de la app de fabrica (y los de las pruebas).
    fn default() -> Self {
        let s = |v: [&str; 7]| v.map(str::to_string);
        Textos {
            hoy: "Hoy".into(),
            manana: "Mañana".into(),
            con_relativo: "{relativo}, {dia}, a las {hora}".into(),
            sin_relativo: "{dia}, a las {hora}".into(),
            dia: "{semana} {numero}".into(),
            dia_y_mes: "{semana} {numero} {mes}".into(),
            semana_corta: s(["lun", "mar", "mié", "jue", "vie", "sáb", "dom"]),
            semana_larga: s([
                "lunes",
                "martes",
                "miércoles",
                "jueves",
                "viernes",
                "sábado",
                "domingo",
            ]),
            meses: [
                "ene", "feb", "mar", "abr", "may", "jun", "jul", "ago", "sept", "oct", "nov", "dic",
            ]
            .map(str::to_string),
        }
    }
}

/// Pone cada hueco `{nombre}` de `patron` con su valor.
pub fn rellenar(patron: &str, huecos: &[(&str, &str)]) -> String {
    let mut s = patron.to_string();
    for (k, v) in huecos {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

fn mayuscula(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(p) => p.to_uppercase().chain(c).collect(),
        None => String::new(),
    }
}

/// El dia, corto: «dom 22»; con el mes si no es el de hoy («mar 1 dic») y
/// con el año si no es este («vie 1 ene 2027»). `largo`: con el nombre entero
/// del dia y en mayuscula («Lunes 23»), para cuando no hay «hoy» ni «mañana».
pub fn dia(d: i64, hoy: i64, t: &Textos, largo: bool) -> String {
    let sem = usize::from(dia_de_la_semana(d));
    let semana = if largo {
        &t.semana_larga[sem]
    } else {
        &t.semana_corta[sem]
    };
    let (anio, mes, numero) = fecha_de(d);
    let (anio_hoy, _, _) = fecha_de(hoy);
    let numero = numero.to_string();
    let base = if Mes::de_dia(d) == Mes::de_dia(hoy) {
        rellenar(&t.dia, &[("semana", semana), ("numero", &numero)])
    } else {
        rellenar(
            &t.dia_y_mes,
            &[
                ("semana", semana),
                ("numero", &numero),
                ("mes", &t.meses[(mes - 1) as usize]),
            ],
        )
    };
    let con_anio = if anio != anio_hoy {
        format!("{base} {anio}")
    } else {
        base
    };
    if largo {
        mayuscula(&con_anio)
    } else {
        con_anio
    }
}

/// La hora con el reloj de 24 horas: «9:00».
pub fn hora(ms: i64) -> String {
    let m = minuto_del_dia(ms);
    format!("{}:{:02}", m / 60, m % 60)
}

/// **El resumen que se lee en vivo**: «Hoy, sáb 21, a las 18:00», «Mañana,
/// dom 22, a las 9:00» o, mas lejos, «Lunes 23, a las 9:00» (sin repetir «el
/// lunes» dos veces).
pub fn resumen(m: i64, ahora: i64, t: &Textos) -> String {
    let hoy = dia_del(ahora);
    let d = dia_del(m);
    let h = hora(m);
    let relativo = match d - hoy {
        0 => Some(&t.hoy),
        1 => Some(&t.manana),
        _ => None,
    };
    match relativo {
        Some(r) => rellenar(
            &t.con_relativo,
            &[
                ("relativo", r),
                ("dia", &dia(d, hoy, t, false)),
                ("hora", &h),
            ],
        ),
        None => rellenar(
            &t.sin_relativo,
            &[("dia", &dia(d, hoy, t, true)), ("hora", &h)],
        ),
    }
}

// ----------------------------------------------------------------- la hoja

/// Los dos pasos de la hoja: primero el dia, luego la hora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Paso {
    Dia,
    Hora,
}

/// Las dos ruedas de la hora.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rueda {
    Horas,
    Minutos,
}

/// Lo que pide una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respuesta {
    /// No era suya.
    Nada,
    /// Cambio lo que se ve.
    Cambio,
    /// Listo: el momento elegido (siempre futuro).
    Elegido(i64),
    Cancelar,
}

/// Las teclas virtuales de Windows que entiende la hoja (como numeros, para
/// no depender de Win32 aqui).
pub mod vk {
    pub const TAB: u32 = 0x09;
    pub const INTRO: u32 = 0x0D;
    pub const ESCAPE: u32 = 0x1B;
    pub const ESPACIO: u32 = 0x20;
    pub const RE_PAG: u32 = 0x21;
    pub const AV_PAG: u32 = 0x22;
    pub const FIN: u32 = 0x23;
    pub const INICIO: u32 = 0x24;
    pub const IZQUIERDA: u32 = 0x25;
    pub const ARRIBA: u32 = 0x26;
    pub const DERECHA: u32 = 0x27;
    pub const ABAJO: u32 = 0x28;
}

/// **El estado de la hoja**, sin ventana: lo elegido, el paso, el mes que se
/// ve y la rueda con el foco. La ventana solo traduce clics, la rueda del
/// raton y las teclas a estas llamadas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hoja {
    /// Lo elegido, en ms locales (puede quedar en el pasado mientras se
    /// mueve: entonces el resumen va en rojo y «Listo» no deja).
    pub elegido: i64,
    pub paso: Paso,
    pub mes: Mes,
    pub rueda: Rueda,
}

impl Hoja {
    /// La hoja de `inicial` (si aun no paso) o de la proxima hora en punto.
    pub fn nueva(inicial: Option<i64>, ahora: i64) -> Hoja {
        let elegido = inicio(inicial, minuto(ahora));
        Hoja {
            elegido,
            paso: Paso::Dia,
            mes: Mes::de(elegido),
            rueda: Rueda::Horas,
        }
    }

    pub fn vale(&self, ahora: i64) -> bool {
        vale(self.elegido, minuto(ahora))
    }

    /// Un dia del calendario: se elige con la misma hora y se pasa a la hora.
    /// Uno pasado no hace nada.
    pub fn elegir_dia(&mut self, d: i64, ahora: i64) -> bool {
        if !dia_elegible(d, ahora) {
            return false;
        }
        self.elegido = con_dia(self.elegido, d);
        self.mes = Mes::de_dia(d);
        self.paso = Paso::Hora;
        true
    }

    /// Una hora frecuente: en punto, el mismo dia.
    pub fn elegir_hora(&mut self, h: u32) {
        self.elegido = con_hora(self.elegido, h, 0);
    }

    /// La hora y el minuto de lo elegido.
    pub fn reloj(&self) -> (u32, u32) {
        let m = minuto_del_dia(self.elegido);
        (m / 60, m % 60)
    }

    /// **Gira una rueda** `pasos` (positivo: hacia adelante). Las horas dan
    /// la vuelta en el mismo dia (23 → 0); los minutos van de cinco en cinco
    /// y dan la vuelta en la misma hora (55 → 0). Un minuto suelto se encaja
    /// primero en el cinco de al lado, en el sentido del giro.
    pub fn girar(&mut self, r: Rueda, pasos: i32) {
        if pasos == 0 {
            return;
        }
        let (h, m) = self.reloj();
        match r {
            Rueda::Horas => {
                let nueva = (i64::from(h) + i64::from(pasos)).rem_euclid(24) as u32;
                self.elegido = con_hora(self.elegido, nueva, m);
            }
            Rueda::Minutos => {
                let p = PASO_DE_MINUTOS as i64;
                let m = i64::from(m);
                let resto = m % p;
                let base = if resto == 0 {
                    m + i64::from(pasos) * p
                } else if pasos > 0 {
                    m - resto + p + i64::from(pasos - 1) * p
                } else {
                    m - resto + i64::from(pasos + 1) * p
                };
                let nueva = base.rem_euclid(60) as u32;
                self.elegido = con_hora(self.elegido, h, nueva);
            }
        }
    }

    /// El valor de una rueda puesto a mano (un clic en una de sus filas).
    pub fn poner(&mut self, r: Rueda, valor: u32) {
        let (h, m) = self.reloj();
        self.elegido = match r {
            Rueda::Horas => con_hora(self.elegido, valor.min(23), m),
            Rueda::Minutos => con_hora(self.elegido, h, valor.min(59)),
        };
    }

    /// Mueve el dia elegido `dias` (las flechas del calendario), sin pasar
    /// de hoy hacia atras; el mes que se ve lo sigue.
    pub fn mover_dia(&mut self, dias: i64, ahora: i64) {
        let d = (dia_del(self.elegido) + dias).max(dia_del(ahora));
        self.elegido = con_dia(self.elegido, d);
        self.mes = Mes::de_dia(d);
    }

    /// Cambia el mes que se ve (los botones ‹ ›), sin volver a uno pasado.
    pub fn cambiar_mes(&mut self, adelante: bool, ahora: i64) -> bool {
        if adelante {
            self.mes = self.mes.siguiente();
            true
        } else if hay_mes_anterior(self.mes, ahora) {
            self.mes = self.mes.anterior();
            true
        } else {
            false
        }
    }

    /// Lo que se acepta: lo elegido si vale.
    pub fn listo(&self, ahora: i64) -> Option<i64> {
        self.vale(ahora).then_some(self.elegido)
    }

    /// **Una tecla**. En el dia: las flechas mueven el dia (±1, ±7), Re Pag y
    /// Av Pag el mes, Inicio vuelve a hoy, Intro pasa a la hora. En la hora:
    /// izquierda y derecha cambian de rueda, arriba y abajo la giran (Re Pag y
    /// Av Pag de una hora o de un cuarto), Intro acepta. Tab pasa del dia a la
    /// hora y vuelta; Esc cancela.
    pub fn tecla(&mut self, tecla: u32, shift: bool, ahora: i64) -> Respuesta {
        match (tecla, self.paso) {
            (vk::ESCAPE, _) => Respuesta::Cancelar,
            (vk::TAB, _) => {
                // Dos pasos: Tab y Mayus+Tab pasan al otro.
                let _ = shift;
                self.paso = match self.paso {
                    Paso::Dia => Paso::Hora,
                    Paso::Hora => Paso::Dia,
                };
                Respuesta::Cambio
            }
            (vk::INTRO | vk::ESPACIO, Paso::Dia) => {
                self.paso = Paso::Hora;
                Respuesta::Cambio
            }
            (vk::INTRO, Paso::Hora) => match self.listo(ahora) {
                Some(m) => Respuesta::Elegido(m),
                None => Respuesta::Nada,
            },
            (vk::IZQUIERDA, Paso::Dia) => self.cambiar_dia(-1, ahora),
            (vk::DERECHA, Paso::Dia) => self.cambiar_dia(1, ahora),
            (vk::ARRIBA, Paso::Dia) => self.cambiar_dia(-7, ahora),
            (vk::ABAJO, Paso::Dia) => self.cambiar_dia(7, ahora),
            (vk::RE_PAG, Paso::Dia) => {
                let (_, _, d) = fecha_de(dia_del(self.elegido));
                let antes = Mes::de(self.elegido).anterior();
                let dd = d.min(antes.dias());
                self.cambiar_dia(
                    dia_de(antes.anio, antes.mes, dd) - dia_del(self.elegido),
                    ahora,
                )
            }
            (vk::AV_PAG, Paso::Dia) => {
                let (_, _, d) = fecha_de(dia_del(self.elegido));
                let luego = Mes::de(self.elegido).siguiente();
                let dd = d.min(luego.dias());
                self.cambiar_dia(
                    dia_de(luego.anio, luego.mes, dd) - dia_del(self.elegido),
                    ahora,
                )
            }
            (vk::INICIO, Paso::Dia) => {
                self.cambiar_dia(dia_del(ahora) - dia_del(self.elegido), ahora)
            }
            (vk::IZQUIERDA, Paso::Hora) | (vk::DERECHA, Paso::Hora) => {
                self.rueda = match self.rueda {
                    Rueda::Horas => Rueda::Minutos,
                    Rueda::Minutos => Rueda::Horas,
                };
                Respuesta::Cambio
            }
            (vk::ARRIBA, Paso::Hora) => {
                self.girar(self.rueda, -1);
                Respuesta::Cambio
            }
            (vk::ABAJO, Paso::Hora) => {
                self.girar(self.rueda, 1);
                Respuesta::Cambio
            }
            (vk::RE_PAG, Paso::Hora) => {
                self.girar(self.rueda, if self.rueda == Rueda::Horas { -1 } else { -3 });
                Respuesta::Cambio
            }
            (vk::AV_PAG, Paso::Hora) => {
                self.girar(self.rueda, if self.rueda == Rueda::Horas { 1 } else { 3 });
                Respuesta::Cambio
            }
            _ => Respuesta::Nada,
        }
    }

    fn cambiar_dia(&mut self, dias: i64, ahora: i64) -> Respuesta {
        let antes = self.elegido;
        self.mover_dia(dias, ahora);
        if self.elegido == antes {
            Respuesta::Nada
        } else {
            Respuesta::Cambio
        }
    }
}

/// **La rueda del raton** en muescas (120 por muesca, positivo hacia
/// arriba) a pasos de una rueda: hacia arriba, hacia atras (la rueda se lee
/// como una lista: lo de arriba es lo de antes). Lo que sobra de una muesca a
/// medias (un panel tactil) se guarda en `resto`.
pub fn pasos_de_rueda(delta: i32, resto: &mut i32) -> i32 {
    *resto += delta;
    let pasos = *resto / 120;
    *resto -= pasos * 120;
    -pasos
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// El sabado 21 de noviembre de 2026 a las 10:30:17.
    fn sabado() -> i64 {
        en(dia_de(2026, 11, 21), 10, 30) + 17_000
    }

    fn m(a: i32, mes: u32, d: u32, h: u32, min: u32) -> i64 {
        en(dia_de(a, mes, d), h, min)
    }

    fn momento(a: Atajo, ahora: i64) -> Option<i64> {
        momento_de(a, ahora)
    }

    #[test]
    fn el_calendario_civil_va_y_vuelve() {
        assert_eq!(dia_de(1970, 1, 1), 0);
        assert_eq!(fecha_de(dia_de(2026, 11, 21)), (2026, 11, 21));
        assert_eq!(fecha_de(dia_de(2024, 2, 29)), (2024, 2, 29));
        assert_eq!(dia_de_la_semana(dia_de(2026, 11, 21)), 5, "sabado");
        assert_eq!(dia_de_la_semana(dia_de(2026, 11, 23)), 0, "lunes");
        assert_eq!(dias_del_mes(2027, 2), 28);
        assert_eq!(dias_del_mes(2028, 2), 29);
        for d in -800..800 {
            let (a, me, di) = fecha_de(d * 37);
            assert_eq!(dia_de(a, me, di), d * 37);
        }
    }

    /// «Que me llame en 10 minutos» (21-nov-2026): lo que se escribe en la
    /// hoja, con el reloj fijo del sabado a las 10:30.
    #[test]
    fn lo_escrito_da_su_momento() {
        let s = sabado();
        let a_las = |h, min| Some(m(2026, 11, 21, h, min));
        for t in [
            "10",
            "10 min",
            "10min",
            "en 10 minutos",
            "En 10 Minutos",
            "dentro de 10 minutos",
            "in 10 minutes",
            "dans 10 minutes",
            "через 10 минут",
            "10分後",
            "10분 후",
            "10 dakika sonra",
        ] {
            assert_eq!(escrito(t, s), a_las(10, 40), "«{t}»");
        }
        assert_eq!(escrito("2 h", s), a_las(12, 30));
        assert_eq!(escrito("una hora", s), a_las(11, 30));
        assert_eq!(escrito("1 hora y 30 minutos", s), a_las(12, 0));
        assert_eq!(escrito("1h30", s), a_las(12, 0));
        assert_eq!(escrito("1 h 30", s), a_las(12, 0));
        assert_eq!(escrito("in 2 hours", s), a_las(12, 30));
        assert_eq!(escrito("2 días", s), Some(m(2026, 11, 23, 10, 30)));
        // Una hora del reloj: hoy si aun no paso; si no, mañana.
        assert_eq!(escrito("18:30", s), a_las(18, 30));
        assert_eq!(escrito("a las 18:30", s), a_las(18, 30));
        assert_eq!(escrito("at 9:05", s), Some(m(2026, 11, 22, 9, 5)));
        // Casos negativos: lo que no se entiende entero no se adivina.
        for t in [
            "",
            "   ",
            "0",
            "0 min",
            "mañana",
            "min",
            "10 pizzas",
            "25:00",
            "9:75",
            "30 min 1 h",
            "una",
            "1 año",
        ] {
            assert_eq!(escrito(t, s), None, "«{t}»");
        }
        // Ni mas de un año.
        assert_eq!(escrito("400 dias", s), None);
    }

    #[test]
    fn los_atajos_de_un_rato_van_primero_y_cuentan_desde_ahora() {
        let s = sabado();
        assert_eq!(momento(Atajo::En5Min, s), Some(m(2026, 11, 21, 10, 35)));
        assert_eq!(momento(Atajo::En10Min, s), Some(m(2026, 11, 21, 10, 40)));
        assert_eq!(momento(Atajo::En30Min, s), Some(m(2026, 11, 21, 11, 0)));
        let rato: Vec<Atajo> = Atajo::TODOS
            .into_iter()
            .take_while(|a| a.minutos().is_some())
            .collect();
        assert_eq!(rato.len(), 5);
        // Caso negativo: los de una hora del dia no son «de un rato».
        assert!(Atajo::TODOS[5..].iter().all(|a| a.minutos().is_none()));
    }

    #[test]
    fn los_atajos_dan_la_fecha_correcta_con_el_reloj_fijo() {
        let s = sabado();
        assert_eq!(momento(Atajo::En15Min, s), Some(m(2026, 11, 21, 10, 45)));
        assert_eq!(momento(Atajo::En1Hora, s), Some(m(2026, 11, 21, 11, 30)));
        assert_eq!(momento(Atajo::EstaTarde, s), Some(m(2026, 11, 21, 18, 0)));
        assert_eq!(momento(Atajo::Manana, s), Some(m(2026, 11, 22, 9, 0)));
        // El sabado, «el lunes» es el 23.
        assert_eq!(momento(Atajo::ElLunes, s), Some(m(2026, 11, 23, 9, 0)));
        assert_eq!(
            atajos(s).into_iter().map(|(a, _)| a).collect::<Vec<_>>(),
            Atajo::TODOS.to_vec()
        );
    }

    #[test]
    fn esta_tarde_deja_de_ofrecerse_cuando_ya_casi_es_la_tarde() {
        assert_eq!(momento(Atajo::EstaTarde, m(2026, 11, 21, 17, 45)), None);
        assert_eq!(momento(Atajo::EstaTarde, m(2026, 11, 21, 21, 0)), None);
        assert_eq!(
            momento(Atajo::EstaTarde, m(2026, 11, 21, 17, 29)),
            Some(m(2026, 11, 21, 18, 0))
        );
    }

    #[test]
    fn el_lunes_no_se_repite_con_manana_y_el_lunes_de_un_lunes_es_el_siguiente() {
        let domingo = m(2026, 11, 22, 20, 0);
        assert_eq!(momento(Atajo::ElLunes, domingo), None);
        assert!(!atajos(domingo).iter().any(|(a, _)| *a == Atajo::ElLunes));
        let lunes = m(2026, 11, 23, 8, 0);
        assert_eq!(momento(Atajo::ElLunes, lunes), Some(m(2026, 11, 30, 9, 0)));
    }

    #[test]
    fn los_atajos_cruzan_el_dia_el_mes_y_el_anio() {
        assert_eq!(
            momento(Atajo::En15Min, m(2026, 11, 21, 23, 50)),
            Some(m(2026, 11, 22, 0, 5))
        );
        let fin_de_mes = m(2026, 11, 30, 23, 30);
        assert_eq!(
            momento(Atajo::En1Hora, fin_de_mes),
            Some(m(2026, 12, 1, 0, 30))
        );
        assert_eq!(
            momento(Atajo::Manana, fin_de_mes),
            Some(m(2026, 12, 1, 9, 0))
        );
        assert_eq!(
            momento(Atajo::Manana, m(2026, 12, 31, 12, 0)),
            Some(m(2027, 1, 1, 9, 0))
        );
        // Febrero de un año no bisiesto: del 28 al 1 de marzo.
        assert_eq!(
            momento(Atajo::Manana, m(2027, 2, 28, 12, 0)),
            Some(m(2027, 3, 1, 9, 0))
        );
    }

    #[test]
    fn empieza_en_la_que_tenia_o_en_la_proxima_hora_en_punto() {
        let s = sabado();
        assert_eq!(inicio(None, s), m(2026, 11, 21, 11, 0));
        assert_eq!(
            inicio(Some(m(2026, 11, 20, 9, 0)), s),
            m(2026, 11, 21, 11, 0)
        );
        assert_eq!(
            inicio(Some(m(2026, 11, 25, 9, 15)), s),
            m(2026, 11, 25, 9, 15)
        );
        // A las 23:40 la proxima hora en punto ya es mañana.
        assert_eq!(inicio(None, m(2026, 11, 21, 23, 40)), m(2026, 11, 22, 0, 0));
    }

    #[test]
    fn cambiar_el_dia_conserva_la_hora_y_lo_pasado_no_vale() {
        let s = sabado();
        let elegido = m(2026, 11, 25, 9, 15);
        assert_eq!(con_dia(elegido, dia_de(2026, 12, 2)), m(2026, 12, 2, 9, 15));
        assert_eq!(con_hora(elegido, 18, 5), m(2026, 11, 25, 18, 5));
        assert!(!vale(con_dia(elegido, dia_de(2026, 11, 21)), s));
        assert!(vale(m(2026, 11, 21, 10, 31), s));
        assert_eq!(al_futuro(m(2026, 11, 21, 9, 15), s), m(2026, 11, 22, 9, 15));
    }

    #[test]
    fn las_horas_frecuentes_de_hoy_solo_las_que_no_han_pasado() {
        let s = sabado();
        assert_eq!(horas_frecuentes(dia_del(s), s), vec![12, 15, 18, 20]);
        assert_eq!(
            horas_frecuentes(dia_de(2026, 11, 22), s),
            HORAS_FRECUENTES.to_vec()
        );
    }

    #[test]
    fn el_calendario_del_mes() {
        let s = sabado();
        // Noviembre de 2026 empieza en domingo: seis huecos delante (de
        // lunes) y seis semanas.
        let nov = semanas_del_mes(
            Mes {
                anio: 2026,
                mes: 11,
            },
            0,
        );
        assert_eq!(nov.len(), 6);
        assert_eq!(nov[0][..6], [None; 6]);
        assert_eq!(nov[0][6], Some(dia_de(2026, 11, 1)));
        assert_eq!(nov[5][0], Some(dia_de(2026, 11, 30)));
        assert_eq!(nov.iter().flatten().filter(|c| c.is_some()).count(), 30);
        // Febrero de 2027 empieza en lunes y tiene 28 dias: cuatro semanas.
        assert_eq!(semanas_del_mes(Mes { anio: 2027, mes: 2 }, 0).len(), 4);
        // De domingo (otros idiomas): noviembre de 2026 sin huecos delante.
        assert_eq!(
            semanas_del_mes(
                Mes {
                    anio: 2026,
                    mes: 11
                },
                6
            )[0][0],
            Some(dia_de(2026, 11, 1))
        );
        assert_eq!(dias_de_la_semana(6)[0], 6);
        assert_eq!(dias_de_la_semana(0), [0, 1, 2, 3, 4, 5, 6]);
        // No se vuelve a un mes ya pasado, ni se eligen dias pasados.
        assert!(!hay_mes_anterior(
            Mes {
                anio: 2026,
                mes: 11
            },
            s
        ));
        assert!(hay_mes_anterior(
            Mes {
                anio: 2026,
                mes: 12
            },
            s
        ));
        assert!(!dia_elegible(dia_de(2026, 11, 20), s));
        assert!(dia_elegible(dia_de(2026, 11, 21), s));
    }

    #[test]
    fn el_resumen_se_lee_con_los_textos_de_la_app() {
        let s = sabado();
        let t = Textos::default();
        assert_eq!(
            resumen(m(2026, 11, 22, 9, 0), s, &t),
            "Mañana, dom 22, a las 9:00"
        );
        assert_eq!(
            resumen(m(2026, 11, 21, 18, 0), s, &t),
            "Hoy, sáb 21, a las 18:00"
        );
        assert_eq!(
            resumen(m(2026, 11, 23, 9, 0), s, &t),
            "Lunes 23, a las 9:00"
        );
        // Otro mes: con el mes; otro año: con el año.
        assert_eq!(
            resumen(m(2026, 12, 1, 8, 5), s, &t),
            "Martes 1 dic, a las 8:05"
        );
        assert_eq!(
            resumen(m(2027, 1, 1, 9, 0), s, &t),
            "Viernes 1 ene 2027, a las 9:00"
        );
        // «Mañana» cruzando el mes.
        let fin_de_mes = m(2026, 11, 30, 20, 0);
        assert_eq!(
            resumen(m(2026, 12, 1, 9, 0), fin_de_mes, &t),
            "Mañana, mar 1 dic, a las 9:00"
        );
    }

    #[test]
    fn el_resumen_en_ingles_con_sus_huecos_en_otro_orden() {
        let s = sabado();
        let t = Textos {
            hoy: "Today".into(),
            manana: "Tomorrow".into(),
            con_relativo: "{relativo}, {dia}, at {hora}".into(),
            sin_relativo: "{dia}, at {hora}".into(),
            dia: "{semana} {numero}".into(),
            dia_y_mes: "{semana} {mes} {numero}".into(),
            semana_corta: ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(str::to_string),
            semana_larga: Textos::default().semana_larga,
            meses: [
                "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
            ]
            .map(str::to_string),
        };
        assert_eq!(
            resumen(m(2026, 11, 22, 9, 0), s, &t),
            "Tomorrow, Sun 22, at 9:00"
        );
        assert_eq!(dia(dia_de(2026, 12, 1), dia_del(s), &t, false), "Tue Dec 1");
    }

    #[test]
    fn la_hoja_empieza_en_el_dia_y_al_elegir_un_dia_pasa_a_la_hora() {
        let s = sabado();
        let mut h = Hoja::nueva(None, s);
        assert_eq!(h.elegido, m(2026, 11, 21, 11, 0));
        assert_eq!(h.paso, Paso::Dia);
        assert_eq!(
            h.mes,
            Mes {
                anio: 2026,
                mes: 11
            }
        );
        // Un dia pasado no se elige.
        assert!(!h.elegir_dia(dia_de(2026, 11, 20), s));
        assert_eq!(h.paso, Paso::Dia);
        assert!(h.elegir_dia(dia_de(2026, 12, 3), s));
        assert_eq!(h.elegido, m(2026, 12, 3, 11, 0));
        assert_eq!(h.paso, Paso::Hora);
        assert_eq!(
            h.mes,
            Mes {
                anio: 2026,
                mes: 12
            }
        );
        h.elegir_hora(18);
        assert_eq!(h.listo(s), Some(m(2026, 12, 3, 18, 0)));
    }

    #[test]
    fn las_ruedas_dan_la_vuelta_y_los_minutos_van_de_cinco_en_cinco() {
        let s = sabado();
        let mut h = Hoja::nueva(Some(m(2026, 11, 25, 23, 47)), s);
        h.girar(Rueda::Horas, 1);
        assert_eq!(h.elegido, m(2026, 11, 25, 0, 47), "23 → 0 en el mismo dia");
        h.girar(Rueda::Horas, -1);
        assert_eq!(h.reloj(), (23, 47));
        // Un minuto suelto se encaja primero en el cinco de al lado.
        h.girar(Rueda::Minutos, 1);
        assert_eq!(h.reloj(), (23, 50));
        h.girar(Rueda::Minutos, 2);
        assert_eq!(h.reloj(), (23, 0), "55 → 0 en la misma hora");
        h.girar(Rueda::Minutos, -1);
        assert_eq!(h.reloj(), (23, 55));
        h.poner(Rueda::Minutos, 33);
        h.girar(Rueda::Minutos, -1);
        assert_eq!(h.reloj(), (23, 30));
        h.poner(Rueda::Horas, 7);
        assert_eq!(h.elegido, m(2026, 11, 25, 7, 30));
    }

    #[test]
    fn el_teclado_mueve_el_dia_el_mes_las_ruedas_y_acepta() {
        let s = sabado();
        let mut h = Hoja::nueva(None, s);
        // A la izquierda no se pasa de hoy.
        assert_eq!(h.tecla(vk::IZQUIERDA, false, s), Respuesta::Nada);
        assert_eq!(h.tecla(vk::DERECHA, false, s), Respuesta::Cambio);
        assert_eq!(dia_del(h.elegido), dia_de(2026, 11, 22));
        h.tecla(vk::ABAJO, false, s);
        assert_eq!(dia_del(h.elegido), dia_de(2026, 11, 29));
        h.tecla(vk::AV_PAG, false, s);
        assert_eq!(dia_del(h.elegido), dia_de(2026, 12, 29));
        assert_eq!(
            h.mes,
            Mes {
                anio: 2026,
                mes: 12
            }
        );
        h.tecla(vk::INICIO, false, s);
        assert_eq!(dia_del(h.elegido), dia_de(2026, 11, 21));
        // Intro pasa a la hora; abajo gira la rueda de las horas.
        h.tecla(vk::INTRO, false, s);
        assert_eq!(h.paso, Paso::Hora);
        h.tecla(vk::ABAJO, false, s);
        assert_eq!(h.reloj(), (12, 0));
        h.tecla(vk::DERECHA, false, s);
        assert_eq!(h.rueda, Rueda::Minutos);
        h.tecla(vk::AV_PAG, false, s);
        assert_eq!(h.reloj(), (12, 15));
        assert_eq!(
            h.tecla(vk::INTRO, false, s),
            Respuesta::Elegido(m(2026, 11, 21, 12, 15))
        );
        // Una hora pasada no se acepta.
        h.poner(Rueda::Horas, 9);
        assert!(!h.vale(s));
        assert_eq!(h.tecla(vk::INTRO, false, s), Respuesta::Nada);
        assert_eq!(h.tecla(vk::TAB, true, s), Respuesta::Cambio);
        assert_eq!(h.paso, Paso::Dia);
        assert_eq!(h.tecla(vk::ESCAPE, false, s), Respuesta::Cancelar);
    }

    #[test]
    fn el_mes_que_se_ve_no_vuelve_a_uno_pasado() {
        let s = sabado();
        let mut h = Hoja::nueva(None, s);
        assert!(!h.cambiar_mes(false, s));
        assert!(h.cambiar_mes(true, s));
        assert_eq!(
            h.mes,
            Mes {
                anio: 2026,
                mes: 12
            }
        );
        assert!(h.cambiar_mes(false, s));
        assert_eq!(
            Mes {
                anio: 2026,
                mes: 12
            }
            .siguiente(),
            Mes { anio: 2027, mes: 1 }
        );
        assert_eq!(
            Mes { anio: 2027, mes: 1 }.anterior(),
            Mes {
                anio: 2026,
                mes: 12
            }
        );
    }

    #[test]
    fn la_rueda_del_raton_por_muescas_y_a_medias() {
        let mut resto = 0;
        assert_eq!(pasos_de_rueda(120, &mut resto), -1, "arriba, hacia atras");
        assert_eq!(pasos_de_rueda(-240, &mut resto), 2);
        assert_eq!(pasos_de_rueda(60, &mut resto), 0);
        assert_eq!(pasos_de_rueda(60, &mut resto), -1);
        assert_eq!(resto, 0);
    }

    #[test]
    fn la_tarea_del_menu_propone_la_proxima_en_punto_con_media_hora() {
        let dia = dia_de(2026, 11, 30);
        assert_eq!(hora_propuesta(en(dia, 9, 20)), en(dia, 10, 0));
        assert_eq!(hora_propuesta(en(dia, 9, 40) + 17_000), en(dia, 11, 0));
        assert_eq!(hora_propuesta(en(dia, 9, 30)), en(dia, 11, 0));
        // A ultima hora, al dia siguiente.
        assert_eq!(hora_propuesta(en(dia, 23, 45)), en(dia + 1, 1, 0));
    }
}
