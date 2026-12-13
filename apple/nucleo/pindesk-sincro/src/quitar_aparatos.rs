//! **Quitar del grupo los aparatos que ya no se usan** (dic-2026, Android
//! 0.284, `sincro/QuitarAparatos.kt`; pedido del usuario: «emparejé 5 o 6
//! aparatos y ya solo uso 2»).
//!
//! Que significa quitar uno, en este aparato y en los demas:
//!
//! - **Deja de sincronizar con el**: sale de `Identidad::miembros`, asi que no
//!   sale en las listas ni la sincronizacion automatica lo busca; y si llama
//!   (o se le llama), el saludo se corta con [`crate::mensajes::QUITADO`]
//!   (o [`crate::mensajes::QUITADO_ALLI`] visto desde quien llama).
//! - **Se borra lo que este aparato guardaba de el**
//!   ([`crate::disco::Disco::quitar_del_grupo`]): su direccion, lo acordado
//!   (las bases y los cursores del diario), lo elegido y cuando se vio. El
//!   grupo no tiene claves por aparato —todos cifran con la clave que sale
//!   del codigo del grupo—: lo que hace de «credencial» de un aparato es
//!   estar en la lista de miembros, y eso es lo que se le quita.
//! - **Se avisa al resto**: la [`Baja`] va en cada saludo (`Hola::bajas`) y
//!   quien la recibe tambien lo olvida y corta sus saludos.
//! - **Si vuelve, se empareja otra vez** con el codigo del grupo, como uno
//!   nuevo: entra con un `desde` despues de su baja ([`desde_al_volver`]) y la
//!   baja vieja ya no le toca ([`le_toca`]).
//!
//! Lo que no hace: cambiar el codigo del grupo. Nunca se quita uno a si
//! mismo: para eso esta «Salir del grupo».
//!
//! Todo puro, sin reloj ni disco: la hora entra por parametro. Las pruebas
//! son los vectores de `QuitarAparatosTest` de Android.

use std::collections::HashSet;

use crate::disco::Identidad;
use crate::grupo;
use crate::mensajes::Aparato;
pub use crate::mensajes::Baja;

/// Desde cuantos dias sin verse se propone quitar un aparato ([`sin_uso`]).
pub const DIAS_SIN_USO: i32 = 30;

const DIA: i64 = 24 * 60 * 60 * 1000;

/// Cuantas bajas se recuerdan como mucho: las mas nuevas. Son pocas y
/// pequenas, pero viajan en cada saludo.
pub const TOPE_DE_BAJAS: usize = 200;

/// El tipo de un aparato tal como viaja en `Aparato::tipo`.
pub const TIPO_MOVIL: &str = "movil";
pub const TIPO_TABLETA: &str = "tableta";
pub const TIPO_PC: &str = "pc";

/// Si la baja `b` le toca al aparato `a`: es el y se quito despues de que
/// entrara.
pub fn le_toca(b: &Baja, a: &Aparato) -> bool {
    b.id == a.id && b.cuando >= a.desde
}

/// Si `a` esta quitado segun `bajas`.
pub fn quitado(a: &Aparato, bajas: &[Baja]) -> bool {
    bajas.iter().any(|b| le_toca(b, a))
}

/// La baja mas nueva de `id`, si hay.
pub fn ultima_baja<'a>(id: &str, bajas: &'a [Baja]) -> Option<&'a Baja> {
    // `maxByOrNull`: a la par, la primera.
    bajas
        .iter()
        .filter(|b| b.id == id)
        .fold(None, |m: Option<&Baja>, b| match m {
            Some(x) if x.cuando >= b.cuando => Some(x),
            _ => Some(b),
        })
}

/// Las bajas de dos aparatos, juntas: una por aparato, la mas nueva; y como
/// mucho [`TOPE_DE_BAJAS`], las mas nuevas, de la mas vieja a la mas nueva.
/// En el mismo orden que Android (un `LinkedHashMap` y dos ordenaciones
/// estables), que viaja en el saludo.
pub fn juntar_bajas(mias: &[Baja], suyas: &[Baja]) -> Vec<Baja> {
    let mut por_id: Vec<Baja> = Vec::new();
    for b in mias.iter().chain(suyas) {
        if b.id.trim().is_empty() {
            continue;
        }
        match por_id.iter_mut().find(|x| x.id == b.id) {
            Some(x) => {
                if b.cuando > x.cuando {
                    *x = b.clone();
                }
            }
            None => por_id.push(b.clone()),
        }
    }
    por_id.sort_by_key(|b| std::cmp::Reverse(b.cuando));
    por_id.truncate(TOPE_DE_BAJAS);
    por_id.sort_by_key(|b| b.cuando);
    por_id
}

/// Los `miembros` sin los quitados. **Nunca quita a `yo`**: un aparato no se
/// borra de su propia lista por una baja que le llegue de otro (para dejar
/// el grupo esta «Salir del grupo»); quien lo quito ya le corta el saludo.
pub fn sin_los_quitados(miembros: &[Aparato], bajas: &[Baja], yo: Option<&str>) -> Vec<Aparato> {
    miembros
        .iter()
        .filter(|a| bajas.is_empty() || Some(a.id.as_str()) == yo || !quitado(a, bajas))
        .cloned()
        .collect()
}

/// **Los miembros de dos aparatos, juntos y sin los quitados**
/// ([`grupo::juntar`] con las `bajas`). Se quitan antes de juntar, de cada
/// lado: si este aparato aun tiene la ficha vieja de uno que se quito y
/// volvio a emparejarse, la vieja se va y entra la nueva del otro en el
/// mismo saludo.
pub fn juntar_miembros(
    mios: &[Aparato],
    suyos: &[Aparato],
    quien_habla: Option<&Aparato>,
    bajas: &[Baja],
    yo: Option<&str>,
) -> Vec<Aparato> {
    let juntos = grupo::juntar(
        &sin_los_quitados(mios, bajas, yo),
        &sin_los_quitados(suyos, bajas, yo),
        quien_habla,
    );
    sin_los_quitados(&juntos, bajas, yo)
}

/// Si el aparato `otro` que saluda esta quitado: por su propia ficha, o por
/// la que este aparato guardaba de el (la mas nueva de las dos manda: si
/// volvio a emparejarse, trae un `desde` nuevo).
pub fn saluda_un_quitado(otro: &Aparato, mios: &[Aparato], bajas: &[Baja]) -> bool {
    let ficha = match mios.iter().find(|a| a.id == otro.id) {
        Some(g) if g.desde > otro.desde => g,
        _ => otro,
    };
    quitado(ficha, bajas)
}

/// La identidad con las bajas de `suyas` juntas y sin los quitados.
pub fn aplicar(i: &Identidad, suyas: &[Baja]) -> Identidad {
    let bajas = juntar_bajas(&i.bajas, suyas);
    Identidad {
        miembros: sin_los_quitados(&i.miembros, &bajas, Some(&i.yo.id)),
        bajas,
        ..i.clone()
    }
}

/// Quita `ids` de la identidad `i`. **Nunca a si mismo**: si `ids` trae el
/// de este aparato, se ignora. Devuelve la identidad nueva y los que de
/// verdad se quitaron (sin repetir).
pub fn quitar(i: &Identidad, ids: &[String], ahora: i64) -> (Identidad, Vec<Aparato>) {
    let quitar: HashSet<&str> = ids
        .iter()
        .map(String::as_str)
        .filter(|id| *id != i.yo.id)
        .collect();
    let mut quitados: Vec<Aparato> = Vec::new();
    for a in i.miembros.iter().filter(|a| quitar.contains(a.id.as_str())) {
        if !quitados.iter().any(|q| q.id == a.id) {
            quitados.push(a.clone());
        }
    }
    if quitados.is_empty() {
        return (i.clone(), Vec::new());
    }
    // La hora de la baja, despues de cuando entro cada uno, aunque su reloj
    // fuera por delante del de aqui.
    let nuevas: Vec<Baja> = quitados
        .iter()
        .map(|a| Baja {
            id: a.id.clone(),
            cuando: ahora.max(a.desde),
            por: Some(i.yo.id.clone()),
        })
        .collect();
    let nueva = Identidad {
        bajas: juntar_bajas(&i.bajas, &nuevas),
        miembros: i
            .miembros
            .iter()
            .filter(|a| !quitar.contains(a.id.as_str()))
            .cloned()
            .collect(),
        ..i.clone()
    };
    (nueva, quitados)
}

/// Cuando puede entrar de nuevo un aparato que vuelve a emparejarse
/// (`Aparato::desde`): ahora, o justo despues de su ultima baja si el reloj
/// de aqui va por detras del de quien lo quito. Asi la baja vieja no le toca.
pub fn desde_al_volver(id: &str, bajas: &[Baja], ahora: i64) -> i64 {
    match ultima_baja(id, bajas) {
        Some(b) => ahora.max(b.cuando.saturating_add(1)),
        None => ahora,
    }
}

/// Un aparato del grupo con lo que se ensena de el en la lista de quitar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ficha {
    pub aparato: Aparato,
    /// Cuando se vio por ultima vez desde aqui (ms); 0 si nunca.
    pub visto: i64,
}

impl Ficha {
    pub fn nunca_visto(&self) -> bool {
        self.visto <= 0
    }

    /// Dias enteros desde que se vio; -1 si nunca se vio desde aqui.
    pub fn dias(&self, ahora: i64) -> i32 {
        if self.nunca_visto() {
            -1
        } else {
            ((ahora - self.visto).max(0) / DIA) as i32
        }
    }
}

/// Los del grupo menos este aparato, con cuando se vio cada uno; primero los
/// que nunca se vieron y luego los vistos hace mas.
pub fn fichas(i: &Identidad, visto: impl Fn(&str) -> i64) -> Vec<Ficha> {
    let mut v: Vec<Ficha> = Vec::new();
    for a in &i.miembros {
        if a.id == i.yo.id || a.id.trim().is_empty() || v.iter().any(|f| f.aparato.id == a.id) {
            continue;
        }
        v.push(Ficha {
            aparato: a.clone(),
            visto: visto(&a.id),
        });
    }
    v.sort_by(|a, b| {
        (!a.nunca_visto(), a.visto, &a.aparato.nombre).cmp(&(
            !b.nunca_visto(),
            b.visto,
            &b.aparato.nombre,
        ))
    });
    v
}

/// **Los que no se usan**: vistos por ultima vez hace `dias` dias o mas. Los
/// que nunca se vieron desde este aparato no entran solos (puede que se usen
/// con otro del grupo); se ensenan en la lista para marcarlos a mano.
pub fn sin_uso(fichas: &[Ficha], ahora: i64, dias: i32) -> Vec<Ficha> {
    fichas
        .iter()
        .filter(|f| !f.nunca_visto() && f.dias(ahora) >= dias)
        .cloned()
        .collect()
}

/// **Los duplicados** (12-dic-2026, el dueño: «al desinstalar y reconectar
/// una app aparece duplicada, la conexion vieja y la nueva, y se van
/// juntando»). Al volver a emparejarse, una app reinstalada entra con un id
/// nuevo y la ficha vieja se queda en el grupo. Son duplicados los del
/// **mismo nombre** (sin distinguir mayusculas ni espacios de los lados) y
/// **el mismo tipo** con ids distintos; de cada grupo de ellos se queda **el
/// visto mas recientemente** (a la par, el que entro despues, `desde`) y los
/// demas son los viejos. Si uno se llama y es como **este aparato** (`yo`,
/// que no sale en las fichas), el que se queda es este, siempre.
///
/// Devuelve los ids de los viejos, en el orden de `fichas`: lo que quita
/// «Quitar duplicados», con las mismas bajas de [`quitar`]. Sin nombre no hay
/// duplicado (no se sabe de quien es).
pub fn duplicados(fichas: &[Ficha], yo: Option<&Aparato>) -> Vec<String> {
    fn clave(a: &Aparato) -> Option<(String, Option<String>)> {
        let nombre = a.nombre.trim().to_lowercase();
        (!nombre.is_empty() && !a.id.trim().is_empty()).then(|| (nombre, a.tipo.clone()))
    }
    // El orden de «mas reciente»: el visto, luego cuando entro y, para que
    // nunca empaten, el id.
    let orden = |f: &Ficha| (f.visto.max(0), f.aparato.desde, f.aparato.id.clone());
    let mut viejos = Vec::new();
    for f in fichas {
        let Some(k) = clave(&f.aparato) else {
            continue;
        };
        let como_yo = yo.is_some_and(|y| y.id != f.aparato.id && clave(y).as_ref() == Some(&k));
        let gana_otro = fichas.iter().any(|g| {
            g.aparato.id != f.aparato.id
                && clave(&g.aparato).as_ref() == Some(&k)
                && orden(g) > orden(f)
        });
        if (como_yo || gana_otro) && !viejos.contains(&f.aparato.id) {
            viejos.push(f.aparato.id.clone());
        }
    }
    viejos
}

#[cfg(test)]
mod pruebas;
