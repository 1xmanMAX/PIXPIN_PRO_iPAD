//! **El microfono se da al usuario cuando la voz de verdad ha callado**
//! (Android `agente/EsperaDelMicro.kt`, 0.241, el bucle del eco: «me da una
//! respuesta, para, y como que se escucho a si mismo»).
//!
//! Lo que pasaba en Android: el ultimo trozo de la respuesta en streaming
//! llegaba vacio y la voz avisaba «termine» **al momento**, con lo de antes
//! aun sonando; se daba la palabra al usuario con su propia voz en el aire.
//! En el PC la sesion de voz deja de contar como «hablando» en cuanto acaba
//! el ultimo audio, y la cola del eco de la sala aun suena: lo mismo.
//!
//! Ahora, al acabar ([`EsperaDelMicro::al_acabar`]), no se da la palabra
//! hasta que:
//!
//! 1. **no suena nada** (ni la frase que suena ni nada en cola), y
//! 2. ha pasado **el margen** (la cola del eco de la sala: por el altavoz
//!    [`MARGEN_ALTAVOZ_MS`], con cascos [`MARGEN_CASCOS_MS`]) desde que
//!    callo. Si vuelve a sonar algo entre medias, se cuenta otra vez.
//!
//! [`EsperaDelMicro::cancelar`] (se callo, le hablaron encima, empieza otra
//! respuesta): lo de despues ya no pasa.
//!
//! En Android va con un temporizador; aqui, que la ventana ya da vueltas,
//! **se mira en cada vuelta** ([`EsperaDelMicro::mirar`]) con su reloj. Las
//! pruebas son las de `EsperaDelMicroTest`.

/// Cada cuanto se mira si sigue sonando (en Android; aqui, lo que tarda como
/// mucho una vuelta de la ventana con algo sonando).
pub const SONDEO_MS: i64 = 80;
/// Por el altavoz: la cola del eco de la sala y lo que el reproductor aun
/// tiene en su bufer.
pub const MARGEN_ALTAVOZ_MS: i64 = 650;
/// Con cascos apenas hay eco: solo lo del bufer.
pub const MARGEN_CASCOS_MS: i64 = 200;

/// **Con el cancelador de eco propio aprendido** (Android `63e74e77`): la
/// cola de su eco ya no llega a lo limpio, asi que basta lo del bufer; el
/// margen largo se comia el principio de una respuesta rapida del usuario.
pub const MARGEN_CON_ECO_MS: i64 = 150;

/// El margen tras callar, segun por donde sale la voz y si el cancelador de
/// eco es de fiar ([`super::interrumpir::ReferenciaDeLaVoz::eco_de_fiar_hace`]).
pub fn margen(cascos: bool, eco_de_fiar: bool) -> i64 {
    if eco_de_fiar {
        MARGEN_CON_ECO_MS
    } else if cascos {
        MARGEN_CASCOS_MS
    } else {
        MARGEN_ALTAVOZ_MS
    }
}

/// **La espera** de una sesion de voz.
#[derive(Debug, Clone, Default)]
pub struct EsperaDelMicro {
    esperando: bool,
    /// Desde cuando no suena nada (mientras espera).
    callada_desde: Option<i64>,
}

impl EsperaDelMicro {
    /// Si esta esperando para dar la palabra.
    pub fn esperando(&self) -> bool {
        self.esperando
    }

    /// **La voz dice que acabo**: desde ahora se espera a que de verdad
    /// calle y pase el margen. Una espera nueva cancela la de antes.
    pub fn al_acabar(&mut self) {
        self.esperando = true;
        self.callada_desde = None;
    }

    /// Lo que esperaba ya no pasa.
    pub fn cancelar(&mut self) {
        self.esperando = false;
        self.callada_desde = None;
    }

    /// **Una mirada**, en `ahora`: `true` (una sola vez) cuando ya se puede
    /// dar la palabra. `sigue_sonando`: si la voz aun suena o tiene algo en
    /// cola; `margen_ms`: el de [`margen`].
    pub fn mirar(&mut self, ahora: i64, sigue_sonando: bool, margen_ms: i64) -> bool {
        if !self.esperando {
            return false;
        }
        if sigue_sonando {
            self.callada_desde = None;
            return false;
        }
        let desde = *self.callada_desde.get_or_insert(ahora);
        if ahora - desde < margen_ms.max(0) {
            return false;
        }
        self.cancelar();
        true
    }

    /// Cuanto falta, como mucho, para la proxima mirada que cuente (para
    /// dormir la ventana lo justo); `None` sin espera.
    pub fn falta_ms(&self, ahora: i64, margen_ms: i64) -> Option<i64> {
        if !self.esperando {
            return None;
        }
        Some(match self.callada_desde {
            Some(d) => (d + margen_ms - ahora).clamp(0, SONDEO_MS.max(margen_ms)),
            None => SONDEO_MS,
        })
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `EsperaDelMicroTest.kt`: el reloj de mentira avanza de 10 en 10
    //! ms (las vueltas de la ventana) y la «voz» suena lo que diga la prueba.
    use super::*;

    /// Pasa el tiempo de `desde` a `hasta` mirando cada 10 ms; da cuando se
    /// abrio, si se abrio.
    fn pasar(
        e: &mut EsperaDelMicro,
        desde: i64,
        hasta: i64,
        suena: impl Fn(i64) -> bool,
        margen: i64,
    ) -> Option<i64> {
        let mut t = desde;
        let mut abierto = None;
        while t <= hasta {
            if e.mirar(t, suena(t), margen) && abierto.is_none() {
                abierto = Some(t);
            }
            t += 10;
        }
        abierto
    }

    #[test]
    fn con_la_voz_ya_callada_espera_solo_el_margen() {
        let mut e = EsperaDelMicro::default();
        e.al_acabar();
        assert!(e.esperando());
        let antes = pasar(
            &mut e,
            0,
            MARGEN_ALTAVOZ_MS - 10,
            |_| false,
            MARGEN_ALTAVOZ_MS,
        );
        assert_eq!(antes, None, "se abrio antes del margen");
        let a = pasar(
            &mut e,
            MARGEN_ALTAVOZ_MS,
            MARGEN_ALTAVOZ_MS + 10,
            |_| false,
            MARGEN_ALTAVOZ_MS,
        );
        assert_eq!(a, Some(MARGEN_ALTAVOZ_MS));
        assert!(!e.esperando());
    }

    #[test]
    fn el_termine_llega_con_el_ultimo_trozo_aun_sonando() {
        // Lo que pasaba: la voz decia «termine» y aun le quedaban 2,4 s.
        let mut e = EsperaDelMicro::default();
        e.al_acabar();
        let callo = 2_400;
        let a = pasar(&mut e, 0, 5_000, |t| t < callo, MARGEN_ALTAVOZ_MS).expect("no se abrio");
        assert!(
            a >= callo + MARGEN_ALTAVOZ_MS,
            "antes de callar + margen: {a}"
        );
        assert!(
            a <= callo + MARGEN_ALTAVOZ_MS + SONDEO_MS,
            "tardo demasiado: {a}"
        );
    }

    #[test]
    fn si_vuelve_a_sonar_en_el_margen_se_cuenta_de_nuevo() {
        let mut e = EsperaDelMicro::default();
        e.al_acabar();
        let suena = |t: i64| (300..1_000).contains(&t);
        assert_eq!(
            pasar(
                &mut e,
                0,
                1_000 + MARGEN_ALTAVOZ_MS - 20,
                suena,
                MARGEN_ALTAVOZ_MS
            ),
            None
        );
        let a = pasar(
            &mut e,
            1_000 + MARGEN_ALTAVOZ_MS - 10,
            5_000,
            suena,
            MARGEN_ALTAVOZ_MS,
        );
        assert_eq!(a, Some(1_000 + MARGEN_ALTAVOZ_MS));
        // Y una sola vez.
        assert_eq!(
            pasar(&mut e, 5_000, 9_000, |_| false, MARGEN_ALTAVOZ_MS),
            None
        );
    }

    #[test]
    fn con_cascos_el_margen_es_menor() {
        assert!(margen(true, false) < margen(false, false));
        assert!(margen(false, true) < margen(true, false));
        let mut e = EsperaDelMicro::default();
        e.al_acabar();
        assert_eq!(
            pasar(&mut e, 0, 5_000, |_| false, margen(true, false)),
            Some(MARGEN_CASCOS_MS)
        );
    }

    #[test]
    fn cancelado_no_pasa_nada() {
        let mut e = EsperaDelMicro::default();
        e.al_acabar();
        assert_eq!(pasar(&mut e, 0, 500, |_| true, MARGEN_ALTAVOZ_MS), None);
        e.cancelar();
        assert_eq!(
            pasar(&mut e, 510, 10_000, |_| false, MARGEN_ALTAVOZ_MS),
            None
        );
        assert!(!e.esperando());
        assert_eq!(e.falta_ms(10_000, MARGEN_ALTAVOZ_MS), None);
        // Una espera nueva empieza de cero: el margen cuenta desde ella.
        e.al_acabar();
        assert!(!e.mirar(20_000, false, MARGEN_ALTAVOZ_MS));
        e.al_acabar();
        assert!(!e.mirar(20_600, false, MARGEN_ALTAVOZ_MS));
        assert!(e.mirar(20_600 + MARGEN_ALTAVOZ_MS, false, MARGEN_ALTAVOZ_MS));
    }
}
