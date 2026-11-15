//! **El cursor de mover, dibujado** (11-nov-2026): la cruz de cuatro flechas
//! de Windows (`IDC_SIZEALL`) como poligono, para pintarla en la misma capa
//! que lo que se arrastra (`[arrastre] cursor_dibujado`).
//!
//! El cursor de Windows lo pone el hardware en el siguiente barrido, y lo
//! que se arrastra lo compone DWM un refresco despues: van separados un
//! fotograma (ver `pindesk_motor2d::prediccion_arrastre`). Con el cursor
//! escondido y este pintado en la capa, cursor y figura salen en el mismo
//! fotograma y no se pueden separar. Lo que cuesta es que el cursor tambien
//! va ese refresco por detras de la mano; por eso es un ajuste, apagado de
//! fabrica.
//!
//! Medidas del cursor de Windows a 100 % (32 px): brazos de 10 px desde el
//! centro, punta de 4 px de largo y 8 de ancho, astil de 3.

/// Mitad del ancho del astil.
const ASTIL: f32 = 1.5;
/// Mitad del ancho de la punta.
const PUNTA: f32 = 4.0;
/// Largo de la punta.
const LARGO_PUNTA: f32 = 4.0;
/// Del centro a la punta de cada flecha.
const BRAZO: f32 = 10.0;

/// La cruz de cuatro flechas centrada en `centro` (que es donde Windows
/// pone el punto caliente de ese cursor), a `escala` (1,0 = 100 %), en el
/// sentido de las agujas del reloj desde la punta de arriba.
pub fn flechas_de_mover(centro: (f32, f32), escala: f32) -> Vec<(f32, f32)> {
    let (w, h, a, l) = (ASTIL, PUNTA, LARGO_PUNTA, BRAZO);
    // Un cuarto: de la punta de arriba a la de la derecha. Los otros tres
    // son el mismo cuarto girado.
    let cuarto = [
        (0.0, -l),
        (h, -l + a),
        (w, -l + a),
        (w, -w),
        (l - a, -w),
        (l - a, -h),
    ];
    let escala = if escala.is_finite() && escala > 0.0 {
        escala
    } else {
        1.0
    };
    let mut v = Vec::with_capacity(24);
    // Girar 90 grados en el sentido del reloj (y hacia abajo): (x, y) -> (-y, x).
    for giro in 0..4 {
        for &(x, y) in &cuarto {
            let (mut x, mut y) = (x, y);
            for _ in 0..giro {
                (x, y) = (-y, x);
            }
            v.push((centro.0 + x * escala, centro.1 + y * escala));
        }
    }
    v
}

/// La escala del cursor de Windows: su lado en pixeles entre los 32 que mide
/// a 100 %. Con un lado que no tiene sentido, 1.
pub fn escala_del_cursor(lado_px: i32) -> f32 {
    if lado_px <= 0 {
        1.0
    } else {
        lado_px as f32 / 32.0
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_cruz_tiene_cuatro_flechas_iguales_alrededor_del_punto_caliente() {
        let v = flechas_de_mover((100.0, 50.0), 1.0);
        assert_eq!(v.len(), 24);
        let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for &(x, y) in &v {
            x0 = x0.min(x);
            y0 = y0.min(y);
            x1 = x1.max(x);
            y1 = y1.max(y);
        }
        assert_eq!((x0, y0, x1, y1), (90.0, 40.0, 110.0, 60.0));
        // Las cuatro puntas, en su sitio y en el orden del reloj.
        assert_eq!(v[0], (100.0, 40.0));
        assert_eq!(v[6], (110.0, 50.0));
        assert_eq!(v[12], (100.0, 60.0));
        assert_eq!(v[18], (90.0, 50.0));
        // Simetrica: cada vertice tiene su reflejo respecto al centro.
        for &(x, y) in &v {
            let reflejo = (200.0 - x, 100.0 - y);
            assert!(
                v.iter()
                    .any(|q| (q.0 - reflejo.0).abs() < 1e-4 && (q.1 - reflejo.1).abs() < 1e-4),
                "{x},{y}"
            );
        }
    }

    #[test]
    fn crece_con_el_cursor_de_windows() {
        assert_eq!(escala_del_cursor(32), 1.0);
        assert_eq!(escala_del_cursor(48), 1.5);
        assert_eq!(escala_del_cursor(0), 1.0);
        let v = flechas_de_mover((0.0, 0.0), 2.0);
        assert_eq!(v[0], (0.0, -20.0));
        // Una escala rota no deja el cursor sin tamano.
        assert_eq!(flechas_de_mover((0.0, 0.0), f32::NAN)[0], (0.0, -10.0));
    }
}
