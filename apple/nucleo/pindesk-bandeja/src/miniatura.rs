//! **La miniatura de una imagen**, reducida a mano (sin dependencias): la
//! media de cada bloque de pixeles, que no deja los dientes de sierra de
//! tomar un pixel de cada tantos.

/// Las medidas de la miniatura de `ancho` x `alto` con su lado mayor de
/// `lado` como mucho (una imagen ya pequena no se agranda). Nunca cero.
pub fn medidas(ancho: u32, alto: u32, lado: u32) -> (u32, u32) {
    let (a, h) = (ancho.max(1) as u64, alto.max(1) as u64);
    let mayor = a.max(h);
    let lado = (lado.max(1) as u64).min(mayor);
    (
        ((a * lado + mayor / 2) / mayor).max(1) as u32,
        ((h * lado + mayor / 2) / mayor).max(1) as u32,
    )
}

/// **Reduce** una imagen RGBA de `ancho` x `alto` a su miniatura de lado
/// `lado`: `(ancho, alto, pixeles)`. `None` si los pixeles no cuadran con
/// las medidas.
pub fn reducir(ancho: u32, alto: u32, rgba: &[u8], lado: u32) -> Option<(u32, u32, Vec<u8>)> {
    let (w, h) = (ancho as usize, alto as usize);
    if w == 0 || h == 0 || rgba.len() != w * h * 4 {
        return None;
    }
    let (mw, mh) = medidas(ancho, alto, lado);
    let (mw_, mh_) = (mw as usize, mh as usize);
    let mut px = Vec::with_capacity(mw_ * mh_ * 4);
    for y in 0..mh_ {
        let y0 = y * h / mh_;
        let y1 = ((y + 1) * h / mh_).max(y0 + 1);
        for x in 0..mw_ {
            let x0 = x * w / mw_;
            let x1 = ((x + 1) * w / mw_).max(x0 + 1);
            let mut suma = [0u64; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let k = (sy * w + sx) * 4;
                    for (c, s) in suma.iter_mut().enumerate() {
                        *s += rgba[k + c] as u64;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u64;
            px.extend(suma.iter().map(|s| (s / n) as u8));
        }
    }
    Some((mw, mh, px))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_miniatura_guarda_la_forma_y_no_agranda() {
        assert_eq!(medidas(1920, 1080, 160), (160, 90));
        assert_eq!(medidas(100, 400, 160), (40, 160));
        assert_eq!(medidas(50, 20, 160), (50, 20));
        assert_eq!(medidas(0, 0, 160), (1, 1));
    }

    #[test]
    fn reducir_hace_la_media_de_cada_bloque() {
        // 2 x 1: un pixel negro y uno blanco, a 1 x 1: gris.
        let rgba = [0, 0, 0, 255, 255, 255, 255, 255];
        let (w, h, px) = reducir(2, 1, &rgba, 1).unwrap();
        assert_eq!((w, h), (1, 1));
        assert_eq!(px, vec![127, 127, 127, 255]);
        // Caso negativo: pixeles que no cuadran.
        assert!(reducir(2, 2, &rgba, 1).is_none());
    }
}
