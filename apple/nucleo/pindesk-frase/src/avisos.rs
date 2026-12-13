//! **Los niveles de aviso de las tareas con hora** (Android `e1d5905a`,
//! 29-nov-2026, `NivelDeAviso`, `AjustesDeAvisos`, `PlanDeAvisos` y lo de
//! `LlamadasDeTareas`): cuantos avisos tiene una tarea, cuando sale cada uno
//! y con cuanta fuerza llama la atencion. Sin ventanas, disco ni reloj: lo
//! que lo pone y lo hace sonar es la app (`avisos_de_tareas` de PinDesk).
//!
//! - **Nivel 1, tarjeta**: la tarjeta llamativa encima de todo, que pide
//!   atencion (un pulso del borde y, si se deja, un sonido suave) hasta que
//!   se ve, con tope.
//! - **Nivel 2, llamada**: directamente la llamada (la de las notas de voz con
//!   hora), con la IA a la que se le puede pedir algo.
//! - **Nivel 3, escalonado**: tarjetas antes de la hora ([`ANTELACIONES`]),
//!   cada una con mas fuerza, y a la hora la llamada **con sonido** (tambien
//!   con «No molestar» si se permitio en Ajustes).
//!
//! En el movil el cuerpo de la tarjeta es la vibracion; en el PC no hay, y lo
//! que hace sus veces es [`Atencion`]: el borde que late y un sonido corto,
//! repetidos hasta verla y nunca mas de [`Atencion::tope_ms`].
//!
//! El nivel de cada tarea es **solo de este equipo**, como en el movil (alli,
//! solo del telefono): el formato de las tareas no tiene donde guardarlo sin
//! ensenarlo en el titulo. Se guarda aparte con [`escribir_niveles`].

use std::collections::BTreeMap;

/// **Como avisa una tarea con hora.**
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Nivel {
    /// 1: la tarjeta y la atencion hasta verla.
    #[default]
    Tarjeta,
    /// 2: la llamada.
    Llamada,
    /// 3: tarjetas previas y la llamada con sonido.
    Escalonado,
    /// 4: **la llamada con mi voz** (Android 0.280, `NivelDeAviso.VOZ`,
    /// 9-dic-2026): a la hora llama y, al contestar, suena **la grabacion de
    /// la tarea** (la que dejo el microfono de Tareas) en vez de leer el
    /// texto. Si la grabacion ya no esta, lee el texto, como [`Nivel::Llamada`].
    /// Solo para tareas con grabacion: no sale en Ajustes ([`Nivel::TODOS`]).
    Voz,
}

impl Nivel {
    /// Los que se pueden elegir sin grabacion (Ajustes, menus): todos menos
    /// [`Nivel::Voz`] (`NivelDeAviso.SIN_GRABACION` del movil).
    pub const TODOS: [Nivel; 3] = [Nivel::Tarjeta, Nivel::Llamada, Nivel::Escalonado];

    /// Los cuatro, tambien la voz (lo que se puede leer de lo guardado).
    pub const CON_VOZ: [Nivel; 4] = [
        Nivel::Tarjeta,
        Nivel::Llamada,
        Nivel::Escalonado,
        Nivel::Voz,
    ];

    /// El de fabrica (`NivelDeAviso.PREDETERMINADO`).
    pub const PREDETERMINADO: Nivel = Nivel::Tarjeta;

    /// Su numero (1, 2, 3): lo que se guarda.
    pub fn numero(self) -> u8 {
        match self {
            Nivel::Tarjeta => 1,
            Nivel::Llamada => 2,
            Nivel::Escalonado => 3,
            Nivel::Voz => 4,
        }
    }

    pub fn de_numero(n: u8) -> Option<Nivel> {
        Nivel::CON_VOZ.into_iter().find(|x| x.numero() == n)
    }

    /// Si al llegar la hora llama (los niveles 2, 3 y la voz).
    pub fn llama(self) -> bool {
        self != Nivel::Tarjeta
    }

    /// Su nombre en las acciones del asistente (`tarjeta`, `llamada`,
    /// `escalonado`): no se traduce.
    pub fn nombre(self) -> &'static str {
        match self {
            Nivel::Tarjeta => NIVEL_TARJETA,
            Nivel::Llamada => NIVEL_LLAMADA,
            Nivel::Escalonado => NIVEL_ESCALONADO,
            Nivel::Voz => NIVEL_VOZ,
        }
    }

    /// El emoticono que lo dice en los menus y las chapitas.
    pub fn emoji(self) -> &'static str {
        match self {
            Nivel::Tarjeta => "🔔",
            Nivel::Llamada => "📞",
            Nivel::Escalonado => "🪜",
            Nivel::Voz => "🎙",
        }
    }
}

/// **Como avisar**, la fila de la hoja de la hora (Android 0.280,
/// `TipoDeAviso`): una notificacion, una llamada que lee el texto o una
/// llamada en la que suena la grabacion de la propia voz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Tipo {
    #[default]
    Notificacion,
    Llamada,
    Voz,
}

impl Tipo {
    pub const TODOS: [Tipo; 3] = [Tipo::Notificacion, Tipo::Llamada, Tipo::Voz];

    /// **El tipo con que sale la hoja** para una tarea de nivel `n`
    /// (`TiposDeAviso.tipoDe`): el escalonado se ve como «llamada».
    pub fn de_nivel(n: Nivel) -> Tipo {
        match n {
            Nivel::Tarjeta => Tipo::Notificacion,
            Nivel::Llamada | Nivel::Escalonado => Tipo::Llamada,
            Nivel::Voz => Tipo::Voz,
        }
    }

    /// **El nivel que queda al elegir este tipo**, si antes era `antes`: el
    /// escalonado sigue si se elige llamada (`TiposDeAviso.nivel`).
    pub fn nivel(self, antes: Option<Nivel>) -> Nivel {
        match self {
            Tipo::Notificacion => Nivel::Tarjeta,
            Tipo::Llamada if antes == Some(Nivel::Escalonado) => Nivel::Escalonado,
            Tipo::Llamada => Nivel::Llamada,
            Tipo::Voz => Nivel::Voz,
        }
    }
}

/// **Lo que suena al contestar la llamada de una tarea**
/// (`TiposDeAviso.recado`): con [`Nivel::Voz`] y la grabacion en este equipo
/// (`grabacion`, ya comprobado que existe), solo la grabacion; si no (otro
/// nivel, o la grabacion se borro o aun no llego), el texto leido.
pub fn recado<T>(n: Nivel, grabacion: Option<T>, texto: String) -> (Option<T>, Option<String>) {
    match grabacion {
        Some(g) if n == Nivel::Voz => (Some(g), None),
        _ => (None, Some(texto)),
    }
}

pub const NIVEL_TARJETA: &str = "tarjeta";
pub const NIVEL_LLAMADA: &str = "llamada";
pub const NIVEL_ESCALONADO: &str = "escalonado";
pub const NIVEL_VOZ: &str = "voz";

/// Los nombres que acepta el parametro `nivel` de `anadir_tarea`.
pub const NOMBRES: [&str; 3] = [NIVEL_TARJETA, NIVEL_LLAMADA, NIVEL_ESCALONADO];

/// **El nivel de lo pedido** (Android `OrdenRapida.nivelDe`, `86b6da0d`):
/// «llámame» → 2, con avisos antes → 3, quitar la llamada → 1. Sin decir
/// nada, la llamada (para eso se pide).
pub fn nivel_de(nombre: Option<&str>, llamar: Option<bool>) -> Nivel {
    let n = nombre.map(|s| s.trim().to_lowercase());
    match n.as_deref() {
        _ if llamar == Some(false) => Nivel::Tarjeta,
        Some(NIVEL_TARJETA) | Some("1") => Nivel::Tarjeta,
        Some(NIVEL_ESCALONADO) | Some("3") => Nivel::Escalonado,
        Some(NIVEL_VOZ) | Some("4") => Nivel::Voz,
        _ => Nivel::Llamada,
    }
}

/// El nivel por su nombre o numero, si es uno de los tres (`None` si no:
/// entonces manda el de Ajustes).
pub fn de_nombre(s: &str) -> Option<Nivel> {
    match s.trim().to_lowercase().as_str() {
        NIVEL_TARJETA | "1" => Some(Nivel::Tarjeta),
        NIVEL_LLAMADA | "2" => Some(Nivel::Llamada),
        NIVEL_ESCALONADO | "3" => Some(Nivel::Escalonado),
        NIVEL_VOZ | "4" => Some(Nivel::Voz),
        _ => None,
    }
}

/// **El nivel de aviso dicho al final de una tarea** («… y llámame», «… y
/// avísame antes»; Android `86b6da0d`): el texto sin eso y el nivel. Lo usan
/// el camino rapido del asistente y las ordenes al instante del agente.
pub fn separar_nivel(s: &str) -> (String, Option<Nivel>) {
    let q = crate::fechas::normalizar(s);
    if q.chars().count() != s.chars().count() {
        return (s.to_string(), None);
    }
    const FINALES: [(&str, Nivel); 16] = [
        (" y llamame con avisos antes", Nivel::Escalonado),
        (" y avisame antes y llamame", Nivel::Escalonado),
        (" y llamame y avisame antes", Nivel::Escalonado),
        (" y avisame antes", Nivel::Escalonado),
        (", avisame antes", Nivel::Escalonado),
        (" con avisos antes", Nivel::Escalonado),
        (" y avisame con tiempo", Nivel::Escalonado),
        (" and warn me before", Nivel::Escalonado),
        (" y llamame", Nivel::Llamada),
        (", llamame", Nivel::Llamada),
        (" y que me llame", Nivel::Llamada),
        (" con llamada", Nivel::Llamada),
        (" y activa la llamada", Nivel::Llamada),
        (" and call me", Nivel::Llamada),
        (", call me", Nivel::Llamada),
        (" with a call", Nivel::Llamada),
    ];
    let q = q.trim_end_matches(['.', '!', ' ']);
    for (fin, nivel) in FINALES {
        if let Some(antes) = q.strip_suffix(fin) {
            let texto: String = s.chars().take(antes.chars().count()).collect();
            if !texto.trim().is_empty() {
                return (texto.trim().to_string(), Some(nivel));
            }
        }
    }
    (s.to_string(), None)
}

// ---- Lo de Ajustes ([`AjustesDeAvisos`] del movil) ------------------------

/// Los avisos previos de fabrica: 4 h, 1 h, 30 min y 15 min antes.
pub const ANTELACIONES: [u32; 4] = [240, 60, 30, 15];

/// Lo que se puede elegir en Ajustes (minutos antes).
pub const OPCIONES: [u32; 8] = [1440, 480, 240, 120, 60, 30, 15, 5];

/// Como mucho, tantos avisos previos.
pub const MAXIMO: usize = 6;

/// Hasta una semana antes.
const LIMITE_MIN: u32 = 10_080;

/// Las antelaciones limpias: positivas, hasta una semana, sin repetir, de mas
/// a menos y como mucho [`MAXIMO`].
pub fn limpiar_antelaciones(v: &[u32]) -> Vec<u32> {
    let mut v: Vec<u32> = v
        .iter()
        .copied()
        .filter(|m| (1..=LIMITE_MIN).contains(m))
        .collect();
    v.sort_unstable_by(|a, b| b.cmp(a));
    v.dedup();
    v.truncate(MAXIMO);
    v
}

/// Las de un texto («240,60,30,15», tambien con espacios o `;`); sin texto,
/// las de fabrica.
pub fn leer_antelaciones(texto: Option<&str>) -> Vec<u32> {
    let Some(t) = texto else {
        return ANTELACIONES.to_vec();
    };
    let v: Vec<u32> = t
        .split([',', ' ', ';'])
        .filter_map(|x| x.trim().parse::<i64>().ok())
        .filter_map(|x| u32::try_from(x).ok())
        .collect();
    limpiar_antelaciones(&v)
}

pub fn escribir_antelaciones(v: &[u32]) -> String {
    limpiar_antelaciones(v)
        .iter()
        .map(u32::to_string)
        .collect::<Vec<_>>()
        .join(",")
}

/// Las de Ajustes con `m` puesta (`si`) o quitada.
pub fn con_antelacion(v: &[u32], m: u32, si: bool) -> Vec<u32> {
    let mut v: Vec<u32> = v.iter().copied().filter(|x| *x != m).collect();
    if si {
        v.push(m);
    }
    limpiar_antelaciones(&v)
}

/// «4 h», «1 h 30 min», «15 min», «1 d» (con las unidades de la app).
pub fn duracion(minutos: u32, d: &str, h: &str, min: &str) -> String {
    let dias = minutos / 1440;
    let horas = (minutos % 1440) / 60;
    let m = minutos % 60;
    let mut partes = Vec::new();
    if dias > 0 {
        partes.push(format!("{dias} {d}"));
    }
    if horas > 0 {
        partes.push(format!("{horas} {h}"));
    }
    if m > 0 || minutos == 0 {
        partes.push(format!("{m} {min}"));
    }
    partes.join(" ")
}

// ---- El plan de avisos ([`PlanDeAvisos`] del movil) ------------------------

/// El prefijo de un aviso previo. No empieza por `tarea:`: no es la hora de
/// la tarea y al sonar no se le quita nada.
pub const PREFIJO_PREVIO: &str = "tarea-aviso:";

/// Las fuerzas, de la mas suave a la mas fuerte.
pub const INTENSIDAD_MAXIMA: u8 = 4;

/// **Un aviso puesto**: una tarjeta (previa o la del nivel 1) o la llamada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Aviso {
    pub id: String,
    /// Cuando, en ms UTC.
    pub cuando: i64,
    pub llamada: bool,
    /// Cuanto falta para la hora (0 el de la hora).
    pub minutos_antes: u32,
    /// La fuerza de la tarjeta, de 1 a [`INTENSIDAD_MAXIMA`]; 0 en la
    /// llamada.
    pub intensidad: u8,
    /// Si la llamada suena con su tono aunque haya «No molestar» (la del
    /// nivel 3, si Ajustes lo deja: [`sonido_de_la_llamada`]).
    pub con_sonido: bool,
}

/// **Los avisos de una tarea** que suena a `hora` (ms UTC) con `nivel`: los
/// que aun no han pasado (`cuando > ahora`). `antelaciones` en minutos, solo
/// para el nivel 3.
pub fn plan(
    id_final: &str,
    hora: i64,
    nivel: Nivel,
    antelaciones: &[u32],
    ahora: i64,
) -> Vec<Aviso> {
    let final_ = match nivel {
        Nivel::Tarjeta => Aviso {
            id: id_final.to_string(),
            cuando: hora,
            llamada: false,
            minutos_antes: 0,
            intensidad: 2,
            con_sonido: false,
        },
        Nivel::Llamada | Nivel::Voz => Aviso {
            id: id_final.to_string(),
            cuando: hora,
            llamada: true,
            minutos_antes: 0,
            intensidad: 0,
            con_sonido: false,
        },
        Nivel::Escalonado => Aviso {
            id: id_final.to_string(),
            cuando: hora,
            llamada: true,
            minutos_antes: 0,
            intensidad: 0,
            con_sonido: true,
        },
    };
    let mut v = Vec::new();
    if nivel == Nivel::Escalonado {
        let minutos = limpiar_antelaciones(antelaciones);
        let total = minutos.len();
        for (i, m) in minutos.iter().enumerate() {
            let paso = i + 1;
            v.push(Aviso {
                id: id_previo(id_final, *m, paso, total),
                cuando: hora - i64::from(*m) * 60_000,
                llamada: false,
                minutos_antes: *m,
                intensidad: intensidad_de_paso(paso, total),
                con_sonido: false,
            });
        }
    }
    v.push(final_);
    v.retain(|a| a.cuando > ahora);
    v
}

/// **La fuerza del paso `paso` de `total`**: el primero, la mas suave (1); el
/// ultimo, la mas fuerte (4); los de en medio, repartidos. Con uno, la normal.
pub fn intensidad_de_paso(paso: usize, total: usize) -> u8 {
    if total <= 1 {
        return 2;
    }
    let p = paso.clamp(1, total);
    let max = usize::from(INTENSIDAD_MAXIMA);
    (1 + ((p - 1) * (max - 1)) / (total - 1)) as u8
}

/// El id de un aviso previo: lo que hace falta para sonar sin leer nada mas.
pub fn id_previo(id_final: &str, minutos: u32, paso: usize, total: usize) -> String {
    format!("{PREFIJO_PREVIO}{minutos}:{paso}:{total}:{id_final}")
}

/// Lo que dice el id de un aviso previo.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Previo {
    pub minutos: u32,
    pub paso: usize,
    pub total: usize,
    pub id_final: String,
}

pub fn de_previo(id: &str) -> Option<Previo> {
    let resto = id.strip_prefix(PREFIJO_PREVIO)?;
    let mut partes = resto.splitn(4, ':');
    let minutos = partes.next()?.parse().ok()?;
    let paso = partes.next()?.parse().ok()?;
    let total = partes.next()?.parse().ok()?;
    let id_final = partes.next()?;
    if id_final.is_empty() {
        return None;
    }
    Some(Previo {
        minutos,
        paso,
        total,
        id_final: id_final.to_string(),
    })
}

// ---- La atencion (la vibracion del movil) ----------------------------------

/// **Como pide atencion una tarjeta en el PC**: cada vuelta, `pulsos` latidos
/// del borde de `pulso_ms` con su hueco y una pausa, y un sonido corto al
/// empezar la vuelta (si se deja, [`modo_de_atencion`]). Se repite hasta que
/// se ve la tarjeta o hasta `tope_ms`, y nunca suenan mas de `sonidos_max`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Atencion {
    pub intensidad: u8,
    pub pulsos: u8,
    pub pulso_ms: u64,
    pub hueco_ms: u64,
    pub pausa_ms: u64,
    pub tope_ms: u64,
    pub sonidos_max: u8,
}

impl Atencion {
    /// Lo que dura una vuelta.
    pub fn vuelta_ms(&self) -> u64 {
        u64::from(self.pulsos) * (self.pulso_ms + self.hueco_ms) + self.pausa_ms
    }

    /// **Lo encendido del borde** en el instante `t` desde que salio (0 a 1):
    /// un latido suave (medio seno) dentro de cada pulso. 0 tras el tope.
    pub fn brillo(&self, t: u64) -> f32 {
        if t >= self.tope_ms {
            return 0.0;
        }
        let en = t % self.vuelta_ms().max(1);
        let paso = self.pulso_ms + self.hueco_ms;
        let i = en / paso.max(1);
        if i >= u64::from(self.pulsos) {
            return 0.0;
        }
        let dentro = en - i * paso;
        if dentro >= self.pulso_ms {
            return 0.0;
        }
        (std::f32::consts::PI * dentro as f32 / self.pulso_ms as f32).sin()
    }

    /// Cuantas vueltas han empezado en el instante `t` (para el sonido).
    pub fn vueltas_hasta(&self, t: u64) -> u64 {
        if t >= self.tope_ms {
            return self.tope_ms.div_ceil(self.vuelta_ms().max(1));
        }
        t / self.vuelta_ms().max(1) + 1
    }
}

/// Con mas fuerza, latidos mas largos, mas por vuelta, menos pausa, mas rato
/// antes de rendirse y algun sonido mas.
pub fn atencion(intensidad: u8) -> Atencion {
    let k = intensidad.clamp(1, INTENSIDAD_MAXIMA);
    let k64 = u64::from(k);
    Atencion {
        intensidad: k,
        pulsos: k,
        pulso_ms: 160 + 90 * k64,
        hueco_ms: 140,
        pausa_ms: 1600 - 200 * k64,
        tope_ms: 15_000 * k64,
        sonidos_max: k + 1,
    }
}

/// La fuerza de la tarjeta del nivel 1 por la urgencia de la tarea.
pub fn intensidad_de_urgencia(u: crate::estilo_de_tarjeta::Urgencia) -> u8 {
    use crate::estilo_de_tarjeta::Urgencia as U;
    match u {
        U::Baja => 1,
        U::Normal => 2,
        U::Urgente => 3,
        U::MuyUrgente => 4,
    }
}

// ---- «No molestar» ---------------------------------------------------------

/// **Lo que deja Windows ahora** (`SHQueryUserNotificationState` y la
/// Asistencia para la concentracion): todo, solo lo prioritario (horas de
/// silencio) o nada (presentando, a pantalla completa, ocupado).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filtro {
    Todo,
    Prioridad,
    Nada,
}

/// Como pide atencion la tarjeta segun Windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModoDeAtencion {
    /// El borde que late y el sonido, repetidos hasta el tope.
    Repetida,
    /// El borde que late, sin sonido.
    SinSonido,
    /// Quieta: la tarjeta se ve igual, pero no late ni suena.
    Quieta,
}

/// **«Silenciar» mientras se graba una reunion** (Android `e500a8d1`: alli
/// pone el timbre en vibracion). En el PC no hay una forma publica de
/// encender el «No molestar» de Windows, asi que se silencian **los avisos
/// de PinDesk**: con todo permitido, pasan a «solo prioritarias» (se ven,
/// sin sonido); si Windows ya pedia menos, manda Windows. Al terminar o
/// descartar la grabacion vuelve solo.
pub fn con_la_grabacion_silenciada(filtro: Filtro, silenciada: bool) -> Filtro {
    match filtro {
        Filtro::Todo if silenciada => Filtro::Prioridad,
        otro => otro,
    }
}

/// **La tarjeta y «No molestar»**: con todo permitido, repetida (con sonido
/// si Ajustes lo deja); con «solo prioritarias», sin sonido; presentando o a
/// pantalla completa, quieta.
pub fn modo_de_atencion(filtro: Filtro, sonido: bool) -> ModoDeAtencion {
    match filtro {
        Filtro::Todo if sonido => ModoDeAtencion::Repetida,
        Filtro::Todo | Filtro::Prioridad => ModoDeAtencion::SinSonido,
        Filtro::Nada => ModoDeAtencion::Quieta,
    }
}

/// **Si la llamada de una tarea suena con su tono**: la del nivel 2, si
/// Windows lo deja; la del nivel 3, tambien con «No molestar» si se permitio
/// en Ajustes (se eligio el nivel 3 para eso).
pub fn sonido_de_la_llamada(nivel: Nivel, filtro: Filtro, sonar_con_no_molestar: bool) -> bool {
    match nivel {
        Nivel::Tarjeta => false,
        Nivel::Llamada | Nivel::Voz => filtro == Filtro::Todo,
        Nivel::Escalonado => filtro == Filtro::Todo || sonar_con_no_molestar,
    }
}

// ---- El nivel de cada tarea ([`LlamadasDeTareas`] del movil) ---------------

/// Lo que va entre la lista y la tarea en la clave.
const SEPARADOR: char = '\u{0}';

/// **Lo que identifica a una tarea**: su lista (el `id` del mensaje) y su
/// texto sin la hora (`sin_hora`, ya sin la marca `⏰`). Sin la hora porque
/// cambia (otra hora, o se quita al sonar) y el nivel tiene que seguir siendo
/// de esa tarea; con su fecha de creacion (`➕`), que separa dos que se
/// llamen igual.
pub fn clave(mensaje: &str, sin_hora: &str) -> String {
    format!("{mensaje}{SEPARADOR}{}", sin_hora.trim())
}

/// La lista de una clave.
pub fn lista_de_clave(clave: &str) -> &str {
    clave.split(SEPARADOR).next().unwrap_or_default()
}

/// La tarea (sin hora) de una clave.
pub fn tarea_de_clave(clave: &str) -> &str {
    clave.split_once(SEPARADOR).map(|x| x.1).unwrap_or_default()
}

/// Los niveles elegidos a mano: clave → nivel.
pub type Niveles = BTreeMap<String, Nivel>;

/// **El nivel de una tarea**: el que se le eligio; si no, el de Ajustes.
pub fn nivel(niveles: &Niveles, mensaje: &str, sin_hora: &str, predeterminado: Nivel) -> Nivel {
    niveles
        .get(&clave(mensaje, sin_hora))
        .copied()
        .unwrap_or(predeterminado)
}

/// Los niveles con el de esa tarea puesto.
pub fn con_nivel(niveles: &Niveles, mensaje: &str, sin_hora: &str, n: Nivel) -> Niveles {
    let mut v = niveles.clone();
    v.insert(clave(mensaje, sin_hora), n);
    v
}

/// Como se guardan: una linea por tarea, el numero delante de la clave
/// (`3lista\0tarea`), como el movil.
pub fn escribir_niveles(niveles: &Niveles) -> String {
    let mut s = String::new();
    for (c, n) in niveles {
        if c.contains('\n') {
            continue;
        }
        s.push(char::from(b'0' + n.numero()));
        s.push_str(c);
        s.push('\n');
    }
    s
}

pub fn leer_niveles(texto: &str) -> Niveles {
    texto
        .lines()
        .filter_map(|l| {
            let mut c = l.chars();
            let n = c.next()?.to_digit(10)?;
            let n = Nivel::de_numero(u8::try_from(n).ok()?)?;
            let resto = c.as_str();
            (!resto.is_empty() && resto.contains(SEPARADOR)).then(|| (resto.to_string(), n))
        })
        .collect()
}

/// Los niveles de listas que siguen estando.
pub fn niveles_vigentes(niveles: &Niveles, listas: &[&str]) -> Niveles {
    niveles
        .iter()
        .filter(|(c, _)| listas.contains(&lista_de_clave(c)))
        .map(|(c, n)| (c.clone(), *n))
        .collect()
}

/// El prefijo del id de la llamada de una tarea («Volver a llamar en…»).
pub const PREFIJO_LLAMADA: &str = "llamada-tarea:";

/// El id de la llamada de una tarea: lo que lleva la tarjeta de la llamada.
pub fn id_de_llamada(mensaje: &str, sin_hora: &str) -> String {
    format!("{PREFIJO_LLAMADA}{}", clave(mensaje, sin_hora))
}

/// La lista y la tarea (sin hora) de un id de [`id_de_llamada`].
pub fn de_id_de_llamada(id: &str) -> Option<(&str, &str)> {
    let resto = id.strip_prefix(PREFIJO_LLAMADA)?;
    let (m, t) = resto.split_once(SEPARADOR)?;
    (!m.is_empty()).then_some((m, t))
}

#[cfg(test)]
mod pruebas {
    //! `PlanDeAvisosTest` del movil.
    use super::*;

    const HORA: i64 = 1_800_000_000_000;
    const ID: &str = "tarea:lista-1:1799990000000";

    fn min(m: i64) -> i64 {
        m * 60_000
    }

    #[test]
    fn el_nivel_3_avisa_4h_1h_30_y_15_min_antes_y_llama_a_la_hora_con_sonido() {
        let p = plan(
            ID,
            HORA,
            Nivel::Escalonado,
            &ANTELACIONES,
            HORA - min(24 * 60),
        );
        assert_eq!(p.len(), 5);
        assert_eq!(
            p.iter().map(|a| a.cuando).collect::<Vec<_>>(),
            [
                HORA - min(240),
                HORA - min(60),
                HORA - min(30),
                HORA - min(15),
                HORA
            ]
        );
        assert_eq!(
            p.iter().map(|a| a.minutos_antes).collect::<Vec<_>>(),
            [240, 60, 30, 15, 0]
        );
        // Cada vez mas fuerte.
        assert_eq!(
            p[..4].iter().map(|a| a.intensidad).collect::<Vec<_>>(),
            [1, 2, 3, 4]
        );
        assert!(p[..4].iter().all(|a| !a.llamada));
        let f = p.last().unwrap();
        assert_eq!(f.id, ID);
        assert!(f.llamada && f.con_sonido);
    }

    #[test]
    fn lo_que_ya_paso_no_se_pone() {
        let p = plan(ID, HORA, Nivel::Escalonado, &ANTELACIONES, HORA - min(20));
        assert_eq!(
            p.iter().map(|a| a.minutos_antes).collect::<Vec<_>>(),
            [15, 0]
        );
        // El de 15 min sigue siendo el mas fuerte aunque no sonaran los de antes.
        assert_eq!(p[0].intensidad, 4);
        // Caso negativo: pasada la hora, nada.
        assert!(plan(ID, HORA, Nivel::Escalonado, &ANTELACIONES, HORA).is_empty());
    }

    #[test]
    fn los_niveles_1_y_2_solo_avisan_a_la_hora() {
        let uno = plan(ID, HORA, Nivel::Tarjeta, &ANTELACIONES, 0);
        assert_eq!(uno.len(), 1);
        assert!(!uno[0].llamada);
        assert_eq!(uno[0].cuando, HORA);
        let dos = plan(ID, HORA, Nivel::Llamada, &ANTELACIONES, 0);
        assert_eq!(dos.len(), 1);
        assert!(dos[0].llamada && !dos[0].con_sonido);
    }

    #[test]
    fn las_antelaciones_configuradas_mandan() {
        let p = plan(ID, HORA, Nivel::Escalonado, &[15, 120], 0);
        assert_eq!(
            p.iter().map(|a| a.minutos_antes).collect::<Vec<_>>(),
            [120, 15, 0]
        );
        assert_eq!(
            p[..2].iter().map(|a| a.intensidad).collect::<Vec<_>>(),
            [1, 4]
        );
        assert_eq!(intensidad_de_paso(1, 1), 2);
        assert_eq!(
            (1..=3)
                .map(|i| intensidad_de_paso(i, 3))
                .collect::<Vec<_>>(),
            [1, 2, 4]
        );
    }

    #[test]
    fn el_id_de_un_aviso_previo_dice_lo_que_hace_falta_y_no_es_el_de_la_tarea() {
        let id = id_previo(ID, 30, 3, 4);
        assert!(!id.starts_with("tarea:"));
        assert_eq!(
            de_previo(&id),
            Some(Previo {
                minutos: 30,
                paso: 3,
                total: 4,
                id_final: ID.into()
            })
        );
        assert_eq!(de_previo(ID), None);
        assert_eq!(de_previo(&format!("{PREFIJO_PREVIO}x:1:2:")), None);
        assert_eq!(de_previo(&format!("{PREFIJO_PREVIO}5:1:2:")), None);
    }

    #[test]
    fn cada_intensidad_llama_la_atencion_mas_larga_y_con_mas_latidos() {
        let v: Vec<Atencion> = (1..=4).map(atencion).collect();
        for i in 1..v.len() {
            assert!(v[i].pulso_ms > v[i - 1].pulso_ms);
            assert!(v[i].pulsos > v[i - 1].pulsos);
            assert!(v[i].tope_ms > v[i - 1].tope_ms);
            assert!(v[i].sonidos_max > v[i - 1].sonidos_max);
        }
        for a in &v {
            // Empieza en el acto (el primer latido arranca en 0)…
            assert_eq!(a.brillo(0), 0.0);
            assert!(a.brillo(a.pulso_ms / 2) > 0.9);
            // …calla en la pausa y tras el tope.
            assert_eq!(a.brillo(a.vuelta_ms() - 1), 0.0);
            assert_eq!(a.brillo(a.tope_ms), 0.0);
            assert!(
                (10_000..=90_000).contains(&a.tope_ms),
                "el tope es razonable"
            );
            assert!(a.vueltas_hasta(a.tope_ms + 99_999) >= u64::from(a.sonidos_max).min(3));
        }
        assert_eq!(atencion(0).intensidad, 1);
        assert_eq!(atencion(9).intensidad, 4);
    }

    #[test]
    fn no_molestar_se_respeta_y_la_llamada_final_suena_si_se_eligio() {
        assert_eq!(
            modo_de_atencion(Filtro::Todo, true),
            ModoDeAtencion::Repetida
        );
        assert_eq!(
            modo_de_atencion(Filtro::Todo, false),
            ModoDeAtencion::SinSonido
        );
        assert_eq!(
            modo_de_atencion(Filtro::Prioridad, true),
            ModoDeAtencion::SinSonido
        );
        assert_eq!(modo_de_atencion(Filtro::Nada, true), ModoDeAtencion::Quieta);
        assert!(sonido_de_la_llamada(Nivel::Escalonado, Filtro::Todo, false));
        assert!(!sonido_de_la_llamada(
            Nivel::Escalonado,
            Filtro::Prioridad,
            false
        ));
        assert!(sonido_de_la_llamada(
            Nivel::Escalonado,
            Filtro::Prioridad,
            true
        ));
        assert!(sonido_de_la_llamada(Nivel::Llamada, Filtro::Todo, false));
        assert!(!sonido_de_la_llamada(Nivel::Llamada, Filtro::Nada, true));
        assert!(!sonido_de_la_llamada(Nivel::Tarjeta, Filtro::Todo, true));
    }

    #[test]
    fn el_nivel_de_cada_tarea_el_elegido_o_el_de_ajustes() {
        let a = "pagar el alquiler ➕ 2026-11-29";
        let vacios = Niveles::new();
        assert_eq!(nivel(&vacios, "l", a, Nivel::Escalonado), Nivel::Escalonado);
        let n = con_nivel(&vacios, "l", a, Nivel::Llamada);
        // Sigue a la tarea aunque cambie su hora (la clave va sin hora).
        assert_eq!(nivel(&n, "l", a, Nivel::Tarjeta), Nivel::Llamada);
        assert_eq!(nivel(&n, "otra", a, Nivel::Tarjeta), Nivel::Tarjeta);
        let n1 = con_nivel(&n, "l", a, Nivel::Tarjeta);
        assert_eq!(nivel(&n1, "l", a, Nivel::Escalonado), Nivel::Tarjeta);
        // Se guarda y se lee igual; lo de listas que ya no estan se olvida.
        let n3 = con_nivel(&n, "m", "otra cosa", Nivel::Escalonado);
        assert_eq!(leer_niveles(&escribir_niveles(&n3)), n3);
        assert!(niveles_vigentes(&n3, &["zz"]).is_empty());
        assert_eq!(niveles_vigentes(&n3, &["m"]).len(), 1);
        // Caso negativo: lineas rotas no cuentan.
        assert!(leer_niveles("9l\u{0}x\nx\n2sin-separador\n").is_empty());
        assert_eq!(lista_de_clave(&clave("l", a)), "l");
        assert_eq!(tarea_de_clave(&clave("l", a)), a);
    }

    #[test]
    fn el_id_de_la_llamada_de_una_tarea_va_y_vuelve() {
        let id = id_de_llamada("lista-1", "llamar al banco ➕ 2026-11-29");
        assert_eq!(
            de_id_de_llamada(&id),
            Some(("lista-1", "llamar al banco ➕ 2026-11-29"))
        );
        assert_eq!(de_id_de_llamada("tarea:x:1"), None);
    }

    #[test]
    fn las_antelaciones_se_leen_limpias() {
        assert_eq!(leer_antelaciones(None), ANTELACIONES);
        assert_eq!(
            leer_antelaciones(Some("30, 5,120,30,-3,abc,99999")),
            [120, 30, 5]
        );
        assert_eq!(escribir_antelaciones(&[15, 240, 60, 15]), "240,60,15");
        assert_eq!(con_antelacion(&ANTELACIONES, 60, false), [240, 30, 15]);
        assert_eq!(con_antelacion(&[15], 1440, true), [1440, 15]);
        assert_eq!(duracion(240, "d", "h", "min"), "4 h");
        assert_eq!(duracion(90, "d", "h", "min"), "1 h 30 min");
        assert_eq!(duracion(1440, "d", "h", "min"), "1 d");
        assert_eq!(duracion(15, "d", "h", "min"), "15 min");
    }

    #[test]
    fn el_nivel_dicho_al_final_se_separa() {
        assert_eq!(
            separar_nivel("llamar al banco mañana a las 9 y llámame"),
            (
                "llamar al banco mañana a las 9".into(),
                Some(Nivel::Llamada)
            )
        );
        assert_eq!(
            separar_nivel("pagar la luz el viernes, avísame antes."),
            ("pagar la luz el viernes".into(), Some(Nivel::Escalonado))
        );
        assert_eq!(
            separar_nivel("pay rent tomorrow and call me"),
            ("pay rent tomorrow".into(), Some(Nivel::Llamada))
        );
        // Caso negativo: «llamar» en la tarea no es «llámame», ni solo eso.
        assert_eq!(
            separar_nivel("llamar a Juan"),
            ("llamar a Juan".into(), None)
        );
        assert_eq!(separar_nivel(" y llámame"), (" y llámame".into(), None));
    }

    #[test]
    fn el_nivel_sale_de_lo_pedido() {
        // `OrdenRapidaTest.el nivel de aviso sale de lo pedido`.
        assert_eq!(nivel_de(None, None), Nivel::Llamada);
        assert_eq!(nivel_de(Some(NIVEL_LLAMADA), Some(true)), Nivel::Llamada);
        assert_eq!(nivel_de(Some(NIVEL_ESCALONADO), None), Nivel::Escalonado);
        assert_eq!(nivel_de(Some(NIVEL_TARJETA), None), Nivel::Tarjeta);
        assert_eq!(nivel_de(None, Some(false)), Nivel::Tarjeta);
        assert_eq!(nivel_de(Some("llamada"), None).numero(), 2);
        assert_eq!(nivel_de(Some("Escalonado"), None).numero(), 3);
        assert_eq!(de_nombre("2"), Some(Nivel::Llamada));
        assert_eq!(de_nombre("otra"), None);
    }
    #[test]
    fn silenciar_la_grabacion_quita_el_sonido_y_no_pide_mas() {
        assert_eq!(
            con_la_grabacion_silenciada(Filtro::Todo, true),
            Filtro::Prioridad
        );
        assert_eq!(
            modo_de_atencion(con_la_grabacion_silenciada(Filtro::Todo, true), true),
            ModoDeAtencion::SinSonido
        );
        // Sin silenciar, nada cambia; y Windows, si pide menos, manda.
        assert_eq!(
            con_la_grabacion_silenciada(Filtro::Todo, false),
            Filtro::Todo
        );
        assert_eq!(
            con_la_grabacion_silenciada(Filtro::Nada, true),
            Filtro::Nada
        );
        assert_eq!(
            con_la_grabacion_silenciada(Filtro::Prioridad, true),
            Filtro::Prioridad
        );
    }

    #[test]
    fn la_llamada_con_mi_voz_es_el_nivel_4_y_va_y_vuelve_por_el_tipo() {
        assert_eq!(Nivel::de_numero(4), Some(Nivel::Voz));
        assert!(Nivel::Voz.llama());
        // No sale en Ajustes (sin grabacion no se puede elegir).
        assert!(!Nivel::TODOS.contains(&Nivel::Voz));
        // Se guarda y se lee como los demas.
        let n = con_nivel(&Niveles::new(), "m1", "hola", Nivel::Voz);
        assert_eq!(
            nivel(
                &leer_niveles(&escribir_niveles(&n)),
                "m1",
                "hola",
                Nivel::Tarjeta
            ),
            Nivel::Voz
        );
        // Del nivel al tipo de la hoja y vuelta; el escalonado se conserva.
        assert_eq!(Tipo::de_nivel(Nivel::Escalonado), Tipo::Llamada);
        assert_eq!(
            Tipo::Llamada.nivel(Some(Nivel::Escalonado)),
            Nivel::Escalonado
        );
        assert_eq!(Tipo::Llamada.nivel(Some(Nivel::Tarjeta)), Nivel::Llamada);
        assert_eq!(Tipo::Voz.nivel(None), Nivel::Voz);
        assert_eq!(Tipo::Notificacion.nivel(Some(Nivel::Voz)), Nivel::Tarjeta);
        // El recado: la grabacion solo con la voz y si esta.
        assert_eq!(
            recado(Nivel::Voz, Some("a.m4a"), "t".into()),
            (Some("a.m4a"), None)
        );
        assert_eq!(
            recado(Nivel::Voz, None::<&str>, "t".into()),
            (None, Some("t".to_string()))
        );
        assert_eq!(
            recado(Nivel::Llamada, Some("a.m4a"), "t".into()),
            (None, Some("t".to_string()))
        );
        // Suena como la llamada de siempre.
        let p = plan("tarea:x:1", 10_000, Nivel::Voz, &ANTELACIONES, 0);
        assert_eq!(p.len(), 1);
        assert!(p[0].llamada);
        assert_eq!(de_nombre("voz"), Some(Nivel::Voz));
    }
}
