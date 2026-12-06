//! **El cristal de la barra de lo que suena y del menu del mensaje**
//! (Android 6d23cf7e, `Desenfoque.kt`, 3-dic-2026, el usuario: «mas pulido,
//! como Telegram»): un velo translucido del color de siempre, por el que se
//! adivina lo que pasa por detras.
//!
//! El movil desenfoca lo de detras y pone el velo encima. Aqui, de momento,
//! solo el velo: el chat se pinta en un solo paso de Direct2D y no tiene una
//! capa con lo de detras que desenfocar sin volver a pintar la lista. Por eso
//! el velo no baja de [`ALFA_MINIMO`] (por debajo, sin desenfoque, lo de
//! detras se leeria a trozos).
//!
//! **Se sigue leyendo** ([`alfa_del_velo`]): el velo no es «un poco
//! transparente» a ojo, sino lo **menos opaco que garantiza WCAG AA** (4,5 a
//! 1 el texto, 3 a 1 los iconos) **con lo peor que pueda haber detras**, de
//! negro a blanco y los colores puros. Con el ahorro de efectos, opaco como
//! siempre ([`disponible`]).

use crate::aurora::{contraste, mezclar};

/// El velo mas translucido que se acepta (el movil, con desenfoque, baja a
/// 0,55; sin el, lo de detras se ve nitido y hace falta mas velo).
pub const ALFA_MINIMO: f32 = 0.8;

/// Contraste minimo de WCAG AA: texto normal y piezas graficas (iconos).
pub const CONTRASTE_TEXTO: f64 = 4.5;
pub const CONTRASTE_ICONO: f64 = 3.0;

/// **Pura**: si va de cristal. Con el ahorro de efectos, no: el fondo
/// opaco de siempre, no un cristal peor.
pub fn disponible(ahorro_de_efectos: bool) -> bool {
    !ahorro_de_efectos
}

/// Lo que puede haber detras: la escala de grises de negro a blanco (que es
/// lo que cuenta para la luminancia) y los seis colores puros.
fn detras() -> impl Iterator<Item = u32> {
    (0..16u32)
        .map(|i| {
            let v = i * 17;
            (v << 16) | (v << 8) | v
        })
        .chain([0xff0000, 0x00ff00, 0x0000ff, 0x00ffff, 0xff00ff, 0xffff00])
}

/// **Pura**: el peor contraste de `tinta` (opaca) sobre `velo` con alfa
/// `alfa`, sea lo que sea lo de detras.
pub fn peor_contraste(velo: u32, alfa: f32, tinta: u32) -> f64 {
    detras()
        .map(|d| contraste(tinta, mezclar(velo, alfa, d)))
        .fold(f64::INFINITY, f64::min)
}

/// **Pura**: el alfa mas bajo (desde `minimo`) con el que cada tinta de
/// `tintas` (con el contraste que pide) se lee sobre el velo de color
/// `velo`, con lo peor detras. 1 si ni opaco llega (entonces, como siempre).
pub fn alfa_del_velo(velo: u32, tintas: &[(u32, f64)], minimo: f32) -> f32 {
    let mut centesimas = (minimo.clamp(0.0, 1.0) * 100.0).round() as u32;
    while centesimas < 100 {
        let a = centesimas as f32 / 100.0;
        if tintas
            .iter()
            .all(|&(t, pide)| peor_contraste(velo, a, t) >= pide)
        {
            return a;
        }
        centesimas += 1;
    }
    1.0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_velo_deja_leer_el_texto_con_lo_peor_detras() {
        // Un velo oscuro con texto claro, como la barra de noche.
        let (velo, texto) = (0x1f2328, 0xe6e6e6);
        let a = alfa_del_velo(velo, &[(texto, CONTRASTE_TEXTO)], ALFA_MINIMO);
        assert!((ALFA_MINIMO..1.0).contains(&a), "translucido: {a}");
        assert!(peor_contraste(velo, a, texto) >= CONTRASTE_TEXTO);
        // Y uno claro con texto oscuro, la de dia.
        let a = alfa_del_velo(0xffffff, &[(0x202020, CONTRASTE_TEXTO)], ALFA_MINIMO);
        assert!(a < 1.0);
        assert!(peor_contraste(0xffffff, a, 0x202020) >= CONTRASTE_TEXTO);
    }

    #[test]
    fn sin_contraste_posible_va_opaco() {
        // Gris sobre gris: ni opaco llega a 4,5 (caso negativo).
        assert_eq!(
            alfa_del_velo(0x808080, &[(0x8a8a8a, CONTRASTE_TEXTO)], ALFA_MINIMO),
            1.0
        );
    }

    #[test]
    fn con_el_ahorro_de_efectos_no_hay_cristal() {
        assert!(disponible(false));
        assert!(!disponible(true));
    }
}
