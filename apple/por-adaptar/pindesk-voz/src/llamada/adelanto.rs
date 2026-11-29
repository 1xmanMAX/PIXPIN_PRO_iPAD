//! **La respuesta adelantada y las muletillas** (`AdelantoYMuletillas.kt`,
//! Android `d7011b37`; la «preemptive generation» de LiveKit Agents,
//! Apache-2.0, y los «fillers» de Pipecat, BSD-2, reescritos aqui).
//!
//! - [`RespuestaAdelantada`]: en la pausa a media frase (~200 ms de
//!   silencio) con lo entendido T se pide ya la respuesta, sin decirla. Si
//!   sigue hablando o lo entendido cambia, se tira; si la frase acaba siendo
//!   T, se suelta: empieza a sonar casi al cerrar la frase.
//! - [`Muletillas`]: si tarda en sonar, «Vale.» o «Mmm, a ver…»; al mirar
//!   algo, «Un segundo, que lo miro.».

use super::turnos::{FinDeTurno, Marca};

/// Lo que hay que hacer con una adelantada.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Accion {
    /// Pedir ya la respuesta a `texto`, sin decirla.
    Pedir { id: u32, texto: String },
    /// Tirar la `id` (y deshacer lo que se dijo con ella).
    Cancelar { id: u32, porque: &'static str },
    /// **Decir** la `id`: la frase acabo como se pidio.
    Soltar { id: u32 },
}

struct EnCurso {
    id: u32,
    normalizado: String,
    /// Lo pedido, tal cual (para [`super::como_el_dictado::mismo_sentido`]).
    texto: String,
}

/// **La respuesta adelantada.** Como mucho [`MAXIMO_POR_TURNO`] por turno
/// del usuario; se compara normalizado; nunca se dice dos veces.
///
/// [`MAXIMO_POR_TURNO`]: RespuestaAdelantada::MAXIMO_POR_TURNO
pub struct RespuestaAdelantada {
    maximo_por_turno: u32,
    en_curso: Option<EnCurso>,
    ids: u32,
    pub en_este_turno: u32,
    pub soltadas: u32,
    pub tiradas: u32,
}

impl Default for RespuestaAdelantada {
    fn default() -> Self {
        RespuestaAdelantada::nueva(Self::MAXIMO_POR_TURNO)
    }
}

impl RespuestaAdelantada {
    pub const MAXIMO_POR_TURNO: u32 = 3;
    /// Mas voz que esto y no se adelanta: una frase larga cambia al final.
    pub const MAXIMO_DE_VOZ_MS: i64 = 6_000;

    pub fn nueva(maximo_por_turno: u32) -> RespuestaAdelantada {
        RespuestaAdelantada {
            maximo_por_turno,
            en_curso: None,
            ids: 0,
            en_este_turno: 0,
            soltadas: 0,
            tiradas: 0,
        }
    }

    /// La adelantada que hay ahora (sin soltar), si hay.
    pub fn pendiente(&self) -> Option<u32> {
        self.en_curso.as_ref().map(|e| e.id)
    }

    /// **Una pausa** con `texto`: pedirla (y tirar la anterior si era otra).
    pub fn pausa(&mut self, texto: &str) -> Vec<Accion> {
        let n = super::comparable(texto);
        if n.is_empty() {
            return Vec::new();
        }
        if self.en_curso.as_ref().is_some_and(|e| e.normalizado == n) {
            return Vec::new();
        }
        let mut salida = Vec::new();
        if let Some(antes) = self.en_curso.take() {
            salida.push(Accion::Cancelar {
                id: antes.id,
                porque: "lo entendido cambió",
            });
            self.tiradas += 1;
        }
        if self.en_este_turno >= self.maximo_por_turno {
            return salida;
        }
        self.ids += 1;
        self.en_curso = Some(EnCurso {
            id: self.ids,
            normalizado: n,
            texto: texto.trim().to_string(),
        });
        self.en_este_turno += 1;
        salida.push(Accion::Pedir {
            id: self.ids,
            texto: texto.trim().to_string(),
        });
        salida
    }

    /// **Siguio hablando**: la que hubiera, fuera.
    pub fn sigue(&mut self) -> Vec<Accion> {
        self.cancelar("siguió hablando")
    }

    /// La `id` volvio con ◐ u ○ (o fallo): no se dira.
    pub fn descartada(&mut self, id: u32) -> Vec<Accion> {
        if self.pendiente() == Some(id) {
            self.cancelar("no era el final")
        } else {
            Vec::new()
        }
    }

    /// **La frase acabo** con `texto`: si es lo pedido, soltarla; si no,
    /// tirarla. El turno del usuario acaba aqui. **Si la correccion no
    /// cambia el sentido, vale lo pedido** (Android 0.248,
    /// [`super::como_el_dictado::mismo_sentido`]): mayusculas, tildes,
    /// signos, muletillas o palabras juntas o separadas.
    pub fn frase(&mut self, texto: &str) -> Vec<Accion> {
        self.en_este_turno = 0;
        let Some(e) = self.en_curso.take() else {
            return Vec::new();
        };
        if super::comparable(texto) == e.normalizado
            || super::como_el_dictado::mismo_sentido(&e.texto, texto)
        {
            self.soltadas += 1;
            return vec![Accion::Soltar { id: e.id }];
        }
        self.tiradas += 1;
        vec![Accion::Cancelar {
            id: e.id,
            porque: "la frase acabó de otra manera",
        }]
    }

    /// Fuera la que hubiera (le hablaron encima, cuelga…).
    pub fn cancelar(&mut self, porque: &'static str) -> Vec<Accion> {
        let Some(e) = self.en_curso.take() else {
            return Vec::new();
        };
        self.tiradas += 1;
        vec![Accion::Cancelar { id: e.id, porque }]
    }
}

/// **Las muletillas**: a los [`ESPERA_MS`](Self::ESPERA_MS) desde que acabo
/// su turno sin que suene la IA, o al ponerse a mirar. Nunca si la respuesta
/// va a ser ◐ u ○; como mucho una cada [`ENTRE_MS`](Self::ENTRE_MS) y
/// [`MAXIMO_POR_TURNO`](Self::MAXIMO_POR_TURNO) por turno.
pub struct Muletillas {
    al_esperar: Vec<String>,
    al_mirar_algo: String,
    ultima: Option<i64>,
    en_este_turno: u32,
    siguiente: usize,
}

impl Muletillas {
    pub const ESPERA_MS: i64 = 1_300;
    pub const ENTRE_MS: i64 = 4_000;
    pub const MAXIMO_POR_TURNO: u32 = 2;

    /// Con las frases del idioma de la llamada.
    pub fn nuevas(al_esperar: Vec<String>, al_mirar: String) -> Muletillas {
        Muletillas {
            al_esperar,
            al_mirar_algo: al_mirar,
            ultima: None,
            en_este_turno: 0,
            siguiente: 0,
        }
    }

    /// Todas las que pueden sonar (para tenerlas dichas de antemano).
    pub fn todas(&self) -> Vec<String> {
        let mut v = self.al_esperar.clone();
        v.push(self.al_mirar_algo.clone());
        v
    }

    /// **Un turno nuevo** del usuario.
    pub fn turno_nuevo(&mut self) {
        self.en_este_turno = 0;
    }

    fn puede(&self, ahora: i64) -> bool {
        self.en_este_turno < Self::MAXIMO_POR_TURNO
            && self.ultima.is_none_or(|u| ahora - u >= Self::ENTRE_MS)
    }

    /// **Tarda en sonar**: la muletilla que toca, o `None`. `marca`: la de
    /// la respuesta que llega (`None`: aun no se sabe); `dicho`: lo ultimo
    /// del usuario.
    pub fn al_tardar(&mut self, ahora: i64, marca: Option<Marca>, dicho: &str) -> Option<String> {
        if !self.puede(ahora) || self.al_esperar.is_empty() {
            return None;
        }
        if marca.is_some_and(|m| m != Marca::Completa) {
            return None;
        }
        if marca.is_none() && FinDeTurno::pide_mas(dicho) {
            return None;
        }
        let m = self.al_esperar[self.siguiente % self.al_esperar.len()].clone();
        self.siguiente += 1;
        Some(m)
    }

    /// **Se pone a mirar algo**: la de mirar, o `None`.
    pub fn al_mirar(&self, ahora: i64, ya_lo_dijo: bool) -> Option<String> {
        if ya_lo_dijo || !self.puede(ahora) {
            None
        } else {
            Some(self.al_mirar_algo.clone())
        }
    }

    /// Sono una.
    pub fn sono(&mut self, ahora: i64) {
        self.ultima = Some(ahora);
        self.en_este_turno += 1;
    }
}

#[cfg(test)]
mod pruebas {
    //! Las de `AdelantoYMuletillasTest.kt` que no necesitan el modelo.
    use super::*;

    #[test]
    fn se_pide_en_la_pausa_y_se_suelta_si_acaba_igual() {
        let mut r = RespuestaAdelantada::default();
        assert_eq!(
            r.pausa("Vale, apúntalo"),
            [Accion::Pedir {
                id: 1,
                texto: "Vale, apúntalo".into()
            }]
        );
        // La misma pausa otra vez no pide nada.
        assert!(r.pausa("vale apuntalo").is_empty());
        assert_eq!(r.frase("vale, apúntalo."), [Accion::Soltar { id: 1 }]);
        assert_eq!(r.soltadas, 1);
        assert_eq!(r.pendiente(), None);
    }

    #[test]
    fn con_el_mismo_sentido_se_suelta_y_si_cambia_se_tira() {
        // Las de `LlamadaComoElDictadoTest.kt`: el texto rapido con su
        // muletilla y la version corregida piden lo mismo.
        let mut r = RespuestaAdelantada::default();
        assert!(matches!(
            r.pausa("eh apunta comprar pan")[..],
            [Accion::Pedir { id: 1, .. }]
        ));
        assert_eq!(r.frase("Apunta comprar pan."), [Accion::Soltar { id: 1 }]);
        r.pausa("manda lo por whats app");
        assert_eq!(r.frase("Mándalo por WhatsApp."), [Accion::Soltar { id: 2 }]);
        // Otra palabra («flan» → «pan»): se tira.
        r.pausa("apunta comprar flan");
        assert!(matches!(
            r.frase("Apunta comprar pan.")[..],
            [Accion::Cancelar { id: 3, .. }]
        ));
    }

    #[test]
    fn si_sigue_o_cambia_se_tira() {
        let mut r = RespuestaAdelantada::default();
        r.pausa("apunta leche");
        assert_eq!(
            r.sigue(),
            [Accion::Cancelar {
                id: 1,
                porque: "siguió hablando"
            }]
        );
        r.pausa("apunta leche");
        let a = r.pausa("apunta leche y pan");
        assert_eq!(a.len(), 2);
        assert!(matches!(a[0], Accion::Cancelar { id: 2, .. }));
        assert!(matches!(a[1], Accion::Pedir { id: 3, .. }));
        assert!(matches!(
            r.frase("apunta leche y pan y huevos")[0],
            Accion::Cancelar { id: 3, .. }
        ));
        assert_eq!(r.tiradas, 3);
    }

    #[test]
    fn como_mucho_tres_por_turno_y_lo_cortado_no_se_dice() {
        let mut r = RespuestaAdelantada::default();
        for t in ["uno", "uno dos", "uno dos tres"] {
            r.pausa(t);
        }
        // La cuarta solo tira la tercera.
        let a = r.pausa("uno dos tres cuatro");
        assert_eq!(a.len(), 1);
        assert!(matches!(a[0], Accion::Cancelar { .. }));
        r.frase("uno dos tres cuatro");
        // Turno nuevo: vuelve a poder.
        assert!(matches!(r.pausa("otra")[0], Accion::Pedir { .. }));
        let id = r.pendiente().unwrap();
        assert!(matches!(r.descartada(id)[0], Accion::Cancelar { .. }));
        assert!(r.descartada(id).is_empty());
    }

    fn muletillas() -> Muletillas {
        Muletillas::nuevas(
            vec!["Vale.".into(), "Mmm, a ver…".into()],
            "Un segundo, que lo miro.".into(),
        )
    }

    #[test]
    fn las_muletillas_se_turnan_y_tienen_tope() {
        let mut m = muletillas();
        assert_eq!(
            m.al_tardar(0, None, "añade leche").as_deref(),
            Some("Vale.")
        );
        m.sono(0);
        // Otra enseguida, no.
        assert_eq!(m.al_mirar(1_000, false), None);
        assert_eq!(
            m.al_tardar(4_000, Some(Marca::Completa), "x").as_deref(),
            Some("Mmm, a ver…")
        );
        m.sono(4_000);
        // Dos por turno.
        assert_eq!(m.al_tardar(9_000, None, "x"), None);
        m.turno_nuevo();
        assert_eq!(
            m.al_mirar(9_000, false).as_deref(),
            Some("Un segundo, que lo miro.")
        );
        assert_eq!(m.al_mirar(9_000, true), None);
        assert_eq!(m.todas().len(), 3);
    }

    #[test]
    fn nunca_con_media_frase_ni_si_pide_tiempo() {
        let mut m = muletillas();
        assert_eq!(m.al_tardar(0, Some(Marca::Cortada), "x"), None);
        assert_eq!(m.al_tardar(0, Some(Marca::PideTiempo), "x"), None);
        assert_eq!(m.al_tardar(0, None, "apúntame para el"), None);
        assert!(m.al_tardar(0, None, "apúntame leche").is_some());
    }
}
