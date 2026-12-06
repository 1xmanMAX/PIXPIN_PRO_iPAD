//! **A Windows le falta memoria** (rendimiento, 29-nov-2026): el aviso y
//! quien lo atiende, sin Windows para probarlo.
//!
//! `pindesk_shell::memoria_baja` espera en su hilo a la notificacion de poca
//! memoria del sistema (`CreateMemoryResourceNotification`) y, cuando llega,
//! decide **cuanto** soltar ([`recorte_de`]) y llama a [`avisar`]. Cada
//! ventana lleva un [`Vigia`] y en su vuelta le pregunta que recorte hubo
//! desde la ultima vez ([`Vigia::recorte`]): entonces suelta de sus caches
//! lo que toque (`MotorRender::recortar`) y devuelve la reserva de la GPU.
//! Numeros que solo suben y no una bandera: hay varias ventanas en varios
//! hilos y cada una tiene que enterarse una vez.
//!
//! **Segun lo que falte** (3-dic-2026, Android `AlLiberarMemoria`,
//! `891ced2e`): Android le da a la app un nivel (`onTrimMemory`); Windows
//! solo una bandera. El nivel se saca aqui de la memoria que queda, de si
//! PinDesk esta delante y de si el aviso sigue encendido despues de soltar:
//!
//! - [`Recorte::Mitad`]: con PinDesk delante y la memoria justa, las caches
//!   se quedan **a la mitad** (se va lo de uso menos reciente; lo que se ve
//!   no parpadea).
//! - [`Recorte::Todo`]: con PinDesk detras, con la memoria en las ultimas o
//!   si la mitad no basto, fuera todo lo que no se ve.
//!
//! Ademas de las caches de cada ventana estan las **del proceso** (las que
//! no son de ningun hilo de ventana): se apuntan con [`registrar`] y el hilo
//! del aviso las recorta con [`recortar`]. Es la puerta para las que vengan
//! (la cache de Markdown del chat, por ejemplo).

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

/// **Cuanto soltar**, de menos a mas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Recorte {
    /// Nada.
    Nada,
    /// A la mitad: se va lo de uso menos reciente.
    Mitad,
    /// Todo lo que no se ve.
    Todo,
}

/// Cuantos avisos ha habido en el proceso (de cualquier recorte).
static AVISOS: AtomicU64 = AtomicU64::new(0);
/// Cuantos de ellos fueron de soltarlo todo.
static AVISOS_TODO: AtomicU64 = AtomicU64::new(0);

/// **Falta memoria**: que cada ventana suelte lo que diga `recorte`.
/// Devuelve el numero del aviso ([`Recorte::Nada`] no avisa).
pub fn avisar(recorte: Recorte) -> u64 {
    match recorte {
        Recorte::Nada => avisos(),
        Recorte::Mitad => AVISOS.fetch_add(1, Ordering::Relaxed) + 1,
        Recorte::Todo => {
            // Primero el de «todo»: una ventana que mire entre los dos lo
            // vera como «todo» y no como «mitad» y luego nada.
            AVISOS_TODO.fetch_add(1, Ordering::Relaxed);
            AVISOS.fetch_add(1, Ordering::Relaxed) + 1
        }
    }
}

/// Cuantos avisos ha habido.
pub fn avisos() -> u64 {
    AVISOS.load(Ordering::Relaxed)
}

fn avisos_todo() -> u64 {
    AVISOS_TODO.load(Ordering::Relaxed)
}

/// **Lo que se sabe al llegar el aviso**, para decidir el recorte.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Memoria {
    /// La memoria fisica del equipo y la que queda libre, en bytes
    /// (`GlobalMemoryStatusEx`).
    pub total: u64,
    pub libre: u64,
    /// Si la ventana de delante es de PinDesk.
    pub delante: bool,
    /// Cuantos avisos seguidos lleva encendida la notificacion sin
    /// apagarse entre medias (0 el primero).
    pub seguidos: u32,
}

/// Por debajo de esta parte de la memoria fisica libre, la memoria esta en
/// las ultimas (1/32: 128 MB en un equipo de 4 GB, 512 MB en uno de 16).
pub const PARTE_CRITICA: u64 = 32;

/// **El recorte que toca** (puro): fuera todo con PinDesk detras (nadie
/// mira sus caches: Android `TRIM_MEMORY_UI_HIDDEN`), con la memoria en las
/// ultimas o si ya se solto la mitad y el aviso sigue; si no, la mitad.
pub fn recorte_de(m: Memoria) -> Recorte {
    let critica = m.total > 0 && m.libre < m.total / PARTE_CRITICA;
    if !m.delante || critica || m.seguidos > 0 {
        Recorte::Todo
    } else {
        Recorte::Mitad
    }
}

/// Lo que mira una ventana: que recorte hubo desde la ultima vez.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Vigia {
    visto: u64,
    visto_todo: u64,
}

impl Default for Vigia {
    /// Los avisos de antes de abrir la ventana no son suyos: no tiene nada
    /// que soltar.
    fn default() -> Self {
        Self {
            visto: avisos(),
            visto_todo: avisos_todo(),
        }
    }
}

impl Vigia {
    /// **El recorte desde la ultima vez**: el mayor de los que hubo (varios
    /// cuentan como uno).
    pub fn recorte(&mut self) -> Recorte {
        self.con(avisos_todo(), avisos())
    }

    /// Si hubo algun aviso desde la ultima vez, del recorte que sea.
    pub fn hubo_aviso(&mut self) -> bool {
        self.recorte() != Recorte::Nada
    }

    fn con(&mut self, todo: u64, ahora: u64) -> Recorte {
        let r = if todo != self.visto_todo {
            Recorte::Todo
        } else if ahora != self.visto {
            Recorte::Mitad
        } else {
            Recorte::Nada
        };
        self.visto = ahora;
        self.visto_todo = todo;
        r
    }
}

/// **El recorte de una ventana**: el del aviso, pero «todo» si la ventana
/// esta detras o minimizada (lo de una ventana que no se mira no hace
/// falta tenerlo a mano).
pub fn para_la_ventana(recorte: Recorte, detras: bool) -> Recorte {
    if recorte == Recorte::Mitad && detras {
        Recorte::Todo
    } else {
        recorte
    }
}

/// Una accion de recorte de una cache del proceso.
pub type Accion = Arc<dyn Fn() + Send + Sync>;

/// **Una cache del proceso que se puede recortar**: como se vacia y, si
/// sabe, como se queda a la mitad (sin eso, con [`Recorte::Mitad`] no se
/// toca).
#[derive(Clone)]
pub struct Recortable {
    pub nombre: &'static str,
    pub vaciar: Accion,
    pub a_la_mitad: Option<Accion>,
}

impl std::fmt::Debug for Recortable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Recortable")
            .field("nombre", &self.nombre)
            .field("a_la_mitad", &self.a_la_mitad.is_some())
            .finish()
    }
}

impl Recortable {
    pub fn nuevo(
        nombre: &'static str,
        vaciar: impl Fn() + Send + Sync + 'static,
        a_la_mitad: Option<Accion>,
    ) -> Self {
        Self {
            nombre,
            vaciar: Arc::new(vaciar),
            a_la_mitad,
        }
    }
}

/// Las caches del proceso apuntadas.
static RECORTABLES: Mutex<Vec<Recortable>> = Mutex::new(Vec::new());

/// **Apunta una cache del proceso** para los avisos de memoria. Con el
/// mismo nombre, sustituye a la de antes (apuntarla dos veces no la recorta
/// dos veces). Las acciones corren en el hilo del aviso, no en el de quien
/// la usa: tienen que coger su propio cerrojo.
pub fn registrar(r: Recortable) {
    let mut v = RECORTABLES.lock().unwrap_or_else(|e| e.into_inner());
    v.retain(|o| o.nombre != r.nombre);
    v.push(r);
}

/// Los nombres de las apuntadas (registro y pruebas).
pub fn registradas() -> Vec<&'static str> {
    RECORTABLES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .map(|r| r.nombre)
        .collect()
}

/// **Recorta las caches del proceso** apuntadas. Devuelve a cuantas toco.
pub fn recortar(recorte: Recorte) -> usize {
    // Fuera del cerrojo: una accion que apunte otra no se queda esperando.
    let lista = RECORTABLES
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    aplicar(recorte, &lista)
}

/// Hace `recorte` con `lista`. Cada una por separado: que falle una no deja
/// las demas llenas. Devuelve a cuantas toco.
pub fn aplicar(recorte: Recorte, lista: &[Recortable]) -> usize {
    let mut tocadas = 0;
    for r in lista {
        let accion = match recorte {
            Recorte::Nada => None,
            Recorte::Mitad => r.a_la_mitad.as_ref(),
            Recorte::Todo => Some(&r.vaciar),
        };
        if let Some(a) = accion
            && catch_unwind(AssertUnwindSafe(|| a())).is_ok()
        {
            tocadas += 1;
        }
    }
    tocadas
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    #[test]
    fn cada_vigia_se_entera_una_vez_de_cada_tanda() {
        let mut a = Vigia {
            visto: 0,
            visto_todo: 0,
        };
        let mut b = a;
        assert_eq!(a.con(0, 0), Recorte::Nada, "sin avisos, nada");
        assert_eq!(a.con(0, 1), Recorte::Mitad);
        assert_eq!(
            a.con(0, 1),
            Recorte::Nada,
            "el mismo aviso no cuenta dos veces"
        );
        // Tres avisos seguidos, uno de ellos de todo: es una sola vez de
        // soltarlo todo.
        assert_eq!(a.con(1, 4), Recorte::Todo);
        assert_eq!(a.con(1, 4), Recorte::Nada);
        // Otra ventana se entera por su cuenta.
        assert_eq!(b.con(1, 4), Recorte::Todo);
        assert_eq!(b.con(1, 4), Recorte::Nada);
    }

    #[test]
    fn avisar_sube_el_numero_y_un_vigia_nuevo_no_hereda_lo_viejo() {
        let antes = avisos();
        let n = avisar(Recorte::Mitad);
        assert!(n > antes && avisos() >= n);
        assert_eq!(avisar(Recorte::Nada), avisos(), "nada no avisa");
        let mut v = Vigia::default();
        assert!(!v.hubo_aviso(), "lo de antes de nacer no es suyo");
        avisar(Recorte::Mitad);
        // Otras pruebas pueden avisar a la vez: como poco, la mitad.
        assert!(v.recorte() >= Recorte::Mitad);
        avisar(Recorte::Todo);
        assert_eq!(v.recorte(), Recorte::Todo);
    }

    #[test]
    fn el_recorte_segun_la_memoria() {
        const GB: u64 = 1 << 30;
        let delante = Memoria {
            total: 8 * GB,
            libre: GB,
            delante: true,
            seguidos: 0,
        };
        assert_eq!(recorte_de(delante), Recorte::Mitad);
        assert_eq!(
            recorte_de(Memoria {
                delante: false,
                ..delante
            }),
            Recorte::Todo,
            "detras, todo"
        );
        assert_eq!(
            recorte_de(Memoria {
                libre: 200 << 20,
                ..delante
            }),
            Recorte::Todo,
            "en las ultimas (menos de 1/32), todo"
        );
        assert_eq!(
            recorte_de(Memoria {
                seguidos: 1,
                ..delante
            }),
            Recorte::Todo,
            "la mitad no basto"
        );
        // Sin saber la memoria (total 0) no se da por critica.
        assert_eq!(
            recorte_de(Memoria {
                total: 0,
                libre: 0,
                ..delante
            }),
            Recorte::Mitad
        );
    }

    #[test]
    fn una_ventana_detras_lo_suelta_todo() {
        assert_eq!(para_la_ventana(Recorte::Mitad, true), Recorte::Todo);
        assert_eq!(para_la_ventana(Recorte::Mitad, false), Recorte::Mitad);
        assert_eq!(para_la_ventana(Recorte::Nada, true), Recorte::Nada);
        assert_eq!(para_la_ventana(Recorte::Todo, false), Recorte::Todo);
    }

    fn contadora(n: &Arc<AtomicUsize>) -> Accion {
        let n = n.clone();
        Arc::new(move || {
            n.fetch_add(1, Ordering::Relaxed);
        })
    }

    #[test]
    fn una_que_falla_no_deja_las_demas_y_sin_mitad_no_se_toca() {
        let vaciadas = Arc::new(AtomicUsize::new(0));
        let mitades = Arc::new(AtomicUsize::new(0));
        let lista = vec![
            Recortable::nuevo("rota", || panic!("rota"), Some(Arc::new(|| panic!("rota")))),
            Recortable {
                nombre: "a",
                vaciar: contadora(&vaciadas),
                a_la_mitad: Some(contadora(&mitades)),
            },
            Recortable {
                nombre: "solo-vaciar",
                vaciar: contadora(&vaciadas),
                a_la_mitad: None,
            },
        ];
        let silencio = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        assert_eq!(aplicar(Recorte::Nada, &lista), 0);
        assert_eq!(aplicar(Recorte::Mitad, &lista), 1);
        assert_eq!(mitades.load(Ordering::Relaxed), 1);
        assert_eq!(vaciadas.load(Ordering::Relaxed), 0);
        assert_eq!(aplicar(Recorte::Todo, &lista), 2);
        std::panic::set_hook(silencio);
        assert_eq!(vaciadas.load(Ordering::Relaxed), 2);
        assert_eq!(mitades.load(Ordering::Relaxed), 1);
    }

    #[test]
    fn apuntar_dos_veces_la_misma_la_sustituye() {
        let n = Arc::new(AtomicUsize::new(0));
        registrar(Recortable {
            nombre: "prueba-presion",
            vaciar: contadora(&n),
            a_la_mitad: None,
        });
        registrar(Recortable {
            nombre: "prueba-presion",
            vaciar: contadora(&n),
            a_la_mitad: None,
        });
        assert_eq!(
            registradas()
                .iter()
                .filter(|r| **r == "prueba-presion")
                .count(),
            1
        );
        recortar(Recorte::Todo);
        assert_eq!(n.load(Ordering::Relaxed), 1);
    }
}
