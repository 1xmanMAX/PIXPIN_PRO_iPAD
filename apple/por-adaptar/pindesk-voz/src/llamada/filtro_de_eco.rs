//! **Que la IA no se conteste a si misma** (Android `asistente/FiltroDeEco.kt`,
//! `1ed2e144`; el dueno: «el agente se contesta solo: su voz sale por el
//! altavoz, el microfono la coge, el reconocedor la escribe y la toma por mia;
//! dice "hola, si", recibe "hola, si" y contesta "efectivamente, hola si"»).
//!
//! En el PC no hay cancelador de eco en el microfono, y el eco de la sala
//! llega tarde: ademas del oido ([`super::interrumpir`]), **se mira el
//! texto**:
//!
//! - **Lo que dijo la IA** en los ultimos [`VENTANA_MS`] (y lo que esta
//!   diciendo) se guarda ([`FiltroDeEco::dicho`]).
//! - **Una frase que llega** se compara palabra a palabra con eso,
//!   normalizado (minusculas, sin tildes ni signos, los numeros en cifras):
//!   si casi todas sus palabras (>= [`PARTE_DE_ECO`] y al menos
//!   [`MIN_PALABRAS`]) estan en lo dicho, o se parece entera a un trozo de lo
//!   dicho (>= [`PARECIDO_DE_ECO`]), es su eco y se tira. Si solo el
//!   principio o el final es eco, se queda lo nuevo.
//! - **La hora**: lo que empezo a sonar mientras hablaba solo vale si el
//!   vigia de voz confirmo que le hablaban encima
//!   ([`FiltroDeEco::interrumpida`]); si no, se tira. Lo que empezo en los
//!   [`COLA_MS`] de despues (la cola del eco de la sala) **se mira solo por
//!   el texto** (Android `ce4d66f7`, ver [`FiltroDeEco::filtrar`]).
//!
//! Una respuesta de verdad que comparte una o dos palabras con lo dicho
//! («si», «vale, abrelo») se queda. Puro: el reloj (ms) lo da quien lo usa.

/// Cuanto se recuerda lo dicho tras callar (Android 0.241: 20 s, antes 15).
pub const VENTANA_MS: i64 = 20_000;
/// La cola del eco de la sala tras callar.
pub const COLA_MS: i64 = 600;
pub const PARTE_DE_ECO: f64 = 0.7;
pub const PARECIDO_DE_ECO: f64 = 0.8;
pub const MIN_PALABRAS: usize = 2;
/// Lo mas que se guarda de lo dicho.
const TROZOS_MAX: usize = 80;
/// «Nunca»: lejos en el pasado, sin desbordar al restar.
const NUNCA: i64 = i64::MIN / 2;

/// Lo que se hace con una frase: `texto`, lo que se queda (`None`: se tira),
/// y por que. `tras_callar_ms`: si empezo en la cola de su voz, cuanto
/// despues de callar (para el registro).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Veredicto {
    pub texto: Option<String>,
    pub porque: String,
    pub tras_callar_ms: Option<i64>,
}

/// El filtro de una conversacion (la llamada o la pildora del agente).
#[derive(Debug, Clone)]
pub struct FiltroDeEco {
    /// Lo dicho, en palabras normalizadas, y cuando.
    trozos: Vec<(Vec<String>, i64)>,
    sonando: bool,
    empezo: i64,
    callo: i64,
    interrupcion: i64,
    /// Lo ultimo que se tiro y por que (para el registro).
    pub ultimo_descarte: Option<String>,
}

impl Default for FiltroDeEco {
    fn default() -> Self {
        FiltroDeEco {
            trozos: Vec::new(),
            sonando: false,
            empezo: NUNCA,
            callo: NUNCA,
            interrupcion: NUNCA,
            ultimo_descarte: None,
        }
    }
}

const NUMEROS: [(&str, &str); 29] = [
    ("cero", "0"),
    ("uno", "1"),
    ("una", "1"),
    ("un", "1"),
    ("dos", "2"),
    ("tres", "3"),
    ("cuatro", "4"),
    ("cinco", "5"),
    ("seis", "6"),
    ("siete", "7"),
    ("ocho", "8"),
    ("nueve", "9"),
    ("diez", "10"),
    ("once", "11"),
    ("doce", "12"),
    ("veinte", "20"),
    ("cien", "100"),
    ("mil", "1000"),
    ("zero", "0"),
    ("one", "1"),
    ("two", "2"),
    ("three", "3"),
    ("four", "4"),
    ("five", "5"),
    ("six", "6"),
    ("seven", "7"),
    ("eight", "8"),
    ("nine", "9"),
    ("ten", "10"),
];

/// Una palabra normalizada: minusculas, sin tildes ni signos; los numeros
/// dichos, en cifras.
pub fn normal(w: &str) -> String {
    let s: String = super::normalizar(w)
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    NUMEROS
        .iter()
        .find(|(n, _)| *n == s)
        .map_or(s, |(_, c)| (*c).to_string())
}

/// Las palabras normalizadas de `t`.
pub fn palabras(t: &str) -> Vec<String> {
    t.split(|c: char| c.is_whitespace() || ",.;:!?¿¡()\"«»—-".contains(c))
        .map(normal)
        .filter(|w| !w.is_empty())
        .collect()
}

/// Cuanto se parecen dos textos (1 - distancia de edicion / largo).
pub fn parecido(a: &str, b: &str) -> f64 {
    if a == b {
        return 1.0;
    }
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let m = a.len().max(b.len());
    if m == 0 {
        return 1.0;
    }
    let mut antes: Vec<usize> = (0..=b.len()).collect();
    let mut ahora = vec![0; b.len() + 1];
    for i in 1..=a.len() {
        ahora[0] = i;
        for j in 1..=b.len() {
            let cambio = usize::from(a[i - 1] != b[j - 1]);
            ahora[j] = (antes[j] + 1)
                .min(ahora[j - 1] + 1)
                .min(antes[j - 1] + cambio);
        }
        std::mem::swap(&mut antes, &mut ahora);
    }
    1.0 - antes[b.len()] as f64 / m as f64
}

/// Dos palabras iguales, o casi (el reconocedor confunde una letra en las
/// largas).
fn iguales(a: &str, b: &str) -> bool {
    a == b || (a.chars().count() >= 5 && b.chars().count() >= 5 && parecido(a, b) >= 0.8)
}

/// Cuantas palabras de delante de `u` (al menos [`MIN_PALABRAS`] seguidas)
/// estan seguidas en `eco`.
fn prefijo_de_eco<S: AsRef<str>>(u: &[S], eco: &[S]) -> usize {
    let mut mejor = 0;
    for i in 0..eco.len() {
        let mut k = 0;
        while k < u.len() && i + k < eco.len() && iguales(u[k].as_ref(), eco[i + k].as_ref()) {
            k += 1;
        }
        mejor = mejor.max(k);
    }
    if mejor >= MIN_PALABRAS { mejor } else { 0 }
}

/// Lo que mas se parece `u` (como texto) a un trozo seguido de `eco` de
/// largo parecido, de 0 a 1.
fn parecido_a_un_trozo(u: &[String], eco: &[String]) -> f64 {
    let t = u.join(" ");
    let mut mejor: f64 = 0.0;
    for largo in u.len().saturating_sub(1).max(1)..=u.len() + 1 {
        if largo > eco.len() {
            break;
        }
        for i in 0..=eco.len() - largo {
            mejor = mejor.max(parecido(&t, &eco[i..i + largo].join(" ")));
        }
    }
    mejor
}

impl FiltroDeEco {
    /// Lo que va a decir (o dice) la IA, en `ahora`.
    pub fn dicho(&mut self, texto: &str, ahora: i64) {
        let p = palabras(texto);
        if p.is_empty() {
            return;
        }
        self.trozos.push((p, ahora));
        self.olvidar_viejo(ahora);
    }

    /// Si suena su voz ahora.
    pub fn sonando(&self) -> bool {
        self.sonando
    }

    /// Empieza a sonar su voz.
    pub fn habla(&mut self, ahora: i64) {
        if !self.sonando {
            self.empezo = ahora;
        }
        self.sonando = true;
    }

    /// Deja de sonar (acabo o la callaron).
    pub fn calla(&mut self, ahora: i64) {
        if self.sonando {
            self.callo = ahora;
        }
        self.sonando = false;
    }

    /// El vigia de voz confirmo que le hablan encima (la voz del usuario, no
    /// su eco).
    pub fn interrumpida(&mut self, ahora: i64) {
        self.interrupcion = ahora;
    }

    fn olvidar_viejo(&mut self, ahora: i64) {
        // Mientras suena se guarda todo; callada, hasta VENTANA_MS despues
        // de que callo (o de dicho, si fue despues).
        if !self.sonando {
            let callo = self.callo;
            self.trozos
                .retain(|(_, cuando)| ahora - (*cuando).max(callo) <= VENTANA_MS);
        }
        if self.trozos.len() > TROZOS_MAX {
            let sobran = self.trozos.len() - TROZOS_MAX;
            self.trozos.drain(..sobran);
        }
    }

    fn descartar(&mut self, porque: &str, frase: &str) -> Veredicto {
        let corta: String = frase.chars().take(80).collect();
        self.ultimo_descarte = Some(format!("«{corta}»: {porque}"));
        Veredicto {
            texto: None,
            porque: porque.to_string(),
            tras_callar_ms: None,
        }
    }

    /// **Si `frase` es lo que dijo hace poco, solo por el texto** (sin mirar
    /// la hora; Android 0.241): para no dejar que su propio eco la calle como
    /// si le hablaran encima.
    pub fn es_eco_por_texto(&mut self, frase: &str, ahora: i64) -> bool {
        self.olvidar_viejo(ahora);
        let eco: Vec<String> = self.trozos.iter().flat_map(|(p, _)| p.clone()).collect();
        let nuestras = palabras(frase);
        if eco.is_empty() || nuestras.len() < MIN_PALABRAS {
            return false;
        }
        let dentro = nuestras
            .iter()
            .filter(|w| eco.iter().any(|e| iguales(w, e)))
            .count();
        dentro as f64 / nuestras.len() as f64 >= PARTE_DE_ECO
            || parecido_a_un_trozo(&nuestras, &eco) >= PARECIDO_DE_ECO
    }

    /// **Que se hace con `frase`**, que empezo a oirse en `empezo_en`
    /// (`None`: no se sabe, se toma `ahora`).
    pub fn filtrar(&mut self, frase: &str, empezo_en: Option<i64>, ahora: i64) -> Veredicto {
        self.olvidar_viejo(ahora);
        let inicio = empezo_en.unwrap_or(ahora);
        let eco: Vec<String> = self.trozos.iter().flat_map(|(p, _)| p.clone()).collect();
        let originales: Vec<&str> = frase
            .split_whitespace()
            .filter(|w| !normal(w).is_empty())
            .collect();
        let nuestras: Vec<String> = originales.iter().map(|w| normal(w)).collect();
        if nuestras.is_empty() {
            return self.descartar("vacia", frase);
        }
        // **La hora**: empezo mientras sonaba su voz. Sin interrupcion
        // confirmada desde entonces, eco.
        let durante = inicio >= self.empezo && (self.sonando || inicio < self.callo);
        // **En la cola** (los [`COLA_MS`] tras callar), solo por el texto
        // (Android `ce4d66f7`, el dueno: «le contesto a su "¿que necesitas?",
        // veo mi frase en la pantalla y vuelve a preguntar»): quien contesta
        // enseguida a una pregunta empieza justo ahi, y su frase entera se
        // tiraba por la hora aunque no se pareciera en nada a lo dicho. Su eco
        // de verdad en la cola es lo que acaba de decir: lo tiran las reglas
        // del texto de abajo (entero, a medias, mal transcrito o una palabra
        // de lo ultimo). **No volver a tirarla aqui por la hora.**
        let en_la_cola = !durante && inicio >= self.empezo && inicio <= self.callo + COLA_MS;
        let en_su_voz = durante || en_la_cola;
        let confirmada = self.interrupcion >= inicio - COLA_MS;
        if durante && !confirmada {
            return self.descartar(
                "empezo mientras hablaba la IA y nadie le hablo encima",
                frase,
            );
        }
        let cola = en_la_cola.then(|| inicio - self.callo);
        let queda = |t: String, porque: String| Veredicto {
            texto: Some(t),
            porque,
            tras_callar_ms: cola,
        };
        if eco.is_empty() {
            return queda(
                frase.trim().to_string(),
                "sin nada dicho que comparar".into(),
            );
        }
        // **Entera**: casi todas sus palabras estan en lo dicho.
        let dentro = nuestras
            .iter()
            .filter(|w| eco.iter().any(|e| iguales(w, e)))
            .count();
        let parte = dentro as f64 / nuestras.len() as f64;
        let pct = (parte * 100.0) as u32;
        if nuestras.len() >= MIN_PALABRAS && parte >= PARTE_DE_ECO {
            return self.descartar(
                &format!("eco ({pct} % de sus palabras las dijo la IA)"),
                frase,
            );
        }
        // Una sola palabra que es justo lo ultimo que dijo, en la cola: eco.
        if nuestras.len() == 1 && en_su_voz && eco.iter().rev().take(3).any(|e| *e == nuestras[0]) {
            return self.descartar("eco de una palabra", frase);
        }
        // **A medias**: el principio o el final es lo que dijo (al menos dos
        // palabras seguidas); se queda lo nuevo.
        let delante = prefijo_de_eco(&nuestras, &eco);
        let al_reves: Vec<String> = nuestras.iter().rev().cloned().collect();
        let eco_al_reves: Vec<String> = eco.iter().rev().cloned().collect();
        let detras = prefijo_de_eco(&al_reves, &eco_al_reves);
        if delante + detras >= nuestras.len() {
            return self.descartar("eco (entera en lo que dijo)", frase);
        }
        if delante + detras > 0 {
            let nuevo = originales[delante..originales.len() - detras].join(" ");
            return queda(
                nuevo,
                format!("quitado el eco ({delante} delante, {detras} detras)"),
            );
        }
        // Mal transcrita entera: se parece como texto a un trozo seguido.
        if nuestras.len() >= MIN_PALABRAS && parecido_a_un_trozo(&nuestras, &eco) >= PARECIDO_DE_ECO
        {
            return self.descartar("eco (se parece a lo que dijo la IA)", frase);
        }
        queda(
            frase.trim().to_string(),
            format!("no es su eco ({pct} % en comun)"),
        )
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `FiltroDeEcoTest.kt`.
    use super::*;

    /// La IA dijo `t` en 1000-3000 ms y callo a los 3000.
    fn tras_decir(t: &str) -> FiltroDeEco {
        let mut f = FiltroDeEco::default();
        f.habla(1_000);
        f.dicho(t, 1_000);
        f.calla(3_000);
        f
    }

    #[test]
    fn su_propia_frase_se_tira() {
        let mut f = tras_decir("Hola, sí, dime qué necesitas.");
        let v = f.filtrar("hola si dime que necesitas", Some(5_000), 6_000);
        assert_eq!(v.texto, None, "{}", v.porque);
        assert!(f.ultimo_descarte.is_some());
    }

    #[test]
    fn una_respuesta_de_verdad_se_queda_aunque_comparta_alguna_palabra() {
        let mut f = tras_decir("¿Quieres que abra el chat de la obra?");
        for (frase, queda) in [
            ("sí", "sí"),
            ("vale, ábrelo", "vale, ábrelo"),
            ("no, mejor el de Juan", "no, mejor el de Juan"),
        ] {
            let v = f.filtrar(frase, Some(5_000), 6_000);
            assert_eq!(v.texto.as_deref(), Some(queda), "{frase}: {}", v.porque);
        }
    }

    #[test]
    fn el_eco_delante_se_quita_y_queda_lo_nuevo() {
        let mut f = tras_decir("Te apunto la reunión para mañana.");
        let v = f.filtrar("para mañana y también llama a Juan", Some(5_000), 6_000);
        assert_eq!(
            v.texto.as_deref(),
            Some("y también llama a Juan"),
            "{}",
            v.porque
        );
    }

    #[test]
    fn mal_transcrita_y_con_los_numeros_en_cifras_tambien_es_eco() {
        let mut f = tras_decir("Tienes tres tareas para hoy.");
        assert_eq!(
            f.filtrar("tienes 3 tareas para hoy", Some(5_000), 6_000)
                .texto,
            None
        );
        let mut f = tras_decir("Perfecto, lo dejo apuntado en la lista de compras.");
        assert_eq!(
            f.filtrar(
                "perfecto lo dejó apuntado en la lista de compra",
                Some(5_000),
                6_000
            )
            .texto,
            None
        );
    }

    #[test]
    fn lo_que_empieza_mientras_habla_solo_vale_si_le_hablaron_encima() {
        let mut f = FiltroDeEco::default();
        f.habla(1_000);
        f.dicho("Mmm, a ver…", 1_000);
        // Empezo mientras sonaba y nadie le hablo encima: fuera.
        assert_eq!(
            f.filtrar("abre el calendario", Some(1_500), 2_000).texto,
            None
        );
        // **En la cola del eco, solo por el texto** (Android `ce4d66f7`):
        // quien contesta enseguida empieza ahi; lo que no es lo que dijo
        // vale, y su eco se sigue tirando.
        f.calla(2_000);
        let v = f.filtrar("abre el calendario", Some(2_400), 3_000);
        assert_eq!(v.texto.as_deref(), Some("abre el calendario"));
        assert_eq!(v.tras_callar_ms, Some(400));
        assert_eq!(f.filtrar("mmm a ver", Some(2_400), 3_000).texto, None);
        assert_eq!(f.filtrar("ver", Some(2_400), 3_000).texto, None);
        // Confirmado que le hablaban encima: vale.
        f.interrumpida(2_450);
        assert_eq!(
            f.filtrar("abre el calendario", Some(2_400), 3_000)
                .texto
                .as_deref(),
            Some("abre el calendario")
        );
        // Y lo que empieza despues de la cola, tambien.
        let mut g = FiltroDeEco::default();
        g.habla(1_000);
        g.calla(2_000);
        assert!(
            g.filtrar("abre el calendario", Some(3_000), 4_000)
                .texto
                .is_some()
        );
    }

    #[test]
    fn lo_dicho_se_olvida_pasada_la_ventana() {
        let mut f = tras_decir("Hola, sí, dime qué necesitas.");
        let tarde = 3_000 + VENTANA_MS + 1;
        assert!(
            f.filtrar("hola si dime que necesitas", Some(tarde), tarde)
                .texto
                .is_some()
        );
    }

    #[test]
    fn el_eco_por_el_texto_sin_mirar_la_hora() {
        let mut f = tras_decir("Te apunto la reunión para mañana a las nueve.");
        assert!(f.es_eco_por_texto("la reunion para mañana", 4_000));
        assert!(!f.es_eco_por_texto("no, para el lunes", 4_000));
        assert!(!f.es_eco_por_texto("reunion", 4_000));
        assert!(!f.es_eco_por_texto("la reunion para mañana", 3_000 + VENTANA_MS + 1));
    }

    #[test]
    fn sin_nada_dicho_todo_vale_y_vacio_no() {
        let mut f = FiltroDeEco::default();
        assert_eq!(f.filtrar(" hola ", None, 10).texto.as_deref(), Some("hola"));
        assert_eq!(f.filtrar(" ¿? ", None, 10).texto, None);
    }

    #[test]
    fn el_parecido_es_uno_menos_la_distancia_entre_el_largo() {
        assert_eq!(parecido("casa", "casa"), 1.0);
        assert_eq!(parecido("", ""), 1.0);
        assert!((parecido("casa", "cosa") - 0.75).abs() < 1e-9);
        assert_eq!(normal("¡Tres!"), "3");
        assert_eq!(palabras("Hola, ¿qué tal?"), vec!["hola", "que", "tal"]);
    }
}
