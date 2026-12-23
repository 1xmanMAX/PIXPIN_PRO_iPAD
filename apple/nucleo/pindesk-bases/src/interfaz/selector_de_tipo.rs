//! **«Selecciona el tipo»** (`SelectorDeTipo.kt`, Android 0.288.1), lo puro:
//! los veintidos tipos en tres grupos, el buscador y moverse con las flechas
//! por la rejilla. Es el mismo en la tabla, en la pagina de la fila y al
//! cambiar de tipo.

use crate::conversion::sin_acentos;
use crate::interfaz::tabla::Tecla;
use crate::modelo::TipoProp;

/// Los tipos que se ofrecen, en el orden en que se leen (fila a fila). El
/// titulo no se elige.
pub const GRUPOS: [&[TipoProp]; 3] = [
    &[
        TipoProp::Texto,
        TipoProp::Numero,
        TipoProp::Seleccion,
        TipoProp::Multi,
        TipoProp::Estado,
        TipoProp::Fecha,
        TipoProp::Persona,
        TipoProp::Archivos,
        TipoProp::Casilla,
        TipoProp::Url,
        TipoProp::Telefono,
        TipoProp::Correo,
    ],
    &[
        TipoProp::Relacion,
        TipoProp::Resumen,
        TipoProp::Formula,
        TipoProp::Boton,
        TipoProp::Id,
        TipoProp::Lugar,
    ],
    &[
        TipoProp::Creado,
        TipoProp::Editado,
        TipoProp::CreadoPor,
        TipoProp::EditadoPor,
    ],
];

pub const COLUMNAS: usize = 2;

/// Los que se ven con `busca` escrito: sin nada, los tres grupos; si no, los
/// que lo llevan en el nombre (sin acentos), juntos.
pub fn visibles(busca: &str, nombre: &dyn Fn(TipoProp) -> String) -> Vec<Vec<TipoProp>> {
    let q = sin_acentos(busca.trim());
    if q.is_empty() {
        return GRUPOS.iter().map(|g| g.to_vec()).collect();
    }
    let l: Vec<TipoProp> = GRUPOS
        .iter()
        .flat_map(|g| g.iter().copied())
        .filter(|t| sin_acentos(&nombre(*t)).contains(&q))
        .collect();
    if l.is_empty() { Vec::new() } else { vec![l] }
}

/// A que tipo se va desde `actual` con una tecla. Las filas de cada grupo
/// siguen a las del anterior; en una fila corta se va al ultimo que haya.
pub fn mover(grupos: &[Vec<TipoProp>], actual: Option<TipoProp>, t: Tecla) -> Option<TipoProp> {
    let filas: Vec<&[TipoProp]> = grupos.iter().flat_map(|g| g.chunks(COLUMNAS)).collect();
    let primero = filas.first()?.first().copied();
    let donde = actual.and_then(|a| {
        filas
            .iter()
            .enumerate()
            .find_map(|(f, l)| l.iter().position(|x| *x == a).map(|c| (f, c)))
    });
    let Some((f, c)) = donde else {
        return primero;
    };
    let en = |f: usize, c: usize| filas.get(f).map(|l| l[c.min(l.len() - 1)]);
    let plano: Vec<TipoProp> = filas.iter().flat_map(|l| l.iter().copied()).collect();
    let i = plano.iter().position(|x| Some(*x) == actual)?;
    let r = match t {
        Tecla::Arriba => f.checked_sub(1).and_then(|f| en(f, c)),
        Tecla::Abajo => en(f + 1, c),
        Tecla::Izquierda | Tecla::TabAtras => i.checked_sub(1).map(|i| plano[i]),
        Tecla::Derecha | Tecla::Tab => plano.get(i + 1).copied(),
        Tecla::Inicio => primero,
        Tecla::Fin => plano.last().copied(),
    };
    r.or(actual)
}

/// Donde queda el foco al cambiar lo escrito: donde estaba, si aun se ve; si
/// no, en el primero.
pub fn foco(grupos: &[Vec<TipoProp>], actual: Option<TipoProp>) -> Option<TipoProp> {
    actual
        .filter(|a| grupos.iter().any(|g| g.contains(a)))
        .or_else(|| grupos.first()?.first().copied())
}
