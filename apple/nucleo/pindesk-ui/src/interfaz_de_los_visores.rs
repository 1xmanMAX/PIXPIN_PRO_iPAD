//! **La interfaz unificada de los visores** (Android e91d9387, 5-dic-2026,
//! `InterfazUnificadaDeLosVisoresTest`): las reglas que comparten el PDF, el
//! Word/HTML, la hoja de calculo, la nota, el pin de imagen y el plano.
//!
//! - **Las barras de abajo, siempre encima del documento**: la barrita de
//!   marcar, la de los marcos y la de los marcadores se pintan las ultimas y
//!   se miran las primeras al pulsar (en el movil, `Z_DE_LAS_BARRAS`). Los
//!   mandos de los lados (el candado del eje X y los espacios), que salen
//!   abajo, **no salen con ellas**: [`mandos_de_los_lados_se_ven`].
//! - **En el modo marcos, la rueda y los dos dedos del panel tactil mueven y
//!   amplian** el documento sin crear un marco (el usuario: «no puedo hacer
//!   scroll en la funcion de frames; si quiero poner un frame abajo no me
//!   deja»): [`rueda_en_marcos`]. El panel tactil de Windows manda los dos
//!   dedos como rueda (vertical y horizontal) y el pellizco como Ctrl+rueda.
//! - **«Tomar», la cuarta opcion del riel** (Android 18c99979): en el lector
//!   de PDF y de Office, un clic entra en Tomar sin pasar por el lapiz y otro
//!   sale; anotar, poner un marcador o los marcos lo dejan, y entrar en Tomar
//!   deja lo otro ([`HerramientasDelRiel`]). El clic derecho elige el dibujo
//!   (`crate::dibujos_de_tomar`).

/// **Cuando salen los mandos de los lados** (el `mandosDeLosLadosSeVen` del
/// movil, el usuario: «cuando estoy resaltando y muevo el PDF, se superpone
/// a nuestros botones de resaltar»). Salen con `a_la_vista` (en el PC, con
/// el raton en la franja de abajo), pero **no con la barrita de marcar a la
/// vista**, que se les quedaba debajo, ni con otra barra abajo
/// (`otra_barra_abajo`: los marcos, lo que suena, la pagina que sube
/// sola…). La misma regla en todos los lectores que los tienen.
pub fn mandos_de_los_lados_se_ven(
    a_la_vista: bool,
    con_barra_de_marcar: bool,
    otra_barra_abajo: bool,
) -> bool {
    a_la_vista && !con_barra_de_marcar && !otra_barra_abajo
}

/// Lo que hace un giro de la rueda (o los dos dedos) con el modo marcos
/// puesto. **Nunca un marco**: los marcos se ponen arrastrando con el boton.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RuedaEnMarcos {
    /// Correr el documento tantos pixeles de la vista (positivo: a la
    /// derecha y abajo, lo que se ve sube).
    Correr { dx: f32, dy: f32 },
    /// Ampliar (mas de 1) o reducir hacia el raton.
    Ampliar(f32),
}

/// Lo que se amplia por muesca: el de los visores con Ctrl+rueda.
pub const AMPLIAR_POR_MUESCA: f32 = 1.1;

/// **La rueda en el modo marcos** (`delta` de Windows, positivo hacia
/// arriba o hacia la derecha; 120 por muesca): con `ctrl` (o el pellizco)
/// amplia; de lado (`horizontal`, los dos dedos de lado) o con `mayus`,
/// corre a lo ancho; si no, corre a lo alto. `paso` son los pixeles por
/// muesca.
pub fn rueda_en_marcos(
    delta: i32,
    horizontal: bool,
    ctrl: bool,
    mayus: bool,
    paso: f32,
) -> RuedaEnMarcos {
    let muescas = delta as f32 / 120.0;
    if ctrl && !horizontal {
        return RuedaEnMarcos::Ampliar(AMPLIAR_POR_MUESCA.powf(muescas));
    }
    if horizontal {
        RuedaEnMarcos::Correr {
            dx: muescas * paso,
            dy: 0.0,
        }
    } else if mayus {
        RuedaEnMarcos::Correr {
            dx: -muescas * paso,
            dy: 0.0,
        }
    } else {
        RuedaEnMarcos::Correr {
            dx: 0.0,
            dy: -muescas * paso,
        }
    }
}

/// **Lo que esta puesto del riel de un lector**: anotar (el lapiz), los
/// marcos, poner un marcador y Tomar. Van de uno en uno.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HerramientasDelRiel {
    pub anotando: bool,
    pub marcos: bool,
    pub poniendo_marca: bool,
    pub tomando: bool,
}

impl HerramientasDelRiel {
    /// **Un clic en «Tomar»**: puesto, se quita y lo demas se queda como
    /// esta; si no, se pone y se deja lo demas (Android `onTomar`).
    pub fn al_pulsar_tomar(self) -> HerramientasDelRiel {
        if self.tomando {
            HerramientasDelRiel {
                tomando: false,
                ..self
            }
        } else {
            HerramientasDelRiel {
                tomando: true,
                ..HerramientasDelRiel::default()
            }
        }
    }

    /// **Cualquier otro boton del riel** (el lapiz, el marcador o los
    /// marcos) deja de tomar.
    pub fn al_pulsar_otro(self) -> HerramientasDelRiel {
        HerramientasDelRiel {
            tomando: false,
            ..self
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    /// `losMandosDeLosLadosNoSalenConLaBarritaDeMarcar`.
    #[test]
    fn los_mandos_de_los_lados_no_salen_con_la_barrita_de_marcar() {
        assert!(mandos_de_los_lados_se_ven(true, false, false));
        assert!(
            !mandos_de_los_lados_se_ven(true, true, false),
            "con la barrita, se le ponian encima"
        );
        assert!(!mandos_de_los_lados_se_ven(true, false, true));
        assert!(!mandos_de_los_lados_se_ven(false, false, false));
    }

    /// `enElModoMarcosDosDedosMuevenYAmplianSinCrearUnMarco`: los dos
    /// dedos (la rueda de los dos ejes) corren y el pellizco (Ctrl+rueda)
    /// amplia.
    #[test]
    fn en_el_modo_marcos_los_dos_dedos_mueven_y_amplian() {
        // Dos dedos hacia abajo: lo de abajo sube a la vista.
        assert_eq!(
            rueda_en_marcos(-240, false, false, false, 60.0),
            RuedaEnMarcos::Correr { dx: 0.0, dy: 120.0 }
        );
        assert_eq!(
            rueda_en_marcos(120, true, false, false, 60.0),
            RuedaEnMarcos::Correr { dx: 60.0, dy: 0.0 }
        );
        assert_eq!(
            rueda_en_marcos(120, false, false, true, 60.0),
            RuedaEnMarcos::Correr { dx: -60.0, dy: 0.0 }
        );
        let RuedaEnMarcos::Ampliar(f) = rueda_en_marcos(120, false, true, false, 60.0) else {
            panic!("el pellizco amplia");
        };
        assert!((f - 1.1).abs() < 1e-5);
        let RuedaEnMarcos::Ampliar(f) = rueda_en_marcos(-120, false, true, false, 60.0) else {
            panic!("y reduce");
        };
        assert!(f < 1.0);
        // Ctrl con los dos dedos de lado sigue corriendo (no amplia de lado).
        assert!(matches!(
            rueda_en_marcos(120, true, true, false, 60.0),
            RuedaEnMarcos::Correr { .. }
        ));
    }

    /// Android `InterfazUnificadaDeLosVisoresTest`: un toque entra en Tomar
    /// sin pasar por el lapiz y otro sale; lo demas lo deja.
    #[test]
    fn tomar_entra_sin_el_lapiz_sale_con_otro_clic_y_lo_dejan_los_demas() {
        let anotando = HerramientasDelRiel {
            anotando: true,
            ..HerramientasDelRiel::default()
        };
        let tomando = anotando.al_pulsar_tomar();
        assert_eq!(
            tomando,
            HerramientasDelRiel {
                tomando: true,
                ..HerramientasDelRiel::default()
            },
            "entrar en Tomar deja de anotar"
        );
        for de in [
            HerramientasDelRiel {
                marcos: true,
                ..HerramientasDelRiel::default()
            },
            HerramientasDelRiel {
                poniendo_marca: true,
                ..HerramientasDelRiel::default()
            },
        ] {
            assert_eq!(de.al_pulsar_tomar(), tomando);
        }
        // Otro clic, fuera, y nada mas puesto.
        assert_eq!(tomando.al_pulsar_tomar(), HerramientasDelRiel::default());
        // El lapiz, el marcador o los marcos lo dejan.
        assert!(!tomando.al_pulsar_otro().tomando);
        // Caso negativo: sin tomar, otro boton no toca lo suyo.
        assert_eq!(anotando.al_pulsar_otro(), anotando);
    }
}
