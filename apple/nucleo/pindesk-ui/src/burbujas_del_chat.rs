//! **Las burbujas del chat del estilo de siempre** (el de Telegram, sin
//! Aurora), de dia y de noche: el fondo de cada burbuja, su tinta y su hora,
//! en `0xRRGGBB`. Los pintan la ventana del chat (`ventana_chat::CLARO` y
//! `OSCURO`) y las notas con burbujas (`pindesk-notas`); viven aqui para
//! vigilar su contraste sin pantalla. Las de Aurora las vigila
//! [`crate::aurora`].
//!
//! **La hora tambien a 4,5 a 1** (revision de diseno de Android `d07e9db7`,
//! 29-nov-2026): es letra pequena, y la de noche (`#A8CCE8` sobre la burbuja
//! `#3E618A`) daba 3,8 a 1; ahora `#C8E0F2`, 4,7 a 1. La de las burbujas de
//! los demas y del asistente era el gris `apagado` de la lista (`#999999`,
//! 2,85 a 1 sobre el blanco; `#7F91A4`, 3,9 a 1 sobre `#243447`): ahora los
//! de `ColoresDelChat.hora` del movil para el asistente, del mismo tono,
//! `#707579` y `#ADB9C5`.

/// Los colores de las burbujas de un tema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Burbujas {
    /// La del usuario (`msgOutBg`), su tinta y su hora.
    pub mia: u32,
    pub tinta_mia: u32,
    pub hora_mia: u32,
    /// La de los demas (`msgInBg`), su tinta y su hora.
    pub otra: u32,
    pub tinta_otra: u32,
    pub hora_otra: u32,
    /// La de las respuestas del asistente y su hora (la tinta es
    /// [`Burbujas::tinta_otra`]).
    pub asistente: u32,
    pub hora_asistente: u32,
}

/// De dia: la burbuja `#EFFFDE` del movil con su tinta `#101B24` y su hora
/// verde honda `#3F7A30` (la de Telegram se quedaba en 2,46 a 1).
pub const DIA: Burbujas = Burbujas {
    mia: 0xEFFFDE,
    tinta_mia: 0x101B24,
    hora_mia: 0x3F7A30,
    otra: 0xFFFFFF,
    tinta_otra: 0x222222,
    hora_otra: 0x707579,
    asistente: 0xFFFFFF,
    hora_asistente: 0x707579,
};

/// De noche: la burbuja `#3E618A` con su tinta `#FAFAFA` y la hora
/// `#C8E0F2`; las de los demas, `#243447`.
pub const NOCHE: Burbujas = Burbujas {
    mia: 0x3E618A,
    tinta_mia: 0xFAFAFA,
    hora_mia: 0xC8E0F2,
    otra: 0x243447,
    tinta_otra: 0xF5F5F5,
    hora_otra: 0xADB9C5,
    asistente: 0x243447,
    hora_asistente: 0xADB9C5,
};

/// Las de un tema: las de noche o las de dia.
pub const fn de(oscuro: bool) -> Burbujas {
    if oscuro { NOCHE } else { DIA }
}

/// Lo que se pide a la letra pequena (WCAG AA): la tinta y la hora.
pub const CONTRASTE_MINIMO: f64 = 4.5;

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::color_de_extension::contraste;

    /// Cada texto de las burbujas de un tema con su fondo: `(que, tinta,
    /// fondo)`.
    fn pares(b: &Burbujas) -> [(&'static str, u32, u32); 6] {
        [
            ("tinta mia", b.tinta_mia, b.mia),
            ("hora mia", b.hora_mia, b.mia),
            ("tinta de los demas", b.tinta_otra, b.otra),
            ("hora de los demas", b.hora_otra, b.otra),
            ("tinta del asistente", b.tinta_otra, b.asistente),
            ("hora del asistente", b.hora_asistente, b.asistente),
        ]
    }

    #[test]
    fn la_tinta_y_la_hora_de_cada_burbuja_pasan_de_4_5_a_1_de_dia_y_de_noche() {
        for (tema, b) in [("dia", DIA), ("noche", NOCHE)] {
            for (que, tinta, fondo) in pares(&b) {
                let k = contraste(tinta, fondo);
                assert!(
                    k >= CONTRASTE_MINIMO,
                    "{tema}, {que}: #{tinta:06X} sobre #{fondo:06X} da {k:.2} a 1"
                );
            }
        }
    }

    #[test]
    fn la_hora_de_noche_de_antes_se_quedaba_corta() {
        // Caso negativo: los colores de antes no pasaban; los de ahora, si.
        assert!(contraste(0xA8CCE8, NOCHE.mia) < CONTRASTE_MINIMO);
        assert!(contraste(0x7F91A4, NOCHE.otra) < CONTRASTE_MINIMO);
        assert!(contraste(0x999999, DIA.otra) < CONTRASTE_MINIMO);
        assert!((contraste(NOCHE.hora_mia, NOCHE.mia) - 4.69).abs() < 0.01);
        assert_eq!(de(true), NOCHE);
        assert_eq!(de(false), DIA);
    }
}
