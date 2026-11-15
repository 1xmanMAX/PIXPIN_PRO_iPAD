//! **Hasta cuando puede dormir un bucle** (9-nov-2026): el lector de PDF
//! despertaba a 20 Hz para siempre, aunque no hubiera nada que hacer, solo
//! para mirar si habia vencido algun plazo (la pastilla del nombre, un
//! aviso, el zoom que se queda quieto, guardar lo anotado). Con los plazos
//! juntos se duerme hasta el primero, y sin ninguno, sin tope.

/// Lo que se espera con un plazo ya vencido: si el bucle no lo atendio en
/// su vuelta (algo que se queda pendiente, como guardar con el trazo a
/// medias), se vuelve a mirar al ritmo de antes y no se gira sin parar.
pub const MS_VENCIDO: u32 = 50;

/// **Los milisegundos que faltan para el primero de `plazos`** (instantes
/// en ms del mismo reloj que `ahora`; `None` es «sin plazo»). Uno ya
/// vencido cuenta como [`MS_VENCIDO`]. Sin ninguno, `None`: dormir hasta el
/// siguiente mensaje.
pub fn hasta_el_primer_plazo(
    ahora: u64,
    plazos: impl IntoIterator<Item = Option<u64>>,
) -> Option<u32> {
    plazos
        .into_iter()
        .flatten()
        .map(|t| {
            if t <= ahora {
                MS_VENCIDO
            } else {
                (t - ahora).min(u64::from(u32::MAX)) as u32
            }
        })
        .min()
}

/// El menor de dos topes de espera, donde `None` es «sin tope».
pub fn el_menor(a: Option<u32>, b: Option<u32>) -> Option<u32> {
    match (a, b) {
        (Some(x), Some(y)) => Some(x.min(y)),
        (x, None) => x,
        (None, y) => y,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn sin_plazos_se_duerme_sin_tope() {
        assert_eq!(hasta_el_primer_plazo(1000, []), None);
        assert_eq!(hasta_el_primer_plazo(1000, [None, None]), None);
    }

    #[test]
    fn manda_el_primero_que_vence() {
        assert_eq!(
            hasta_el_primer_plazo(1000, [Some(3600), None, Some(1180), Some(2500)]),
            Some(180)
        );
    }

    #[test]
    fn uno_vencido_no_hace_girar_el_bucle() {
        // Caso negativo: un plazo pasado que no se atiende no puede dar 0 ms
        // (seria girar sin dormir); se mira al ritmo de antes.
        assert_eq!(hasta_el_primer_plazo(1000, [Some(400)]), Some(MS_VENCIDO));
        assert_eq!(hasta_el_primer_plazo(1000, [Some(1000)]), Some(MS_VENCIDO));
        // Pero si otro vence antes de ese ritmo, manda el otro.
        assert_eq!(
            hasta_el_primer_plazo(1000, [Some(400), Some(1010)]),
            Some(10)
        );
    }

    #[test]
    fn el_menor_con_sin_tope() {
        assert_eq!(el_menor(None, None), None);
        assert_eq!(el_menor(Some(16), None), Some(16));
        assert_eq!(el_menor(None, Some(50)), Some(50));
        assert_eq!(el_menor(Some(16), Some(50)), Some(16));
    }
}
