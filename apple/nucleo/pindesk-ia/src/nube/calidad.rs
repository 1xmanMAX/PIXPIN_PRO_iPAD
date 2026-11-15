//! **Que modelo de Claude contesta cada vuelta** (12-nov-2026, puerto de
//! `ia/Calidad.kt` de Android v0.206, commits f82e078b y 1f4d7cc2). El
//! dueno: «los resultados del asistente son muy basicos, no se comparan con
//! Claude en la web; le digo "genera un plano" y lo hace a medias».
//!
//! Antes todo iba con Claude Haiku 5.5 a esfuerzo medio. Ahora, segun el
//! ajuste «Calidad de las respuestas» (Ajustes → Asistente, `[asistente]
//! calidad`), la misma tabla que Android:
//!
//! | Modo        | Conversar, preguntas | Crear, dibujar, calcular, varios pasos | El plan del turno |
//! |-------------|----------------------|----------------------------------------|-------------------|
//! | Automatica  | Sonnet 5.5, medio    | Opus 5.5, alto                         | Sonnet 5.5, bajo  |
//! | Maxima      | Opus 5.5, alto       | Opus 5.5, alto                         | Sonnet 5.5, bajo  |
//! | Ahorro      | Sonnet 5.5, bajo     | Sonnet 5.5, bajo                       | Sonnet 5.5, bajo  |
//!
//! - **Si el pedido es un trabajo** ([`es_trabajo`]): por sus palabras
//!   (crear, dibujar, plano, calcular, codigo, informe…; lo mismo que
//!   `artefactos::pide_crear`), por lo largo o por traer una lista. Sin
//!   llamar a ningun modelo para decidir.
//! - **Y si el turno lo descubre trabajando** ([`Ruta::para`]): en
//!   Automatica, en cuanto el modelo pide una herramienta de las que crean o
//!   dibujan ([`es_pesada`]) o el turno pasa de [`VUELTAS_PARA_SUBIR`]
//!   vueltas con herramientas, lo que queda va con Opus. Solo se sube: Opus
//!   lee el pensamiento de Sonnet, al reves no.
//! - Opus y Sonnet 5.5 piensan siempre: nunca `thinking: disabled` ni
//!   `budget_tokens` (dan 400), y el esfuerzo va siempre explicito.
//!
//! **La pildora del agente** (Android `ModeloDelAgente`, `283391f6` y
//! `5b9e1c6f`; el dueno: «que no use los modelos más fuertes como Opus salvo
//! para una tarea importante», y luego «mejor cámbialo a Sonnet»): otra
//! tabla, la de [`Ruta::del_agente`]:
//!
//! | Pedido                                   | Modelo                    |
//! |------------------------------------------|---------------------------|
//! | Conversar, abrir, buscar, planear        | Sonnet 5.5, bajo          |
//! | Importante (lo dice la app) o pesado     | Opus 5.5, bajo            |
//! | En Ahorro, lo importante                 | Sonnet 5.5, bajo          |
//!
//! Nunca Opus a esfuerzo alto desde la pildora (ni en Maxima), y varios pasos
//! ya no suben (Sonnet los da igual de bien): solo lo pesado del agente
//! ([`es_pesada_del_agente`]: dibujar, figuras, anotar en la capa de un
//! visor, proponer cambios).
//!
//! El servidor de PinDesk (`servidor/pindesk`, Android afbbe890) acepta Opus,
//! cobra el cupo segun el modelo y deja pasar las betas del respaldo: la app
//! solo manda el `model`, el esfuerzo y la cabecera `anthropic-beta`.

use std::sync::Mutex;

use crate::motor::{Peticion, Rol};

pub const OPUS: &str = "claude-opus-5-5";
pub const SONNET: &str = "claude-sonnet-5-5";
pub const HAIKU: &str = "claude-haiku-5-5";

/// El ajuste «Calidad de las respuestas».
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Modo {
    #[default]
    Automatica,
    Maxima,
    Ahorro,
}

impl Modo {
    /// En el orden de los botones de Ajustes.
    pub const TODOS: [Modo; 3] = [Modo::Automatica, Modo::Maxima, Modo::Ahorro];

    /// Como se guarda (`[asistente] calidad`), igual que en Android
    /// (`asistente_calidad`): vacio, `maxima` o `ahorro`.
    pub fn id(self) -> &'static str {
        match self {
            Modo::Automatica => "",
            Modo::Maxima => "maxima",
            Modo::Ahorro => "ahorro",
        }
    }

    /// El del ajuste; vacio o desconocido: Automatica.
    pub fn de(id: &str) -> Modo {
        let id = id.trim().to_lowercase();
        Modo::TODOS
            .into_iter()
            .find(|m| m.id() == id)
            .unwrap_or_default()
    }
}

/// El modelo, el esfuerzo (`output_config.effort`) y su nombre en la
/// pastilla del chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Eleccion {
    pub modelo: &'static str,
    pub esfuerzo: &'static str,
    pub nombre: &'static str,
}

pub const OPUS_ALTO: Eleccion = Eleccion {
    modelo: OPUS,
    esfuerzo: "high",
    nombre: "Claude Opus",
};
pub const SONNET_MEDIO: Eleccion = Eleccion {
    modelo: SONNET,
    esfuerzo: "medium",
    nombre: "Claude Sonnet",
};
pub const SONNET_BAJO: Eleccion = Eleccion {
    modelo: SONNET,
    esfuerzo: "low",
    nombre: "Claude Sonnet",
};
/// El fuerte de la pildora del agente: Opus, pero a esfuerzo bajo.
pub const OPUS_BAJO: Eleccion = Eleccion {
    modelo: OPUS,
    esfuerzo: "low",
    nombre: "Claude Opus",
};

/// **El fuerte de la pildora** segun el modo: en Ahorro, Sonnet; si no,
/// Opus; siempre a esfuerzo bajo.
pub fn fuerte_del_agente(modo: Modo) -> Eleccion {
    if modo == Modo::Ahorro {
        SONNET_BAJO
    } else {
        OPUS_BAJO
    }
}

/// **Lo que, pedido por el modelo, sube el pedido de la pildora al
/// fuerte**: dibujar, figuras, anotar en la capa de un visor y proponer
/// cambios (Android `ModeloDelAgente.PESADAS`).
pub fn es_pesada_del_agente(nombre: &str) -> bool {
    use crate::herramientas as h;
    [
        h::DIBUJAR,
        h::SVG,
        crate::figura_svg::NOMBRE,
        crate::acciones_documentos::ANOTAR,
        crate::acciones_documentos::PROPONER,
    ]
    .contains(&nombre.trim())
}

/// Con estos modelos va el respaldo del servidor de Anthropic si un filtro
/// rechaza (`fallbacks: "default"`) y el descarte del pensamiento que no
/// casa (`block_binding`). Tampoco admiten `thinking: disabled`.
pub fn con_respaldo(modelo: &str) -> bool {
    modelo.starts_with("claude-opus-5-5") || modelo.starts_with("claude-sonnet-5-5")
}

/// Como se llama un modelo en la pastilla («Claude Opus»), sea cual sea su
/// version.
pub fn nombre_de(modelo: &str) -> &'static str {
    if modelo.starts_with("claude-opus") {
        "Claude Opus"
    } else if modelo.starts_with("claude-sonnet") {
        "Claude Sonnet"
    } else if modelo.starts_with("claude-haiku") {
        "Claude Haiku"
    } else if modelo.starts_with("claude-fable") {
        "Claude Fable"
    } else {
        "Claude"
    }
}

/// **Las herramientas que hacen del turno un trabajo** si el modelo las
/// pide: dibujar, crear, calcular (las de crear archivos menos leer).
pub fn es_pesada(nombre: &str) -> bool {
    use crate::herramientas as h;
    let n = nombre.trim();
    [
        h::DIBUJAR,
        h::SVG,
        crate::figura_svg::NOMBRE,
        h::FUNCION,
        h::FISICA,
        h::PROBLEMA,
        h::CRONOGRAMA,
        crate::hoja::NOMBRE,
    ]
    .contains(&n)
        || (crate::artefactos::NOMBRES.contains(&n)
            && n != crate::artefactos::LEER
            && n != crate::artefactos::CLASE)
}

/// Con tantas vueltas con herramientas en un turno, ya es una tarea de
/// varios pasos.
pub const VUELTAS_PARA_SUBIR: usize = 4;

/// Lo mas largo que puede ser un pedido de conversacion: mas, y es un
/// encargo.
pub const LETRAS_DE_UN_ENCARGO: usize = 450;

/// Las palabras que piden un trabajo, por como empiezan (`dibuj` vale por
/// dibuja, dibujo, dibujame…). Las mismas que la expresion de Android.
const EMPIEZAN: &[&str] = &[
    "dibuj",
    "traz",
    "croquis",
    "diagrama",
    "esquema",
    "organigrama",
    "infograf",
    "ilustra",
    "maqueta",
    "isometric",
    "render",
    "cronograma",
    "calcul",
    "resuelv",
    "deriv",
    "integral",
    "demuestr",
    "demostra",
    "ecuacion",
    "problema",
    "ejercicio",
    "script",
    "presupuesto",
    "informe",
    "ensayo",
    "monografia",
    "analiza",
    "compara",
    "planifica",
    "optimiza",
    "disen",
    "estructura",
];

/// Y las que valen solo enteras.
const ENTERAS: &[&str] = &[
    "plano",
    "planos",
    "planta",
    "grafico",
    "graficos",
    "grafica",
    "graficas",
    "graficar",
    "resolver",
    "codigo",
    "python",
    "programar",
    "programacion",
    "excel",
    "tesis",
    "analisis",
];

/// Las de varias palabras.
const FRASES: &[&str] = &["hoja de calculo", "paso a paso"];

/// Minusculas sin tildes ni enes (como lo escribe la expresion de Android).
fn llano(t: &str) -> String {
    t.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            otro => otro,
        })
        .collect()
}

/// Si una linea empieza como un punto de una lista («1. », «2) », «- »).
fn es_punto(linea: &str) -> bool {
    let t = linea.trim_start();
    let digitos = t.chars().take_while(char::is_ascii_digit).count();
    let resto = if digitos > 0 {
        match t[digitos..].strip_prefix(['.', ')']) {
            Some(r) => r,
            None => return false,
        }
    } else {
        match t.strip_prefix(['-', '•', '*']) {
            Some(r) => r,
            None => return false,
        }
    };
    resto.starts_with(char::is_whitespace) && !resto.trim().is_empty()
}

/// **Si el pedido es un trabajo** (crear, dibujar, calcular, codigo,
/// documentos, varios pasos) y no una charla. Se equivoca a favor de la
/// calidad: una pregunta que nombra «un problema» va con Opus.
pub fn es_trabajo(pedido: &str) -> bool {
    let t = pedido.trim();
    if t.is_empty() {
        return false;
    }
    if crate::artefactos::pide_crear(t) {
        return true;
    }
    let bajo = llano(t);
    if FRASES.iter().any(|f| bajo.contains(f)) {
        return true;
    }
    let pide = bajo
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .any(|w| ENTERAS.contains(&w) || EMPIEZAN.iter().any(|e| w.starts_with(e)));
    if pide || t.chars().count() > LETRAS_DE_UN_ENCARGO {
        return true;
    }
    t.lines().filter(|l| es_punto(l)).count() >= 3
}

/// **La eleccion para un pedido**, antes de ver lo que hace el turno.
pub fn elegir(modo: Modo, trabajo: bool) -> Eleccion {
    match modo {
        Modo::Maxima => OPUS_ALTO,
        Modo::Ahorro => SONNET_BAJO,
        Modo::Automatica if trabajo => OPUS_ALTO,
        Modo::Automatica => SONNET_MEDIO,
    }
}

/// La vuelta de planear del agente: sin herramientas y con un tope de pocas
/// lineas (`agente::TOKENS_PLAN_PENSANDO`).
pub fn es_vuelta_de_plan(p: &Peticion) -> bool {
    p.herramientas.is_empty() && p.max_tokens <= crate::agente::TOKENS_PLAN_PENSANDO
}

/// A quien avisar cuando cambia lo elegido (la pastilla del chat).
pub type AlElegir = Box<dyn Fn(Eleccion) + Send + Sync>;

struct Estado {
    actual: Eleccion,
    avisada: Option<Eleccion>,
    /// Cuantos mensajes traia la primera vuelta de verdad: lo de despues es
    /// de este turno.
    inicio: Option<usize>,
}

/// **La ruta de un turno**: elige en cada vuelta (cada [`Peticion`]) y
/// recuerda si ya subio a Opus. Un turno, una ruta.
pub struct Ruta {
    pub modo: Modo,
    estado: Mutex<Estado>,
    al_elegir: Option<AlElegir>,
    /// La de la pildora del agente ([`Ruta::del_agente`]).
    agente: bool,
}

impl std::fmt::Debug for Ruta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ruta")
            .field("modo", &self.modo)
            .field("eleccion", &self.eleccion())
            .finish()
    }
}

impl Ruta {
    pub fn nueva(modo: Modo, trabajo: bool) -> Ruta {
        Ruta {
            modo,
            estado: Mutex::new(Estado {
                actual: elegir(modo, trabajo),
                avisada: None,
                inicio: None,
            }),
            al_elegir: None,
            agente: false,
        }
    }

    /// **La ruta de un pedido de la pildora**: Sonnet bajo de serie; el
    /// fuerte ([`fuerte_del_agente`]) si la app lo ve importante o, en
    /// cuanto el modelo pide algo pesado ([`es_pesada_del_agente`]), para lo
    /// que queda. Nunca Opus alto.
    pub fn del_agente(modo: Modo, importante: bool) -> Ruta {
        let mut r = Ruta::nueva(modo, false);
        r.agente = true;
        if let Ok(e) = r.estado.get_mut() {
            e.actual = if importante {
                fuerte_del_agente(modo)
            } else {
                SONNET_BAJO
            };
        }
        r
    }

    /// Con quien avisar al cambiar lo elegido.
    pub fn al_elegir(mut self, f: AlElegir) -> Ruta {
        self.al_elegir = Some(f);
        self
    }

    /// Lo elegido ahora (sin contar la vuelta de planear).
    pub fn eleccion(&self) -> Eleccion {
        self.estado.lock().map(|e| e.actual).unwrap_or(SONNET_MEDIO)
    }

    /// **La eleccion de esta vuelta.**
    pub fn para(&self, p: &Peticion) -> Eleccion {
        if es_vuelta_de_plan(p) {
            return SONNET_BAJO;
        }
        let mut e = self.estado.lock().unwrap_or_else(|x| x.into_inner());
        let inicio = *e.inicio.get_or_insert(p.mensajes.len());
        if self.agente {
            let fuerte = fuerte_del_agente(self.modo);
            if e.actual != fuerte
                && p.mensajes[inicio.min(p.mensajes.len())..]
                    .iter()
                    .filter(|m| m.rol == Rol::Asistente)
                    .any(|m| m.llamadas.iter().any(|l| es_pesada_del_agente(&l.nombre)))
            {
                e.actual = fuerte;
            }
        } else if self.modo == Modo::Automatica
            && e.actual != OPUS_ALTO
            && subir(&p.mensajes[inicio.min(p.mensajes.len())..])
        {
            e.actual = OPUS_ALTO;
        }
        let actual = e.actual;
        if e.avisada != Some(actual) {
            e.avisada = Some(actual);
            drop(e);
            if let Some(f) = &self.al_elegir {
                f(actual);
            }
        }
        actual
    }
}

fn subir(de_este_turno: &[crate::motor::Mensaje]) -> bool {
    let con_llamadas: Vec<_> = de_este_turno
        .iter()
        .filter(|m| m.rol == Rol::Asistente && !m.llamadas.is_empty())
        .collect();
    con_llamadas.len() >= VUELTAS_PARA_SUBIR
        || con_llamadas
            .iter()
            .any(|m| m.llamadas.iter().any(|l| es_pesada(&l.nombre)))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::motor::{LlamadaCruda, Mensaje};

    #[test]
    fn el_modo_se_lee_como_en_android() {
        assert_eq!(Modo::de(""), Modo::Automatica);
        assert_eq!(Modo::de("MAXIMA "), Modo::Maxima);
        assert_eq!(Modo::de("ahorro"), Modo::Ahorro);
        assert_eq!(Modo::de("otra"), Modo::Automatica);
        for m in Modo::TODOS {
            assert_eq!(Modo::de(m.id()), m);
        }
    }

    #[test]
    fn la_tabla_de_android() {
        assert_eq!(elegir(Modo::Automatica, false), SONNET_MEDIO);
        assert_eq!(elegir(Modo::Automatica, true), OPUS_ALTO);
        assert_eq!(elegir(Modo::Maxima, false), OPUS_ALTO);
        assert_eq!(elegir(Modo::Ahorro, true), SONNET_BAJO);
    }

    #[test]
    fn que_es_un_trabajo() {
        for si in [
            "genera un plano de una casa de dos dormitorios",
            "Dibújame un diagrama del proceso de compra",
            "calcula la derivada de x^2",
            "hazme un Excel con el presupuesto",
            "explícamelo paso a paso",
            "1. lee el pdf\n2. saca las tareas\n3. ponlas en el calendario",
            "una hoja de cálculo con mis gastos",
        ] {
            assert!(es_trabajo(si), "{si}");
        }
        for no in ["hola, ¿qué tal?", "¿qué hora es en Lima?", "gracias", ""] {
            assert!(!es_trabajo(no), "{no}");
        }
        assert!(es_trabajo(&"palabra ".repeat(80)));
    }

    fn peticion(mensajes: Vec<Mensaje>, con_herramientas: bool) -> Peticion {
        let mut p = Peticion::nueva(mensajes);
        if con_herramientas {
            p.herramientas = crate::herramientas::catalogo();
            p.max_tokens = 8_000;
        } else {
            p.max_tokens = crate::agente::TOKENS_PLAN;
        }
        p
    }

    fn con_llamada(nombre: &str) -> Mensaje {
        let mut m = Mensaje::texto(Rol::Asistente, "");
        m.llamadas.push(LlamadaCruda {
            id: format!("id-{nombre}"),
            nombre: nombre.into(),
            argumentos: "{}".into(),
        });
        m
    }

    #[test]
    fn la_ruta_sube_a_opus_al_dibujar_y_no_baja() {
        let avisos = std::sync::Arc::new(Mutex::new(Vec::new()));
        let a = avisos.clone();
        let r = Ruta::nueva(Modo::Automatica, false).al_elegir(Box::new(move |e| {
            a.lock().unwrap().push(e.nombre);
        }));
        let mut h = vec![
            Mensaje::texto(Rol::Sistema, "s"),
            Mensaje::texto(Rol::Usuario, "hola"),
        ];
        // La vuelta de planear no cuenta.
        assert_eq!(r.para(&peticion(h.clone(), false)), SONNET_BAJO);
        assert_eq!(r.para(&peticion(h.clone(), true)), SONNET_MEDIO);
        h.push(con_llamada(crate::herramientas::DIBUJAR));
        assert_eq!(r.para(&peticion(h.clone(), true)), OPUS_ALTO);
        h.push(Mensaje::texto(Rol::Usuario, "sigue"));
        assert_eq!(r.para(&peticion(h, true)), OPUS_ALTO);
        assert_eq!(
            *avisos.lock().unwrap(),
            vec!["Claude Sonnet", "Claude Opus"]
        );
    }

    #[test]
    fn la_ruta_sube_con_muchas_vueltas_y_no_en_ahorro() {
        let mut h = vec![Mensaje::texto(Rol::Usuario, "busca")];
        for _ in 0..VUELTAS_PARA_SUBIR {
            h.push(con_llamada(crate::herramientas::OCR));
        }
        let r = Ruta::nueva(Modo::Automatica, false);
        let p = peticion(vec![Mensaje::texto(Rol::Usuario, "busca")], true);
        assert_eq!(r.para(&p), SONNET_MEDIO);
        assert_eq!(r.para(&peticion(h.clone(), true)), OPUS_ALTO);
        let ahorro = Ruta::nueva(Modo::Ahorro, true);
        assert_eq!(ahorro.para(&peticion(h, true)), SONNET_BAJO);
    }

    #[test]
    fn la_pildora_va_con_sonnet_y_solo_sube_a_opus_bajo_por_lo_pesado() {
        let r = Ruta::del_agente(Modo::Automatica, false);
        let mut h = vec![Mensaje::texto(Rol::Usuario, "abre las tareas")];
        assert_eq!(r.para(&peticion(h.clone(), true)), SONNET_BAJO);
        // Varios pasos ya no suben.
        for _ in 0..VUELTAS_PARA_SUBIR + 2 {
            h.push(con_llamada(crate::herramientas::OCR));
        }
        assert_eq!(r.para(&peticion(h.clone(), true)), SONNET_BAJO);
        // Dibujar, si; y a esfuerzo bajo.
        h.push(con_llamada(crate::herramientas::DIBUJAR));
        assert_eq!(r.para(&peticion(h.clone(), true)), OPUS_BAJO);
        // Importante desde el principio; en Maxima tampoco Opus alto.
        let m = Ruta::del_agente(Modo::Maxima, true);
        assert_eq!(m.para(&peticion(h.clone(), true)), OPUS_BAJO);
        // En Ahorro, el fuerte es Sonnet.
        let a = Ruta::del_agente(Modo::Ahorro, true);
        assert_eq!(a.para(&peticion(h, true)), SONNET_BAJO);
        assert!(es_pesada_del_agente(crate::acciones_documentos::PROPONER));
        assert!(!es_pesada_del_agente(crate::herramientas::OCR));
    }

    #[test]
    fn los_nombres_y_el_respaldo() {
        assert!(con_respaldo(OPUS) && con_respaldo(SONNET) && !con_respaldo(HAIKU));
        assert_eq!(nombre_de("claude-opus-5-5"), "Claude Opus");
        assert_eq!(nombre_de(HAIKU), "Claude Haiku");
        assert!(es_pesada(crate::artefactos::PLANO) && !es_pesada(crate::artefactos::LEER));
        assert!(es_pesada(crate::hoja::NOMBRE) && !es_pesada(crate::herramientas::OCR));
    }
}
