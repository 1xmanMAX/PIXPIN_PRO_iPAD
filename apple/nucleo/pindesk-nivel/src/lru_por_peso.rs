//! **Una cache con tope de peso que suelta lo mas viejo** (9-nov-2026).
//!
//! [`crate::CachePorPeso`] se vacia entera al pasarse del tope: vale para el
//! grafito, que se vuelve a subir en un fotograma, pero no para lo que cuesta
//! rehacer (las disposiciones de texto, los mapas de las vistas del chat):
//! vaciarlo todo al llenarse es rehacer de golpe lo que se ve, justo el
//! tiron que la cache tenia que evitar. Aqui cada entrada recuerda el
//! fotograma en que se uso por ultima vez y, pasado el tope, se suelta lo
//! que hace mas que no se usa, hasta quedar un octavo por debajo (asi no se
//! ordena en cada entrada nueva). Lo usado en este fotograma o en el anterior
//! no se suelta nunca: es lo que se ve, y soltarlo seria rehacerlo enseguida.
//!
//! Sin saber de que guarda, para probarla en Linux; los fotogramas los
//! cuenta quien la usa (`ahora`).

use std::collections::HashMap;
use std::hash::Hash;

/// Una entrada: el valor, lo que pesa y el ultimo fotograma en que se uso.
#[derive(Debug)]
struct Entrada<V> {
    valor: V,
    peso: usize,
    usado: u64,
}

/// Valores por clave con tope de peso y desalojo del menos usado.
#[derive(Debug)]
pub struct LruPorPeso<K, V> {
    mapa: HashMap<K, Entrada<V>>,
    peso: usize,
    tope: usize,
}

impl<K: Eq + Hash + Clone, V> LruPorPeso<K, V> {
    pub fn nueva(tope: usize) -> Self {
        Self {
            mapa: HashMap::new(),
            peso: 0,
            tope,
        }
    }

    pub fn tope(&self) -> usize {
        self.tope
    }

    /// El valor de `clave`, sin contarlo como usado.
    pub fn get(&self, clave: &K) -> Option<&V> {
        self.mapa.get(clave).map(|e| &e.valor)
    }

    /// El valor de `clave`, apuntado como usado en el fotograma `ahora`.
    pub fn usar(&mut self, clave: &K, ahora: u64) -> Option<&mut V> {
        self.mapa.get_mut(clave).map(|e| {
            e.usado = e.usado.max(ahora);
            &mut e.valor
        })
    }

    /// Cuando se uso `clave` por ultima vez.
    pub fn usado(&self, clave: &K) -> Option<u64> {
        self.mapa.get(clave).map(|e| e.usado)
    }

    /// Guarda `valor` (que pesa `peso`) en `clave`, usado en `ahora`,
    /// cambiando el que hubiera. Si con el se pasa del tope, antes se suelta
    /// lo que hace mas que no se usa (nunca lo de `ahora` ni lo del
    /// fotograma anterior). Devuelve lo soltado, por si quien llama tiene que
    /// saberlo. Lo que no cabe ni soltando todo lo viejo se guarda igual: es
    /// lo que se esta pintando.
    pub fn meter(&mut self, clave: K, valor: V, peso: usize, ahora: u64) -> Vec<(K, V)> {
        self.quitar(&clave);
        let soltado = if self.peso + peso > self.tope {
            self.soltar_viejos(self.tope.saturating_sub(peso), ahora)
        } else {
            Vec::new()
        };
        self.peso += peso;
        self.mapa.insert(
            clave,
            Entrada {
                valor,
                peso,
                usado: ahora,
            },
        );
        soltado
    }

    /// Cambia lo que pesa `clave` (un valor que crecio o encogio dentro).
    pub fn pesar(&mut self, clave: &K, peso: usize) {
        if let Some(e) = self.mapa.get_mut(clave) {
            self.peso = self.peso - e.peso + peso;
            e.peso = peso;
        }
    }

    /// Suelta lo menos usado hasta que lo guardado pese `hasta` menos un
    /// octavo del tope, sin tocar lo usado en `ahora` ni en el anterior.
    fn soltar_viejos(&mut self, hasta: usize, ahora: u64) -> Vec<(K, V)> {
        let objetivo = hasta.saturating_sub(self.tope / 8);
        let mut viejos: Vec<(u64, K)> = self
            .mapa
            .iter()
            .filter(|(_, e)| e.usado.saturating_add(1) < ahora)
            .map(|(k, e)| (e.usado, k.clone()))
            .collect();
        viejos.sort_unstable_by_key(|(usado, _)| *usado);
        let mut soltado = Vec::new();
        for (_, k) in viejos {
            if self.peso <= objetivo {
                break;
            }
            if let Some(e) = self.mapa.remove(&k) {
                self.peso -= e.peso;
                soltado.push((k, e.valor));
            }
        }
        soltado
    }

    /// Saca `clave`. Devuelve su valor si estaba.
    pub fn quitar(&mut self, clave: &K) -> Option<V> {
        let e = self.mapa.remove(clave)?;
        self.peso -= e.peso;
        Some(e.valor)
    }

    pub fn vaciar(&mut self) {
        self.mapa.clear();
        self.peso = 0;
    }

    /// **Suelta todo lo que no se uso en `ahora` ni en el anterior**: a
    /// Windows le falta memoria ([`crate::presion`]). Lo que se ve se queda
    /// (soltarlo seria rehacerlo en el fotograma siguiente). Devuelve
    /// cuantos solto.
    pub fn aligerar(&mut self, ahora: u64) -> usize {
        let antes = self.mapa.len();
        self.mapa.retain(|_, e| e.usado.saturating_add(1) >= ahora);
        self.peso = self.mapa.values().map(|e| e.peso).sum();
        antes - self.mapa.len()
    }

    /// **A la mitad** (3-dic-2026, falta memoria con PinDesk delante,
    /// [`crate::presion::Recorte::Mitad`]): se suelta lo menos usado hasta
    /// pesar la mitad de lo que pesaba, sin tocar lo usado en `ahora` ni en
    /// el anterior. Devuelve cuantos solto.
    pub fn a_la_mitad(&mut self, ahora: u64) -> usize {
        let objetivo = self.peso / 2;
        let mut viejos: Vec<(u64, K)> = self
            .mapa
            .iter()
            .filter(|(_, e)| e.usado.saturating_add(1) < ahora)
            .map(|(k, e)| (e.usado, k.clone()))
            .collect();
        viejos.sort_unstable_by_key(|(usado, _)| *usado);
        let mut soltados = 0;
        for (_, k) in viejos {
            if self.peso <= objetivo {
                break;
            }
            if self.quitar(&k).is_some() {
                soltados += 1;
            }
        }
        soltados
    }

    /// Lo que pesa todo lo guardado.
    pub fn peso(&self) -> usize {
        self.peso
    }

    pub fn cuantos(&self) -> usize {
        self.mapa.len()
    }

    /// Todos los valores, para cambiarles algo que no es su peso.
    pub fn valores_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.mapa.values_mut().map(|e| &mut e.valor)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn aligerar_suelta_lo_viejo_y_deja_lo_que_se_ve() {
        let mut c = LruPorPeso::nueva(1_000);
        for i in 0..10u64 {
            c.meter(i, i, 10, i);
        }
        // En el fotograma 9 se ve lo del 8 y el 9.
        assert_eq!(c.aligerar(9), 8);
        assert_eq!(c.cuantos(), 2);
        assert_eq!(c.peso(), 20);
        assert!(c.get(&8).is_some() && c.get(&9).is_some());
        // Caso negativo: lo que se uso ahora no se va aunque sea lo unico.
        assert_eq!(c.aligerar(9), 0);
        assert_eq!(c.peso(), 20);
    }

    #[test]
    fn a_la_mitad_se_queda_lo_mas_reciente_y_lo_que_se_ve() {
        let mut c = LruPorPeso::nueva(1_000);
        for i in 0..10u64 {
            c.meter(i, i, 10, i);
        }
        // La mas vieja se vuelve a usar: pasa a ser de las recientes.
        c.usar(&0, 9);
        assert_eq!(c.a_la_mitad(9), 5);
        assert_eq!(c.peso(), 50);
        assert!(c.get(&0).is_some(), "la recien usada sigue");
        assert!(
            c.get(&1).is_none() && c.get(&2).is_none(),
            "las viejas se van"
        );
        assert!(c.get(&8).is_some() && c.get(&9).is_some());
        // Caso negativo: lo que se ve no se suelta aunque no llegue a la
        // mitad.
        let mut d = LruPorPeso::nueva(1_000);
        d.meter(1u64, 1u64, 10, 5);
        d.meter(2, 2, 10, 5);
        assert_eq!(d.a_la_mitad(5), 0);
        assert_eq!(d.peso(), 20);
    }

    #[test]
    fn pasado_el_tope_se_suelta_lo_mas_viejo_y_no_todo() {
        let mut c = LruPorPeso::nueva(100);
        // Diez de 10, cada uno en su fotograma: justo el tope.
        for i in 0..10u64 {
            assert!(c.meter(i, i, 10, i).is_empty());
        }
        assert_eq!(c.peso(), 100);
        // Uno mas en el fotograma 20: se van los mas viejos, no todos.
        let fuera: Vec<u64> = c
            .meter(99, 99, 10, 20)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(fuera, vec![0, 1, 2], "hasta un octavo por debajo del tope");
        assert_eq!(c.cuantos(), 8);
        assert!(c.peso() <= 100);
        assert!(c.get(&9).is_some() && c.get(&99).is_some());
    }

    #[test]
    fn lo_usado_hace_poco_no_se_suelta() {
        let mut c = LruPorPeso::nueva(30);
        c.meter(1u32, "a", 10, 1);
        c.meter(2u32, "b", 10, 2);
        c.meter(3u32, "c", 10, 3);
        // El 1 se vuelve a usar ahora: el viejo pasa a ser el 2.
        assert!(c.usar(&1, 10).is_some());
        let fuera: Vec<u32> = c
            .meter(4, "d", 10, 10)
            .into_iter()
            .map(|(k, _)| k)
            .collect();
        assert_eq!(fuera, vec![2, 3]);
        assert!(c.get(&1).is_some(), "se uso en este fotograma");
    }

    #[test]
    fn lo_de_este_fotograma_y_el_anterior_se_queda_aunque_no_quepa() {
        let mut c = LruPorPeso::nueva(20);
        c.meter(1u8, (), 10, 5);
        c.meter(2u8, (), 10, 6);
        // Todo es de ahora o de antes de ahora: crece por encima del tope en
        // vez de soltar lo que se ve.
        assert!(c.meter(3u8, (), 10, 6).is_empty());
        assert_eq!(c.peso(), 30);
        assert_eq!(c.cuantos(), 3);
        // Dos fotogramas despues ya no se ven, y se sueltan.
        let fuera = c.meter(4u8, (), 10, 9);
        assert_eq!(fuera.len(), 3);
        assert_eq!(c.peso(), 10);
    }

    #[test]
    fn cambiar_un_valor_o_su_peso_no_lo_cuenta_dos_veces() {
        let mut c = LruPorPeso::nueva(1000);
        c.meter(7u64, 1, 100, 1);
        c.meter(7u64, 2, 250, 2);
        assert_eq!(c.peso(), 250);
        assert_eq!(c.get(&7), Some(&2));
        c.pesar(&7, 40);
        assert_eq!(c.peso(), 40);
        assert_eq!(c.quitar(&7), Some(2));
        assert_eq!(c.quitar(&7), None, "ya no estaba");
        assert_eq!((c.peso(), c.cuantos()), (0, 0));
    }

    #[test]
    fn usar_no_atrasa_el_ultimo_uso() {
        let mut c = LruPorPeso::nueva(10);
        c.meter(1u8, (), 1, 8);
        c.usar(&1, 3);
        assert_eq!(c.usado(&1), Some(8));
        c.vaciar();
        assert_eq!(c.usado(&1), None);
    }
}
