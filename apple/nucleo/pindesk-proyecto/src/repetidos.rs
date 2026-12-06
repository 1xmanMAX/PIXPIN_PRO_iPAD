//! **Un mensaje se ve una vez** (29-nov-2026, el dueno: el mismo lienzo,
//! `#8·5NM3` con la misma fecha, salia dos veces seguidas; una burbuja solo
//! con su fila y otra con el marcador).
//!
//! El codigo unico (`Mensaje::codigo_unico`) dice que dos lineas son el
//! mismo mensaje: es con lo que la sincronizacion las reconoce
//! (`kotlin::unico`). Un cuaderno puede guardar dos lineas con el mismo (una
//! version vieja que no se quito al ponerse al dia, o lo de dos aparatos que
//! se juntaron), y la sincronizacion ya las toma por una sola
//! (`Disco::apuntes`: «de uno repetido, el primero»), pero el chat las
//! pintaba las dos.
//!
//! Aqui, **solo para ensenar** (el cuaderno no se toca: no se pierde nada, y
//! lo que diga la sincronizacion sigue igual), queda una por codigo, en el
//! sitio de la primera: la primera, salvo que le falte lo que senala (la
//! `referencia` del lienzo, la tabla…) y otra lo traiga. Asi se ve la que
//! lleva su lienzo y no la fila sola.

use std::collections::HashMap;

use crate::cuaderno::Mensaje;

/// Si `m` senala algo (un lienzo, una tabla, un croquis).
fn senala(m: &Mensaje) -> bool {
    m.referencia
        .as_deref()
        .is_some_and(|r| !r.trim().is_empty())
}

/// **Quita las lineas repetidas de `mensajes`** (mismo chat y mismo codigo
/// unico), dejando una en el sitio de la primera. Devuelve cuantas quito.
pub fn sin_repetidos(mensajes: &mut Vec<Mensaje>) -> usize {
    // Lo normal es que no haya ninguna: se mira sin copiar nada.
    let mut primera: HashMap<(Option<&str>, String), usize> = HashMap::new();
    let mut repetidas: Vec<(usize, usize)> = Vec::new();
    for (i, m) in mensajes.iter().enumerate() {
        match primera.entry((m.proyecto.as_deref(), m.codigo_unico())) {
            std::collections::hash_map::Entry::Occupied(e) => repetidas.push((*e.get(), i)),
            std::collections::hash_map::Entry::Vacant(e) => {
                e.insert(i);
            }
        }
    }
    if repetidas.is_empty() {
        return 0;
    }
    let mut fuera = vec![false; mensajes.len()];
    for &(p, i) in &repetidas {
        // La que senala lo suyo gana a la que no; si no, la primera.
        if !senala(&mensajes[p]) && senala(&mensajes[i]) {
            mensajes.swap(p, i);
        }
        fuera[i] = true;
    }
    let mut k = 0;
    mensajes.retain(|_| {
        k += 1;
        !fuera[k - 1]
    });
    repetidas.len()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::cuaderno::Clase;

    fn lienzo(id: &str, uid: Option<&str>, referencia: Option<&str>, cuando: i64) -> Mensaje {
        Mensaje {
            id: id.into(),
            uid: uid.map(str::to_string),
            cuando,
            clase: Some(Clase::Dibujo),
            referencia: referencia.map(str::to_string),
            proyecto: Some("p".into()),
            numero: 8,
            aparato: Some("5NM3".into()),
            ..Default::default()
        }
    }

    #[test]
    fn el_mismo_mensaje_dos_veces_se_ve_una_con_su_lienzo() {
        let mut l = vec![
            lienzo("a", Some("U1"), None, 10),
            lienzo("b", Some("U2"), Some("dib-2"), 11),
            lienzo("a", Some("U1"), Some("dib-1"), 10),
        ];
        assert_eq!(sin_repetidos(&mut l), 1);
        assert_eq!(l.len(), 2);
        // En el sitio de la primera, y la que lleva su lienzo.
        assert_eq!(l[0].id, "a");
        assert_eq!(l[0].referencia.as_deref(), Some("dib-1"));
        assert_eq!(l[1].id, "b");
    }

    #[test]
    fn sin_uid_cuenta_el_id_y_entre_iguales_queda_la_primera() {
        let mut l = vec![
            lienzo("a", None, Some("dib-1"), 10),
            lienzo("a", None, Some("dib-otro"), 10),
        ];
        assert_eq!(sin_repetidos(&mut l), 1);
        assert_eq!(l.len(), 1);
        assert_eq!(l[0].referencia.as_deref(), Some("dib-1"));
    }

    #[test]
    fn lo_distinto_no_se_toca() {
        // Casos negativos: mismo numero y aparato pero otro codigo unico (dos
        // mensajes de verdad), o el mismo codigo en otro chat.
        let mut otro_chat = lienzo("a", Some("U1"), None, 10);
        otro_chat.proyecto = Some("q".into());
        let mut l = vec![
            lienzo("a", Some("U1"), None, 10),
            lienzo("b", Some("U2"), Some("dib-1"), 10),
            otro_chat,
        ];
        assert_eq!(sin_repetidos(&mut l), 0);
        assert_eq!(l.len(), 3);
        assert!(l[0].referencia.is_none());
        let mut vacia: Vec<Mensaje> = Vec::new();
        assert_eq!(sin_repetidos(&mut vacia), 0);
    }
}
