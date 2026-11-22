//! **Que el agente no se tome su propia voz por el usuario** (Android
//! `agente/EcoDelAgente.kt`, 0.241; el dueno: «se sigue escuchando a si
//! mismo: me da una respuesta, para, y como que se escucho a si mismo y
//! empieza a repetir de nuevo, y entra en un bucle sin fin»).
//!
//! La sesion de voz ya tira su eco por la hora y por el texto
//! ([`super::filtro_de_eco`]). Esto es **la ultima puerta, en la
//! conversacion**: lo que va oyendo (con lo que se adelanta o se cancela lo
//! empezado) no pasa por aquella, y una frase mal transcrita puede colarse.
//! Asi que se mira otra vez con lo que **la conversacion** mando decir en los
//! ultimos [`VENTANA_MS`]:
//!
//! - **Se normaliza** (minusculas, sin tildes ni signos, los numeros en
//!   cifras: [`super::filtro_de_eco::palabras`]).
//! - **Es eco** si casi todos sus pares de palabras seguidas (bigramas, >=
//!   [`PARTE_DE_BIGRAMAS`]) estan en lo dicho y como mucho una de sus
//!   palabras es nueva; o, con tres o mas palabras, si casi todas (>=
//!   [`PARTE_DE_PALABRAS`]) las dijo el. Una sola palabra solo es eco si es
//!   larga y es de lo ultimo que dijo (nunca «si», «no», «para»…).
//! - Una frase del usuario que comparte alguna palabra con la respuesta
//!   («abre las tareas» tras «abro las tareas ahora mismo») **pasa**.
//!
//! Y **el cortafuegos del bucle** ([`EcoDelAgente::repetiria`]): si lo que va
//! a contestar es casi lo mismo que lo ultimo que dijo hace poco, es que se
//! esta contestando a si mismo.
//!
//! Puro: el reloj (ms) lo da quien lo usa. Las pruebas son las de Android
//! (`EcoDelAgenteTest`).

use super::filtro_de_eco::{palabras, parecido as parecido_de_letras};

/// Cuanto se recuerda lo dicho.
pub const VENTANA_MS: i64 = 20_000;
pub const PARTE_DE_BIGRAMAS: f64 = 0.6;
pub const PARTE_DE_PALABRAS: f64 = 0.8;
/// Dos respuestas asi de parecidas (pares de palabras en comun, de 0 a 1)
/// son la misma.
pub const PARECIDO_DE_REPETICION: f64 = 0.8;
/// Lo que dura el cortafuegos tras una respuesta.
pub const REPETICION_MS: i64 = 45_000;
/// **Dos ecos seguidos** (sin una frase del usuario entre medias): se pausa
/// el microfono.
pub const ECOS_PARA_PAUSAR: u32 = 2;

/// Respuestas cortas de verdad: nunca son eco aunque las acabe de decir el.
const CORTAS: [&str; 14] = [
    "si", "no", "vale", "para", "ok", "okay", "yes", "stop", "gracias", "adios", "claro", "listo",
    "hecho", "bueno",
];

/// Lo mas que se guarda de lo dicho.
const DICHOS_MAX: usize = 60;
/// «Nunca»: lejos en el pasado, sin desbordar al restar.
const NUNCA: i64 = i64::MIN / 2;

/// Dos palabras iguales, o casi (el reconocedor confunde una letra en las
/// largas).
fn iguales(a: &str, b: &str) -> bool {
    a == b || (a.chars().count() >= 5 && b.chars().count() >= 5 && parecido_de_letras(a, b) >= 0.8)
}

/// **Lo que se parecen dos textos normalizados**: los pares de palabras en
/// comun sobre los del mas largo (o las palabras, si son cortos).
pub fn parecido(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if a.len() < 2 || b.len() < 2 {
        return if a == b { 1.0 } else { 0.0 };
    }
    let pares = |v: &[String]| -> std::collections::HashSet<(String, String)> {
        v.windows(2).map(|w| (w[0].clone(), w[1].clone())).collect()
    };
    let (ba, bb) = (pares(a), pares(b));
    ba.iter().filter(|p| bb.contains(*p)).count() as f64 / ba.len().max(bb.len()) as f64
}

/// **Lo que el agente dijo en voz alta** hace poco.
#[derive(Debug, Clone)]
pub struct EcoDelAgente {
    ventana_ms: i64,
    /// Lo dicho, frase a frase (los bigramas no cruzan de una a otra), y
    /// cuando.
    dichos: Vec<(Vec<String>, i64)>,
    /// La ultima respuesta entera (normalizada) y cuando, para
    /// [`EcoDelAgente::repetiria`].
    ultima_respuesta: Vec<String>,
    ultima_respuesta_en: i64,
    /// Lo que se tiro la ultima vez y por que (para el registro).
    pub ultimo_descarte: Option<String>,
}

impl Default for EcoDelAgente {
    fn default() -> Self {
        EcoDelAgente::con_ventana(VENTANA_MS)
    }
}

impl EcoDelAgente {
    pub fn con_ventana(ventana_ms: i64) -> EcoDelAgente {
        EcoDelAgente {
            ventana_ms,
            dichos: Vec::new(),
            ultima_respuesta: Vec::new(),
            ultima_respuesta_en: NUNCA,
            ultimo_descarte: None,
        }
    }

    /// **Lo que el agente va a decir en voz alta** (cada trozo, la pregunta,
    /// el «un momento»), en `ahora`.
    pub fn dijo(&mut self, texto: &str, ahora: i64) {
        let p = palabras(texto);
        if p.is_empty() {
            return;
        }
        self.dichos.push((p, ahora));
        self.olvidar(ahora);
    }

    /// **La respuesta entera de un turno** (dicha o no), para el
    /// cortafuegos.
    pub fn respondio(&mut self, texto: &str, ahora: i64) {
        let p = palabras(texto);
        if p.is_empty() {
            return;
        }
        self.ultima_respuesta = p;
        self.ultima_respuesta_en = ahora;
    }

    /// Se olvida todo (al apagar el agente).
    pub fn olvidar_todo(&mut self) {
        self.dichos.clear();
        self.ultima_respuesta.clear();
        self.ultima_respuesta_en = NUNCA;
    }

    fn olvidar(&mut self, ahora: i64) {
        let v = self.ventana_ms;
        self.dichos.retain(|(_, cuando)| ahora - cuando <= v);
        if self.dichos.len() > DICHOS_MAX {
            let sobran = self.dichos.len() - DICHOS_MAX;
            self.dichos.drain(..sobran);
        }
    }

    /// **Si `oido` es su propio eco**, en `ahora`. `parcial`: lo que se va
    /// oyendo (una sola palabra a medias nunca es eco: aun no se sabe).
    pub fn es_eco(&mut self, oido: &str, parcial: bool, ahora: i64) -> bool {
        let u = palabras(oido);
        if u.is_empty() {
            return false;
        }
        self.olvidar(ahora);
        if self.dichos.is_empty() {
            return false;
        }
        let todas: Vec<&String> = self.dichos.iter().flat_map(|(p, _)| p.iter()).collect();
        let porque = if u.len() == 1 {
            let w = &u[0];
            let ultimas = todas.iter().rev().take(3);
            (!parcial
                && w.chars().count() >= 4
                && !CORTAS.contains(&w.as_str())
                && ultimas.into_iter().any(|t| iguales(t, w)))
            .then(|| "una palabra, la ultima que dijo".to_string())
        } else {
            let nuevas = u
                .iter()
                .filter(|w| !todas.iter().any(|t| iguales(t, w)))
                .count();
            let parte_de_palabras = (u.len() - nuevas) as f64 / u.len() as f64;
            let dichos_bigramas: Vec<(&String, &String)> = self
                .dichos
                .iter()
                .flat_map(|(p, _)| p.windows(2).map(|w| (&w[0], &w[1])))
                .collect();
            let bigramas: Vec<(&String, &String)> = u.windows(2).map(|w| (&w[0], &w[1])).collect();
            let en_lo_dicho = bigramas
                .iter()
                .filter(|(a, b)| {
                    dichos_bigramas
                        .iter()
                        .any(|(x, y)| iguales(x, a) && iguales(y, b))
                })
                .count();
            let parte_de_bigramas = en_lo_dicho as f64 / bigramas.len() as f64;
            if parte_de_bigramas >= PARTE_DE_BIGRAMAS && nuevas <= 1 {
                Some(format!(
                    "{} % de sus pares de palabras los dijo el",
                    (parte_de_bigramas * 100.0) as u32
                ))
            } else if u.len() >= 3 && parte_de_palabras >= PARTE_DE_PALABRAS {
                Some(format!(
                    "{} % de sus palabras las dijo el",
                    (parte_de_palabras * 100.0) as u32
                ))
            } else {
                None
            }
        };
        let es = porque.is_some();
        if let Some(p) = porque {
            let corta: String = oido.chars().take(80).collect();
            self.ultimo_descarte = Some(format!("«{corta}»: {p}"));
        }
        es
    }

    /// **El cortafuegos del bucle**: si `respuesta` es casi lo mismo
    /// ([`PARECIDO_DE_REPETICION`]) que la ultima respuesta, dada hace menos
    /// de [`REPETICION_MS`]. Es lo que pasa cuando se contesta a su propio
    /// eco.
    pub fn repetiria(&self, respuesta: &str, ahora: i64) -> bool {
        if self.ultima_respuesta.is_empty() || ahora - self.ultima_respuesta_en > REPETICION_MS {
            return false;
        }
        let p = palabras(respuesta);
        if p.len() < 3 {
            return false;
        }
        parecido(&p, &self.ultima_respuesta) >= PARECIDO_DE_REPETICION
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `EcoDelAgenteTest.kt`, con un reloj de mentira.
    use super::*;

    const T0: i64 = 1_000_000;

    #[test]
    fn lo_que_acaba_de_decir_es_eco() {
        let mut eco = EcoDelAgente::default();
        eco.dijo(
            "Vale, abro el plano de la planta baja y te enseño las cotas.",
            T0,
        );
        assert!(eco.es_eco(
            "vale abro el plano de la planta baja y te enseño las cotas",
            false,
            T0
        ));
        // Un trozo, a medias.
        assert!(eco.es_eco("el plano de la planta baja", false, T0));
        assert!(eco.es_eco("te enseño las cotas", true, T0));
    }

    #[test]
    fn da_igual_mayusculas_tildes_puntuacion_y_numeros() {
        let mut eco = EcoDelAgente::default();
        eco.dijo(
            "Tienes dos reuniones: a las tres y a las cinco. ¿Quieres que te avise?",
            T0,
        );
        assert!(eco.es_eco("TIENES 2 REUNIONES A LAS 3 Y A LAS 5", false, T0));
        assert!(eco.es_eco("¿quieres que te avise?", false, T0));
        assert!(eco.es_eco("quieres que te avisé", false, T0));
        eco.dijo("El área es de ciento veinte metros.", T0);
        assert!(eco.es_eco("el area es de ciento veinte metros", false, T0));
    }

    #[test]
    fn mal_transcrita_casi_entera_tambien() {
        let mut eco = EcoDelAgente::default();
        eco.dijo(
            "He guardado la versión nueva del documento en tus archivos.",
            T0,
        );
        // Una palabra cambiada por el reconocedor: sigue siendo eco.
        assert!(eco.es_eco(
            "a guardado la versión nueva del documento en tus archivos",
            false,
            T0
        ));
    }

    #[test]
    fn lo_del_usuario_distinto_pasa() {
        let mut eco = EcoDelAgente::default();
        eco.dijo("Vale, abro las tareas ahora mismo.", T0);
        assert!(!eco.es_eco("abre las notas", false, T0));
        assert!(!eco.es_eco("no, mejor abre el calendario", false, T0));
        assert!(!eco.es_eco("abre las tareas de mañana por favor", false, T0));
        // Las respuestas cortas de verdad nunca son eco.
        assert!(!eco.es_eco("sí", false, T0));
        assert!(!eco.es_eco("para", false, T0));
        assert!(!eco.es_eco("vale", false, T0));
        // Lo que va oyendo, de una palabra, aun no se sabe.
        assert!(!eco.es_eco("mismo", true, T0));
    }

    #[test]
    fn una_palabra_larga_que_es_lo_ultimo_que_dijo_es_eco() {
        let mut eco = EcoDelAgente::default();
        eco.dijo("Ya está abierto el documento.", T0);
        assert!(eco.es_eco("documento", false, T0));
        assert!(!eco.es_eco("presupuesto", false, T0));
    }

    #[test]
    fn pasados_veinte_segundos_se_olvida() {
        let mut eco = EcoDelAgente::default();
        eco.dijo("El plano tiene tres niveles.", T0);
        let t = T0 + VENTANA_MS - 1;
        assert!(eco.es_eco("el plano tiene tres niveles", false, t));
        assert!(!eco.es_eco("el plano tiene tres niveles", false, t + 2));
    }

    #[test]
    fn sin_nada_dicho_nada_es_eco() {
        let mut eco = EcoDelAgente::default();
        assert!(!eco.es_eco("el plano tiene tres niveles", false, T0));
        eco.dijo("Hola.", T0);
        eco.olvidar_todo();
        assert!(!eco.es_eco("hola hola", false, T0));
    }

    #[test]
    fn el_cortafuegos_ve_la_misma_respuesta_otra_vez() {
        let mut eco = EcoDelAgente::default();
        eco.respondio(
            "Tienes dos reuniones por la tarde, a las tres y a las cinco.",
            T0,
        );
        let t = T0 + 5_000;
        assert!(eco.repetiria(
            "Tienes dos reuniones por la tarde: a las tres y a las cinco.",
            t
        ));
        assert!(!eco.repetiria("Mañana no tienes ninguna reunión, el día está libre.", t));
        // Lo de hace mucho ya no cuenta; y lo muy corto, tampoco.
        let t = t + REPETICION_MS + 1;
        assert!(!eco.repetiria(
            "Tienes dos reuniones por la tarde, a las tres y a las cinco.",
            t
        ));
        eco.respondio("Hecho.", t);
        assert!(!eco.repetiria("Hecho.", t));
    }
}
