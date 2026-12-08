//! **Si se ven las ventanitas de las listas de los visores** (Android
//! e91d9387, 5-dic-2026, `ListasDelVisor`): la de los marcos
//! ([`crate::lista_de_marcos`]) y la de los marcadores (la de debajo de la
//! tira de emoticonos, [`crate::riel_marcas`]). Las ensena y esconde **el
//! ojito** del final de su fila.
//!
//! **Una sola vez para toda la aplicacion**, cada lista la suya: la interfaz
//! de los visores es la misma en todos, asi que esconder la lista en el PDF
//! la deja escondida tambien en el Word, la hoja de calculo o el plano, y al
//! volver a abrir cualquier documento sigue como se dejo. De fabrica, a la
//! vista.
//!
//! Aqui solo se lleva la cuenta; la app la guarda en `estado.toml`
//! (`listas_ocultas`, lo que el programa recuerda solo): al arrancar llama a
//! [`iniciar`] con lo guardado y con que guardarlo. Sin eso (las pruebas,
//! un ejemplo) se recuerda solo mientras dure el proceso.

use std::sync::Mutex;

/// Las listas de los visores que llevan ojito.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lista {
    /// La ventanita de los marcos, encima de sus fichas 1, 2, 3…
    Marcos,
    /// La lista de los marcadores, junto a la tira de emoticonos.
    Marcadores,
}

impl Lista {
    /// Su nombre en `estado.toml` (el del movil: `ver_marcos`…).
    pub fn clave(self) -> &'static str {
        match self {
            Lista::Marcos => "marcos",
            Lista::Marcadores => "marcadores",
        }
    }

    /// La clave del rotulo del ojito: lo que hara pulsarlo (con la lista a
    /// la vista, esconderla; escondida, ensenarla).
    pub fn rotulo(self, se_ve: bool) -> &'static str {
        match (self, se_ve) {
            (Lista::Marcos, true) => "lista-ocultar-marcos",
            (Lista::Marcos, false) => "lista-mostrar-marcos",
            (Lista::Marcadores, true) => "lista-ocultar-marcadores",
            (Lista::Marcadores, false) => "lista-mostrar-marcadores",
        }
    }
}

/// Con que se guardan las escondidas (la app: en `estado.toml`).
pub type Guardar = fn(&[String]);

/// **Lo recordado**: que listas estan escondidas y con que se guardan.
#[derive(Debug, Clone, Default)]
pub struct Recordadas {
    ocultas: Vec<String>,
    guardar: Option<Guardar>,
}

impl Recordadas {
    /// Las escondidas que se guardaron, y con que guardar lo que cambie.
    pub fn de(ocultas: Vec<String>, guardar: Option<Guardar>) -> Recordadas {
        Recordadas { ocultas, guardar }
    }

    /// Si la lista se ve.
    pub fn se_ve(&self, l: Lista) -> bool {
        !self.ocultas.iter().any(|c| c == l.clave())
    }

    /// Las escondidas, en el orden en que se escondieron.
    pub fn ocultas(&self) -> &[String] {
        &self.ocultas
    }

    /// La ensena (`si`) o la esconde y, si cambio, lo guarda. Devuelve si
    /// cambio.
    pub fn poner(&mut self, l: Lista, si: bool) -> bool {
        if self.se_ve(l) == si {
            return false;
        }
        if si {
            self.ocultas.retain(|c| c != l.clave());
        } else {
            self.ocultas.push(l.clave().to_string());
        }
        if let Some(g) = self.guardar {
            g(&self.ocultas);
        }
        true
    }

    /// El ojito: la cambia y dice como queda.
    pub fn alternar(&mut self, l: Lista) -> bool {
        let ahora = !self.se_ve(l);
        self.poner(l, ahora);
        ahora
    }
}

static RECORDADAS: Mutex<Option<Recordadas>> = Mutex::new(None);

fn con<R>(f: impl FnOnce(&mut Recordadas) -> R) -> R {
    let mut g = RECORDADAS.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Recordadas::default))
}

/// **Al arrancar**: las escondidas que se guardaron y con que guardar lo
/// que cambie.
pub fn iniciar(ocultas: Vec<String>, guardar: Guardar) {
    con(|g| *g = Recordadas::de(ocultas, Some(guardar)));
}

/// Si la lista `l` se ve, en toda la aplicacion.
pub fn se_ve(l: Lista) -> bool {
    con(|g| g.se_ve(l))
}

/// **El ojito de la lista `l`**: la ensena o la esconde en todos los
/// visores y lo recuerda. Devuelve como queda.
pub fn alternar(l: Lista) -> bool {
    con(|g| g.alternar(l))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn de_fabrica_se_ven_y_cada_lista_la_suya() {
        let mut r = Recordadas::default();
        assert!(r.se_ve(Lista::Marcos) && r.se_ve(Lista::Marcadores));
        assert!(!r.alternar(Lista::Marcos));
        assert!(!r.se_ve(Lista::Marcos));
        assert!(r.se_ve(Lista::Marcadores), "la de los marcadores no cambia");
        assert!(r.alternar(Lista::Marcos));
        assert!(r.se_ve(Lista::Marcos));
        assert!(r.ocultas().is_empty());
    }

    static GUARDADAS: AtomicUsize = AtomicUsize::new(0);
    fn guardar(ocultas: &[String]) {
        GUARDADAS.store(ocultas.len() + 10, Ordering::SeqCst);
    }

    /// `elOjitoDeLosMarcosEnseñaYEscondeLaListaYSeRecuerda`: lo que cambia
    /// se guarda, y al volver a abrir sigue como se dejo.
    #[test]
    fn el_ojito_se_guarda_y_vuelve_como_se_dejo() {
        let mut r = Recordadas::de(Vec::new(), Some(guardar));
        r.alternar(Lista::Marcadores);
        assert_eq!(GUARDADAS.load(Ordering::SeqCst), 11, "se guarda");
        // Ponerla como ya estaba no vuelve a guardar.
        GUARDADAS.store(0, Ordering::SeqCst);
        assert!(!r.poner(Lista::Marcadores, false));
        assert_eq!(GUARDADAS.load(Ordering::SeqCst), 0);
        let otra = Recordadas::de(r.ocultas().to_vec(), None);
        assert!(!otra.se_ve(Lista::Marcadores), "se recuerda");
        assert!(otra.se_ve(Lista::Marcos));
    }

    #[test]
    fn el_rotulo_dice_lo_que_hara() {
        assert_eq!(Lista::Marcos.rotulo(true), "lista-ocultar-marcos");
        assert_eq!(Lista::Marcos.rotulo(false), "lista-mostrar-marcos");
        assert_eq!(Lista::Marcadores.rotulo(false), "lista-mostrar-marcadores");
        assert_eq!(Lista::Marcadores.rotulo(true), "lista-ocultar-marcadores");
    }

    #[test]
    fn en_toda_la_aplicacion() {
        let antes = se_ve(Lista::Marcos);
        assert_eq!(alternar(Lista::Marcos), !antes);
        assert_eq!(se_ve(Lista::Marcos), !antes);
        alternar(Lista::Marcos);
        assert_eq!(se_ve(Lista::Marcos), antes);
    }
}
