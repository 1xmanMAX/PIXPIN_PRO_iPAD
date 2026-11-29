//! **Lo que mueve cada giro de la rueda** (el dueno, 22-nov-2026: «como
//! Telegram: con dos dedos se mueve muy bien, y si mantengo Ctrl el scroll
//! va mucho mas rapido»).
//!
//! Dos clases de giro, como en Telegram:
//!
//! - **Una rueda con muescas** (multiplos de 120): tres filas por muesca y
//!   animado con la frenada corta de [`crate::desliz::Desliz`] (~150 ms).
//! - **Un panel tactil o una rueda fina** (trocitos): se aplica YA, sin
//!   animar, en proporcion a lo girado y sin perder los decimales entre un
//!   aviso y el siguiente. Asi la vista va pegada a los dedos: ni se queda
//!   atras (animar lo retrasaria) ni corre de mas (redondear cada trocito
//!   hacia arriba sumaba un pixel por aviso).
//!
//! Con **Ctrl** mantenido se va mucho mas rapido: casi una pagina por muesca
//! y [`CTRL_PANEL`] veces lo de siempre con el panel. En la ventana del chat
//! Ctrl + rueda no tenia otro uso (la escala va con Ctrl + / Ctrl -, y en
//! los visores Ctrl + rueda sigue acercando: tienen su propio bucle).

use crate::desliz::{MUESCA, es_de_muescas};

/// Cuantas veces mas rapido va el panel tactil con Ctrl.
pub const CTRL_PANEL: f32 = 5.0;

/// La parte de la vista que salta una muesca con Ctrl: casi una pagina,
/// dejando a la vista un trozo de lo de antes para no perder el hilo.
pub const CTRL_PAGINA: f32 = 0.9;

/// Lo que pide un giro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Giro {
    /// Una rueda con muescas: llevar la vista animada `px` mas alla.
    Animar(i32),
    /// Un panel tactil: moverla `px` ahora mismo.
    Directo(i32),
}

impl Giro {
    /// Los pixeles, en el sentido del giro (positivo: hacia arriba, hacia
    /// lo viejo). Quien desplaza los RESTA de su `scroll`.
    pub fn px(self) -> i32 {
        match self {
            Giro::Animar(px) | Giro::Directo(px) => px,
        }
    }
}

/// El paso de la rueda de una vista, con los decimales que van quedando
/// del panel tactil.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PasoDeRueda {
    resto: f32,
}

impl PasoDeRueda {
    /// Un giro de `delta` (el de Windows, 120 por muesca, positivo hacia
    /// arriba). `por_muesca` es lo que mueve una muesca normal (tres
    /// filas), `pagina` el alto de lo que se ve y `rapido`, si Ctrl esta
    /// mantenido.
    pub fn girar(&mut self, delta: i32, por_muesca: i32, pagina: i32, rapido: bool) -> Giro {
        if es_de_muescas(delta) {
            self.resto = 0.0;
            let paso = if rapido {
                ((pagina as f32 * CTRL_PAGINA) as i32).max(por_muesca)
            } else {
                por_muesca
            };
            return Giro::Animar(delta / MUESCA * paso);
        }
        // Al cambiar de sentido lo que quedaba ya no vale: se comeria el
        // principio del gesto nuevo.
        if (delta > 0 && self.resto < 0.0) || (delta < 0 && self.resto > 0.0) {
            self.resto = 0.0;
        }
        let factor = if rapido { CTRL_PANEL } else { 1.0 };
        let exacto = delta as f32 * por_muesca as f32 / MUESCA as f32 * factor + self.resto;
        let px = exacto.trunc();
        self.resto = exacto - px;
        Giro::Directo(px as i32)
    }

    /// Olvida lo que quedaba (otra vista, o se movio por otro lado).
    pub fn olvidar(&mut self) {
        self.resto = 0.0;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const FILAS: i32 = 93;
    const PAGINA: i32 = 700;

    #[test]
    fn una_muesca_anima_tres_filas_y_dos_seguidas_el_doble() {
        let mut r = PasoDeRueda::default();
        assert_eq!(r.girar(120, FILAS, PAGINA, false), Giro::Animar(93));
        assert_eq!(r.girar(-240, FILAS, PAGINA, false), Giro::Animar(-186));
    }

    #[test]
    fn con_ctrl_una_muesca_salta_casi_una_pagina() {
        let mut r = PasoDeRueda::default();
        assert_eq!(r.girar(-120, FILAS, PAGINA, true), Giro::Animar(-630));
        // Una vista diminuta no salta menos que sin Ctrl.
        assert_eq!(r.girar(120, FILAS, 50, true), Giro::Animar(93));
    }

    #[test]
    fn el_panel_va_directo_y_sin_perder_decimales() {
        let mut r = PasoDeRueda::default();
        // Doce trocitos de 10 son una muesca: lo mismo que ella, al pixel.
        let total: i32 = (0..12)
            .map(|_| match r.girar(10, FILAS, PAGINA, false) {
                Giro::Directo(px) => px,
                otro => panic!("{otro:?}"),
            })
            .sum();
        assert_eq!(total, FILAS);
        // Un roce minimo no mueve un pixel entero de golpe (antes si).
        let mut r = PasoDeRueda::default();
        assert_eq!(r.girar(1, FILAS, PAGINA, false), Giro::Directo(0));
        assert_eq!(r.girar(1, FILAS, PAGINA, false), Giro::Directo(1));
    }

    #[test]
    fn con_ctrl_el_panel_va_cinco_veces_mas_rapido() {
        let mut lento = PasoDeRueda::default();
        let mut rapido = PasoDeRueda::default();
        assert_eq!(lento.girar(-48, FILAS, PAGINA, false).px(), -37);
        assert_eq!(rapido.girar(-48, FILAS, PAGINA, true).px(), -186);
    }

    #[test]
    fn al_cambiar_de_sentido_no_se_come_el_principio() {
        let mut r = PasoDeRueda::default();
        // Deja casi un pixel hacia arriba en el resto...
        assert_eq!(r.girar(1, FILAS, PAGINA, false), Giro::Directo(0));
        // ...y el primer trocito hacia abajo no lo paga.
        assert_eq!(r.girar(-2, FILAS, PAGINA, false), Giro::Directo(-1));
        // Una muesca tambien lo olvida.
        r.girar(1, FILAS, PAGINA, false);
        r.girar(120, FILAS, PAGINA, false);
        assert_eq!(r, PasoDeRueda::default());
        // Caso negativo: sin giro no hay movimiento.
        assert_eq!(r.girar(0, FILAS, PAGINA, false), Giro::Directo(0));
    }
}
