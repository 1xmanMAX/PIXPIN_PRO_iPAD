//! **Lo que hace la rueda en los visores de planos y de puntos** (19-oct y
//! 29-nov-2026, el dueño: «con dos dedos en el panel tactil, moverlos debe
//! mover el plano en la direccion de los dedos, sin acercar; acercar es el
//! pellizco»). Una sola regla para los dos visores:
//!
//! - **Ctrl** (vertical): acercar o alejar hacia el cursor. Asi llega el
//!   pellizco de un panel tactil de precision (`WM_MOUSEWHEEL` con Ctrl
//!   fingido) y Ctrl+rueda de un raton.
//! - **La horizontal** (`WM_MOUSEHWHEEL`: dos dedos de lado o inclinar la
//!   rueda) y **Shift**: mover de lado.
//! - **Dos dedos** (un giro que no es multiplo de 120, o cualquiera en plena
//!   racha del panel): mover en la direccion de los dedos.
//! - **La muesca de un raton** (120 justos, sin Ctrl): acercar, como en
//!   AutoCAD y como siempre en los dos visores.
//!
//! Con DirectManipulation (`pindesk_shell::gestos_tactiles`) los dos dedos
//! y el pellizco ya no llegan como rueda; esto es lo que queda.

/// `WHEEL_DELTA`: lo que manda una muesca.
pub const MUESCA: i32 = 120;
/// Pixeles de pantalla por unidad de rueda al mover con dos dedos.
pub const PIXELES_POR_UNIDAD: f64 = 0.8;
/// Tras un paso del panel tactil, cuanto se siguen tomando por suyos los
/// que lleguen (alguno puede venir de 120 justos, y la inercia sigue).
pub const RACHA_MS: u32 = 350;

/// Que hacer con un giro.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Gesto {
    /// Acercar (+) o alejar (−) hacia el cursor: el giro, 120 por muesca.
    Acercar(i32),
    /// Mover lo que se ve, en pixeles de pantalla (lo de dentro sigue a
    /// los dedos: positivo, a la derecha y abajo).
    Mover(f64, f64),
}

/// **Que es un giro**. `reciente`: llego un paso del panel tactil hace
/// nada ([`Racha`]).
pub fn gesto(delta: i32, horizontal: bool, ctrl: bool, shift: bool, reciente: bool) -> Gesto {
    if ctrl && !horizontal {
        return Gesto::Acercar(delta);
    }
    let d = f64::from(delta) * PIXELES_POR_UNIDAD;
    // Rueda arriba (positiva): lo de dentro baja; a la derecha: va a la
    // izquierda.
    if horizontal {
        return Gesto::Mover(-d, 0.0);
    }
    if shift {
        return Gesto::Mover(d, 0.0);
    }
    if delta % MUESCA != 0 || reciente {
        return Gesto::Mover(0.0, d);
    }
    Gesto::Acercar(delta)
}

/// **La racha del panel tactil**: si el ultimo paso que movio fue hace
/// menos de [`RACHA_MS`]. Con la hora del mensaje (`GetMessageTime`, que da
/// la vuelta cada 49 dias) o cualquier reloj en milisegundos.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Racha {
    ultimo: Option<u32>,
}

impl Racha {
    /// El gesto de este giro, recordando si fue del panel.
    pub fn gesto(
        &mut self,
        ms: u32,
        delta: i32,
        horizontal: bool,
        ctrl: bool,
        shift: bool,
    ) -> Gesto {
        let reciente = self.ultimo.is_some_and(|t| ms.wrapping_sub(t) <= RACHA_MS);
        let g = gesto(delta, horizontal, ctrl, shift, reciente);
        match g {
            Gesto::Mover(..) => self.ultimo = Some(ms),
            Gesto::Acercar(_) if !ctrl => self.ultimo = None,
            Gesto::Acercar(_) => {}
        }
        g
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn dos_dedos_mueven_el_pellizco_acerca_y_la_rueda_del_raton_acerca() {
        // La rueda del raton: 120 justos, sin Ctrl.
        assert_eq!(gesto(120, false, false, false, false), Gesto::Acercar(120));
        assert_eq!(
            gesto(-240, false, false, false, false),
            Gesto::Acercar(-240)
        );
        // El pellizco: Ctrl con pasos pequenos, acerca aunque venga del panel.
        assert_eq!(gesto(14, false, true, false, true), Gesto::Acercar(14));
        // Dos dedos hacia arriba (positiva): lo de dentro baja con los dedos.
        let Gesto::Mover(dx, dy) = gesto(30, false, false, false, false) else {
            panic!("deberia mover")
        };
        assert!(dx == 0.0 && dy > 0.0);
        // A los lados (WM_MOUSEHWHEEL), aunque sean 120: mueve, al reves.
        let Gesto::Mover(dx, dy) = gesto(120, true, false, false, false) else {
            panic!("deberia mover")
        };
        assert!(dx < 0.0 && dy == 0.0);
        // Shift con la rueda: de lado.
        assert!(matches!(gesto(120, false, false, true, false), Gesto::Mover(x, 0.0) if x > 0.0));
        // Un 120 justo en medio de un arrastre del panel sigue moviendo.
        assert!(matches!(
            gesto(120, false, false, false, true),
            Gesto::Mover(..)
        ));
        // Caso negativo: Ctrl con la horizontal no acerca.
        assert!(matches!(
            gesto(20, true, true, false, false),
            Gesto::Mover(..)
        ));
    }

    #[test]
    fn la_racha_del_panel_y_la_vuelta_del_reloj() {
        let mut r = Racha::default();
        assert!(matches!(
            r.gesto(1000, 30, false, false, false),
            Gesto::Mover(..)
        ));
        // Un 120 justo a los 100 ms: sigue siendo el panel.
        assert!(matches!(
            r.gesto(1100, 120, false, false, false),
            Gesto::Mover(..)
        ));
        // Pasada la racha, un 120 es la rueda de un raton.
        assert_eq!(
            r.gesto(1100 + RACHA_MS + 1, 120, false, false, false),
            Gesto::Acercar(120)
        );
        // Y despues de una muesca, otro 120 tambien.
        assert_eq!(
            r.gesto(1100 + RACHA_MS + 50, 120, false, false, false),
            Gesto::Acercar(120)
        );
        // El pellizco (Ctrl) no corta la racha del panel.
        let mut p = Racha::default();
        p.gesto(10, 24, false, false, false);
        assert_eq!(p.gesto(20, 12, false, true, false), Gesto::Acercar(12));
        assert!(matches!(
            p.gesto(30, 120, false, false, false),
            Gesto::Mover(..)
        ));
        // El reloj del mensaje da la vuelta: sigue contando como seguido.
        let mut v = Racha::default();
        v.gesto(u32::MAX - 10, 30, false, false, false);
        assert!(matches!(
            v.gesto(20, 120, false, false, false),
            Gesto::Mover(..)
        ));
    }
}
