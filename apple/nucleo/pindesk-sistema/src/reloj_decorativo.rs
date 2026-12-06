//! **El reloj comun de las animaciones decorativas** (3-dic-2026, Android
//! `RelojDecorativo`, `c835711c`).
//!
//! Lo que solo adorna (el giro de sincronizar, la pildora del agente, el
//! latido de la grabadora, el circulito de «preparando») no necesita ir al
//! ritmo de la pantalla: con 30 pasos por segundo se ve igual. En Windows
//! cada ventana tiene su propio bucle y ya dormia hasta su siguiente paso,
//! pero cada una con **su** fase: el chat a los 33 ms de su ultimo pintado,
//! la pildora a los 33 de la suya, la grabadora a los 33 de la suya... Tres
//! ventanas animando eran tres despertares distintos cada 33 ms, en ticks
//! distintos del reloj de Windows, y el procesador sin poder dormirse.
//!
//! Aqui hay **un solo reloj para todo el proceso** ([`ahora_ms`]) y los pasos
//! caen en la misma rejilla ([`hasta_el_paso`]): todas las ventanas que
//! animan a un ritmo despiertan en el mismo instante, y Windows las atiende
//! con un solo despertar. Sin nada decorativo a la vista nadie pide paso y
//! no late nada (no hay hilo que despertar: cada bucle duerme del todo).
//! Lo que no se ve tampoco: minimizada (`ritmo::SiSeVe`) o tapada en otro
//! escritorio virtual (`pindesk_shell::reloj_pantalla::decorado_a_la_vista`).
//!
//! Solo para lo decorativo. Lo que sigue al raton, el desplazamiento, el
//! dibujo y lo que va con el audio siguen al refresco del monitor
//! (`pindesk_shell::reloj_pantalla`).

use std::sync::OnceLock;
use std::time::Instant;

/// **A que ritmo avanza una animacion decorativa.** [`Fluido`] para lo que
/// se mueve deprisa (donde a 30 se notarian los saltos); [`Ligero`], un
/// escalon mas lento, con el ahorro.
///
/// [`Fluido`]: RitmoDecorativo::Fluido
/// [`Ligero`]: RitmoDecorativo::Ligero
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum RitmoDecorativo {
    Fluido,
    Decorativo,
    Ligero,
}

impl RitmoDecorativo {
    /// Cada cuanto da un paso, en ms.
    pub fn paso_ms(self) -> u32 {
        match self {
            RitmoDecorativo::Fluido => 16,
            RitmoDecorativo::Decorativo => 33,
            RitmoDecorativo::Ligero => 50,
        }
    }

    /// Un escalon mas lento: fluido pasa a decorativo y decorativo a ligero.
    pub fn aligerado(self) -> RitmoDecorativo {
        match self {
            RitmoDecorativo::Fluido => RitmoDecorativo::Decorativo,
            RitmoDecorativo::Decorativo | RitmoDecorativo::Ligero => RitmoDecorativo::Ligero,
        }
    }
}

/// El origen del reloj del proceso.
fn origen() -> Instant {
    static ORIGEN: OnceLock<Instant> = OnceLock::new();
    *ORIGEN.get_or_init(Instant::now)
}

/// **El reloj comun**: ms desde que el proceso lo miro por primera vez. Solo
/// avanza.
pub fn ahora_ms() -> u64 {
    origen().elapsed().as_millis() as u64
}

/// **Cuanto falta para el siguiente paso** de `paso_ms` en la rejilla comun
/// (puro): de 1 a `paso_ms`. Todos los que piden el mismo paso despiertan a
/// la vez.
pub fn hasta_el_paso(ahora_ms: u64, paso_ms: u32) -> u32 {
    let paso = u64::from(paso_ms.max(1));
    (paso - ahora_ms % paso) as u32
}

/// [`hasta_el_paso`] con el reloj comun y un ritmo.
pub fn plazo(ritmo: RitmoDecorativo) -> u32 {
    hasta_el_paso(ahora_ms(), ritmo.paso_ms())
}

/// **El plazo de un paso decorativo**, solo si se ve: escondida no
/// despierta a nadie.
pub fn plazo_si_se_ve(paso_ms: u32, se_ve: bool) -> Option<u32> {
    se_ve.then(|| hasta_el_paso(ahora_ms(), paso_ms))
}

/// **Si toca pintar el paso** (lo que pinta una ventana): el paso de la
/// rejilla en el que se pinto la ultima vez. Despertar por otra cosa dentro
/// del mismo paso no repinta lo decorativo; despertar un poco antes de
/// tiempo tampoco, y el siguiente plazo es lo poco que falta.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paso {
    ultimo: Option<u64>,
}

impl Paso {
    /// Si en `ahora_ms` empezo un paso de `paso_ms` distinto del ultimo
    /// pintado (y entonces se apunta).
    pub fn toca(&mut self, ahora_ms: u64, paso_ms: u32) -> bool {
        let n = ahora_ms / u64::from(paso_ms.max(1));
        if self.ultimo == Some(n) {
            return false;
        }
        self.ultimo = Some(n);
        true
    }

    /// Que el siguiente toque seguro (empieza o vuelve una animacion).
    pub fn olvidar(&mut self) {
        self.ultimo = None;
    }
}

/// **En que punto del periodo va** una animacion que empezo en `inicio_ms`
/// (puro): de 0 (incluido) a 1 (excluido). Antes de empezar, 0.
pub fn fase(inicio_ms: u64, ahora_ms: u64, periodo_ms: u64) -> f32 {
    if periodo_ms == 0 {
        return 0.0;
    }
    let pasado = ahora_ms.saturating_sub(inicio_ms);
    (pasado % periodo_ms) as f32 / periodo_ms as f32
}

/// Una fase de ida y vuelta: de 0 a 1 en la primera mitad y de 1 a 0 en la
/// segunda.
pub fn ida_y_vuelta(fase: f32) -> f32 {
    if fase < 0.5 {
        fase * 2.0
    } else {
        2.0 - fase * 2.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_que_piden_el_mismo_paso_despiertan_a_la_vez() {
        // Una ventana pide en el ms 5 y otra en el 20: las dos caen en 33.
        assert_eq!(5 + hasta_el_paso(5, 33) as u64, 33);
        assert_eq!(20 + hasta_el_paso(20, 33) as u64, 33);
        // Justo en un paso, el siguiente entero (nunca cero: seria girar).
        assert_eq!(hasta_el_paso(66, 33), 33);
        assert_eq!(hasta_el_paso(67, 33), 32);
        // Un paso de cero no divide por cero.
        assert_eq!(hasta_el_paso(10, 0), 1);
    }

    #[test]
    fn el_paso_toca_una_vez_por_paso_de_la_rejilla() {
        let mut p = Paso::default();
        assert!(p.toca(0, 33), "el primero siempre");
        assert!(!p.toca(10, 33), "otro despertar en el mismo paso, no");
        // Despierta un poco tarde (36) o justo (33): es el paso siguiente.
        assert!(p.toca(36, 33));
        assert!(!p.toca(65, 33));
        assert!(p.toca(66, 33));
        p.olvidar();
        assert!(p.toca(67, 33), "olvidado, toca");
    }

    #[test]
    fn el_ritmo_aligerado_va_un_escalon_mas_lento() {
        use RitmoDecorativo::*;
        assert_eq!(Fluido.aligerado(), Decorativo);
        assert_eq!(Decorativo.aligerado(), Ligero);
        assert_eq!(Ligero.aligerado(), Ligero);
        assert!(Fluido.paso_ms() < Decorativo.paso_ms());
        assert!(Decorativo.paso_ms() < Ligero.paso_ms());
    }

    #[test]
    fn fase_e_ida_y_vuelta() {
        assert_eq!(fase(1_000, 1_000, 1_000), 0.0);
        assert_eq!(fase(1_000, 1_250, 1_000), 0.25);
        assert_eq!(fase(1_000, 2_500, 1_000), 0.5);
        assert_eq!(fase(1_000, 900, 1_000), 0.0, "antes de empezar");
        assert_eq!(fase(0, 123, 0), 0.0);
        assert_eq!(ida_y_vuelta(0.25), 0.5);
        assert_eq!(ida_y_vuelta(0.5), 1.0);
        assert_eq!(ida_y_vuelta(0.75), 0.5);
    }

    #[test]
    fn el_reloj_comun_solo_avanza_y_escondida_no_pide_paso() {
        let a = ahora_ms();
        let b = ahora_ms();
        assert!(b >= a);
        assert_eq!(plazo_si_se_ve(33, false), None);
        let p = plazo_si_se_ve(33, true).unwrap();
        assert!((1..=33).contains(&p));
        assert!((1..=33).contains(&plazo(RitmoDecorativo::Decorativo)));
    }
}
