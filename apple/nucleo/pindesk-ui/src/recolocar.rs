//! **Recolocar el historial sin medirlo todo** (rendimiento, 8-nov-2026).
//!
//! Medir una burbuja es lo caro (disponer su texto); colocarlas, sumar
//! altos. Mientras el asistente escribe cambia UNA burbuja una docena de
//! veces por segundo, y volver a medir las mil del chat en cada trozo se
//! comia el fotograma. Aqui viven las dos cuentas puras de eso:
//!
//! - [`que_remedir`]: con lo colocado y lo que se marco como cambiado,
//!   cuales hay que volver a medir (o si hay que medirlo todo).
//! - [`Recordado`]: un valor que solo se recalcula cuando cambia su llave
//!   (la lista de lo que se ve, que antes se rehacia en cada fotograma
//!   pasando el filtro de la busqueda por todos los mensajes).

/// Lo que hay que volver a medir.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Remedir {
    /// Nada cambio.
    Nada,
    /// Solo estas burbujas (por su posicion en lo colocado), en orden.
    Estas(Vec<usize>),
}

/// **Cuales de lo colocado hay que volver a medir**: las posiciones de los
/// `pendientes` (por id) dentro de `colocados` (los ids en el orden en que
/// se colocaron). Un pendiente que no esta colocado no se ve: no hay nada
/// que medir (si al cambiar empezase a verse, la lista de lo que se ve
/// cambia y quien llama lo coloca todo de nuevo).
pub fn que_remedir<S: AsRef<str>, P: AsRef<str>>(colocados: &[S], pendientes: &[P]) -> Remedir {
    let mut cuales: Vec<usize> = pendientes
        .iter()
        .filter_map(|p| colocados.iter().position(|c| c.as_ref() == p.as_ref()))
        .collect();
    cuales.sort_unstable();
    cuales.dedup();
    if cuales.is_empty() {
        Remedir::Nada
    } else {
        Remedir::Estas(cuales)
    }
}

/// **Lo natural de una burbuja que depende del ancho**: no cabe, o su
/// alto cambia con la columna (un texto de varios renglones, una tabla).
/// Con esto, cualquier cambio de ancho la vuelve a medir.
pub const SIN_TOPE: u32 = u32::MAX;

/// **Si lo medido a `viejo` de ancho vale tambien a `nuevo`** (P2a,
/// 9-nov-2026): `natural` es lo ancho que quiere la burbuja sin tope (lo de
/// una sola linea, una foto de su tamano). Si cabia en los dos anchos, se
/// mide igual en los dos y no hay que volver a medirla; si no cabia en
/// alguno, su texto se parte por otro sitio y cambia de alto.
pub fn vale_con_otro_ancho(natural: u32, viejo: u32, nuevo: u32) -> bool {
    viejo == nuevo || natural <= viejo.min(nuevo)
}

/// **Cuales hay que volver a medir al cambiar el ancho** de la columna de
/// `viejo` a `nuevo`: las que no cabian en los dos (por su posicion en
/// `naturales`). Redimensionar la ventana de un chat de mil notas cortas
/// mide asi solo las largas.
pub fn al_cambiar_el_ancho(naturales: &[u32], viejo: u32, nuevo: u32) -> Vec<usize> {
    naturales
        .iter()
        .enumerate()
        .filter(|(_, n)| !vale_con_otro_ancho(**n, viejo, nuevo))
        .map(|(k, _)| k)
        .collect()
}

/// **Que se puede aprovechar de lo medido al releer el chat** (P3,
/// 9-nov-2026): para cada mensaje de `nuevos` (sus ids, en orden, con su
/// huella en `huellas_nuevas`), la posicion en `viejos` de lo medido que
/// sigue valiendo, o `None` si hay que medirlo.
///
/// Se mide de nuevo:
/// - lo nuevo y lo que cambio (otra huella);
/// - lo que tiene otro vecino que antes (se metio o se quito algo a su
///   lado): su tanda o su pildora de fecha pueden ser otras;
/// - los vecinos de lo que cambio, por lo mismo;
/// - y, por si acaso, lo que tenga el id repetido en alguna de las dos
///   listas, que no se sabe con cual emparejar.
pub fn diferencias<S: AsRef<str>, T: AsRef<str>>(
    viejos: &[S],
    huellas_viejas: &[u64],
    nuevos: &[T],
    huellas_nuevas: &[u64],
) -> Vec<Option<usize>> {
    use std::collections::HashMap;
    let mut donde: HashMap<&str, Option<usize>> = HashMap::with_capacity(viejos.len());
    for (k, id) in viejos.iter().enumerate() {
        donde
            .entry(id.as_ref())
            .and_modify(|v| *v = None)
            .or_insert(Some(k));
    }
    let mut vistos: HashMap<&str, usize> = HashMap::with_capacity(nuevos.len());
    for id in nuevos {
        *vistos.entry(id.as_ref()).or_insert(0) += 1;
    }
    let id_viejo = |k: Option<usize>| k.and_then(|k| viejos.get(k)).map(AsRef::as_ref);
    let id_nuevo = |k: Option<usize>| k.and_then(|k| nuevos.get(k)).map(AsRef::as_ref);
    // Primero, cual de antes es cada una (si sigue igual); despues, si sus
    // vecinos son los mismos.
    let emparejada: Vec<Option<usize>> = nuevos
        .iter()
        .enumerate()
        .map(|(k, id)| {
            let id = id.as_ref();
            if vistos.get(id).copied() != Some(1) {
                return None;
            }
            let o = (*donde.get(id)?)?;
            (huellas_viejas.get(o) == huellas_nuevas.get(k)).then_some(o)
        })
        .collect();
    let cambiada = |k: usize| emparejada.get(k).is_some_and(Option::is_none);
    (0..nuevos.len())
        .map(|k| {
            let o = emparejada[k]?;
            let antes = k.checked_sub(1);
            let mismo_de_arriba = id_nuevo(antes) == id_viejo(o.checked_sub(1));
            let mismo_de_abajo = id_nuevo(Some(k + 1)) == id_viejo(Some(o + 1));
            let vecino_cambiado = antes.is_some_and(cambiada) || cambiada(k + 1);
            (mismo_de_arriba && mismo_de_abajo && !vecino_cambiado).then_some(o)
        })
        .collect()
}

/// **Un valor recordado por su llave**: [`Recordado::con`] lo recalcula
/// solo si la llave no es la de la ultima vez.
#[derive(Debug)]
pub struct Recordado<K, V> {
    llave: Option<K>,
    valor: V,
    /// Cuantas veces se calculo (para las pruebas y los registros).
    veces: u64,
}

impl<K, V: Default> Default for Recordado<K, V> {
    fn default() -> Self {
        Self {
            llave: None,
            valor: V::default(),
            veces: 0,
        }
    }
}

impl<K: PartialEq, V> Recordado<K, V> {
    /// El valor para `llave`: el de la ultima vez si la llave es la misma;
    /// si no, el que da `calcular`.
    pub fn con(&mut self, llave: K, calcular: impl FnOnce() -> V) -> &V {
        if self.llave.as_ref() != Some(&llave) {
            self.valor = calcular();
            self.llave = Some(llave);
            self.veces += 1;
        }
        &self.valor
    }

    /// Cuantas veces se ha calculado.
    pub fn veces(&self) -> u64 {
        self.veces
    }
}

/// **El contador de cambios**: sube cada vez que algo de lo que mira quien
/// lo usa cambia (los mensajes, los filtros). Lo calculado con una
/// generacion vale mientras no suba.
#[derive(Debug, Default)]
pub struct Generacion(std::cell::Cell<u64>);

impl Generacion {
    /// Algo cambio: lo calculado antes ya no vale.
    pub fn subir(&self) {
        self.0.set(self.0.get().wrapping_add(1));
    }

    /// La de ahora.
    pub fn valor(&self) -> u64 {
        self.0.get()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_pendientes_no_se_mide_nada() {
        let colocados = ["a", "b", "c"];
        assert_eq!(que_remedir::<_, &str>(&colocados, &[]), Remedir::Nada);
    }

    #[test]
    fn se_mide_solo_la_que_cambio() {
        let colocados = ["a", "b", "c"];
        assert_eq!(que_remedir(&colocados, &["b"]), Remedir::Estas(vec![1]));
    }

    #[test]
    fn varias_en_orden_y_sin_repetir() {
        let colocados = ["a", "b", "c", "d"];
        assert_eq!(
            que_remedir(&colocados, &["d", "a", "d"]),
            Remedir::Estas(vec![0, 3])
        );
    }

    #[test]
    fn la_que_no_se_ve_no_se_mide() {
        let colocados = vec![String::from("a"), String::from("b")];
        assert_eq!(que_remedir(&colocados, &["z"]), Remedir::Nada);
        assert_eq!(
            que_remedir(&colocados, &["z", "b"]),
            Remedir::Estas(vec![1])
        );
    }

    #[test]
    fn recordado_solo_recalcula_al_cambiar_la_llave() {
        let mut r: Recordado<(u64, usize), Vec<usize>> = Recordado::default();
        let mut calculos = 0;
        for _ in 0..5 {
            let v = r.con((1, 3), || {
                calculos += 1;
                vec![0, 2]
            });
            assert_eq!(v, &vec![0, 2]);
        }
        assert_eq!(calculos, 1);
        assert_eq!(r.veces(), 1);
        // Sube la generacion: se recalcula una vez.
        let v = r.con((2, 3), || {
            calculos += 1;
            vec![1]
        });
        assert_eq!(v, &vec![1]);
        assert_eq!(calculos, 2);
        let _ = r.con((2, 3), || unreachable!("la llave es la misma"));
        assert_eq!(r.veces(), 2);
    }

    #[test]
    fn la_generacion_sube() {
        let g = Generacion::default();
        let antes = g.valor();
        g.subir();
        g.subir();
        assert_eq!(g.valor(), antes + 2);
    }

    #[test]
    fn al_cambiar_el_ancho_solo_se_mide_lo_que_no_cabia_en_los_dos() {
        // Una corta (80), una larga sin tope, una de 300 y una de 200.
        let naturales = [80, SIN_TOPE, 300, 200];
        // De 400 a 250: la de 300 ya no cabe, la larga nunca.
        assert_eq!(al_cambiar_el_ancho(&naturales, 400, 250), vec![1, 2]);
        // Y al reves (de 250 a 400): la de 300 no cabia antes.
        assert_eq!(al_cambiar_el_ancho(&naturales, 250, 400), vec![1, 2]);
        // Entre dos anchos donde todas las cortas caben, solo la larga.
        assert_eq!(al_cambiar_el_ancho(&naturales, 500, 600), vec![1]);
        // El mismo ancho no mide nada, ni la larga.
        assert!(al_cambiar_el_ancho(&naturales, 400, 400).is_empty());
        // Caso negativo: medido a ancho 0 (se pidio medirlo todo), todo.
        assert_eq!(al_cambiar_el_ancho(&naturales, 0, 400), vec![0, 1, 2, 3]);
        assert!(vale_con_otro_ancho(300, 300, 900), "justo cabia");
        assert!(!vale_con_otro_ancho(301, 300, 900));
    }

    #[test]
    fn al_releer_se_aprovecha_lo_que_no_cambio_ni_cambio_de_vecinos() {
        let viejos = ["a", "b", "c", "d"];
        let h = [1, 2, 3, 4];
        // Igual: todo se aprovecha.
        assert_eq!(
            diferencias(&viejos, &h, &viejos, &h),
            vec![Some(0), Some(1), Some(2), Some(3)]
        );
        // Llega una al final: se mide ella y la de encima (su vecina).
        assert_eq!(
            diferencias(&viejos, &h, &["a", "b", "c", "d", "e"], &[1, 2, 3, 4, 5]),
            vec![Some(0), Some(1), Some(2), None, None]
        );
        // Cambia la b: ella y sus dos vecinas.
        assert_eq!(
            diferencias(&viejos, &h, &viejos, &[1, 9, 3, 4]),
            vec![None, None, None, Some(3)]
        );
        // Se quita la b: la a y la c tienen otro vecino.
        assert_eq!(
            diferencias(&viejos, &h, &["a", "c", "d"], &[1, 3, 4]),
            vec![None, None, Some(3)]
        );
        // Todo corrido por una que entra arriba: solo cambian los de arriba.
        assert_eq!(
            diferencias(&viejos, &h, &["z", "a", "b", "c", "d"], &[0, 1, 2, 3, 4]),
            vec![None, None, Some(1), Some(2), Some(3)]
        );
    }

    #[test]
    fn al_releer_un_id_repetido_se_mide_siempre() {
        let viejos = ["a", "b", "b", "c"];
        let h = [1, 2, 2, 3];
        let r = diferencias(&viejos, &h, &["a", "b", "c"], &[1, 2, 3]);
        assert_eq!(r[1], None, "no se sabe con cual de las dos emparejarla");
        let r = diferencias(&["a", "b"], &[1, 2], &["a", "b", "b"], &[1, 2, 2]);
        assert_eq!(r, vec![None, None, None]);
        // Caso negativo: de nada, nada que aprovechar.
        assert_eq!(diferencias::<&str, _>(&[], &[], &["a"], &[1]), vec![None]);
    }
}
