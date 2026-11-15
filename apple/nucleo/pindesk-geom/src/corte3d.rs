//! **Las tijeras del visor 3D** (10-nov-2026, `EstadoDelCorte.kt` de
//! Android v0.203). El usuario: «con las tijeras entro a la caja de seccion,
//! pero al volver a pulsar me regresa al modelo completo; quiero pulsar y que
//! la caja desaparezca pero el modelo quede cortado».
//!
//! ```text
//!            tijeras              tijeras
//!  SinCorte ───────► ConCaja ◄──────────► SoloCorte
//!      ▲                │        tijeras       │
//!      └──── «Quitar corte» (desde los dos) ───┘
//! ```
//!
//! - [`EstadoDelCorte::ConCaja`]: el modelo cortado, con la caja y sus seis
//!   tiradores para moverla.
//! - [`EstadoDelCorte::SoloCorte`]: el mismo corte, sin caja ni tiradores
//!   (se gira, se mide, se pasea, cortado).
//! - Quitar el corte del todo es otra orden, «Quitar corte», que solo sale
//!   con corte: un tercer toque que lo borrase todo se daria sin querer y se
//!   perderia la caja ajustada.

/// En que esta el corte del visor 3D.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub enum EstadoDelCorte {
    #[default]
    SinCorte,
    ConCaja,
    SoloCorte,
}

impl EstadoDelCorte {
    /// Si el modelo esta cortado (con la caja a la vista o sin ella).
    pub fn corta(self) -> bool {
        self != EstadoDelCorte::SinCorte
    }

    /// Si se pintan la caja y sus tiradores (y se pueden agarrar).
    pub fn caja_a_la_vista(self) -> bool {
        self == EstadoDelCorte::ConCaja
    }

    /// Lo que hacen las tijeras: poner la caja, esconderla dejando el
    /// corte, o volver a ensenarla.
    pub fn tijeras(self) -> EstadoDelCorte {
        match self {
            EstadoDelCorte::SinCorte => EstadoDelCorte::ConCaja,
            EstadoDelCorte::ConCaja => EstadoDelCorte::SoloCorte,
            EstadoDelCorte::SoloCorte => EstadoDelCorte::ConCaja,
        }
    }

    /// «Quitar corte»: el modelo entero.
    pub fn quitar(self) -> EstadoDelCorte {
        EstadoDelCorte::SinCorte
    }

    /// El estado al ir a una vista guardada: sin corte si no lo tiene; con
    /// corte, la caja como se guardo, y en las de antes (sin `caja_oculta`:
    /// `None`) escondida, como se veian desde el 25-oct-2026.
    pub fn de_vista(con_seccion: bool, caja_oculta: Option<bool>) -> EstadoDelCorte {
        match (con_seccion, caja_oculta) {
            (false, _) => EstadoDelCorte::SinCorte,
            (true, Some(false)) => EstadoDelCorte::ConCaja,
            (true, _) => EstadoDelCorte::SoloCorte,
        }
    }

    /// Lo que se guarda en `caja_oculta`: `None` sin corte.
    pub fn a_guardar(self) -> Option<bool> {
        self.corta().then_some(self == EstadoDelCorte::SoloCorte)
    }
}

#[cfg(test)]
mod pruebas {
    use super::EstadoDelCorte::{self, ConCaja, SinCorte, SoloCorte};

    #[test]
    fn las_tijeras_ponen_la_caja_la_esconden_dejando_el_corte_y_la_vuelven_a_ensenar() {
        assert_eq!(SinCorte.tijeras(), ConCaja);
        assert_eq!(ConCaja.tijeras(), SoloCorte);
        assert_eq!(SoloCorte.tijeras(), ConCaja);
        assert!(SoloCorte.corta() && !SoloCorte.caja_a_la_vista());
        assert!(ConCaja.corta() && ConCaja.caja_a_la_vista());
        assert!(!SinCorte.corta());
        for e in [SinCorte, ConCaja, SoloCorte] {
            assert_eq!(e.quitar(), SinCorte);
        }
    }

    #[test]
    fn una_vista_guardada_vuelve_con_su_caja_y_las_de_antes_con_el_corte_sin_caja() {
        assert_eq!(EstadoDelCorte::de_vista(false, Some(true)), SinCorte);
        assert_eq!(EstadoDelCorte::de_vista(true, Some(true)), SoloCorte);
        assert_eq!(EstadoDelCorte::de_vista(true, Some(false)), ConCaja);
        assert_eq!(EstadoDelCorte::de_vista(true, None), SoloCorte);
        assert_eq!(SinCorte.a_guardar(), None);
        assert_eq!(SoloCorte.a_guardar(), Some(true));
        assert_eq!(ConCaja.a_guardar(), Some(false));
    }
}
