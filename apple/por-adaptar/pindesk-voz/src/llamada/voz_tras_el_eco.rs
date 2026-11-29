//! **¿Le esta hablando encima el usuario?, mirando solo lo que queda tras
//! quitar el eco** (Android `asistente/VozEncimaTrasElEco.kt`, `63e74e77`: el
//! duplex completo, el microfono sigue abierto mientras el agente habla).
//!
//! Con el cancelador propio ya aprendido
//! ([`super::eco::EcoEnElMicro::de_fiar`]), lo que queda en el microfono es el
//! usuario (y algo de eco residual). Cada trama cuenta como **suya** si:
//!
//! 1. **Silero** (sobre la senal ya limpia) dice voz: >= [`SILERO`] (con
//!    cascos, >= [`SILERO_CASCOS`]); sin Silero, hace falta mas voz cercana
//!    ([`VOZ_CERCANA_SIN_SILERO`]);
//! 2. **la voz cercana** del cancelador (la parte de lo limpio que no es ni
//!    eco residual ni ruido) pasa de [`VOZ_CERCANA`]; con cascos no hace
//!    falta (apenas hay eco);
//! 3. y suena algo por encima del suelo del ruido ([`SOBRE_EL_SUELO`] veces).
//!
//! Con [`CASCOS_MS`] o [`ALTAVOZ_MS`] de tramas suyas (los huecos cortos
//! entre silabas restan la mitad, no ponen a cero) **le interrumpe**. El eco
//! residual que se cuele no llega: ni Silero lo da por voz con fuerza ni la
//! voz cercana lo deja pasar, y al final aun esta el filtro del texto
//! ([`super::filtro_de_eco`], [`super::eco_del_agente`]). Puro.

use super::interrumpir::Interrupcion;
use super::micro::VadDeEnergia;

pub const SILERO: f32 = 0.6;
pub const SILERO_CASCOS: f32 = 0.5;
pub const VOZ_CERCANA: f32 = 0.5;
pub const VOZ_CERCANA_SIN_SILERO: f32 = 0.7;
pub const SOBRE_EL_SUELO: f64 = 2.0;
/// La voz que hace falta para cortarla: con cascos casi nada; por el
/// altavoz, una silaba clara.
pub const CASCOS_MS: i64 = 120;
pub const ALTAVOZ_MS: i64 = 200;

/// El vigia de lo limpio de un turno de la IA.
#[derive(Debug, Clone)]
pub struct VozEncimaTrasElEco {
    cascos: bool,
    trama_ms: i64,
    suyas: i64,
    desde: i64,
    pico_mic: f64,
    /// Tramas que se le dieron y las que se vieron como del usuario (para
    /// el registro).
    pub tramas: u32,
    pub del_usuario: u32,
}

impl Default for VozEncimaTrasElEco {
    fn default() -> Self {
        Self::nueva(false)
    }
}

impl VozEncimaTrasElEco {
    /// `cascos`: la voz sale por cascos (mas permisivo).
    pub fn nueva(cascos: bool) -> VozEncimaTrasElEco {
        VozEncimaTrasElEco {
            cascos,
            trama_ms: VadDeEnergia::TRAMA_MS,
            suyas: 0,
            desde: 0,
            pico_mic: 0.0,
            tramas: 0,
            del_usuario: 0,
        }
    }

    fn hacen_falta_ms(&self) -> i64 {
        if self.cascos { CASCOS_MS } else { ALTAVOZ_MS }
    }

    /// **Una trama de lo limpio**: su nivel `rms` (16 bits) y el `suelo` del
    /// ruido, lo que dice Silero (`None` sin el) y la voz cercana del
    /// cancelador. `ahora`: el reloj del oido (el final de la trama). Da la
    /// interrupcion, si ya lo es.
    pub fn trama(
        &mut self,
        rms: f64,
        suelo: f64,
        silero: Option<f32>,
        voz_cercana: f32,
        ahora: i64,
    ) -> Option<Interrupcion> {
        self.tramas += 1;
        let voz = match silero {
            Some(s) => {
                s >= (if self.cascos { SILERO_CASCOS } else { SILERO })
                    && (self.cascos || voz_cercana >= VOZ_CERCANA)
            }
            None => voz_cercana >= VOZ_CERCANA_SIN_SILERO,
        };
        let suena = rms >= suelo.max(1.0) * SOBRE_EL_SUELO;
        if voz && suena {
            self.del_usuario += 1;
            if self.suyas == 0 {
                self.desde = ahora - self.trama_ms;
                self.pico_mic = 0.0;
            }
            self.suyas += self.trama_ms;
            self.pico_mic = self.pico_mic.max(rms);
        } else {
            self.suyas = (self.suyas - self.trama_ms / 2).max(0);
        }
        if self.suyas < self.hacen_falta_ms() {
            return None;
        }
        let i = Interrupcion {
            voz_ms: self.suyas,
            desde_ms: (ahora - self.desde).max(self.suyas),
            mic: self.pico_mic,
            suelo,
            eco: 0.0,
            referencia: None,
            rechazadas: self.tramas - self.del_usuario,
        };
        self.reiniciar();
        Some(i)
    }

    /// Lo que llevaba, fuera (otro turno de la IA).
    pub fn reiniciar(&mut self) {
        self.suyas = 0;
        self.desde = 0;
        self.pico_mic = 0.0;
    }

    /// Para el registro.
    pub fn texto(&self) -> String {
        format!(
            "tras el eco: {} de {} tramas del usuario",
            self.del_usuario, self.tramas
        )
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `VozEncimaTrasElEcoTest.kt`: su eco residual no la corta; el
    //! usuario si, con una silaba clara por el altavoz y casi enseguida con
    //! cascos.
    use super::*;

    const SUELO: f64 = 40.0;

    /// `n` tramas iguales; da en cual corto (o `None`).
    fn tramas(
        v: &mut VozEncimaTrasElEco,
        n: i64,
        rms: f64,
        silero: Option<f32>,
        voz: f32,
    ) -> Option<i64> {
        (0..n).find_map(|k| {
            v.trama(rms, SUELO, silero, voz, (k + 1) * VadDeEnergia::TRAMA_MS)
                .map(|_| k + 1)
        })
    }

    #[test]
    fn su_eco_residual_no_la_corta() {
        let mut v = VozEncimaTrasElEco::default();
        // Lo que deja el cancelador: algo suena, Silero duda y la voz
        // cercana dice que es eco.
        assert_eq!(tramas(&mut v, 500, 400.0, Some(0.4), 0.1), None);
        // Ni con Silero seguro si la voz cercana dice que todo es eco.
        assert_eq!(tramas(&mut v, 500, 900.0, Some(0.95), 0.2), None);
        // Ni con la voz cercana alta pero muy por debajo del ruido.
        assert_eq!(tramas(&mut v, 500, 50.0, Some(0.9), 0.9), None);
    }

    #[test]
    fn el_usuario_la_corta_en_una_silaba_por_el_altavoz_y_antes_con_cascos() {
        let altavoz = tramas(
            &mut VozEncimaTrasElEco::default(),
            100,
            1_500.0,
            Some(0.9),
            0.8,
        )
        .unwrap();
        let ms = altavoz * VadDeEnergia::TRAMA_MS;
        assert!(
            (ALTAVOZ_MS..=ALTAVOZ_MS + VadDeEnergia::TRAMA_MS).contains(&ms),
            "altavoz: {altavoz} tramas"
        );
        // Con cascos: basta Silero, sin mirar la voz cercana, y menos rato.
        let cascos = tramas(
            &mut VozEncimaTrasElEco::nueva(true),
            100,
            1_500.0,
            Some(0.55),
            0.0,
        )
        .unwrap();
        assert!(cascos < altavoz, "cascos: {cascos}");
    }

    #[test]
    fn los_huecos_entre_silabas_no_ponen_a_cero() {
        let mut v = VozEncimaTrasElEco::default();
        let mut t = 0;
        let mut corto = None;
        for k in 0..40 {
            let voz = k % 4 != 3;
            t += VadDeEnergia::TRAMA_MS;
            corto = v.trama(
                if voz { 1_500.0 } else { 60.0 },
                SUELO,
                Some(if voz { 0.9 } else { 0.1 }),
                if voz { 0.8 } else { 0.0 },
                t,
            );
            if corto.is_some() {
                break;
            }
        }
        let c = corto.expect("corto");
        assert!(c.voz_ms >= ALTAVOZ_MS);
        assert!(c.desde_ms >= c.voz_ms);
    }

    #[test]
    fn sin_silero_pide_mas_voz_cercana() {
        assert_eq!(
            tramas(&mut VozEncimaTrasElEco::default(), 100, 1_500.0, None, 0.6),
            None
        );
        assert!(tramas(&mut VozEncimaTrasElEco::default(), 100, 1_500.0, None, 0.85).is_some());
    }
}
