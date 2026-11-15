//! **Una cache con tope de peso** (9-nov-2026), sin saber de que guarda.
//!
//! Es la regla de los bitmaps de grafito (`pindesk_render::CacheGrafito`):
//! cada cosa pesa lo que pesa, y pasado el tope se vacia entera —lo que siga
//! a la vista vuelve en el siguiente pintado—. Aparte para probarla en Linux:
//! los pines la comparten (una para todos, con un solo tope) y lo que hay
//! que asegurar es que el peso cuenta lo de todos y que lo de un pin que se
//! va o se esconde sale de la cuenta.

use std::collections::HashMap;
use std::hash::Hash;

/// Valores por clave, con lo que pesa cada uno y el total.
#[derive(Debug)]
pub struct CachePorPeso<K, V> {
    mapa: HashMap<K, (V, usize)>,
    peso: usize,
}

impl<K, V> Default for CachePorPeso<K, V> {
    fn default() -> Self {
        Self {
            mapa: HashMap::new(),
            peso: 0,
        }
    }
}

impl<K: Eq + Hash, V> CachePorPeso<K, V> {
    pub fn nueva() -> Self {
        Self::default()
    }

    pub fn get(&self, clave: &K) -> Option<&V> {
        self.mapa.get(clave).map(|(v, _)| v)
    }

    /// Guarda `valor` (que pesa `peso`) en `clave`, cambiando el que hubiera.
    /// Si con el se pasara de `tope`, antes se vacia entera. Devuelve si la
    /// vacio. Un valor que solo ya pasa del tope se guarda igual: es lo que
    /// se esta pintando, y no guardarlo seria subirlo en cada fotograma.
    pub fn meter(&mut self, clave: K, valor: V, peso: usize, tope: usize) -> bool {
        self.quitar(&clave);
        let vaciada = self.peso + peso > tope;
        if vaciada {
            self.vaciar();
        }
        self.peso += peso;
        self.mapa.insert(clave, (valor, peso));
        vaciada
    }

    /// Saca `clave`. Devuelve si estaba.
    pub fn quitar(&mut self, clave: &K) -> bool {
        match self.mapa.remove(clave) {
            Some((_, peso)) => {
                self.peso -= peso;
                true
            }
            None => false,
        }
    }

    pub fn vaciar(&mut self) {
        self.mapa.clear();
        self.peso = 0;
    }

    /// Lo que pesa todo lo guardado.
    pub fn peso(&self) -> usize {
        self.peso
    }

    pub fn cuantos(&self) -> usize {
        self.mapa.len()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const MB: usize = 1024 * 1024;

    #[test]
    fn el_tope_cuenta_lo_de_todos_los_que_la_comparten() {
        // Dos pines con un mapa de 20 MB cada uno, en una cache de 32 MB: el
        // segundo no cabe con el primero, y la cache se vacia en vez de
        // crecer a 40 (con una cache por pin eran 32 MB CADA UNO).
        let mut c = CachePorPeso::nueva();
        assert!(!c.meter(1u64, "pin a", 20 * MB, 32 * MB));
        assert!(c.meter(2u64, "pin b", 20 * MB, 32 * MB));
        assert_eq!(c.peso(), 20 * MB);
        assert_eq!(c.cuantos(), 1);
        assert_eq!(c.get(&2), Some(&"pin b"));
        assert_eq!(c.get(&1), None, "el otro vuelve cuando se pinte");
        // Lo que cabe se queda junto.
        assert!(!c.meter(3u64, "pin a", 10 * MB, 32 * MB));
        assert_eq!(c.peso(), 30 * MB);
        assert_eq!(c.cuantos(), 2);
    }

    #[test]
    fn cambiar_un_valor_no_lo_cuenta_dos_veces() {
        let mut c = CachePorPeso::nueva();
        c.meter(7u64, 1, 10 * MB, 32 * MB);
        // El mismo trazo, cambiado: pesa lo nuevo, no lo nuevo mas lo viejo.
        assert!(!c.meter(7u64, 2, 25 * MB, 32 * MB));
        assert_eq!(c.peso(), 25 * MB);
        assert_eq!(c.get(&7), Some(&2));
    }

    #[test]
    fn lo_de_un_pin_que_se_va_sale_de_la_cuenta() {
        let mut c = CachePorPeso::nueva();
        c.meter(1u64, (), 8 * MB, 32 * MB);
        c.meter(2u64, (), 8 * MB, 32 * MB);
        assert!(c.quitar(&1));
        assert!(!c.quitar(&1), "ya no estaba");
        assert_eq!(c.peso(), 8 * MB);
        c.vaciar();
        assert_eq!((c.peso(), c.cuantos()), (0, 0));
    }

    #[test]
    fn lo_que_solo_ya_pasa_del_tope_se_guarda_igual() {
        let mut c = CachePorPeso::nueva();
        c.meter(1u64, (), MB, 4 * MB);
        assert!(c.meter(2u64, (), 9 * MB, 4 * MB));
        assert_eq!(c.cuantos(), 1);
        assert_eq!(c.peso(), 9 * MB);
    }
}
