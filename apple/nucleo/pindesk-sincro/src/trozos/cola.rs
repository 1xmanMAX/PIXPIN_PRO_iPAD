//! **Que archivo mueve la siguiente ventana de trozos** (Android
//! `ColaDeTrozos.kt`, §7 de la especificacion). Lo puro, sin red.
//!
//! Dos colas: **pequenos** (< [Ajustes::grande_desde], hasta 5 activos) y
//! **grandes** (hasta 2). «A la vez» en un solo canal quiere decir
//! intercalados por ventanas. Las reglas, por orden:
//!
//! 1. **Prioridad**: cada tarea tiene la suya ([NORMAL] al entrar);
//!    [ColaDeTrozos::urgente] la sube a [ALTA] mas un contador que siempre
//!    crece: lo ultimo pedido gana. Los activos de cada cola son los de mas
//!    prioridad (a igualdad, por `orden`); los demas, en pausa.
//! 2. **Las precargas esperan**: con prioridad [BAJA] no se mueve nada
//!    mientras quede algo con mas.
//! 3. **Lo urgente, primero**: con un activo ≥ [ALTA], la ventana es suya.
//! 4. **La cola pequena va primero**; tras [Ajustes::rafaga_de_pequenos]
//!    ventanas seguidas, si hay un grande activo, le toca una.

use std::collections::HashMap;
use std::hash::Hash;

use super::Ajustes;

/// Precarga: solo se mueve cuando no queda nada con mas prioridad.
pub const BAJA: i64 = 0;
pub const NORMAL: i64 = 1 << 16;
/// Lo pedido por el usuario; [ColaDeTrozos::urgente] le suma un contador.
pub const ALTA: i64 = 1 << 20;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tarea<T> {
    pub clave: T,
    pub bytes: i64,
    pub orden: usize,
}

pub struct ColaDeTrozos<T> {
    ajustes: Ajustes,
    pendientes: Vec<Tarea<T>>,
    prioridad: HashMap<T, i64>,
    activos_pequenos: Vec<T>,
    activos_grandes: Vec<T>,
    turno_pequeno: usize,
    turno_grande: usize,
    seguidos_de_pequenos: u32,
    contador: i64,
}

impl<T: Clone + Eq + Hash> ColaDeTrozos<T> {
    pub fn nueva(ajustes: Ajustes) -> Self {
        ColaDeTrozos {
            ajustes,
            pendientes: Vec::new(),
            prioridad: HashMap::new(),
            activos_pequenos: Vec::new(),
            activos_grandes: Vec::new(),
            turno_pequeno: 0,
            turno_grande: 0,
            seguidos_de_pequenos: 0,
            contador: 0,
        }
    }

    pub fn grande(&self, t: &Tarea<T>) -> bool {
        t.bytes >= self.ajustes.grande_desde
    }

    pub fn meter(&mut self, t: Tarea<T>) {
        self.meter_con(t, NORMAL);
    }

    pub fn meter_con(&mut self, t: Tarea<T>, prioridad: i64) {
        self.prioridad.insert(t.clave.clone(), prioridad);
        if !self.pendientes.iter().any(|x| x.clave == t.clave) {
            self.pendientes.push(t);
        }
    }

    /// **Lo acaban de pedir**: pasa delante de todo, tambien de lo urgente
    /// de antes.
    pub fn urgente(&mut self, clave: &T) {
        if self.pendientes.iter().any(|x| x.clave == *clave) {
            self.contador += 1;
            self.prioridad.insert(clave.clone(), ALTA + self.contador);
        }
    }

    /// Le pone otra prioridad (p. ej. [BAJA] al salir de la pantalla).
    pub fn priorizar(&mut self, clave: &T, p: i64) {
        if self.pendientes.iter().any(|x| x.clave == *clave) {
            self.prioridad.insert(clave.clone(), p);
        }
    }

    pub fn prioridad_de(&self, clave: &T) -> Option<i64> {
        self.prioridad.get(clave).copied()
    }

    pub fn vacia(&self) -> bool {
        self.pendientes.is_empty()
    }

    /// Los que se estan moviendo ahora, segun la ultima [Self::siguiente].
    pub fn activos(&self) -> Vec<T> {
        self.activos_pequenos
            .iter()
            .chain(self.activos_grandes.iter())
            .cloned()
            .collect()
    }

    fn pri(&self, clave: &T) -> i64 {
        self.prioridad.get(clave).copied().unwrap_or(NORMAL)
    }

    /// El archivo que mueve la ventana siguiente, o `None` si no queda nada.
    pub fn siguiente(&mut self) -> Option<T> {
        if self.pendientes.is_empty() {
            self.activos_pequenos.clear();
            self.activos_grandes.clear();
            return None;
        }
        let hay_con_prioridad = self.pendientes.iter().any(|t| self.pri(&t.clave) > BAJA);
        let mut candidatos: Vec<&Tarea<T>> = self
            .pendientes
            .iter()
            .filter(|t| !hay_con_prioridad || self.pri(&t.clave) > BAJA)
            .collect();
        candidatos.sort_by(|a, b| {
            self.pri(&b.clave)
                .cmp(&self.pri(&a.clave))
                .then(a.orden.cmp(&b.orden))
        });
        let pequenos: Vec<T> = candidatos
            .iter()
            .filter(|t| !self.grande(t))
            .take(self.ajustes.pequenos_a_la_vez)
            .map(|t| t.clave.clone())
            .collect();
        let grandes: Vec<T> = candidatos
            .iter()
            .filter(|t| self.grande(t))
            .take(self.ajustes.grandes_a_la_vez)
            .map(|t| t.clave.clone())
            .collect();
        self.activos_pequenos = pequenos;
        self.activos_grandes = grandes;
        if let Some(t) = self
            .activos_pequenos
            .iter()
            .chain(self.activos_grandes.iter())
            .filter(|t| self.pri(t) >= ALTA)
            .max_by_key(|t| self.pri(t))
        {
            return Some(t.clone());
        }
        let toca_grande = !self.activos_grandes.is_empty()
            && (self.activos_pequenos.is_empty()
                || self.seguidos_de_pequenos >= self.ajustes.rafaga_de_pequenos);
        if toca_grande {
            self.seguidos_de_pequenos = 0;
            let n = self.activos_grandes.len();
            let t = self.activos_grandes[self.turno_grande % n].clone();
            self.turno_grande = (self.turno_grande + 1) % n;
            Some(t)
        } else {
            self.seguidos_de_pequenos += 1;
            let n = self.activos_pequenos.len();
            let t = self.activos_pequenos[self.turno_pequeno % n].clone();
            self.turno_pequeno = (self.turno_pequeno + 1) % n;
            Some(t)
        }
    }

    /// Ese archivo ya no mueve mas ventanas (acabo bien, mal o se deja).
    pub fn acabada(&mut self, clave: &T) {
        self.pendientes.retain(|x| x.clave != *clave);
        self.prioridad.remove(clave);
        self.activos_pequenos.retain(|x| x != clave);
        self.activos_grandes.retain(|x| x != clave);
        self.turno_pequeno = match self.activos_pequenos.len() {
            0 => 0,
            n => self.turno_pequeno % n,
        };
        self.turno_grande = match self.activos_grandes.len() {
            0 => 0,
            n => self.turno_grande % n,
        };
    }
}

/// Las pruebas de `ColaDeTrozosTest.kt`, con las mismas secuencias.
#[cfg(test)]
mod pruebas {
    use super::*;

    fn ajustes() -> Ajustes {
        Ajustes {
            trozo: 64 * 1024,
            grande_desde: 1000,
            pequenos_a_la_vez: 2,
            grandes_a_la_vez: 1,
            rafaga_de_pequenos: 3,
            ..Ajustes::default()
        }
    }

    fn t(clave: &str, bytes: i64, orden: usize) -> Tarea<String> {
        Tarea {
            clave: clave.into(),
            bytes,
            orden,
        }
    }

    fn sig(c: &mut ColaDeTrozos<String>) -> String {
        c.siguiente().unwrap()
    }

    #[test]
    fn la_cola_pequena_adelanta_a_la_grande_que_ya_iba_a_medias() {
        let mut c = ColaDeTrozos::nueva(ajustes());
        c.meter(t("video", 10_000, 0));
        assert_eq!(sig(&mut c), "video");
        assert_eq!(sig(&mut c), "video");
        c.meter(t("foto", 100, 5));
        assert_eq!(sig(&mut c), "foto");
        assert_eq!(sig(&mut c), "foto");
        c.acabada(&"foto".to_string());
        assert_eq!(sig(&mut c), "video");
    }

    #[test]
    fn lo_grande_no_se_muere_de_hambre() {
        let mut c = ColaDeTrozos::nueva(ajustes());
        c.meter(t("grande", 10_000, 0));
        c.meter(t("p1", 10, 1));
        let orden: Vec<String> = (0..8).map(|_| sig(&mut c)).collect();
        assert_eq!(
            orden,
            ["p1", "p1", "p1", "grande", "p1", "p1", "p1", "grande"]
        );
    }

    #[test]
    fn cada_cola_tiene_su_limite_de_activos_y_se_turnan_dentro() {
        let mut c = ColaDeTrozos::nueva(ajustes());
        for (k, o) in [("a", 1), ("b", 2), ("c", 3)] {
            c.meter(t(k, 10, o));
        }
        c.meter(t("G1", 5000, 0));
        c.meter(t("G2", 5000, 4));
        let primeras: Vec<String> = (0..3).map(|_| sig(&mut c)).collect();
        assert_eq!(primeras, ["a", "b", "a"]);
        let mut act = c.activos();
        act.sort();
        assert_eq!(act, ["G1", "a", "b"]);
        assert_eq!(sig(&mut c), "G1");
        c.acabada(&"a".to_string());
        let mut dos: Vec<String> = (0..2).map(|_| sig(&mut c)).collect();
        dos.sort();
        assert_eq!(dos, ["b", "c"]);
    }

    #[test]
    fn el_orden_manda_dentro_de_cada_cola_y_vacia_acaba_en_nada() {
        let mut c = ColaDeTrozos::nueva(Ajustes {
            trozo: 64 * 1024,
            grande_desde: 1000,
            pequenos_a_la_vez: 1,
            ..Ajustes::default()
        });
        c.meter(t("tarde", 10, 9));
        c.meter(t("pronto", 10, 1));
        let a = sig(&mut c);
        assert_eq!(a, "pronto");
        c.acabada(&a);
        let b = sig(&mut c);
        assert_eq!(b, "tarde");
        c.acabada(&b);
        assert!(c.vacia());
        assert!(c.siguiente().is_none());
    }

    #[test]
    fn lo_ultimo_pedido_gana_a_lo_urgente_de_antes_y_a_la_cola_pequena() {
        let mut c = ColaDeTrozos::nueva(ajustes());
        c.meter(t("p", 10, 0));
        c.meter(t("g1", 5000, 1));
        c.meter(t("g2", 5000, 2));
        assert_eq!(sig(&mut c), "p");
        c.urgente(&"g2".to_string());
        c.urgente(&"g1".to_string());
        assert_eq!(sig(&mut c), "g1");
        assert_eq!(sig(&mut c), "g1");
        c.acabada(&"g1".to_string());
        assert_eq!(sig(&mut c), "g2");
        c.acabada(&"g2".to_string());
        assert_eq!(sig(&mut c), "p");
    }

    #[test]
    fn las_precargas_se_pausan_mientras_quede_algo_con_prioridad() {
        let mut c = ColaDeTrozos::nueva(ajustes());
        c.meter_con(t("precarga", 10, 0), BAJA);
        assert_eq!(sig(&mut c), "precarga");
        c.meter(t("visible", 10, 9));
        assert_eq!(sig(&mut c), "visible");
        assert_eq!(sig(&mut c), "visible");
        assert_eq!(c.activos(), ["visible"]);
        c.acabada(&"visible".to_string());
        assert_eq!(sig(&mut c), "precarga");
    }

    #[test]
    fn los_bytes_en_vuelo_deciden_cuantos_trozos_van_en_cada_ida() {
        assert_eq!(Ajustes::default().ventana(), 32);
        let a = Ajustes {
            trozo: 64 * 1024,
            bytes_en_vuelo: 8 << 20,
            ..Ajustes::default()
        };
        assert_eq!(a.ventana(), 64);
        let b = Ajustes {
            trozo: 1 << 20,
            bytes_en_vuelo: 1 << 20,
            ..Ajustes::default()
        };
        assert_eq!(b.ventana(), 1);
        assert_eq!(Ajustes::default().pequenos_a_la_vez, 5);
        assert_eq!(Ajustes::default().grandes_a_la_vez, 2);
    }

    #[test]
    fn la_ventana_crece_con_red_rapida_y_se_queda_en_lo_de_antes_con_lenta() {
        use std::time::Duration;
        let tope = Ajustes::default();
        let mut a = tope.de_entrada();
        let mut van = vec![a.ventana()];
        for _ in 0..5 {
            a.tras_una_ventana(&tope, Duration::from_millis(80));
            van.push(a.ventana());
        }
        assert_eq!(van, [4, 8, 16, 32, 32, 32]);
        a.tras_una_ventana(&tope, Duration::from_secs(1));
        assert_eq!(a.ventana(), 32, "ni corta ni larga: igual");
        for _ in 0..5 {
            a.tras_una_ventana(&tope, Duration::from_secs(4));
        }
        assert_eq!(a.ventana(), 4);
        // Con un tope menor que la entrada (las pruebas), manda el tope.
        let poco = Ajustes {
            bytes_en_vuelo: 1 << 20,
            ..tope
        };
        let mut a = poco.de_entrada();
        assert_eq!(a.ventana(), 2);
        a.tras_una_ventana(&poco, Duration::ZERO);
        a.tras_una_ventana(&poco, Duration::from_secs(9));
        assert_eq!(a.ventana(), 2);
    }
}
