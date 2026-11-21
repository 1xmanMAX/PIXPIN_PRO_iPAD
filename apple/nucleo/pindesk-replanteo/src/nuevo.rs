//! **Un levantamiento nuevo, sin archivo del diseño** (Android 0.238,
//! `LevantamientoNuevo.kt`, desde «Adjuntar» del chat): un `.csv` de puntos
//! con solo su cabecera ([`MARCA_DE_LEVANTAMIENTO`] y `P,N,E,Z,D`). Se abre
//! en el replanteo y lo que se toma va a su avance, que viaja con el mensaje
//! como el de cualquier fichero de puntos.

use crate::puntos::MARCA_DE_LEVANTAMIENTO;
use crate::texto;

/// Lo que lleva el fichero nuevo.
pub fn texto() -> String {
    format!("{MARCA_DE_LEVANTAMIENTO}\nP,N,E,Z,D\n")
}

/// Su nombre: «Levantamiento 2026-11-19 08.05.csv» (con `local_ms`, la hora
/// local en milisegundos).
pub fn nombre(local_ms: i64) -> String {
    let f = texto::fecha_y_hora(local_ms);
    // «aaaa-mm-dd hh:mm:ss» → «aaaa-mm-dd hh.mm».
    let corto = f[..16].replace(':', ".");
    format!("Levantamiento {corto}.csv")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::puntos;

    #[test]
    fn un_levantamiento_nuevo_se_abre_aunque_este_vacio() {
        let t = texto();
        assert!(puntos::parece_de_puntos(&t));
        assert!(puntos::leer(&t, None).puntos.is_empty());
        // 2026-11-19 08:05 (en ms desde 1970).
        let ms = 1_795_075_500_000;
        assert_eq!(nombre(ms), "Levantamiento 2026-11-19 08.05.csv");
    }
}
