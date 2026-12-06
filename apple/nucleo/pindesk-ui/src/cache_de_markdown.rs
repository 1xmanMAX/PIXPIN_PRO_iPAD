//! **Lo ya analizado del Markdown del chat, guardado** (Android e13e68c8,
//! `CacheDeMarkdown.kt`, 3-dic-2026, el usuario: «mas fluidez en el chat,
//! como Telegram»).
//!
//! Cada burbuja con formato (una nota rica, una respuesta del asistente) se
//! analizaba cada vez que se volvia a medir: al cambiar el ancho de la
//! ventana —en cada paso de arrastrar su borde—, la escala o la busqueda, el
//! chat entero se volvia a partir en bloques. Aqui se guarda lo analizado
//! **por el id del mensaje y una huella de su texto**: editar un mensaje
//! cambia su texto, y con el la llave, asi que lo viejo no se vuelve a ver
//! nunca (se cae solo por la cola). El ancho, la escala o el tema no entran
//! en la llave porque el analisis no depende de ellos: eso se decide al
//! medir y al pintar.
//!
//! Es una LRU **por peso** —los bytes del texto mas un fijo por entrada—,
//! no por numero: cien notas de una linea no pesan lo que una de diez
//! paginas. Las cuentas las lleva [`crate::cupo::Cupo`], el mismo de las
//! vistas previas del chat.

use crate::cupo::Cupo;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// Lo mas que se guarda, en «bytes» del texto analizado (unos pocos MB ya
/// analizados, como en el movil).
pub const PESO_MAXIMO: usize = 400_000;

/// Lo que cuenta cada entrada aparte de su texto: los bloques, las listas.
pub const PESO_FIJO: usize = 256;

/// La llave: el id del mensaje, la huella de su texto y lo que mide (con
/// la huella sola, dos textos distintos del mismo mensaje casi nunca
/// chocan; con lo que miden, todavia menos).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Llave {
    id: String,
    huella: u64,
    largo: usize,
}

/// La huella de un texto: la misma en cada ejecucion (`DefaultHasher::new`
/// no lleva semilla al azar).
pub fn huella(texto: &str) -> u64 {
    let mut h = std::hash::DefaultHasher::new();
    texto.hash(&mut h);
    h.finish()
}

/// Lo analizado de cada mensaje, por su id y su texto.
#[derive(Debug)]
pub struct CacheDeMarkdown<V> {
    cupo: Cupo<Llave>,
    valores: HashMap<Llave, V>,
    tope: usize,
    /// Cuantas veces se encontro ya hecho y cuantas hubo que analizar.
    pub aciertos: u64,
    pub fallos: u64,
}

impl<V: Clone> CacheDeMarkdown<V> {
    /// Una cache de `tope` bytes de texto.
    pub fn nueva(tope: usize) -> Self {
        Self {
            cupo: Cupo::nuevo(tope),
            valores: HashMap::new(),
            tope,
            aciertos: 0,
            fallos: 0,
        }
    }

    /// Lo analizado de `texto` (el del mensaje `id`), de la cache o
    /// calculandolo con `calcular`, que se guarda para la proxima vez.
    pub fn obtener(&mut self, id: &str, texto: &str, calcular: impl FnOnce(&str) -> V) -> V {
        let llave = Llave {
            id: id.to_string(),
            huella: huella(texto),
            largo: texto.len(),
        };
        // Cada consulta es un «fotograma» del cupo: lo ultimo usado es lo
        // ultimo que se suelta.
        self.cupo.nuevo_fotograma();
        if let Some(v) = self.valores.get(&llave) {
            self.aciertos += 1;
            self.cupo.usar(&llave);
            return v.clone();
        }
        self.fallos += 1;
        let valor = calcular(texto);
        let peso = texto.len() + PESO_FIJO;
        // Un texto que no cabe ni solo no se guarda: echaria todo lo demas
        // para nada.
        if peso <= self.tope {
            self.valores.insert(llave.clone(), valor.clone());
            for fuera in self.cupo.meter(llave, peso) {
                self.valores.remove(&fuera);
            }
        }
        valor
    }

    /// Si `texto` del mensaje `id` ya esta analizado, sin tocar su puesto en
    /// la cola ni las cuentas.
    pub fn contiene(&self, id: &str, texto: &str) -> bool {
        self.valores.contains_key(&Llave {
            id: id.to_string(),
            huella: huella(texto),
            largo: texto.len(),
        })
    }

    /// Lo tira todo (lo pide quien lleva la memoria).
    pub fn vaciar(&mut self) {
        self.cupo = Cupo::nuevo(self.tope);
        self.valores.clear();
    }

    /// Lo que pesa ahora lo guardado (ver [`PESO_FIJO`]).
    pub fn peso(&self) -> usize {
        self.cupo.usado()
    }

    /// Cuantos analisis hay guardados.
    pub fn cuantos(&self) -> usize {
        self.valores.len()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn el_mismo_texto_se_analiza_una_sola_vez() {
        let mut c = CacheDeMarkdown::nueva(PESO_MAXIMO);
        let veces = Cell::new(0);
        let analizar = |t: &str| {
            veces.set(veces.get() + 1);
            t.len()
        };
        assert_eq!(c.obtener("m1", "**hola**", analizar), 8);
        assert_eq!(c.obtener("m1", "**hola**", analizar), 8);
        assert_eq!(veces.get(), 1, "la segunda vez sale de la cache");
        assert_eq!((c.aciertos, c.fallos), (1, 1));
        assert!(c.contiene("m1", "**hola**"));
    }

    #[test]
    fn editar_el_mensaje_cambia_la_llave() {
        let mut c = CacheDeMarkdown::nueva(PESO_MAXIMO);
        c.obtener("m1", "antes", |t| t.to_string());
        assert_eq!(c.obtener("m1", "despues", |t| t.to_string()), "despues");
        assert_eq!(c.fallos, 2, "otro texto, otro analisis");
        // Y el mismo texto en otro mensaje es otra entrada (caso negativo:
        // no se mezclan mensajes).
        assert!(!c.contiene("m2", "antes"));
    }

    #[test]
    fn por_peso_se_suelta_lo_que_hace_mas_que_no_se_usa() {
        // Tres textos de 100 con su fijo no caben en 2 * (100 + fijo).
        let tope = 2 * (100 + PESO_FIJO);
        let mut c = CacheDeMarkdown::nueva(tope);
        let (a, b, d) = ("a".repeat(100), "b".repeat(100), "d".repeat(100));
        c.obtener("a", &a, |_| 1);
        c.obtener("b", &b, |_| 2);
        // Se vuelve a usar «a»: la mas vieja pasa a ser «b».
        c.obtener("a", &a, |_| 1);
        c.obtener("d", &d, |_| 3);
        assert!(c.contiene("a", &a));
        assert!(!c.contiene("b", &b), "la menos usada se va");
        assert!(c.contiene("d", &d));
        assert!(c.peso() <= tope);
        assert_eq!(c.cuantos(), 2);
    }

    #[test]
    fn un_texto_que_no_cabe_solo_no_echa_lo_demas() {
        let mut c = CacheDeMarkdown::nueva(1000);
        c.obtener("a", "corto", |_| 1);
        let largo = "x".repeat(2000);
        assert_eq!(c.obtener("b", &largo, |_| 2), 2, "se analiza igual");
        assert!(!c.contiene("b", &largo));
        assert!(c.contiene("a", "corto"));
    }

    #[test]
    fn vaciar_lo_tira_todo() {
        let mut c = CacheDeMarkdown::nueva(PESO_MAXIMO);
        c.obtener("a", "uno", |_| 1);
        c.vaciar();
        assert_eq!((c.cuantos(), c.peso()), (0, 0));
        assert!(!c.contiene("a", "uno"));
    }

    #[test]
    fn la_huella_no_cambia_entre_ejecuciones() {
        assert_eq!(huella("hola"), huella("hola"));
        assert_ne!(huella("hola"), huella("hola "));
    }
}
