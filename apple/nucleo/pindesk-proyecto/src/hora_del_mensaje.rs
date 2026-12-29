//! **La hora de un mensaje** (cuando avisa o llama).
//!
//! `recuerdaEn` es el campo de siempre, el del movil, y **es de cada
//! aparato**: la sincronizacion lo deja como estaba en cada uno. Para que la
//! llamada que pone una persona suene en todos sus aparatos y en los de quien
//! comparte el chat, la hora va ademas en [`VIAJA`], que si viaja.
//!
//! Si el mensaje trae [`VIAJA`], manda: un `0` es «se quito», tambien donde
//! quedara un `recuerdaEn` de antes. Los programas que no lo conocen siguen
//! con el suyo.

use crate::cuaderno::Mensaje;

/// El de cada aparato.
pub const PROPIA: &str = "recuerdaEn";
/// La que viaja con el mensaje.
pub const VIAJA: &str = "suenaEn";

/// La hora puesta (UTC, ms). Lo que no sea un entero es «no hay hora».
pub fn leer(m: &Mensaje) -> Option<i64> {
    match m.resto.get(VIAJA).and_then(|v| v.as_i64()) {
        Some(t) => (t > 0).then_some(t),
        None => m.resto.get(PROPIA)?.as_i64(),
    }
}

pub fn poner(m: &mut Mensaje, cuando_utc_ms: i64) {
    for k in [PROPIA, VIAJA] {
        m.resto.insert(k.into(), cuando_utc_ms.into());
    }
}

/// La quita. `false` si no habia. Un mensaje que nunca llevo [`VIAJA`] queda
/// byte a byte como antes de tener hora.
pub fn quitar(m: &mut Mensaje) -> bool {
    let habia = leer(m).is_some();
    m.resto.remove(PROPIA);
    if m.resto.contains_key(VIAJA) {
        m.resto.insert(VIAJA.into(), 0.into());
    }
    habia
}

/// Si en esta linea del cuaderno puede haber una (barato, sin leerla).
pub fn puede(linea: &str) -> bool {
    linea.contains(PROPIA) || linea.contains(VIAJA)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_que_viaja_manda_y_un_cero_la_quita_en_todos() {
        let mut m = Mensaje::default();
        assert!(!quitar(&mut m) && leer(&m).is_none());
        // Una de antes, solo de este aparato, y quitarla no deja rastro.
        m.resto.insert(PROPIA.into(), 5.into());
        assert_eq!(leer(&m), Some(5));
        assert!(quitar(&mut m) && m.resto.is_empty());
        // Puesta aqui y leida en otro, donde `recuerdaEn` llega vacio.
        poner(&mut m, 9);
        m.resto.insert(PROPIA.into(), serde_json::Value::Null);
        assert_eq!(leer(&m), Some(9));
        // Quitada en otro: aqui quedaba la propia, y ya no suena.
        m.resto.insert(PROPIA.into(), 9.into());
        m.resto.insert(VIAJA.into(), 0.into());
        assert_eq!(leer(&m), None);
    }
}
