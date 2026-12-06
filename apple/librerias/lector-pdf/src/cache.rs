//! **Una caché LRU con tope de memoria**: guarda objetos ya leídos hasta un número de bytes (aproximado) y, al
//! pasarse, suelta los que hace más que no se usan. Clave `u32` (el número de objeto).

use std::collections::{BTreeMap, HashMap};

pub struct Lru<V> {
    mapa: HashMap<u32, (V, usize, u64)>,
    orden: BTreeMap<u64, u32>,
    reloj: u64,
    usado: usize,
    tope: usize,
}

impl<V: Clone> Lru<V> {
    pub fn new(tope: usize) -> Self {
        Lru { mapa: HashMap::new(), orden: BTreeMap::new(), reloj: 0, usado: 0, tope }
    }

    pub fn get(&mut self, k: u32) -> Option<V> {
        self.reloj += 1;
        let reloj = self.reloj;
        let e = self.mapa.get_mut(&k)?;
        self.orden.remove(&e.2);
        e.2 = reloj;
        self.orden.insert(reloj, k);
        Some(e.0.clone())
    }

    pub fn put(&mut self, k: u32, v: V, tam: usize) {
        if tam > self.tope {
            return; // más grande que la caché entera: no se guarda
        }
        self.reloj += 1;
        if let Some(viejo) = self.mapa.insert(k, (v, tam, self.reloj)) {
            self.orden.remove(&viejo.2);
            self.usado -= viejo.1;
        }
        self.orden.insert(self.reloj, k);
        self.usado += tam;
        while self.usado > self.tope {
            let Some((&t, &kk)) = self.orden.iter().next() else { break };
            self.orden.remove(&t);
            if let Some(e) = self.mapa.remove(&kk) {
                self.usado -= e.1;
            }
        }
    }

    pub fn usado(&self) -> usize {
        self.usado
    }

    pub fn len(&self) -> usize {
        self.mapa.len()
    }

    pub fn is_empty(&self) -> bool {
        self.mapa.is_empty()
    }

    pub fn vaciar(&mut self) {
        self.mapa.clear();
        self.orden.clear();
        self.usado = 0;
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn suelta_lo_viejo() {
        let mut c = Lru::new(100);
        c.put(1, "a", 40);
        c.put(2, "b", 40);
        assert_eq!(c.get(1), Some("a"));
        c.put(3, "c", 40); // se pasa: sale el 2, que es el más viejo
        assert_eq!(c.get(2), None);
        assert_eq!(c.get(1), Some("a"));
        assert_eq!(c.get(3), Some("c"));
        assert!(c.usado() <= 100);
        c.put(4, "d", 1000);
        assert_eq!(c.get(4), None);
    }
}
