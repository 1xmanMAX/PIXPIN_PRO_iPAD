//! **Lo que decide el selector de fecha y hora de ruedas** (Android 0.279,
//! `ui/fecha/LogicaDelSelector.kt`, 8-dic-2026; el usuario: «todos los
//! selectores de fecha y hora, como una rueda»). Sustituye en el PC a la hoja
//! de calendario del 21-nov (`fecha_y_hora::Hoja`).
//!
//! La hoja del PC (`apps/pindesk/src/hoja_fecha.rs`) solo pinta lo que sale de
//! aqui y traduce a estas llamadas la rueda del raton, el arrastre, los clics
//! y el teclado ([`Selector::tecla`]): **tres ruedas** (el dia, la hora y los
//! minutos; con el reloj de 12 horas, una cuarta de AM y PM), la pildora
//! «Repetir: …» que despliega sus chips y **el boton que dice en vivo lo que
//! va a pasar** («Recordar el 17 dic a las 08:41») y que nunca acepta una
//! hora pasada ([`valido`]).
//!
//! Como en `fecha_y_hora`, todo va en **hora local, en milisegundos**, y los
//! dias son dias desde el 1-1-1970. Sin ventana ni pintor, para probarlo con
//! un reloj fijo.

use crate::fecha_y_hora::{self as fy, vk};

/// La hora de partida se redondea hacia arriba a los cinco minutos: a las
/// 8:38, las 8:40.
pub const REDONDEO_MIN: i64 = 5;

/// Hasta donde llega la rueda de los dias: dos años por delante (y uno por
/// detras, si se deja el pasado).
pub const DIAS_ADELANTE: i64 = 730;
pub const DIAS_ATRAS: i64 = 365;

/// **Que se elige**: las tres ruedas, solo el dia o solo la hora.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Modo {
    #[default]
    FechaYHora,
    SoloFecha,
    SoloHora,
}

/// **Cada cuanto se repite** lo elegido (la pildora «Repetir: …»).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeticion {
    Nunca,
    Diario,
    Laborables,
    Semanal,
    Mensual,
    Anual,
}

impl Repeticion {
    /// En el orden de los chips.
    pub const TODAS: [Repeticion; 6] = [
        Repeticion::Nunca,
        Repeticion::Diario,
        Repeticion::Laborables,
        Repeticion::Semanal,
        Repeticion::Mensual,
        Repeticion::Anual,
    ];

    /// La clave de su nombre en el catalogo.
    pub fn clave(self) -> &'static str {
        match self {
            Repeticion::Nunca => "sel-rep-nunca",
            Repeticion::Diario => "sel-rep-diario",
            Repeticion::Laborables => "sel-rep-laborables",
            Repeticion::Semanal => "sel-rep-semanal",
            Repeticion::Mensual => "sel-rep-mensual",
            Repeticion::Anual => "sel-rep-anual",
        }
    }

    /// La de `delta` chips mas alla, sin dar la vuelta.
    pub fn otra(self, delta: i32) -> Repeticion {
        let i = Self::TODAS.iter().position(|r| *r == self).unwrap_or(0) as i64;
        let j = paso(i, Self::TODAS.len() as i64, i64::from(delta), false);
        Self::TODAS[j as usize]
    }
}

/// **Lo que dice el boton grande**: «Recordar …», «Llamar …» o, para lo que
/// no avisa (una clase, una alarma), «Poner …».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Accion {
    #[default]
    Recordar,
    Llamar,
    Poner,
}

impl Accion {
    /// La clave del titulo cuando quien abre la hoja no da uno.
    pub fn clave_del_titulo(self, modo: Modo) -> &'static str {
        match self {
            Accion::Recordar => "sel-titulo-recordatorio",
            Accion::Llamar => "sel-titulo-llamada",
            Accion::Poner if modo == Modo::SoloFecha => "sel-titulo-dia",
            Accion::Poner => "sel-titulo-hora",
        }
    }
}

/// **Como se abre el selector**. `repeticion`: la que tiene ahora lo que se
/// edita; `None` si esa funcion no repite (y entonces no sale la pildora).
/// `permitir_pasado`: para lo que no avisa. `con_atajos`: la fila de «En 10
/// min», «Mañana a las 9»… encima de las ruedas (solo con dia y hora).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Opciones {
    pub modo: Modo,
    pub accion: Accion,
    pub permitir_pasado: bool,
    pub repeticion: Option<Repeticion>,
    pub con_atajos: bool,
    /// La fila «Cómo avisar» (notificacion, llamada, llamada con mi voz);
    /// `None`, sin ella (Android 0.280, `OpcionesDelSelector.aviso`).
    pub aviso: Option<AvisoDelSelector>,
}

/// **Como avisa lo elegido** (Android 0.280, `TipoDeAviso`, 9-dic-2026, el
/// usuario: «en la hoja del selector de hora, elegir el tipo de aviso»): solo
/// una notificacion, una llamada que lee el texto, o una llamada en la que
/// suena **la grabacion de la propia voz**.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TipoDeAviso {
    #[default]
    Notificacion,
    Llamada,
    Voz,
}

impl TipoDeAviso {
    pub const TODOS: [TipoDeAviso; 3] = [
        TipoDeAviso::Notificacion,
        TipoDeAviso::Llamada,
        TipoDeAviso::Voz,
    ];

    /// La clave de su nombre en el chip.
    pub fn clave(self) -> &'static str {
        match self {
            TipoDeAviso::Notificacion => "aviso-tipo-notificacion",
            TipoDeAviso::Llamada => "aviso-tipo-llamada",
            TipoDeAviso::Voz => "aviso-tipo-voz",
        }
    }

    /// La clave de lo que hace, debajo de los chips.
    pub fn clave_de_lo_que_hace(self) -> &'static str {
        match self {
            TipoDeAviso::Notificacion => "aviso-tipo-notificacion-desc",
            TipoDeAviso::Llamada => "aviso-tipo-llamada-desc",
            TipoDeAviso::Voz => "aviso-tipo-voz-desc",
        }
    }
}

/// **La fila «Cómo avisar» del selector** (`AvisoDelSelector`), para lo que
/// puede avisar de varias formas (las tareas). `inicial`: la que sale
/// elegida. `hay_grabacion`: si hay una grabacion de la voz con la que
/// llamar; sin ella, «Con mi voz» sale apagada y la hoja dice como tenerla.
/// (El permiso de pantalla completa del movil no existe en el PC.)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AvisoDelSelector {
    pub inicial: TipoDeAviso,
    pub hay_grabacion: bool,
}

impl AvisoDelSelector {
    /// **El tipo con que se abre la hoja**: el pedido, salvo «Con mi voz» sin
    /// grabacion, que no se puede elegir (pasa a la llamada que lee el texto,
    /// lo mas parecido).
    pub fn tipo_inicial(self) -> TipoDeAviso {
        if self.inicial == TipoDeAviso::Voz && !self.hay_grabacion {
            TipoDeAviso::Llamada
        } else {
            self.inicial
        }
    }

    /// Si `tipo` se puede elegir: todos, menos «Con mi voz» sin grabacion.
    pub fn se_puede(self, tipo: TipoDeAviso) -> bool {
        tipo != TipoDeAviso::Voz || self.hay_grabacion
    }
}

/// **Lo que dice el boton segun el tipo elegido**: «Recordar …» con la
/// notificacion y «Llamar …» con las dos llamadas. Sin fila de tipo, la
/// accion de quien abrio la hoja (`LogicaDelSelector.accionCon`).
pub fn accion_con(accion: Accion, tipo: Option<TipoDeAviso>) -> Accion {
    match tipo {
        None => accion,
        Some(TipoDeAviso::Notificacion) => Accion::Recordar,
        Some(TipoDeAviso::Llamada | TipoDeAviso::Voz) => Accion::Llamar,
    }
}

/// **Lo que devuelve el selector**: el momento (ms locales; con
/// [`Modo::SoloFecha`] vale su dia, con [`Modo::SoloHora`] su hora), la
/// repeticion, `None` si quien lo abrio no la admite, y el tipo de aviso
/// elegido, `None` sin la fila «Cómo avisar».
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eleccion {
    pub momento: i64,
    pub repeticion: Option<Repeticion>,
    pub tipo: Option<TipoDeAviso>,
}

// ------------------------------------------------------------- las cuentas

/// La proxima hora multiplo de `paso_min` minutos, siempre despues de
/// `ahora` (sin segundos).
pub fn redondear_arriba(ahora: i64, paso_min: i64) -> i64 {
    let m = fy::minuto(ahora);
    let p = paso_min.max(1) * fy::MINUTO_MS;
    m + p - m.rem_euclid(p)
}

/// **Donde empieza**: en lo que ya tenia (si no paso, o si se deja el
/// pasado); si no, ahora redondeado hacia arriba.
pub fn inicio(inicial: Option<i64>, ahora: i64, permitir_pasado: bool) -> i64 {
    match inicial.map(fy::minuto) {
        Some(m) if permitir_pasado || m > ahora => m,
        _ => redondear_arriba(ahora, REDONDEO_MIN),
    }
}

/// El valor `delta` pasos mas alla en una rueda de `n`: en bucle da la
/// vuelta; si no, se para en los extremos.
pub fn paso(valor: i64, n: i64, delta: i64, bucle: bool) -> i64 {
    let n = n.max(1);
    if bucle {
        (valor + delta).rem_euclid(n)
    } else {
        (valor + delta).clamp(0, n - 1)
    }
}

/// Con el reloj de 12 horas: la rueda de las horas va por `hora % 12` y se
/// lee 12, 1, 2… 11.
pub fn hora12(indice: i64) -> i64 {
    match indice.rem_euclid(12) {
        0 => 12,
        h => h,
    }
}

pub fn es_pm(hora24: u32) -> bool {
    hora24 >= 12
}

/// La hora de 0 a 23 con la fila `indice` (0–11) de la rueda de 12 horas y
/// AM o PM.
pub fn hora24(indice: i64, pm: bool) -> u32 {
    indice.rem_euclid(12) as u32 + if pm { 12 } else { 0 }
}

/// **Los dias de la rueda**: desde `primero`, `cuantos`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Dias {
    pub primero: i64,
    pub cuantos: i64,
}

impl Dias {
    pub fn dia(&self, i: i64) -> i64 {
        self.primero + i
    }

    pub fn indice(&self, d: i64) -> i64 {
        (d - self.primero).clamp(0, self.cuantos - 1)
    }
}

/// Desde hoy (o un año antes, si se deja el pasado) hasta dos años despues;
/// siempre con `elegido` dentro.
pub fn dias(hoy: i64, elegido: i64, permitir_pasado: bool) -> Dias {
    let desde = if permitir_pasado {
        hoy - DIAS_ATRAS
    } else {
        hoy
    };
    let primero = desde.min(elegido);
    let ultimo = (hoy + DIAS_ADELANTE).max(elegido);
    Dias {
        primero,
        cuantos: ultimo - primero + 1,
    }
}

/// **Lo que de verdad se va a devolver**: con solo la hora y sin pasado, una
/// hora que hoy ya paso es la de mañana (como un despertador); lo demas, tal
/// cual.
pub fn efectivo(elegido: i64, ahora: i64, modo: Modo, permitir_pasado: bool) -> i64 {
    if modo == Modo::SoloHora && !permitir_pasado {
        let m = fy::minuto_del_dia(elegido);
        fy::al_futuro(fy::en(fy::dia_del(ahora), m / 60, m % 60), ahora)
    } else {
        elegido
    }
}

/// Si se puede aceptar: sin pasado, tiene que ser despues de `ahora` (con
/// solo el dia: hoy o despues).
pub fn valido(m: i64, ahora: i64, modo: Modo, permitir_pasado: bool) -> bool {
    if permitir_pasado {
        true
    } else if modo == Modo::SoloFecha {
        fy::dia_del(m) >= fy::dia_del(ahora)
    } else {
        m > ahora
    }
}

/// **Lo que se arrastra una rueda**: `dy` pixeles desde donde se pulso
/// (positivo, hacia abajo) con filas de `fila`, de los que ya se aplicaron
/// `aplicados` pasos. Devuelve los pasos que faltan por aplicar (arrastrar
/// hacia abajo trae lo de antes: pasos negativos) y lo corrida que tiene que
/// verse la rueda, en filas, como `rueda_giratoria::Giro::corrido`.
pub fn arrastre(dy: f32, fila: f32, aplicados: i32) -> (i32, f32) {
    if fila <= 0.0 {
        return (0, 0.0);
    }
    let filas = dy / fila;
    let total = -(filas.round() as i32);
    (total - aplicados, -(filas + total as f32))
}

// --------------------------------------------------------------- los textos

/// **Las piezas de los textos**, del catalogo (los 14 idiomas). Los patrones
/// llevan sus huecos con nombre: `{dia}`, `{hora}`, `{cuando}`, `{numero}` y
/// `{mes}`. Los de `fecha` son los de la hoja de siempre (hoy, mañana, el
/// patron con el mes, los dias y los meses cortos).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Textos {
    pub fecha: fy::Textos,
    /// «{numero} {mes}»: el dia del boton («17 dic»).
    pub fecha_corta: String,
    pub am: String,
    pub pm: String,
    pub cuando_dia_hora: String,
    pub cuando_hoy_hora: String,
    pub cuando_manana_hora: String,
    pub cuando_dia: String,
    pub cuando_hoy: String,
    pub cuando_manana: String,
    pub cuando_hora: String,
    pub boton_recordar: String,
    pub boton_llamar: String,
    pub boton_poner: String,
}

// Solo para las pruebas: en la app salen del catalogo (`hoja_fecha`).
#[cfg(test)]
impl Default for Textos {
    /// Los de español (los de las pruebas).
    fn default() -> Self {
        Textos {
            fecha: fy::Textos::default(),
            fecha_corta: "{numero} {mes}".into(),
            am: "a. m.".into(),
            pm: "p. m.".into(),
            cuando_dia_hora: "el {dia} a las {hora}".into(),
            cuando_hoy_hora: "hoy a las {hora}".into(),
            cuando_manana_hora: "mañana a las {hora}".into(),
            cuando_dia: "el {dia}".into(),
            cuando_hoy: "hoy".into(),
            cuando_manana: "mañana".into(),
            cuando_hora: "a las {hora}".into(),
            boton_recordar: "Recordar {cuando}".into(),
            boton_llamar: "Llamar {cuando}".into(),
            boton_poner: "Poner {cuando}".into(),
        }
    }
}

fn con_anio(base: String, d: i64, hoy: i64) -> String {
    let (anio, _, _) = fy::fecha_de(d);
    let (anio_hoy, _, _) = fy::fecha_de(hoy);
    if anio != anio_hoy {
        format!("{base} {anio}")
    } else {
        base
    }
}

/// **El dia en su rueda**: «Hoy», «Mañana» o «jue 17 dic» (con el año, si
/// no es este).
pub fn etiqueta_de_dia(d: i64, hoy: i64, t: &Textos) -> String {
    match d - hoy {
        0 => t.fecha.hoy.clone(),
        1 => t.fecha.manana.clone(),
        _ => {
            let (_, mes, numero) = fy::fecha_de(d);
            let semana = &t.fecha.semana_corta[usize::from(fy::dia_de_la_semana(d))];
            let base = fy::rellenar(
                &t.fecha.dia_y_mes,
                &[
                    ("semana", semana),
                    ("numero", &numero.to_string()),
                    ("mes", &t.fecha.meses[(mes - 1) as usize]),
                ],
            );
            con_anio(base, d, hoy)
        }
    }
}

/// El dia corto del boton: «17 dic» (con el año, si no es este).
pub fn fecha_corta(d: i64, hoy: i64, t: &Textos) -> String {
    let (_, mes, numero) = fy::fecha_de(d);
    let base = fy::rellenar(
        &t.fecha_corta,
        &[
            ("numero", &numero.to_string()),
            ("mes", &t.fecha.meses[(mes - 1) as usize]),
        ],
    );
    con_anio(base, d, hoy)
}

/// La hora (`minuto_del_dia`, 0..1440): «08:41» con el reloj de 24 horas;
/// «8:41 a. m.» (o lo de cada idioma) con el de 12.
pub fn texto_de_hora(minuto_del_dia: u32, de24: bool, t: &Textos) -> String {
    let (h, m) = (minuto_del_dia / 60, minuto_del_dia % 60);
    if de24 {
        format!("{h:02}:{m:02}")
    } else {
        let marca = if es_pm(h) { &t.pm } else { &t.am };
        format!("{}:{m:02} {marca}", hora12(i64::from(h)))
    }
}

/// **El «cuándo» del boton**: «el 17 dic a las 08:41», «hoy a las 08:41»,
/// «mañana a las 08:41»; con solo el dia, «el 17 dic», «hoy», «mañana»; con
/// solo la hora, «a las 08:41» (o, si sin pasado cae mañana, «mañana a las
/// …»).
pub fn cuando(
    m: i64,
    hoy: i64,
    modo: Modo,
    permitir_pasado: bool,
    t: &Textos,
    de24: bool,
) -> String {
    let hora = texto_de_hora(fy::minuto_del_dia(m), de24, t);
    let d = fy::dia_del(m);
    let dias = d - hoy;
    let dia = fecha_corta(d, hoy, t);
    let r = |p: &str| fy::rellenar(p, &[("dia", &dia), ("hora", &hora)]);
    match modo {
        Modo::SoloHora if permitir_pasado || dias == 0 => r(&t.cuando_hora),
        Modo::SoloHora => r(&t.cuando_manana_hora),
        Modo::SoloFecha => match dias {
            0 => t.cuando_hoy.clone(),
            1 => t.cuando_manana.clone(),
            _ => r(&t.cuando_dia),
        },
        Modo::FechaYHora => match dias {
            0 => r(&t.cuando_hoy_hora),
            1 => r(&t.cuando_manana_hora),
            _ => r(&t.cuando_dia_hora),
        },
    }
}

/// **El texto vivo del boton**: «Recordar el 17 dic a las 08:41».
#[allow(clippy::too_many_arguments)] // lo mismo que `cuando` y la accion
pub fn texto_del_boton(
    accion: Accion,
    m: i64,
    hoy: i64,
    modo: Modo,
    permitir_pasado: bool,
    t: &Textos,
    de24: bool,
) -> String {
    let plantilla = match accion {
        Accion::Recordar => &t.boton_recordar,
        Accion::Llamar => &t.boton_llamar,
        Accion::Poner => &t.boton_poner,
    };
    fy::rellenar(
        plantilla,
        &[("cuando", &cuando(m, hoy, modo, permitir_pasado, t, de24))],
    )
}

// ---------------------------------------------------------------- el estado

/// Las columnas de ruedas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Columna {
    Dia,
    Hora,
    Minuto,
    AmPm,
}

impl Columna {
    /// Su sitio en un arreglo de cuatro (los giros de la ventana).
    pub fn indice(self) -> usize {
        match self {
            Columna::Dia => 0,
            Columna::Hora => 1,
            Columna::Minuto => 2,
            Columna::AmPm => 3,
        }
    }

    /// Lo que pesa su ancho en la fila (el dia, casi el doble).
    pub fn peso(self, modo: Modo) -> f32 {
        match self {
            Columna::Dia if modo == Modo::SoloFecha => 1.0,
            Columna::Dia => 1.9,
            Columna::AmPm => 0.9,
            _ => 1.0,
        }
    }

    /// Si da la vuelta (despues de 59, 00).
    pub fn en_bucle(self) -> bool {
        matches!(self, Columna::Hora | Columna::Minuto)
    }
}

/// Las columnas que se ven con ese modo y ese reloj.
pub fn columnas(modo: Modo, de24: bool) -> Vec<Columna> {
    let mut v = Vec::with_capacity(4);
    if modo != Modo::SoloHora {
        v.push(Columna::Dia);
    }
    if modo != Modo::SoloFecha {
        v.push(Columna::Hora);
        v.push(Columna::Minuto);
        if !de24 {
            v.push(Columna::AmPm);
        }
    }
    v
}

/// Donde esta el foco del teclado: una rueda o la pildora de repetir.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Foco {
    Columna(Columna),
    Repetir,
}

/// Lo que pide una tecla.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Respuesta {
    /// No era suya.
    Nada,
    /// Cambio lo que se ve.
    Cambio,
    /// Listo: lo elegido (nunca en el pasado, si no se deja).
    Elegido(Eleccion),
    Cancelar,
}

/// **El estado del selector**, sin ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selector {
    pub opciones: Opciones,
    pub de24: bool,
    /// Lo elegido en las ruedas (ms locales, sin segundos). Puede quedar en
    /// el pasado mientras se gira: el aviso sale en rojo y el boton no deja.
    pub elegido: i64,
    pub repeticion: Option<Repeticion>,
    /// El dia de hoy al abrir y los de la rueda.
    pub hoy: i64,
    pub dias: Dias,
    pub foco: Foco,
    /// Los chips de la repeticion, desplegados.
    pub repetir_abierta: bool,
    /// El tipo de aviso elegido en la fila «Cómo avisar», si la hay.
    pub tipo: Option<TipoDeAviso>,
}

impl Selector {
    pub fn nuevo(inicial: Option<i64>, ahora: i64, opciones: Opciones, de24: bool) -> Selector {
        let ya = fy::minuto(ahora);
        let elegido = inicio(inicial, ya, opciones.permitir_pasado);
        let hoy = fy::dia_del(ya);
        let cols = columnas(opciones.modo, de24);
        Selector {
            opciones,
            de24,
            elegido,
            repeticion: opciones.repeticion,
            hoy,
            dias: dias(hoy, fy::dia_del(elegido), opciones.permitir_pasado),
            foco: Foco::Columna(cols[0]),
            repetir_abierta: false,
            tipo: opciones.aviso.map(AvisoDelSelector::tipo_inicial),
        }
    }

    /// **La accion que manda ahora** (la del boton y el titulo): la de quien
    /// abrio, o la del tipo de aviso elegido.
    pub fn accion(&self) -> Accion {
        accion_con(self.opciones.accion, self.tipo)
    }

    /// **Elige un tipo de aviso** (un chip de «Cómo avisar»). Devuelve si
    /// cambio: «Con mi voz» sin grabacion no se puede elegir.
    pub fn elegir_tipo(&mut self, t: TipoDeAviso) -> bool {
        match self.opciones.aviso {
            Some(a) if a.se_puede(t) && self.tipo != Some(t) => {
                self.tipo = Some(t);
                true
            }
            _ => false,
        }
    }

    pub fn columnas(&self) -> Vec<Columna> {
        columnas(self.opciones.modo, self.de24)
    }

    /// Cuantos valores tiene una rueda.
    pub fn cuantos(&self, c: Columna) -> i64 {
        match c {
            Columna::Dia => self.dias.cuantos,
            Columna::Hora if self.de24 => 24,
            Columna::Hora => 12,
            Columna::Minuto => 60,
            Columna::AmPm => 2,
        }
    }

    fn reloj(&self) -> (u32, u32) {
        let m = fy::minuto_del_dia(self.elegido);
        (m / 60, m % 60)
    }

    /// El valor (su fila) de una rueda.
    pub fn indice(&self, c: Columna) -> i64 {
        let (h, m) = self.reloj();
        match c {
            Columna::Dia => self.dias.indice(fy::dia_del(self.elegido)),
            Columna::Hora if self.de24 => i64::from(h),
            Columna::Hora => i64::from(h % 12),
            Columna::Minuto => i64::from(m),
            Columna::AmPm => i64::from(es_pm(h)),
        }
    }

    /// Pone una rueda en su fila `i`.
    pub fn poner(&mut self, c: Columna, i: i64) {
        let i = i.clamp(0, self.cuantos(c) - 1);
        let (h, m) = self.reloj();
        let d = fy::dia_del(self.elegido);
        self.elegido = match c {
            Columna::Dia => fy::en(self.dias.dia(i), h, m),
            Columna::Hora if self.de24 => fy::en(d, i as u32, m),
            Columna::Hora => fy::en(d, hora24(i, es_pm(h)), m),
            Columna::Minuto => fy::en(d, h, i as u32),
            Columna::AmPm => fy::en(d, hora24(i64::from(h), i == 1), m),
        };
    }

    /// **Gira una rueda** `pasos` (positivo: hacia adelante). Devuelve si
    /// cambio algo.
    pub fn girar(&mut self, c: Columna, pasos: i64) -> bool {
        let antes = self.elegido;
        let i = paso(self.indice(c), self.cuantos(c), pasos, c.en_bucle());
        self.poner(c, i);
        self.elegido != antes
    }

    /// La fila `k` filas mas alla de la elegida, si la hay (la del dia no da
    /// la vuelta).
    pub fn fila_a(&self, c: Columna, k: i64) -> Option<i64> {
        let n = self.cuantos(c);
        let i = self.indice(c) + k;
        if c.en_bucle() {
            Some(i.rem_euclid(n))
        } else {
            (0..n).contains(&i).then_some(i)
        }
    }

    /// Lo que se lee en la fila `i` de una rueda.
    pub fn texto(&self, c: Columna, i: i64, t: &Textos) -> String {
        match c {
            Columna::Dia => etiqueta_de_dia(self.dias.dia(i), self.hoy, t),
            Columna::Hora if self.de24 => format!("{i:02}"),
            Columna::Hora => hora12(i).to_string(),
            Columna::Minuto => format!("{i:02}"),
            Columna::AmPm if i == 1 => t.pm.clone(),
            Columna::AmPm => t.am.clone(),
        }
    }

    /// **Va a un momento** (un atajo): las ruedas ruedan hasta alli.
    pub fn ir_a(&mut self, momento: i64) {
        self.elegido = fy::minuto(momento);
        let d = fy::dia_del(self.elegido);
        if d < self.dias.primero || d >= self.dias.primero + self.dias.cuantos {
            self.dias = dias(self.hoy, d, self.opciones.permitir_pasado);
        }
    }

    pub fn efectivo(&self, ahora: i64) -> i64 {
        efectivo(
            self.elegido,
            fy::minuto(ahora),
            self.opciones.modo,
            self.opciones.permitir_pasado,
        )
    }

    /// Si lo de las ruedas se puede aceptar ahora.
    pub fn vale(&self, ahora: i64) -> bool {
        let ya = fy::minuto(ahora);
        valido(
            self.efectivo(ahora),
            ya,
            self.opciones.modo,
            self.opciones.permitir_pasado,
        )
    }

    /// **Lo que se acepta**: nunca una hora pasada (si no se deja).
    pub fn aceptar(&self, ahora: i64) -> Option<Eleccion> {
        self.vale(ahora).then(|| Eleccion {
            momento: self.efectivo(ahora),
            repeticion: self.repeticion,
            tipo: self.tipo,
        })
    }

    pub fn texto_del_boton(&self, ahora: i64, t: &Textos) -> String {
        let ya = fy::minuto(ahora);
        texto_del_boton(
            self.accion(),
            self.efectivo(ahora),
            fy::dia_del(ya),
            self.opciones.modo,
            self.opciones.permitir_pasado,
            t,
            self.de24,
        )
    }

    /// Elige una repeticion (un chip) y recoge los chips.
    pub fn elegir_repeticion(&mut self, r: Repeticion) {
        if self.repeticion.is_some() {
            self.repeticion = Some(r);
        }
        self.repetir_abierta = false;
    }

    /// Despliega o recoge los chips (un clic en la pildora).
    pub fn alternar_repetir(&mut self) {
        self.repetir_abierta = self.repeticion.is_some() && !self.repetir_abierta;
    }

    /// Por donde pasa Tab: las ruedas y, si la hay, la pildora.
    pub fn focos(&self) -> Vec<Foco> {
        let mut v: Vec<Foco> = self.columnas().into_iter().map(Foco::Columna).collect();
        if self.repeticion.is_some() {
            v.push(Foco::Repetir);
        }
        v
    }

    fn mover_foco(&mut self, delta: i64, vuelta: bool) -> Respuesta {
        let focos = self.focos();
        let i = focos.iter().position(|f| *f == self.foco).unwrap_or(0) as i64;
        let j = paso(i, focos.len() as i64, delta, vuelta) as usize;
        if focos[j] == self.foco {
            return Respuesta::Nada;
        }
        self.foco = focos[j];
        Respuesta::Cambio
    }

    fn girar_foco(&mut self, pasos: i64) -> Respuesta {
        match self.foco {
            Foco::Columna(c) => {
                if self.girar(c, pasos) {
                    Respuesta::Cambio
                } else {
                    Respuesta::Nada
                }
            }
            Foco::Repetir => match self.repeticion {
                Some(r) => {
                    self.repeticion = Some(r.otra(pasos.signum() as i32));
                    self.repetir_abierta = true;
                    Respuesta::Cambio
                }
                None => Respuesta::Nada,
            },
        }
    }

    /// **Una tecla**: ↑ ↓ giran la rueda con el foco (Re Pag y Av Pag, a
    /// saltos: una semana, seis horas, un cuarto), ← → y Tab (Mayus+Tab hacia
    /// atras) pasan de una rueda a otra y a la pildora de repetir, donde ↑ ↓
    /// ← → cambian la repeticion y el espacio despliega los chips. Inicio
    /// lleva el dia a hoy. Intro acepta (si vale) y Esc recoge los chips o,
    /// si no estan, cancela.
    pub fn tecla(&mut self, tecla: u32, shift: bool, ahora: i64) -> Respuesta {
        let salto = |c: Foco| match c {
            Foco::Columna(Columna::Dia) => 7,
            Foco::Columna(Columna::Hora) => 6,
            Foco::Columna(Columna::Minuto) => 15,
            _ => 1,
        };
        match tecla {
            vk::ESCAPE if self.repetir_abierta => {
                self.repetir_abierta = false;
                Respuesta::Cambio
            }
            vk::ESCAPE => Respuesta::Cancelar,
            vk::INTRO => match self.aceptar(ahora) {
                Some(e) => Respuesta::Elegido(e),
                None => Respuesta::Nada,
            },
            vk::TAB => self.mover_foco(if shift { -1 } else { 1 }, true),
            vk::ESPACIO if self.foco == Foco::Repetir => {
                self.alternar_repetir();
                Respuesta::Cambio
            }
            vk::IZQUIERDA | vk::DERECHA if self.foco == Foco::Repetir => {
                self.girar_foco(if tecla == vk::IZQUIERDA { -1 } else { 1 })
            }
            vk::IZQUIERDA => self.mover_foco(-1, false),
            vk::DERECHA => self.mover_foco(1, false),
            vk::ARRIBA => self.girar_foco(-1),
            vk::ABAJO => self.girar_foco(1),
            vk::RE_PAG => self.girar_foco(-salto(self.foco)),
            vk::AV_PAG => self.girar_foco(salto(self.foco)),
            vk::INICIO if self.foco == Foco::Columna(Columna::Dia) => {
                let hoy = self.dias.indice(self.hoy);
                let antes = self.elegido;
                self.poner(Columna::Dia, hoy);
                if self.elegido != antes {
                    Respuesta::Cambio
                } else {
                    Respuesta::Nada
                }
            }
            _ => Respuesta::Nada,
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::fecha_y_hora::{dia_de, en};

    /// El reloj fijo de las del movil: martes 15 de diciembre de 2026, 8:38:20.
    fn ahora() -> i64 {
        en(dia_de(2026, 12, 15), 8, 38) + 20_000
    }

    fn a(anio: i32, mes: u32, dia: u32, h: u32, m: u32) -> i64 {
        en(dia_de(anio, mes, dia), h, m)
    }

    fn hoy() -> i64 {
        dia_de(2026, 12, 15)
    }

    fn ingles() -> Textos {
        let mut f = fy::Textos {
            hoy: "Today".into(),
            manana: "Tomorrow".into(),
            dia_y_mes: "{semana}, {mes} {numero}".into(),
            ..fy::Textos::default()
        };
        f.semana_corta = ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"].map(str::to_string);
        f.meses = [
            "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
        ]
        .map(str::to_string);
        Textos {
            fecha: f,
            fecha_corta: "{mes} {numero}".into(),
            am: "AM".into(),
            pm: "PM".into(),
            cuando_dia_hora: "on {dia} at {hora}".into(),
            cuando_hoy_hora: "today at {hora}".into(),
            cuando_manana_hora: "tomorrow at {hora}".into(),
            cuando_dia: "on {dia}".into(),
            cuando_hoy: "today".into(),
            cuando_manana: "tomorrow".into(),
            cuando_hora: "at {hora}".into(),
            boton_recordar: "Remind me {cuando}".into(),
            boton_llamar: "Call me {cuando}".into(),
            boton_poner: "Set {cuando}".into(),
        }
    }

    #[test]
    fn la_hora_de_partida_se_redondea_hacia_arriba_a_los_cinco_minutos() {
        assert_eq!(redondear_arriba(ahora(), 5), a(2026, 12, 15, 8, 40));
        // En un multiplo justo, el siguiente: nadie pide un recordatorio para ya.
        assert_eq!(
            redondear_arriba(a(2026, 12, 15, 8, 40), 5),
            a(2026, 12, 15, 8, 45)
        );
        assert_eq!(
            redondear_arriba(a(2026, 12, 15, 8, 57), 5),
            a(2026, 12, 15, 9, 0)
        );
        assert_eq!(
            redondear_arriba(a(2026, 12, 31, 23, 58), 5),
            a(2027, 1, 1, 0, 0)
        );
    }

    #[test]
    fn empieza_en_lo_que_ya_tenia_si_sirve_y_si_no_en_ahora_redondeado() {
        let manana = a(2026, 12, 16, 9, 15) + 30_000;
        assert_eq!(inicio(Some(manana), ahora(), false), a(2026, 12, 16, 9, 15));
        let ayer = a(2026, 12, 14, 9, 15);
        assert_eq!(inicio(Some(ayer), ahora(), false), a(2026, 12, 15, 8, 40));
        assert_eq!(inicio(Some(ayer), ahora(), true), ayer);
        assert_eq!(inicio(None, ahora(), true), a(2026, 12, 15, 8, 40));
    }

    #[test]
    fn las_ruedas_de_horas_y_minutos_dan_la_vuelta_y_la_del_dia_no() {
        assert_eq!(paso(59, 60, 1, true), 0);
        assert_eq!(paso(0, 24, -1, true), 23);
        assert_eq!(paso(0, 730, -1, false), 0);
        assert_eq!(paso(729, 730, 1, false), 729);
        let mut s = Selector::nuevo(
            Some(a(2026, 12, 16, 23, 59)),
            ahora(),
            Opciones::default(),
            true,
        );
        // Los minutos dan la vuelta en la misma hora; las horas, en el mismo dia.
        assert!(s.girar(Columna::Minuto, 1));
        assert_eq!(s.elegido, a(2026, 12, 16, 23, 0));
        assert!(s.girar(Columna::Hora, 1));
        assert_eq!(s.elegido, a(2026, 12, 16, 0, 0));
        // El dia no pasa de hoy hacia atras.
        assert!(s.girar(Columna::Dia, -5));
        assert_eq!(s.elegido, a(2026, 12, 15, 0, 0));
        assert!(!s.girar(Columna::Dia, -1));
        // Las filas de alrededor: en bucle dan la vuelta; el dia, no.
        assert_eq!(s.fila_a(Columna::Minuto, -1), Some(59));
        assert_eq!(s.fila_a(Columna::Dia, -1), None);
        assert_eq!(s.fila_a(Columna::Dia, 2), Some(2));
    }

    #[test]
    fn el_reloj_de_doce_horas() {
        assert_eq!([0, 1, 2, 11].map(hora12), [12, 1, 2, 11]);
        assert!(!es_pm(11));
        assert!(es_pm(12));
        assert_eq!(hora24(0, false), 0);
        assert_eq!(hora24(0, true), 12);
        assert_eq!(hora24(8, true), 20);
        assert_eq!(hora24(20, false), 8);
        let t = ingles();
        assert_eq!(texto_de_hora(8 * 60 + 41, false, &t), "8:41 AM");
        assert_eq!(texto_de_hora(0, false, &t), "12:00 AM");
        assert_eq!(texto_de_hora(8 * 60 + 41, true, &t), "08:41");
        // Con cuatro ruedas: AM y PM cambia la tarde por la mañana.
        let mut s = Selector::nuevo(
            Some(a(2026, 12, 16, 20, 5)),
            ahora(),
            Opciones::default(),
            false,
        );
        assert_eq!(
            s.columnas(),
            vec![Columna::Dia, Columna::Hora, Columna::Minuto, Columna::AmPm]
        );
        assert_eq!(s.indice(Columna::Hora), 8);
        assert_eq!(s.texto(Columna::Hora, 0, &t), "12");
        assert_eq!(s.indice(Columna::AmPm), 1);
        s.poner(Columna::AmPm, 0);
        assert_eq!(s.elegido, a(2026, 12, 16, 8, 5));
        // La hora de 12 no toca AM o PM.
        s.girar(Columna::Hora, 5);
        assert_eq!(s.elegido, a(2026, 12, 16, 1, 5));
    }

    #[test]
    fn los_dias_de_la_rueda_sin_pasado_empiezan_hoy_y_con_pasado_un_anio_antes() {
        let d = dias(hoy(), dia_de(2026, 12, 17), false);
        assert_eq!(d.primero, hoy());
        assert_eq!(d.indice(dia_de(2026, 12, 17)), 2);
        assert_eq!(d.dia(2), dia_de(2026, 12, 17));
        assert_eq!(d.cuantos, DIAS_ADELANTE + 1);
        assert_eq!(dias(hoy(), hoy(), true).primero, hoy() - DIAS_ATRAS);
        let lejos = dia_de(2030, 1, 1);
        let l = dias(hoy(), lejos, false);
        assert_eq!(l.dia(l.cuantos - 1), lejos);
        // Un atajo mas alla de la rueda la alarga.
        let mut s = Selector::nuevo(None, ahora(), Opciones::default(), true);
        s.ir_a(en(lejos, 9, 0));
        assert_eq!(s.indice(Columna::Dia), s.dias.cuantos - 1);
        assert_eq!(s.elegido, en(lejos, 9, 0));
    }

    #[test]
    fn el_pasado_no_vale_salvo_con_solo_la_hora_que_pasa_a_manana() {
        let ya = fy::minuto(ahora());
        let antes = a(2026, 12, 15, 8, 30);
        let f = Modo::FechaYHora;
        assert!(!valido(antes, ya, f, false));
        assert!(!valido(ya, ya, f, false));
        assert!(valido(antes, ya, f, true));
        assert!(valido(a(2026, 12, 15, 8, 39), ya, f, false));
        assert!(valido(antes, ya, Modo::SoloFecha, false));
        assert!(!valido(antes - fy::DIA_MS, ya, Modo::SoloFecha, false));
        let e = efectivo(antes, ya, Modo::SoloHora, false);
        assert_eq!(e, a(2026, 12, 16, 8, 30));
        assert!(valido(e, ya, Modo::SoloHora, false));
        assert_eq!(efectivo(antes, ya, Modo::SoloHora, true), antes);
    }

    #[test]
    fn el_boton_nunca_acepta_una_hora_pasada() {
        let mut s = Selector::nuevo(None, ahora(), Opciones::default(), true);
        assert_eq!(s.elegido, a(2026, 12, 15, 8, 40));
        // Girar la hora hacia atras deja lo elegido en el pasado: no se acepta.
        s.girar(Columna::Hora, -1);
        assert!(!s.vale(ahora()));
        assert_eq!(s.aceptar(ahora()), None);
        assert_eq!(s.tecla(vk::INTRO, false, ahora()), Respuesta::Nada);
        // Y si el reloj pasa la hora elegida con la hoja abierta, tampoco.
        s.girar(Columna::Hora, 1);
        assert!(s.vale(ahora()));
        assert_eq!(s.aceptar(a(2026, 12, 15, 8, 41)), None);
        assert_eq!(
            s.tecla(vk::INTRO, false, ahora()),
            Respuesta::Elegido(Eleccion {
                momento: a(2026, 12, 15, 8, 40),
                repeticion: None,
                tipo: None
            })
        );
        // Lo que no avisa (una alarma) si deja.
        let o = Opciones {
            permitir_pasado: true,
            ..Opciones::default()
        };
        let p = Selector::nuevo(Some(a(2026, 12, 14, 7, 0)), ahora(), o, true);
        assert_eq!(
            p.aceptar(ahora()).map(|e| e.momento),
            Some(a(2026, 12, 14, 7, 0))
        );
    }

    #[test]
    fn como_avisar_cambia_el_boton_y_la_voz_sin_grabacion_no_se_elige() {
        // Sin la fila, la accion de quien abre y ningun tipo.
        let s = Selector::nuevo(None, ahora(), Opciones::default(), true);
        assert_eq!(s.tipo, None);
        assert_eq!(s.accion(), Accion::Recordar);
        // Con la fila y la voz pedida sin grabacion: sale la llamada.
        let o = Opciones {
            aviso: Some(AvisoDelSelector {
                inicial: TipoDeAviso::Voz,
                hay_grabacion: false,
            }),
            ..Opciones::default()
        };
        let mut s = Selector::nuevo(Some(a(2026, 12, 16, 9, 0)), ahora(), o, true);
        assert_eq!(s.tipo, Some(TipoDeAviso::Llamada));
        assert_eq!(s.accion(), Accion::Llamar);
        assert!(!s.elegir_tipo(TipoDeAviso::Voz));
        assert!(s.texto_del_boton(ahora(), &ingles()).starts_with("Call me"));
        // La notificacion vuelve a «Recordar» y vuelve en lo elegido.
        assert!(s.elegir_tipo(TipoDeAviso::Notificacion));
        assert!(
            s.texto_del_boton(ahora(), &ingles())
                .starts_with("Remind me")
        );
        assert_eq!(
            s.aceptar(ahora()).map(|e| e.tipo),
            Some(Some(TipoDeAviso::Notificacion))
        );
        // Con grabacion, la voz si.
        let o = Opciones {
            aviso: Some(AvisoDelSelector {
                inicial: TipoDeAviso::Notificacion,
                hay_grabacion: true,
            }),
            ..Opciones::default()
        };
        let mut s = Selector::nuevo(None, ahora(), o, true);
        assert!(s.elegir_tipo(TipoDeAviso::Voz));
        assert_eq!(s.accion(), Accion::Llamar);
    }

    #[test]
    fn la_pildora_de_repetir_despliega_sus_chips() {
        let o = Opciones {
            repeticion: Some(Repeticion::Nunca),
            ..Opciones::default()
        };
        let mut s = Selector::nuevo(Some(a(2026, 12, 16, 9, 0)), ahora(), o, true);
        assert_eq!(
            s.focos(),
            vec![
                Foco::Columna(Columna::Dia),
                Foco::Columna(Columna::Hora),
                Foco::Columna(Columna::Minuto),
                Foco::Repetir
            ]
        );
        // Tab llega a la pildora y da la vuelta; Mayus+Tab va hacia atras.
        for _ in 0..3 {
            s.tecla(vk::TAB, false, ahora());
        }
        assert_eq!(s.foco, Foco::Repetir);
        s.tecla(vk::TAB, false, ahora());
        assert_eq!(s.foco, Foco::Columna(Columna::Dia));
        s.tecla(vk::TAB, true, ahora());
        assert_eq!(s.foco, Foco::Repetir);
        // El espacio despliega; las flechas cambian; Esc recoge y no cancela.
        s.tecla(vk::ESPACIO, false, ahora());
        assert!(s.repetir_abierta);
        s.tecla(vk::ABAJO, false, ahora());
        s.tecla(vk::DERECHA, false, ahora());
        assert_eq!(s.repeticion, Some(Repeticion::Laborables));
        assert_eq!(s.tecla(vk::ESCAPE, false, ahora()), Respuesta::Cambio);
        assert!(!s.repetir_abierta);
        assert_eq!(s.tecla(vk::ESCAPE, false, ahora()), Respuesta::Cancelar);
        // Un chip elige y recoge.
        s.alternar_repetir();
        s.elegir_repeticion(Repeticion::Anual);
        assert!(!s.repetir_abierta);
        assert_eq!(
            s.aceptar(ahora()).and_then(|e| e.repeticion),
            Some(Repeticion::Anual)
        );
        assert_eq!(Repeticion::Anual.otra(1), Repeticion::Anual);
        assert_eq!(Repeticion::Nunca.otra(-1), Repeticion::Nunca);
        // Sin repeticion no hay pildora.
        let mut sin = Selector::nuevo(None, ahora(), Opciones::default(), true);
        sin.alternar_repetir();
        assert!(!sin.repetir_abierta);
        assert!(!sin.focos().contains(&Foco::Repetir));
    }

    #[test]
    fn las_flechas_giran_y_cambian_de_rueda() {
        let mut s = Selector::nuevo(
            Some(a(2026, 12, 16, 9, 0)),
            ahora(),
            Opciones::default(),
            true,
        );
        assert_eq!(s.tecla(vk::IZQUIERDA, false, ahora()), Respuesta::Nada);
        s.tecla(vk::ABAJO, false, ahora());
        assert_eq!(s.elegido, a(2026, 12, 17, 9, 0));
        s.tecla(vk::AV_PAG, false, ahora());
        assert_eq!(s.elegido, a(2026, 12, 24, 9, 0));
        s.tecla(vk::INICIO, false, ahora());
        assert_eq!(s.elegido, a(2026, 12, 15, 9, 0));
        s.tecla(vk::DERECHA, false, ahora());
        s.tecla(vk::ARRIBA, false, ahora());
        assert_eq!(s.elegido, a(2026, 12, 15, 8, 0));
        s.tecla(vk::DERECHA, false, ahora());
        s.tecla(vk::AV_PAG, false, ahora());
        assert_eq!(s.elegido, a(2026, 12, 15, 8, 15));
        assert_eq!(s.tecla(vk::DERECHA, false, ahora()), Respuesta::Nada);
        assert_eq!(s.foco, Foco::Columna(Columna::Minuto));
    }

    #[test]
    fn arrastrar_trae_lo_de_antes_hacia_abajo_y_deja_la_rueda_corrida() {
        // Media fila: aun nada, corrida media fila hacia abajo.
        assert_eq!(arrastre(10.0, 44.0, 0), (0, -10.0 / 44.0));
        // Fila y cuarto hacia abajo: un paso atras, y el cuarto que sobra.
        let (n, c) = arrastre(55.0, 44.0, 0);
        assert_eq!(n, -1);
        assert!((c - (-0.25)).abs() < 1e-5);
        // Lo ya aplicado no se repite.
        assert_eq!(arrastre(55.0, 44.0, -1).0, 0);
        // Hacia arriba, hacia adelante.
        assert_eq!(arrastre(-90.0, 44.0, 0).0, 2);
        assert_eq!(arrastre(5.0, 0.0, 0), (0, 0.0));
    }

    #[test]
    fn la_rueda_de_los_dias_dice_hoy_manana_y_el_dia_corto() {
        let t = Textos::default();
        assert_eq!(etiqueta_de_dia(hoy(), hoy(), &t), "Hoy");
        assert_eq!(etiqueta_de_dia(hoy() + 1, hoy(), &t), "Mañana");
        assert_eq!(
            etiqueta_de_dia(dia_de(2026, 12, 17), hoy(), &t),
            "jue 17 dic"
        );
        assert_eq!(
            etiqueta_de_dia(dia_de(2027, 1, 1), hoy(), &t),
            "vie 1 ene 2027"
        );
        assert_eq!(
            etiqueta_de_dia(dia_de(2026, 12, 17), hoy(), &ingles()),
            "Thu, Dec 17"
        );
    }

    #[test]
    fn el_texto_del_boton_dice_en_vivo_lo_que_va_a_pasar() {
        let t = Textos::default();
        let f = Modo::FechaYHora;
        let r = Accion::Recordar;
        let b = |m: i64, modo: Modo, ac: Accion, pasado: bool| {
            texto_del_boton(ac, m, hoy(), modo, pasado, &t, true)
        };
        assert_eq!(
            b(a(2026, 12, 17, 8, 41), f, r, false),
            "Recordar el 17 dic a las 08:41"
        );
        assert_eq!(
            b(a(2026, 12, 15, 18, 5), f, r, false),
            "Recordar hoy a las 18:05"
        );
        assert_eq!(
            b(a(2026, 12, 16, 9, 0), f, r, false),
            "Recordar mañana a las 09:00"
        );
        assert_eq!(
            b(a(2027, 2, 3, 7, 30), f, r, false),
            "Recordar el 3 feb 2027 a las 07:30"
        );
        assert_eq!(
            b(a(2026, 12, 16, 9, 0), f, Accion::Llamar, false),
            "Llamar mañana a las 09:00"
        );
        assert_eq!(
            b(a(2026, 12, 17, 8, 41), Modo::SoloFecha, r, false),
            "Recordar el 17 dic"
        );
        assert_eq!(
            b(a(2026, 12, 15, 8, 41), Modo::SoloFecha, r, false),
            "Recordar hoy"
        );
        assert_eq!(
            b(a(2026, 12, 15, 7, 5), Modo::SoloHora, Accion::Poner, true),
            "Poner a las 07:05"
        );
        assert_eq!(
            b(a(2026, 12, 16, 7, 5), Modo::SoloHora, r, false),
            "Recordar mañana a las 07:05"
        );
        assert_eq!(
            texto_del_boton(r, a(2026, 12, 17, 8, 41), hoy(), f, false, &ingles(), false),
            "Remind me on Dec 17 at 8:41 AM"
        );
        // El del selector usa lo efectivo: solo la hora, ya pasada, es mañana.
        let o = Opciones {
            modo: Modo::SoloHora,
            ..Opciones::default()
        };
        let mut s = Selector::nuevo(None, ahora(), o, true);
        assert_eq!(s.columnas(), vec![Columna::Hora, Columna::Minuto]);
        s.girar(Columna::Hora, -1);
        assert!(s.vale(ahora()));
        assert_eq!(
            s.texto_del_boton(ahora(), &t),
            "Recordar mañana a las 07:40"
        );
    }

    #[test]
    fn los_titulos_por_omision() {
        assert_eq!(
            Accion::Recordar.clave_del_titulo(Modo::FechaYHora),
            "sel-titulo-recordatorio"
        );
        assert_eq!(
            Accion::Llamar.clave_del_titulo(Modo::FechaYHora),
            "sel-titulo-llamada"
        );
        assert_eq!(
            Accion::Poner.clave_del_titulo(Modo::SoloFecha),
            "sel-titulo-dia"
        );
        assert_eq!(
            Accion::Poner.clave_del_titulo(Modo::SoloHora),
            "sel-titulo-hora"
        );
    }
}
