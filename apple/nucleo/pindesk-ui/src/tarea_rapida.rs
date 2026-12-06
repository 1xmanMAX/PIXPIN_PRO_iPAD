//! **Lo que decide la tarea del menu rapido** (Android `28ca0568`,
//! `TareaDelMenuActivity`; `bd3da91b` y `243aa85d`, 29/30-nov-2026), sin
//! ventana para probarlo: el nivel con que avisa y, con el 2 o el 3 (los que
//! llaman), **el dia y la hora** de la llamada, con los atajos «Hoy» y
//! «Mañana» y **tres ruedas que giran**: el dia (de hoy a dos meses), la
//! hora y los minutos de cinco en cinco.
//!
//! Las ruedas no estorban hasta pedirlas (tocar el dia o la hora); al
//! abrirlas, **el teclado pasa a ellas** (en el movil se esconde el teclado
//! para dejarles sitio, `243aa85d`): las flechas las giran y escribir una
//! letra vuelve a la caja. La ventana (`apps/pindesk/src/menu_rapido/tarea.rs`)
//! crece con ellas y, si no cabe en la pantalla, se desplaza.
//!
//! Todo en **hora local, en milisegundos**, como `fecha_y_hora`.

use crate::fecha_y_hora::{
    self as fy, DIAS_DE_RUEDA, Hoja, MINUTO_MS, Rueda, con_dia, dia_del, hora_propuesta, minuto,
};

/// El nivel de serie si no se elige otro (1, la tarjeta).
pub const NIVEL_DE_SERIE: u8 = 1;

/// Las tres ruedas, de izquierda a derecha.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RuedaDeTarea {
    Dia,
    Hora,
    Minuto,
}

impl RuedaDeTarea {
    pub const TODAS: [RuedaDeTarea; 3] =
        [RuedaDeTarea::Dia, RuedaDeTarea::Hora, RuedaDeTarea::Minuto];

    fn siguiente(self, adelante: bool) -> RuedaDeTarea {
        let i = Self::TODAS.iter().position(|r| *r == self).unwrap_or(0) as i32;
        Self::TODAS[(i + if adelante { 1 } else { -1 }).rem_euclid(3) as usize]
    }
}

/// **El estado de la tarea del menu**, sin ventana.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TareaRapida {
    /// 1 tarjeta, 2 llamada, 3 escalonado.
    pub nivel: u8,
    /// El dia y la hora de la llamada, en ms locales.
    pub momento: i64,
    /// Si se ven las ruedas.
    pub ruedas: bool,
    /// Si el teclado va a las ruedas (si no, a la caja de escribir).
    pub teclado_en_ruedas: bool,
    /// La rueda que giran las flechas.
    pub rueda: RuedaDeTarea,
}

impl TareaRapida {
    /// La de `nivel` (el de Ajustes) con la hora propuesta: la proxima en
    /// punto con media hora por delante.
    pub fn nueva(nivel: u8, ahora: i64) -> TareaRapida {
        TareaRapida {
            nivel: nivel.clamp(1, 3),
            momento: hora_propuesta(ahora),
            ruedas: false,
            teclado_en_ruedas: false,
            rueda: RuedaDeTarea::Hora,
        }
    }

    /// Si el nivel pide dia y hora (los que llaman: sin hora no hay a que
    /// llamar).
    pub fn necesita_hora(&self) -> bool {
        self.nivel >= 2
    }

    /// Elige el nivel. Con uno que no llama, las ruedas se recogen.
    pub fn elegir_nivel(&mut self, nivel: u8) {
        self.nivel = nivel.clamp(1, 3);
        if !self.necesita_hora() {
            self.ruedas = false;
            self.teclado_en_ruedas = false;
        }
    }

    /// **Tocar el dia o la hora**: saca las ruedas o las recoge. Al sacarlas,
    /// el teclado pasa a ellas, a la rueda tocada.
    pub fn alternar_ruedas(&mut self, rueda: RuedaDeTarea) {
        self.ruedas = !self.ruedas;
        self.teclado_en_ruedas = self.ruedas;
        if self.ruedas {
            self.rueda = rueda;
        }
    }

    /// Los dias desde hoy del dia elegido (0 hoy, 1 mañana).
    pub fn dias_desde_hoy(&self, ahora: i64) -> i64 {
        dia_del(self.momento) - dia_del(ahora)
    }

    /// El dia elegido a `dias` de hoy (de hoy a dos meses), con la misma
    /// hora.
    pub fn poner_dia(&mut self, dias: i64, ahora: i64) {
        let d = dia_del(ahora) + dias.clamp(0, DIAS_DE_RUEDA);
        self.momento = con_dia(self.momento, d);
    }

    /// La hora y el minuto elegidos.
    pub fn reloj(&self) -> (u32, u32) {
        self.hoja().reloj()
    }

    fn hoja(&self) -> Hoja {
        Hoja {
            elegido: self.momento,
            paso: fy::Paso::Hora,
            mes: fy::Mes::de(self.momento),
            rueda: Rueda::Horas,
        }
    }

    /// **Gira una rueda** `pasos` (positivo: hacia adelante). El dia no
    /// pasa de hoy ni de dos meses; las horas y los minutos dan la vuelta
    /// como en la hoja de la fecha.
    pub fn girar(&mut self, r: RuedaDeTarea, pasos: i32, ahora: i64) {
        match r {
            RuedaDeTarea::Dia => {
                let d = self.dias_desde_hoy(ahora) + i64::from(pasos);
                self.poner_dia(d, ahora);
            }
            RuedaDeTarea::Hora | RuedaDeTarea::Minuto => {
                let mut h = self.hoja();
                h.girar(
                    if r == RuedaDeTarea::Hora {
                        Rueda::Horas
                    } else {
                        Rueda::Minutos
                    },
                    pasos,
                );
                self.momento = h.elegido;
            }
        }
    }

    /// El valor de la rueda `r` `k` filas despues del elegido, o `None` si
    /// se sale (antes de hoy o despues de dos meses).
    pub fn valor(&self, r: RuedaDeTarea, k: i32, ahora: i64) -> Option<i64> {
        let mut otra = self.clone();
        if r == RuedaDeTarea::Dia {
            let d = self.dias_desde_hoy(ahora) + i64::from(k);
            if !(0..=DIAS_DE_RUEDA).contains(&d) {
                return None;
            }
        }
        otra.girar(r, k, ahora);
        Some(otra.momento)
    }

    /// Si la hora elegida ya paso (no se puede apuntar con ella).
    pub fn hora_pasada(&self, ahora: i64) -> bool {
        self.necesita_hora() && !fy::vale(self.momento, minuto(ahora) + MINUTO_MS - 1)
    }

    /// La hora con que se apunta: la elegida si el nivel llama.
    pub fn hora(&self) -> Option<i64> {
        self.necesita_hora().then_some(self.momento)
    }

    /// **Una tecla con el teclado en las ruedas**: arriba y abajo giran la
    /// rueda, izquierda y derecha pasan a la de al lado, Tab vuelve a la caja.
    /// Devuelve si era suya.
    pub fn tecla(&mut self, vk: u32, ahora: i64) -> bool {
        if !self.teclado_en_ruedas {
            return false;
        }
        match vk {
            fy::vk::ARRIBA => self.girar(self.rueda, -1, ahora),
            fy::vk::ABAJO => self.girar(self.rueda, 1, ahora),
            fy::vk::IZQUIERDA => self.rueda = self.rueda.siguiente(false),
            fy::vk::DERECHA => self.rueda = self.rueda.siguiente(true),
            fy::vk::TAB => self.teclado_en_ruedas = false,
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::fecha_y_hora::{dia_de, en, vk};

    /// El lunes 30 de noviembre de 2026 a las 9:40.
    fn ahora() -> i64 {
        en(dia_de(2026, 11, 30), 9, 40)
    }

    #[test]
    fn nace_con_su_nivel_y_la_proxima_hora_en_punto() {
        let t = TareaRapida::nueva(NIVEL_DE_SERIE, ahora());
        assert_eq!(t.nivel, 1);
        assert_eq!(t.momento, en(dia_de(2026, 11, 30), 11, 0));
        // El 1 no llama: sin dia ni hora.
        assert!(!t.necesita_hora());
        assert_eq!(t.hora(), None);
        assert_eq!(TareaRapida::nueva(9, ahora()).nivel, 3);
    }

    /// `MenuRapido2Test`: «la hora de la tarea se elige con ruedas que giran».
    #[test]
    fn las_ruedas_salen_al_tocar_la_hora_y_el_teclado_pasa_a_ellas() {
        let a = ahora();
        let mut t = TareaRapida::nueva(1, a);
        t.elegir_nivel(2);
        assert!(t.necesita_hora());
        assert!(!t.ruedas, "las ruedas no estorban hasta tocar la hora");
        t.alternar_ruedas(RuedaDeTarea::Hora);
        assert!(t.ruedas && t.teclado_en_ruedas);
        assert_eq!(t.rueda, RuedaDeTarea::Hora);
        // Un valor de una rueda: «45» en los minutos y «Mañana» en el dia.
        t.momento = en(dia_de(2026, 11, 30), 9, 40) + 60 * 60_000;
        let m45 = (1..12)
            .find_map(|k| {
                t.valor(RuedaDeTarea::Minuto, k, a)
                    .filter(|m| crate::fecha_y_hora::minuto_del_dia(*m) % 60 == 45)
            })
            .expect("el 45 esta en la rueda");
        t.momento = m45;
        assert_eq!(t.reloj(), (10, 45));
        t.poner_dia(1, a);
        assert_eq!(t.dias_desde_hoy(a), 1);
        assert_eq!(t.reloj(), (10, 45), "cambiar el dia no pierde la hora");
        // Al volver a tocar la hora se recogen.
        t.alternar_ruedas(RuedaDeTarea::Hora);
        assert!(!t.ruedas && !t.teclado_en_ruedas);
        // Con un nivel que no llama, tambien.
        t.alternar_ruedas(RuedaDeTarea::Dia);
        t.elegir_nivel(1);
        assert!(!t.ruedas && !t.teclado_en_ruedas);
    }

    #[test]
    fn las_flechas_giran_las_ruedas_y_el_dia_no_se_sale() {
        let a = ahora();
        let mut t = TareaRapida::nueva(3, a);
        // Sin las ruedas, las flechas no son suyas (son de la caja).
        assert!(!t.tecla(vk::ABAJO, a));
        t.alternar_ruedas(RuedaDeTarea::Dia);
        assert!(t.tecla(vk::ABAJO, a));
        assert_eq!(t.dias_desde_hoy(a), 1);
        // Antes de hoy no.
        assert!(t.tecla(vk::ARRIBA, a));
        assert!(t.tecla(vk::ARRIBA, a));
        assert_eq!(t.dias_desde_hoy(a), 0);
        assert_eq!(t.valor(RuedaDeTarea::Dia, -1, a), None);
        // Ni despues de dos meses.
        t.girar(RuedaDeTarea::Dia, 500, a);
        assert_eq!(t.dias_desde_hoy(a), DIAS_DE_RUEDA);
        assert_eq!(t.valor(RuedaDeTarea::Dia, 1, a), None);
        // A la derecha, la hora; y la hora da la vuelta.
        assert!(t.tecla(vk::DERECHA, a));
        assert_eq!(t.rueda, RuedaDeTarea::Hora);
        t.momento = con_dia(en(0, 23, 0), dia_del(t.momento));
        assert!(t.tecla(vk::ABAJO, a));
        assert_eq!(t.reloj(), (0, 0));
        // Los minutos, de cinco en cinco; desde los minutos, a la derecha el dia.
        assert!(t.tecla(vk::DERECHA, a));
        assert!(t.tecla(vk::ABAJO, a));
        assert_eq!(t.reloj(), (0, 5));
        assert!(t.tecla(vk::DERECHA, a));
        assert_eq!(t.rueda, RuedaDeTarea::Dia);
        // Tab vuelve a la caja.
        assert!(t.tecla(vk::TAB, a));
        assert!(!t.teclado_en_ruedas);
        assert!(!t.tecla(vk::ABAJO, a));
    }

    #[test]
    fn una_hora_pasada_se_dice() {
        let a = ahora();
        let mut t = TareaRapida::nueva(2, a);
        assert!(!t.hora_pasada(a));
        t.momento = en(dia_de(2026, 11, 30), 9, 0);
        assert!(t.hora_pasada(a));
        // La del minuto de ahora tampoco vale.
        t.momento = en(dia_de(2026, 11, 30), 9, 40);
        assert!(t.hora_pasada(a + 20_000));
        // Con el nivel 1 no importa: no lleva hora.
        t.elegir_nivel(1);
        assert!(!t.hora_pasada(a));
    }
}
