//! **Hasta donde baja una evaluacion.** Una formula lee a otra, y el filtro de
//! un rollup evalua columnas de la otra base, que pueden tener su propio
//! filtro: con datos que se miran entre si no habria fondo, y desbordar la
//! pila cierra el programa. Lo que cuenta es de todo el hilo, porque cada
//! evaluacion de un filtro empieza de cero.
//!
//! Al encontrar un ciclo o pasarse de hondo se abandona la evaluacion entera
//! (`roto`): si solo fallase esa fila, el filtro seguiria probando caminos,
//! y son tantos como ordenes de las filas.

use std::cell::RefCell;

use crate::modelo::{IdBase, IdFila};
use crate::servicios::ErrorDeFormula;

/// Nodos anidados, entre todas las formulas que se leen unas a otras (una
/// sola no pasa de [`super::analizador::MAX_NODOS`]).
pub(crate) const MAX: u32 = 260;
/// Lo que cuenta, en nodos, entrar en el filtro de un rollup.
pub(crate) const FILTRO: u32 = 20;
/// Lo que cuenta, al compilar, pasar a otra propiedad.
pub(crate) const PROPIEDAD: u32 = 12;

pub(crate) type Clave = (u64, IdBase, IdFila);

#[derive(Default)]
struct EnCurso {
    nodos: u32,
    evaluando: Vec<Clave>,
    roto: Option<ErrorDeFormula>,
}

thread_local! {
    static HILO: RefCell<EnCurso> = RefCell::default();
}

/// Una evaluacion en marcha; al soltarla (tambien con un panico) se olvida.
pub(crate) struct Vuelta;

impl Vuelta {
    /// Nada si esa celda ya se esta calculando.
    pub fn entrar(clave: Clave) -> Option<Vuelta> {
        HILO.with_borrow_mut(|h| {
            if h.evaluando.contains(&clave) {
                return None;
            }
            h.evaluando.push(clave);
            Some(Vuelta)
        })
    }
}

impl Drop for Vuelta {
    fn drop(&mut self) {
        HILO.with_borrow_mut(|h| {
            h.evaluando.pop();
            if h.evaluando.is_empty() {
                *h = EnCurso::default();
            }
        });
    }
}

/// Los nodos que ya hay por encima de una evaluacion que empieza.
pub(crate) fn nodos() -> u32 {
    HILO.with_borrow(|h| h.nodos)
}

/// Hace `f` (el filtro de un rollup) `nodos` mas abajo.
pub(crate) fn dentro<T>(nodos: u32, f: impl FnOnce() -> T) -> T {
    struct Volver(u32);
    impl Drop for Volver {
        fn drop(&mut self) {
            HILO.with_borrow_mut(|h| h.nodos = self.0);
        }
    }
    let _v = Volver(HILO.with_borrow_mut(|h| std::mem::replace(&mut h.nodos, nodos + FILTRO)));
    f()
}

/// Abandona la evaluacion entera con `e`.
pub(crate) fn romper(e: ErrorDeFormula) -> ErrorDeFormula {
    HILO.with_borrow_mut(|h| {
        // Sin nadie dentro no habria quien lo olvidase.
        if !h.evaluando.is_empty() {
            h.roto.get_or_insert_with(|| e.clone());
        }
    });
    e
}

pub(crate) fn roto() -> Option<ErrorDeFormula> {
    HILO.with_borrow(|h| h.roto.clone())
}

/// Si es la evaluacion de fuera del todo.
pub(crate) fn la_primera() -> bool {
    HILO.with_borrow(|h| h.evaluando.len() == 1)
}
